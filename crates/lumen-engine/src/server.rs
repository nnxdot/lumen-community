//! The WebSocket at `ws://127.0.0.1:<port>/v1`, `engine.json`, and the remote listener's connections
//! (`wss://<address>:<port>/v1`, docs/REMOTE.md). Both listeners share one connection loop; they differ only in
//! who may say hello: the local token on 127.0.0.1, a device token or a pairing code on the remote one.

use std::{io, net::SocketAddr, path::Path, sync::Arc};

use futures_util::{SinkExt, StreamExt};
use lumen_proto::*;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::{TcpListener, TcpStream},
    sync::{Notify, mpsc},
};
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::{
    WebSocketStream, accept_hdr_async_with_config,
    tungstenite::{
        Bytes, Message, Utf8Bytes,
        handshake::server::{ErrorResponse, Request, Response},
        http::StatusCode,
        protocol::{
            WebSocketConfig,
            frame::{Frame, coding::{Data, OpCode}},
        },
    },
};

use crate::{
    engine::{ApiError, Engine},
    remote::{UNAUTHED_MAX, UNAUTHED_TIME},
};

/// The port Lumen Next listens on when it is free.
pub const DEFAULT_PORT: u16 = 47610;
/// The installed Lumen's engine port: never used.
pub const LUMEN_PORT: u16 = 47300;

/// Binds 127.0.0.1. `None` tries the default port, then any free one; `Some(0)` takes any free
/// port.
pub async fn bind(port: Option<u16>) -> io::Result<TcpListener> {
    if port == Some(LUMEN_PORT) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "port 47300 belongs to Lumen"));
    }
    match port {
        Some(p) => TcpListener::bind(("127.0.0.1", p)).await,
        None => match TcpListener::bind(("127.0.0.1", DEFAULT_PORT)).await {
            Ok(l) => Ok(l),
            Err(_) => TcpListener::bind(("127.0.0.1", 0)).await,
        },
    }
}

/// Writes `engine.json`, readable by the user only, by writing a new file and moving it in place.
pub fn write_engine_file(home: &Path, port: u16, token: &str) -> io::Result<()> {
    let file = EngineFile {
        port,
        token: token.to_string(),
        pid: std::process::id(),
        version: env!("CARGO_PKG_VERSION").into(),
        protocol: PROTOCOL,
    };
    let tmp = home.join(format!("engine.json.{}", std::process::id()));
    {
        let mut f = crate::util::create_private(&tmp)?;
        io::Write::write_all(&mut f, serde_json::to_string(&file)?.as_bytes())?;
        f.sync_all()?;
    }
    // On Windows a rename over a file another process has open at that moment can fail for a moment; try again
    // a few times before giving up.
    let dest = home.join("engine.json");
    let mut tries = 0;
    loop {
        match std::fs::rename(&tmp, &dest) {
            Ok(()) => return Ok(()),
            Err(e) if cfg!(windows) && tries < 20 => {
                tries += 1;
                let _ = e;
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(e);
            }
        }
    }
}

/// Removes `engine.json` if it is this process's.
pub fn remove_engine_file(home: &Path) {
    let path = home.join("engine.json");
    if let Ok(text) = std::fs::read_to_string(&path)
        && let Ok(f) = serde_json::from_str::<EngineFile>(&text)
        && f.pid == std::process::id()
    {
        let _ = std::fs::remove_file(path);
    }
}

/// Accepts connections on 127.0.0.1 until the listener fails.
pub async fn serve(engine: Arc<Engine>, listener: TcpListener) {
    loop {
        match listener.accept().await {
            Ok((stream, addr)) => {
                let e = engine.clone();
                tokio::spawn(async move { local(e, stream, addr).await });
            }
            Err(e) => {
                eprintln!("lumen-engine: accept: {e}");
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        }
    }
}

/// The remote listener's accept loop: TLS, then the WebSocket, then the same connection loop as a local one. A
/// stranger has ten seconds to finish TLS and the WebSocket and ten more to say who it is; at most 32 wait at once.
pub(crate) async fn serve_remote(engine: Arc<Engine>, listener: TcpListener, acceptor: TlsAcceptor) {
    use std::sync::atomic::Ordering;
    loop {
        let (stream, _addr) = match listener.accept().await {
            Ok(x) => x,
            Err(e) => {
                eprintln!("lumen-engine: remote accept: {e}");
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                continue;
            }
        };
        if engine.unauthed.load(Ordering::SeqCst) >= UNAUTHED_MAX {
            continue;
        }
        tune(&stream);
        tokio::spawn(serve_stream(engine.clone(), stream, acceptor.clone(), false));
    }
}

/// One connection as the remote listener takes it, whatever carries it: a TCP connection to the listener, or a stream
/// a device opened through the relay. TLS as the server with the engine's certificate, then the WebSocket, then the
/// same connection loop, where only `pair` or `hello` with a device token is taken first. A stranger has ten seconds
/// to finish TLS and the WebSocket and ten more to say who it is; at most 32 wait at once.
///
/// `by_relay`: it came through this computer's relay; what became of it is noted for Cloud's late words (a new server's
/// report that broke here is told apart from one that never came).
pub(crate) async fn serve_stream<S>(engine: Arc<Engine>, stream: S, acceptor: TlsAcceptor, by_relay: bool)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    if engine.unauthed.load(std::sync::atomic::Ordering::SeqCst) >= UNAUTHED_MAX {
        return;
    }
    let stranger = Stranger::new(&engine);
    let broke = std::sync::Arc::new(std::sync::Mutex::new("it said nothing in time"));
    let how = broke.clone();
    let ws = tokio::time::timeout(UNAUTHED_TIME, async {
        let tls = match acceptor.accept(stream).await {
            Ok(t) => t,
            Err(_) => {
                *how.lock().unwrap_or_else(|p| p.into_inner()) = "TLS with this computer didn't finish";
                return None;
            }
        };
        *how.lock().unwrap_or_else(|p| p.into_inner()) = "its WebSocket didn't open";
        // SET.md: `/v1/link` is another computer of the set; its hello is signed over these bytes of the session.
        let exporter = crate::set::link::exporter(tls.get_ref().1);
        // R20-PQ-IDS: a device's and this engine's ML-DSA proofs are over these.
        let pq_exporter = crate::remote::pq_exporter(tls.get_ref().1);
        // CRYPTO.md "Links": whether this session's key exchange was the post-quantum hybrid.
        let pq = lumen_tls::is_pq(tls.get_ref().1);
        lumen_tls::note(if by_relay { "a connection through the relay" } else { "a connection" }, tls.get_ref().1);
        let link = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let is_link = link.clone();
        // The error is tungstenite's own refusal (an HTTP response), whose type the handshake fixes: it cannot be boxed.
        #[allow(clippy::result_large_err)]
        let check = move |req: &Request, resp: Response| {
            if req.uri().path() == crate::set::link::LINK_PATH {
                is_link.store(true, std::sync::atomic::Ordering::SeqCst);
                return Ok(resp);
            }
            check_path(req, resp)
        };
        let ws = accept_hdr_async_with_config(tls, check, Some(ws_config())).await.ok()?;
        Some((ws, exporter, link.load(std::sync::atomic::Ordering::SeqCst), pq_exporter, pq))
    })
    .await;
    if by_relay {
        let broke = matches!(ws, Ok(None) | Err(_)).then(|| *broke.lock().unwrap_or_else(|p| p.into_inner()));
        engine.cloud.relay_came(engine.clock.now(), broke);
    }
    match ws {
        Ok(Some((ws, Some(exporter), true, _, pq))) => crate::set::link::serve(engine, ws, exporter, stranger, pq).await,
        Ok(Some((ws, _, false, ex, pq))) => connection(engine, ws, Side::Remote(stranger, pq, ex)).await,
        _ => {}
    }
}

/// Counts a remote connection until it says who it is (or goes).
pub(crate) struct Stranger(Option<Arc<Engine>>);

impl Stranger {
    fn new(engine: &Arc<Engine>) -> Stranger {
        engine.unauthed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Stranger(Some(engine.clone()))
    }
    pub(crate) fn known(&mut self) {
        if let Some(e) = self.0.take() {
            e.unauthed.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        }
    }
}

impl Drop for Stranger {
    fn drop(&mut self) {
        self.known();
    }
}

/// No Nagle; and TCP keepalive, so a phone that left the network without a word is found gone by the kernel (no
/// timer in the engine).
fn tune(stream: &TcpStream) {
    let _ = stream.set_nodelay(true);
    let ka = socket2::TcpKeepalive::new()
        .with_time(std::time::Duration::from_secs(60))
        .with_interval(std::time::Duration::from_secs(15));
    let _ = socket2::SockRef::from(stream).set_tcp_keepalive(&ka);
}

fn ws_config() -> WebSocketConfig {
    let mut config = WebSocketConfig::default();
    config.max_message_size = Some(4 << 20);
    config.max_frame_size = Some(4 << 20);
    config
}

// An individual saved reply can contain thousands of tool results. A client
// accepts a 64 MiB message but disconnects on a single frame over 16 MiB.
// Fragment at the WebSocket layer so even existing clients receive exactly one
// text message. The sole writer owns the sink until the final continuation.
async fn send_text<S: futures_util::Sink<Message> + Unpin>(sink: &mut S, text: Utf8Bytes) -> Result<(), S::Error> {
    const PART: usize = 1024 * 1024;
    if text.len() <= PART {
        return sink.send(Message::Text(text)).await;
    }
    let mut bytes = Bytes::from(text);
    let mut kind = Data::Text;
    while !bytes.is_empty() {
        let part = bytes.split_to(bytes.len().min(PART));
        let frame = Frame::message(part, OpCode::Data(kind), bytes.is_empty());
        sink.feed(Message::Frame(frame)).await?;
        kind = Data::Continue;
    }
    sink.flush().await
}

#[allow(clippy::result_large_err)] // the error type is the WebSocket library's
fn check_path(req: &Request, resp: Response) -> Result<Response, ErrorResponse> {
    if req.uri().path() == "/v1" {
        Ok(resp)
    } else {
        let mut r = ErrorResponse::new(Some("not found".into()));
        *r.status_mut() = StatusCode::NOT_FOUND;
        Err(r)
    }
}

/// A socket call may encode a large successful result directly, without allocating
/// a second tree of JSON objects. Ordinary replies and errors use reply_frame.
pub(crate) struct WireReply {
    id: u64,
    frame: Option<Utf8Bytes>,
}

impl WireReply {
    pub(crate) fn encode<T: serde::Serialize>(&mut self, ok: &T) {
        #[derive(serde::Serialize)]
        struct Success<'a, T> {
            id: u64,
            ok: &'a T,
        }
        let json = serde_json::to_string(&Success { id: self.id, ok }).expect("reply serializes");
        self.frame = Some(Utf8Bytes::from(json));
    }
}

async fn socket_call(engine: &Arc<Engine>, c: u64, req: RequestFrame, late: Option<&crate::engine::Late>) -> Utf8Bytes {
    let mut wire = WireReply { id: req.id, frame: None };
    let result = engine.call_into(c, &req.method, req.params, late, Some(&mut wire)).await;
    let frame = match (result, wire.frame) {
        (Ok(_), Some(frame)) => frame,
        (other, _) => reply_frame(req.id, other),
    };
    // Continuations still count towards the client's total message limit.
    // Fail the read rather than starting an endless disconnect/re-open loop.
    if frame.len() > (64 << 20) && matches!(req.method.as_str(), "thread.open" | "thread.entries") {
        return reply_frame(req.id, Err(ApiError::bad("This history page is too large. Request fewer entries.")));
    }
    frame
}

fn reply_frame(id: u64, r: Result<serde_json::Value, ApiError>) -> Utf8Bytes {
    let frame = match r {
        Ok(v) => ReplyFrame { id, ok: Some(v), err: None },
        Err(e) => ReplyFrame { id, ok: None, err: Some(ErrorBody { code: e.code, message: e.message }) },
    };
    Utf8Bytes::from(serde_json::to_string(&frame).expect("reply serializes"))
}

/// Methods that may take a while (git, a file, another program): handled beside the others. Those that change
/// something hold their connection's events only from the moment they do ([`crate::engine::Late`]).
/// Round 16 (recover): the method that asks whether the engine is there. Answered by the connection's reader at once
/// (never queued behind another request), with `{}`, by an engine that takes the state's lock: an engine whose
/// runtime or state is stuck does not answer it. An older engine answers "no method", which says it is there too.
pub const PING: &str = "engine.ping";

pub(crate) fn diagnostic_method(method: &str) -> &str {
    if METHOD_NAMES.contains(&method) || method == "test.stall" { method } else { "unknown" }
}

/// How long one request may hold its connection's line before the requests after it go on without it. It is not
/// stopped: it carries on beside them and its reply is sent when it comes (its events are no longer held for it).
pub(crate) fn line_limit() -> std::time::Duration {
    let ms = std::env::var("LUMEN_NEXT_LINE_LIMIT_MS").ok().and_then(|v| v.parse::<u64>().ok()).filter(|ms| (50..=600_000).contains(ms));
    std::time::Duration::from_millis(ms.unwrap_or(10_000))
}

/// A connection's requests that are done in order (every one not [`concurrent`]), on a task of their own.
/// Before round 16 the reader did each one itself, so one that never ended (a keystore that did not answer, a lock
/// held too long) left every later request of that app waiting for ever: Settings, Health, everything.
struct Line {
    tx: mpsc::UnboundedSender<RequestFrame>,
    task: tokio::task::JoinHandle<()>,
}

impl Line {
    fn start(engine: Arc<Engine>, c: u64) -> Line {
        let (tx, mut rx) = mpsc::unbounded_channel::<RequestFrame>();
        let task = tokio::spawn(async move {
            while let Some(req) = rx.recv().await {
                // A queued request has caused no events yet. Taking its hold at enqueue
                // starves a busy viewer until the *entire* backlog empties, even as
                // individual requests time out and engine.ping keeps succeeding.
                engine.hold(c);
                let method = diagnostic_method(&req.method).to_owned();
                let e = engine.clone();
                let mut work = Box::pin(async move { socket_call(&e, c, req, None).await });
                let limit = line_limit();
                tokio::select! {
                    frame = &mut work => engine.reply(c, frame, true),
                    _ = tokio::time::sleep(limit) => {
                        eprintln!(
                            "lumen-engine: {method} has taken over {} s; the requests after it go on without it",
                            limit.as_secs_f32()
                        );
                        engine.release_hold(c);
                        engine.note_slow(&method);
                        let e = engine.clone();
                        tokio::spawn(async move {
                            let frame = work.await;
                            e.reply(c, frame, false);
                        });
                    }
                }
            }
        });
        Line { tx, task }
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub(crate) fn concurrent(method: &str) -> bool {
    matches!(
        method,
        // IMPORT.md: a look at another app's history can take seconds; nothing is held back meanwhile.
        "import.sources"
            | "import.plan"
            | "import.start"
            | "import.stop"
            | "review.get"
            | "review.lines"
            | "thread.step"
            | "thread.entries"
            | "thread.export"
            | "search"
            | "files.search"
            | "thread.undo"
            | "thread.undoTurn"
            | "thread.restore.undo"
            | "thread.isolate"
            | "thread.merge"
            | "thread.discard"
            | "git.state"
            | "git.branches"
            // Read-only repository views also run on linked computers. Never hold
            // up an agent's live events for a branch/status scan or history read.
            | "git.branchList"
            | "git.stashes"
            | "git.history"
            | "git.show"
            | "git.showFile"
            | "git.conflicts"
            | "git.log"
            | "repos.review"
            | "repos.lines"
            | "repos.commit"
            | "git.commit"
            | "git.message"
            | "git.push"
            | "git.pull"
            | "pr.create"
            | "pr.refresh"
            | "attachment.fromPath"
            | "attachment.read"
            | "thread.file"
            | "files.list"
            | "files.read"
            | "files.write"
            | "files.open"
            | "paths.check"
            | "paths.open"
            | "thread.steer"
            | "thread.sendNow"
            | "preview.check"
            | "preview.open"
            | "preview.fetch"
            | "preview.more"
            | "preview.ws.open"
            | "preview.watch"
            // SET.md: a join waits on another computer, an ask on a member's answer, folders on a disk.
            | "set.join"
            | "set.ask"
            | "set.folders"
            | "set.machine" // an optional model lookup can wait on a provider
            | "device.lab"
            | "machine.inspect"
            | "account.profile"
            | "account.business"
            | "account.refresh"
            // Round 17 (github): GitHub's reads wait on the network; a page's calls run beside each other and beside
            // the rest of the app's (in order they made a pull request's page wait for the issue's and the rest).
            | "gh.prs"
            | "gh.pr"
            | "gh.prFile"
            | "gh.issues"
            | "gh.issue"
            | "gh.repo"
            | "gh.image"
            | "gh.peek"
            // Round 28 (lane review): the Review page reads several repositories.
            | "review.board"
    )
}

async fn local(engine: Arc<Engine>, stream: TcpStream, addr: SocketAddr) {
    if !addr.ip().is_loopback() {
        return;
    }
    let _ = stream.set_nodelay(true);
    let Ok(ws) = accept_hdr_async_with_config(stream, check_path, Some(ws_config())).await else { return };
    connection(engine, ws, Side::Local).await;
}

/// Which listener a connection came through.
enum Side {
    /// 127.0.0.1: `hello` with the local token.
    Local,
    /// The remote listener: `hello` with a device token, or `pair` with a code. Never the local token. With whether
    /// its TLS was post-quantum (CRYPTO.md "Links"), and the 32 bytes its TLS session exports for the post-quantum
    /// proofs (R20-PQ-IDS).
    Remote(Stranger, bool, Option<[u8; 32]>),
}

/// The first request: who is this? A connection id on success; otherwise the reply to send before closing.
fn first_request(
    engine: &Arc<Engine>,
    side: &Side,
    req: &RequestFrame,
    tx: &mpsc::Sender<Utf8Bytes>,
    closed: &Arc<Notify>,
) -> Result<(u64, Option<Utf8Bytes>), Utf8Bytes> {
    let refuse = |m: &str| reply_frame(req.id, Err(ApiError::new(ErrorCode::Unauthorized, m)));
    match side {
        Side::Local => {
            let good = req.method == Hello::NAME
                && serde_json::from_value::<HelloParams>(req.params.clone()).is_ok_and(|p| p.token == engine.token());
            if !good {
                return Err(refuse("say hello with the token first"));
            }
            Ok((engine.add_conn(tx.clone(), closed.clone()), None))
        }
        Side::Remote(_, pq, ex) if req.method == Hello::NAME => {
            let Ok(p) = serde_json::from_value::<HelloParams>(req.params.clone()) else {
                return Err(refuse("say hello with a device token first"));
            };
            let mut st = engine.lock();
            // Not while the listener is off (a connection that slipped in as it was turned off), and never the
            // local token: it is not a device's.
            let device = if st.remote.enabled { st.device_for_token(&p.token) } else { None };
            let Some(device) = device else {
                return Err(refuse("this device is not paired"));
            };
            // R20-PQ-IDS: a device with a post-quantum key proves it beside its token; a token alone is not enough
            // for it any more. Refused as `conflict`, never `unauthorized`: the device must not take it as removed.
            if let Err(why) = engine.device_pq_hello(&mut st, &device, p.pq.as_ref(), ex.as_ref()) {
                return Err(reply_frame(req.id, Err(ApiError::conflict(why))));
            }
            // CRYPTO.md "Links": the downgrade guard, then a rotated token the device kept becomes its token.
            let changed = engine.device_guard(&mut st, &device, *pq).map_err(|e| reply_frame(req.id, Err(e)))?;
            engine.token_promote(&mut st, &device, &p.token);
            let was_online = st.conn_devices().any(|d| d == device);
            let member = st.set.is_member(&device);
            let c = Engine::add_conn_locked(&mut st, tx.clone(), closed.clone(), Some(device), Some(*pq));
            // Settings → Devices says how it is connected: told when it comes online (add_conn_locked does), and when
            // its mark changed while it was online already.
            if was_online && changed {
                st.emit_remote();
            }
            if member {
                engine.emit_set(&mut st);
            }
            Ok((c, None))
        }
        Side::Remote(_, pq, ex) if req.method == Pair::NAME => {
            let p: PairParams = serde_json::from_value(req.params.clone())
                .map_err(|e| reply_frame(req.id, Err(ApiError::bad(e.to_string()))))?;
            // R20-PQ-IDS: a device's key comes with its proof, checked before the code is taken.
            let pq_key = match (&p.pq, ex) {
                (None, _) => None,
                (Some(proof), Some(ex)) if crate::remote::device_pq_good(proof, ex) => Some(proof.key.clone()),
                (Some(_), _) => {
                    return Err(reply_frame(req.id, Err(ApiError::bad("its post-quantum proof did not check out"))));
                }
            };
            let mut st = engine.lock();
            if !st.remote.enabled {
                return Err(refuse("no code is waiting"));
            }
            let (rec, token) = engine.pair_device(&mut st, &p, *pq).map_err(|e| reply_frame(req.id, Err(e)))?;
            if let Some(k) = &pq_key {
                engine.device_pq_keep(&mut st, &rec.id, k);
            }
            // CRYPTO.md "Links": a new device's mark starts here: paired post-quantum, it is held to it from now on.
            let _ = engine.device_guard(&mut st, &rec.id, *pq);
            engine.set_paired(&mut st, &rec);
            let reply = PairReply {
                token,
                device_id: rec.id.clone(),
                machine_name: st.machine.name.clone(),
                engine: EngineInfo { pq: Some(*pq), ..engine.info_now() },
                pq: ex.as_ref().and_then(|ex| crate::remote::engine_pq_proof(&st, ex)),
            };
            let c = Engine::add_conn_locked(&mut st, tx.clone(), closed.clone(), Some(rec.id), Some(*pq));
            Ok((c, Some(reply_frame(req.id, Ok(serde_json::to_value(reply).expect("reply serializes"))))))
        }
        Side::Remote(..) => Err(refuse("say hello with a device token, or pair, first")),
    }
}

// The writer can end first (failed send, stalled peer). In that case the
// reader is aborted and normal cleanup at the end of its loop never runs.
struct Registered<'a>(&'a Engine, Option<u64>);
impl Drop for Registered<'_> {
    fn drop(&mut self) {
        if let Some(c) = self.1 { self.0.remove_conn(c); }
    }
}

async fn connection<S>(engine: Arc<Engine>, ws: WebSocketStream<S>, mut side: Side)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut sink, mut rd) = ws.split();
    let (tx, mut rx) = mpsc::channel::<Utf8Bytes>(engine.conn_queue);
    let closed = Arc::new(Notify::new());

    let reader = {
        let engine = engine.clone();
        let tx = tx.clone();
        let closed = closed.clone();
        tokio::spawn(async move {
            let mut registered = Registered(&engine, None);
            // Dropped with this task (the socket closed): what was queued on the line is not done.
            let mut line: Option<Line> = None;
            // Closing this socket drops its searches, including work queued in SQLite.
            // Other concurrent requests may be making changes and must finish.
            let mut searches = tokio::task::JoinSet::new();
            loop {
                // A stranger on the remote listener has ten seconds to say who it is.
                let next = if registered.1.is_none() && matches!(side, Side::Remote(..)) {
                    match tokio::time::timeout(UNAUTHED_TIME, rd.next()).await {
                        Ok(n) => n,
                        Err(_) => break,
                    }
                } else {
                    rd.next().await
                };
                let Some(msg) = next else { break };
                let text = match msg {
                    Ok(Message::Text(t)) => t,
                    Ok(Message::Close(_)) | Err(_) => break,
                    Ok(_) => continue,
                };
                let req: RequestFrame = match serde_json::from_str(&text) {
                    Ok(r) => r,
                    Err(e) => {
                        let f = reply_frame(0, Err(ApiError::bad(e.to_string())));
                        match registered.1 {
                            Some(c) => engine.reply(c, f, false),
                            None => {
                                let _ = tx.try_send(f);
                                break;
                            }
                        }
                        continue;
                    }
                };
                let Some(c) = registered.1 else {
                    match first_request(&engine, &side, &req, &tx, &closed) {
                        Err(refusal) => {
                            let _ = tx.try_send(refusal);
                            break;
                        }
                        Ok((c, reply)) => {
                            registered.1 = Some(c);
                            if let Side::Remote(s, ..) = &mut side {
                                s.known();
                            }
                            match reply {
                                // pair: answered already, with the device token.
                                Some(f) => engine.reply(c, f, true),
                                None => {
                                    let mut r = engine.call(c, &req.method, req.params, None).await;
                                    // R20-PQ-IDS: a device's hello is answered with this engine's own proof.
                                    let proof = match &side {
                                        Side::Remote(_, _, Some(ex)) => {
                                            let st = engine.lock();
                                            crate::remote::engine_pq_proof(&st, ex)
                                        }
                                        _ => None,
                                    };
                                    if let (Some(proof), Ok(v)) = (proof, &mut r) {
                                        v["pq"] = serde_json::to_value(proof).expect("serializes");
                                    }
                                    engine.reply(c, reply_frame(req.id, r), true);
                                }
                            }
                        }
                    }
                    continue;
                };
                // Round 16 (recover): "are you there" is answered at once, beside whatever the line is doing, so a
                // device and the app's shell can tell a slow request from an engine that stopped answering.
                if req.method == PING {
                    engine.reply_now(c, reply_frame(req.id, Ok(serde_json::json!({}))));
                    continue;
                }
                if concurrent(&req.method) {
                    let e = engine.clone();
                    let search = req.method == SearchThreads::NAME;
                    let request = async move {
                        let late = crate::engine::Late::new(c);
                        let method = req.method.clone();
                        let work = socket_call(&e, c, req, Some(&late));
                        late.finish(&e, &method, work).await;
                    };
                    if search {
                        while searches.try_join_next().is_some() {}
                        searches.spawn(request);
                    } else {
                        tokio::spawn(request);
                    }
                } else if req.method == DeviceLeave::NAME {
                    engine.hold(c);
                    let r = engine.call(c, &req.method, req.params, None).await;
                    let left = r.is_ok();
                    engine.reply(c, reply_frame(req.id, r), true);
                    if left {
                        // The device removed itself: its reply goes out, then the socket closes.
                        engine.release_conn(c);
                        registered.1 = None;
                        break;
                    }
                } else {
                    // In order, on the connection's own line (`Line`), so the reader goes on reading: a ping is
                    // answered, and a request that hangs lets go of the line after LINE_LIMIT.
                    let l = line.get_or_insert_with(|| Line::start(engine.clone(), c));
                    let _ = l.tx.send(req);
                }
            }
        })
    };
    drop(tx);

    loop {
        tokio::select! {
            f = rx.recv() => match f {
                Some(f) => {
                    tokio::select! {
                        _ = closed.notified() => break,
                        result = tokio::time::timeout(std::time::Duration::from_secs(60), send_text(&mut sink, f)) => match result {
                            Ok(Ok(())) => {}
                            Ok(Err(_)) => break,
                            Err(_) => {
                                engine.live_issue(crate::setup::health::LiveIssue::WriteTimeout);
                                break;
                            }
                        }
                    }
                }
                None => break,
            },
            // Removed: the peer left, or it was too slow and is dropped without waiting for it.
            _ = closed.notified() => break,
        }
    }
    let _ = tokio::time::timeout(std::time::Duration::from_secs(1), sink.close()).await;
    reader.abort();
}

#[test]
fn direct_success_matches_the_protocol_frame() {
    let mut wire = WireReply { id: 42, frame: None };
    let page = ThreadEntriesReply {
        entries: vec![Entry::User(UserEntry::new("first".into(), 1, "🔍\n\"quoted\"".into()))],
        more: true,
    };
    wire.encode(&page);
    let encoded = wire.frame.unwrap();
    let frame: ReplyFrame = serde_json::from_str(encoded.as_str()).unwrap();
    assert_eq!(frame, ReplyFrame { id: 42, ok: Some(serde_json::to_value(page).unwrap()), err: None });
}

#[test]
fn repository_views_are_off_the_ordered_line() {
    for method in [GitBranchList::NAME, GitStashes::NAME, GitHistory::NAME, GitShow::NAME, GitShowFile::NAME, GitConflicts::NAME] {
        assert!(concurrent(method), "{method}");
    }
    for method in [GitSwitch::NAME, GitStash::NAME, GitResolve::NAME, GitMergeEnd::NAME] {
        assert!(!concurrent(method), "{method}");
    }
}
