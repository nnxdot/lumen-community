//! Round 26, lane projects (`docs/PROJECTS.md`, "A thread becomes a project" and "Moving a project to another
//! computer").
//!
//! - **A thread becomes a project** (`project.fromThread`). A thread with no project works in Lumen's own folder for
//!   it (`<data>/threads/<id>`). Its folder is moved into the folder for new projects under the name she gives (copied
//!   when the two are on different disks, the copy in Lumen's data left as it was), added as a project, and the
//!   thread filed in it. Its agent's session belonged to the old folder, so the next turn starts a new session told
//!   what was said, as after a worktree.
//! - **Moving a project** (`project.movePlan`, `project.move`, `project.receive`). The computer the project is on
//!   packs it into one file: a git bundle of every ref (and every stash's commits), git's remotes and upstreams, the
//!   working tree's changed and untracked files that git does not ignore (or every file, for a folder that is no
//!   repository), its scripts, and its threads as history. It sends the pack in pieces of `MOVE_PIECE` over the link
//!   the two computers already have (direct, Tailscale or the relay alike), each piece a `project.receive` call; the
//!   other computer keeps what came under `<data>/moves/in/<move id>`, so a move cut off goes on from the piece it
//!   stopped at. The other computer then unpacks it into its own folder for new projects, checks it (every ref, the
//!   same HEAD and branch, the same stashes, every changed file there as changed) and adds it, with its threads. Only
//!   then is the project marked moved here (`Project.moved`). Its folder here is never deleted.

use std::{
    fs::File,
    io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::watch;

use super::{Her, JobRec, folder_name, ok, params, unauthorized};
use crate::{
    engine::{ApiError, ApiResult, Engine},
    git,
    store::ThreadRecord,
    util::{new_id, now_ms},
};

/// A pack's first bytes.
const MAGIC: &[u8; 11] = b"LUMENMOVE1\n";
const FILE: u8 = 1;
const LINK: u8 = 2;
const GONE: u8 = 3;
const BUNDLE: u8 = 4;
const THREAD: u8 = 5;
const CONFIG: u8 = 6;
const META: u8 = 7;
/// How long the other computer may take to unpack and check a project before the move is called failed.
const UNPACK_LIMIT: Duration = Duration::from_secs(30 * 60);
/// Tries of one piece when the link drops, with a growing pause.
const PIECE_TRIES: u32 = 6;
/// The least time between two `project.job` events of a move while it sends.
const SAY_GAP: Duration = Duration::from_millis(400);

/// What the computer a project goes to holds of a move while it unpacks and checks it.
pub(crate) enum MoveIn {
    Working,
    Done(Result<Project, String>),
}

/// A pack's first record: the project's name, whether it is a repository, and her scripts.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    name: String,
    git: bool,
    #[serde(default)]
    scripts: Vec<ProjectScript>,
}

/// A thread carried as history.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CarriedThread {
    shell: ThreadShell,
    entries: Vec<Entry>,
}

// ------------------------------------------------------------------------------------------------------------------
// The pack

fn head(w: &mut impl Write, kind: u8, path: &str, mode: u32, len: u64) -> io::Result<()> {
    w.write_all(&[kind])?;
    w.write_all(&(path.len() as u32).to_be_bytes())?;
    w.write_all(path.as_bytes())?;
    w.write_all(&mode.to_be_bytes())?;
    w.write_all(&len.to_be_bytes())
}

fn put(w: &mut impl Write, kind: u8, path: &str, data: &[u8]) -> io::Result<()> {
    head(w, kind, path, 0, data.len() as u64)?;
    w.write_all(data)
}

#[cfg(unix)]
fn mode_of(m: &std::fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    m.permissions().mode() & 0o777
}

#[cfg(not(unix))]
fn mode_of(_: &std::fs::Metadata) -> u32 {
    0o644
}

/// A file's bytes as a record; a file that changes size while it is read fails the pack (it is made again).
fn put_file(w: &mut impl Write, kind: u8, rel: &str, src: &Path) -> io::Result<u64> {
    let f = File::open(src)?;
    let meta = f.metadata()?;
    let len = meta.len();
    head(w, kind, rel, mode_of(&meta), len)?;
    let n = io::copy(&mut f.take(len), w)?;
    if n != len {
        return Err(io::Error::other(format!("{rel} changed while it was packed")));
    }
    Ok(len)
}

/// One path of the folder as a record: a file, a link, or gone (deleted since HEAD). A folder (a submodule) is left.
fn put_path(w: &mut impl Write, dir: &Path, rel: &str) -> io::Result<u32> {
    let Some(r) = safe_rel(rel, false) else { return Ok(0) };
    let full = dir.join(r);
    match std::fs::symlink_metadata(&full) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            put(w, GONE, rel, &[])?;
            Ok(0)
        }
        Err(e) => Err(e),
        Ok(m) if m.file_type().is_symlink() => {
            let to = std::fs::read_link(&full)?;
            put(w, LINK, rel, to.to_string_lossy().as_bytes())?;
            Ok(1)
        }
        Ok(m) if m.is_file() => {
            put_file(w, FILE, rel, &full)?;
            Ok(1)
        }
        Ok(_) => Ok(0),
    }
}

struct Rec {
    kind: u8,
    path: String,
    mode: u32,
    len: u64,
}

fn bad_pack(m: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, m.to_string())
}

fn next_rec(r: &mut impl Read) -> io::Result<Option<Rec>> {
    let mut k = [0u8; 1];
    match r.read_exact(&mut k) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let mut b4 = [0u8; 4];
    r.read_exact(&mut b4)?;
    let plen = u32::from_be_bytes(b4) as usize;
    if plen > 4096 {
        return Err(bad_pack("a path in it is too long"));
    }
    let mut p = vec![0u8; plen];
    r.read_exact(&mut p)?;
    let path = String::from_utf8(p).map_err(|_| bad_pack("a path in it is not text"))?;
    r.read_exact(&mut b4)?;
    let mode = u32::from_be_bytes(b4);
    let mut b8 = [0u8; 8];
    r.read_exact(&mut b8)?;
    Ok(Some(Rec { kind: k[0], path, mode, len: u64::from_be_bytes(b8) }))
}

fn read_small(r: &mut impl Read, len: u64) -> io::Result<Vec<u8>> {
    if len > 512 * 1024 * 1024 {
        return Err(bad_pack("a record in it is too large"));
    }
    let mut v = vec![0u8; len as usize];
    r.read_exact(&mut v)?;
    Ok(v)
}

/// A path from a pack as a path inside the folder: relative, `/` between plain parts, never `.` or `..`, and (`git`)
/// never into a repository's own `.git`. `None` for anything else.
pub fn safe_rel(p: &str, git: bool) -> Option<PathBuf> {
    if p.is_empty() || p.len() > 4096 || p.starts_with('/') || p.contains('\0') || p.contains('\\') {
        return None;
    }
    let mut out = PathBuf::new();
    for part in p.split('/') {
        let bad = part.is_empty()
            || part == "."
            || part == ".."
            || part.contains(':')
            || (git && part.eq_ignore_ascii_case(".git"));
        if bad {
            return None;
        }
        out.push(part);
    }
    Some(out)
}

/// Every file and link in a folder that is no repository, relative with `/`, sorted. Links to folders are not
/// followed.
fn walk(dir: &Path) -> io::Result<Vec<(String, u64)>> {
    let mut out = Vec::new();
    let mut todo: Vec<(PathBuf, String)> = vec![(dir.to_path_buf(), String::new())];
    while let Some((at, rel)) = todo.pop() {
        for e in std::fs::read_dir(&at)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            let r = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            let t = e.file_type()?;
            if t.is_dir() {
                todo.push((e.path(), r));
            } else {
                let len = if t.is_symlink() { 0 } else { e.metadata().map(|m| m.len()).unwrap_or(0) };
                out.push((r, len));
            }
            if out.len() > MOVE_MOST_FILES as usize {
                return Err(io::Error::other(format!("it holds more than {MOVE_MOST_FILES} files")));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// `git status --porcelain=v1 -z --untracked-files=all --no-renames`: each path, and whether git tracks it.
pub fn read_status(out: &[u8]) -> Vec<(String, bool)> {
    out.split(|b| *b == 0)
        .filter(|e| e.len() > 3 && &e[..2] != b"!!")
        .map(|e| (String::from_utf8_lossy(&e[3..]).into_owned(), &e[..2] != b"??"))
        .collect()
}

/// A repository as a move reads it.
struct Repo {
    check: MoveCheck,
    branches: u32,
    unpushed: Vec<String>,
    /// Its remotes and upstreams (`git config --local --get-regexp '^(remote|branch)\.'`).
    config: Vec<(String, String)>,
    status: Vec<(String, bool)>,
}

const NO_GLOBAL_EXCLUDES: &str = "core.excludesFile=";

async fn read_repo(dir: &Path, all_untracked: bool) -> Result<Repo, String> {
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    let head = git::run(dir, &["rev-parse", "--verify", "-q", "HEAD"]).await.map(|o| git::trim_line(&o)).filter(|h| !h.is_empty());
    let branch =
        git::run(dir, &["symbolic-ref", "-q", "--short", "HEAD"]).await.map(|o| git::trim_line(&o)).filter(|b| !b.is_empty());
    let refs_out = git::exec(dir, &["for-each-ref", "--format=%(objectname) %(refname)"], &[], None).await?;
    let mut refs: Vec<(String, String)> = text(refs_out)
        .lines()
        .filter_map(|l| l.split_once(' '))
        .filter(|(_, r)| *r != "refs/stash")
        .map(|(h, r)| (r.to_string(), h.to_string()))
        .collect();
    refs.sort();
    let stashes: Vec<(String, String)> = git::run(dir, &["log", "-g", "--format=%H%x09%gs", "refs/stash"])
        .await
        .map(text)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(h, m)| (h.to_string(), m.to_string()))
        .collect();
    // The other computer checks with no ignore list of its own (`all_untracked`), so it sees at least what came.
    let mut args: Vec<&str> = if all_untracked { vec!["-c", NO_GLOBAL_EXCLUDES] } else { vec![] };
    args.extend(["status", "--porcelain=v1", "-z", "--untracked-files=all", "--no-renames"]);
    let status = read_status(&git::exec(dir, &args, &[], None).await?);
    let mut changed: Vec<String> = status.iter().map(|(p, _)| p.clone()).collect();
    changed.sort();
    changed.dedup();
    let heads = git::run(dir, &["for-each-ref", "--format=%(refname:short)%09%(upstream)", "refs/heads"]).await.map(text).unwrap_or_default();
    let (mut branches, mut unpushed) = (0u32, Vec::new());
    for l in heads.lines() {
        let (b, up) = l.split_once('\t').unwrap_or((l, ""));
        if b.is_empty() {
            continue;
        }
        branches += 1;
        if up.is_empty() {
            unpushed.push(b.to_string());
        }
    }
    let config = git::run(dir, &["config", "--local", "--get-regexp", r"^(remote|branch)\."])
        .await
        .map(text)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Ok(Repo { check: MoveCheck { refs, head, branch, stashes, changed, files: None }, branches, unpushed, config, status })
}

/// Whether `dir` is a repository's own top folder (not a folder inside a larger one).
async fn repo_top(dir: &Path) -> Option<bool> {
    let top = git::run(dir, &["rev-parse", "--show-toplevel"]).await.map(|o| git::trim_line(&o))?;
    let a = crate::proc::real_path(Path::new(&top)).ok()?;
    let b = crate::proc::real_path(dir).ok()?;
    Some(a == b)
}

/// The bytes git keeps (`git count-objects -v`: loose and packed), about.
async fn git_bytes(dir: &Path) -> u64 {
    let out = git::run(dir, &["count-objects", "-v"]).await.unwrap_or_default();
    String::from_utf8_lossy(&out)
        .lines()
        .filter_map(|l| l.split_once(": "))
        .filter(|(k, _)| matches!(*k, "size" | "size-pack"))
        .filter_map(|(_, v)| v.trim().parse::<u64>().ok())
        .sum::<u64>()
        * 1024
}

/// `n` bytes in words: "640 KB", "46 MB", "1.2 GB".
pub fn size_words(n: u64) -> String {
    const K: f64 = 1024.0;
    let f = n as f64;
    if f < K * K {
        format!("{} KB", (f / K).ceil().max(1.0) as u64)
    } else if f < K * K * K {
        format!("{} MB", (f / K / K).round() as u64)
    } else {
        format!("{:.1} GB", f / K / K / K)
    }
}

/// A move's id: the same for every try of one project from one computer to another, so a move cut off goes on.
pub fn move_id(from: &str, project: &str, to: &str) -> Id {
    let d = ring::digest::digest(&ring::digest::SHA256, format!("{from}\u{0}{project}\u{0}{to}").as_bytes());
    let h: String = d.as_ref()[..10].iter().map(|b| format!("{b:02x}")).collect();
    format!("mv-{h}")
}

fn sha256_file(path: &Path) -> io::Result<String> {
    let mut f = BufReader::new(File::open(path)?);
    let mut ctx = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        ctx.update(&buf[..n]);
    }
    Ok(ctx.finish().as_ref().iter().map(|b| format!("{b:02x}")).collect())
}

fn plain_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn conflict(m: impl Into<String>) -> ApiError {
    ApiError::conflict(m.into())
}

/// Copies a folder whole (a thread's folder to another disk). Links are copied as links where the system has them.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = e.file_type()?;
        let dest = to.join(e.file_name());
        if t.is_dir() {
            copy_tree(&e.path(), &dest)?;
        } else if t.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(std::fs::read_link(e.path())?, &dest)?;
        } else {
            std::fs::copy(e.path(), &dest)?;
        }
    }
    Ok(())
}

/// The first free name for a moved project in `parent`: its own, then `name-2`, `name-3`…
fn free_dest(parent: &Path, name: &str) -> Option<PathBuf> {
    (1..100).map(|i| if i == 1 { parent.join(name) } else { parent.join(format!("{name}-{i}")) }).find(|p| std::fs::symlink_metadata(p).is_err())
}

impl Engine {
    // --------------------------------------------------------------------------------------------------------------
    // A thread becomes a project

    pub(super) async fn from_thread(self: &Arc<Self>, conn: u64, p: Value) -> ApiResult<Value> {
        let who = self.her(conn)?;
        let p: ProjectFromThreadParams = params(p)?;
        let name = folder_name(&p.name)?;
        let from = {
            let st = self.lock();
            let t = st.threads.get(&p.thread_id).ok_or_else(|| ApiError::not_found("no such thread"))?;
            if t.rec.shell.project_id.is_some() {
                return Err(conflict("The thread is in a project already."));
            }
            if t.rec.shell.side_of.is_some() || st.bots.is_bot_thread(&p.thread_id) {
                return Err(ApiError::bad("A side chat or a bot's thread works in its own place; it can't become a project."));
            }
            if t.run.is_some() || t.busy || matches!(t.rec.shell.run, RunState::Working | RunState::Waiting) {
                return Err(conflict("Its agent is working. Make it a project once it has finished."));
            }
            self.thread_folder(&st, &p.thread_id)
        };
        let dest = self.parent_for(who, None)?.join(&name);
        if std::fs::symlink_metadata(&dest).is_ok() {
            return Err(conflict(format!("There is already a {name} there.")));
        }
        // Moved when it can be (the same disk); copied when it can't, and Lumen's copy left as it was.
        let how = if from.is_dir() {
            match std::fs::rename(&from, &dest) {
                Ok(()) => 'm',
                Err(_) => {
                    if let Err(e) = copy_tree(&from, &dest) {
                        let _ = std::fs::remove_dir_all(&dest);
                        return Err(ApiError::bad(format!("Its folder could not be copied to {}: {e}", dest.display())));
                    }
                    'c'
                }
            }
        } else {
            std::fs::create_dir(&dest).map_err(|e| ApiError::bad(format!("{}: {e}", dest.display())))?;
            'n'
        };
        let r = match self.project_add(ProjectAddParams { path: dest.to_string_lossy().into_owned(), name: Some(p.name.trim().to_string()) }).await {
            Ok(r) => r,
            Err(e) => {
                // Put back as it was: the folder where it came from, or the folder made here gone.
                if how == 'm' {
                    let _ = std::fs::rename(&dest, &from);
                } else {
                    let _ = std::fs::remove_dir_all(&dest);
                }
                return Err(e);
            }
        };
        let pid = r.pointer("/project/id").and_then(Value::as_str).unwrap_or_default().to_string();
        let mut st = self.lock();
        if let Some(t) = st.threads.get_mut(&p.thread_id) {
            t.rec.shell.project_id = Some(pid);
            // Its agent's session was kept for the old folder: the next turn starts a new one, told what was said.
            t.rec.session = None;
            t.rec.brief = t.rec.next_ord > 0;
        }
        st.emit_shell(&self.store, &p.thread_id, true);
        Ok(r)
    }

    // --------------------------------------------------------------------------------------------------------------
    // Moving a project: the computer it is on

    /// The computer `to` (a machine id of hers) as a member of the set: its member id and its name.
    fn move_peer(&self, to: &str) -> ApiResult<(Id, String)> {
        let st = self.lock();
        if to == self.info.machine_id || to == st.set.me {
            return Err(ApiError::bad("The project is on that computer already."));
        }
        let Some(m) = st.set.view.by_machine(to) else {
            return Err(ApiError::not_found("That computer is not one of yours."));
        };
        let (peer, name) = (m.member.id.clone(), m.member.name.clone());
        if !st.set.links.contains_key(&peer) {
            return Err(crate::set::door::cannot_reach(&st, &peer));
        }
        Ok((peer, name))
    }

    pub(super) async fn move_plan(self: &Arc<Self>, conn: u64, p: Value) -> ApiResult<Value> {
        self.her(conn)?;
        let p: ProjectMoveParams = params(p)?;
        let (plan, _) = self.plan_of(&p.id, p.to.as_deref()).await?;
        ok(plan)
    }

    /// What a move of the project would carry, and the repository as read for it.
    async fn plan_of(self: &Arc<Self>, pid: &str, to: Option<&str>) -> ApiResult<(ProjectMovePlan, Option<Repo>)> {
        let (project, here, threads, working) = {
            let st = self.lock();
            let project = st.projects.get(pid).cloned().ok_or_else(|| ApiError::not_found("no such project"))?;
            let mine = st.threads.values().filter(|t| t.rec.shell.project_id.as_deref() == Some(pid) && t.rec.shell.side_of.is_none());
            let (mut n, mut working) = (0u32, 0u32);
            for t in mine {
                n += 1;
                if t.run.is_some() || matches!(t.rec.shell.run, RunState::Working | RunState::Waiting) {
                    working += 1;
                }
            }
            (project, st.machine.name.clone(), n, working)
        };
        let dir = PathBuf::from(&project.path);
        let mut blocked = Vec::new();
        let mut stays = Vec::new();
        if let Some(m) = &project.moved {
            blocked.push(format!("It was moved to {} already.", m.machine_name));
        }
        if working > 0 {
            blocked.push("A thread of it is working. Move it once it has finished.".to_string());
        }
        if let Some(to) = to
            && let Err(e) = self.move_peer(to)
        {
            blocked.push(e.message.clone());
        }
        if !dir.is_dir() {
            blocked.push(format!("Its folder {} is not there.", project.path));
            return Ok((ProjectMovePlan { size: 0, files: 0, git: None, threads, stays, blocked }, None));
        }
        let git_here = git::folder_state(&dir).await.0;
        let (mut size, mut files, mut repo) = (0u64, 0u32, None);
        if git_here {
            if repo_top(&dir).await != Some(true) {
                blocked.push("Its folder is inside a larger repository. Add that repository as a project and move it.".to_string());
            }
            let r = read_repo(&dir, false).await.map_err(ApiError::bad)?;
            size += git_bytes(&dir).await;
            for (rel, _) in &r.status {
                if let Some(x) = safe_rel(rel, false)
                    && let Ok(m) = std::fs::symlink_metadata(dir.join(x))
                {
                    files += 1;
                    size += if m.is_file() { m.len() } else { 0 };
                }
            }
            stays.push(format!("Files git ignores, like node_modules and .env, stay on {here}."));
            if r.status.iter().any(|(_, tracked)| *tracked) {
                stays.push("Anything staged arrives as a changed file, not staged.".into());
            }
            stays.push("Git's hooks and its settings other than remotes and upstreams stay.".into());
            repo = Some(r);
        } else {
            match tokio::task::spawn_blocking({
                let d = dir.clone();
                move || walk(&d)
            })
            .await
            {
                Ok(Ok(all)) => {
                    files = all.len() as u32;
                    size = all.iter().map(|(_, n)| n).sum();
                }
                Ok(Err(e)) => blocked.push(format!("Its folder can't be read whole: {e}.")),
                Err(_) => blocked.push("Its folder can't be read whole.".into()),
            }
        }
        stays.push(format!("Your agents' own sessions stay on {here}. Its threads go on there as new sessions, told what was said."));
        stays.push(format!("Its icon and its Always Allowed answers stay on {here}. Its scripts move."));
        stays.push(format!("The folder on {here} is kept as it is. Nothing here is deleted."));
        if size > MOVE_MOST_BYTES {
            blocked.push(format!("It is {}, more than a move carries ({}).", size_words(size), size_words(MOVE_MOST_BYTES)));
        }
        let git = repo.as_ref().map(|r| MoveGit {
            branch: r.check.branch.clone(),
            head: r.check.head.clone(),
            changed: r.status.iter().filter(|(_, t)| *t).count() as u32,
            untracked: r.status.iter().filter(|(_, t)| !*t).count() as u32,
            stashes: r.check.stashes.len() as u32,
            branches: r.branches,
            unpushed: r.unpushed.clone(),
        });
        Ok((ProjectMovePlan { size, files, git, threads, stays, blocked }, repo))
    }

    pub(super) async fn move_start(self: &Arc<Self>, conn: u64, p: Value) -> ApiResult<Value> {
        self.her(conn)?;
        let p: ProjectMoveParams = params(p)?;
        let to = p.to.clone().ok_or_else(|| ApiError::bad("to: the computer it goes to"))?;
        let (peer, to_name) = self.move_peer(&to)?;
        let (plan, _) = self.plan_of(&p.id, Some(to.as_str())).await?;
        if let Some(why) = plan.blocked.first() {
            return Err(conflict(why.clone()));
        }
        let (stop_tx, stop_rx) = watch::channel(false);
        let job = {
            let mut st = self.lock();
            let project = st.projects.get(&p.id).cloned().ok_or_else(|| ApiError::not_found("no such project"))?;
            if st.projects_more.jobs.iter().any(|j| j.job.kind == ProjectJobKind::Move && j.job.state == ProjectJobState::Working && j.job.source == project.path) {
                return Err(conflict(format!("{} is being moved already.", project.name)));
            }
            let job = ProjectJob {
                id: new_id("pj"),
                kind: ProjectJobKind::Move,
                machine_id: self.info.machine_id.clone(),
                source: project.path.clone(),
                path: to_name.clone(),
                state: ProjectJobState::Working,
                started_at: now_ms(),
                ended_at: None,
                output: vec![format!("Packing {}…", project.name)],
                project_id: None,
                words: None,
            };
            st.projects_more.jobs.push(JobRec { job: job.clone(), stop: Some(stop_tx) });
            st.emit(Event::ProjectJob(ProjectJobEvent { job: job.clone() }));
            job
        };
        let e = self.clone();
        let (jid, pid) = (job.id.clone(), p.id.clone());
        tokio::spawn(async move {
            let r = e.move_run(&jid, &pid, &peer, &to, &to_name, stop_rx).await;
            if let Err((state, words)) = r {
                e.clone_change(&jid, |j| {
                    j.state = state;
                    j.ended_at = Some(now_ms());
                    j.words = Some(words);
                });
            }
        });
        ok(ProjectJobReply { job })
    }

    fn say(&self, jid: &str, line: String, replace_last: bool) {
        self.clone_change(jid, |j| {
            if replace_last && !j.output.is_empty() {
                j.output.pop();
            }
            j.output.push(line);
        });
    }

    /// Packs the project into `<data>/moves/out/<move id>/pack` (made again on each try: the other computer goes on
    /// from what it has only when the pack's SHA-256 is the same).
    async fn pack(self: &Arc<Self>, pid: &str, mid: &str) -> Result<(PathBuf, MoveCheck, Meta), String> {
        let project = self.lock().projects.get(pid).cloned().ok_or("The project is gone.")?;
        let dir = PathBuf::from(&project.path);
        let out = self.home.join("moves").join("out").join(mid);
        std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        let is_git = git::folder_state(&dir).await.0;
        let repo = if is_git { Some(read_repo(&dir, false).await?) } else { None };
        let meta = Meta { name: project.name.clone(), git: is_git, scripts: project.scripts.clone() };
        // Its threads, as history.
        let tids: Vec<Id> = {
            let st = self.lock();
            st.threads.values().filter(|t| t.rec.shell.project_id.as_deref() == Some(pid) && t.rec.shell.side_of.is_none()).map(|t| t.rec.shell.id.clone()).collect()
        };
        let mut threads: Vec<Vec<u8>> = Vec::new();
        for tid in tids {
            let shell = self.lock().threads.get(&tid).map(|t| t.rec.shell.clone());
            let Some(shell) = shell else { continue };
            let entries = self.store.entries(&tid, i64::MAX).await.unwrap_or_default();
            threads.push(serde_json::to_vec(&CarriedThread { shell, entries }).map_err(|e| e.to_string())?);
        }
        // The bundle: every ref, and every stash's commits (only the newest has a ref).
        let bundle = out.join("repo.bundle");
        let _ = std::fs::remove_file(&bundle);
        if let Some(r) = &repo
            && !r.check.refs.is_empty()
        {
            let mut args: Vec<String> = vec!["bundle".into(), "create".into(), "-q".into(), bundle.to_string_lossy().into_owned(), "--all".into()];
            args.extend(r.check.stashes.iter().map(|(h, _)| h.clone()));
            let a: Vec<&str> = args.iter().map(String::as_str).collect();
            git::exec(&dir, &a, &[], None).await.map_err(|e| format!("Git could not bundle it: {e}"))?;
        }
        let check_files;
        let pack = out.join("pack");
        {
            let (dir, pack, bundle) = (dir.clone(), pack.clone(), bundle.clone());
            let meta_json = serde_json::to_vec(&meta).map_err(|e| e.to_string())?;
            let (config, status) = repo.as_ref().map(|r| (r.config.clone(), r.status.clone())).unzip();
            check_files = tokio::task::spawn_blocking(move || -> io::Result<u32> {
                let mut w = BufWriter::new(File::create(&pack)?);
                w.write_all(MAGIC)?;
                put(&mut w, META, "", &meta_json)?;
                let mut files = 0u32;
                match status {
                    Some(status) => {
                        if bundle.is_file() {
                            put_file(&mut w, BUNDLE, "", &bundle)?;
                        }
                        let cfg: String = config.unwrap_or_default().iter().map(|(k, v)| format!("{k}\t{v}\n")).collect();
                        put(&mut w, CONFIG, "", cfg.as_bytes())?;
                        for (rel, _) in &status {
                            files += put_path(&mut w, &dir, rel)?;
                        }
                    }
                    None => {
                        for (rel, _) in walk(&dir)? {
                            files += put_path(&mut w, &dir, &rel)?;
                        }
                    }
                }
                for t in &threads {
                    put(&mut w, THREAD, "", t)?;
                }
                w.flush()?;
                Ok(files)
            })
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("It could not be packed: {e}"))?;
        }
        let _ = std::fs::remove_file(&bundle);
        let mut check = repo.map(|r| r.check).unwrap_or_default();
        if !is_git {
            check.files = Some(check_files);
        }
        Ok((pack, check, meta))
    }

    /// The whole move, from this computer's side. `Err((state, words))` when it ends without the project there.
    async fn move_run(
        self: &Arc<Self>,
        jid: &str,
        pid: &str,
        peer: &str,
        to: &str,
        to_name: &str,
        mut stop: watch::Receiver<bool>,
    ) -> Result<(), (ProjectJobState, String)> {
        let failed = |w: String| (ProjectJobState::Failed, w);
        let mid = move_id(&self.info.machine_id, pid, to);
        let (pack, check, meta) = self.pack(pid, &mid).await.map_err(failed)?;
        let size = std::fs::metadata(&pack).map(|m| m.len()).map_err(|e| failed(e.to_string()))?;
        if size > MOVE_MOST_BYTES {
            return Err(failed(format!("It is {}, more than a move carries ({}).", size_words(size), size_words(MOVE_MOST_BYTES))));
        }
        let sha = {
            let p = pack.clone();
            tokio::task::spawn_blocking(move || sha256_file(&p)).await.map_err(|e| failed(e.to_string()))?.map_err(|e| failed(e.to_string()))?
        };
        self.say(jid, format!("Packed {}: {}.", meta.name, size_words(size)), true);
        let call = |p: ProjectReceiveParams| {
            let e = self.clone();
            let peer = peer.to_string();
            async move {
                let v = crate::set::link::call(&e, &peer, ProjectReceive::NAME, serde_json::to_value(p).expect("params")).await?;
                serde_json::from_value::<ProjectReceiveReply>(v).map_err(|x| ApiError::bad(x.to_string()))
            }
        };
        let begin = || ProjectReceiveParams {
            move_id: mid.clone(),
            step: MoveStep::Begin,
            name: Some(meta.name.clone()),
            size: Some(size),
            sha256: Some(sha.clone()),
            check: Some(check.clone()),
            offset: None,
            data: None,
        };
        let mut have = call(begin()).await.map_err(|e| failed(e.message))?.have;
        if have > 0 {
            self.say(jid, format!("{to_name} has {} of it from before; going on from there.", size_words(have)), false);
        }
        self.say(jid, format!("Sending to {to_name}: {} of {}.", size_words(have), size_words(size)), false);
        let mut f = File::open(&pack).map_err(|e| failed(e.to_string()))?;
        let mut buf = vec![0u8; MOVE_PIECE];
        let mut last = tokio::time::Instant::now();
        while have < size {
            if *stop.borrow() {
                let _ = call(ProjectReceiveParams { step: MoveStep::Abort, ..begin() }).await;
                return Err((ProjectJobState::Stopped, "You stopped it. Nothing changed on either computer.".into()));
            }
            f.seek(SeekFrom::Start(have)).map_err(|e| failed(e.to_string()))?;
            let n = f.read(&mut buf).map_err(|e| failed(e.to_string()))?;
            if n == 0 {
                return Err(failed("The pack ended early.".into()));
            }
            let piece = ProjectReceiveParams {
                step: MoveStep::Part,
                name: None,
                size: None,
                sha256: None,
                check: None,
                offset: Some(have),
                data: Some(crate::util::b64_encode(&buf[..n])),
                move_id: mid.clone(),
            };
            let mut tries = 0;
            have = loop {
                match call(piece.clone()).await {
                    Ok(r) => break r.have,
                    Err(_) if tries + 1 < PIECE_TRIES => {
                        tries += 1;
                        // The link dropped or was slow: wait for it, then ask what came, and go on from there.
                        tokio::select! {
                            _ = tokio::time::sleep(Duration::from_secs(2u64 << tries.min(4))) => {}
                            _ = stop.changed() => {}
                        }
                        if *stop.borrow() {
                            break have;
                        }
                        if let Ok(r) = call(begin()).await
                            && r.have != have
                        {
                            break r.have;
                        }
                    }
                    Err(e) => {
                        return Err(failed(format!(
                            "The link to {to_name} dropped ({}). Move it again to go on from {}.",
                            e.message,
                            size_words(have)
                        )));
                    }
                }
            };
            if last.elapsed() >= SAY_GAP || have >= size {
                last = tokio::time::Instant::now();
                self.say(jid, format!("Sending to {to_name}: {} of {}.", size_words(have), size_words(size)), true);
            }
        }
        self.say(jid, format!("{to_name} is unpacking and checking it."), false);
        let deadline = tokio::time::Instant::now() + UNPACK_LIMIT;
        let project = loop {
            let r = call(ProjectReceiveParams { step: MoveStep::End, ..begin() }).await.map_err(|e| failed(e.message))?;
            if let Some(p) = r.project {
                break p;
            }
            if tokio::time::Instant::now() > deadline {
                return Err(failed(format!("{to_name} took more than 30 minutes to unpack it. The project here is as it was.")));
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        };
        self.say(jid, format!("{to_name} checked it: every branch, the same commit, the same changed files."), true);
        // Only now: marked moved here. Its folder here stays.
        {
            let mut st = self.lock();
            if let Some(p) = st.projects.get_mut(pid) {
                p.moved = Some(ProjectMoved {
                    machine_id: to.to_string(),
                    machine_name: to_name.to_string(),
                    project_id: project.id.clone(),
                    path: project.path.clone(),
                    at: now_ms(),
                });
                let p = p.clone();
                self.store.put_project(&p);
                st.emit(Event::Project(ProjectEvent { project: p }));
            }
        }
        let _ = std::fs::remove_dir_all(self.home.join("moves").join("out").join(&mid));
        self.clone_change(jid, |j| {
            j.state = ProjectJobState::Done;
            j.ended_at = Some(now_ms());
            j.path = project.path.clone();
            j.project_id = Some(project.id.clone());
        });
        Ok(())
    }

    // --------------------------------------------------------------------------------------------------------------
    // Moving a project: the computer it goes to

    pub(super) async fn receive(self: &Arc<Self>, conn: u64, p: Value) -> ApiResult<Value> {
        if self.her(conn)? != Her::Hers || !self.lock().set.is_peer_conn(conn) {
            return Err(unauthorized("Only another computer of hers sends a project here."));
        }
        let p: ProjectReceiveParams = params(p)?;
        if !plain_id(&p.move_id) {
            return Err(ApiError::bad("moveId: letters, digits, - and _"));
        }
        let dir = self.home.join("moves").join("in").join(&p.move_id);
        let pack = dir.join("pack");
        let meta = dir.join("begin.json");
        let held = || std::fs::metadata(&pack).map(|m| m.len()).unwrap_or(0);
        match p.step {
            MoveStep::Begin => {
                let size = p.size.ok_or_else(|| ApiError::bad("size"))?;
                let sha = p.sha256.clone().ok_or_else(|| ApiError::bad("sha256"))?;
                if size > MOVE_MOST_BYTES {
                    return Err(ApiError::bad(format!("It is {}, more than a move carries.", size_words(size))));
                }
                folder_name(p.name.as_deref().unwrap_or(""))?;
                let same = std::fs::read(&meta)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<ProjectReceiveParams>(&b).ok())
                    .is_some_and(|b| b.sha256.as_deref() == Some(sha.as_str()) && b.size == Some(size));
                if !same {
                    std::fs::create_dir_all(&dir).map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
                    let begun = ProjectReceiveParams { data: None, offset: None, ..p.clone() };
                    std::fs::write(&meta, serde_json::to_vec(&begun).expect("json")).map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
                    File::create(&pack).map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
                }
                ok(ProjectReceiveReply { have: held().min(size), project: None })
            }
            MoveStep::Part => {
                let begun: ProjectReceiveParams = std::fs::read(&meta)
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok())
                    .ok_or_else(|| conflict("That move was not begun here."))?;
                let have = held();
                let at = p.offset.ok_or_else(|| ApiError::bad("offset"))?;
                // A piece that is not the next one is not written: the reply says where to go on from.
                if at != have {
                    return ok(ProjectReceiveReply { have, project: None });
                }
                let data = crate::util::b64_decode(p.data.as_deref().unwrap_or("")).ok_or_else(|| ApiError::bad("data: base64"))?;
                if data.len() > MOVE_PIECE || have + data.len() as u64 > begun.size.unwrap_or(0) {
                    return Err(ApiError::bad("data: too much"));
                }
                let mut f = std::fs::OpenOptions::new().append(true).open(&pack).map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
                f.write_all(&data).map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
                ok(ProjectReceiveReply { have: have + data.len() as u64, project: None })
            }
            MoveStep::Abort => {
                self.lock().projects_more.moves_in.remove(&p.move_id);
                let _ = std::fs::remove_dir_all(&dir);
                ok(ProjectReceiveReply { have: 0, project: None })
            }
            MoveStep::End => {
                let have = held();
                {
                    let mut st = self.lock();
                    match st.projects_more.moves_in.remove(&p.move_id) {
                        Some(MoveIn::Working) => {
                            st.projects_more.moves_in.insert(p.move_id.clone(), MoveIn::Working);
                            return ok(ProjectReceiveReply { have, project: None });
                        }
                        Some(MoveIn::Done(Ok(project))) => return ok(ProjectReceiveReply { have, project: Some(project) }),
                        Some(MoveIn::Done(Err(w))) => return Err(conflict(w)),
                        None => {}
                    }
                }
                let begun: ProjectReceiveParams = std::fs::read(&meta)
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok())
                    .ok_or_else(|| conflict("That move was not begun here."))?;
                if Some(have) != begun.size {
                    return Err(conflict(format!("Only {} of {} came.", size_words(have), size_words(begun.size.unwrap_or(0)))));
                }
                let sum = {
                    let p = pack.clone();
                    tokio::task::spawn_blocking(move || sha256_file(&p)).await.map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?
                };
                if sum.ok().as_deref() != begun.sha256.as_deref() {
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(conflict("What came is not what was sent. Move it again."));
                }
                let parent = self.parent_for(Her::Hers, None)?;
                self.lock().projects_more.moves_in.insert(p.move_id.clone(), MoveIn::Working);
                let e = self.clone();
                let mid = p.move_id.clone();
                tokio::spawn(async move {
                    let r = e.unpack(&dir, &parent, &begun).await;
                    if r.is_ok() {
                        let _ = std::fs::remove_dir_all(&dir);
                    }
                    e.lock().projects_more.moves_in.insert(mid, MoveIn::Done(r));
                });
                ok(ProjectReceiveReply { have, project: None })
            }
            MoveStep::Unknown => Err(ApiError::bad("step: begin, part, end or abort")),
        }
    }

    /// Unpacks a pack that came whole into a new folder in `parent`, checks it, and adds it as a project with its
    /// threads. On any failure the folder made here goes, and the words say why.
    async fn unpack(self: &Arc<Self>, dir: &Path, parent: &Path, begun: &ProjectReceiveParams) -> Result<Project, String> {
        let pack = dir.join("pack");
        let check = begun.check.clone().unwrap_or_default();
        // First: what it is, its bundle, its git settings and its threads (the files' bytes are passed over).
        let (meta, config, threads, has_bundle) = {
            let (pack, bundle) = (pack.clone(), dir.join("repo.bundle"));
            tokio::task::spawn_blocking(move || -> io::Result<(Meta, String, Vec<CarriedThread>, bool)> {
                let mut r = BufReader::new(File::open(&pack)?);
                let mut magic = [0u8; 11];
                r.read_exact(&mut magic)?;
                if &magic != MAGIC {
                    return Err(bad_pack("it is not a Lumen move"));
                }
                let (mut meta, mut config, mut threads, mut has_bundle) = (Meta::default(), String::new(), Vec::new(), false);
                while let Some(rec) = next_rec(&mut r)? {
                    match rec.kind {
                        META => meta = serde_json::from_slice(&read_small(&mut r, rec.len)?).map_err(|_| bad_pack("its first record"))?,
                        CONFIG => config = String::from_utf8_lossy(&read_small(&mut r, rec.len)?).into_owned(),
                        THREAD => {
                            if let Ok(t) = serde_json::from_slice::<CarriedThread>(&read_small(&mut r, rec.len)?) {
                                threads.push(t);
                            }
                        }
                        BUNDLE => {
                            let mut w = BufWriter::new(File::create(&bundle)?);
                            if io::copy(&mut (&mut r).take(rec.len), &mut w)? != rec.len {
                                return Err(bad_pack("its bundle ended early"));
                            }
                            w.flush()?;
                            has_bundle = true;
                        }
                        _ => r.seek_relative(rec.len as i64)?,
                    }
                }
                Ok((meta, config, threads, has_bundle))
            })
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("It could not be read: {e}"))?
        };
        let name = folder_name(&meta.name).map_err(|e| e.message)?;
        let dest = free_dest(parent, &name).ok_or("No free folder name for it.")?;
        std::fs::create_dir_all(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        let r = self.unpack_into(dir, &dest, &meta, &config, has_bundle, &check).await;
        if let Err(w) = r {
            let _ = std::fs::remove_dir_all(&dest);
            return Err(w);
        }
        let added = self
            .project_add(ProjectAddParams { path: dest.to_string_lossy().into_owned(), name: Some(meta.name.clone()) })
            .await
            .map_err(|e| {
                let _ = std::fs::remove_dir_all(&dest);
                e.message
            })?;
        let mut project: Project = serde_json::from_value(added["project"].clone()).map_err(|e| e.to_string())?;
        // Her scripts, and the threads as history: done, idle, a new session for each when she carries one on.
        let now = now_ms();
        let mut st = self.lock();
        if !meta.scripts.is_empty()
            && let Ok(s) = super::checked_scripts(meta.scripts.clone())
            && let Some(p) = st.projects.get_mut(&project.id)
        {
            p.scripts = s;
            project = p.clone();
            self.store.put_project(&project);
            st.emit(Event::Project(ProjectEvent { project: project.clone() }));
        }
        for t in threads {
            let tid = new_id("t");
            let s = t.shell;
            let shell = ThreadShell {
                fast_models: vec![],
                id: tid.clone(),
                project_id: Some(project.id.clone()),
                machine_id: self.info.machine_id.clone(),
                run: RunState::Idle,
                attention: Attention::none(s.updated_at.max(s.created_at)),
                unread: false,
                done: true,
                snoozed_until: None,
                change: None,
                queued: 0,
                worktree: None,
                forked_from: None,
                pr: None,
                ahead: None,
                preview: None,
                schedule_id: None,
                waiting_on: None,
                quiet_since: None,
                agent_wait: None,
                can_compact: false,
                compacting: false,
                compact_window: None,
                pr_watch: None,
                side_of: None,
                branch: None,
                ..s
            };
            let mut rec = ThreadRecord::new(shell);
            rec.next_ord = t.entries.len() as i64;
            rec.brief = true;
            rec.done_at = Some(now);
            self.store.put_fresh_entries(&tid, 0, t.entries);
            st.threads.insert(tid.clone(), crate::engine::ThreadRt { rec, run: None, busy: false });
            st.emit_shell(&self.store, &tid, true);
        }
        Ok(project)
    }

    async fn unpack_into(
        self: &Arc<Self>,
        dir: &Path,
        dest: &Path,
        meta: &Meta,
        config: &str,
        has_bundle: bool,
        check: &MoveCheck,
    ) -> Result<(), String> {
        let no_hooks = self.home.join("no-hooks");
        let _ = std::fs::create_dir_all(&no_hooks);
        let hooks = format!("core.hooksPath={}", no_hooks.display());
        let g = |args: Vec<String>| {
            let dest = dest.to_path_buf();
            let hooks = hooks.clone();
            async move {
                let mut a: Vec<&str> = vec!["-c", &hooks];
                a.extend(args.iter().map(String::as_str));
                git::exec(&dest, &a, &[], None).await.map(|_| ())
            }
        };
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        if meta.git {
            g(s(&["init", "-q"])).await?;
            if has_bundle {
                let b = dir.join("repo.bundle").to_string_lossy().into_owned();
                g(s(&["fetch", "-q", "--update-head-ok", b.as_str(), "+refs/*:refs/*"])).await.map_err(|e| format!("Git could not read the bundle: {e}"))?;
                let _ = g(s(&["update-ref", "-d", "refs/stash"])).await;
                // Each stash again, oldest first, so the newest is stash@{0} as it was.
                let who: [(&str, &std::ffi::OsStr); 2] = [("GIT_COMMITTER_NAME", "Lumen".as_ref()), ("GIT_COMMITTER_EMAIL", "lumen@localhost".as_ref())];
                for (h, m) in check.stashes.iter().rev() {
                    git::exec(dest, &["-c", hooks.as_str(), "stash", "store", "-m", m.as_str(), h.as_str()], &who, None).await.map_err(|e| format!("A stash could not be kept: {e}"))?;
                }
            }
            match (&check.branch, &check.head) {
                (Some(b), _) => g(vec!["symbolic-ref".into(), "HEAD".into(), format!("refs/heads/{b}")]).await?,
                (None, Some(h)) => g(s(&["update-ref", "--no-deref", "HEAD", h.as_str()])).await?,
                (None, None) => {}
            }
            if check.head.is_some() {
                g(s(&["reset", "-q", "--hard"])).await?;
            }
            for l in config.lines() {
                if let Some((k, v)) = l.split_once('\t') {
                    let _ = g(s(&["config", "--local", "--add", k, v])).await;
                }
            }
        }
        // Then the working tree's files over it.
        let written = {
            let (pack, dest, is_git) = (dir.join("pack"), dest.to_path_buf(), meta.git);
            tokio::task::spawn_blocking(move || -> io::Result<u32> {
                let mut r = BufReader::new(File::open(&pack)?);
                r.seek_relative(MAGIC.len() as i64)?;
                let mut files = 0u32;
                while let Some(rec) = next_rec(&mut r)? {
                    if !matches!(rec.kind, FILE | LINK | GONE) {
                        r.seek_relative(rec.len as i64)?;
                        continue;
                    }
                    let rel = safe_rel(&rec.path, is_git).ok_or_else(|| bad_pack("a path in it leaves its folder"))?;
                    let to = dest.join(rel);
                    if let Some(up) = to.parent() {
                        std::fs::create_dir_all(up)?;
                    }
                    match rec.kind {
                        GONE => {
                            let _ = std::fs::remove_file(&to);
                        }
                        LINK => {
                            let target = String::from_utf8_lossy(&read_small(&mut r, rec.len)?).into_owned();
                            let _ = std::fs::remove_file(&to);
                            #[cfg(unix)]
                            std::os::unix::fs::symlink(&target, &to)?;
                            #[cfg(not(unix))]
                            std::fs::write(&to, target.as_bytes())?;
                            files += 1;
                        }
                        _ => {
                            let mut w = BufWriter::new(File::create(&to)?);
                            if io::copy(&mut (&mut r).take(rec.len), &mut w)? != rec.len {
                                return Err(bad_pack("a file in it ended early"));
                            }
                            w.flush()?;
                            #[cfg(unix)]
                            {
                                use std::os::unix::fs::PermissionsExt;
                                std::fs::set_permissions(&to, std::fs::Permissions::from_mode(rec.mode & 0o777 | 0o600))?;
                            }
                            files += 1;
                        }
                    }
                }
                Ok(files)
            })
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("It could not be unpacked: {e}"))?
        };
        // The check: the same as it was there.
        if !meta.git {
            return match check.files {
                Some(n) if n != written => Err(format!("{written} files arrived of {n}.")),
                _ => Ok(()),
            };
        }
        let now = read_repo(dest, true).await?;
        if now.check.refs != check.refs {
            return Err("Its branches and tags are not all the same here.".into());
        }
        if now.check.head != check.head || now.check.branch != check.branch {
            return Err("Its checked out commit is not the same here.".into());
        }
        if now.check.stashes.iter().map(|(h, _)| h).ne(check.stashes.iter().map(|(h, _)| h)) {
            return Err("Its stashes are not the same here.".into());
        }
        let here: std::collections::HashSet<&String> = now.check.changed.iter().collect();
        if let Some(miss) = check.changed.iter().find(|p| !here.contains(p)) {
            return Err(format!("{miss} is not changed here as it was there."));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_s_paths_stay_inside_its_folder() {
        for ok in ["a.txt", "src/main.rs", "deep/er/file name.md", ".env.example", "node/.gitkeep"] {
            assert!(safe_rel(ok, true).is_some(), "{ok}");
        }
        for bad in ["", "/etc/passwd", "../x", "a/../../x", "a//b", "./a", "C:/x", "a\\b", ".git/hooks/pre-commit", "sub/.GIT/config", "a\0b"] {
            assert!(safe_rel(bad, true).is_none(), "{bad}");
        }
        // A folder that is no repository may hold a repository of its own inside it.
        assert!(safe_rel("vendor/lib/.git/HEAD", false).is_some());
    }

    #[test]
    fn git_status_reads_each_path_and_whether_git_tracks_it() {
        let out = b" M src/a.rs\0A  new.rs\0D  gone.rs\0?? notes/todo.md\0!! target/x\0";
        assert_eq!(
            read_status(out),
            [("src/a.rs".to_string(), true), ("new.rs".into(), true), ("gone.rs".into(), true), ("notes/todo.md".into(), false)]
        );
    }

    #[test]
    fn a_pack_reads_back_record_by_record() {
        let mut w: Vec<u8> = MAGIC.to_vec();
        put(&mut w, META, "", br#"{"name":"tide","git":false}"#).unwrap();
        put(&mut w, FILE, "a/b.txt", b"hello").unwrap();
        put(&mut w, GONE, "old.txt", &[]).unwrap();
        let mut r = std::io::Cursor::new(&w[MAGIC.len()..]);
        let m = next_rec(&mut r).unwrap().unwrap();
        assert_eq!((m.kind, m.len), (META, 27));
        let meta: Meta = serde_json::from_slice(&read_small(&mut r, m.len).unwrap()).unwrap();
        assert_eq!(meta.name, "tide");
        let f = next_rec(&mut r).unwrap().unwrap();
        assert_eq!((f.kind, f.path.as_str()), (FILE, "a/b.txt"));
        assert_eq!(read_small(&mut r, f.len).unwrap(), b"hello");
        let g = next_rec(&mut r).unwrap().unwrap();
        assert_eq!((g.kind, g.path.as_str(), g.len), (GONE, "old.txt", 0));
        assert!(next_rec(&mut r).unwrap().is_none());
    }

    #[test]
    fn a_move_s_id_is_the_same_for_each_try() {
        assert_eq!(move_id("m1", "p1", "m2"), move_id("m1", "p1", "m2"));
        assert_ne!(move_id("m1", "p1", "m2"), move_id("m1", "p1", "m3"));
        assert!(plain_id(&move_id("m1", "p1", "m2")));
        assert_eq!(size_words(1), "1 KB");
        assert_eq!(size_words(46 * 1024 * 1024), "46 MB");
        assert_eq!(size_words(3 * 1024 * 1024 * 1024 / 2), "1.5 GB");
    }
}
