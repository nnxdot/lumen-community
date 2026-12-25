//! The bridge between the UI and lumen-engine.
//!
//! - **Finding or starting the engine.** At start the shell reads `engine.json` and connects through
//!   `lumen-client`. If no engine answers, it starts the bundled one (`lumen-engine` beside the app's own
//!   program) with `--parent-stdin`, holds its standard input, and connects once it is listening.
//! - **Stopping it.** When the app quits it closes that input: the engine stops every run, ends each agent's
//!   process tree, writes what is left and removes `engine.json`, then exits. If it has not gone in ten seconds
//!   it is ended by force. An engine the shell did not start is left alone.
//! - **Starting it again.** If the engine it started dies, the shell starts it again (at most five times a
//!   minute); `lumen-client` reads `engine.json` again and reconnects, and the UI resyncs on "open".
//! - **Frames.** `engine_request` sends a request with the UI's id through
//!   [`lumen_client::Client::call_in_order`]; its reply comes back on the UI's Channel among the events, in the
//!   order the engine sent them, with `{"status": …}` for the connection. Frames pass through as JSON.
//! - **On a phone** (`client.rs`) the same channel and frames, with a `lumen-client` connected to a paired
//!   computer instead, and the statuses `unpaired`, `connecting`, `open`, `unreachable` and `removed`.

// The host's parts (finding and starting the engine) are compiled out on a phone.
#![cfg_attr(mobile, allow(unused_imports, dead_code))]

use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use lumen_client::{Client, ClientEvent, Error, Options};
use lumen_proto::{ErrorBody, ErrorCode, ReplyFrame};
use serde_json::Value;
use tauri::ipc::{Channel, InvokeResponseBody};
#[cfg(desktop)]
use tokio::process::Command;
use tokio::sync::{Notify, watch};

use crate::log::log;

/// What the bridge keeps.
pub struct Bridge {
    pub(crate) inner: Arc<Inner>,
}

impl Default for Bridge {
    fn default() -> Self {
        Bridge {
            inner: Arc::new(Inner {
                channel: Mutex::new(None),
                client: Mutex::new(None),
                status: Mutex::new(if cfg!(mobile) { "unpaired" } else { "connecting" }),
                generation: Default::default(),
                #[cfg(mobile)]
                phone: Default::default(),
                quitting: Default::default(),
                quit: watch::channel(false).0,
                stopped: Notify::new(),
                owned: Default::default(),
                supervising: Default::default(),
                first: Default::default(),
                threads: Default::default(),
            }),
        }
    }
}

/// The app is restarting to update (updater.rs): the engine it started is told so as its input closes.
#[cfg(desktop)]
pub(crate) static RESTARTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) struct Inner {
    pub(crate) threads: lumen_client::threads::Requests,
    /// The UI's channel, once it has asked for one.
    channel: Mutex<Option<Receiver>>,
    pub(crate) client: Mutex<Option<Client>>,
    /// The connection's state as last said on the channel: `connecting`, `open`, `closed`, and on a phone also
    /// `unpaired`, `unreachable` and `removed`.
    status: Mutex<&'static str>,
    /// Counts clients: a stream from a client that was replaced says nothing more.
    pub(crate) generation: std::sync::atomic::AtomicU64,
    #[cfg(mobile)]
    pub(crate) phone: crate::client::Phone,
    /// Set when the app quits: the engine this shell started is stopped and not started again.
    quitting: std::sync::atomic::AtomicBool,
    /// Set to true once when the app quits; a watch, so a supervisor that starts waiting late still sees it.
    quit: watch::Sender<bool>,
    /// Told when the engine this shell started has stopped, after a quit.
    stopped: Notify,
    owned: std::sync::atomic::AtomicBool,
    /// While the supervisor of the engine this shell started runs.
    supervising: std::sync::atomic::AtomicBool,
    /// For the log: each method's first request, by its id, until its answer comes; and the methods answered once.
    first: Mutex<(std::collections::HashMap<u64, String>, std::collections::HashSet<String>)>,
}

/// An IPC send is asynchronous. Without receipts a blocked WebView can accumulate
/// arbitrarily many JSON bodies and script callbacks while the engine keeps streaming.
struct Receiver {
    channel: Channel<InvokeResponseBody>,
    backlog: Option<Backlog>,
}

#[derive(Default)]
struct Backlog {
    frames: usize,
    bytes: usize,
    sent: std::collections::VecDeque<(u64, usize, usize)>,
}

impl Backlog {
    fn record(&mut self, bytes: usize) -> Option<u64> {
        self.frames += 1;
        self.bytes += bytes;
        let (_, last_frames, last_bytes) = self.sent.back().copied().unwrap_or_default();
        if self.frames - last_frames < 64 && self.bytes - last_bytes < 512 * 1024 {
            return None;
        }
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let token = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.sent.push_back((token, self.frames, self.bytes));
        Some(token)
    }

    fn acknowledge(&mut self, token: u64) {
        // Each marker follows its data on the same ordered channel. Late receipts
        // from an older window or connection cannot release this one's budget.
        if let Some(i) = self.sent.iter().position(|p| p.0 == token) {
            let (_, frames, bytes) = self.sent[i];
            self.sent.drain(..=i);
            self.frames -= frames;
            self.bytes -= bytes;
            for (_, f, b) in &mut self.sent {
                *f -= frames;
                *b -= bytes;
            }
        }
    }

    fn full(&self) -> bool {
        // Allow a single large snapshot through, even when larger than the usual budget.
        self.frames >= 2048 || (self.bytes >= 32 * 1024 * 1024 && self.sent.len() >= 2)
    }
}

impl Bridge {
    /// Finds or starts the engine and connects, in the background.
    #[cfg(desktop)]
    pub fn start(&self) {
        #[cfg(windows)]
        tauri::async_runtime::spawn(log_memory_pressure());
        let inner = self.inner.clone();
        tauri::async_runtime::spawn(async move { connect(inner).await });
    }

    pub fn acknowledge(&self, token: u64) {
        if let Some(Receiver { backlog: Some(b), .. }) = self.inner.channel.lock().unwrap().as_mut() {
            b.acknowledge(token);
        }
    }

    #[cfg(desktop)]
    pub fn detach(&self) {
        self.inner.channel.lock().unwrap().take();
        self.inner.threads.clear();
    }

    pub fn listen(&self, channel: Channel<InvokeResponseBody>, recover: bool, receipts: bool) {
        let receiver = Receiver { channel, backlog: receipts.then(Backlog::default) };
        // Install the receiver and replay status together. Otherwise a reconnect
        // between those two steps can send the only "open" to the old channel.
        let client = recover.then(|| self.client()).flatten();
        let status = self.inner.status.lock().unwrap();
        let mut current = self.inner.channel.lock().unwrap();
        if *status == "open"
            && let Some(c) = client.filter(Client::is_connected)
        {
            // Two unanswered round trips, even though the native socket still
            // looks connected. Reopen that socket only. Never restart an engine
            // or replay a request: the agent may already be doing the work.
            *current = Some(receiver);
            drop(current);
            drop(status);
            log("live updates stopped answering; reconnecting the UI to the engine");
            c.drop_connection();
            return;
        }
        if *status != "connecting" || recover {
            send(&receiver.channel, format!(r#"{{"status":"{status}"}}"#));
        }
        *current = Some(receiver);
    }

    /// `Shell.info()`: on a computer, a host.
    #[cfg(desktop)]
    pub fn info(&self) -> Value {
        let os = match std::env::consts::OS {
            "macos" => "mac",
            "windows" => "windows",
            _ => "linux",
        };
        let name = lumen_proto_hostname();
        serde_json::json!({ "kind": "host", "os": os, "deviceName": name })
    }

    /// A computer never pairs.
    #[cfg(desktop)]
    pub async fn pair(&self, _link: String) -> Result<Value, String> {
        Err("bad-link".into())
    }

    #[cfg(desktop)]
    pub async fn forget(&self) {}

    /// A computer's connection to its own engine comes back by itself.
    #[cfg(desktop)]
    pub fn retry(&self) {}

    /// The connection to the engine, while there is one: the shell's own calls (answering from a notification).
    pub fn client(&self) -> Option<Client> {
        self.inner.client.lock().unwrap().clone()
    }

    /// A request from the UI with its own id; the reply comes on the channel.
    pub fn request(&self, id: u64, method: &str, params: Value) -> Result<(), String> {
        let client = self.inner.client.lock().unwrap().clone();
        let Some(client) = client else { return Err("not connected".into()) };
        {
            // The first of each method is followed to its answer, for the log; a few dozen names at most.
            let mut f = self.inner.first.lock().unwrap();
            if !f.1.contains(method) && f.0.len() < 64 && !f.0.values().any(|m| m == method) {
                f.0.insert(id, method.to_string());
            }
        }
        self.inner.threads.track(id, method, &params);
        client.call_in_order(id, method, params).map_err(|e| {
            self.inner.threads.cancel(id);
            e.to_string()
        })
    }

    /// Stops the engine this shell started, cleanly, and waits for it (at most about ten seconds). Called once
    /// when the app exits.
    #[cfg(mobile)]
    pub fn stop(&self) {
        if let Some(c) = self.inner.client.lock().unwrap().take() {
            c.close();
        }
    }

    #[cfg(desktop)]
    pub fn stop(&self) {
        use std::sync::atomic::Ordering;
        if self.inner.quitting.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Some(c) = self.inner.client.lock().unwrap().take() {
            c.close();
        }
        if !self.inner.owned.load(Ordering::SeqCst) || !self.inner.supervising.load(Ordering::SeqCst) {
            log("quitting; the engine was not started by this app and is left running");
            return;
        }
        let inner = self.inner.clone();
        tauri::async_runtime::block_on(async move {
            let stopped = inner.stopped.notified();
            inner.quit.send_replace(true);
            if tokio::time::timeout(Duration::from_secs(12), stopped).await.is_err() {
                log("the engine did not report stopping in 12 s");
            }
        });
    }
}

fn send(channel: &Channel<InvokeResponseBody>, json: String) {
    let _ = channel.send(InvokeResponseBody::Json(json));
}

fn say(inner: &Inner, json: String) {
    let mut slot = inner.channel.lock().unwrap();
    let Some(receiver) = slot.as_mut() else { return };
    let ch = &receiver.channel;
    if receiver.backlog.as_ref().is_some_and(Backlog::full) {
        log("UI delivery backlog reached its limit; requesting a fresh snapshot");
        send(ch, r#"{"bridgeResync":true}"#.into());
        *slot = None;
        return;
    }
    let marker = receiver.backlog.as_mut().and_then(|b| b.record(json.len()));
    send(ch, json);
    if let Some(token) = marker {
        send(ch, format!(r#"{{"bridgeAck":{token}}}"#));
    }
}

/// Says the connection's state on the channel, when it changed.
pub(crate) fn set_status(inner: &Inner, status: &'static str) {
    {
        let mut s = inner.status.lock().unwrap();
        if *s == status {
            return;
        }
        *s = status;
    }
    say(inner, format!(r#"{{"status":"{status}"}}"#));
}

/// Says on the channel which way a phone reached its computer, `{"route": "network" | "tailscale" | "relay"}`, for
/// the Machines page (REMOTE.md "Which way a phone reached it"). Nothing for a computer's own engine.
pub(crate) fn say_route(inner: &Inner, route: Option<lumen_client::Route>) {
    if let Some(how) = route_word(route.as_ref()) {
        say(inner, format!(r#"{{"route":"{how}"}}"#));
    }
}

/// A route in the channel's words: an address in Tailscale's range (100.64.0.0/10) or a MagicDNS name is Tailscale,
/// any other address the network.
pub(crate) fn route_word(route: Option<&lumen_client::Route>) -> Option<&'static str> {
    match route? {
        lumen_client::Route::Relay => Some("relay"),
        lumen_client::Route::Direct(a) => {
            let host = a.rsplit_once(':').map_or(a.as_str(), |(h, _)| h);
            let tailnet = host.ends_with(".ts.net")
                || host.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| {
                    let [a, b, ..] = ip.octets();
                    a == 100 && (64..128).contains(&b)
                });
            Some(if tailnet { "tailscale" } else { "network" })
        }
        lumen_client::Route::Local => None,
    }
}

fn set_open(inner: &Inner, open: bool) {
    set_status(inner, if open { "open" } else { "closed" });
}

#[cfg(desktop)]
fn lumen_proto_hostname() -> String {
    gethostname::gethostname().to_string_lossy().trim_end_matches(".local").to_string()
}

#[cfg(desktop)]
fn options() -> Options {
    Options {
        home: None,
        client_name: "lumen-next-shell".into(),
        client_version: env!("CARGO_PKG_VERSION").into(),
        reconnect: true,
        ..Options::default()
    }
}

#[cfg(desktop)]
/// The bundled engine: `lumen-engine` beside this program (where the bundle puts an `externalBin`), or
/// `LUMEN_COMMUNITY_ENGINE` for development.
fn engine_program() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LUMEN_COMMUNITY_ENGINE").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    let exe = std::env::current_exe().ok()?;
    let p = exe.parent()?.join(format!("lumen-engine{}", std::env::consts::EXE_SUFFIX));
    p.is_file().then_some(p)
}

#[cfg(desktop)]
async fn connect(inner: Arc<Inner>) {
    let home = lumen_proto::data_dir();
    log(&format!(
        "looking for an engine in {}",
        home.as_deref().map(Path::display).map(|d| d.to_string()).unwrap_or_default()
    ));
    let first = match Client::connect(options()).await {
        Ok(c) => {
            let file = lumen_client::engine_file(None).ok();
            log(&format!(
                "found a running engine (pid {}, port {}); it is left running when the app quits",
                file.as_ref().map(|f| f.pid).unwrap_or(0),
                file.as_ref().map(|f| f.port).unwrap_or(0)
            ));
            Some(c)
        }
        Err(e) => {
            log(&format!("no engine answers ({e}); starting the bundled one"));
            None
        }
    };
    let (client, snapshot, rx) = match first {
        Some(c) => c,
        None => {
            let Some(program) = engine_program() else {
                log("the bundled engine is missing beside the app");
                return;
            };
            inner.owned.store(true, std::sync::atomic::Ordering::SeqCst);
            inner.supervising.store(true, std::sync::atomic::Ordering::SeqCst);
            tauri::async_runtime::spawn(supervise(inner.clone(), program));
            match wait_for_engine().await {
                Some(c) => c,
                None => {
                    log("the engine did not start listening in 20 s");
                    return;
                }
            }
        }
    };
    log(&format!(
        "said hello to engine {} (protocol {}), synced: {} threads, {} projects, agents: {}",
        snapshot.engine.version,
        snapshot.engine.protocol,
        snapshot.threads.len(),
        snapshot.projects.len(),
        snapshot
            .agents
            .iter()
            .map(|a| format!("{}{}", a.id, if a.installed { "" } else { " (not installed)" }))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    *inner.client.lock().unwrap() = Some(client);
    crate::notices::reset(&snapshot);
    set_open(&inner, true);
    crate::updater::on_connected();
    forward(inner, rx, 0).await;
}

/// Connects once the engine this shell started is listening: it writes `engine.json` then.
#[cfg(desktop)]
async fn wait_for_engine() -> Option<(Client, lumen_proto::Snapshot, tokio::sync::mpsc::UnboundedReceiver<ClientEvent>)>
{
    let t0 = Instant::now();
    let mut pause = Duration::from_millis(20);
    while t0.elapsed() < Duration::from_secs(20) {
        tokio::time::sleep(pause).await;
        if let Ok(c) = Client::connect(options()).await {
            log(&format!("connected to the bundled engine after {} ms", t0.elapsed().as_millis()));
            return Some(c);
        }
        pause = (pause * 2).min(Duration::from_millis(250));
    }
    None
}

/// Carries the client's stream to the UI, in order.
pub(crate) async fn forward(
    inner: Arc<Inner>,
    mut rx: tokio::sync::mpsc::UnboundedReceiver<ClientEvent>,
    generation: u64,
) {
    let mut threads = lumen_client::threads::Threads::default();
    let mut events = 0u64;
    let mut unreachable_said = false;
    // Only batch frames already queued. Keep each original event and seq, and
    // never batch across requests, state transitions or a change of thread.
    let mut pending = None;
    let mut batch = String::new();
    let mut count = 0;
    loop {
        let ev = match pending.take() {
            Some(ev) => ev,
            None => match rx.recv().await {
                Some(ev) => ev,
                None => break,
            },
        };
        // A client that was replaced (pairing again, forgetting) says nothing more.
        if inner.generation.load(std::sync::atomic::Ordering::SeqCst) != generation {
            return;
        }
        match ev {
            ClientEvent::Event { seq, event } => {
                events += 1;
                if events <= 3 || events.is_power_of_two() {
                    log(&format!("event {} (seq {seq}, {events} so far)", event.name()));
                }
                crate::notices::event(&event);
                #[cfg(desktop)]
                crate::updater::on_event(&event);
                #[cfg(desktop)]
                crate::computer_ring::on_event(&event);
                #[cfg(mobile)]
                crate::client::on_event(&inner, &event);
                // Tray notifications and updates above stay live without a window.
                if inner.channel.lock().unwrap().is_none() {
                    threads = Default::default();
                    batch.clear();
                    count = 0;
                    continue;
                }
                let batchable = threads.batchable(&event);
                if batchable && count < 15 {
                    pending = rx.try_recv().ok();
                }
                let same_thread = matches!(&pending, Some(ClientEvent::Event { event: next, .. })
                    if threads.batchable(next) && event.thread_id() == next.thread_id());
                let frame = threads.event(seq, event);
                if count > 0 && batch.len() + frame.len() + 2 > 65536 {
                    batch.push(']');
                    say(&inner, std::mem::take(&mut batch));
                    count = 0;
                }
                if batchable {
                    if same_thread && batch.len() + frame.len() < 65536 {
                        batch.push(if count == 0 { '[' } else { ',' });
                        batch.push_str(&frame);
                        count += 1;
                        continue;
                    }
                    if count > 0 {
                        batch.push(',');
                        batch.push_str(&frame);
                        batch.push(']');
                        say(&inner, std::mem::take(&mut batch));
                        count = 0;
                        continue;
                    }
                }
                say(&inner, frame);
            }
            ClientEvent::Reply { tag, reply } => {
                let first = {
                    let mut f = inner.first.lock().unwrap();
                    let m = f.0.remove(&tag);
                    if let Some(m) = &m {
                        f.1.insert(m.clone());
                    }
                    m
                };
                if let Some(m) = first {
                    match &reply {
                        Ok(_) => log(&format!("the engine answered the UI's first {m}: ok")),
                        Err(e) => log(&format!("the engine answered the UI's first {m}: {e}")),
                    }
                }
                let mut frame = match reply {
                    Ok(v) => ReplyFrame { id: tag, ok: Some(v), err: None },
                    Err(Error::Api { code, message }) => {
                        ReplyFrame { id: tag, ok: None, err: Some(ErrorBody { code, message }) }
                    }
                    Err(e) => ReplyFrame {
                        id: tag,
                        ok: None,
                        err: Some(ErrorBody { code: ErrorCode::Internal, message: e.to_string() }),
                    },
                };
                threads.reply(&inner.threads, &mut frame);
                say(&inner, serde_json::to_string(&frame).unwrap_or_default());
            }
            ClientEvent::Disconnected => {
                inner.threads.clear();
                threads.disconnected();
                log("the connection to the engine dropped; reconnecting");
                set_status(&inner, if cfg!(mobile) { "connecting" } else { "closed" });
            }
            ClientEvent::Reconnected(snap) => {
                let route = inner.client.lock().unwrap().as_ref().and_then(|c| c.route());
                let by = match &route {
                    Some(lumen_client::Route::Relay) => " through the relay".to_string(),
                    Some(lumen_client::Route::Direct(a)) => format!(" at {a}"),
                    _ => String::new(),
                };
                log(&format!("connected to engine {}{by} ({} threads)", snap.engine.version, snap.threads.len()));
                crate::notices::reset(&snap);
                unreachable_said = false;
                say_route(&inner, route);
                set_open(&inner, true);
                #[cfg(mobile)]
                crate::client::connected(&inner);
            }
            // The UI opens again what it shows when it hears "open".
            ClientEvent::Reopened(_) => {}
            ClientEvent::Unreachable(e) => {
                if !unreachable_said {
                    log(&format!("the engine cannot be reached ({e}); trying again"));
                    unreachable_said = true;
                }
                if cfg!(mobile) {
                    set_status(&inner, "unreachable");
                }
            }
            ClientEvent::Refused => {
                log("the computer refused this device's token: it was removed there");
                #[cfg(mobile)]
                crate::client::removed(&inner);
            }
        }
    }
}

/// Starts the bundled engine and keeps it running until the app quits.
#[cfg(desktop)]
async fn supervise(inner: Arc<Inner>, program: PathBuf) {
    use std::sync::atomic::Ordering;
    inner.supervising.store(true, Ordering::SeqCst);
    let mut starts: Vec<Instant> = Vec::new();
    loop {
        if inner.quitting.load(Ordering::SeqCst) {
            break;
        }
        starts.retain(|t| t.elapsed() < Duration::from_secs(60));
        if starts.len() >= 5 {
            log("the engine stopped five times in a minute; not starting it again");
            break;
        }
        starts.push(Instant::now());
        let mut cmd = Command::new(&program);
        // Round 26 (Sam's 50): no Demo agent in the app; every outside service real.
        cmd.args(["--parent-stdin"])
            .stdin(Stdio::piped())
            .stdout(log_file("engine.log"))
            .stderr(log_file("engine.log"))
            .kill_on_drop(false);
        #[cfg(windows)]
        {
            // No console window, and not in this app's console group.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                log(&format!("could not start the engine {}: {e}", program.display()));
                break;
            }
        };
        let pid = child.id().unwrap_or(0);
        log(&format!("started the bundled engine (pid {pid}) from {}", program.display()));
        let stdin = child.stdin.take();
        let mut quit_rx = inner.quit.subscribe();
        let quit = async move {
            let _ = quit_rx.wait_for(|q| *q).await;
        };
        let alive = stops_answering(inner.clone());
        tokio::select! {
            // Round 16 (recover): an engine that is there but no longer answers is ended, and started again below.
            _ = alive => {
                log(&format!("the engine (pid {pid}) stopped answering; ending it so it starts again"));
                let _ = child.kill().await;
                drop(stdin);
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            status = child.wait() => {
                drop(stdin);
                let code = status.ok().and_then(|s| s.code());
                if inner.quitting.load(Ordering::SeqCst) {
                    break;
                }
                if code == Some(3) {
                    log("another engine holds the data folder; using that one");
                    inner.owned.store(false, Ordering::SeqCst);
                    break;
                }
                log(&format!("the engine (pid {pid}) stopped by itself with {code:?}; starting it again"));
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
            _ = quit => {
                log(&format!("quitting: closing the engine's input (pid {pid}) so it stops cleanly"));
                // Restarting to update: the engine is told first, so the agents it keeps go on (PROTOCOL-2.md,
                // "Agents that outlive a restart") and the new build's engine picks them up.
                if RESTARTING.load(Ordering::SeqCst)
                    && let Some(mut s) = stdin
                {
                    use tokio::io::AsyncWriteExt;
                    let _ = s.write_all(b"restart\n").await;
                    let _ = s.flush().await;
                    drop(s);
                } else {
                    drop(stdin);
                }
                match tokio::time::timeout(Duration::from_secs(10), child.wait()).await {
                    Ok(Ok(s)) => log(&format!("the engine stopped cleanly ({s})")),
                    _ => {
                        log("the engine did not stop in 10 s; ending it");
                        let _ = child.kill().await;
                    }
                }
                break;
            }
        }
    }
    inner.supervising.store(false, Ordering::SeqCst);
    inner.stopped.notify_waiters();
}

/// Leave a local breadcrumb for allocation failures outside Rust's panic hook.
/// Only log thresholds crossed by this process and system commit, never window contents.
#[cfg(windows)]
async fn log_memory_pressure() {
    use windows_sys::Win32::System::{
        ProcessStatus::{GetPerformanceInfo, GetProcessMemoryInfo, PERFORMANCE_INFORMATION, PROCESS_MEMORY_COUNTERS_EX},
        Threading::GetCurrentProcess,
    };
    let mut last = None;
    loop {
        tokio::time::sleep(Duration::from_secs(15)).await;
        let mut system = PERFORMANCE_INFORMATION::default();
        let mut host = PROCESS_MEMORY_COUNTERS_EX::default();
        host.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        // SAFETY: the pseudo-handle is ours, both buffers have the sizes supplied,
        // and PROCESS_MEMORY_COUNTERS_EX begins with PROCESS_MEMORY_COUNTERS.
        let ok = unsafe {
            GetPerformanceInfo(&mut system, size_of::<PERFORMANCE_INFORMATION>() as u32) != 0
                && GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut host).cast(), host.cb) != 0
        };
        if !ok || system.CommitLimit == 0 {
            continue;
        }
        let percent = system.CommitTotal.saturating_mul(100) / system.CommitLimit;
        let private = host.PrivateUsage >> 20;
        let level = (private / 256, percent.saturating_sub(80) / 5);
        if last != Some(level) {
            log(&format!("memory: host private {private} MiB, system commit {percent}%"));
            last = Some(level);
        }
    }
}

/// Round 16 (recover): resolves when the engine this shell started has not answered `engine.ping` three times in a
/// row, 15 s apart, while connected (it answers at once, beside anything else it does: server.rs). A connection that
/// is down is the client's to make again, and counts nothing here.
#[cfg(desktop)]
async fn stops_answering(inner: Arc<Inner>) {
    let mut misses = 0;
    loop {
        tokio::time::sleep(Duration::from_secs(15)).await;
        let client = inner.client.lock().unwrap().clone();
        let Some(c) = client.filter(|c| c.is_connected()) else {
            misses = 0;
            continue;
        };
        match tokio::time::timeout(
            Duration::from_secs(10),
            c.call_value("engine.ping", Value::Object(Default::default())),
        )
        .await
        {
            // Any answer (an older engine's "no method" too), or a connection that dropped meanwhile.
            Ok(_) => misses = 0,
            Err(_) => {
                misses += 1;
                log(&format!("the engine did not answer a ping in 10 s ({misses} of 3)"));
                if misses >= 3 {
                    return;
                }
            }
        }
    }
}

/// A log file in the data folder, appended to (cut when it passes 1 MB at start).
#[cfg(desktop)]
fn log_file(name: &str) -> Stdio {
    let Some(dir) = lumen_proto::data_dir() else { return Stdio::null() };
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(name);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1 << 20) {
        let _ = std::fs::remove_file(&path);
    }
    match std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        Ok(f) => Stdio::from(f),
        Err(_) => Stdio::null(),
    }
}

#[cfg(test)]
mod route_tests {
    use super::route_word;
    use lumen_client::Route;

    #[test]
    fn a_route_in_the_channel_s_words() {
        let d = |a: &str| Some(Route::Direct(a.to_string()));
        assert_eq!(route_word(d("192.168.1.20:47611").as_ref()), Some("network"));
        assert_eq!(route_word(d("workpc.local:47611").as_ref()), Some("network"));
        assert_eq!(route_word(d("100.101.7.9:47611").as_ref()), Some("tailscale"));
        assert_eq!(route_word(d("100.128.0.1:47611").as_ref()), Some("network"));
        assert_eq!(route_word(d("workpc.tail1234.ts.net:47611").as_ref()), Some("tailscale"));
        assert_eq!(route_word(Some(&Route::Relay)), Some("relay"));
        assert_eq!(route_word(Some(&Route::Local)), None);
        assert_eq!(route_word(None), None);
    }
}

#[cfg(all(test, desktop))]
#[tokio::test]
async fn ordered_thread_edits_stop_batching_at_replies_and_thread_changes() {
    use serde_json::json;
    let bridge = Bridge::default();
    let frames = Arc::new(Mutex::new(Vec::<Value>::new()));
    let capture = frames.clone();
    bridge.listen(
        Channel::new(move |body| {
            let InvokeResponseBody::Json(raw) = body else { panic!("expected JSON") };
            capture.lock().unwrap().push(serde_json::from_str(&raw).unwrap());
            Ok(())
        }),
        false,
        false,
    );
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    bridge.inner.threads.track(1, "thread.open", &json!({"id":"t"}));
    tx.send(ClientEvent::Reply{tag:1,reply:Ok(json!({"shell":{"id":"t"},"entries":[{"type":"agent","id":"a","text":"","steps":[]}],"pending":[],"queue":[]}))}).unwrap();
    for seq in 1..=43 {
        if seq == 41 {
            tx.send(ClientEvent::Reply { tag: 2, reply: Ok(json!({})) }).unwrap();
        }
        let event = lumen_proto::Event::from_parts(
            "entry.text",
            json!({"threadId":if seq==43 {"other"} else {"t"},"entryId":"a","append":"😀"}),
        )
        .unwrap();
        tx.send(ClientEvent::Event { seq, event }).unwrap();
    }
    drop(tx);
    forward(bridge.inner, rx, 0).await;
    let got = frames.lock().unwrap();
    assert_eq!(got.len(), 7);
    assert_eq!(got[4]["id"], 2);
    assert_eq!(got[6]["seq"], 43);
    assert!(got[6].get("_thread").is_none());
    let mut rev = &got[0]["ok"]["_thread"]["rev"];
    let mut n = 0;
    for (i, len) in [(1, 16), (2, 16), (3, 8), (5, 2)] {
        let group = got[i].as_array().unwrap();
        assert_eq!(group.len(), len);
        for e in group {
            assert_eq!(e["_thread"]["from"], *rev);
            assert_eq!(e["_thread"]["start"], 2 * n);
            n += 1;
            assert_eq!(e["seq"], n);
            rev = &e["_thread"]["rev"];
        }
    }
}

#[cfg(all(test, desktop))]
#[tokio::test]
async fn a_replaced_client_cannot_start_forwarding_late() {
    let bridge = Bridge::default();
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    tx.send(ClientEvent::Disconnected).unwrap();
    drop(tx);
    bridge.inner.generation.store(2, std::sync::atomic::Ordering::SeqCst);
    forward(bridge.inner.clone(), rx, 1).await;
    assert_eq!(*bridge.inner.status.lock().unwrap(), "connecting");
}

#[test]
fn windows_delivery_receipts_bound_a_stalled_receiver_and_ignore_late_acks() {
    let mut budget = Backlog::default();
    let first = budget.record(20 << 20).unwrap();
    let second = budget.record(13 << 20).unwrap();
    assert!(budget.full());
    budget.acknowledge(second);
    budget.acknowledge(first);
    assert!(!budget.full());
    assert_eq!((budget.frames, budget.bytes), (0, 0));

    let bridge = Bridge::default();
    let frames = Arc::new(Mutex::new(Vec::new()));
    let capture = frames.clone();
    bridge.listen(Channel::new(move |body| {
        if let InvokeResponseBody::Json(raw) = body {
            capture.lock().unwrap().push(raw);
        }
        Ok(())
    }), false, true);
    for _ in 0..4000 {
        say(&bridge.inner, "{}".into());
    }
    let out = frames.lock().unwrap();
    assert_eq!(out.iter().filter(|s| s.as_str() == "{}").count(), 2048);
    assert_eq!(out.last().unwrap(), r#"{"bridgeResync":true}"#);
    assert!(bridge.inner.channel.lock().unwrap().is_none());
}
