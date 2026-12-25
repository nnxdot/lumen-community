//! Round 28 (lane review, Sam's 111): the Review page's board through the stand-in installed as `gh`, which answers
//! from the script each test gives it. GitHub is never called.

mod common;

use std::path::PathBuf;

use common::*;
use lumen_client::Client;
use lumen_proto::*;
use serde_json::json;

fn gh_script(standin: &StandIn, by: serde_json::Value) {
    let mut by = by;
    by["auth status"] = json!([{"err": "github.com\n  ✓ Logged in to github.com account sam (keyring)"}, {"exit": 0}]);
    standin.script("gh", json!({ "byArgs": by }));
}

async fn gh_project(h: &Harness, c: &Client) -> (PathBuf, Project) {
    let dir = h.repo("proj");
    git(&dir, &["remote", "add", "origin", "https://github.com/acme/proj.git"]);
    let p = c.call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None }).await.unwrap().project;
    (dir, p)
}

const ALERTS: &str = "alerts?state=open&per_page=30";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_board_reads_her_repositories_and_ties_threads() {
    let tmp = TempDir::new("board");
    let standin = StandIn::new(tmp.path(), &["gh"]);
    let fail = json!([{"name": "test / signer", "status": "COMPLETED", "conclusion": "FAILURE", "workflowName": "CI", "detailsUrl": "https://github.com/acme/proj/actions/runs/1"},
        {"name": "lint", "status": "COMPLETED", "conclusion": "SUCCESS"}]);
    let pr = |n: u64, author: &str, asked: serde_json::Value| {
        json!({"number": n, "title": format!("Change {n}"), "state": "OPEN", "isDraft": false, "author": {"login": author}, "headRefName": "b", "baseRefName": "main",
            "updatedAt": "2026-12-01T10:00:00Z", "url": format!("https://github.com/acme/proj/pull/{n}"), "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "FAILURE", "contexts": {"nodes": fail}}}}]}, "reviewDecision": "REVIEW_REQUIRED",
            "reviewRequests": {"nodes": asked}, "additions": 1, "deletions": 0, "comments": [], "labels": []})
    };
    gh_script(&standin, json!({
        "api graphql": [{"out": {"data": {"repository": {
            "defaultBranchRef": {"name": "main", "target": {"statusCheckRollup": {"state": "FAILURE"}}},
            "pullRequests": {"nodes": [pr(12, "sam", json!([])), pr(13, "ann", json!([{"requestedReviewer": {"login": "sam"}}])), pr(14, "sam", json!([])), pr(15, "bob", json!([]))],
                "pageInfo": {"hasNextPage": true, "endCursor": "abc=="}},
            "issues": {"nodes": [{"number": 27, "title": "Pricing toggle forgets yearly", "state": "OPEN", "author": {"login": "dee"}, "updatedAt": "2026-12-01T00:00:00Z",
                "url": "https://github.com/acme/proj/issues/27", "comments": {"totalCount": 0}, "labels": {"nodes": [{"name": "bug", "color": "d73a4a"}]}}],
                "pageInfo": {"hasNextPage": false}}
        }}}}, {"exit": 0}],
        (format!("api repos/acme/proj/dependabot/{ALERTS}")): [{"out": [{"number": 7, "state": "open", "html_url": "https://github.com/acme/proj/security/dependabot/7",
            "created_at": "2026-11-30T00:00:00Z", "security_advisory": {"summary": "vite: path traversal", "severity": "high"},
            "security_vulnerability": {"package": {"name": "vite"}, "severity": "high", "vulnerable_version_range": "< 7.0.6", "first_patched_version": {"identifier": "7.0.6"}},
            "dependency": {"manifest_path": "package.json"}}]}, {"exit": 0}],
        (format!("api repos/acme/proj/code-scanning/{ALERTS}")): [{"err": "gh: Resource not accessible by integration (HTTP 403)"}, {"exit": 1}],
        (format!("api repos/acme/proj/secret-scanning/{ALERTS}")): [{"err": "gh: Secret scanning is disabled on this repository. (HTTP 404)"}, {"exit": 1}],
        "search prs": [{"out": [{"number": 5, "title": "Read the config once", "repository": {"name": "lib", "nameWithOwner": "other/lib"}, "author": {"login": "ann"},
            "updatedAt": "2026-12-02T00:00:00Z", "url": "https://github.com/other/lib/pull/5", "isDraft": true, "commentsCount": 2},
            {"number": 13, "title": "Change 13", "repository": {"nameWithOwner": "acme/proj"}, "author": {"login": "ann"}, "updatedAt": "2026-12-01T10:00:00Z",
            "url": "https://github.com/acme/proj/pull/13", "isDraft": false}]}, {"exit": 0}],
        "pr view": [{"out": {"number": 12, "url": "https://github.com/acme/proj/pull/12", "title": "Change 12", "state": "OPEN", "isDraft": false, "author": {"login": "sam"},
            "headRefName": "b", "baseRefName": "main", "updatedAt": "2026-12-01T10:00:00Z", "statusCheckRollup": fail, "reviewDecision": "", "comments": [], "reviews": []}}, {"exit": 0}],
    }));
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_REVIEW_BOARD));
    let (_dir, p) = gh_project(&h, &c).await;
    // A thread watching pull request 12: an agent of hers made it.
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "hi")).await.unwrap();
    ev.until_run_ends(&tid).await;
    c.call::<PrWatchSet>(PrWatchParams { thread_id: tid.clone(), off: false, number: Some(12), tell_agent: false, merge_when_green: false }).await.unwrap();

    let b = c.call::<ReviewBoardGet>(ReviewBoardParams::default()).await.unwrap();
    assert_eq!(b.login.as_deref(), Some("sam"));
    assert_eq!(b.repos.len(), 1);
    let r = &b.repos[0];
    assert_eq!((r.repo.as_str(), r.project_id.as_deref(), r.health, r.branch.as_deref()), ("acme/proj", Some(p.id.as_str()), BoardHealth::Failing, Some("main")));
    let why = |n: u64, repo: &str| b.prs.iter().find(|x| x.row.number == n && x.repo == repo).map(|x| x.why);
    assert_eq!(why(12, "acme/proj"), Some(BoardWhy::Agent));
    assert_eq!(why(13, "acme/proj"), Some(BoardWhy::Asked));
    assert_eq!(why(14, "acme/proj"), Some(BoardWhy::Mine));
    assert_eq!(why(15, "acme/proj"), Some(BoardWhy::Other));
    // Across GitHub: one in a repository none of her projects has, once; the one in hers is not twice.
    assert_eq!(why(5, "other/lib"), Some(BoardWhy::Asked));
    assert_eq!(b.prs.iter().filter(|x| x.row.number == 13).count(), 1);
    let twelve = b.prs.iter().find(|x| x.row.number == 12).unwrap();
    assert_eq!(twelve.row.thread_id.as_deref(), Some(tid.as_str()));
    assert_eq!(twelve.failing.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["test / signer"]);
    assert_eq!(b.issues[0].row.number, 27);
    assert_eq!(b.issues[0].thread_id, None);
    let a = &b.alerts[0];
    assert_eq!((a.kind, a.level, a.fixed_in.as_deref()), (SecurityKind::Dependabot, AlertLevel::High, Some("7.0.6")));
    // The lists the sign-in may not read, named; the rest read as usual.
    let gap = |k: SecurityKind| b.gaps.iter().find(|g| g.kind == k).map(|g| g.why);
    assert_eq!((gap(SecurityKind::Code), gap(SecurityKind::Secret), gap(SecurityKind::Dependabot)), (Some(GapWhy::Scope), Some(GapWhy::Off), None));
    // The issue's own list asked only for hers.
    let queries = || standin.log("gh").into_iter().filter(|e| e["argv"][1] == "graphql").map(|e| e["argv"].to_string()).collect::<Vec<_>>();
    assert_eq!(queries().len(), 1);
    assert!(queries()[0].contains("assignee:$login") && queries()[0].contains("login=sam"));
    assert_eq!(b.next.len(), 1);
    let more = c.call::<ReviewBoardGet>(ReviewBoardParams { fresh: false, page: Some(b.next[0].clone()) }).await.unwrap();
    assert!(more.issues.is_empty() && more.alerts.is_empty() && more.repos.is_empty());
    assert_eq!(queries().len(), 2);
    assert!(queries()[1].contains("after=abc==") && !queries()[1].contains("issues("));

    // A thread started from the issue and from the alert: the rows say so, at once (no new read of GitHub).
    let runs = standin.log("gh").iter().filter(|e| e["argv"].is_array()).count();
    let link = |kind, number, alert, thread_id: Option<String>| ReviewLinkParams { repo: "acme/proj".into(), kind, number, alert, thread_id };
    c.call::<ReviewLink>(link(BoardLinkKind::Issue, 27, None, Some(tid.clone()))).await.unwrap();
    c.call::<ReviewLink>(link(BoardLinkKind::Alert, 7, Some(SecurityKind::Dependabot), Some(tid.clone()))).await.unwrap();
    assert!(c.call::<ReviewLink>(link(BoardLinkKind::Issue, 27, None, Some("t-nope".into()))).await.is_err());
    let b = c.call::<ReviewBoardGet>(ReviewBoardParams::default()).await.unwrap();
    assert_eq!(b.issues[0].thread_id.as_deref(), Some(tid.as_str()));
    assert_eq!(b.alerts[0].thread_id.as_deref(), Some(tid.as_str()));
    // Asked again with `fresh` within twenty seconds: what was read, not GitHub again.
    let _ = c.call::<ReviewBoardGet>(ReviewBoardParams { fresh: true, page: None }).await.unwrap();
    assert_eq!(standin.log("gh").iter().filter(|e| e["argv"].is_array()).count(), runs);
    c.call::<ReviewLink>(link(BoardLinkKind::Issue, 27, None, None)).await.unwrap();
    let b = c.call::<ReviewBoardGet>(ReviewBoardParams::default()).await.unwrap();
    assert_eq!(b.issues[0].thread_id, None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn signed_out_the_board_says_so() {
    let tmp = TempDir::new("board-out");
    let standin = StandIn::new(tmp.path(), &["gh"]);
    standin.script("gh", json!({"byArgs": {"auth status": [{"err": "You are not logged into any GitHub hosts. To log in, run: gh auth login"}, {"exit": 1}]}}));
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, _snap, _ev) = h.client().await;
    let _ = gh_project(&h, &c).await;
    match c.call::<ReviewBoardGet>(ReviewBoardParams::default()).await {
        Err(lumen_client::Error::Api { code, .. }) => assert_eq!(code, ErrorCode::Unavailable),
        other => panic!("not refused: {other:?}"),
    }
}
