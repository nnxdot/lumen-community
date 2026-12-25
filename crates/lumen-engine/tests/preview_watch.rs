//! PREVIEW.md, "Reload when the project's files change": `preview.watch` and `preview.changed`, through the client,
//! on a real folder. A change of a project's file is told once for a burst, only to the connection that watches; a
//! tool's own folders (`node_modules`, `.git`) are not changes; a watch ends with as many `false` as it had `true`,
//! and with its connection; and nothing runs while nothing changes.

mod common;

use std::time::Duration;

use common::*;
use lumen_client::{Client, ClientEvent};
use lumen_proto::*;

async fn watch(c: &Client, tid: &str, on: bool) {
    c.call::<PreviewWatch>(PreviewWatchParams { thread_id: tid.into(), on }).await.unwrap();
}

/// The `preview.changed` events for `tid` that arrive within `ms`.
async fn changes_within(ev: &mut Events, tid: &str, ms: u64) -> usize {
    let mut n = 0;
    let end = tokio::time::Instant::now() + Duration::from_millis(ms);
    while let Ok(Some(e)) = tokio::time::timeout_at(end, ev.0.recv()).await {
        if let ClientEvent::Event { event: Event::PreviewChanged(c), .. } = e
            && c.thread_id == tid
        {
            n += 1;
        }
    }
    n
}

#[tokio::test]
async fn a_change_of_the_projects_files_is_told_to_the_pane_that_watches_and_nothing_else() {
    let mut h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == PREVIEW_WATCH_FEATURE));
    let (c2, _, mut ev2) = h.client().await;
    let repo = h.repo("site");
    std::fs::create_dir_all(repo.join("src")).unwrap();
    std::fs::create_dir_all(repo.join("node_modules/.vite")).unwrap();
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    c2.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;

    watch(&c, &tid, true).await;
    // Quiet before the first change.
    assert_eq!(changes_within(&mut ev, &tid, 400).await, 0);

    // A save that writes three files is one event.
    for f in ["src/App.svelte", "src/app.css", "index.html"] {
        std::fs::write(repo.join(f), "<h1>new</h1>").unwrap();
    }
    assert_eq!(changes_within(&mut ev, &tid, 1500).await, 1, "a burst is one event");
    // Only the connection that watches hears it, though the other has the thread open.
    assert_eq!(changes_within(&mut ev2, &tid, 100).await, 0);

    // A tool's own folders are not the project's files.
    std::fs::write(repo.join("node_modules/.vite/deps.js"), "x").unwrap();
    std::fs::write(repo.join(".git/scratch"), "x").unwrap();
    std::fs::write(repo.join("src/.App.svelte.swp"), "x").unwrap();
    assert_eq!(changes_within(&mut ev, &tid, 1500).await, 0, "node_modules, .git and swap files are not changes");

    // A folder made after the watch began is watched too (on Linux each folder is watched by itself).
    std::fs::create_dir_all(repo.join("src/routes")).unwrap();
    tokio::time::sleep(Duration::from_millis(400)).await;
    let _ = changes_within(&mut ev, &tid, 1200).await;
    std::fs::write(repo.join("src/routes/page.svelte"), "<p>new page</p>").unwrap();
    assert_eq!(changes_within(&mut ev, &tid, 1800).await, 1, "a file in a new folder is a change");

    // Two panes on one connection: the watch ends with the second false.
    watch(&c, &tid, true).await;
    watch(&c, &tid, false).await;
    std::fs::write(repo.join("index.html"), "<h1>again</h1>").unwrap();
    assert_eq!(changes_within(&mut ev, &tid, 1800).await, 1, "still watched after one of two falses");
    watch(&c, &tid, false).await;
    std::fs::write(repo.join("index.html"), "<h1>and again</h1>").unwrap();
    assert_eq!(changes_within(&mut ev, &tid, 1500).await, 0, "no longer watched");

    // A connection that goes takes its watches with it.
    watch(&c2, &tid, true).await;
    assert_eq!(h.engine().engine.preview_watch_count(), 1);
    c2.close();
    let t0 = std::time::Instant::now();
    while h.engine().engine.preview_watch_count() != 0 {
        assert!(t0.elapsed() < Duration::from_secs(5), "the dropped connection's watch is still there");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    // A thread that is not there is refused.
    let r = c.call::<PreviewWatch>(PreviewWatchParams { thread_id: "t_nope".into(), on: true }).await;
    assert!(r.is_err());
    c.close();
    h.shutdown().await;
}
