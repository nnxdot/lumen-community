//! Branches, stashes, history, conflicts (GITHUB.md) in temporary repositories with a bare repository as the remote,
//! and GitHub through the stand-in installed as `gh`, which answers from the script each test gives it. GitHub is never
//! called, and nothing runs outside each test's own folders.

mod common;

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use common::*;
use lumen_client::{Client, Error};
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

fn configure(dir: &Path) {
    for (k, v) in [
        ("user.name", "Test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.hooksPath", ".git/hooks"),
        ("merge.conflictStyle", "merge"),
    ] {
        git(dir, &["config", k, v]);
    }
}

fn repo(h: &Harness, name: &str) -> PathBuf {
    let dir = h.repo(name);
    configure(&dir);
    dir
}

fn with_remote(h: &Harness, dir: &Path) -> PathBuf {
    let bare = h.tmp.path().join(format!("{}-remote.git", dir.file_name().unwrap().to_string_lossy()));
    git(h.tmp.path(), &["init", "-q", "--bare", "-b", "main", &bare.to_string_lossy()]);
    git(dir, &["remote", "add", "origin", &bare.to_string_lossy()]);
    git(dir, &["push", "-q", "-u", "origin", "main"]);
    bare
}

fn commit(dir: &Path, file: &str, text: &str, msg: &str) {
    std::fs::write(dir.join(file), text).unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", msg]);
}

async fn add(c: &Client, dir: &Path) -> Project {
    c.call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None }).await.unwrap().project
}

fn at(pid: &str) -> GitPlace {
    GitPlace { thread_id: None, project_id: Some(pid.to_string()), repo: None }
}

fn code<T: std::fmt::Debug>(r: Result<T, Error>) -> (ErrorCode, String) {
    match r {
        Err(Error::Api { code, message }) => (code, message),
        other => panic!("not refused: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn branches_with_counts_switch_and_make() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    for f in [FEATURE_BRANCHES, FEATURE_STASHES, FEATURE_HISTORY, FEATURE_CONFLICTS, FEATURE_GITHUB] {
        assert!(snap.engine.features.iter().any(|x| x == f), "{f}");
    }
    let dir = repo(&h, "proj");
    let bare = with_remote(&h, &dir);
    let p = add(&c, &dir).await;
    // main is one ahead of origin/main; topic, with no upstream, two ahead of main and one behind.
    git(&dir, &["switch", "-q", "-c", "topic"]);
    commit(&dir, "t1.txt", "1\n", "topic one");
    commit(&dir, "t2.txt", "2\n", "topic two");
    git(&dir, &["switch", "-q", "main"]);
    commit(&dir, "m.txt", "m\n", "main moves on");
    // Someone else's branch on the remote only.
    let other = h.tmp.path().join("other");
    git(h.tmp.path(), &["clone", "-q", &bare.to_string_lossy(), &other.to_string_lossy()]);
    configure(&other);
    git(&other, &["switch", "-q", "-c", "theirs"]);
    commit(&other, "o.txt", "o\n", "theirs");
    git(&other, &["push", "-q", "-u", "origin", "theirs"]);
    git(&dir, &["fetch", "-q", "origin"]);
    std::fs::write(dir.join("dirty.txt"), "x\n").unwrap();

    let r = c.call::<GitBranchList>(at(&p.id)).await.unwrap();
    assert_eq!(r.default.as_deref(), Some("main"));
    assert_eq!(r.dirty, 1);
    let quick = c.call_value("git.branchList", json!({"projectId": p.id, "currentOnly": true})).await.unwrap();
    assert_eq!(quick["dirty"], r.dirty);
    assert_eq!(quick["branches"].as_array().unwrap().len(), 1);
    assert_eq!(quick["branches"][0]["name"], "main");
    assert_eq!(quick["branches"][0]["current"], true);
    assert!(quick["default"].is_null());
    let main = &r.branches[0];
    assert!(main.current && main.name == "main" && main.subject == "main moves on");
    assert_eq!((main.against.as_deref(), main.ahead, main.behind), (Some("origin/main"), 1, 0));
    let topic = r.branches.iter().find(|b| b.name == "topic").unwrap();
    assert_eq!((topic.against.as_deref(), topic.ahead, topic.behind), (Some("main"), 2, 1));
    let theirs = r.branches.iter().find(|b| b.name == "origin/theirs").unwrap();
    assert!(theirs.remote);
    assert!(!r.branches.iter().any(|b| b.name == "origin/HEAD" || b.name == "origin"));

    // Switch to a remote branch: its local branch is made to follow it; the uncommitted file comes along.
    c.call::<GitSwitch>(GitSwitchParams { place: at(&p.id), branch: "origin/theirs".into(), create: false, from: None, stay: false })
        .await
        .unwrap();
    assert_eq!(out(&dir, &["branch", "--show-current"]), "theirs");
    assert_eq!(out(&dir, &["rev-parse", "--abbrev-ref", "theirs@{upstream}"]), "origin/theirs");
    assert!(dir.join("dirty.txt").exists());
    // Make one from main, and one that stays.
    c.call::<GitSwitch>(GitSwitchParams { place: at(&p.id), branch: "fix/a".into(), create: true, from: Some("main".into()), stay: false })
        .await
        .unwrap();
    assert_eq!(out(&dir, &["branch", "--show-current"]), "fix/a");
    assert_eq!(out(&dir, &["log", "-1", "--format=%s"]), "main moves on");
    c.call::<GitSwitch>(GitSwitchParams { place: at(&p.id), branch: "later".into(), create: true, from: None, stay: true })
        .await
        .unwrap();
    assert_eq!(out(&dir, &["branch", "--show-current"]), "fix/a");
    assert!(!out(&dir, &["rev-parse", "--verify", "-q", "refs/heads/later"]).is_empty());
    // Refused: a name git would not take, an option, a branch that is not there.
    let (k, _) = code(c.call::<GitSwitch>(GitSwitchParams { place: at(&p.id), branch: "a b".into(), create: true, from: None, stay: false }).await);
    assert_eq!(k, ErrorCode::BadRequest);
    let (k, _) = code(c.call::<GitSwitch>(GitSwitchParams { place: at(&p.id), branch: "-f".into(), create: false, from: None, stay: false }).await);
    assert_eq!(k, ErrorCode::BadRequest);
    let (k, _) = code(c.call::<GitSwitch>(GitSwitchParams { place: at(&p.id), branch: "nope".into(), create: false, from: None, stay: false }).await);
    assert_eq!(k, ErrorCode::NotFound);
    // A switch git refuses (it would overwrite a change) says so in git's words, and nothing moves.
    git(&dir, &["switch", "-q", "topic"]);
    std::fs::write(dir.join("t1.txt"), "changed\n").unwrap();
    let (k, said) = code(c.call::<GitSwitch>(GitSwitchParams { place: at(&p.id), branch: "theirs".into(), create: false, from: None, stay: false }).await);
    assert_eq!(k, ErrorCode::Conflict);
    assert!(said.contains("t1.txt") || said.contains("overwritten"), "{said}");
    assert_eq!(out(&dir, &["branch", "--show-current"]), "topic");

    // A thread's own worktree stays on its branch.
    let mut tc = create(Some(&p.id), Access::FullAccess, "change");
    tc.worktree = Some(true);
    git(&dir, &["checkout", "-q", "--", "t1.txt"]);
    let tid = c.create_thread(tc).await.unwrap();
    ev.until_run_ends(&tid).await;
    let wt = GitPlace { thread_id: Some(tid.clone()), project_id: None, repo: None };
    let r = c.call::<GitBranchList>(wt.clone()).await.unwrap();
    assert!(r.worktree);
    let mine = r.branches.iter().find(|b| b.current).unwrap();
    assert_eq!(mine.thread_id.as_deref(), Some(tid.as_str()));
    let (k, _) = code(c.call::<GitSwitch>(GitSwitchParams { place: wt, branch: "main".into(), create: false, from: None, stay: false }).await);
    assert_eq!(k, ErrorCode::Conflict);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stashes_by_their_commit() {
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let dir = repo(&h, "proj");
    let p = add(&c, &dir).await;
    let none = c.call::<GitStash>(GitStashParams { place: at(&p.id), action: StashAction::Push, id: None, message: None }).await;
    assert!(code(none).1.contains("nothing to stash"));
    std::fs::write(dir.join("README.md"), "first change\n").unwrap();
    std::fs::write(dir.join("new.txt"), "untracked\n").unwrap();
    let r = c
        .call::<GitStash>(GitStashParams { place: at(&p.id), action: StashAction::Push, id: None, message: Some("one".into()) })
        .await
        .unwrap();
    assert_eq!(r.stashes.len(), 1);
    assert_eq!((r.stashes[0].message.as_str(), r.stashes[0].branch.as_deref()), ("one", Some("main")));
    assert!(r.stashes[0].files.contains(&"README.md".to_string()) && r.stashes[0].files.contains(&"new.txt".to_string()));
    assert!(!dir.join("new.txt").exists());
    std::fs::write(dir.join("README.md"), "second change\n").unwrap();
    let r = c
        .call::<GitStash>(GitStashParams { place: at(&p.id), action: StashAction::Push, id: None, message: Some("two".into()) })
        .await
        .unwrap();
    let (two, one) = (r.stashes[0].clone(), r.stashes[1].clone());
    assert_eq!((two.message.as_str(), two.index, one.index), ("two", 0, 1));
    // Drop "one" by its id; "two" is untouched though the places were renumbered by it.
    let r = c
        .call::<GitStash>(GitStashParams { place: at(&p.id), action: StashAction::Drop, id: Some(one.id.clone()), message: None })
        .await
        .unwrap();
    assert_eq!(r.stashes.iter().map(|s| s.message.as_str()).collect::<Vec<_>>(), ["two"]);
    let gone = c.call::<GitStash>(GitStashParams { place: at(&p.id), action: StashAction::Apply, id: Some(one.id), message: None }).await;
    assert_eq!(code(gone).0, ErrorCode::NotFound);
    let r = c
        .call::<GitStash>(GitStashParams { place: at(&p.id), action: StashAction::Pop, id: Some(two.id), message: None })
        .await
        .unwrap();
    assert!(r.stashes.is_empty());
    assert_eq!(std::fs::read_to_string(dir.join("README.md")).unwrap(), "second change\n");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn history_with_its_graph_and_a_commits_page() {
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let dir = repo(&h, "proj");
    let p = add(&c, &dir).await;
    git(&dir, &["switch", "-q", "-c", "side"]);
    commit(&dir, "side.txt", "a\nb\n", "on the side");
    git(&dir, &["switch", "-q", "main"]);
    commit(&dir, "README.md", "# A project\n\nHello again.\n", "say hello again");
    git(&dir, &["merge", "-q", "--no-ff", "side", "-m", "Merge side"]);
    git(&dir, &["tag", "v1"]);
    git(&dir, &["mv", "side.txt", "moved.txt"]);
    git(&dir, &["commit", "-q", "-m", "move it\n\nWith a body."]);

    let hp = |limit, skip, all| GitHistoryParams { place: at(&p.id), limit, skip, all, rev: None };
    let r = c.call::<GitHistory>(hp(3, 0, false)).await.unwrap();
    assert!(r.more);
    assert_eq!(r.commits.iter().map(|x| x.subject.as_str()).collect::<Vec<_>>(), ["move it", "Merge side", "on the side"]);
    assert_eq!(r.commits[1].parents.len(), 2);
    assert!(r.commits[1].refs.iter().any(|x| x == "tag: v1"), "{:?}", r.commits[1].refs);
    assert!(r.commits[0].refs.iter().any(|x| x.contains("main")));
    let rest = c.call::<GitHistory>(hp(10, 3, false)).await.unwrap();
    assert!(!rest.more);
    assert_eq!(rest.commits.iter().map(|x| x.subject.as_str()).collect::<Vec<_>>(), ["say hello again", "first"]);
    assert!(rest.commits[1].parents.is_empty());
    // Checkpoints and the stash are never in a history of every branch.
    std::fs::write(dir.join("README.md"), "dirty\n").unwrap();
    git(&dir, &["stash", "-q"]);
    let all = c.call::<GitHistory>(hp(50, 0, true)).await.unwrap();
    assert_eq!(all.commits.len(), 5);
    assert_eq!(code(c.call::<GitHistory>(hp(0, 0, false)).await).0, ErrorCode::BadRequest);

    let page = c.call::<GitShow>(GitShowParams { place: at(&p.id), id: r.commits[0].short.clone() }).await.unwrap().commit;
    assert_eq!((page.commit.subject.as_str(), page.body.as_str()), ("move it", "With a body."));
    assert_eq!(page.files.len(), 1);
    assert_eq!((page.files[0].status, page.files[0].from.as_deref(), page.files[0].path.as_str()), (FileStatus::Renamed, Some("side.txt"), "moved.txt"));
    let merge = c.call::<GitShow>(GitShowParams { place: at(&p.id), id: r.commits[1].id.clone() }).await.unwrap().commit;
    assert_eq!(merge.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["side.txt"]);
    let first = rest.commits[1].id.clone();
    let root = c.call::<GitShow>(GitShowParams { place: at(&p.id), id: first.clone() }).await.unwrap().commit;
    assert_eq!((root.files[0].status, root.files[0].add), (FileStatus::Added, 3));
    let d = c
        .call::<GitShowFile>(GitShowFileParams { place: at(&p.id), id: r.commits[2].id.clone(), path: "side.txt".into() })
        .await
        .unwrap();
    assert_eq!(d.total, 3);
    assert_eq!((d.lines[1].kind, d.lines[1].text.as_str(), d.lines[2].new), (DiffKind::Add, "a", Some(2)));
    assert_eq!(code(c.call::<GitShow>(GitShowParams { place: at(&p.id), id: "--all".into() }).await).0, ErrorCode::BadRequest);
    assert_eq!(code(c.call::<GitShow>(GitShowParams { place: at(&p.id), id: "deadbeef".into() }).await).0, ErrorCode::NotFound);
    let bad = c.call::<GitShowFile>(GitShowFileParams { place: at(&p.id), id: first, path: "../x".into() }).await;
    assert_eq!(code(bad).0, ErrorCode::BadRequest);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stopped_merge_resolved_file_by_file() {
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let dir = repo(&h, "proj");
    let p = add(&c, &dir).await;
    commit(&dir, "a.txt", "top\nmiddle\nbottom\n", "a");
    commit(&dir, "b.txt", "one\n", "b");
    git(&dir, &["switch", "-q", "-c", "feature"]);
    commit(&dir, "a.txt", "top\nfeature middle\nbottom\n", "feature a");
    commit(&dir, "b.txt", "feature one\n", "feature b");
    git(&dir, &["switch", "-q", "main"]);
    commit(&dir, "a.txt", "top\nmain middle\nbottom\n", "main a");
    commit(&dir, "b.txt", "main one\n", "main b");
    let none = c.call::<GitConflicts>(at(&p.id)).await.unwrap();
    assert!(none.op.is_none() && none.files.is_empty());
    let st = Command::new("git").args(["merge", "-q", "feature"]).current_dir(&dir).env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap();
    assert!(!st.status.success());

    let r = c.call::<GitConflicts>(at(&p.id)).await.unwrap();
    assert_eq!(r.op, Some(StoppedOp::Merge));
    assert_eq!((r.theirs.as_deref(), r.ours.as_deref()), (Some("feature"), Some("main")));
    assert_eq!(r.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["a.txt", "b.txt"]);
    let a = &r.files[0];
    assert_eq!(a.conflicts, 1);
    assert_eq!(a.parts[0].same.as_deref(), Some(&["top".to_string()][..]));
    assert_eq!(a.parts[1].ours.as_deref(), Some(&["main middle".to_string()][..]));
    assert_eq!(a.parts[1].theirs.as_deref(), Some(&["feature middle".to_string()][..]));
    // Continue is refused while a file still conflicts.
    let early = c.call::<GitMergeEnd>(GitMergeEndParams { place: at(&p.id), end: MergeEnd::Continue }).await;
    assert!(code(early).1.contains("still have conflicts"));
    // A file that changed since it was read is refused.
    let stale = c
        .call::<GitResolve>(GitResolveParams { place: at(&p.id), path: "a.txt".into(), seen: "old".into(), picks: Some(vec![ConflictPick::Both]), text: None, side: None })
        .await;
    assert!(code(stale).1.contains("changed since"));
    let r2 = c
        .call::<GitResolve>(GitResolveParams { place: at(&p.id), path: "a.txt".into(), seen: a.seen.clone(), picks: Some(vec![ConflictPick::Both]), text: None, side: None })
        .await
        .unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "top\nmain middle\nfeature middle\nbottom\n");
    assert_eq!(r2.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["b.txt"]);
    // Outside the folder, or not conflicted: refused.
    let out_of = c
        .call::<GitResolve>(GitResolveParams { place: at(&p.id), path: "../b.txt".into(), seen: "x".into(), picks: None, text: Some("x".into()), side: None })
        .await;
    assert_eq!(code(out_of).0, ErrorCode::BadRequest);
    let done = c
        .call::<GitResolve>(GitResolveParams { place: at(&p.id), path: "a.txt".into(), seen: "x".into(), picks: None, text: Some("x".into()), side: None })
        .await;
    assert!(code(done).1.contains("no conflict"));
    let b = &r2.files[0];
    c.call::<GitResolve>(GitResolveParams { place: at(&p.id), path: "b.txt".into(), seen: b.seen.clone(), picks: None, text: None, side: Some(ConflictPick::Theirs) })
        .await
        .unwrap();
    assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), "feature one\n");
    c.call::<GitMergeEnd>(GitMergeEndParams { place: at(&p.id), end: MergeEnd::Continue }).await.unwrap();
    assert_eq!(out(&dir, &["log", "-1", "--format=%P"]).split_whitespace().count(), 2);
    assert!(c.call::<GitConflicts>(at(&p.id)).await.unwrap().op.is_none());

    // Abort puts a merge back as it was.
    git(&dir, &["switch", "-q", "-c", "again", "HEAD~1"]);
    let head = out(&dir, &["rev-parse", "HEAD"]);
    let _ = Command::new("git").args(["merge", "-q", "feature"]).current_dir(&dir).env("GIT_CONFIG_GLOBAL", "/dev/null").output();
    assert_eq!(c.call::<GitConflicts>(at(&p.id)).await.unwrap().op, Some(StoppedOp::Merge));
    c.call::<GitMergeEnd>(GitMergeEndParams { place: at(&p.id), end: MergeEnd::Abort }).await.unwrap();
    assert_eq!(out(&dir, &["rev-parse", "HEAD"]), head);
    let nothing = c.call::<GitMergeEnd>(GitMergeEndParams { place: at(&p.id), end: MergeEnd::Abort }).await;
    assert!(code(nothing).1.contains("nothing is stopped"));
}

/// The stand-in `gh`, answering by its first two arguments.
fn gh_script(standin: &StandIn, by: serde_json::Value) {
    let mut by = by;
    by["auth status"] = json!([{"err": "github.com\n  ✓ Logged in to github.com account sam (keyring)"}, {"exit": 0}]);
    standin.script("gh", json!({ "byArgs": by }));
}

fn pr_json(state: &str, checks: serde_json::Value, mergeable: &str, reviews: serde_json::Value, comments: usize) -> serde_json::Value {
    json!({"number": 12, "url": "https://github.com/acme/proj/pull/12", "title": "Make it faster", "state": state, "isDraft": false,
        "author": {"login": "ann"}, "headRefName": "faster", "baseRefName": "main", "createdAt": "2026-11-20T09:00:00Z",
        "updatedAt": "2026-11-25T10:20:30Z", "body": "It is faster.", "mergeable": mergeable, "reviewDecision": "",
        "statusCheckRollup": checks, "additions": 40, "deletions": 2,
        "files": [{"path": "src/fast.rs", "additions": 40, "deletions": 2}],
        "comments": (0..comments).map(|i| json!({"author": {"login": "bob"}, "body": format!("c{i}"), "createdAt": "2026-11-21T09:00:00Z"})).collect::<Vec<_>>(),
        "reviews": reviews,
        "commits": [{"oid": "abcdef1234567", "messageHeadline": "Make it faster", "authoredDate": "2026-11-20T08:00:00Z", "authors": [{"login": "ann"}]}]})
}

async fn gh_project(h: &Harness, c: &Client) -> (PathBuf, Project) {
    let dir = repo(h, "proj");
    git(&dir, &["remote", "add", "origin", "https://github.com/acme/proj.git"]);
    let p = add(c, &dir).await;
    (dir, p)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pull_requests_and_issues_through_gh() {
    let tmp = TempDir::new("gh");
    let standin = StandIn::new(tmp.path(), &["gh"]);
    let fail = json!([{"name": "build", "status": "COMPLETED", "conclusion": "FAILURE", "detailsUrl": "https://github.com/acme/proj/actions/runs/1"}]);
    let list = json!([{"number": 12, "title": "Make it faster", "state": "OPEN", "isDraft": false, "author": {"login": "ann"},
        "headRefName": "faster", "baseRefName": "main", "updatedAt": "2026-11-25T10:20:30Z", "url": "https://github.com/acme/proj/pull/12",
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "FAILURE"}}}]}, "reviewDecision": "REVIEW_REQUIRED", "additions": 40, "deletions": 2, "comments": {"totalCount": 1}}]);
    gh_script(&standin, json!({
        "api graphql": [{"out": {"data": {"repository": {
            "pullRequests": {"nodes": list, "pageInfo": {"hasNextPage": true, "endCursor": "abc=="}},
            "issues": {"nodes": [{"number": 3, "title": "It is slow", "state": "OPEN", "author": {"login": "dee"}, "updatedAt": "2026-11-24T00:00:00Z",
            "url": "https://github.com/acme/proj/issues/3", "comments": [], "labels": {"nodes": [{"name": "bug"}]}}], "pageInfo": {"hasNextPage": false}}
        }}}}, {"exit": 0}],
        "pr view": [{"out": pr_json("OPEN", fail.clone(), "MERGEABLE", json!([{"author": {"login": "cy"}, "state": "COMMENTED", "body": "nice", "submittedAt": "2026-11-22T09:00:00Z"}]), 1)}, {"exit": 0}],
        "api repos/acme/proj/pulls/12/comments?per_page=100": [{"out": [{"path": "src/fast.rs", "line": 3, "user": {"login": "cy"}, "created_at": "2026-11-22T09:01:00Z", "body": "why?"}]}, {"exit": 0}],
        "pr diff": [{"out": "diff --git a/src/fast.rs b/src/fast.rs\n--- a/src/fast.rs\n+++ b/src/fast.rs\n@@ -1,1 +1,2 @@\n a\n+b"}, {"exit": 0}],
        "pr review": [{"waitEof": true}, {"exit": 0}],
        "pr comment": [{"waitEof": true}, {"exit": 0}],
        "pr merge": [{"exit": 0}],
        "issue view": [{"out": {"number": 3, "title": "It is slow", "state": "OPEN", "author": {"login": "dee"}, "updatedAt": "2026-11-24T00:00:00Z",
            "createdAt": "2026-11-23T00:00:00Z", "url": "https://github.com/acme/proj/issues/3", "body": "Very.", "labels": [],
            "comments": [{"author": {"login": "ann"}, "body": "On it.", "createdAt": "2026-11-24T00:00:00Z"}]}}, {"exit": 0}],
        "issue comment": [{"waitEof": true}, {"exit": 0}],
        "repo view": [{"out": {"nameWithOwner": "acme/proj", "url": "https://github.com/acme/proj", "description": "A project", "isPrivate": true,
            "defaultBranchRef": {"name": "main"}, "stargazerCount": 5, "forkCount": 1, "issues": {"totalCount": 4}, "pullRequests": {"totalCount": 2},
            "primaryLanguage": {"name": "Rust"}, "pushedAt": "2026-11-25T00:00:00Z"}}, {"exit": 0}],
        "api repos/acme/proj/readme": [{"out": "# Proj\n\nHello."}, {"exit": 0}],
    }));
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, _snap, _ev) = h.client().await;
    let (_dir, p) = gh_project(&h, &c).await;

    let r = c.call::<GhPrs>(GhListParams { after: None, place: at(&p.id), state: PrListState::Open, limit: 30 }).await.unwrap();
    assert_eq!(r.repo, "acme/proj");
    let row = &r.prs[0];
    assert_eq!((row.number, row.checks, row.review, row.comments, row.at), (12, PrChecks::Failing, PrReview::Required, 1, 1_795_602_030_000));
    assert_eq!(r.next.as_deref(), Some("abc=="));
    let argv = standin.log("gh").into_iter().find(|e| e["argv"][1] == "graphql").unwrap();
    let argv: Vec<String> = argv["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect();
    assert!(argv.iter().any(|a| a == "owner=acme") && argv.iter().any(|a| a == "name=proj"));
    assert!(argv.iter().any(|a| a.contains("states:[OPEN]")));

    let pr = c.call::<GhPr>(GhNumberParams { place: at(&p.id), number: 12 }).await.unwrap().pr;
    assert_eq!((pr.repo.as_str(), pr.body.as_str(), pr.mergeable), ("acme/proj", "It is faster.", Mergeable::Yes));
    assert_eq!(pr.check_runs[0].state, CheckState::Failing);
    assert_eq!(pr.files[0].path, "src/fast.rs");
    assert_eq!(pr.line_comments[0].line, Some(3));
    let kinds: Vec<PrEventKind> = pr.events.iter().map(|e| e.kind).collect();
    assert_eq!(kinds, [PrEventKind::Commit, PrEventKind::Comment, PrEventKind::Review]);
    assert!(!pr.mine);
    let d = c.call::<GhPrFile>(GhPrFileParams { place: at(&p.id), number: 12, path: "src/fast.rs".into() }).await.unwrap();
    assert_eq!(d.total, 3);

    // Comment, approve, ask for changes, merge: each through gh, the words on its standard input.
    let act = |action, body: Option<&str>| GhPrActParams { place: at(&p.id), number: 12, action, body: body.map(str::to_string), method: None };
    assert_eq!(code(c.call::<GhPrAct>(act(PrAction::RequestChanges, None)).await).0, ErrorCode::BadRequest);
    c.call::<GhPrAct>(act(PrAction::Comment, Some("Looks good"))).await.unwrap();
    c.call::<GhPrAct>(act(PrAction::RequestChanges, Some("Please add a test"))).await.unwrap();
    c.call::<GhPrAct>(act(PrAction::Approve, None)).await.unwrap();
    c.call::<GhPrAct>(act(PrAction::Merge, None)).await.unwrap();
    let log = standin.log("gh");
    let starts: Vec<Vec<String>> = log
        .iter()
        .filter(|e| e["argv"].is_array())
        .map(|e| e["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect())
        .collect();
    let find = |a: &str, b: &str| starts.iter().filter(|s| s.len() > 1 && s[0] == a && s[1] == b).cloned().collect::<Vec<_>>();
    assert!(find("pr", "comment")[0].ends_with(&["--body-file".to_string(), "-".to_string()]));
    let reviews = find("pr", "review");
    assert!(reviews[0].contains(&"--request-changes".to_string()) && reviews[1].contains(&"--approve".to_string()));
    let merge = &find("pr", "merge")[0];
    assert!(merge.contains(&"--squash".to_string()));
    assert!(!merge.iter().any(|a| a == "--admin" || a == "--auto" || a == "--delete-branch"));
    let said: Vec<String> = log.iter().filter_map(|e| e["stdin"].as_str().map(str::to_string)).collect();
    assert!(said.contains(&"Looks good".to_string()) && said.contains(&"Please add a test".to_string()));

    let is = c.call::<GhIssues>(GhListParams { after: None, place: at(&p.id), state: PrListState::Open, limit: 30 }).await.unwrap();
    assert_eq!((is.issues[0].number, is.issues[0].labels.clone()), (3, vec!["bug".to_string()]));
    let issue = c.call::<GhIssue>(GhNumberParams { place: at(&p.id), number: 3 }).await.unwrap().issue;
    assert_eq!((issue.body.as_str(), issue.events.len()), ("Very.", 1));
    c.call::<GhIssueComment>(GhCommentParams { place: at(&p.id), number: 3, body: "Thanks".into() }).await.unwrap();
    let repo = c.call::<GhRepo>(at(&p.id)).await.unwrap().repo;
    assert_eq!((repo.repo.as_str(), repo.open_issues, repo.open_prs, repo.private), ("acme/proj", 4, 2, true));
    assert_eq!(repo.readme.trim_end(), "# Proj\n\nHello.");

    // The project's own repository wins over its remote's (SHELL-49); a bad one is refused.
    let up = |r: &str| ProjectUpdateParams { id: p.id.clone(), name: None, color: None, order: None, repo: Some(r.into()) };
    assert_eq!(code(c.call::<ProjectUpdate>(up("not a repo")).await).0, ErrorCode::BadRequest);
    c.call::<ProjectUpdate>(up("https://github.com/acme/other")).await.unwrap();
    let r = c.call::<GhPrs>(GhListParams { after: None, place: at(&p.id), state: PrListState::All, limit: 5 }).await.unwrap();
    assert_eq!(r.repo, "acme/other");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_watched_pull_request_tells_the_agent_and_merges_when_green() {
    let tmp = TempDir::new("watch");
    let standin = StandIn::new(tmp.path(), &["gh"]);
    let pending = json!([{"name": "build", "status": "IN_PROGRESS", "conclusion": ""}]);
    let failed = json!([{"name": "build", "status": "COMPLETED", "conclusion": "FAILURE"}]);
    let passed = json!([{"name": "build", "status": "COMPLETED", "conclusion": "SUCCESS"}]);
    let view = |checks: &serde_json::Value, reviews: serde_json::Value, comments| {
        json!({"pr view": [{"out": pr_json("OPEN", checks.clone(), "MERGEABLE", reviews, comments)}, {"exit": 0}], "pr merge": [{"exit": 0}]})
    };
    gh_script(&standin, view(&pending, json!([]), 0));
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, _snap, mut ev) = h.client().await;
    let (_dir, p) = gh_project(&h, &c).await;
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "hi")).await.unwrap();
    ev.until_run_ends(&tid).await;
    // No pull request of its own and none named: refused.
    let r = c.call::<PrWatchSet>(PrWatchParams { thread_id: tid.clone(), off: false, number: None, tell_agent: true, merge_when_green: false }).await;
    assert_eq!(code(r).0, ErrorCode::BadRequest);
    let w = c
        .call::<PrWatchSet>(PrWatchParams { thread_id: tid.clone(), off: false, number: Some(12), tell_agent: true, merge_when_green: false })
        .await
        .unwrap()
        .watch
        .unwrap();
    assert_eq!((w.number, w.checks, w.tell_agent), (12, Some(PrChecks::Pending), true));
    let opened = c.open_thread(&tid).await.unwrap();
    let notices = |d: &ThreadDetail| d.entries.iter().filter(|e| matches!(e, Entry::Notice(n) if n.notice == Notice::PrWatch)).count();
    assert_eq!(notices(&opened), 0, "the first look only records");
    let users = |d: &ThreadDetail| d.entries.iter().filter(|e| matches!(e, Entry::User(_))).count();
    let before = users(&opened);

    // The checks fail and a review asks for changes: both said in the thread, and told to the agent.
    gh_script(&standin, view(&failed, json!([{"author": {"login": "cy"}, "state": "CHANGES_REQUESTED", "body": "no", "submittedAt": "2026-11-22T09:00:00Z"}]), 0));
    c.call::<PrRefresh>(ThreadIdParams { thread_id: tid.clone() }).await.unwrap();
    ev.until_run_ends(&tid).await;
    let d = c.open_thread(&tid).await.unwrap();
    let words: Vec<String> = d
        .entries
        .iter()
        .filter_map(|e| if let Entry::Notice(n) = e { n.detail.clone().filter(|_| n.notice == Notice::PrWatch) } else { None })
        .collect();
    assert_eq!(words, ["#12: checks failed (build)", "#12: cy asked for changes"]);
    let mut told: Vec<String> = d
        .entries
        .iter()
        .filter_map(|e| if let Entry::User(u) = e { Some(u.text.clone()) } else { None })
        .skip(before)
        .collect();
    told.extend(d.queue.iter().map(|q| q.text.clone()));
    assert!(told[0].starts_with("Lumen is watching pull request #12") && told[0].contains("checks failed: build"), "{told:?}");
    assert!(told.iter().any(|t| t.contains("cy left a review asking for changes")), "{told:?}");

    // Merge when green, asked for now: once the checks pass it is squash-merged and the watch ends.
    c.call::<PrWatchSet>(PrWatchParams { thread_id: tid.clone(), off: false, number: Some(12), tell_agent: false, merge_when_green: true })
        .await
        .unwrap();
    gh_script(&standin, view(&passed, json!([]), 0));
    c.call::<PrRefresh>(ThreadIdParams { thread_id: tid.clone() }).await.unwrap();
    let merge: Vec<String> = standin
        .log("gh")
        .iter()
        .filter(|e| e["argv"][1] == "merge")
        .flat_map(|e| e["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect::<Vec<_>>())
        .collect();
    assert!(merge.contains(&"--squash".to_string()) && merge.contains(&"12".to_string()), "{merge:?}");
    let d = c.open_thread(&tid).await.unwrap();
    assert!(d.shell.pr_watch.is_none());
    assert!(d.entries.iter().any(|e| matches!(e, Entry::Notice(n) if n.notice == Notice::PrMerged)));

    // Watching again and stopping.
    c.call::<PrWatchSet>(PrWatchParams { thread_id: tid.clone(), off: false, number: Some(12), tell_agent: false, merge_when_green: false })
        .await
        .unwrap();
    let r = c.call::<PrWatchSet>(PrWatchParams { thread_id: tid.clone(), off: true, number: None, tell_agent: false, merge_when_green: false }).await.unwrap();
    assert!(r.watch.is_none());
    assert!(c.open_thread(&tid).await.unwrap().shell.pr_watch.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn signing_in_shows_the_code_and_never_a_token() {
    // Round 15, lane github: the engine signs in itself (with gh beside it, signed out, never asked to log in).
    common::github::keystore_in_memory();
    let gh = common::github::GitHub::new().await;
    gh.play(None, &[common::github::Ans::Pending, common::github::Ans::Token]);
    let tmp = TempDir::new("signin");
    let standin = StandIn::new(tmp.path(), &["gh"]);
    standin.script(
        "gh",
        json!({"byArgs": {
            "auth status": [{"err": "You are not logged into any GitHub hosts. To log in, run: gh auth login"}, {"exit": 1}],
        }}),
    );
    let mut cfg = config(&tmp.path().join("home"), Some(standin.dir.clone().into_os_string()));
    cfg.github_standin = Some(gh.url.clone());
    let h = Harness { running: Some(lumen_engine::start(cfg, Some(0)).await.unwrap()), tmp };
    let (c, _snap, mut ev) = h.client().await;
    let s = c.call::<GhStatusGet>(GhMachineParams::default()).await.unwrap();
    assert_eq!(s.gh, GhState::SignedOut);
    c.call::<GhSignInStart>(GhMachineParams::default()).await.unwrap();
    let evs = ev
        .until(|e| matches!(e, Event::Github(g) if g.status.sign_in.as_ref().is_some_and(|s| s.state == GhSignInState::Waiting)))
        .await;
    let Some(Event::Github(g)) = evs.last() else { unreachable!() };
    let si = g.status.sign_in.clone().unwrap();
    assert_eq!((si.code.as_deref(), si.url.as_deref()), (Some("AB12-CD34"), Some("https://github.com/login/device")));
    let evs = ev
        .until(|e| matches!(e, Event::Github(g) if g.status.sign_in.as_ref().is_some_and(|s| s.state == GhSignInState::SignedIn)))
        .await;
    let Some(Event::Github(g)) = evs.last() else { unreachable!() };
    assert_eq!((g.status.gh, g.status.login.as_deref(), g.status.via), (GhState::Ready, Some("sam"), Some(GhVia::Lumen)));
    assert!(g.status.sign_in.as_ref().unwrap().code.is_none());
    assert!(!format!("{evs:?}").contains(common::github::TOKEN), "never a token");
    let asked: Vec<String> = standin.log("gh").iter().filter_map(|e| e["argv"][1].as_str().map(str::to_string)).collect();
    assert!(asked.iter().all(|a| a == "status"), "gh is never asked to log in or set up git: {asked:?}");
}

/// Round 16 (ghlinks): a GitHub link opened in Lumen names any repository (`GitPlace.repo`): every gh command names it
/// with `-R` (or as `repo view`'s and the API's own), runs in the engine's own folder when no project is named, and
/// finds no thread of this computer; a project named beside it keeps its folder but not its repository. A name that is
/// not exactly `owner/name` is refused before gh runs. Signed out says so in the words the page reads.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn any_repository_by_its_name() {
    let tmp = TempDir::new("ghany");
    let standin = StandIn::new(tmp.path(), &["gh"]);
    let issue = json!({"number": 1, "title": "A first issue", "state": "OPEN", "author": {"login": "someone"}, "updatedAt": "2026-11-24T00:00:00Z",
        "createdAt": "2026-11-23T00:00:00Z", "url": "https://github.com/facebook/react/issues/1", "body": "Hello.", "labels": [], "comments": []});
    let mut pr = pr_json("OPEN", json!([]), "MERGEABLE", json!([]), 0);
    pr["url"] = json!("https://github.com/facebook/react/pull/12");
    gh_script(&standin, json!({
        "issue view": [{"out": issue}, {"exit": 0}],
        "issue comment": [{"waitEof": true}, {"exit": 0}],
        "pr view": [{"out": pr}, {"exit": 0}],
        "api repos/facebook/react/pulls/12/comments?per_page=100": [{"out": []}, {"exit": 0}],
        "pr diff": [{"out": "diff --git a/src/fast.rs b/src/fast.rs\n--- a/src/fast.rs\n+++ b/src/fast.rs\n@@ -1,1 +1,2 @@\n a\n+b"}, {"exit": 0}],
        "pr comment": [{"waitEof": true}, {"exit": 0}],
        "api graphql": [{"out": {"data": {"repository": {
            "pullRequests": {"nodes": [], "pageInfo": {"hasNextPage": false}},
            "issues": {"nodes": [], "pageInfo": {"hasNextPage": false}}
        }}}}, {"exit": 0}],
        "repo view": [{"out": {"nameWithOwner": "facebook/react", "url": "https://github.com/facebook/react", "description": "A library", "isPrivate": false,
            "defaultBranchRef": {"name": "main"}, "stargazerCount": 5, "forkCount": 1, "issues": {"totalCount": 4}, "pullRequests": {"totalCount": 2},
            "primaryLanguage": {"name": "JavaScript"}, "pushedAt": "2026-11-25T00:00:00Z"}}, {"exit": 0}],
        "api repos/facebook/react/readme": [{"out": "# React"}, {"exit": 0}],
    }));
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, _snap, _ev) = h.client().await;
    // A project of this computer on another repository (acme/proj): never named for this link.
    let (dir, p) = gh_project(&h, &c).await;
    let any = || GitPlace { thread_id: None, project_id: None, repo: Some("facebook/react".into()) };

    let i = c.call::<GhIssue>(GhNumberParams { place: any(), number: 1 }).await.unwrap().issue;
    assert_eq!((i.repo.as_str(), i.row.title.as_str(), i.body.as_str()), ("facebook/react", "A first issue", "Hello."));
    c.call::<GhIssueComment>(GhCommentParams { place: any(), number: 1, body: "Thanks".into() }).await.unwrap();
    let pr = c.call::<GhPr>(GhNumberParams { place: any(), number: 12 }).await.unwrap().pr;
    assert_eq!((pr.repo.as_str(), pr.row.thread_id.as_ref()), ("facebook/react", None));
    let d = c.call::<GhPrFile>(GhPrFileParams { place: any(), number: 12, path: "src/fast.rs".into() }).await.unwrap();
    assert_eq!(d.total, 3);
    c.call::<GhPrAct>(GhPrActParams { place: any(), number: 12, action: PrAction::Comment, body: Some("Nice".into()), method: None }).await.unwrap();
    assert_eq!(c.call::<GhPrs>(GhListParams { after: None, place: any(), state: PrListState::Open, limit: 5 }).await.unwrap().repo, "facebook/react");
    assert_eq!(c.call::<GhIssues>(GhListParams { after: None, place: any(), state: PrListState::Open, limit: 5 }).await.unwrap().repo, "facebook/react");
    let rp = c.call::<GhRepo>(any()).await.unwrap().repo;
    assert_eq!((rp.repo.as_str(), rp.readme.trim_end(), rp.private), ("facebook/react", "# React", false));

    // Every command named the link's repository and ran in the engine's own folder, never the project's.
    let home = h.home().canonicalize().unwrap();
    let ran: Vec<(Vec<String>, String)> = standin
        .log("gh")
        .iter()
        .filter(|e| e["argv"].is_array() && e["argv"][0] != "auth")
        .map(|e| (e["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect(), e["cwd"].as_str().unwrap_or("").to_string()))
        .collect();
    assert!(ran.len() >= 10, "{ran:?}");
    for (argv, cwd) in &ran {
        let named = argv.windows(2).any(|w| w == ["-R", "facebook/react"])
            || (argv[0] == "repo" && argv[2] == "facebook/react")
            || (argv[1] == "graphql" && argv.iter().any(|a| a == "owner=facebook") && argv.iter().any(|a| a == "name=react"))
            || (argv[0] == "api" && argv[1].starts_with("repos/facebook/react/"));
        assert!(named, "{argv:?}");
        assert!(!argv.iter().any(|a| a.contains("acme/proj")), "{argv:?}");
        let cwd = std::path::Path::new(cwd).canonicalize().unwrap();
        assert!(cwd.starts_with(&home), "{cwd:?} is not under {home:?}");
        assert!(!cwd.starts_with(dir.canonicalize().unwrap()), "{cwd:?}");
    }
    let said: Vec<String> = standin.log("gh").iter().filter_map(|e| e["stdin"].as_str().map(str::to_string)).collect();
    assert!(said.contains(&"Thanks".to_string()) && said.contains(&"Nice".to_string()));

    // Beside a project, the project's folder and the link's repository.
    let beside = GitPlace { thread_id: None, project_id: Some(p.id.clone()), repo: Some("facebook/react".into()) };
    c.call::<GhIssue>(GhNumberParams { place: beside, number: 1 }).await.unwrap();
    let last = standin.log("gh").into_iter().filter(|e| e["argv"][0] == "issue").last().unwrap();
    assert!(last["argv"].as_array().unwrap().windows(2).any(|w| w[0] == "-R" && w[1] == "facebook/react"));
    assert_eq!(std::path::Path::new(last["cwd"].as_str().unwrap()).canonicalize().unwrap(), dir.canonicalize().unwrap());

    // Not exactly owner/name: refused before gh runs.
    let before = standin.log("gh").len();
    for bad in ["", "react", "a/b/c", "../x", "x/..", "-R/x", "x/-y", "https://github.com/facebook/react", "facebook/react.git", "face book/react", "a/b;c", "a/b#1"] {
        let place = GitPlace { thread_id: None, project_id: None, repo: Some(bad.into()) };
        assert_eq!(code(c.call::<GhIssue>(GhNumberParams { place, number: 1 }).await).0, ErrorCode::BadRequest, "{bad:?}");
    }
    assert_eq!(standin.log("gh").len(), before);

    // gh signed out: the page reads "gh is not signed in" (unavailable) and offers the sign-in.
    gh_script(&standin, json!({ "issue view": [{"err": "To get started with GitHub CLI, please run:  gh auth login"}, {"exit": 4}] }));
    let r = code(c.call::<GhIssue>(GhNumberParams { place: any(), number: 1 }).await);
    assert_eq!(r.0, ErrorCode::Unavailable, "{r:?}");
    assert!(r.1.contains("not signed in"), "{r:?}");
}

/// Round 18: a long page asks for many chips at once: the same link is looked at once, and never more than four
/// `gh api` runs go at the same time.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn many_chips_at_once_run_gh_once_each_and_four_at_a_time() {
    let tmp = TempDir::new("ghpeeks");
    let standin = StandIn::new(tmp.path(), &["gh"]);
    let mut by = json!({});
    for n in 1..=12 {
        by[format!("api repos/acme/busy/issues/{n}")] = json!([{"sleep": 150}, {"out": {"number": n, "title": format!("Issue {n}"), "state": "open", "html_url": format!("https://github.com/acme/busy/issues/{n}")}}, {"exit": 0}]);
    }
    gh_script(&standin, by);
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, _snap, _ev) = h.client().await;
    let refs: Vec<GhPeekRef> = (1..=12).map(|n| GhPeekRef { repo: "acme/busy".into(), number: Some(n) }).collect();
    // Twenty messages with the same twelve links, all at once.
    let calls = (0..20).map(|_| c.call::<GhPeekGet>(GhPeekParams { refs: refs.clone() }));
    let t0 = std::time::Instant::now();
    for r in futures_util::future::join_all(calls).await {
        let r = r.unwrap();
        assert_eq!(r.items.len(), 12);
        assert!(r.items.iter().all(|x| x.title.starts_with("Issue ")), "{:?}", r.items);
    }
    let took = t0.elapsed();
    let runs: Vec<_> = standin.log("gh").into_iter().filter(|e| e["argv"][0] == "api").collect();
    assert_eq!(runs.len(), 12, "each link looked at once: {runs:?}");
    // Twelve runs of 150 ms, four at a time: three rounds, never all twelve together.
    assert!(took >= std::time::Duration::from_millis(440), "{took:?}");
}
