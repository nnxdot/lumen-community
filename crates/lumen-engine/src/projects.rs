//! A project's own parts (`docs/PROJECTS.md`, round 9, lane projects).
//!
//! - A new project by cloning a repository or by making a folder, on this computer, inside the folder she chose here
//!   for new projects ("where new projects go"). Only the computer's own app may name another folder; a phone or
//!   another computer of hers never names a path. A clone is a job: git's own output as it comes, and Stop.
//! - Her scripts for a project, a worktree's setup run before its agent starts, the Run key's terminal, and each
//!   worktree's own port. A script is a command run with her rights: only she sets one (the computer's own app, a
//!   device of her set, or another computer of hers passing on her device's request). Lumen's tools for agents and
//!   bots call the engine with no connection of their own, so they can never set one; a guest is refused before it
//!   gets here. Nothing a repository holds runs by itself: `.lumen/worktree.json` is only shown as a suggestion.
//! - The Always Allowed list: what she allowed "always in this project", shown and taken back.
//! - Round 26 (`moving.rs`): a thread with no project made a project of its folder, and a project moved to another
//!   computer of hers.

mod moving;
pub use moving::{move_id, read_status, safe_rel, size_words};

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use lumen_proto::*;
use serde_json::Value;
use tokio::{io::AsyncReadExt, sync::watch};

use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    terminal::ScriptRun,
    util::{new_id, now_ms},
};

/// Clones running at once on one computer.
const CLONES_MOST: usize = 3;
/// How long a clone may take before it is stopped.
const CLONE_LIMIT: Duration = Duration::from_secs(30 * 60);
/// How long an ended clone stays listed.
const JOB_KEPT_MS: i64 = 10 * 60 * 1000;
/// The most characters of one line of a clone's output.
const LINE_CHARS: usize = 400;
/// The least time between two `project.job` events of one clone while it prints.
const JOB_GAP: Duration = Duration::from_millis(150);

/// This computer's clones, and the test's git settings.
#[derive(Default)]
pub(crate) struct ProjectsSt {
    jobs: Vec<JobRec>,
    /// `-c` settings given to git clone after Lumen's own: for tests only (`Config::clone_config`).
    clone_config: Vec<String>,
    /// No app started this engine: where new projects go is the suggested folder until chosen.
    home_default: bool,
    /// Round 26: projects coming from another computer of hers, while they are unpacked and checked, by move id.
    moves_in: std::collections::HashMap<Id, moving::MoveIn>,
}

impl ProjectsSt {
    pub fn new(clone_config: Vec<String>, home_default: bool) -> ProjectsSt {
        ProjectsSt { jobs: Vec::new(), clone_config, home_default, moves_in: Default::default() }
    }
}

struct JobRec {
    job: ProjectJob,
    stop: Option<watch::Sender<bool>>,
}

/// Who asks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Her {
    /// This computer's own app.
    Here,
    /// A device of her set, or another computer of hers passing a request on.
    Hers,
}

fn unauthorized(m: impl Into<String>) -> ApiError {
    ApiError::new(ErrorCode::Unauthorized, m)
}

fn params<T: serde::de::DeserializeOwned>(v: Value) -> ApiResult<T> {
    let v = if v.is_null() { Value::Object(Default::default()) } else { v };
    serde_json::from_value(v).map_err(|e| ApiError::bad(e.to_string()))
}

fn ok<T: serde::Serialize>(v: T) -> ApiResult<Value> {
    Ok(serde_json::to_value(v).expect("reply serializes"))
}

/// What a clone's source is: an address git fetches over the network, or a folder on this computer.
#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    Remote(String),
    Local(String),
}

/// Reads what she typed as a repository: https://, ssh://, git@host:path, owner/name (GitHub), and (`here`, the
/// computer's own app) a folder on this computer or a file:// address.
pub fn read_source(typed: &str, here: bool) -> Result<Source, &'static str> {
    let s = typed.trim();
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-~+@:/%".contains(c);
    if s.is_empty() || s.len() > 2_000 || s.starts_with('-') {
        return Err("That isn't a repository's address.");
    }
    if let Some(rest) = s.strip_prefix("https://").or_else(|| s.strip_prefix("ssh://")) {
        if rest.is_empty() || !rest.chars().all(plain) || !rest.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        {
            return Err("That isn't a repository's address.");
        }
        return Ok(Source::Remote(s.to_string()));
    }
    if let Some(rest) = s.strip_prefix("git@") {
        let (host, path) = rest.split_once(':').ok_or("That isn't a repository's address.")?;
        let host_ok = !host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c));
        if !host_ok || path.is_empty() || !path.chars().all(plain) || path.starts_with('-') {
            return Err("That isn't a repository's address.");
        }
        return Ok(Source::Remote(s.to_string()));
    }
    if let Some((owner, name)) = s.split_once('/')
        && !owner.is_empty()
        && !name.is_empty()
        && owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
        && !owner.starts_with('-')
        && name != "."
        && name != ".."
    {
        let name = name.strip_suffix(".git").unwrap_or(name);
        return Ok(Source::Remote(format!("https://github.com/{owner}/{name}.git")));
    }
    if s.starts_with("file://") || Path::new(s).is_absolute() {
        if !here {
            return Err("Only the computer's own app can clone from a folder on it.");
        }
        return Ok(Source::Local(s.to_string()));
    }
    Err("That isn't a repository's address: https://, ssh://, git@ or owner/name.")
}

/// The folder a clone goes into by default: the repository's last part without `.git`.
pub fn repo_folder_name(source: &str) -> String {
    let s = source.trim().trim_end_matches(['/', '\\']);
    let last = s.rsplit(['/', '\\', ':']).next().unwrap_or(s);
    let last = last.strip_suffix(".git").unwrap_or(last);
    if last.is_empty() { "project".into() } else { last.to_string() }
}

/// A new folder's name as she gave it: one part, never `.` or `..`, no slash, no character a Mac, a PC or Linux
/// refuses.
pub fn folder_name(name: &str) -> ApiResult<String> {
    let n = name.trim();
    let bad = n.is_empty()
        || n == "."
        || n == ".."
        || n.chars().count() > 100
        || n.chars().any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
        || n.ends_with('.')
        || n.ends_with(' ');
    if bad {
        return Err(ApiError::bad("A folder's name is one part, with no slash and none of : * ? \" < > |"));
    }
    Ok(n.to_string())
}

/// The scripts as she gave them, checked: names one line and unique, commands not empty, one setup at most.
pub fn checked_scripts(v: Vec<ProjectScript>) -> ApiResult<Vec<ProjectScript>> {
    if v.len() > SCRIPTS_MOST {
        return Err(ApiError::bad(format!("a project keeps at most {SCRIPTS_MOST} scripts")));
    }
    let mut out: Vec<ProjectScript> = Vec::new();
    for s in v {
        let name = s.name.trim().to_string();
        let command = s.command.trim().to_string();
        if name.is_empty() || name.chars().count() > SCRIPT_NAME_CHARS || name.chars().any(char::is_control) {
            return Err(ApiError::bad(format!("a script's name is one line of at most {SCRIPT_NAME_CHARS} characters")));
        }
        if command.is_empty() || command.chars().count() > SCRIPT_COMMAND_CHARS || command.contains('\0') {
            return Err(ApiError::bad(format!("a script's command is 1 to {SCRIPT_COMMAND_CHARS} characters")));
        }
        if out.iter().any(|o| o.name.to_lowercase() == name.to_lowercase()) {
            return Err(ApiError::bad(format!("two scripts are called {name}")));
        }
        if s.setup && out.iter().any(|o| o.setup) {
            return Err(ApiError::bad("a project has one setup script"));
        }
        out.push(ProjectScript { name, command, setup: s.setup });
    }
    Ok(out)
}

/// What a repository's `.lumen/worktree.json` suggests: its `setup` and `run`, never run and never kept.
pub fn suggested_in(folder: &Path) -> Vec<ProjectScript> {
    let file = folder.join(".lumen").join("worktree.json");
    let Ok(meta) = std::fs::metadata(&file) else { return vec![] };
    if !meta.is_file() || meta.len() > 64 * 1024 {
        return vec![];
    }
    let Some(v) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
        return vec![];
    };
    let mut out = Vec::new();
    for (key, name, setup) in [("setup", "Setup", true), ("run", "Run", false)] {
        if let Some(c) = v.get(key).and_then(Value::as_str).map(str::trim).filter(|c| !c.is_empty())
            && c.chars().count() <= SCRIPT_COMMAND_CHARS
        {
            out.push(ProjectScript { name: name.into(), command: c.to_string(), setup });
        }
    }
    out
}

/// Where a computer offers to put new projects the first time: a folder of code that is there already, else
/// `~/Projects`.
fn suggested_home() -> PathBuf {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    for n in ["Developer", "Projects", "Code", "code", "src"] {
        let p = home.join(n);
        if p.is_dir() {
            return p;
        }
    }
    home.join("Projects")
}

/// The first worktree port no thread of this computer has.
pub(crate) fn free_port(st: &State) -> u16 {
    let taken: std::collections::HashSet<u16> =
        st.threads.values().filter_map(|t| t.rec.shell.worktree.as_ref().and_then(|w| w.port)).collect();
    let mut p = WORKTREE_FIRST_PORT;
    while taken.contains(&p) && p < u16::MAX - WORKTREE_PORT_STEP {
        p += WORKTREE_PORT_STEP;
    }
    p
}

impl State {
    /// What a thread's scripts and terminals are given: a worktree's port and folders.
    pub(crate) fn script_env(&self, tid: &str) -> Vec<(String, String)> {
        let Some(t) = self.threads.get(tid) else { return vec![] };
        let Some(w) = &t.rec.shell.worktree else { return vec![] };
        let mut v = vec![("LUMEN_WORKTREE_PATH".to_string(), w.path.clone())];
        if let Some(p) = t.rec.shell.project_id.as_ref().and_then(|p| self.projects.get(p)) {
            v.push(("LUMEN_ROOT_PATH".into(), p.path.clone()));
        }
        if let Some(port) = w.port {
            v.push(("PORT".into(), port.to_string()));
            v.push(("LUMEN_PORT".into(), port.to_string()));
        }
        v
    }
}

impl Engine {
    /// Who a connection is, for what only she may do. Lumen's tools (agents and bots) have no connection of their
    /// own; a guest and a device outside her set are not her.
    fn her(&self, conn: u64) -> ApiResult<Her> {
        let st = self.lock();
        let Some(c) = st.conns.get(&conn) else {
            return Err(unauthorized("Only she sets up projects and their scripts, never an agent or a bot."));
        };
        if st.set.is_peer_conn(conn) {
            return Ok(Her::Hers);
        }
        match c.device.as_deref() {
            None => Ok(Her::Here),
            Some(d) if st.set.is_member(d) => Ok(Her::Hers),
            Some(_) => Err(unauthorized("A guest can use this computer's threads, nothing else.")),
        }
    }

    fn home_file(&self) -> PathBuf {
        self.home.join("projects-home.json")
    }

    fn projects_home(&self) -> ProjectsHome {
        let folder = std::fs::read_to_string(self.home_file())
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.get("folder").and_then(Value::as_str).map(str::to_string))
            .filter(|f| Path::new(f).is_absolute());
        let suggested = crate::proc::display_path(&suggested_home());
        let folder = folder.or_else(|| self.lock().projects_more.home_default.then(|| suggested.clone()));
        ProjectsHome { folder, suggested }
    }

    /// Handles a method of PROJECTS.md; `None` for any other.
    pub(crate) async fn projects_call(self: &Arc<Self>, conn: u64, method: &str, p: Value) -> Option<ApiResult<Value>> {
        Some(match method {
            ProjectHome::NAME => self.her(conn).and_then(|_| ok(self.projects_home())),
            ProjectHomeSet::NAME => self.home_set(conn, p),
            ProjectClone::NAME => self.clone_start(conn, p).await,
            ProjectMake::NAME => self.folder_make(conn, p).await,
            ProjectJobs::NAME => self.her(conn).and_then(|_| {
                let mut st = self.lock();
                let now = now_ms();
                st.projects_more.jobs.retain(|j| j.job.ended_at.is_none_or(|e| now - e < JOB_KEPT_MS));
                ok(ProjectJobsReply { jobs: st.projects_more.jobs.iter().map(|j| j.job.clone()).collect() })
            }),
            ProjectJobStop::NAME => self.her(conn).and_then(|_| {
                let p: IdParams = params(p)?;
                let st = self.lock();
                let j = st.projects_more.jobs.iter().find(|j| j.job.id == p.id).ok_or_else(|| ApiError::not_found("no such job"))?;
                if let Some(tx) = &j.stop {
                    let _ = tx.send(true);
                }
                ok(Empty {})
            }),
            ProjectScripts::NAME => self.scripts_set(conn, p),
            ProjectSuggested::NAME => self.her(conn).and_then(|_| {
                let p: IdParams = params(p)?;
                let path = self.lock().projects.get(&p.id).map(|x| x.path.clone()).ok_or_else(|| ApiError::not_found("no such project"))?;
                ok(ProjectSuggestedReply { scripts: suggested_in(Path::new(&path)) })
            }),
            ProjectRun::NAME => self.script_run(conn, p),
            ProjectGrants::NAME => self.her(conn).and_then(|_| {
                let p: IdParams = params(p)?;
                let st = self.lock();
                if !st.projects.contains_key(&p.id) {
                    return Err(ApiError::not_found("no such project"));
                }
                let mut grants: Vec<ProjectGrant> = st
                    .grants
                    .iter()
                    .filter(|g| g.0 == "project" && g.1 == p.id)
                    .map(|g| ProjectGrant { tool: tool_of(&g.2), key: g.3.clone() })
                    .collect();
                grants.sort_by(|a, b| a.tool.as_str().cmp(b.tool.as_str()).then_with(|| a.key.cmp(&b.key)));
                ok(ProjectGrantsReply { grants })
            }),
            // Round 26 (moving.rs).
            ProjectFromThread::NAME => self.from_thread(conn, p).await,
            ProjectMovePlanGet::NAME => self.move_plan(conn, p).await,
            ProjectMove::NAME => self.move_start(conn, p).await,
            ProjectReceive::NAME => self.receive(conn, p).await,
            ProjectGrantRemove::NAME => self.her(conn).and_then(|_| {
                let p: ProjectGrantRemoveParams = params(p)?;
                let mut st = self.lock();
                let g = ("project".to_string(), p.id.clone(), p.tool.as_str().to_string(), p.key.clone());
                if !st.grants.remove(&g) {
                    return Err(ApiError::not_found("no such answer"));
                }
                self.store.delete_grant("project", &p.id, p.tool.as_str(), &p.key);
                ok(Empty {})
            }),
            _ => return None,
        })
    }

    fn home_set(&self, conn: u64, p: Value) -> ApiResult<Value> {
        if self.her(conn)? != Her::Here {
            return Err(unauthorized("Where new projects go is chosen at the computer itself, in its own Lumen."));
        }
        let p: ProjectHomeSetParams = params(p)?;
        let f = PathBuf::from(p.folder.trim());
        if !f.is_absolute() {
            return Err(ApiError::bad("the folder must be a whole path"));
        }
        std::fs::create_dir_all(&f).map_err(|e| ApiError::bad(format!("{}: {e}", f.display())))?;
        let f = crate::proc::real_path(&f).unwrap_or(f);
        if !f.is_dir() {
            return Err(ApiError::bad(format!("{} is not a folder", f.display())));
        }
        let json = serde_json::json!({ "folder": crate::proc::display_path(&f) });
        crate::util::create_private(&self.home_file())
            .and_then(|mut f| std::io::Write::write_all(&mut f, json.to_string().as_bytes()))
            .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
        ok(self.projects_home())
    }

    /// The folder a new project goes in: the one she named here (only the computer's own app), else where new
    /// projects go, which she must have chosen at the computer.
    fn parent_for(&self, who: Her, parent: Option<String>) -> ApiResult<PathBuf> {
        if let Some(p) = parent.filter(|p| !p.trim().is_empty()) {
            if who != Her::Here {
                return Err(unauthorized("A new project from another device goes where new projects go on that computer."));
            }
            let p = PathBuf::from(p.trim());
            if !p.is_absolute() || !p.is_dir() {
                return Err(ApiError::not_found(format!("there is no folder {}", p.display())));
            }
            return Ok(p);
        }
        let Some(f) = self.projects_home().folder else {
            return Err(ApiError::new(
                ErrorCode::Unavailable,
                format!("Choose where new projects go on {} first, in its own Lumen: Settings, Projects.", self.lock().machine.name),
            ));
        };
        let f = PathBuf::from(f);
        std::fs::create_dir_all(&f).map_err(|e| ApiError::bad(format!("{}: {e}", f.display())))?;
        Ok(f)
    }

    async fn folder_make(self: &Arc<Self>, conn: u64, p: Value) -> ApiResult<Value> {
        let who = self.her(conn)?;
        let p: ProjectMakeParams = params(p)?;
        let name = folder_name(&p.name)?;
        let dest = self.parent_for(who, p.parent)?.join(&name);
        if std::fs::symlink_metadata(&dest).is_ok() {
            return Err(ApiError::conflict(format!("there is already a {name} there")));
        }
        std::fs::create_dir(&dest).map_err(|e| ApiError::bad(format!("{}: {e}", dest.display())))?;
        let r = self.project_add(ProjectAddParams { path: dest.to_string_lossy().into_owned(), name: None }).await;
        if r.is_err() {
            let _ = std::fs::remove_dir(&dest);
        }
        r
    }

    async fn clone_start(self: &Arc<Self>, conn: u64, p: Value) -> ApiResult<Value> {
        let who = self.her(conn)?;
        let p: ProjectCloneParams = params(p)?;
        let source = read_source(&p.source, who == Her::Here).map_err(ApiError::bad)?;
        let typed = p.source.trim().to_string();
        let name = folder_name(&p.name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| repo_folder_name(&typed)))?;
        let dest = self.parent_for(who, p.parent)?.join(&name);
        if std::fs::symlink_metadata(&dest).is_ok() {
            return Err(ApiError::conflict(format!("there is already a {name} there")));
        }
        let (stop_tx, stop_rx) = watch::channel(false);
        let job = {
            let mut st = self.lock();
            if st.projects_more.jobs.iter().filter(|j| j.job.state == ProjectJobState::Working).count() >= CLONES_MOST {
                return Err(ApiError::conflict(format!("at most {CLONES_MOST} clones run at once")));
            }
            if st.projects_more.jobs.iter().any(|j| j.job.state == ProjectJobState::Working && Path::new(&j.job.path) == dest) {
                return Err(ApiError::conflict(format!("{name} is being cloned already")));
            }
            let job = ProjectJob {
                id: new_id("pj"),
                kind: ProjectJobKind::Clone,
                machine_id: self.info.machine_id.clone(),
                source: typed,
                path: crate::proc::display_path(&dest),
                state: ProjectJobState::Working,
                started_at: now_ms(),
                ended_at: None,
                output: vec![],
                project_id: None,
                words: None,
            };
            st.projects_more.jobs.push(JobRec { job: job.clone(), stop: Some(stop_tx) });
            st.emit(Event::ProjectJob(ProjectJobEvent { job: job.clone() }));
            job
        };
        let e = self.clone();
        let id = job.id.clone();
        tokio::spawn(async move { e.clone_run(id, source, dest, stop_rx).await });
        ok(ProjectJobReply { job })
    }

    fn clone_change(&self, id: &str, f: impl FnOnce(&mut ProjectJob)) {
        let mut st = self.lock();
        let Some(j) = st.projects_more.jobs.iter_mut().find(|j| j.job.id == id) else { return };
        f(&mut j.job);
        let job = j.job.clone();
        if job.state != ProjectJobState::Working {
            j.stop = None;
        }
        st.emit(Event::ProjectJob(ProjectJobEvent { job }));
    }

    async fn clone_run(self: Arc<Self>, id: Id, source: Source, dest: PathBuf, mut stop: watch::Receiver<bool>) {
        let no_hooks = self.home.join("no-hooks");
        let _ = std::fs::create_dir_all(&no_hooks);
        let (url, file) = match &source {
            Source::Remote(u) => (u.clone(), "never"),
            Source::Local(u) => (u.clone(), "always"),
        };
        let mut args: Vec<String> = vec![
            "-c".into(),
            "protocol.ext.allow=never".into(),
            "-c".into(),
            format!("protocol.file.allow={file}"),
            "-c".into(),
            format!("core.hooksPath={}", no_hooks.display()),
        ];
        for c in self.lock().projects_more.clone_config.clone() {
            args.push("-c".into());
            args.push(c);
        }
        args.extend(["clone", "--progress", "--no-recurse-submodules", "--", &url].map(String::from));
        args.push(dest.to_string_lossy().into_owned());
        let parent = dest.parent().map(Path::to_path_buf).unwrap_or_else(std::env::temp_dir);
        let mut env = vec![
            ("GIT_TERMINAL_PROMPT".to_string(), Some("0".to_string())),
            ("LC_ALL".to_string(), Some("C".to_string())),
        ];
        // Round 15: a private repository on GitHub clones with Lumen's own sign-in, for this one process (as gh's
        // `auth setup-git` let it before, without a git setting kept).
        if matches!(source, Source::Remote(_)) {
            for (k, v) in self.git_push_env().await {
                env.push((k, v.into_string().ok()));
            }
        }
        let (mut child, tree) = match crate::proc::spawn(Path::new("git"), &args, &parent, &env) {
            Ok(x) => x,
            Err(e) => {
                let words = format!("Git didn't start on this computer: {e}");
                self.clone_change(&id, |j| {
                    j.state = ProjectJobState::Failed;
                    j.ended_at = Some(now_ms());
                    j.words = Some(words);
                });
                return;
            }
        };
        drop(child.stdin.take());
        let mut out = Output::default();
        let mut err = child.stderr.take();
        let mut so = child.stdout.take();
        let mut buf = vec![0u8; 8192];
        let mut buf2 = vec![0u8; 8192];
        let deadline = tokio::time::Instant::now() + CLONE_LIMIT;
        let mut last = tokio::time::Instant::now() - JOB_GAP;
        let mut dirty = false;
        let ended: Result<i32, &'static str> = loop {
            let due = last + JOB_GAP;
            tokio::select! {
                n = async { match err.as_mut() { Some(e) => e.read(&mut buf).await, None => std::future::pending().await } } => match n {
                    Ok(0) | Err(_) => err = None,
                    Ok(n) => { out.push(&buf[..n]); dirty = true; }
                },
                n = async { match so.as_mut() { Some(e) => e.read(&mut buf2).await, None => std::future::pending().await } } => match n {
                    Ok(0) | Err(_) => so = None,
                    Ok(n) => { out.push(&buf2[..n]); dirty = true; }
                },
                s = child.wait(), if err.is_none() && so.is_none() => break match s {
                    Ok(s) => Ok(s.code().unwrap_or(-1)),
                    Err(_) => Err("Git ended in a way Lumen could not read."),
                },
                _ = stop.changed() => {
                    crate::proc::kill_tree(&mut child, &tree, Duration::from_secs(3)).await;
                    break Err("You stopped it.");
                }
                _ = tokio::time::sleep_until(deadline) => {
                    crate::proc::kill_tree(&mut child, &tree, Duration::from_secs(3)).await;
                    break Err("It took more than 30 minutes, so Lumen stopped it.");
                }
                _ = tokio::time::sleep_until(due), if dirty => {}
            }
            if dirty && tokio::time::Instant::now() >= due {
                dirty = false;
                last = tokio::time::Instant::now();
                let lines = out.lines();
                self.clone_change(&id, |j| j.output = lines);
            }
        };
        out.end();
        let lines = out.lines();
        match ended {
            Ok(0) => {
                let r = self.project_add(ProjectAddParams { path: dest.to_string_lossy().into_owned(), name: None }).await;
                match r.ok().and_then(|v| v.get("project").and_then(|p| p.get("id")).and_then(Value::as_str).map(str::to_string)) {
                    Some(pid) => self.clone_change(&id, |j| {
                        j.output = lines;
                        j.state = ProjectJobState::Done;
                        j.ended_at = Some(now_ms());
                        j.project_id = Some(pid);
                    }),
                    None => self.clone_change(&id, |j| {
                        j.output = lines;
                        j.state = ProjectJobState::Failed;
                        j.ended_at = Some(now_ms());
                        j.words = Some("It was cloned, but Lumen could not add the folder as a project.".into());
                    }),
                }
            }
            other => {
                let stopped = matches!(other, Err("You stopped it."));
                let words = match other {
                    Ok(code) => format!("Git couldn't clone it (it ended with code {code})."),
                    Err(w) => w.to_string(),
                };
                // The folder was not there before: what git left of it goes.
                if std::fs::symlink_metadata(&dest).is_ok() {
                    let _ = std::fs::remove_dir_all(&dest);
                }
                self.clone_change(&id, |j| {
                    j.output = lines;
                    j.state = if stopped { ProjectJobState::Stopped } else { ProjectJobState::Failed };
                    j.ended_at = Some(now_ms());
                    j.words = Some(words);
                });
            }
        }
    }

    fn scripts_set(&self, conn: u64, p: Value) -> ApiResult<Value> {
        self.her(conn)?;
        let p: ProjectScriptsParams = params(p)?;
        let scripts = checked_scripts(p.scripts)?;
        let mut st = self.lock();
        let project = st.projects.get_mut(&p.id).ok_or_else(|| ApiError::not_found("no such project"))?;
        project.scripts = scripts;
        let project = project.clone();
        self.store.put_project(&project);
        st.emit(Event::Project(ProjectEvent { project: project.clone() }));
        ok(ProjectAddReply { project })
    }

    fn script_run(self: &Arc<Self>, conn: u64, p: Value) -> ApiResult<Value> {
        self.her(conn)?;
        let p: ProjectRunParams = params(p)?;
        let script = {
            let st = self.lock();
            let t = st.threads.get(&p.thread_id).ok_or_else(|| ApiError::not_found("no such thread"))?;
            let pid = t.rec.shell.project_id.clone().ok_or_else(|| ApiError::conflict("the thread has no project"))?;
            let project = st.projects.get(&pid).ok_or_else(|| ApiError::not_found("no such project"))?;
            project
                .scripts
                .iter()
                .find(|s| s.name.to_lowercase() == p.name.trim().to_lowercase())
                .cloned()
                .ok_or_else(|| ApiError::not_found(format!("{} has no script {}", project.name, p.name)))?
        };
        let r = self.terminal_start(
            Some(conn),
            TerminalOpenParams { thread_id: p.thread_id, cols: p.cols, rows: p.rows },
            Some(ScriptRun { name: script.name, command: script.command }),
        )?;
        ok(r)
    }

    /// After a worktree was made for a thread: its project's setup script runs in a terminal of the thread, which
    /// stays busy (its message waits) until the script ends; then the thread is free. A thread at Plan, which only
    /// reads, runs none and says so. Without a setup script the thread is free at once.
    pub(crate) async fn after_worktree(self: &Arc<Self>, tid: &str) {
        let setup = {
            let st = self.lock();
            let t = st.threads.get(tid);
            let plan = t.is_some_and(|t| t.rec.shell.access == Access::Plan);
            let s = t
                .and_then(|t| t.rec.shell.project_id.as_ref())
                .and_then(|p| st.projects.get(p))
                .and_then(|p| p.scripts.iter().find(|s| s.setup).cloned());
            s.map(|s| (s, plan))
        };
        let Some((script, plan)) = setup else { return self.end_git_op(tid).await };
        if plan {
            self.setup_notice(tid, Notice::SetupHeld, "plan".into());
            return self.end_git_op(tid).await;
        }
        let name = script.name.clone();
        let started = self.terminal_start(
            None,
            TerminalOpenParams { thread_id: tid.to_string(), cols: 120, rows: 30 },
            Some(ScriptRun { name: script.name, command: script.command }),
        );
        let term = match started {
            Ok(r) => r.terminal.id,
            Err(e) => {
                self.setup_notice(tid, Notice::SetupFailed, e.message);
                return self.end_git_op(tid).await;
            }
        };
        let Some(ended) = self.terminal_ended(&term) else { return self.end_git_op(tid).await };
        let e = self.clone();
        let tid = tid.to_string();
        tokio::spawn(async move {
            let code = match tokio::time::timeout(Duration::from_secs(SETUP_MINUTES * 60), ended).await {
                Ok(Ok(code)) => code,
                Ok(Err(_)) => None,
                Err(_) => {
                    let _ = e.terminal_close(&term);
                    None
                }
            };
            match code {
                Some(0) => e.setup_notice(&tid, Notice::SetupRan, name),
                Some(c) => e.setup_notice(&tid, Notice::SetupFailed, c.to_string()),
                None => e.setup_notice(&tid, Notice::SetupFailed, "stopped".into()),
            }
            e.end_git_op(&tid).await;
        });
    }

    fn setup_notice(&self, tid: &str, n: Notice, detail: String) {
        let mut st = self.lock();
        if !st.threads.contains_key(tid) {
            return;
        }
        let notice = NoticeEntry { detail: Some(detail), ..NoticeEntry::new(new_id("e"), now_ms(), n) };
        st.add_entry(tid, Entry::Notice(notice));
    }
}

/// Reads the name the store keeps for a request's tool.
fn tool_of(s: &str) -> RequestTool {
    serde_json::from_value(Value::String(s.to_string())).unwrap_or(RequestTool::Other)
}

/// A clone's output as a terminal would show it: a line ended by a carriage return (git's progress) is replaced
/// by the next.
#[derive(Default)]
struct Output {
    done: std::collections::VecDeque<String>,
    cur: String,
    /// The last line kept is a progress line, replaced by the next one.
    progress: Option<String>,
    carry: Vec<u8>,
}

impl Output {
    fn push(&mut self, bytes: &[u8]) {
        self.carry.extend_from_slice(bytes);
        let text = match std::str::from_utf8(&self.carry) {
            Ok(t) => {
                let t = t.to_string();
                self.carry.clear();
                t
            }
            Err(e) if e.error_len().is_none() => {
                let good = e.valid_up_to();
                let t = String::from_utf8_lossy(&self.carry[..good]).into_owned();
                self.carry.drain(..good);
                t
            }
            Err(_) => {
                let t = String::from_utf8_lossy(&self.carry).into_owned();
                self.carry.clear();
                t
            }
        };
        for c in text.chars() {
            match c {
                '\n' => {
                    // A line git ended with "\r\n" is the line before the "\r".
                    let line = match (self.cur.is_empty(), self.progress.take()) {
                        (true, Some(p)) => p,
                        _ => std::mem::take(&mut self.cur),
                    };
                    self.keep(line);
                }
                '\r' => self.progress = Some(std::mem::take(&mut self.cur)),
                c if c.is_control() && c != '\t' => {}
                c => {
                    if self.cur.chars().count() < LINE_CHARS {
                        self.cur.push(c);
                    }
                }
            }
        }
    }

    fn keep(&mut self, line: String) {
        self.done.push_back(line);
        while self.done.len() > PROJECT_JOB_LINES {
            self.done.pop_front();
        }
    }

    fn end(&mut self) {
        if !self.carry.is_empty() {
            let t = String::from_utf8_lossy(&std::mem::take(&mut self.carry)).into_owned();
            self.cur.push_str(&t);
        }
        if let Some(p) = self.progress.take()
            && self.cur.is_empty()
        {
            self.cur = p;
        }
        if !self.cur.is_empty() {
            let line = std::mem::take(&mut self.cur);
            self.keep(line);
        }
    }

    fn lines(&self) -> Vec<String> {
        let mut v: Vec<String> = self.done.iter().cloned().collect();
        let tail = if !self.cur.is_empty() { Some(self.cur.clone()) } else { self.progress.clone() };
        if let Some(t) = tail {
            v.push(t);
        }
        let n = v.len().saturating_sub(PROJECT_JOB_LINES);
        v.drain(..n);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_she_may_type() {
        assert_eq!(read_source("owner/name", false), Ok(Source::Remote("https://github.com/owner/name.git".into())));
        assert_eq!(read_source("o-w/n.x.git", false), Ok(Source::Remote("https://github.com/o-w/n.x.git".into())));
        assert!(matches!(read_source("https://example.com/a/b.git", false), Ok(Source::Remote(_))));
        assert!(matches!(read_source("ssh://git@example.com/a/b", false), Ok(Source::Remote(_))));
        assert!(matches!(read_source("git@github.com:a/b.git", false), Ok(Source::Remote(_))));
        for bad in ["", "-u", "ext::sh -c x", "https://", "https://a b", "git@:x", "git@h:-x", "fd::1", "a/b/c", "http://x/y"] {
            assert!(read_source(bad, true).is_err(), "{bad}");
        }
        // A folder on the computer: only its own app.
        let folder = if cfg!(windows) { r"C:\tmp\x.git" } else { "/tmp/x.git" };
        assert!(read_source(folder, false).is_err());
        assert!(read_source("file:///tmp/x.git", false).is_err());
        assert!(matches!(read_source(folder, true), Ok(Source::Local(_))));
    }

    #[test]
    fn names_of_new_folders() {
        assert_eq!(repo_folder_name("https://github.com/a/lumen.git"), "lumen");
        assert_eq!(repo_folder_name("git@h:a/b"), "b");
        assert_eq!(repo_folder_name("/tmp/bare.git/"), "bare");
        assert!(folder_name("ok name").is_ok());
        for bad in ["", ".", "..", "a/b", "a\\b", "a:b", "x.", "x\u{0}"] {
            assert!(folder_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn scripts_are_checked() {
        let s = |n: &str, c: &str, setup| ProjectScript { name: n.into(), command: c.into(), setup };
        assert!(checked_scripts(vec![s("Dev", "npm run dev", false), s("Setup", "npm ci", true)]).is_ok());
        assert!(checked_scripts(vec![s("Dev", "a", false), s("dev", "b", false)]).is_err());
        assert!(checked_scripts(vec![s("A", "a", true), s("B", "b", true)]).is_err());
        assert!(checked_scripts(vec![s("", "a", false)]).is_err());
        assert!(checked_scripts(vec![s("A", "  ", false)]).is_err());
        assert!(checked_scripts(vec![s("A\nB", "a", false)]).is_err());
    }

    #[test]
    fn progress_lines_replace_themselves() {
        let mut o = Output::default();
        o.push(b"Cloning into 'x'...\nReceiving objects:  10%\rReceiving objects:  50%\r");
        assert_eq!(o.lines(), vec!["Cloning into 'x'...", "Receiving objects:  50%"]);
        o.push(b"Receiving objects: 100%, done.\n");
        o.end();
        assert_eq!(o.lines(), vec!["Cloning into 'x'...", "Receiving objects: 100%, done."]);
    }
}
