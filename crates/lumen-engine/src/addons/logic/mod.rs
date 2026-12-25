//! ADDONS.md §6, §1.3, §1.4: an add-on's logic, run only in the engine (lane logic, round 19).
//!
//! - `sandbox.rs`: a sealed QuickJS session per call (§1.3).
//! - `host.rs`: the host calls `lumen.*`, each judged against the add-on's grants at the moment it is made (§1.5).
//! - `command.rs`: `lumen.run`, under the agents' own access rules, asking her with the request card (§1.4).
//! - `hooks.rs`: hooks, badges, usage meters, schedules and notify-actions: what starts a session.
//! - `tools.rs`: the `tools` part, through Lumen's MCP bridge to agents and bots.
//! - `store.rs`: what this lane needs from lane core (§9), as a trait with a stand-in.

pub mod command;
pub mod hooks;
pub mod host;
pub mod sandbox;
pub mod store;
pub mod tools;

#[cfg(test)]
mod tests;

use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
    time::Duration,
};

use lumen_proto::*;
use serde_json::{Value, json};

use crate::engine::{ApiError, ApiResult, Engine};
use store::{Addon, Core, Store};

/// How long a session may last, host waits included, by what started it.
pub const WALL_SCREEN: Duration = Duration::from_secs(120);
pub const WALL_POLL: Duration = Duration::from_secs(20);
pub const WALL_TOOL: Duration = Duration::from_secs(600);
pub const WALL_HOOK: Duration = Duration::from_secs(1_800);
/// The lines an add-on's log keeps.
const LOG_LINES: usize = 200;

/// What started a call, which the host calls are judged in.
#[derive(Debug, Clone, PartialEq)]
pub enum Purpose {
    /// `addon.call` from one of its screens (a pane, a card, a command, a notification's key).
    Screen,
    /// A hook, a schedule, a notify-action's `when`.
    Hook,
    /// A badge's or a usage meter's poll.
    Poll,
    /// An agent's or a bot's tool call, at the caller's level.
    Tool { level: Access, bot: bool },
}

/// A call's context: why it runs, and the thread and project it is about, if any.
#[derive(Debug, Clone)]
pub struct CallCtx {
    pub purpose: Purpose,
    pub thread_id: Option<Id>,
    pub project_id: Option<Id>,
}

/// A command waiting on her answer, with no run of the thread's to hold it (`command.rs`).
pub(crate) struct AskRt {
    pub thread_id: Id,
    pub pending: RequestPending,
    pub reply: tokio::sync::oneshot::Sender<bool>,
    /// The thread's attention before, put back when the ask goes (a thread with no run).
    pub before: Option<Attention>,
}

/// Lane logic's state, in the engine's state.
#[derive(Default)]
pub(crate) struct LogicSt {
    pub store: Option<Arc<dyn Store>>,
    pub core: Option<Arc<dyn Core>>,
    pub asks: HashMap<Id, AskRt>,
    /// When each add-on's hooks last ran (§1.9: 10 a minute).
    pub hook_runs: HashMap<String, VecDeque<Time>>,
    /// When each add-on last notified her (30 an hour).
    pub notes: HashMap<String, VecDeque<Time>>,
    /// `lumen.log`'s lines, per add-on.
    pub logs: HashMap<String, VecDeque<String>>,
    /// The badges last sent, so an unchanged one is not sent again: (add-on, part, thread) → (text, tone).
    pub badges: HashMap<(String, String, Id), Value>,
    /// What each thread was last seen doing, for `turn.finished` and `turn.failed`.
    pub runs: HashMap<Id, RunState>,
    /// The `tools` parts' tools, per add-on, as its `tools()` listed them for its files' hash.
    pub tools: HashMap<String, (String, Vec<tools::AddonTool>)>,
    /// Where `hooks::seen` sends what it saw.
    pub seen_tx: Option<tokio::sync::mpsc::UnboundedSender<hooks::Seen>>,
    /// Anything listens for engine events (a hook or a notify-action is active): idle costs nothing without.
    pub listening: bool,
    /// The pollers and the schedule's minute, ended and started again when the list changes.
    pub tasks: Vec<tokio::task::JoinHandle<()>>,
    /// Manual refresh wakes only the existing active usage pollers.
    pub usage_refresh: Option<tokio::sync::watch::Sender<()>>,
    /// Round 26 (lane boat): where `boat::seen` hands a step that names boat (`addons/boat/mod.rs`).
    pub boat_tx: Option<tokio::sync::mpsc::UnboundedSender<crate::addons::boat::Ask>>,
}

impl LogicSt {
    pub fn log(&mut self, addon: &str, line: &str) {
        let v = self.logs.entry(addon.to_string()).or_default();
        v.push_back(crate::util::cap_chars(line, 500));
        while v.len() > LOG_LINES {
            v.pop_front();
        }
    }
}

impl Engine {
    /// The merge's join (ADDONS.md §9): lane core's store and methods. Until it is called nothing of an add-on runs.
    /// Starts the pollers, the schedules' minute and the tools' lists, and keeps them in step with the store.
    pub fn addon_logic_join(self: &Arc<Self>, store: Arc<dyn Store>, core: Arc<dyn Core>) {
        let mut changes = store.subscribe();
        {
            let mut st = self.lock();
            st.addon_logic.store = Some(store);
            st.addon_logic.core = Some(core);
        }
        self.addon_hooks_listen();
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            if let Some(e) = weak.upgrade() {
                e.addon_list_changed().await;
            }
            loop {
                match changes.recv().await {
                    Ok(()) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(_) => return,
                }
                let Some(e) = weak.upgrade() else { return };
                e.addon_list_changed().await;
            }
        });
    }

    pub(crate) fn addon_store(&self) -> Option<(Arc<dyn Store>, Arc<dyn Core>)> {
        let st = self.lock();
        Some((st.addon_logic.store.clone()?, st.addon_logic.core.clone()?))
    }

    /// An add-on's log (its `lumen.log` lines and every call that failed), newest last: for its page.
    pub fn addon_log(&self, id: &str) -> Vec<String> {
        self.lock().addon_logic.logs.get(id).map(|v| v.iter().cloned().collect()).unwrap_or_default()
    }

    /// The list or a grant changed: the tools' lists, the pollers and the hooks are made again.
    async fn addon_list_changed(self: &Arc<Self>) {
        self.addon_tools_refresh().await;
        self.addon_pollers_restart();
    }

    /// Whether an add-on's logic may run at all: it is on and has logic, and (§1.7) one imported has a logic part she
    /// made active by granting it something.
    pub(crate) fn logic_may_run(store: &dyn Store, a: &Addon) -> bool {
        if !a.enabled || a.logic.is_none() {
            return false;
        }
        if a.origin == "imported" {
            return a.parts.iter().any(|p| p.handler.is_some() && store.active(&a.id, &p.id));
        }
        true
    }

    /// Runs calls in one session of an add-on's logic, each with its own context; failures go to its log.
    pub(crate) async fn addon_session(
        self: &Arc<Self>,
        id: &str,
        calls: Vec<(sandbox::Call, CallCtx)>,
        wall: Duration,
    ) -> Vec<Result<Value, sandbox::Fail>> {
        let n = calls.len();
        if let Some(project) = self.addons.project_scope(id) {
            let st = self.lock();
            if calls.iter().any(|(_,ctx)| ctx.thread_id.as_ref().and_then(|t|st.threads.get(t))
                .and_then(|t|t.rec.shell.project_id.as_ref()).or(ctx.project_id.as_ref())!=Some(&project)){
                return vec![Err(sandbox::Fail::Stopped); n];
            }
        }
        let Some((store, _)) = self.addon_store() else { return vec![Err(sandbox::Fail::Stopped); n] };
        let Some(a) = store.get(id) else { return vec![Err(sandbox::Fail::Stopped); n] };
        if !Self::logic_may_run(store.as_ref(), &a) {
            return vec![Err(sandbox::Fail::Stopped); n];
        }
        let files = store.files(id);
        let Some(src) = a.logic.as_ref().and_then(|p| files.get(p)).and_then(|b| String::from_utf8(b.clone()).ok())
        else {
            return vec![Err(sandbox::Fail::Load("its logic file is missing or isn't text".into())); n];
        };
        let (calls, ctxs): (Vec<_>, Vec<_>) = calls.into_iter().unzip();
        let names: Vec<String> = calls.iter().map(|c| c.handler.clone()).collect();
        let host = Arc::new(host::EngineHost { engine: Arc::downgrade(self), addon: a, ctxs });
        let out = sandbox::run(src.into(), calls, host, wall).await;
        let mut st = self.lock();
        for (r, name) in out.iter().zip(names) {
            if let Err(f) = r {
                st.addon_logic.log(id, &format!("{name}: {}", f.words()));
            }
        }
        out
    }

    /// `addon.call {id, handler, args}` (ADDONS.md §4): a screen asks its own logic. A guest never reaches it
    /// (`set/door.rs` lets a guest only what it lists).
    pub(crate) async fn addon_call(self: &Arc<Self>, p: Value) -> ApiResult<Value> {
        let id = p.get("id").and_then(Value::as_str).ok_or_else(|| ApiError::bad("id"))?.to_string();
        let handler = p.get("handler").and_then(Value::as_str).ok_or_else(|| ApiError::bad("handler"))?.to_string();
        if !sandbox::handler_name_ok(&handler) {
            return Err(ApiError::bad("handler: a plain name"));
        }
        let args = p.get("args").cloned().unwrap_or(json!({}));
        let Some((store, _)) = self.addon_store() else { return Err(ApiError::not_found("no such add-on")) };
        let a = store.get(&id).ok_or_else(|| ApiError::not_found("no such add-on"))?;
        if !Self::logic_may_run(store.as_ref(), &a) {
            return Err(ApiError::conflict("this add-on's logic isn't allowed to run"));
        }
        // A `tools` handler is an agent's, never a screen's.
        if a.parts.iter().any(|pt| pt.kind == "tools" && pt.handler.as_deref() == Some(handler.as_str()))
            || matches!(handler.as_str(), "tools" | "tool")
        {
            return Err(ApiError::bad("handler: that one is for agents"));
        }
        // A notify-action's key on a notice (lane phone): `{part, when, from: "notice", threadId?}` runs only the
        // handler that part of this add-on names, while the part is active.
        let mut args = args;
        if args.get("from").and_then(Value::as_str) == Some("notice") {
            let pid = args.get("part").and_then(Value::as_str).unwrap_or("");
            let named = a.part(pid).filter(|pt| pt.kind == "notify-action").and_then(|pt| pt.handler.as_deref());
            if named != Some(handler.as_str()) || !store.active(&id, pid) {
                return Err(ApiError::bad("handler: not the one that notify-action names"));
            }
        }
        // A thread reaches its logic only where it was granted threads (§1.5).
        if !store.granted(&id).reads_threads()
            && let Some(o) = args.as_object_mut()
        {
            o.remove("threadId");
        }
        let thread_id = args.get("threadId").and_then(Value::as_str).map(str::to_string);
        let project_id =
            thread_id.as_ref().and_then(|t| self.lock().threads.get(t).and_then(|t| t.rec.shell.project_id.clone()));
        let ctx = CallCtx { purpose: Purpose::Screen, thread_id, project_id };
        let ev = json!({"when": "call", "at": crate::util::now_ms()});
        let call = sandbox::Call { handler, event: ev, args };
        match self.addon_session(&id, vec![(call, ctx)], WALL_SCREEN).await.remove(0) {
            Ok(v) => Ok(json!({ "value": v })),
            Err(f) => Err(ApiError::conflict(f.words())),
        }
    }
}
