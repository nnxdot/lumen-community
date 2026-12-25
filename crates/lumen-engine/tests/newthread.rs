//! Round 9, lane newthread (PROTOCOL-2.md): a search says who said what it found, and a thread mentioned with "@"
//! carries its context to the agent while the message is kept as written. Against an engine with the fake agent.

mod common;

use common::*;
use lumen_proto::*;

async fn send_and_wait(c: &lumen_client::Client, ev: &mut Events, tid: &str, text: &str) {
    c.send(tid, text).await.unwrap();
    ev.until_run_ends(tid).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_search_says_who_said_it() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let a = c.create_thread(create(None, Access::FullAccess, "the walrus counts uploads")).await.unwrap();
    ev.until_run_ends(&a).await;
    let r = c.call::<SearchThreads>(SearchParams { query: "walrus".into(), limit: 10 }).await.unwrap();
    // The person's words, and the fake agent's echo of them.
    let you = r.hits.iter().find(|h| h.said_by == Some(SaidBy::User)).expect("the person's words");
    assert_eq!(you.thread_id, a);
    assert!(you.agent_id.is_none());
    let agent = r.hits.iter().find(|h| h.said_by == Some(SaidBy::Agent)).expect("the agent's echo");
    assert_eq!(agent.agent_id.as_deref(), Some("fake"));
    // A title hit says nobody.
    let c2 = c.create_thread(create(None, Access::FullAccess, "x")).await.unwrap();
    ev.until_run_ends(&c2).await;
    c.call::<ThreadUpdate>(ThreadUpdateParams {
        id: c2.clone(),
        title: Some("Narwhal title".into()),
        ..Default::default()
    })
    .await
    .unwrap();
    let r = c.call::<SearchThreads>(SearchParams { query: "narwhal".into(), limit: 10 }).await.unwrap();
    assert!(r.hits.iter().any(|h| h.thread_id == c2 && h.entry_id.is_none() && h.said_by.is_none()), "{r:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_mentioned_thread_carries_its_last_answer() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let a = c.create_thread(create(None, Access::FullAccess, "the otter checksum")).await.unwrap();
    ev.until_run_ends(&a).await;
    let b = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
    ev.until_run_ends(&b).await;
    let said =
        format!("given @[Otters](lumen:thread/{a}) and @[Gone](lumen:thread/t-nope) and @[Here](lumen:thread/{b})");
    send_and_wait(&c, &mut ev, &b, &said).await;
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: b.clone(), limit: None }).await.unwrap();
    // The message is kept as written.
    let mine =
        d.entries.iter().rev().find_map(|e| if let Entry::User(u) = e { Some(u.text.clone()) } else { None }).unwrap();
    assert_eq!(mine, said);
    // The agent read the mentions as words and, under the message, what each carries.
    let reply =
        d.entries.iter().rev().find_map(|e| if let Entry::Agent(x) = e { Some(x.text.clone()) } else { None }).unwrap();
    assert!(reply.contains("given @Otters and @Gone and @Here"), "{reply}");
    assert!(!reply.contains("lumen:thread/"), "{reply}");
    assert!(reply.contains("Context from another Lumen thread, \u{201c}"), "{reply}");
    assert!(reply.contains("Its last answer:\nYou said: the otter checksum"), "{reply}");
    assert!(reply.contains("\u{201c}Gone\u{201d}.\nIt is not on this computer."), "{reply}");
    assert!(reply.contains("It is this thread."), "{reply}");
}
