//! Checkpoints and undo (PROTOCOL-2.md, step 2) in temporary repositories, through `lumen-client`: a checkpoint
//! before each message leaves the branch, the index and the stash alone; a restore puts back the exact bytes,
//! deletes what was made since, leaves ignored files alone and can itself be undone; only the folder of a project
//! in a subfolder is touched.

mod common;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
};

use common::*;
use lumen_client::Error;
use lumen_proto::*;

/// Every file under `dir` but `.git`, with its bytes.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if e.file_name() == ".git" {
                continue;
            }
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                out.insert(rel, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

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

/// What a checkpoint must not change: the branch and HEAD, the index, the stash, the branches.
fn git_marks(dir: &Path) -> Vec<String> {
    vec![
        out(dir, &["status", "--porcelain=v2", "--branch", "--untracked-files=no"]),
        out(dir, &["ls-files", "-s"]),
        out(dir, &["stash", "list"]),
        out(dir, &["for-each-ref", "refs/heads", "refs/tags"]),
        out(dir, &["rev-parse", "HEAD"]),
    ]
}

/// A repository with a tracked file changed, one staged, one deleted, one binary, one untracked, one ignored and a
/// stash.
fn messy_repo(h: &Harness) -> PathBuf {
    let dir = h.repo("messy");
    std::fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
    std::fs::write(dir.join("b.txt"), "bee\n").unwrap();
    std::fs::write(dir.join("c.txt"), "sea\n").unwrap();
    std::fs::write(dir.join("bin.dat"), [0u8, 159, 146, 150, 255, 0, 1]).unwrap();
    std::fs::write(dir.join(".gitignore"), "*.log\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "files"]);
    std::fs::write(dir.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    git(&dir, &["stash", "-q"]);
    std::fs::write(dir.join("a.txt"), "one\nTWO\n").unwrap();
    std::fs::write(dir.join("b.txt"), "bee staged\n").unwrap();
    git(&dir, &["add", "b.txt"]);
    std::fs::remove_file(dir.join("c.txt")).unwrap();
    std::fs::write(dir.join("bin.dat"), [9u8, 0, 0, 7, 200]).unwrap();
    std::fs::write(dir.join("u.txt"), "untracked\n").unwrap();
    std::fs::write(dir.join("ig.log"), "ignored\n").unwrap();
    dir
}

async fn add(c: &lumen_client::Client, dir: &Path) -> Project {
    c.call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project
}

/// The person's messages in a thread, as it is now.
async fn user_entries(c: &lumen_client::Client, tid: &str) -> Vec<UserEntry> {
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap();
    d.entries
        .into_iter()
        .filter_map(|e| match e {
            Entry::User(u) => Some(u),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_checkpoint_changes_nothing_and_a_restore_and_its_undo_give_back_the_bytes() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == feature::CHECKPOINTS));
    let dir = messy_repo(&h);
    let p = add(&c, &dir).await;
    let before = files(&dir);
    let marks = git_marks(&dir);

    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_run_ends(&tid).await;
    // The message carries its checkpoint once it is taken.
    let cp = evs
        .iter()
        .find_map(|e| match e {
            Event::Entry(EntryEvent { entry: Entry::User(u), .. }) => u.checkpoint.clone(),
            _ => None,
        })
        .expect("a checkpoint on the message");
    assert_eq!(files(&dir), before, "a checkpoint changed a file");
    assert_eq!(git_marks(&dir), marks, "a checkpoint changed the branch, the index or the stash");
    assert!(out(&dir, &["for-each-ref", "--format=%(refname)", "refs/lumen/checkpoints/"]).contains(&cp[..12]));
    let first = user_entries(&c, &tid).await.remove(0);
    assert_eq!(first.checkpoint.as_deref(), Some(cp.as_str()));

    // What the agent did: a file changed, one deleted, one made in a new folder, the binary changed, the ignored
    // file changed.
    std::fs::write(dir.join("a.txt"), "rewritten\r\n").unwrap();
    std::fs::remove_file(dir.join("u.txt")).unwrap();
    std::fs::create_dir_all(dir.join("new/deep")).unwrap();
    std::fs::write(dir.join("new/deep/made.txt"), "made by the run\n").unwrap();
    std::fs::write(dir.join("bin.dat"), [1u8, 2, 3, 0, 0, 0, 255]).unwrap();
    std::fs::write(dir.join("ig.log"), "ignored, changed\n").unwrap();
    let after = files(&dir);

    let r = c.call::<ThreadUndo>(ThreadUndoParams { id: tid.clone(), entry_id: Some(first.id.clone()) }).await.unwrap();
    let mut want = before.clone();
    want.insert("ig.log".into(), b"ignored, changed\n".to_vec());
    assert_eq!(files(&dir), want, "the restore did not give back the files");
    assert_eq!(r.restore.entry_id, first.id);
    assert!(!r.restore.undone);
    // The index is the person's: still as it was.
    assert_eq!(out(&dir, &["ls-files", "-s"]), marks[1]);
    let evs = ev.until(|e| matches!(e, Event::EntriesReset(x) if x.thread_id == tid)).await;
    // The notice names its restore, so a UI can offer to undo exactly that one.
    assert!(evs.iter().any(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::Notice(n), .. })
        if n.notice == Notice::Restored && n.restore_id.as_deref() == Some(r.restore.id.as_str()))));
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
    assert_eq!(d.restores, vec![r.restore.clone()]);

    // Undone: the files as they were before the restore, byte for byte.
    c.call::<ThreadRestoreUndo>(ThreadRestoreUndoParams { id: tid.clone(), restore_id: r.restore.id.clone() })
        .await
        .unwrap();
    assert_eq!(files(&dir), after, "undoing the restore did not give back the files");
    let undone = detail_notices(&c, &tid).await;
    assert!(
        undone
            .iter()
            .any(|n| n.notice == Notice::RestoreUndone && n.restore_id.as_deref() == Some(r.restore.id.as_str())),
        "{undone:?}"
    );
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
    assert!(d.restores[0].undone);
    let twice =
        c.call::<ThreadRestoreUndo>(ThreadRestoreUndoParams { id: tid.clone(), restore_id: r.restore.id }).await;
    assert!(matches!(twice, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{twice:?}");

    // The default is the newest message with a checkpoint.
    c.send(&tid, "again").await.unwrap();
    ev.until_run_ends(&tid).await;
    let second = user_entries(&c, &tid).await.pop().unwrap();
    std::fs::write(dir.join("a.txt"), "third version\n").unwrap();
    let r2 = c.call::<ThreadUndo>(ThreadUndoParams { id: tid.clone(), entry_id: None }).await.unwrap();
    assert_eq!(r2.restore.entry_id, second.id);
    assert_eq!(files(&dir), after);
    // Nothing was ever committed, staged or stashed by any of it.
    assert_eq!(git_marks(&dir)[2..], marks[2..]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn undo_gives_back_crlf_files_where_git_converts_line_ends() {
    // core.autocrlf on, as Git for Windows has it: the index holds LF where the disk has CRLF.
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let dir = h.repo("crlf");
    git(&dir, &["config", "core.autocrlf", "true"]);
    let crlf = b"one\r\ntwo\r\n".to_vec();
    for f in ["kept.txt", "changed.txt"] {
        std::fs::write(dir.join(f), &crlf).unwrap();
        // Long before the index is written, so git takes the files as unchanged by their size and time alone.
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options().write(true).open(dir.join(f)).unwrap().set_modified(old).unwrap();
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "crlf files"]);
    assert_eq!(out(&dir, &["status", "--porcelain"]), "");
    let p = add(&c, &dir).await;
    let before = files(&dir);
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    std::fs::write(dir.join("changed.txt"), "rewritten\n").unwrap();
    c.call::<ThreadUndo>(ThreadUndoParams { id: tid.clone(), entry_id: None }).await.unwrap();
    assert_eq!(files(&dir), before, "the restore did not give back the CRLF bytes");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn undo_is_refused_while_working_and_outside_a_repository() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let dir = h.repo("busy");
    let p = add(&c, &dir).await;
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "slow")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid)).await;
    let busy = c.call::<ThreadUndo>(ThreadUndoParams { id: tid.clone(), entry_id: None }).await;
    assert!(matches!(busy, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{busy:?}");
    c.stop(&tid).await.unwrap();
    ev.until_idle(&tid).await;

    let plain = h.tmp.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let q = add(&c, &plain).await;
    let t2 = c.create_thread(create(Some(&q.id), Access::FullAccess, "hello")).await.unwrap();
    ev.until_run_ends(&t2).await;
    assert!(user_entries(&c, &t2).await[0].checkpoint.is_none());
    let no = c.call::<ThreadUndo>(ThreadUndoParams { id: t2.clone(), entry_id: None }).await;
    assert!(matches!(no, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{no:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_project_in_a_subfolder_has_only_its_own_files_put_back() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let root = h.repo("mono");
    std::fs::create_dir_all(root.join("app/src")).unwrap();
    std::fs::create_dir_all(root.join("other")).unwrap();
    std::fs::write(root.join("app/src/main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(root.join("other/keep.txt"), "outside\n").unwrap();
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "mono"]);
    let p = add(&c, &root.join("app")).await;
    assert!(p.is_git);
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "hello")).await.unwrap();
    ev.until_run_ends(&tid).await;
    let first = user_entries(&c, &tid).await.remove(0);
    assert!(first.checkpoint.is_some());
    let app_before = files(&root.join("app"));
    std::fs::write(root.join("app/src/main.rs"), "fn main() { changed() }\n").unwrap();
    std::fs::write(root.join("app/new.rs"), "new\n").unwrap();
    std::fs::write(root.join("other/keep.txt"), "outside, changed by someone else\n").unwrap();
    std::fs::write(root.join("other/theirs.txt"), "not ours\n").unwrap();
    c.call::<ThreadUndo>(ThreadUndoParams { id: tid.clone(), entry_id: Some(first.id) }).await.unwrap();
    assert_eq!(files(&root.join("app")), app_before);
    assert_eq!(std::fs::read_to_string(root.join("other/keep.txt")).unwrap(), "outside, changed by someone else\n");
    assert!(root.join("other/theirs.txt").exists());
}

async fn detail_notices(c: &lumen_client::Client, tid: &str) -> Vec<NoticeEntry> {
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap();
    d.entries
        .into_iter()
        .filter_map(|e| match e {
            Entry::Notice(n) => Some(n),
            _ => None,
        })
        .collect()
}
