//! Rejecting a change and staging it from the review (PROTOCOL.md, "Review: revert and stage"; the existing Lumen's
//! Revert and Stage in Changes). Everything happens inside the thread's own checkout: a path is one the review lists
//! now, every git command names it after `--`, and a file is deleted only when its folder, followed through any
//! link, is inside the checkout. A revert keeps the files as they are as a checkpoint first, recorded as a restore,
//! so `thread.restore.undo` puts them back.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Arc,
};

use lumen_proto::*;

use crate::{
    checkpoint::{in_progress, place_of, take, toplevel},
    engine::{ApiError, ApiResult, Engine, Late},
    git::{self, Changed, exec, split_z, trim_line},
    store::RestoreRec,
    util::{new_id, now_ms},
};

/// The most bytes of one file's diff read to find a hunk in it.
const DIFF_READ: usize = 64 * 1024 * 1024;

fn conflict(e: impl Into<String>) -> ApiError {
    ApiError::conflict(e)
}

/// A path as the review names one: relative, inside the folder, nothing git would read as an option.
pub(crate) fn plain_path(p: &str) -> ApiResult<()> {
    let bad = p.is_empty()
        || p.starts_with('-')
        || p.contains('\0')
        || Path::new(p).is_absolute()
        || p.starts_with('/')
        || p.starts_with('\\')
        || p.split(['/', '\\']).any(|c| c == ".." || c.is_empty())
        || (cfg!(windows) && p.contains(':'));
    if bad { Err(ApiError::bad(format!("not a path in the folder: {p}"))) } else { Ok(()) }
}

/// The changed file `path` of the folder, as the review lists it now.
async fn changed_file(folder: &Path, path: &str) -> ApiResult<(String, Changed)> {
    let (_, rev) = git::base(folder).await.ok_or_else(|| conflict("the folder is not a git repository"))?;
    let files = git::changed(folder, &rev).await.ok_or_else(|| conflict("git could not read the changes"))?;
    let f = files.into_iter().find(|f| f.path == path).ok_or_else(|| ApiError::not_found("the file has no changes"))?;
    Ok((rev, f))
}

/// The folder's place in its repository, as git writes paths in a patch: "" at the top, else "sub/dir/".
async fn prefix(folder: &Path) -> ApiResult<String> {
    let out = exec(folder, &["rev-parse", "--show-prefix"], &[], None).await.map_err(conflict)?;
    Ok(trim_line(&out))
}

/// A path as a patch's header writes it, quoted the way git quotes one when it must be (other text is read as it is).
fn patch_path(side: &str, p: &str) -> String {
    if !p.chars().any(|c| (c as u32) < 0x20 || c == '"' || c == '\\' || c as u32 == 0x7f) {
        return format!("{side}{p}");
    }
    let mut t = format!("\"{side}");
    for ch in p.chars() {
        match ch {
            '"' => t.push_str("\\\""),
            '\\' => t.push_str("\\\\"),
            '\t' => t.push_str("\\t"),
            '\n' => t.push_str("\\n"),
            '\r' => t.push_str("\\r"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => t.push_str(&format!("\\{:03o}", c as u32)),
            c => t.push(c),
        }
    }
    t.push('"');
    t
}

/// The patch of one hunk of the file's diff against `rev`, written for the file on disk (its new name): the hunk's
/// lines exactly as git gave them, under a header of its own. `conflict` when the hunk at `index` is not `header`.
async fn hunk_patch(folder: &Path, rev: &str, f: &Changed, hunk: &ReviewHunk) -> ApiResult<Vec<u8>> {
    let mut args = vec!["diff", "--relative", "--no-ext-diff", "-M", "--no-color", rev, "--"];
    if let Some(from) = &f.from {
        args.push(from.as_str());
    }
    args.push(f.path.as_str());
    let out = exec(folder, &args, &[], None).await.map_err(conflict)?;
    if out.len() > DIFF_READ {
        return Err(conflict("the diff is too large to take a hunk from"));
    }
    let mut body: Vec<u8> = Vec::new();
    let mut n: i64 = -1;
    let mut taking = false;
    let mut found = false;
    for line in out.split_inclusive(|b| *b == b'\n') {
        if line.starts_with(b"diff --git ") {
            if n >= 0 {
                break;
            }
            continue;
        }
        if line.starts_with(b"@@") {
            n += 1;
            if taking {
                break;
            }
            if n == hunk.index as i64 {
                if git::line_text(line) != hunk.header {
                    return Err(conflict("the file changed since; look at it again"));
                }
                taking = true;
                found = true;
            }
        }
        if taking {
            body.extend_from_slice(line);
        }
    }
    if !found {
        return Err(conflict("the file changed since; look at it again"));
    }
    if !body.ends_with(b"\n") {
        body.push(b'\n');
    }
    let p = format!("{}{}", prefix(folder).await?, f.path);
    let mut patch = format!(
        "diff --git {} {}\n--- {}\n+++ {}\n",
        patch_path("a/", &p),
        patch_path("b/", &p),
        patch_path("a/", &p),
        patch_path("b/", &p)
    )
    .into_bytes();
    patch.extend_from_slice(&body);
    Ok(patch)
}

/// Whether the folder `full` is in, followed through any link, is inside `top`.
fn inside(top: &Path, full: &Path) -> bool {
    let (Ok(top), Some(parent)) = (crate::proc::real_path(top), full.parent()) else { return false };
    let Ok(parent) = crate::proc::real_path(parent) else { return false };
    parent.starts_with(&top)
}

/// Deletes one file of the folder (a link is deleted, never what it points to), then the folders it leaves empty,
/// up to the folder itself. Never anything outside it.
fn remove_inside(folder: &Path, rel: &str) -> Result<(), String> {
    let full = folder.join(rel);
    if !inside(folder, &full) {
        return Err(format!("{rel} is not inside the thread's folder"));
    }
    match std::fs::symlink_metadata(&full) {
        Ok(m) if m.is_dir() => return Err(format!("{rel} is a folder")),
        Ok(_) => std::fs::remove_file(&full).map_err(|e| format!("{rel}: {e}"))?,
        Err(_) => return Ok(()),
    }
    let top = crate::proc::real_path(folder).unwrap_or_else(|_| folder.to_path_buf());
    let mut dir: Option<PathBuf> = full.parent().map(Path::to_path_buf);
    while let Some(d) = dir {
        let Ok(c) = crate::proc::real_path(&d) else { break };
        if c == top || !c.starts_with(&top) || std::fs::remove_dir(&d).is_err() {
            break;
        }
        dir = d.parent().map(Path::to_path_buf);
    }
    Ok(())
}

/// A file's bytes now, to tell that a patch changed something.
async fn print(folder: &Path, rel: &str) -> String {
    git::fingerprint(folder, rel).await
}

/// What each changed file has in the index: all of its change, or some of it (`review-stage`).
pub(crate) async fn staged_marks(folder: &Path, files: &mut [ReviewFile]) {
    let Some((_, rev)) = git::base(folder).await else { return };
    let Some(cached) =
        git::run(folder, &["diff", "--cached", "--relative", "--no-ext-diff", "--name-only", "-z", &rev, "--"]).await
    else {
        return;
    };
    let cached: HashSet<String> = split_z(&cached).into_iter().collect();
    if cached.is_empty() {
        return;
    }
    let Some(unstaged) = git::run(folder, &["diff", "--relative", "--no-ext-diff", "--name-only", "-z", "--"]).await
    else {
        return;
    };
    let unstaged: HashSet<String> = split_z(&unstaged).into_iter().collect();
    let others = git::run(folder, &["ls-files", "--others", "--exclude-standard", "-z"]).await.unwrap_or_default();
    let others: HashSet<String> = split_z(&others).into_iter().collect();
    for f in files.iter_mut() {
        let names = std::iter::once(&f.path).chain(f.from.iter());
        let mut any = false;
        let mut rest = false;
        for n in names {
            any |= cached.contains(n);
            rest |= unstaged.contains(n) || others.contains(n);
        }
        if f.from.as_ref().is_some_and(|from| !cached.contains(from) && cached.contains(&f.path)) {
            // A rename staged as a new file alone: the old one's removal is not in the index yet.
            rest = true;
        }
        f.staged = match (any, rest) {
            (true, false) => Some(Staged::All),
            (true, true) => Some(Staged::Part),
            _ => None,
        };
    }
}

/// `@@ -o,c +n,d @@` -> ((o, c), (n, d)); a missing count is 1.
fn ranges(h: &str) -> Option<((u32, u32), (u32, u32))> {
    let mut it = h.split_whitespace().skip(1);
    let side = |s: &str| {
        let mut p = s.split(',');
        let start = p.next()?.parse::<u32>().ok()?;
        let n = p.next().map(|x| x.parse::<u32>().ok()).unwrap_or(Some(1))?;
        Some((start, n))
    };
    let o = side(it.next()?.strip_prefix('-')?)?;
    let n = side(it.next()?.strip_prefix('+')?)?;
    Some((o, n))
}

/// The ranges of a `-U0` diff's hunks, on its old side or its new side.
fn zero_ranges(out: &[u8], new_side: bool) -> Vec<(u32, u32)> {
    out.split(|b| *b == b'\n')
        .filter(|l| l.starts_with(b"@@"))
        .filter_map(|l| ranges(&String::from_utf8_lossy(l)))
        .map(|(o, n)| if new_side { n } else { o })
        .collect()
}

/// Whether a range of a `-U0` diff touches a hunk's lines `[start, start + n)`: a range of lines overlaps them, a
/// range of none (lines added or removed after line `s` on that side) falls between two of them or at their edge.
fn touches(r: &[(u32, u32)], (start, n): (u32, u32)) -> bool {
    let (hs, he) = (start, start + n.max(1) - 1);
    r.iter().any(|&(s, c)| if c > 0 { s <= he && s + c - 1 >= hs } else { s + 1 >= hs && s <= he })
}

/// What of each hunk on a page of `review.lines` is staged: some of its change in the index (HEAD to index touches its
/// old lines), and some not (index to the file on disk touches its new lines).
pub(crate) async fn hunk_marks(folder: &Path, path: &str, lines: &[DiffLine]) -> Vec<StagedHunk> {
    if !lines.iter().any(|l| l.kind == DiffKind::Hunk) || plain_path(path).is_err() {
        return vec![];
    }
    let Some((_, rev)) = git::base(folder).await else { return vec![] };
    let Some(files) = git::changed(folder, &rev).await else { return vec![] };
    let Some(f) = files.into_iter().find(|f| f.path == path) else { return vec![] };
    if f.untracked || f.binary {
        return vec![];
    }
    let mut names: Vec<&str> = Vec::new();
    if let Some(from) = &f.from {
        names.push(from.as_str());
    }
    names.push(f.path.as_str());
    let mut cached = vec!["diff", "--cached", "--relative", "--no-ext-diff", "-M", "--no-color", "-U0", rev.as_str(), "--"];
    cached.extend(names.iter().copied());
    let Some(cached) = git::run(folder, &cached).await else { return vec![] };
    let staged = zero_ranges(&cached, false);
    if staged.is_empty() {
        return vec![];
    }
    let Some(rest) =
        git::run(folder, &["diff", "--relative", "--no-ext-diff", "--no-color", "-U0", "--", f.path.as_str()]).await
    else {
        return vec![];
    };
    let rest = zero_ranges(&rest, true);
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.kind != DiffKind::Hunk {
            continue;
        }
        let Some((o, n)) = ranges(&l.text) else { continue };
        if !touches(&staged, o) {
            continue;
        }
        let part = touches(&rest, n);
        out.push(StagedHunk { at: i as u32, staged: if part { Staged::Part } else { Staged::All } });
    }
    out
}

impl Engine {
    /// `review.revert`: one changed file or one hunk put back as HEAD has it, after a checkpoint.
    pub(crate) async fn review_revert(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: ReviewRevertParams,
    ) -> ApiResult<ReviewRevertReply> {
        plain_path(&p.path)?;
        let folder = self.begin_git_op(&mut self.lock(), &p.thread_id)?;
        let r = self.revert_inner(late, &p, &folder).await;
        self.end_git_op(&p.thread_id).await;
        r
    }

    async fn revert_inner(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: &ReviewRevertParams,
        folder: &Path,
    ) -> ApiResult<ReviewRevertReply> {
        toplevel(folder).await.ok_or_else(|| conflict("the folder is not a git repository"))?;
        if let Some(op) = in_progress(folder).await {
            return Err(conflict(format!("a {op} is in progress; finish or abort it first")));
        }
        let (rev, f) = changed_file(folder, &p.path).await?;
        // One hunk where the file has hunks of its own to pick from; otherwise the whole file (a new file's only
        // hunk is all of it, a deleted file is put back whole).
        let hunked = matches!(f.status, FileStatus::Modified | FileStatus::Renamed) && !f.binary && !f.untracked;
        let patch = match (&p.hunk, hunked) {
            (Some(h), true) => {
                let patch = hunk_patch(folder, &rev, &f, h).await?;
                exec(folder, &["apply", "-R", "--recount", "--whitespace=nowarn", "--check"], &[], Some(patch.clone()))
                    .await
                    .map_err(conflict)?;
                Some(patch)
            }
            (Some(h), false) => {
                // The review shows the one hunk of a new file as "@@ -0,0 +1,n @@" and none for a deleted one.
                if (f.untracked && h.header != format!("@@ -0,0 +1,{} @@", f.add)) || h.index != 0 {
                    return Err(conflict("the file changed since; look at it again"));
                }
                None
            }
            (None, _) => None,
        };
        // The files as they are, kept first.
        let tmp = self.home.join("tmp");
        let place = place_of(folder);
        let before = take(folder, &tmp, "before a revert")
            .await
            .map_err(conflict)?
            .ok_or_else(|| conflict("too many or too large new files to keep a copy of them first"))?;
        self.store.put_checkpoint(&before, &place, now_ms(), &p.thread_id);
        let notice_id = new_id("e");
        let restore = Restore {
            id: new_id("r"),
            at: now_ms(),
            checkpoint: before.clone(),
            entry_id: notice_id.clone(),
            undone: false,
        };
        let aged = {
            let mut st = self.lock();
            let t = st.thread(&p.thread_id)?;
            t.rec.restores.push(RestoreRec { restore: restore.clone(), place, redo: None });
            let over = t.rec.restores.len().saturating_sub(crate::checkpoint::RESTORES_KEPT);
            let aged: Vec<RestoreRec> = t.rec.restores.drain(..over).collect();
            self.store.put_thread(&t.rec);
            aged
        };
        self.forget_restores(&p.thread_id, folder, aged).await;
        let done = match patch {
            Some(patch) => {
                let was = print(folder, &f.path).await;
                let r = exec(folder, &["apply", "-R", "--recount", "--whitespace=nowarn"], &[], Some(patch)).await;
                match r {
                    Ok(_) if print(folder, &f.path).await == was => Err("git changed nothing".to_string()),
                    Ok(_) => Ok(()),
                    Err(e) => Err(e),
                }
            }
            None => revert_file(folder, &f).await,
        };
        self.hold_late(late);
        let mut st = self.lock();
        let notice = NoticeEntry {
            detail: Some(f.path.clone()),
            restore_id: Some(restore.id.clone()),
            ..NoticeEntry::new(notice_id, now_ms(), Notice::Reverted)
        };
        st.add_entry(&p.thread_id, Entry::Notice(notice));
        st.emit(Event::EntriesReset(EntriesResetEvent { thread_id: p.thread_id.clone() }));
        drop(st);
        done.map_err(|e| conflict(format!("the revert stopped part way; undo it to put the file back: {e}")))?;
        Ok(ReviewRevertReply { restore })
    }

    /// `review.stage`: a file or a hunk put in the index, or taken out of it.
    pub(crate) async fn review_stage(self: &Arc<Self>, p: ReviewStageParams) -> ApiResult<serde_json::Value> {
        plain_path(&p.path)?;
        let folder = self.begin_git_op(&mut self.lock(), &p.thread_id)?;
        let r = stage_inner(&p, &folder).await;
        self.end_git_op(&p.thread_id).await;
        if r.is_ok() {
            let pid = self.lock().threads.get(&p.thread_id).and_then(|t| t.rec.shell.project_id.clone());
            self.git_changed(pid).await;
        }
        r.map(|_| serde_json::json!({}))
    }
}

/// A whole file back as HEAD has it: checked out (index too); a rename under its old name with the new one gone; a
/// new file deleted, and out of the index.
async fn revert_file(folder: &Path, f: &Changed) -> Result<(), String> {
    match f.status {
        FileStatus::Added => {
            if !f.untracked {
                exec(folder, &["rm", "-q", "--cached", "--ignore-unmatch", "--", &f.path], &[], None).await?;
            }
            remove_inside(folder, &f.path)
        }
        FileStatus::Renamed => {
            let from = f.from.as_deref().ok_or("the rename has no old name")?;
            exec(folder, &["checkout", "HEAD", "--", from], &[], None).await?;
            exec(folder, &["rm", "-q", "--cached", "--ignore-unmatch", "--", &f.path], &[], None).await?;
            remove_inside(folder, &f.path)
        }
        _ => exec(folder, &["checkout", "HEAD", "--", &f.path], &[], None).await.map(|_| ()),
    }
}

async fn stage_inner(p: &ReviewStageParams, folder: &Path) -> ApiResult<()> {
    toplevel(folder).await.ok_or_else(|| conflict("the folder is not a git repository"))?;
    if let Some(op) = in_progress(folder).await {
        return Err(conflict(format!("a {op} is in progress; finish or abort it first")));
    }
    let (rev, f) = changed_file(folder, &p.path).await?;
    let hunked = matches!(f.status, FileStatus::Modified | FileStatus::Renamed) && !f.binary && !f.untracked;
    if let (Some(h), true) = (&p.hunk, hunked) {
        let patch = hunk_patch(folder, &rev, &f, h).await?;
        let mut args = vec!["apply", "--cached", "--recount", "--whitespace=nowarn"];
        if p.unstage {
            args.insert(2, "-R");
        }
        exec(folder, &args, &[], Some(patch)).await.map_err(|e| {
            conflict(if p.unstage {
                format!("that change is not staged as it is shown: {e}")
            } else {
                format!("part of that change is staged already, or the staged file differs: {e}")
            })
        })?;
        return Ok(());
    }
    if p.hunk.as_ref().is_some_and(|h| h.index != 0) {
        return Err(conflict("the file changed since; look at it again"));
    }
    let mut names: Vec<&str> = vec![f.path.as_str()];
    if let Some(from) = &f.from {
        names.push(from.as_str());
    }
    if !p.unstage {
        let mut args = vec!["add", "-A", "--"];
        args.extend(names.iter().copied());
        exec(folder, &args, &[], None).await.map_err(conflict)?;
    } else if rev == "HEAD" {
        let mut args = vec!["reset", "-q", "HEAD", "--"];
        args.extend(names.iter().copied());
        exec(folder, &args, &[], None).await.map_err(conflict)?;
    } else {
        let mut args = vec!["rm", "-q", "--cached", "--ignore-unmatch", "--"];
        args.extend(names.iter().copied());
        exec(folder, &args, &[], None).await.map_err(conflict)?;
    }
    Ok(())
}

/// Commit Staged's rule: something is staged, and all of it is inside the thread's folder (a project that is a
/// subfolder of its repository never commits what another folder staged).
pub(crate) async fn staged_inside(folder: &Path) -> ApiResult<()> {
    let (_, rev) = git::base(folder).await.ok_or_else(|| conflict("the folder is not a git repository"))?;
    let all = exec(folder, &["diff", "--cached", "--no-ext-diff", "--name-only", "-z", &rev, "--"], &[], None)
        .await
        .map_err(conflict)?;
    let mine =
        exec(folder, &["diff", "--cached", "--relative", "--no-ext-diff", "--name-only", "-z", &rev, "--"], &[], None)
            .await
            .map_err(conflict)?;
    let (all, mine) = (split_z(&all), split_z(&mine));
    if mine.is_empty() {
        return Err(conflict("nothing is staged"));
    }
    if all.len() > mine.len() {
        return Err(conflict("changes outside this folder are staged too; commit them from their own folder"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths() {
        for ok in ["a.txt", "src/a b.rs", ".github/x.yml", "ünï/c.txt"] {
            assert!(plain_path(ok).is_ok(), "{ok}");
        }
        for bad in ["", "-x", "../a", "a/../b", "/etc/passwd", "a//b", "a\0b", "\\x", "a/.."] {
            assert!(plain_path(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn hunk_ranges() {
        assert_eq!(ranges("@@ -10,4 +10,7 @@ fn x()"), Some(((10, 4), (10, 7))));
        assert_eq!(ranges("@@ -3 +3,0 @@"), Some(((3, 1), (3, 0))));
        // A change inside a hunk's lines touches it; one well past it does not.
        assert!(touches(&[(12, 1)], (10, 7)));
        assert!(touches(&[(16, 0)], (10, 7)));
        assert!(!touches(&[(40, 2)], (10, 7)));
        assert!(!touches(&[(2, 1)], (10, 7)));
    }

    #[test]
    fn quoting() {
        assert_eq!(patch_path("a/", "src/x y.rs"), "a/src/x y.rs");
        assert_eq!(patch_path("a/", "q\"t"), "\"a/q\\\"t\"");
        assert_eq!(patch_path("b/", "t\tab"), "\"b/t\\tab\"");
        assert_eq!(patch_path("a/", "ünï"), "a/ünï");
    }
}
