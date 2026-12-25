//! Round 18, lane warm: an ACP agent's process kept running between a thread's turns, so the next message goes
//! straight to `session/prompt` in the session the agent already holds (ACP is made for many prompts in one
//! session). Only where nothing changes for her but speed (docs/reports/R18-WARM.md):
//!
//! - a thread's own run (never a bot's job, a side chat or a second opinion), of an agent spoken to over ACP
//!   (Antigravity's `agy acp`, Devin, her own ACP agents), whose `initialize` said `loadSession` (so a fresh start
//!   would continue the very same session), on a computer where no keeper holds the run (keep.rs; a Mac and Linux
//!   keep every agent so it outlives a restart, and that stays as it is);
//! - only after a turn that ended cleanly (`end_turn`), at the level it began at, with nothing of hers still asked;
//! - kept only while everything that went into starting it is the same: the agent, its program file (size and time),
//!   its arguments and environment values, the folder, the access level, model and effort, her MCP servers, whether
//!   Lumen's tools are on, and the session the thread carries. Any change, and fork, undo, edit-and-resend, retry or
//!   delete, ends it and the next turn starts fresh, as before.
//!
//! A kept process is asked `_lumen/ping` (an ACP extension request: an agent answers one it doesn't know with
//! "method not found", which is all that is wanted) when it is kept and again before it is used; one that doesn't
//! answer, dies, or asks anything while idle is ended, and the turn starts fresh without her seeing it. Idle ones end
//! after [`IDLE`]; at most [`MOST`] are kept (the oldest idle ends first); all end when the engine stops. An idle
//! process is ended the way a turn's agent is ended today: its input closed, a few seconds to go by itself (what it
//! left running, a dev server, goes on as before), then its whole tree.

use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use lumen_proto::Access;
use serde_json::{Value, json};
use tokio::sync::{mpsc, oneshot};

use crate::{agents::child::AgentChild, tools::ThreadTools};

/// An idle process is ended after this long.
pub const IDLE: Duration = Duration::from_secs(10 * 60);
/// At most this many idle processes are kept.
pub const MOST: usize = 6;
/// How long a kept process has to answer the ping when it is kept, and before it is used.
const PING_KEPT: Duration = Duration::from_secs(5);
pub const PING_USE: Duration = Duration::from_secs(3);
/// How long an ending process has to go by itself before its tree is ended (today's end of a turn: 5 s).
const GRACE: Duration = Duration::from_secs(5);

/// What an ACP session kept with its process needs for its next prompt.
#[derive(Debug, Clone)]
pub struct AcpState {
    pub session: String,
    /// The next JSON-RPC id the engine sends (ids go on across turns).
    pub next_id: u64,
    pub modes: Vec<String>,
    pub mode_option: Option<String>,
    /// `initialize` said `promptCapabilities.image`.
    pub images: bool,
}

/// A process kept between turns, and Lumen's tools' address it was given.
pub struct Parked {
    pub child: AgentChild,
    pub acp: AcpState,
    pub tools: Option<Arc<ThreadTools>>,
}

/// What a run that may keep its process carries (`RunCtx::warm`).
#[derive(Clone)]
pub struct WarmRun {
    pub pool: Arc<Warm>,
    pub run: u64,
    /// Lumen's tools for this run (its address is in `RunCtx::thread_tools`), kept alive with a kept process.
    pub tools: Option<Arc<ThreadTools>>,
    /// Lumen's tools are on for the thread.
    pub tools_on: bool,
}

/// Everything that went into starting a process, as one number: a kept process is used only while it is the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key(u64);

#[allow(clippy::too_many_arguments)]
pub fn key(
    agent_id: &str,
    program: &Path,
    args: &[String],
    env: &[(String, Option<String>)],
    cwd: &Path,
    access: Access,
    model: Option<&str>,
    effort: Option<&str>,
    servers: &[crate::tools::servers::Given],
    tools: (bool, bool),
) -> Key {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    agent_id.hash(&mut h);
    program.hash(&mut h);
    // The program file itself: an update (a new file, or the same one rewritten) changes its size or time.
    match std::fs::metadata(program) {
        Ok(m) => {
            m.len().hash(&mut h);
            m.modified().ok().hash(&mut h);
        }
        Err(_) => "missing".hash(&mut h),
    }
    args.hash(&mut h);
    let mut env = env.to_vec();
    env.sort();
    env.hash(&mut h);
    cwd.hash(&mut h);
    format!("{access:?}").hash(&mut h);
    model.hash(&mut h);
    effort.hash(&mut h);
    format!("{servers:?}").hash(&mut h);
    tools.hash(&mut h);
    Key(h.finish())
}

enum Ctl {
    /// Give the process back to a run.
    Take(oneshot::Sender<Parked>),
    /// End it; the guard (a run alive, for a shutdown to wait on) goes when it has ended.
    End(Option<Box<dyn Send>>),
}

struct Slot {
    key: Key,
    session: String,
    since: Instant,
    serial: u64,
    ctl: mpsc::UnboundedSender<Ctl>,
}

/// The kept processes, by thread.
pub struct Warm {
    slots: Mutex<HashMap<String, Slot>>,
    // A slot disappears as soon as it is evicted. Its process can still own the
    // session until idle() actually returns, including on an invalidated ping.
    idle_tasks: Mutex<HashMap<String, (u64, oneshot::Receiver<()>)>>,
    idle: Duration,
    closing: AtomicBool,
    serial: AtomicU64,
    /// Kept processes taken and used (tests read it).
    pub used: AtomicU64,
}

impl Warm {
    pub fn new(idle: Duration) -> Arc<Warm> {
        Arc::new(Warm {
            slots: Mutex::new(HashMap::new()),
            idle_tasks: Mutex::new(HashMap::new()),
            idle,
            closing: AtomicBool::new(false),
            serial: AtomicU64::new(0),
            used: AtomicU64::new(0),
        })
    }

    /// How many are kept now.
    pub fn count(&self) -> usize {
        self.slots.lock().unwrap().len()
    }

    /// Whether a process is kept for the thread.
    pub fn holds(&self, tid: &str) -> bool {
        self.slots.lock().unwrap().contains_key(tid)
    }

    /// The thread's kept process, when it was started from the same `key` and holds `session`: taken out of the pool
    /// for this run. One started differently is ended.
    pub async fn take(&self, tid: &str, key: Key, session: Option<&str>) -> Option<Parked> {
        let slot = self.slots.lock().unwrap().remove(tid)?;
        if slot.key != key || session != Some(slot.session.as_str()) {
            let _ = slot.ctl.send(Ctl::End(None));
            return None;
        }
        let (tx, rx) = oneshot::channel();
        slot.ctl.send(Ctl::Take(tx)).ok()?;
        let parked = tokio::time::timeout(Duration::from_secs(2), rx).await.ok()?.ok()?;
        self.used.fetch_add(1, Ordering::SeqCst);
        Some(parked)
    }

    /// Ends the thread's kept process, if there is one (its agent, folder, level or session changed, or the thread
    /// was forked, undone, edited, retried or deleted).
    pub fn end(&self, tid: &str) {
        if let Some(slot) = self.slots.lock().unwrap().remove(tid) {
            let _ = slot.ctl.send(Ctl::End(None));
        }
    }

    /// Ends every kept process (the engine stops); `guard` makes one guard per process, dropped when it has ended.
    pub fn end_all(&self, guard: impl Fn() -> Box<dyn Send>) {
        self.closing.store(true, Ordering::SeqCst);
        let all: Vec<Slot> = self.slots.lock().unwrap().drain().map(|(_, s)| s).collect();
        for s in all {
            let _ = s.ctl.send(Ctl::End(Some(guard())));
        }
    }

    /// Keeps a process for the thread's next turn. It is asked the ping first, in its own task, and ended there when
    /// it doesn't answer; the oldest idle one is ended when more than [`MOST`] are kept.
    pub fn keep(self: &Arc<Self>, tid: &str, key: Key, parked: Parked) {
        if self.closing.load(Ordering::SeqCst) {
            tokio::spawn(end_child(parked.child, None));
            return;
        }
        let serial = self.serial.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::unbounded_channel();
        let slot = Slot { key, session: parked.acp.session.clone(), since: Instant::now(), serial, ctl: tx };
        let over = {
            let mut slots = self.slots.lock().unwrap();
            if let Some(old) = slots.insert(tid.to_string(), slot) {
                let _ = old.ctl.send(Ctl::End(None));
            }
            let mut over = Vec::new();
            while slots.len() > MOST {
                let oldest = slots.iter().min_by_key(|(_, s)| s.since).map(|(k, _)| k.clone()).unwrap();
                over.extend(slots.remove(&oldest));
            }
            over
        };
        for s in over {
            let _ = s.ctl.send(Ctl::End(None));
        }
        let (done, wait) = oneshot::channel();
        self.idle_tasks.lock().unwrap().insert(tid.to_string(), (serial, wait));
        let (pool, tid) = (self.clone(), tid.to_string());
        tokio::spawn(async move {
            idle(pool.clone(), tid.clone(), serial, parked, rx).await;
            let _ = done.send(());
            let mut tasks = pool.idle_tasks.lock().unwrap();
            if tasks.get(&tid).is_some_and(|(id, _)| *id == serial) {
                tasks.remove(&tid);
            }
        });
    }

    /// Before a cold start, wait for any previous idle session to be released.
    pub(crate) async fn end_and_wait(&self, tid: &str) {
        self.end(tid);
        let task = self.idle_tasks.lock().unwrap().remove(tid);
        if let Some((_, wait)) = task {
            let _ = wait.await;
        }
    }

    fn forget(&self, tid: &str, serial: u64) {
        let mut slots = self.slots.lock().unwrap();
        if slots.get(tid).is_some_and(|s| s.serial == serial) {
            slots.remove(tid);
        }
    }
}

/// The ping, as the engine sends it.
pub fn ping(id: u64) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": "_lumen/ping", "params": {}}).to_string()
}

/// What an idle process's line is: the answer to the ping `id`, something to let go (a notification, an answer to
/// something else), or a request (it asks something of a turn that has ended: it is not kept).
pub enum Heard {
    Ping,
    Other,
    Asks,
}

pub fn heard(line: &str, ping_id: Option<u64>) -> Heard {
    let Ok(m) = serde_json::from_str::<Value>(line) else { return Heard::Other };
    let has_id = m.get("id").is_some_and(|i| !i.is_null());
    match (m["method"].as_str(), has_id) {
        (Some(_), true) => Heard::Asks,
        (None, true) if ping_id.is_some() && m["id"].as_u64() == ping_id => Heard::Ping,
        _ => Heard::Other,
    }
}

/// Sends the ping and waits for its answer, letting other lines go: `false` when the process ended, asked
/// something, or didn't answer in `limit`.
pub async fn answers_ping(child: &mut AgentChild, acp: &mut AcpState, limit: Duration) -> bool {
    let id = acp.next_id;
    acp.next_id += 1;
    child.send(ping(id));
    let deadline = tokio::time::Instant::now() + limit;
    loop {
        tokio::select! {
            line = child.next_line() => match line {
                None => return false,
                Some(l) => match heard(&l, Some(id)) {
                    Heard::Ping => return true,
                    Heard::Asks => return false,
                    Heard::Other => {}
                },
            },
            _ = tokio::time::sleep_until(deadline) => return false,
        }
    }
}

/// An idle process: pinged once, then watched until a run takes it, it is ended, it ends by itself, or it has been
/// idle for the pool's limit.
async fn idle(pool: Arc<Warm>, tid: String, serial: u64, mut parked: Parked, mut ctl: mpsc::UnboundedReceiver<Ctl>) {
    let id = parked.acp.next_id;
    parked.acp.next_id += 1;
    parked.child.send(ping(id));
    let mut ping_by = Some(tokio::time::Instant::now() + PING_KEPT);
    let until = tokio::time::Instant::now() + pool.idle;
    let reason;
    let mut guard: Option<Box<dyn Send>> = None;
    loop {
        tokio::select! {
            line = parked.child.next_line() => match line {
                None => { reason = "it ended"; break; }
                Some(l) => match heard(&l, ping_by.map(|_| id)) {
                    Heard::Ping => ping_by = None,
                    Heard::Asks => { reason = "it asked something between turns"; break; }
                    Heard::Other => {}
                },
            },
            c = ctl.recv() => match c {
                Some(Ctl::Take(tx)) => {
                    // The run asks its own ping; this one's answer, if it comes now, is let go there.
                    match tx.send(parked) {
                        Ok(()) => return,
                        Err(p) => { parked = p; reason = "the run that took it went"; break; }
                    }
                }
                Some(Ctl::End(g)) => { guard = g; reason = "ended"; break; }
                None => { reason = "ended"; break; }
            },
            _ = async { tokio::time::sleep_until(ping_by.unwrap()).await }, if ping_by.is_some() => {
                reason = "it didn't answer the ping";
                break;
            }
            _ = tokio::time::sleep_until(until) => { reason = "idle"; break; }
        }
    }
    pool.forget(&tid, serial);
    if reason != "ended" && reason != "idle" {
        eprintln!("lumen-engine: a kept agent for {tid} was let go: {reason}");
    }
    end_child(parked.child, guard).await;
    drop(parked.tools);
}

/// Ends a kept process as a turn's agent is ended today: its input closed, [`GRACE`] to go by itself, then its tree.
async fn end_child(mut child: AgentChild, guard: Option<Box<dyn Send>>) {
    child.stop_gently(GRACE).await;
    drop(child);
    drop(guard);
}

/// The agents whose drivers speak ACP and may keep their process: Antigravity (its `agy acp` route; its `agy -p`
/// route never keeps one), Devin, and her own ACP agents.
pub fn speaks_acp(agent_id: &str) -> bool {
    matches!(lumen_proto::base_of(agent_id), "antigravity" | "devin") || agent_id.starts_with("acp:")
}

impl crate::engine::Engine {
    /// Every kept process ends (the engine stops); a shutdown waits for them as for runs (`runs_ended`).
    pub(crate) fn end_warm(self: &Arc<Self>) {
        let me = self.clone();
        self.warm.end_all(move || Box::new(me.run_alive()) as Box<dyn Send>);
    }
}

/// The calls that end a thread's kept process (the thread is their `id`): fork, undo, edit-and-resend, retry, delete.
pub fn ends_kept(method: &str) -> bool {
    use lumen_proto::*;
    [
        ThreadFork::NAME,
        ThreadEditResend::NAME,
        ThreadRetryWith::NAME,
        ThreadRetry::NAME,
        ThreadUndo::NAME,
        ThreadUndoTurn::NAME,
        ThreadRestoreUndo::NAME,
        ThreadDelete::NAME,
    ]
    .contains(&method)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every part of how a process was started changes its key (the folder, which no call changes in place, too).
    #[test]
    fn every_part_of_the_start_is_in_the_key() {
        let dir = std::env::temp_dir().join(format!("lumen-warm-key-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let prog = dir.join("agent");
        std::fs::write(&prog, b"one").unwrap();
        let server = |n: &str| crate::tools::servers::Given {
            name: n.into(),
            transport: lumen_proto::McpTransport::Stdio,
            command: Some("s".into()),
            args: vec![],
            url: None,
            env: vec![],
            headers: vec![],
        };
        let base = || {
            (
                "acp:a".to_string(),
                vec!["acp".to_string()],
                vec![("A".to_string(), Some("1".to_string()))],
                dir.join("work"),
                Access::AcceptEdits,
                Some("m".to_string()),
                Some("high".to_string()),
                vec![server("x")],
                (true, true),
            )
        };
        let k = |b: &(String, Vec<String>, Vec<(String, Option<String>)>, std::path::PathBuf, Access, Option<String>, Option<String>, Vec<crate::tools::servers::Given>, (bool, bool))| {
            key(&b.0, &prog, &b.1, &b.2, &b.3, b.4, b.5.as_deref(), b.6.as_deref(), &b.7, b.8)
        };
        let k0 = k(&base());
        assert_eq!(k0, k(&base()), "the same start, the same key");
        let mut changed: Vec<Key> = vec![];
        let mut b = base();
        b.0 = "acp:b".into();
        changed.push(k(&b));
        let mut b = base();
        b.1.push("--x".into());
        changed.push(k(&b));
        let mut b = base();
        b.2[0].1 = Some("2".into());
        changed.push(k(&b));
        let mut b = base();
        b.3 = dir.join("elsewhere");
        changed.push(k(&b));
        let mut b = base();
        b.4 = Access::Auto;
        changed.push(k(&b));
        let mut b = base();
        b.5 = Some("n".into());
        changed.push(k(&b));
        let mut b = base();
        b.6 = None;
        changed.push(k(&b));
        let mut b = base();
        b.7 = vec![server("y")];
        changed.push(k(&b));
        let mut b = base();
        b.8 = (true, false);
        changed.push(k(&b));
        for (i, c) in changed.iter().enumerate() {
            assert_ne!(*c, k0, "part {i} changes the key");
        }
        // The program updated: a new file in its place.
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&prog, b"two!").unwrap();
        assert_ne!(k(&base()), k0, "an updated program changes the key");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_an_idle_line_is() {
        assert!(matches!(heard(r#"{"jsonrpc":"2.0","id":4,"result":{}}"#, Some(4)), Heard::Ping));
        assert!(matches!(heard(r#"{"jsonrpc":"2.0","id":4,"error":{"code":-32601,"message":"Method not found"}}"#, Some(4)), Heard::Ping));
        assert!(matches!(heard(r#"{"jsonrpc":"2.0","id":3,"result":{}}"#, Some(4)), Heard::Other));
        assert!(matches!(heard(r#"{"jsonrpc":"2.0","method":"session/update","params":{}}"#, Some(4)), Heard::Other));
        assert!(matches!(heard(r#"{"jsonrpc":"2.0","id":9,"method":"session/request_permission","params":{}}"#, None), Heard::Asks));
        assert!(matches!(heard("not json", None), Heard::Other));
    }
}
