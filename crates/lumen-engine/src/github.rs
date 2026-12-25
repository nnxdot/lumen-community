//! GitHub through the `gh` program on this computer (docs/GITHUB.md; the existing Lumen's Pull Requests, Issues,
//! GitHub and its pull request watcher): a repository's pull requests and issues, a pull request's page, commenting,
//! reviewing and merging one, the repository's own page, watching a thread's pull request, and signing in to GitHub
//! from a device.
//!
//! Every gh command runs in the place's folder and names the repository (`-R owner/name`) the project set or its
//! remote has, so gh never guesses. Round 15: Lumen signs in to GitHub itself, with its own registered app and GitHub's
//! device flow (`github_auth.rs`); a device sees only GitHub's one-time code, its device page and the login. Each gh
//! command gets Lumen's token in its own environment (`GH_TOKEN`); where Lumen holds none, gh's own sign-in on the
//! computer is used as before. Nothing here merges, approves or comments unless its method is called, or, for a
//! watched pull request, unless the person asked for it to be merged when green.

pub(crate) mod lists;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use lumen_proto::*;
use serde_json::Value;

use crate::{
    engine::{ApiError, ApiResult, Engine},
    gitops::{checks_of, current_push_remote, program, program_with},
    gitrepo::Here,
    util::{cap_chars, new_id, now_ms},
};

/// How often a watched pull request is looked at.
const WATCH_EVERY: Duration = Duration::from_secs(90);
/// How long a sign-in may wait for the person.
const SIGN_IN_LIMIT: Duration = Duration::from_secs(15 * 60);
const KEEP: Duration = Duration::from_secs(600);
const DIFF_KEEP: Duration = Duration::from_secs(120);
const README_MOST: usize = 64 * 1024;
const EVENTS_MOST: usize = 300;
use crate::github_auth::DEVICE_PAGE;

/// What a watched pull request was at the last look (kept while the engine runs).
#[derive(Debug, Clone, Default)]
struct Seen {
    checks: Option<PrChecks>,
    reviews: usize,
    comments: usize,
    conflicts: bool,
}

#[derive(Default)]
pub(crate) struct GithubRt {
    watching: AtomicBool,
    seen: Mutex<HashMap<Id, Seen>>,
    login: Mutex<Option<(Instant, Option<String>)>>,
    sign_in: Mutex<Option<(GhSignIn, Option<tokio::sync::oneshot::Sender<()>>)>>,
    diffs: Mutex<HashMap<(String, u64), (Instant, Arc<String>)>>,
    /// Round 15: Lumen's own sign-in (`github_auth.rs`).
    pub(crate) own: crate::github_auth::OwnRt,
    /// Round 15: one look at gh's state at a time, so callers at the same moment share it (one gh process).
    pub(crate) looking: tokio::sync::Mutex<()>,
    /// Round 28 (lane review): the Review page's board and the threads started from it (review_board.rs).
    pub(crate) board: crate::review_board::BoardRt,
}

impl GithubRt {
    pub(crate) fn new(standin: Option<String>) -> GithubRt {
        GithubRt { own: crate::github_auth::OwnRt::new(standin), ..Default::default() }
    }
}

fn conflict(e: impl Into<String>) -> ApiError {
    ApiError::conflict(e)
}

fn unavailable(e: impl Into<String>) -> ApiError {
    ApiError::new(ErrorCode::Unavailable, e)
}

/// A project's repository as set: `owner/name` (a GitHub address is read as one); `""` clears it.
pub(crate) fn repo_setting(r: &str) -> ApiResult<Option<String>> {
    let r = r.trim();
    if r.is_empty() {
        return Ok(None);
    }
    repo_of(r).map(Some).ok_or_else(|| ApiError::bad(format!("not a GitHub repository: {r}")))
}

/// `owner/name` from `owner/name` or any GitHub address of it (https, ssh, `git@github.com:`).
pub(crate) fn repo_of(s: &str) -> Option<String> {
    let s = s.trim();
    const HOSTS: [&str; 6] = [
        "git@github.com:",
        "https://github.com/",
        "http://github.com/",
        "https://www.github.com/",
        "ssh://git@github.com/",
        "git://github.com/",
    ];
    let rest = if let Some(r) = HOSTS.iter().find_map(|p| s.strip_prefix(p)) {
        r
    } else if !s.contains(':') && !s.contains("//") {
        s
    } else {
        return None;
    };
    let rest = rest.trim_end_matches('/');
    let mut it = rest.split('/');
    let owner = it.next()?;
    let name = it.next()?.trim_end_matches(".git");
    let ok_owner = !owner.is_empty() && owner.len() <= 39 && owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let ok_name = !name.is_empty()
        && name.len() <= 100
        && name != "."
        && name != ".."
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    (ok_owner && ok_name).then(|| format!("{owner}/{name}"))
}

/// Round 16 (ghlinks): where a `gh.*` method runs (`Engine::gh_at`): the folder, the repository it names, and the
/// place itself where it is a thread's or a project's own repository.
pub(crate) struct GhAt {
    pub folder: PathBuf,
    pub repo: String,
    pub here: Option<Here>,
}

/// Round 16 (ghlinks): a place's `repo`: `owner/name` exactly (no address, no `.git`, nothing after the name), and
/// never a name gh could read as one of its options.
pub(crate) fn link_repo(r: &str) -> ApiResult<String> {
    let r = r.trim();
    let dash = r.starts_with('-') || r.split('/').nth(1).is_some_and(|n| n.starts_with('-'));
    repo_of(r).filter(|x| x == r && !dash).ok_or_else(|| ApiError::bad(format!("not a GitHub repository: {r}")))
}

/// An ISO 8601 time as GitHub writes it (`2026-11-25T10:20:30Z`) in unix milliseconds; 0 when it is not one.
pub(crate) fn iso_ms(s: &str) -> i64 {
    let b = s.as_bytes();
    if b.len() < 19 {
        return 0;
    }
    let n = |a: usize, z: usize| s.get(a..z).and_then(|x| x.parse::<i64>().ok());
    let (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(se)) =
        (n(0, 4), n(5, 7), n(8, 10), n(11, 13), n(14, 16), n(17, 19))
    else {
        return 0;
    };
    // Days from the civil date (Howard Hinnant's algorithm).
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = if y2 >= 0 { y2 } else { y2 - 399 } / 400;
    let yoe = y2 - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let mut secs = days * 86_400 + h * 3600 + mi * 60 + se;
    // An offset other than Z: "+02:00".
    if let Some(tz) = s.get(19..) {
        let tz = tz.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
        if let (Some(sign), Some(hh), Some(mm)) = (tz.chars().next(), tz.get(1..3), tz.get(4..6))
            && (sign == '+' || sign == '-')
            && let (Ok(hh), Ok(mm)) = (hh.parse::<i64>(), mm.parse::<i64>())
        {
            let off = hh * 3600 + mm * 60;
            secs -= if sign == '+' { off } else { -off };
        }
    }
    secs * 1000
}

fn login_of(v: &Value) -> String {
    v["login"].as_str().or_else(|| v["name"].as_str()).unwrap_or("ghost").to_string()
}

fn str_of(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn pr_state_of(v: &Value) -> PrState {
    match v["state"].as_str().unwrap_or("").to_ascii_uppercase().as_str() {
        "MERGED" => PrState::Merged,
        "CLOSED" => PrState::Closed,
        _ if v["isDraft"].as_bool() == Some(true) => PrState::Draft,
        _ => PrState::Open,
    }
}

fn review_of(s: &str) -> PrReview {
    match s.to_ascii_uppercase().as_str() {
        "APPROVED" => PrReview::Approved,
        "CHANGES_REQUESTED" => PrReview::Changes,
        "REVIEW_REQUIRED" => PrReview::Required,
        _ => PrReview::None,
    }
}

fn count(v: &Value) -> u32 {
    v.as_array().map(|a| a.len() as u32).or_else(|| v["totalCount"].as_u64().map(|n| n as u32)).unwrap_or(0)
}

/// One pull request of `gh pr list --json` or `gh pr view --json`.
pub(crate) fn pr_row(v: &Value) -> Option<PrRow> {
    Some(PrRow {
        number: v["number"].as_u64()?,
        title: str_of(&v["title"]),
        state: pr_state_of(v),
        author: login_of(&v["author"]),
        head: str_of(&v["headRefName"]),
        base: str_of(&v["baseRefName"]),
        at: iso_ms(v["updatedAt"].as_str().unwrap_or("")),
        url: str_of(&v["url"]),
        checks: match lists::rollup(v)["state"].as_str() {
            Some("SUCCESS") => PrChecks::Passing,
            Some("ERROR" | "FAILURE") => PrChecks::Failing,
            Some(_) => PrChecks::Pending,
            None => checks_of(&v["statusCheckRollup"]),
        },
        review: review_of(v["reviewDecision"].as_str().unwrap_or("")),
        comments: count(&v["comments"]),
        add: v["additions"].as_u64().unwrap_or(0) as u32,
        del: v["deletions"].as_u64().unwrap_or(0) as u32,
        thread_id: None,
        tags: tags_of(&v["labels"]),
    })
}

/// Round 17: labels with their colours.
fn tags_of(v: &Value) -> Vec<GhLabel> {
    v.as_array().or_else(|| v["nodes"].as_array())
        .map(|a| {
            a.iter()
                .filter_map(|l| {
                    let name = l["name"].as_str()?.to_string();
                    let c = l["color"].as_str().unwrap_or("");
                    let color = if c.len() == 6 && c.chars().all(|x| x.is_ascii_hexdigit()) { c.to_ascii_lowercase() } else { String::new() };
                    Some(GhLabel { name, color })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Each check of `statusCheckRollup`.
pub(crate) fn check_runs(rollup: &Value) -> Vec<PrCheck> {
    rollup
        .as_array()
        .map(|a| {
            a.iter()
                .map(|c| {
                    let up = |k: &str| c[k].as_str().unwrap_or("").to_ascii_uppercase();
                    let (status, conclusion, state) = (up("status"), up("conclusion"), up("state"));
                    let st = if matches!(
                        conclusion.as_str(),
                        "FAILURE" | "CANCELLED" | "TIMED_OUT" | "ACTION_REQUIRED" | "STARTUP_FAILURE"
                    ) || matches!(state.as_str(), "FAILURE" | "ERROR")
                    {
                        CheckState::Failing
                    } else if matches!(conclusion.as_str(), "SKIPPED" | "NEUTRAL") {
                        CheckState::Skipped
                    } else if (!status.is_empty() && status != "COMPLETED")
                        || matches!(state.as_str(), "PENDING" | "EXPECTED")
                    {
                        CheckState::Pending
                    } else {
                        CheckState::Passing
                    };
                    let name = c["name"].as_str().or_else(|| c["context"].as_str()).unwrap_or("check").to_string();
                    let url = c["detailsUrl"].as_str().or_else(|| c["targetUrl"].as_str()).filter(|u| u.starts_with("https://"));
                    PrCheck {
                        name,
                        state: st,
                        workflow: c["workflowName"].as_str().filter(|w| !w.is_empty()).map(str::to_string),
                        url: url.map(str::to_string),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A pull request's conversation in time order: comments, reviews and commits.
pub(crate) fn pr_events(v: &Value) -> Vec<PrEvent> {
    let mut ev = Vec::new();
    for c in v["comments"].as_array().into_iter().flatten() {
        ev.push(PrEvent {
            kind: PrEventKind::Comment,
            at: iso_ms(c["createdAt"].as_str().unwrap_or("")),
            author: login_of(&c["author"]),
            body: str_of(&c["body"]),
            review: None,
            short: None,
        });
    }
    for r in v["reviews"].as_array().into_iter().flatten() {
        let state = r["state"].as_str().unwrap_or("");
        if state.eq_ignore_ascii_case("PENDING") {
            continue;
        }
        ev.push(PrEvent {
            kind: PrEventKind::Review,
            at: iso_ms(r["submittedAt"].as_str().unwrap_or("")),
            author: login_of(&r["author"]),
            body: str_of(&r["body"]),
            review: Some(review_of(state)),
            short: None,
        });
    }
    for c in v["commits"].as_array().into_iter().flatten() {
        let oid = c["oid"].as_str().unwrap_or("");
        let author = c["authors"].as_array().and_then(|a| a.first()).map(login_of).unwrap_or_else(|| "ghost".into());
        ev.push(PrEvent {
            kind: PrEventKind::Commit,
            at: iso_ms(c["authoredDate"].as_str().or_else(|| c["committedDate"].as_str()).unwrap_or("")),
            author,
            body: str_of(&c["messageHeadline"]),
            review: None,
            short: Some(oid.chars().take(7).collect()),
        });
    }
    ev.sort_by_key(|e| e.at);
    if ev.len() > EVENTS_MOST {
        ev.drain(..ev.len() - EVENTS_MOST);
    }
    ev
}

/// The account in `gh auth status`'s words.
fn login_in(text: &str) -> Option<String> {
    for key in ["account ", " as "] {
        if let Some(i) = text.find(key) {
            let w: String = text[i + key.len()..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect();
            if !w.is_empty() {
                return Some(w);
            }
        }
    }
    None
}

impl Engine {
    /// gh, when it is here and signed in.
    pub(crate) async fn gh_ready(&self) -> ApiResult<PathBuf> {
        match self.gh_state().await {
            GhState::Ready => self.search.find("gh").ok_or_else(|| unavailable("gh is not installed")),
            GhState::SignedOut => Err(unavailable("gh is not signed in")),
            _ => Err(unavailable("gh is not installed")),
        }
    }

    fn forget_gh(&self) {
        *self.gh.lock().unwrap() = None;
        *self.github.login.lock().unwrap() = None;
    }

    /// Round 15: the environment each gh process of Lumen's own gets (Lumen's token, where it holds one).
    pub(crate) async fn gh_env(&self) -> Vec<(&'static str, String)> {
        crate::github_auth::gh_env(self.github.own.get(&self.home).await.as_ref())
    }

    /// Round 15: the environment a `git push` of Lumen's own gets (Lumen's token as one header for GitHub).
    pub(crate) async fn git_push_env(&self) -> Vec<(String, std::ffi::OsString)> {
        crate::github_auth::git_env(&self.github.own.at(), self.github.own.get(&self.home).await.as_ref())
    }

    /// gh's words after a command of Lumen's own failed: where they say GitHub no longer takes Lumen's token (taken
    /// back on GitHub's page), the token is deleted here and every device hears that it is signed out.
    pub(crate) async fn gh_refused(&self, said: &str) -> bool {
        if !crate::github_auth::token_refused(said) || self.github.own.get(&self.home).await.is_none() {
            return false;
        }
        self.github.own.forget(&self.home).await;
        self.forget_gh();
        self.tell_github().await;
        true
    }

    /// Runs gh in a folder: its output, or what it said.
    async fn gh_run(&self, folder: &Path, args: Vec<String>, input: Option<String>, secs: u64) -> ApiResult<String> {
        let gh = self.gh_ready().await?;
        let env = self.gh_env().await;
        let (code, out, err) =
            program_with(&gh, &args, folder, input, Duration::from_secs(secs), &env).await.map_err(conflict)?;
        if code == 0 {
            return Ok(out);
        }
        let said = if err.trim().is_empty() { out.trim().to_string() } else { err.trim().to_string() };
        if said.contains("gh auth login") || said.to_ascii_lowercase().contains("not logged in") || self.gh_refused(&said).await {
            self.forget_gh();
            return Err(unavailable("gh is not signed in"));
        }
        Err(conflict(cap_chars(&said, 4000)))
    }

    /// Round 17: a `gh api` call in the engine's own folder (a link's chip names any repository).
    pub(crate) async fn gh_api(&self, args: Vec<String>) -> ApiResult<Value> {
        let home = self.home.clone();
        let out = self.gh_run(&home, args, None, 30).await?;
        serde_json::from_str(out.trim()).map_err(|e| conflict(format!("gh said something else: {e}")))
    }

    pub(crate) async fn gh_json(&self, folder: &Path, args: Vec<String>) -> ApiResult<Value> {
        let out = self.gh_run(folder, args, None, 60).await?;
        serde_json::from_str(out.trim()).map_err(|e| conflict(format!("gh said something else: {e}")))
    }

    /// The repository a place's gh commands name: the project's setting, else its push remote's on GitHub.
    pub(crate) async fn repo_here(&self, h: &Here) -> ApiResult<String> {
        let set = h.project_id.as_ref().and_then(|p| self.lock().projects.get(p).and_then(|p| p.repo.clone()));
        if let Some(r) = set {
            return Ok(r);
        }
        current_push_remote(&h.folder)
            .await
            .as_deref()
            .filter(|url| url.contains("github.com"))
            .and_then(repo_of)
            .ok_or_else(|| unavailable("this project's remote is not on GitHub; set its repository in Project Settings"))
    }

    /// Round 16 (ghlinks): where a `gh.*` method runs and the repository it names. A place's `repo` is any
    /// repository on GitHub by name (a link's page): gh runs in that thread's or project's folder, else the engine's
    /// own, and no thread of this computer is looked for. Otherwise the place's own repository, as before.
    pub(crate) async fn gh_at(&self, p: &GitPlace) -> ApiResult<GhAt> {
        if let Some(r) = &p.repo {
            let repo = link_repo(r)?;
            let folder = if p.thread_id.is_some() || p.project_id.is_some() { self.here(p)?.folder } else { self.home.clone() };
            return Ok(GhAt { folder, repo, here: None });
        }
        let h = self.here(p)?;
        let repo = self.repo_here(&h).await?;
        Ok(GhAt { folder: h.folder.clone(), repo, here: Some(h) })
    }

    /// The thread of this computer that opened or watches pull request `n` of the place's own repository.
    fn link_thread(&self, at: &GhAt, n: u64) -> Option<Id> {
        at.here.as_ref().and_then(|h| self.pr_thread(h, n))
    }

    /// The threads of this computer in the place's project that opened or watch pull request `n`.
    pub(crate) fn pr_thread(&self, h: &Here, n: u64) -> Option<Id> {
        let st = self.lock();
        st.threads
            .values()
            .find(|t| {
                let s = &t.rec.shell;
                s.project_id == h.project_id
                    && (s.pr.as_ref().is_some_and(|p| p.number == n) || s.pr_watch.as_ref().is_some_and(|w| w.number == n))
            })
            .map(|t| t.rec.shell.id.clone())
    }

    // -----------------------------------------------------------------------------------------
    // Pull requests

    pub(crate) async fn gh_prs(&self, p: GhListParams) -> ApiResult<GhPrsReply> {
        let h = self.gh_at(&p.place).await?;
        let args = lists::query(&h.repo, lists::List::Pr(p.state), p.limit, p.after.as_deref(), None)?;
        let v = self.gh_json(&h.folder, args).await?;
        let (nodes, next) = lists::page(&v, true, p.limit)?;
        let mut prs: Vec<_> = nodes.iter().filter_map(pr_row).collect();
        for r in &mut prs {
            r.thread_id = self.link_thread(&h, r.number);
        }
        Ok(GhPrsReply { repo: h.repo, prs, next })
    }

    pub(crate) async fn gh_pr(&self, p: GhNumberParams) -> ApiResult<GhPrReply> {
        let h = self.gh_at(&p.place).await?;
        let repo = h.repo.clone();
        let n = p.number.to_string();
        let args = [
            "pr", "view", &n, "-R", &repo, "--json",
            "number,title,body,state,isDraft,author,headRefName,baseRefName,createdAt,updatedAt,url,mergeable,reviewDecision,statusCheckRollup,additions,deletions,files,comments,reviews,commits,labels",
        ]
        .map(String::from)
        .to_vec();
        let api = ["api", &format!("repos/{repo}/pulls/{n}/comments?per_page=100")].map(String::from).to_vec();
        // Round 17: the page, its line comments and who is signed in, side by side (they were one after another).
        let (v, lc, me) = tokio::join!(self.gh_json(&h.folder, args), self.gh_json(&h.folder, api), self.gh_login());
        let v = v?;
        let mut row = pr_row(&v).ok_or_else(|| conflict("gh said something else"))?;
        row.thread_id = self.link_thread(&h, row.number);
        let line_comments = match lc {
            Ok(Value::Array(a)) => a
                .iter()
                .map(|c| PrLineComment {
                    path: str_of(&c["path"]),
                    line: c["line"].as_u64().or_else(|| c["original_line"].as_u64()).map(|l| l as u32),
                    author: login_of(&c["user"]),
                    at: iso_ms(c["created_at"].as_str().unwrap_or("")),
                    body: str_of(&c["body"]),
                })
                .collect(),
            _ => vec![],
        };
        let mine = me.is_some_and(|m| m.eq_ignore_ascii_case(&row.author));
        let pr = PrPage {
            repo,
            body: str_of(&v["body"]),
            created_at: iso_ms(v["createdAt"].as_str().unwrap_or("")),
            mergeable: match v["mergeable"].as_str().unwrap_or("") {
                "MERGEABLE" => Mergeable::Yes,
                "CONFLICTING" => Mergeable::Conflicts,
                _ => Mergeable::Checking,
            },
            check_runs: check_runs(&v["statusCheckRollup"]),
            files: v["files"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|f| PrFile {
                            path: str_of(&f["path"]),
                            add: f["additions"].as_u64().unwrap_or(0) as u32,
                            del: f["deletions"].as_u64().unwrap_or(0) as u32,
                        })
                        .collect()
                })
                .unwrap_or_default(),
            events: pr_events(&v),
            line_comments,
            mine,
            row,
        };
        Ok(GhPrReply { pr })
    }

    pub(crate) async fn gh_pr_file(&self, p: GhPrFileParams) -> ApiResult<FileDiffReply> {
        crate::review_git::plain_path(&p.path)?;
        let h = self.gh_at(&p.place).await?;
        let repo = h.repo.clone();
        let key = (repo.clone(), p.number);
        let kept = self.github.diffs.lock().unwrap().get(&key).filter(|(at, _)| at.elapsed() < DIFF_KEEP).map(|x| x.1.clone());
        let text = match kept {
            Some(t) => t,
            None => {
                let args = ["pr", "diff", &p.number.to_string(), "-R", &repo, "--color", "never"].map(String::from).to_vec();
                let t = Arc::new(self.gh_run(&h.folder, args, None, 120).await?);
                let mut d = self.github.diffs.lock().unwrap();
                d.retain(|_, (at, _)| at.elapsed() < DIFF_KEEP);
                d.insert(key, (Instant::now(), t.clone()));
                t
            }
        };
        let (lines, total) = crate::gitrepo::diff_of(&text, &p.path);
        Ok(FileDiffReply { lines, total })
    }

    pub(crate) async fn gh_pr_act(self: &Arc<Self>, p: GhPrActParams) -> ApiResult<()> {
        let h = self.gh_at(&p.place).await?;
        let repo = h.repo.clone();
        let n = p.number.to_string();
        let body = p.body.as_deref().map(str::trim).filter(|b| !b.is_empty()).map(str::to_string);
        let (args, input): (Vec<&str>, Option<String>) = match p.action {
            PrAction::Comment => {
                let b = body.clone().ok_or_else(|| ApiError::bad("a comment needs words"))?;
                (vec!["pr", "comment", &n, "-R", &repo, "--body-file", "-"], Some(b))
            }
            PrAction::Approve => match &body {
                Some(b) => (vec!["pr", "review", &n, "-R", &repo, "--approve", "--body-file", "-"], Some(b.clone())),
                None => (vec!["pr", "review", &n, "-R", &repo, "--approve"], None),
            },
            PrAction::RequestChanges => {
                let b = body.clone().ok_or_else(|| ApiError::bad("asking for changes needs words"))?;
                (vec!["pr", "review", &n, "-R", &repo, "--request-changes", "--body-file", "-"], Some(b))
            }
            PrAction::Merge => {
                let m = match p.method.unwrap_or(MergeMethod::Squash) {
                    MergeMethod::Merge => "--merge",
                    MergeMethod::Rebase => "--rebase",
                    _ => "--squash",
                };
                // Never --admin, --auto or --delete-branch: a merge GitHub allows now, and nothing more.
                (vec!["pr", "merge", &n, "-R", &repo, m], None)
            }
            PrAction::Ready => (vec!["pr", "ready", &n, "-R", &repo], None),
            PrAction::Unknown => return Err(ApiError::bad("an unknown action")),
        };
        self.gh_run(&h.folder, args.into_iter().map(String::from).collect(), input, 120).await?;
        if p.action == PrAction::Merge
            && let Some(tid) = self.link_thread(&h, p.number)
        {
            let notice = NoticeEntry { detail: Some(n.clone()), ..NoticeEntry::new(new_id("e"), now_ms(), Notice::PrMerged) };
            self.lock().add_entry(&tid, Entry::Notice(notice));
        }
        if let Some(tid) = self.link_thread(&h, p.number) {
            let e = self.clone();
            tokio::spawn(async move {
                let _ = e.pr_refresh(None, ThreadIdParams { thread_id: tid }).await;
            });
        }
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // Issues and the repository

    pub(crate) async fn gh_issues(&self, p: GhListParams) -> ApiResult<GhIssuesReply> {
        let h = self.gh_at(&p.place).await?;
        let args = lists::query(&h.repo, lists::List::Issue(p.state), p.limit, p.after.as_deref(), None)?;
        let v = self.gh_json(&h.folder, args).await?;
        let (nodes, next) = lists::page(&v, false, p.limit)?;
        let issues = nodes.iter().filter_map(issue_row).collect();
        Ok(GhIssuesReply { repo: h.repo, issues, next })
    }

    pub(crate) async fn gh_issue(&self, p: GhNumberParams) -> ApiResult<GhIssueReply> {
        let h = self.gh_at(&p.place).await?;
        let repo = h.repo.clone();
        let args = [
            "issue", "view", &p.number.to_string(), "-R", &repo, "--json",
            "number,title,body,state,author,createdAt,updatedAt,url,comments,labels",
        ]
        .map(String::from)
        .to_vec();
        let v = self.gh_json(&h.folder, args).await?;
        let row = issue_row(&v).ok_or_else(|| conflict("gh said something else"))?;
        let mut events = pr_events(&serde_json::json!({ "comments": v["comments"] }));
        events.retain(|e| e.kind == PrEventKind::Comment);
        Ok(GhIssueReply {
            issue: IssuePage {
                row,
                repo,
                body: str_of(&v["body"]),
                created_at: iso_ms(v["createdAt"].as_str().unwrap_or("")),
                events,
            },
        })
    }

    pub(crate) async fn gh_issue_comment(&self, p: GhCommentParams) -> ApiResult<()> {
        if p.body.trim().is_empty() {
            return Err(ApiError::bad("a comment needs words"));
        }
        let h = self.gh_at(&p.place).await?;
        let repo = h.repo.clone();
        let args = ["issue", "comment", &p.number.to_string(), "-R", &repo, "--body-file", "-"].map(String::from).to_vec();
        self.gh_run(&h.folder, args, Some(p.body.trim().to_string()), 60).await?;
        Ok(())
    }

    pub(crate) async fn gh_repo(&self, p: GitPlace) -> ApiResult<GhRepoReply> {
        let h = self.gh_at(&p).await?;
        let repo = h.repo.clone();
        let args = [
            "repo", "view", &repo, "--json",
            "nameWithOwner,url,description,isPrivate,defaultBranchRef,stargazerCount,forkCount,issues,pullRequests,primaryLanguage,pushedAt",
        ]
        .map(String::from)
        .to_vec();
        let api = ["api", &format!("repos/{repo}/readme"), "-H", "Accept: application/vnd.github.raw"].map(String::from).to_vec();
        // Round 17: the repository and its README side by side.
        let (v, readme) = tokio::join!(self.gh_json(&h.folder, args), self.gh_run(&h.folder, api, None, 30));
        let v = v?;
        let readme = readme.map(|r| cap_chars(&r, README_MOST)).unwrap_or_default();
        Ok(GhRepoReply {
            repo: RepoPage {
                repo: v["nameWithOwner"].as_str().unwrap_or(&repo).to_string(),
                url: str_of(&v["url"]),
                description: str_of(&v["description"]),
                private: v["isPrivate"].as_bool().unwrap_or(false),
                default_branch: v["defaultBranchRef"]["name"].as_str().map(str::to_string),
                stars: v["stargazerCount"].as_u64().unwrap_or(0) as u32,
                forks: v["forkCount"].as_u64().unwrap_or(0) as u32,
                open_issues: count(&v["issues"]),
                open_prs: count(&v["pullRequests"]),
                language: v["primaryLanguage"]["name"].as_str().map(str::to_string),
                pushed_at: v["pushedAt"].as_str().map(iso_ms).filter(|t| *t > 0),
                readme,
            },
        })
    }

    // -----------------------------------------------------------------------------------------
    // Watching a pull request

    pub(crate) async fn pr_watch(self: &Arc<Self>, p: PrWatchParams) -> ApiResult<PrWatchReply> {
        if p.off {
            let mut st = self.lock();
            let t = st.thread(&p.thread_id)?;
            if t.rec.shell.pr_watch.take().is_some() {
                st.emit_shell(&self.store, &p.thread_id, true);
            }
            self.github.seen.lock().unwrap().remove(&p.thread_id);
            return Ok(PrWatchReply { watch: None });
        }
        self.gh_ready().await?;
        {
            let mut st = self.lock();
            let t = st.thread(&p.thread_id)?;
            let number = p
                .number
                .or(t.rec.shell.pr.as_ref().map(|x| x.number))
                .ok_or_else(|| ApiError::bad("the thread has no pull request: name one"))?;
            t.rec.shell.pr_watch = Some(PrWatch {
                number,
                tell_agent: p.tell_agent,
                merge_when_green: p.merge_when_green,
                since: now_ms(),
                looked: None,
                checks: None,
                problem: None,
            });
            st.emit_shell(&self.store, &p.thread_id, true);
        }
        self.github.seen.lock().unwrap().remove(&p.thread_id);
        self.watch_look(&p.thread_id).await;
        self.watch_pull_requests();
        let watch = self.lock().threads.get(&p.thread_id).and_then(|t| t.rec.shell.pr_watch.clone());
        Ok(PrWatchReply { watch })
    }

    /// The one watcher: runs while any thread watches a pull request, and looks at each every 90 seconds.
    pub(crate) fn watch_pull_requests(self: &Arc<Self>) {
        let any = self.lock().threads.values().any(|t| t.rec.shell.pr_watch.is_some());
        if !any || self.github.watching.swap(true, Ordering::SeqCst) {
            return;
        }
        let e = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(WATCH_EVERY).await;
                if e.closing.load(Ordering::SeqCst) {
                    break;
                }
                let tids: Vec<Id> = e
                    .lock()
                    .threads
                    .values()
                    .filter(|t| t.rec.shell.pr_watch.is_some() && !t.rec.shell.archived)
                    .map(|t| t.rec.shell.id.clone())
                    .collect();
                if tids.is_empty() {
                    break;
                }
                for t in tids {
                    e.watch_look(&t).await;
                }
            }
            e.github.watching.store(false, Ordering::SeqCst);
        });
    }

    /// One look at a watched pull request: what changed since the last look is said in the thread, told to the agent
    /// where she asked, and a pull request that is green is merged where she asked. The first look only records.
    pub(crate) async fn watch_look(self: &Arc<Self>, tid: &str) {
        let Some(w) = self.lock().threads.get(tid).and_then(|t| t.rec.shell.pr_watch.clone()) else { return };
        let h = match self.here(&GitPlace { thread_id: Some(tid.to_string()), project_id: None, repo: None }) {
            Ok(h) => h,
            Err(_) => return,
        };
        let n = w.number.to_string();
        let got = async {
            let repo = self.repo_here(&h).await?;
            let args = [
                "pr", "view", &n, "-R", &repo, "--json",
                "number,url,state,isDraft,statusCheckRollup,mergeable,reviewDecision,reviews,comments,baseRefName",
            ]
            .map(String::from)
            .to_vec();
            Ok::<_, ApiError>((repo, self.gh_json(&h.folder, args).await?))
        }
        .await;
        let (repo, v) = match got {
            Ok(x) => x,
            Err(e) => {
                let mut st = self.lock();
                if let Some(t) = st.threads.get_mut(tid)
                    && let Some(pw) = t.rec.shell.pr_watch.as_mut()
                {
                    pw.problem = Some(e.message.clone());
                    pw.looked = Some(now_ms());
                    st.emit_shell(&self.store, tid, true);
                }
                return;
            }
        };
        let state = pr_state_of(&v);
        let checks = checks_of(&v["statusCheckRollup"]);
        let failed: Vec<String> =
            check_runs(&v["statusCheckRollup"]).into_iter().filter(|c| c.state == CheckState::Failing).map(|c| c.name).collect();
        let reviews: Vec<&Value> = v["reviews"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
        let comments = count(&v["comments"]) as usize;
        let conflicts = v["mergeable"].as_str() == Some("CONFLICTING");
        let base = v["baseRefName"].as_str().unwrap_or("the base branch").to_string();
        let now = Seen { checks: Some(checks), reviews: reviews.len(), comments, conflicts };
        let before = self.github.seen.lock().unwrap().insert(tid.to_string(), now.clone());
        let mut said: Vec<(String, Option<String>)> = Vec::new();
        let lead = format!("Lumen is watching pull request #{n} for you.");
        if let Some(b) = &before {
            if b.checks != Some(checks) && checks == PrChecks::Failing {
                let names = if failed.is_empty() { "a check".to_string() } else { failed.join(", ") };
                said.push((
                    format!("#{n}: checks failed ({names})"),
                    Some(format!("{lead} Its checks failed: {names}. Look at the failures (gh pr checks {n}), fix them, and push.")),
                ));
            } else if b.checks != Some(checks) && checks == PrChecks::Passing {
                said.push((format!("#{n}: checks passed"), None));
            }
            for r in reviews.iter().skip(b.reviews) {
                let who = login_of(&r["author"]);
                match review_of(r["state"].as_str().unwrap_or("")) {
                    PrReview::Changes => said.push((
                        format!("#{n}: {who} asked for changes"),
                        Some(format!("{lead} {who} left a review asking for changes. Read it (gh pr view {n} --comments), address it, and push.")),
                    )),
                    PrReview::Approved => said.push((format!("#{n}: {who} approved it"), None)),
                    _ => said.push((
                        format!("#{n}: {who} left a review"),
                        Some(format!("{lead} {who} left a review. Read it (gh pr view {n} --comments), address it, and push.")),
                    )),
                }
            }
            if comments > b.comments {
                let k = comments - b.comments;
                let words = if k == 1 { "1 new comment".to_string() } else { format!("{k} new comments") };
                said.push((
                    format!("#{n}: {words}"),
                    Some(format!("{lead} It has {words}. Read them (gh pr view {n} --comments), address them, and push.")),
                ));
            }
            if conflicts && !b.conflicts {
                said.push((
                    format!("#{n}: conflicts with {base}"),
                    Some(format!("{lead} It now conflicts with {base}. Merge or rebase {base} into the branch, resolve the conflicts, and push.")),
                ));
            }
        }
        let ended = matches!(state, PrState::Merged | PrState::Closed);
        if ended && before.is_some() {
            said.push((format!("#{n} was {}", if state == PrState::Merged { "merged" } else { "closed" }), None));
        }
        // Merge when green: every check passed, no conflicts, no change asked for, open and not a draft.
        let decision = v["reviewDecision"].as_str().unwrap_or("");
        let green = w.merge_when_green
            && state == PrState::Open
            && checks == PrChecks::Passing
            && v["mergeable"].as_str() == Some("MERGEABLE")
            && !matches!(decision, "CHANGES_REQUESTED" | "REVIEW_REQUIRED");
        let mut merged = false;
        let mut merge_failed = None;
        if green {
            let args = ["pr", "merge", &n, "-R", &repo, "--squash"].map(String::from).to_vec();
            match self.gh_run(&h.folder, args, None, 120).await {
                Ok(_) => merged = true,
                Err(e) => merge_failed = Some(e.message),
            }
        }
        let tell = w.tell_agent;
        let mut st = self.lock();
        let Some(t) = st.threads.get_mut(tid) else { return };
        let Some(pw) = t.rec.shell.pr_watch.as_mut().filter(|x| x.number == w.number) else { return };
        pw.looked = Some(now_ms());
        pw.checks = Some(checks);
        pw.problem = None;
        if let Some(f) = &merge_failed {
            pw.merge_when_green = false;
            said.push((format!("#{n}: could not merge it ({})", cap_chars(f, 200)), None));
        }
        if let Some(pr) = t.rec.shell.pr.as_mut().filter(|p| p.number == w.number) {
            pr.state = if merged { PrState::Merged } else { state };
            pr.checks = checks;
        }
        if ended || merged {
            t.rec.shell.pr_watch = None;
        }
        for (detail, _) in &said {
            let nt = NoticeEntry { detail: Some(detail.clone()), ..NoticeEntry::new(new_id("e"), now_ms(), Notice::PrWatch) };
            st.add_entry(tid, Entry::Notice(nt));
        }
        if merged {
            let nt = NoticeEntry { detail: Some(n.clone()), ..NoticeEntry::new(new_id("e"), now_ms(), Notice::PrMerged) };
            st.add_entry(tid, Entry::Notice(nt));
        }
        if merged || state == PrState::Merged {
            self.complete_merged(&mut st, tid);
        }
        st.emit_shell(&self.store, tid, true);
        drop(st);
        if ended || merged {
            self.github.seen.lock().unwrap().remove(tid);
        }
        if tell {
            for text in said.into_iter().filter_map(|x| x.1) {
                let _ = self.send_text(tid, text);
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Signing gh in from a device

    pub(crate) async fn gh_login(&self) -> Option<String> {
        if let Some(own) = self.github.own.get(&self.home).await {
            return own.login;
        }
        if let Some((at, l)) = self.github.login.lock().unwrap().clone()
            && at.elapsed() < KEEP
        {
            return l;
        }
        let gh = self.search.find("gh")?;
        let args = ["auth", "status", "--hostname", "github.com"].map(String::from);
        let l = match program(&gh, &args, &self.home, None, Duration::from_secs(20)).await {
            Ok((0, out, err)) => login_in(&format!("{out}\n{err}")),
            _ => None,
        };
        *self.github.login.lock().unwrap() = Some((Instant::now(), l.clone()));
        l
    }

    /// Round 15: signed in is Lumen's own sign-in (it wins: its token is what Lumen's gh commands get), else gh's own
    /// on the computer; `gh` stays what the gh program can do here.
    pub(crate) async fn gh_status(&self) -> GhStatus {
        let gh = self.gh_state().await;
        let (login, via) = match self.github.own.get(&self.home).await {
            Some(own) => (own.login, Some(GhVia::Lumen)),
            None if gh == GhState::Ready => (self.gh_login().await, Some(GhVia::Gh)),
            None => (None, None),
        };
        let sign_in = self.github.sign_in.lock().unwrap().as_ref().map(|x| x.0.clone());
        GhStatus { gh, login, sign_in, via }
    }

    async fn tell_github(&self) {
        let status = self.gh_status().await;
        let machine_id = self.info.machine_id.clone();
        self.lock().emit(Event::Github(GithubEvent { machine_id, status }));
    }

    fn sign_in_set(&self, f: impl FnOnce(&mut GhSignIn)) {
        if let Some((s, _)) = self.github.sign_in.lock().unwrap().as_mut() {
            f(s);
        }
    }

    pub(crate) async fn gh_sign_in(self: &Arc<Self>) -> ApiResult<GhStatus> {
        // A test's engine (its program search forced) reaches GitHub only through a stand-in.
        if self.search.path.is_some() && !self.github.own.is_standin() {
            return Err(unavailable("this engine signs in to GitHub only through a stand-in (LUMEN_GITHUB_STANDIN)"));
        }
        let (tx, rx) = tokio::sync::oneshot::channel::<()>();
        let busy = {
            let mut s = self.github.sign_in.lock().unwrap();
            let busy = s.as_ref().is_some_and(|x| matches!(x.0.state, GhSignInState::Starting | GhSignInState::Waiting));
            if !busy {
                *s = Some((
                    GhSignIn { id: new_id("g"), state: GhSignInState::Starting, code: None, url: None, words: None, why: None },
                    Some(tx),
                ));
            }
            busy
        };
        if busy {
            return Ok(self.gh_status().await);
        }
        let e = self.clone();
        tokio::spawn(async move { e.sign_in_run(rx).await });
        Ok(self.gh_status().await)
    }

    /// Round 15: GitHub's device flow with Lumen's own app: a code, then a look at GitHub's interval until it says
    /// yes, no, or the code runs out. `slow_down` adds its seconds; three looks in a row with no answer end it as
    /// "GitHub couldn't be reached".
    async fn sign_in_run(self: Arc<Self>, cancel: tokio::sync::oneshot::Receiver<()>) {
        use crate::github_auth::{CLIENT_ID, Fail, NET_TRIES, Poll, SCOPES};
        tokio::pin!(cancel);
        let at = self.github.own.at();
        let end = |state: GhSignInState, words: Option<String>, why: Option<GhSignInWhy>| (state, words, why);
        let started = tokio::select! {
            r = crate::github_auth::start(&at.web, CLIENT_ID, SCOPES) => Some(r),
            _ = &mut cancel => None,
        };
        let (state, words, why) = 'run: {
            let start = match started {
                None => break 'run end(GhSignInState::Cancelled, None, None),
                Some(Ok(s)) => s,
                Some(Err(f)) => break 'run fail_words(f),
            };
            self.sign_in_set(|s| {
                s.code = Some(start.user_code.clone());
                s.url = Some(DEVICE_PAGE.to_string());
                s.state = GhSignInState::Waiting;
            });
            self.tell_github().await;
            let limit = SIGN_IN_LIMIT.min(Duration::from_secs(start.expires_in.max(1)));
            let deadline = tokio::time::sleep(limit);
            tokio::pin!(deadline);
            let mut every = start.interval;
            let mut missed = 0;
            loop {
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(every)) => {}
                    _ = &mut deadline => break 'run end(GhSignInState::TimedOut, None, Some(GhSignInWhy::Expired)),
                    _ = &mut cancel => break 'run end(GhSignInState::Cancelled, None, None),
                }
                let polled = tokio::select! {
                    r = crate::github_auth::poll(&at.web, CLIENT_ID, &start.device_code) => r,
                    _ = &mut cancel => break 'run end(GhSignInState::Cancelled, None, None),
                };
                match polled {
                    Ok(Poll::Pending) => missed = 0,
                    Ok(Poll::SlowDown(given)) => {
                        missed = 0;
                        every = crate::github_auth::slower(every, given);
                    }
                    Ok(Poll::Denied) => break 'run end(GhSignInState::Failed, None, Some(GhSignInWhy::Denied)),
                    Ok(Poll::Expired) => break 'run end(GhSignInState::TimedOut, None, Some(GhSignInWhy::Expired)),
                    Ok(Poll::Token { token, scope }) => {
                        let login = crate::github_auth::login_of(&at, &token).await;
                        break 'run match self.github.own.keep(&self.home, token, login, scope).await {
                            Ok(()) => end(GhSignInState::SignedIn, None, None),
                            Err(e) => end(
                                GhSignInState::Failed,
                                Some(format!("GitHub said yes, but this computer would not keep the sign-in: {}", cap_chars(&e, 300))),
                                None,
                            ),
                        };
                    }
                    Err(Fail::Net(e)) => {
                        missed += 1;
                        if missed >= NET_TRIES {
                            break 'run end(GhSignInState::Failed, Some(cap_chars(&e, 400)), Some(GhSignInWhy::Network));
                        }
                    }
                    Err(f) => break 'run fail_words(f),
                }
            }
        };
        self.forget_gh();
        if let Some((s, tx)) = self.github.sign_in.lock().unwrap().as_mut() {
            s.state = state;
            s.words = words;
            s.why = why;
            s.code = None;
            if state != GhSignInState::SignedIn {
                s.url = None;
            }
            *tx = None;
        }
        self.tell_github().await;
    }

    pub(crate) async fn gh_sign_in_cancel(&self) -> GhStatus {
        if let Some((_, tx)) = self.github.sign_in.lock().unwrap().as_mut()
            && let Some(tx) = tx.take()
        {
            let _ = tx.send(());
        }
        self.gh_status().await
    }

    /// Round 15: Lumen's own sign-in is deleted here (GitHub takes a token back only with the app's client secret,
    /// which Lumen has none of: it is taken back on GitHub's own page for applications). Where only gh's own sign-in
    /// is here, gh is asked to sign out as before.
    pub(crate) async fn gh_sign_out(&self) -> ApiResult<GhStatus> {
        if self.github.own.get(&self.home).await.is_some() {
            self.github.own.forget(&self.home).await;
        } else if self.gh_state().await == GhState::Ready {
            let gh = self.search.find("gh").ok_or_else(|| unavailable("gh is not installed on this computer"))?;
            let args = ["auth", "logout", "--hostname", "github.com"].map(String::from);
            let (code, out, err) =
                program(&gh, &args, &self.home, None, Duration::from_secs(30)).await.map_err(conflict)?;
            if code != 0 {
                self.forget_gh();
                let said = if err.trim().is_empty() { out } else { err };
                return Err(conflict(cap_chars(said.trim(), 1000)));
            }
        }
        self.forget_gh();
        *self.github.sign_in.lock().unwrap() = None;
        self.tell_github().await;
        Ok(self.gh_status().await)
    }
}

/// A sign-in that stopped on GitHub's word or a fault, in words (the card says them).
fn fail_words(f: crate::github_auth::Fail) -> (GhSignInState, Option<String>, Option<GhSignInWhy>) {
    use crate::github_auth::Fail;
    match f {
        Fail::Net(e) => (GhSignInState::Failed, Some(cap_chars(&e, 400)), Some(GhSignInWhy::Network)),
        Fail::Disabled => (
            GhSignInState::Failed,
            Some("GitHub has device sign-in turned off for Lumen's app (device_flow_disabled), so it gave no code. The app's owner turns it on in the app's settings on GitHub.".into()),
            None,
        ),
        Fail::Said(e) => (GhSignInState::Failed, Some(cap_chars(&e, 400)), None),
    }
}

pub(crate) fn issue_row(v: &Value) -> Option<IssueRow> {
    Some(IssueRow {
        number: v["number"].as_u64()?,
        title: str_of(&v["title"]),
        open: !v["state"].as_str().unwrap_or("").eq_ignore_ascii_case("CLOSED"),
        author: login_of(&v["author"]),
        at: iso_ms(v["updatedAt"].as_str().unwrap_or("")),
        url: str_of(&v["url"]),
        comments: count(&v["comments"]),
        labels: v["labels"]
            .as_array().or_else(|| v["labels"]["nodes"].as_array())
            .map(|a| a.iter().filter_map(|l| l["name"].as_str().map(str::to_string)).collect())
            .unwrap_or_default(),
        tags: tags_of(&v["labels"]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn repositories_from_addresses() {
        assert_eq!(repo_of("https://github.com/acme/lumen.git").as_deref(), Some("acme/lumen"));
        assert_eq!(repo_of("git@github.com:acme/lumen.git").as_deref(), Some("acme/lumen"));
        assert_eq!(repo_of("ssh://git@github.com/acme/lumen").as_deref(), Some("acme/lumen"));
        assert_eq!(repo_of("acme/lumen").as_deref(), Some("acme/lumen"));
        assert_eq!(repo_of("https://gitlab.com/acme/lumen"), None);
        assert_eq!(repo_of("acme/../x"), None);
        assert_eq!(repo_of("acme/"), None);
        assert!(repo_setting("").unwrap().is_none());
        assert!(repo_setting("not a repo").is_err());
    }

    #[test]
    fn times_codes_and_logins() {
        assert_eq!(iso_ms("1970-01-01T00:00:00Z"), 0);
        assert_eq!(iso_ms("2026-11-25T10:20:30Z"), 1_795_602_030_000);
        assert_eq!(iso_ms("2026-11-25T12:20:30+02:00"), 1_795_602_030_000);
        assert_eq!(login_in("  ✓ Logged in to github.com account sam (keyring)").as_deref(), Some("sam"));
    }

    #[test]
    fn a_pull_request_read() {
        let v = json!({"number": 12, "title": "T", "state": "OPEN", "isDraft": true, "author": {"login": "a"},
            "headRefName": "x", "baseRefName": "main", "updatedAt": "2026-11-25T10:20:30Z", "url": "u",
            "statusCheckRollup": [{"name": "build", "status": "COMPLETED", "conclusion": "FAILURE"},
                                  {"context": "ci/lint", "state": "PENDING"}],
            "reviewDecision": "CHANGES_REQUESTED", "comments": [{}, {}], "additions": 3, "deletions": 1});
        let r = pr_row(&v).unwrap();
        assert_eq!((r.state, r.checks, r.review, r.comments), (PrState::Draft, PrChecks::Failing, PrReview::Changes, 2));
        let c = check_runs(&v["statusCheckRollup"]);
        assert_eq!((c[0].state, c[1].state, c[1].name.as_str()), (CheckState::Failing, CheckState::Pending, "ci/lint"));
    }
}
