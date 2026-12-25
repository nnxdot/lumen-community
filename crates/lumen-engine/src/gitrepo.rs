//! A checkout's branches, stashes, history and merge conflicts (docs/GITHUB.md; the existing Lumen's Repository
//! sheet, Commits and Conflicts).
//!
//! Every method names its place (a thread: its checkout, the worktree it has or its project's folder; or a project:
//! its folder) and every git command runs there and nowhere else. A file is written only inside that folder, followed
//! through links, as the existing Lumen's rule that a checkpoint is only ever restored into the checkout it was taken
//! in (a Restore in a fork once wrote into the main project folder). Nothing that changes the files runs while a
//! thread works in that folder.

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::Arc,
};

use lumen_proto::*;

use crate::{
    checkpoint::place_of,
    engine::{ApiError, ApiResult, Engine, State},
    git::{exec, line_text, split_z, trim_line},
    util::{new_id, now_ms},
};

const BRANCHES_MOST: usize = 300;
const COUNTED_MOST: usize = 60;
const HISTORY_MOST: u32 = 500;
const FILES_MOST: usize = 300;
const DIFF_LINES_MOST: usize = 3000;
const CONFLICT_FILES_MOST: usize = 200;
const CONFLICT_BYTES_MOST: u64 = 1024 * 1024;
const STASH_FILES_MOST: usize = 50;
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

fn conflict(e: impl Into<String>) -> ApiError {
    ApiError::conflict(e)
}

/// A branch or commit as a person names one: letters, digits and `_ . / @ + - ~ ^`, not starting with `-`, no `..`.
pub(crate) fn plain_rev(r: &str) -> ApiResult<()> {
    let ok = !r.is_empty()
        && r.len() <= 250
        && !r.starts_with('-')
        && !r.contains("..")
        && r.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '/' | '@' | '+' | '-' | '~' | '^'));
    if ok { Ok(()) } else { Err(ApiError::bad(format!("not a branch or commit: {r}"))) }
}

fn same_place(a: &str, b: &str) -> bool {
    if cfg!(any(windows, target_os = "macos")) { a.eq_ignore_ascii_case(b) } else { a == b }
}

/// Where a method works, read from its place.
pub(crate) struct Here {
    pub folder: PathBuf,
    pub thread_id: Option<Id>,
    pub project_id: Option<Id>,
    /// The thread works in a worktree of its own.
    pub worktree: bool,
}

/// One file's diff read from a unified diff: the lines of the file named `path` (or, renamed, `from`).
pub(crate) fn diff_of(text: &str, path: &str) -> (Vec<DiffLine>, u32) {
    let mut out = Vec::new();
    let mut total = 0u32;
    let mut on = false;
    let mut in_hunks = false;
    let (mut old, mut new) = (0u32, 0u32);
    for raw in text.split_inclusive('\n') {
        let b = raw.as_bytes();
        if let Some(rest) = raw.strip_prefix("diff --git ") {
            // "a/x b/x": the new name is after " b/".
            let name = rest.trim_end().rsplit_once(" b/").map(|(_, n)| n).unwrap_or("");
            let name = name.trim_matches('"');
            on = name == path;
            in_hunks = false;
            continue;
        }
        if !on {
            continue;
        }
        let mut take = |l: DiffLine| {
            total += 1;
            if out.len() < DIFF_LINES_MOST {
                out.push(l);
            }
        };
        if raw.starts_with("@@") {
            in_hunks = true;
            let text = line_text(b);
            if let Some((o, n)) = crate::git::hunk_starts(&text) {
                old = o;
                new = n;
            }
            take(DiffLine { kind: DiffKind::Hunk, old: None, new: None, text });
            continue;
        }
        if !in_hunks {
            continue;
        }
        match b.first() {
            Some(b' ') => {
                take(DiffLine { kind: DiffKind::Context, old: Some(old), new: Some(new), text: line_text(&b[1..]) });
                old += 1;
                new += 1;
            }
            Some(b'-') => {
                take(DiffLine { kind: DiffKind::Del, old: Some(old), new: None, text: line_text(&b[1..]) });
                old += 1;
            }
            Some(b'+') => {
                take(DiffLine { kind: DiffKind::Add, old: None, new: Some(new), text: line_text(&b[1..]) });
                new += 1;
            }
            _ => {}
        }
    }
    (out, total)
}

/// A conflicted file's text read into its parts. `None` when its markers do not pair up.
pub(crate) fn parts_of(text: &str) -> Option<Vec<ConflictPart>> {
    #[derive(PartialEq)]
    enum In {
        Same,
        Ours,
        Base,
        Theirs,
    }
    let mut parts = Vec::new();
    let mut same: Vec<String> = Vec::new();
    let (mut ours, mut base, mut theirs): (Vec<String>, Option<Vec<String>>, Vec<String>) = (vec![], None, vec![]);
    let mut at = In::Same;
    let body = text.strip_suffix('\n').unwrap_or(text);
    if body.is_empty() {
        return Some(vec![]);
    }
    for line in body.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let mark = |m: &str| line == m.trim_end() || line.starts_with(m);
        match at {
            In::Same if mark("<<<<<<< ") => {
                if !same.is_empty() {
                    parts.push(ConflictPart { same: Some(std::mem::take(&mut same)), ours: None, theirs: None, base: None });
                }
                at = In::Ours;
            }
            In::Same => same.push(line.to_string()),
            In::Ours if mark("||||||| ") => {
                base = Some(vec![]);
                at = In::Base;
            }
            In::Ours | In::Base if line == "=======" => at = In::Theirs,
            In::Ours => ours.push(line.to_string()),
            In::Base => base.get_or_insert_with(Vec::new).push(line.to_string()),
            In::Theirs if mark(">>>>>>> ") => {
                parts.push(ConflictPart {
                    same: None,
                    ours: Some(std::mem::take(&mut ours)),
                    theirs: Some(std::mem::take(&mut theirs)),
                    base: base.take(),
                });
                at = In::Same;
            }
            In::Theirs => theirs.push(line.to_string()),
        }
    }
    if at != In::Same {
        return None;
    }
    if !same.is_empty() {
        parts.push(ConflictPart { same: Some(same), ours: None, theirs: None, base: None });
    }
    Some(parts)
}

/// The file written from its parts with one pick per conflict, in the file's own line ends.
pub(crate) fn resolved(text: &str, picks: &[ConflictPick]) -> ApiResult<String> {
    let parts = parts_of(text).ok_or_else(|| conflict("the file's conflict markers do not pair up"))?;
    let n = parts.iter().filter(|p| p.same.is_none()).count();
    if picks.len() != n {
        return Err(ApiError::bad(format!("the file has {n} conflicts and {} picks were given", picks.len())));
    }
    let crlf = text.contains("\r\n");
    let mut lines: Vec<String> = Vec::new();
    let mut i = 0;
    for p in parts {
        if let Some(s) = p.same {
            lines.extend(s);
            continue;
        }
        let pick = picks[i];
        i += 1;
        let (ours, theirs) = (p.ours.unwrap_or_default(), p.theirs.unwrap_or_default());
        match pick {
            ConflictPick::Ours => lines.extend(ours),
            ConflictPick::Theirs => lines.extend(theirs),
            ConflictPick::Both => {
                lines.extend(ours);
                lines.extend(theirs);
            }
            ConflictPick::Base => {
                lines.extend(p.base.ok_or_else(|| ApiError::bad("this conflict was written without what both started from"))?)
            }
            ConflictPick::Unknown => return Err(ApiError::bad("an unknown pick")),
        }
    }
    let end = if crlf { "\r\n" } else { "\n" };
    let mut out = lines.join(end);
    if text.ends_with('\n') && !lines.is_empty() {
        out.push_str(end);
    }
    Ok(out)
}

/// `git log` lines with parents and refs.
const GRAPH_FORMAT: &str = "--format=%H%x1f%h%x1f%s%x1f%at%x1f%an%x1f%P%x1f%D%x1e";

fn read_graph(out: &[u8]) -> Vec<GraphCommit> {
    String::from_utf8_lossy(out)
        .split('\x1e')
        .filter_map(|rec| {
            let rec = rec.trim_start_matches(['\n', '\r']);
            let f: Vec<&str> = rec.split('\x1f').collect();
            (f.len() == 7).then(|| GraphCommit {
                id: f[0].to_string(),
                short: f[1].to_string(),
                subject: f[2].to_string(),
                at: f[3].trim().parse::<i64>().unwrap_or(0) * 1000,
                author: f[4].to_string(),
                parents: f[5].split_whitespace().map(str::to_string).collect(),
                refs: f[6]
                    .trim()
                    .split(", ")
                    .filter(|r| !r.is_empty() && !r.starts_with("refs/lumen/") && *r != "refs/stash")
                    .map(str::to_string)
                    .collect(),
            })
        })
        .collect()
}

/// `--name-status -z` and `--numstat -z` read together.
fn read_files(ns: &[u8], num: &[u8]) -> Vec<CommitFile> {
    let mut files = Vec::new();
    let parts = split_z(ns);
    let mut i = 0;
    while i < parts.len() {
        let st = parts[i].as_str();
        i += 1;
        let (status, from) = match st.chars().next() {
            Some('A') => (FileStatus::Added, None),
            Some('D') => (FileStatus::Deleted, None),
            Some('R') | Some('C') => {
                let f = parts.get(i).cloned();
                i += 1;
                (if st.starts_with('R') { FileStatus::Renamed } else { FileStatus::Added }, f)
            }
            _ => (FileStatus::Modified, None),
        };
        let Some(path) = parts.get(i).cloned() else { break };
        i += 1;
        files.push(CommitFile { path, from, status, add: 0, del: 0, binary: false });
    }
    // numstat -z: "add\tdel\tpath\0", or "add\tdel\t\0from\0to\0" for a rename.
    let nparts: Vec<String> = split_z(num);
    let mut j = 0;
    let mut k = 0;
    while j < nparts.len() && k < files.len() {
        let rec = &nparts[j];
        j += 1;
        let f: Vec<&str> = rec.splitn(3, '\t').collect();
        if f.len() < 3 {
            continue;
        }
        if f[2].is_empty() {
            j += 2;
        }
        let file = &mut files[k];
        k += 1;
        if f[0] == "-" {
            file.binary = true;
        } else {
            file.add = f[0].parse().unwrap_or(0);
            file.del = f[1].parse().unwrap_or(0);
        }
    }
    files
}

impl Engine {
    /// The folder a place names, and what it is.
    pub(crate) fn here(&self, p: &GitPlace) -> ApiResult<Here> {
        let mut st = self.lock();
        match (&p.thread_id, &p.project_id) {
            (Some(t), _) => {
                let folder = self.thread_folder(&st, t);
                let th = st.thread(t)?;
                let worktree = th.rec.shell.worktree.is_some();
                let project_id = th.rec.shell.project_id.clone();
                Ok(Here { folder, thread_id: Some(t.clone()), project_id, worktree })
            }
            (None, Some(pid)) => {
                let folder = st
                    .projects
                    .get(pid)
                    .map(|p| PathBuf::from(&p.path))
                    .ok_or_else(|| ApiError::not_found("no such project"))?;
                Ok(Here { folder, thread_id: None, project_id: Some(pid.clone()), worktree: false })
            }
            _ => Err(ApiError::bad("a thread or a project")),
        }
    }

    /// Whether a thread works (or a git operation runs) in this folder now.
    fn working_in(&self, st: &State, folder: &Path) -> bool {
        let place = place_of(folder);
        st.linked_busy(folder) || st.threads.iter().any(|(id, t)| {
            (t.run.is_some() || t.busy) && same_place(&place_of(&self.thread_folder(st, id)), &place)
        })
    }

    /// A change to a place's files may start: refused while a thread works in its folder.
    fn may_change(&self, h: &Here) -> ApiResult<()> {
        if self.working_in(&self.lock(), &h.folder) {
            return Err(conflict("a thread is working in this folder; stop it or wait for it first"));
        }
        Ok(())
    }

    /// After a place's files changed: every thread in that folder counts its changes again and hears it, and the
    /// lists hear the project's git state.
    async fn place_changed(&self, h: &Here) {
        let tids: Vec<Id> = {
            let st = self.lock();
            let place = place_of(&h.folder);
            st.threads
                .keys()
                .filter(|id| same_place(&place_of(&self.thread_folder(&st, id)), &place))
                .cloned()
                .collect()
        };
        for t in tids {
            let change = crate::git::change_count(&h.folder).await;
            let mut st = self.lock();
            self.set_change(&mut st, &t, change);
            st.emit(Event::Review(ReviewEvent { thread_id: t.clone() }));
        }
        self.git_changed(h.project_id.clone()).await;
    }

    fn notice_here(&self, h: &Here, notice: Notice, detail: String) {
        if let Some(t) = &h.thread_id {
            let n = NoticeEntry { detail: Some(detail), ..NoticeEntry::new(new_id("e"), now_ms(), notice) };
            self.lock().add_entry(t, Entry::Notice(n));
        }
    }

    // -----------------------------------------------------------------------------------------
    // Branches

    pub(crate) async fn git_branch_list(self: &Arc<Self>, p: GitPlace, current_only: bool) -> ApiResult<BranchListReply> {
        let scan = self.read_branches(p, current_only);
        tokio::pin!(scan);
        match tokio::time::timeout(crate::server::line_limit(), &mut scan).await {
            Ok(reply) => reply,
            Err(_) => {
                self.live_issue(crate::setup::health::LiveIssue::BranchScan);
                scan.await
            }
        }
    }

    async fn read_branches(&self, p: GitPlace, current_only: bool) -> ApiResult<BranchListReply> {
        let h = self.here(&p)?;
        let f = &h.folder;
        exec(f, &["rev-parse", "--is-inside-work-tree"], &[], None).await.map_err(conflict)?;
        // New Thread only needs the checked-out branch and dirty count. Never walk
        // unrelated upstream histories or compare every local branch on that timer.
        let mut args = vec![
            "for-each-ref",
            "--format=%(refname)%1f%(HEAD)%1f%(committerdate:unix)%1f%(contents:subject)%1f%(upstream:short)%1f%(upstream:track)",
        ];
        let out = if current_only {
            match exec(f, &["symbolic-ref", "-q", "HEAD"], &[], None).await {
                Ok(name) => {
                    let head = trim_line(&name);
                    args.push(&head);
                    exec(f, &args, &[], None).await.map_err(conflict)?
                }
                Err(_) => Vec::new(), // detached HEAD
            }
        } else {
            args.extend(["refs/heads", "refs/remotes"]);
            exec(f, &args, &[], None).await.map_err(conflict)?
        };
        let default = if current_only { None } else { default_branch(f).await };
        let worktrees: Vec<(String, Id)> = {
            let st = self.lock();
            st.threads
                .values()
                .filter_map(|t| t.rec.shell.worktree.as_ref().map(|w| (w.branch.clone(), t.rec.shell.id.clone())))
                .collect()
        };
        let mut branches: Vec<BranchInfo> = String::from_utf8_lossy(&out)
            .lines()
            .filter_map(|l| {
                let f: Vec<&str> = l.split('\x1f').collect();
                if f.len() != 6 || (current_only && f[1] != "*") {
                    return None;
                }
                let (name, remote) = if let Some(n) = f[0].strip_prefix("refs/heads/") {
                    (n, false)
                } else {
                    (f[0].strip_prefix("refs/remotes/")?, true)
                };
                if remote && (name.ends_with("/HEAD") || !name.contains('/')) {
                    return None;
                }
                let track = f[5];
                let num = |key: &str| {
                    track
                        .split([',', '[', ']'])
                        .map(str::trim)
                        .find_map(|x| x.strip_prefix(key).and_then(|n| n.trim().parse::<u32>().ok()))
                        .unwrap_or(0)
                };
                let upstream = (!f[4].is_empty()).then(|| f[4].to_string());
                let thread_id =
                    (!remote).then(|| worktrees.iter().find(|w| w.0 == name).map(|w| w.1.clone())).flatten();
                Some(BranchInfo {
                    name: name.to_string(),
                    current: f[1] == "*",
                    remote,
                    at: f[2].parse::<i64>().unwrap_or(0) * 1000,
                    subject: f[3].to_string(),
                    gone: track.contains("gone"),
                    against: upstream.clone().filter(|_| !track.contains("gone")),
                    upstream,
                    ahead: num("ahead"),
                    behind: num("behind"),
                    thread_id,
                })
            })
            .collect();
        branches.sort_by(|a, b| b.current.cmp(&a.current).then(a.remote.cmp(&b.remote)).then(b.at.cmp(&a.at)));
        branches.truncate(BRANCHES_MOST);
        // A local branch with no upstream is measured against the default branch.
        if let Some(d) = &default {
            let mut counted = 0;
            for b in branches.iter_mut().filter(|b| !b.remote && b.against.is_none() && &b.name != d) {
                if counted >= COUNTED_MOST {
                    break;
                }
                counted += 1;
                let range = format!("{d}...{}", b.name);
                if let Ok(o) = exec(f, &["rev-list", "--left-right", "--count", &range], &[], None).await {
                    let s = trim_line(&o);
                    let mut it = s.split_whitespace();
                    b.behind = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                    b.ahead = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                    b.against = Some(d.clone());
                }
            }
        }
        let dirty = exec(f, &["status", "--porcelain=v1", "-z", "--", "."], &[], None)
            .await
            .map(|o| count_status(&o))
            .unwrap_or(0);
        Ok(BranchListReply { branches, default, worktree: h.worktree, dirty })
    }

    pub(crate) async fn git_switch(self: &Arc<Self>, p: GitSwitchParams) -> ApiResult<()> {
        plain_rev(&p.branch)?;
        if let Some(f) = &p.from {
            plain_rev(f)?;
        }
        let h = self.here(&p.place)?;
        if h.worktree && !(p.create && p.stay) {
            return Err(conflict("this thread works in a worktree of its own, which stays on its branch"));
        }
        let f = &h.folder;
        if p.create {
            exec(f, &["check-ref-format", "--branch", &p.branch], &[], None)
                .await
                .map_err(|_| ApiError::bad(format!("“{}” cannot be a branch's name", p.branch)))?;
        }
        if !(p.create && p.stay) {
            self.may_change(&h)?;
        }
        let local_exists = |name: String| async move {
            exec(f, &["rev-parse", "--verify", "-q", &format!("refs/heads/{name}")], &[], None).await.is_ok()
        };
        if p.create {
            let mut args: Vec<&str> =
                if p.stay { vec!["branch", p.branch.as_str()] } else { vec!["switch", "-c", p.branch.as_str()] };
            if let Some(from) = &p.from {
                args.push(from.as_str());
            }
            exec(f, &args, &[], None).await.map_err(conflict)?;
        } else if local_exists(p.branch.clone()).await {
            exec(f, &["switch", &p.branch], &[], None).await.map_err(conflict)?;
        } else if exec(f, &["rev-parse", "--verify", "-q", &format!("refs/remotes/{}", p.branch)], &[], None)
            .await
            .is_ok()
        {
            // A remote branch: its local branch, made to follow it where there is none.
            let local = p.branch.split_once('/').map(|x| x.1).unwrap_or(&p.branch).to_string();
            if local_exists(local.clone()).await {
                exec(f, &["switch", &local], &[], None).await.map_err(conflict)?;
            } else {
                exec(f, &["switch", "--track", &p.branch], &[], None).await.map_err(conflict)?;
            }
        } else {
            return Err(ApiError::not_found(format!("no branch {}", p.branch)));
        }
        if !p.stay {
            let now = crate::git::branch(f).await.unwrap_or_default();
            self.notice_here(&h, Notice::Switched, now);
        }
        self.place_changed(&h).await;
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // Stashes

    pub(crate) async fn git_stashes(&self, p: GitPlace) -> ApiResult<StashesReply> {
        let h = self.here(&p)?;
        Ok(StashesReply { stashes: read_stashes(&h.folder).await? })
    }

    pub(crate) async fn git_stash(self: &Arc<Self>, p: GitStashParams) -> ApiResult<StashesReply> {
        let h = self.here(&p.place)?;
        let f = &h.folder;
        let before = read_stashes(f).await?;
        match p.action {
            StashAction::Push => {
                self.may_change(&h)?;
                let msg = p.message.as_deref().map(str::trim).filter(|m| !m.is_empty());
                let mut args = vec!["stash", "push", "--include-untracked"];
                if let Some(m) = msg {
                    args.extend(["-m", m]);
                }
                // Only the place's folder: a project in a subfolder never stashes another folder's work.
                args.extend(["--", "."]);
                exec(f, &args, &[], None).await.map_err(conflict)?;
                let after = read_stashes(f).await?;
                if after.len() == before.len() {
                    return Err(conflict("there is nothing to stash"));
                }
                self.place_changed(&h).await;
                Ok(StashesReply { stashes: after })
            }
            StashAction::Apply | StashAction::Pop | StashAction::Drop => {
                let id = p.id.as_deref().ok_or_else(|| ApiError::bad("which stash"))?;
                let s = before.iter().find(|s| s.id == id).ok_or_else(|| ApiError::not_found("that stash is gone"))?;
                let name = format!("stash@{{{}}}", s.index);
                let verb = match p.action {
                    StashAction::Apply => "apply",
                    StashAction::Pop => "pop",
                    _ => "drop",
                };
                if verb != "drop" {
                    self.may_change(&h)?;
                }
                let r = exec(f, &["stash", verb, "-q", &name], &[], None).await;
                if verb != "drop" {
                    self.place_changed(&h).await;
                }
                r.map_err(conflict)?;
                Ok(StashesReply { stashes: read_stashes(f).await? })
            }
            StashAction::Unknown => Err(ApiError::bad("an unknown action")),
        }
    }

    // -----------------------------------------------------------------------------------------
    // History

    pub(crate) async fn git_history(&self, p: GitHistoryParams) -> ApiResult<GitHistoryReply> {
        if p.limit == 0 || p.limit > HISTORY_MOST {
            return Err(ApiError::bad("limit is 1 to 500"));
        }
        if let Some(r) = &p.rev {
            plain_rev(r)?;
        }
        let h = self.here(&p.place)?;
        if exec(&h.folder, &["rev-parse", "--verify", "-q", "HEAD"], &[], None).await.is_err() && !p.all {
            return Ok(GitHistoryReply { commits: vec![], more: false });
        }
        let n = format!("-n{}", p.limit + 1);
        let skip = format!("--skip={}", p.skip);
        let mut args = vec!["log", "--topo-order", n.as_str(), skip.as_str(), GRAPH_FORMAT];
        if p.all {
            args.extend(["--exclude=refs/lumen/*", "--exclude=refs/stash", "--all"]);
        } else if let Some(r) = &p.rev {
            args.extend([r.as_str(), "--"]);
        }
        let out = exec(&h.folder, &args, &[], None).await.map_err(conflict)?;
        let mut commits = read_graph(&out);
        let more = commits.len() > p.limit as usize;
        commits.truncate(p.limit as usize);
        Ok(GitHistoryReply { commits, more })
    }

    async fn commit_id(&self, f: &Path, id: &str) -> ApiResult<String> {
        plain_rev(id)?;
        let o = exec(f, &["rev-parse", "--verify", "-q", &format!("{id}^{{commit}}")], &[], None)
            .await
            .map_err(|_| ApiError::not_found(format!("no commit {id}")))?;
        Ok(trim_line(&o))
    }

    pub(crate) async fn git_show(&self, p: GitShowParams) -> ApiResult<GitShowReply> {
        let h = self.here(&p.place)?;
        let f = &h.folder;
        let id = self.commit_id(f, &p.id).await?;
        let head = exec(f, &["show", "-s", "--format=%H%x1f%h%x1f%s%x1f%at%x1f%an%x1f%P%x1f%D%x1e%ct%x1e%b", &id], &[], None)
            .await
            .map_err(conflict)?;
        let text = String::from_utf8_lossy(&head).into_owned();
        let mut it = text.splitn(3, '\x1e');
        let first = it.next().unwrap_or_default();
        let commit = read_graph(format!("{first}\x1e").as_bytes())
            .into_iter()
            .next()
            .ok_or_else(|| conflict("the commit could not be read"))?;
        let committed: i64 = it.next().unwrap_or_default().trim().parse::<i64>().unwrap_or(0) * 1000;
        let body = it.next().unwrap_or_default().trim().to_string();
        let parent = commit.parents.first().cloned().unwrap_or_else(|| EMPTY_TREE.to_string());
        let ns = exec(f, &["diff", "--no-ext-diff", "-M", "--name-status", "-z", &parent, &id, "--"], &[], None)
            .await
            .map_err(conflict)?;
        let num = exec(f, &["diff", "--no-ext-diff", "-M", "--numstat", "-z", &parent, &id, "--"], &[], None)
            .await
            .map_err(conflict)?;
        let mut files = read_files(&ns, &num);
        let more_files = files.len().saturating_sub(FILES_MOST) as u32;
        files.truncate(FILES_MOST);
        let committed_at = (committed != 0 && committed != commit.at).then_some(committed);
        Ok(GitShowReply { commit: CommitPage { commit, body, committed_at, files, more_files } })
    }

    pub(crate) async fn git_show_file(&self, p: GitShowFileParams) -> ApiResult<FileDiffReply> {
        crate::review_git::plain_path(&p.path)?;
        let h = self.here(&p.place)?;
        let f = &h.folder;
        let id = self.commit_id(f, &p.id).await?;
        let parents = exec(f, &["rev-parse", &format!("{id}^@")], &[], None).await.unwrap_or_default();
        let parent = String::from_utf8_lossy(&parents).lines().next().map(str::to_string).unwrap_or(EMPTY_TREE.into());
        let out = exec(f, &["diff", "--no-ext-diff", "-M", "--no-color", "--src-prefix=a/", "--dst-prefix=b/", &parent, &id, "--"], &[], None)
            .await
            .map_err(conflict)?;
        let (lines, total) = diff_of(&String::from_utf8_lossy(&out), &p.path);
        Ok(FileDiffReply { lines, total })
    }

    // -----------------------------------------------------------------------------------------
    // Conflicts

    pub(crate) async fn git_conflicts(&self, p: GitPlace) -> ApiResult<ConflictsReply> {
        let h = self.here(&p)?;
        read_conflicts(&h.folder).await
    }

    pub(crate) async fn git_resolve(self: &Arc<Self>, p: GitResolveParams) -> ApiResult<ConflictsReply> {
        crate::review_git::plain_path(&p.path)?;
        let h = self.here(&p.place)?;
        self.may_change(&h)?;
        let f = &h.folder;
        let listed = conflicted(f).await?;
        if !listed.iter().any(|x| x == &p.path) {
            return Err(conflict(format!("{} has no conflict now", p.path)));
        }
        let full = f.join(&p.path);
        if crate::git::fingerprint(f, &p.path).await != p.seen {
            return Err(conflict("the file changed since it was read; read it again"));
        }
        let given = [p.picks.is_some(), p.text.is_some(), p.side.is_some()].iter().filter(|x| **x).count();
        if given != 1 {
            return Err(ApiError::bad("one of picks, text or side"));
        }
        if let Some(side) = p.side {
            let flag = match side {
                ConflictPick::Ours => "--ours",
                ConflictPick::Theirs => "--theirs",
                _ => return Err(ApiError::bad("a side is ours or theirs")),
            };
            let stage = if side == ConflictPick::Ours { ":2:" } else { ":3:" };
            let has = exec(f, &["rev-parse", "--verify", "-q", &format!("{stage}./{}", p.path)], &[], None).await.is_ok();
            if has {
                exec(f, &["checkout", flag, "--", &p.path], &[], None).await.map_err(conflict)?;
                exec(f, &["add", "--", &p.path], &[], None).await.map_err(conflict)?;
            } else {
                // That side deleted it.
                exec(f, &["rm", "-q", "--cached", "--", &p.path], &[], None).await.map_err(conflict)?;
                if inside(f, &full) && !is_link(&full) {
                    let _ = std::fs::remove_file(&full);
                }
            }
        } else {
            if !inside(f, &full) || is_link(&full) {
                return Err(conflict(format!("{} is not a file inside this folder", p.path)));
            }
            let text = match (&p.picks, &p.text) {
                (Some(picks), _) => {
                    let now = std::fs::read_to_string(&full).map_err(|e| conflict(e.to_string()))?;
                    resolved(&now, picks)?
                }
                (_, Some(t)) => t.clone(),
                _ => unreachable!(),
            };
            std::fs::write(&full, text.as_bytes()).map_err(|e| conflict(e.to_string()))?;
            exec(f, &["add", "--", &p.path], &[], None).await.map_err(conflict)?;
        }
        self.place_changed(&h).await;
        read_conflicts(f).await
    }

    pub(crate) async fn git_merge_end(self: &Arc<Self>, p: GitMergeEndParams) -> ApiResult<()> {
        let h = self.here(&p.place)?;
        self.may_change(&h)?;
        let f = &h.folder;
        let op = stopped(f).await.ok_or_else(|| conflict("nothing is stopped part way"))?;
        let ed = [("GIT_EDITOR", OsStr::new(":"))];
        let r = match p.end {
            MergeEnd::Abort => {
                let verb = match op {
                    StoppedOp::Merge => "merge",
                    StoppedOp::Rebase => "rebase",
                    StoppedOp::CherryPick => "cherry-pick",
                    _ => "revert",
                };
                exec(f, &[verb, "--abort"], &[], None).await
            }
            MergeEnd::Continue => {
                let left = conflicted(f).await?.len();
                if left > 0 {
                    return Err(conflict(format!("{left} files still have conflicts")));
                }
                match op {
                    StoppedOp::Merge => exec(f, &["commit", "--no-edit", "-q"], &ed, None).await,
                    StoppedOp::Rebase => exec(f, &["-c", "core.editor=:", "rebase", "--continue"], &ed, None).await,
                    StoppedOp::CherryPick => exec(f, &["cherry-pick", "--continue"], &ed, None).await,
                    _ => exec(f, &["revert", "--continue"], &ed, None).await,
                }
            }
            MergeEnd::Unknown => return Err(ApiError::bad("continue or abort")),
        };
        self.place_changed(&h).await;
        r.map_err(conflict)?;
        Ok(())
    }
}

/// Changed files in `git status --porcelain=v1 -z`.
fn count_status(o: &[u8]) -> u32 {
    let parts = split_z(o);
    let mut n = 0;
    let mut i = 0;
    while i < parts.len() {
        let rename = parts[i].starts_with('R') || parts[i].starts_with('C');
        n += 1;
        i += if rename { 2 } else { 1 };
    }
    n
}

/// `origin/HEAD`'s branch, else `main` or `master` where one exists.
async fn default_branch(f: &Path) -> Option<String> {
    if let Ok(o) = exec(f, &["symbolic-ref", "-q", "--short", "refs/remotes/origin/HEAD"], &[], None).await {
        // `--short` gives `origin/main`; the branch is `main`. Git 2.48 and newer make `origin/HEAD` at each fetch.
        let s = trim_line(&o);
        let s = s.strip_prefix("origin/").unwrap_or(&s);
        if !s.is_empty() {
            return Some(s.to_string());
        }
    }
    for b in ["main", "master"] {
        if exec(f, &["rev-parse", "--verify", "-q", &format!("refs/heads/{b}")], &[], None).await.is_ok() {
            return Some(b.to_string());
        }
    }
    None
}

async fn read_stashes(f: &Path) -> ApiResult<Vec<Stash>> {
    let out = exec(f, &["stash", "list", "--format=%H%x1f%ct%x1f%gs"], &[], None).await.map_err(conflict)?;
    let mut list = Vec::new();
    for (i, l) in String::from_utf8_lossy(&out).lines().enumerate() {
        let x: Vec<&str> = l.splitn(3, '\x1f').collect();
        if x.len() != 3 {
            continue;
        }
        // "On main: message" or "WIP on main: a1b2c3 subject".
        let gs = x[2];
        let (branch, message) = match gs.split_once(": ") {
            Some((head, rest)) => {
                let b = head.strip_prefix("WIP on ").or_else(|| head.strip_prefix("On ")).map(str::to_string);
                (b, rest.to_string())
            }
            None => (None, gs.to_string()),
        };
        list.push(Stash {
            id: x[0].to_string(),
            index: i as u32,
            message,
            at: x[1].parse::<i64>().unwrap_or(0) * 1000,
            branch,
            files: vec![],
        });
    }
    for s in list.iter_mut().take(30) {
        let name = format!("stash@{{{}}}", s.index);
        let o = match exec(f, &["stash", "show", "--name-only", "--include-untracked", "-z", &name], &[], None).await {
            Ok(o) => o,
            Err(_) => exec(f, &["stash", "show", "--name-only", "-z", &name], &[], None).await.unwrap_or_default(),
        };
        s.files = split_z(&o).into_iter().take(STASH_FILES_MOST).collect();
    }
    Ok(list)
}

/// What is stopped part way in this checkout.
async fn stopped(f: &Path) -> Option<StoppedOp> {
    let path = |name: &'static str| async move {
        exec(f, &["rev-parse", "--git-path", name], &[], None).await.ok().map(|o| {
            let p = PathBuf::from(trim_line(&o));
            if p.is_absolute() { p } else { f.join(p) }
        })
    };
    for (name, op) in [
        ("rebase-merge", StoppedOp::Rebase),
        ("rebase-apply", StoppedOp::Rebase),
        ("MERGE_HEAD", StoppedOp::Merge),
        ("CHERRY_PICK_HEAD", StoppedOp::CherryPick),
        ("REVERT_HEAD", StoppedOp::Revert),
    ] {
        if path(name).await.is_some_and(|p| p.exists()) {
            return Some(op);
        }
    }
    None
}

/// The files git lists as conflicted, relative to the folder.
async fn conflicted(f: &Path) -> ApiResult<Vec<String>> {
    let o = exec(f, &["diff", "--name-only", "--diff-filter=U", "--relative", "-z"], &[], None)
        .await
        .map_err(conflict)?;
    let mut v = split_z(&o);
    v.dedup();
    Ok(v)
}

async fn read_conflicts(f: &Path) -> ApiResult<ConflictsReply> {
    exec(f, &["rev-parse", "--is-inside-work-tree"], &[], None).await.map_err(conflict)?;
    let op = stopped(f).await;
    let ours = crate::git::branch(f).await;
    let theirs = match op {
        Some(StoppedOp::Merge) => name_rev(f, "MERGE_HEAD").await,
        Some(StoppedOp::CherryPick) => name_rev(f, "CHERRY_PICK_HEAD").await,
        Some(StoppedOp::Revert) => name_rev(f, "REVERT_HEAD").await,
        Some(StoppedOp::Rebase) => {
            let head = exec(f, &["rev-parse", "--git-path", "rebase-merge/head-name"], &[], None).await.ok();
            head.and_then(|o| std::fs::read_to_string(f.join(trim_line(&o))).ok())
                .map(|s| s.trim().trim_start_matches("refs/heads/").to_string())
        }
        _ => None,
    };
    let mut files = Vec::new();
    for path in conflicted(f).await?.into_iter().take(CONFLICT_FILES_MOST) {
        let full = f.join(&path);
        let seen = crate::git::fingerprint(f, &path).await;
        let stages = exec(f, &["ls-files", "-u", "-z", "--", &path], &[], None).await.unwrap_or_default();
        let st = String::from_utf8_lossy(&stages);
        let has = |n: &str| st.split('\0').any(|r| r.split('\t').next().is_some_and(|m| m.ends_with(&format!(" {n}"))));
        let mut why = None;
        let mut parts = vec![];
        if !has("2") || !has("3") || !full.exists() {
            why = Some("deleted".to_string());
        } else if std::fs::metadata(&full).map(|m| m.len()).unwrap_or(0) > CONFLICT_BYTES_MOST {
            why = Some("too-big".to_string());
        } else {
            match std::fs::read(&full) {
                Ok(b) if b.contains(&0) => why = Some("binary".to_string()),
                Ok(b) => match parts_of(&String::from_utf8_lossy(&b)) {
                    Some(p) => parts = p,
                    None => why = Some("unpaired".to_string()),
                },
                Err(_) => why = Some("deleted".to_string()),
            }
        }
        let conflicts = parts.iter().filter(|p| p.same.is_none()).count() as u32;
        files.push(ConflictFile { path, seen, parts, conflicts, why });
    }
    Ok(ConflictsReply { op, theirs, ours, files })
}

async fn name_rev(f: &Path, r: &str) -> Option<String> {
    let o = exec(f, &["name-rev", "--name-only", "--no-undefined", "--exclude=refs/lumen/*", r], &[], None).await.ok();
    let n = o.map(|o| trim_line(&o)).filter(|s| !s.is_empty());
    match n {
        Some(n) => Some(n.trim_start_matches("remotes/").to_string()),
        None => exec(f, &["rev-parse", "--short", r], &[], None).await.ok().map(|o| trim_line(&o)),
    }
}

/// Whether the folder `full` is in, followed through any link, is inside `top`.
fn inside(top: &Path, full: &Path) -> bool {
    let (Ok(top), Some(parent)) = (crate::proc::real_path(top), full.parent()) else { return false };
    let Ok(parent) = crate::proc::real_path(parent) else { return false };
    parent.starts_with(&top)
}

fn is_link(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflict_parts_and_picks() {
        let t = "a\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> x\nb\n<<<<<<< HEAD\n1\n||||||| base\n0\n=======\n2\n>>>>>>> x\n";
        let p = parts_of(t).unwrap();
        assert_eq!(p.len(), 4);
        assert_eq!(p[1].ours.as_deref(), Some(&["ours".to_string()][..]));
        assert_eq!(p[3].base.as_deref(), Some(&["0".to_string()][..]));
        assert_eq!(resolved(t, &[ConflictPick::Theirs, ConflictPick::Both]).unwrap(), "a\ntheirs\nb\n1\n2\n");
        assert_eq!(resolved(t, &[ConflictPick::Ours, ConflictPick::Base]).unwrap(), "a\nours\nb\n0\n");
        assert!(resolved(t, &[ConflictPick::Ours]).is_err());
        let crlf = "x\r\n<<<<<<< HEAD\r\no\r\n=======\r\nt\r\n>>>>>>> y\r\n";
        assert_eq!(resolved(crlf, &[ConflictPick::Ours]).unwrap(), "x\r\no\r\n");
        assert!(parts_of("<<<<<<< HEAD\nno end\n").is_none());
    }

    #[test]
    fn a_unified_diff_by_file() {
        let d = "diff --git a/x.rs b/x.rs\n--- a/x.rs\n+++ b/x.rs\n@@ -1,2 +1,2 @@\n a\n-b\n+c\ndiff --git a/y b/y\n@@ -0,0 +1 @@\n+y\n";
        let (l, n) = diff_of(d, "x.rs");
        assert_eq!(n, 4);
        assert_eq!(l[2].kind, DiffKind::Del);
        assert_eq!(l[3].new, Some(2));
        assert_eq!(diff_of(d, "y").1, 2);
        assert_eq!(diff_of(d, "z").1, 0);
    }

    #[test]
    fn revs() {
        assert!(plain_rev("feature/a-b").is_ok());
        assert!(plain_rev("-x").is_err() && plain_rev("a..b").is_err() && plain_rev("a b").is_err());
    }
}
