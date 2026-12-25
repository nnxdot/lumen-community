//! r16-opencode: OpenCode 2's own server (`opencode serve`), as OpenCode's TUI and T3 Code drive it: one process the
//! engine starts when an OpenCode turn first needs it, on 127.0.0.1 only, at a port the system picks (`--port 0`),
//! behind a password made for it alone (HTTP Basic, user `opencode`, in `OPENCODE_SERVER_PASSWORD` for that process
//! alone), with `--stdio` so that it prints its address as one JSON line and ends when its standard input closes
//! (the engine leaving ends it too). Nothing is written to the person's or the project's files: what Lumen sets is
//! in that process's environment.
//!
//! Servers are kept in a pool by what they were started with (the program and the settings in their environment):
//! a turn takes one whose settings are its own, else starts one; a server no turn has used for [`IDLE`] is stopped;
//! one that died is dropped, and the next turn starts another. Today every thread's run hands OpenCode Lumen's tools
//! at an address of that run's own (TOOLS.md), which no other turn can share: such a server serves its one turn and
//! is stopped when the turn ends. The pool shares servers between turns as soon as their settings can match.
//!
//! The API shapes used here are OpenCode 2.4.3's, read from its published packages (`@opencode/protocol`,
//! `@opencode/schema`, `@opencode/server`, the CLI's bundle); the report (`docs/reports/R16-OPENCODE.md`) lists each.

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::{mpsc, watch},
};

use super::child::AgentChild;

/// How long a server no turn uses is kept.
pub const IDLE: Duration = Duration::from_secs(120);
/// How long a server has to say where it listens.
const START_WAIT: Duration = Duration::from_secs(25);
/// How long one request may take.
const CALL_WAIT: Duration = Duration::from_secs(20);
/// The most of an answer read (a session's details, a prompt's receipt).
const ANSWER_MAX: usize = 8 * 1024 * 1024;

/// One `opencode serve`.
pub struct Server {
    key: String,
    /// Another turn may have the same settings.
    reusable: bool,
    host: String,
    port: u16,
    auth: String,
    pub version: String,
    compact: tokio::sync::OnceCell<bool>,
    users: AtomicUsize,
    /// Since when no turn has used it (milliseconds of the engine's clock), when none does.
    idle_since: Mutex<Option<tokio::time::Instant>>,
    dead: AtomicBool,
    dead_rx: watch::Receiver<bool>,
    stop_tx: mpsc::UnboundedSender<()>,
    stderr: Arc<Mutex<VecDeque<String>>>,
}

/// A turn's hold on a server: while it lives, the server is not stopped for being idle.
pub struct Lease(pub Arc<Server>);

impl Drop for Lease {
    fn drop(&mut self) {
        if self.0.users.fetch_sub(1, Ordering::SeqCst) == 1 {
            // Settings no other turn can have (an address of this run's own): stopped with its turn.
            if !self.0.reusable {
                pool().lock().unwrap_or_else(|p| p.into_inner()).retain(|x| !Arc::ptr_eq(x, &self.0));
                let _ = self.0.stop_tx.send(());
                return;
            }
            *self.0.idle_since.lock().unwrap_or_else(|p| p.into_inner()) = Some(tokio::time::Instant::now());
            reap_later(self.0.clone());
        }
    }
}

fn pool() -> &'static Mutex<Vec<Arc<Server>>> {
    static P: OnceLock<Mutex<Vec<Arc<Server>>>> = OnceLock::new();
    P.get_or_init(Default::default)
}

/// Programs whose server would not start, and why: their turns run `opencode run` (and are not told while they
/// work) until the engine starts again or the program changes.
fn refused() -> &'static Mutex<Vec<(PathBuf, String)>> {
    static R: OnceLock<Mutex<Vec<(PathBuf, String)>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// Why this program's server would not start, when it would not.
pub fn refused_for(program: &Path) -> Option<String> {
    refused().lock().unwrap_or_else(|p| p.into_inner()).iter().find(|(p, _)| p == program).map(|(_, w)| w.clone())
}

/// Says this program's server would not start; `true` the first time (the turn says so once).
pub fn mark_refused(program: &Path, why: &str) -> bool {
    let mut r = refused().lock().unwrap_or_else(|p| p.into_inner());
    if r.iter().any(|(p, _)| p == program) {
        return false;
    }
    r.push((program.to_path_buf(), why.to_string()));
    true
}

/// Tests: forget every refusal and stop every server.
pub fn reset_for_tests() {
    refused().lock().unwrap_or_else(|p| p.into_inner()).clear();
    for s in pool().lock().unwrap_or_else(|p| p.into_inner()).drain(..) {
        let _ = s.stop_tx.send(());
    }
}

/// Whether a server is running for any OpenCode turn (for tests and the report).
pub fn running() -> usize {
    pool().lock().unwrap_or_else(|p| p.into_inner()).iter().filter(|s| !s.is_dead()).count()
}

fn reap_later(s: Arc<Server>) {
    let Ok(handle) = tokio::runtime::Handle::try_current() else { return };
    handle.spawn(async move {
        tokio::time::sleep(IDLE).await;
        let idle = s.users.load(Ordering::SeqCst) == 0
            && s.idle_since.lock().unwrap_or_else(|p| p.into_inner()).is_some_and(|t| t.elapsed() >= IDLE);
        if idle {
            pool().lock().unwrap_or_else(|p| p.into_inner()).retain(|x| !Arc::ptr_eq(x, &s));
            let _ = s.stop_tx.send(());
        }
    });
}

impl Server {
    /// Older servers and the line-mode CLI have no native compact request.
    pub async fn supports_compact(&self) -> bool {
        *self.compact.get_or_init(|| async {
            matches!(self.call("GET", "/openapi.json", None).await,
                Ok((200, spec)) if spec["paths"]["/api/session/{sessionID}/compact"]["post"]["operationId"] == "session.compact")
        }).await
    }

    pub fn is_dead(&self) -> bool {
        self.dead.load(Ordering::SeqCst)
    }

    /// Resolves when the server's process has ended.
    pub async fn died(&self) {
        let mut rx = self.dead_rx.clone();
        let _ = rx.wait_for(|d| *d).await;
    }

    /// The last lines it wrote to its error output.
    pub fn stderr_lines(&self, n: usize) -> Vec<String> {
        let l = self.stderr.lock().unwrap_or_else(|p| p.into_inner());
        l.iter().skip(l.len().saturating_sub(n)).cloned().collect()
    }

    /// One request; the answer's status and its JSON (`Null` for an empty body).
    pub async fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<(u16, Value), String> {
        match tokio::time::timeout(CALL_WAIT, self.call_once(method, path, body)).await {
            Ok(r) => r,
            Err(_) => Err(format!("OpenCode's server did not answer {method} {path} in {} s", CALL_WAIT.as_secs())),
        }
    }

    async fn call_once(&self, method: &str, path: &str, body: Option<&Value>) -> Result<(u16, Value), String> {
        let mut s = TcpStream::connect((self.host.as_str(), self.port)).await.map_err(|e| e.to_string())?;
        let body = body.map(|b| b.to_string()).unwrap_or_default();
        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}:{}\r\nAuthorization: {}\r\nAccept: application/json\r\nConnection: close\r\n",
            self.host, self.port, self.auth
        );
        if !body.is_empty() || matches!(method, "POST" | "PUT" | "PATCH") {
            req.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n", body.len()));
        }
        req.push_str("\r\n");
        req.push_str(&body);
        s.write_all(req.as_bytes()).await.map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        let mut chunk = [0u8; 16 * 1024];
        loop {
            let n = s.read(&mut chunk).await.map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if buf.len() > ANSWER_MAX {
                return Err("OpenCode's answer was too large".into());
            }
        }
        let (status, headers, at) = head(&buf).ok_or("OpenCode's server gave no HTTP answer")?;
        let mut rest = buf[at..].to_vec();
        if headers.iter().any(|(k, v)| k.eq_ignore_ascii_case("transfer-encoding") && v.contains("chunked")) {
            rest = unchunk(&rest);
        }
        let text = String::from_utf8_lossy(&rest);
        let v = if text.trim().is_empty() { Value::Null } else { serde_json::from_str(text.trim()).unwrap_or(Value::String(text.trim().to_string())) };
        Ok((status, v))
    }

    /// OpenCode's event stream (`GET /api/event`, server-sent events): each event's JSON, until the stream ends.
    pub async fn events(&self) -> Result<mpsc::UnboundedReceiver<Value>, String> {
        let mut s = TcpStream::connect((self.host.as_str(), self.port)).await.map_err(|e| e.to_string())?;
        let req = format!(
            "GET /api/event HTTP/1.1\r\nHost: {}:{}\r\nAuthorization: {}\r\nAccept: text/event-stream\r\nCache-Control: no-cache\r\n\r\n",
            self.host, self.port, self.auth
        );
        s.write_all(req.as_bytes()).await.map_err(|e| e.to_string())?;
        let mut buf = Vec::new();
        let mut chunk = [0u8; 16 * 1024];
        let (status, headers, at) = loop {
            let n = tokio::time::timeout(CALL_WAIT, s.read(&mut chunk))
                .await
                .map_err(|_| "OpenCode's event stream did not open".to_string())?
                .map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("OpenCode's server closed its event stream".into());
            }
            buf.extend_from_slice(&chunk[..n]);
            if let Some(h) = head(&buf) {
                break h;
            }
            if buf.len() > 64 * 1024 {
                return Err("OpenCode's event stream sent no head".into());
            }
        };
        if status != 200 {
            return Err(format!("OpenCode's event stream answered {status}"));
        }
        let chunked = headers.iter().any(|(k, v)| k.eq_ignore_ascii_case("transfer-encoding") && v.contains("chunked"));
        let (tx, rx) = mpsc::unbounded_channel();
        let first = buf[at..].to_vec();
        tokio::spawn(async move {
            let mut framing = Dechunk::new(chunked);
            let mut sse = Sse::default();
            let mut feed = |bytes: &[u8], tx: &mpsc::UnboundedSender<Value>| -> bool {
                for data in sse.push(&framing.push(bytes)) {
                    if let Ok(v) = serde_json::from_str::<Value>(&data)
                        && tx.send(v).is_err()
                    {
                        return false;
                    }
                }
                true
            };
            if !feed(&first, &tx) {
                return;
            }
            let mut chunk = vec![0u8; 64 * 1024];
            loop {
                match s.read(&mut chunk).await {
                    Ok(0) | Err(_) => return,
                    Ok(n) => {
                        if !feed(&chunk[..n], &tx) {
                            return;
                        }
                    }
                }
            }
        });
        Ok(rx)
    }
}

/// An HTTP answer's status, headers and where its body begins, once its head has come.
fn head(buf: &[u8]) -> Option<(u16, Vec<(String, String)>, usize)> {
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut r = httparse::Response::new(&mut headers);
    match r.parse(buf) {
        Ok(httparse::Status::Complete(at)) => {
            let hs = r
                .headers
                .iter()
                .map(|h| (h.name.to_string(), String::from_utf8_lossy(h.value).into_owned()))
                .collect();
            Some((r.code.unwrap_or(0), hs, at))
        }
        _ => None,
    }
}

/// A whole chunked body as its bytes.
fn unchunk(b: &[u8]) -> Vec<u8> {
    let mut d = Dechunk::new(true);
    d.push(b)
}

/// Chunked transfer framing taken off as bytes come.
struct Dechunk {
    on: bool,
    buf: Vec<u8>,
    state: Chunk,
}

#[derive(Clone, Copy, PartialEq)]
enum Chunk {
    /// Its size line is next.
    Size,
    /// This many of its bytes are still to come.
    Data(usize),
    /// The line end after its bytes is next.
    End,
    /// The last chunk has come.
    Done,
}

impl Dechunk {
    fn new(on: bool) -> Self {
        Dechunk { on, buf: Vec::new(), state: Chunk::Size }
    }

    fn push(&mut self, bytes: &[u8]) -> Vec<u8> {
        if !self.on {
            return bytes.to_vec();
        }
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        loop {
            match self.state {
                Chunk::Done => {
                    self.buf.clear();
                    break;
                }
                Chunk::Size => {
                    let Some(nl) = self.buf.windows(2).position(|w| w == b"\r\n") else { break };
                    let line = String::from_utf8_lossy(&self.buf[..nl]).to_string();
                    let size = usize::from_str_radix(line.split(';').next().unwrap_or("").trim(), 16).unwrap_or(0);
                    self.buf.drain(..nl + 2);
                    self.state = if size == 0 { Chunk::Done } else { Chunk::Data(size) };
                }
                Chunk::Data(n) => {
                    if self.buf.is_empty() {
                        break;
                    }
                    let take = self.buf.len().min(n);
                    out.extend(self.buf.drain(..take));
                    self.state = if take == n { Chunk::End } else { Chunk::Data(n - take) };
                }
                Chunk::End => {
                    if self.buf.len() < 2 {
                        break;
                    }
                    self.buf.drain(..2);
                    self.state = Chunk::Size;
                }
            }
        }
        out
    }
}

/// Server-sent events: each event's `data` lines joined, as events end with a blank line.
#[derive(Default)]
struct Sse {
    buf: String,
    data: Vec<String>,
}

impl Sse {
    fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        self.buf.push_str(&String::from_utf8_lossy(bytes));
        let mut out = Vec::new();
        while let Some(nl) = self.buf.find('\n') {
            let line = self.buf[..nl].trim_end_matches('\r').to_string();
            self.buf.drain(..nl + 1);
            if line.is_empty() {
                if !self.data.is_empty() {
                    out.push(self.data.join("\n"));
                    self.data.clear();
                }
            } else if let Some(d) = line.strip_prefix("data:") {
                self.data.push(d.strip_prefix(' ').unwrap_or(d).to_string());
            }
        }
        out
    }
}

/// A server for a turn: one in the pool started with the same settings and alive, else a new one. `Err` with the
/// reason when none would start (the turn then runs `opencode run`).
pub async fn acquire(
    program: &Path,
    cwd: &Path,
    env: &[(String, Option<String>)],
    reusable: bool,
) -> Result<Lease, String> {
    let key = format!("{}\u{0}{}", program.display(), serde_json::to_string(&env_key(env)).unwrap_or_default());
    {
        let mut p = pool().lock().unwrap_or_else(|p| p.into_inner());
        p.retain(|s| !s.is_dead());
        if let Some(s) = p.iter().find(|s| s.key == key && s.reusable) {
            s.users.fetch_add(1, Ordering::SeqCst);
            *s.idle_since.lock().unwrap_or_else(|p| p.into_inner()) = None;
            return Ok(Lease(s.clone()));
        }
    }
    let s = start(program, cwd, env, key, reusable).await?;
    s.users.fetch_add(1, Ordering::SeqCst);
    pool().lock().unwrap_or_else(|p| p.into_inner()).push(s.clone());
    Ok(Lease(s))
}

fn env_key(env: &[(String, Option<String>)]) -> Vec<(String, Option<String>)> {
    let mut e: Vec<_> = env.to_vec();
    e.sort();
    e
}

async fn start(
    program: &Path,
    cwd: &Path,
    env: &[(String, Option<String>)],
    key: String,
    reusable: bool,
) -> Result<Arc<Server>, String> {
    let password = crate::util::random_chars(40);
    let mut env = env.to_vec();
    env.push(("OPENCODE_SERVER_PASSWORD".into(), Some(password.clone())));
    env.push(("OPENCODE_PASSWORD".into(), None));
    let args: Vec<String> =
        ["serve", "--hostname", "127.0.0.1", "--port", "0", "--stdio"].iter().map(|s| s.to_string()).collect();
    let mut child = AgentChild::start(program, &args, cwd, &env).await.map_err(|e| format!("it did not start: {e}"))?;
    // `--stdio`: its first line is `{"url": "http://127.0.0.1:<port>"}`.
    let first = tokio::time::timeout(START_WAIT, async {
        loop {
            match child.next_line().await {
                Some(l) => {
                    if let Ok(v) = serde_json::from_str::<Value>(l.trim())
                        && let Some(u) = v["url"].as_str()
                    {
                        return Some(u.to_string());
                    }
                }
                None => return None,
            }
        }
    })
    .await;
    let url = match first {
        Ok(Some(u)) => u,
        Ok(None) => {
            let why = child.stderr_lines(3).last().cloned().unwrap_or_else(|| "it ended at once".into());
            child.stop(Duration::from_millis(500)).await;
            return Err(why);
        }
        Err(_) => {
            child.stop(Duration::from_millis(500)).await;
            return Err(format!("it said nowhere to reach it in {} s", START_WAIT.as_secs()));
        }
    };
    let (host, port) = loopback(&url).ok_or_else(|| format!("it listens at {url}, not on this computer alone"))?;
    let (dead_tx, dead_rx) = watch::channel(false);
    let (stop_tx, mut stop_rx) = mpsc::unbounded_channel::<()>();
    let stderr: Arc<Mutex<VecDeque<String>>> = Default::default();
    let server = Arc::new(Server {
        key,
        reusable,
        host,
        port,
        auth: format!("Basic {}", crate::util::b64_encode(format!("opencode:{password}").as_bytes())),
        version: String::new(),
        compact: Default::default(),
        users: AtomicUsize::new(0),
        idle_since: Mutex::new(None),
        dead: AtomicBool::new(false),
        dead_rx,
        stop_tx,
        stderr: stderr.clone(),
    });
    // Its version, and that it is OpenCode 2's API (`/api/info`).
    let info = server.call("GET", "/api/info", None).await;
    let version = match &info {
        Ok((200, v)) => v["version"].as_str().map(str::to_string),
        _ => None,
    };
    let Some(version) = version else {
        child.stop(Duration::from_millis(500)).await;
        return Err(match info {
            Ok((code, _)) => format!("its API answered {code} where OpenCode 2's answers"),
            Err(e) => e,
        });
    };
    let server = Arc::new(Server { version, ..Arc::try_unwrap(server).map_err(|_| "a server in use".to_string())? });
    let watcher = server.clone();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                line = child.next_line() => match line {
                    Some(_) => {}
                    None => break,
                },
                _ = stop_rx.recv() => {
                    // Its input closes (`--stdio` ends it), then the whole tree.
                    child.stop_gently(Duration::from_secs(3)).await;
                    break;
                }
            }
        }
        let _ = child.wait(Duration::from_secs(2)).await;
        let lines = child.stderr_lines(20);
        *stderr.lock().unwrap_or_else(|p| p.into_inner()) = lines.into();
        watcher.dead.store(true, Ordering::SeqCst);
        let _ = dead_tx.send(true);
    });
    Ok(server)
}

/// `http://127.0.0.1:4096` -> ("127.0.0.1", 4096); only a loopback address.
pub fn loopback(url: &str) -> Option<(String, u16)> {
    let rest = url.strip_prefix("http://")?.trim_end_matches('/');
    let (host, port) = rest.rsplit_once(':')?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let port: u16 = port.parse().ok()?;
    matches!(host, "127.0.0.1" | "localhost" | "::1").then(|| (host.to_string(), port))
}

/// The permission rules a session works under at a level (OpenCode 2's `Permission.Ruleset`, applied on top of
/// every agent's rules and read last match wins): Plan denies edits and commands; Auto-edit allows edits and makes
/// commands ask (a real request the person answers); Auto allows both; Full access allows everything. OpenCode's
/// own question tool is allowed at every level (it reaches her as a card, r17-ask), and below Full access the folders of
/// files Lumen handed the agent are allowed.
pub fn rules(access: lumen_proto::Access, folders: &[String]) -> Value {
    use lumen_proto::Access;
    let r = |action: &str, resource: &str, effect: &str| json!({"action": action, "resource": resource, "effect": effect});
    let mut out = match access {
        Access::Plan | Access::Unknown => vec![r("edit", "*", "deny"), r("shell", "*", "deny")],
        Access::AcceptEdits => vec![r("edit", "*", "allow"), r("shell", "*", "ask")],
        Access::Auto => vec![r("edit", "*", "allow"), r("shell", "*", "allow")],
        Access::FullAccess => vec![r("*", "*", "allow")],
    };
    // r17-ask: OpenCode's own question reaches her through the server as a card (`opencode::form_question`).
    out.push(r("question", "*", "allow"));
    if access != Access::FullAccess {
        let sep = if cfg!(windows) { "\\*" } else { "/*" };
        for f in folders {
            out.push(r("external_directory", &format!("{}{sep}", f.trim_end_matches(['/', '\\'])), "allow"));
        }
    }
    Value::Array(out)
}

/// `provider/model#variant` as OpenCode 2's `Model.Ref`.
pub fn model_ref(m: &str) -> Option<Value> {
    let (provider, rest) = m.split_once('/')?;
    let (id, variant) = match rest.split_once('#') {
        Some((i, v)) => (i, Some(v)),
        None => (rest, None),
    };
    if provider.is_empty() || id.is_empty() {
        return None;
    }
    let mut v = json!({"providerID": provider, "id": id});
    if let Some(x) = variant.filter(|x| !x.is_empty()) {
        v["variant"] = json!(x);
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunked_and_sse_framing_are_read_as_bytes_come() {
        let body = b"7\r\ndata: {\r\n5\r\n\"a\":1\r\n4\r\n}\n\n\r\n0\r\n\r\n";
        let mut d = Dechunk::new(true);
        let mut sse = Sse::default();
        let mut got = Vec::new();
        for b in body.chunks(3) {
            got.extend(sse.push(&d.push(b)));
        }
        assert_eq!(got, vec!["{\"a\":1}".to_string()]);
        let mut sse = Sse::default();
        assert_eq!(sse.push(b"event: x\ndata: one\ndata: two\n\n: ping\n\ndata: 3\r\n\r\n"), vec!["one\ntwo", "3"]);
    }

    #[test]
    fn a_server_is_only_ever_reached_on_this_computer() {
        assert_eq!(loopback("http://127.0.0.1:4096"), Some(("127.0.0.1".into(), 4096)));
        assert_eq!(loopback("http://[::1]:5000/"), Some(("::1".into(), 5000)));
        assert_eq!(loopback("http://10.0.0.2:4096"), None);
        assert_eq!(loopback("https://127.0.0.1:4096"), None);
    }

    #[test]
    fn each_level_is_a_session_ruleset() {
        use lumen_proto::Access::*;
        let actions = |a| -> Vec<(String, String)> {
            rules(a, &[])
                .as_array()
                .unwrap()
                .iter()
                .map(|r| (r["action"].as_str().unwrap().to_string(), r["effect"].as_str().unwrap().to_string()))
                .collect()
        };
        let p = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        assert_eq!(actions(Plan), p(&[("edit", "deny"), ("shell", "deny"), ("question", "allow")]));
        assert_eq!(actions(AcceptEdits), p(&[("edit", "allow"), ("shell", "ask"), ("question", "allow")]));
        assert_eq!(actions(Auto), p(&[("edit", "allow"), ("shell", "allow"), ("question", "allow")]));
        assert_eq!(actions(FullAccess), p(&[("*", "allow"), ("question", "allow")]));
        assert_eq!(actions(Unknown), actions(Plan));
        let with = rules(AcceptEdits, &["/tmp/att".into()]);
        assert_eq!(with[3]["action"], "external_directory");
        assert_eq!(model_ref("zai/glm-5.3-flash#high"), Some(json!({"providerID": "zai", "id": "glm-5.3-flash", "variant": "high"})));
        assert_eq!(model_ref("a/b"), Some(json!({"providerID": "a", "id": "b"})));
        assert_eq!(model_ref("nope"), None);
    }
}
