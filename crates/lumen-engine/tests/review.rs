//! Review from git, in temporary repositories: modified, added, deleted, renamed, binary and CRLF
//! files, a 4,000-line diff in pages, Viewed marks, comments sent back, and a folder that is not
//! a repository.

mod common;

use common::*;
use lumen_client::Error;
use lumen_proto::*;

async fn thread_in(c: &lumen_client::Client, ev: &mut Events, folder: &std::path::Path) -> (Id, Id) {
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: folder.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "hello")).await.unwrap();
    ev.until_idle(&tid).await;
    (p.id, tid)
}

async fn lines(c: &lumen_client::Client, tid: &str, path: &str, from: u32, limit: u32) -> ReviewLinesReply {
    c.call::<ReviewLines>(ReviewLinesParams { thread_id: tid.into(), path: path.into(), from, limit }).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_kind_of_change() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let repo = h.repo("repo with spaces");
    let dir = &repo;
    std::fs::write(dir.join("keep.txt"), "one\ntwo\nthree\nfour\nfive\n").unwrap();
    std::fs::write(dir.join("gone.txt"), "bye\n").unwrap();
    std::fs::write(dir.join("old name.txt"), (1..=20).map(|i| format!("line {i}\n")).collect::<String>()).unwrap();
    std::fs::write(dir.join("crlf.txt"), "alpha\r\nbeta\r\ngamma\r\n").unwrap();
    std::fs::write(dir.join("logo.bin"), [0u8, 1, 2, 3, 255, 0, 7]).unwrap();
    let big: String = (1..=4_000).map(|i| format!("row {i}\n")).collect();
    std::fs::write(dir.join("big.txt"), &big).unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", "second"]);

    // The changes.
    std::fs::write(dir.join("keep.txt"), "one\nTWO\nthree\nfour\nfive\nsix\n").unwrap();
    std::fs::remove_file(dir.join("gone.txt")).unwrap();
    git(dir, &["mv", "old name.txt", "new name.txt"]);
    std::fs::write(dir.join("crlf.txt"), "alpha\r\nBETA\r\ngamma\r\n").unwrap();
    std::fs::write(dir.join("logo.bin"), [0u8, 9, 9, 9, 255, 0, 7, 1]).unwrap();
    let big2: String = (1..=4_000).map(|i| format!("ROW {i}\n")).collect();
    std::fs::write(dir.join("big.txt"), &big2).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src").join("new file.rs"), "fn main() {}\n// two\n").unwrap();
    std::fs::write(dir.join("picture.png"), [137u8, 80, 78, 71, 0, 0, 0, 13]).unwrap();

    let (_pid, tid) = thread_in(&c, &mut ev, &repo).await;
    let r = c.call::<ReviewGet>(ReviewGetParams { thread_id: tid.clone() }).await.unwrap();
    assert_eq!(r.base, "HEAD");
    assert!(!r.truncated);
    // The time its agent worked (polish 27): the fake agent's one reply ended, so there is a sum.
    assert!(r.worked_ms.is_some_and(|ms| ms >= 0), "time worked: {:?}", r.worked_ms);
    let f = |p: &str| r.files.iter().find(|f| f.path == p).unwrap_or_else(|| panic!("{p} missing from {:?}", r.files));
    let keep = f("keep.txt");
    assert_eq!((keep.status, keep.add, keep.del, keep.binary), (FileStatus::Modified, 2, 1, false));
    assert_eq!(keep.lines, 1 + 7); // a hunk and 7 lines (5 kept or changed, one deleted, two added)
    let gone = f("gone.txt");
    assert_eq!((gone.status, gone.del), (FileStatus::Deleted, 1));
    let renamed = f("new name.txt");
    assert_eq!(renamed.status, FileStatus::Renamed);
    assert_eq!(renamed.from.as_deref(), Some("old name.txt"));
    assert_eq!((renamed.add, renamed.del, renamed.lines), (0, 0, 0));
    assert!(f("logo.bin").binary);
    assert_eq!(f("logo.bin").lines, 0);
    let new = f("src/new file.rs");
    assert_eq!((new.status, new.add, new.lines), (FileStatus::Added, 2, 3));
    assert!(f("picture.png").binary);
    let crlf = f("crlf.txt");
    assert_eq!((crlf.add, crlf.del), (1, 1));
    let bigf = f("big.txt");
    assert_eq!((bigf.add, bigf.del), (4_000, 4_000));
    assert_eq!(bigf.lines, 8_001);
    assert!(r.files.iter().all(|f| !f.viewed));

    // The thread's shell counts the change.
    let d = c.open_thread(&tid).await.unwrap();
    let ch = d.shell.change.unwrap();
    assert_eq!(ch.files as usize, r.files.len());
    assert_eq!(d.shell.attention.kind, AttentionKind::Review);

    // Lines of a modified file.
    let l = lines(&c, &tid, "keep.txt", 0, 100).await;
    assert_eq!(l.total, 8);
    assert_eq!(l.lines[0].kind, DiffKind::Hunk);
    assert!(l.lines[0].text.starts_with("@@ -1,5 +1,6 @@"));
    assert_eq!(l.lines[1], DiffLine { kind: DiffKind::Context, old: Some(1), new: Some(1), text: "one".into() });
    assert_eq!(l.lines[2], DiffLine { kind: DiffKind::Del, old: Some(2), new: None, text: "two".into() });
    assert_eq!(l.lines[3], DiffLine { kind: DiffKind::Add, old: None, new: Some(2), text: "TWO".into() });
    assert_eq!(l.lines[7], DiffLine { kind: DiffKind::Add, old: None, new: Some(6), text: "six".into() });

    // CRLF: no carriage return left in the text.
    let l = lines(&c, &tid, "crlf.txt", 0, 100).await;
    assert!(l.lines.iter().all(|x| !x.text.contains('\r')), "{:?}", l.lines);
    assert!(l.lines.iter().any(|x| x.kind == DiffKind::Add && x.text == "BETA"));

    // A deleted file, a new file, a binary file, a rename.
    let l = lines(&c, &tid, "gone.txt", 0, 100).await;
    assert_eq!(l.lines[1], DiffLine { kind: DiffKind::Del, old: Some(1), new: None, text: "bye".into() });
    let l = lines(&c, &tid, "src/new file.rs", 0, 100).await;
    assert_eq!(l.total, 3);
    assert_eq!(l.lines[2], DiffLine { kind: DiffKind::Add, old: None, new: Some(2), text: "// two".into() });
    assert_eq!(lines(&c, &tid, "logo.bin", 0, 100).await.total, 0);
    assert_eq!(lines(&c, &tid, "new name.txt", 0, 100).await.total, 0);

    // 4,000 lines in pages: the pages join up to the whole diff.
    let mut all = Vec::new();
    let mut from = 0;
    loop {
        let page = lines(&c, &tid, "big.txt", from, 2_000).await;
        assert_eq!(page.total, 8_001);
        if page.lines.is_empty() {
            break;
        }
        from += page.lines.len() as u32;
        all.extend(page.lines);
    }
    assert_eq!(all.len(), 8_001);
    assert_eq!(all.iter().filter(|l| l.kind == DiffKind::Del).count(), 4_000);
    assert_eq!(
        all.last().unwrap(),
        &DiffLine { kind: DiffKind::Add, old: None, new: Some(4_000), text: "ROW 4000".into() }
    );
    let mid = lines(&c, &tid, "big.txt", 4_000, 3).await;
    assert_eq!(mid.lines, all[4_000..4_003].to_vec());

    // Limits and unknown paths.
    let too_many = c
        .call::<ReviewLines>(ReviewLinesParams {
            thread_id: tid.clone(),
            path: "big.txt".into(),
            from: 0,
            limit: 2_001,
        })
        .await;
    assert!(matches!(too_many, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    let unchanged = c
        .call::<ReviewLines>(ReviewLinesParams { thread_id: tid.clone(), path: "README.md".into(), from: 0, limit: 10 })
        .await;
    assert!(matches!(unchanged, Err(Error::Api { code: ErrorCode::NotFound, .. })));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn viewed_marks_clear_when_a_file_changes() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let repo = h.repo("viewed");
    std::fs::write(repo.join("README.md"), "# Changed\n").unwrap();
    std::fs::write(repo.join("other.txt"), "new\n").unwrap();
    let (_pid, tid) = thread_in(&c, &mut ev, &repo).await;
    for path in ["README.md", "other.txt"] {
        c.call::<ReviewViewed>(ReviewViewedParams { thread_id: tid.clone(), path: path.into(), viewed: true })
            .await
            .unwrap();
    }
    let r = c.call::<ReviewGet>(ReviewGetParams { thread_id: tid.clone() }).await.unwrap();
    assert!(r.files.iter().all(|f| f.viewed));
    // One file changes again: its mark goes, the other stays.
    std::fs::write(repo.join("README.md"), "# Changed again\n").unwrap();
    let r = c.call::<ReviewGet>(ReviewGetParams { thread_id: tid.clone() }).await.unwrap();
    let v = |p: &str| r.files.iter().find(|f| f.path == p).unwrap().viewed;
    assert!(!v("README.md"));
    assert!(v("other.txt"));
    // And it stays cleared when the file is put back.
    std::fs::write(repo.join("README.md"), "# Changed\n").unwrap();
    let r = c.call::<ReviewGet>(ReviewGetParams { thread_id: tid.clone() }).await.unwrap();
    assert!(!r.files.iter().find(|f| f.path == "README.md").unwrap().viewed);
    // Unticked by hand.
    c.call::<ReviewViewed>(ReviewViewedParams { thread_id: tid.clone(), path: "other.txt".into(), viewed: false })
        .await
        .unwrap();
    let r = c.call::<ReviewGet>(ReviewGetParams { thread_id: tid.clone() }).await.unwrap();
    assert!(r.files.iter().all(|f| !f.viewed));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_run_that_changes_files_and_comments_sent_back() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let repo = h.repo("changed");
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c.create_thread(create(Some(&p.id), Access::AcceptEdits, "make a change")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert!(evs.iter().any(|e| matches!(e, Event::Review(r) if r.thread_id == tid)));
    let s = *shells(&evs, &tid).last().unwrap();
    assert_eq!(s.attention.kind, AttentionKind::Review);
    assert_eq!(s.change, Some(ChangeCount { files: 1, add: 4, del: 0 }));
    let a = last_agent_entry(&evs).unwrap();
    let w = a.steps.iter().find(|s| s.kind == StepKind::Write).unwrap();
    assert_eq!((w.state, w.path.as_deref(), w.add), (StepState::Ok, Some("lumen-fake.md"), Some(4)));
    let r = c.call::<ReviewGet>(ReviewGetParams { thread_id: tid.clone() }).await.unwrap();
    assert_eq!(r.files.len(), 1);
    assert_eq!(r.files[0].path, "lumen-fake.md");

    // At Plan the write is asked first; denied, nothing changes.
    let t2 = c.create_thread(create(Some(&p.id), Access::Plan, "edit it")).await.unwrap();
    c.open_thread(&t2).await.unwrap();
    let Pending::Request(req) = ev.until_pending(&t2).await else { panic!() };
    assert_eq!((req.tool, req.path.as_deref()), (RequestTool::Edit, Some("lumen-fake.md")));
    c.answer(PendingAnswerParams { id: req.id, decision: Some(Decision::Deny), ..Default::default() }).await.unwrap();
    ev.until_idle(&t2).await;
    assert_eq!(std::fs::read_to_string(repo.join("lumen-fake.md")).unwrap().lines().count(), 4);

    // Comments go to the agent as one message, which starts a run.
    c.call::<ReviewSend>(ReviewSendParams {
        thread_id: tid.clone(),
        comments: vec![
            ReviewComment { path: "lumen-fake.md".into(), line: 3, side: Side::New, text: "Say why.".into() },
            ReviewComment { path: "lumen-fake.md".into(), line: 1, side: Side::Old, text: "Keep the title".into() },
        ],
        note: Some("Otherwise fine.".into()),
    })
    .await
    .unwrap();
    let evs = ev.until_idle(&tid).await;
    let user = evs
        .iter()
        .find_map(|e| match e {
            Event::Entry(EntryEvent { entry: Entry::User(u), .. }) => Some(u.text.clone()),
            _ => None,
        })
        .unwrap();
    assert!(user.contains("lumen-fake.md:3 (new side)") && user.contains("> Say why."), "{user}");
    assert!(user.contains("lumen-fake.md:1 (old side)") && user.ends_with("Otherwise fine."), "{user}");
    let empty = c.call::<ReviewSend>(ReviewSendParams { thread_id: tid.clone(), comments: vec![], note: None }).await;
    assert!(matches!(empty, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_that_is_not_a_repository_and_a_first_commit() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let plain = h.tmp.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    std::fs::write(plain.join("a.txt"), "x\n").unwrap();
    let (_pid, tid) = thread_in(&c, &mut ev, &plain).await;
    let r = c.call::<ReviewGet>(ReviewGetParams { thread_id: tid.clone() }).await.unwrap();
    assert_eq!(
        r,
        Review { thread_id: tid.clone(), base: String::new(), files: vec![], truncated: false, worked_ms: None }
    );
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(d.shell.change, None);
    assert_eq!(d.shell.attention.kind, AttentionKind::Finished);
    let l = c
        .call::<ReviewLines>(ReviewLinesParams { thread_id: tid.clone(), path: "a.txt".into(), from: 0, limit: 10 })
        .await;
    assert!(matches!(l, Err(Error::Api { code: ErrorCode::NotFound, .. })));

    // A repository with no commit yet: everything is new, measured against nothing.
    let fresh = h.tmp.path().join("fresh");
    std::fs::create_dir_all(&fresh).unwrap();
    git(&fresh, &["init", "-q", "-b", "main"]);
    std::fs::write(fresh.join("first.txt"), "1\n2\n").unwrap();
    git(&fresh, &["add", "first.txt"]);
    std::fs::write(fresh.join("loose.txt"), "a\n").unwrap();
    let (_pid, t2) = thread_in(&c, &mut ev, &fresh).await;
    let r = c.call::<ReviewGet>(ReviewGetParams { thread_id: t2.clone() }).await.unwrap();
    assert_eq!(r.base, "");
    let mut paths: Vec<_> = r.files.iter().map(|f| (f.path.as_str(), f.status, f.add)).collect();
    paths.sort_by_key(|p| p.0);
    assert_eq!(paths, vec![("first.txt", FileStatus::Added, 2), ("loose.txt", FileStatus::Added, 1)]);
    let l = c
        .call::<ReviewLines>(ReviewLinesParams { thread_id: t2.clone(), path: "first.txt".into(), from: 0, limit: 10 })
        .await
        .unwrap();
    assert_eq!(l.total, 3);
    let missing = c.call::<ReviewGet>(ReviewGetParams { thread_id: "t-nope".into() }).await;
    assert!(matches!(missing, Err(Error::Api { code: ErrorCode::NotFound, .. })));
}
