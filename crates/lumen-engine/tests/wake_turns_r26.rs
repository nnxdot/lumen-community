//! Round 26, lane helpers (C6): a wake turn (a helper's end wakes the thread's agent: a `helpers-told` notice and the
//! turn it starts, R25-WAKE.md) is a turn of its own for Undo This Turn, Fork and Edit and send again, never folded
//! into her turn before it. The demo agent is the thread's agent and its helper; no real agent runs.

mod common;

use std::time::Duration;

use common::*;
use lumen_client::Client;
use lumen_proto::*;

async fn detail(c: &Client, tid: &str) -> ThreadDetail {
    c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap()
}

fn told(entries: &[Entry]) -> Option<&NoticeEntry> {
    entries.iter().find_map(|e| match e {
        Entry::Notice(n) if n.notice == Notice::HelpersTold => Some(n),
        _ => None,
    })
}

fn users(entries: &[Entry]) -> Vec<&UserEntry> {
    entries.iter().filter_map(|e| if let Entry::User(u) = e { Some(u) } else { None }).collect()
}

/// A thread in a git project whose first turn starts a helper; returns once the wake turn it caused has ended and the
/// thread is idle.
async fn woken(h: &Harness, c: &Client, name: &str) -> (String, Vec<Entry>) {
    let dir = h.repo(name);
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c
        .create_thread(create(Some(&p.id), Access::FullAccess, "tool: spawn_agent {\"text\": \"say hi\"}"))
        .await
        .unwrap();
    for _ in 0..300 {
        let d = detail(c, &tid).await;
        let at = d.entries.iter().position(|e| matches!(e, Entry::Notice(n) if n.notice == Notice::HelpersTold));
        let done = at.is_some_and(|i| {
            d.entries[i..].iter().any(|e| matches!(e, Entry::Agent(a) if a.state != AgentEntryState::Working))
        });
        if done && d.shell.run == RunState::Idle {
            return (tid, d.entries);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no wake turn: {:?}", detail(c, &tid).await.entries);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn undo_takes_the_wake_turn_alone() {
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let (tid, before) = woken(&h, &c, "alone").await;
    let notice = told(&before).unwrap().clone();
    assert!(notice.checkpoint.is_some(), "its files were kept before it, as a message's are: {notice:?}");
    let first = users(&before)[0].clone();

    // Undo This Turn with no message named: the last turn is the wake turn, and it goes alone.
    let r = c.call::<ThreadUndoTurn>(ThreadUndoTurnParams { id: tid.clone(), entry_id: None }).await.unwrap();
    assert_eq!(r.turns, 1, "only the wake turn");
    assert_eq!(r.files, UndoFiles::Restored, "back to before the wake turn");
    assert_eq!(r.draft, None, "a wake turn has no words of hers to give back");
    let after = detail(&c, &tid).await.entries;
    assert!(told(&after).is_none(), "the wake turn left: {after:?}");
    assert_eq!(
        users(&after).iter().map(|u| u.id.as_str()).collect::<Vec<_>>(),
        vec![first.id.as_str()],
        "her turn stays"
    );
    assert!(after.iter().any(|e| matches!(e, Entry::Agent(_))), "and its reply");
    // The branch holds the wake turn, starting at its notice.
    let branch = detail(&c, &r.branch_id).await;
    assert_eq!(branch.shell.forked_from.and_then(|f| f.entry_id), Some(notice.id.clone()));
    assert!(told(&branch.entries).is_some());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn undo_names_the_wake_turn_and_her_turn_takes_it_with_her() {
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let (tid, before) = woken(&h, &c, "named").await;
    let notice = told(&before).unwrap().clone();
    let first = users(&before)[0].clone();
    // Named by its notice: the wake turn, and only it.
    let r = c
        .call::<ThreadUndoTurn>(ThreadUndoTurnParams { id: tid.clone(), entry_id: Some(notice.id.clone()) })
        .await
        .unwrap();
    assert_eq!(r.turns, 1);
    // Her message before it: her turn and the wake turn after it are two turns, counted as two.
    let (tid2, before2) = woken(&h, &c, "hers").await;
    let first2 = users(&before2)[0].clone();
    let r = c
        .call::<ThreadUndoTurn>(ThreadUndoTurnParams { id: tid2.clone(), entry_id: Some(first2.id.clone()) })
        .await
        .unwrap();
    assert_eq!(r.turns, 2, "her turn, then the wake turn, each a turn");
    assert_eq!(r.draft.as_deref(), Some(first2.text.as_str()));
    assert!(users(&detail(&c, &tid).await.entries).iter().any(|u| u.id == first.id));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fork_and_edit_keep_the_turns_apart() {
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let (tid, before) = woken(&h, &c, "forks").await;
    // Forked at her turn's reply: the wake turn after it is not copied.
    let first_reply =
        before.iter().find_map(|e| if let Entry::Agent(a) = e { Some(a.id.clone()) } else { None }).unwrap();
    let f = c
        .call::<ThreadFork>(ThreadForkParams { id: tid.clone(), entry_id: Some(first_reply) })
        .await
        .unwrap()
        .thread_id;
    assert!(told(&detail(&c, &f).await.entries).is_none(), "the fork stops at her turn");
    // Forked whole: the wake turn comes along as a turn of its own, its checkpoint shared with the fork.
    let g = c.call::<ThreadFork>(ThreadForkParams { id: tid.clone(), entry_id: None }).await.unwrap().thread_id;
    let copied = detail(&c, &g).await.entries;
    assert!(told(&copied).is_some_and(|n| n.checkpoint.is_some()));
    // In the fork, Undo This Turn takes that wake turn alone.
    let r = c.call::<ThreadUndoTurn>(ThreadUndoTurnParams { id: g.clone(), entry_id: None }).await.unwrap();
    assert_eq!(r.turns, 1);
    // Edit and send again her message: none of what came after it, the wake turn neither.
    let first = users(&before)[0].clone();
    let e = c
        .call::<ThreadEditResend>(ThreadEditResendParams {
            id: tid.clone(),
            entry_id: first.id.clone(),
            text: "hello instead".into(),
            ..Default::default()
        })
        .await
        .unwrap()
        .thread_id;
    assert!(told(&detail(&c, &e).await.entries).is_none());
}

#[test]
fn a_briefing_tells_a_wake_turn_as_lumens_word() {
    let mut n = NoticeEntry::new("n".into(), 2, Notice::HelpersTold);
    n.detail = Some("Lumen told Demo agent that its helper finished.".into());
    let entries = vec![
        Entry::User(UserEntry::new("u".into(), 1, "start a helper".into())),
        Entry::Notice(n),
        Entry::Agent(AgentEntry {
            id: "a".into(),
            at: 3,
            agent_id: "fake".into(),
            model: None,
            effort: None,
            state: AgentEntryState::Done,
            text: "I have my helpers' news.".into(),
            steps: vec![],
            plan: None,
            plan_at: None,
            worked_ms: None,
            failure: None,
            offers: None,
            spent: None,
            failure_kind: None,
            resets_at: None,
            goes_on: false,
        }),
    ];
    let b = lumen_engine::fork::briefing(&entries, "next");
    let (l, a) =
        (b.find("Lumen: Lumen told").expect("said as Lumen's"), b.find("You: I have my helpers' news.").unwrap());
    assert!(b.find("Person: start a helper").unwrap() < l && l < a, "{b}");
}
