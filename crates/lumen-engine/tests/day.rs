//! The day's tallies (PROTOCOL-2.md, POLISH.md 20) through the client: `inbox.day` counts the threads marked done
//! since this computer's local midnight, those that failed and are failed still, and those with an agent writing now;
//! a thread undone leaves the count, and a done time is kept across a restart. Counted on
//! read: no timer. Only the fake agent is started.

mod common;

use common::*;
use lumen_proto::*;

async fn day(c: &lumen_client::Client) -> DayTally {
    c.call::<InboxDay>(Empty {}).await.unwrap()
}

async fn done(c: &lumen_client::Client, id: &str, done: bool) {
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: id.into(), done: Some(done), ..Default::default() }).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_days_tallies() {
    let mut h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_INBOX_DAY), "the engine names inbox-day");

    // Nothing yet; the day starts at a local midnight in the last 24 hours (and 2 for a change of clock).
    let d0 = day(&c).await;
    assert_eq!((d0.done, d0.failed, d0.working), (0, 0, 0));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    assert!(d0.start <= now && now - d0.start < 26 * 3_600_000, "start {} now {now}", d0.start);

    // A thread that finishes, one that fails.
    let a = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&a).await.unwrap();
    ev.until_idle(&a).await;
    let b = c.create_thread(create(None, Access::FullAccess, "this will fail")).await.unwrap();
    c.open_thread(&b).await.unwrap();
    ev.until_idle(&b).await;
    let d = day(&c).await;
    assert_eq!((d.done, d.failed, d.working), (0, 1, 0), "one failed, none done");

    // Marked done: counted; marked done twice: still one; undone: gone.
    done(&c, &a, true).await;
    done(&c, &a, true).await;
    assert_eq!(day(&c).await.done, 1);
    done(&c, &b, true).await;
    let d = day(&c).await;
    // Round 9: a failed thread marked done is done, not failed (the Inbox showed it done and counted it failed).
    assert_eq!((d.done, d.failed), (2, 0), "a failed thread marked done is done");
    done(&c, &a, false).await;
    assert_eq!(day(&c).await.done, 1);
    done(&c, &a, true).await;

    // Kept across a restart.
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, _s, _ev) = h.client().await;
    let d = day(&c).await;
    assert_eq!((d.done, d.failed, d.working), (2, 0, 0), "after a restart");
    assert_eq!(d.done_ids.len(), 2, "the ids the figure counts");
    h.shutdown().await;
}
