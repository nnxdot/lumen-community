//! Checkpoints and undo (PROTOCOL-2.md; the existing Lumen's `checkpoint`, `restore_checkpoint`, `undoTurn`).
//!
//! A checkpoint is the whole working tree of a repository, tracked and untracked files (not what git ignores), as
//! a commit object made through an index of its own, so it never moves a branch, never touches the index or the
//! stash. A ref under `refs/lumen/checkpoints/` keeps it. One is taken before each message runs. It is only ever
//! put back into the checkout it was taken in, and a restore first keeps the files as they are as a checkpoint of
//! its own, so every restore can be undone. A restore leaves the index alone, and only touches files inside the
//! thread's folder (a project may be a subfolder of its repository).

use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::Arc,
};

use lumen_proto::*;

use crate::{
    engine::{ApiError, ApiResult, Engine, Late, State},
    git::{exec, split_z, trim_line},
    proc::display_path,
    store::RestoreRec,
    util::{new_id, now_ms, random_chars},
};

/// A checkpoint is not taken when the untracked files are more than this, or larger in all (as Lumen).
pub const MAX_FILES: usize = 5_000;
pub const MAX_BYTES: u64 = 200_000_000;
/// The restores a thread keeps.
pub const RESTORES_KEPT: usize = 20;
const REFS: &str = "refs/lumen/checkpoints/";
const NO_CRLF: [&str; 2] = ["-c", "core.autocrlf=false"];

/// Lumen's identity on a checkpoint commit, so no one's git configuration is needed or used.
const WHO: [(&str, &str); 4] = [
    ("GIT_AUTHOR_NAME", "Lumen"),
    ("GIT_AUTHOR_EMAIL", "lumen@localhost"),
    ("GIT_COMMITTER_NAME", "Lumen"),
    ("GIT_COMMITTER_EMAIL", "lumen@localhost"),
];

/// Which checkout a folder is, as a checkpoint notes it: its path, made plain.
pub fn place_of(folder: &Path) -> String {
    let p = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    display_path(&p)
}

fn same_place(a: &str, b: &str) -> bool {
    if cfg!(any(windows, target_os = "macos")) { a.eq_ignore_ascii_case(b) } else { a == b }
}

pub(crate) async fn toplevel(folder: &Path) -> Option<PathBuf> {
    let out = exec(folder, &["rev-parse", "--show-toplevel"], &[], None).await.ok()?;
    let t = trim_line(&out);
    (!t.is_empty()).then(|| PathBuf::from(t))
}

/// A temporary index file for one git operation; removed when dropped.
struct TempIndex(PathBuf);

impl TempIndex {
    fn new(tmp: &Path) -> TempIndex {
        let _ = std::fs::create_dir_all(tmp);
        TempIndex(tmp.join(format!("index-{}", random_chars(12))))
    }
    fn env(&self) -> (&'static str, &OsStr) {
        ("GIT_INDEX_FILE", self.0.as_os_str())
    }
}

impl Drop for TempIndex {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(self.0.with_extension("lock"));
    }
}

/// The whole working tree of the repository `folder` is in, as a commit kept by a ref. `Ok(None)` outside a
/// repository, or when the untracked files are too many or too large. `tmp` holds the index it uses.
pub async fn take(folder: &Path, tmp: &Path, label: &str) -> Result<Option<String>, String> {
    let Some(commit) = commit_tree(folder, tmp, label, true).await? else { return Ok(None) };
    let Some(top) = toplevel(folder).await else { return Ok(None) };
    let name = format!("{REFS}{}", &commit[..12]);
    exec(&top, &["update-ref", &name, &commit], &[], None).await?;
    Ok(Some(commit))
}

/// The whole working tree as a commit on top of HEAD, kept by nothing (a merge's input). No size limit.
pub async fn snapshot(folder: &Path, tmp: &Path, label: &str) -> Result<Option<String>, String> {
    commit_tree(folder, tmp, label, false).await
}

/// A copy of the repository's index that keeps that index's own modification time. Git trusts an entry whose size and
/// time match the file's only when the entry was written before the index file was (its rule for a "racily clean"
/// entry); a copy dated now would make an entry recorded in the same instant as a later change of the same size look
/// clean, and the checkpoint would keep the old bytes (tests/checkpoints.rs, a binary file put back wrong 2 times in
/// 60). False, and no copy to use, when the time cannot be kept.
fn copy_index(from: &Path, to: &Path) -> bool {
    let Ok(when) = std::fs::metadata(from).and_then(|m| m.modified()) else { return false };
    std::fs::copy(from, to).is_ok()
        && std::fs::OpenOptions::new().write(true).open(to).and_then(|f| f.set_modified(when)).is_ok()
}

async fn commit_tree(folder: &Path, tmp: &Path, label: &str, capped: bool) -> Result<Option<String>, String> {
    let Some(top) = toplevel(folder).await else { return Ok(None) };
    if capped {
        let untracked = split_z(&exec(&top, &["ls-files", "--others", "--exclude-standard", "-z"], &[], None).await?);
        if untracked.len() > MAX_FILES {
            return Ok(None);
        }
        let size: u64 =
            untracked.iter().filter_map(|p| std::fs::symlink_metadata(top.join(p)).ok()).map(|m| m.len()).sum();
        if size > MAX_BYTES {
            return Ok(None);
        }
    }
    let head = exec(&top, &["rev-parse", "--verify", "-q", "HEAD^{commit}"], &[], None)
        .await
        .ok()
        .map(|o| trim_line(&o))
        .filter(|h| !h.is_empty());
    let index = TempIndex::new(tmp);
    // Seeded with the repository's own index where there is one: it knows each file's size and time, so `add -A`
    // reads only what changed. Otherwise from HEAD.
    // Not for a checkpoint where git converts line ends (Git for Windows turns core.autocrlf on): the index then
    // holds a file's converted bytes (LF) where the disk has CRLF, and an unchanged file would be taken, and put
    // back, with LF. Read from HEAD, every file is read as it is on disk.
    let converts = capped
        && exec(&top, &["config", "--get", "core.autocrlf"], &[], None)
            .await
            .map(|o| trim_line(&o).to_ascii_lowercase())
            .is_ok_and(|v| v != "false");
    let own = if converts {
        None
    } else {
        exec(&top, &["rev-parse", "--git-path", "index"], &[], None).await.map(|o| trim_line(&o)).ok()
    };
    let seeded = own
        .map(|o| if Path::new(&o).is_absolute() { PathBuf::from(o) } else { top.join(o) })
        .filter(|o| o.is_file())
        .is_some_and(|o| copy_index(&o, &index.0));
    let env = [index.env()];
    if !seeded && head.is_some() {
        exec(&top, &["read-tree", "HEAD"], &env, None).await?;
    }
    // A checkpoint: no line-end conversion either way (Git for Windows turns it on for everyone), so the bytes go
    // back as they were. A merge's snapshot: the repository's own conversion, as `git add` would store the files,
    // since a squash merge puts it into the project's index and checkout (otherwise every file a worktree checked
    // out with CRLF would be staged with CRLF).
    let add: &[&str] = if capped { &[NO_CRLF[0], NO_CRLF[1], "add", "-A"] } else { &["add", "-A"] };
    exec(&top, add, &env, None).await?;
    let tree = trim_line(&exec(&top, &["write-tree"], &env, None).await?);
    let message = format!("Lumen checkpoint: {label}");
    let mut args = vec!["commit-tree", tree.as_str(), "-m", message.as_str()];
    if let Some(h) = &head {
        args.extend(["-p", h.as_str()]);
    }
    let who: Vec<(&str, &OsStr)> = WHO.iter().map(|(k, v)| (*k, OsStr::new(*v))).collect();
    let commit = trim_line(&exec(&top, &args, &who, None).await?);
    if commit.len() < 12 || !commit.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("git made no checkpoint: {commit}"));
    }
    Ok(Some(commit))
}

/// A merge, cherry-pick, revert or rebase stopped part way in this checkout, which a restore would end for good.
pub async fn in_progress(folder: &Path) -> Option<&'static str> {
    for (r, name) in [("MERGE_HEAD", "merge"), ("CHERRY_PICK_HEAD", "cherry-pick"), ("REVERT_HEAD", "revert")] {
        if exec(folder, &["rev-parse", "-q", "--verify", r], &[], None).await.is_ok() {
            return Some(name);
        }
    }
    let out = exec(folder, &["rev-parse", "--git-path", "rebase-merge", "--git-path", "rebase-apply"], &[], None)
        .await
        .ok()?;
    let top = toplevel(folder).await.unwrap_or_else(|| folder.to_path_buf());
    for l in String::from_utf8_lossy(&out).lines() {
        let p = if Path::new(l.trim()).is_absolute() { PathBuf::from(l.trim()) } else { folder.join(l.trim()) };
        let p2 = top.join(l.trim());
        if p.is_dir() || p2.is_dir() {
            return Some("rebase");
        }
    }
    None
}

/// Puts every file inside `folder` back as it is in `commit`, deleting the files made since (ignored files are left
/// alone). The index is not touched.
pub async fn put_back(folder: &Path, commit: &str, tmp: &Path) -> Result<(), String> {
    let then: std::collections::HashSet<String> =
        split_z(&exec(folder, &["ls-tree", "-r", "-z", "--name-only", commit], &[], None).await?).into_iter().collect();
    let now =
        split_z(&exec(folder, &["ls-files", "-z", "--cached", "--others", "--exclude-standard"], &[], None).await?);
    for rel in now.iter().filter(|p| !then.contains(*p)) {
        if rel.split('/').any(|c| c == ".." || c.is_empty()) || Path::new(rel).is_absolute() {
            continue;
        }
        let path = folder.join(rel);
        if let Ok(m) = std::fs::symlink_metadata(&path)
            && (m.is_file() || m.file_type().is_symlink())
        {
            std::fs::remove_file(&path).map_err(|e| format!("{rel}: {e}"))?;
        }
    }
    let index = TempIndex::new(tmp);
    let env = [index.env()];
    exec(folder, &["read-tree", commit], &env, None).await?;
    // From the folder, -a writes only the files under it.
    exec(folder, &[NO_CRLF[0], NO_CRLF[1], "checkout-index", "-a", "-f"], &env, None).await?;
    Ok(())
}

/// Lets go of checkpoint refs in the repository at `folder`.
pub async fn drop_refs(folder: &Path, commits: &[String]) {
    let input: String =
        commits.iter().filter(|c| c.len() >= 12).map(|c| format!("delete {REFS}{}\n", &c[..12])).collect();
    if !input.is_empty() && folder.is_dir() {
        let _ = exec(folder, &["update-ref", "--stdin"], &[], Some(input.into_bytes())).await;
    }
}

impl Engine {
    fn tmp(&self) -> PathBuf {
        self.home.join("tmp")
    }

    /// Takes the checkpoint before a message runs and puts it on the message. Quietly nothing outside a repository.
    pub(crate) async fn checkpoint_before(self: &Arc<Self>, tid: &str, mut user: UserEntry, folder: &Path) {
        let Ok(Some(commit)) = take(folder, &self.tmp(), "before a message").await else { return };
        let place = place_of(folder);
        self.store.put_checkpoint(&commit, &place, now_ms(), tid);
        let mut st = self.lock();
        let Some(t) = st.threads.get(tid) else {
            drop(st);
            // Deleted meanwhile: nothing will ever restore it.
            self.store.drop_checkpoint_user(tid);
            return;
        };
        let _ = t;
        user.checkpoint = Some(commit);
        let entry = Entry::User(user);
        self.store.put_entry(tid, 0, &entry);
        st.emit(Event::Entry(EntryEvent { thread_id: tid.to_string(), entry }));
    }

    /// r26-helpers (C6): the checkpoint before a wake turn (a `helpers-told` notice starts it, never her message), put
    /// on its notice, so Undo This Turn puts the files back to before that turn alone.
    pub(crate) async fn checkpoint_before_notice(self: &Arc<Self>, tid: &str, mut notice: NoticeEntry, folder: &Path) {
        let Ok(Some(commit)) = take(folder, &self.tmp(), "before a wake turn").await else { return };
        let place = place_of(folder);
        self.store.put_checkpoint(&commit, &place, now_ms(), tid);
        let mut st = self.lock();
        if !st.threads.contains_key(tid) {
            drop(st);
            self.store.drop_checkpoint_user(tid);
            return;
        }
        notice.checkpoint = Some(commit);
        let entry = Entry::Notice(notice);
        self.store.put_entry(tid, 0, &entry);
        st.emit(Event::Entry(EntryEvent { thread_id: tid.to_string(), entry }));
    }

    /// Takes a thread for a git operation: not while it works, waits or another operation runs, nor while another
    /// thread works in the same folder. Returns its folder.
    pub(crate) fn begin_git_op(&self, st: &mut State, tid: &str) -> ApiResult<PathBuf> {
        let folder = self.thread_folder(st, tid);
        let t = st.thread(tid)?;
        if t.run.is_some() {
            return Err(ApiError::conflict("the thread is working"));
        }
        if t.busy {
            return Err(ApiError::conflict("the thread is busy with another change"));
        }
        let place = place_of(&folder);
        let other = st
            .threads
            .iter()
            .any(|(id, o)| id != tid && o.run.is_some() && same_place(&place_of(&self.thread_folder(st, id)), &place));
        if other || st.linked_busy(&folder) {
            return Err(ApiError::conflict("another thread is working in this folder"));
        }
        st.threads.get_mut(tid).expect("thread").busy = true;
        Ok(folder)
    }

    /// Ends a git operation: the thread is free, its changes are counted again, and a queued message may go.
    pub(crate) async fn end_git_op(self: &Arc<Self>, tid: &str) {
        let folder = {
            let mut st = self.lock();
            let Some(t) = st.threads.get_mut(tid) else { return };
            t.busy = false;
            self.thread_folder(&st, tid)
        };
        let change = crate::git::change_count(&folder).await;
        let mut st = self.lock();
        if let Some(t) = st.threads.get_mut(tid) {
            t.rec.shell.change = change;
        }
        st.emit_shell(&self.store, tid, true);
        st.emit(Event::Review(ReviewEvent { thread_id: tid.to_string() }));
        self.pump(&mut st, tid);
    }

    pub(crate) async fn thread_undo(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: ThreadUndoParams,
    ) -> ApiResult<ThreadUndoReply> {
        let folder = self.begin_git_op(&mut self.lock(), &p.id)?;
        let r = self.undo_inner(late, &p, &folder).await;
        self.end_git_op(&p.id).await;
        r
    }

    async fn undo_inner(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: &ThreadUndoParams,
        folder: &Path,
    ) -> ApiResult<ThreadUndoReply> {
        if toplevel(folder).await.is_none() {
            return Err(ApiError::conflict("the folder is not a git repository"));
        }
        let target = match &p.entry_id {
            Some(id) => match self.store.entry(&p.id, id).await.map_err(internal)? {
                Some(Entry::User(u)) => u,
                Some(_) => return Err(ApiError::bad("that is not one of the person's messages")),
                None => return Err(ApiError::not_found("no such entry")),
            },
            None => self
                .store
                .last_checkpointed(&p.id)
                .await
                .map_err(internal)?
                .ok_or_else(|| ApiError::not_found("no message with a checkpoint"))?,
        };
        let commit = target.checkpoint.clone().ok_or_else(|| ApiError::not_found("that message has no checkpoint"))?;
        let restore = self.restore_to(late, &p.id, folder, &commit, &target.id).await?;
        Ok(ThreadUndoReply { restore })
    }

    /// Puts the files back as `commit` has them, keeping them as they are first. Records the restore on the thread.
    pub(crate) async fn restore_to(
        self: &Arc<Self>,
        late: Option<&Late>,
        tid: &str,
        folder: &Path,
        commit: &str,
        entry_id: &str,
    ) -> ApiResult<Restore> {
        self.restore_to_saying(late, tid, folder, commit, entry_id, true).await
    }

    /// [`Engine::restore_to`]; `notice`: with its `restored` notice (Undo This Turn says it in its own).
    pub(crate) async fn restore_to_saying(
        self: &Arc<Self>,
        late: Option<&Late>,
        tid: &str,
        folder: &Path,
        commit: &str,
        entry_id: &str,
        notice: bool,
    ) -> ApiResult<Restore> {
        self.check_place(commit, folder).await?;
        if let Some(op) = in_progress(folder).await {
            return Err(ApiError::conflict(format!("a {op} is in progress; finish or abort it first")));
        }
        let place = place_of(folder);
        let before = take(folder, &self.tmp(), "before a restore")
            .await
            .map_err(ApiError::conflict)?
            .ok_or_else(|| ApiError::conflict("too many or too large new files to keep a copy of them first"))?;
        self.store.put_checkpoint(&before, &place, now_ms(), tid);
        let restore = Restore {
            id: new_id("r"),
            at: now_ms(),
            checkpoint: before.clone(),
            entry_id: entry_id.to_string(),
            undone: false,
        };
        // On the thread before anything changes, so a restore that stops part way can still be undone.
        let aged = {
            let mut st = self.lock();
            let t = st.thread(tid)?;
            t.rec.restores.push(RestoreRec { restore: restore.clone(), place: place.clone(), redo: None });
            let over = t.rec.restores.len().saturating_sub(RESTORES_KEPT);
            let aged: Vec<RestoreRec> = t.rec.restores.drain(..over).collect();
            self.store.put_thread(&t.rec);
            aged
        };
        self.forget_restores(tid, folder, aged).await;
        let done = put_back(folder, commit, &self.tmp()).await;
        self.hold_late(late);
        if notice {
            let mut st = self.lock();
            let notice = NoticeEntry {
                detail: Some(commit[..12.min(commit.len())].to_string()),
                restore_id: Some(restore.id.clone()),
                ..NoticeEntry::new(new_id("e"), now_ms(), Notice::Restored)
            };
            st.add_entry(tid, Entry::Notice(notice));
            st.emit(Event::EntriesReset(EntriesResetEvent { thread_id: tid.to_string() }));
        }
        done.map_err(|e| {
            ApiError::conflict(format!("the restore stopped part way; undo it to put the files back: {e}"))
        })?;
        Ok(restore)
    }

    async fn check_place(&self, commit: &str, folder: &Path) -> ApiResult<()> {
        let place = self.store.checkpoint_place(commit).await.map_err(internal)?;
        match place {
            Some(p) if same_place(&p, &place_of(folder)) => Ok(()),
            Some(_) => Err(ApiError::conflict("that checkpoint was taken in another checkout")),
            None => Err(ApiError::conflict("where that checkpoint was taken is not known")),
        }
    }

    /// Restores that age out let go of their checkpoints when nothing else uses them.
    pub(crate) async fn forget_restores(&self, tid: &str, folder: &Path, aged: Vec<RestoreRec>) {
        if aged.is_empty() {
            return;
        }
        let mut commits: Vec<String> = Vec::new();
        for r in aged {
            commits.push(r.restore.checkpoint);
            commits.extend(r.redo);
        }
        for c in &commits {
            self.store.drop_checkpoint_use(c, tid);
        }
        let unused = self.store.unused_checkpoints(commits).await.unwrap_or_default();
        drop_refs(folder, &unused).await;
    }

    pub(crate) async fn thread_restore_undo(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: ThreadRestoreUndoParams,
    ) -> ApiResult<()> {
        let folder = self.begin_git_op(&mut self.lock(), &p.id)?;
        let r = self.restore_undo_inner(late, &p, &folder).await;
        self.end_git_op(&p.id).await;
        r
    }

    async fn restore_undo_inner(
        self: &Arc<Self>,
        late: Option<&Late>,
        p: &ThreadRestoreUndoParams,
        folder: &Path,
    ) -> ApiResult<()> {
        let rec = {
            let mut st = self.lock();
            let t = st.thread(&p.id)?;
            t.rec.restores.iter().find(|r| r.restore.id == p.restore_id).cloned()
        }
        .ok_or_else(|| ApiError::not_found("no such restore"))?;
        if rec.restore.undone {
            return Err(ApiError::conflict("that restore is undone already"));
        }
        if !same_place(&rec.place, &place_of(folder)) {
            return Err(ApiError::conflict("that restore was made in another checkout"));
        }
        if let Some(op) = in_progress(folder).await {
            return Err(ApiError::conflict(format!("a {op} is in progress; finish or abort it first")));
        }
        // What is here now is kept too: an undo never loses anything either.
        let redo = take(folder, &self.tmp(), "before undoing a restore")
            .await
            .map_err(ApiError::conflict)?
            .ok_or_else(|| ApiError::conflict("too many or too large new files to keep a copy of them first"))?;
        self.store.put_checkpoint(&redo, &rec.place, now_ms(), &p.id);
        {
            let mut st = self.lock();
            let t = st.thread(&p.id)?;
            if let Some(r) = t.rec.restores.iter_mut().find(|r| r.restore.id == p.restore_id) {
                r.restore.undone = true;
                r.redo = Some(redo);
            }
            self.store.put_thread(&t.rec);
        }
        let done = put_back(folder, &rec.restore.checkpoint, &self.tmp()).await;
        self.hold_late(late);
        let mut st = self.lock();
        let notice = NoticeEntry {
            detail: Some(rec.restore.checkpoint[..12.min(rec.restore.checkpoint.len())].to_string()),
            restore_id: Some(rec.restore.id.clone()),
            ..NoticeEntry::new(new_id("e"), now_ms(), Notice::RestoreUndone)
        };
        st.add_entry(&p.id, Entry::Notice(notice));
        st.emit(Event::EntriesReset(EntriesResetEvent { thread_id: p.id.clone() }));
        drop(st);
        done.map_err(|e| ApiError::conflict(format!("putting the files back stopped part way: {e}")))
    }

    /// A deleted thread's checkpoints that nothing else uses are let go.
    pub(crate) fn forget_thread_checkpoints(self: &Arc<Self>, tid: &str, folder: PathBuf) {
        let engine = self.clone();
        let tid = tid.to_string();
        tokio::spawn(async move {
            let mine = engine.store.checkpoints_of(&tid).await.unwrap_or_default();
            engine.store.drop_checkpoint_user(&tid);
            let unused = engine.store.unused_checkpoints(mine).await.unwrap_or_default();
            drop_refs(&folder, &unused).await;
        });
    }
}

fn internal(e: impl std::fmt::Display) -> ApiError {
    ApiError::new(ErrorCode::Internal, e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_seeded_index_keeps_the_repository_index_s_time() {
        let dir = std::env::temp_dir().join(format!("lumen-copy-index-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (from, to) = (dir.join("index"), dir.join("copy"));
        std::fs::write(&from, b"DIRC").unwrap();
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        std::fs::OpenOptions::new().write(true).open(&from).unwrap().set_modified(old).unwrap();
        assert!(super::copy_index(&from, &to));
        assert_eq!(std::fs::metadata(&to).unwrap().modified().unwrap(), old);
        assert_eq!(std::fs::read(&to).unwrap(), b"DIRC");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
