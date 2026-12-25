//! The Preview pane (`docs/PREVIEW.md`): a thread's preview address, the judge, and forwards.
//!
//! - **The address.** Noticed in what the agent's runs print ([`notice`]), or set by the person (`preview.set`). It
//!   is kept in the thread's shell, so it is written with the thread and sent to every client.
//! - **The judge** ([`judge`], then [`ports`]): an http address on this computer's loopback, not Lumen's own port,
//!   served by the thread's own processes where that can be known; no redirect off that server.
//! - **A forward** is one connection's way to the page: `preview.fetch` and `preview.more` carry HTTP,
//!   `preview.ws.*` WebSockets, over the connection the device already has (the network, or the relay). The device's
//!   side serves them to its web view at an origin of their own (`lumen-client`'s `preview`).
//! - **Nothing runs when nothing is shown.** No timer: an answer's body waits in a task only while it is being read
//!   (30 s idle at most), a WebSocket's two tasks only while it is open, and a forward is a few fields.

pub(crate) mod http;
pub mod judge;
pub mod notice;
pub mod ports;
pub(crate) mod watch;

/// Keep history on the existing thread shell. Bound its byte cost too, since
/// a busy thread sends its shell frequently and URLs can be up to 2 KiB each.
pub(crate) fn remember(pages: &mut Vec<String>, url: &str) {
    pages.retain(|x| x != url);
    pages.insert(0, url.to_owned());
    let mut bytes = 0;
    let keep = pages.iter().take(PREVIEW_NOTICED).take_while(|u| {
        bytes += u.len();
        bytes <= 16 * 1024
    }).count();
    pages.truncate(keep);
}

#[test]
fn recent_pages_are_unique_ordered_and_bounded() {
    let mut pages = Vec::new();
    for i in 0..120 {
        remember(&mut pages, &format!("http://localhost:5173/{i}"));
    }
    remember(&mut pages, "http://localhost:5173/99");
    assert_eq!(pages.len(), 100);
    assert_eq!(pages[0], "http://localhost:5173/99");
    assert_eq!(pages[1], "http://localhost:5173/119");
    for i in 0..15 {
        remember(&mut pages, &format!("http://localhost:5173/{i}{}", "a".repeat(1900)));
    }
    assert!(pages.iter().map(String::len).sum::<usize>() <= 16 * 1024);
}

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU16, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use futures_util::{SinkExt, StreamExt};
use lumen_proto::{link::b64url_decode, link::b64url_encode, *};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::tungstenite::{
    self, Message, Utf8Bytes, client::IntoClientRequest, http::HeaderValue, protocol::WebSocketConfig,
};

use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    util::{new_id, now_ms},
};
use judge::Address;

/// How long a forward's verdict on its server stands before it is judged again.
const JUDGED_FOR: Duration = Duration::from_secs(10);
/// How long an answer's body waits for its next `preview.more`.
const BODY_IDLE: Duration = Duration::from_secs(30);
/// Answers being read at once on the whole engine.
const BODIES_TOTAL: usize = 128;
/// WebSockets open at once on the whole engine.
const SOCKETS_TOTAL: usize = 64;
/// A WebSocket's messages wait while its connection's queue has less room than this.
const ROOM: usize = 1024;
/// How long a WebSocket waits for room before it is closed.
const ROOM_WAIT: Duration = Duration::from_secs(30);
/// Agents remembered as the start of a process group.
const GROUPS_KEPT: usize = 256;

/// Agents the engine started, by process id (each leads its own group), with the folder each started in.
fn groups() -> &'static Mutex<Vec<(i64, PathBuf)>> {
    static G: OnceLock<Mutex<Vec<(i64, PathBuf)>>> = OnceLock::new();
    G.get_or_init(|| Mutex::new(Vec::new()))
}

/// An agent program has started in `cwd`: what its process group serves belongs to the threads in that folder.
pub fn agent_started(pid: Option<u32>, cwd: &Path) {
    let Some(pid) = pid else { return };
    let mut g = groups().lock().unwrap_or_else(|p| p.into_inner());
    if g.len() >= GROUPS_KEPT {
        g.retain(|(p, _)| ports::group_alive(*p));
        if g.len() >= GROUPS_KEPT {
            g.remove(0);
        }
    }
    g.push((pid as i64, cwd.to_path_buf()));
}

fn same_folder(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

/// The process groups of agents started in `folder`.
fn groups_in(folder: &Path) -> Vec<i64> {
    let g = groups().lock().unwrap_or_else(|p| p.into_inner());
    g.iter().filter(|(_, f)| same_folder(f, folder)).map(|(p, _)| *p).collect()
}

struct Forward {
    conn: u64,
    thread_id: Id,
    /// The last verdict: the address it was for, when, and what it found.
    judged: Option<(String, Instant, Result<Address, String>)>,
    in_flight: Arc<AtomicUsize>,
}

struct Socket {
    forward: Id,
    conn: u64,
    out: mpsc::Sender<Message>,
    task: tokio::task::AbortHandle,
}

type Ask = oneshot::Sender<Result<(Vec<u8>, bool), String>>;

struct Waiting {
    forward: Id,
    conn: u64,
    ask: mpsc::Sender<Ask>,
}

#[derive(Default)]
struct Fwds {
    forwards: HashMap<Id, Forward>,
    bodies: HashMap<Id, Waiting>,
    sockets: HashMap<Id, Socket>,
}

/// What the engine keeps for the Preview pane.
#[derive(Default)]
pub(crate) struct PreviewRt {
    fwds: Mutex<Fwds>,
    /// The local listener's port, set when it is bound.
    pub(crate) local_port: AtomicU16,
}

impl PreviewRt {
    fn lock(&self) -> std::sync::MutexGuard<'_, Fwds> {
        self.fwds.lock().unwrap_or_else(|p| p.into_inner())
    }
}

fn params<T: serde::de::DeserializeOwned>(v: Value) -> ApiResult<T> {
    serde_json::from_value(v).map_err(|e| ApiError::bad(e.to_string()))
}

fn ok<T: serde::Serialize>(v: T) -> ApiResult<Value> {
    Ok(serde_json::to_value(v).expect("reply serializes"))
}

fn refused(url: Option<String>, why: String) -> PreviewCheck {
    PreviewCheck { state: PreviewState::Refused, url, reason: Some(why) }
}

/// In flight while it lives.
struct Flight(Arc<AtomicUsize>);
impl Drop for Flight {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Engine {
    /// The ports the judge refuses besides [`judge::NEVER`]: the ones this engine took.
    pub(crate) fn own_ports(&self, st: &State) -> Vec<u16> {
        let mut v = vec![self.preview.local_port.load(Ordering::SeqCst)];
        v.extend(st.remote.port);
        v.retain(|p| *p != 0);
        v
    }

    /// Handles a `preview.*` method.
    pub(crate) async fn preview_call(self: &Arc<Self>, conn: u64, method: &str, p: Value) -> ApiResult<Value> {
        match method {
            PreviewSet::NAME => ok(self.preview_set(params(p)?)?),
            PreviewCheckNow::NAME => {
                let url = p.get("url").and_then(Value::as_str).map(str::to_owned);
                let p: ThreadIdParams = params(p)?;
                ok(self.preview_judge_page(&p.thread_id, url).await?.0)
            }
            PreviewOpen::NAME => ok(self.preview_open(conn, params(p)?).await?),
            PreviewClose::NAME => {
                let p: IdParams = params(p)?;
                self.preview_close(conn, &p.id);
                ok(Empty {})
            }
            PreviewFetch::NAME => ok(self.preview_fetch(conn, params(p)?).await?),
            PreviewMore::NAME => {
                let p: IdParams = params(p)?;
                ok(self.preview_more(conn, &p.id).await?)
            }
            PreviewWsOpen::NAME => ok(self.preview_ws_open(conn, params(p)?).await?),
            PreviewWatch::NAME => ok(self.preview_watch(conn, params(p)?).await?),
            PreviewWsSend::NAME => {
                self.preview_ws_send(conn, params(p)?).await?;
                ok(Empty {})
            }
            PreviewWsClose::NAME => {
                let p: PreviewSocketParams = params(p)?;
                let s = self.preview.lock().sockets.remove(&p.socket_id).filter(|s| s.conn == conn);
                if let Some(s) = s {
                    let _ = s.out.try_send(Message::Close(None));
                    // The writer sends the close, then the task ends; at most a moment later it is cut.
                    let task = s.task.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(2)).await;
                        task.abort();
                    });
                }
                ok(Empty {})
            }
            _ => Err(ApiError::bad(format!("no method {method}"))),
        }
    }

    fn preview_set(&self, p: PreviewSetParams) -> ApiResult<PreviewReply> {
        let mut st = self.lock();
        st.thread(&p.thread_id)?;
        let own = self.own_ports(&st);
        let url = match p.url.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
            Some(u) => Some(judge::parse(u, &own).map_err(ApiError::bad)?.url),
            None => None,
        };
        let t = st.threads.get_mut(&p.thread_id).expect("thread");
        let noticed = t.rec.shell.preview.take().map(|x| x.noticed).unwrap_or_default();
        let preview = ThreadPreview { url, by: PreviewBy::Person, at: now_ms(), noticed };
        t.rec.shell.preview = Some(preview.clone());
        st.emit_shell(&self.store, &p.thread_id, true);
        Ok(PreviewReply { preview })
    }

    /// The judge's whole verdict on a thread's address now, with the address when it is taken.
    pub(crate) async fn preview_judge(self: &Arc<Self>, tid: &str) -> ApiResult<(PreviewCheck, Option<Address>)> {
        self.preview_judge_page(tid, None).await
    }

    // A check from View all never selects a page or accepts an arbitrary address.
    async fn preview_judge_page(self: &Arc<Self>, tid: &str, saved: Option<String>) -> ApiResult<(PreviewCheck, Option<Address>)> {
        let (url, folder, sessions, own) = {
            let mut st = self.lock();
            st.thread(tid)?;
            let t = &st.threads[tid];
            let page = t.rec.shell.preview.as_ref();
            let current = page.and_then(|p| p.url.as_ref());
            if let Some(u) = &saved
                && Some(u) != current && !page.is_some_and(|p| p.noticed.contains(u))
            {
                return Err(ApiError::bad("That page is no longer in this thread's previews."));
            }
            let url = saved.or_else(|| current.cloned());
            let elsewhere = t.rec.shell.machine_id != st.machine.id;
            if elsewhere {
                return Ok((refused(url, "This thread runs on another computer.".into()), None));
            }
            (url, self.thread_folder(&st, tid), st.terminal_sessions(tid), self.own_ports(&st))
        };
        let Some(url) = url else {
            return Ok((PreviewCheck { state: PreviewState::Nothing, url: None, reason: None }, None));
        };
        let addr = match judge::parse(&url, &own) {
            Ok(a) => a,
            Err(why) => return Ok((refused(Some(url), why), None)),
        };
        if !http::answers(&addr).await {
            let why = format!("The server at {} is not answering.", addr.host_port());
            return Ok((PreviewCheck { state: PreviewState::Down, url: Some(url), reason: Some(why) }, None));
        }
        let port = addr.port;
        let groups = groups_in(&folder);
        let listen = tokio::task::spawn_blocking(move || ports::who_listens(port, &groups, &sessions))
            .await
            .unwrap_or(ports::Listen::Unknown);
        if listen == ports::Listen::Other {
            let why = format!("Port {port} is served by a program this thread's agent or terminal did not start.");
            return Ok((refused(Some(url), why), None));
        }
        Ok((PreviewCheck { state: PreviewState::Ok, url: Some(url), reason: None }, Some(addr)))
    }

    async fn preview_open(self: &Arc<Self>, conn: u64, p: ThreadIdParams) -> ApiResult<PreviewOpenReply> {
        let (check, addr) = self.preview_judge(&p.thread_id).await?;
        let mut f = self.preview.lock();
        // Forwards of connections that have gone go first.
        let gone: Vec<Id> = {
            let st = self.lock();
            f.forwards.iter().filter(|(_, x)| st.conn_room(x.conn).is_none()).map(|(k, _)| k.clone()).collect()
        };
        for g in gone {
            f.forwards.remove(&g);
        }
        if f.forwards.values().filter(|x| x.conn == conn).count() >= PREVIEW_FORWARDS_PER_CONN {
            return Err(ApiError::conflict(format!(
                "a connection has at most {PREVIEW_FORWARDS_PER_CONN} previews open"
            )));
        }
        if f.forwards.len() >= PREVIEW_FORWARDS_TOTAL {
            return Err(ApiError::conflict(format!("at most {PREVIEW_FORWARDS_TOTAL} previews are open at once")));
        }
        let id = new_id("pf");
        let judged = check.url.clone().map(|u| {
            let r = match &addr {
                Some(a) => Ok(a.clone()),
                None => Err(check.reason.clone().unwrap_or_default()),
            };
            (u, Instant::now(), r)
        });
        f.forwards.insert(
            id.clone(),
            Forward { conn, thread_id: p.thread_id, judged, in_flight: Arc::new(AtomicUsize::new(0)) },
        );
        Ok(PreviewOpenReply { forward_id: id, origin: addr.map(|a| a.origin()), check })
    }

    fn preview_close(&self, conn: u64, id: &str) {
        let mut f = self.preview.lock();
        if f.forwards.get(id).is_some_and(|x| x.conn == conn) {
            f.forwards.remove(id);
            f.bodies.retain(|_, b| b.forward != id);
            let socks: Vec<Id> = f.sockets.iter().filter(|(_, s)| s.forward == id).map(|(k, _)| k.clone()).collect();
            for s in socks {
                if let Some(s) = f.sockets.remove(&s) {
                    s.task.abort();
                }
            }
        }
    }

    /// The address a forward reaches now: the thread's own, judged again when it changed or its verdict is old.
    async fn preview_target(self: &Arc<Self>, conn: u64, fid: &str) -> ApiResult<(Address, Arc<AtomicUsize>)> {
        let (tid, judged, flight) = {
            let f = self.preview.lock();
            let x =
                f.forwards.get(fid).filter(|x| x.conn == conn).ok_or_else(|| ApiError::not_found("no such preview"))?;
            (x.thread_id.clone(), x.judged.clone(), x.in_flight.clone())
        };
        let now_url = {
            let mut st = self.lock();
            st.thread(&tid)?;
            st.threads[&tid].rec.shell.preview.as_ref().and_then(|p| p.url.clone())
        };
        let fresh = match (&judged, &now_url) {
            (Some((u, at, r)), Some(n)) if u == n && at.elapsed() < JUDGED_FOR => Some(r.clone()),
            _ => None,
        };
        let verdict = match fresh {
            Some(r) => r,
            None => {
                let (check, addr) = self.preview_judge(&tid).await?;
                let r = addr
                    .ok_or_else(|| check.reason.clone().unwrap_or_else(|| "There is nothing to preview yet.".into()));
                if let Some(x) = self.preview.lock().forwards.get_mut(fid)
                    && let Some(u) = check.url.clone()
                {
                    x.judged = Some((u, Instant::now(), r.clone()));
                }
                r
            }
        };
        verdict.map(|a| (a, flight)).map_err(ApiError::conflict)
    }

    fn take_flight(flight: &Arc<AtomicUsize>) -> ApiResult<Flight> {
        if flight.fetch_add(1, Ordering::SeqCst) >= PREVIEW_IN_FLIGHT {
            flight.fetch_sub(1, Ordering::SeqCst);
            return Err(ApiError::conflict(format!("a preview has at most {PREVIEW_IN_FLIGHT} requests waiting")));
        }
        Ok(Flight(flight.clone()))
    }

    async fn preview_fetch(self: &Arc<Self>, conn: u64, p: PreviewFetchParams) -> ApiResult<PreviewFetchReply> {
        let (addr, flight) = self.preview_target(conn, &p.forward_id).await?;
        let _flight = Self::take_flight(&flight)?;
        let body = match &p.body {
            Some(b) => b64url_decode(b).ok_or_else(|| ApiError::bad("the body is not base64url"))?,
            None => Vec::new(),
        };
        if body.len() > PREVIEW_REQUEST_MAX {
            return Err(ApiError::bad(format!("a request's body is at most {} MB", PREVIEW_REQUEST_MAX >> 20)));
        }
        let own = self.own_ports(&self.lock());
        let (head, mut rd) =
            http::fetch(&addr, &p.method, &p.path, &p.headers, &body).await.map_err(ApiError::conflict)?;
        let mut headers = Vec::new();
        for (k, v) in head.headers {
            if http::hop(&k) || k.eq_ignore_ascii_case("x-frame-options") {
                continue;
            }
            if k.eq_ignore_ascii_case("location") && (300..400).contains(&head.status) {
                let to = judge::redirect(&addr, &v, &own).map_err(ApiError::conflict)?;
                headers.push((k, to));
                continue;
            }
            headers.push((k, v));
        }
        let first = rd.next(PREVIEW_CHUNK).await.map_err(ApiError::conflict)?;
        let more = if rd.ended { None } else { Some(self.preview_wait_body(conn, &p.forward_id, rd)?) };
        Ok(PreviewFetchReply { status: head.status, headers, body: b64url_encode(&first), more })
    }

    /// Keeps an answer's body in a task of its own until it is read or waits too long.
    fn preview_wait_body(self: &Arc<Self>, conn: u64, fid: &str, mut rd: http::Body) -> ApiResult<Id> {
        let mut f = self.preview.lock();
        if f.bodies.len() >= BODIES_TOTAL {
            return Err(ApiError::conflict("too many answers are being read at once"));
        }
        let id = new_id("pb");
        let (tx, mut rx) = mpsc::channel::<Ask>(1);
        f.bodies.insert(id.clone(), Waiting { forward: fid.to_string(), conn, ask: tx });
        let engine = Arc::downgrade(self);
        let bid = id.clone();
        tokio::spawn(async move {
            loop {
                let Ok(Some(ask)) = tokio::time::timeout(BODY_IDLE, rx.recv()).await else { break };
                let r = rd.next(PREVIEW_CHUNK).await;
                let end = r.is_err() || rd.ended;
                let _ = ask.send(r.map(|b| (b, rd.ended)));
                if end {
                    break;
                }
            }
            if let Some(e) = engine.upgrade() {
                e.preview.lock().bodies.remove(&bid);
            }
        });
        Ok(id)
    }

    async fn preview_more(self: &Arc<Self>, conn: u64, id: &str) -> ApiResult<PreviewMoreReply> {
        let (ask, fid) = {
            let f = self.preview.lock();
            let w = f.bodies.get(id).filter(|w| w.conn == conn).ok_or_else(|| ApiError::not_found("no such answer"))?;
            (w.ask.clone(), w.forward.clone())
        };
        let flight = self.preview.lock().forwards.get(&fid).map(|x| x.in_flight.clone());
        let _flight = match &flight {
            Some(f) => Some(Self::take_flight(f)?),
            None => return Err(ApiError::not_found("no such preview")),
        };
        let (tx, rx) = oneshot::channel();
        ask.send(tx).await.map_err(|_| ApiError::not_found("no such answer"))?;
        let (body, ended) = rx.await.map_err(|_| ApiError::not_found("no such answer"))?.map_err(ApiError::conflict)?;
        if ended {
            self.preview.lock().bodies.remove(id);
        }
        Ok(PreviewMoreReply { body: b64url_encode(&body), more: (!ended).then(|| id.to_string()) })
    }

    async fn preview_ws_open(self: &Arc<Self>, conn: u64, p: PreviewWsOpenParams) -> ApiResult<PreviewWsOpenReply> {
        let (addr, _flight) = self.preview_target(conn, &p.forward_id).await?;
        {
            let f = self.preview.lock();
            if f.sockets.values().filter(|s| s.forward == p.forward_id).count() >= PREVIEW_SOCKETS_PER_FORWARD {
                return Err(ApiError::conflict(format!(
                    "a preview has at most {PREVIEW_SOCKETS_PER_FORWARD} WebSockets open"
                )));
            }
            if f.sockets.len() >= SOCKETS_TOTAL {
                return Err(ApiError::conflict(format!("at most {SOCKETS_TOTAL} WebSockets are open at once")));
            }
        }
        if !p.path.starts_with('/') || p.path.contains(char::is_whitespace) {
            return Err(ApiError::bad("a WebSocket's path must start with / and hold no space"));
        }
        let mut req = format!("ws://{}{}", addr.host_port(), p.path)
            .into_client_request()
            .map_err(|e| ApiError::bad(e.to_string()))?;
        for (k, v) in &p.headers {
            let lk = k.to_ascii_lowercase();
            if http::hop(&lk) || lk.starts_with("sec-websocket-") {
                continue;
            }
            if let (Ok(name), Ok(val)) =
                (tungstenite::http::HeaderName::from_bytes(k.as_bytes()), HeaderValue::from_str(v))
            {
                req.headers_mut().insert(name, val);
            }
        }
        if !p.protocols.is_empty()
            && let Ok(v) = HeaderValue::from_str(&p.protocols.join(", "))
        {
            req.headers_mut().insert("sec-websocket-protocol", v);
        }
        let tcp = http::connect(&addr).await.map_err(ApiError::conflict)?;
        let mut config = WebSocketConfig::default();
        config.max_message_size = Some(PREVIEW_WS_MESSAGE_MAX);
        config.max_frame_size = Some(PREVIEW_WS_MESSAGE_MAX);
        let (ws, resp) = tokio::time::timeout(
            http::CONNECT * 4,
            tokio_tungstenite::client_async_with_config(req, tcp, Some(config)),
        )
        .await
        .map_err(|_| ApiError::conflict("the page's server did not answer the WebSocket"))?
        .map_err(|e| ApiError::conflict(format!("the page's server refused the WebSocket: {e}")))?;
        let protocol = resp.headers().get("sec-websocket-protocol").and_then(|v| v.to_str().ok()).map(str::to_string);
        let sid = new_id("pw");
        let (out_tx, mut out_rx) = mpsc::channel::<Message>(64);
        let (mut sink, mut stream) = ws.split();
        let engine = Arc::downgrade(self);
        let id = sid.clone();
        // It starts once it is in the list, so its end always takes it out.
        let (go_tx, go_rx) = oneshot::channel::<()>();
        let task = tokio::spawn(async move {
            if go_rx.await.is_err() {
                return;
            }
            let writer = async {
                while let Some(m) = out_rx.recv().await {
                    let close = matches!(m, Message::Close(_));
                    if sink.send(m).await.is_err() || close {
                        break;
                    }
                }
            };
            let reader = async {
                let mut why: (Option<u16>, Option<String>) = (None, None);
                while let Some(m) = stream.next().await {
                    let (text, data) = match m {
                        Ok(Message::Text(t)) => (Some(t.to_string()), None),
                        Ok(Message::Binary(b)) => (None, Some(b64url_encode(&b))),
                        Ok(Message::Close(c)) => {
                            if let Some(c) = c {
                                why = (Some(u16::from(c.code)), Some(c.reason.to_string()));
                            }
                            break;
                        }
                        Ok(_) => continue,
                        Err(e) => {
                            why = (Some(1011), Some(e.to_string()));
                            break;
                        }
                    };
                    let Some(e) = engine.upgrade() else { return why };
                    if !e.preview_ws_deliver(conn, &id, text, data).await {
                        return (Some(1001), Some("the device's connection is gone or too far behind".into()));
                    }
                }
                why
            };
            let why = tokio::select! {
                w = reader => w,
                _ = writer => (None, None),
            };
            if let Some(e) = engine.upgrade() {
                e.preview.lock().sockets.remove(&id);
                let ev =
                    Event::PreviewWsClosed(PreviewWsClosedEvent { socket_id: id.clone(), code: why.0, reason: why.1 });
                let mut st = e.lock();
                st.seq += 1;
                let frame = Utf8Bytes::from(ev.to_frame_json(st.seq));
                st.push_to(conn, frame);
            }
        });
        self.preview
            .lock()
            .sockets
            .insert(sid.clone(), Socket { forward: p.forward_id, conn, out: out_tx, task: task.abort_handle() });
        let _ = go_tx.send(());
        Ok(PreviewWsOpenReply { socket_id: sid, protocol })
    }

    /// Sends one message from the page's server to the device, waiting while its connection is far behind.
    async fn preview_ws_deliver(&self, conn: u64, sid: &str, text: Option<String>, data: Option<String>) -> bool {
        let t0 = Instant::now();
        loop {
            let room = self.lock().conn_room(conn);
            match room {
                None => return false,
                Some(r) if r >= ROOM => break,
                Some(_) if t0.elapsed() > ROOM_WAIT => return false,
                Some(_) => tokio::time::sleep(Duration::from_millis(25)).await,
            }
        }
        let ev = Event::PreviewWsMessage(PreviewWsMessageEvent { socket_id: sid.to_string(), text, data });
        let mut st = self.lock();
        st.seq += 1;
        let frame = Utf8Bytes::from(ev.to_frame_json(st.seq));
        st.push_to(conn, frame)
    }

    async fn preview_ws_send(&self, conn: u64, p: PreviewWsSendParams) -> ApiResult<()> {
        let out = {
            let f = self.preview.lock();
            let s = f
                .sockets
                .get(&p.socket_id)
                .filter(|s| s.conn == conn)
                .ok_or_else(|| ApiError::not_found("no such WebSocket"))?;
            s.out.clone()
        };
        let m = match (p.text, p.data) {
            (Some(t), None) => {
                if t.len() > PREVIEW_WS_MESSAGE_MAX {
                    return Err(ApiError::bad("a WebSocket message is at most 1 MB"));
                }
                Message::Text(t.into())
            }
            (None, Some(d)) => {
                let b = b64url_decode(&d).ok_or_else(|| ApiError::bad("data is not base64url"))?;
                if b.len() > PREVIEW_WS_MESSAGE_MAX {
                    return Err(ApiError::bad("a WebSocket message is at most 1 MB"));
                }
                Message::Binary(b.into())
            }
            _ => return Err(ApiError::bad("give text or data")),
        };
        // A full queue waits: the page's server is slow to read, so the device is held back with it.
        tokio::time::timeout(ROOM_WAIT, out.send(m))
            .await
            .map_err(|_| ApiError::conflict("the page's server is not reading its WebSocket"))?
            .map_err(|_| ApiError::not_found("no such WebSocket"))
    }

    // -----------------------------------------------------------------------------------------
    // Noticing

    /// Addresses in a batch of a command's output lines.
    pub(crate) fn preview_notice<'a>(&self, st: &mut State, tid: &str, lines: impl Iterator<Item = &'a str>) {
        let found = notice::scan_all(lines);
        if !found.is_empty() {
            self.preview_noticed(st, tid, found);
        }
    }

    /// Addresses in a step: its output, a tool's result, a command that opens one.
    pub(crate) fn preview_notice_step(&self, st: &mut State, tid: &str, step: &Step) {
        let mut pieces: Vec<&str> = Vec::new();
        if let Some(d) = &step.detail {
            pieces.push(d);
        }
        if let Some(c) = &step.command
            && notice::opens(c)
        {
            pieces.push(c);
        }
        if let Some(o) = &step.output {
            pieces.extend(o.iter().map(String::as_str));
        }
        let found = notice::scan_all(pieces.into_iter());
        if !found.is_empty() {
            self.preview_noticed(st, tid, found);
        }
    }

    fn preview_noticed(&self, st: &mut State, tid: &str, found: Vec<String>) {
        let own = self.own_ports(st);
        let taken: Vec<String> = found.iter().filter_map(|u| judge::parse(u, &own).ok().map(|a| a.url)).collect();
        // An https address is noticed too, so the pane can say why it shows nothing.
        let https: Vec<String> = found
            .iter()
            .filter(|u| u.to_ascii_lowercase().starts_with("https://"))
            .map(|u| u.trim_end_matches('/').to_string() + "/")
            .collect();
        let all: Vec<String> = taken.into_iter().chain(https).collect();
        let Some(newest) = all.last().cloned() else { return };
        let Some(t) = st.threads.get_mut(tid) else { return };
        let mut p = t.rec.shell.preview.clone().unwrap_or(ThreadPreview {
            url: None,
            by: PreviewBy::Agent,
            at: now_ms(),
            noticed: Vec::new(),
        });
        let before = p.clone();
        for u in &all {
            remember(&mut p.noticed, u);
        }
        if p.by != PreviewBy::Person && p.url.as_deref() != Some(&newest) {
            p.url = Some(newest);
            p.by = PreviewBy::Agent;
            p.at = now_ms();
        }
        if p != before {
            t.rec.shell.preview = Some(p);
            st.emit_shell(&self.store, tid, true);
        }
    }
}
