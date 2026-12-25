//! Round 15, item 6: a row says "Asks to run" only while its thread holds a request. Every way a request leaves the
//! Needs you list, as every device sees it: answered here, answered on another device, stopped, the engine restarted
//! with one waiting, archived (refused while it waits), and a row an older engine left stale, healed at the next start.
//! The Demo agent only.

mod common;

use common::*;
use lumen_client::Error;
use lumen_proto::*;

fn asks(s: &ThreadShell) -> bool {
    matches!(s.attention.kind, AttentionKind::Request | AttentionKind::Question)
}

/// The newest shell of the thread in what was seen.
fn last_shell<'a>(evs: &'a [Event], tid: &str) -> Option<&'a ThreadShell> {
    shells(evs, tid).into_iter().last()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn answered_on_another_device_clears_the_row_on_every_device() {
    let h = Harness::new().await;
    let (c1, _s, mut ev1) = h.client().await;
    let (c2, _s, mut ev2) = h.client().await;
    let tid = c1.create_thread(create(None, Access::Plan, "request")).await.unwrap();
    c1.open_thread(&tid).await.unwrap();
    c2.open_thread(&tid).await.unwrap();
    let pd = ev1.until_pending(&tid).await;
    ev2.until_pending(&tid).await;
    let d = c1.open_thread(&tid).await.unwrap();
    assert_eq!(d.shell.attention.kind, AttentionKind::Request);
    assert_eq!(d.shell.attention.pending_id.as_deref(), pd.id());
    // The other device answers it.
    c2.answer(PendingAnswerParams { id: pd.id().unwrap().into(), decision: Some(Decision::Allow), ..Default::default() })
        .await
        .unwrap();
    // This device hears it gone, and its row no longer asks, before the turn ends.
    let evs = ev1.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && !asks(&s.thread))).await;
    assert!(evs.iter().any(|e| matches!(e, Event::PendingGone(g) if Some(g.id.as_str()) == pd.id())));
    let evs = ev1.until_idle(&tid).await;
    assert!(!asks(last_shell(&evs, &tid).unwrap()));
    let d = c1.open_thread(&tid).await.unwrap();
    assert!(d.pending.is_empty() && !asks(&d.shell));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn answered_here_and_stopped_leave_no_request_in_the_lists() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    // Answered here.
    let t1 = c.create_thread(create(None, Access::Plan, "request")).await.unwrap();
    c.open_thread(&t1).await.unwrap();
    let pd = ev.until_pending(&t1).await;
    c.answer(PendingAnswerParams { id: pd.id().unwrap().into(), decision: Some(Decision::Deny), ..Default::default() })
        .await
        .unwrap();
    ev.until_idle(&t1).await;
    // Stopped while it waits.
    let t2 = c.create_thread(create(None, Access::Plan, "request")).await.unwrap();
    c.open_thread(&t2).await.unwrap();
    ev.until_pending(&t2).await;
    c.stop(&t2).await.unwrap();
    let evs = ev.until_idle(&t2).await;
    assert_eq!(last_shell(&evs, &t2).unwrap().attention.kind, AttentionKind::Stopped);
    // The next look (a device that comes back) agrees.
    let (_c2, snap, _ev2) = h.client().await;
    for id in [&t1, &t2] {
        let s = snap.threads.iter().find(|s| &s.id == id).unwrap();
        assert!(!asks(s), "{id}: {:?}", s.attention);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn archiving_waits_for_the_request_and_then_nothing_asks() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "request")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_pending(&tid).await;
    let p = ThreadUpdateParams { id: tid.clone(), archived: Some(true), ..Default::default() };
    let r = c.call::<ThreadUpdate>(p.clone()).await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{r:?}");
    c.stop(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    c.call::<ThreadUpdate>(p).await.unwrap();
    let d = c.open_thread(&tid).await.unwrap();
    assert!(d.shell.archived && !asks(&d.shell) && d.pending.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_restart_with_a_request_waiting_ends_it_everywhere() {
    let mut h = Harness::new().await;
    let tid = {
        let (c, _s, mut ev) = h.client().await;
        let tid = c.create_thread(create(None, Access::Plan, "request")).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        ev.until_pending(&tid).await;
        tid
    };
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, snap, _ev) = h.client().await;
    let s = snap.threads.iter().find(|s| s.id == tid).unwrap();
    assert!(!asks(s) && s.run == RunState::Idle, "{:?} {:?}", s.attention, s.run);
    let d = c.open_thread(&tid).await.unwrap();
    assert!(d.pending.is_empty() && !asks(&d.shell));
}

/// What an older engine could leave: a row that names a request its thread no longer holds, kept on disk.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stale_row_an_older_engine_left_heals_at_the_next_start() {
    let mut h = Harness::new().await;
    let tid = {
        let (c, _s, mut ev) = h.client().await;
        let tid = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        ev.until_run_ends(&tid).await;
        tid
    };
    h.shutdown().await;
    {
        let db = rusqlite::Connection::open(h.home().join("lumen-next.db")).unwrap();
        let json: String = db.query_row("SELECT json FROM threads WHERE id=?1", [&tid], |r| r.get(0)).unwrap();
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        v["shell"]["attention"] =
            serde_json::json!({"kind": "request", "at": 1, "pendingId": "q-gone", "tool": "run", "detail": "npm test"});
        v["shell"]["run"] = serde_json::json!("idle");
        db.execute("UPDATE threads SET json=?2 WHERE id=?1", rusqlite::params![tid, v.to_string()]).unwrap();
    }
    h.running = Some(engine_at(&h.home()).await);
    let (c, snap, _ev) = h.client().await;
    let s = snap.threads.iter().find(|s| s.id == tid).unwrap();
    assert_eq!(s.attention.kind, AttentionKind::Stopped, "{:?}", s.attention);
    assert!(s.attention.pending_id.is_none());
    let d = c.open_thread(&tid).await.unwrap();
    assert!(d.pending.is_empty() && !asks(&d.shell));
    // And it stays healed: the next start reads what was kept.
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (_c, snap, _ev) = h.client().await;
    assert!(!asks(snap.threads.iter().find(|s| s.id == tid).unwrap()));
}
