//! The relay: hosts on control sockets, devices dialling them, streams joined and passed through.

use std::{
    collections::HashMap,
    future::Future,
    io,
    net::{IpAddr, SocketAddr},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

use futures_util::{
    SinkExt, StreamExt,
    stream::{SplitSink, SplitStream},
};
use lumen_relay_link::wire::{self, code};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot, watch},
    task::JoinSet,
};
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{
        self, Message,
        protocol::{CloseFrame, Role, WebSocketConfig, frame::coding::CloseCode},
    },
};

use crate::{
    http::{self, Io},
    limits::{Bucket, Meter},
    settings::Settings,
};

type Ws = WebSocketStream<Io>;

pub(crate) static QUIET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// One line on stderr: counts, sizes, host ids and close reasons only. Never an address, a key, a token or a byte
/// of what passes.
macro_rules! log {
    ($($t:tt)*) => {
        if !QUIET.load(Relaxed) {
            eprintln!("lumen-relay: {}", format_args!($($t)*));
        }
    };
}

/// What the relay holds right now.
#[derive(Debug, Default)]
pub struct Stats {
    /// Connections of every kind.
    pub connections: AtomicUsize,
    /// Control sockets accepted.
    pub hosts: AtomicUsize,
    /// Devices waiting for their host to open the stream.
    pub waiting: AtomicUsize,
    /// Joined streams.
    pub streams: AtomicUsize,
    /// Timers armed by connections (a control socket's silence, a stream's idle time, a device's wait).
    pub timers: AtomicUsize,
    /// Bytes passed through, both ways.
    pub bytes: AtomicU64,
    /// Entries kept per host id (live hosts, and ones whose day's bytes are still counted).
    pub host_entries: AtomicUsize,
}

/// A copy of [`Stats`] at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatsNow {
    pub connections: usize,
    pub hosts: usize,
    pub waiting: usize,
    pub streams: usize,
    pub timers: usize,
    pub bytes: u64,
    pub host_entries: usize,
}

impl Stats {
    pub fn now(&self) -> StatsNow {
        StatsNow {
            connections: self.connections.load(Relaxed),
            hosts: self.hosts.load(Relaxed),
            waiting: self.waiting.load(Relaxed),
            streams: self.streams.load(Relaxed),
            timers: self.timers.load(Relaxed),
            bytes: self.bytes.load(Relaxed),
            host_entries: self.host_entries.load(Relaxed),
        }
    }
}

/// Counts one of something for as long as it lives.
struct Counted(Arc<Shared>, fn(&Stats) -> &AtomicUsize);

impl Counted {
    fn new(shared: &Arc<Shared>, which: fn(&Stats) -> &AtomicUsize) -> Counted {
        which(&shared.stats).fetch_add(1, Relaxed);
        Counted(shared.clone(), which)
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        (self.1)(&self.0.stats).fetch_sub(1, Relaxed);
    }
}

enum Ctl {
    Open(String),
    Replaced,
}

struct HostEntry {
    /// The control socket: its generation and the way to it.
    control: Option<(u64, mpsc::Sender<Ctl>)>,
    /// Streams waiting or joined.
    streams: usize,
    meter: Arc<Meter>,
    connects: Bucket,
}

struct Pending {
    tx: oneshot::Sender<(Ws, Counted)>,
}

struct Shared {
    s: Settings,
    hosts: Mutex<HashMap<String, HostEntry>>,
    pending: Mutex<HashMap<String, Pending>>,
    addresses: Mutex<HashMap<IpAddr, Bucket>>,
    /// Control sockets held now, by address.
    control_addresses: Mutex<HashMap<IpAddr, usize>>,
    stats: Stats,
    next_gen: AtomicU64,
    shutdown: watch::Receiver<bool>,
}

/// The most addresses the relay counts new connections for.
const ADDRESSES_MAX: usize = 100_000;

impl Shared {
    fn ws_config(&self) -> WebSocketConfig {
        WebSocketConfig::default()
            .read_buffer_size(8 * 1024)
            .write_buffer_size(0)
            .max_write_buffer_size(4 * self.s.frame_max + 1024)
            .max_frame_size(Some(self.s.frame_max))
            .max_message_size(Some(self.s.frame_max))
    }

    /// Takes one new connection from this address. IPv6 addresses count by their /64.
    fn address_take(&self, addr: IpAddr) -> bool {
        let addr = counted_address(addr);
        let per_minute = self.s.device_connects_per_minute;
        let now = Instant::now();
        let mut map = self.addresses.lock().unwrap();
        if map.len() >= 4096 && !map.contains_key(&addr) {
            map.retain(|_, b| !b.full(per_minute, now));
            if map.len() >= ADDRESSES_MAX {
                return false;
            }
        }
        map.entry(addr).or_insert_with(|| Bucket::new(per_minute, now)).take(per_minute, now)
    }

    /// Forgets a host's entry when it holds nothing worth keeping.
    fn maybe_forget(&self, hosts: &mut HashMap<String, HostEntry>, id: &str) {
        let now = Instant::now();
        let per_minute = self.s.device_connects_per_minute;
        if let Some(e) = hosts.get(id)
            && e.control.is_none()
            && e.streams == 0
            && e.meter.unused(now)
            && e.connects.full(per_minute, now)
        {
            hosts.remove(id);
        }
        self.stats.host_entries.store(hosts.len(), Relaxed);
    }

    fn entry<'a>(&self, hosts: &'a mut HashMap<String, HostEntry>, id: &str) -> &'a mut HostEntry {
        let now = Instant::now();
        if !hosts.contains_key(id) && hosts.len() >= 1024 {
            // Entries kept only for a day's count are dropped once that day is over.
            let per_minute = self.s.device_connects_per_minute;
            hosts.retain(|_, e| {
                e.control.is_some() || e.streams > 0 || !e.meter.unused(now) || !e.connects.full(per_minute, now)
            });
        }
        let s = &self.s;
        if !hosts.contains_key(id) {
            self.stats.host_entries.store(hosts.len() + 1, Relaxed);
        }
        hosts.entry(id.to_string()).or_insert_with(|| HostEntry {
            control: None,
            streams: 0,
            meter: Arc::new(Meter::new(s.host_bytes_per_second, s.host_bytes_per_day, now)),
            connects: Bucket::new(s.device_connects_per_minute, now),
        })
    }
}

/// The address a limit counts by: IPv6 by its /64, an IPv4 address mapped into IPv6 as itself.
fn counted_address(addr: IpAddr) -> IpAddr {
    match addr {
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => IpAddr::V6((u128::from(v6) & !((1u128 << 64) - 1)).into()),
        },
        v4 => v4,
    }
}

/// One control socket held from an address, counted until it is dropped.
struct ControlSlot {
    shared: Arc<Shared>,
    addr: IpAddr,
}

impl ControlSlot {
    /// Takes a slot for a control socket from this address; `None` when the address holds as many as it may.
    fn take(shared: &Arc<Shared>, addr: IpAddr) -> Option<ControlSlot> {
        let addr = counted_address(addr);
        let most = shared.s.host_sockets_per_address;
        let mut map = shared.control_addresses.lock().unwrap();
        let n = map.entry(addr).or_insert(0);
        if most > 0 && *n >= most {
            return None;
        }
        *n += 1;
        Some(ControlSlot { shared: shared.clone(), addr })
    }
}

impl Drop for ControlSlot {
    fn drop(&mut self) {
        let mut map = self.shared.control_addresses.lock().unwrap();
        if let Some(n) = map.get_mut(&self.addr) {
            *n -= 1;
            if *n == 0 {
                map.remove(&self.addr);
            }
        }
    }
}

/// A relay bound to its address.
pub struct Server {
    listener: TcpListener,
    tls: Option<TlsAcceptor>,
    shared: Arc<Shared>,
    stop_tx: watch::Sender<bool>,
}

impl Server {
    pub async fn bind(settings: Settings) -> io::Result<Server> {
        QUIET.store(settings.quiet, Relaxed);
        let tls = match (&settings.tls_cert, &settings.tls_key) {
            (Some(c), Some(k)) => Some(crate::tls::acceptor(c, k)?),
            _ => None,
        };
        let listener = TcpListener::bind(settings.listen).await?;
        let (stop_tx, shutdown) = watch::channel(false);
        let shared = Arc::new(Shared {
            s: settings,
            hosts: Mutex::default(),
            pending: Mutex::default(),
            addresses: Mutex::default(),
            control_addresses: Mutex::default(),
            stats: Stats::default(),
            next_gen: AtomicU64::new(1),
            shutdown,
        });
        Ok(Server { listener, tls, shared, stop_tx })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// The live counts, shared: read them while the relay runs.
    pub fn stats(&self) -> StatsHandle {
        StatsHandle(self.shared.clone())
    }

    /// Serves until `stop` finishes, then closes every connection (1001) and waits up to the grace for them.
    pub async fn run(self, stop: impl Future<Output = ()>) {
        let Server { listener, tls, shared, stop_tx } = self;
        log!(
            "listening on {} ({}), {} streams a host, {} bytes a frame",
            listener.local_addr().map(|a| a.to_string()).unwrap_or_default(),
            if tls.is_some() { "wss" } else { "ws" },
            shared.s.streams_per_host,
            shared.s.frame_max
        );
        let mut tasks = JoinSet::new();
        tokio::pin!(stop);
        loop {
            tokio::select! {
                _ = &mut stop => break,
                Some(_) = tasks.join_next(), if !tasks.is_empty() => {}
                accepted = listener.accept() => match accepted {
                    Ok((tcp, peer)) => {
                        tasks.spawn(connection(shared.clone(), tls.clone(), tcp, peer));
                    }
                    Err(e) => {
                        // Out of descriptors and the like: the next accept may work.
                        log!("accept failed: {}", e.kind());
                        tokio::task::yield_now().await;
                    }
                },
            }
        }
        drop(listener);
        let open = shared.stats.connections.load(Relaxed);
        log!("stopping: {open} connections");
        let _ = stop_tx.send(true);
        let drained =
            tokio::time::timeout(shared.s.shutdown_grace, async { while tasks.join_next().await.is_some() {} }).await;
        if drained.is_err() {
            tasks.abort_all();
            while tasks.join_next().await.is_some() {}
        }
        log!("stopped");
    }
}

/// The relay's live counts.
#[derive(Clone)]
pub struct StatsHandle(Arc<Shared>);

impl StatsHandle {
    pub fn now(&self) -> StatsNow {
        self.0.stats.now()
    }
}

fn tune(tcp: &TcpStream) {
    let _ = tcp.set_nodelay(true);
    let ka = socket2::TcpKeepalive::new().with_time(Duration::from_secs(60)).with_interval(Duration::from_secs(15));
    let _ = socket2::SockRef::from(tcp).set_tcp_keepalive(&ka);
}

async fn connection(shared: Arc<Shared>, tls: Option<TlsAcceptor>, tcp: TcpStream, peer: SocketAddr) {
    let counted = Counted::new(&shared, |s| &s.connections);
    tune(&tcp);
    let limit = shared.s.handshake_time;
    let mut io = if shared.stats.connections.load(Relaxed) > shared.s.max_connections {
        let mut io = Io::Plain(tcp);
        let _ = tokio::time::timeout(limit, http::respond(&mut io, "503 Service Unavailable", "text/plain", b"full\n"))
            .await;
        return;
    } else if let Some(acceptor) = tls {
        match tokio::time::timeout(limit, acceptor.accept(tcp)).await {
            Ok(Ok(s)) => Io::Tls(Box::new(s)),
            _ => return,
        }
    } else {
        Io::Plain(tcp)
    };
    let header = shared.s.client_address_header.as_deref();
    let Ok(Ok((head, rest))) = tokio::time::timeout(limit, http::read_head(&mut io, header)).await else { return };
    let addr = head.forwarded.unwrap_or(peer.ip());
    if head.ws_key.is_none() {
        let (status, kind, body): (&str, &str, Vec<u8>) = match (head.method.as_str(), head.path.as_str()) {
            _ if head.bad_upgrade => ("400 Bad Request", "text/plain", b"bad upgrade\n".to_vec()),
            ("GET" | "HEAD", "/healthz") => ("200 OK", "text/plain", b"ok\n".to_vec()),
            ("GET" | "HEAD", "/v1/info") => ("200 OK", "application/json", info(&shared.s).into_bytes()),
            _ => ("404 Not Found", "text/plain", b"not found\n".to_vec()),
        };
        let body = if head.method == "HEAD" { Vec::new() } else { body };
        let _ = tokio::time::timeout(limit, http::respond(&mut io, status, kind, &body)).await;
        return;
    }
    let route = if head.path == wire::HOST_PATH {
        Route::Control
    } else if let Some(id) = head.path.strip_prefix(wire::HOST_STREAM_PATH) {
        Route::HostStream(id.to_string())
    } else if let Some(id) = head.path.strip_prefix(wire::DEVICE_PATH) {
        Route::Device(id.to_ascii_lowercase())
    } else {
        let _ =
            tokio::time::timeout(limit, http::respond(&mut io, "404 Not Found", "text/plain", b"not found\n")).await;
        return;
    };
    let key = head.ws_key.unwrap_or_default();
    if tokio::time::timeout(limit, http::switch(&mut io, &key)).await.map(|r| r.is_ok()) != Ok(true) {
        return;
    }
    let ws = WebSocketStream::from_partially_read(io, rest, Role::Server, Some(shared.ws_config())).await;
    match route {
        Route::Control => match ControlSlot::take(&shared, addr) {
            Some(slot) => control(shared, ws, head.host, slot).await,
            None => {
                let mut ws = ws;
                log!("refused a control socket: 4432 too many from one address");
                close(&mut ws, code::TOO_MANY_HOSTS, "too many control sockets from this address").await
            }
        },
        Route::HostStream(id) => host_stream(shared, ws, id, counted).await,
        Route::Device(id) => device(shared, ws, id, addr).await,
    }
}

enum Route {
    Control,
    HostStream(String),
    Device(String),
}

fn info(s: &Settings) -> String {
    serde_json::json!({
        "relay": "lumen-relay",
        "version": env!("CARGO_PKG_VERSION"),
        "protocol": 1,
        "limits": {
            "streamsPerHost": s.streams_per_host,
            "frameBytes": s.frame_max,
            "hostBytesPerSecond": s.host_bytes_per_second,
            "hostBytesPerDay": s.host_bytes_per_day,
            "deviceConnectsPerMinute": s.device_connects_per_minute,
            "streamIdleSeconds": s.stream_idle.as_secs(),
            "hostPingSeconds": s.host_ping.as_secs(),
            "openWaitSeconds": s.open_wait.as_secs(),
            "hostSocketsPerAddress": s.host_sockets_per_address,
        }
    })
    .to_string()
}

/// Closes with a code and its reason, without waiting long for the other end.
async fn close(ws: &mut Ws, code: u16, reason: &'static str) {
    let frame = CloseFrame { code: CloseCode::from(code), reason: reason.into() };
    let _ = tokio::time::timeout(Duration::from_secs(2), ws.close(Some(frame))).await;
}

async fn close_sink(sink: &mut SplitSink<Ws, Message>, code: u16, reason: &'static str) {
    let frame = CloseFrame { code: CloseCode::from(code), reason: reason.into() };
    let _ = tokio::time::timeout(Duration::from_secs(2), async {
        let _ = sink.send(Message::Close(Some(frame))).await;
        let _ = sink.close().await;
    })
    .await;
}

/// The next text message, skipping pings; None for anything else.
async fn next_text(ws: &mut Ws) -> Option<String> {
    loop {
        match ws.next().await? {
            Ok(Message::Text(t)) => return Some(t.to_string()),
            Ok(Message::Ping(_) | Message::Pong(_)) => continue,
            _ => return None,
        }
    }
}

async fn control(shared: Arc<Shared>, mut ws: Ws, host_header: Option<String>, _slot: ControlSlot) {
    let mut challenge = [0u8; wire::CHALLENGE_LEN];
    if getrandom::fill(&mut challenge).is_err() {
        return;
    }
    let hello = serde_json::to_string(&wire::Challenge { challenge: wire::b64(&challenge) }).expect("plain JSON");
    if ws.send(Message::text(hello)).await.is_err() {
        return;
    }
    let proof = tokio::time::timeout(shared.s.handshake_time, next_text(&mut ws)).await.ok().flatten();
    let host_id = proof.and_then(|t| serde_json::from_str::<wire::Proof>(&t).ok()).and_then(|p| {
        // The proof is bound to the name the host dialled: this relay's names, or its Host header.
        let names: Vec<&str> = if shared.s.names.is_empty() {
            host_header.as_deref().into_iter().collect()
        } else {
            shared.s.names.iter().map(String::as_str).collect()
        };
        wire::verify_proof(&challenge, &p, &names)
    });
    let Some(host_id) = host_id else {
        log!("refused a host: 4401 bad signature");
        return close(&mut ws, code::BAD_SIGNATURE, "bad signature").await;
    };
    let generation = shared.next_gen.fetch_add(1, Relaxed);
    let (tx, mut rx) = mpsc::channel(shared.s.streams_per_host + 4);
    let replaced = {
        let mut hosts = shared.hosts.lock().unwrap();
        let entry = shared.entry(&mut hosts, &host_id);
        entry.control.replace((generation, tx)).map(|(_, old)| old.try_send(Ctl::Replaced))
    };
    let _host = Counted::new(&shared, |s| &s.hosts);
    let accepted = serde_json::to_string(&wire::Accepted { host: host_id.clone() }).expect("plain JSON");
    if ws.send(Message::text(accepted)).await.is_ok() {
        log!(
            "host {host_id} online{} (hosts {})",
            if replaced.is_some() { ", replacing its older socket" } else { "" },
            shared.stats.hosts.load(Relaxed)
        );
        let reason = control_loop(&shared, &mut ws, &mut rx).await;
        log!("host {host_id} gone: {reason} (hosts {})", shared.stats.hosts.load(Relaxed) - 1);
    }
    let mut hosts = shared.hosts.lock().unwrap();
    if let Some(e) = hosts.get_mut(&host_id)
        && e.control.as_ref().is_some_and(|(g, _)| *g == generation)
    {
        e.control = None;
    }
    shared.maybe_forget(&mut hosts, &host_id);
}

async fn control_loop(shared: &Arc<Shared>, ws: &mut Ws, rx: &mut mpsc::Receiver<Ctl>) -> &'static str {
    let silence = shared.s.control_silence();
    let mut shutdown = shared.shutdown.clone();
    let mut last = Instant::now();
    let _timer = Counted::new(shared, |s| &s.timers);
    let timer = tokio::time::sleep(silence);
    tokio::pin!(timer);
    loop {
        tokio::select! {
            msg = ws.next() => {
                last = Instant::now();
                match msg {
                    Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Text(_) | Message::Frame(_))) => {}
                    Some(Ok(Message::Binary(_))) => {
                        close(ws, code::BAD_REQUEST, "binary frame on a control socket").await;
                        return "binary frame";
                    }
                    Some(Ok(Message::Close(_))) => {
                        close(ws, 1000, "").await;
                        return "closed";
                    }
                    Some(Err(tungstenite::Error::Capacity(_))) => {
                        close(ws, code::FRAME_TOO_BIG, "frame too big").await;
                        return "frame too big";
                    }
                    Some(Err(_)) | None => return "connection lost",
                }
            }
            _ = &mut timer => {
                let deadline = last + silence;
                if Instant::now() >= deadline {
                    close(ws, code::MISSED_PINGS, "missed two pings").await;
                    return "missed two pings";
                }
                timer.as_mut().reset(deadline.into());
            }
            cmd = rx.recv() => match cmd {
                Some(Ctl::Open(id)) => {
                    let open = serde_json::to_string(&wire::Open { open: id }).expect("plain JSON");
                    if ws.send(Message::text(open)).await.is_err() {
                        return "connection lost";
                    }
                }
                Some(Ctl::Replaced) | None => {
                    close(ws, code::REPLACED, "replaced by a newer control socket").await;
                    return "replaced by a newer control socket";
                }
            },
            _ = shutdown.changed() => {
                close(ws, code::GOING_AWAY, "relay stopping").await;
                return "relay stopping";
            }
        }
    }
}

async fn host_stream(shared: Arc<Shared>, mut ws: Ws, id: String, counted: Counted) {
    let waiting =
        if wire::is_base32(&id, wire::STREAM_ID_LEN) { shared.pending.lock().unwrap().remove(&id) } else { None };
    match waiting {
        // The device's task owns both sockets from here, and the count of this connection with them.
        Some(p) => {
            if let Err((mut ws, _)) = p.tx.send((ws, counted)) {
                close(&mut ws, code::STREAM_GONE, "the device gave up").await;
            }
        }
        None => close(&mut ws, code::STREAM_GONE, "no such stream waiting").await,
    }
}

/// A device's place among its host's streams, given back when it ends.
struct Slot {
    shared: Arc<Shared>,
    host_id: String,
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut hosts = self.shared.hosts.lock().unwrap();
        if let Some(e) = hosts.get_mut(&self.host_id) {
            e.streams -= 1;
        }
        self.shared.maybe_forget(&mut hosts, &self.host_id);
    }
}

async fn device(shared: Arc<Shared>, mut ws: Ws, host_id: String, addr: IpAddr) {
    if !wire::is_base32(&host_id, wire::HOST_ID_LEN) {
        return close(&mut ws, code::BAD_REQUEST, "not a host id").await;
    }
    if !shared.address_take(addr) {
        log!("refused a device for {host_id}: 4429 too many from its address");
        return close(&mut ws, code::TOO_MANY_CONNECTS, "too many new connections from this address").await;
    }
    let opened = {
        let mut hosts = shared.hosts.lock().unwrap();
        let now = Instant::now();
        let s = &shared.s;
        match hosts.get_mut(&host_id) {
            Some(e) if e.control.is_some() => {
                if !e.connects.take(s.device_connects_per_minute, now) {
                    Err((code::TOO_MANY_CONNECTS, "too many new connections for this host"))
                } else if e.streams >= s.streams_per_host {
                    Err((code::TOO_MANY_STREAMS, "the host has as many streams as it may"))
                } else if e.meter.day_spent(now) {
                    Err((code::DAY_LIMIT, "the host has passed its bytes for the day"))
                } else {
                    let id = wire::new_stream_id();
                    let (tx, rx) = oneshot::channel();
                    let control = e.control.as_ref().map(|(_, c)| c.clone()).expect("checked");
                    if control.try_send(Ctl::Open(id.clone())).is_ok() {
                        e.streams += 1;
                        shared.pending.lock().unwrap().insert(id.clone(), Pending { tx });
                        Ok((id, rx, e.meter.clone()))
                    } else {
                        Err((code::HOST_NOT_THERE, "the host is not connected"))
                    }
                }
            }
            _ => Err((code::HOST_NOT_THERE, "the host is not connected")),
        }
    };
    let (stream_id, rx, meter) = match opened {
        Ok(o) => o,
        Err((c, reason)) => {
            log!("refused a device for {host_id}: {c} {reason}");
            return close(&mut ws, c, reason).await;
        }
    };
    let _slot = Slot { shared: shared.clone(), host_id: host_id.clone() };

    let joined = {
        let _waiting = Counted::new(&shared, |s| &s.waiting);
        let _timer = Counted::new(&shared, |s| &s.timers);
        let mut shutdown = shared.shutdown.clone();
        let mut rx = rx;
        let wait = tokio::time::sleep(shared.s.open_wait);
        tokio::pin!(wait);
        loop {
            tokio::select! {
                r = &mut rx => break r.ok(),
                _ = &mut wait => {
                    close(&mut ws, code::HOST_NO_ANSWER, "the host did not open the stream").await;
                    break None;
                }
                m = ws.next() => match m {
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                    Some(Ok(Message::Binary(_) | Message::Text(_))) => {
                        close(&mut ws, code::BAD_REQUEST, "a frame before joining").await;
                        break None;
                    }
                    _ => break None,
                },
                _ = shutdown.changed() => {
                    close(&mut ws, code::GOING_AWAY, "relay stopping").await;
                    break None;
                }
            }
        }
    };
    shared.pending.lock().unwrap().remove(&stream_id);
    let Some((host_ws, _host_counted)) = joined else {
        log!("stream for {host_id} not joined");
        return;
    };
    let started = Instant::now();
    let _stream = Counted::new(&shared, |s| &s.streams);
    let (up, down, reason) = splice(&shared, ws, host_ws, &meter).await;
    log!(
        "stream for {host_id} closed: {reason}, {up} bytes up, {down} bytes down, {:.1} s (streams {})",
        started.elapsed().as_secs_f64(),
        shared.stats.streams.load(Relaxed) - 1
    );
}

/// How one direction of a stream ended.
enum End {
    /// The sending side closed.
    Closed,
    /// The sending side went away without closing.
    Gone,
    /// The receiving side could not be written to.
    PeerGone,
    /// A frame over the size.
    TooBig,
    /// A text frame: streams carry only binary.
    Text,
    DaySpent,
}

/// Passes one direction's frames through, untouched and in order.
async fn pump(
    shared: &Shared,
    from: &mut SplitStream<Ws>,
    to: &mut SplitSink<Ws, Message>,
    meter: &Meter,
    last: &AtomicU64,
    base: Instant,
    count: &AtomicU64,
) -> End {
    loop {
        match from.next().await {
            Some(Ok(Message::Binary(b))) => {
                let now = Instant::now();
                last.store(now.duration_since(base).as_millis() as u64, Relaxed);
                match meter.take(b.len(), now) {
                    Err(_) => return End::DaySpent,
                    Ok(wait) if !wait.is_zero() => tokio::time::sleep(wait).await,
                    Ok(_) => {}
                }
                let n = b.len() as u64;
                if to.send(Message::Binary(b)).await.is_err() {
                    return End::PeerGone;
                }
                count.fetch_add(n, Relaxed);
                shared.stats.bytes.fetch_add(n, Relaxed);
            }
            Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {}
            Some(Ok(Message::Text(_))) => return End::Text,
            Some(Ok(Message::Close(_))) => return End::Closed,
            Some(Err(tungstenite::Error::Capacity(_))) => return End::TooBig,
            Some(Err(_)) | None => return End::Gone,
        }
    }
}

enum Done {
    /// One direction ended: true when it was the device's.
    Dir(bool, End),
    Idle,
    Stopping,
}

/// Joins a device and a host. Returns the bytes each way and why it ended.
async fn splice(shared: &Arc<Shared>, mut device: Ws, mut host: Ws, meter: &Meter) -> (u64, u64, &'static str) {
    let joined = Message::text(wire::JOINED);
    if host.send(joined.clone()).await.is_err() || device.send(joined).await.is_err() {
        close(&mut host, 1001, "the other side went away").await;
        close(&mut device, 1001, "the other side went away").await;
        return (0, 0, "lost before joining");
    }
    let (mut dev_tx, mut dev_rx) = device.split();
    let (mut host_tx, mut host_rx) = host.split();
    let (up, down) = (AtomicU64::new(0), AtomicU64::new(0));
    let base = Instant::now();
    let last = AtomicU64::new(0);
    let idle = shared.s.stream_idle;
    let mut shutdown = shared.shutdown.clone();
    let _timer = Counted::new(shared, |s| &s.timers);

    // One timer for the idle time: it wakes at the deadline, and sleeps again if bytes passed meanwhile.
    let idle_watch = async {
        loop {
            let deadline = base + Duration::from_millis(last.load(Relaxed)) + idle;
            if Instant::now() >= deadline {
                return;
            }
            tokio::time::sleep_until(deadline.into()).await;
        }
    };
    let done = tokio::select! {
        e = pump(shared, &mut dev_rx, &mut host_tx, meter, &last, base, &up) => Done::Dir(true, e),
        e = pump(shared, &mut host_rx, &mut dev_tx, meter, &last, base, &down) => Done::Dir(false, e),
        _ = idle_watch => Done::Idle,
        _ = shutdown.changed() => Done::Stopping,
    };
    let both = |code, reason| (code, reason, code, reason);
    let (by_device, end) = match done {
        Done::Dir(by_device, end) => (by_device, end),
        Done::Idle | Done::Stopping => {
            let (c, why, label) = if matches!(done, Done::Idle) {
                (code::IDLE, "no bytes for the idle time", "idle")
            } else {
                (code::GOING_AWAY, "relay stopping", "relay stopping")
            };
            close_sink(&mut dev_tx, c, why).await;
            close_sink(&mut host_tx, c, why).await;
            // A stopping relay does not wait.
            if matches!(done, Done::Idle) {
                tokio::join!(linger(shared, dev_tx, dev_rx), linger(shared, host_tx, host_rx));
            }
            return (up.into_inner(), down.into_inner(), label);
        }
    };
    // The codes for the side that ended it and for the other, and the log's words.
    let ((from_code, from_why, to_code, to_why), label) = match end {
        // A close is answered by the WebSocket itself; the other side hears a normal close.
        End::Closed => (both(1000, ""), if by_device { "device closed" } else { "host closed" }),
        End::Gone => {
            ((1001, "", 1001, "the other side went away"), if by_device { "device gone" } else { "host gone" })
        }
        End::PeerGone => {
            ((1001, "the other side went away", 1001, ""), if by_device { "host gone" } else { "device gone" })
        }
        End::TooBig => (
            (code::FRAME_TOO_BIG, "frame too big", code::FRAME_TOO_BIG, "the other side sent a frame too big"),
            "frame too big",
        ),
        End::Text => (
            (code::BAD_REQUEST, "text frame on a stream", code::BAD_REQUEST, "the other side sent a text frame"),
            "text frame",
        ),
        End::DaySpent => (both(code::DAY_LIMIT, "the host has passed its bytes for the day"), "day limit"),
    };
    let (from, to) = if by_device { (&mut dev_tx, &mut host_tx) } else { (&mut host_tx, &mut dev_tx) };
    close_sink(to, to_code, to_why).await;
    close_sink(from, from_code, from_why).await;
    tokio::join!(linger(shared, dev_tx, dev_rx), linger(shared, host_tx, host_rx));
    (up.into_inner(), down.into_inner(), label)
}

/// After its close frame, reads and drops what a side still sends until it closes too (at most 2 s), so the socket
/// is not let go with bytes unread. Such a socket is reset, and Windows then throws away what the other side had
/// not read yet, the close frame with its code among it.
async fn linger(shared: &Shared, tx: SplitSink<Ws, Message>, rx: SplitStream<Ws>) {
    use tokio::io::AsyncReadExt;
    let mut stopping = shared.shutdown.clone();
    if *stopping.borrow() {
        return;
    }
    let Ok(mut ws) = rx.reunite(tx) else { return };
    let io = ws.get_mut();
    let mut buf = [0u8; 8192];
    let drain = async {
        while let Ok(n) = io.read(&mut buf).await {
            if n == 0 {
                break;
            }
        }
    };
    tokio::select! {
        _ = tokio::time::timeout(Duration::from_secs(2), drain) => {}
        _ = stopping.changed() => {}
    }
}
