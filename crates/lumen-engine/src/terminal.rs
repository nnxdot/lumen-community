//! Terminals in a thread (`docs/PROTOCOL-2.md`, "A terminal in a thread").
//!
//! A terminal is the person's own shell, with the person's rights, started in the thread's folder through a pty
//! (`portable-pty`: openpty on a Mac and Linux, ConPTY on Windows). Only a person's connection drives it: no agent
//! is ever given a way to write to one or to read what it shows.
//!
//! Each terminal has three threads that sleep in the system while nothing happens (a reader, a writer and a waiter)
//! and one task that batches what the reader read: at most about 30 `terminal.output` events a second, each at most
//! [`BATCH`] bytes; while a batch waits, the reader is held back, so a flood of output slows the shell instead of
//! filling memory. The last [`TERMINAL_SCROLLBACK`] bytes are kept for a client that attaches later. A connection
//! that has been sent [`TERMINAL_WINDOW`] bytes more than it acknowledged is sent nothing more until it catches up,
//! and then the kept output in one `reset`, so a slow phone never holds the engine's memory or the shell.
//!
//! A terminal ends with its whole process tree: on a Mac and Linux every process in the shell's session gets a
//! hangup, then is killed after two seconds; on Windows a Job Object holds the shell and everything it starts. That
//! happens when the shell exits by itself, on `terminal.close`, when its thread is deleted and when the engine stops.

use std::{
    collections::HashMap,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use lumen_proto::*;
use portable_pty::{CommandBuilder, MasterPty, PtySize};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite::Utf8Bytes;

use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    util::{new_id, now_ms},
};

/// The most bytes in one `terminal.output`.
const BATCH: usize = 128 * 1024;
/// The least time between two batches of one terminal: about 30 a second.
const BATCH_GAP: Duration = Duration::from_millis(33);
/// One read from the pty.
const READ: usize = 16 * 1024;
/// Reads waiting for the batcher before the reader is held back.
const READS_WAITING: usize = 4;
/// Input written to a terminal and not yet taken by it, before `terminal.write` refuses more.
const INPUT_MAX: usize = 1024 * 1024;
/// How long a hung-up process may take before it is killed.
const GRACE: Duration = Duration::from_secs(2);

/// Every terminal of the engine, kept in the engine's state.
#[derive(Default)]
pub(crate) struct Terms {
    map: HashMap<Id, Term>,
    /// The shell to start in place of the person's, for tests: the program and its arguments.
    shell: Option<Vec<String>>,
}

impl Terms {
    pub fn new(shell: Option<Vec<String>>) -> Terms {
        Terms { map: HashMap::new(), shell }
    }
}

struct Term {
    info: Terminal,
    /// The pty's own end; `None` once the shell has ended (dropped then, which on Windows closes the console).
    master: Option<Box<dyn MasterPty + Send>>,
    input: Option<std::sync::mpsc::Sender<Vec<u8>>>,
    input_waiting: Arc<AtomicUsize>,
    proc: Arc<Proc>,
    /// The output kept for a client that attaches later.
    kept: String,
    /// Bytes of output since the terminal started.
    offset: u64,
    /// The connections that attached it.
    views: HashMap<u64, View>,
    /// `terminal.close` was called: it is removed as soon as its shell has ended.
    closing: bool,
    /// PROJECTS.md: told when the shell ends, with its exit code (a worktree's setup waits on it).
    ended: Vec<oneshot::Sender<Option<i64>>>,
}

/// PROJECTS.md: one of a project's scripts, run by her shell in place of an interactive one.
pub(crate) struct ScriptRun {
    pub name: String,
    pub command: String,
}

/// The arguments that make `shell` run `command` and end: `-c` for a Unix shell (after `-l`, so it reads her
/// profile), `-Command` for PowerShell, `/C` for cmd.
fn script_args(shell: &Path, mut args: Vec<String>, command: &str) -> Vec<String> {
    let name = shell_name(shell).to_ascii_lowercase();
    args.push(match name.as_str() {
        "cmd" => "/C",
        "pwsh" | "powershell" => "-Command",
        _ => "-c",
    }
    .into());
    args.push(command.to_string());
    args
}

#[derive(Clone, Copy)]
struct View {
    sent: u64,
    acked: u64,
    behind: bool,
}

// ---------------------------------------------------------------------------------------------
// The shell's processes

/// What ends a terminal's processes.
struct Proc {
    #[cfg(unix)]
    pid: libc::pid_t,
    /// Set once the shell is reaped: from then on its id may belong to another process, so nothing is signalled.
    #[cfg(unix)]
    reaped: Mutex<bool>,
    #[cfg(windows)]
    job: Option<crate::proc::win::Job>,
    #[cfg(windows)]
    // The full path: `lumen_proto::*` brings a struct named `Sync`, which hides the trait.
    killer: Mutex<Box<dyn portable_pty::ChildKiller + Send + std::marker::Sync>>,
}

impl Proc {
    /// Asks every process of the terminal to stop: a hangup (and a continue, for stopped jobs) to its whole session.
    /// On Windows there is no asking: the job is ended.
    fn hang_up(&self) {
        #[cfg(unix)]
        {
            let reaped = self.reaped.lock().unwrap_or_else(|p| p.into_inner());
            if !*reaped {
                unix::signal_session(self.pid, libc::SIGHUP);
                unix::signal_session(self.pid, libc::SIGCONT);
            }
        }
        #[cfg(windows)]
        self.kill();
    }

    /// Ends every process of the terminal.
    fn kill(&self) {
        #[cfg(unix)]
        {
            let reaped = self.reaped.lock().unwrap_or_else(|p| p.into_inner());
            if !*reaped {
                unix::signal_session(self.pid, libc::SIGKILL);
            }
        }
        #[cfg(windows)]
        {
            match &self.job {
                Some(j) => j.terminate(),
                None => {
                    let _ = self.killer.lock().unwrap_or_else(|p| p.into_inner()).kill();
                }
            }
        }
    }

    /// Processes still in the session besides the shell itself.
    #[cfg(unix)]
    fn others(&self) -> usize {
        let reaped = self.reaped.lock().unwrap_or_else(|p| p.into_inner());
        if *reaped { 0 } else { unix::session_members(self.pid).into_iter().filter(|p| *p != self.pid).count() }
    }
}

#[cfg(unix)]
mod unix {
    /// The processes whose session is `sid`.
    pub fn session_members(sid: libc::pid_t) -> Vec<libc::pid_t> {
        all_pids()
            .into_iter()
            // SAFETY: getsid only reads the process table; a pid that is gone returns -1.
            .filter(|&p| p > 0 && unsafe { libc::getsid(p) } == sid)
            .collect()
    }

    pub fn signal_session(sid: libc::pid_t, sig: libc::c_int) {
        for p in session_members(sid) {
            // SAFETY: kill has no memory effects; a process that is gone only returns an error.
            unsafe {
                libc::kill(p, sig);
            }
        }
        // The shell's own group, in case the process list could not be read.
        // SAFETY: as above.
        unsafe {
            libc::killpg(sid, sig);
        }
    }

    #[cfg(target_os = "macos")]
    fn all_pids() -> Vec<libc::pid_t> {
        // SAFETY: proc_listallpids writes at most `size` bytes into the buffer and returns how many pids it wrote;
        // with a null buffer it returns how many there are.
        unsafe {
            let n = libc::proc_listallpids(std::ptr::null_mut(), 0);
            if n <= 0 {
                return vec![];
            }
            let mut buf: Vec<libc::pid_t> = vec![0; n as usize + 64];
            let size = (buf.len() * std::mem::size_of::<libc::pid_t>()) as libc::c_int;
            let got = libc::proc_listallpids(buf.as_mut_ptr().cast(), size);
            buf.truncate(got.max(0) as usize);
            buf
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn all_pids() -> Vec<libc::pid_t> {
        let Ok(dir) = std::fs::read_dir("/proc") else { return vec![] };
        dir.filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok()).collect()
    }

    /// Waits until the process has ended, without reaping it, so its id stays its own meanwhile.
    pub fn wait_exited(pid: libc::pid_t) {
        loop {
            // SAFETY: waitid writes only into `info`, which is zeroed and its own size.
            let r = unsafe {
                let mut info: libc::siginfo_t = std::mem::zeroed();
                libc::waitid(libc::P_PID, pid as libc::id_t, &mut info, libc::WEXITED | libc::WNOWAIT)
            };
            if r == 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
                return;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The shell

/// The shell to start and its arguments: the person's own login shell.
fn person_shell(forced: Option<&Vec<String>>) -> ApiResult<(PathBuf, Vec<String>)> {
    if let Some(v) = forced.filter(|v| !v.is_empty()) {
        return Ok((PathBuf::from(&v[0]), v[1..].to_vec()));
    }
    if let Some(v) = std::env::var("LUMEN_NEXT_TERMINAL_SHELL").ok().filter(|v| !v.trim().is_empty()) {
        // For end-to-end checks: the program, then its arguments, split on spaces.
        let mut parts = v.split_whitespace().map(str::to_string);
        let program = parts.next().unwrap_or_default();
        return Ok((PathBuf::from(program), parts.collect()));
    }
    #[cfg(unix)]
    {
        let from_env = std::env::var_os("SHELL").map(PathBuf::from).filter(|p| p.is_absolute() && p.is_file());
        let shell = from_env.or_else(unix_account_shell).unwrap_or_else(|| PathBuf::from("/bin/sh"));
        // A login shell, as a Mac's Terminal starts: an app started from the Dock lacks the person's PATH, and the
        // login shell reads it from their profile.
        let name = shell_name(&shell);
        let login = matches!(name.as_str(), "bash" | "zsh" | "sh" | "fish" | "ksh" | "dash" | "mksh" | "tcsh" | "csh");
        Ok((shell, if login { vec!["-l".into()] } else { vec![] }))
    }
    #[cfg(windows)]
    {
        // PowerShell 7 when it is installed, else Windows PowerShell, else cmd. Each by its full path, so a folder
        // the terminal starts in can never supply the program.
        let system = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let mut tried: Vec<PathBuf> = vec![];
        if let Some(p) = std::env::var_os("ProgramFiles") {
            tried.push(PathBuf::from(p).join("PowerShell").join("7").join("pwsh.exe"));
        }
        if let Some(p) = crate::proc::Search::default().find("pwsh").filter(|p| p.is_absolute()) {
            tried.push(p);
        }
        tried.push(system.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe"));
        for p in tried {
            if p.is_file() {
                return Ok((p, vec!["-NoLogo".into()]));
            }
        }
        Ok((system.join("System32").join("cmd.exe"), vec![]))
    }
    #[cfg(not(any(unix, windows)))]
    Err(ApiError::new(ErrorCode::Unavailable, "no terminal on this system"))
}

/// The login shell in the account's own record.
#[cfg(unix)]
fn unix_account_shell() -> Option<PathBuf> {
    // SAFETY: getpwuid_r writes the record into `pw` and its strings into `buf`, both ours and of the sizes given;
    // the shell's string is copied out before either goes.
    unsafe {
        let mut pw: libc::passwd = std::mem::zeroed();
        let mut buf = vec![0 as libc::c_char; 4096];
        let mut out: *mut libc::passwd = std::ptr::null_mut();
        let r = libc::getpwuid_r(libc::getuid(), &mut pw, buf.as_mut_ptr(), buf.len(), &mut out);
        if r != 0 || out.is_null() || pw.pw_shell.is_null() {
            return None;
        }
        let s = std::ffi::CStr::from_ptr(pw.pw_shell).to_string_lossy().into_owned();
        let p = PathBuf::from(s);
        (p.is_absolute() && p.is_file()).then_some(p)
    }
}

/// The question "where is the cursor?" (DSR 6), and the answer for a new terminal: the top left.
#[cfg_attr(not(windows), allow(dead_code))]
const CURSOR_QUESTION: &[u8] = b"\x1b[6n";
#[cfg_attr(not(windows), allow(dead_code))]
const CURSOR_AT_START: &[u8] = b"\x1b[1;1R";

/// A console's first output without its cursor question, when it asked one; `None` when it did not.
#[cfg_attr(not(windows), allow(dead_code))]
fn without_cursor_question(first: &[u8]) -> Option<Vec<u8>> {
    let at = first.windows(CURSOR_QUESTION.len()).position(|w| w == CURSOR_QUESTION)?;
    let mut rest = first[..at].to_vec();
    rest.extend_from_slice(&first[at + CURSOR_QUESTION.len()..]);
    Some(rest)
}

/// "zsh" for `/bin/zsh`, "pwsh" for `C:\…\pwsh.exe`.
fn shell_name(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Bytes read from a pty, as text: a character cut between two reads waits for the rest, and bytes that are not
/// UTF-8 become U+FFFD.
#[derive(Default)]
struct Utf8Carry(Vec<u8>);

impl Utf8Carry {
    fn decode(&mut self, bytes: &[u8]) -> String {
        let mut all = std::mem::take(&mut self.0);
        all.extend_from_slice(bytes);
        let mut out = String::with_capacity(all.len());
        let mut rest: &[u8] = &all;
        loop {
            match std::str::from_utf8(rest) {
                Ok(s) => {
                    out.push_str(s);
                    break;
                }
                Err(e) => {
                    let (good, bad) = rest.split_at(e.valid_up_to());
                    // SAFETY-free: `good` was just checked.
                    out.push_str(std::str::from_utf8(good).unwrap_or_default());
                    match e.error_len() {
                        Some(n) => {
                            out.push('\u{FFFD}');
                            rest = &bad[n..];
                        }
                        None => {
                            // An unfinished character at the end: keep it for the next read.
                            self.0 = bad.to_vec();
                            break;
                        }
                    }
                }
            }
        }
        out
    }
}

/// Keeps the last [`TERMINAL_SCROLLBACK`] bytes: when it grows past that, the oldest quarter goes, cut at a line end
/// where there is one near.
fn keep(kept: &mut String, more: &str) {
    kept.push_str(more);
    if kept.len() <= TERMINAL_SCROLLBACK {
        return;
    }
    let mut cut = kept.len() - TERMINAL_SCROLLBACK * 3 / 4;
    while !kept.is_char_boundary(cut) {
        cut += 1;
    }
    let near = (cut + 4096).min(kept.len());
    if let Some(nl) = kept[cut..near].find('\n') {
        cut += nl + 1;
    }
    kept.drain(..cut);
}

// ---------------------------------------------------------------------------------------------
// Methods

fn params<T: serde::de::DeserializeOwned>(v: Value) -> ApiResult<T> {
    let v = if v.is_null() { Value::Object(Default::default()) } else { v };
    serde_json::from_value(v).map_err(|e| ApiError::bad(e.to_string()))
}

fn ok<T: serde::Serialize>(v: T) -> ApiResult<Value> {
    Ok(serde_json::to_value(v).expect("reply serializes"))
}

fn size(cols: u16, rows: u16) -> ApiResult<PtySize> {
    if !TERMINAL_COLS.contains(&cols) || !TERMINAL_ROWS.contains(&rows) {
        return Err(ApiError::bad(format!(
            "cols must be {} to {} and rows {} to {}",
            TERMINAL_COLS.start(),
            TERMINAL_COLS.end(),
            TERMINAL_ROWS.start(),
            TERMINAL_ROWS.end()
        )));
    }
    Ok(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
}

fn term<'a>(st: &'a mut State, id: &str) -> ApiResult<&'a mut Term> {
    st.terms.map.get_mut(id).ok_or_else(|| ApiError::not_found(format!("no terminal {id}")))
}

impl Engine {
    /// Handles a `terminal.*` method; `None` when the method is not one.
    pub(crate) fn terminal_call(self: &Arc<Self>, conn: u64, method: &str, p: Value) -> Option<ApiResult<Value>> {
        let empty = |r: ApiResult<()>| r.and_then(|_| ok(Empty {}));
        Some(match method {
            TerminalOpen::NAME => params(p).and_then(|p| self.terminal_open(conn, p)).and_then(ok),
            TerminalList::NAME => params(p).and_then(|p: ThreadIdParams| self.terminal_list(&p.thread_id)).and_then(ok),
            TerminalAttach::NAME => params(p).and_then(|p: IdParams| self.terminal_attach(conn, &p.id)).and_then(ok),
            TerminalDetach::NAME => empty(params(p).map(|p: IdParams| {
                if let Some(t) = self.lock().terms.map.get_mut(&p.id) {
                    t.views.remove(&conn);
                }
            })),
            TerminalWrite::NAME => empty(params(p).and_then(|p| self.terminal_write(p))),
            TerminalResize::NAME => empty(params(p).and_then(|p| self.terminal_resize(p))),
            TerminalAck::NAME => empty(params(p).and_then(|p| self.terminal_ack(conn, p))),
            TerminalClear::NAME => empty(params(p).and_then(|p: IdParams| {
                let mut st = self.lock();
                term(&mut st, &p.id)?.kept.clear();
                Ok(())
            })),
            TerminalClose::NAME => empty(params(p).and_then(|p: IdParams| self.terminal_close(&p.id))),
            _ => return None,
        })
    }

    fn terminal_open(self: &Arc<Self>, conn: u64, p: TerminalOpenParams) -> ApiResult<TerminalReply> {
        self.terminal_start(Some(conn), p, None)
    }

    /// Starts a terminal in a thread: her shell, or (PROJECTS.md) one of her project's scripts run by it. `conn`, when
    /// given, is attached to it.
    pub(crate) fn terminal_start(
        self: &Arc<Self>,
        conn: Option<u64>,
        p: TerminalOpenParams,
        script: Option<ScriptRun>,
    ) -> ApiResult<TerminalReply> {
        let size = size(p.cols, p.rows)?;
        if self.closing.load(Ordering::SeqCst) {
            return Err(ApiError::conflict("the engine is stopping"));
        }
        let (program, args, cwd) = {
            let mut st = self.lock();
            st.thread(&p.thread_id)?;
            let running = st.terms.map.values().filter(|t| t.info.exit.is_none()).count();
            if running >= TERMINALS_TOTAL {
                return Err(ApiError::conflict(format!("at most {TERMINALS_TOTAL} terminals run at once")));
            }
            let mine: Vec<&Term> = st.terms.map.values().filter(|t| t.info.thread_id == p.thread_id).collect();
            if mine.len() >= TERMINALS_PER_THREAD {
                // The oldest that has ended makes room; with none ended, there is no room.
                let oldest = mine
                    .iter()
                    .filter(|t| t.info.exit.is_some() && !t.closing)
                    .min_by_key(|t| t.info.started_at)
                    .map(|t| t.info.id.clone());
                let Some(old) = oldest else {
                    return Err(ApiError::conflict(format!("a thread has at most {TERMINALS_PER_THREAD} terminals")));
                };
                self.remove_term(&mut st, &old);
            }
            let (program, args) = person_shell(st.terms.shell.as_ref())?;
            let args = match &script {
                Some(s) => script_args(&program, args, &s.command),
                None => args,
            };
            (program, args, self.thread_folder(&st, &p.thread_id))
        };
        let more_env = self.lock().script_env(&p.thread_id);
        if !cwd.is_dir() {
            // A thread without a project works in a folder of its own, made when it is first needed.
            if cwd.starts_with(self.home.join("threads")) {
                std::fs::create_dir_all(&cwd).map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
            } else {
                return Err(ApiError::not_found(format!("the thread's folder {} is not there", cwd.display())));
            }
        }

        let pair = portable_pty::native_pty_system()
            .openpty(size)
            .map_err(|e| ApiError::new(ErrorCode::Internal, format!("no pty: {e}")))?;
        let mut cmd = CommandBuilder::new(&program);
        cmd.args(&args);
        cmd.cwd(&cwd);
        for (k, _) in std::env::vars_os() {
            if k.to_string_lossy().to_ascii_uppercase().starts_with("LUMEN_NEXT_") {
                cmd.env_remove(&k);
            }
        }
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("TERM_PROGRAM", "LumenNext");
        cmd.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
        // PROJECTS.md: a worktree's own port and folders.
        for (k, v) in &more_env {
            cmd.env(k, v);
        }
        #[cfg(unix)]
        if ["LC_ALL", "LC_CTYPE", "LANG"].iter().all(|k| std::env::var_os(k).is_none_or(|v| v.is_empty())) {
            // An app started from the Dock has no locale; without one, a shell draws every non-ASCII letter as
            // escapes.
            cmd.env("LANG", if cfg!(target_os = "macos") { "en_US.UTF-8" } else { "C.UTF-8" });
        }
        // A program inherits "Ctrl+C is ignored" from the one that started it, and a start in a new process group
        // (some launchers' way) sets it: then Ctrl+C in the terminal stopped nothing. The engine clears it for itself
        // before the shell starts, so the shell and what it runs take Ctrl+C. The engine's own Ctrl+C handler stays.
        #[cfg(windows)]
        // SAFETY: no handler is passed; this only clears the process's flag.
        unsafe {
            windows_sys::Win32::System::Console::SetConsoleCtrlHandler(None, 0);
        }
        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| ApiError::new(ErrorCode::Unavailable, format!("{}: {e}", program.display())))?;
        // The shell holds its end now; ours must go, or the end of the shell would never be read.
        drop(pair.slave);
        let master = pair.master;
        let reader = master.try_clone_reader().map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()));
        let writer = master.take_writer().map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()));
        let proc = Arc::new(Proc {
            #[cfg(unix)]
            pid: child.process_id().unwrap_or(0) as libc::pid_t,
            #[cfg(unix)]
            reaped: Mutex::new(false),
            #[cfg(windows)]
            job: child.as_raw_handle().and_then(crate::proc::win::Job::holding),
            #[cfg(windows)]
            killer: Mutex::new(child.clone_killer()),
        });
        let (reader, writer) = match (reader, writer) {
            (Ok(r), Ok(w)) => (r, w),
            (Err(e), _) | (_, Err(e)) => {
                proc.kill();
                return Err(e);
            }
        };

        let id = new_id("tm");
        let info = Terminal {
            id: id.clone(),
            thread_id: p.thread_id.clone(),
            shell: shell_name(&program),
            cwd: crate::proc::display_path(&cwd),
            cols: p.cols,
            rows: p.rows,
            started_at: now_ms(),
            exit: None,
            script: script.map(|s| s.name),
        };

        let (in_tx, in_rx) = std::sync::mpsc::channel::<Vec<u8>>();
        let input_waiting = Arc::new(AtomicUsize::new(0));
        // The reader: what the shell writes, to the batcher. Held back while the batcher has enough waiting.
        let (out_tx, out_rx) = mpsc::channel::<Vec<u8>>(READS_WAITING);
        {
            #[cfg(windows)]
            let (answer_tx, answer_waiting) = (in_tx.clone(), input_waiting.clone());
            spawn_thread("terminal-read", move || {
                let mut reader = reader;
                let mut buf = vec![0u8; READ];
                // ConPTY (asked by portable-pty to take the cursor from the terminal) first asks where the cursor
                // is, and shows nothing until it is told. The engine answers that one question itself, the cursor
                // of a new terminal being at the top left, and no viewer sees it: a viewer that attached later
                // would answer it again, into the shell's input.
                #[cfg(windows)]
                let mut first = true;
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            #[allow(unused_mut)]
                            let mut bytes = buf[..n].to_vec();
                            #[cfg(windows)]
                            if std::mem::take(&mut first)
                                && let Some(rest) = without_cursor_question(&bytes)
                            {
                                answer_waiting.fetch_add(CURSOR_AT_START.len(), Ordering::SeqCst);
                                let _ = answer_tx.send(CURSOR_AT_START.to_vec());
                                bytes = rest;
                            }
                            if !bytes.is_empty() && out_tx.blocking_send(bytes).is_err() {
                                break;
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                        Err(_) => break,
                    }
                }
            });
        }
        // The writer: what the person types, to the shell, in order.
        {
            let waiting = input_waiting.clone();
            spawn_thread("terminal-write", move || {
                let mut writer = writer;
                while let Ok(bytes) = in_rx.recv() {
                    let ok = writer.write_all(&bytes).and_then(|_| writer.flush()).is_ok();
                    waiting.fetch_sub(bytes.len(), Ordering::SeqCst);
                    if !ok {
                        break;
                    }
                }
            });
        }
        // The waiter: the shell's end, then the rest of its tree.
        let (exit_tx, exit_rx) = oneshot::channel::<Option<i64>>();
        {
            let proc = proc.clone();
            let mut child = child;
            spawn_thread("terminal-wait", move || {
                #[cfg(unix)]
                {
                    unix::wait_exited(proc.pid);
                    proc.hang_up();
                    let until = std::time::Instant::now() + GRACE;
                    while proc.others() > 0 && std::time::Instant::now() < until {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    proc.kill();
                }
                let status = {
                    #[cfg(unix)]
                    let mut reaped = proc.reaped.lock().unwrap_or_else(|p| p.into_inner());
                    let s = child.wait();
                    #[cfg(unix)]
                    {
                        *reaped = true;
                    }
                    s
                };
                #[cfg(windows)]
                proc.kill();
                let code = status.ok().filter(|s| s.signal().is_none()).map(|s| s.exit_code() as i64);
                let _ = exit_tx.send(code);
            });
        }

        let mut st = self.lock();
        let mut views = HashMap::new();
        if let Some(conn) = conn {
            views.insert(conn, View { sent: 0, acked: 0, behind: false });
        }
        st.terms.map.insert(
            id.clone(),
            Term {
                info: info.clone(),
                master: Some(master),
                input: Some(in_tx),
                input_waiting,
                proc,
                kept: String::new(),
                offset: 0,
                views,
                closing: false,
                ended: Vec::new(),
            },
        );
        st.emit(Event::Terminal(TerminalEvent { terminal: info.clone() }));
        drop(st);
        tokio::spawn(self.clone().batcher(id, out_rx, exit_rx));
        Ok(TerminalReply { terminal: info })
    }

    fn terminal_list(&self, thread_id: &str) -> ApiResult<TerminalsReply> {
        let mut st = self.lock();
        st.thread(thread_id)?;
        let mut terminals: Vec<Terminal> = st
            .terms
            .map
            .values()
            .filter(|t| t.info.thread_id == thread_id && !t.closing)
            .map(|t| t.info.clone())
            .collect();
        terminals.sort_by(|a, b| a.started_at.cmp(&b.started_at).then_with(|| a.id.cmp(&b.id)));
        Ok(TerminalsReply { terminals })
    }

    fn terminal_attach(&self, conn: u64, id: &str) -> ApiResult<TerminalAttachReply> {
        let mut st = self.lock();
        let t = term(&mut st, id)?;
        if t.closing {
            return Err(ApiError::not_found(format!("no terminal {id}")));
        }
        t.views.insert(conn, View { sent: t.offset, acked: t.offset, behind: false });
        Ok(TerminalAttachReply { terminal: t.info.clone(), data: t.kept.clone(), offset: t.offset })
    }

    fn terminal_write(&self, p: TerminalWriteParams) -> ApiResult<()> {
        if p.data.len() > TERMINAL_WRITE_MAX {
            return Err(ApiError::bad(format!("at most {TERMINAL_WRITE_MAX} bytes at once")));
        }
        let mut st = self.lock();
        let t = term(&mut st, &p.id)?;
        let Some(tx) = t.input.as_ref().filter(|_| t.info.exit.is_none() && !t.closing) else {
            return Err(ApiError::conflict("the terminal's shell has ended"));
        };
        if p.data.is_empty() {
            return Ok(());
        }
        if t.input_waiting.load(Ordering::SeqCst) + p.data.len() > INPUT_MAX {
            return Err(ApiError::conflict("the terminal is not taking what is written to it"));
        }
        t.input_waiting.fetch_add(p.data.len(), Ordering::SeqCst);
        if tx.send(p.data.into_bytes()).is_err() {
            return Err(ApiError::conflict("the terminal's shell has ended"));
        }
        Ok(())
    }

    fn terminal_resize(&self, p: TerminalResizeParams) -> ApiResult<()> {
        let size = size(p.cols, p.rows)?;
        let mut st = self.lock();
        let t = term(&mut st, &p.id)?;
        if t.info.cols == p.cols && t.info.rows == p.rows {
            return Ok(());
        }
        if let Some(m) = &t.master {
            m.resize(size).map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
        }
        t.info.cols = p.cols;
        t.info.rows = p.rows;
        let terminal = t.info.clone();
        st.emit(Event::Terminal(TerminalEvent { terminal }));
        Ok(())
    }

    fn terminal_ack(&self, conn: u64, p: TerminalAckParams) -> ApiResult<()> {
        let mut st = self.lock();
        let t = term(&mut st, &p.id)?;
        let Some(v) = t.views.get_mut(&conn) else { return Ok(()) };
        v.acked = v.acked.max(p.offset.min(v.sent));
        if v.behind && v.acked >= v.sent {
            // Caught up with what it was sent: the kept output in place of what it missed.
            v.behind = false;
            v.sent = t.offset;
            v.acked = t.offset;
            let ev = Event::TerminalOutput(TerminalOutputEvent {
                thread_id: t.info.thread_id.clone(),
                terminal_id: t.info.id.clone(),
                data: t.kept.clone(),
                offset: t.offset,
                reset: true,
            });
            send_to(&mut st, conn, &ev);
        }
        Ok(())
    }

    pub(crate) fn terminal_close(&self, id: &str) -> ApiResult<()> {
        let mut st = self.lock();
        let t = term(&mut st, id)?;
        if t.info.exit.is_some() {
            self.remove_term(&mut st, id);
            return Ok(());
        }
        if !t.closing {
            t.closing = true;
            t.input = None;
            let proc = t.proc.clone();
            proc.hang_up();
            // A shell that ignores the hangup is ended after the grace. Its waiter then finishes the rest.
            tokio::spawn(async move {
                tokio::time::sleep(GRACE).await;
                proc.kill();
            });
        }
        Ok(())
    }

    /// PROJECTS.md: told when a terminal's shell ends, with its exit code; `None` when it is gone already.
    pub(crate) fn terminal_ended(&self, id: &str) -> Option<oneshot::Receiver<Option<i64>>> {
        let mut st = self.lock();
        let t = st.terms.map.get_mut(id)?;
        let (tx, rx) = oneshot::channel();
        match &t.info.exit {
            Some(e) => {
                let _ = tx.send(e.code);
            }
            None => t.ended.push(tx),
        }
        Some(rx)
    }

    /// Takes a terminal out and tells its thread's connections.
    fn remove_term(&self, st: &mut State, id: &str) {
        let Some(t) = st.terms.map.remove(id) else { return };
        if let Some(m) = t.master {
            // On Windows dropping it closes the console, which may wait for the console to finish.
            std::thread::spawn(move || drop(m));
        }
        st.emit(Event::TerminalGone(TerminalGoneEvent { thread_id: t.info.thread_id, id: t.info.id }));
    }

    /// Ends every terminal of a thread, which is being deleted.
    pub(crate) fn terminals_of_thread_end(&self, thread_id: &str) {
        let ids: Vec<Id> = self
            .lock()
            .terms
            .map
            .values()
            .filter(|t| t.info.thread_id == thread_id)
            .map(|t| t.info.id.clone())
            .collect();
        for id in ids {
            let _ = self.terminal_close(&id);
        }
    }

    /// Ends every terminal and waits (at most `limit`) until every one has ended, for a shutdown.
    pub async fn terminals_end(&self, limit: Duration) {
        let ids: Vec<Id> = self.lock().terms.map.keys().cloned().collect();
        for id in &ids {
            let _ = self.terminal_close(id);
        }
        let _ = tokio::time::timeout(limit, async {
            while !self.lock().terms.map.is_empty() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await;
    }

    /// The batcher: what the reader read, sent at most about 30 times a second; then the terminal's end.
    async fn batcher(
        self: Arc<Self>,
        id: Id,
        mut out: mpsc::Receiver<Vec<u8>>,
        mut exit: oneshot::Receiver<Option<i64>>,
    ) {
        let mut carry = Utf8Carry::default();
        let mut waiting: Vec<u8> = Vec::new();
        let mut last = tokio::time::Instant::now() - BATCH_GAP;
        let mut read_done = false;
        let mut code: Option<Option<i64>> = None;
        // After the shell ends, what it wrote is read to its end; a process that left the session holding the
        // terminal open is not waited for longer than this.
        let mut drain_until: Option<tokio::time::Instant> = None;
        loop {
            let due = last + BATCH_GAP;
            tokio::select! {
                more = out.recv(), if !read_done && waiting.len() < BATCH => match more {
                    Some(b) => waiting.extend_from_slice(&b),
                    None => read_done = true,
                },
                c = &mut exit, if code.is_none() => {
                    code = Some(c.unwrap_or(None));
                    drain_until = Some(tokio::time::Instant::now() + GRACE);
                    // On Windows the console must close before its output ends.
                    #[cfg(windows)]
                    if let Some(m) = self.lock().terms.map.get_mut(&id).and_then(|t| t.master.take()) {
                        std::thread::spawn(move || drop(m));
                    }
                },
                _ = tokio::time::sleep_until(due), if !waiting.is_empty() => {},
                _ = tokio::time::sleep_until(drain_until.unwrap_or(due)), if drain_until.is_some() && !read_done => {
                    read_done = true;
                },
            }
            let now = tokio::time::Instant::now();
            if !waiting.is_empty() && (now >= due || read_done) {
                let text = carry.decode(&waiting);
                waiting.clear();
                last = now;
                self.terminal_output(&id, &text);
            }
            if read_done && code.is_some() && waiting.is_empty() {
                break;
            }
        }
        let text = carry.decode(&[]);
        let rest = if carry.0.is_empty() { text } else { "\u{FFFD}".to_string() };
        if !rest.is_empty() {
            self.terminal_output(&id, &rest);
        }
        let mut st = self.lock();
        let Some(t) = st.terms.map.get_mut(&id) else { return };
        t.info.exit = Some(TerminalExit { at: now_ms(), code: code.flatten() });
        t.input = None;
        let master = t.master.take();
        for tx in std::mem::take(&mut t.ended) {
            let _ = tx.send(code.flatten());
        }
        let closing = t.closing;
        let terminal = t.info.clone();
        if let Some(m) = master {
            std::thread::spawn(move || drop(m));
        }
        if closing {
            self.remove_term(&mut st, &id);
        } else {
            st.emit(Event::Terminal(TerminalEvent { terminal }));
        }
    }

    /// Keeps a batch and sends it to every connection that attached the terminal and is not too far behind.
    fn terminal_output(&self, id: &str, text: &str) {
        if text.is_empty() {
            return;
        }
        let mut st = self.lock();
        let Some(t) = st.terms.map.get_mut(id) else { return };
        keep(&mut t.kept, text);
        t.offset += text.len() as u64;
        let offset = t.offset;
        let mut to = Vec::new();
        for (cid, v) in t.views.iter_mut() {
            if v.behind {
                continue;
            }
            if offset - v.acked > TERMINAL_WINDOW {
                v.behind = true;
                continue;
            }
            v.sent = offset;
            to.push(*cid);
        }
        let ev = Event::TerminalOutput(TerminalOutputEvent {
            thread_id: t.info.thread_id.clone(),
            terminal_id: t.info.id.clone(),
            data: text.to_string(),
            offset,
            reset: false,
        });
        st.seq += 1;
        let frame = Utf8Bytes::from(ev.to_frame_json(st.seq));
        for cid in to {
            if !st.push_to(cid, frame.clone()) {
                // The connection is gone: so is its view.
                if let Some(t) = st.terms.map.get_mut(id) {
                    t.views.remove(&cid);
                }
            }
        }
    }
}

/// Sends one event to one connection.
fn send_to(st: &mut State, conn: u64, ev: &Event) {
    st.seq += 1;
    let frame = Utf8Bytes::from(ev.to_frame_json(st.seq));
    st.push_to(conn, frame);
}

fn spawn_thread(name: &str, f: impl FnOnce() + Send + 'static) {
    // Small stacks: each only reads or writes a buffer.
    if let Err(e) = std::thread::Builder::new().name(name.into()).stack_size(256 * 1024).spawn(f) {
        eprintln!("lumen-engine: a terminal's thread did not start: {e}");
    }
}

impl State {
    /// PREVIEW.md: the sessions of a thread's terminals whose shells still run. On a Mac and Linux a shell leads its
    /// own session, so its id is its session's; elsewhere there are none.
    pub(crate) fn terminal_sessions(&self, thread_id: &str) -> Vec<i64> {
        #[cfg(unix)]
        {
            self.terms
                .map
                .values()
                .filter(|t| t.info.thread_id == thread_id && t.info.exit.is_none())
                .map(|t| t.proc.pid as i64)
                .collect()
        }
        #[cfg(not(unix))]
        {
            let _ = thread_id;
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_cut_between_reads_waits_for_the_rest() {
        let mut c = Utf8Carry::default();
        let s = "héllo ✓".as_bytes();
        let (a, b) = s.split_at(2);
        assert_eq!(c.decode(a), "h");
        assert_eq!(c.decode(b), "éllo ✓");
        assert_eq!(c.decode(&[0xff, b'a']), "\u{FFFD}a");
    }

    #[test]
    fn a_consoles_cursor_question_is_taken_out_of_its_first_output() {
        assert_eq!(without_cursor_question(b"\x1b[6n"), Some(vec![]));
        assert_eq!(without_cursor_question(b"\x1b[?9001h\x1b[6nPS>"), Some(b"\x1b[?9001hPS>".to_vec()));
        assert_eq!(without_cursor_question(b"PS C:\\> "), None);
        assert_eq!(without_cursor_question(b""), None);
    }

    #[test]
    fn the_kept_output_stays_under_its_cap_and_cuts_at_a_line() {
        let mut k = String::new();
        let line = "x".repeat(99) + "\n";
        for _ in 0..10_000 {
            keep(&mut k, &line);
        }
        assert!(k.len() <= TERMINAL_SCROLLBACK);
        assert!(k.len() > TERMINAL_SCROLLBACK / 2);
        assert!(k.starts_with('x') && k.ends_with('\n'));
        assert_eq!(k.len() % 100, 0);
    }
}
