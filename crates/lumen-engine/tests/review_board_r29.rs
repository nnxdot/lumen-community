//! Round 29 (lane review, Sam's 133, "they take so long to load"): the Review page's board is kept in the engine's
//! store and given at once, GitHub read again behind it, the new board sent as the `review.board` event; every
//! repository is read side by side, at most eight gh processes at once. Through the stand-in installed as `gh`, which
//! answers from the script each test gives it. GitHub is never called.

mod common;

use std::time::{Duration, Instant};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const ALERTS: &str = "alerts?state=open&per_page=30";
const REPOS: [&str; 4] = ["p1", "p2", "p3", "p4"];

fn pr(repo: &str, n: u64) -> Value {
    json!({"number": n, "title": format!("Change {n}"), "state": "OPEN", "isDraft": false, "author": {"login": "ann"}, "headRefName": "b",
        "baseRefName": "main", "updatedAt": "2026-12-01T10:00:00Z", "url": format!("https://github.com/acme/{repo}/pull/{n}"),
        "statusCheckRollup": [], "reviewDecision": "", "reviewRequests": [], "additions": 1, "deletions": 0, "comments": [], "labels": []})
}

/// Every list answers after `ms`; each repository has the pull requests `prs` gives it.
fn gh_script(standin: &StandIn, ms: u64, signed_in: bool, prs: impl Fn(&str) -> Vec<Value>) {
    let slow = |out: Value| json!([{"sleep": ms}, {"out": out}, {"exit": 0}]);
    let mut by = json!({
        "search prs": slow(json!([])),
    });
    by["auth status"] = if signed_in {
        json!([{"err": "github.com\n  ✓ Logged in to github.com account sam (keyring)"}, {"exit": 0}])
    } else {
        json!([{"err": "You are not logged into any GitHub hosts. To log in, run: gh auth login"}, {"exit": 1}])
    };
    // The stand-in picks a run by the first two arguments (`api graphql`): every repository gets the same list.
    let mut rows = vec![];
    for r in REPOS {
        rows.extend(prs(r));
    }
    by["api graphql"] = slow(json!({"data": {"repository": {
        "defaultBranchRef": {"name": "main", "target": {"statusCheckRollup": {"state": "SUCCESS"}}},
        "pullRequests": {"nodes": rows, "pageInfo": {"hasNextPage": false}},
        "issues": {"nodes": [], "pageInfo": {"hasNextPage": false}}
    }}}));
    for r in REPOS {
        for k in ["dependabot", "code-scanning", "secret-scanning"] {
            by[format!("api repos/acme/{r}/{k}/{ALERTS}")] = slow(json!([]));
        }
    }
    standin.script("gh", json!({ "byArgs": by }));
}

async fn projects(h: &Harness, c: &lumen_client::Client) {
    for r in REPOS {
        let dir = h.repo(r);
        git(&dir, &["remote", "add", "origin", &format!("https://github.com/acme/{r}.git")]);
        c.call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None }).await.unwrap();
    }
}

/// The gh stand-ins running now (a list's, not the sign-in's look).
fn running(standin: &StandIn) -> usize {
    standin.log("gh").iter().filter(|e| e["argv"][0] != "auth").filter_map(|e| e["pid"].as_u64()).filter(|p| alive(*p)).count()
}

/// The pull requests' numbers on a board, sorted.
fn numbers(b: &ReviewBoard) -> Vec<u64> {
    let mut n: Vec<u64> = b.prs.iter().map(|x| x.row.number).collect();
    n.sort();
    n.dedup();
    n
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r29_board_is_read_side_by_side_kept_across_a_restart_and_read_again_behind() {
    let tmp = TempDir::new("board29");
    let standin = StandIn::new(tmp.path(), &["gh"]);
    gh_script(&standin, 800, true, |r| if r == "p1" { vec![pr(r, 12)] } else { vec![] });
    let mut h = Harness::with_agents(&standin, tmp).await;
    let (c, _snap, _ev) = h.client().await;
    projects(&h, &c).await;

    // The first read of all is waited for: four repositories, four requests each, and two searches, side by side (more
    // than one repository's four at once) and never more than eight gh at once.
    let mut most = 0;
    let first = {
        let read = c.call::<ReviewBoardGet>(ReviewBoardParams::default());
        tokio::pin!(read);
        loop {
            tokio::select! {
                r = &mut read => break r.unwrap(),
                _ = tokio::time::sleep(Duration::from_millis(15)) => most = most.max(running(&standin)),
            }
        }
    };
    assert_eq!(first.repos.len(), 4, "{:?}", first.repos);
    assert!(!first.reading);
    assert_eq!(numbers(&first), [12]);
    assert!(most > 6 && most <= 8, "gh at once: {most}");

    // Asked again at once: what was read, no gh.
    let runs = standin.log("gh").len();
    let again = c.call::<ReviewBoardGet>(ReviewBoardParams::default()).await.unwrap();
    assert_eq!((again.at, again.reading, standin.log("gh").len()), (first.at, false, runs));

    // A restart: the board comes from the store at once, with when it was read and `reading`; GitHub (slow now, and
    // with a new pull request) is read behind it, and the new board comes as the event.
    drop(c);
    h.shutdown().await;
    gh_script(&standin, 1500, true, |r| if r == "p1" { vec![pr(r, 12), pr(r, 99)] } else { vec![] });
    h.running = Some(lumen_engine::start(config(&h.home(), Some(standin.dir.clone().into_os_string())), Some(0)).await.expect("engine starts"));
    let (c, _snap, mut ev) = h.client().await;
    let t0 = Instant::now();
    let kept = c.call::<ReviewBoardGet>(ReviewBoardParams::default()).await.unwrap();
    assert!(t0.elapsed() < Duration::from_millis(1200), "the kept board took {:?}", t0.elapsed());
    assert_eq!((kept.at, kept.reading, numbers(&kept)), (first.at, true, vec![12]));
    assert_eq!(kept.repos.len(), 4);
    // Asked again while it reads: still the kept board, the one read shared.
    let meanwhile = c.call::<ReviewBoardGet>(ReviewBoardParams { fresh: true, page: None }).await.unwrap();
    assert_eq!((meanwhile.at, meanwhile.reading), (first.at, true));
    let evs = ev.until(|e| matches!(e, Event::ReviewBoard(_))).await;
    let Some(Event::ReviewBoard(e)) = evs.last() else { unreachable!() };
    let new = e.board.clone().expect("the new board");
    assert!(e.error.is_none());
    assert!(new.at > first.at && !new.reading);
    assert_eq!(numbers(&new), [12, 99]);
    // Each repository's PRs and issues now share a single GraphQL request.
    let calls = standin.log("gh");
    let reads: Vec<_> = calls.iter().filter(|e| e["argv"][0] == "api" && e["argv"][1] == "graphql").collect();
    assert_eq!(reads.len(), REPOS.len());
    for repo in REPOS {
        let name = format!("name={repo}");
        assert_eq!(reads.iter().filter(|e| e["argv"].as_array().unwrap().iter().any(|arg| arg == &name)).count(), 1);
    }
    let now = c.call::<ReviewBoardGet>(ReviewBoardParams::default()).await.unwrap();
    assert_eq!((now.at, now.reading, numbers(&now)), (new.at, false, vec![12, 99]));
    drop(c);
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r29_signed_out_behind_the_kept_board_lets_it_go() {
    let tmp = TempDir::new("board29-out");
    let standin = StandIn::new(tmp.path(), &["gh"]);
    gh_script(&standin, 0, true, |r| vec![pr(r, 7)]);
    let mut h = Harness::with_agents(&standin, tmp).await;
    let (c, _snap, _ev) = h.client().await;
    projects(&h, &c).await;
    assert_eq!(c.call::<ReviewBoardGet>(ReviewBoardParams::default()).await.unwrap().repos.len(), 4);
    drop(c);
    h.shutdown().await;

    // Signed out since: the kept board first, then the event says so, and the board is let go (in the store too).
    gh_script(&standin, 0, false, |_| vec![]);
    h.running = Some(lumen_engine::start(config(&h.home(), Some(standin.dir.clone().into_os_string())), Some(0)).await.expect("engine starts"));
    let (c, _snap, mut ev) = h.client().await;
    let kept = c.call::<ReviewBoardGet>(ReviewBoardParams::default()).await.unwrap();
    assert!(kept.reading);
    let evs = ev.until(|e| matches!(e, Event::ReviewBoard(_))).await;
    let Some(Event::ReviewBoard(e)) = evs.last() else { unreachable!() };
    assert_eq!((e.board.is_none(), e.error.as_ref().map(|x| x.code)), (true, Some(ErrorCode::Unavailable)));
    match c.call::<ReviewBoardGet>(ReviewBoardParams::default()).await {
        Err(lumen_client::Error::Api { code, .. }) => assert_eq!(code, ErrorCode::Unavailable),
        other => panic!("not refused: {other:?}"),
    }
    // Let go in the store too: signed in again after a restart, the first ask waits for GitHub (none kept to give).
    drop(c);
    h.shutdown().await;
    gh_script(&standin, 0, true, |r| vec![pr(r, 8)]);
    h.running = Some(lumen_engine::start(config(&h.home(), Some(standin.dir.clone().into_os_string())), Some(0)).await.expect("engine starts"));
    let (c, _snap, _ev) = h.client().await;
    let b = c.call::<ReviewBoardGet>(ReviewBoardParams::default()).await.unwrap();
    assert_eq!((b.reading, numbers(&b)), (false, vec![8]));
    drop(c);
    h.shutdown().await;
}
