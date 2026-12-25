//! r23-inbox (naming.rs): a new thread is named in plain words after its first reply, by one small request to its own
//! agent that no device is shown; a title set by hand is never changed; the setting turns it off; a failed request
//! leaves the title. Against an engine with the fake agent only (it answers the request with a title made from what
//! she wrote), so no real agent and no real service is reached.

mod common;

use common::*;
use lumen_proto::*;
use std::time::Duration;

fn titled<'a>(evs: &'a [Event], tid: &str) -> Vec<&'a str> {
    evs.iter()
        .filter_map(|e| match e {
            Event::Shell(s) if s.thread.id == tid => Some(s.thread.title.as_str()),
            _ => None,
        })
        .collect()
}

async fn title_of(c: &lumen_client::Client, tid: &str) -> String {
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    snap.threads.iter().find(|t| t.id == tid).map(|t| t.title.clone()).unwrap_or_default()
}

/// Gives a namer that would answer time to, then says what arrived.
async fn settle(ev: &mut Events) -> Vec<Event> {
    tokio::time::sleep(Duration::from_millis(800)).await;
    ev.drain()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_thread_is_named_after_its_first_reply_and_nobody_sees_the_request() {
    let h = Harness::with(|c| c.naming = true).await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_THREAD_NAMES));
    assert_eq!(snap.settings.as_ref().unwrap().name_threads, None, "on unless turned off");
    let tid = c.create_thread(create(None, Access::AcceptEdits, "can u make opus 5.5 say hi")).await.unwrap();
    assert_eq!(title_of(&c, &tid).await, "can u make opus 5.5 say hi");
    ev.until_run_ends(&tid).await;
    let evs = ev
        .until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.title == "Make opus 5.5 say hi"))
        .await;
    // The request was never shown: no side event, no shell of another thread, nothing in side.list.
    let mut all = evs;
    all.extend(settle(&mut ev).await);
    assert!(
        !all.iter().any(|e| matches!(e, Event::Side(_) | Event::SideGone(_))),
        "{:?}",
        all.iter().map(Event::name).collect::<Vec<_>>()
    );
    assert!(all.iter().all(|e| !matches!(e, Event::Shell(s) if s.thread.id != tid)));
    let sides = c.call::<SideList>(SideListParams { thread_id: tid.clone() }).await.unwrap().sides;
    assert!(sides.is_empty());
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert_eq!(snap.threads.len(), 1, "only the thread itself");
    // What she typed stays as the first message.
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
    assert!(matches!(&d.entries[0], Entry::User(u) if u.text == "can u make opus 5.5 say hi"));

    // Once: a second reply leaves the title as it is.
    c.send(&tid, "and again").await.unwrap();
    ev.until_run_ends(&tid).await;
    let later = settle(&mut ev).await;
    assert!(titled(&later, &tid).iter().all(|t| *t == "Make opus 5.5 say hi"), "{:?}", titled(&later, &tid));
    assert_eq!(title_of(&c, &tid).await, "Make opus 5.5 say hi");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_title_set_by_hand_is_never_named_over() {
    let h = Harness::with(|c| c.naming = true).await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::AcceptEdits, "please tell me about caches")).await.unwrap();
    c.call::<ThreadUpdate>(ThreadUpdateParams {
        id: tid.clone(),
        title: Some("My cache notes".into()),
        ..Default::default()
    })
    .await
    .unwrap();
    ev.until_run_ends(&tid).await;
    settle(&mut ev).await;
    assert_eq!(title_of(&c, &tid).await, "My cache notes");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_setting_turns_naming_off_and_a_failed_request_leaves_the_title() {
    let h = Harness::with(|c| c.naming = true).await;
    let (c, _snap, mut ev) = h.client().await;
    let r = c.call::<SettingsSet>(SettingsSetParams { name_threads: Some(false), ..Default::default() }).await.unwrap();
    assert_eq!(r.settings.name_threads, Some(false));
    let tid = c.create_thread(create(None, Access::AcceptEdits, "can you say hi to my mac")).await.unwrap();
    ev.until_run_ends(&tid).await;
    settle(&mut ev).await;
    assert_eq!(title_of(&c, &tid).await, "can you say hi to my mac");

    // Back on (absent again), and a request that fails: the title stays, and the request is gone.
    let r = c.call::<SettingsSet>(SettingsSetParams { name_threads: Some(true), ..Default::default() }).await.unwrap();
    assert_eq!(r.settings.name_threads, None);
    let tid2 = c.create_thread(create(None, Access::AcceptEdits, "the namer breaks on this one")).await.unwrap();
    ev.until_run_ends(&tid2).await;
    settle(&mut ev).await;
    assert_eq!(title_of(&c, &tid2).await, "the namer breaks on this one");
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert_eq!(snap.threads.len(), 2);
}
