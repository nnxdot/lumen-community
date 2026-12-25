//! Explicit local-owner actions. Links in the app are bookmarks, never stored grants.
//! Re-resolve each id under the state lock. The path displayed to the owner is a
//! precondition, never a source of authority or a fallback for a removed project.
use crate::{
    engine::{ApiError, ApiResult, Engine, Late, State},
    git, gitops, proc,
    util::{new_id, now_ms},
};
use lumen_proto::*;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Arc,
};

fn stale() -> ApiError {
    ApiError::conflict("The checkout or file changed. Refresh the repository and review it again.")
}

fn overlaps(a: &Path, b: &Path) -> bool {
    if cfg!(any(windows, target_os = "macos")) {
        let lower = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
        let (a, b) = (lower(a), lower(b));
        a.starts_with(&b) || b.starts_with(&a)
    } else {
        a.starts_with(b) || b.starts_with(a)
    }
}

pub(crate) fn exact_root(path: &Path) -> ApiResult<()> {
    if !path.is_absolute()
        || path.parent().is_none()
        || !path.is_dir()
        || proc::real_path(path).ok().as_deref() != Some(path)
        || !path.join(".git").exists()
    {
        return Err(ApiError::bad("Select an existing Git checkout root, without aliases or subfolders"));
    }
    Ok(())
}

async fn check_git(path: &Path) -> ApiResult<()> {
    let root = crate::checkpoint::toplevel(path).await.ok_or_else(stale)?;
    if proc::real_path(root).ok().as_deref() != Some(path) {
        return Err(stale());
    }
    Ok(())
}

async fn revision(path: &Path) -> ApiResult<(String, String)> {
    let branch = git::branch(path).await.ok_or_else(stale)?;
    let head = git::run(path, &["rev-parse", "--verify", "HEAD"]).await.map(|s| git::trim_line(&s)).unwrap_or_default();
    Ok((branch, head))
}

impl State {
    pub(crate) fn linked_busy(&self, root: &Path) -> bool {
        self.repo_commits.iter().any(|p| overlaps(p, root))
            || self
                .threads
                .values()
                .any(|t| t.run.as_ref().is_some_and(|r| r.linked_dirs.iter().any(|p| overlaps(p, root))))
    }
}

impl Engine {
    fn repo_roots(&self, st: &State, id: &str, primary: &RepoTarget, linked: &[RepoTarget]) -> ApiResult<Vec<PathBuf>> {
        let thread = st.threads.get(id).ok_or_else(stale)?;
        let s = &thread.rec.shell;
        if s.side_of.is_some()
            || s.schedule_id.is_some()
            || st.bots.is_bot_thread(id)
            || s.machine_id != st.machine.id
            || s.project_id.as_ref() != Some(&primary.project_id)
            || s.archived
            || linked.len() > 4
        {
            return Err(ApiError::bad("Choose a personal thread and up to four local repositories"));
        }
        let mut roots: Vec<PathBuf> = vec![];
        let mut seen = HashSet::new();
        for target in std::iter::once(primary).chain(linked) {
            let project = st.projects.get(&target.project_id).ok_or_else(stale)?;
            if !project.is_git || project.machine_id != st.machine.id || !seen.insert(project.id.clone()) {
                return Err(stale());
            }
            let root = if roots.is_empty() { self.thread_folder(st, id) } else { PathBuf::from(&project.path) };
            if root.to_str() != Some(target.path.as_str()) || target.path.chars().any(char::is_control) {
                return Err(stale());
            }
            exact_root(&root)?;
            if roots.iter().any(|r| overlaps(r, &root))
                || self.home.starts_with(&root)
                || (!roots.is_empty()
                    && (root.starts_with(&self.home)
                        || overlaps(&root, Path::new(&st.projects[&primary.project_id].path))))
            {
                return Err(ApiError::bad("Use separate project checkouts outside Lumen's data folder"));
            }
            if !roots.is_empty()
                && st.projects.values().any(|other| other.id != project.id && Path::new(&other.path).starts_with(&root))
            {
                return Err(ApiError::bad("A linked checkout cannot contain another project"));
            }
            roots.push(root);
        }
        Ok(roots)
    }

    fn repo_available(&self, st: &State, id: &str, root: &Path) -> ApiResult<()> {
        if st.linked_busy(root)
            || st.threads.iter().any(|(other, t)| {
                other != id && (t.busy || t.run.is_some()) && overlaps(&self.thread_folder(st, other), root)
            })
        {
            return Err(ApiError::conflict("Another thread is working in this checkout"));
        }
        Ok(())
    }

    pub(crate) async fn repos_send(self: &Arc<Self>, p: ReposSendParams) -> ApiResult<()> {
        if p.linked.is_empty() || p.text.trim().is_empty() {
            return Err(ApiError::bad("Choose repositories and enter a message"));
        }
        let resolve = |st: &State| self.repo_roots(st, &p.id, &p.primary, &p.linked);
        let roots = resolve(&self.lock())?;
        for root in &roots {
            check_git(root).await?;
        }
        let mut st = self.lock();
        if resolve(&st)? != roots {
            return Err(stale());
        }
        let t = &st.threads[&p.id];
        let s = &t.rec.shell;
        if s.agent_id != p.agent_id || s.model.as_deref().unwrap_or_default() != p.model {
            return Err(ApiError::conflict("The thread's agent or model changed. Check the selection again."));
        }
        if !matches!(s.agent_id.as_str(), "claude" | "codex") || s.access != Access::AcceptEdits {
            return Err(ApiError::bad("Linked turns require Claude Code or Codex at Auto-edit"));
        }
        if t.busy
            || t.run.is_some()
            || !t.rec.queue.is_empty()
            || !t.rec.asked.is_empty()
            || s.waiting_on.is_some()
            || s.attention.pending_id.is_some()
            || t.rec.context_options.objective.is_some()
        {
            return Err(ApiError::conflict("Finish this turn, goals and pending requests first"));
        }
        self.check_agent(&st, &s.agent_id)?;
        for (target, root) in std::iter::once(&p.primary).chain(&p.linked).zip(&roots) {
            self.repo_available(&st, &p.id, root)?;
            self.budget_refusal(&st, Some(&target.project_id))?;
        }
        crate::context::preflight(&st, &p.id, &p.text, &[])?;
        let labels = p
            .linked
            .iter()
            .map(|target| crate::util::cap_chars(&st.projects[&target.project_id].name, 80))
            .collect::<Vec<_>>();
        st.add_entry(
            &p.id,
            Entry::Notice(NoticeEntry {
                detail: Some(format!("Additional repositories for this turn · {}", labels.join(" · "))),
                ..NoticeEntry::new(new_id("e"), now_ms(), Notice::Context)
            }),
        );
        self.start_run_inner(&mut st, &p.id, p.text, false, vec![], vec![], None, None, roots[1..].to_vec(), false);
        Ok(())
    }

    fn repo_folder(&self, st: &State, id: &str, primary: &RepoTarget, target: &RepoTarget) -> ApiResult<PathBuf> {
        let linked = if target == primary { &[][..] } else { std::slice::from_ref(target) };
        self.repo_roots(st, id, primary, linked)?.pop().ok_or_else(stale)
    }

    pub(crate) async fn repos_review(&self, p: ReposReviewParams) -> ApiResult<ReposReviewReply> {
        let root = self.repo_folder(&self.lock(), &p.id, &p.primary, &p.target)?;
        tokio::time::timeout(std::time::Duration::from_secs(20), self.read_review(p, root))
            .await
            .map_err(|_| ApiError::conflict("Git took too long to list changes. Refresh to try again."))?
    }

    async fn read_review(&self, p: ReposReviewParams, root: PathBuf) -> ApiResult<ReposReviewReply> {
        let ((), (branch, head)) = tokio::try_join!(check_git(&root), revision(&root))?;
        let (files, truncated) = if p.paths_only {
            let rev = if head.is_empty() { git::EMPTY_TREE } else { &head };
            let paths = git::change_paths(&root, rev, REVIEW_FILES + 1).await.ok_or_else(stale)?;
            let truncated = paths.len() > REVIEW_FILES;
            let files = paths
                .into_iter()
                .take(REVIEW_FILES)
                .map(|f| ReviewFile {
                    path: f.path,
                    status: f.status,
                    from: f.from,
                    add: 0,
                    del: 0,
                    binary: false,
                    viewed: false,
                    lines: 0,
                    staged: None,
                })
                .collect();
            (files, truncated)
        } else {
            let (_, files, truncated) = git::review_files(&root).await.ok_or_else(stale)?;
            (files, truncated)
        };
        self.repo_folder(&self.lock(), &p.id, &p.primary, &p.target)?;
        Ok(ReposReviewReply { branch, head, files, truncated })
    }

    pub(crate) async fn repos_lines(&self, p: ReposLinesParams) -> ApiResult<ReposLinesReply> {
        let root = self.repo_folder(&self.lock(), &p.id, &p.primary, &p.target)?;
        let ((), (branch, head)) = tokio::try_join!(check_git(&root), revision(&root))?;
        if branch != p.branch || head != p.head {
            return Err(stale());
        }
        // Check membership before reading any client-named file. Only the selected
        // path needs a diff, and only paths shown in Review may be selected.
        let rev = if head.is_empty() { git::EMPTY_TREE } else { &head };
        let file = git::change_paths(&root, rev, REVIEW_FILES)
            .await
            .ok_or_else(stale)?
            .into_iter()
            .find(|f| f.path == p.path)
            .ok_or_else(stale)?;
        let fingerprint = file_version(&root, &p.path).await?;
        let (lines, total) = git::changed_lines(&root, rev, file, p.from, 100).await.ok_or_else(stale)?;
        if file_version(&root, &p.path).await? != fingerprint {
            return Err(stale());
        }
        self.repo_folder(&self.lock(), &p.id, &p.primary, &p.target)?;
        Ok(ReposLinesReply { lines, total, fingerprint })
    }

    pub(crate) async fn repos_commit(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: ReposCommitParams,
    ) -> ApiResult<GitCommitReply> {
        if p.message.trim().is_empty() || p.files.is_empty() || p.files.len() > 100 {
            return Err(ApiError::bad("Choose 1–100 files and enter a commit message"));
        }
        let root = {
            let mut st = self.lock();
            let root = self.repo_folder(&st, &p.id, &p.primary, &p.target)?;
            self.repo_available(&st, &p.id, &root)?;
            self.begin_git_op(&mut st, &p.id)?;
            st.repo_commits.insert(root.clone());
            root
        };
        let result = self.commit_selected(&root, &p).await;
        self.hold_late(late);
        {
            let mut st = self.lock();
            st.repo_commits.remove(&root);
            if let Ok(c) = &result {
                let name =
                    st.projects.get(&p.target.project_id).map(|x| x.name.as_str()).unwrap_or(&p.target.project_id);
                let detail = Some(format!("{name} · {} · {}", p.branch, c.short));
                st.add_entry(
                    &p.id,
                    Entry::Notice(NoticeEntry { detail, ..NoticeEntry::new(new_id("e"), now_ms(), Notice::Committed) }),
                );
            }
        }
        self.end_git_op(&p.id).await;
        if p.primary == p.target {
            self.recount_ahead(&p.id).await;
        }
        self.git_changed(Some(p.target.project_id)).await;
        Ok(GitCommitReply { commit: result? })
    }

    async fn commit_selected(&self, root: &Path, p: &ReposCommitParams) -> ApiResult<Commit> {
        check_git(root).await?;
        let (_, rev) = git::base(root).await.ok_or_else(stale)?;
        let changed = git::change_paths(root, &rev, usize::MAX).await.ok_or_else(stale)?;
        let mut paths = Vec::new();
        for file in &p.files {
            let f = changed.iter().find(|f| f.path == file.path).ok_or_else(stale)?;
            if f.from.is_some()
                || paths.contains(&file.path.as_str())
                || file_version(root, &file.path).await? != file.fingerprint
            {
                return Err(stale());
            }
            paths.push(file.path.as_str());
        }
        let branch = git::run(root, &["symbolic-ref", "--short", "-q", "HEAD"])
            .await
            .ok_or_else(|| ApiError::bad("Check out a branch before committing"))?;
        if git::trim_line(&branch) != p.branch || revision(root).await? != (p.branch.clone(), p.head.clone()) {
            return Err(stale());
        }
        self.repo_folder(&self.lock(), &p.id, &p.primary, &p.target)?;
        let mut add = vec!["--literal-pathspecs", "add", "-A", "--"];
        add.extend_from_slice(&paths);
        git::exec(root, &add, &[], None).await.map_err(ApiError::conflict)?;
        let mut commit = vec!["--literal-pathspecs", "commit", "--only", "-q", "-m", p.message.as_str(), "--"];
        commit.extend_from_slice(&paths);
        git::exec(root, &commit, &[], None).await.map_err(ApiError::conflict)?;
        let out =
            git::exec(root, &["log", "-1", gitops::COMMIT_FORMAT], &[], None).await.map_err(ApiError::conflict)?;
        gitops::read_commits(&out)
            .into_iter()
            .next()
            .ok_or_else(|| ApiError::conflict("Committed, but the new commit could not be read"))
    }
}

// Only individual regular files or deletions. Never let a folder/pathspec expand the selection.
async fn file_version(root: &Path, path: &str) -> ApiResult<String> {
    if Path::new(path).is_absolute()
        || path.contains(['\\', '\u{fffd}'])
        || path.chars().any(char::is_control)
        || path.split('/').any(|part| matches!(part, "" | "." | "..") || part.eq_ignore_ascii_case(".git"))
    {
        return Err(stale());
    }
    let mut full = root.to_owned();
    for part in path.split('/') {
        full.push(part);
        match std::fs::symlink_metadata(&full) {
            Ok(m) if m.file_type().is_symlink() => return Err(stale()),
            Ok(m) if full == root.join(path) && (!m.is_file() || m.len() > 64 * 1024 * 1024) => return Err(stale()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok("deleted".into()),
            Err(_) => return Err(stale()),
            _ => {}
        }
    }
    let hash = git::run(root, &["hash-object", "--no-filters", "--", path]).await.ok_or_else(stale)?;
    Ok(git::trim_line(&hash))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linked_directories_do_not_come_from_mentions() {
        use crate::agents::{RunCtx, claude};
        let mut ctx = RunCtx::for_tests(PathBuf::from("test"), Access::AcceptEdits);
        ctx.read_dirs.push(PathBuf::from("mentioned"));
        let ordinary = claude::args(&ctx, "test-settings");
        assert!(!ordinary.iter().any(|a| a == "--add-dir"));
        ctx.linked_dirs.push(PathBuf::from("chosen"));
        let selected = claude::args(&ctx, "test-settings");
        assert!(selected.windows(2).any(|a| a[0] == "--add-dir" && a[1] == "chosen"));
        assert!(!selected.iter().any(|a| a == "mentioned"));
        assert!(ctx.message_text(true).contains("chosen"));
        ctx.access = Access::Plan;
        assert!(!claude::args(&ctx, "test-settings").iter().any(|a| a == "chosen"));
    }

    #[test]
    fn checkout_boundaries_are_components() {
        let root = Path::new("work/lib");
        assert!(overlaps(root, root));
        assert!(overlaps(root, Path::new("work")));
        assert!(overlaps(root, Path::new("work/lib/nested")));
        assert!(!overlaps(root, Path::new("work/library")));
    }
}
