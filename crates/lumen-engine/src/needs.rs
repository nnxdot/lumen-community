//! Round 15 (item 6): a thread's row says it needs the person only while it really does.
//!
//! A row's "Asks to run", "Asks you" and the Needs you list read the thread's shell (`attention`); the thread itself
//! shows the requests its run holds (`run.pendings`). Every way a request leaves (answered here or on another device,
//! withdrawn when the turn ends, stopped, failed, the engine restarted) sets the shell as it goes, and this squares the
//! two wherever a shell goes out, at every `sync` and `thread.open`, and when the engine opens: a shell that names a
//! request its thread no longer holds is set to what the thread is doing now, so no device is told of one that is gone,
//! and a row left stale by an older engine heals at the next look.

use lumen_proto::*;

use crate::{
    addons::logic::AskRt,
    engine::{State, ThreadRt},
    store::ThreadRecord,
    util::cap_chars,
};

/// The row's words for a request or question, as `add_pending` gives them.
fn detail_of(p: &Pending) -> Option<String> {
    let d = match p {
        Pending::Request(r) => r.command.clone().or_else(|| r.path.clone()).or_else(|| r.url.clone()).or_else(|| r.title.clone()).or_else(|| {
            r.plan.as_deref().and_then(|p| p.lines().map(|l| l.trim().trim_start_matches('#').trim()).find(|l| !l.is_empty()).map(str::to_string))
        }),
        Pending::Question(q) => Some(q.text.clone()),
        Pending::Secret(s) => Some(s.purpose.clone().unwrap_or_else(|| s.name.clone())),
        Pending::Addon(a) => Some(a.name.clone()),
        Pending::Unknown => None,
    };
    d.map(|d| cap_chars(&d, 2_000))
}

/// The attention that names `p`, the first request or question the run holds.
fn naming(p: &Pending, at: Time) -> Attention {
    let (kind, tool, addon) = match p {
        Pending::Request(r) => (AttentionKind::Request, Some(r.tool), r.addon.clone()),
        _ => (AttentionKind::Question, None, None),
    };
    Attention { kind, at, pending_id: p.id().map(str::to_owned), detail: detail_of(p), tool, started_at: None, exit_code: None, addon, step: None }
}

/// Squares the shell with the requests the thread holds. True when it changed.
///
/// - A shell that names a request or question the run still holds is left as it is.
/// - One that names another (the one answered while a second waited): it names the first the run holds now.
/// - One that names none while the run works on: working, from the run's start.
/// - One with no run at all (the turn ended, the engine restarted): stopped, as after a Stop. Its run state is idle.
///
/// `also` is what waits in the thread outside its run: an add-on's command requests (ADDONS.md §1.4), after the run's.
pub(crate) fn square(t: &mut ThreadRt, also: &[Pending], now: Time) -> bool {
    let a = &t.rec.shell.attention;
    if !matches!(a.kind, AttentionKind::Request | AttentionKind::Question) {
        return false;
    }
    let mut held: Vec<Pending> =
        t.run.as_ref().map(|r| r.pendings.iter().map(|p| p.pending.clone()).collect()).unwrap_or_default();
    // r16-answer: and the questions its last turn left standing.
    held.extend(t.rec.asked.iter().cloned().map(Pending::Question));
    held.extend(also.iter().cloned());
    if let Some(id) = a.pending_id.as_deref()
        && let Some(p) = held.iter().find(|p| p.id() == Some(id))
    {
        // Still held: its words are its own (a second request's words never stay on after the first is answered).
        let want = naming(p, a.at);
        if *a == want {
            return false;
        }
        t.rec.shell.attention = want;
        return true;
    }
    // A run an engine before this one kept, not picked up yet (`adopt_kept` sets its row as it picks it up).
    if t.run.is_none() && t.rec.active_entry.is_some() {
        return false;
    }
    let s = &mut t.rec.shell;
    match (&t.run, held.first()) {
        (Some(_), Some(p)) => s.attention = naming(p, now),
        // r16-answer: a question left standing after its turn: the row asks, the thread is idle.
        (None, Some(p)) => {
            s.attention = naming(p, now);
            if matches!(s.run, RunState::Waiting | RunState::Working) {
                s.run = RunState::Idle;
            }
        }
        (Some(r), None) => {
            s.attention = Attention { kind: AttentionKind::Working, started_at: Some(r.started_at), ..Attention::none(now) };
            if s.run == RunState::Waiting {
                s.run = RunState::Working;
            }
        }
        (None, _) => {
            s.attention = Attention::stopped(now);
            if matches!(s.run, RunState::Waiting | RunState::Working) {
                s.run = RunState::Idle;
            }
        }
    }
    true
}

/// Round 19 (addfix): [`square`] with the add-on requests the thread holds, and a row that names one of them while it
/// waits, as an agent's request is named: what a turn's end, a new turn or an answer wrote over the row is kept as the
/// request's `before` (put back when it goes, `command.rs`). An agent's own request or question keeps the row first.
pub(crate) fn square_in(st: &mut State, tid: &str, now: Time) -> bool {
    let mut also: Vec<&AskRt> = st.addon_logic.asks.values().filter(|a| a.thread_id == tid).collect();
    also.sort_by(|a, b| (a.pending.at, &a.pending.id).cmp(&(b.pending.at, &b.pending.id)));
    let also: Vec<Pending> = also.into_iter().map(|a| Pending::Request(a.pending.clone())).collect();
    let State { threads, addon_logic, .. } = st;
    let Some(t) = threads.get_mut(tid) else { return false };
    let mut changed = square(t, &also, now);
    if let Some(first) = also.first()
        && !matches!(t.rec.shell.attention.kind, AttentionKind::Request | AttentionKind::Question)
    {
        let id = first.id().unwrap_or_default();
        if let Some(ask) = addon_logic.asks.get_mut(id) {
            ask.before = Some(t.rec.shell.attention.clone());
        }
        t.rec.shell.attention = naming(first, now);
        changed = true;
    }
    changed
}

/// r16-answer: everything that waits on the person in a thread, as `thread.open` gives it: its run's requests and
/// questions, then the questions its last turn left standing.
pub(crate) fn waiting(t: &ThreadRt) -> Vec<Pending> {
    let mut out: Vec<Pending> =
        t.run.as_ref().map(|r| r.pendings.iter().map(|p| p.pending.clone()).collect()).unwrap_or_default();
    out.extend(t.rec.asked.iter().cloned().map(Pending::Question));
    out
}

/// At the engine's start: a thread whose run was not carried on holds no request.
pub(crate) fn square_record(rec: &mut ThreadRecord, now: Time) -> bool {
    if !matches!(rec.shell.attention.kind, AttentionKind::Request | AttentionKind::Question) {
        return false;
    }
    rec.shell.attention = Attention::stopped(now);
    if matches!(rec.shell.run, RunState::Waiting | RunState::Working) {
        rec.shell.run = RunState::Idle;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(kind: AttentionKind, run: RunState) -> ThreadRt {
        let mut shell: ThreadShell =
            serde_json::from_str(include_str!("../../../fixtures/protocol/thread-shell.json")).unwrap();
        shell.attention = Attention {
            kind,
            pending_id: Some("q-gone".into()),
            tool: Some(RequestTool::Run),
            detail: Some("npm test".into()),
            ..Attention::none(1)
        };
        shell.run = run;
        ThreadRt { rec: ThreadRecord::new(shell), run: None, busy: false }
    }

    #[test]
    fn a_request_with_no_run_behind_it_leaves_the_row() {
        for kind in [AttentionKind::Request, AttentionKind::Question] {
            for run in [RunState::Waiting, RunState::Working, RunState::Idle] {
                let mut t = thread(kind, run);
                assert!(square(&mut t, &[], 5));
                assert_eq!(t.rec.shell.attention, Attention::stopped(5));
                assert_eq!(t.rec.shell.run, RunState::Idle);
                assert!(!square(&mut t, &[], 6), "once is enough");
            }
        }
    }

    #[test]
    fn other_rows_are_left_as_they_are() {
        for kind in [AttentionKind::Working, AttentionKind::Failure, AttentionKind::Review, AttentionKind::Finished] {
            let mut t = thread(kind, RunState::Idle);
            let before = t.rec.shell.attention.clone();
            assert!(!square(&mut t, &[], 5));
            assert_eq!(t.rec.shell.attention, before);
        }
    }

    #[test]
    fn a_kept_run_waiting_to_be_picked_up_is_left_to_its_pick_up() {
        let mut t = thread(AttentionKind::Request, RunState::Working);
        t.rec.active_entry = Some("e-1".into());
        assert!(!square(&mut t, &[], 5));
        assert_eq!(t.rec.shell.attention.kind, AttentionKind::Request);
    }

    #[test]
    fn a_record_read_at_the_start_holds_no_request() {
        let mut r = thread(AttentionKind::Request, RunState::Idle).rec;
        assert!(square_record(&mut r, 9));
        assert_eq!(r.shell.attention, Attention::stopped(9));
        let mut r = thread(AttentionKind::Finished, RunState::Idle).rec;
        assert!(!square_record(&mut r, 9));
    }
}
