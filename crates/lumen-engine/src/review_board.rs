//! Round 28 (lane review, Sam's 111): the Review page's GitHub. `review.board` reads, through `gh` and the sign-in
//! Lumen uses (github.rs), for each repository her projects push to on GitHub: its default branch's checks (one
//! GraphQL call), its open pull requests with their checks and who was asked to review them, the open issues given to
//! her, and its open security alerts (Dependabot, code scanning, secret scanning); and, across GitHub, the open pull
//! requests she made or was asked to review in a repository none of her projects has. Each pull request is tied to
//! the thread of this computer that opened or watches it (the same tie `gh.prs` gives), each issue and alert to the
//! thread started for it from Review (`review.link`, kept in the engine's store).
//!
//! Polling: the app asks when Review opens and every five minutes while it shows. Round 29 (Sam's 133, "they take so
//! long to load"): the last board read is kept in memory and in the engine's store (`reviewBoard` in `meta`, so it
//! survives a restart), and every ask gets it at once, `at` saying when it was read. Where it is older than two
//! minutes, or `fresh` asks (at most once in twenty seconds), GitHub is read again behind it (`reading` on the reply)
//! and the `review.board` event brings the new board, or why it could not be read. Only the first read of all, with
//! nothing kept, is waited for. One read at a time. Every repository and the two searches across GitHub are read side
//! by side, at most eight `gh` processes at once (BOARD_GH), at most twelve repositories.
//!
//! Permissions: pull requests, issues and checks need what the GitHub pages already need. Dependabot and code
//! scanning alerts need the `security_events` scope (`public_repo` alone is enough for a public repository); secret
//! scanning alerts need `repo` or `security_events` and an admin's or a security manager's role on the repository.
//! A list the sign-in may not read is named in `gaps` (`scope`), one that is off for the repository too (`off`); the
//! rest of the board is read as usual.

use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use lumen_proto::*;
use rusqlite::OptionalExtension;
use serde_json::Value;

use crate::{
    engine::{ApiError, ApiResult, Engine},
    github::{check_runs, iso_ms, issue_row, lists, pr_row},
    gitrepo::Here,
    util::now_ms,
};

/// How long a board is kept before it is read again.
const KEEP: Duration = Duration::from_secs(120);
/// The least time between two reads asked for with `fresh`.
const AGAIN: Duration = Duration::from_secs(20);
const REPOS_MOST: usize = 12;
const OVERVIEW: u32 = 8;
const PAGE: u32 = 20;
const SEARCH_MOST: u32 = 30;
const ALERTS_MOST: u32 = 30;
/// The store's key for the threads started from Review.
const LINKS: &str = "reviewLinks";
/// Round 29: the store's key for the last board read (empty: none).
const KEPT: &str = "reviewBoard";
/// Round 29: the most `gh` processes a board read runs at once.
pub(crate) const BOARD_GH: usize = 8;

pub(crate) struct BoardRt {
    /// The last board read, and when (`None`: read before this engine started, from the store).
    kept: Mutex<Option<(Option<Instant>, ReviewBoard)>>,
    /// The store's board looked for, once.
    loaded: tokio::sync::OnceCell<()>,
    /// One read of GitHub at a time.
    one: tokio::sync::Mutex<()>,
    /// A read behind the kept board is under way.
    behind: AtomicBool,
    /// The `gh` processes a read may run at once.
    gh: tokio::sync::Semaphore,
    links: Mutex<Option<HashMap<String, Id>>>,
}

impl Default for BoardRt {
    fn default() -> BoardRt {
        BoardRt {
            kept: Mutex::new(None),
            loaded: tokio::sync::OnceCell::new(),
            one: tokio::sync::Mutex::new(()),
            behind: AtomicBool::new(false),
            gh: tokio::sync::Semaphore::new(BOARD_GH),
            links: Mutex::new(None),
        }
    }
}

/// One repository's lists as gh gave them: its default branch's health, pull requests, issues, and the three alerts'.
struct RepoRead {
    overview: ApiResult<Value>,
    alerts: [(SecurityKind, ApiResult<Value>); 3],
}

fn link_key(repo: &str, kind: &str, n: u64) -> String {
    format!("{}#{kind}#{n}", repo.to_ascii_lowercase())
}

fn alert_word(k: SecurityKind) -> &'static str {
    match k {
        SecurityKind::Dependabot => "dependabot",
        SecurityKind::Code => "code",
        SecurityKind::Secret => "secret",
        _ => "other",
    }
}

/// A default branch's `statusCheckRollup.state`.
pub(crate) fn health_of(v: &Value) -> (BoardHealth, Option<String>) {
    let b = &v["data"]["repository"]["defaultBranchRef"];
    let branch = b["name"].as_str().map(str::to_string);
    let h = match b["target"]["statusCheckRollup"]["state"].as_str().unwrap_or("").to_ascii_uppercase().as_str() {
        "SUCCESS" => BoardHealth::Passing,
        "FAILURE" | "ERROR" => BoardHealth::Failing,
        "PENDING" | "EXPECTED" => BoardHealth::Pending,
        _ => BoardHealth::Unknown,
    };
    (h, branch)
}

fn level_of(s: &str) -> AlertLevel {
    match s.to_ascii_lowercase().as_str() {
        "critical" => AlertLevel::Critical,
        "high" | "error" => AlertLevel::High,
        "medium" | "moderate" | "warning" => AlertLevel::Medium,
        "low" | "note" => AlertLevel::Low,
        _ => AlertLevel::None,
    }
}

fn some_str(v: &Value) -> Option<String> {
    v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn at_of(v: &Value) -> Time {
    iso_ms(v["updated_at"].as_str().or_else(|| v["created_at"].as_str()).unwrap_or(""))
}

/// One alert of GitHub's REST lists, in Lumen's shape.
pub(crate) fn alert_of(kind: SecurityKind, repo: &str, v: &Value) -> Option<BoardAlert> {
    let number = v["number"].as_u64()?;
    let url = some_str(&v["html_url"]).filter(|u| u.starts_with("https://"))?;
    let mut a = BoardAlert {
        repo: repo.to_string(),
        project_id: None,
        kind,
        number,
        title: String::new(),
        level: AlertLevel::None,
        package: None,
        range: None,
        fixed_in: None,
        path: None,
        url,
        at: at_of(v),
        thread_id: None,
    };
    match kind {
        SecurityKind::Dependabot => {
            let adv = &v["security_advisory"];
            let vul = &v["security_vulnerability"];
            a.package = some_str(&vul["package"]["name"]).or_else(|| some_str(&v["dependency"]["package"]["name"]));
            a.title = some_str(&adv["summary"]).unwrap_or_else(|| a.package.clone().unwrap_or_default());
            a.level = level_of(vul["severity"].as_str().or_else(|| adv["severity"].as_str()).unwrap_or(""));
            a.range = some_str(&vul["vulnerable_version_range"]);
            a.fixed_in = some_str(&vul["first_patched_version"]["identifier"]);
            a.path = some_str(&v["dependency"]["manifest_path"]);
        }
        SecurityKind::Code => {
            let rule = &v["rule"];
            a.title = some_str(&rule["description"]).or_else(|| some_str(&rule["name"])).or_else(|| some_str(&rule["id"])).unwrap_or_default();
            a.level = level_of(rule["security_severity_level"].as_str().or_else(|| rule["severity"].as_str()).unwrap_or(""));
            a.path = some_str(&v["most_recent_instance"]["location"]["path"]);
        }
        _ => {
            a.title = some_str(&v["secret_type_display_name"]).or_else(|| some_str(&v["secret_type"])).unwrap_or_default();
            a.level = AlertLevel::None;
        }
    }
    Some(a)
}

/// Why a list could not be read, from what gh said.
pub(crate) fn gap_of(said: &str) -> GapWhy {
    let s = said.to_ascii_lowercase();
    if s.contains("disabled") || s.contains("not enabled") || s.contains("no analysis") || s.contains("http 404") {
        GapWhy::Off
    } else if s.contains("http 403") || s.contains("not accessible") || s.contains("must have admin") || s.contains("scope") {
        GapWhy::Scope
    } else {
        GapWhy::Failed
    }
}

/// Who a pull request's review was asked of, from `reviewRequests`.
fn asked_of(v: &Value, login: &str) -> bool {
    v["reviewRequests"]["nodes"].as_array().is_some_and(|a| {
        a.iter().any(|r| r["requestedReviewer"]["login"].as_str().is_some_and(|l| l.eq_ignore_ascii_case(login)))
    })
}

/// One row of `gh search prs --json`.
fn search_row(v: &Value) -> Option<(String, PrRow)> {
    let repo = v["repository"]["nameWithOwner"].as_str()?.to_string();
    let draft = v["isDraft"].as_bool() == Some(true);
    Some((
        repo,
        PrRow {
            number: v["number"].as_u64()?,
            title: some_str(&v["title"]).unwrap_or_default(),
            state: if draft { PrState::Draft } else { PrState::Open },
            author: v["author"]["login"].as_str().unwrap_or("ghost").to_string(),
            head: String::new(),
            base: String::new(),
            at: iso_ms(v["updatedAt"].as_str().unwrap_or("")),
            url: some_str(&v["url"]).unwrap_or_default(),
            checks: PrChecks::None,
            review: PrReview::None,
            comments: v["commentsCount"].as_u64().unwrap_or(0) as u32,
            add: 0,
            del: 0,
            thread_id: None,
            tags: vec![],
        },
    ))
}

impl Engine {
    /// The method calls of `review.board` and `review.link`; `None` for another method.
    pub(crate) async fn board_call(self: &Arc<Self>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        let to = |v: ApiResult<Value>| v;
        Some(match method {
            ReviewBoardGet::NAME => match serde_json::from_value::<ReviewBoardParams>(p) {
                Ok(p) => to(self.review_board(p).await.map(|r| serde_json::to_value(r).expect("board serializes"))),
                Err(e) => Err(ApiError::bad(e.to_string())),
            },
            ReviewLink::NAME => match serde_json::from_value::<ReviewLinkParams>(p) {
                Ok(p) => to(self.review_link(p).await.map(|_| serde_json::json!({}))),
                Err(e) => Err(ApiError::bad(e.to_string())),
            },
            _ => return None,
        })
    }

    /// `review.board`: the board kept, at once (read again behind it where it is old or `fresh` asks); with none kept,
    /// the first read, waited for.
    pub(crate) async fn review_board(self: &Arc<Self>, p: ReviewBoardParams) -> ApiResult<ReviewBoard> {
        if let Some(page) = p.page {
            return self.board_page(page).await;
        }
        let rt = &self.github.board;
        if let Some((when, mut b)) = self.board_kept().await {
            let age = when.map(|w| w.elapsed());
            if !age.is_some_and(|a| a < AGAIN || (!p.fresh && a < KEEP)) {
                self.board_behind();
            }
            b.reading = rt.behind.load(Ordering::SeqCst);
            self.tie_threads(&mut b).await;
            return Ok(b);
        }
        let one = rt.one.lock().await;
        // A read that ended while this ask waited for it: what it read.
        if let Some((_, mut b)) = self.board_kept().await {
            drop(one);
            b.reading = rt.behind.load(Ordering::SeqCst);
            self.tie_threads(&mut b).await;
            return Ok(b);
        }
        let r = self.read_board().await;
        let mut b = self.board_done(r)?;
        drop(one);
        self.tie_threads(&mut b).await;
        Ok(b)
    }

    /// The board kept: in memory, else (the first ask since the engine started) the store's.
    async fn board_kept(&self) -> Option<(Option<Instant>, ReviewBoard)> {
        let rt = &self.github.board;
        rt.loaded
            .get_or_init(|| async {
                let read = self
                    .store
                    .read(|db| db.query_row("SELECT value FROM meta WHERE key=?1", [KEPT], |r| r.get::<_, String>(0)).optional())
                    .await
                    .ok()
                    .flatten()
                    .filter(|s| !s.is_empty())
                    .and_then(|s| serde_json::from_str::<ReviewBoard>(&s).ok());
                let mut k = rt.kept.lock().unwrap();
                if k.is_none() {
                    *k = read.map(|b| (None, b));
                }
            })
            .await;
        rt.kept.lock().unwrap().clone()
    }

    /// GitHub read again behind the kept board (once: an ask while it reads shares it); its end goes to every device
    /// as the `review.board` event.
    fn board_behind(self: &Arc<Self>) {
        if self.github.board.behind.swap(true, Ordering::SeqCst) {
            return;
        }
        let e = self.clone();
        tokio::spawn(async move {
            let r = {
                let _one = e.github.board.one.lock().await;
                let r = e.read_board().await;
                e.board_done(r)
            };
            e.github.board.behind.store(false, Ordering::SeqCst);
            let ev = match r {
                Ok(mut b) => {
                    e.tie_threads(&mut b).await;
                    ReviewBoardEvent { board: Some(b), error: None }
                }
                Err(err) => ReviewBoardEvent { board: None, error: Some(ErrorBody { code: err.code, message: err.message }) },
            };
            e.lock().emit(Event::ReviewBoard(ev));
        });
    }

    /// What a read leaves: its board kept, in memory and in the store; signed out or gh missing, the kept board let go
    /// (it belongs to a sign-in that is gone); another failure keeps it, its age saying how old it is.
    fn board_done(&self, r: ApiResult<ReviewBoard>) -> ApiResult<ReviewBoard> {
        let rt = &self.github.board;
        match &r {
            Ok(b) => {
                *rt.kept.lock().unwrap() = Some((Some(Instant::now()), b.clone()));
                self.store.put_meta(KEPT, serde_json::to_string(b).expect("board serializes"));
            }
            Err(e) if e.code == ErrorCode::Unavailable => {
                *rt.kept.lock().unwrap() = None;
                self.store.put_meta(KEPT, String::new());
            }
            Err(_) => {}
        }
        r
    }

    /// One gh command of a board read, waiting its turn among BOARD_GH.
    async fn board_gh(&self, folder: &Path, args: Vec<String>) -> ApiResult<Value> {
        let _turn = self.github.board.gh.acquire().await.expect("the board's gate is never closed");
        self.gh_json(folder, args).await
    }

    /// One click reads one connection. Never publish or persist this as the shared board.
    async fn board_page(&self, page: BoardPage) -> ApiResult<ReviewBoard> {
        let pid = self.github.board.kept.lock().unwrap().as_ref()
            .and_then(|(_, b)| b.repos.iter().find(|r| r.repo.eq_ignore_ascii_case(&page.repo)))
            .and_then(|r| r.project_id.clone()).ok_or_else(|| ApiError::bad("repository no longer on the board"))?;
        let h = self.here(&GitPlace { thread_id: None, project_id: Some(pid), repo: None })?;
        let repo = self.repo_here(&h).await?;
        if !repo.eq_ignore_ascii_case(&page.repo) {
            return Err(ApiError::bad("repository changed"));
        }
        let login = self.board_login().await?;
        let args = lists::query(&repo, lists::List::Board(page.prs), PAGE, Some(&page.after), Some(&login))?;
        let v = self.board_gh(&h.folder, args).await?;
        let mut b = ReviewBoard { at: now_ms(), login: Some(login), ..Default::default() };
        self.board_rows(&mut b, &repo, &h, &v, page.prs, PAGE)?;
        self.tie_threads(&mut b).await;
        Ok(b)
    }

    async fn board_login(&self) -> ApiResult<String> {
        if let Some(login) = self.gh_login().await.filter(|l| !l.is_empty()) {
            return Ok(login);
        }
        // Never silently broaden the assignee filter when gh's status omitted the login.
        let user = self.board_gh(&self.home, vec!["api".into(), "user".into()]).await?;
        some_str(&user["login"]).ok_or_else(|| ApiError::new(ErrorCode::Conflict, "GitHub login missing"))
    }

    fn board_rows(&self, b: &mut ReviewBoard, repo: &str, h: &Here, v: &Value, prs: bool, limit: u32) -> ApiResult<()> {
        let (nodes, next) = lists::page(v, prs, limit)?;
        if let Some(after) = next {
            b.next.push(BoardPage { repo: repo.into(), prs, after });
        }
        let me = b.login.as_deref().unwrap_or_default();
        for v in nodes {
            let project_id = h.project_id.clone();
            if prs {
                let Some(mut row) = pr_row(v) else { continue };
                row.thread_id = self.pr_thread(h, row.number);
                let why = if row.thread_id.is_some() {
                    BoardWhy::Agent
                } else if asked_of(v, me) {
                    BoardWhy::Asked
                } else if row.author.eq_ignore_ascii_case(me) {
                    BoardWhy::Mine
                } else {
                    BoardWhy::Other
                };
                let failing = check_runs(&lists::rollup(v)["contexts"]["nodes"]).into_iter().filter(|c| c.state == CheckState::Failing).collect();
                b.prs.push(BoardPr { repo: repo.into(), project_id, why, row, failing });
            } else if let Some(row) = issue_row(v) {
                b.issues.push(BoardIssue { repo: repo.into(), project_id, row, thread_id: None });
            }
        }
        Ok(())
    }

    async fn read_repo(&self, repo: &str, h: &Here, login: &str) -> RepoRead {
        let overview = async {
            let args = lists::query(repo, lists::List::Overview, OVERVIEW, None, Some(login))?;
            self.board_gh(&h.folder, args).await
        };
        let api = |path: &str| vec!["api".to_string(), format!("repos/{repo}/{path}/alerts?state=open&per_page={ALERTS_MOST}")];
        let (overview, dv, cv, sv) = tokio::join!(
            overview,
            self.board_gh(&h.folder, api("dependabot")),
            self.board_gh(&h.folder, api("code-scanning")),
            self.board_gh(&h.folder, api("secret-scanning")),
        );
        RepoRead { overview, alerts: [(SecurityKind::Dependabot, dv), (SecurityKind::Code, cv), (SecurityKind::Secret, sv)] }
    }

    /// `review.link`.
    pub(crate) async fn review_link(&self, p: ReviewLinkParams) -> ApiResult<()> {
        crate::github::link_repo(&p.repo)?;
        if let Some(t) = &p.thread_id
            && !self.lock().threads.contains_key(t)
        {
            return Err(ApiError::not_found("no such thread"));
        }
        let kind = match p.kind {
            BoardLinkKind::Issue => "issue",
            BoardLinkKind::Alert => alert_word(p.alert.unwrap_or(SecurityKind::Dependabot)),
            _ => return Err(ApiError::bad("kind is issue or alert")),
        };
        let key = link_key(&p.repo, kind, p.number);
        let mut links = self.board_links().await;
        match p.thread_id {
            Some(t) => links.insert(key, t),
            None => links.remove(&key),
        };
        self.store.put_meta(LINKS, serde_json::to_string(&links).expect("links serialize"));
        *self.github.board.links.lock().unwrap() = Some(links);
        Ok(())
    }

    async fn board_links(&self) -> HashMap<String, Id> {
        if let Some(l) = self.github.board.links.lock().unwrap().clone() {
            return l;
        }
        let read = self
            .store
            .read(|db| db.query_row("SELECT value FROM meta WHERE key=?1", [LINKS], |r| r.get::<_, String>(0)).optional())
            .await
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str::<HashMap<String, Id>>(&s).ok())
            .unwrap_or_default();
        *self.github.board.links.lock().unwrap() = Some(read.clone());
        read
    }

    /// The threads tied to a board's rows as they are now (a thread removed since lets go of its row).
    async fn tie_threads(&self, b: &mut ReviewBoard) {
        let links = self.board_links().await;
        let st = self.lock();
        let live = |t: &Option<Id>| t.clone().filter(|t| st.threads.contains_key(t));
        for i in &mut b.issues {
            i.thread_id = live(&links.get(&link_key(&i.repo, "issue", i.row.number)).cloned());
        }
        for a in &mut b.alerts {
            a.thread_id = live(&links.get(&link_key(&a.repo, alert_word(a.kind), a.number)).cloned());
        }
        for x in &mut b.prs {
            x.row.thread_id = live(&x.row.thread_id);
        }
    }

    /// The repositories her projects push to on GitHub, each once, with a place to run gh in.
    async fn followed(&self) -> Vec<(String, Here)> {
        let mut pids: Vec<(i64, String, Id)> =
            self.lock().projects.values().map(|p| (p.order, p.name.to_lowercase(), p.id.clone())).collect();
        pids.sort();
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for (_, _, pid) in pids {
            let Ok(h) = self.here(&GitPlace { thread_id: None, project_id: Some(pid), repo: None }) else { continue };
            let Ok(repo) = self.repo_here(&h).await else { continue };
            if seen.insert(repo.to_ascii_lowercase()) {
                out.push((repo, h));
            }
            if out.len() >= REPOS_MOST {
                break;
            }
        }
        out
    }

    async fn read_board(&self) -> ApiResult<ReviewBoard> {
        // Signed out or gh missing: said as a whole, before any list is asked for.
        self.gh_ready().await?;
        let me = self.board_login().await?;
        let repos = self.followed().await;
        let mut b = ReviewBoard { at: now_ms(), login: Some(me.clone()), ..Default::default() };
        // Every repository and, across GitHub, hers and those she was asked to review, all at once (BOARD_GH gh at most).
        let search = |who: &str| -> Vec<String> {
            ["search", "prs", who, "--state", "open", "--limit", &SEARCH_MOST.to_string(), "--json", "number,title,repository,author,updatedAt,url,isDraft,commentsCount"]
                .map(String::from)
                .to_vec()
        };
        let home = self.home.clone();
        let across = async {
            if me.is_empty() {
                return None;
            }
            Some(tokio::join!(self.board_gh(&home, search("--review-requested=@me")), self.board_gh(&home, search("--author=@me"))))
        };
        let (reads, across) = tokio::join!(futures_util::future::join_all(repos.iter().map(|(repo, h)| self.read_repo(repo, h, &me))), across);
        // Signed out (or the sign-in taken back on GitHub) on a repository's first lists: the board says so as a whole.
        let signed_out = reads
            .iter()
            .map(|r| &r.overview)
            .find_map(|r| r.as_ref().err().filter(|e| e.code == ErrorCode::Unavailable).map(|e| e.message.clone()));
        if let Some(e) = signed_out {
            return Err(ApiError::new(ErrorCode::Unavailable, e));
        }
        for ((repo, h), read) in repos.iter().zip(reads) {
            let pid = h.project_id.clone();
            let (health, branch) = read.overview.as_ref().map(health_of).unwrap_or((BoardHealth::Unknown, None));
            let result = read.overview.and_then(|v| {
                self.board_rows(&mut b, repo, h, &v, true, OVERVIEW)?;
                self.board_rows(&mut b, repo, h, &v, false, OVERVIEW)
            });
            let error = result.err().map(|e| crate::util::cap_chars(&e.message, 300));
            b.repos.push(BoardRepo { repo: repo.clone(), project_id: pid.clone(), health, branch, error });
            for (kind, r) in read.alerts {
                match r {
                    Ok(v) => {
                        for a in v.as_array().into_iter().flatten().filter_map(|x| alert_of(kind, repo, x)) {
                            b.alerts.push(BoardAlert { project_id: pid.clone(), ..a });
                        }
                    }
                    Err(e) => b.gaps.push(BoardGap { repo: repo.clone(), kind, why: gap_of(&e.message) }),
                }
            }
        }
        // Across GitHub: in a repository none of her projects has, each once.
        if let Some((asked, mine)) = across {
            let followed: HashSet<String> = repos.iter().map(|(r, _)| r.to_ascii_lowercase()).collect();
            let mut had: HashSet<(String, u64)> = HashSet::new();
            for (why, r) in [(BoardWhy::Asked, asked), (BoardWhy::Mine, mine)] {
                for v in r.ok().as_ref().and_then(Value::as_array).into_iter().flatten() {
                    let Some((repo, row)) = search_row(v) else { continue };
                    if followed.contains(&repo.to_ascii_lowercase()) || !had.insert((repo.to_ascii_lowercase(), row.number)) {
                        continue;
                    }
                    b.prs.push(BoardPr { repo, project_id: None, why, row, failing: vec![] });
                }
            }
        }
        b.prs.sort_by(|a, c| c.row.at.cmp(&a.row.at));
        b.issues.sort_by(|a, c| c.row.at.cmp(&a.row.at));
        b.alerts.sort_by(|a, c| c.at.cmp(&a.at));
        Ok(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn health_alerts_and_gaps_read() {
        let v = json!({"data": {"repository": {"defaultBranchRef": {"name": "main", "target": {"statusCheckRollup": {"state": "FAILURE"}}}}}});
        assert_eq!(health_of(&v), (BoardHealth::Failing, Some("main".into())));
        assert_eq!(health_of(&json!({"data": {"repository": {"defaultBranchRef": null}}})).0, BoardHealth::Unknown);

        let d = json!({"number": 7, "html_url": "https://github.com/acme/site/security/dependabot/7", "created_at": "2026-12-01T00:00:00Z",
            "security_advisory": {"summary": "vite: path traversal in the dev server", "severity": "high"},
            "security_vulnerability": {"package": {"name": "vite", "ecosystem": "npm"}, "severity": "high", "vulnerable_version_range": "< 7.0.6", "first_patched_version": {"identifier": "7.0.6"}},
            "dependency": {"manifest_path": "package.json"}});
        let a = alert_of(SecurityKind::Dependabot, "acme/site", &d).unwrap();
        assert_eq!((a.number, a.level, a.package.as_deref(), a.fixed_in.as_deref(), a.path.as_deref()), (7, AlertLevel::High, Some("vite"), Some("7.0.6"), Some("package.json")));
        let c = json!({"number": 2, "html_url": "https://github.com/acme/site/security/code-scanning/2", "rule": {"id": "js/xss", "severity": "warning", "description": "Cross-site scripting"},
            "most_recent_instance": {"location": {"path": "src/a.ts"}}});
        let a = alert_of(SecurityKind::Code, "acme/site", &c).unwrap();
        assert_eq!((a.title.as_str(), a.level, a.path.as_deref()), ("Cross-site scripting", AlertLevel::Medium, Some("src/a.ts")));
        let s = json!({"number": 1, "html_url": "https://github.com/acme/site/security/secret-scanning/1", "secret_type_display_name": "Last.fm API Key"});
        assert_eq!(alert_of(SecurityKind::Secret, "acme/site", &s).unwrap().title, "Last.fm API Key");
        // Not GitHub's page: not shown.
        assert!(alert_of(SecurityKind::Secret, "acme/site", &json!({"number": 1, "html_url": "javascript:x"})).is_none());

        assert_eq!(gap_of("gh: Resource not accessible by integration (HTTP 403)"), GapWhy::Scope);
        assert_eq!(gap_of("gh: Dependabot alerts are disabled for this repository. (HTTP 403)"), GapWhy::Off);
        assert_eq!(gap_of("gh: no analysis found (HTTP 404)"), GapWhy::Off);
        assert_eq!(gap_of("connection reset"), GapWhy::Failed);
    }
}
