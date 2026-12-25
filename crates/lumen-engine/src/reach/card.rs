//! The asking computer's side: an agent started on another computer is a card (a step of kind `agent` with `remote`)
//! in the reply whose agent started it, and only there (her word: not in that computer's list). The other computer
//! tells each change (`reach.moved`); the card follows. While that computer is offline the app says so on the card
//! from the set's own `machines` (nothing is kept to send later); when its link starts again the cards are asked again.

use std::sync::Arc;

use lumen_proto::*;

use super::Target;
use crate::{engine::Engine, run::RunSink, tools::Caller, util::now_ms};

/// Where a card is: the asking thread and its reply.
#[derive(Debug, Clone)]
pub(crate) struct CardAt {
    pub tid: Id,
    pub entry_id: Option<Id>,
    pub peer: Id,
    pub remote: StepRemote,
    /// The card's own words (the agent's name there, the task): kept here, so a `reach.moved` that comes before the
    /// start's reply, or between reading the reply's step and writing it, never draws the card without them.
    pub title: Option<String>,
    pub detail: Option<String>,
}

/// The card's step id, from the started thread's id there.
pub(crate) fn card_id(remote_tid: &str) -> Id {
    format!("reach-{remote_tid}")
}

fn step_of(remote: &StepRemote, title: Option<String>, detail: Option<String>, started_at: Time) -> Step {
    let mut s = Step::new(card_id(&remote.thread_id), StepKind::Agent, started_at);
    s.title = title;
    s.detail = detail;
    settle(&mut s, remote);
    s
}

/// The step's own state and answer, as the remote stands.
fn settle(s: &mut Step, remote: &StepRemote) {
    s.state = match remote.state {
        RemoteRun::Finished => StepState::Ok,
        RemoteRun::Failed => StepState::Failed,
        RemoteRun::Stopped => StepState::Stopped,
        _ => StepState::Running,
    };
    let ended = s.state != StepState::Running;
    s.ms = ended.then(|| (now_ms() - s.started_at).max(0));
    s.answer = (remote.state == RemoteRun::Finished).then(|| remote.last.clone()).flatten();
    s.why = matches!(remote.state, RemoteRun::Failed | RemoteRun::Stopped).then(|| remote.last.clone()).flatten();
    s.remote = Some(remote.clone());
}

/// Ids that name something on that computer: later calls with them (open its thread, answer its request) go there.
fn index(st: &mut crate::engine::State, peer: &str, remote: &StepRemote) {
    st.set.index.insert(remote.thread_id.clone(), peer.to_string());
    if let Some(p) = &remote.pending {
        st.set.index.insert(p.id.clone(), peer.to_string());
    }
}

/// An agent was started there for this caller: its card goes into the calling reply.
pub(crate) fn started(engine: &Arc<Engine>, caller: &Caller, t: &Target, remote: StepRemote, job: Option<String>) {
    let (entry_id, title, detail, remote) = {
        let mut st = engine.lock();
        index(&mut st, &t.member, &remote);
        let entry_id = st
            .threads
            .get(&caller.run_tid)
            .and_then(|x| x.run.as_ref())
            .filter(|r| r.id == caller.run)
            .map(|r| r.entry.id.clone());
        let name = st
            .set
            .peers
            .get(&t.member)
            .and_then(|c| c.agents.iter().find(|a| a.id == remote.agent_id))
            .map(|a| a.name.clone())
            .unwrap_or_else(|| remote.agent_id.clone());
        // That computer may have told a move already (a quick agent can finish before the start's reply is back):
        // that state is newer than the reply's.
        let remote = st.reach.cards.get(&remote.thread_id).map(|c| c.remote.clone()).unwrap_or(remote);
        // R25-WAKE.md: its end (or its need of the person) tells the agent that started it, by itself.
        if entry_id.is_some() {
            crate::wake::watch(
                &caller.run_tid,
                &remote.thread_id,
                &name,
                Some(remote.agent_id.clone()),
                remote.model.clone(),
                Some(remote.computer.clone()),
            );
            // A quick agent's end that came before this reply found nothing watching it: told now.
            if let Some(told) = told_of(None, &remote) {
                let words = match told {
                    HelperOutcome::Waiting => remote.pending.as_ref().map(|p| p.what.clone()),
                    _ => remote.last.clone(),
                };
                crate::wake::ended(engine, &st, &remote.thread_id, Some(told), words);
            }
        }
        st.reach.cards.insert(
            remote.thread_id.clone(),
            CardAt {
                tid: caller.run_tid.clone(),
                entry_id: entry_id.clone(),
                peer: t.member.clone(),
                remote: remote.clone(),
                title: Some(name.clone()),
                detail: job.clone(),
            },
        );
        (entry_id, Some(name), job, remote)
    };
    if entry_id.is_none() {
        return;
    }
    let step = step_of(&remote, title, detail, remote.at.min(now_ms()));
    RunSink::new(engine.clone(), &caller.run_tid, caller.run).step(step);
}

/// `reach.moved` from that computer.
pub(crate) fn moved(engine: &Arc<Engine>, peer: &str, p: ReachMovedParams) {
    moved_here(engine, peer, Some((p.thread_id, p.entry_id)), p.remote);
}

/// A card's remote as it stands now, told by that computer or read by `computer_agent_status`.
pub(crate) fn moved_here(engine: &Arc<Engine>, peer: &str, at: Option<(Id, Option<Id>)>, remote: StepRemote) {
    let card = {
        let mut st = engine.lock();
        // Only that computer speaks for its own agents.
        let machine = st.set.view.member(peer).and_then(|m| m.machine.clone());
        if machine.as_deref() != Some(remote.machine_id.as_str()) {
            return;
        }
        let known = st.reach.cards.get(&remote.thread_id).cloned();
        let (tid, entry_id, title, detail) = match (known, at) {
            (Some(c), _) => (c.tid, c.entry_id, c.title, c.detail),
            (None, Some((tid, e))) => (tid, e, None, None),
            (None, None) => return,
        };
        if !st.threads.contains_key(&tid) {
            return;
        }
        index(&mut st, peer, &remote);
        let before = st.reach.cards.get(&remote.thread_id).map(|c| (c.remote.state, c.remote.pending.is_some()));
        let c = CardAt { tid, entry_id, peer: peer.to_string(), remote: remote.clone(), title, detail };
        st.reach.cards.insert(remote.thread_id.clone(), c.clone());
        // R25-WAKE.md: the agent that started it hears of its end, or that it began to wait for her, by itself.
        if let Some(told) = told_of(before, &remote) {
            let words = match told {
                HelperOutcome::Waiting => remote.pending.as_ref().map(|p| p.what.clone()),
                _ => remote.last.clone(),
            };
            crate::wake::ended(engine, &st, &remote.thread_id, Some(told), words);
        }
        c
    };
    let e = engine.clone();
    tokio::spawn(async move { e.reach_card_put(card).await });
}

/// Only the first terminal transition or a new question wakes the originating agent.
fn told_of(before: Option<(RemoteRun, bool)>, now: &StepRemote) -> Option<HelperOutcome> {
    let ended = |s: RemoteRun| matches!(s, RemoteRun::Finished | RemoteRun::Failed | RemoteRun::Stopped);
    let (was, asked) = before.unwrap_or((RemoteRun::Starting, false));
    if ended(was) {
        return None;
    }
    match now.state {
        RemoteRun::Finished => Some(HelperOutcome::Finished),
        RemoteRun::Failed => Some(HelperOutcome::Failed),
        RemoteRun::Stopped => Some(HelperOutcome::Stopped),
        _ if now.pending.is_some() && !asked => Some(HelperOutcome::Waiting),
        _ => None,
    }
}

/// When a computer's link starts again: its cards are asked how they stand.
pub(crate) fn link_back(engine: &Arc<Engine>, peer: &str) {
    let cards: Vec<CardAt> = engine.lock().reach.cards.values().filter(|c| c.peer == peer).cloned().collect();
    if cards.is_empty() {
        return;
    }
    let (e, peer) = (engine.clone(), peer.to_string());
    tokio::spawn(async move {
        for c in cards {
            if matches!(c.remote.state, RemoteRun::Finished | RemoteRun::Failed | RemoteRun::Stopped) {
                continue;
            }
            let from = {
                let st = e.lock();
                ReachFrom {
                    machine_id: st.machine.id.clone(),
                    computer: st.machine.name.clone(),
                    thread_id: c.tid.clone(),
                    entry_id: c.entry_id.clone(),
                    title: st.threads.get(&c.tid).map(|t| t.rec.shell.title.clone()).unwrap_or_default(),
                    level: Access::Plan,
                    bot: None,
                }
            };
            let p = ReachCallParams { op: ReachOp::Status, from, args: serde_json::json!({"threadId": c.remote.thread_id}) };
            if let Ok(v) = super::wire::call_computer(&e, &peer, REACH_CALL, serde_json::json!(p)).await
                && let Ok(r) = serde_json::from_value::<ReachCallReply>(v)
                && let Some(remote) = r.remote
            {
                moved_here(&e, &peer, None, remote);
            }
        }
    });
}

impl Engine {
    /// The card as it stands now, in the reply that holds it: through that run while it works, else in the stored
    /// reply (and sent as a `step` event).
    async fn reach_card_put(self: &Arc<Self>, c: CardAt) {
        let Some(entry_id) = c.entry_id.clone() else { return };
        let sid = card_id(&c.remote.thread_id);
        let live = {
            let st = self.lock();
            st.threads
                .get(&c.tid)
                .and_then(|t| t.run.as_ref())
                .filter(|r| r.entry.id == entry_id)
                .map(|r| (r.id, r.entry.steps.iter().find(|s| s.id == sid).cloned()))
        };
        if let Some((run, step)) = live {
            let title = c.title.clone().or_else(|| Some(c.remote.agent_id.clone()));
            let mut step = step.unwrap_or_else(|| step_of(&c.remote, title, c.detail.clone(), c.remote.at));
            if step.detail.is_none() {
                step.detail = c.detail.clone();
            }
            settle(&mut step, &c.remote);
            RunSink::new(self.clone(), &c.tid, run).step(step);
            return;
        }
        let Ok(Some(Entry::Agent(mut a))) = self.store.entry(&c.tid, &entry_id).await else { return };
        let Some(s) = a.steps.iter_mut().find(|s| s.id == sid) else { return };
        let before = s.clone();
        settle(s, &c.remote);
        if *s == before {
            return;
        }
        let mut st = self.lock();
        if s.state == StepState::Running {
            s.result_at = None;
        } else if before.state == StepState::Running {
            s.result_at = Some(crate::run::helper_result_at(st.threads.get(&c.tid).and_then(|t| t.run.as_ref())));
        }
        let step = s.clone();
        self.store.put_entry(&c.tid, 0, &Entry::Agent(a));
        st.emit(Event::Step(StepEvent { thread_id: c.tid.clone(), entry_id, step }));
    }
}
