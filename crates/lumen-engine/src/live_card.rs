//! Live cards (`docs/LIVE.md`, round 23): this computer's working threads as one small set, for a phone's live
//! notification.
//!
//! - **What it watches.** Every event before it is sent (`State::emit`): a thread's `shell` (working, asking, done),
//!   its `step` (the step it is on, words for the phone) and its `plan` (rows done of rows). Only this computer's own
//!   threads, never a side chat or an archived one.
//! - **To connections.** The set goes whole as the `live` event to members' connections: at once when a thread starts,
//!   asks, ends or its plan moves; a step alone at most once every [`STEP_EVERY_MS`] (the last one is never lost: the
//!   ticker sends it when the window ends).
//! - **To a phone that isn't connected** (it asked with `push.register {live: true}`): the same set as a sealed
//!   `live` push, normal priority for a step, high for a change of state; a step alone at most once a minute per
//!   device, and at most [`PUSH_HOUR`] live pushes an hour per device (a quarter of the relay's 120 a token), so
//!   alerts always have room. The time is never pushed: the phone counts it from `startedAt`.
//! - **The ticker** waits without a timer when nothing is active or held.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use lumen_proto::*;
use tokio::sync::Notify;

use crate::{
    engine::{Engine, State},
    util::cap_chars,
};

/// A step alone goes to connections at most this often.
pub(crate) const STEP_EVERY_MS: i64 = 3_000;
/// And to a phone by push at most this often.
pub(crate) const PUSH_STEP_EVERY_MS: i64 = 60_000;
/// Live pushes an hour per device, at most (refilled evenly).
pub(crate) const PUSH_HOUR: f64 = 30.0;
/// The most a device may have saved up.
pub(crate) const PUSH_BURST: f64 = 8.0;

/// What one thread's live line is made of, kept from its events.
#[derive(Debug, Clone, Default)]
struct Track {
    started_at: Option<Time>,
    step: Option<LiveStep>,
    plan: (u32, u32),
    ended: Option<(Time, Option<u32>)>,
}

/// One device's live pushes.
#[derive(Debug, Clone)]
struct Device {
    tokens: f64,
    refilled: Time,
    last: Option<LiveSet>,
    last_at: Time,
    held: bool,
}

/// What the engine keeps for live cards, under the state's lock.
#[derive(Default)]
pub(crate) struct LiveTap {
    shells: HashMap<Id, ThreadShell>,
    tracks: HashMap<Id, Track>,
    /// The last set sent to connections, and when.
    sent: Option<LiveSet>,
    sent_at: Time,
    /// A step is held for the window's end.
    held: bool,
    devices: HashMap<Id, Device>,
    wake: Option<Arc<Notify>>,
}

/// A step's facts, short: a file's name, a command's first line, a title.
pub(crate) fn step_of(s: &Step) -> Option<LiveStep> {
    if s.parent.is_some() || s.background || s.state != StepState::Running {
        return None;
    }
    let file = |p: &Option<String>| p.as_deref().map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p).to_string());
    let what = match s.kind {
        StepKind::Read | StepKind::Edit | StepKind::Write => file(&s.path).or_else(|| s.title.clone()),
        StepKind::Run => s.command.as_deref().and_then(|c| c.lines().next()).map(str::to_string).or_else(|| s.title.clone()),
        StepKind::Think => None,
        _ => s.title.clone().or_else(|| s.detail.clone()),
    };
    let what = what.map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).map(|w| short(&w, 60));
    Some(LiveStep { kind: s.kind, what })
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() > n { format!("{}…", cap_chars(s, n - 1)) } else { s.to_string() }
}

/// A thread's state on the card from its shell, or `None` when it has no live line.
fn state_of(t: &ThreadShell) -> Option<LiveState> {
    if t.archived || t.side_of.is_some() || t.done {
        return None;
    }
    match (t.run, t.attention.kind) {
        (_, AttentionKind::Request | AttentionKind::Question) => Some(LiveState::Asks),
        (RunState::Working | RunState::Waiting, _) => Some(LiveState::Working),
        _ => None,
    }
}

/// The card's order: what needs her first, then working by the newest start, then done by the newest end.
pub(crate) fn order(threads: &mut [LiveThread]) {
    let rank = |s: LiveState| match s {
        LiveState::Asks => 0,
        LiveState::Working => 1,
        _ => 2,
    };
    threads.sort_by(|a, b| {
        rank(a.state)
            .cmp(&rank(b.state))
            .then_with(|| b.ended_at.unwrap_or(b.started_at).cmp(&a.ended_at.unwrap_or(a.started_at)))
            .then_with(|| a.thread_id.cmp(&b.thread_id))
    });
}

/// The same set apart from when it was made: nothing to send.
fn same(a: &LiveSet, b: &LiveSet) -> bool {
    a.machine_id == b.machine_id && a.machine == b.machine && a.threads == b.threads
}

/// Whether two sets differ only in the steps their threads are on.
fn step_only(a: &LiveSet, b: &LiveSet) -> bool {
    a.threads.len() == b.threads.len()
        && a.threads.iter().zip(&b.threads).all(|(x, y)| LiveThread { step: None, ..x.clone() } == LiveThread { step: None, ..y.clone() })
}

impl State {
    /// Every event, before it is sent: whether this computer's live set may have changed. The caller (`State::emit`)
    /// flushes the set only after the event itself went out, so a `live` event never comes before the event that caused it.
    pub(crate) fn live_seen(&mut self, ev: &Event) -> bool {
        let now = self.clock.now();
        let changed = match ev {
            Event::Shell(s) => {
                let t = &s.thread;
                if t.machine_id != self.machine.id {
                    return false;
                }
                let was = self.live.shells.get(&t.id).and_then(state_of);
                let is = state_of(t);
                let tr = self.live.tracks.entry(t.id.clone()).or_default();
                match (was, is) {
                    (None, Some(_)) => {
                        *tr = Track {
                            started_at: Some(t.attention.started_at.unwrap_or(now)),
                            ..Track::default()
                        }
                    }
                    (Some(_), None) => {
                        tr.step = None;
                        // Done only for a turn that finished; stopped, failed or deleted: off the card.
                        tr.ended = (!t.done && matches!(t.attention.kind, AttentionKind::Finished | AttentionKind::Review | AttentionKind::None))
                            .then(|| (now, t.change.as_ref().map(|c| c.files)));
                    }
                    (Some(_), Some(_)) => {
                        if let Some(s) = t.attention.started_at {
                            tr.started_at = Some(s);
                        }
                    }
                    (None, None) => {}
                }
                self.live.shells.insert(t.id.clone(), t.clone());
                true
            }
            Event::ShellGone(g) => {
                self.live.shells.remove(&g.id);
                self.live.tracks.remove(&g.id).is_some()
            }
            Event::Step(s) => {
                let Some(step) = step_of(&s.step) else { return false };
                let Some(tr) = self.live.tracks.get_mut(&s.thread_id) else { return false };
                if tr.started_at.is_none() || tr.step.as_ref() == Some(&step) {
                    return false;
                }
                tr.step = Some(step);
                true
            }
            Event::Plan(p) => {
                let Some(tr) = self.live.tracks.get_mut(&p.thread_id) else { return false };
                let done = p.plan.iter().filter(|r| r.state == PlanState::Done).count() as u32;
                tr.plan = (done, p.plan.len() as u32);
                true
            }
            Event::Machines(_) | Event::Project(_) => true,
            _ => false,
        };
        changed
    }

    /// This computer's live set as it is now.
    pub(crate) fn live_set(&self, now: Time) -> LiveSet {
        let mut threads = Vec::new();
        for (id, tr) in &self.live.tracks {
            let Some(t) = self.live.shells.get(id) else { continue };
            if t.archived || t.done || t.side_of.is_some() {
                continue;
            }
            let (state, ended_at, files) = match (state_of(t), tr.ended) {
                (Some(s), _) => (s, None, None),
                (None, Some((at, files))) if now - at < LIVE_DONE_MS => (LiveState::Done, Some(at), files),
                _ => continue,
            };
            let Some(started_at) = tr.started_at else { continue };
            let project = t.project_id.as_ref().and_then(|p| self.projects.get(p));
            let agent = self.agents.iter().find(|a| a.id == t.agent_id).map(|a| a.name.clone()).unwrap_or_else(|| t.agent_id.clone());
            threads.push(LiveThread {
                thread_id: t.id.clone(),
                title: short(&t.title, 80),
                agent_id: t.agent_id.clone(),
                agent: short(&agent, 40),
                project_id: t.project_id.clone(),
                project: project.map(|p| short(&p.name, 40)),
                color: project.map(|p| p.color.clone()).filter(|c| c.len() <= 32),
                icon_v: project.and_then(|p| p.icon.as_ref()).map(|i| cap_chars(&i.v, 40)),
                state,
                started_at,
                step: if state == LiveState::Working { tr.step.clone() } else { None },
                plan_done: tr.plan.0.min(tr.plan.1),
                plan_of: tr.plan.1,
                tool: (state == LiveState::Asks).then_some(t.attention.tool).flatten(),
                pending_id: (state == LiveState::Asks).then(|| t.attention.pending_id.clone()).flatten(),
                ended_at,
                files,
            });
        }
        order(&mut threads);
        threads.truncate(LIVE_MOST);
        LiveSet { machine_id: self.machine.id.clone(), machine: short(&self.machine.name, 60), at: now, threads }
    }

    /// Sends the set where it is due: to connections (a step alone held to its window), and to the phones that are
    /// not connected.
    pub(crate) fn live_flush(&mut self, now: Time) {
        // Done lines a minute old go; nothing else is kept for a thread with no line.
        self.live.tracks.retain(|id, tr| {
            tr.ended.is_none_or(|(at, _)| now - at < LIVE_DONE_MS) || self.live.shells.get(id).and_then(state_of).is_some()
        });
        let set = self.live_set(now);
        let due = match &self.live.sent {
            Some(s) if same(s, &set) => !set.threads.is_empty() && now - self.live.sent_at >= LIVE_RENEW_MS,
            Some(s) if step_only(s, &set) => now - self.live.sent_at >= STEP_EVERY_MS,
            None if set.threads.is_empty() => false,
            _ => true,
        };
        self.live.held = !due && self.live.sent.as_ref().is_some_and(|s| !same(s, &set));
        if due {
            self.live.sent = Some(set.clone());
            self.live.sent_at = now;
            self.emit(Event::Live(LiveEvent { live: set.clone() }));
        }
        self.live_push(&set, now);
        if due || self.live.held || self.live.devices.values().any(|d| d.held) {
            if let Some(w) = &self.live.wake {
                w.notify_one();
            }
        }
    }

    /// The set by push to each device that asked for it and has no connection here.
    fn live_push(&mut self, set: &LiveSet, now: Time) {
        let connected: HashSet<Id> = self.conns.values().filter_map(|c| c.device.clone()).collect();
        let wanted = self.push_live_devices();
        self.live.devices.retain(|d, _| wanted.contains(d));
        for d in wanted {
            let dev = self.live.devices.entry(d.clone()).or_insert(Device {
                tokens: PUSH_BURST,
                refilled: now,
                last: None,
                last_at: 0,
                held: false,
            });
            dev.tokens = (dev.tokens + (now - dev.refilled).max(0) as f64 * PUSH_HOUR / 3_600_000.0).min(PUSH_BURST);
            dev.refilled = now;
            if connected.contains(&d) {
                // Its connection has the event; the push picks up from what it last had when it goes.
                // In particular, an empty set after disconnect must clear a card seen only over the socket.
                dev.last = Some(set.clone());
                dev.last_at = now;
                dev.held = false;
                continue;
            }
            let (send, urgent) = match &dev.last {
                Some(l) if same(l, set) => (!set.threads.is_empty() && now - dev.last_at >= LIVE_RENEW_MS, false),
                Some(l) if step_only(l, set) => (now - dev.last_at >= PUSH_STEP_EVERY_MS, false),
                None if set.threads.is_empty() => (false, false),
                _ => (true, true),
            };
            let differs = dev.last.as_ref().map_or(!set.threads.is_empty(), |l| !same(l, set));
            if !send || dev.tokens < 1.0 {
                dev.held = differs || send;
                continue;
            }
            let Some(plain) = live_plain(set, now) else { continue };
            dev.tokens -= 1.0;
            dev.last = Some(set.clone());
            dev.last_at = now;
            dev.held = false;
            self.push_live(&d, &plain, urgent);
        }
    }

    /// When the ticker should look again: a held step's window end, or a device's next push.
    fn live_due(&self, now: Time) -> Option<Time> {
        let mut due: Option<Time> = None;
        let mut at = |t: Time| due = Some(due.map_or(t, |d| d.min(t)));
        if let Some(s) = &self.live.sent {
            if let Some(next) = next_refresh(s) {
                at(next);
            }
        }
        if self.live.held {
            at(self.live.sent_at + STEP_EVERY_MS);
        }
        for d in self.live.devices.values().filter(|d| d.held) {
            let refill = if d.tokens >= 1.0 { now } else { now + ((1.0 - d.tokens) * 3_600_000.0 / PUSH_HOUR) as Time };
            at(refill.max(d.last_at + PUSH_STEP_EVERY_MS).max(now));
        }
        due
    }
}

/// The set as a push's words, cut to fit: the long fields shortened, then the last threads left out.
pub(crate) fn live_plain(set: &LiveSet, now: Time) -> Option<Vec<u8>> {
    let mut s = set.clone();
    loop {
        let plain = serde_json::to_vec(&PushMessage::Live { live: s.clone(), sent: now }).ok()?;
        if plain.len() <= lumen_relay_link::push::PLAIN_MAX {
            return Some(plain);
        }
        if s.threads.len() <= 1 {
            let t = s.threads.first_mut()?;
            if t.title.chars().count() <= 20 {
                return None;
            }
            t.title = short(&t.title, 20);
            t.step = None;
        } else {
            s.threads.pop();
        }
    }
}

// A Done line expires even when other threads are still working. Broadcasting
// the resulting empty set also repairs a missed final transition.
fn next_refresh(set: &LiveSet) -> Option<Time> {
    set.threads.iter().map(|t| match (t.state, t.ended_at) {
        (LiveState::Done, Some(end)) => end + LIVE_DONE_MS,
        _ => set.at + LIVE_RENEW_MS,
    }).min()
}

impl Engine {
    /// Starts the ticker that sends what was held. Called once when the engine starts.
    pub(crate) fn live_start(self: &Arc<Self>) {
        let wake = Arc::new(Notify::new());
        self.lock().live.wake = Some(wake.clone());
        let me = Arc::downgrade(self);
        tokio::spawn(async move {
            loop {
                wake.notified().await;
                loop {
                    let Some(e) = me.upgrade() else { return };
                    let wait = {
                        let st = e.lock();
                        let now = st.clock.now();
                        st.live_due(now).map(|d| (d - now).max(0))
                    };
                    drop(e);
                    let Some(ms) = wait else { break };
                    // A fresh event can replace a five-minute renewal with a three-second step
                    // deadline or an immediate cancellation. Always re-evaluate the earliest due time.
                    tokio::select! {
                        _ = wake.notified() => continue,
                        _ = tokio::time::sleep(Duration::from_millis(ms as u64 + 20)) => {}
                    }
                    let Some(e) = me.upgrade() else { return };
                    let mut st = e.lock();
                    let now = st.clock.now();
                    st.live_flush(now);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: &str, state: LiveState, started: Time, ended: Option<Time>) -> LiveThread {
        LiveThread {
            thread_id: id.into(),
            title: format!("Thread {id}"),
            agent_id: "fake".into(),
            agent: "Fake".into(),
            project_id: None,
            project: None,
            color: None,
            icon_v: None,
            state,
            started_at: started,
            step: None,
            plan_done: 0,
            plan_of: 0,
            tool: None,
            pending_id: None,
            ended_at: ended,
            files: None,
        }
    }

    #[test]
    fn quiet_work_is_renewed_and_finished_lines_expire_even_in_a_group() {
        let mut set = LiveSet { machine_id: "a".into(), machine: "A".into(), at: 100, threads: vec![] };
        assert_eq!(next_refresh(&set), None);
        set.threads.push(line("slow", LiveState::Working, 10, None));
        assert_eq!(next_refresh(&set), Some(100 + LIVE_RENEW_MS));
        set.threads.push(line("finished", LiveState::Done, 20, Some(80)));
        assert_eq!(next_refresh(&set), Some(80 + LIVE_DONE_MS));
        set.threads.remove(0);
        assert_eq!(next_refresh(&set), Some(80 + LIVE_DONE_MS));
    }

    #[test]
    fn the_card_puts_what_needs_her_first_then_the_newest() {
        let mut v = vec![
            line("a", LiveState::Working, 10, None),
            line("b", LiveState::Done, 5, Some(50)),
            line("c", LiveState::Asks, 1, None),
            line("d", LiveState::Working, 30, None),
        ];
        order(&mut v);
        let ids: Vec<&str> = v.iter().map(|t| t.thread_id.as_str()).collect();
        assert_eq!(ids, ["c", "d", "a", "b"]);
    }

    #[test]
    fn a_step_names_its_file_or_its_command_and_a_helpers_step_is_not_the_turns() {
        let mut s = Step::new("s".into(), StepKind::Edit, 1);
        s.path = Some("/Users/dev/code/lumen/ThreadStore.kt".into());
        assert_eq!(step_of(&s).unwrap().what.as_deref(), Some("ThreadStore.kt"));
        let mut r = Step::new("r".into(), StepKind::Run, 1);
        r.command = Some("python3 -m unittest test_lumen_relay\necho done".into());
        assert_eq!(step_of(&r).unwrap().what.as_deref(), Some("python3 -m unittest test_lumen_relay"));
        r.command = Some("x".repeat(200));
        assert_eq!(step_of(&r).unwrap().what.unwrap().chars().count(), 60);
        let t = Step::new("t".into(), StepKind::Think, 1);
        assert_eq!(step_of(&t), Some(LiveStep { kind: StepKind::Think, what: None }));
        let mut h = Step::new("h".into(), StepKind::Read, 1);
        h.parent = Some("a".into());
        assert!(step_of(&h).is_none());
        let mut ok = Step::new("o".into(), StepKind::Read, 1);
        ok.state = StepState::Ok;
        assert!(step_of(&ok).is_none(), "a finished step is not the one it is on");
    }

    #[test]
    fn a_push_fits_whatever_the_set_holds() {
        let mut set = LiveSet { machine_id: "m".into(), machine: "Mac mini".into(), at: 1, threads: vec![] };
        for i in 0..LIVE_MOST {
            let mut t = line(&format!("t-{i}"), LiveState::Working, i as i64, None);
            t.title = "A thread with a very long title that goes on and on ".repeat(2);
            t.step = Some(LiveStep { kind: StepKind::Run, what: Some("y".repeat(60)) });
            t.project = Some("p".repeat(40));
            set.threads.push(t);
        }
        let plain = live_plain(&set, 2).unwrap();
        assert!(plain.len() <= lumen_relay_link::push::PLAIN_MAX);
        let back: PushMessage = serde_json::from_slice(&plain).unwrap();
        let PushMessage::Live { live, sent } = back else { panic!("not live") };
        assert_eq!(sent, 2);
        assert!(!live.threads.is_empty());
        assert_eq!(live.threads[0].thread_id, "t-0", "the first, which needs her most, is kept");
    }

    #[test]
    fn a_change_of_step_alone_is_told_apart_from_a_change_of_state() {
        let a = LiveSet { machine_id: "m".into(), machine: "M".into(), at: 1, threads: vec![line("a", LiveState::Working, 1, None)] };
        let mut b = a.clone();
        b.at = 9;
        assert!(same(&a, &b));
        b.threads[0].step = Some(LiveStep { kind: StepKind::Read, what: None });
        assert!(!same(&a, &b) && step_only(&a, &b));
        b.threads[0].state = LiveState::Asks;
        assert!(!step_only(&a, &b));
    }
}
