//! Worktrees, commits, pushes and pull requests (PROTOCOL-2.md; the existing Lumen's `isolateWorktree`,
//! `mergeWorktree`, `discardWorktree` and "Git").
//!
//! A thread's worktree is kept under the data folder (`worktrees/<thread id>`), on a branch named from its title
//! (`lumen/<words>-<5 letters>`). A merge squashes the worktree's work (its commits and what it has not committed,
//! new files too) into the project's checkout, staged and not committed; it is first tried with `git merge-tree`,
//! so a conflict leaves the checkout exactly as it was. The commits merged are kept under
//! `refs/lumen/merged/<thread id>/<unix seconds>` for 30 days. Pull requests go through the `gh` program on this
//! computer. Nothing here runs unless its method is called: the engine never commits, pushes, merges or opens a
//! pull request by itself.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::{Duration, Instant},
};

use lumen_proto::*;
use serde_json::Value;

use crate::{
    checkpoint,
    engine::{ApiError, ApiResult, Engine, Late, State},
    git::{exec, split_z, trim_line},
    proc::display_path,
    store::IsolateLater,
    util::{cap_chars, new_id, now_ms, random_chars},
};

/// How long the GitHub CLI's state is kept before it is asked again.
const GH_KEEP: Duration = Duration::from_secs(600);
/// How long merged work is kept under `refs/lumen/merged/`.
const MERGED_KEPT_SECS: i64 = 30 * 86_400;
/// The most of a diff a proposed commit message is made from.
const MESSAGE_DIFF: usize = 24 * 1024;
const LOG_MOST: u32 = 200;

fn conflict(e: impl Into<String>) -> ApiError {
    ApiError::conflict(e)
}

/// A ref or branch name a person gave: letters, digits and `_ . / @ + -`, not starting with `-`, no `..`.
fn plain_ref(r: &str) -> ApiResult<()> {
    let ok = !r.is_empty()
        && !r.starts_with('-')
        && !r.contains("..")
        && r.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '/' | '@' | '+' | '-' | '~' | '^'));
    if ok { Ok(()) } else { Err(ApiError::bad(format!("not a branch or commit: {r}"))) }
}

/// A branch name from a title: its first four words, lower case.
pub fn branch_for(title: &str) -> String {
    let words: Vec<String> = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .take(4)
        .map(str::to_string)
        .collect();
    let slug = if words.is_empty() { "thread".to_string() } else { words.join("-") };
    format!("lumen/{slug}-{}", random_chars(5).to_lowercase())
}

/// The output of a program that is not git, with a time limit: (exit code, standard output, standard error).
pub(crate) async fn program(
    exe: &Path,
    args: &[String],
    cwd: &Path,
    input: Option<String>,
    limit: Duration,
) -> Result<(i32, String, String), String> {
    program_with(exe, args, cwd, input, limit, &[]).await
}

/// [`program`] with more environment for that one process (round 15: gh's `GH_TOKEN`).
pub(crate) async fn program_with(
    exe: &Path,
    args: &[String],
    cwd: &Path,
    input: Option<String>,
    limit: Duration,
    env: &[(&str, String)],
) -> Result<(i32, String, String), String> {
    use tokio::io::AsyncWriteExt;
    let (exe, mut all) = crate::proc::launch(exe);
    all.extend(args.iter().cloned());
    let mut c = crate::proc::command(&exe);
    c.args(&all)
        .current_dir(cwd)
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1")
        .env_remove("CLAUDECODE")
        .env_remove("CLAUDE_CODE_ENTRYPOINT");
    for (k, v) in env {
        c.env(k, v);
    }
    let mut child = c.spawn().map_err(|e| format!("{}: {e}", exe.display()))?;
    if let (Some(text), Some(mut sin)) = (input, child.stdin.take()) {
        tokio::spawn(async move {
            let _ = sin.write_all(text.as_bytes()).await;
            let _ = sin.shutdown().await;
        });
    }
    match tokio::time::timeout(limit, child.wait_with_output()).await {
        Ok(Ok(o)) => Ok((
            o.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&o.stdout).into_owned(),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("it took too long".into()),
    }
}

/// `git status --porcelain=v2 --branch` read as a [`GitState`] (without `gh`, filled in by the caller).
pub async fn read_state(folder: &Path, gh: GhState) -> GitState {
    let none = GitState {
        is_git: false,
        branch: None,
        upstream: None,
        ahead: 0,
        behind: 0,
        dirty: false,
        remote: None,
        host: None,
        gh,
    };
    let Ok(out) = exec(folder, &["status", "--porcelain=v2", "--branch", "-z"], &[], None).await else { return none };
    let mut st = GitState { is_git: true, ..none };
    for part in out.split(|b| *b == 0) {
        let line = String::from_utf8_lossy(part);
        if let Some(h) = line.strip_prefix("# branch.head ") {
            st.branch = (h != "(detached)").then(|| h.to_string());
        } else if let Some(u) = line.strip_prefix("# branch.upstream ") {
            st.upstream = Some(u.to_string());
        } else if let Some(ab) = line.strip_prefix("# branch.ab ") {
            let mut it = ab.split_whitespace();
            st.ahead = it.next().and_then(|a| a.trim_start_matches('+').parse().ok()).unwrap_or(0);
            st.behind = it.next().and_then(|b| b.trim_start_matches('-').parse().ok()).unwrap_or(0);
        } else if matches!(line.chars().next(), Some('1' | '2' | 'u' | '?')) {
            st.dirty = true;
        }
    }
    if let Some(url) = push_remote(folder, st.branch.as_deref()).await {
        st.host = Some(if url.contains("github.com") { GitHost::Github } else { GitHost::Other });
        st.remote = Some(url);
    }
    st
}

async fn push_remote(folder: &Path, branch: Option<&str>) -> Option<String> {
    let r = remote_name(folder, branch).await?;
    let url = exec(folder, &["remote", "get-url", "--push", &r], &[], None).await.ok()?;
    Some(trim_line(&url))
}

/// Looking up a GitHub page needs the push URL, without walking the worktree for dirty files.
pub(crate) async fn current_push_remote(folder: &Path) -> Option<String> {
    let branch = current_branch(folder).await;
    push_remote(folder, branch.as_deref()).await
}

/// The remote a branch pushes to: its own, or `origin` when there is one.
async fn remote_name(folder: &Path, branch: Option<&str>) -> Option<String> {
    if let Some(b) = branch
        && let Ok(o) = exec(folder, &["config", "--get", &format!("branch.{b}.remote")], &[], None).await
    {
        let r = trim_line(&o);
        if !r.is_empty() && r != "." {
            return Some(r);
        }
    }
    let list = exec(folder, &["remote"], &[], None).await.ok()?;
    let names: Vec<String> = String::from_utf8_lossy(&list).lines().map(str::to_string).collect();
    if names.iter().any(|n| n == "origin") { Some("origin".into()) } else { names.into_iter().next() }
}

async fn current_branch(folder: &Path) -> Option<String> {
    let o = exec(folder, &["symbolic-ref", "--short", "-q", "HEAD"], &[], None).await.ok()?;
    let b = trim_line(&o);
    (!b.is_empty()).then_some(b)
}

pub(crate) const COMMIT_FORMAT: &str = "--format=%H%x1f%h%x1f%s%x1f%ct%x1f%an";

pub(crate) fn read_commits(out: &[u8]) -> Vec<Commit> {
    String::from_utf8_lossy(out)
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\x1f').collect();
            (f.len() == 5).then(|| Commit {
                id: f[0].to_string(),
                short: f[1].to_string(),
                subject: f[2].to_string(),
                at: f[3].parse::<i64>().unwrap_or(0) * 1000,
                author: f[4].to_string(),
            })
        })
        .collect()
}

/// The checks of a pull request, from `gh pr view --json statusCheckRollup`.
pub fn checks_of(rollup: &Value) -> PrChecks {
    let list = rollup.as_array().cloned().unwrap_or_default();
    if list.is_empty() {
        return PrChecks::None;
    }
    let mut pending = false;
    for c in &list {
        let status = c["status"].as_str().unwrap_or("").to_ascii_uppercase();
        let conclusion = c["conclusion"].as_str().unwrap_or("").to_ascii_uppercase();
        let state = c["state"].as_str().unwrap_or("").to_ascii_uppercase();
        if matches!(conclusion.as_str(), "FAILURE" | "CANCELLED" | "TIMED_OUT" | "ACTION_REQUIRED" | "STARTUP_FAILURE")
            || matches!(state.as_str(), "FAILURE" | "ERROR")
        {
            return PrChecks::Failing;
        }
        let done = if !status.is_empty() {
            status == "COMPLETED"
        } else {
            !matches!(state.as_str(), "PENDING" | "EXPECTED" | "")
        };
        pending |= !done;
    }
    if pending { PrChecks::Pending } else { PrChecks::Passing }
}

/// A pull request's state from `gh pr view --json number,url,state,isDraft,statusCheckRollup`.
pub fn pr_of(v: &Value) -> Option<PullRequest> {
    let state = match v["state"].as_str()?.to_ascii_uppercase().as_str() {
        "MERGED" => PrState::Merged,
        "CLOSED" => PrState::Closed,
        _ if v["isDraft"].as_bool() == Some(true) => PrState::Draft,
        _ => PrState::Open,
    };
    Some(PullRequest {
        number: v["number"].as_u64()?,
        url: v["url"].as_str()?.to_string(),
        state,
        checks: checks_of(&v["statusCheckRollup"]),
    })
}

/// The number at the end of a pull request's address.
pub fn pr_number(url: &str) -> Option<u64> {
    url.trim().trim_end_matches('/').rsplit("/pull/").next().and_then(|n| n.parse().ok())
}

impl Engine {
    fn project_folder(&self, st: &State, pid: &str) -> ApiResult<PathBuf> {
        st.projects.get(pid).map(|p| PathBuf::from(&p.path)).ok_or_else(|| ApiError::not_found("no such project"))
    }

    /// The GitHub CLI here: missing, signed out or ready, asked at most once in ten minutes. Round 15: ready, with no
    /// question, where Lumen holds its own sign-in (each gh command gets its token).
    pub(crate) async fn gh_state(&self) -> GhState {
        let kept = || *self.gh.lock().unwrap();
        if let Some((at, s)) = kept()
            && at.elapsed() < GH_KEEP
        {
            return s;
        }
        let _one = self.github.looking.lock().await;
        if let Some((at, s)) = kept()
            && at.elapsed() < GH_KEEP
        {
            return s;
        }
        let own = self.github.own.get(&self.home).await.is_some();
        let s = match self.search.find("gh") {
            None => GhState::Missing,
            Some(_) if own => GhState::Ready,
            Some(gh) => {
                let args = ["auth", "status", "--hostname", "github.com"].map(String::from);
                match program(&gh, &args, &self.home, None, Duration::from_secs(20)).await {
                    Ok((0, _, _)) => GhState::Ready,
                    _ => GhState::SignedOut,
                }
            }
        };
        *self.gh.lock().unwrap() = Some((Instant::now(), s));
        s
    }

    pub(crate) async fn git_state(&self, p: GitStateParams) -> ApiResult<GitState> {
        let folder = {
            let st = self.lock();
            match (&p.thread_id, &p.project_id) {
                (Some(t), _) => {
                    if !st.threads.contains_key(t) {
                        return Err(ApiError::not_found("no such thread"));
                    }
                    self.thread_folder(&st, t)
                }
                (None, Some(pid)) => self.project_folder(&st, pid)?,
                _ => return Err(ApiError::bad("a thread or a project")),
            }
        };
        let gh = self.gh_state().await;
        Ok(read_state(&folder, gh).await)
    }

    /// Tells the lists a project's git state when it is known to have changed.
    pub(crate) async fn git_changed(&self, pid: Option<Id>) {
        let Some(pid) = pid else { return };
        let Ok(folder) = self.project_folder(&self.lock(), &pid) else { return };
        let gh = self.gh_state().await;
        let git = read_state(&folder, gh).await;
        let mut st = self.lock();
        if st.git_last.get(&pid) == Some(&git) {
            return;
        }
        st.git_last.insert(pid.clone(), git.clone());
        if let Some(p) = st.projects.get_mut(&pid)
            && (p.is_git != git.is_git || (git.branch.is_some() && p.branch != git.branch))
        {
            p.is_git = git.is_git;
            if git.branch.is_some() {
                p.branch = git.branch.clone();
            }
            let project = p.clone();
            self.store.put_project(&project);
            st.emit(Event::Project(ProjectEvent { project }));
        }
        st.emit(Event::Git(GitEvent { project_id: pid, git }));
    }

    /// Counts the commits a worktree thread's branch has that its base lacks, and sends the shell when it changed.
    pub(crate) async fn recount_ahead(&self, tid: &str) {
        let (folder, base) = {
            let st = self.lock();
            let Some(t) = st.threads.get(tid) else { return };
            let Some(w) = &t.rec.shell.worktree else { return };
            (self.thread_folder(&st, tid), (w.base.clone(), t.rec.worktree_commit.clone()))
        };
        let mut n = None;
        for b in [Some(base.0), base.1].into_iter().flatten() {
            if let Ok(o) = exec(&folder, &["rev-list", "--count", &format!("{b}..HEAD")], &[], None).await {
                n = trim_line(&o).parse::<u32>().ok();
                break;
            }
        }
        let mut st = self.lock();
        if let Some(t) = st.threads.get_mut(tid)
            && t.rec.shell.worktree.is_some()
            && t.rec.shell.ahead != n
        {
            t.rec.shell.ahead = n;
            st.emit_shell(&self.store, tid, true);
        }
    }

    pub(crate) async fn git_branches(&self, p: ProjectIdParams) -> ApiResult<GitBranchesReply> {
        let folder = self.project_folder(&self.lock(), &p.project_id)?;
        let out = exec(
            &folder,
            &["for-each-ref", "--format=%(refname)%1f%(HEAD)%1f%(committerdate:unix)", "refs/heads", "refs/remotes"],
            &[],
            None,
        )
        .await
        .map_err(conflict)?;
        let mut branches: Vec<Branch> = String::from_utf8_lossy(&out)
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\x1f').collect();
                if f.len() != 3 {
                    return None;
                }
                let (name, remote) = if let Some(n) = f[0].strip_prefix("refs/heads/") {
                    (n, false)
                } else {
                    (f[0].strip_prefix("refs/remotes/")?, true)
                };
                if remote && name.ends_with("/HEAD") {
                    return None;
                }
                Some(Branch {
                    name: name.to_string(),
                    current: f[1] == "*",
                    remote,
                    at: f[2].parse::<i64>().unwrap_or(0) * 1000,
                })
            })
            .collect();
        branches.sort_by(|a, b| b.current.cmp(&a.current).then(b.at.cmp(&a.at)));
        branches.truncate(500);
        Ok(GitBranchesReply { branches })
    }

    pub(crate) async fn git_log(&self, p: GitLogParams) -> ApiResult<GitLogReply> {
        if p.limit == 0 || p.limit > LOG_MOST {
            return Err(ApiError::bad("limit is 1 to 200"));
        }
        let (folder, base) = {
            let mut st = self.lock();
            let folder = self.thread_folder(&st, &p.thread_id);
            let t = st.thread(&p.thread_id)?;
            let base = t.rec.shell.worktree.as_ref().map(|w| (w.base.clone(), t.rec.worktree_commit.clone()));
            (folder, base)
        };
        let n = format!("-n{}", p.limit);
        let range = match base {
            Some((b, c)) => {
                let ok = exec(&folder, &["rev-parse", "--verify", "-q", &format!("{b}^{{commit}}")], &[], None)
                    .await
                    .is_ok();
                match (ok, c) {
                    (true, _) => Some(format!("{b}..HEAD")),
                    (false, Some(c)) => Some(format!("{c}..HEAD")),
                    _ => None,
                }
            }
            None => None,
        };
        let mut args = vec!["log", n.as_str(), COMMIT_FORMAT];
        if let Some(r) = &range {
            args.push(r.as_str());
        }
        let commits = exec(&folder, &args, &[], None).await.map(|o| read_commits(&o)).unwrap_or_default();
        Ok(GitLogReply { commits })
    }

    // -----------------------------------------------------------------------------------------
    // Worktrees

    pub(crate) async fn thread_isolate(self: &Arc<Self>, late: Option<&Late>, p: ThreadIsolateParams) -> ApiResult<()> {
        if let Some(b) = &p.base {
            plain_ref(b)?;
        }
        {
            let mut st = self.lock();
            let t = st.thread(&p.id)?;
            if t.rec.shell.worktree.is_some() {
                return Ok(());
            }
            let pid =
                t.rec.shell.project_id.clone().ok_or_else(|| conflict("a thread with no project has no repository"))?;
            if !st.projects.get(&pid).is_some_and(|x| x.is_git) {
                return Err(conflict("the project is not a git repository"));
            }
            let t = st.thread(&p.id)?;
            if t.run.is_some() {
                // It moves when the run ends.
                t.rec.isolate_later = Some(IsolateLater { base: p.base, carry: p.carry.unwrap_or(false) });
                self.store.put_thread(&t.rec);
                return Ok(());
            }
            self.begin_git_op(&mut st, &p.id)?;
        }
        let r = self.make_worktree(late, &p.id, p.base, p.carry.unwrap_or(false)).await;
        self.hold_late(late);
        // PROJECTS.md: the project's setup script runs first, when it has one.
        if r.is_ok() { self.after_worktree(&p.id).await } else { self.end_git_op(&p.id).await }
        r
    }

    /// A new thread's worktree, made before its first message runs (which waits in its queue).
    pub(crate) async fn make_worktree_for_new(
        self: &Arc<Self>,
        late: Option<&Late>,
        tid: &str,
        base: Option<String>,
    ) -> ApiResult<()> {
        let r = self.make_worktree(late, tid, base, false).await;
        if r.is_ok() {
            self.hold_late(late);
            self.after_worktree(tid).await;
        }
        r
    }

    /// After a run that ended with a move to a worktree waiting.
    pub(crate) fn isolate_after_run(self: &Arc<Self>, st: &mut State, tid: &str) -> bool {
        let Some(t) = st.threads.get_mut(tid) else { return false };
        let Some(il) = t.rec.isolate_later.take() else { return false };
        t.busy = true;
        self.store.put_thread(&t.rec);
        let engine = self.clone();
        let tid = tid.to_string();
        tokio::spawn(async move {
            match engine.make_worktree(None, &tid, il.base, il.carry).await {
                Ok(()) => engine.after_worktree(&tid).await,
                Err(_) => engine.end_git_op(&tid).await,
            }
        });
        true
    }

    async fn make_worktree(
        self: &Arc<Self>,
        late: Option<&Late>,
        tid: &str,
        base: Option<String>,
        carry: bool,
    ) -> ApiResult<()> {
        let (project_dir, title) = {
            let st = self.lock();
            let t = st.threads.get(tid).ok_or_else(|| ApiError::not_found("no such thread"))?;
            let pid = t.rec.shell.project_id.clone().ok_or_else(|| conflict("no project"))?;
            (self.project_folder(&st, &pid)?, t.rec.shell.title.clone())
        };
        let top = exec(&project_dir, &["rev-parse", "--show-toplevel"], &[], None).await.map_err(conflict)?;
        let top = PathBuf::from(trim_line(&top));
        let sub = exec(&project_dir, &["rev-parse", "--show-prefix"], &[], None)
            .await
            .map(|o| trim_line(&o).trim_end_matches('/').to_string())
            .unwrap_or_default();
        let base_ref = match base {
            Some(b) => b,
            None => current_branch(&top).await.unwrap_or_else(|| "HEAD".into()),
        };
        let commit = exec(&top, &["rev-parse", "--verify", "-q", &format!("{base_ref}^{{commit}}")], &[], None)
            .await
            .map(|o| trim_line(&o))
            .map_err(|_| conflict(format!("git does not know {base_ref}")))?;
        let diff =
            if carry { exec(&top, &["diff", "--binary", "HEAD"], &[], None).await.unwrap_or_default() } else { vec![] };
        let branch = branch_for(&title);
        let dir = self.home.join("worktrees");
        std::fs::create_dir_all(&dir).map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
        let path = dir.join(tid);
        let path_s = path.to_string_lossy().into_owned();
        exec(&top, &["worktree", "add", "-b", &branch, &path_s, &commit], &[], None).await.map_err(conflict)?;
        let carried = !diff.is_empty();
        if carried && let Err(e) = exec(&path, &["apply", "--whitespace=nowarn"], &[], Some(diff)).await {
            let _ = exec(&top, &["worktree", "remove", "--force", &path_s], &[], None).await;
            let _ = exec(&top, &["branch", "-D", &branch], &[], None).await;
            return Err(conflict(format!("its changes could not be carried: {e}")));
        }
        if carried {
            // The carried files with their own bytes: `apply` writes them with the line ends git's settings give a
            // checkout (CRLF under Git for Windows), not the ones the person's files have.
            let changed = exec(&top, &["diff", "--name-only", "-z", "--diff-filter=d", "HEAD"], &[], None)
                .await
                .map(|o| split_z(&o))
                .unwrap_or_default();
            for rel in changed {
                if rel.split('/').any(|c| c == ".." || c.is_empty()) || Path::new(&rel).is_absolute() {
                    continue;
                }
                let (from, to) = (top.join(&rel), path.join(&rel));
                if std::fs::symlink_metadata(&from).is_ok_and(|m| m.is_file()) {
                    let _ = std::fs::copy(&from, &to);
                }
            }
        }
        let shown = display_path(&std::fs::canonicalize(&path).unwrap_or(path));
        self.hold_late(late);
        let mut st = self.lock();
        let port = crate::projects::free_port(&st);
        let Some(t) = st.threads.get_mut(tid) else { return Ok(()) };
        t.rec.shell.worktree = Some(Worktree { path: shown, branch: branch.clone(), base: base_ref, port: Some(port) });
        t.rec.shell.branch = Some(branch.clone());
        t.rec.shell.ahead = Some(0);
        t.rec.worktree_sub = (!sub.is_empty()).then_some(sub);
        t.rec.worktree_commit = Some(commit);
        t.rec.session = None;
        t.rec.brief = t.rec.next_ord > 0;
        let notice =
            NoticeEntry { detail: Some(branch), ..NoticeEntry::new(new_id("e"), now_ms(), Notice::WorktreeMade) };
        st.add_entry(tid, Entry::Notice(notice));
        st.emit_shell(&self.store, tid, true);
        Ok(())
    }

    /// Whether another thread works in the same worktree (a fork of one).
    fn worktree_shared(st: &State, tid: &str, path: &str) -> bool {
        st.threads.iter().any(|(id, t)| id != tid && t.rec.shell.worktree.as_ref().is_some_and(|w| w.path == path))
    }

    pub(crate) async fn thread_merge(self: &Arc<Self>, late: Option<&Late>, p: IdParams) -> ApiResult<SummaryReply> {
        let (wt, project_dir) = {
            let mut st = self.lock();
            let t = st.thread(&p.id)?;
            let wt = t.rec.shell.worktree.clone().ok_or_else(|| conflict("the thread has no worktree"))?;
            let pid = t.rec.shell.project_id.clone().ok_or_else(|| conflict("no project"))?;
            if Self::worktree_shared(&st, &p.id, &wt.path) {
                return Err(conflict("another thread works in this worktree"));
            }
            let dir = self.project_folder(&st, &pid)?;
            self.begin_git_op(&mut st, &p.id)?;
            (wt, dir)
        };
        let r = self.merge_inner(late, &p.id, &wt, &project_dir).await;
        self.hold_late(late);
        self.end_git_op(&p.id).await;
        let pid = self.lock().threads.get(&p.id).and_then(|t| t.rec.shell.project_id.clone());
        self.git_changed(pid).await;
        r
    }

    async fn merge_inner(
        self: &Arc<Self>,
        late: Option<&Late>,
        tid: &str,
        wt: &Worktree,
        project_dir: &Path,
    ) -> ApiResult<SummaryReply> {
        let wt_path = PathBuf::from(&wt.path);
        if let Some(op) = checkpoint::in_progress(&wt_path).await {
            return Err(conflict(format!("a {op} is in progress in the worktree")));
        }
        if let Some(op) = checkpoint::in_progress(project_dir).await {
            return Err(conflict(format!("a {op} is in progress in the project's checkout")));
        }
        // Everything the worktree has, committed or not, as one commit on top of its HEAD: no branch moves.
        let snap = checkpoint::snapshot(&wt_path, &self.home.join("tmp"), "merge")
            .await
            .map_err(conflict)?
            .ok_or_else(|| conflict("the worktree is not a repository"))?;
        let check = exec(
            project_dir,
            &["merge-tree", "--write-tree", "--name-only", "--no-messages", "HEAD", &snap],
            &[],
            None,
        )
        .await;
        if let Err(said) = check {
            // Exit 1 with the conflicted files after the tree's id; anything else is git's own refusal.
            let lines: Vec<&str> = said.lines().collect();
            let files: Vec<&str> = lines.iter().skip(1).copied().filter(|l| !l.trim().is_empty()).collect();
            if lines.first().is_some_and(|l| l.len() >= 40 && l.chars().all(|c| c.is_ascii_hexdigit()))
                && !files.is_empty()
            {
                return Err(conflict(format!("conflicts in {}", files.join(", "))));
            }
            return Err(conflict(said));
        }
        exec(project_dir, &["merge", "--squash", &snap], &[("GIT_EDITOR", OsStr::new(":"))], None)
            .await
            .map_err(conflict)?;
        let stat = exec(project_dir, &["diff", "--cached", "--stat"], &[], None).await.unwrap_or_default();
        let summary = String::from_utf8_lossy(&stat).lines().last().map(|l| l.trim().to_string()).unwrap_or_default();
        let secs = now_ms() / 1000;
        let keep = format!("refs/lumen/merged/{tid}/{secs}");
        let _ = exec(project_dir, &["update-ref", &keep, &snap], &[], None).await;
        prune_merged(project_dir, secs).await;
        let path_s = wt.path.clone();
        exec(project_dir, &["worktree", "remove", "--force", &path_s], &[], None).await.map_err(conflict)?;
        let _ = exec(project_dir, &["branch", "-D", &wt.branch], &[], None).await;
        let branch = crate::git::branch(project_dir).await;
        self.hold_late(late);
        let mut st = self.lock();
        if let Some(t) = st.threads.get_mut(tid) {
            t.rec.shell.worktree = None;
            t.rec.shell.ahead = None;
            t.rec.shell.branch = branch;
            t.rec.worktree_sub = None;
            t.rec.worktree_commit = None;
            t.rec.session = None;
            t.rec.brief = t.rec.next_ord > 0;
            let notice = NoticeEntry {
                detail: Some(wt.branch.clone()),
                ..NoticeEntry::new(new_id("e"), now_ms(), Notice::Merged)
            };
            st.add_entry(tid, Entry::Notice(notice));
            st.emit_shell(&self.store, tid, true);
        }
        Ok(SummaryReply { summary: if summary.is_empty() { "nothing to merge".into() } else { summary } })
    }

    pub(crate) async fn thread_discard(self: &Arc<Self>, late: Option<&Late>, p: IdParams) -> ApiResult<()> {
        {
            let mut st = self.lock();
            let t = st.thread(&p.id)?;
            if t.rec.shell.worktree.is_none() {
                return Err(conflict("the thread has no worktree"));
            }
        }
        self.stop_thread(&p.id, true)?;
        let (wt, project_dir) = {
            let mut st = self.lock();
            let t = st.thread(&p.id)?;
            let wt = t.rec.shell.worktree.clone().ok_or_else(|| conflict("the thread has no worktree"))?;
            let pid = t.rec.shell.project_id.clone().ok_or_else(|| conflict("no project"))?;
            if Self::worktree_shared(&st, &p.id, &wt.path) {
                return Err(conflict("another thread works in this worktree"));
            }
            let dir = self.project_folder(&st, &pid)?;
            st.thread(&p.id)?.busy = true;
            (wt, dir)
        };
        let r = async {
            let wt_path = PathBuf::from(&wt.path);
            if wt_path.is_dir() {
                // Commits on no branch at all, which nothing showed: then it stays.
                let n = exec(&wt_path, &["rev-list", "--count", "HEAD", "--not", "--branches", "--remotes"], &[], None)
                    .await
                    .map(|o| trim_line(&o))
                    .unwrap_or_else(|e| e);
                if n != "0" {
                    return Err(conflict(format!(
                        "the worktree has commits on no branch ({n}); nothing was discarded"
                    )));
                }
            }
            let _ = exec(&project_dir, &["worktree", "remove", "--force", &wt.path], &[], None).await;
            let _ = exec(&project_dir, &["worktree", "prune"], &[], None).await;
            let _ = exec(&project_dir, &["branch", "-D", &wt.branch], &[], None).await;
            let branch = crate::git::branch(&project_dir).await;
            self.hold_late(late);
            let mut st = self.lock();
            if let Some(t) = st.threads.get_mut(&p.id) {
                t.rec.shell.worktree = None;
                t.rec.shell.ahead = None;
                t.rec.shell.branch = branch;
                t.rec.worktree_sub = None;
                t.rec.worktree_commit = None;
                t.rec.session = None;
                t.rec.brief = t.rec.next_ord > 0;
                let notice = NoticeEntry {
                    detail: Some(wt.branch.clone()),
                    ..NoticeEntry::new(new_id("e"), now_ms(), Notice::Discarded)
                };
                st.add_entry(&p.id, Entry::Notice(notice));
                st.emit_shell(&self.store, &p.id, true);
            }
            Ok(())
        }
        .await;
        self.hold_late(late);
        self.end_git_op(&p.id).await;
        r
    }

    // -----------------------------------------------------------------------------------------
    // Commits, pushes, pulls

    pub(crate) async fn git_commit(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: GitCommitParams,
    ) -> ApiResult<GitCommitReply> {
        if p.message.trim().is_empty() {
            return Err(ApiError::bad("the message is empty"));
        }
        let paths: Vec<String> = match &p.paths {
            Some(v) if v.is_empty() => return Err(ApiError::bad("no paths")),
            Some(v) => {
                for x in v {
                    if x.is_empty()
                        || x.starts_with('-')
                        || Path::new(x).is_absolute()
                        || x.split(['/', '\\']).any(|c| c == "..")
                    {
                        return Err(ApiError::bad(format!("not a path in the folder: {x}")));
                    }
                }
                v.clone()
            }
            None => vec![".".to_string()],
        };
        if p.staged && p.paths.is_some() {
            return Err(ApiError::bad("staged is not with paths"));
        }
        let folder = self.begin_git_op(&mut self.lock(), &p.thread_id)?;
        let r = async {
            if p.staged {
                // Commit Staged (review-stage): the index as it is, nothing added.
                crate::review_git::staged_inside(&folder).await?;
                exec(&folder, &["commit", "-q", "-m", p.message.as_str()], &[("GIT_EDITOR", OsStr::new(":"))], None)
                    .await
                    .map_err(conflict)?;
            } else {
                let mut add = vec!["add", "-A", "--"];
                add.extend(paths.iter().map(String::as_str));
                exec(&folder, &add, &[], None).await.map_err(conflict)?;
                let mut commit = vec!["commit", "-q", "-m", p.message.as_str(), "--"];
                commit.extend(paths.iter().map(String::as_str));
                exec(&folder, &commit, &[("GIT_EDITOR", OsStr::new(":"))], None).await.map_err(conflict)?;
            }
            let out = exec(&folder, &["log", "-1", COMMIT_FORMAT], &[], None).await.map_err(conflict)?;
            read_commits(&out).into_iter().next().ok_or_else(|| conflict("the commit could not be read"))
        }
        .await;
        self.hold_late(late);
        if let Ok(c) = &r {
            let notice = NoticeEntry {
                detail: Some(c.short.clone()),
                ..NoticeEntry::new(new_id("e"), now_ms(), Notice::Committed)
            };
            self.lock().add_entry(&p.thread_id, Entry::Notice(notice));
        }
        self.end_git_op(&p.thread_id).await;
        self.recount_ahead(&p.thread_id).await;
        let pid = self.lock().threads.get(&p.thread_id).and_then(|t| t.rec.shell.project_id.clone());
        self.git_changed(pid).await;
        Ok(GitCommitReply { commit: r? })
    }

    /// Pushes the thread's branch with its upstream set, never forced. The branch pushed.
    async fn push_branch(&self, folder: &Path) -> ApiResult<String> {
        let branch = current_branch(folder).await.ok_or_else(|| conflict("no branch is checked out"))?;
        let remote =
            remote_name(folder, Some(&branch)).await.ok_or_else(|| conflict("the repository has no remote"))?;
        // Round 15: Lumen's own GitHub sign-in for this one push, never a git setting or credential kept.
        let env = self.git_push_env().await;
        let env: Vec<(&str, &OsStr)> = env.iter().map(|(k, v)| (k.as_str(), v.as_os_str())).collect();
        exec(folder, &["push", "-u", &remote, &branch], &env, None).await.map_err(conflict)?;
        Ok(branch)
    }

    pub(crate) async fn git_push(self: &Arc<Self>, late: Option<&Late>, p: ThreadIdParams) -> ApiResult<()> {
        let folder = {
            let mut st = self.lock();
            st.thread(&p.thread_id)?;
            self.thread_folder(&st, &p.thread_id)
        };
        let branch = self.push_branch(&folder).await?;
        self.hold_late(late);
        let pid = {
            let mut st = self.lock();
            let notice =
                NoticeEntry { detail: Some(branch), ..NoticeEntry::new(new_id("e"), now_ms(), Notice::Pushed) };
            st.add_entry(&p.thread_id, Entry::Notice(notice));
            st.threads.get(&p.thread_id).and_then(|t| t.rec.shell.project_id.clone())
        };
        self.git_changed(pid).await;
        Ok(())
    }

    pub(crate) async fn git_pull(self: &Arc<Self>, late: Option<&Late>, p: ProjectIdParams) -> ApiResult<()> {
        let folder = {
            let st = self.lock();
            let folder = self.project_folder(&st, &p.project_id)?;
            let place = checkpoint::place_of(&folder);
            let working = st.threads.iter().any(|(id, t)| {
                (t.run.is_some() || t.busy) && checkpoint::place_of(&self.thread_folder(&st, id)) == place
            });
            if working || st.linked_busy(&folder) {
                return Err(conflict("a thread is working in this folder"));
            }
            folder
        };
        exec(&folder, &["pull", "--ff-only", "--no-rebase"], &[("GIT_EDITOR", OsStr::new(":"))], None)
            .await
            .map_err(conflict)?;
        self.hold_late(late);
        let mut tids = Vec::new();
        {
            let st = self.lock();
            let place = checkpoint::place_of(&folder);
            for id in st.threads.keys() {
                if checkpoint::place_of(&self.thread_folder(&st, id)) == place {
                    tids.push(id.clone());
                }
            }
        }
        for t in tids {
            let change = crate::git::change_count(&folder).await;
            let mut st = self.lock();
            self.set_change(&mut st, &t, change);
        }
        self.git_changed(Some(p.project_id)).await;
        Ok(())
    }

    /// A commit message proposed from the thread's changes by its agent, in a side run that changes nothing.
    pub(crate) async fn git_message(&self, p: ThreadIdParams) -> ApiResult<GitMessageReply> {
        let (folder, agent) = {
            let mut st = self.lock();
            let folder = self.thread_folder(&st, &p.thread_id);
            (folder, st.thread(&p.thread_id)?.rec.shell.agent_id.clone())
        };
        let stat = exec(&folder, &["diff", "HEAD", "--stat", "--", "."], &[], None).await.unwrap_or_default();
        let mut diff = exec(&folder, &["diff", "HEAD", "--", "."], &[], None).await.unwrap_or_default();
        diff.truncate(MESSAGE_DIFF);
        let new = exec(&folder, &["ls-files", "--others", "--exclude-standard", "--", "."], &[], None)
            .await
            .unwrap_or_default();
        if stat.is_empty() && new.is_empty() {
            return Err(conflict("nothing has changed"));
        }
        let prompt = format!(
            "Write a git commit message for the changes below. The first line is a summary of at most 72 characters \
             in the imperative mood; then, if it helps, a blank line and a short body. Output only the message.\n\n{}\n{}\n{}",
            String::from_utf8_lossy(&stat),
            if new.is_empty() { String::new() } else { format!("New files:\n{}", String::from_utf8_lossy(&new)) },
            String::from_utf8_lossy(&diff),
        );
        let message = crate::utility::commit(self, &agent, &prompt).await?;
        Ok(GitMessageReply { message })
    }

    // -----------------------------------------------------------------------------------------
    // Pull requests

    async fn gh(&self) -> ApiResult<PathBuf> {
        match self.gh_state().await {
            GhState::Ready => {
                self.search.find("gh").ok_or_else(|| ApiError::new(ErrorCode::Unavailable, "gh is missing"))
            }
            GhState::SignedOut => Err(ApiError::new(ErrorCode::Unavailable, "gh is not signed in")),
            _ => Err(ApiError::new(ErrorCode::Unavailable, "gh is not installed")),
        }
    }

    pub(crate) async fn pr_create(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: PrCreateParams,
    ) -> ApiResult<PrCreateReply> {
        if p.title.trim().is_empty() {
            return Err(ApiError::bad("the title is empty"));
        }
        if let Some(b) = &p.base {
            plain_ref(b)?;
        }
        let folder = {
            let mut st = self.lock();
            st.thread(&p.thread_id)?;
            self.thread_folder(&st, &p.thread_id)
        };
        let gh = self.gh().await?;
        let state = read_state(&folder, GhState::Ready).await;
        let branch = state.branch.clone().ok_or_else(|| conflict("no branch is checked out"))?;
        if state.upstream.is_none() || state.ahead > 0 {
            self.push_branch(&folder).await?;
        }
        let mut args: Vec<String> =
            ["pr", "create", "--title", p.title.trim(), "--body-file", "-", "--head", branch.as_str()]
                .map(String::from)
                .to_vec();
        if let Some(b) = &p.base {
            args.extend(["--base".into(), b.clone()]);
        }
        if p.draft == Some(true) {
            args.push("--draft".into());
        }
        let env = self.gh_env().await;
        let (code, out, err) = program_with(&gh, &args, &folder, Some(p.body.clone()), Duration::from_secs(120), &env)
            .await
            .map_err(conflict)?;
        if code != 0 {
            if self.gh_refused(&err).await {
                return Err(ApiError::new(ErrorCode::Unavailable, "gh is not signed in"));
            }
            return Err(conflict(cap_chars(err.trim(), 4000)));
        }
        let url = out
            .lines()
            .rev()
            .find(|l| l.contains("/pull/"))
            .map(|l| l.trim().to_string())
            .ok_or_else(|| conflict(out.trim().to_string()))?;
        let number = pr_number(&url).ok_or_else(|| conflict(format!("no pull request number in {url}")))?;
        let pr = PullRequest {
            number,
            url,
            state: if p.draft == Some(true) { PrState::Draft } else { PrState::Open },
            checks: PrChecks::None,
        };
        self.hold_late(late);
        let mut st = self.lock();
        if let Some(t) = st.threads.get_mut(&p.thread_id) {
            t.rec.shell.pr = Some(pr.clone());
            let notice = NoticeEntry {
                detail: Some(number.to_string()),
                ..NoticeEntry::new(new_id("e"), now_ms(), Notice::PrOpened)
            };
            st.add_entry(&p.thread_id, Entry::Notice(notice));
            st.emit_shell(&self.store, &p.thread_id, true);
        }
        Ok(PrCreateReply { pr })
    }

    pub(crate) async fn pr_refresh(self: &Arc<Self>, late: Option<&Late>, p: ThreadIdParams) -> ApiResult<()> {
        // GITHUB.md: a thread that watches a pull request it did not open: a look of the watch.
        let watch_only = self
            .lock()
            .threads
            .get(&p.thread_id)
            .is_some_and(|t| t.rec.shell.pr.is_none() && t.rec.shell.pr_watch.is_some());
        if watch_only {
            self.watch_look(&p.thread_id).await;
            return Ok(());
        }
        let (folder, number) = {
            let mut st = self.lock();
            let folder = self.thread_folder(&st, &p.thread_id);
            let t = st.thread(&p.thread_id)?;
            (
                folder,
                t.rec
                    .shell
                    .pr
                    .as_ref()
                    .map(|x| x.number)
                    .ok_or_else(|| ApiError::not_found("the thread has no pull request"))?,
            )
        };
        let gh = self.gh().await?;
        let args: Vec<String> =
            ["pr", "view", &number.to_string(), "--json", "number,url,state,isDraft,statusCheckRollup"]
                .map(String::from)
                .to_vec();
        let env = self.gh_env().await;
        let (code, out, err) =
            program_with(&gh, &args, &folder, None, Duration::from_secs(60), &env).await.map_err(conflict)?;
        if code != 0 {
            if self.gh_refused(&err).await {
                return Err(ApiError::new(ErrorCode::Unavailable, "gh is not signed in"));
            }
            return Err(conflict(cap_chars(err.trim(), 4000)));
        }
        let v: Value =
            serde_json::from_str(out.trim()).map_err(|e| conflict(format!("gh said something else: {e}")))?;
        let pr = pr_of(&v).ok_or_else(|| conflict("gh said something else"))?;
        self.hold_late(late);
        let watched = {
            let mut st = self.lock();
            if let Some(t) = st.threads.get_mut(&p.thread_id)
                && t.rec.shell.pr.as_ref() != Some(&pr)
            {
                let merged = pr.state == PrState::Merged && t.rec.shell.pr.as_ref().is_some_and(|old| {
                    old.state != PrState::Merged && old.number == pr.number && old.url == pr.url
                });
                t.rec.shell.pr = Some(pr);
                if merged {
                    self.complete_merged(&mut st, &p.thread_id);
                }
                st.emit_shell(&self.store, &p.thread_id, true);
            }
            st.threads.get(&p.thread_id).is_some_and(|t| t.rec.shell.pr_watch.is_some())
        };
        // GITHUB.md: Check again on a watched pull request is a look of the watch too.
        if watched {
            self.watch_look(&p.thread_id).await;
        }
        Ok(())
    }
}

/// Lets go of merged work older than 30 days, by the time in its ref's name.
async fn prune_merged(folder: &Path, now_secs: i64) {
    let Ok(out) = exec(folder, &["for-each-ref", "--format=%(refname)", "refs/lumen/merged/"], &[], None).await else {
        return;
    };
    let old: String = String::from_utf8_lossy(&out)
        .lines()
        .filter(|r| {
            r.rsplit('/').next().and_then(|s| s.parse::<i64>().ok()).is_some_and(|t| now_secs - t > MERGED_KEPT_SECS)
        })
        .map(|r| format!("delete {r}\n"))
        .collect();
    if !old.is_empty() {
        let _ = exec(folder, &["update-ref", "--stdin"], &[], Some(old.into_bytes())).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_and_refs() {
        let b = branch_for("Fix the flaky upload test, please!");
        assert!(
            b.starts_with("lumen/fix-the-flaky-upload-") && b.len() == "lumen/fix-the-flaky-upload-".len() + 5,
            "{b}"
        );
        assert!(branch_for("???").starts_with("lumen/thread-"));
        assert!(plain_ref("main").is_ok() && plain_ref("origin/main").is_ok());
        assert!(plain_ref("--upload-pack=x").is_err() && plain_ref("a..b").is_err() && plain_ref("a b").is_err());
        assert_eq!(pr_number("https://github.com/x/y/pull/412"), Some(412));
    }

    #[test]
    fn pull_request_states() {
        let v = json!({"number": 7, "url": "u", "state": "OPEN", "isDraft": false, "statusCheckRollup": [
            {"__typename": "CheckRun", "status": "COMPLETED", "conclusion": "SUCCESS"},
            {"__typename": "StatusContext", "state": "PENDING"}]});
        let p = pr_of(&v).unwrap();
        assert_eq!((p.state, p.checks), (PrState::Open, PrChecks::Pending));
        let v = json!({"number": 7, "url": "u", "state": "MERGED", "statusCheckRollup": [{"status": "COMPLETED", "conclusion": "FAILURE"}]});
        let p = pr_of(&v).unwrap();
        assert_eq!((p.state, p.checks), (PrState::Merged, PrChecks::Failing));
        assert_eq!(checks_of(&json!([])), PrChecks::None);
        assert_eq!(checks_of(&json!([{"status": "COMPLETED", "conclusion": "SKIPPED"}])), PrChecks::Passing);
        assert_eq!(
            pr_of(&json!({"number": 1, "url": "u", "state": "OPEN", "isDraft": true})).unwrap().state,
            PrState::Draft
        );
    }
}
