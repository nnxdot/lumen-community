//! ADDONS.md §6 and §1.3: an add-on's logic in a sealed QuickJS (`rquickjs`). No file system, no process, no network,
//! no module loader: QuickJS's own intrinsics (JSON, RegExp, Promise, Map, typed arrays, Date) and `lumen`, whose every
//! call is a host call answered by the engine (`host.rs`), checked there against the add-on's grants.
//!
//! **A session is a fresh runtime on a thread of its own**, which loads `logic.js` and runs one or more calls one after
//! another, then is dropped. So a call that is stopped (its 2 s, its 64 MiB) can leave nothing behind for the next, two
//! calls never share a budget, and the engine's own threads never run add-on code. Logic keeps nothing between sessions
//! but what it puts in `lumen.storage`.
//!
//! The CPU cap is the time spent running JavaScript (the interrupt handler looks at it every few thousand steps);
//! time waiting on a host call (a fetch, her answer to a command) is not counted, and is bounded by the session's wall
//! time instead.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use rquickjs::{
    Context, Ctx, Function, Runtime,
    allocator::{Allocator, RustAllocator},
};
use serde_json::Value;
use tokio::sync::mpsc;

/// §1.3: the most memory a session's runtime may hold.
pub const MEMORY: usize = 64 * 1024 * 1024;
/// §1.3: the most JavaScript time one call may use (and loading `logic.js`, on its own budget).
pub const CPU: Duration = Duration::from_secs(2);
/// The runtime's stack, well under the thread's own.
const JS_STACK: usize = 512 * 1024;
const THREAD_STACK: usize = 4 * 1024 * 1024;

/// One call: a handler named by a part (or by a screen through `addon.call`), with its event and arguments.
#[derive(Debug, Clone)]
pub struct Call {
    pub handler: String,
    pub event: Value,
    pub args: Value,
}

/// Why a call gave no answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Fail {
    /// It ran past its 2 s of JavaScript time and was stopped.
    Cpu,
    /// It asked for more than 64 MiB and was stopped.
    Memory,
    /// `logic.js` has no function by that name.
    NoHandler(String),
    /// The name can't be a handler (not a plain name, or one of the sandbox's own).
    BadName(String),
    /// `logic.js` itself failed to load.
    Load(String),
    /// The handler threw or its promise was rejected.
    Threw(String),
    /// Its promise waits on nothing and can never settle.
    Never,
    /// The session's wall time ran out while it waited.
    Timeout,
    /// An earlier call in the same session was stopped, so this one never ran.
    Stopped,
}

impl Fail {
    /// Words for her (an add-on's page, a tool's refusal) and for the add-on's log.
    pub fn words(&self) -> String {
        match self {
            Fail::Cpu => "It ran for more than its 2 seconds and was stopped.".into(),
            Fail::Memory => "It used more than its 64 MiB of memory and was stopped.".into(),
            Fail::NoHandler(n) => format!("Its logic has no function {n}."),
            Fail::BadName(n) => format!("{n} can't be a handler's name."),
            Fail::Load(e) => format!("Its logic didn't load: {e}"),
            Fail::Threw(e) => format!("Its logic failed: {e}"),
            Fail::Never => "Its logic never answered.".into(),
            Fail::Timeout => "Its logic took too long to answer.".into(),
            Fail::Stopped => "Its logic was stopped before this ran.".into(),
        }
    }
}

/// A host call from the sandbox: the name (`fetch`, `threads.list`, …) and its arguments. The answer is a value, or
/// words the logic gets as an `Error`.
pub type HostFuture = std::pin::Pin<Box<dyn std::future::Future<Output = Result<Value, String>> + Send>>;

/// The engine's side of the host calls, for one session. `call` is given the index of the call making it, so each
/// is judged in its own context.
pub trait Host: Send + Sync + 'static {
    fn call(&self, call: usize, name: String, args: Value) -> HostFuture;
}

/// A handler's name: a plain JavaScript name, never one of the sandbox's own.
pub fn handler_name_ok(n: &str) -> bool {
    let mut c = n.chars();
    let first_ok = c.next().is_some_and(|f| f.is_ascii_alphabetic() || f == '_' || f == '$');
    first_ok
        && n.len() <= 64
        && c.all(|x| x.is_ascii_alphanumeric() || x == '_' || x == '$')
        && !n.starts_with("__lumen")
}

/// Runs the calls in a fresh session, one after another, and gives each one's answer. `wall` bounds the whole
/// session, host waits included.
pub async fn run(source: Arc<str>, calls: Vec<Call>, host: Arc<dyn Host>, wall: Duration) -> Vec<Result<Value, Fail>> {
    let n = calls.len();
    let (ask_tx, mut ask_rx) = mpsc::unbounded_channel::<(u32, usize, String, Value)>();
    let (back_tx, back_rx) = std::sync::mpsc::channel::<(u32, Result<Value, String>)>();
    let (done_tx, done_rx) = tokio::sync::oneshot::channel();
    let spawned = std::thread::Builder::new().name("lumen-addon".into()).stack_size(THREAD_STACK).spawn(move || {
        let out = session(&source, calls, ask_tx, back_rx, wall);
        let _ = done_tx.send(out);
    });
    if spawned.is_err() {
        return vec![Err(Fail::Load("no thread could be started for it".into())); n];
    }
    // The host calls run here, on the engine's runtime, while the session's thread waits for their answers. When the
    // session ends, any still going are dropped (a command's question to her is withdrawn: `command.rs`).
    let mut going: Vec<tokio::task::JoinHandle<()>> = Vec::new();
    let mut done_rx = done_rx;
    let out = loop {
        tokio::select! {
            ask = ask_rx.recv() => {
                let Some((id, call, name, args)) = ask else { continue };
                let fut = host.call(call, name, args);
                let back = back_tx.clone();
                going.push(tokio::spawn(async move {
                    let r = fut.await;
                    let _ = back.send((id, r));
                }));
                going.retain(|h| !h.is_finished());
            }
            out = &mut done_rx => break out.unwrap_or_else(|_| vec![Err(Fail::Stopped); n]),
        }
    };
    for h in going {
        h.abort();
    }
    out
}

/// What the natives write while JavaScript runs, read by the session after each turn.
#[derive(Default)]
struct Outbox {
    asks: Vec<(u32, String, String)>,
    done: Vec<(u32, bool, String)>,
    next_ask: u32,
}

const PRELUDE: &str = include_str!("prelude.js");

fn session(
    source: &str,
    calls: Vec<Call>,
    ask_tx: mpsc::UnboundedSender<(u32, usize, String, Value)>,
    back_rx: std::sync::mpsc::Receiver<(u32, Result<Value, String>)>,
    wall: Duration,
) -> Vec<Result<Value, Fail>> {
    let n = calls.len();
    let start = Instant::now();
    let oom = Rc::new(Cell::new(false));
    let capped = Capped { inner: RustAllocator, used: 0, hit: oom.clone() };
    let Ok(rt) = Runtime::new_with_alloc(capped) else {
        return vec![Err(Fail::Load("the sandbox didn't start".into())); n];
    };
    // The cap is the allocator's (`Capped`): QuickJS's own limit counts differently and would refuse first, unseen.
    rt.set_max_stack_size(JS_STACK);
    // The CPU cap: the moment the running slice must stop by, and whether it was hit.
    let deadline: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
    let hit = Rc::new(Cell::new(false));
    {
        let (d, h) = (deadline.clone(), hit.clone());
        rt.set_interrupt_handler(Some(Box::new(move || {
            let over = d.get().is_some_and(|d| Instant::now() >= d);
            if over {
                h.set(true);
            }
            over
        })));
    }
    let Ok(ctx) = Context::full(&rt) else { return vec![Err(Fail::Load("the sandbox didn't start".into())); n] };
    let outbox = Rc::new(RefCell::new(Outbox::default()));
    let job_error: RefCell<Option<String>> = RefCell::new(None);

    // One slice of JavaScript under the cap: `used` is what the current call has spent so far.
    let slice = |used: &mut Duration, f: &dyn Fn(&Ctx) -> Result<(), String>| -> Result<(), Fail> {
        let left = CPU.saturating_sub(*used);
        let began = Instant::now();
        deadline.set(Some(began + left));
        let r = ctx.with(|c| {
            let r = f(&c);
            // Promises' jobs run inside the slice, under the same deadline.
            let mut jobs = Ok(());
            if r.is_ok() {
                while let Err(e) = c.drain_jobs() {
                    let words = e.into_value(&c).ok().map(|v| js_words(&c, v)).unwrap_or_default();
                    // An error no `catch` can see (QuickJS's own: a string too long, a stack too deep) ends that
                    // job; it is kept to say why a call that waited on it never answered.
                    job_error.replace(Some(words.clone()));
                    if hit.get() || oom.get() || words.contains("out of memory") {
                        jobs = Err(words);
                        break;
                    }
                }
            }
            r.and(jobs)
        });
        deadline.set(None);
        *used += began.elapsed();
        match r {
            Ok(()) => Ok(()),
            Err(_) if hit.get() => Err(Fail::Cpu),
            Err(_) if oom.get() => Err(Fail::Memory),
            Err(e) if e.contains("out of memory") || e.contains("Allocation") => Err(Fail::Memory),
            Err(e) => Err(Fail::Threw(e)),
        }
    };

    // The natives, then the prelude that builds `lumen` over them, then her logic.
    let mut load_used = Duration::ZERO;
    let ob = outbox.clone();
    let loaded = slice(&mut load_used, &|c: &Ctx| {
        let g = c.globals();
        let ob1 = ob.clone();
        let host = Function::new(c.clone(), move |name: String, json: String| -> u32 {
            let mut o = ob1.borrow_mut();
            o.next_ask += 1;
            let id = o.next_ask;
            o.asks.push((id, name, json));
            id
        })
        .map_err(|e| e.to_string())?;
        let ob2 = ob.clone();
        let done = Function::new(c.clone(), move |n: u32, ok: bool, json: String| {
            ob2.borrow_mut().done.push((n, ok, json));
        })
        .map_err(|e| e.to_string())?;
        let now = Function::new(c.clone(), || -> f64 { crate::util::now_ms() as f64 }).map_err(|e| e.to_string())?;
        g.set("__lumen_host", host).map_err(|e| e.to_string())?;
        g.set("__lumen_done", done).map_err(|e| e.to_string())?;
        g.set("__lumen_now", now).map_err(|e| e.to_string())?;
        eval(c, PRELUDE)?;
        eval(c, source)
    });
    if let Err(f) = loaded {
        let f = match f {
            Fail::Threw(e) => Fail::Load(e),
            other => other,
        };
        return vec![Err(f); n];
    }

    let mut out: Vec<Result<Value, Fail>> = Vec::with_capacity(n);
    let mut stopped = false;
    // The host calls asked and not yet answered, by id.
    let mut outstanding: std::collections::HashSet<u32> = std::collections::HashSet::new();
    for (i, call) in calls.into_iter().enumerate() {
        if stopped {
            out.push(Err(Fail::Stopped));
            continue;
        }
        if !handler_name_ok(&call.handler) {
            out.push(Err(Fail::BadName(call.handler)));
            continue;
        }
        let mut used = Duration::ZERO;
        job_error.replace(None);
        let no = i as u32;
        let ev = call.event.to_string();
        let args = call.args.to_string();
        let handler = call.handler.clone();
        let mut r = slice(&mut used, &|c: &Ctx| {
            let f: Function = c.globals().get("__lumen_call").map_err(|e| e.to_string())?;
            f.call::<_, ()>((no, handler.as_str(), ev.as_str(), args.as_str())).map_err(|_| js_words(c, c.catch()))
        });
        let answer = loop {
            if let Err(f) = r {
                break Err(f);
            }
            // Its answer, if it gave one.
            let mut finished = None;
            {
                let mut o = outbox.borrow_mut();
                if let Some(pos) = o.done.iter().position(|d| d.0 == no) {
                    finished = Some(o.done.remove(pos));
                }
                for (id, name, json) in o.asks.drain(..) {
                    let args = serde_json::from_str(&json).unwrap_or(Value::Null);
                    outstanding.insert(id);
                    let _ = ask_tx.send((id, i, name, args));
                }
            }
            if let Some((_, ok, json)) = finished {
                let v: Value = serde_json::from_str(&json).unwrap_or(Value::Null);
                break if ok {
                    Ok(v)
                } else {
                    let words = v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
                    match words.strip_prefix("no-handler:") {
                        Some(h) => Err(Fail::NoHandler(h.to_string())),
                        None => Err(Fail::Threw(words)),
                    }
                };
            }
            if outstanding.is_empty() {
                break Err(Fail::Never);
            }
            let left = wall.saturating_sub(start.elapsed());
            let Ok((id, res)) = back_rx.recv_timeout(left) else { break Err(Fail::Timeout) };
            outstanding.remove(&id);
            let (ok, json) = match res {
                Ok(v) => (true, v.to_string()),
                Err(w) => (false, Value::String(w).to_string()),
            };
            r = slice(&mut used, &|c: &Ctx| {
                let f: Function = c.globals().get("__lumen_answer").map_err(|e| e.to_string())?;
                f.call::<_, ()>((id, ok, json.as_str())).map_err(|_| js_words(c, c.catch()))
            });
        };
        // An allocation refused inside a promise's job can leave the logic no memory to say so: a call that ended
        // without its answer after the allocator refused one was stopped by the memory cap.
        let answer = match answer {
            Err(Fail::Never | Fail::Threw(_)) if oom.get() => Err(Fail::Memory),
            Err(Fail::Never) => match job_error.take() {
                Some(w) => Err(Fail::Threw(w)),
                None => Err(Fail::Never),
            },
            a => a,
        };
        if matches!(answer, Err(Fail::Cpu | Fail::Memory | Fail::Timeout)) {
            stopped = true;
        }
        out.push(answer);
    }
    out
}

fn eval(c: &Ctx, src: &str) -> Result<(), String> {
    c.eval::<(), _>(src).map_err(|_| js_words(c, c.catch()))
}

/// An exception's words, with its stack where it has one.
fn js_words<'js>(c: &Ctx<'js>, v: rquickjs::Value<'js>) -> String {
    if let Some(o) = v.as_object() {
        let msg: Option<String> = o.get("message").ok();
        let name: Option<String> = o.get("name").ok();
        let stack: Option<String> = o.get("stack").ok();
        if let Some(m) = msg {
            let head = match name {
                Some(n) if !n.is_empty() => format!("{n}: {m}"),
                _ => m,
            };
            return match stack.filter(|s| !s.trim().is_empty()) {
                Some(s) => crate::util::cap_chars(&format!("{head}\n{}", s.trim_end()), 2_000),
                None => crate::util::cap_chars(&head, 2_000),
            };
        }
    }
    let s: Option<String> = c.json_stringify(v.clone()).ok().flatten().and_then(|s| s.to_string().ok());
    crate::util::cap_chars(&s.unwrap_or_else(|| format!("{v:?}")), 2_000)
}

/// QuickJS's allocator with the §1.3 cap counted here, so a refused allocation is known for what it is even when the
/// logic is left no memory to say so.
struct Capped {
    inner: RustAllocator,
    used: usize,
    hit: Rc<Cell<bool>>,
}

impl Capped {
    fn room(&mut self, more: usize) -> bool {
        let ok = self.used.saturating_add(more) <= MEMORY;
        if !ok {
            self.hit.set(true);
        }
        ok
    }
}

unsafe impl Allocator for Capped {
    fn alloc(&mut self, size: usize) -> *mut u8 {
        if !self.room(size) {
            return std::ptr::null_mut();
        }
        let p = self.inner.alloc(size);
        if !p.is_null() {
            self.used += unsafe { RustAllocator::usable_size(p) };
        }
        p
    }

    fn calloc(&mut self, count: usize, size: usize) -> *mut u8 {
        let Some(total) = count.checked_mul(size) else {
            self.hit.set(true);
            return std::ptr::null_mut();
        };
        if !self.room(total) {
            return std::ptr::null_mut();
        }
        let p = self.inner.calloc(count, size);
        if !p.is_null() {
            self.used += unsafe { RustAllocator::usable_size(p) };
        }
        p
    }

    unsafe fn dealloc(&mut self, ptr: *mut u8) {
        if ptr.is_null() {
            return;
        }
        self.used = self.used.saturating_sub(unsafe { RustAllocator::usable_size(ptr) });
        unsafe { self.inner.dealloc(ptr) }
    }

    unsafe fn realloc(&mut self, ptr: *mut u8, new_size: usize) -> *mut u8 {
        let old = if ptr.is_null() { 0 } else { unsafe { RustAllocator::usable_size(ptr) } };
        if new_size > old && !self.room(new_size - old) {
            return std::ptr::null_mut();
        }
        let p = unsafe { self.inner.realloc(ptr, new_size) };
        if p.is_null() {
            if new_size == 0 {
                self.used = self.used.saturating_sub(old);
            }
            return p;
        }
        self.used = self.used.saturating_sub(old) + unsafe { RustAllocator::usable_size(p) };
        p
    }

    unsafe fn usable_size(ptr: *mut u8) -> usize {
        unsafe { RustAllocator::usable_size(ptr) }
    }
}
