//! Round 27 (lane lists, Sam's 96): her own order of the Inbox and Threads is kept with the settings (`listOrders`),
//! said by the engine's features, sent to every connection, kept across a restart, and a wrong list changes nothing.

mod common;

use common::*;
use lumen_client::{Client, Error};
use lumen_proto::*;

async fn set(c: &Client, p: SettingsSetParams) -> Result<SettingsReply, Error> {
    c.call::<SettingsSet>(p).await
}

fn ids(v: &[&str]) -> Vec<Id> {
    v.iter().map(|s| s.to_string()).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn her_order_is_kept_sent_and_checked() {
    let mut h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_LIST_ORDER));
    assert!(snap.settings.as_ref().unwrap().list_orders.is_empty());

    // A thread another computer has may be in it too; given twice, it is kept once, in its first place.
    let given = ListOrders { inbox: ids(&["t2", " t1 ", "t2"]), threads: ids(&["far-1"]) };
    let want = ListOrders { inbox: ids(&["t2", "t1"]), threads: ids(&["far-1"]) };
    let r = set(&c, SettingsSetParams { list_orders: Some(given), ..Default::default() }).await.unwrap();
    assert_eq!(r.settings.list_orders, want);
    let evs = ev.until(|e| matches!(e, Event::Settings(_))).await;
    assert!(matches!(evs.last(), Some(Event::Settings(s)) if s.settings.list_orders == want));

    // One wrong id changes nothing.
    let bad = ListOrders { inbox: ids(&[""]), threads: vec![] };
    let r = set(&c, SettingsSetParams { list_orders: Some(bad), ..Default::default() }).await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{r:?}");
    assert_eq!(c.call::<SettingsGet>(Empty {}).await.unwrap().settings.list_orders, want);

    // Another setting leaves it as it is.
    let r = set(&c, SettingsSetParams { default_worktree: Some(true), ..Default::default() }).await.unwrap();
    assert_eq!(r.settings.list_orders, want);

    // After a restart: as it was.
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, snap, _ev) = h.client().await;
    assert_eq!(snap.settings.as_ref().map(|s| &s.list_orders), Some(&want));

    // `{}` is the usual order again.
    let r = set(&c, SettingsSetParams { list_orders: Some(ListOrders::default()), ..Default::default() }).await.unwrap();
    assert!(r.settings.list_orders.is_empty());
}
