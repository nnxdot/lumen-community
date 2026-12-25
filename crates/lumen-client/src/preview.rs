//! The Preview pane's forwarder (`docs/PREVIEW.md`, "The forward"): the device's side.
//!
//! For each thread whose pane is open, [`Previews::open`] listens on `127.0.0.1` at a free port of its own, so each
//! preview is an origin of its own (pages cannot read each other, nor the app, whose origin is another). What a web
//! view asks of that port goes to the engine over the connection the client already has, as `preview.fetch`,
//! `preview.more` and `preview.ws.*`; the engine asks the page's server and judges every step. The forwarder adds
//! one small script to an HTML page (`/__lumen_preview.js`), which tells the pane where the page is and takes back,
//! forward and reload from it, and nothing else.
//!
//! Bounds: a request's head at most 64 KB and its body at most 2 MB; at most 16 requests of one preview at the
//! engine at once (more wait here); at most 8 previews open. Nothing runs for a preview that is open and quiet: one
//! task waits in `accept`, and one in each connection the web view keeps open.

use std::{
    collections::HashMap,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll},
    time::Duration,
};

use futures_util::{SinkExt, StreamExt};
use lumen_proto::{link::b64url_decode, link::b64url_encode, *};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf},
    net::{TcpListener, TcpStream},
    sync::{Semaphore, mpsc},
};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{Message, handshake::derive_accept_key, protocol::Role, protocol::WebSocketConfig},
};

use crate::{Client, Error};

/// Previews open at once on one device.
pub const PREVIEWS_MAX: usize = 8;
/// The script the forwarder adds to each HTML page, at this path of the preview's own origin.
pub const SCRIPT_PATH: &str = "/__lumen_preview.js";
/// How long a connection from the web view may sit idle between requests.
const IDLE: Duration = Duration::from_secs(120);
const HEAD_MAX: usize = 64 * 1024;

/// The script (`preview.js`): tells the pane (the page's parent) where the page is, what it logs and whether it has a
/// WebSocket of its own open; does back, forward and reload; picks an element; and draws a picture of the page. It
/// runs only inside the pane, and takes orders only from the pane's own window.
pub const SCRIPT: &str = include_str!("preview.js");

/// What [`Previews::open`] gives.
#[derive(Debug, Clone, PartialEq)]
pub struct Opened {
    /// What the pane loads: `http://127.0.0.1:<port>/<path of the thread's address>`.
    pub url: String,
    /// The preview's own origin: `http://127.0.0.1:<port>`.
    pub origin: String,
    /// The judge's verdict when it opened.
    pub check: PreviewCheck,
}

/// The engine's forward of one preview, once opened: its id and the origin it reaches.
type ForwardSlot = Arc<tokio::sync::Mutex<Option<(Id, Option<String>)>>>;

struct Local {
    port: u16,
    accept: tokio::task::AbortHandle,
    /// The engine's forward, once opened: its id and the origin it reaches.
    forward: ForwardSlot,
}

struct Shared {
    client: Client,
    locals: Mutex<HashMap<Id, Local>>,
    /// Open WebSockets, by the engine's socket id: where their events go.
    sockets: Mutex<HashMap<Id, mpsc::UnboundedSender<Option<Event>>>>,
    /// Events for a socket whose bridge is not listening yet (its first message can come before `preview.ws.open`'s
    /// reply). At most 32 sockets, 64 events each.
    early: Mutex<HashMap<Id, Vec<Event>>>,
}

/// A device's previews. Cheap to clone.
#[derive(Clone)]
pub struct Previews {
    s: Arc<Shared>,
    /// The runtime it was made under: [`Previews::close`] can be called from a thread with none (a Tauri command that
    /// is not async runs on the app's main thread), and its work goes here.
    rt: tokio::runtime::Handle,
}

fn same_lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Previews {
    /// Takes the client's preview events (see [`Client::preview_events`]). Call once per client, inside a Tokio
    /// runtime; its tasks run there, whichever thread opens or closes a preview later.
    pub fn new(client: Client) -> Previews {
        Previews::new_on(client, tokio::runtime::Handle::current())
    }

    /// [`Previews::new`] on a runtime named, from any thread.
    pub fn new_on(client: Client, rt: tokio::runtime::Handle) -> Previews {
        let mut rx = client.preview_events();
        let s = Arc::new(Shared {
            client,
            locals: Mutex::new(HashMap::new()),
            sockets: Mutex::new(HashMap::new()),
            early: Mutex::new(HashMap::new()),
        });
        let weak = Arc::downgrade(&s);
        rt.spawn(async move {
            while let Some(ev) = rx.recv().await {
                let Some(s) = weak.upgrade() else { return };
                match ev {
                    None => {
                        // The connection dropped: the engine has closed every forward and socket of it.
                        for (_, tx) in same_lock(&s.sockets).drain() {
                            let _ = tx.send(None);
                        }
                        same_lock(&s.early).clear();
                        let fwds: Vec<_> = same_lock(&s.locals).values().map(|l| l.forward.clone()).collect();
                        for f in fwds {
                            *f.lock().await = None;
                        }
                    }
                    Some(ev) => {
                        let sid = match &ev {
                            Event::PreviewWsMessage(m) => m.socket_id.clone(),
                            Event::PreviewWsClosed(c) => c.socket_id.clone(),
                            _ => continue,
                        };
                        // `early` first, then `sockets`, here and where a socket is named: a message is either held
                        // before the socket is named or sent after, never held after its socket took what was held.
                        let mut early = same_lock(&s.early);
                        let to = same_lock(&s.sockets).get(&sid).cloned();
                        match to {
                            Some(tx) => {
                                let _ = tx.send(Some(ev));
                            }
                            None => {
                                if early.len() < 32 || early.contains_key(&sid) {
                                    let v = early.entry(sid).or_default();
                                    if v.len() < 64 {
                                        v.push(ev);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });
        Previews { s, rt }
    }

    /// Opens a thread's preview: a port of its own (kept while it stays open, so the page keeps its origin) and the
    /// engine's forward. Fails only when the engine cannot be reached or refuses the thread.
    pub async fn open(&self, thread_id: &str) -> Result<Opened, Error> {
        let (port, forward) = {
            let have = same_lock(&self.s.locals).get(thread_id).map(|l| (l.port, l.forward.clone()));
            match have {
                Some(x) => x,
                None => {
                    if same_lock(&self.s.locals).len() >= PREVIEWS_MAX {
                        return Err(Error::Api {
                            code: ErrorCode::Conflict,
                            message: format!("at most {PREVIEWS_MAX} previews are open at once"),
                        });
                    }
                    let listener =
                        TcpListener::bind(("127.0.0.1", 0)).await.map_err(|e| Error::Connection(e.to_string()))?;
                    let port = listener.local_addr().map_err(|e| Error::Connection(e.to_string()))?.port();
                    let forward = Arc::new(tokio::sync::Mutex::new(None));
                    let gate = Arc::new(Semaphore::new(PREVIEW_IN_FLIGHT));
                    let ctx = Ctx {
                        s: Arc::downgrade(&self.s),
                        thread_id: thread_id.to_string(),
                        port,
                        forward: forward.clone(),
                        gate: gate.clone(),
                    };
                    let accept = self.rt.spawn(async move {
                        loop {
                            let Ok((stream, _)) = listener.accept().await else { continue };
                            let _ = stream.set_nodelay(true);
                            let c = ctx.clone();
                            tokio::spawn(async move { c.serve(stream).await });
                        }
                    })
                    .abort_handle();
                    same_lock(&self.s.locals)
                        .insert(thread_id.to_string(), Local { port, accept, forward: forward.clone() });
                    (port, forward)
                }
            }
        };
        let reply = self.s.client.call::<PreviewOpen>(ThreadIdParams { thread_id: thread_id.to_string() }).await;
        let reply = match reply {
            Ok(r) => r,
            Err(e) => {
                self.close(thread_id);
                return Err(e);
            }
        };
        let old = forward.lock().await.replace((reply.forward_id.clone(), reply.origin.clone()));
        if let Some((old, _)) = old {
            let _ = self.s.client.call::<PreviewClose>(IdParams { id: old }).await;
        }
        let origin = format!("http://127.0.0.1:{port}");
        let path = reply
            .check
            .url
            .as_deref()
            .and_then(|u| u.strip_prefix("http://"))
            .and_then(|r| r.find('/').map(|i| r[i..].to_string()))
            .unwrap_or_else(|| "/".into());
        Ok(Opened { url: format!("{origin}{path}"), origin, check: reply.check })
    }

    /// Closes a thread's preview: its port and the engine's forward. Safe from any thread, with or without a runtime
    /// of its own: the engine is told on the runtime the previews were made under.
    pub fn close(&self, thread_id: &str) {
        let Some(l) = same_lock(&self.s.locals).remove(thread_id) else { return };
        l.accept.abort();
        let client = self.s.client.clone();
        self.rt.spawn(async move {
            if let Some((id, _)) = l.forward.lock().await.take() {
                let _ = client.call::<PreviewClose>(IdParams { id }).await;
            }
        });
    }

    /// The ports of the previews open now (for tests).
    pub fn ports(&self) -> Vec<u16> {
        same_lock(&self.s.locals).values().map(|l| l.port).collect()
    }
}

#[derive(Clone)]
struct Ctx {
    s: std::sync::Weak<Shared>,
    thread_id: Id,
    port: u16,
    forward: ForwardSlot,
    gate: Arc<Semaphore>,
}

struct Request {
    method: String,
    target: String,
    keep_alive: bool,
    headers: Vec<(String, String)>,
}

fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).position(|w| w == n)
}

fn get<'a>(h: &'a [(String, String)], name: &str) -> Option<&'a str> {
    h.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
}

fn hop(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "connection"
            | "keep-alive"
            | "proxy-connection"
            | "transfer-encoding"
            | "te"
            | "trailer"
            | "upgrade"
            | "host"
            | "content-length"
            | "accept-encoding"
            | "expect"
    )
}

fn words_page(status: u16, title: &str, words: &str) -> Vec<u8> {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let body = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>{t}</title><body style=\"font:14px/1.5 system-ui,sans-serif;\
         color:#1c1c1b;margin:28px;max-width:520px\"><h1 style=\"font-size:16px;margin:0 0 6px\">{t}</h1><p style=\"margin:0;\
         color:#595956\">{w}</p></body>",
        t = esc(title),
        w = esc(words)
    );
    let mut out = format!(
        "HTTP/1.1 {status} Lumen\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\r\n",
        body.len()
    )
    .into_bytes();
    out.extend(body.into_bytes());
    out
}

/// Adds the pane's script to an HTML page: after `<head …>`, else after `<html …>`, else first.
fn with_script(html: &[u8]) -> Vec<u8> {
    let tag = format!("<script src=\"{SCRIPT_PATH}\"></script>");
    let lower: Vec<u8> = html.iter().take(64 * 1024).map(|b| b.to_ascii_lowercase()).collect();
    let after = |name: &[u8]| -> Option<usize> {
        let mut at = 0;
        while let Some(i) = find(&lower[at..], name) {
            let i = at + i;
            let next = lower.get(i + name.len()).copied();
            if matches!(next, Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r')) {
                return find(&lower[i..], b">").map(|j| i + j + 1);
            }
            at = i + 1;
        }
        None
    };
    let at = after(b"<head").or_else(|| after(b"<html")).unwrap_or(0);
    let mut out = Vec::with_capacity(html.len() + tag.len());
    out.extend_from_slice(&html[..at]);
    out.extend_from_slice(tag.as_bytes());
    out.extend_from_slice(&html[at..]);
    out
}

fn api_words(e: &Error) -> (u16, &'static str, String) {
    match e {
        Error::Api { code: ErrorCode::Conflict, message } => (502, "The preview could not load this", message.clone()),
        Error::Api { message, .. } => (502, "The preview could not load this", message.clone()),
        Error::Disconnected | Error::Connection(_) => (
            503,
            "Lumen cannot reach the computer",
            "Lumen has lost its connection to the computer this thread runs on. It tries again by itself.".into(),
        ),
        other => (502, "The preview could not load this", other.to_string()),
    }
}

impl Ctx {
    /// The engine's forward, opened again when it was lost (the connection dropped, or the engine forgot it).
    async fn forward(&self, s: &Shared, fresh: bool) -> Result<(Id, Option<String>), Error> {
        let mut f = self.forward.lock().await;
        if fresh {
            *f = None;
        }
        if let Some(x) = f.as_ref() {
            return Ok(x.clone());
        }
        let r = s.client.call::<PreviewOpen>(ThreadIdParams { thread_id: self.thread_id.clone() }).await?;
        *f = Some((r.forward_id.clone(), r.origin.clone()));
        Ok((r.forward_id, r.origin))
    }

    /// The page's own origin, written as the server's in the headers that carry it.
    fn rewrite(&self, headers: &[(String, String)], target: Option<&str>) -> Vec<(String, String)> {
        let mine = format!("http://127.0.0.1:{}", self.port);
        headers
            .iter()
            .filter(|(k, _)| !hop(k))
            .map(|(k, v)| match target {
                Some(t) if v.starts_with(&mine) => (k.clone(), format!("{t}{}", &v[mine.len()..])),
                _ => (k.clone(), v.clone()),
            })
            .collect()
    }

    async fn serve(self, mut stream: TcpStream) {
        let mut buf: Vec<u8> = Vec::new();
        loop {
            let Some((req, rest)) = read_head(&mut stream, &mut buf).await else { return };
            buf = rest;
            if req.target == SCRIPT_PATH {
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/javascript\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\r\n",
                    SCRIPT.len()
                );
                if stream.write_all(head.as_bytes()).await.is_err()
                    || stream.write_all(SCRIPT.as_bytes()).await.is_err()
                {
                    return;
                }
                if !req.keep_alive {
                    return;
                }
                continue;
            }
            if get(&req.headers, "upgrade").is_some_and(|u| u.eq_ignore_ascii_case("websocket")) {
                return self.websocket(stream, req, buf).await;
            }
            // The body: a length, or chunks, at most PREVIEW_REQUEST_MAX.
            let body = match read_body(&mut stream, &mut buf, &req.headers).await {
                Ok(b) => b,
                Err(()) => {
                    let _ = stream
                        .write_all(&words_page(413, "Too large", "A request's body is at most 2 MB in the pane."))
                        .await;
                    return;
                }
            };
            if !self.answer(&mut stream, &req, body).await || !req.keep_alive {
                return;
            }
        }
    }

    /// One request: false when the connection must close.
    async fn answer(&self, stream: &mut TcpStream, req: &Request, body: Vec<u8>) -> bool {
        let Some(s) = self.s.upgrade() else { return false };
        let Ok(_permit) = self.gate.acquire().await else { return false };
        let mut tried_fresh = false;
        let reply = loop {
            let (fid, target) = match self.forward(&s, tried_fresh).await {
                Ok(x) => x,
                Err(e) => break Err(e),
            };
            let params = PreviewFetchParams {
                forward_id: fid,
                method: req.method.clone(),
                path: req.target.clone(),
                headers: self.rewrite(&req.headers, target.as_deref()),
                body: (!body.is_empty()).then(|| b64url_encode(&body)),
            };
            match s.client.call::<PreviewFetch>(params).await {
                Err(Error::Api { code: ErrorCode::NotFound, .. }) if !tried_fresh => tried_fresh = true,
                r => break r,
            }
        };
        let reply = match reply {
            Ok(r) => r,
            Err(e) => {
                let (status, title, words) = api_words(&e);
                return stream.write_all(&words_page(status, title, &words)).await.is_ok() && req.keep_alive;
            }
        };
        let first = b64url_decode(&reply.body).unwrap_or_default();
        let html = get(&reply.headers, "content-type").is_some_and(|c| c.to_ascii_lowercase().contains("text/html"));
        let mut head = format!("HTTP/1.1 {} Lumen\r\n", reply.status);
        for (k, v) in &reply.headers {
            if hop(k) {
                continue;
            }
            head.push_str(&format!("{k}: {v}\r\n"));
        }
        let Some(mut more) = reply.more else {
            let body = if html && req.method != "HEAD" { with_script(&first) } else { first };
            if req.method != "HEAD" {
                head.push_str(&format!("Content-Length: {}\r\n", body.len()));
            }
            head.push_str(if req.keep_alive { "\r\n" } else { "Connection: close\r\n\r\n" });
            return stream.write_all(head.as_bytes()).await.is_ok() && stream.write_all(&body).await.is_ok();
        };
        // A long answer goes out in chunks as the engine reads it.
        head.push_str("Transfer-Encoding: chunked\r\n");
        head.push_str(if req.keep_alive { "\r\n" } else { "Connection: close\r\n\r\n" });
        if stream.write_all(head.as_bytes()).await.is_err() || !chunk(stream, &first).await {
            return false;
        }
        loop {
            match s.client.call::<PreviewMore>(IdParams { id: more.clone() }).await {
                Ok(m) => {
                    let part = b64url_decode(&m.body).unwrap_or_default();
                    if !chunk(stream, &part).await {
                        return false;
                    }
                    match m.more {
                        Some(n) => more = n,
                        None => break,
                    }
                }
                // Cut off: the browser sees the answer end without its last chunk, as a failed load.
                Err(_) => return false,
            }
        }
        stream.write_all(b"0\r\n\r\n").await.is_ok()
    }

    async fn websocket(self, mut stream: TcpStream, req: Request, rest: Vec<u8>) {
        let Some(s) = self.s.upgrade() else { return };
        let Some(key) = get(&req.headers, "sec-websocket-key").map(str::to_string) else { return };
        let protocols: Vec<String> = get(&req.headers, "sec-websocket-protocol")
            .map(|p| p.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
            .unwrap_or_default();
        let mut tried_fresh = false;
        let opened = loop {
            let (fid, target) = match self.forward(&s, tried_fresh).await {
                Ok(x) => x,
                Err(e) => break Err(e),
            };
            let headers: Vec<(String, String)> = self
                .rewrite(&req.headers, target.as_deref())
                .into_iter()
                .filter(|(k, _)| !k.to_ascii_lowercase().starts_with("sec-websocket-"))
                .collect();
            let p = PreviewWsOpenParams {
                forward_id: fid,
                path: req.target.clone(),
                protocols: protocols.clone(),
                headers,
            };
            match s.client.call::<PreviewWsOpen>(p).await {
                Err(Error::Api { code: ErrorCode::NotFound, .. }) if !tried_fresh => tried_fresh = true,
                r => break r,
            }
        };
        let opened = match opened {
            Ok(o) => o,
            Err(e) => {
                let (status, title, words) = api_words(&e);
                let _ = stream.write_all(&words_page(status, title, &words)).await;
                return;
            }
        };
        let sid = opened.socket_id.clone();
        let (tx, mut rx) = mpsc::unbounded_channel::<Option<Event>>();
        {
            let mut early = same_lock(&s.early);
            for ev in early.remove(&sid).unwrap_or_default() {
                let _ = tx.send(Some(ev));
            }
            same_lock(&s.sockets).insert(sid.clone(), tx);
        }
        let mut head = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n",
            derive_accept_key(key.as_bytes())
        );
        if let Some(p) = &opened.protocol {
            head.push_str(&format!("Sec-WebSocket-Protocol: {p}\r\n"));
        }
        head.push_str("\r\n");
        if stream.write_all(head.as_bytes()).await.is_err() {
            same_lock(&s.sockets).remove(&sid);
            let _ = s.client.call::<PreviewWsClose>(PreviewSocketParams { socket_id: sid }).await;
            return;
        }
        let mut config = WebSocketConfig::default();
        config.max_message_size = Some(PREVIEW_WS_MESSAGE_MAX);
        config.max_frame_size = Some(PREVIEW_WS_MESSAGE_MAX);
        let ws = WebSocketStream::from_raw_socket(Rewind { first: rest, stream }, Role::Server, Some(config)).await;
        let (mut sink, mut from_page) = ws.split();
        let client = s.client.clone();
        drop(s);
        let mut engine_closed = false;
        loop {
            tokio::select! {
                m = from_page.next() => {
                    let p = match m {
                        Some(Ok(Message::Text(t))) => PreviewWsSendParams { socket_id: sid.clone(), text: Some(t.to_string()), data: None },
                        Some(Ok(Message::Binary(b))) => PreviewWsSendParams { socket_id: sid.clone(), text: None, data: Some(b64url_encode(&b)) },
                        Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                        Some(Ok(_)) => continue,
                    };
                    if client.call::<PreviewWsSend>(p).await.is_err() {
                        break;
                    }
                }
                ev = rx.recv() => match ev {
                    Some(Some(Event::PreviewWsMessage(m))) => {
                        let msg = match (m.text, m.data) {
                            (Some(t), _) => Message::Text(t.into()),
                            (None, Some(d)) => Message::Binary(b64url_decode(&d).unwrap_or_default().into()),
                            _ => continue,
                        };
                        if sink.send(msg).await.is_err() {
                            break;
                        }
                    }
                    Some(Some(Event::PreviewWsClosed(c))) => {
                        engine_closed = true;
                        let code = c.code.unwrap_or(1000);
                        let code = if code == 1005 || code == 1006 || code == 1015 { 1011 } else { code };
                        let frame = tokio_tungstenite::tungstenite::protocol::CloseFrame {
                            code: code.into(),
                            reason: c.reason.unwrap_or_default().into(),
                        };
                        let _ = sink.send(Message::Close(Some(frame))).await;
                        break;
                    }
                    Some(Some(_)) => continue,
                    // The connection to the engine dropped.
                    Some(None) | None => {
                        engine_closed = true;
                        let _ = sink.send(Message::Close(None)).await;
                        break;
                    }
                },
            }
        }
        if let Some(s) = self.s.upgrade() {
            same_lock(&s.sockets).remove(&sid);
        }
        if !engine_closed {
            let _ = client.call::<PreviewWsClose>(PreviewSocketParams { socket_id: sid }).await;
        }
    }
}

async fn chunk(stream: &mut TcpStream, part: &[u8]) -> bool {
    if part.is_empty() {
        return true;
    }
    stream.write_all(format!("{:x}\r\n", part.len()).as_bytes()).await.is_ok()
        && stream.write_all(part).await.is_ok()
        && stream.write_all(b"\r\n").await.is_ok()
}

/// Reads one request's head: what follows it stays in the buffer it gives back.
async fn read_head(stream: &mut TcpStream, buf: &mut Vec<u8>) -> Option<(Request, Vec<u8>)> {
    let end = loop {
        if let Some(i) = find(buf, b"\r\n\r\n") {
            break i;
        }
        if buf.len() > HEAD_MAX {
            let _ = stream.write_all(&words_page(431, "Too large", "A request's head is at most 64 KB.")).await;
            return None;
        }
        let mut chunk = [0u8; 8192];
        let n = tokio::time::timeout(IDLE, stream.read(&mut chunk)).await.ok()?.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let text = String::from_utf8_lossy(&buf[..end]).to_string();
    let rest = buf[end + 4..].to_vec();
    let mut lines = text.split("\r\n");
    let first = lines.next()?;
    let mut parts = first.split(' ');
    let (method, target, version) = (parts.next()?.to_string(), parts.next()?.to_string(), parts.next().unwrap_or(""));
    let mut headers = Vec::new();
    for l in lines.take(100) {
        if let Some((k, v)) = l.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    let conn = get(&headers, "connection").map(|c| c.to_ascii_lowercase()).unwrap_or_default();
    let keep_alive = version == "HTTP/1.1" && !conn.contains("close");
    // An absolute target (a proxy's form) is read as its path.
    let target = match target.strip_prefix("http://") {
        Some(r) => r.find('/').map(|i| r[i..].to_string()).unwrap_or_else(|| "/".into()),
        None => target,
    };
    Some((Request { method, target, keep_alive, headers }, rest))
}

async fn read_body(stream: &mut TcpStream, buf: &mut Vec<u8>, headers: &[(String, String)]) -> Result<Vec<u8>, ()> {
    async fn fill(stream: &mut TcpStream, buf: &mut Vec<u8>) -> Result<(), ()> {
        let mut chunk = [0u8; 16 * 1024];
        match tokio::time::timeout(IDLE, stream.read(&mut chunk)).await {
            Ok(Ok(n)) if n > 0 => {
                buf.extend_from_slice(&chunk[..n]);
                Ok(())
            }
            _ => Err(()),
        }
    }
    if get(headers, "transfer-encoding").is_some_and(|t| t.to_ascii_lowercase().contains("chunked")) {
        let mut out = Vec::new();
        loop {
            let i = loop {
                if let Some(i) = find(buf, b"\r\n") {
                    break i;
                }
                if buf.len() > 1024 {
                    return Err(());
                }
                fill(stream, buf).await?;
            };
            let line = String::from_utf8_lossy(&buf[..i]).to_string();
            buf.drain(..i + 2);
            let size = usize::from_str_radix(line.split(';').next().unwrap_or("").trim(), 16).map_err(|_| ())?;
            if size == 0 {
                // The trailers' end.
                while find(buf, b"\r\n").is_none() {
                    fill(stream, buf).await?;
                }
                let i = find(buf, b"\r\n").unwrap_or(0);
                buf.drain(..i + 2);
                return Ok(out);
            }
            if out.len() + size > PREVIEW_REQUEST_MAX {
                return Err(());
            }
            while buf.len() < size + 2 {
                fill(stream, buf).await?;
            }
            out.extend(buf.drain(..size));
            buf.drain(..2);
        }
    }
    let len: usize = get(headers, "content-length").and_then(|l| l.trim().parse().ok()).unwrap_or(0);
    if len > PREVIEW_REQUEST_MAX {
        return Err(());
    }
    while buf.len() < len {
        fill(stream, buf).await?;
    }
    Ok(buf.drain(..len).collect())
}

/// A stream with bytes already read put back in front of it.
struct Rewind {
    first: Vec<u8>,
    stream: TcpStream,
}

impl AsyncRead for Rewind {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, out: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        if !self.first.is_empty() {
            let n = self.first.len().min(out.remaining());
            out.put_slice(&self.first[..n]);
            self.first.drain(..n);
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut self.stream).poll_read(cx, out)
    }
}

impl AsyncWrite for Rewind {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, b: &[u8]) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write(cx, b)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_goes_after_the_head_tag() {
        let out = with_script(b"<!doctype html><HTML lang=en><head><title>x</title></head></html>");
        let s = String::from_utf8(out).unwrap();
        assert!(s.contains("<head><script src=\"/__lumen_preview.js\"></script><title>"), "{s}");
        let s = String::from_utf8(with_script(b"<p>no head</p>")).unwrap();
        assert!(s.starts_with("<script src="), "{s}");
        let s = String::from_utf8(with_script(b"<html><header>x</header>")).unwrap();
        assert!(s.starts_with("<html><script"), "{s}");
    }
}
