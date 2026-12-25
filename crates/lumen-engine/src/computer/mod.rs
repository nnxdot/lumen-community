//! r27-computer (item 76, `docs/COMPUTER.md`): using the computer, as one of Lumen's own tools.
//!
//! Every agent and every bot reaches it the same way, through Lumen's own tool server (`tools/`, the `screen_*`
//! tools): every agent today and any added later, Lumen's bots and channel bots, the helpers a thread starts, and
//! threads started here from another computer (reach), all under this computer's own switch. Nothing is set up per
//! agent. Each call runs at its caller's own level (`guard.rs`), lowered only where she says so, and asks her on a
//! request card (`tool: computer`) where that level asks. Cua Driver does the seeing and the clicking (`driver.rs`),
//! started on demand and stopped at once by Stop (`computer.stop`).

pub mod driver;
pub mod guard;
mod perms;
mod screen;

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    tools::Caller,
    util::now_ms,
};

/// What this computer keeps of computer use, in `computer-use.json` beside its database.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Kept {
    #[serde(rename = "use", default)]
    use_: ComputerUse,
    #[serde(default)]
    overrides: Vec<ComputerOverride>,
}

/// A window as the driver last listed it.
#[derive(Debug, Clone)]
pub(crate) struct Win {
    pub pid: u64,
    pub app: String,
    pub bundle: Option<String>,
    pub title: String,
    pub bounds: Option<ComputerBounds>,
}

/// An element of the last look at a window.
#[derive(Debug, Clone)]
pub(crate) struct Elem {
    pub window: u64,
    pub label: String,
    pub password: bool,
}

/// What the engine holds while it runs.
#[derive(Default)]
pub(crate) struct ComputerSt {
    loaded: bool,
    kept: Kept,
    pub driver: Option<Arc<driver::Driver>>,
    /// Allowed once: (thread, run, app).
    pub run_grants: HashSet<(Id, u64, String)>,
    /// Allowed for the thread: (thread, app).
    pub thread_grants: HashSet<(Id, String)>,
    /// Allowed on an ask for more: (thread, run, app), run 0 for the whole thread.
    pub more_grants: HashSet<(Id, u64, String)>,
    /// What she picked on a request, taken by the call that asked: (thread, app).
    pub picked: HashMap<(Id, String), Scope>,
    /// Who uses the computer now, by thread, with the run.
    pub live: Vec<(u64, ComputerLive)>,
    pub windows: HashMap<u64, Win>,
    pub elements: HashMap<String, Elem>,
    /// Counted up by every Stop: a call that began before it is not carried on.
    pub stops: u64,
    /// r29-computer (item 126): the window each thread's live use is in (window id, process), for the ring to follow.
    pub follow: HashMap<Id, (u64, u64)>,
    /// r29-computer: a watch runs while anything is live (`computer_watch`).
    pub watching: bool,
    /// r29-computer (item 128): the last use in each thread that has ended, newest last.
    pub done: Vec<ComputerLive>,
}

impl ComputerSt {
    pub(crate) fn kept_bot_override(&self, bot: &str) -> Option<&ComputerOverride> {
        self.kept.overrides.iter().find(|o| o.bot_id.as_deref() == Some(bot))
    }
}

/// r29-computer: how often the watch looks while something is live: whether its turn has ended, and where its window
/// is now.
const WATCH_MS: u64 = 500;

/// An app's key in the grants: its name, any case.
pub(crate) fn app_key(app: &str) -> String {
    app.trim().to_lowercase()
}

/// A computer request's line in her lists, after "Asks to use" ("Safari on MacBook Air").
pub(crate) fn row_line(c: &ComputerAsk) -> String {
    format!("{} on {}", c.app, c.computer)
}

/// Called as she answers a computer request (`run.rs` `pending_answer_now`), under the lock: what she picked is kept
/// for the call that asked; "Always for the app" goes into her settings at once.
pub(crate) fn answered(engine: &Engine, st: &mut State, tid: &str, ask: &ComputerAsk, allowed: bool, scope: Option<Scope>) {
    if !allowed {
        return;
    }
    let scope = scope.unwrap_or(Scope::Once);
    let app = app_key(&ask.app);
    st.computer.picked.insert((tid.to_string(), app.clone()), scope);
    match scope {
        Scope::Thread => {
            st.computer.thread_grants.insert((tid.to_string(), app));
        }
        Scope::Computer => {
            engine.computer_load(st);
            if !st.computer.kept.use_.always_apps.iter().any(|a| app_key(a) == app) {
                st.computer.kept.use_.always_apps.push(ask.app.trim().to_string());
            }
            engine.computer_save(st);
            engine.computer_emit(st);
        }
        _ => {}
    }
}

fn params<T: serde::de::DeserializeOwned>(v: Value) -> ApiResult<T> {
    let v = if v.is_null() { Value::Object(Default::default()) } else { v };
    serde_json::from_value(v).map_err(|e| ApiError::bad(e.to_string()))
}

fn ok<T: Serialize>(v: T) -> ApiResult<Value> {
    Ok(serde_json::to_value(v).expect("reply serializes"))
}

/// The most never-apps and always-apps she may keep, and the longest name.
const APPS_MOST: usize = 100;
const APP_NAME_MOST: usize = 120;

impl Engine {
    fn computer_file(&self) -> std::path::PathBuf {
        self.home.join("computer-use.json")
    }

    /// Reads what this computer keeps, the first time it is needed.
    pub(crate) fn computer_load(&self, st: &mut State) {
        if st.computer.loaded {
            return;
        }
        st.computer.loaded = true;
        if let Ok(text) = std::fs::read_to_string(self.computer_file())
            && let Ok(k) = serde_json::from_str::<Kept>(&text)
        {
            st.computer.kept = k;
        }
    }

    fn computer_save(&self, st: &State) {
        let path = self.computer_file();
        let tmp = path.with_extension("json.tmp");
        if let Ok(text) = serde_json::to_string_pretty(&st.computer.kept)
            && std::fs::write(&tmp, text).is_ok()
        {
            let _ = std::fs::rename(&tmp, &path);
        }
    }

    /// Her settings for computer use on this computer.
    pub(crate) fn computer_use(&self, st: &mut State) -> ComputerUse {
        self.computer_load(st);
        st.computer.kept.use_.clone()
    }

    /// What she set for a caller's thread or bot, if anything.
    pub(crate) fn computer_override(&self, st: &mut State, caller: &Caller) -> Option<ComputerOverride> {
        self.computer_load(st);
        let (tid, bot) = match &caller.who {
            crate::tools::Who::Thread { tid } => (Some(tid.as_str()), None),
            crate::tools::Who::Bot { id, .. } => (None, Some(id.as_str())),
        };
        st.computer
            .kept
            .overrides
            .iter()
            .find(|o| (tid.is_some() && o.thread_id.as_deref() == tid) || (bot.is_some() && o.bot_id.as_deref() == bot))
            .cloned()
    }

    /// Everything a device shows; live cards whose run has ended are dropped first.
    pub(crate) fn computer_state(&self, st: &mut State) -> ComputerState {
        self.computer_load(st);
        self.computer_prune(st);
        let driver = st.computer.driver.as_ref();
        ComputerState {
            use_: st.computer.kept.use_.clone(),
            perms: perms::read(),
            driver: ComputerDriver {
                present: driver::path().is_some(),
                version: driver.and_then(|d| d.version.clone()),
                running: driver.is_some_and(|d| d.running()),
                limit: perms::limit(),
            },
            overrides: st.computer.kept.overrides.clone(),
            live: st.computer.live.iter().map(|(_, l)| l.clone()).collect(),
            done: st.computer.done.clone(),
        }
    }

    /// r29-computer (item 128): uses that have ended settle into their done state: when, and no step still going. The
    /// newest of each thread is kept for its card; the ring stops following them.
    fn computer_end(st: &mut State, ended: Vec<ComputerLive>) {
        let now = now_ms();
        for mut l in ended {
            l.ended_at = Some(now);
            for s in &mut l.steps {
                if s.state == ComputerStepState::Now {
                    s.state = ComputerStepState::Done;
                }
            }
            if !st.computer.live.iter().any(|(_, x)| x.thread_id == l.thread_id) {
                st.computer.follow.remove(&l.thread_id);
            }
            st.computer.done.retain(|d| d.thread_id != l.thread_id);
            st.computer.done.push(l);
        }
        let over = st.computer.done.len().saturating_sub(COMPUTER_DONE);
        st.computer.done.drain(..over);
    }

    /// Drops the live cards of runs that have ended. True when one was dropped.
    fn computer_prune(&self, st: &mut State) -> bool {
        let before = st.computer.live.len();
        let alive: Vec<bool> = st
            .computer
            .live
            .iter()
            .map(|(run, l)| st.threads.get(&l.thread_id).and_then(|t| t.run.as_ref()).is_some_and(|r| r.id == *run))
            .collect();
        let mut ended = Vec::new();
        let mut i = 0;
        st.computer.live.retain(|(_, l)| {
            i += 1;
            if !alive[i - 1] {
                ended.push(l.clone());
            }
            alive[i - 1]
        });
        Self::computer_end(st, ended);
        // Grants for this turn only end with it.
        let runs: HashSet<(Id, u64)> = st
            .threads
            .iter()
            .filter_map(|(tid, t)| t.run.as_ref().map(|r| (tid.clone(), r.id)))
            .collect();
        st.computer.run_grants.retain(|(t, r, _)| runs.contains(&(t.clone(), *r)));
        st.computer.more_grants.retain(|(t, r, _)| *r == 0 || runs.contains(&(t.clone(), *r)));
        st.computer.live.len() != before
    }

    pub(crate) fn computer_emit(&self, st: &mut State) {
        let computer = self.computer_state(st);
        st.emit(Event::Computer(ComputerEvent { computer }));
    }

    /// `computer.*`.
    /// `here`: the call comes from this computer itself, not a phone or another device. Turning computer use on, and
    /// opening the system's permission panes, are done only here: it is off on each computer until turned on there.
    pub(crate) async fn computer_call(self: &Arc<Self>, method: &str, p: Value, here: bool) -> ApiResult<Value> {
        match method {
            ComputerGet::NAME => {
                let mut st = self.lock();
                ok(self.computer_state(&mut st))
            }
            ComputerSet::NAME => {
                let p: ComputerSetParams = params(p)?;
                if p.on == Some(true) && !here {
                    return Err(ApiError::new(ErrorCode::Unauthorized, "Computer use is turned on only on the computer itself."));
                }
                let mut st = self.lock();
                self.computer_set(&mut st, p)?;
                // Native plugins run outside the driver. Revoke the turn when
                // a changed policy would now require Lumen's app guard.
                for bot in &st.bots.list {
                    if let Some(run) = st.threads.get(&bot.bot.thread_id).and_then(|t| t.run.as_ref())
                        && run.native_desktop
                        && crate::bots::Desktop::route(&bot.bot.agent_id, BotJobKind::Chat, !bot.bot.talk.lumen_off,
                            bot.bot.access, &st.computer.kept.use_, st.computer.kept_bot_override(&bot.bot.id))
                            != crate::bots::Desktop::Codex
                    {
                        run.stop_native_desktop();
                    }
                }
                self.computer_save(&st);
                self.computer_emit(&mut st);
                ok(self.computer_state(&mut st))
            }
            ComputerStop::NAME => {
                let p: ComputerStopParams = params(p)?;
                self.computer_stop(p.thread_id.as_deref());
                ok(Empty {})
            }
            ComputerPermOpen::NAME => {
                let p: ComputerPermParams = params(p)?;
                if !here {
                    return Err(ApiError::new(ErrorCode::Unauthorized, "The system's settings open only on the computer itself."));
                }
                perms::open(p.which).map_err(ApiError::bad)?;
                ok(Empty {})
            }
            _ => Err(ApiError::bad(format!("unknown method {method}"))),
        }
    }

    fn computer_set(&self, st: &mut State, p: ComputerSetParams) -> ApiResult<()> {
        self.computer_load(st);
        let level = match p.level.as_deref() {
            None => None,
            Some("") => Some(None),
            Some(l) => match serde_json::from_value::<Access>(Value::String(l.into())) {
                Ok(Access::Unknown) | Err(_) => return Err(ApiError::bad(format!("no level {l}"))),
                Ok(a) => Some(Some(a)),
            },
        };
        if p.thread_id.is_some() || p.bot_id.is_some() {
            if p.on.is_some() || p.never.is_some() || p.always_apps.is_some() {
                return Err(ApiError::bad("a thread or a bot sets only its level and always ask"));
            }
            let (tid, bot) = (p.thread_id.clone(), p.bot_id.clone());
            let list = &mut st.computer.kept.overrides;
            let i = match list.iter().position(|o| o.thread_id == tid && o.bot_id == bot) {
                Some(i) => i,
                None => {
                    list.push(ComputerOverride { thread_id: tid, bot_id: bot, level: None, always_ask: false });
                    list.len() - 1
                }
            };
            if let Some(l) = level {
                list[i].level = l;
            }
            if let Some(a) = p.always_ask {
                list[i].always_ask = a;
            }
            if list[i].level.is_none() && !list[i].always_ask {
                list.remove(i);
            }
            return Ok(());
        }
        let u = &mut st.computer.kept.use_;
        if let Some(on) = p.on {
            u.on = on;
        }
        if let Some(l) = level {
            u.level = l;
        }
        if let Some(a) = p.always_ask {
            u.always_ask = a;
        }
        if let Some(n) = p.never {
            let mut seen = HashSet::new();
            u.never = n
                .into_iter()
                .map(|a| NeverApp { name: a.name.trim().chars().take(APP_NAME_MOST).collect(), bundle_id: a.bundle_id.map(|b| b.trim().to_string()).filter(|b| !b.is_empty()) })
                .filter(|a| !a.name.is_empty() && seen.insert(app_key(&a.name)))
                .take(APPS_MOST)
                .collect();
        }
        if let Some(a) = p.always_apps {
            let mut seen = HashSet::new();
            u.always_apps = a
                .into_iter()
                .map(|a| a.trim().chars().take(APP_NAME_MOST).collect::<String>())
                .filter(|a| !a.is_empty() && seen.insert(app_key(a)))
                .take(APPS_MOST)
                .collect();
        }
        if !u.on {
            // Turned off: everything stops at once.
            drop(st.computer.driver.take().inspect(|d| d.stop()));
            let ended = std::mem::take(&mut st.computer.live).into_iter().map(|(_, l)| l).collect();
            Self::computer_end(st, ended);
            st.computer.stops += 1;
        }
        Ok(())
    }

    /// Stop: one thread's use, or everything at once (the pill, the live card, turning it off). The driver is ended
    /// whole when nothing else uses it, so no click it was making goes on.
    pub(crate) fn computer_stop(&self, tid: Option<&str>) {
        let mut st = self.lock();
        for (id, t) in &st.threads {
            if tid.is_none_or(|wanted| wanted == id) && let Some(run) = &t.run {
                run.stop_native_desktop();
            }
        }
        st.computer.stops += 1;
        let ended: Vec<ComputerLive> =
            st.computer.live.iter().filter(|(_, l)| tid.is_none_or(|t| l.thread_id == t)).map(|(_, l)| l.clone()).collect();
        match tid {
            Some(t) => {
                st.computer.live.retain(|(_, l)| l.thread_id != t);
                st.computer.run_grants.retain(|(x, _, _)| x != t);
                st.computer.more_grants.retain(|(x, r, _)| x != t || *r == 0);
            }
            None => {
                st.computer.live.clear();
                st.computer.run_grants.clear();
                st.computer.more_grants.retain(|(_, r, _)| *r == 0);
            }
        }
        Self::computer_end(&mut st, ended);
        if st.computer.live.is_empty() {
            drop(st.computer.driver.take().inspect(|d| d.stop()));
        }
        self.computer_emit(&mut st);
    }

    /// r29-computer (items 126, 128): while anything is live, a look every [`WATCH_MS`]: a use whose turn has ended
    /// (finished, failed or stopped) ends on every device at once, and the window the ring is round is followed as it
    /// moves, is minimized or closes. It ends when nothing is live.
    pub(crate) fn computer_watch(self: &Arc<Self>) {
        {
            let mut st = self.lock();
            if st.computer.watching || st.computer.live.is_empty() {
                return;
            }
            st.computer.watching = true;
        }
        let engine = Arc::downgrade(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_millis(WATCH_MS)).await;
                let Some(e) = engine.upgrade() else { return };
                if !e.computer_tick().await {
                    return;
                }
            }
        });
    }

    /// One look of the watch. False when nothing is live any more (the watch ends).
    async fn computer_tick(self: &Arc<Self>) -> bool {
        let (follow, driver) = {
            let mut st = self.lock();
            if self.computer_prune(&mut st) {
                self.computer_emit(&mut st);
            }
            if st.computer.live.is_empty() {
                st.computer.watching = false;
                return false;
            }
            // The one the screen shows: the first.
            let tid = st.computer.live[0].1.thread_id.clone();
            let f = st.computer.follow.get(&tid).copied().map(|w| (tid, w));
            (f, st.computer.driver.clone().filter(|d| d.running()))
        };
        let (Some((tid, (id, pid))), Some(d)) = (follow, driver) else { return true };
        // Never a driver started for this: only the one running.
        let Ok(r) = d.call("list_windows", serde_json::json!({"pid": pid})).await else { return true };
        let s = driver::structured(&r);
        let Some(list) = s.get("windows").and_then(Value::as_array) else { return true };
        let bounds = list.iter().find(|w| screen::win_id(w) == Some(id)).and_then(screen::win_bounds);
        let mut st = self.lock();
        if let Some(w) = st.computer.windows.get_mut(&id) {
            w.bounds = bounds;
        }
        let Some((_, l)) = st.computer.live.iter_mut().find(|(_, l)| l.thread_id == tid) else { return true };
        if l.bounds != bounds {
            l.bounds = bounds;
            self.computer_emit(&mut st);
        }
        true
    }

    /// The live card of a caller's run: made on its first step.
    pub(crate) fn computer_step(&self, caller: &Caller, app: &str, bounds: Option<ComputerBounds>, level: Access, text: String, state: ComputerStepState) {
        let mut st = self.lock();
        let now = now_ms();
        let i = match st.computer.live.iter().position(|(r, l)| *r == caller.run && l.thread_id == caller.run_tid) {
            Some(i) => i,
            None => {
                let (who, bot_id) = match &caller.who {
                    crate::tools::Who::Bot { id, name } => (name.clone(), Some(id.clone())),
                    crate::tools::Who::Thread { .. } => {
                        let base = caller.agent_id.split(['~', '#']).next().unwrap_or(&caller.agent_id);
                        (st.agents.iter().find(|a| a.id == base).map(|a| a.name.clone()).unwrap_or_else(|| base.to_string()), None)
                    }
                };
                // r29-computer: a new use in a thread replaces its last ended one.
                st.computer.done.retain(|d| d.thread_id != caller.run_tid);
                let entry_id = st.threads.get(&caller.run_tid).and_then(|t| t.run.as_ref()).filter(|r| r.id == caller.run).map(|r| r.entry.id.clone());
                st.computer.live.push((
                    caller.run,
                    ComputerLive {
                        thread_id: caller.run_tid.clone(),
                        entry_id,
                        agent_id: caller.agent_id.clone(),
                        who,
                        bot_id,
                        app: app.to_string(),
                        bounds,
                        level,
                        started_at: now,
                        steps: vec![],
                        picture: None,
                        ended_at: None,
                    },
                ));
                st.computer.live.len() - 1
            }
        };
        let l = &mut st.computer.live[i].1;
        l.app = app.to_string();
        // r29-computer: the window's place as last seen (none when it is minimized or gone: the ring hides).
        l.bounds = bounds;
        l.level = level;
        if let Some(last) = l.steps.last_mut().filter(|s| s.state == ComputerStepState::Now) {
            last.state = ComputerStepState::Done;
        }
        l.steps.push(ComputerStep { text, state, at: now });
        let over = l.steps.len().saturating_sub(COMPUTER_STEPS);
        l.steps.drain(..over);
        self.computer_emit(&mut st);
    }

    /// The live card's picture, from the last look.
    pub(crate) fn computer_picture(&self, caller: &Caller, png_b64: &str) {
        let Some(small) = screen::thumbnail(png_b64) else { return };
        let mut st = self.lock();
        if let Some((_, l)) = st.computer.live.iter_mut().find(|(r, l)| *r == caller.run && l.thread_id == caller.run_tid) {
            l.picture = Some(small);
            self.computer_emit(&mut st);
        }
    }
}
