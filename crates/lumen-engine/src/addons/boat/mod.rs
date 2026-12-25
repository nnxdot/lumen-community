//! Round 26 (lane boat, Sam's 30: "a built-in plugin that shows boat.dev visuals", "a visual that shows if an agent is
//! using a sandbox and which ones are running"). The protocol is `lumen-proto/src/boat.rs`.
//!
//! A built-in add-on: the engine puts it in the list itself (origin `mine`, by Lumen, one manifest and nothing else,
//! asking for nothing), **off until she turns it on** in Settings → Add-ons (round 27, Sam's 64: "boat plugin should be
//! OFF by default"; until build 17 the engine turned it on by itself the first time boat was found, and
//! [`Engine::boat_default_off`] takes that back, once, where nobody has touched its switch since). From then on her
//! switch decides. She can't remove it (it would come back at the next start); she turns it off. Its screens are the app's own (`app/src/lib/boat/`), not frames: they draw Lumen's own
//! head chip, step marks, card, bottom bar key and list mark, which no part kind of ADDONS.md §3.1 carries.
//!
//! While it is on and boat is here:
//! - **Which sandboxes there are**: `boat list --all --json` every minute (and when asked, after a boat step, a Stop,
//!   a Desktop), each running one's cost (`boat usage <id> --json`) every five minutes for at most eight, and the
//!   month's use (`boat limits --json`) every ten. Every command runs on this task with a 20 s cap, never on a turn's.
//! - **Which thread's agent is in which sandbox**: `State::emit` hands each `run` step whose command names boat (and
//!   each step output with a `bx_` id in it) to this task (`seen`, cheap, under the state's lock); `seen.rs` reads the
//!   command. What it found is kept in the add-on's own storage (`seen`), so a restart keeps the marks.
//! - **To every device**: the whole [`BoatState`] as the add-on's `addon.say` (`partId: "sandboxes"`), when it changes.

pub mod read;
pub mod seen;

use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
    process::Stdio,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::broadcast;

use super::Files;
use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    util::now_ms,
};
use seen::Verb;

/// `boat list` is read this often while the add-on is on.
const EVERY: Duration = Duration::from_secs(60);
/// After a boat step: read soon, so a new sandbox shows.
const SOON: Duration = Duration::from_secs(3);
/// Each running sandbox's cost (`boat usage`) this often, for at most [`COSTS_MOST`] of them.
const COST_EVERY: Duration = Duration::from_secs(300);
const COSTS_MOST: usize = 8;
/// The month's use (`boat limits`) this often.
const MONTH_EVERY: Duration = Duration::from_secs(600);
/// A boat command answers in this, or is given up.
const WAIT: Duration = Duration::from_secs(20);
/// What is kept of the steps: this many threads, and steps a thread.
const THREADS_KEPT: usize = 200;
const STEPS_KEPT: usize = 300;
/// A `boat new` with no name and no id in its output is the sandbox made this near its start.
const NEW_NEAR_MS: i64 = 120_000;
/// The add-on's storage key for what the steps said; for "turned on by the engine once boat was found" (builds 16 and
/// 17); and for "that was taken back" (round 27), so it is done once.
const KEY_SEEN: &str = "seen";
const KEY_FOUND_ONCE: &str = "foundOnce";
const KEY_DEFAULT_OFF: &str = "defaultOff";
/// A switch changed this near the engine's own turning on was the engine's, not hers.
const BY_ENGINE_MS: i64 = 60_000;

/// The built-in add-on's manifest (ADDONS.md §3): one template part, nothing asked. Its screens are the app's own.
pub const MANIFEST: &str = r#"{
  "format": "lumen-addon/1",
  "id": "boat",
  "name": "Boat sandboxes",
  "version": "1.0.1",
  "description": "Shows when an agent works in a boat sandbox, and which sandboxes are running. It reads boat on this computer. It is off until you turn it on.",
  "author": "Lumen",
  "licence": "MIT",
  "credits": [],
  "icon": "icon:boat",
  "parts": [
    {
      "kind": "template",
      "id": "in-a-sandbox",
      "title": "Work in a boat sandbox",
      "text": "Do this in a boat sandbox, not on this computer. Start one with `boat new --name` and a short name, run each command in it with `boat exec <name> -- <command>`, and stop it with `boat stop <name>` when you are done."
    }
  ],
  "permissions": {}
}"#;

/// What `State::emit` hands to the boat task.
#[derive(Debug, Clone)]
pub(crate) enum Ask {
    /// A thread's `run` step whose command names boat.
    Step { thread_id: Id, step_id: Id, command: String, started_at: Time, output: Vec<String> },
    /// Lines a step printed that hold a sandbox id.
    Output { thread_id: Id, step_id: Id, lines: Vec<String> },
    /// Read boat now.
    Read,
}

/// Called from `State::emit` (through `hooks::seen`) with every event, under the state's lock: only a step that names
/// boat, or output with a sandbox id in it, is handed on, and only while the boat task listens.
pub(crate) fn seen(st: &State, ev: &Event) {
    let Some(tx) = &st.addon_logic.boat_tx else { return };
    match ev {
        Event::Step(s) if s.step.kind == StepKind::Run => {
            let Some(c) = s.step.command.as_deref().filter(|c| c.contains("boat")) else { return };
            let _ = tx.send(Ask::Step {
                thread_id: s.thread_id.clone(),
                step_id: s.step.id.clone(),
                command: c.to_string(),
                started_at: s.step.started_at,
                output: s.step.output.clone().unwrap_or_default(),
            });
        }
        Event::StepOutput(o) if o.lines.iter().any(|l| l.contains("bx_")) => {
            let _ = tx.send(Ask::Output { thread_id: o.thread_id.clone(), step_id: o.step_id.clone(), lines: o.lines.clone() });
        }
        _ => {}
    }
}

/// What the steps said, kept in the add-on's storage.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Seen {
    /// thread → (when, the sandbox its agent used last, as named).
    #[serde(default)]
    pub threads: BTreeMap<Id, (Time, String)>,
    /// thread → step → sandbox: the steps that ran inside one.
    #[serde(default)]
    pub steps: BTreeMap<Id, BTreeMap<Id, String>>,
    /// thread → step → sandbox: the step that started or first opened each one.
    #[serde(default)]
    pub opens: BTreeMap<Id, BTreeMap<Id, String>>,
    /// `boat new` steps whose sandbox isn't known yet: (thread, step, its start).
    #[serde(default)]
    pub news: Vec<(Id, Id, Time)>,
}

impl Seen {
    /// One use of a sandbox by a step; whether anything changed.
    fn note(&mut self, tid: &str, sid: &str, verb: Verb, sandbox: Option<String>, at: Time) -> bool {
        let before = self.clone();
        let sandbox = match sandbox.as_deref() {
            Some("current") => self.threads.get(tid).map(|(_, s)| s.clone()),
            _ => sandbox,
        };
        let Some(sb) = sandbox else {
            if verb == Verb::New && !self.news.iter().any(|(t, s, _)| t == tid && s == sid) {
                self.news.push((tid.to_string(), sid.to_string(), at));
            }
            return *self != before;
        };
        self.news.retain(|(t, s, _)| !(t == tid && s == sid));
        self.threads.insert(tid.to_string(), (at, sb.clone()));
        if verb == Verb::Inside {
            self.steps.entry(tid.to_string()).or_default().insert(sid.to_string(), sb.clone());
        }
        let opens = self.opens.entry(tid.to_string()).or_default();
        if !opens.values().any(|x| *x == sb) {
            opens.insert(sid.to_string(), sb);
        }
        self.trim();
        *self != before
    }

    /// Keeps the newest threads, and the newest steps of each (step ids sort by when they were made).
    fn trim(&mut self) {
        if self.threads.len() > THREADS_KEPT {
            let mut by: Vec<(Time, Id)> = self.threads.iter().map(|(t, (at, _))| (*at, t.clone())).collect();
            by.sort();
            for (_, t) in by.iter().take(self.threads.len() - THREADS_KEPT) {
                self.threads.remove(t);
                self.steps.remove(t);
                self.opens.remove(t);
            }
        }
        for m in self.steps.values_mut() {
            while m.len() > STEPS_KEPT {
                let first = m.keys().next().cloned().expect("not empty");
                m.remove(&first);
            }
        }
        if self.news.len() > THREADS_KEPT {
            let over = self.news.len() - THREADS_KEPT;
            self.news.drain(..over);
        }
    }

    /// A `boat new` with no name gets the sandbox boat made nearest after its start that no thread has yet.
    fn place_news(&mut self, list: &[BoatSandbox]) -> bool {
        let mut changed = false;
        for (tid, sid, at) in std::mem::take(&mut self.news) {
            let claimed = |id: &str| self.threads.values().any(|(_, s)| s == id);
            let near = list
                .iter()
                .filter(|s| s.created_at.is_some_and(|c| c >= at - 5_000 && c <= at + NEW_NEAR_MS) && !claimed(&s.id))
                .min_by_key(|s| s.created_at.unwrap_or(0) - at);
            match near.map(|s| s.id.clone()) {
                Some(id) => changed |= self.note(&tid, &sid, Verb::New, Some(id), at),
                None if now_ms() - at < 10 * 60_000 => self.news.push((tid, sid, at)),
                None => changed = true,
            }
        }
        changed
    }
}

/// What the engine knows of boat now. Held in [`super::Addons`] (`addons.boat`).
#[derive(Default)]
pub struct Boat {
    st: Mutex<St>,
}

#[derive(Default)]
struct St {
    /// The add-on is on as a whole; steps are read only then.
    on: bool,
    found: bool,
    read_at: Option<Time>,
    problem: Option<String>,
    sandboxes: Vec<BoatSandbox>,
    limits: read::Limits,
    costs: HashMap<String, f64>,
    cost_at: Option<Instant>,
    month_at: Option<Instant>,
    /// When each was first seen running in its present run.
    up_since: HashMap<String, Time>,
    seen: Seen,
    /// The last state sent, so one that didn't change isn't sent again.
    said: Option<BoatState>,
}

impl Boat {
    fn lock(&self) -> std::sync::MutexGuard<'_, St> {
        self.st.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// A step's boat commands, noted; whether anything changed.
    pub(crate) fn note(&self, ask: &Ask) -> bool {
        let mut st = self.lock();
        if !st.on {
            return false;
        }
        match ask {
            Ask::Step { thread_id, step_id, command, started_at, output } => {
                let mut changed = false;
                for u in seen::uses(command) {
                    let sandbox = u.sandbox.or_else(|| if u.verb == Verb::New { output.iter().find_map(|l| seen::id_in(l)) } else { None });
                    changed |= st.seen.note(thread_id, step_id, u.verb, sandbox, *started_at);
                }
                changed
            }
            Ask::Output { thread_id, step_id, lines } => {
                let Some(&(_, _, at)) = st.seen.news.iter().find(|(t, s, _)| t == thread_id && s == step_id) else { return false };
                match lines.iter().find_map(|l| seen::id_in(l)) {
                    Some(id) => st.seen.note(thread_id, step_id, Verb::New, Some(id), at),
                    None => false,
                }
            }
            Ask::Read => false,
        }
    }

    fn seen(&self) -> Seen {
        self.lock().seen.clone()
    }

    /// A known sandbox's id, by its id or its name.
    fn known(&self, id: &str) -> Option<BoatSandbox> {
        self.lock().sandboxes.iter().find(|s| s.id == id || s.name == id).cloned()
    }

    /// The list as boat just gave it, with what Lumen keeps of each beside it.
    fn listed(&self, mut list: Vec<BoatSandbox>, now: Time) {
        let mut st = self.lock();
        for s in &mut list {
            if s.running {
                let at = *st.up_since.entry(s.id.clone()).or_insert_with(|| s.created_at.unwrap_or(now));
                s.since = Some(at);
            } else {
                st.up_since.remove(&s.id);
            }
        }
        // One that was stopped when first listed and runs now: since it was seen to start.
        let stopped: Vec<String> = st.sandboxes.iter().filter(|s| !s.running).map(|s| s.id.clone()).collect();
        for s in &mut list {
            if s.running && stopped.contains(&s.id) {
                st.up_since.insert(s.id.clone(), now);
                s.since = Some(now);
            }
        }
        st.sandboxes = list;
        st.read_at = Some(now);
        st.problem = None;
        let sb = st.sandboxes.clone();
        st.seen.place_news(&sb);
    }

    /// The state as a device is told it.
    fn state(&self, on: bool, off: Vec<String>) -> BoatState {
        let st = self.lock();
        let id_of = |r: &str| st.sandboxes.iter().find(|s| s.id == r || s.name == r).map(|s| s.id.clone()).unwrap_or_else(|| r.to_string());
        let threads: BTreeMap<Id, String> = st.seen.threads.iter().map(|(t, (_, s))| (t.clone(), id_of(s))).collect();
        let by_time: Vec<(&Id, Time)> = {
            let mut v: Vec<(&Id, Time)> = st.seen.threads.iter().map(|(t, (at, _))| (t, *at)).collect();
            v.sort_by(|a, b| b.1.cmp(&a.1));
            v
        };
        let sandboxes = st
            .sandboxes
            .iter()
            .map(|s| {
                let mut s = s.clone();
                s.dollars = s.dollars.or_else(|| st.costs.get(&s.id).copied());
                s.threads = by_time.iter().filter(|(t, _)| threads.get(*t) == Some(&s.id)).map(|(t, _)| (*t).clone()).collect();
                s
            })
            .collect();
        let map = |m: &BTreeMap<Id, BTreeMap<Id, String>>| -> BTreeMap<Id, BTreeMap<Id, String>> {
            m.iter().map(|(t, x)| (t.clone(), x.iter().map(|(k, v)| (k.clone(), id_of(v))).collect())).collect()
        };
        BoatState {
            on,
            off,
            found: st.found,
            read_at: st.read_at,
            problem: st.problem.clone(),
            sandboxes,
            threads,
            steps: map(&st.seen.steps),
            opens: map(&st.seen.opens),
            month: st.limits.month.clone(),
            plan: st.limits.plan.clone(),
            wallet_dollars: st.limits.wallet,
            device: None,
        }
    }
}

/// The built-in add-on, as the engine reads its manifest.
fn manifest() -> Option<AddonManifest> {
    let mv: Value = serde_json::from_str(MANIFEST).ok()?;
    match super::methods::take_in(&mv, &Files::new()) {
        Ok(m) => Some(m),
        Err(p) => {
            eprintln!("lumen-engine: the built-in add-on boat does not pass its own check: {}", super::methods::refused(&p));
            None
        }
    }
}

/// The add-on in the list is Lumen's own (not one of hers that happens to be called boat).
fn ours(a: &super::Addon) -> bool {
    a.origin == AddonOrigin::Mine && a.manifest.author == "Lumen"
}

/// The kept add-on is the built-in one (by its id, Lumen's own and made on this computer).
pub(crate) fn kept_built_in(id: &str, k: &super::Kept) -> bool {
    id == BOAT_ADDON_ID && k.origin == AddonOrigin::Mine && k.manifest.author == "Lumen"
}

/// What she is told when she asks to remove, export or write over the built-in add-on.
pub(crate) const BUILT_IN_WORDS: &str = "Boat sandboxes is built into Lumen, so it can't be removed, exported or replaced. Turn it off in Settings, Add-ons instead.";

/// Runs boat with these words and `--no-update` (Lumen never updates it), within [`WAIT`]: what it printed, or its
/// refusal in its words.
async fn boat(program: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = crate::proc::command(program);
    cmd.args(args).arg("--no-update").env("BOAT_NO_UPDATE", "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let out = match tokio::time::timeout(WAIT, cmd.output()).await {
        Err(_) => return Err("boat did not answer in 20 seconds.".into()),
        Ok(Err(e)) => return Err(format!("boat could not start: {e}")),
        Ok(Ok(o)) => o,
    };
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() { Ok(text) } else { Err(read::problem(&text, &String::from_utf8_lossy(&out.stderr))) }
}

impl Engine {
    /// At the engine's start (`join.rs`): the built-in add-on is put in, what the steps said is read back, and the boat
    /// task starts.
    pub(crate) fn boat_start(self: &Arc<Self>) {
        self.boat_default_off();
        self.boat_install();
        if let Ok(r) = self.addons.storage(BOAT_ADDON_ID, AddonStorageOp::Get, Some(KEY_SEEN), None)
            && let Some(v) = r.value
            && let Ok(s) = serde_json::from_value::<Seen>(v)
        {
            self.addons.boat.lock().seen = s;
        }
        // A device reads the state with `addon.boat` when it starts; only a change is said.
        let first = self.boat_state(None);
        self.addons.boat.lock().said = Some(first);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Ask>();
        self.lock().addon_logic.boat_tx = Some(tx);
        let mut changes = self.addons.subscribe();
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            let mut next = tokio::time::Instant::now();
            loop {
                let ask = tokio::select! {
                    _ = tokio::time::sleep_until(next) => Ask::Read,
                    a = rx.recv() => match a { Some(a) => a, None => return },
                    c = changes.recv() => match c {
                        Ok(c) if c.id() != BOAT_ADDON_ID => continue,
                        Err(broadcast::error::RecvError::Closed) => return,
                        _ => Ask::Read,
                    },
                };
                let Some(e) = weak.upgrade() else { return };
                match ask {
                    Ask::Read => {
                        Box::pin(e.boat_read()).await;
                        next = tokio::time::Instant::now() + EVERY;
                    }
                    a => {
                        if e.addons.boat.note(&a) {
                            e.boat_keep();
                            e.boat_say();
                            next = next.min(tokio::time::Instant::now() + SOON);
                        }
                    }
                }
            }
        });
    }

    /// Puts the built-in add-on in the list, off, when it isn't there; a newer built-in version over an older one.
    fn boat_install(&self) {
        let Some(m) = manifest() else { return };
        let cur = self.addons.get(BOAT_ADDON_ID);
        if let Some(a) = &cur
            && (!ours(a) || semver_cmp(&m.version, &a.manifest.version) != std::cmp::Ordering::Greater)
        {
            if !ours(a) {
                eprintln!("lumen-engine: an add-on of hers is called boat, so Lumen's own boat add-on is not put in.");
            }
            return;
        }
        let b = match self.addons.keep_bundle(&m, &Files::new()) {
            Ok(b) => b,
            Err(e) => return eprintln!("lumen-engine: the boat add-on was not kept: {e}"),
        };
        let now = now_ms();
        self.addons.put(b, AddonOrigin::Mine, AddonPermissions::default(), now);
        if cur.is_none() {
            self.addons.change(BOAT_ADDON_ID, |k| k.enabled = false, now);
        }
        self.addons_changed();
    }

    /// Round 27 (Sam's 64): the add-on is off by default. Where the engine of build 16 or 17 turned it on by itself
    /// (boat was found) and its switch was not touched after, it goes off, once; one she turned on, or off and on
    /// again, or on for a device, stays as she left it. Before the built-in is put in again, so a newer version's
    /// change time is not taken for hers.
    fn boat_default_off(&self) {
        let Some(a) = self.addons.get(BOAT_ADDON_ID) else { return };
        if !ours(&a) {
            return;
        }
        let get = |k: &str| self.addons.storage(BOAT_ADDON_ID, AddonStorageOp::Get, Some(k), None).ok().and_then(|r| r.value);
        if get(KEY_DEFAULT_OFF).is_some() {
            return;
        }
        let found_once = get(KEY_FOUND_ONCE).and_then(|v| v.as_i64());
        let changed = self.addons.updated_at(BOAT_ADDON_ID).unwrap_or_default();
        if turned_on_by_engine(a.enabled, changed, found_once) {
            self.addons.change(BOAT_ADDON_ID, |k| k.enabled = false, now_ms());
            eprintln!("lumen-engine: the boat add-on is off by default now; it was on only because boat was found.");
        }
        let _ = self.addons.storage(BOAT_ADDON_ID, AddonStorageOp::Set, Some(KEY_DEFAULT_OFF), Some(json!(now_ms())));
    }

    /// Keeps what the steps said in the add-on's own storage.
    fn boat_keep(&self) {
        let v = serde_json::to_value(self.addons.boat.seen()).expect("serializes");
        if let Err(e) = self.addons.storage(BOAT_ADDON_ID, AddonStorageOp::Set, Some(KEY_SEEN), Some(v)) {
            eprintln!("lumen-engine: boat's marks were not kept: {e}");
        }
    }

    /// The add-on as it is now: Lumen's own and on as a whole, and the devices it is off on.
    fn boat_on(&self) -> (bool, Vec<String>) {
        match self.addons.get(BOAT_ADDON_ID) {
            Some(a) if ours(&a) => (a.enabled, a.devices.iter().filter(|(_, on)| !**on).map(|(d, _)| d.clone()).collect()),
            _ => (false, Vec::new()),
        }
    }

    /// Reads boat: whether it is here, then, while the add-on is on, the list, the costs and the month. Says the state
    /// after. Finding boat never turns the add-on on (round 27, Sam's 64): only her switch does.
    async fn boat_read(self: &Arc<Self>) {
        let program = self.search.find("boat");
        let found = program.is_some();
        let (on, _) = self.boat_on();
        {
            let mut st = self.addons.boat.lock();
            st.found = found;
            st.on = on;
        }
        if let (true, Some(p)) = (on, program) {
            match boat(&p, &["list", "--all", "--json"]).await {
                Ok(out) => match read::list(&out) {
                    Ok(list) => self.addons.boat.listed(list, now_ms()),
                    Err(e) => self.addons.boat.lock().problem = Some(e),
                },
                Err(e) => self.addons.boat.lock().problem = Some(e),
            }
            let (costs_due, month_due, running) = {
                let st = self.addons.boat.lock();
                let due = |at: Option<Instant>, every: Duration| at.is_none_or(|t| t.elapsed() >= every);
                let running: Vec<String> = st.sandboxes.iter().filter(|s| s.running && s.dollars.is_none()).map(|s| s.id.clone()).take(COSTS_MOST).collect();
                (due(st.cost_at, COST_EVERY) && !running.is_empty(), due(st.month_at, MONTH_EVERY) && st.problem.is_none(), running)
            };
            if costs_due {
                for id in running {
                    if let Some(d) = boat(&p, &["usage", id.as_str(), "--json"]).await.ok().and_then(|o| read::dollars(&o)) {
                        self.addons.boat.lock().costs.insert(id, d);
                    }
                }
                self.addons.boat.lock().cost_at = Some(Instant::now());
            }
            if month_due {
                let limits = boat(&p, &["limits", "--json"]).await.map(|o| read::limits(&o)).unwrap_or_default();
                let mut st = self.addons.boat.lock();
                st.limits = limits;
                st.month_at = Some(Instant::now());
            }
            self.boat_keep();
        }
        self.boat_say();
    }

    /// The state for one caller: with its device id, so it reads `off` against itself.
    pub(crate) fn boat_state(&self, device: Option<String>) -> BoatState {
        let (on, off) = self.boat_on();
        BoatState { device, ..self.addons.boat.state(on, off) }
    }

    /// Tells every device the state, when it changed (when it was last read alone is no change).
    fn boat_say(&self) {
        let s = self.boat_state(None);
        {
            let mut st = self.addons.boat.lock();
            let same = st.said.as_ref().is_some_and(|x| BoatState { read_at: s.read_at, ..x.clone() } == s);
            if same {
                return;
            }
            st.said = Some(s.clone());
        }
        let data = serde_json::to_value(&s).expect("serializes");
        // `State::emit` never gives an add-on's event to a guest (set/door.rs guest event list).
        self.lock().emit(Event::AddonSay(AddonSayEvent { addon_id: BOAT_ADDON_ID.into(), part_id: BOAT_SAY_PART.into(), data }));
    }

    /// Reads boat now, from a method: on this task's own time, as the tick does.
    fn boat_ask_read(&self) {
        if let Some(tx) = &self.lock().addon_logic.boat_tx {
            let _ = tx.send(Ask::Read);
        }
    }

    /// The boat methods (`lumen-proto/src/boat.rs`); a guest was refused before (`addons_call`).
    pub(crate) async fn boat_call(self: &Arc<Self>, conn: u64, method: &str, p: Value) -> ApiResult<Value> {
        let ok = |v: Value| -> ApiResult<Value> { Ok(v) };
        match method {
            BOAT_GET => ok(serde_json::to_value(self.boat_state(self.conn_device(conn))).expect("serializes")),
            BOAT_ACTIVITY => {
                // Only the expanded row asks. Never open a thread, start boat or broadcast its output.
                let id = p["id"].as_str().ok_or_else(|| ApiError::bad("missing sandbox id"))?;
                let tid = p["threadId"].as_str().ok_or_else(|| ApiError::bad("missing thread id"))?;
                let (on, off) = self.boat_on();
                if !on || self.conn_device(conn).is_some_and(|d| off.contains(&d)) {
                    return Err(ApiError::conflict("Boat is off on this device."));
                }
                let mapped = {
                    let st = self.addons.boat.lock();
                    let Some(sb) = st.sandboxes.iter().find(|s| s.id == id && s.running) else { return ok(json!({})) };
                    let matches = |s: &String| s == id || s == &sb.name;
                    if !st.seen.threads.get(tid).is_some_and(|(_, s)| matches(s)) {
                        return ok(json!({}));
                    }
                    st.seen.steps.get(tid).into_iter().flatten().filter(|(_, s)| matches(s)).map(|(k, _)| k.clone()).collect::<std::collections::HashSet<_>>()
                };
                let state = self.lock();
                let Some(run) = state.threads.get(tid).and_then(|t| t.run.as_ref()) else { return ok(json!({})) };
                ok(activity(&run.entry.steps, &mapped))
            }
            BOAT_REFRESH => {
                self.boat_ask_read();
                ok(json!({}))
            }
            BOAT_DESKTOP | BOAT_STOP => {
                let p: BoatIdParams = serde_json::from_value(p).map_err(|e| ApiError::bad(e.to_string()))?;
                let (on, _) = self.boat_on();
                if !on {
                    return Err(ApiError::conflict("The boat add-on is off. Turn it on in Settings, Add-ons."));
                }
                let program = self.search.find("boat").ok_or_else(|| ApiError::new(ErrorCode::Unavailable, "boat is not on this computer."))?;
                // Only a sandbox boat listed: nothing she or a device sends reaches boat's command line but its id.
                let sb = self.addons.boat.known(&p.id).ok_or_else(|| ApiError::not_found(format!("boat has no sandbox {}", p.id)))?;
                if method == BOAT_STOP {
                    boat(&program, &["stop", sb.id.as_str(), "--yes", "--json"]).await.map_err(ApiError::bad)?;
                } else {
                    self.boat_desktop(&program, &sb).await?;
                }
                self.boat_ask_read();
                ok(json!({}))
            }
            _ => Err(ApiError::bad(format!("no method {method}"))),
        }
    }

    /// `boat desktop <id>`: boat answers its viewer's address (a secret: never logged, kept or sent to a device), which
    /// opens in this computer's browser.
    async fn boat_desktop(&self, program: &Path, sb: &BoatSandbox) -> ApiResult<()> {
        if !sb.running {
            return Err(ApiError::conflict(format!("{} is stopped; its desktop opens while it runs.", sb.name)));
        }
        let out = boat(program, &["desktop", sb.id.as_str(), "--json"]).await.map_err(ApiError::bad)?;
        let url = out
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
            .chain(serde_json::from_str::<Value>(out.trim()).ok())
            .find_map(|v| v["viewerUrl"].as_str().or(v["url"].as_str()).map(str::to_string))
            .filter(|u| u.starts_with("https://"))
            .ok_or_else(|| ApiError::bad("boat gave no address for the desktop."))?;
        let (open, args) = self.system_open(Path::new(&url), false)?;
        let mut cmd = crate::proc::command(&open);
        cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        match tokio::time::timeout(Duration::from_secs(10), cmd.status()).await {
            Ok(Ok(_)) | Err(_) => Ok(()),
            Ok(Err(e)) => Err(ApiError::new(ErrorCode::Unavailable, format!("The browser did not open: {e}"))),
        }
    }
}

fn activity(steps: &[Step], mapped: &std::collections::HashSet<Id>) -> Value {
    let Some(step) = steps.iter().rev().find(|s| s.kind == StepKind::Run && s.state == StepState::Running && mapped.contains(&s.id)) else {
        return json!({});
    };
    let Some(command) = &step.command else { return json!({}) };
    let mut reply = json!({"command": command.chars().take(512).collect::<String>()});
    if let Some(line) = step.output.as_ref().and_then(|lines| lines.last()) {
        reply["line"] = json!(line.chars().take(512).collect::<String>());
    }
    reply
}

/// Whether the add-on is on only because the engine of build 16 or 17 turned it on when it found boat: it is on, that
/// was noted (`foundOnce`), and its switch has not changed since (the change time is the engine's own, within a minute).
pub(crate) fn turned_on_by_engine(enabled: bool, updated_at: Time, found_once: Option<i64>) -> bool {
    enabled && found_once.is_some_and(|f| (updated_at - f).abs() <= BY_ENGINE_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sb(id: &str, name: &str, running: bool, created: Time) -> BoatSandbox {
        BoatSandbox { id: id.into(), name: name.into(), state: if running { "running" } else { "archived" }.into(), running, created_at: Some(created), ..Default::default() }
    }

    #[test]
    fn activity_only_reads_a_running_mapped_command() {
        let mapped = std::collections::HashSet::from(["in".to_string()]);
        let mut step = Step::new("in".into(), StepKind::Run, 1);
        step.command = Some("boat exec web -- npm test".into());
        step.output = Some(vec!["old".into(), "12 of 45 tests".into()]);
        let mut other = step.clone();
        other.id = "out".into();
        other.command = Some("other".into());
        assert_eq!(activity(&[step.clone(), other], &mapped), json!({"command":"boat exec web -- npm test", "line":"12 of 45 tests"}));
        step.state = StepState::Ok;
        assert_eq!(activity(&[step], &mapped), json!({}));
    }

    #[test]
    fn the_manifest_passes_the_add_on_check() {
        let m = manifest().expect("the built-in manifest passes");
        assert_eq!(m.id, BOAT_ADDON_ID);
        assert!(m.asked().is_empty(), "it asks for nothing");
        assert!(m.logic.is_none());
    }

    #[test]
    fn steps_put_a_thread_in_a_sandbox_and_mark_what_ran_inside() {
        let b = Boat::default();
        b.lock().on = true;
        let step = |sid: &str, c: &str| Ask::Step { thread_id: "t1".into(), step_id: sid.into(), command: c.into(), started_at: 1_000, output: vec![] };
        assert!(b.note(&step("s1", "boat new --name import-test")));
        assert!(b.note(&step("s2", "boat exec import-test -- docker compose up -d db")));
        assert!(b.note(&step("s3", "boat exec -- npm run import -- --all")));
        assert!(!b.note(&step("s4", "git status")));
        b.listed(vec![sb("bx_23456789", "import-test", true, 900)], 2_000);
        let s = b.state(true, vec![]);
        assert_eq!(s.threads["t1"], "bx_23456789");
        assert_eq!(s.steps["t1"].keys().collect::<Vec<_>>(), vec!["s2", "s3"]);
        assert_eq!(s.steps["t1"]["s3"], "bx_23456789", "current is the thread's last");
        assert_eq!(s.opens["t1"].iter().collect::<Vec<_>>(), vec![(&"s1".to_string(), &"bx_23456789".to_string())]);
        assert_eq!(s.sandboxes[0].threads, vec!["t1".to_string()]);
        assert_eq!(s.sandboxes[0].since, Some(900));
    }

    #[test]
    fn a_new_with_no_name_takes_its_id_from_its_output_or_the_list() {
        let b = Boat::default();
        b.lock().on = true;
        let t0 = now_ms();
        b.note(&Ask::Step { thread_id: "t1".into(), step_id: "s1".into(), command: "boat new --type small".into(), started_at: t0, output: vec![] });
        assert!(b.note(&Ask::Output { thread_id: "t1".into(), step_id: "s1".into(), lines: vec![r#"{"event":"ready","id":"bx_3456789a"}"#.into()] }));
        assert_eq!(b.state(true, vec![]).threads["t1"], "bx_3456789a");
        b.note(&Ask::Step { thread_id: "t2".into(), step_id: "s9".into(), command: "boat new".into(), started_at: t0, output: vec![] });
        b.listed(vec![sb("bx_3456789a", "a", true, t0 + 1_000), sb("bx_456789ab", "b", true, t0 + 2_000)], t0 + 3_000);
        assert_eq!(b.state(true, vec![]).threads["t2"], "bx_456789ab", "the one no thread had");
    }

    /// Round 27 (Sam's 64): only an add-on the engine itself turned on (when it found boat, builds 16 and 17) and
    /// nobody touched after is taken back to off.
    #[test]
    fn only_the_engine_s_own_turning_on_is_taken_back() {
        let t = 1_765_000_000_000;
        assert!(turned_on_by_engine(true, t + 3, Some(t)), "on by the engine, untouched");
        assert!(!turned_on_by_engine(true, t + 10 * 60_000, Some(t)), "her switch, later");
        assert!(!turned_on_by_engine(true, t, None), "on with boat never found: hers");
        assert!(!turned_on_by_engine(false, t, Some(t)), "already off");
        assert!(MANIFEST.contains("off until you turn it on"));
    }

    #[test]
    fn nothing_is_noted_while_it_is_off() {
        let b = Boat::default();
        assert!(!b.note(&Ask::Step { thread_id: "t1".into(), step_id: "s1".into(), command: "boat ssh web".into(), started_at: 1, output: vec![] }));
        assert!(b.state(false, vec![]).threads.is_empty());
    }

    #[test]
    fn a_resumed_sandbox_runs_since_it_was_seen_to_start() {
        let b = Boat::default();
        b.listed(vec![sb("bx_23456789", "web", false, 100)], 1_000);
        b.listed(vec![sb("bx_23456789", "web", true, 100)], 5_000);
        assert_eq!(b.state(true, vec![]).sandboxes[0].since, Some(5_000));
    }

    #[test]
    fn what_is_kept_stays_small() {
        let mut s = Seen::default();
        for i in 0..(THREADS_KEPT + 20) {
            s.note(&format!("t{i:04}"), "s1", Verb::Inside, Some("web".into()), i as Time);
        }
        assert_eq!(s.threads.len(), THREADS_KEPT);
        assert!(!s.threads.contains_key("t0000") && s.threads.contains_key(&format!("t{:04}", THREADS_KEPT + 19)));
        for i in 0..(STEPS_KEPT + 5) {
            s.note("t9999", &format!("s{i:05}"), Verb::Inside, Some("web".into()), 1_000_000);
        }
        assert_eq!(s.steps["t9999"].len(), STEPS_KEPT);
    }

    /// The stand-in for boat: a script that prints recorded JSON for each command, never boat itself.
    #[cfg(unix)]
    #[tokio::test]
    async fn boat_is_read_through_a_stand_in() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("lumen-boat-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("boat");
        let list = r#"{"ok":true,"type":"sandbox.list","sandboxes":[{"id":"bx_23456789","name":"import-test","state":"running","type":"default","vcpu":4,"memoryGB":8,"createdAt":"2026-12-06T10:00:00Z","desktopAvailable":true,"snapshotAvailable":false}]}"#;
        let script = format!(
            "#!/bin/sh\ncase \"$1\" in\n  list) echo '{list}' ;;\n  usage) echo '{{\"dollars\":0.01}}' ;;\n  *) echo '{{\"event\":\"error\",\"error\":\"not signed in\"}}'; exit 1 ;;\nesac\n"
        );
        std::fs::write(&p, script).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        let out = boat(&p, &["list", "--all", "--json"]).await.unwrap();
        let l = read::list(&out).unwrap();
        assert_eq!((l[0].name.as_str(), l[0].memory_gb), ("import-test", Some(8)));
        assert_eq!(read::dollars(&boat(&p, &["usage", "bx_23456789", "--json"]).await.unwrap()), Some(0.01));
        assert_eq!(boat(&p, &["limits", "--json"]).await.unwrap_err(), "not signed in");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
