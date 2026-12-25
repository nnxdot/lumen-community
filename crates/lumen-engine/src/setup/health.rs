//! Health (`docs/HEALTH.md`; CONNECT-31, 32, 34, SHELL-39, 41, CONNECT-26): Check Lumen, Repair, Repair by itself
//! with its Done by itself list, and restarting the engine from a device of hers.
//!
//! Each check looks, and in Repair fixes what is safe, then looks again: a fix that does not hold is "couldn't". Repair
//! by itself makes only the fixes marked safe for it (never her shell files, an agent, a project, a pairing), at most
//! once an hour and three times a day for each check, and keeps a list of what it did. The checks on files alone
//! ([`file_checks`]) also run with no engine, from `lumen repair` in a terminal.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Notify;

use crate::{
    engine::{ApiError, ApiResult, Engine},
    util::{new_id, now_ms},
};

/// What the engine keeps of Health, in the data folder.
pub const FILE: &str = "health.json";
/// A log bigger than this is cut to its last [`LOG_KEEP`] bytes.
const LOG_MOST: u64 = 8 << 20;
const LOG_KEEP: u64 = 1 << 20;
/// Free space under which the disk is a warning, and a failure.
const DISK_WARN: u64 = 2 << 30;
const DISK_FAIL: u64 = 500 << 20;
/// A backup older than this, while there are threads, is a warning; Repair by itself makes one a day.
const BACKUP_WARN_MS: i64 = 2 * 86_400_000;
const BACKUP_DAILY_MS: i64 = 23 * 3_600_000;
/// Repair by itself: its first look after the engine starts, then about once a day.
const FIRST_LOOK: Duration = Duration::from_secs(5 * 60);
const LOOK_EVERY_MS: i64 = 86_400_000;
/// Files in `tmp` older than this are leftovers.
const TMP_OLD_MS: i64 = 86_400_000;
/// The engine's own files that are JSON; a damaged one is said, and only those Lumen makes again are set aside.
const JSON_FILES: &[&str] = &[
    "set.json",
    "set-cache.json",
    "account.json",
    "acp-agents.json",
    "agent-paths.json",
    FILE,
    super::path::FILE,
    // Round 16 (recover): the agents' environment values and extra sign-ins.
    crate::agent_env::FILE,
    crate::agent_env::SECRETS_FILE,
    crate::agents::instance::FILE,
];
const REMADE: &[&str] = &["set-cache.json"];

/// How far a run may go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Look,
    Repair,
    ByItself,
}

impl Mode {
    fn kind(self) -> HealthRunKind {
        match self {
            Mode::Look => HealthRunKind::Look,
            Mode::Repair => HealthRunKind::Repair,
            Mode::ByItself => HealthRunKind::ByItself,
        }
    }
    fn fixes(self) -> bool {
        self != Mode::Look
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Kept {
    /// Absent: on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    self_repair: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_look: Option<Time>,
    #[serde(default)]
    did: Vec<DidEntry>,
    /// Repair by itself's tries, by check.
    #[serde(default)]
    tries: BTreeMap<String, Vec<Time>>,
    /// Checks it gave up on (three tries in a day, still wrong), until one is seen fine or she repairs.
    #[serde(default)]
    gave_up: Vec<String>,
    // Only timestamps and fixed categories. No agent text, paths or device IDs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    live: Vec<(Time, LiveIssue)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum LiveIssue {
    SlowRequest,
    BranchScan,
    CodexRetry,
    FirstOutput,
    QuietAgent,
    WriteTimeout,
    #[serde(other)]
    Other,
}

impl LiveIssue {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::SlowRequest => "Request held up live updates",
            Self::BranchScan => "Slow background branch scan",
            Self::CodexRetry => "Codex reported a retry",
            Self::FirstOutput => "No first agent output for 90 seconds",
            Self::QuietAgent => "No agent activity for 90 seconds",
            Self::WriteTimeout => "Sending updates timed out",
            Self::Other => "Live update interrupted",
        }
    }
}

/// Health's own part of the engine.
#[derive(Default)]
pub struct HealthRt {
    kept: Mutex<Option<Kept>>,
    slow: Mutex<BTreeMap<String, std::time::Instant>>,
    last_run: Mutex<Option<HealthRun>>,
    restart: Notify,
    restarting: AtomicBool,
    /// One run at a time.
    running: tokio::sync::Mutex<()>,
}

impl HealthRt {
    // Known methods only. Each engine has its own history, even when several
    // engines run in one process. Repeated stalls remain visible after a minute.
    pub(crate) fn first_slow(&self, method: &str) -> bool {
        let mut seen = self.slow.lock().unwrap();
        if seen.get(method).is_some_and(|t| t.elapsed().as_secs() < 60) { return false; }
        seen.insert(method.to_owned(), std::time::Instant::now());
        true
    }

    /// Resolves when someone asked the engine to restart (a device's Restart, a Restore, a Reset).
    pub async fn restart_wanted(&self) {
        loop {
            let n = self.restart.notified();
            if self.restarting.load(Ordering::SeqCst) {
                return;
            }
            n.await;
        }
    }

    pub fn restart_asked(&self) -> bool {
        self.restarting.load(Ordering::SeqCst)
    }

    fn ask_restart(&self) {
        self.restarting.store(true, Ordering::SeqCst);
        self.restart.notify_waiters();
    }
}

fn read_kept(home: &Path) -> Kept {
    std::fs::read_to_string(home.join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_kept(home: &Path, k: &Kept) {
    let _ = write_atomic(&home.join(FILE), serde_json::to_string_pretty(k).expect("kept").as_bytes());
}

/// Writes a file whole or not at all: a new file of this user's alone, moved over the old one.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp = path.with_extension(format!("new-{}", std::process::id()));
    {
        let mut f = crate::util::create_private(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// A file time as milliseconds since 1970.
pub fn system_ms(t: std::time::SystemTime) -> i64 {
    t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

// ---------------------------------------------------------------------------------------------
// The checks on files alone

fn check(id: &str, title: &str, level: HealthLevel, words: impl Into<String>) -> HealthCheck {
    HealthCheck { id: id.into(), title: title.into(), level, words: words.into(), fix: None, go: None }
}

fn with_fix(mut c: HealthCheck, fix: &str) -> HealthCheck {
    c.fix = Some(fix.into());
    c
}

fn go(mut c: HealthCheck, part: &str) -> HealthCheck {
    c.go = Some(part.into());
    c
}

/// Bytes in a human's words.
pub fn bytes_words(n: u64) -> String {
    const K: f64 = 1024.0;
    let f = n as f64;
    if f >= K * K * K {
        format!("{:.1} GB", f / (K * K * K))
    } else if f >= K * K {
        format!("{:.0} MB", f / (K * K))
    } else if f >= K {
        format!("{:.0} KB", f / K)
    } else {
        format!("{n} bytes")
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

/// Free space on the disk that holds `dir`, for this user.
pub fn free_space(dir: &Path) -> Option<u64> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let c = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
        let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
        // SAFETY: a valid C string and a zeroed struct the call fills.
        if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
            return None;
        }
        #[allow(clippy::unnecessary_cast)]
        Some(s.f_bavail as u64 * s.f_frsize as u64)
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        let w: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut free = 0u64;
        // SAFETY: a NUL-ended wide string and an out value; the other two may be null.
        let ok = unsafe {
            windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
                w.as_ptr(),
                &mut free,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if ok == 0 { None } else { Some(free) }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = dir;
        None
    }
}

fn disk(home: &Path) -> HealthCheck {
    const T: &str = "Disk space";
    match free_space(home) {
        Some(n) if n < DISK_FAIL => go(
            check("disk", T, HealthLevel::Fail, format!("Only {} free where Lumen keeps its data: threads may stop saving.", bytes_words(n))),
            "health",
        ),
        Some(n) if n < DISK_WARN => check("disk", T, HealthLevel::Warn, format!("{} free. Lumen wants at least 2 GB to work well.", bytes_words(n))),
        Some(n) => check("disk", T, HealthLevel::Ok, format!("{} free.", bytes_words(n))),
        None => check("disk", T, HealthLevel::Ok, "Could not be read here."),
    }
}

/// The data folder: there, writable, this user's, and on a Mac and Linux readable by this user alone.
fn folder(home: &Path, mode: Mode) -> HealthCheck {
    const T: &str = "Lumen's folder";
    if !home.is_dir() {
        return check("folder", T, HealthLevel::Fail, "Lumen's data folder is not there.");
    }
    let probe = home.join(format!(".health-probe-{}", std::process::id()));
    let writes = std::fs::write(&probe, b"x").is_ok();
    let _ = std::fs::remove_file(&probe);
    if !writes {
        return check("folder", T, HealthLevel::Fail, "Lumen can't write to its data folder: nothing new can be saved.");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let Ok(meta) = std::fs::metadata(home) else { return check("folder", T, HealthLevel::Ok, "Lumen can read and write it.") };
        // SAFETY: geteuid has no preconditions.
        if meta.uid() != unsafe { libc::geteuid() } {
            return check("folder", T, HealthLevel::Fail, "Lumen's data folder belongs to another user of this computer.");
        }
        if meta.mode() & 0o077 != 0 {
            let c = with_fix(
                check("folder", T, HealthLevel::Warn, "Other users of this computer can look inside Lumen's data folder."),
                "Make it this user's alone.",
            );
            if !mode.fixes() {
                return c;
            }
            let _ = std::fs::set_permissions(home, std::fs::Permissions::from_mode(0o700));
            let now = std::fs::metadata(home).map(|m| m.mode() & 0o077).unwrap_or(1);
            return if now == 0 {
                check("folder", T, HealthLevel::Fixed, "It is this user's alone again.")
            } else {
                check("folder", T, HealthLevel::Couldnt, "Its permissions could not be changed; other users can still look inside.")
            };
        }
    }
    let _ = mode;
    check("folder", T, HealthLevel::Ok, "Lumen can read and write it, and it is this user's alone.")
}

/// The database answers SQLite's own quick check.
fn database(home: &Path) -> HealthCheck {
    const T: &str = "Threads and projects";
    let path = home.join("lumen-next.db");
    if !path.exists() {
        return check("database", T, HealthLevel::Ok, "Nothing saved yet.");
    }
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let said = rusqlite::Connection::open_with_flags(&path, flags)
        .and_then(|c| c.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0)));
    match said {
        Ok(s) if s == "ok" => check("database", T, HealthLevel::Ok, "Saved whole: SQLite's own check finds nothing wrong."),
        Ok(_) | Err(_) => go(
            check(
                "database",
                T,
                HealthLevel::Fail,
                "SQLite's own check finds damage in what Lumen saved. Restore a backup to put a whole copy back.",
            ),
            "health",
        ),
    }
}

/// The engine's JSON files read as JSON; a damaged cache is set aside (Lumen makes it again), anything else is said
/// and left as it is, so nothing of it is lost.
fn files(home: &Path, mode: Mode) -> HealthCheck {
    const T: &str = "Lumen's own files";
    let mut damaged: Vec<&str> = Vec::new();
    for name in JSON_FILES {
        let p = home.join(name);
        let Ok(bytes) = std::fs::read(&p) else { continue };
        if serde_json::from_slice::<Value>(&bytes).is_err() {
            damaged.push(name);
        }
    }
    if damaged.is_empty() {
        return check("files", T, HealthLevel::Ok, "Each of them reads.");
    }
    let (remade, kept): (Vec<&str>, Vec<&str>) = damaged.iter().partition(|n| REMADE.contains(n));
    let names = damaged.join(", ");
    if !mode.fixes() || remade.is_empty() {
        let c = check("files", T, HealthLevel::Fail, format!("{} can't be read: {names}.", plural(damaged.len(), "file", "files")));
        return if remade.is_empty() { c } else { with_fix(c, "Set the damaged cache aside; Lumen makes it again.") };
    }
    let stamp = stamp(now_ms());
    let mut moved = 0;
    for n in &remade {
        if std::fs::rename(home.join(n), home.join(format!("{n}.damaged-{stamp}"))).is_ok() {
            moved += 1;
        }
    }
    if moved == remade.len() && kept.is_empty() {
        check("files", T, HealthLevel::Fixed, format!("Set aside {names}, which Lumen makes again."))
    } else {
        check(
            "files",
            T,
            HealthLevel::Couldnt,
            format!("Left as they are, so nothing in them is lost: {}.", if kept.is_empty() { names } else { kept.join(", ") }),
        )
    }
}

/// `2026-11-25-1402`, in UTC.
pub fn stamp(ms: i64) -> String {
    let (y, m, d, hh, mm) = crate::setup::health::ymd_hm(ms);
    format!("{y:04}-{m:02}-{d:02}-{hh:02}{mm:02}")
}

/// Year, month, day, hour and minute of a time, in UTC.
pub fn ymd_hm(ms: i64) -> (i64, u32, u32, u32, u32) {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d, (rem / 3600) as u32, ((rem % 3600) / 60) as u32)
}

/// Whether no engine holds this data folder (its lock can be taken now).
pub fn no_engine(home: &Path) -> bool {
    let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).create(false).open(home.join("engine.lock")) else {
        return true;
    };
    f.try_lock().is_ok()
}

/// Leftovers: half-written files of an engine that is gone, and `tmp` files a day old. With no engine running, an
/// `engine.json` it left behind too.
fn leftovers(home: &Path, mode: Mode, here: bool) -> HealthCheck {
    const T: &str = "Leftover files";
    let mut found: Vec<PathBuf> = Vec::new();
    let own = format!("engine.json.{}", std::process::id());
    if let Ok(rd) = std::fs::read_dir(home) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let half = (n.starts_with("engine.json.") && n != own) || n == "acp-agents.json.new" || n.starts_with(".health-probe-");
            if half && e.file_type().is_ok_and(|t| t.is_file()) {
                found.push(e.path());
            }
        }
    }
    if !here && home.join("engine.json").exists() && no_engine(home) {
        found.push(home.join("engine.json"));
    }
    let old = now_ms() - TMP_OLD_MS;
    if let Ok(rd) = std::fs::read_dir(home.join("tmp")) {
        for e in rd.flatten() {
            let at = e.metadata().ok().and_then(|m| m.modified().ok()).map(system_ms).unwrap_or(i64::MAX);
            if at < old && e.file_type().is_ok_and(|t| t.is_file()) {
                found.push(e.path());
            }
        }
    }
    if found.is_empty() {
        return check("leftovers", T, HealthLevel::Ok, "None.");
    }
    let what = plural(found.len(), "leftover file", "leftover files");
    if !mode.fixes() {
        return with_fix(check("leftovers", T, HealthLevel::Warn, format!("{what} from earlier runs.")), "Take them out.");
    }
    let left = found.iter().filter(|p| std::fs::remove_file(p).is_err()).count();
    if left == 0 {
        check("leftovers", T, HealthLevel::Fixed, format!("Took out {what}."))
    } else {
        check("leftovers", T, HealthLevel::Couldnt, format!("{} could not be taken out.", plural(left, "file", "files")))
    }
}

/// The logs in the data folder: one past 8 MB is cut to its last 1 MB.
fn logs(home: &Path, mode: Mode) -> HealthCheck {
    const T: &str = "Logs";
    let mut big: Vec<(PathBuf, u64)> = Vec::new();
    let mut all = 0u64;
    if let Ok(rd) = std::fs::read_dir(home) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if !n.ends_with(".log") {
                continue;
            }
            let len = e.metadata().map(|m| m.len()).unwrap_or(0);
            all += len;
            if len > LOG_MOST {
                big.push((e.path(), len));
            }
        }
    }
    if big.is_empty() {
        return check("logs", T, HealthLevel::Ok, format!("{} in all.", bytes_words(all)));
    }
    let names: Vec<String> =
        big.iter().map(|(p, n)| format!("{} ({})", p.file_name().unwrap_or_default().to_string_lossy(), bytes_words(*n))).collect();
    if !mode.fixes() {
        return with_fix(check("logs", T, HealthLevel::Warn, format!("Grown large: {}.", names.join(", "))), "Keep only their last 1 MB.");
    }
    let cut = big.iter().filter(|(p, _)| cut_log(p).is_ok()).count();
    if cut == big.len() {
        check("logs", T, HealthLevel::Fixed, format!("Kept the last 1 MB of {}.", names.join(", ")))
    } else {
        check("logs", T, HealthLevel::Couldnt, "A log could not be cut: another program holds it.")
    }
}

/// Keeps a log's last [`LOG_KEEP`] bytes, in place (a program that appends to it goes on appending).
fn cut_log(p: &Path) -> std::io::Result<()> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let mut f = std::fs::OpenOptions::new().read(true).write(true).open(p)?;
    let len = f.metadata()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(LOG_KEEP)))?;
    let mut tail = Vec::with_capacity(LOG_KEEP as usize);
    f.read_to_end(&mut tail)?;
    // From the first whole line.
    let from = tail.iter().position(|b| *b == b'\n').map(|i| i + 1).unwrap_or(0);
    f.set_len(0)?;
    f.seek(SeekFrom::Start(0))?;
    f.write_all(&tail[from..])?;
    Ok(())
}

/// Every check that needs no engine, in the order a person reads them. `here`: run by the engine on its own folder.
pub fn file_checks(home: &Path, mode: Mode, here: bool) -> Vec<HealthCheck> {
    vec![disk(home), folder(home, mode), database(home), files(home, mode), leftovers(home, mode, here), logs(home, mode)]
}

/// The checks Repair by itself may fix.
const BY_ITSELF: &[&str] = &["folder", "files", "leftovers", "logs", "backups"];

// ---------------------------------------------------------------------------------------------
// The engine's own checks

impl Engine {
    fn kept<R>(&self, f: impl FnOnce(&mut Kept) -> R) -> R {
        let mut g = self.health.kept.lock().unwrap();
        let k = g.get_or_insert_with(|| read_kept(&self.home));
        f(k)
    }

    fn kept_save(&self) {
        let g = self.health.kept.lock().unwrap();
        if let Some(k) = g.as_ref() {
            write_kept(&self.home, k);
        }
    }

    pub fn health_rt(&self) -> &HealthRt {
        &self.health
    }

    /// Threads working now (not a bot's).
    pub(crate) fn working_now(&self) -> u32 {
        let st = self.lock();
        st.threads
            .values()
            .filter(|t| matches!(t.rec.shell.run, RunState::Working | RunState::Waiting) && !st.bots.is_bot_thread(&t.rec.shell.id))
            .count() as u32
    }

    fn agents_check(&self) -> HealthCheck {
        const T: &str = "Agents";
        let agents: Vec<Agent> = self.lock().agents.iter().filter(|a| !a.bot).cloned().collect();
        // r11-more: an agent that does not run on this system (Muse on Windows) is neither ready nor a problem.
        let found: Vec<&Agent> =
            agents.iter().filter(|a| a.installed && a.problem != Some(AgentProblem::NotHere)).collect();
        let out: Vec<&str> =
            found.iter().filter(|a| a.problem == Some(AgentProblem::NotSignedIn)).map(|a| a.name.as_str()).collect();
        let old: Vec<&str> = found.iter().filter(|a| a.problem == Some(AgentProblem::TooOld)).map(|a| a.name.as_str()).collect();
        let broken: Vec<&str> =
            found.iter().filter(|a| a.problem == Some(AgentProblem::FailedToStart)).map(|a| a.name.as_str()).collect();
        if found.is_empty() {
            return go(check("agents", T, HealthLevel::Warn, "No agent is installed on this computer yet."), "agents");
        }
        let ready = found.len() - out.len() - old.len() - broken.len();
        let mut words = format!("{} ready", plural(ready, "agent", "agents"));
        let mut level = HealthLevel::Ok;
        for (list, said) in [(&out, "signed out"), (&old, "too old"), (&broken, "would not start")] {
            if !list.is_empty() {
                words.push_str(&format!("; {} {said}", list.join(", ")));
                level = HealthLevel::Warn;
            }
        }
        words.push('.');
        let c = check("agents", T, level, words);
        if level == HealthLevel::Ok { c } else { go(with_fix(c, "Look for them again."), "agents") }
    }

    fn backups_check(&self, mode: Mode) -> HealthCheck {
        const T: &str = "Backups";
        let last = super::backup::list(&self.home).into_iter().map(|b| b.at).max();
        let any = !self.lock().threads.is_empty();
        let now = now_ms();
        let stale = last.is_none_or(|t| now - t > BACKUP_WARN_MS);
        let daily = last.is_none_or(|t| now - t > BACKUP_DAILY_MS);
        let said = |t: Time| format!("The last was made {}.", ago(now - t));
        if !any {
            return check("backups", T, HealthLevel::Ok, last.map(said).unwrap_or_else(|| "Nothing to back up yet.".into()));
        }
        // Repair by itself makes the day's backup whether or not it is late: that is not a fix, and not listed.
        if mode == Mode::ByItself && daily && !stale && self.backup_make(BackupWhy::Auto).is_ok() {
            return check("backups", T, HealthLevel::Ok, "Made today's backup.");
        }
        if !stale {
            return check("backups", T, HealthLevel::Ok, last.map(said).unwrap_or_default());
        }
        let words = last.map(|t| format!("The last was made {}.", ago(now - t))).unwrap_or_else(|| "There is no backup yet.".into());
        if !mode.fixes() {
            return go(with_fix(check("backups", T, HealthLevel::Warn, words), "Make one now."), "health");
        }
        match self.backup_make(if mode == Mode::ByItself { BackupWhy::Auto } else { BackupWhy::Hand }) {
            Ok(_) => check("backups", T, HealthLevel::Fixed, "Made a backup."),
            Err(e) => check("backups", T, HealthLevel::Couldnt, format!("A backup could not be made: {}", e.message)),
        }
    }

    fn crashes_check(&self) -> HealthCheck {
        const T: &str = "Crashes";
        let week = now_ms() - 7 * 86_400_000;
        let n = super::crash::list(&self.home).iter().filter(|c| c.at > week).count();
        if n == 0 {
            check("crashes", T, HealthLevel::Ok, "None this week.")
        } else {
            go(
                check(
                    "crashes",
                    T,
                    HealthLevel::Warn,
                    format!("The engine stopped on an error {} this week. Its records can go in a report.", times(n)),
                ),
                "health",
            )
        }
    }

    fn terminal_check(&self) -> HealthCheck {
        const T: &str = "The lumen command";
        let s = super::path::state(&self.home);
        if s.on_path {
            check("terminal", T, HealthLevel::Ok, "Works in a new terminal.")
        } else {
            go(check("terminal", T, HealthLevel::Ok, "Not on PATH: Settings, Health puts it there when asked."), "health")
        }
    }

    fn reach_check(&self) -> HealthCheck {
        const T: &str = "Other devices";
        let r = self.remote_get();
        let relay = r.relay.as_ref();
        let paired = r.devices.len();
        if !r.enabled && relay.is_none() {
            return check("reach", T, HealthLevel::Ok, "This computer is not open to other devices.");
        }
        let mut words = format!("{} paired", plural(paired, "device", "devices"));
        let online = r.devices.iter().filter(|d| d.online).count();
        if online > 0 {
            words.push_str(&format!(", {online} connected now"));
        }
        let mut level = HealthLevel::Ok;
        if let Some(rel) = relay {
            match rel.reach {
                RelayReach::Online => words.push_str("; the relay answers"),
                RelayReach::Waiting => {
                    words.push_str("; the relay can't be reached, Lumen tries again by itself");
                    level = HealthLevel::Warn;
                }
                _ => words.push_str("; connecting to the relay"),
            }
        }
        words.push('.');
        let c = check("reach", T, level, words);
        if level == HealthLevel::Ok { c } else { go(c, "devices") }
    }

    // Run outside the state lock and the request path. Coalesce bursts of the
    // same symptom and retain a small history across restarts for support.
    pub(crate) fn live_issue(self: &Arc<Self>, issue: LiveIssue) {
        let engine = self.clone();
        let at = now_ms();
        tokio::task::spawn_blocking(move || {
            let label = issue.label();
            let fresh = engine.kept(|k| {
                k.live.retain(|(t, _)| *t > at - 7 * 86_400_000);
                if k.live.iter().any(|(t, name)| *name == issue && at.abs_diff(*t) < 60_000) {
                    return false;
                }
                k.live.push((at, issue));
                k.live.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
                k.live.truncate(32);
                true
            });
            if fresh {
                eprintln!("lumen-engine: live updates at {at}: {label}");
                engine.kept_save();
            }
        });
    }

    pub(super) fn live_history(&self) -> Vec<(Time, LiveIssue)> {
        let since = now_ms() - 7 * 86_400_000;
        self.kept(|k| k.live.iter().filter(|(at, _)| *at > since).cloned().collect())
    }

    fn live_checks(&self) -> [HealthCheck; 2] {
        let (waiting, longest, active, quiet, retries) = {
            let st = self.lock();
            let mut waiting = 0;
            let mut longest = 0;
            for c in st.conns.values() {
                if let Some((count, age)) = c.backlog() {
                    waiting += count;
                    longest = longest.max(age.as_secs());
                }
            }
            let mut active = 0;
            let mut quiet = 0;
            let mut retries = 0;
            for t in st.threads.values() {
                let Some(r) = t.run.as_ref() else { continue };
                if !r.pendings.is_empty() || r.held || t.rec.shell.waiting_on.is_some() { continue; }
                active += 1;
                if t.rec.shell.agent_wait.is_some() {
                    retries += 1;
                } else if r.silent() {
                    quiet += 1;
                }
            }
            (waiting, longest, active, quiet, retries)
        };
        let history = self.live_history();
        let recent = |agent: bool| history.iter().find(|(_, name)| {
            matches!(name, LiveIssue::CodexRetry | LiveIssue::FirstOutput | LiveIssue::QuietAgent) == agent
        }).map(|(at, name)| format!(" Latest event at {}. {}.", super::report::when(*at), name.label())).unwrap_or_default();
        let live = if waiting == 0 { "No events held by requests.".to_string() }
            else { format!("Events held by requests: {waiting}. Oldest has waited {longest} s.") };
        [
            check("live", "Live updates", if longest >= 3 { HealthLevel::Warn } else { HealthLevel::Ok },
                format!("{live}{}", recent(false))),
            check("progress", "Agent activity", if quiet + retries > 0 { HealthLevel::Warn } else { HealthLevel::Ok },
                format!("Active runs: {active}. Provider waits: {retries}. Quiet for at least 90 s without a running tool: {quiet}.{}", recent(true))),
        ]
    }

    fn engine_check(&self) -> HealthCheck {
        let up = now_ms() - self.started_at;
        check(
            "engine",
            "The engine",
            HealthLevel::Ok,
            format!(
                "{} answers, running for {}.",
                lumen_update::version_words(env!("CARGO_PKG_VERSION"), lumen_update::BUILD),
                span(up)
            ),
        )
    }

    /// Runs every check. Repair fixes what is safe; Repair by itself only [`BY_ITSELF`], within its limits.
    pub async fn health_run(self: &Arc<Self>, mode: Mode) -> HealthRun {
        let _one = self.health.running.lock().await;
        self.store.flush().await;
        let home = self.home.clone();
        let e = self.clone();
        let mut checks = tokio::task::spawn_blocking(move || {
            let allowed = |id: &str| match mode {
                Mode::Look => false,
                Mode::Repair => true,
                Mode::ByItself => BY_ITSELF.contains(&id) && e.may_try(id),
            };
            let m = |id: &str| if allowed(id) { mode } else { Mode::Look };
            let mut c = vec![e.engine_check()];
            c.extend(e.live_checks());
            c.push(disk(&home));
            c.push(folder(&home, m("folder")));
            c.push(database(&home));
            c.push(files(&home, m("files")));
            c.push(leftovers(&home, m("leftovers"), true));
            c.push(logs(&home, m("logs")));
            c.push(e.backups_check(if mode == Mode::ByItself && !allowed("backups") { Mode::ByItself } else { m("backups") }));
            c.push(e.crashes_check());
            c.push(e.agents_check());
            c.push(e.reach_check());
            c.push(e.terminal_check());
            c
        })
        .await
        .unwrap_or_default();
        // Repair: agents looked for again, and said as they are found now.
        if mode == Mode::Repair && checks.iter().any(|c| c.id == "agents" && c.level != HealthLevel::Ok) {
            self.detect_agents().await;
            let after = self.agents_check();
            if let Some(c) = checks.iter_mut().find(|c| c.id == "agents") {
                *c = HealthCheck {
                    level: if after.level == HealthLevel::Ok { HealthLevel::Fixed } else { HealthLevel::Couldnt },
                    words: if after.level == HealthLevel::Ok {
                        format!("Looked again: {}", after.words)
                    } else {
                        format!("Looked again, and still: {} Sign in or update them in Settings, Agents.", after.words)
                    },
                    fix: None,
                    ..after
                };
            }
        }
        let run = HealthRun { kind: mode.kind(), at: now_ms(), checks };
        self.after_run(&run);
        run
    }

    /// Repair by itself: whether a check may be tried now (once an hour, three times a day, not given up on).
    fn may_try(&self, id: &str) -> bool {
        let now = now_ms();
        self.kept(|k| {
            if k.gave_up.iter().any(|g| g == id) {
                return false;
            }
            let t = k.tries.get(id).map(Vec::as_slice).unwrap_or(&[]);
            // A try dated in the future (a clock set back) counts for nothing.
            let t: Vec<Time> = t.iter().copied().filter(|x| *x <= now).collect();
            !t.iter().any(|x| now - x < 3_600_000) && t.iter().filter(|x| now - **x < 86_400_000).count() < 3
        })
    }

    /// What a run leaves: the last run; for Repair by itself, its tries, what it gave up on, and Done by itself.
    fn after_run(&self, run: &HealthRun) {
        *self.health.last_run.lock().unwrap() = Some(run.clone());
        let now = run.at;
        let mut fresh: Vec<DidEntry> = Vec::new();
        self.kept(|k| {
            for c in &run.checks {
                // Seen fine: whatever was given up on it is let go.
                if c.level == HealthLevel::Ok {
                    k.gave_up.retain(|g| g != &c.id);
                }
            }
            if run.kind == HealthRunKind::Repair {
                k.gave_up.clear();
                k.tries.clear();
            }
            if run.kind != HealthRunKind::ByItself {
                return;
            }
            k.last_look = Some(now);
            for c in &run.checks {
                let outcome = match c.level {
                    HealthLevel::Fixed => DidOutcome::Done,
                    HealthLevel::Couldnt => DidOutcome::Couldnt,
                    _ => continue,
                };
                let tries = k.tries.entry(c.id.clone()).or_default();
                tries.push(now);
                tries.retain(|x| now - x < 86_400_000);
                let mut words = format!("{}: {}", c.title, c.words);
                if outcome == DidOutcome::Couldnt && tries.len() >= 3 {
                    k.gave_up.push(c.id.clone());
                    words.push_str(" It has stopped trying; Repair tries again.");
                }
                fresh.push(DidEntry { id: new_id("did"), at: now, check: c.id.clone(), outcome, words });
            }
            k.did.splice(0..0, fresh.iter().rev().cloned());
            let old = now - HEALTH_DID_DAYS * 86_400_000;
            k.did.retain(|d| d.at > old);
            k.did.truncate(HEALTH_DID_MOST);
        });
        self.kept_save();
        if !fresh.is_empty() {
            self.lock().emit(Event::HealthDid(HealthDidEvent { entries: fresh }));
        }
    }

    /// Round 16 (recover): entries made outside a run (what was recovered, `recover.rs`) put at the top of Done by
    /// itself's list and sent to her devices.
    pub(crate) fn health_add_did(&self, mut fresh: Vec<DidEntry>) {
        fresh.sort_by(|a, b| b.at.cmp(&a.at));
        let now = now_ms();
        self.kept(|k| {
            k.did.splice(0..0, fresh.iter().cloned());
            let old = now - HEALTH_DID_DAYS * 86_400_000;
            k.did.retain(|d| d.at > old);
            k.did.truncate(HEALTH_DID_MOST);
        });
        self.kept_save();
        self.lock().emit(Event::HealthDid(HealthDidEvent { entries: fresh }));
    }

    pub(crate) fn health_state(&self, local: bool) -> HealthState {
        self.recovered_take();
        let (self_repair, last_look, did) = self.kept(|k| (k.self_repair.unwrap_or(true), k.last_look, k.did.clone()));
        HealthState {
            self_repair,
            last_look,
            last_run: self.health.last_run.lock().unwrap().clone(),
            did,
            crashes: super::crash::list(&self.home),
            backups: super::backup::list(&self.home),
            cli: local.then(|| super::path::state(&self.home)),
            working: self.working_now(),
        }
    }

    /// Repair by itself, and the day's backup, while the engine runs: a first look a few minutes after it starts,
    /// then about once a day (woken once an hour to read the clock, so a computer that slept catches up).
    pub(crate) async fn health_timer(self: Arc<Self>) {
        tokio::time::sleep(FIRST_LOOK).await;
        loop {
            if self.closing.load(Ordering::SeqCst) {
                return;
            }
            let last = self.kept(|k| k.last_look);
            if last.is_none_or(|t| now_ms() - t >= LOOK_EVERY_MS || t > now_ms()) {
                self.health_by_itself().await;
            }
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
    }

    /// One look of Repair by itself now: its fixes when the switch is on, the day's backup either way.
    pub async fn health_by_itself(self: &Arc<Self>) -> HealthRun {
        let on = self.kept(|k| k.self_repair.unwrap_or(true));
        if on {
            return self.health_run(Mode::ByItself).await;
        }
        // Off: it looks and fixes nothing; the day's backup is no fix and is made all the same.
        let e = self.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let last = super::backup::list(&e.home).into_iter().map(|b| b.at).max();
            if !e.lock().threads.is_empty() && last.is_none_or(|t| now_ms() - t > BACKUP_DAILY_MS) {
                let _ = e.backup_make(BackupWhy::Auto);
            }
        })
        .await;
        self.kept(|k| k.last_look = Some(now_ms()));
        self.kept_save();
        self.health_run(Mode::Look).await
    }

    pub(crate) async fn health_call(
        self: &Arc<Self>,
        conn: u64,
        method: &str,
        p: Value,
        local: bool,
    ) -> Option<ApiResult<Value>> {
        let _ = conn;
        Some(match method {
            HealthGet::NAME => ok(self.health_state(local)),
            HealthCheckRun::NAME => ok(self.health_run(Mode::Look).await),
            HealthRepair::NAME => ok(self.health_run(Mode::Repair).await),
            HealthSet::NAME => match params::<HealthSetParams>(p) {
                Ok(p) => {
                    self.kept(|k| k.self_repair = if p.self_repair { None } else { Some(false) });
                    self.kept_save();
                    ok(self.health_state(local))
                }
                Err(e) => Err(e),
            },
            HealthReportGet::NAME => match params::<HealthReportParams>(p) {
                Ok(p) => {
                    let e = self.clone();
                    let last = self.health.last_run.lock().unwrap().clone();
                    let run = match last {
                        Some(r) if now_ms() - r.at < 60_000 => r,
                        _ => self.health_run(Mode::Look).await,
                    };
                    match tokio::task::spawn_blocking(move || e.report(&p, &run)).await {
                        Ok(r) => ok(r),
                        Err(_) => Err(ApiError::new(ErrorCode::Internal, "the report could not be made")),
                    }
                }
                Err(e) => Err(e),
            },
            HealthClearCrashes::NAME => {
                super::crash::clear(&self.home);
                ok(self.health_state(local))
            }
            BackupMake::NAME => {
                let e = self.clone();
                self.store.flush().await;
                match tokio::task::spawn_blocking(move || e.backup_make(BackupWhy::Hand)).await {
                    Ok(r) => r.and_then(ok),
                    Err(_) => Err(ApiError::new(ErrorCode::Internal, "the backup could not be made")),
                }
            }
            BackupLookGet::NAME => match params::<IdParams>(p) {
                Ok(p) => self.backup_look(&p.id).and_then(ok),
                Err(e) => Err(e),
            },
            BackupRestore::NAME => match params::<IdParams>(p) {
                Ok(p) => {
                    self.store.flush().await;
                    let r = self.backup_restore(&p.id);
                    if r.is_ok() {
                        self.health.ask_restart();
                    }
                    r.and_then(|_| ok(Empty {}))
                }
                Err(e) => Err(e),
            },
            BackupReset::NAME => match params::<BackupResetParams>(p) {
                Ok(p) if p.sure => {
                    self.store.flush().await;
                    let r = self.backup_reset();
                    if r.is_ok() {
                        self.health.ask_restart();
                    }
                    r.and_then(|_| ok(Empty {}))
                }
                Ok(_) => Err(ApiError::bad("Reset Workspace needs sure: true")),
                Err(e) => Err(e),
            },
            BackupSave::NAME => match params::<BackupSaveParams>(p) {
                Ok(p) => self.backup_save(&p.id, Path::new(&p.folder)).and_then(ok),
                Err(e) => Err(e),
            },
            BackupImport::NAME => match params::<BackupImportParams>(p) {
                Ok(p) => self.backup_import(Path::new(&p.path)).and_then(ok),
                Err(e) => Err(e),
            },
            EngineRestart::NAME => {
                self.health.ask_restart();
                ok(Empty {})
            }
            CliPath::NAME => match params::<CliPathParams>(p) {
                Ok(p) => {
                    let home = self.home.clone();
                    match tokio::task::spawn_blocking(move || super::path::set(&home, p.on)).await {
                        Ok(r) => r.map_err(ApiError::bad).and_then(ok),
                        Err(_) => Err(ApiError::new(ErrorCode::Internal, "PATH could not be changed")),
                    }
                }
                Err(e) => Err(e),
            },
            _ => return None,
        })
    }
}

/// `2 times`, `once`.
fn times(n: usize) -> String {
    match n {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{n} times"),
    }
}

/// `3 h 2 min`, `5 min`, `2 days`.
pub fn span(ms: i64) -> String {
    let m = (ms / 60_000).max(0);
    if m < 60 {
        format!("{m} min")
    } else if m < 48 * 60 {
        if m % 60 == 0 { format!("{} h", m / 60) } else { format!("{} h {} min", m / 60, m % 60) }
    } else {
        format!("{} days", m / 1440)
    }
}

/// `5 minutes ago`, `3 hours ago`, `2 days ago`.
pub fn ago(ms: i64) -> String {
    let m = (ms / 60_000).max(0);
    if m < 2 {
        "just now".into()
    } else if m < 120 {
        format!("{m} minutes ago")
    } else if m < 48 * 60 {
        format!("{} hours ago", m / 60)
    } else {
        format!("{} days ago", m / 1440)
    }
}

fn params<T: serde::de::DeserializeOwned>(v: Value) -> ApiResult<T> {
    serde_json::from_value(v).map_err(|e| ApiError::bad(e.to_string()))
}

fn ok<T: serde::Serialize>(v: T) -> ApiResult<Value> {
    Ok(serde_json::to_value(v).expect("a reply serializes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calendar_reads_utc() {
        assert_eq!(ymd_hm(0), (1970, 1, 1, 0, 0));
        // 2026-11-25 14:02 UTC
        assert_eq!(ymd_hm(1_795_615_320_000), (2026, 11, 25, 14, 2));
        assert_eq!(stamp(1_795_615_320_000), "2026-11-25-1402");
    }

    #[test]
    fn spans_and_ages_read_as_words() {
        assert_eq!(span(5 * 60_000), "5 min");
        assert_eq!(span(182 * 60_000), "3 h 2 min");
        assert_eq!(span(3 * 86_400_000), "3 days");
        assert_eq!(ago(30_000), "just now");
        assert_eq!(ago(3 * 3_600_000), "3 hours ago");
        assert_eq!(bytes_words(72 * (1 << 30)), "72.0 GB");
    }

    #[test]
    fn a_big_log_keeps_its_last_whole_lines() {
        let d = std::env::temp_dir().join(format!("lumen-health-log-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("engine.log");
        let line = "lumen-engine: a line of the log that is about sixty characters long.\n";
        let mut s = String::new();
        while (s.len() as u64) < LOG_MOST + 4096 {
            s.push_str(line);
        }
        std::fs::write(&p, &s).unwrap();
        let c = logs(&d, Mode::Look);
        assert_eq!(c.level, HealthLevel::Warn);
        let c = logs(&d, Mode::Repair);
        assert_eq!(c.level, HealthLevel::Fixed, "{c:?}");
        let after = std::fs::read_to_string(&p).unwrap();
        assert!(after.len() as u64 <= LOG_KEEP && after.starts_with("lumen-engine: a line"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
