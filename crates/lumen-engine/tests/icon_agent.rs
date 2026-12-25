//! Round 23, lane small (docs/ICONS.md "Set by an agent" and "Seen by itself"). Sam, 2026-12-04: "agents should be
//! able to set a project icon and have it automatically refresh on lumen". Claude Code had copied a favicon.svg to the
//! top of her project; Lumen did not show it until a restart, and no tool of the agent's could make it look again.
//!
//! - `set_project_icon` with a path: a picture inside the thread's own project becomes its icon (picked, `inFolder`),
//!   told to every client by the `project` event; a path out of the folder, a file that is no picture and a call at
//!   Plan are refused with nothing changed; without a path the folder is looked in again.
//! - While a thread of the project works, a favicon that appears, changes or goes at a usual place is seen within a
//!   few seconds, and the picked file inside the folder is read again when it changes; a letter she chose and a file
//!   she picked from outside the folder are never replaced by it.
//!
//! The Demo agent only (its `tool:` lines and `slow`); nothing leaves this computer.

mod common;

use std::time::Duration;

use common::*;
use lumen_client::Client;
use lumen_proto::*;

const SVG_A: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="7" fill="#6a4cff"/></svg>"##;
const SVG_B: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect width="16" height="16" fill="#2b4c8c"/></svg>"##;
const SVG_C: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M0 0h16L8 16z" fill="#c03"/></svg>"##;

fn put(dir: &std::path::Path, rel: &str, text: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

async fn add(c: &Client, dir: &std::path::Path) -> Project {
    c.call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project
}

async fn project(c: &Client, pid: &str) -> Project {
    c.call::<lumen_proto::Sync>(Empty {}).await.unwrap().projects.into_iter().find(|p| p.id == pid).unwrap()
}

/// Waits (up to `secs`) until the project is as `f` wants it; the project then, or a panic naming `what`.
async fn until_project(c: &Client, pid: &str, secs: u64, what: &str, f: impl Fn(&Project) -> bool) -> Project {
    let end = tokio::time::Instant::now() + Duration::from_secs(secs);
    loop {
        let p = project(c, pid).await;
        if f(&p) {
            return p;
        }
        if tokio::time::Instant::now() > end {
            panic!("{what}: {:?}", p.icon);
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// A thread of the project at `access` whose message is `text`, run to its end; its reply's text.
async fn run(c: &Client, ev: &mut Events, pid: &str, access: Access, text: &str) -> String {
    let tid = c.create_thread(create(Some(pid), access, text)).await.unwrap();
    reply(c, ev, &tid).await
}

/// The thread's run waited out; its last reply's words, read from the thread.
async fn reply(c: &Client, ev: &mut Events, tid: &str) -> String {
    ev.until_run_ends(tid).await;
    let d = c.open_thread(tid).await.unwrap();
    c.call::<ThreadClose>(IdParams { id: tid.to_string() }).await.unwrap();
    d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None }).unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_sets_its_project_s_icon_and_every_client_hears_it() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let dir = h.repo("certael");
    // Like Certael: the icon two folders deep, where the engine does not look by itself.
    put(&dir, "Website/public/favicon.svg", SVG_A);
    put(&dir, "notes.txt", "not a picture\n");
    let p = add(&c, &dir).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(project(&c, &p.id).await.icon.is_none(), "nothing at a usual place");

    // At Plan it changes nothing.
    let said = run(&c, &mut ev, &p.id, Access::Plan, r#"tool: set_project_icon {"path":"Website/public/favicon.svg"}"#).await;
    assert!(said.contains("does not allow"), "{said}");
    assert!(project(&c, &p.id).await.icon.is_none());

    // From Auto-edit: the picture becomes the icon, picked from inside the folder, and the event tells every client.
    ev.drain();
    let said =
        run(&c, &mut ev, &p.id, Access::AcceptEdits, r#"tool: set_project_icon {"path":"Website/public/favicon.svg"}"#)
            .await;
    assert!(said.contains("is now Website/public/favicon.svg"), "{said}");
    let got = project(&c, &p.id).await;
    let icon = got.icon.clone().expect("an icon");
    assert_eq!((icon.from, icon.name.as_str(), icon.in_folder), (IconFrom::Picked, "Website/public/favicon.svg", true));
    let bytes = c.call::<ProjectIconGet>(IdParams { id: p.id.clone() }).await.unwrap();
    assert_eq!(bytes.mime, "image/svg+xml");
    // In the wire form it is `inFolder: true`.
    let wire = serde_json::to_value(&icon).unwrap();
    assert_eq!(wire["inFolder"], true);

    // Refused, nothing changed: out of the folder, absolute elsewhere, not a picture, not there.
    let outside = h.tmp.path().join("elsewhere.svg");
    std::fs::write(&outside, SVG_B).unwrap();
    for path in ["../elsewhere.svg", outside.to_str().unwrap(), "notes.txt", "missing.png"] {
        let line = format!("tool: set_project_icon {}", serde_json::json!({ "path": path }));
        let said = run(&c, &mut ev, &p.id, Access::FullAccess, &line).await;
        assert!(said.contains("The icon was not set"), "{path}: {said}");
        assert_eq!(project(&c, &p.id).await.icon, Some(icon.clone()), "{path}");
    }

    // Without a path: the folder looked in again, her pick let go; a favicon at the top is found.
    put(&dir, "favicon.svg", SVG_B);
    let said = run(&c, &mut ev, &p.id, Access::AcceptEdits, "tool: set_project_icon {}").await;
    assert!(said.contains("found favicon.svg"), "{said}");
    let got = project(&c, &p.id).await.icon.unwrap();
    assert_eq!((got.from, got.name.as_str(), got.in_folder), (IconFrom::Found, "favicon.svg", false));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_thread_with_no_project_and_a_bot_have_none() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "tool: set_project_icon {}")).await.unwrap();
    let said = reply(&c, &mut ev, &tid).await;
    assert!(said.contains("has no project"), "{said}");
    let t = lumen_engine::tools::tool("set_project_icon").unwrap();
    assert!(t.threads && !t.bots, "a thread's tool only");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_icon_is_seen_while_a_thread_works_and_a_choice_by_hand_is_kept() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let wait = lumen_engine::icons::WATCH_EVERY.as_secs() * 3 + 2;

    // A: no icon; the agent writes favicon.svg at the top while it works.
    let a = h.repo("found");
    let pa = add(&c, &a).await;
    // B: she chose the letter.
    let b = h.repo("letter");
    put(&b, "icon.svg", SVG_A);
    let pb = add(&c, &b).await;
    until_project(&c, &pb.id, 5, "B found first", |p| p.icon.is_some()).await;
    c.call::<ProjectIconSet>(ProjectIconSetParams { id: pb.id.clone(), path: None, letter: Some(true) }).await.unwrap();
    // C: she picked a file from outside the folder.
    let cdir = h.repo("outside-pick");
    let pick = h.tmp.path().join("her-pick.svg");
    std::fs::write(&pick, SVG_C).unwrap();
    let pc = add(&c, &cdir).await;
    let p = c
        .call::<ProjectIconSet>(ProjectIconSetParams {
            id: pc.id.clone(),
            path: Some(pick.to_string_lossy().into()),
            letter: None,
        })
        .await
        .unwrap()
        .project;
    let c_icon = p.icon.clone().unwrap();
    assert!(!c_icon.in_folder);
    // D: she picked a file inside the folder; it changes while a thread works.
    let d = h.repo("inside-pick");
    put(&d, "brand/mark.svg", SVG_A);
    let pd = add(&c, &d).await;
    let d_icon = c
        .call::<ProjectIconSet>(ProjectIconSetParams { id: pd.id.clone(), path: Some("brand/mark.svg".into()), letter: None })
        .await
        .unwrap()
        .project
        .icon
        .unwrap();
    assert!(d_icon.in_folder);

    // A slow turn in each, so each project has a thread at work.
    let mut tids = vec![];
    for pid in [&pa.id, &pb.id, &pc.id, &pd.id] {
        let tid = c.create_thread(create(Some(pid), Access::FullAccess, "slow")).await.unwrap();
        tids.push(tid);
    }
    for pid in [&pa.id, &pb.id, &pc.id, &pd.id] {
        until_project(&c, pid, 10, "working", |p| p.working > 0).await;
    }
    tokio::time::sleep(lumen_engine::icons::WATCH_EVERY).await;

    put(&a, "favicon.svg", SVG_A);
    put(&b, "favicon.svg", SVG_B);
    put(&cdir, "favicon.svg", SVG_B);
    put(&d, "brand/mark.svg", SVG_B);
    put(&d, "favicon.svg", SVG_C);

    let got = until_project(&c, &pa.id, wait, "A's new favicon seen while it works", |p| p.icon.is_some()).await;
    assert_eq!(got.icon.as_ref().unwrap().name, "favicon.svg");
    let v1 = got.icon.unwrap().v;
    // It changes again: a new version.
    put(&a, "favicon.svg", SVG_B);
    let got = until_project(&c, &pa.id, wait, "A's changed favicon", |p| p.icon.as_ref().is_some_and(|i| i.v != v1)).await;
    let v2 = got.icon.unwrap().v;
    let got = until_project(&c, &pd.id, wait, "D's picked file read again", |p| {
        p.icon.as_ref().is_some_and(|i| i.v != d_icon.v)
    })
    .await;
    let i = got.icon.unwrap();
    assert_eq!((i.from, i.name.as_str(), i.in_folder), (IconFrom::Picked, "brand/mark.svg", true), "D keeps her pick");
    let _ = v2;

    // The favicon goes while it still works: A shows its letter again.
    std::fs::remove_file(a.join("favicon.svg")).unwrap();
    until_project(&c, &pa.id, wait, "A's favicon gone", |p| p.icon.is_none()).await;

    // B's letter and C's outside pick are never replaced.
    tokio::time::sleep(lumen_engine::icons::WATCH_EVERY * 2).await;
    let b_now = project(&c, &pb.id).await;
    assert!(b_now.icon_letter && b_now.icon.is_none(), "{:?}", b_now.icon);
    assert_eq!(project(&c, &pc.id).await.icon, Some(c_icon));

    // At the turn's end: a file written as the turn ends is seen once more after it.
    put(&a, "icon.svg", SVG_C);
    for tid in &tids {
        c.call::<ThreadStop>(IdParams { id: tid.clone() }).await.unwrap();
    }
    let got = until_project(&c, &pa.id, wait, "A's icon written as the turn ended", |p| p.icon.is_some()).await;
    assert_eq!(got.icon.unwrap().name, "icon.svg");
    let _ = ev.drain();
}
