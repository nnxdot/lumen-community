//! Round 9 (PROTOCOL-2.md, `thread.requeue`'s `to`): a queued message moved to another place in the queue, and the
//! queue sent in its order. Through `lumen-client`, against an engine with the fake agent.

mod common;

use common::*;
use lumen_proto::*;

async fn order(c: &lumen_client::Client, tid: &str) -> Vec<String> {
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap();
    d.queue.into_iter().map(|q| q.text).collect()
}

async fn moved(c: &lumen_client::Client, tid: &str, qid: &str, to: u32) {
    c.call::<ThreadRequeue>(ThreadRequeueParams { id: tid.into(), queued_id: qid.into(), text: None, at: None, to: Some(to) })
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_queued_message_moves_and_the_queue_goes_in_its_order() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == feature::QUEUE_ORDER));
    let tid = c.create_thread(create(None, Access::FullAccess, "first words")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    // A slow reply, and three sent while it runs: they wait, in the order sent.
    c.send(&tid, "slow").await.unwrap();
    for t in ["one", "two", "three"] {
        assert!(c.send(&tid, t).await.unwrap());
    }
    assert_eq!(order(&c, &tid).await, ["one", "two", "three"]);
    let q = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap().queue;
    let id_of = |t: &str| q.iter().find(|x| x.text == t).unwrap().id.clone();
    // To the front, then past the end (the end), then to the front again.
    moved(&c, &tid, &id_of("three"), 0).await;
    assert_eq!(order(&c, &tid).await, ["three", "one", "two"]);
    moved(&c, &tid, &id_of("one"), 99).await;
    assert_eq!(order(&c, &tid).await, ["three", "two", "one"]);
    moved(&c, &tid, &id_of("two"), 0).await;
    assert_eq!(order(&c, &tid).await, ["two", "three", "one"]);
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
    assert_eq!(d.shell.queued, 3);
    // An unknown message is not found, and nothing moves.
    let none = c
        .call::<ThreadRequeue>(ThreadRequeueParams { id: tid.clone(), queued_id: "u-nope".into(), text: None, at: None, to: Some(0) })
        .await;
    assert!(none.is_err());
    assert_eq!(order(&c, &tid).await, ["two", "three", "one"]);
    // Stopped, the queue is held; a move ends the hold, and they go in the queue's order, one turn each.
    c.stop(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    assert_eq!(order(&c, &tid).await, ["two", "three", "one"]);
    moved(&c, &tid, &id_of("one"), 2).await;
    let mut said = Vec::new();
    while said.len() < 3 {
        for e in ev.until_run_ends(&tid).await {
            if let Event::Entry(EntryEvent { entry: Entry::User(u), .. }) = e {
                said.push(u.text);
            }
        }
    }
    assert_eq!(said, ["two", "three", "one"]);
    assert!(order(&c, &tid).await.is_empty());
}
