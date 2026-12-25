//! r19-spawn: a thread's agent asks Lumen for a helper agent (`spawn_agent`), and the helper is a side thread of the
//! calling thread (kind `helper`), shown in the calling reply as a sub-agent's card: never a row of its own.
//!
//! - **Where it lives.** A side thread beside the calling thread (`side.rs`): never in the lists, the snapshot,
//!   search or the set's links. It works in the thread's folder, at the level `spawn_agent` gave it (the caller's or
//!   below), with its own agent and model, and with Lumen's tools as its thread has them. A helper's own `spawn_agent`
//!   starts a helper beside the same thread (a side thread has no side threads).
//! - **Its card.** The calling reply gets a step of kind `agent` whose `thread` is the helper's id (`h-<helper id>`):
//!   its name is the helper agent's, its detail the job. Its state and answer follow the helper's runs (running while
//!   one works; done, failed or stopped with its last reply as the answer); its own steps are the helper's, which a
//!   device reads by opening the side thread. The calling turn ending does not stop it (`helpers::end` leaves such a
//!   step alone); Stop on the card stops the helper (`thread.stop` on its id).
//! - **She is asked as in any thread.** Its requests and questions are put before her (never declined, `side::declines`);
//!   while one waits, the calling thread's shell carries the helper's attention ([`lift`]), so its row asks, the
//!   Inbox lists the calling thread under Needs you, and the notice names the calling thread (`alerts.rs`).

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, OnceLock},
};

use lumen_proto::*;

use crate::{
    engine::{ApiResult, Engine, State},
    run::RunSink,
    util::{cap_chars, now_ms},
};

/// r26-helpers (item 3, Sam: "subagents should be on auto by default unless the user or agent specifies otherwise, if
/// the main agent is on Full Access it should set the subagents to it by default as well"): the level a helper Lumen
/// starts for a thread runs at. What she set for helpers comes first (`Settings.helperAccess`); else the level the
/// agent asked for in its call, never above the level of the thread that asks (`Err` with the most it may ask);
/// else Full access when that thread is on Full access; else Auto (the thread's own level where that is lower).
pub fn helper_access(set: Option<Access>, asked: Option<Access>, main: Access) -> Result<Access, Access> {
    use crate::tools::{lower, rank};
    if let Some(a) = set.filter(|a| *a != Access::Unknown) {
        return Ok(a);
    }
    let most = if main == Access::FullAccess { Access::FullAccess } else { lower(Access::Auto, main) };
    match asked {
        Some(a) if a == Access::Unknown || rank(a) > rank(main) => Err(most),
        Some(a) => Ok(a),
        None => Ok(most),
    }
}

/// The id of a helper's card in the reply that started it.
pub(crate) fn card_id(helper: &str) -> Id {
    format!("h-{helper}")
}

/// Helpers that wait for her now: helper id → the thread it is beside.
pub(crate) fn waits() -> MutexGuard<'static, HashMap<Id, Id>> {
    static W: OnceLock<Mutex<HashMap<Id, Id>>> = OnceLock::new();
    W.get_or_init(Default::default).lock().unwrap_or_else(|p| p.into_inner())
}

/// How each helper's last run ended (its card's state, its last reply, its length), for a card in a reply that has
/// already ended. Kept in memory: the stored reply holds it once written.
struct HelperEnd {
    state: StepState,
    answer: Option<String>,
    why: Option<String>,
    started_at: Time,
    result_at: HelperResultAt,
}

fn ends() -> MutexGuard<'static, HashMap<Id, HelperEnd>> {
    static E: OnceLock<Mutex<HashMap<Id, HelperEnd>>> = OnceLock::new();
    E.get_or_init(Default::default).lock().unwrap_or_else(|p| p.into_inner())
}

fn asks(a: &Attention) -> bool {
    matches!(a.kind, AttentionKind::Request | AttentionKind::Question)
}

pub(crate) fn is_helper(st: &State, tid: &str) -> bool {
    crate::side::side_of(st, tid).is_some_and(|o| o.kind == SideKind::Helper)
}

/// A thread's shell as the lists see it: while one of its helpers waits for her and it does not itself, it carries
/// that helper's request or question (the oldest), so its row asks and the Inbox lists it under Needs you.
pub(crate) fn lift(st: &State, mut s: ThreadShell) -> ThreadShell {
    if s.side_of.is_some() || asks(&s.attention) {
        return s;
    }
    let helpers: Vec<Id> = waits().iter().filter(|(_, o)| **o == s.id).map(|(h, _)| h.clone()).collect();
    let oldest = helpers
        .iter()
        .filter_map(|h| st.threads.get(h))
        .map(|t| &t.rec.shell.attention)
        .filter(|a| asks(a))
        .min_by_key(|a| a.at);
    if let Some(a) = oldest {
        s.attention = a.clone();
    }
    s
}

/// Called as a helper's shell goes out: whether it waits for her now is noted, and its thread's shell goes out again
/// when that changed or while it waits (its words may have).
pub(crate) fn shell_went(st: &mut State, store: &crate::store::Store, tid: &str) {
    let Some(of) = crate::side::side_of(st, tid).filter(|o| o.kind == SideKind::Helper).cloned() else { return };
    let now = st.threads.get(tid).is_some_and(|t| asks(&t.rec.shell.attention));
    let was = {
        let mut w = waits();
        if now { w.insert(tid.to_string(), of.thread_id.clone()).is_some() } else { w.remove(tid).is_some() }
    };

    if now || was {
        st.emit_shell(store, &of.thread_id, false);
    }
}

impl Engine {
    /// `spawn_agent` from a thread: a helper beside `owner`, started on `text` at `access`, its card put in the
    /// calling run's reply. Returns the helper's id. r24-tools: `effort` is the one `spawn_agent` chose and checked
    /// (`tools/models.rs`): the helper runs at it (`None`: the agent's own default).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spawn_helper(
        self: &Arc<Self>,
        owner: &str,
        caller: (&str, u64),
        agent: (String, Option<String>),
        effort: Option<String>,
        access: Access,
        job: &str,
        text: String,
    ) -> ApiResult<Id> {
        self.spawn_helper_full(owner, caller, agent, Some(effort), access, job, text, None, vec![])
    }

    /// r20-mentions: a helper a model mention asks, named as the mention shows it (`label`), with the projects the same
    /// message named to read.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spawn_helper_with(
        self: &Arc<Self>,
        owner: &str,
        caller: (&str, u64),
        agent: (String, Option<String>),
        access: Access,
        job: &str,
        text: String,
        label: Option<&str>,
        mentions: Vec<Mention>,
    ) -> ApiResult<Id> {
        self.spawn_helper_full(owner, caller, agent, None, access, job, text, label, mentions)
    }

    /// The two above: `effort` `Some` sets the helper's effort (a side thread on its thread's agent otherwise keeps
    /// the thread's, `side::make_side`); `None` leaves it as made.
    #[allow(clippy::too_many_arguments)]
    fn spawn_helper_full(
        self: &Arc<Self>,
        owner: &str,
        caller: (&str, u64),
        agent: (String, Option<String>),
        effort: Option<Option<String>>,
        access: Access,
        job: &str,
        text: String,
        label: Option<&str>,
        mentions: Vec<Mention>,
    ) -> ApiResult<Id> {
        let job = crate::agents::one_line(job.lines().find(|l| !l.trim().is_empty()).unwrap_or(""));
        let (id, card) = {
            let mut st = self.lock();
            self.check_agent(&st, &agent.0)?;
            let name = label
                .map(str::to_string)
                .or_else(|| st.agents.iter().find(|a| a.id == agent.0).map(|a| a.name.clone()))
                .unwrap_or(agent.0.clone());
            let entry = st
                .threads
                .get(caller.0)
                .and_then(|t| t.run.as_ref())
                .filter(|r| r.id == caller.1)
                .map(|r| r.entry.id.clone());
            let model = agent.1.clone();
            let agent_id = agent.0.clone();
            let id = self.make_side(&mut st, owner, SideKind::Helper, entry.clone(), Some(agent), access)?;
            // R25-WAKE.md: its end (or its need of the person) tells the agent that started it, by itself.
            if entry.is_some() {
                let model = model.or_else(|| st.threads.get(&id).and_then(|t| t.rec.shell.model.clone()));
                crate::wake::watch(caller.0, &id, &name, Some(agent_id), model, None);
            }
            if let Some(t) = st.threads.get_mut(&id) {
                t.rec.shell.title = cap_chars(&format!("{name}: {job}"), 80);
                if let Some(e) = effort {
                    t.rec.shell.effort = e;
                }
            }
            st.emit_shell(&self.store, &id, true);
            let mut card = Step::new(card_id(&id), StepKind::Agent, now_ms());
            card.title = Some(name);
            card.detail = Some(cap_chars(&job, 200));
            card.thread = Some(id.clone());
            (id, entry.map(|_| card))
        };
        // Into the calling reply, through the run's own handle (ignored when that run has ended), before the helper
        // starts: a quick helper may end before this call returns, and its end finds its card there.
        if let Some(card) = card {
            RunSink::new(self.clone(), caller.0, caller.1).step(card);
        }
        let mut st = self.lock();
        if st.threads.contains_key(&id) {
            self.start_run_full(&mut st, &id, text, false, vec![], mentions);
        }
        Ok(id)
    }

    /// Called under the lock as a helper's run starts (`ended` None) or ends (its reply): its card follows it.
    pub(crate) fn helper_moved(self: &Arc<Self>, st: &State, tid: &str, ended: Option<(&AgentEntry, Time)>, stopped_by_person: bool) {
        // r22-reach: an agent started here for another computer's thread tells its end with its last words.
        if let Some((e, _)) = ended {
            crate::reach::there::ended(self, st, tid, e);
        }
        if !is_helper(st, tid) {
            return;
        }
        if let Some((e, started_at)) = ended {
            let state = match e.state {
                AgentEntryState::Done => StepState::Ok,
                AgentEntryState::Failed => StepState::Failed,
                _ => StepState::Stopped,
            };
            let text = Some(e.text.trim().to_string()).filter(|t| !t.is_empty());
            let why = match e.state {
                AgentEntryState::Failed => e.failure.as_ref().map(|f| f.message.clone()),
                AgentEntryState::Stopped => Some("Stopped before it finished.".to_string()),
                _ => None,
            };
            // R25-WAKE.md: the agent that started it hears of its end by itself.
            let told = match e.state {
                AgentEntryState::Done => Some((HelperOutcome::Finished, text.clone())),
                AgentEntryState::Failed => Some((HelperOutcome::Failed, why.clone())),
                AgentEntryState::Stopped if stopped_by_person => Some((HelperOutcome::Stopped, None)),
                _ => None,
            };
            crate::wake::ended(self, st, tid, told.as_ref().map(|t| t.0), told.and_then(|t| t.1));
            // Save the position at completion. Card writes can race each other
            // or run after the parent has already started its next reply.
            let parent = crate::side::side_of(st, tid).and_then(|o| st.threads.get(&o.thread_id)).and_then(|t| t.run.as_ref());
            let result_at = crate::run::helper_result_at(parent);
            ends().insert(tid.to_string(), HelperEnd { state, answer: text, why, started_at, result_at });
        }
        let (e, tid) = (self.clone(), tid.to_string());
        tokio::spawn(async move { e.helper_card(&tid).await });
    }

    /// Keep side.list, the live card, and later writes to a stored reply pointing at
    /// the same part. The previous part no longer contains these running helpers.
    pub(crate) fn move_helper_cards(&self, st: &mut State, owner: &str, next: &AgentEntry) {
        for hid in next.steps.iter().filter_map(|step| step.thread.as_deref()) {
            let Some(side) = st.threads.get_mut(hid).and_then(|t| t.rec.shell.side_of.as_mut()) else { continue };
            if side.kind == SideKind::Helper && side.thread_id == owner && side.entry_id.as_deref() != Some(&next.id) {
                side.entry_id = Some(next.id.clone());
                st.emit_shell(&self.store, hid, true);
            }
        }
    }

    /// The helper's card as it stands now, in the reply that holds it: through that run while it works, else in the
    /// stored reply (and sent as a `step` event). A stored reply still marked working is left alone: its run's own
    /// end settles the card ([`settle_cards`]), and a write from here could put back an older copy of it.
    async fn helper_card(self: &Arc<Self>, hid: &str) {
        let (owner, entry_id, live_run, current) = {
            let st = self.lock();
            let Some(of) = crate::side::side_of(&st, hid).filter(|o| o.kind == SideKind::Helper) else { return };
            let Some(entry_id) = of.entry_id.clone() else { return };
            // A message or hand-back can split the reply after this helper was launched.
            // Follow its actual card even for a run with an older stored side reference.
            let key = card_id(hid);
            let run = st.threads.get(&of.thread_id).and_then(|t| t.run.as_ref());
            let current = run.and_then(|r| r.entry.steps.iter().find(|s| s.id == key).cloned());
            let run = run.filter(|r| current.is_some() || r.entry.id == entry_id);
            let current = current.map(|c| settled(&st, c));
            (of.thread_id.clone(), entry_id, run.map(|r| r.id), current)
        };
        if let (Some(run), Some(step)) = (live_run, current) {
            RunSink::new(self.clone(), &owner, run).step(step);
            return;
        }
        if live_run.is_some() {
            return;
        }
        let Ok(Some(Entry::Agent(mut a))) = self.store.entry(&owner, &entry_id).await else { return };
        if a.state == AgentEntryState::Working {
            return;
        }
        if !a.steps.iter().any(|s| s.id == card_id(hid)) {
            return;
        }
        let mut st = self.lock();
        // r20-mentions: every helper card of the reply is settled again here, not only this one: two helpers of one
        // message that end at once each read the stored reply before the other wrote it, and the later write would
        // otherwise put back the other's card as it was.
        let mut moved = Vec::new();
        for s in a.steps.iter_mut().filter(|s| s.thread.is_some()) {
            let now = settled(&st, s.clone());
            if *s != now {
                *s = now.clone();
                moved.push(now);
            }
        }
        if moved.is_empty() {
            return;
        }
        self.store.put_entry(&owner, 0, &Entry::Agent(a));
        for step in moved {
            st.emit(Event::Step(StepEvent { thread_id: owner.clone(), entry_id: entry_id.clone(), step }));
        }
    }
}

/// A helper's card as its helper stands now: working while one of its runs works; else as its last run ended.
fn settled(st: &State, mut s: Step) -> Step {
    let Some(hid) = s.thread.clone() else { return s };
    if let Some(run) = st.threads.get(&hid).and_then(|t| t.run.as_ref()) {
        s.state = StepState::Running;
        s.started_at = run.started_at;
        s.ms = None;
        s.result_at = None;
        s.answer = None;
        s.why = None;
    } else if let Some(end) = ends().get(&hid) {
        s.state = end.state;
        s.started_at = end.started_at;
        s.ms = Some((end.result_at.at - end.started_at).max(0));
        s.result_at = Some(end.result_at.clone());
        s.answer = end.answer.as_ref().map(|a| cap_chars(a, 6_000));
        s.why = end.why.clone();
    }
    s
}

/// r19-spawn: as a reply ends, the cards of helpers Lumen started in it say how each stands now (the end of a helper
/// that ended while this reply was finishing is never lost to a race with its write).
pub(crate) fn settle_cards(st: &State, steps: &mut [Step]) {
    for s in steps.iter_mut().filter(|s| s.thread.is_some()) {
        *s = settled(st, s.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const P: Access = Access::Plan;
    const E: Access = Access::AcceptEdits;
    const A: Access = Access::Auto;
    const F: Access = Access::FullAccess;
    const U: Access = Access::Unknown;

    #[test]
    fn a_helpers_level_is_hers_then_the_agents_then_full_or_auto() {
        // What she set for helpers wins, over the agent's ask and the thread's level.
        assert_eq!(helper_access(Some(E), Some(F), F), Ok(E));
        assert_eq!(helper_access(Some(F), None, A), Ok(F));
        // Else what the agent asked for, at the thread's level or below.
        assert_eq!(helper_access(None, Some(P), F), Ok(P));
        assert_eq!(helper_access(None, Some(A), A), Ok(A));
        assert_eq!(helper_access(None, Some(F), A), Err(A));
        assert_eq!(helper_access(None, Some(U), F), Err(F));
        // Else Full access with a thread on Full access, and Auto otherwise.
        assert_eq!(helper_access(None, None, F), Ok(F));
        assert_eq!(helper_access(None, None, A), Ok(A));
        // Never above the thread that asks.
        assert_eq!(helper_access(None, None, E), Ok(E));
        assert_eq!(helper_access(Some(U), None, A), Ok(A));
    }
}
