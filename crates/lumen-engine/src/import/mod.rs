//! IMPORT.md (r14-import): threads brought in from old Lumen, T3 Code and the agents' own histories on this computer.
//!
//! Every source is read only. Files are read as they are; a database another app has open is copied first (with its
//! write-ahead log) into the engine's own folder and the copy read, then deleted (`Copied`). Nothing in a source's
//! folder is ever written, moved, locked or deleted, and no agent's own settings are touched.
//!
//! An import runs on a thread of its own that reads one source item at a time, sending each thread it read to the
//! engine's runtime, which writes it: its entries first, then its record, then the line in `imports` that keys it by
//! its source and its id there. So an import stopped part way leaves whole threads only, and importing again finds
//! what it has: a thread whose source has not changed is passed over unread, one that has gets only what is new (its
//! entries' ids come from the source's own, `model::entry_id`), and one carried on in Lumen since, or deleted here, is
//! left as it is. Shells are sent at a pace an app's lists keep up with (a few hundred a second at most).

pub mod claude;
pub mod codex;
pub mod lumen1;
pub mod model;
pub mod opencode;
pub mod pi;
pub mod t3code;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use lumen_proto::*;
use serde_json::Value;

use crate::{
    engine::{ApiError, ApiResult, Engine},
    store::ThreadRecord,
    util::{new_id, now_ms},
};
use model::{Foreign, Head, Item};

/// A source of threads: what it reads, its threads, a thread's folder quickly, and a thread whole.
pub trait Source: Send {
    fn place(&self) -> String;
    fn items(&mut self) -> Result<Vec<Item>, String>;
    fn head(&mut self, it: &Item) -> Result<Head, String>;
    fn read(&mut self, it: &Item) -> Result<Foreign, String>;
}

/// Where the sources are looked for: the person's home folder (a test's folder in tests), and the folders some apps
/// let a variable move (OpenCode's `XDG_DATA_HOME`, Pi's `PI_CODING_AGENT_DIR`), read only when the home is the
/// person's own.
#[derive(Debug, Clone)]
pub struct Places {
    pub home: PathBuf,
    pub xdg_data: Option<PathBuf>,
    pub pi_dir: Option<PathBuf>,
}

impl Places {
    pub fn of(home: Option<PathBuf>) -> Option<Places> {
        match home {
            Some(home) => Some(Places { home, xdg_data: None, pi_dir: None }),
            None => {
                let home = crate::agents::line_turn::user_home()?;
                let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
                Some(Places { home, xdg_data: var("XDG_DATA_HOME"), pi_dir: var("PI_CODING_AGENT_DIR") })
            }
        }
    }
}

/// The source for `app` on this computer, if it is there.
pub fn open(app: ImportApp, at: &Places, scratch: &Path) -> Option<Box<dyn Source>> {
    match app {
        ImportApp::Lumen => lumen1::Lumen1::open(&at.home).map(|s| Box::new(s) as Box<dyn Source>),
        ImportApp::T3code => t3code::T3Code::open(&at.home, scratch).map(|s| Box::new(s) as Box<dyn Source>),
        ImportApp::Claude => claude::Claude::open(&at.home).map(|s| Box::new(s) as Box<dyn Source>),
        ImportApp::Codex => codex::Codex::open(&at.home, scratch).map(|s| Box::new(s) as Box<dyn Source>),
        ImportApp::Opencode => {
            opencode::OpenCode::open(&at.home, scratch, at.xdg_data.clone()).map(|s| Box::new(s) as Box<dyn Source>)
        }
        ImportApp::Pi => pi::Pi::open(&at.home, at.pi_dir.clone()).map(|s| Box::new(s) as Box<dyn Source>),
        ImportApp::Unknown => None,
    }
}

/// The entries of a folder, unsorted; an error when it cannot be listed.
pub fn files_in(dir: &Path) -> Result<Vec<PathBuf>, String> {
    Ok(std::fs::read_dir(dir).map_err(|e| e.to_string())?.filter_map(|e| e.ok().map(|e| e.path())).collect())
}

/// A file as a source item: its time and size are its mark.
pub fn file_item(id: String, f: &Path) -> Option<Item> {
    let m = std::fs::metadata(f).ok()?;
    let at = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    Some(Item { id, at, mark: format!("{}:{at}", m.len()), file: Some(f.to_path_buf()) })
}

/// A copy of another app's SQLite database (with its write-ahead log, which holds what it wrote last), in the
/// engine's own folder, deleted when dropped. The app's own files are only read.
pub struct Copied(PathBuf);

impl Copied {
    pub fn open(file: &Path, scratch: &Path) -> Result<(Copied, rusqlite::Connection), String> {
        std::fs::create_dir_all(scratch).map_err(|e| e.to_string())?;
        let dir = scratch.join(new_id("copy"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let c = Copied(dir.clone());
        let to = dir.join("copy.sqlite");
        // Twice at most: the app may write its log while it is copied, and the second copy is read whatever it is.
        let mut last = String::new();
        for _ in 0..2 {
            std::fs::copy(file, &to).map_err(|e| e.to_string())?;
            let wal = PathBuf::from(format!("{}-wal", file.display()));
            let to_wal = PathBuf::from(format!("{}-wal", to.display()));
            let _ = std::fs::remove_file(&to_wal);
            if wal.is_file() {
                std::fs::copy(&wal, &to_wal).map_err(|e| e.to_string())?;
            }
            match rusqlite::Connection::open(&to) {
                Ok(db) => match db.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0)) {
                    Ok(s) if s == "ok" => {
                        let _ = db.execute_batch("PRAGMA query_only=1;");
                        return Ok((c, db));
                    }
                    Ok(s) => last = s,
                    Err(e) => last = e.to_string(),
                },
                Err(e) => last = e.to_string(),
            }
        }
        Err(last)
    }
}

impl Drop for Copied {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The import running now, or the last one since the engine started.
#[derive(Default)]
pub struct ImportRt {
    job: Mutex<Option<ImportJob>>,
    /// When progress was last sent.
    said: std::sync::atomic::AtomicI64,
    stop: Arc<AtomicBool>,
    running: AtomicBool,
}

/// What the engine reads sources in: the person's home, or a test's.
pub(crate) fn places(e: &Engine) -> Option<Places> {
    Places::of(e.import_home.clone())
}

fn scratch(e: &Engine) -> PathBuf {
    e.home().join("import-copies")
}

/// How many threads of `app` are in Lumen already, by source id → (thread, mark).
async fn known(e: &Engine, app: ImportApp) -> HashMap<String, (String, String)> {
    let a = app.as_str().to_string();
    e.store
        .read(move |db| {
            let mut st = db.prepare_cached("SELECT source_id, thread_id, mark FROM imports WHERE app=?1")?;
            let rows =
                st.query_map([a], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, String>(1)?, r.get::<_, String>(2)?))))?;
            let out: HashMap<String, (String, String)> = rows.filter_map(Result::ok).collect();
            Ok(out)
        })
        .await
        .unwrap_or_default()
}

/// Round 23 settings (polish 21): when a thread of `app` last came into Lumen, new or brought up to date (the
/// newest `at` in `imports`, which a thread's next import moves only when it brought something).
async fn last_at(e: &Engine, app: ImportApp) -> Option<Time> {
    let a = app.as_str().to_string();
    e.store
        .read(move |db| {
            let at: Option<i64> = db.query_row("SELECT MAX(at) FROM imports WHERE app=?1", [a], |r| r.get(0))?;
            Ok(at)
        })
        .await
        .ok()
        .flatten()
}

fn err(e: impl std::fmt::Display) -> ApiError {
    ApiError::new(ErrorCode::Internal, e.to_string())
}

impl Engine {
    pub(crate) async fn import_call(self: &Arc<Self>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        let r = match method {
            ImportSources::NAME => self.import_sources().await,
            ImportPlanGet::NAME => match serde_json::from_value::<ImportAppParams>(p) {
                Ok(p) => self.import_plan(p.app).await,
                Err(e) => Err(ApiError::bad(e.to_string())),
            },
            ImportStart::NAME => match serde_json::from_value::<ImportAppParams>(p) {
                Ok(p) => self.import_start(p.app).await,
                Err(e) => Err(ApiError::bad(e.to_string())),
            },
            ImportStop::NAME => match serde_json::from_value::<IdParams>(p) {
                Ok(p) => self.import_stop(&p.id),
                Err(e) => Err(ApiError::bad(e.to_string())),
            },
            _ => return None,
        };
        Some(r)
    }

    async fn import_sources(self: &Arc<Self>) -> ApiResult<Value> {
        let Some(at) = places(self) else {
            return Ok(serde_json::to_value(ImportSourcesReply::default()).expect("reply"));
        };
        let scratch = scratch(self);
        let found = tokio::task::spawn_blocking(move || {
            let mut out = vec![];
            for app in ImportApp::ALL {
                let Some(mut src) = open(app, &at, &scratch) else { continue };
                out.push((app, src.place(), look(app, src.as_mut())));
            }
            out
        })
        .await
        .map_err(err)?;
        let mut sources = vec![];
        for (app, place, looked) in found {
            let known = known(self, app).await;
            let last = last_at(self, app).await;
            let s = match looked {
                Ok((items, peek)) => {
                    if items.is_empty() {
                        continue;
                    }
                    let imported = items.iter().filter(|i| known.contains_key(&i.id)).count() as u32;
                    ImportSource {
                        app,
                        place,
                        threads: items.len() as u32,
                        imported,
                        newest: items.iter().map(|i| i.at).max(),
                        peek,
                        continues: matches!(
                            app,
                            ImportApp::Claude
                                | ImportApp::Codex
                                | ImportApp::Opencode
                                | ImportApp::Pi
                                | ImportApp::Lumen
                                | ImportApp::T3code
                        ),
                        problem: None,
                        last_at: last,
                    }
                }
                Err(why) => ImportSource {
                    app,
                    place,
                    threads: 0,
                    imported: 0,
                    newest: None,
                    peek: vec![],
                    continues: false,
                    problem: Some(if why == "newer" { ImportProblem::Newer } else { ImportProblem::Unreadable }),
                    last_at: last,
                },
            };
            sources.push(s);
        }
        let job = self.import.job.lock().expect("import").clone();
        Ok(serde_json::to_value(ImportSourcesReply { sources, job }).expect("reply"))
    }

    async fn import_plan(self: &Arc<Self>, app: ImportApp) -> ApiResult<Value> {
        let at = places(self).ok_or_else(|| ApiError::not_found("no home folder"))?;
        let scratch = scratch(self);
        let heads = tokio::task::spawn_blocking(move || -> Result<Vec<(String, Option<String>)>, String> {
            let mut src = open(app, &at, &scratch).ok_or("not here")?;
            let items = src.items()?;
            Ok(items.iter().map(|i| (i.id.clone(), src.head(i).ok().and_then(|h| h.folder))).collect())
        })
        .await
        .map_err(err)?
        .map_err(|e| {
            if e == "not here" { ApiError::not_found("that app's history is not on this computer") } else { err(e) }
        })?;
        let known = known(self, app).await;
        let home = places(self).map(|p| p.home);
        let mut by: HashMap<String, u32> = HashMap::new();
        let mut no_project = 0;
        for (_, folder) in &heads {
            match folder.as_deref().map(canon).filter(|f| !plain_place(f, home.as_deref())) {
                Some(f) => *by.entry(f).or_default() += 1,
                None => no_project += 1,
            }
        }
        let st = self.lock();
        let mut places: Vec<ImportPlace> = by
            .into_iter()
            .map(|(folder, threads)| {
                let gone = !Path::new(&folder).is_dir();
                let project = if gone { None } else { project_for(&st.projects, &folder) };
                let name = match &project {
                    Some(p) => p.name.clone(),
                    None => Path::new(&folder)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| folder.clone()),
                };
                ImportPlace { folder, threads, project_id: project.map(|p| p.id.clone()), name, gone }
            })
            .collect();
        drop(st);
        places.sort_by(|a, b| b.threads.cmp(&a.threads).then(a.folder.cmp(&b.folder)));
        let plan = ImportPlan {
            app,
            places,
            no_project,
            threads: heads.len() as u32,
            already: heads.iter().filter(|(id, _)| known.contains_key(id)).count() as u32,
        };
        Ok(serde_json::to_value(plan).expect("plan"))
    }

    fn import_stop(&self, id: &str) -> ApiResult<Value> {
        let job = self.import.job.lock().expect("import").clone();
        match job {
            Some(j) if j.id == id => {
                self.import.stop.store(true, Ordering::SeqCst);
                Ok(serde_json::json!({}))
            }
            _ => Err(ApiError::not_found("no such import")),
        }
    }

    async fn import_start(self: &Arc<Self>, app: ImportApp) -> ApiResult<Value> {
        if app == ImportApp::Unknown {
            return Err(ApiError::bad("unknown app"));
        }
        let at = places(self).ok_or_else(|| ApiError::not_found("no home folder"))?;
        if self.import.running.swap(true, Ordering::SeqCst) {
            return Err(ApiError::conflict("an import is running"));
        }
        self.import.stop.store(false, Ordering::SeqCst);
        let job = ImportJob {
            id: new_id("imp"),
            app,
            state: ImportState::Reading,
            started_at: now_ms(),
            ended_at: None,
            total: 0,
            done: 0,
            added: 0,
            updated: 0,
            projects: 0,
            skipped: vec![],
            error: None,
        };
        *self.import.job.lock().expect("import") = Some(job.clone());
        let e = self.clone();
        let j = job.clone();
        tokio::spawn(async move {
            let ended = e.import_run(j, at).await;
            e.import.running.store(false, Ordering::SeqCst);
            e.import_said(ended, true);
        });
        Ok(serde_json::to_value(ImportJobReply { job }).expect("reply"))
    }

    /// Keeps the job's state, and sends it (at most about four a second unless `now`).
    fn import_said(&self, job: ImportJob, now: bool) {
        *self.import.job.lock().expect("import") = Some(job.clone());
        let t = now_ms();
        if !now && t - self.import.said.load(Ordering::Relaxed) < 250 {
            return;
        }
        self.import.said.store(t, Ordering::Relaxed);
        self.lock().emit(Event::Import(ImportEvent { job }));
    }

    async fn import_run(self: &Arc<Self>, mut job: ImportJob, at: Places) -> ImportJob {
        let app = job.app;
        let known = known(self, app).await;
        let scratch = scratch(self);
        let stop = self.import.stop.clone();
        // The reader: one item at a time, a few ahead of the writer at most.
        let (tx, mut rx) = tokio::sync::mpsc::channel::<Read>(8);
        let marks: HashMap<String, String> = known.iter().map(|(k, (_, m))| (k.clone(), m.clone())).collect();
        let reader_stop = stop.clone();
        let reader = std::thread::Builder::new().name("lumen-import".into()).spawn(move || {
            let Some(mut src) = open(app, &at, &scratch) else {
                let _ = tx.blocking_send(Read::Failed("that app's history is not on this computer".into()));
                return;
            };
            let items = match src.items() {
                Ok(i) => i,
                Err(e) => {
                    let _ = tx.blocking_send(Read::Failed(e));
                    return;
                }
            };
            if tx.blocking_send(Read::Total(items.len() as u32)).is_err() {
                return;
            }
            for it in items {
                if reader_stop.load(Ordering::SeqCst) {
                    return;
                }
                let msg = if marks.get(&it.id) == Some(&it.mark) {
                    Read::Same
                } else {
                    match src.read(&it) {
                        Ok(f) => Read::Thread(Box::new(f), it.mark.clone()),
                        Err(_) => Read::Bad,
                    }
                };
                if tx.blocking_send(msg).is_err() {
                    return;
                }
            }
        });
        if let Err(e) = reader {
            job.state = ImportState::Failed;
            job.error = Some(e.to_string());
            job.ended_at = Some(now_ms());
            return job;
        }
        let mut skips: HashMap<ImportSkipWhy, u32> = HashMap::new();
        let mut folders: HashMap<String, Option<Id>> = HashMap::new();
        let home = places(self).map(|p| p.home);
        let mut written = 0u32;
        while let Some(msg) = rx.recv().await {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            match msg {
                Read::Failed(e) => {
                    job.state = ImportState::Failed;
                    job.error = Some(e);
                    break;
                }
                Read::Total(n) => {
                    job.total = n;
                    job.state = ImportState::Writing;
                    self.import_said(job.clone(), true);
                    continue;
                }
                Read::Same => {}
                Read::Bad => *skips.entry(ImportSkipWhy::Unreadable).or_default() += 1,
                Read::Thread(f, mark) => {
                    let had = known.get(&f.source_id).map(|(t, _)| t.clone());
                    match self.import_one(app, *f, mark, had, &mut folders, home.as_deref(), &mut job).await {
                        Did::Added => {
                            job.added += 1;
                            written += 1;
                        }
                        Did::Updated => {
                            job.updated += 1;
                            written += 1;
                        }
                        Did::Same => {}
                        Did::Skipped(why) => *skips.entry(why).or_default() += 1,
                    }
                }
            }
            job.done += 1;
            job.skipped = skip_list(&skips);
            self.import_said(job.clone(), false);
            // A pace the app's lists keep up with, and the store's queue kept short.
            if written > 0 && written.is_multiple_of(25) {
                self.store.flush().await;
                tokio::time::sleep(Duration::from_millis(40)).await;
            }
        }
        self.store.flush().await;
        job.skipped = skip_list(&skips);
        if job.state != ImportState::Failed {
            job.state = if stop.load(Ordering::SeqCst) { ImportState::Stopped } else { ImportState::Done };
        }
        job.ended_at = Some(now_ms());
        job
    }

    /// One thread read from a source, written: new, or what is new in it added.
    #[allow(clippy::too_many_arguments)]
    async fn import_one(
        self: &Arc<Self>,
        app: ImportApp,
        f: Foreign,
        mark: String,
        had: Option<String>,
        folders: &mut HashMap<String, Option<Id>>,
        home: Option<&Path>,
        job: &mut ImportJob,
    ) -> Did {
        if f.side {
            return Did::Skipped(ImportSkipWhy::Side);
        }
        if f.messages() == 0 {
            return Did::Skipped(ImportSkipWhy::Empty);
        }
        if let Some(tid) = had {
            return self.import_more(app, f, mark, &tid).await;
        }
        // Its project: the one for its folder, or a new one; none for a folder that is gone, the home folder or a root.
        let folder = f.folder.as_deref().map(canon).filter(|x| !plain_place(x, home));
        let project_id = match &folder {
            None => None,
            Some(x) => match folders.get(x) {
                Some(p) => p.clone(),
                None => {
                    let p = self.project_for_import(x, job).await;
                    folders.insert(x.clone(), p.clone());
                    p
                }
            },
        };
        let now = now_ms();
        let title = f.title_or_first();
        let created = if f.created > 0 { f.created } else { now };
        let updated = f.updated.max(created);
        let (resumable, kept_folder) = {
            let st = self.lock();
            let run_in = project_id.as_ref().and_then(|p| st.projects.get(p)).map(|p| p.path.clone());
            let same = match (&f.cwd, &run_in) {
                (Some(c), Some(r)) => crate::engine::same_path(&canon(c), r),
                _ => false,
            };
            let resumable = f.session.is_some() && model::resumes(&f.agent) && (f.agent == "codex" || same);
            let kept =
                f.cwd.clone().filter(|c| run_in.as_deref().is_none_or(|r| !crate::engine::same_path(&canon(c), r)));
            (resumable, kept)
        };
        let tid = new_id("t");
        let mut entries = Vec::with_capacity(f.entries.len() + 1);
        let mut notice = NoticeEntry::new(model::entry_id(app, &f.source_id, "imported"), created, Notice::Imported);
        notice.detail = Some(app.as_str().to_string());
        notice.agent_id = Some(f.agent.clone());
        entries.push(Entry::Notice(notice));
        entries.extend(f.entries);
        let shell = ThreadShell {
            fast_models: vec![],
            id: tid.clone(),
            project_id: project_id.clone(),
            machine_id: self.info.machine_id.clone(),
            title,
            agent_id: f.agent.clone(),
            model: f.model.clone(),
            effort: None,
            access: self.lock().settings.default_access,
            branch: None,
            created_at: created,
            updated_at: updated,
            run: RunState::Idle,
            attention: Attention::none(updated),
            unread: false,
            done: true,
            snoozed_until: None,
            change: None,
            queued: 0,
            pinned: false,
            worktree: None,
            forked_from: None,
            pr: None,
            ahead: None,
            memory_off: false,
            memory_given: None,
            memory_left: 0,
            preview: None,
            schedule_id: None,
            waiting_on: None,
            quiet_since: None,
            agent_wait: None,
            archived: false,
            tags: vec![],
            folder: None,
            context: None,
            can_compact: false,
            compacting: false,
            compact_window: None,
            lumen_tools: None,
            pr_watch: None,
            undone_at: None,
            side_of: None,
            imported: Some(ImportedFrom { app, at: now, resumable, folder: kept_folder }),
        };
        let mut rec = ThreadRecord::new(shell);
        rec.next_ord = entries.len() as i64;
        if resumable {
            rec.session = f.session.clone();
            rec.session_agent = Some(f.agent.clone());
        } else {
            rec.brief = true;
        }
        // Entries first, then the record, then the key: a stop between them leaves no half thread.
        self.store.put_fresh_entries(&tid, 0, entries);
        {
            let mut st = self.lock();
            st.threads.insert(tid.clone(), crate::engine::ThreadRt { rec, run: None, busy: false });
            st.emit_shell(&self.store, &tid, true);
        }
        self.import_key(app, &f.source_id, &tid, &mark);
        Did::Added
    }

    /// A thread imported before whose source has changed: what is new in it added, what changed in it replaced.
    async fn import_more(self: &Arc<Self>, app: ImportApp, f: Foreign, mark: String, tid: &str) -> Did {
        {
            let st = self.lock();
            match st.threads.get(tid) {
                None => return Did::Skipped(ImportSkipWhy::Deleted),
                // Carried on in Lumen: its history here is newer than the source's.
                Some(t) if t.rec.last_text.is_some() || t.rec.shell.run != RunState::Idle => {
                    return Did::Skipped(ImportSkipWhy::CarriedOn);
                }
                Some(_) => {}
            }
        }
        let t = tid.to_string();
        let have: HashMap<String, i64> = self
            .store
            .read(move |db| {
                let mut st = db.prepare_cached("SELECT id, ord FROM entries WHERE thread_id=?1")?;
                let rows = st.query_map([t], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
                let out: HashMap<String, i64> = rows.filter_map(Result::ok).collect();
                Ok(out)
            })
            .await
            .unwrap_or_default();
        let mut st = self.lock();
        let Some(t) = st.threads.get_mut(tid) else { return Did::Skipped(ImportSkipWhy::Deleted) };
        let mut added = 0;
        for e in f.entries {
            let Some(id) = e.id() else { continue };
            match have.get(id) {
                Some(ord) => self.store.put_entry(tid, *ord, &e),
                None => {
                    self.store.put_entry(tid, t.rec.next_ord, &e);
                    t.rec.next_ord += 1;
                    added += 1;
                }
            }
        }
        if f.updated > t.rec.shell.updated_at {
            t.rec.shell.updated_at = f.updated;
        }
        if let Some(m) = f.model.filter(|_| t.rec.shell.model.is_none()) {
            t.rec.shell.model = Some(m);
        }
        st.emit_shell(&self.store, tid, true);
        drop(st);
        self.import_key(app, &f.source_id, tid, &mark);
        if added > 0 { Did::Updated } else { Did::Same }
    }

    fn import_key(&self, app: ImportApp, source_id: &str, tid: &str, mark: &str) {
        let (a, s, t, m, at) =
            (app.as_str().to_string(), source_id.to_string(), tid.to_string(), mark.to_string(), now_ms());
        self.store.write(move |db| {
            db.prepare_cached(
                "INSERT INTO imports(app, source_id, thread_id, mark, at) VALUES(?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(app, source_id) DO UPDATE SET thread_id=excluded.thread_id, mark=excluded.mark,
                 at=CASE WHEN imports.mark=excluded.mark THEN imports.at ELSE excluded.at END",
            )?
            .execute(rusqlite::params![a, s, t, m, at])?;
            Ok(())
        });
    }

    /// The project for a folder an import found: the one that is it or holds it, else a new one; none when the
    /// folder is not on this computer any more.
    async fn project_for_import(self: &Arc<Self>, folder: &str, job: &mut ImportJob) -> Option<Id> {
        if !Path::new(folder).is_dir() {
            return None;
        }
        if let Some(p) = project_for(&self.lock().projects, folder) {
            return Some(p.id.clone());
        }
        match self.project_add(ProjectAddParams { path: folder.to_string(), name: None }).await {
            Ok(v) => {
                job.projects += 1;
                v["project"]["id"].as_str().map(str::to_string)
            }
            Err(_) => project_for(&self.lock().projects, folder).map(|p| p.id.clone()),
        }
    }
}

/// The project a folder belongs to: the one at it, else the nearest one that holds it.
fn project_for<'a>(projects: &'a HashMap<Id, Project>, folder: &str) -> Option<&'a Project> {
    let sep = |c: char| c == '/' || c == '\\';
    projects
        .values()
        .filter(|p| {
            crate::engine::same_path(&p.path, folder)
                || (folder.len() > p.path.len()
                    && crate::engine::same_path(&folder[..p.path.len()], &p.path)
                    && folder[p.path.len()..].starts_with(sep))
        })
        .max_by_key(|p| p.path.len())
}

/// A folder as its project would have it: absolute, links followed, where it is there.
fn canon(folder: &str) -> String {
    match std::fs::canonicalize(folder) {
        Ok(p) => crate::proc::display_path(&p),
        Err(_) => folder.to_string(),
    }
}

/// A folder that is no project: the home folder itself, or a disk's root.
fn plain_place(folder: &str, home: Option<&Path>) -> bool {
    let f = folder.trim_end_matches(['/', '\\']);
    // On Windows canonicalize gives the home folder a \\?\ prefix that a session's folder never has: shown plain
    // (proc::display_path) it is the home folder again, not one big project (round 15 join, Sam's PC).
    let home = home.map(|h| std::fs::canonicalize(h).map(|c| crate::proc::display_path(&c)).unwrap_or_else(|_| h.to_string_lossy().into_owned()));
    let home = home.as_deref();
    f.is_empty()
        || (f.len() <= 3 && f.ends_with(':'))
        || home.is_some_and(|h| crate::engine::same_path(f, h.trim_end_matches(['/', '\\'])))
}

fn skip_list(s: &HashMap<ImportSkipWhy, u32>) -> Vec<ImportSkip> {
    let mut v: Vec<ImportSkip> = s.iter().map(|(why, count)| ImportSkip { why: *why, count: *count }).collect();
    v.sort_by(|a, b| b.count.cmp(&a.count).then(a.why.as_str().cmp(b.why.as_str())));
    v
}

/// The items of a source and its newest few read for a look.
fn look(app: ImportApp, src: &mut dyn Source) -> Result<(Vec<Item>, Vec<ImportPeek>), String> {
    let _ = app;
    let mut items = src.items()?;
    items.sort_by_key(|i| std::cmp::Reverse(i.at));
    let mut peek = vec![];
    for it in items.iter().take(IMPORT_PREVIEW * 3) {
        if peek.len() >= IMPORT_PREVIEW {
            break;
        }
        if let Ok(f) = src.read(it)
            && !f.side
            && f.messages() > 0
        {
            peek.push(ImportPeek {
                title: f.title_or_first(),
                at: if f.updated > 0 { f.updated } else { it.at },
                folder: f.folder.clone(),
                messages: f.messages(),
            });
        }
    }
    peek.sort_by_key(|p| std::cmp::Reverse(p.at));
    Ok((items, peek))
}

enum Read {
    Total(u32),
    Same,
    Bad,
    Thread(Box<Foreign>, String),
    Failed(String),
}

enum Did {
    Added,
    Updated,
    Same,
    Skipped(ImportSkipWhy),
}
