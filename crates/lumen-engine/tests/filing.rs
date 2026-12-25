//! Archive, tags and folders (PROTOCOL-2.md, "Archive, tags and folders"; round 9) through the client: by hand and by
//! the clock, with the current Lumen's rule of what archives itself; tags made one form; a project's folders renamed
//! and taken away; and the day's "Done today" ids the Inbox lists. Only the fake agent is started.

mod common;

use common::*;
use lumen_client::{Client, Error};
use lumen_proto::*;

async fn shell(c: &Client, tid: &str) -> ThreadShell {
    c.call::<Sync>(Empty {}).await.unwrap().threads.into_iter().find(|t| t.id == tid).unwrap()
}

async fn update(c: &Client, p: ThreadUpdateParams) -> Result<Empty, Error> {
    c.call::<ThreadUpdate>(p).await
}

fn up(id: &str) -> ThreadUpdateParams {
    ThreadUpdateParams { id: id.into(), ..Default::default() }
}

/// A thread whose agent has finished.
async fn finished(c: &Client, ev: &mut Events, project: Option<&str>, text: &str) -> String {
    let tid = c.create_thread(create(project, Access::FullAccess, text)).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    tid
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tags_and_folders() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    for f in [FEATURE_ARCHIVE, FEATURE_TAGS, FEATURE_FOLDERS] {
        assert!(snap.engine.features.iter().any(|x| x == f), "the engine names {f}");
    }
    let dir = h.repo("app");
    let p = c.call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into(), name: None }).await.unwrap().project;
    let a = finished(&c, &mut ev, Some(&p.id), "hello").await;
    let b = finished(&c, &mut ev, Some(&p.id), "hello again").await;
    let loose = finished(&c, &mut ev, None, "no project").await;

    // Tags: one form, in the order given, repeats and empty ones dropped; the list is replaced whole.
    update(&c, ThreadUpdateParams { tags: Some(vec!["#Bug".into(), " Release  Day ".into(), "bug".into(), "#".into()]), ..up(&a) }).await.unwrap();
    assert_eq!(shell(&c, &a).await.tags, vec!["bug", "release-day"]);
    update(&c, ThreadUpdateParams { tags: Some(vec![]), ..up(&a) }).await.unwrap();
    assert!(shell(&c, &a).await.tags.is_empty(), "an empty list takes them all off");
    let many: Vec<String> = (0..13).map(|i| format!("t{i}")).collect();
    let no = update(&c, ThreadUpdateParams { tags: Some(many), ..up(&a) }).await;
    assert!(matches!(no, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{no:?}");
    let no = update(&c, ThreadUpdateParams { tags: Some(vec!["x".repeat(41)]), ..up(&a) }).await;
    assert!(matches!(no, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{no:?}");

    // Folders: a project's threads only; "" takes it out.
    update(&c, ThreadUpdateParams { folder: Some("  Spikes ".into()), ..up(&a) }).await.unwrap();
    update(&c, ThreadUpdateParams { folder: Some("Spikes".into()), ..up(&b) }).await.unwrap();
    assert_eq!(shell(&c, &a).await.folder.as_deref(), Some("Spikes"));
    let no = update(&c, ThreadUpdateParams { folder: Some("Spikes".into()), ..up(&loose) }).await;
    assert!(matches!(no, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "a thread with no project: {no:?}");
    // A refused update changes nothing else in it.
    let no = update(&c, ThreadUpdateParams { folder: Some("Spikes".into()), pinned: Some(true), ..up(&loose) }).await;
    assert!(no.is_err());
    assert!(!shell(&c, &loose).await.pinned);

    // Renamed: every thread in it moves; then taken away: they stay, out of it.
    let r = c.call::<FolderRename>(FolderRenameParams { project_id: p.id.clone(), name: "Spikes".into(), to: "Ideas".into() }).await.unwrap();
    assert_eq!(r.count, 2);
    assert_eq!(shell(&c, &b).await.folder.as_deref(), Some("Ideas"));
    let no = c.call::<FolderRename>(FolderRenameParams { project_id: p.id.clone(), name: "Spikes".into(), to: "x".into() }).await;
    assert!(matches!(no, Err(Error::Api { code: ErrorCode::NotFound, .. })), "{no:?}");
    let r = c.call::<FolderRename>(FolderRenameParams { project_id: p.id.clone(), name: "Ideas".into(), to: "".into() }).await.unwrap();
    assert_eq!(r.count, 2);
    assert_eq!(shell(&c, &a).await.folder, None);
    update(&c, ThreadUpdateParams { folder: Some("Kept".into()), tags: Some(vec!["keep".into()]), ..up(&a) }).await.unwrap();

    // Kept across a restart.
    drop(c);
    let mut h = h;
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, _s, _ev) = h.client().await;
    let s = shell(&c, &a).await;
    assert_eq!((s.folder.as_deref(), s.tags.clone()), (Some("Kept"), vec!["keep".to_string()]));
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn archive_by_hand() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let a = finished(&c, &mut ev, None, "hello").await;
    update(&c, ThreadUpdateParams { archived: Some(true), ..up(&a) }).await.unwrap();
    assert!(shell(&c, &a).await.archived);
    update(&c, ThreadUpdateParams { archived: Some(false), ..up(&a) }).await.unwrap();
    assert!(!shell(&c, &a).await.archived);

    // Not while its agent waits on the person: a request stays in view.
    let w = c.create_thread(create(None, Access::AcceptEdits, "needs a request")).await.unwrap();
    c.open_thread(&w).await.unwrap();
    ev.until_pending(&w).await;
    let no = update(&c, ThreadUpdateParams { archived: Some(true), ..up(&w) }).await;
    assert!(matches!(no, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{no:?}");
    assert!(!shell(&c, &w).await.archived);
    c.stop(&w).await.unwrap();
    ev.until_idle(&w).await;

    // A message to an archived thread brings it back.
    update(&c, ThreadUpdateParams { archived: Some(true), ..up(&a) }).await.unwrap();
    c.call::<ThreadSend>(ThreadSendParams { id: a.clone(), text: "one more".into(), attachments: None, at: None, mentions: None }).await.unwrap();
    ev.until_run_ends(&a).await;
    assert!(!shell(&c, &a).await.archived, "sending to it brings it back");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn archive_by_the_clock() {
    let h = Harness::with(|c| c.test_clock = true).await;
    let (c, _snap, mut ev) = h.client().await;
    let set = |a: AutoArchive| c.call::<SettingsSet>(SettingsSetParams { auto_archive: Some(a), ..Default::default() });
    let no = set(AutoArchive::AfterDays { days: 0 }).await;
    assert!(matches!(no, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{no:?}");

    // When the agent's done: once a device has left the thread after it finished.
    let a = finished(&c, &mut ev, None, "hello").await;
    let pinned = finished(&c, &mut ev, None, "pinned").await;
    update(&c, ThreadUpdateParams { pinned: Some(true), ..up(&pinned) }).await.unwrap();
    let r = set(AutoArchive::WhenDone).await.unwrap();
    assert_eq!(r.settings.auto_archive, AutoArchive::WhenDone);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!shell(&c, &a).await.archived, "still open on a device: not seen as done with");
    c.call::<ThreadClose>(IdParams { id: a.clone() }).await.unwrap();
    c.call::<ThreadClose>(IdParams { id: pinned.clone() }).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == a && s.thread.archived)).await;
    assert!(!shell(&c, &pinned).await.archived, "a pinned thread stays");

    // Brought back: it stays until something new happens in it.
    update(&c, ThreadUpdateParams { archived: Some(false), ..up(&a) }).await.unwrap();
    c.call::<ThreadClose>(IdParams { id: a.clone() }).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!shell(&c, &a).await.archived, "brought back stays");

    // Marked done counts as seen, without leaving it.
    let d = finished(&c, &mut ev, None, "marked done").await;
    update(&c, ThreadUpdateParams { done: Some(true), ..up(&d) }).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == d && s.thread.archived)).await;
    // Archived threads leave the day's Done list, so its figure is the list's.
    let day = c.call::<InboxDay>(Empty {}).await.unwrap();
    assert!(!day.done_ids.contains(&d));
    assert_eq!(day.done as usize, day.done_ids.len());

    // After a few quiet days: nothing happens until the clock has moved on that far.
    set(AutoArchive::AfterDays { days: 2 }).await.unwrap();
    let q = finished(&c, &mut ev, None, "quiet").await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!shell(&c, &q).await.archived);
    c.call_value("test.clock", serde_json::json!({ "advance": 2 * 86_400_000 + 1000 })).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == q && s.thread.archived)).await;
    assert!(!shell(&c, &pinned).await.archived, "a pinned thread stays");
    assert!(!shell(&c, &a).await.archived, "a thread brought back stays");

    // Off: nothing more is archived.
    set(AutoArchive::Off).await.unwrap();
    let off = finished(&c, &mut ev, None, "off").await;
    c.call_value("test.clock", serde_json::json!({ "advance": 3 * 86_400_000 })).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!shell(&c, &off).await.archived);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn done_today_is_one_list() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let a = finished(&c, &mut ev, None, "hello").await;
    let b = finished(&c, &mut ev, None, "this will fail").await;
    let x = finished(&c, &mut ev, None, "archived").await;
    for t in [&a, &x] {
        update(&c, ThreadUpdateParams { done: Some(true), ..up(t) }).await.unwrap();
    }
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    update(&c, ThreadUpdateParams { done: Some(true), ..up(&b) }).await.unwrap();
    update(&c, ThreadUpdateParams { archived: Some(true), ..up(&x) }).await.unwrap();
    let d = c.call::<InboxDay>(Empty {}).await.unwrap();
    // Newest done first; the archived one has left; the failed one marked done is done, not failed.
    assert_eq!(d.done_ids, vec![b.clone(), a.clone()]);
    assert_eq!((d.done, d.failed), (2, 0));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auto_done_keeps_pinned_and_reopened_threads() {
    let h = Harness::with(|c| c.test_clock = true).await;
    let (c, _, mut ev) = h.client().await;
    let a = finished(&c, &mut ev, None, "hello").await;
    let b = finished(&c, &mut ev, None, "pinned").await;
    update(&c, ThreadUpdateParams { pinned: Some(true), ..up(&b) }).await.unwrap();
    c.call::<SettingsSet>(SettingsSetParams {
        auto_done: Some(AutoDone { days: 2, merged: false }),
        ..Default::default()
    }).await.unwrap();
    assert!(!shell(&c, &a).await.done);
    c.call_value("test.clock", serde_json::json!({"advance": 2 * 86_400_000 + 1000})).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == a && s.thread.done)).await;
    assert!(!shell(&c, &b).await.done);
    update(&c, ThreadUpdateParams { done: Some(false), ..up(&a) }).await.unwrap();
    c.call_value("test.clock", serde_json::json!({"advance": 86_400_000})).await.unwrap();
    assert!(!shell(&c, &a).await.done);
}
