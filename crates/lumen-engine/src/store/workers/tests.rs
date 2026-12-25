use super::*;
use futures_util::FutureExt;
use lumen_proto::{Entry, UserEntry};
use std::{path::PathBuf, time::Duration};
use tokio::time::timeout;

const WAIT: Duration = Duration::from_secs(5);

struct Temp(PathBuf);
impl Temp {
    fn open() -> (Self, Store) {
        let path = std::env::temp_dir().join(crate::util::new_id("lumen-store"));
        std::fs::create_dir(&path).unwrap();
        let (store, _) = Store::open(&path.join("test.db")).unwrap();
        (Self(path), store)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn user(id: &str, text: &str) -> Entry {
    Entry::User(UserEntry::new(id.into(), 10, text.into()))
}

#[tokio::test]
async fn a_search_snapshot_does_not_block_paging_or_writes() {
    let (_dir, store) = Temp::open();
    store.put_entry("t", 0, &user("a", "needle"));
    let (ready, started) = oneshot::channel();
    let (release, wait) = mpsc::channel();
    let mut search = Box::pin(store.query(Reader::Search, move |db| {
        assert!(db.is_readonly("main")?);
        let count = || db.query_row("SELECT count(*) FROM said WHERE said MATCH 'needle'", [], |r| r.get::<_, i64>(0));
        ready.send(count()?).unwrap();
        wait.recv_timeout(WAIT).unwrap();
        count()
    }));
    assert!(search.as_mut().now_or_never().is_none());
    assert_eq!(timeout(WAIT, started).await.unwrap().unwrap(), 1);
    timeout(WAIT, async {
        store.put_entry("t", 1, &user("b", "needle again"));
        assert!(store.query(Reader::History, |db| db.is_readonly("main")).await.unwrap());
        let page = store.entries_before("t", "b", 1).await.unwrap().unwrap();
        assert_eq!(page, (vec![user("a", "needle")], false));
        store.flush().await;
    })
    .await
    .unwrap();
    release.send(()).unwrap();
    assert_eq!(search.await.unwrap(), 1);
    assert_eq!(store.search("needle".into(), 10).await.unwrap().len(), 2);
}

#[tokio::test]
async fn cancellation_skips_queued_work_and_interrupts_only_the_running_search() {
    let (_dir, store) = Temp::open();
    store.put_entry("t", 0, &user("a", "needle"));
    let (ready, started) = oneshot::channel();
    let (release, wait) = mpsc::channel();
    let (tx, interrupted) = oneshot::channel();
    let mut running = Box::pin(store.query(Reader::Search, move |db| {
        ready.send(()).unwrap();
        wait.recv_timeout(WAIT).unwrap();
        let sql = "WITH RECURSIVE nums(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM nums WHERE n<100000)
                   SELECT sum(n) FROM nums";
        let err = db.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_err();
        tx.send(err.sqlite_error_code()).unwrap();
        Ok(())
    }));
    assert!(running.as_mut().now_or_never().is_none());
    timeout(WAIT, started).await.unwrap().unwrap();
    let (tx, called) = oneshot::channel();
    let mut queued = Box::pin(store.query(Reader::Search, move |_| {
        tx.send(()).unwrap();
        Ok(())
    }));
    assert!(queued.as_mut().now_or_never().is_none());
    drop(queued);
    drop(running);
    release.send(()).unwrap();
    assert_eq!(timeout(WAIT, interrupted).await.unwrap().unwrap(), Some(rusqlite::ErrorCode::OperationInterrupted));
    assert!(timeout(WAIT, called).await.unwrap().is_err());
    assert_eq!(store.search("needle".into(), 5).await.unwrap().len(), 1);
}

#[tokio::test]
async fn first_read_after_a_large_batch_sees_the_commit_and_checkpoint_truncates_wal() {
    let (dir, store) = Temp::open();
    for i in 0..1100 {
        store.put_unindexed_entry("t", i, &user(&i.to_string(), "common"));
    }
    let last = user("last", "uncommon");
    store.put_unindexed_entry("t", 1100, &last);
    let (hits, page) = tokio::join!(store.search("uncommon".into(), 1), store.entries_newest("t", 1101, 1));
    assert_eq!(hits.unwrap()[0].entry_id, "last");
    assert_eq!(page.unwrap(), (vec![last], true));
    store.checkpoint().await;
    assert_eq!(std::fs::metadata(dir.0.join("test.db-wal")).unwrap().len(), 0);
}

#[tokio::test]
async fn limited_search_preserves_rank_snippets_and_authors() {
    let (_dir, store) = Temp::open();
    let reply: Entry = serde_json::from_value(serde_json::json!({
        "type":"agent", "id":"b", "at":12, "agentId":"fake", "state":"done",
        "text":"needle needle needle", "steps":[]
    }))
    .unwrap();
    store.put_fresh_entries(
        "t",
        0,
        vec![user("a", "needle in a very large haystack"), reply, user("c", "needle once")],
    );
    let hits = store.search("needle".into(), 2).await.unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].entry_id, "b");
    assert_eq!(hits[0].snippet, "needle needle needle");
    assert_eq!(hits[0].kind.as_deref(), Some("agent"));
    assert_eq!(hits[0].agent_id.as_deref(), Some("fake"));
    assert_eq!(hits[1].entry_id, "c");
    assert_eq!(hits[1].kind.as_deref(), Some("user"));
}
