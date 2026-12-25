//! PREVIEW.md, "Reload when the project's files change": `preview.watch` and `preview.changed`.
//!
//! While a pane asks (`preview.watch {threadId, on: true}`), the thread's folder is watched by the system's own file
//! events (FSEvents on a Mac, ReadDirectoryChangesW on Windows, inotify on Linux), and the connection hears
//! `preview.changed {threadId}` when a file in it changes. Nothing polls: one task waits for the system's events and
//! does nothing while none come. What a build or a tool writes for itself is not a change of the project's files:
//! `.git`, `node_modules`, `target` and the other folders in [`IGNORED`], and editors' swap files, are left out.
//!
//! - A burst of changes (a save that writes three files, a formatter) is one event, sent [`SETTLE`] after the last.
//! - Events come at most once each [`GAP`], so a page whose reload writes a file cannot reload itself for ever.
//! - Each `true` is counted, and a watch ends when as many `false` came, or when its connection goes.
//! - At most [`PREVIEW_WATCHES_PER_CONN`] threads a connection and [`PREVIEW_WATCHES_TOTAL`] an engine.
//! - On Linux each folder is watched by itself, the ignored ones never, at most [`FOLDERS_MAX`] folders a thread
//!   (inotify has no watch of a whole tree, and walking into `node_modules` would take thousands).

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
    time::Duration,
};

use lumen_proto::*;
use notify::{EventKind, RecursiveMode, Watcher};
use tokio::{sync::mpsc, time::Instant};

use crate::engine::{ApiError, ApiResult, Engine};

/// Folders whose changes are a tool's own, never the project's: they are not watched and their events are dropped.
pub(crate) const IGNORED: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    ".svelte-kit",
    ".next",
    ".nuxt",
    ".turbo",
    ".cache",
    ".parcel-cache",
    ".vite",
    ".angular",
    ".expo",
    "target",
    "__pycache__",
    ".venv",
    "venv",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".gradle",
    ".idea",
    ".vscode",
    ".DS_Store",
];
/// How long after the last change of a burst the event is sent.
pub(crate) const SETTLE: Duration = Duration::from_millis(250);
/// The least time between two events of one watch.
pub(crate) const GAP: Duration = Duration::from_secs(1);
/// The most folders one thread's watch takes on Linux.
pub(crate) const FOLDERS_MAX: usize = 4096;
/// How deep a Linux watch goes into the thread's folder.
const DEPTH_MAX: usize = 16;

/// One watch: a connection's for one thread.
pub(crate) struct Watch {
    /// How many `true` it has had without a `false`.
    count: u32,
    task: tokio::task::AbortHandle,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The engine's watches, by connection and thread. Kept in the engine's state, so a connection that drops takes its
/// watches with it at once (`State::drop_conn`).
pub(crate) type Watches = HashMap<(u64, Id), Watch>;

/// True when a change at `p` (under `root`) is a tool's own or an editor's scratch file, not the project's.
pub(crate) fn ignored(root: &Path, p: &Path) -> bool {
    let rel = p.strip_prefix(root).unwrap_or(p);
    if rel.components().any(|c| IGNORED.iter().any(|i| c.as_os_str() == *i)) {
        return true;
    }
    let name = rel.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name.ends_with('~')
        || name.ends_with(".swp")
        || name.ends_with(".swx")
        || name.ends_with(".tmp")
        || name.starts_with(".#")
        || name == "4913"
}

impl Engine {
    /// `preview.watch`. The system's watch is made outside the engine's lock: on Linux it walks the folder.
    pub(crate) async fn preview_watch(self: &Arc<Self>, conn: u64, p: PreviewWatchParams) -> ApiResult<Empty> {
        let key = (conn, p.thread_id.clone());
        let folder = {
            let mut st = self.lock();
            if !p.on {
                if let Some(x) = st.preview_watches.get_mut(&key) {
                    x.count = x.count.saturating_sub(1);
                    if x.count == 0 {
                        st.preview_watches.remove(&key);
                    }
                }
                return Ok(Empty {});
            }
            st.thread(&p.thread_id)?;
            if st.threads[&p.thread_id].rec.shell.machine_id != st.machine.id {
                return Err(ApiError::conflict("This thread runs on another computer."));
            }
            if let Some(x) = st.preview_watches.get_mut(&key) {
                x.count = x.count.saturating_add(1).min(1024);
                return Ok(Empty {});
            }
            Self::watch_room(&st.preview_watches, conn)?;
            self.thread_folder(&st, &p.thread_id)
        };
        let root = folder.clone();
        let made = tokio::task::spawn_blocking(move || make_watcher(&root))
            .await
            .map_err(|_| ApiError::conflict("The thread's folder cannot be watched."))??;
        let mut st = self.lock();
        if st.conn_room(conn).is_none() {
            return Ok(Empty {});
        }
        if let Some(x) = st.preview_watches.get_mut(&key) {
            x.count = x.count.saturating_add(1).min(1024);
            return Ok(Empty {});
        }
        Self::watch_room(&st.preview_watches, conn)?;
        let task = spawn_watch(Arc::downgrade(self), conn, p.thread_id.clone(), folder, made);
        st.preview_watches.insert(key, Watch { count: 1, task });
        Ok(Empty {})
    }

    /// How many threads are watched now, for every connection together (for the tests).
    pub fn preview_watch_count(&self) -> usize {
        self.lock().preview_watches.len()
    }

    fn watch_room(w: &Watches, conn: u64) -> ApiResult<()> {
        if w.keys().filter(|(c, _)| *c == conn).count() >= PREVIEW_WATCHES_PER_CONN {
            return Err(ApiError::conflict(format!("a connection watches at most {PREVIEW_WATCHES_PER_CONN} threads")));
        }
        if w.len() >= PREVIEW_WATCHES_TOTAL {
            return Err(ApiError::conflict(format!("at most {PREVIEW_WATCHES_TOTAL} threads are watched at once")));
        }
        Ok(())
    }
}

/// The system's watcher on `root`, with what it hands on, and how many folders it took (Linux).
struct Made {
    watcher: notify::RecommendedWatcher,
    rx: mpsc::Receiver<Seen>,
    folders: usize,
}

/// What the system's watcher hands the task: a path that changed, and whether it is a folder just made.
type Seen = (PathBuf, bool);

fn make_watcher(root: &Path) -> ApiResult<Made> {
    if !root.is_dir() {
        return Err(ApiError::conflict("The thread's folder is not there."));
    }
    let (tx, rx) = mpsc::channel::<Seen>(64);
    let r = root.to_path_buf();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(ev) = res else { return };
        if matches!(ev.kind, EventKind::Access(_)) {
            return;
        }
        let made_folder = matches!(ev.kind, EventKind::Create(notify::event::CreateKind::Folder));
        for p in ev.paths {
            if !ignored(&r, &p) {
                // Full: a change is already waiting to be told, which is all this needs to know.
                let _ = tx.try_send((p, made_folder));
                break;
            }
        }
    })
    .map_err(|e| ApiError::conflict(format!("The thread's folder cannot be watched: {e}")))?;
    let mut folders = 0usize;
    if PER_FOLDER {
        watch_tree(&mut watcher, root, root, 0, &mut folders);
    } else {
        watcher
            .watch(root, RecursiveMode::Recursive)
            .map_err(|e| ApiError::conflict(format!("The thread's folder cannot be watched: {e}")))?;
    }
    Ok(Made { watcher, rx, folders })
}

/// inotify watches one folder at a time; FSEvents and ReadDirectoryChangesW a whole tree.
const PER_FOLDER: bool = cfg!(target_os = "linux");

fn spawn_watch(engine: Weak<Engine>, conn: u64, tid: Id, root: PathBuf, made: Made) -> tokio::task::AbortHandle {
    let task = tokio::spawn(async move {
        // The watcher lives as long as this task: aborting it stops the system's watch.
        let Made { mut watcher, mut rx, mut folders } = made;
        let mut last: Option<Instant> = None;
        while let Some((p, made)) = rx.recv().await {
            if PER_FOLDER && made {
                watch_tree(&mut watcher, &root, &p, depth_of(&root, &p), &mut folders);
            }
            // The rest of the burst, until it has been still for SETTLE.
            loop {
                match tokio::time::timeout(SETTLE, rx.recv()).await {
                    Ok(Some((p, made))) => {
                        if PER_FOLDER && made {
                            watch_tree(&mut watcher, &root, &p, depth_of(&root, &p), &mut folders);
                        }
                    }
                    Ok(None) => return,
                    Err(_) => break,
                }
            }
            if let Some(at) = last {
                let since = at.elapsed();
                if since < GAP {
                    tokio::time::sleep(GAP - since).await;
                    while rx.try_recv().is_ok() {}
                }
            }
            last = Some(Instant::now());
            let Some(e) = engine.upgrade() else { return };
            let mut st = e.lock();
            let ev = Event::PreviewChanged(PreviewChangedEvent { thread_id: tid.clone() });
            crate::set::door::emit_where(&mut st, ev, |_, id, _| id == conn);
        }
    });
    task.abort_handle()
}

fn depth_of(root: &Path, p: &Path) -> usize {
    p.strip_prefix(root).map(|r| r.components().count()).unwrap_or(DEPTH_MAX)
}

/// Linux: `dir` and each folder under it, one watch each, the ignored ones and links left out.
fn watch_tree(w: &mut notify::RecommendedWatcher, root: &Path, dir: &Path, depth: usize, n: &mut usize) {
    if *n >= FOLDERS_MAX || depth > DEPTH_MAX || (dir != root && ignored(root, dir)) {
        return;
    }
    let Ok(meta) = std::fs::symlink_metadata(dir) else { return };
    if !meta.is_dir() {
        return;
    }
    if w.watch(dir, RecursiveMode::NonRecursive).is_err() {
        return;
    }
    *n += 1;
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            watch_tree(w, root, &e.path(), depth + 1, n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tools_own_folders_and_swap_files_are_not_changes() {
        let root = Path::new("/p");
        assert!(!ignored(root, Path::new("/p/src/App.svelte")));
        assert!(!ignored(root, Path::new("/p/index.html")));
        assert!(!ignored(root, Path::new("/p/dist/index.html")), "a built page a static server serves is a change");
        assert!(ignored(root, Path::new("/p/node_modules/.vite/deps/x.js")));
        assert!(ignored(root, Path::new("/p/.git/index")));
        assert!(ignored(root, Path::new("/p/target/debug/x")));
        assert!(ignored(root, Path::new("/p/src/.App.svelte.swp")));
        assert!(ignored(root, Path::new("/p/src/App.svelte~")));
        assert!(ignored(root, Path::new("/p/4913")));
        assert!(!ignored(root, Path::new("/p/src/nodes/a.ts")), "only a whole folder name counts");
    }
}
