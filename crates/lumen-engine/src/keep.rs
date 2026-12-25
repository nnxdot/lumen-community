//! Agents that outlive a restart (PROTOCOL-2.md, "Agents that outlive a restart"; the current Lumen's
//! `AgentProcess.adopt` and its relay). On a Mac and Linux a turn's agent program runs under a keeper: this engine's
//! own program as `lumen-engine keep <folder>`, in a session of its own. The keeper starts the agent, holds its input
//! open, writes everything it says and everything it is sent, in order, to a journal in that folder, and serves the
//! engine on 127.0.0.1 with a token only the two of them know. It outlives the engine.
//!
//! The journal's records, one a line: `o <line>` (the agent wrote it), `i <seen> <line>` (the engine sent it, having
//! read `seen` lines of the agent's), `c` (the engine closed its input), `x <code>` (it ended). An engine that starts
//! again picks a run up by reading the journal from its start through the agent's own driver: what the driver sends
//! that the journal shows it sent already, at the same point, is not sent again; then it reads on.
//!
//! The keeper speaks a line protocol on its socket. The engine: `hello <token>`, then `i <seen> <line>`, `c`,
//! `s <ms>` (stop: an interrupt, the whole group after `ms`), `q` (done with it). The keeper: `o <line>` and
//! `x <code>`, from the journal's start, then as they come.

use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::Duration,
};

use lumen_proto::{Access, Attachment, Id, Time};
use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncWriteExt, BufReader},
    sync::mpsc,
};

#[cfg(unix)]
use crate::agents::child::LINE_CAP;
use crate::agents::child::Msg;

/// A keeper no engine has spoken to for this long stops its agent and ends.
pub const UNREAD_LIMIT: Duration = Duration::from_secs(12 * 3600);
/// How long a keeper's start, or an engine's connection to one, may take.
const ANSWER: Duration = Duration::from_secs(10);
/// The most of an agent's standard error a keeper keeps.
#[cfg(unix)]
const ERR_CAP: u64 = 1024 * 1024;

/// Where a thread's kept runs are.
pub fn thread_dir(home: &Path, tid: &str) -> PathBuf {
    home.join("runs").join("kept").join(tid)
}

/// A kept run: what an engine that starts again needs to play its driver again as it began. Written as the run's
/// agent starts, in the run's folder, readable only by this user.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptRun {
    pub entry_id: Id,
    pub agent_id: String,
    /// The message as its driver was given it (mentions read, briefing given).
    pub text: String,
    pub access: Access,
    pub model: Option<String>,
    #[serde(default)]
    pub fast_tier: Option<String>,
    pub effort: Option<String>,
    pub session: Option<String>,
    pub fork_session: bool,
    pub attachments: Vec<(Attachment, PathBuf)>,
    pub memory_block: Option<String>,
    pub memory_now: Option<String>,
    pub memory_change: Option<String>,
    pub memory_offers: bool,
    pub started_at: Time,
}

impl KeptRun {
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        private_dir(dir)?;
        let text = serde_json::to_string(self).map_err(std::io::Error::other)?;
        crate::util::create_private(&dir.join("run.json"))?.write_all(text.as_bytes())
    }

    pub fn load(dir: &Path) -> Option<KeptRun> {
        serde_json::from_str(&std::fs::read_to_string(dir.join("run.json")).ok()?).ok()
    }

    pub fn memory(&self) -> crate::memory::Given {
        crate::memory::Given {
            block: self.memory_block.clone(),
            now: self.memory_now.clone(),
            change: self.memory_change.clone(),
            offers: self.memory_offers,
        }
    }
}

fn private_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

/// A request's or a question's answer, kept so that a run picked up after a restart is answered the same.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Saved {
    Allowed {
        note: Option<String>,
        remembered: bool,
        /// The level the answer moved the thread to (a plan approved to build, Full access), if any.
        #[serde(default)]
        access: Option<Access>,
    },
    Denied { note: Option<String> },
    Answered {
        choice_id: Option<Id>,
        choice_title: Option<String>,
        text: Option<String>,
        /// One for each question of the card: the titles chosen and the person's own words.
        #[serde(default)]
        answers: Vec<(Vec<String>, Option<String>)>,
    },
}

/// The answers of one kept run, each by what was asked (a driver may ask from tasks of its own, so the order it asks
/// in is not the same every time): the same ask, the same answer, in turn.
/// The mark of a kept run the person gave a secret ([`Answers::secret_given`]).
pub const SECRET_GIVEN: &str = "secret-given";

pub struct Answers {
    file: PathBuf,
    /// What was asked, its answer, and whether this engine's play of the run has used it.
    saved: Mutex<Vec<(String, Saved, bool)>>,
}

#[derive(Serialize, Deserialize)]
struct SavedLine {
    key: String,
    answer: Saved,
}

impl Answers {
    pub fn new(dir: &Path) -> Arc<Answers> {
        let file = dir.join("answers.jsonl");
        let saved = std::fs::read_to_string(&file)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str::<SavedLine>(l).ok())
            .map(|l| (l.key, l.answer, false))
            .collect();
        Arc::new(Answers { file, saved: Mutex::new(saved) })
    }

    /// The answer an engine before this one had for this ask, if it had one not used yet.
    pub fn take(&self, key: &str) -> Option<Saved> {
        let mut s = self.saved.lock().unwrap_or_else(|e| e.into_inner());
        let e = s.iter_mut().find(|(k, _, used)| k == key && !used)?;
        e.2 = true;
        Some(e.1.clone())
    }

    /// THREAD-52 meets AGENTS-16: the person gave this run a secret. Only that is written (an empty mark, never the
    /// value): an engine that starts again holds no value to hide in what the agent says, so it does not carry the run
    /// on (round 9, lane fix).
    pub fn secret_given(&self) {
        if let Some(d) = self.file.parent() {
            let _ = crate::util::create_private(&d.join(SECRET_GIVEN));
        }
    }

    /// Keeps an answer.
    pub fn keep(&self, key: &str, a: Saved) {
        let mut s = self.saved.lock().unwrap_or_else(|e| e.into_inner());
        if let Ok(line) = serde_json::to_string(&SavedLine { key: key.to_string(), answer: a.clone() })
            && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.file)
        {
            let _ = f.write_all(format!("{line}\n").as_bytes());
        }
        s.push((key.to_string(), a, true));
    }
}

/// A run whose programs are kept: the folder for them, numbered in the order its driver starts them.
pub struct KeepRun {
    pub dir: PathBuf,
    keeper: PathBuf,
    /// Its first programs are an engine before this one's, to pick up.
    adopt: AtomicBool,
    next: AtomicUsize,
    /// The engine is ending for a restart: a kept program is not let go.
    leaving: Arc<AtomicBool>,
}

impl KeepRun {
    pub fn new(dir: PathBuf, keeper: PathBuf, adopt: bool, leaving: Arc<AtomicBool>) -> Arc<KeepRun> {
        Arc::new(KeepRun { dir, keeper, adopt: AtomicBool::new(adopt), next: AtomicUsize::new(0), leaving })
    }

    /// The driver's next program: the one an engine before this one started in its place, or a new one.
    pub async fn start(
        &self,
        exe: &Path,
        args: &[String],
        cwd: &Path,
        env: &[(String, Option<String>)],
    ) -> std::io::Result<Kept> {
        let n = self.next.fetch_add(1, Ordering::SeqCst);
        let spool = self.dir.join(n.to_string());
        if self.adopt.load(Ordering::SeqCst) && spool.join("journal").is_file() {
            return adopt(&spool, self.leaving.clone()).await;
        }
        self.adopt.store(false, Ordering::SeqCst);
        launch(&self.keeper, &spool, exe, args, cwd, env, self.leaving.clone()).await
    }
}

/// What a kept program was sent before it was picked up again. While its journal is read again (until as many of its
/// lines have been read as it held), a line the driver sends that was sent before is not sent again; after that,
/// everything goes.
#[derive(Default)]
pub struct Dedup {
    seen: AtomicU64,
    /// The lines of the agent's the journal held when it was picked up.
    replay: u64,
    prior: Mutex<HashMap<String, u32>>,
}

impl Dedup {
    /// `None`: this very line was sent before (it is not sent again). Otherwise the point to send it at: how many of
    /// the agent's lines have been read.
    pub fn sent_before(&self, line: &str) -> Option<u64> {
        let s = self.seen.load(Ordering::SeqCst);
        if s <= self.replay {
            let mut p = self.prior.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(n) = p.get_mut(line)
                && *n > 0
            {
                *n -= 1;
                return None;
            }
        }
        Some(s)
    }
}

#[derive(Serialize, Deserialize)]
struct Start {
    program: PathBuf,
    args: Vec<String>,
    cwd: PathBuf,
    env: Vec<(String, Option<String>)>,
    token: String,
}

/// The engine's side of a kept program.
pub struct Kept {
    rd: Box<dyn AsyncBufRead + Unpin + Send>,
    tx: mpsc::UnboundedSender<Msg>,
    dedup: Arc<Dedup>,
    exit: Option<i32>,
    ended: bool,
    spool: PathBuf,
    pid: Option<u32>,
    leaving: Arc<AtomicBool>,
}

impl Kept {
    pub(crate) fn input(&self) -> crate::agents::child::Input {
        crate::agents::child::Input::kept(self.tx.clone(), self.dedup.clone())
    }

    pub fn pid(&self) -> Option<u32> {
        self.pid
    }

    /// The next record that is a line of the agent's; `None` at its end.
    pub async fn next_line(&mut self) -> Option<String> {
        while !self.ended {
            if self.leaving.load(Ordering::SeqCst) {
                return None;
            }
            let mut buf = Vec::new();
            match self.rd.read_until(b'\n', &mut buf).await {
                Ok(0) | Err(_) => {
                    self.ended = true;
                    return None;
                }
                Ok(_) => {}
            }
            if buf.ends_with(b"\n") {
                buf.pop();
            }
            if let Some(line) = buf.strip_prefix(b"o ") {
                self.dedup.seen.fetch_add(1, Ordering::SeqCst);
                return Some(String::from_utf8_lossy(line).into_owned());
            }
            if let Some(code) = buf.strip_prefix(b"x ") {
                self.exit = String::from_utf8_lossy(code).trim().parse().ok();
                self.ended = true;
            }
        }
        None
    }

    /// Waits for its end, for at most `limit`.
    pub async fn wait(&mut self, limit: Duration) -> Option<i32> {
        let _ = tokio::time::timeout(limit, async {
            while self.next_line().await.is_some() {}
        })
        .await;
        self.exit
    }

    /// Stops it: an interrupt, then after `grace` its whole group.
    pub async fn stop(&mut self, grace: Duration) {
        let _ = self.tx.send(Msg::Stop(grace.as_millis() as u64));
        self.wait(grace + Duration::from_secs(3)).await;
    }

    /// The end of what it wrote to standard error, at most `cap` bytes.
    pub fn stderr(&self, cap: usize) -> Vec<u8> {
        let b = std::fs::read(self.spool.join("err")).unwrap_or_default();
        b[b.len().saturating_sub(cap)..].to_vec()
    }

    /// The engine is done with it: the keeper lets it go (ends it if it still runs), unless the engine is ending for
    /// a restart.
    pub fn done(&self) {
        if !self.leaving.load(Ordering::SeqCst) {
            let _ = self.tx.send(Msg::Quit);
        }
    }
}

/// Starts a keeper for a new program in `spool` and connects to it.
async fn launch(
    keeper: &Path,
    spool: &Path,
    exe: &Path,
    args: &[String],
    cwd: &Path,
    env: &[(String, Option<String>)],
    leaving: Arc<AtomicBool>,
) -> std::io::Result<Kept> {
    private_dir(spool)?;
    let token = crate::util::random_chars(32);
    let start = Start {
        program: exe.to_path_buf(),
        args: args.to_vec(),
        cwd: cwd.to_path_buf(),
        env: env.to_vec(),
        token: token.clone(),
    };
    crate::util::create_private(&spool.join("start.json"))?
        .write_all(serde_json::to_string(&start).map_err(std::io::Error::other)?.as_bytes())?;
    let mut cmd = tokio::process::Command::new(keeper);
    cmd.arg("keep")
        .arg(spool)
        .current_dir(cwd)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(false);
    #[cfg(unix)]
    // SAFETY: setsid is async-signal-safe and touches nothing of the parent's: the keeper leads a session of its own,
    // so no signal meant for the engine's group or terminal reaches it.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = cmd.spawn()?;
    let out = child.stdout.take().expect("piped stdout");
    let mut line = String::new();
    let read = tokio::time::timeout(ANSWER, BufReader::new(out).read_line(&mut line)).await;
    // Reaped by the runtime once it ends (tokio reaps a child dropped while it runs).
    drop(child);
    match read {
        Ok(Ok(n)) if n > 0 => {}
        _ => return Err(std::io::Error::other("the agent's keeper did not start")),
    }
    if let Some(e) = line.trim().strip_prefix("error") {
        return Err(std::io::Error::other(e.trim().to_string()));
    }
    let mut parts = line.split_whitespace();
    let port: u16 = parts.next().and_then(|p| p.parse().ok()).ok_or_else(|| std::io::Error::other("no port"))?;
    let pid = parts.next().and_then(|p| p.parse().ok());
    connect(spool, port, &token, pid, Arc::new(Dedup::default()), leaving).await
}

async fn connect(
    spool: &Path,
    port: u16,
    token: &str,
    pid: Option<u32>,
    dedup: Arc<Dedup>,
    leaving: Arc<AtomicBool>,
) -> std::io::Result<Kept> {
    let mut s = tokio::time::timeout(ANSWER, tokio::net::TcpStream::connect(("127.0.0.1", port)))
        .await
        .map_err(|_| std::io::Error::other("the keeper did not answer"))??;
    s.write_all(format!("hello {token}\n").as_bytes()).await?;
    let (rd, mut wr) = s.into_split();
    let (tx, mut rx) = mpsc::unbounded_channel::<Msg>();
    let gone = leaving.clone();
    tokio::spawn(async move {
        while let Some(m) = rx.recv().await {
            // Ending for a restart, nothing more goes to it: what this engine's shutdown would say (a request
            // withdrawn) is not the person's word, and the next engine asks again.
            if gone.load(Ordering::SeqCst) {
                break;
            }
            let (rec, last) = match m {
                Msg::Line(seen, l) => (format!("i {seen} {l}\n"), false),
                Msg::Close => ("c\n".to_string(), false),
                Msg::Stop(ms) => (format!("s {ms}\n"), false),
                Msg::Quit => ("q\n".to_string(), true),
            };
            if wr.write_all(rec.as_bytes()).await.is_err() || last {
                break;
            }
        }
    });
    Ok(Kept {
        rd: Box::new(BufReader::with_capacity(64 * 1024, rd)),
        tx,
        dedup,
        exit: None,
        ended: false,
        spool: spool.to_path_buf(),
        pid,
        leaving,
    })
}

/// Picks up a program an engine before this one started: from its journal alone when it has ended, otherwise from
/// its keeper. `Err` when the keeper has gone without its end being written (the computer restarted).
async fn adopt(spool: &Path, leaving: Arc<AtomicBool>) -> std::io::Result<Kept> {
    let journal = std::fs::read(spool.join("journal"))?;
    let mut prior: HashMap<String, u32> = HashMap::new();
    let mut ended = false;
    let mut lines = 0u64;
    for rec in journal.split(|b| *b == b'\n') {
        if let Some(r) = rec.strip_prefix(b"i ") {
            let r = String::from_utf8_lossy(r);
            if let Some((_, line)) = r.split_once(' ') {
                *prior.entry(line.to_string()).or_default() += 1;
            }
        } else if rec.starts_with(b"o ") {
            lines += 1;
        } else if rec.starts_with(b"x ") {
            ended = true;
        }
    }
    let dedup = Arc::new(Dedup { seen: AtomicU64::new(0), replay: lines, prior: Mutex::new(prior) });
    let pid = port_of(spool).and_then(|(_, p)| p);
    if ended {
        // It ended while no engine read it: its journal is all there is, and nothing goes to it.
        let (tx, mut rx) = mpsc::unbounded_channel::<Msg>();
        tokio::spawn(async move { while rx.recv().await.is_some() {} });
        let file = tokio::fs::File::open(spool.join("journal")).await?;
        return Ok(Kept {
            rd: Box::new(BufReader::with_capacity(64 * 1024, file)),
            tx,
            dedup,
            exit: None,
            ended: false,
            spool: spool.to_path_buf(),
            pid,
            leaving,
        });
    }
    let start: Start = serde_json::from_str(&std::fs::read_to_string(spool.join("start.json"))?)
        .map_err(std::io::Error::other)?;
    let (port, _) = port_of(spool).ok_or_else(|| std::io::Error::other("the keeper never said where it is"))?;
    connect(spool, port, &start.token, pid, dedup, leaving).await
}

/// Stops a kept run's agent, its keeper still there, and lets the keeper go: a run this engine does not carry on.
async fn let_go(dir: &Path) {
    let mut last = None;
    for n in 0.. {
        let spool = dir.join(n.to_string());
        if !spool.join("journal").exists() {
            break;
        }
        last = Some(spool);
    }
    if let Some(spool) = last
        && let Ok(mut k) = adopt(&spool, Arc::new(AtomicBool::new(false))).await
    {
        k.stop(Duration::from_secs(2)).await;
        k.done();
    }
}

fn port_of(spool: &Path) -> Option<(u16, Option<u32>)> {
    let t = std::fs::read_to_string(spool.join("port")).ok()?;
    let mut p = t.split_whitespace();
    Some((p.next()?.parse().ok()?, p.next().and_then(|x| x.parse().ok())))
}

/// Whether a run kept by an engine before this one can be picked up: each of its programs ended (its journal says
/// so) or its keeper answers. False when the computer restarted under it, or the keeper was ended.
pub async fn can_pick_up(dir: &Path) -> bool {
    let mut n = 0;
    let mut any = false;
    loop {
        let spool = dir.join(n.to_string());
        let Ok(journal) = std::fs::read(spool.join("journal")) else { break };
        any = true;
        let ended = journal.split(|b| *b == b'\n').any(|r| r.starts_with(b"x "));
        if !ended {
            // The live one is the last; one that has not ended must answer.
            let Some((port, _)) = port_of(&spool) else { return false };
            return tokio::time::timeout(Duration::from_secs(2), tokio::net::TcpStream::connect(("127.0.0.1", port)))
                .await
                .is_ok_and(|c| c.is_ok());
        }
        n += 1;
    }
    any
}

/// `lumen-engine keep <folder>`: a keeper. Returns its exit code.
pub fn keeper_main(spool: &Path) -> i32 {
    let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(rt) => rt,
        Err(e) => {
            let _ = writeln!(std::io::stdout(), "error {e}");
            return 1;
        }
    };
    match rt.block_on(keeper(spool)) {
        Ok(()) => 0,
        Err(e) => {
            // Said to the engine starting it; after that nobody reads it.
            let _ = writeln!(std::io::stdout(), "error {e}");
            1
        }
    }
}

#[cfg(not(unix))]
async fn keeper(_spool: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other("this computer cannot keep an agent through a restart"))
}

/// What the keeper's tasks share.
#[cfg(unix)]
struct Shared {
    journal: std::fs::File,
    /// The engine reading now, if one is.
    sub: Option<(u64, mpsc::UnboundedSender<String>)>,
    next_sub: u64,
    exit: Option<i32>,
    /// When the last engine went.
    unread_since: Option<std::time::Instant>,
}

#[cfg(unix)]
impl Shared {
    fn record(&mut self, rec: &str, to_engine: bool) {
        let _ = self.journal.write_all(rec.as_bytes());
        if to_engine
            && let Some((_, tx)) = &self.sub
            && tx.send(rec.to_string()).is_err()
        {
            self.sub = None;
        }
    }
}

#[cfg(unix)]
async fn keeper(spool: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let start: Start = serde_json::from_str(&std::fs::read_to_string(spool.join("start.json"))?)
        .map_err(std::io::Error::other)?;
    let journal =
        std::fs::OpenOptions::new().create(true).append(true).mode(0o600).open(spool.join("journal"))?;
    let mut err_file =
        std::fs::OpenOptions::new().create(true).append(true).mode(0o600).open(spool.join("err"))?;
    let (mut child, _tree) = crate::proc::spawn(&start.program, &start.args, &start.cwd, &start.env)?;
    let pid = child.id().unwrap_or(0);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    std::fs::write(spool.join("port"), format!("{port} {pid}"))?;
    {
        let mut out = std::io::stdout();
        let _ = writeln!(out, "{port} {pid}");
        let _ = out.flush();
    }
    let shared = Arc::new(Mutex::new(Shared { journal, sub: None, next_sub: 0, exit: None, unread_since: None }));

    // Its input: what the engine sends, kept open until the engine closes it.
    let mut stdin = child.stdin.take().expect("piped stdin");
    let (in_tx, mut in_rx) = mpsc::unbounded_channel::<Option<String>>();
    tokio::spawn(async move {
        while let Some(Some(mut line)) = in_rx.recv().await {
            line.push('\n');
            if stdin.write_all(line.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
                break;
            }
        }
        let _ = stdin.shutdown().await;
    });
    // Its output, into the journal and to the engine reading.
    let stdout = child.stdout.take().expect("piped stdout");
    let sh = shared.clone();
    let out_task = tokio::spawn(async move {
        use tokio::io::AsyncReadExt;
        let mut rd = BufReader::with_capacity(64 * 1024, stdout);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match (&mut rd).take(LINE_CAP as u64 + 1).read_until(b'\n', &mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            if !buf.ends_with(b"\n") && buf.len() > LINE_CAP {
                // Too long: the rest of the line is skipped, as the engine's own reader does.
                let mut rest = Vec::new();
                let _ = rd.read_until(b'\n', &mut rest).await;
                continue;
            }
            while buf.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
                buf.pop();
            }
            let rec = format!("o {}\n", String::from_utf8_lossy(&buf));
            sh.lock().unwrap_or_else(|e| e.into_inner()).record(&rec, true);
        }
    });
    // Its standard error, kept (up to a cap) for a failure's log.
    let stderr = child.stderr.take().expect("piped stderr");
    tokio::spawn(async move {
        use tokio::io::AsyncReadExt;
        let mut rd = stderr;
        let mut buf = [0u8; 8192];
        let mut kept = err_file.metadata().map(|m| m.len()).unwrap_or(0);
        while let Ok(n) = rd.read(&mut buf).await {
            if n == 0 {
                break;
            }
            if kept < ERR_CAP {
                let _ = err_file.write_all(&buf[..n]);
                kept += n as u64;
            }
        }
    });

    let quit = Arc::new(tokio::sync::Notify::new());
    let quitting = Arc::new(AtomicBool::new(false));
    // Engines connect; each new one is the one read to.
    let sh = shared.clone();
    let (q2, qing2) = (quit.clone(), quitting.clone());
    let in_tx2 = in_tx.clone();
    let token = start.token.clone();
    let journal_path = spool.join("journal");
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else { continue };
            let (sh, q, qing, in_tx, token, jp) =
                (sh.clone(), q2.clone(), qing2.clone(), in_tx2.clone(), token.clone(), journal_path.clone());
            tokio::spawn(async move {
                serve_engine(stream, sh, q, qing, in_tx, token, jp, pid).await;
            });
        }
    });

    // Twelve hours with no engine reading: its agent is stopped.
    let sh = shared.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(600)).await;
            let gone_long = {
                let s = sh.lock().unwrap_or_else(|e| e.into_inner());
                s.sub.is_none() && s.unread_since.is_some_and(|t| t.elapsed() >= UNREAD_LIMIT)
            };
            if gone_long {
                stop_group(pid, Duration::from_secs(2)).await;
            }
        }
    });

    // Its end: written once all it wrote is read, then the keeper waits for the engine reading to be done with it.
    let code = child.wait().await.ok().and_then(|s| s.code()).unwrap_or(-1);
    let _ = tokio::time::timeout(Duration::from_secs(2), out_task).await;
    let mut reading = {
        let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
        s.exit = Some(code);
        s.record(&format!("x {code}\n"), true);
        s.sub.is_some()
    };
    // An agent that ended before the engine that started it connected (a quick one, a busy machine): the keeper waits
    // for that engine a while, so it reads the end rather than finding no keeper ("connection reset"; round 9, lane
    // fix). An engine gone for a restart reads the end from the journal alone.
    let until = tokio::time::Instant::now() + ANSWER;
    while !reading && tokio::time::Instant::now() < until {
        tokio::time::sleep(Duration::from_millis(50)).await;
        reading = shared.lock().unwrap_or_else(|e| e.into_inner()).sub.is_some();
    }
    if reading && !quitting.load(Ordering::SeqCst) {
        let _ = tokio::time::timeout(Duration::from_secs(60), quit.notified()).await;
    }
    Ok(())
}

/// One engine's connection to a keeper.
#[cfg(unix)]
#[allow(clippy::too_many_arguments)]
async fn serve_engine(
    stream: tokio::net::TcpStream,
    shared: Arc<Mutex<Shared>>,
    quit: Arc<tokio::sync::Notify>,
    quitting: Arc<AtomicBool>,
    input: mpsc::UnboundedSender<Option<String>>,
    token: String,
    journal: PathBuf,
    pid: u32,
) {
    let (rd, mut wr) = stream.into_split();
    let mut rd = BufReader::new(rd);
    let mut hello = String::new();
    match tokio::time::timeout(ANSWER, rd.read_line(&mut hello)).await {
        Ok(Ok(n)) if n > 0 => {}
        _ => return,
    }
    if hello.trim_end() != format!("hello {token}") {
        return;
    }
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let me = {
        let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
        // What it said so far, from the journal's start, then what comes: under the lock, so nothing is missed or
        // sent twice.
        for rec in std::fs::read(&journal).unwrap_or_default().split(|b| *b == b'\n') {
            if rec.starts_with(b"o ") || rec.starts_with(b"x ") {
                let _ = tx.send(format!("{}\n", String::from_utf8_lossy(rec)));
            }
        }
        s.next_sub += 1;
        let me = s.next_sub;
        s.sub = Some((me, tx));
        s.unread_since = None;
        me
    };
    tokio::spawn(async move {
        while let Some(rec) = rx.recv().await {
            if wr.write_all(rec.as_bytes()).await.is_err() {
                break;
            }
        }
    });
    let mut line = Vec::new();
    loop {
        line.clear();
        match rd.read_until(b'\n', &mut line).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if line.ends_with(b"\n") {
            line.pop();
        }
        let text = String::from_utf8_lossy(&line).into_owned();
        if let Some(rest) = text.strip_prefix("i ") {
            let Some((_, l)) = rest.split_once(' ') else { continue };
            let ended = {
                let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
                s.record(&format!("{text}\n"), false);
                s.exit.is_some()
            };
            if !ended {
                let _ = input.send(Some(l.to_string()));
            }
        } else if text == "c" {
            shared.lock().unwrap_or_else(|e| e.into_inner()).record("c\n", false);
            let _ = input.send(None);
        } else if let Some(ms) = text.strip_prefix("s ") {
            let grace = Duration::from_millis(ms.trim().parse().unwrap_or(2000));
            let _ = input.send(None);
            tokio::spawn(stop_group(pid, grace));
        } else if text == "q" {
            quitting.store(true, Ordering::SeqCst);
            let alive = shared.lock().unwrap_or_else(|e| e.into_inner()).exit.is_none();
            if alive {
                // Let go while it runs: ended, as a child the engine dropped is (its leader).
                crate::proc::signal_pid(pid, libc::SIGKILL);
            }
            quit.notify_one();
            break;
        }
    }
    let mut s = shared.lock().unwrap_or_else(|e| e.into_inner());
    if s.sub.as_ref().is_some_and(|(id, _)| *id == me) {
        s.sub = None;
        s.unread_since = Some(std::time::Instant::now());
    }
    drop(s);
    // The engine went without saying it was done: when the agent has ended there is nothing left to keep.
    quit.notify_one();
}

/// An interrupt to the agent's group, then after `grace` the whole group ended.
#[cfg(unix)]
async fn stop_group(pid: u32, grace: Duration) {
    if pid == 0 {
        return;
    }
    crate::proc::signal_group(pid, libc::SIGINT);
    tokio::time::sleep(grace).await;
    crate::proc::signal_group(pid, libc::SIGTERM);
    tokio::time::sleep(Duration::from_millis(500)).await;
    crate::proc::signal_group(pid, libc::SIGKILL);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_sent_before_is_not_sent_again_while_the_journal_is_read_again() {
        let prior = HashMap::from([("init".to_string(), 1), ("hello".to_string(), 1), ("allow".to_string(), 1)]);
        let d = Dedup { seen: AtomicU64::new(0), replay: 3, prior: Mutex::new(prior) };
        assert_eq!(d.sent_before("init"), None);
        assert_eq!(d.sent_before("hello"), None);
        assert_eq!(d.sent_before("hello"), Some(0), "only as often as it was sent");
        d.seen.store(3, Ordering::SeqCst);
        assert_eq!(d.sent_before("allow"), None, "an answer to the last line read again is still a replay");
        assert_eq!(d.sent_before("steer"), Some(3));
        d.prior.lock().unwrap().insert("later".into(), 1);
        d.seen.store(4, Ordering::SeqCst);
        assert_eq!(d.sent_before("later"), Some(4), "past the journal, everything goes");
    }

    #[test]
    fn answers_are_found_by_what_was_asked() {
        let dir = std::env::temp_dir().join(format!("lumen-answers-{}", crate::util::random_chars(8)));
        std::fs::create_dir_all(&dir).unwrap();
        let a = Answers::new(&dir);
        a.keep("rm", Saved::Denied { note: None });
        a.keep("npm", Saved::Allowed { note: None, remembered: false, access: None });
        let b = Answers::new(&dir);
        assert!(matches!(b.take("npm"), Some(Saved::Allowed { .. })), "in another order");
        assert!(matches!(b.take("rm"), Some(Saved::Denied { .. })));
        assert!(b.take("npm").is_none(), "each once");
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// A restart's mark: `lumen-engine update` leaves it before it has the service manager restart the engine, so the
/// engine that stops for it keeps its agents. It counts for five minutes.
pub fn mark_restart(home: &Path) {
    let _ = std::fs::write(home.join("restarting"), crate::util::now_ms().to_string());
}

/// Whether a restart's mark is there (and fresh); it is taken away.
pub fn take_restart_mark(home: &Path) -> bool {
    let p = home.join("restarting");
    let at: Option<i64> = std::fs::read_to_string(&p).ok().and_then(|t| t.trim().parse().ok());
    let _ = std::fs::remove_file(&p);
    at.is_some_and(|at| crate::util::now_ms() - at < 5 * 60_000)
}

impl crate::engine::Engine {
    /// The run's record for an engine that starts again, and its keeper's folder. `None` (the run is not kept) when
    /// the record cannot be written.
    pub(crate) fn keep_run(
        &self,
        ctx: &crate::agents::RunCtx,
        agent_id: &str,
        entry_id: Id,
        started_at: Time,
        dir: &Path,
        keeper: PathBuf,
    ) -> Option<Arc<KeepRun>> {
        let rec = KeptRun {
            entry_id,
            agent_id: agent_id.to_string(),
            text: ctx.text.clone(),
            access: ctx.access,
            model: ctx.model.clone(),
            fast_tier: ctx.fast_tier.clone(),
            effort: ctx.effort.clone(),
            session: ctx.session.clone(),
            fork_session: ctx.fork_session,
            attachments: ctx.attachments.clone(),
            memory_block: ctx.memory.block.clone(),
            memory_now: ctx.memory.now.clone(),
            memory_change: ctx.memory.change.clone(),
            memory_offers: ctx.memory.offers,
            started_at,
        };
        match rec.save(dir) {
            Ok(()) => Some(KeepRun::new(dir.to_path_buf(), keeper, false, self.leaving.clone())),
            Err(e) => {
                eprintln!("lumen-engine: keeping a run: {e}");
                None
            }
        }
    }

    /// The engine is ending for a restart: its kept agents go on, to be picked up when it starts again.
    pub fn keep_agents(&self) {
        self.leaving.store(true, Ordering::SeqCst);
    }

    pub fn keeping_agents(&self) -> bool {
        self.leaving.load(Ordering::SeqCst)
    }

    /// Stops every run for a shutdown; ending for a restart (`keeping`), those whose agents are kept go on.
    pub(crate) fn stop_all_but_kept(self: &Arc<Self>, keeping: bool) {
        if !keeping {
            return self.stop_all();
        }
        self.closing.store(true, Ordering::SeqCst);
        self.end_warm();
        let ids: Vec<Id> = self
            .lock()
            .threads
            .iter()
            .filter(|(_, t)| t.run.as_ref().is_some_and(|r| r.kept.is_none()))
            .map(|(k, _)| k.clone())
            .collect();
        for id in ids {
            let _ = self.stop_thread(&id, true);
        }
    }

    /// Waits until every run task has ended but the kept ones that go on (at most `limit`).
    pub(crate) async fn runs_ended_but_kept(&self, keeping: bool, limit: Duration) {
        let kept = if keeping {
            self.lock().threads.values().filter(|t| t.run.as_ref().is_some_and(|r| r.kept.is_some())).count()
        } else {
            0
        };
        let _ = tokio::time::timeout(limit, async {
            // Only while the engine shuts down: a look every 50 ms.
            while self.runs_alive.load(Ordering::SeqCst) > kept {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await;
    }

    /// At start: every run an engine before this one kept is picked up where it is, or, where its agent has gone
    /// without a word, ended as stopped with a notice that says so.
    pub(crate) async fn adopt_kept(self: &Arc<Self>) {
        let waiting: Vec<(Id, Id, Id, i64)> = {
            let st = self.lock();
            st.threads
                .values()
                .filter(|t| t.run.is_none())
                .filter_map(|t| {
                    let e = t.rec.active_entry.clone()?;
                    // r16-answer: a reply that went on in a new part keeps its folder by its first part's id.
                    Some((t.rec.shell.id.clone(), t.rec.kept_as.clone().unwrap_or_else(|| e.clone()), e, t.rec.next_ord))
                })
                .collect()
        };
        for (tid, dir_id, eid, below) in waiting {
            let dir = thread_dir(&self.home, &tid).join(&dir_id);
            // A run given a secret is not carried on: its agent is stopped and the turn ends, saying why.
            if dir.join(SECRET_GIVEN).exists() {
                let_go(&dir).await;
                self.end_unkept(&tid, &eid, Some("secret")).await;
                let _ = std::fs::remove_dir_all(&dir);
                continue;
            }
            let kept = KeptRun::load(&dir);
            let keeper = self.keeper.clone();
            let found = self.store.entries_at(&tid, below).await.unwrap_or_default().into_iter().find_map(|(ord, e)| {
                match e {
                    lumen_proto::Entry::Agent(a) if a.id == eid => Some((ord, a)),
                    _ => None,
                }
            });
            match (kept, keeper, found) {
                (Some(k), Some(keeper), Some((ord, entry))) if can_pick_up(&dir).await => {
                    let mut st = self.lock();
                    self.adopt_run(&mut st, &tid, k, entry, ord, dir, keeper);
                    let n = lumen_proto::NoticeEntry {
                        detail: Some("carried-on".into()),
                        ..lumen_proto::NoticeEntry::new(
                            crate::util::new_id("e"),
                            crate::util::now_ms(),
                            lumen_proto::Notice::EngineRestarted,
                        )
                    };
                    st.add_entry(&tid, lumen_proto::Entry::Notice(n));
                }
                _ => {
                    self.end_unkept(&tid, &eid, Some("gone")).await;
                    let _ = std::fs::remove_dir_all(&dir);
                }
            }
        }
    }

    /// A run cut by the restart ends as stopped, its helpers saying why, with an `engine-restarted` notice (`detail`:
    /// why it could not carry on).
    pub(crate) async fn end_unkept(self: &Arc<Self>, tid: &str, eid: &str, why: Option<&str>) {
        use lumen_proto::*;
        let now = crate::util::now_ms();
        if let Ok(Some(Entry::Agent(mut a))) = self.store.entry(tid, eid).await
            && a.state == AgentEntryState::Working
        {
            a.state = AgentEntryState::Stopped;
            crate::helpers::end(&mut a.steps, "Stopped when Lumen restarted.", now);
            for s in &mut a.steps {
                if s.state == StepState::Running {
                    s.state = StepState::Stopped;
                }
            }
            let note = crate::helpers::note(&a.steps);
            self.store.put_entry(tid, 0, &Entry::Agent(a));
            if let Some(t) = self.lock().threads.get_mut(tid) {
                t.rec.helpers_note = note;
            }
        }
        let mut st = self.lock();
        let Some(t) = st.threads.get_mut(tid) else { return };
        t.rec.active_entry = None;
        t.rec.shell.run = RunState::Idle;
        t.rec.shell.attention = Attention::stopped(now);
        t.rec.held = !t.rec.queue.is_empty();
        let n = NoticeEntry {
            detail: why.map(str::to_string),
            ..NoticeEntry::new(crate::util::new_id("e"), now, Notice::EngineRestarted)
        };
        st.add_entry(tid, Entry::Notice(n));
        let project = st.threads.get(tid).and_then(|t| t.rec.shell.project_id.clone());
        st.emit_shell(&self.store, tid, true);
        st.recount_working(project.as_deref());
    }
}
