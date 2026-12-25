//! Rejecting a change and staging it from the review (PROTOCOL.md, "Review: revert and stage"), in temporary
//! repositories through `lumen-client`: one hunk or a whole file put back as HEAD has it after a checkpoint that
//! `thread.restore.undo` puts back; a file that changed since, a path outside the checkout and a link out of it are
//! refused or left alone; hunks and files staged and unstaged, what is staged shown per file, and Commit Staged.

mod common;

use std::{path::Path, process::Command};

use common::*;
use lumen_client::{Client, Error};
use lumen_proto::*;

fn out(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).into_owned()
}

async fn thread_in(c: &Client, ev: &mut Events, folder: &Path) -> Id {
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: folder.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "hello")).await.unwrap();
    ev.until_idle(&tid).await;
    tid
}

/// The hunks of a file's diff as `review.lines` gives them.
async fn hunks(c: &Client, tid: &str, path: &str) -> Vec<ReviewHunk> {
    let r = c
        .call::<ReviewLines>(ReviewLinesParams { thread_id: tid.into(), path: path.into(), from: 0, limit: 2000 })
        .await
        .unwrap();
    r.lines
        .iter()
        .filter(|l| l.kind == DiffKind::Hunk)
        .enumerate()
        .map(|(i, l)| ReviewHunk { index: i as u32, header: l.text.clone() })
        .collect()
}

async fn revert(c: &Client, tid: &str, path: &str, hunk: Option<ReviewHunk>) -> Result<ReviewRevertReply, Error> {
    c.call::<ReviewRevert>(ReviewRevertParams { thread_id: tid.into(), path: path.into(), hunk }).await
}

async fn stage(c: &Client, tid: &str, path: &str, hunk: Option<ReviewHunk>, unstage: bool) -> Result<Empty, Error> {
    c.call::<ReviewStage>(ReviewStageParams { thread_id: tid.into(), path: path.into(), hunk, unstage }).await
}

async fn review(c: &Client, tid: &str) -> Review {
    c.call::<ReviewGet>(ReviewGetParams { thread_id: tid.into() }).await.unwrap()
}

fn numbered(n: u32, change: &[(u32, &str)]) -> String {
    (1..=n)
        .map(|i| change.iter().find(|(k, _)| *k == i).map(|(_, t)| format!("{t}\n")).unwrap_or(format!("{i}\n")))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_hunk_goes_back_and_the_undo_brings_it_again() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_REVIEW_REVERT));
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_REVIEW_STAGE));
    let dir = h.repo("hunks");
    std::fs::write(dir.join("f.txt"), numbered(30, &[])).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "f"]);
    let tid = thread_in(&c, &mut ev, &dir).await;
    let changed = numbered(30, &[(2, "two"), (25, "twenty-five")]);
    std::fs::write(dir.join("f.txt"), &changed).unwrap();

    let hs = hunks(&c, &tid, "f.txt").await;
    assert_eq!(hs.len(), 2, "{hs:?}");
    let r = revert(&c, &tid, "f.txt", Some(hs[1].clone())).await.unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("f.txt")).unwrap(),
        numbered(30, &[(2, "two")]),
        "only the second hunk"
    );
    // The notice says what went back and carries the restore that undoes it.
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
    assert!(d.restores.contains(&r.restore));
    let note = d.entries.iter().find_map(|e| match e {
        Entry::Notice(n) if n.notice == Notice::Reverted => Some(n.clone()),
        _ => None,
    });
    let note = note.expect("a reverted notice");
    assert_eq!(note.detail.as_deref(), Some("f.txt"));
    assert_eq!(note.restore_id.as_deref(), Some(r.restore.id.as_str()));
    assert_eq!(r.restore.entry_id, note.id);
    // The index was left alone and nothing was committed.
    assert_eq!(out(&dir, &["diff", "--cached", "--name-only"]), "");
    // Undo: the file as it was just before.
    c.call::<ThreadRestoreUndo>(ThreadRestoreUndoParams { id: tid.clone(), restore_id: r.restore.id.clone() })
        .await
        .unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("f.txt")).unwrap(), changed);

    // A file that changed since the hunk was seen: refused, nothing touched, no checkpoint kept.
    let before = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap().restores.len();
    let stale = ReviewHunk { index: 1, header: "@@ -22,7 +22,7 @@".into() };
    std::fs::write(dir.join("f.txt"), numbered(30, &[(2, "two"), (12, "twelve"), (25, "twenty-five")])).unwrap();
    let e = revert(&c, &tid, "f.txt", Some(stale)).await;
    assert!(matches!(e, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{e:?}");
    let e = revert(&c, &tid, "f.txt", Some(hs[1].clone())).await;
    assert!(
        matches!(e, Err(Error::Api { code: ErrorCode::Conflict, .. })),
        "the second hunk is another one now: {e:?}"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("f.txt")).unwrap(),
        numbered(30, &[(2, "two"), (12, "twelve"), (25, "twenty-five")])
    );
    let after = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap().restores.len();
    assert_eq!(before, after);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn whole_files_of_every_kind() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let dir = h.repo("files");
    std::fs::write(dir.join("keep.txt"), "one\ntwo\n").unwrap();
    std::fs::write(dir.join("gone.txt"), "bye\n").unwrap();
    std::fs::write(dir.join("old name.txt"), numbered(20, &[])).unwrap();
    std::fs::write(dir.join("logo.bin"), [0u8, 1, 2, 3]).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "second"]);
    let tid = thread_in(&c, &mut ev, &dir).await;
    let head = out(&dir, &["rev-parse", "HEAD"]);

    std::fs::write(dir.join("keep.txt"), "one\nTWO\n").unwrap();
    std::fs::remove_file(dir.join("gone.txt")).unwrap();
    git(&dir, &["mv", "old name.txt", "new name.txt"]);
    std::fs::write(dir.join("logo.bin"), [9u8, 9, 0, 9]).unwrap();
    std::fs::create_dir_all(dir.join("src/deep")).unwrap();
    std::fs::write(dir.join("src/deep/new.rs"), "fn main() {}\n").unwrap();
    std::fs::write(dir.join("added.txt"), "staged new\n").unwrap();
    git(&dir, &["add", "added.txt"]);

    for p in ["keep.txt", "gone.txt", "new name.txt", "logo.bin", "src/deep/new.rs", "added.txt"] {
        revert(&c, &tid, p, None).await.unwrap_or_else(|e| panic!("{p}: {e:?}"));
    }
    assert_eq!(std::fs::read_to_string(dir.join("keep.txt")).unwrap(), "one\ntwo\n");
    assert_eq!(std::fs::read_to_string(dir.join("gone.txt")).unwrap(), "bye\n");
    assert!(dir.join("old name.txt").is_file() && !dir.join("new name.txt").exists());
    assert_eq!(std::fs::read(dir.join("logo.bin")).unwrap(), vec![0u8, 1, 2, 3]);
    assert!(!dir.join("src").exists(), "the folders a new file leaves empty go too");
    assert!(!dir.join("added.txt").exists());
    let left: Vec<String> =
        review(&c, &tid).await.files.into_iter().map(|f| f.path).filter(|p| p != "lumen-fake.md").collect();
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(out(&dir, &["rev-parse", "HEAD"]), head, "nothing committed");

    // Six reverts, each with its own restore; undoing the last brings back added.txt.
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
    let last = d.restores.last().unwrap().clone();
    c.call::<ThreadRestoreUndo>(ThreadRestoreUndoParams { id: tid.clone(), restore_id: last.id }).await.unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("added.txt")).unwrap(), "staged new\n");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn never_outside_the_checkout() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let dir = h.repo("inside");
    let outside = h.repo("outside");
    std::fs::write(outside.join("precious.txt"), "keep me\n").unwrap();
    let tid = thread_in(&c, &mut ev, &dir).await;

    for bad in ["../outside/precious.txt", "-f", "/etc/hosts", "a/../../x", ""] {
        let e = revert(&c, &tid, bad, None).await;
        assert!(matches!(e, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{bad}: {e:?}");
        let e = stage(&c, &tid, bad, None, false).await;
        assert!(matches!(e, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{bad}: {e:?}");
    }
    let e = revert(&c, &tid, "README.md", None).await;
    assert!(matches!(e, Err(Error::Api { code: ErrorCode::NotFound, .. })), "an unchanged file: {e:?}");

    // A new link to a file outside: the link goes, never what it points to.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside.join("precious.txt"), dir.join("link.txt")).unwrap();
        revert(&c, &tid, "link.txt", None).await.unwrap();
        assert!(std::fs::symlink_metadata(dir.join("link.txt")).is_err());
        assert_eq!(std::fs::read_to_string(outside.join("precious.txt")).unwrap(), "keep me\n");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_project_in_a_subfolder() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let repo = h.repo("mono");
    std::fs::create_dir_all(repo.join("app")).unwrap();
    std::fs::write(repo.join("app/a.txt"), numbered(20, &[])).unwrap();
    std::fs::write(repo.join("top.txt"), "top\n").unwrap();
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-q", "-m", "mono"]);
    let tid = thread_in(&c, &mut ev, &repo.join("app")).await;
    std::fs::write(repo.join("app/a.txt"), numbered(20, &[(3, "three"), (18, "eighteen")])).unwrap();
    std::fs::write(repo.join("top.txt"), "changed outside\n").unwrap();

    let hs = hunks(&c, &tid, "a.txt").await;
    revert(&c, &tid, "a.txt", Some(hs[0].clone())).await.unwrap();
    assert_eq!(std::fs::read_to_string(repo.join("app/a.txt")).unwrap(), numbered(20, &[(18, "eighteen")]));
    assert_eq!(std::fs::read_to_string(repo.join("top.txt")).unwrap(), "changed outside\n", "outside the folder");
    let e = revert(&c, &tid, "../top.txt", None).await;
    assert!(matches!(e, Err(Error::Api { code: ErrorCode::BadRequest, .. })));

    // Staging a hunk from a subfolder, and Commit Staged refusing what another folder staged.
    let hs = hunks(&c, &tid, "a.txt").await;
    stage(&c, &tid, "a.txt", Some(hs[0].clone()), false).await.unwrap();
    assert_eq!(out(&repo, &["diff", "--cached", "--name-only"]), "app/a.txt\n");
    git(&repo, &["add", "top.txt"]);
    let e = c
        .call::<GitCommit>(GitCommitParams { thread_id: tid.clone(), message: "x".into(), paths: None, staged: true })
        .await;
    assert!(matches!(e, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{e:?}");
    git(&repo, &["reset", "-q", "HEAD", "--", "top.txt"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn staging_hunks_and_files_then_commit_staged() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let dir = h.repo("stage");
    // The engine's own git reads this machine's configuration; the repository sets what a commit needs.
    for (k, v) in [
        ("user.name", "Test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.hooksPath", ".git/hooks"),
    ] {
        git(&dir, &["config", k, v]);
    }
    std::fs::write(dir.join("f.txt"), numbered(30, &[])).unwrap();
    std::fs::write(dir.join("g.txt"), "g\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "f"]);
    let tid = thread_in(&c, &mut ev, &dir).await;
    std::fs::write(dir.join("f.txt"), numbered(30, &[(2, "two"), (25, "twenty-five")])).unwrap();
    std::fs::write(dir.join("g.txt"), "G\n").unwrap();
    std::fs::write(dir.join("new.txt"), "new\n").unwrap();

    let staged = |r: &Review, p: &str| r.files.iter().find(|f| f.path == p).and_then(|f| f.staged);
    let r = review(&c, &tid).await;
    assert_eq!(staged(&r, "f.txt"), None);

    let hs = hunks(&c, &tid, "f.txt").await;
    stage(&c, &tid, "f.txt", Some(hs[0].clone()), false).await.unwrap();
    let r = review(&c, &tid).await;
    assert_eq!(staged(&r, "f.txt"), Some(Staged::Part));
    let cached = out(&dir, &["diff", "--cached", "-U0", "--", "f.txt"]);
    // Each hunk says what of it is staged: the first all of it, the second none.
    let page = c
        .call::<ReviewLines>(ReviewLinesParams { thread_id: tid.clone(), path: "f.txt".into(), from: 0, limit: 2000 })
        .await
        .unwrap();
    let first = page.lines.iter().position(|l| l.kind == DiffKind::Hunk).unwrap() as u32;
    assert_eq!(page.staged, vec![StagedHunk { at: first, staged: Staged::All }]);
    assert!(cached.contains("+two") && !cached.contains("twenty-five"), "{cached}");
    // The same hunk again no longer applies to the index.
    let e = stage(&c, &tid, "f.txt", Some(hs[0].clone()), false).await;
    assert!(matches!(e, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{e:?}");
    // Unstaging that hunk.
    stage(&c, &tid, "f.txt", Some(hs[0].clone()), true).await.unwrap();
    assert_eq!(staged(&review(&c, &tid).await, "f.txt"), None);

    stage(&c, &tid, "g.txt", None, false).await.unwrap();
    stage(&c, &tid, "new.txt", None, false).await.unwrap();
    let r = review(&c, &tid).await;
    assert_eq!((staged(&r, "g.txt"), staged(&r, "new.txt")), (Some(Staged::All), Some(Staged::All)));
    stage(&c, &tid, "new.txt", None, true).await.unwrap();
    assert_eq!(staged(&review(&c, &tid).await, "new.txt"), None);
    assert!(dir.join("new.txt").is_file(), "unstaging leaves the file alone");

    // Commit Staged: only g.txt goes in.
    let bad = c
        .call::<GitCommit>(GitCommitParams {
            thread_id: tid.clone(),
            message: "x".into(),
            paths: Some(vec!["g.txt".into()]),
            staged: true,
        })
        .await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    let commit = c
        .call::<GitCommit>(GitCommitParams {
            thread_id: tid.clone(),
            message: "Only g".into(),
            paths: None,
            staged: true,
        })
        .await
        .unwrap()
        .commit;
    assert_eq!(out(&dir, &["show", "--name-only", "--format=", &commit.id]), "g.txt\n");
    let left = out(&dir, &["status", "--porcelain"]);
    assert!(left.contains(" M f.txt") && left.contains("?? new.txt"), "{left}");
    let e = c
        .call::<GitCommit>(GitCommitParams {
            thread_id: tid.clone(),
            message: "again".into(),
            paths: None,
            staged: true,
        })
        .await;
    assert!(matches!(e, Err(Error::Api { code: ErrorCode::Conflict, .. })), "nothing staged: {e:?}");
}
