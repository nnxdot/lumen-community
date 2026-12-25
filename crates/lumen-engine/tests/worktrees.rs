//! Worktrees, merge, discard and `git.*` (PROTOCOL-2.md, step 3), and pull requests (step 4), in temporary
//! repositories with a bare repository as the remote and the stand-in installed as `gh`. GitHub is never called.

mod common;

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use common::*;
use lumen_client::Error;
use lumen_proto::*;
use serde_json::json;

fn out(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

/// The engine's own git reads this machine's git configuration; the test repositories set what a commit needs.
fn configure(dir: &Path) {
    for (k, v) in [
        ("user.name", "Test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.hooksPath", ".git/hooks"),
        ("pull.rebase", "false"),
    ] {
        git(dir, &["config", k, v]);
    }
}

fn repo(h: &Harness, name: &str) -> PathBuf {
    let dir = h.repo(name);
    configure(&dir);
    dir
}

/// A bare repository as `origin`, with `main` pushed to it.
fn with_remote(h: &Harness, dir: &Path) -> PathBuf {
    let bare = h.tmp.path().join(format!("{}-remote.git", dir.file_name().unwrap().to_string_lossy()));
    git(h.tmp.path(), &["init", "-q", "--bare", "-b", "main", &bare.to_string_lossy()]);
    git(dir, &["remote", "add", "origin", &bare.to_string_lossy()]);
    git(dir, &["push", "-q", "-u", "origin", "main"]);
    bare
}

async fn add(c: &lumen_client::Client, dir: &Path) -> Project {
    c.call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project
}

async fn shell(c: &lumen_client::Client, tid: &str) -> ThreadShell {
    c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: Some(1) }).await.unwrap().shell
}

fn conflict<T: std::fmt::Debug>(r: Result<T, Error>) -> String {
    match r {
        Err(Error::Api { code: ErrorCode::Conflict, message }) => message,
        other => panic!("not a conflict: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_thread_moves_to_a_worktree_works_there_and_merges_back_staged() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    for f in [feature::WORKTREES, feature::GIT] {
        assert!(snap.engine.features.iter().any(|x| x == f), "{f}");
    }
    let dir = repo(&h, "proj");
    let p = add(&c, &dir).await;
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "Fix the upload test")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    let first =
        c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap().entries[0].clone();

    c.call::<ThreadIsolate>(ThreadIsolateParams { id: tid.clone(), base: None, carry: None }).await.unwrap();
    let s = shell(&c, &tid).await;
    let w = s.worktree.clone().expect("a worktree");
    assert!(w.branch.starts_with("lumen/fix-the-upload-test-"), "{}", w.branch);
    assert_eq!(w.base, "main");
    assert_eq!(s.branch.as_deref(), Some(w.branch.as_str()));
    let wpath = PathBuf::from(&w.path);
    // The home as the engine shows paths (on Windows without canonicalize's `\\?\`).
    let home = PathBuf::from(lumen_engine::proc::display_path(&std::fs::canonicalize(h.home()).unwrap()));
    assert!(wpath.starts_with(home.join("worktrees")), "{}", w.path);
    assert_eq!(out(&wpath, &["symbolic-ref", "--short", "HEAD"]), w.branch);
    // A checkpoint taken in the project's folder is never put back in the worktree.
    let elsewhere =
        c.call::<ThreadUndo>(ThreadUndoParams { id: tid.clone(), entry_id: first.id().map(str::to_string) }).await;
    assert!(conflict(elsewhere).contains("another checkout"));

    // It works in the worktree: the project's folder is left alone.
    c.send(&tid, "change").await.unwrap();
    ev.until_run_ends(&tid).await;
    assert!(wpath.join("lumen-fake.md").exists());
    assert!(!dir.join("lumen-fake.md").exists());
    let review = c.call::<ReviewGet>(ReviewGetParams { thread_id: tid.clone() }).await.unwrap();
    assert_eq!(review.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["lumen-fake.md"]);

    // A commit on its branch, then one more change left uncommitted.
    let commit = c
        .call::<GitCommit>(GitCommitParams {
            thread_id: tid.clone(),
            message: "Add the fake file".into(),
            paths: None,
            staged: false,
        })
        .await
        .unwrap()
        .commit;
    assert_eq!(commit.subject, "Add the fake file");
    let log = c.call::<GitLog>(GitLogParams { thread_id: tid.clone(), limit: 10 }).await.unwrap().commits;
    assert_eq!(log.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(), ["Add the fake file"]);
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.ahead == Some(1))).await;
    std::fs::write(wpath.join("later.txt"), "not committed\n").unwrap();

    // The project's own checkout has work of its own, which a merge must keep.
    std::fs::write(dir.join("mine.txt"), "mine\n").unwrap();
    let head = out(&dir, &["rev-parse", "HEAD"]);
    let m = c.call::<ThreadMerge>(IdParams { id: tid.clone() }).await.unwrap();
    assert!(m.summary.contains("2 files changed"), "{}", m.summary);
    assert_eq!(out(&dir, &["rev-parse", "HEAD"]), head, "a merge committed");
    let staged = out(&dir, &["diff", "--cached", "--name-only"]);
    assert_eq!(staged.lines().collect::<Vec<_>>(), ["later.txt", "lumen-fake.md"]);
    assert_eq!(std::fs::read_to_string(dir.join("mine.txt")).unwrap(), "mine\n");
    assert!(!wpath.exists());
    assert_eq!(out(&dir, &["branch", "--list", &w.branch]), "");
    assert!(
        out(&dir, &["for-each-ref", "--format=%(refname)", &format!("refs/lumen/merged/{tid}/")])
            .starts_with("refs/lumen/merged/")
    );
    let s = shell(&c, &tid).await;
    assert!(s.worktree.is_none() && s.ahead.is_none());
    let again = c.call::<ThreadMerge>(IdParams { id: tid.clone() }).await;
    assert!(conflict(again).contains("no worktree"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_conflicting_merge_leaves_the_checkout_exactly_as_it_was() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let dir = repo(&h, "proj");
    let p = add(&c, &dir).await;
    let mut tc = create(Some(&p.id), Access::FullAccess, "Try a change");
    tc.worktree = Some(true);
    let tid = c.create_thread(tc).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    let w = shell(&c, &tid).await.worktree.expect("made before its first message");
    let wpath = PathBuf::from(&w.path);
    std::fs::write(wpath.join("README.md"), "# A project\n\nHello from the worktree.\n").unwrap();
    std::fs::write(dir.join("README.md"), "# A project\n\nHello from main.\n").unwrap();
    git(&dir, &["commit", "-q", "-am", "main moved on"]);
    std::fs::write(dir.join("dirty.txt"), "uncommitted\n").unwrap();
    let before = (
        out(&dir, &["status", "--porcelain=v2", "--branch"]),
        out(&dir, &["ls-files", "-s"]),
        std::fs::read(dir.join("README.md")).unwrap(),
    );
    let msg = conflict(c.call::<ThreadMerge>(IdParams { id: tid.clone() }).await);
    assert!(msg.contains("README.md"), "{msg}");
    let after = (
        out(&dir, &["status", "--porcelain=v2", "--branch"]),
        out(&dir, &["ls-files", "-s"]),
        std::fs::read(dir.join("README.md")).unwrap(),
    );
    assert_eq!(before, after);
    assert!(!dir.join(".git/MERGE_HEAD").exists());
    assert!(wpath.exists(), "the worktree stays after a conflict");
    assert!(shell(&c, &tid).await.worktree.is_some());

    // Discard: the worktree and its branch go, the thread stays.
    c.call::<ThreadDiscard>(IdParams { id: tid.clone() }).await.unwrap();
    assert!(!wpath.exists());
    assert_eq!(out(&dir, &["branch", "--list", &w.branch]), "");
    let s = shell(&c, &tid).await;
    assert!(s.worktree.is_none());
    let none = c.call::<ThreadDiscard>(IdParams { id: tid.clone() }).await;
    assert!(conflict(none).contains("no worktree"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn isolate_carries_changes_and_waits_for_a_run_to_end() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let dir = repo(&h, "proj");
    let p = add(&c, &dir).await;
    std::fs::write(dir.join("README.md"), "# A project\n\nChanged, not committed.\n").unwrap();
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "slow")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid)).await;
    // While working: it moves when the run ends.
    c.call::<ThreadIsolate>(ThreadIsolateParams { id: tid.clone(), base: Some("main".into()), carry: Some(true) })
        .await
        .unwrap();
    assert!(shell(&c, &tid).await.worktree.is_none());
    c.stop(&tid).await.unwrap();
    let evs = ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.worktree.is_some())).await;
    let w = shells(&evs, &tid).last().unwrap().worktree.clone().unwrap();
    let wpath = PathBuf::from(&w.path);
    assert_eq!(std::fs::read_to_string(wpath.join("README.md")).unwrap(), "# A project\n\nChanged, not committed.\n");
    assert_eq!(std::fs::read_to_string(dir.join("README.md")).unwrap(), "# A project\n\nChanged, not committed.\n");
    let bad = c
        .call::<ThreadIsolate>(ThreadIsolateParams {
            id: tid.clone(),
            base: Some("--upload-pack=x".into()),
            carry: None,
        })
        .await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    // A thread without a repository has none.
    let plain = h.tmp.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let q = add(&c, &plain).await;
    let t2 = c.create_thread(create(Some(&q.id), Access::FullAccess, "hi")).await.unwrap();
    ev.until_run_ends(&t2).await;
    let no = c.call::<ThreadIsolate>(ThreadIsolateParams { id: t2, base: None, carry: None }).await;
    assert!(conflict(no).contains("not a git repository"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn state_branches_commit_push_and_pull() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let dir = repo(&h, "proj");
    let bare = with_remote(&h, &dir);
    let p = add(&c, &dir).await;
    let st = c.call::<GitStateGet>(GitStateParams { thread_id: None, project_id: Some(p.id.clone()) }).await.unwrap();
    assert!(st.is_git && !st.dirty);
    assert_eq!(
        (st.branch.as_deref(), st.upstream.as_deref(), st.ahead, st.behind),
        (Some("main"), Some("origin/main"), 0, 0)
    );
    assert_eq!(st.remote.as_deref(), Some(bare.to_string_lossy().as_ref()));
    assert_eq!(st.host, Some(GitHost::Other));
    // The search path has no gh.
    assert_eq!(st.gh, GhState::Missing);

    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "change")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    // After the run the lists hear the project's state.
    ev.until(|e| matches!(e, Event::Git(g) if g.project_id == p.id && g.git.dirty)).await;

    // A hook that refuses: its words come back, nothing is committed.
    let hook = dir.join(".git/hooks/pre-commit");
    std::fs::write(&hook, "#!/bin/sh\necho 'lint failed: too many cats' >&2\nexit 1\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let refused = c
        .call::<GitCommit>(GitCommitParams {
            thread_id: tid.clone(),
            message: "Add it".into(),
            paths: None,
            staged: false,
        })
        .await;
    let said = conflict(refused);
    if cfg!(unix) {
        assert!(said.contains("too many cats"), "{said}");
    }
    std::fs::remove_file(&hook).unwrap();
    std::fs::write(dir.join("other.txt"), "left out\n").unwrap();
    let commit = c
        .call::<GitCommit>(GitCommitParams {
            thread_id: tid.clone(),
            message: "Add the fake file".into(),
            paths: Some(vec!["lumen-fake.md".into()]),
            staged: false,
        })
        .await
        .unwrap()
        .commit;
    assert_eq!(out(&dir, &["log", "-1", "--format=%s"]), "Add the fake file");
    assert_eq!(out(&dir, &["show", "--name-only", "--format=", &commit.id]), "lumen-fake.md");
    assert_eq!(out(&dir, &["status", "--porcelain"]), "?? other.txt", "only the paths asked for");
    let bad = c
        .call::<GitCommit>(GitCommitParams {
            thread_id: tid.clone(),
            message: "x".into(),
            paths: Some(vec!["../out".into()]),
            staged: false,
        })
        .await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })));

    c.call::<GitPush>(ThreadIdParams { thread_id: tid.clone() }).await.unwrap();
    assert_eq!(out(&bare, &["log", "-1", "--format=%s", "main"]), "Add the fake file");
    let evs = ev
        .until(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::Notice(n), .. }) if n.notice == Notice::Pushed))
        .await;
    assert!(!evs.is_empty());

    // Someone else pushes; a pull fast-forwards.
    let other = h.tmp.path().join("other-clone");
    git(h.tmp.path(), &["clone", "-q", &bare.to_string_lossy(), &other.to_string_lossy()]);
    configure(&other);
    std::fs::write(other.join("theirs.txt"), "theirs\n").unwrap();
    git(&other, &["add", "-A"]);
    git(&other, &["commit", "-q", "-m", "theirs"]);
    git(&other, &["push", "-q", "origin", "main"]);
    c.call::<GitPull>(ProjectIdParams { project_id: p.id.clone() }).await.unwrap();
    assert!(dir.join("theirs.txt").exists());
    // Diverged: a pull that would merge is refused, and nothing changes.
    std::fs::write(other.join("theirs.txt"), "theirs again\n").unwrap();
    git(&other, &["commit", "-q", "-am", "theirs again"]);
    git(&other, &["push", "-q", "origin", "main"]);
    std::fs::write(dir.join("README.md"), "# Mine\n").unwrap();
    git(&dir, &["commit", "-q", "-am", "mine"]);
    let head = out(&dir, &["rev-parse", "HEAD"]);
    let diverged = c.call::<GitPull>(ProjectIdParams { project_id: p.id.clone() }).await;
    conflict(diverged);
    assert_eq!(out(&dir, &["rev-parse", "HEAD"]), head);

    let b = c.call::<GitBranches>(ProjectIdParams { project_id: p.id.clone() }).await.unwrap().branches;
    assert!(b[0].current && b[0].name == "main" && !b[0].remote);
    assert!(b.iter().any(|x| x.remote && x.name == "origin/main"));

    // A proposed message, from the thread's agent, changing nothing.
    std::fs::write(dir.join("README.md"), "# Mine, again\n").unwrap();
    let m = c.call::<GitMessage>(ThreadIdParams { thread_id: tid.clone() }).await.unwrap();
    assert!(m.message.starts_with("Update the project"), "{}", m.message);
    assert_eq!(std::fs::read_to_string(dir.join("README.md")).unwrap(), "# Mine, again\n");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pull_requests_through_gh() {
    let tmp = TempDir::new("pr");
    let standin = StandIn::new(tmp.path(), &["gh"]);
    standin.script(
        "gh",
        json!({"runs": [
            [{"out": "github.com\n  ✓ Logged in to github.com account test"}, {"exit": 0}],
            [{"waitEof": true}, {"out": "Creating pull request for lumen/x into main"}, {"out": "https://github.com/example/proj/pull/7"}, {"exit": 0}],
            [{"out": {"number": 7, "url": "https://github.com/example/proj/pull/7", "state": "OPEN", "isDraft": false,
                      "statusCheckRollup": [{"__typename": "CheckRun", "status": "COMPLETED", "conclusion": "SUCCESS"}]}}, {"exit": 0}],
        ]}),
    );
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|x| x == feature::PULL_REQUESTS));
    let dir = repo(&h, "proj");
    let bare = with_remote(&h, &dir);
    let p = add(&c, &dir).await;
    let mut tc = create(Some(&p.id), Access::FullAccess, "change");
    tc.worktree = Some(true);
    let tid = c.create_thread(tc).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    let w = shell(&c, &tid).await.worktree.unwrap();
    c.call::<GitCommit>(GitCommitParams {
        thread_id: tid.clone(),
        message: "Add it".into(),
        paths: None,
        staged: false,
    })
    .await
    .unwrap();

    let pr = c
        .call::<PrCreate>(PrCreateParams {
            thread_id: tid.clone(),
            title: "Add the fake file".into(),
            body: "It adds a file.\nTwo lines.".into(),
            base: Some("main".into()),
            draft: Some(true),
        })
        .await
        .unwrap()
        .pr;
    assert_eq!((pr.number, pr.state, pr.checks), (7, PrState::Draft, PrChecks::None));
    // It pushed the branch first, with its upstream.
    assert_eq!(out(&bare, &["log", "-1", "--format=%s", &w.branch]), "Add it");
    let argv = standin.argv("gh", 1);
    assert_eq!(&argv[..6], ["pr", "create", "--title", "Add the fake file", "--body-file", "-"]);
    assert!(argv.windows(2).any(|x| x == ["--head", w.branch.as_str()]));
    assert!(argv.windows(2).any(|x| x == ["--base", "main"]) && argv.contains(&"--draft".to_string()));
    let body: Vec<String> = standin.log("gh").iter().filter_map(|e| e["stdin"].as_str().map(str::to_string)).collect();
    assert_eq!(body, ["It adds a file.", "Two lines."]);
    assert_eq!(shell(&c, &tid).await.pr, Some(pr.clone()));

    c.call::<PrRefresh>(ThreadIdParams { thread_id: tid.clone() }).await.unwrap();
    let evs = ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.pr.as_ref().is_some_and(|p| p.checks == PrChecks::Passing))).await;
    let got = shells(&evs, &tid).last().unwrap().pr.clone().unwrap();
    assert_eq!((got.state, got.checks), (PrState::Open, PrChecks::Passing));
    assert_eq!(&standin.argv("gh", 2)[..3], ["pr", "view", "7"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_gh_there_are_no_pull_requests() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let dir = repo(&h, "proj");
    let p = add(&c, &dir).await;
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "hi")).await.unwrap();
    ev.until_run_ends(&tid).await;
    let r = c
        .call::<PrCreate>(PrCreateParams {
            thread_id: tid.clone(),
            title: "x".into(),
            body: String::new(),
            base: None,
            draft: None,
        })
        .await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::Unavailable, .. })), "{r:?}");
    let r = c.call::<PrRefresh>(ThreadIdParams { thread_id: tid }).await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::NotFound, .. })), "{r:?}");
}
