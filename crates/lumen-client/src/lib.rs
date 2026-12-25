//! What an app links to talk to a Lumen Next engine.
//!
//! [`Client::connect`] finds a running engine through `engine.json`, connects, says `hello`, calls
//! `sync` and returns the snapshot with a stream of typed [`ClientEvent`]s. Methods are typed
//! ([`Client::call`] with any [`Method`], plus a few named helpers). When the connection drops,
//! the client reads `engine.json` again (the engine may have restarted on another port),
//! reconnects, calls `sync` and opens again every thread that was open, and says so in the
//! stream. It keeps no UI state: only which threads are open, to open them again.
//!
//! An engine on another computer (docs/REMOTE.md) is reached the same way with [`Target::Remote`]: the addresses
//! from the pairing, tried in order, TLS trusted by the certificate's fingerprint, and `hello` with the device
//! token. [`Client::pair`] pairs first from a link. [`Client::start`] connects in the background and never fails:
//! a phone uses it with [`Client::set_paused`] and [`Client::retry_now`] to try only while it is in front.

#![forbid(unsafe_code)]

use std::{
    collections::{BTreeSet, HashMap},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use futures_util::{SinkExt, StreamExt};
pub use lumen_proto as proto;
use lumen_proto::*;
use serde_json::Value;
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::{client_async, tungstenite::Message};

/// The Preview pane's forwarder (docs/PREVIEW.md).
/// JOIN.md: a phone joining by one approval, and its member key.
pub mod join;
pub mod preview;
/// A phone's side of push (docs/PUSH.md).
pub mod push;
/// R20-PQ-IDS: ML-DSA-65 beside every Ed25519 key (docs/CRYPTO.md, "Identities").
pub mod pq;
/// What a device keeps of a computer while it is away (docs/REMOTE.md, round 9).
pub mod keep;
pub mod remote;
// r24-tailscale: which of a computer's routes to use (docs/TAILSCALE.md).
pub mod routes;
pub mod threads;
pub use lumen_proto::link::{BadLink, LinkRelay, PairLink};
pub use remote::Route;

/// What went wrong.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// No `engine.json`, or it could not be read.
    NoEngine(String),
    /// The engine could not be reached, or the connection broke.
    Connection(String),
    /// The engine answered with an error.
    Api { code: ErrorCode, message: String },
    /// The engine sent something this client cannot read.
    Protocol(String),
    /// The connection dropped before the answer came.
    Disconnected,
    /// The computer answered with a certificate other than the paired one: another computer is at that address.
    WrongCertificate,
    /// The engine refused this device's token: it was removed there.
    Refused,
    /// Not a pairing link.
    BadLink(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NoEngine(m) => write!(f, "no engine: {m}"),
            Error::Connection(m) => write!(f, "connection: {m}"),
            Error::Api { code, message } => write!(f, "{}: {message}", code.as_str()),
            Error::Protocol(m) => write!(f, "protocol: {m}"),
            Error::Disconnected => write!(f, "disconnected"),
            Error::WrongCertificate => write!(f, "the computer's certificate is not the paired one"),
            Error::Refused => write!(f, "the computer no longer knows this device"),
            Error::BadLink(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for Error {}

/// Something the app should know, in the order it happened. (Events are by far the most common, so
/// they are not boxed.)
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum ClientEvent {
    /// An engine event.
    Event { seq: u64, event: Event },
    /// The connection dropped; calls fail until [`ClientEvent::Reconnected`].
    Disconnected,
    /// Connected again: replace everything with this snapshot. Events after it follow.
    Reconnected(Box<Snapshot>),
    /// A thread that was open, opened again after a reconnect: replace its detail.
    Reopened(Box<ThreadDetail>),
    /// The answer to a call made with [`Client::call_in_order`], in its place among the events: after every event
    /// the engine sent before it, before every event it sent after it.
    Reply { tag: u64, reply: Result<Value, Error> },
    /// A try to connect failed; the next comes after a pause (or at [`Client::retry_now`]).
    Unreachable(Error),
    /// The engine refused this device's token (it was removed there). The client has stopped for good.
    Refused,
}

/// Which engine to reach.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Target {
    /// This computer's, found through `engine.json` in [`Options::home`].
    #[default]
    Local,
    /// One on another computer, over its remote listener.
    Remote(RemoteTarget),
}

/// What a device keeps after pairing, to connect again.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteTarget {
    /// `host:port`, most likely first.
    pub addresses: Vec<String>,
    /// SHA-256 of the computer's certificate.
    pub fingerprint: [u8; 32],
    /// The device token.
    pub token: String,
    /// The computer's relay and host id there (the link's `r=` and `h=`), when it has one: tried after the
    /// addresses. A pairing saved before relays has none.
    pub relay: Option<LinkRelay>,
    /// R20-PQ-IDS: this device's ML-DSA-65 key and the engine's it expects (CRYPTO.md, "Identities").
    pub pq: RemotePq,
}

/// R20-PQ-IDS: the post-quantum half of a pairing. Both are optional: a device paired before round 20 has neither
/// until its shell makes its key and the engine's first hello gives its own.
#[derive(Clone, Default)]
pub struct RemotePq {
    /// This device's key: it proves itself with it in `pair` and `hello`, beside its token.
    pub key: Option<Arc<pq::PqKey>>,
    /// SHA-256 of the engine's ML-DSA-65 public key (the link's `p=`, or learned on the first connection that
    /// brought one): from then on its `pair` and `hello` replies must prove it, or the connection is dropped as
    /// [`Error::WrongCertificate`].
    pub engine: Option<[u8; 32]>,
}

impl PartialEq for RemotePq {
    fn eq(&self, o: &Self) -> bool {
        self.engine == o.engine && self.key.as_ref().map(|k| k.public().to_vec()) == o.key.as_ref().map(|k| k.public().to_vec())
    }
}

impl std::fmt::Debug for RemotePq {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemotePq").field("key", &self.key.is_some()).field("engine", &self.engine.is_some()).finish()
    }
}

/// R20-PQ-IDS: this device's proof over the session's exported bytes.
fn device_proof(t: &RemotePq, exporter: &[u8; 32]) -> Option<PqProof> {
    let k = t.key.as_ref()?;
    Some(PqProof { key: k.public_b64(), sig: k.sign_b64(pq::CTX_REMOTE_DEVICE, exporter) })
}

/// R20-PQ-IDS: the engine's proof in a `pair` or `hello` reply. With a key expected, it must be that key's and good;
/// with none, a good one is learned (the session is the one the certificate's fingerprint and the code or token
/// already let in) and a bad one is refused; none at all is an engine before round 20.
fn engine_proof(expected: Option<[u8; 32]>, got: Option<&PqProof>, exporter: &[u8; 32]) -> Result<Option<[u8; 32]>, Error> {
    let good = got.and_then(|p| {
        let key = lumen_proto::link::b64url_decode(&p.key)?;
        pq::verify_b64(&p.key, pq::CTX_REMOTE_ENGINE, exporter, &p.sig).then(|| pq::fingerprint_of(&key))
    });
    match (expected, got, good) {
        (Some(want), _, Some(fp)) if fp == want => Ok(Some(fp)),
        (Some(_), _, _) => Err(Error::WrongCertificate),
        (None, Some(_), None) => Err(Error::WrongCertificate),
        (None, _, fp) => Ok(fp),
    }
}

/// What pairing gave.
#[derive(Debug, Clone, PartialEq)]
pub struct Paired {
    pub target: RemoteTarget,
    pub device_id: Id,
    pub machine_name: String,
}

/// CRYPTO.md "Links": where a device keeps its token, for a client that connects to a paired computer.
/// - `load` reads the token as kept now, before each try to connect: a connection held beside the app's (Stay
///   connected, a notice's key) takes a token the app's own connection was given meanwhile.
/// - `save`, on the app's own connection only, keeps a new token the computer gave inside a post-quantum session
///   (true once it is written to the device's storage); the client then says `device.tokenSaved`, and the old token
///   dies. Without `save` no new token is asked for.
#[derive(Clone, Default)]
pub struct Keeper {
    pub load: Option<Arc<dyn Fn() -> Option<String> + Send + std::marker::Sync>>,
    pub save: Option<Arc<dyn Fn(&str) -> bool + Send + std::marker::Sync>>,
}

impl std::fmt::Debug for Keeper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Keeper {{ load: {}, save: {} }}", self.load.is_some(), self.save.is_some())
    }
}

#[derive(Debug, Clone)]
pub struct Options {
    /// The engine's data folder; `None`: `LUMEN_COMMUNITY_HOME` or the platform's folder.
    pub home: Option<PathBuf>,
    pub client_name: String,
    pub client_version: String,
    /// Reconnect when the connection drops.
    pub reconnect: bool,
    /// Which engine.
    pub target: Target,
    /// The pause before the first try again, doubling up to `retry_most`.
    pub retry_first: Duration,
    pub retry_most: Duration,
    /// While connected through a relay: how often a ping goes to the engine, so the relay never closes the stream as
    /// idle (it does after 10 minutes without a byte), and how often the link's own addresses are tried again, to go
    /// back to the network when it can. Default 4 minutes.
    pub relay_keepalive: Duration,
    /// Where a device keeps its token (CRYPTO.md "Links"). Default: nowhere (the token in `target` only).
    pub keeper: Keeper,
    /// r24-tailscale (TAILSCALE.md): how a computer's addresses are tried: raced with a shared head start (fastest,
    /// the default), or each in the saved order.
    pub route_order: lumen_proto::RouteOrder,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            home: None,
            client_name: "lumen-client".into(),
            client_version: env!("CARGO_PKG_VERSION").into(),
            reconnect: true,
            target: Target::Local,
            retry_first: Duration::from_millis(200),
            retry_most: Duration::from_secs(5),
            relay_keepalive: Duration::from_secs(240),
            keeper: Keeper::default(),
            route_order: lumen_proto::RouteOrder::Fastest,
        }
    }
}

type Reply = Result<Value, Error>;

/// How a connection says who it is.
enum Auth {
    Hello,
    /// Pairing: the code, and what the device says about itself. Replaced by the token once paired.
    Pair {
        code: String,
        device: DeviceHello,
    },
}

struct Inner {
    opts: Options,
    /// The target as it is now: after pairing it holds the token, and the address that answered moves first.
    target: Mutex<Target>,
    auth: Mutex<Auth>,
    /// What pairing gave, for [`Client::pair`] to return.
    paired: Mutex<Option<(Id, String)>>,
    /// Told to try again now.
    kick: tokio::sync::Notify,
    /// While true, no try is made.
    paused: tokio::sync::watch::Sender<bool>,
    /// The reading task of the connection that is up, to cut it when it has gone quiet.
    reader: Mutex<Option<tokio::task::AbortHandle>>,
    next_id: AtomicU64,
    out: Mutex<Option<mpsc::UnboundedSender<Message>>>,
    pending: Mutex<HashMap<u64, oneshot::Sender<Reply>>>,
    /// Calls whose answers go into the event stream: request id -> the caller's tag.
    in_order: Mutex<HashMap<u64, u64>>,
    open: Mutex<BTreeSet<Id>>,
    events: mpsc::UnboundedSender<ClientEvent>,
    /// While a connection says hello and syncs, its events wait here.
    gate: Mutex<Option<Vec<ClientEvent>>>,
    closed: AtomicBool,
    /// Which way the connection that is up went.
    route: Mutex<Option<Route>>,
    /// Whether the connection that is up is post-quantum (CRYPTO.md "Links"); `None` for a local one (no TLS).
    pq: Mutex<Option<bool>>,
    /// The keepalive of a connection through the relay, while one is up.
    keepalive: Mutex<Option<tokio::task::AbortHandle>>,
    /// Told to try the link's own addresses now (the network changed, the app came to the front).
    probe: tokio::sync::Notify,
    checking: tokio::sync::Mutex<()>,
    /// The connection is being dropped to go back to the network: connect again at once, without the pause.
    switching: AtomicBool,
    /// PREVIEW.md: where the preview's WebSocket events go (`None` when the connection drops), when taken.
    preview_tap: Mutex<Option<mpsc::UnboundedSender<Option<Event>>>>,
}

/// A connection to an engine. Cheap to clone.
#[derive(Clone)]
pub struct Client {
    inner: Arc<Inner>,
}

/// Reads `engine.json` in `home` (or the default data folder).
pub fn engine_file(home: Option<&std::path::Path>) -> Result<EngineFile, Error> {
    let home = match home {
        Some(h) => h.to_path_buf(),
        None => data_dir().ok_or_else(|| Error::NoEngine("no data folder".into()))?,
    };
    let path = home.join("engine.json");
    let text = std::fs::read_to_string(&path).map_err(|e| Error::NoEngine(format!("{}: {e}", path.display())))?;
    serde_json::from_str(&text).map_err(|e| Error::NoEngine(format!("{}: {e}", path.display())))
}

fn new_inner(opts: Options, auth: Auth) -> (Arc<Inner>, mpsc::UnboundedReceiver<ClientEvent>) {
    let (events, rx) = mpsc::unbounded_channel();
    let inner = Arc::new(Inner {
        target: Mutex::new(opts.target.clone()),
        auth: Mutex::new(auth),
        paired: Mutex::new(None),
        kick: tokio::sync::Notify::new(),
        paused: tokio::sync::watch::channel(false).0,
        reader: Mutex::new(None),
        opts,
        next_id: AtomicU64::new(1),
        out: Mutex::new(None),
        pending: Mutex::new(HashMap::new()),
        in_order: Mutex::new(HashMap::new()),
        open: Mutex::new(BTreeSet::new()),
        events,
        gate: Mutex::new(None),
        closed: AtomicBool::new(false),
        route: Mutex::new(None),
        pq: Mutex::new(None),
        keepalive: Mutex::new(None),
        probe: tokio::sync::Notify::new(),
        checking: tokio::sync::Mutex::new(()),
        switching: AtomicBool::new(false),
        preview_tap: Mutex::new(None),
    });
    (inner, rx)
}

impl Client {
    /// Connects to the engine and syncs. Fails when the engine cannot be reached; reconnects after that.
    pub async fn connect(opts: Options) -> Result<(Client, Snapshot, mpsc::UnboundedReceiver<ClientEvent>), Error> {
        let (inner, rx) = new_inner(opts, Auth::Hello);
        let (reader, snapshot, _) = connect_once(&inner, false).await?;
        let client = Client { inner: inner.clone() };
        tokio::spawn(keep(inner, Some(reader)));
        Ok((client, snapshot, rx))
    }

    /// Connects in the background and keeps connected; never fails. Each connection, the first too, arrives as
    /// [`ClientEvent::Reconnected`] with its snapshot; each failed try as [`ClientEvent::Unreachable`]; a token the
    /// engine refuses as [`ClientEvent::Refused`], after which the client stops.
    pub fn start(opts: Options) -> (Client, mpsc::UnboundedReceiver<ClientEvent>) {
        let (inner, rx) = new_inner(opts, Auth::Hello);
        tokio::spawn(keep(inner.clone(), None));
        (Client { inner }, rx)
    }

    /// Pairs with an engine from a pairing link: tries its addresses in order (3 s each), trusts only the
    /// certificate with its fingerprint, sends `pair` with the code, then syncs. On success the client is
    /// connected and reconnects with the device token as any other; [`Paired`] is what to keep. `opts.target` is
    /// ignored. A wrong, used or expired code is [`Error::Api`] with `unauthorized`.
    pub async fn pair(
        link: &str,
        device: DeviceHello,
        opts: Options,
    ) -> Result<(Client, Paired, Snapshot, mpsc::UnboundedReceiver<ClientEvent>), Error> {
        let link = PairLink::parse(link).map_err(|e| Error::BadLink(e.to_string()))?;
        Self::pair_with(link, device, opts).await
    }

    /// [`Client::pair`] with a link already read.
    pub async fn pair_with(
        link: PairLink,
        device: DeviceHello,
        mut opts: Options,
    ) -> Result<(Client, Paired, Snapshot, mpsc::UnboundedReceiver<ClientEvent>), Error> {
        // R20-PQ-IDS: the device's key comes in `opts.target`, when its shell has one; the engine's from the link.
        let key = match &opts.target {
            Target::Remote(t) => t.pq.key.clone(),
            Target::Local => None,
        };
        opts.target = Target::Remote(RemoteTarget {
            addresses: link.addresses.clone(),
            fingerprint: link.fingerprint,
            token: String::new(),
            relay: link.relay.clone(),
            pq: RemotePq { key, engine: link.pq },
        });
        let (inner, rx) = new_inner(opts, Auth::Pair { code: link.code.clone(), device });
        let (reader, snapshot, _) = connect_once(&inner, false).await?;
        let Target::Remote(target) = inner.target.lock().unwrap().clone() else { unreachable!() };
        let (device_id, machine_name) = inner.paired.lock().unwrap().clone().expect("paired");
        let client = Client { inner: inner.clone() };
        tokio::spawn(keep(inner, Some(reader)));
        Ok((client, Paired { target, device_id, machine_name }, snapshot, rx))
    }

    /// Tries to connect now, skipping the pause (when the app comes to the front, or the network changed). Also
    /// ends a pause set by [`Client::set_paused`].
    pub fn retry_now(&self) {
        self.inner.paused.send_replace(false);
        self.inner.kick.notify_one();
        // Connected through the relay: the network may have come back.
        self.inner.probe.notify_one();
    }

    /// Which way the connection that is up went; `None` while not connected.
    pub fn route(&self) -> Option<Route> {
        if self.is_connected() { self.inner.route.lock().unwrap().clone() } else { None }
    }

    /// CRYPTO.md "Links": whether the connection that is up is post-quantum protected (its TLS agreed on the hybrid
    /// X25519MLKEM768). `None` when none is up, and for this computer's own engine (no TLS).
    pub fn pq(&self) -> Option<bool> {
        if self.is_connected() { *self.inner.pq.lock().unwrap() } else { None }
    }

    /// While paused, no try to connect is made (a phone's app in the background). A connection that is up stays.
    pub fn set_paused(&self, paused: bool) {
        self.inner.paused.send_replace(paused);
        if !paused {
            self.inner.kick.notify_one();
        }
    }

    /// JOIN.md: the computer's relay as it says now (it took Lumen's relay, or a New Relay Address): every later
    /// connection tries it. A local client ignores it.
    pub fn set_relay(&self, relay: Option<LinkRelay>) {
        if let Target::Remote(t) = &mut *self.inner.target.lock().unwrap() {
            t.relay = relay;
        }
    }

    /// The target as it is now (after pairing it holds the token).
    pub fn target(&self) -> Target {
        self.inner.target.lock().unwrap().clone()
    }

    /// A foreground network transition can leave an apparently live socket
    /// behind. Coalesce overlapping resume and connectivity callbacks. Never
    /// unpause here: the phone may have gone back to sleep during the ping.
    pub async fn network_changed(&self) {
        let Ok(_check) = self.inner.checking.try_lock() else { return };
        let active = || !*self.inner.paused.borrow() && !self.inner.closed.load(Ordering::SeqCst);
        if !active() {
            return;
        }
        if !self.is_connected() || !self.check(Duration::from_secs(3)).await {
            if active() {
                self.inner.kick.notify_one();
            }
        } else if active() && self.route() == Some(Route::Relay) {
            self.inner.probe.notify_one();
        }
    }

    /// Probe the authenticated socket on foreground. A normal hello queues
    /// behind other work and can falsely disconnect a healthy phone. The
    /// engine answers ping outside that queue, including during a long scan.
    pub async fn check(&self, limit: Duration) -> bool {
        if !self.is_connected() {
            return false;
        }
        let ask = call_raw(&self.inner, "engine.ping", serde_json::json!({}));
        match tokio::time::timeout(limit, ask).await {
            // Older engines can answer "no method". That is still a round trip.
            Ok(Ok(_) | Err(Error::Api { .. })) => true,
            Ok(Err(_)) => false, // the connection has already changed
            Err(_) => {
                self.drop_connection();
                false
            }
        }
    }

    /// Cuts the connection that is up without closing the client: what waits for an answer fails, and the client
    /// connects again.
    pub fn drop_connection(&self) {
        if let Some(out) = self.inner.out.lock().unwrap().take() {
            let _ = out.send(Message::Close(None));
        }
        if let Some(r) = self.inner.reader.lock().unwrap().take() {
            r.abort();
        }
        let waiting: Vec<_> = self.inner.pending.lock().unwrap().drain().map(|(_, tx)| tx).collect();
        for tx in waiting {
            let _ = tx.send(Err(Error::Disconnected));
        }
        let tags: Vec<u64> = self.inner.in_order.lock().unwrap().drain().map(|(_, t)| t).collect();
        for tag in tags {
            deliver(&self.inner, ClientEvent::Reply { tag, reply: Err(Error::Disconnected) });
        }
    }

    /// Calls a method.
    pub async fn call<M: Method>(&self, params: M::Params) -> Result<M::Reply, Error> {
        let v =
            call_raw(&self.inner, M::NAME, serde_json::to_value(params).map_err(|e| Error::Protocol(e.to_string()))?)
                .await?;
        serde_json::from_value(v).map_err(|e| Error::Protocol(format!("{}: {e}", M::NAME)))
    }

    /// Whether two handles are the same client.
    pub fn same(&self, other: &Client) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    /// PREVIEW.md: takes the preview's WebSocket events out of the event stream, for [`preview::Previews`]. `None`
    /// arrives when the connection drops.
    pub fn preview_events(&self) -> mpsc::UnboundedReceiver<Option<Event>> {
        let (tx, rx) = mpsc::unbounded_channel();
        *self.inner.preview_tap.lock().unwrap() = Some(tx);
        rx
    }

    /// Calls a method by name with untyped params (one this crate has no type for, such as `test.clock`).
    pub async fn call_value(&self, method: &str, params: Value) -> Result<Value, Error> {
        call_raw(&self.inner, method, params).await
    }

    /// Opens a thread: its detail, then its events. It is opened again after a reconnect.
    pub async fn open_thread(&self, id: &str) -> Result<ThreadDetail, Error> {
        self.inner.open.lock().unwrap().insert(id.to_string());
        let r = self.call::<ThreadOpen>(ThreadOpenParams { id: id.to_string(), limit: None }).await;
        if r.is_err() {
            self.inner.open.lock().unwrap().remove(id);
        }
        r
    }

    /// Stops a thread's events.
    pub async fn close_thread(&self, id: &str) -> Result<(), Error> {
        self.inner.open.lock().unwrap().remove(id);
        self.call::<ThreadClose>(IdParams { id: id.to_string() }).await.map(|_| ())
    }

    pub async fn create_thread(&self, p: ThreadCreateParams) -> Result<Id, Error> {
        Ok(self.call::<ThreadCreate>(p).await?.thread_id)
    }

    pub async fn send(&self, thread: &str, text: &str) -> Result<bool, Error> {
        Ok(self.call::<ThreadSend>(ThreadSendParams::new(thread, text)).await?.queued)
    }

    pub async fn stop(&self, thread: &str) -> Result<(), Error> {
        self.call::<ThreadStop>(IdParams { id: thread.into() }).await.map(|_| ())
    }

    pub async fn answer(&self, p: PendingAnswerParams) -> Result<(), Error> {
        self.call::<PendingAnswer>(p).await.map(|_| ())
    }

    /// Sends a call whose answer comes back in the event stream as [`ClientEvent::Reply`] with `tag`, in the order
    /// the engine sent it. For an app that carries frames to a UI and must keep a reply before the events it
    /// caused. `hello` is answered by the engine as an ordinary call (the client said hello with the token
    /// already). Fails at once when there is no connection.
    pub fn call_in_order(&self, tag: u64, method: &str, params: Value) -> Result<(), Error> {
        let id = self.inner.next_id.fetch_add(1, Ordering::SeqCst);
        let frame = serde_json::to_string(&RequestFrame { id, method: method.to_string(), params })
            .map_err(|e| Error::Protocol(e.to_string()))?;
        // Held while sending: a connection still saying hello and syncing takes no call (the engine wants hello
        // first, and the caller resyncs once it hears the connection is back).
        let gate = self.inner.gate.lock().unwrap();
        if gate.is_some() {
            return Err(Error::Disconnected);
        }
        let out = self.inner.out.lock().unwrap();
        let Some(out) = out.as_ref() else { return Err(Error::Disconnected) };
        self.inner.in_order.lock().unwrap().insert(id, tag);
        if out.send(Message::Text(frame.into())).is_err() {
            self.inner.in_order.lock().unwrap().remove(&id);
            return Err(Error::Disconnected);
        }
        drop(gate);
        Ok(())
    }

    /// Whether the client is connected now.
    pub fn is_connected(&self) -> bool {
        self.inner.out.lock().unwrap().is_some() && self.inner.gate.lock().unwrap().is_none()
    }

    /// The threads this client has open.
    pub fn open_threads(&self) -> Vec<Id> {
        self.inner.open.lock().unwrap().iter().cloned().collect()
    }

    /// Closes the connection for good.
    pub fn close(&self) {
        self.inner.closed.store(true, Ordering::SeqCst);
        // Release a reconnect task waiting in the background, including
        // clients replaced or forgotten while the phone was asleep.
        self.set_paused(false);
        if let Some(k) = self.inner.keepalive.lock().unwrap().take() {
            k.abort();
        }
        if let Some(out) = self.inner.out.lock().unwrap().take() {
            let _ = out.send(Message::Close(None));
        }
    }
}

async fn call_raw(inner: &Arc<Inner>, method: &str, params: Value) -> Reply {
    let id = inner.next_id.fetch_add(1, Ordering::SeqCst);
    let (tx, rx) = oneshot::channel();
    let frame =
        serde_json::to_string(&RequestFrame { id, method: method.to_string(), params }).expect("request serializes");
    {
        let out = inner.out.lock().unwrap();
        let Some(out) = out.as_ref() else { return Err(Error::Disconnected) };
        inner.pending.lock().unwrap().insert(id, tx);
        if out.send(Message::Text(frame.into())).is_err() {
            inner.pending.lock().unwrap().remove(&id);
            return Err(Error::Disconnected);
        }
    }
    // A cancelled probe or timed-out handshake must not leave a sender
    // retained until the next connection drops.
    struct Pending<'a>(&'a Inner, u64);
    impl Drop for Pending<'_> {
        fn drop(&mut self) {
            self.0.pending.lock().unwrap().remove(&self.1);
        }
    }
    let _pending = Pending(inner, id);
    rx.await.unwrap_or(Err(Error::Disconnected))
}

// The app cannot probe a half-open connection before the first sync. Give
// each initial reply its own deadline so keep() can try a fresh socket.
async fn startup_call(inner: &Arc<Inner>, method: &str, params: Value) -> Reply {
    tokio::time::timeout(Duration::from_secs(30), call_raw(inner, method, params))
        .await
        .map_err(|_| Error::Connection(format!("{method} did not answer during connection setup in 30 s")))?
}

fn deliver(inner: &Inner, ev: ClientEvent) {
    let mut gate = inner.gate.lock().unwrap();
    match gate.as_mut() {
        Some(buf) => buf.push(ev),
        None => {
            let _ = inner.events.send(ev);
        }
    }
}

fn run_socket(inner: &Arc<Inner>, ws: remote::Socket) -> tokio::task::JoinHandle<()> {
    let (mut sink, mut stream) = ws.split();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Message>();
    *inner.gate.lock().unwrap() = Some(Vec::new());
    *inner.out.lock().unwrap() = Some(out_tx);
    // A dropped connection must also drop a blocked writer and its queue.
    // Keep both halves in the same task so neither survives the other.
    let writer = async move {
        while let Some(m) = out_rx.recv().await {
            let close = matches!(m, Message::Close(_));
            match tokio::time::timeout(Duration::from_secs(60), sink.send(m)).await {
                Ok(Ok(())) if !close => {}
                _ => return,
            }
        }
    };
    {
        let inner = inner.clone();
        tokio::spawn(async move {
            tokio::pin!(writer);
            loop {
                let msg = tokio::select! {
                    _ = &mut writer => break,
                    msg = stream.next() => match msg { Some(m) => m, None => break },
                };
                let text = match msg {
                    Ok(Message::Text(t)) => t,
                    Ok(Message::Close(_)) | Err(_) => break,
                    Ok(_) => continue,
                };
                match ServerFrame::parse(&text) {
                    Ok(ServerFrame::Reply(r)) => {
                        let res = match (r.ok, r.err) {
                            (_, Some(e)) => Err(Error::Api { code: e.code, message: e.message }),
                            (Some(v), None) => Ok(v),
                            (None, None) => Ok(Value::Object(Default::default())),
                        };
                        let tag = inner.in_order.lock().unwrap().remove(&r.id);
                        if let Some(tag) = tag {
                            deliver(&inner, ClientEvent::Reply { tag, reply: res });
                        } else if let Some(tx) = inner.pending.lock().unwrap().remove(&r.id) {
                            let _ = tx.send(res);
                        }
                    }
                    Ok(ServerFrame::Event(f)) => {
                        let seq = f.seq;
                        if let Ok(event) = Event::try_from(f) {
                            let tapped = matches!(event, Event::PreviewWsMessage(_) | Event::PreviewWsClosed(_));
                            let tap = if tapped { inner.preview_tap.lock().unwrap().clone() } else { None };
                            match tap {
                                Some(tap) => {
                                    let _ = tap.send(Some(event));
                                }
                                None => deliver(&inner, ClientEvent::Event { seq, event }),
                            }
                        }
                    }
                    Err(_) => {}
                }
            }
            *inner.out.lock().unwrap() = None;
            let waiting: Vec<_> = inner.pending.lock().unwrap().drain().map(|(_, tx)| tx).collect();
            for tx in waiting {
                let _ = tx.send(Err(Error::Disconnected));
            }
            let tags: Vec<u64> = inner.in_order.lock().unwrap().drain().map(|(_, t)| t).collect();
            for tag in tags {
                deliver(&inner, ClientEvent::Reply { tag, reply: Err(Error::Disconnected) });
            }
        })
    }
}

/// One connection: reads `engine.json`, connects, says hello, syncs and (on a reconnect) opens
/// the open threads again. Returns the reader task, the snapshot and the reopened details.
async fn connect_once(
    inner: &Arc<Inner>,
    reopen: bool,
) -> Result<(tokio::task::JoinHandle<()>, Snapshot, Vec<ThreadDetail>), Error> {
    let target = inner.target.lock().unwrap().clone();
    let local = matches!(target, Target::Local);
    // R20-PQ-IDS: a remote engine's session's exported bytes, for both proofs.
    let mut exported: Option<[u8; 32]> = None;
    let (ws, token): (remote::Socket, String) = match target {
        Target::Local => {
            let file = engine_file(inner.opts.home.as_deref())?;
            let tcp = tokio::net::TcpStream::connect(("127.0.0.1", file.port))
                .await
                .map_err(|e| Error::Connection(e.to_string()))?;
            let _ = tcp.set_nodelay(true);
            let url = format!("ws://127.0.0.1:{}/v1", file.port);
            let boxed: Box<dyn remote::Io> = Box::new(tcp);
            let (ws, _) = tokio::time::timeout(Duration::from_secs(10), client_async(url, boxed))
                .await.map_err(|_| Error::Connection("local socket did not answer in 10 s".into()))?
                .map_err(|e| Error::Connection(e.to_string()))?;
            (ws, file.token)
        }
        Target::Remote(mut r) => {
            // CRYPTO.md "Links": the token as the device keeps it now: another connection may have been given a new one.
            if let Some(t) = inner.opts.keeper.load.as_ref().and_then(|load| load()).filter(|t| !t.is_empty()) {
                if let Target::Remote(kept) = &mut *inner.target.lock().unwrap() {
                    kept.token = t.clone();
                }
                r.token = t;
            }
            let (opened, i) = remote::open_in(&r.addresses, r.relay.as_ref(), r.fingerprint, inner.opts.route_order).await?;
            let ws = opened.ws;
            exported = Some(opened.exporter);
            *inner.pq.lock().unwrap() = Some(opened.pq);
            *inner.route.lock().unwrap() = Some(match i {
                Some(i) => Route::Direct(r.addresses[i].clone()),
                None => Route::Relay,
            });
            if let Some(i) = i.filter(|i| *i > 0)
                && let Target::Remote(t) = &mut *inner.target.lock().unwrap()
            {
                // The address that answered is tried first next time, among the network's own: a Tailscale route
                // that answered while away never goes before the network's, so at home the network wins the head
                // start again (r24-tailscale); the saved order is never changed.
                let kind = routes::kind_of(&t.addresses[i]);
                if inner.opts.route_order == lumen_proto::RouteOrder::Fastest
                    && t.addresses.first().is_some_and(|f| routes::kind_of(f) == kind)
                {
                    let a = t.addresses.remove(i);
                    t.addresses.insert(0, a);
                }
            }
            (ws, r.token)
        }
    };
    if local {
        *inner.route.lock().unwrap() = Some(Route::Local);
        *inner.pq.lock().unwrap() = None;
    }
    let remote_target = !matches!(&*inner.target.lock().unwrap(), Target::Local);
    let reader = run_socket(inner, ws);
    let handshake = async {
        let client = ClientInfo { name: inner.opts.client_name.clone(), version: inner.opts.client_version.clone() };
        let pq_now = match &*inner.target.lock().unwrap() {
            Target::Remote(t) => t.pq.clone(),
            Target::Local => RemotePq::default(),
        };
        let proof = exported.as_ref().and_then(|ex| device_proof(&pq_now, ex));
        let pairing = match &*inner.auth.lock().unwrap() {
            Auth::Pair { code, device } => Some(PairParams {
                code: code.clone(),
                device: device.clone(),
                client: client.clone(),
                pq: proof.clone(),
            }),
            Auth::Hello => None,
        };
        // R20-PQ-IDS: the engine's proof, checked (or learned) before anything else is said.
        let learn = |got: Option<&PqProof>| -> Result<(), Error> {
            let Some(ex) = exported.as_ref() else { return Ok(()) };
            let fp = engine_proof(pq_now.engine, got, ex)?;
            if let (Some(fp), Target::Remote(t)) = (fp, &mut *inner.target.lock().unwrap()) {
                t.pq.engine = Some(fp);
            }
            Ok(())
        };
        match pairing {
            Some(p) => {
                let reply: PairReply =
                    serde_json::from_value(startup_call(inner, Pair::NAME, serde_json::to_value(p).unwrap()).await?)
                        .map_err(|e| Error::Protocol(e.to_string()))?;
                learn(reply.pq.as_ref())?;
                if let Target::Remote(t) = &mut *inner.target.lock().unwrap() {
                    t.token = reply.token.clone();
                }
                *inner.auth.lock().unwrap() = Auth::Hello;
                *inner.paired.lock().unwrap() = Some((reply.device_id, reply.machine_name));
            }
            None => {
                let rotate = remote_target && inner.opts.keeper.save.is_some();
                let hello = HelloParams { token, client, pq: proof, rotate };
                match startup_call(inner, Hello::NAME, serde_json::to_value(hello).unwrap()).await {
                    Ok(v) => {
                        // R20-PQ-IDS: the engine proves its key first; only then is a new token taken (CRYPTO.md "Links").
                        let got: Option<PqProof> =
                            v.get("pq").cloned().and_then(|p| serde_json::from_value(p).ok());
                        learn(got.as_ref())?;
                        let new = serde_json::from_value::<HelloReply>(v).ok().and_then(|r| r.new_token);
                        if let (Some(new), Some(save)) = (new, inner.opts.keeper.save.as_ref()) {
                            take_token(inner, save, new).await;
                        }
                    }
                    // A device whose token the engine refuses was removed there.
                    Err(Error::Api { code: ErrorCode::Unauthorized, .. }) if remote_target => {
                        return Err(Error::Refused);
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        let snap: Snapshot = serde_json::from_value(startup_call(inner, Sync::NAME, serde_json::json!({})).await?)
            .map_err(|e| Error::Protocol(e.to_string()))?;
        let mut details: Vec<ThreadDetail> = Vec::new();
        if reopen {
            let ids: Vec<Id> = inner.open.lock().unwrap().iter().cloned().collect();
            for id in ids {
                match startup_call(inner, ThreadOpen::NAME, serde_json::json!({ "id": id })).await {
                    Ok(v) => details.push(serde_json::from_value(v).map_err(|e| Error::Protocol(e.to_string()))?),
                    Err(Error::Api { code: ErrorCode::NotFound, .. }) => {
                        inner.open.lock().unwrap().remove(&id);
                    }
                    Err(e) => return Err(e),
                }
            }
        }
        Ok::<_, Error>((snap, details))
    };
    *inner.reader.lock().unwrap() = Some(reader.abort_handle());
    match handshake.await {
        Ok((snap, details)) => {
            if *inner.route.lock().unwrap() == Some(Route::Relay) {
                let k = tokio::spawn(relay_keepalive(inner.clone()));
                // r24-tailscale: a direct route that missed the head start may answer a moment later: look again at
                // once (the keepalive's first round), rather than at the first ping.
                inner.probe.notify_one();
                if let Some(old) = inner.keepalive.lock().unwrap().replace(k.abort_handle()) {
                    old.abort();
                }
            }
            // Release the gate: first what replaces the state, then the events after it.
            let mut gate = inner.gate.lock().unwrap();
            let held = gate.take().unwrap_or_default();
            if reopen {
                let _ = inner.events.send(ClientEvent::Reconnected(Box::new(snap.clone())));
                for d in &details {
                    let _ = inner.events.send(ClientEvent::Reopened(Box::new(d.clone())));
                }
            }
            for ev in held {
                let _ = inner.events.send(ev);
            }
            drop(gate);
            Ok((reader, snap, details))
        }
        Err(e) => {
            inner.gate.lock().unwrap().take();
            if let Some(out) = inner.out.lock().unwrap().take() {
                let _ = out.send(Message::Close(None));
            }
            reader.abort();
            // The previous reader must finish before a new socket replaces out.
            let _ = reader.await;
            Err(e)
        }
    }
}

/// CRYPTO.md "Links": the computer gave a new token inside a post-quantum session. It is kept first (the old one still
/// works until the computer hears it was), then `device.tokenSaved` says so and the old one dies. A token that could
/// not be kept is not confirmed: the computer gives another at the next hello.
async fn take_token(inner: &Arc<Inner>, save: &Arc<dyn Fn(&str) -> bool + Send + std::marker::Sync>, new: String) {
    if !save(&new) {
        return;
    }
    if let Target::Remote(t) = &mut *inner.target.lock().unwrap() {
        t.token = new;
    }
    let _ = startup_call(inner, DeviceTokenSaved::NAME, serde_json::json!({})).await;
}

/// While connected through the relay: a ping to the engine every `relay_keepalive`, so the relay does not close a
/// quiet stream as idle, and each time (and when told, at [`Client::retry_now`]) the link's own addresses are tried;
/// when one answers with the right certificate, the relay's connection is let go and the client connects again at
/// once, the network first. No ping while paused (an app in the background). Its one timer lives only as long as
/// the connection through the relay.
async fn relay_keepalive(inner: Arc<Inner>) {
    let every = inner.opts.relay_keepalive.max(Duration::from_millis(50));
    // false: the connection is gone.
    let ping = || {
        if *inner.paused.borrow() {
            return true;
        }
        let out = inner.out.lock().unwrap().clone();
        out.is_some_and(|out| out.send(Message::Ping(Vec::new().into())).is_ok())
    };
    loop {
        tokio::select! {
            _ = tokio::time::sleep(every) => {
                if *inner.paused.borrow() {
                    continue;
                }
                if !ping() {
                    return;
                }
            }
            _ = inner.probe.notified() => {}
        }
        if *inner.paused.borrow() {
            continue;
        }
        let (addresses, fingerprint) = match &*inner.target.lock().unwrap() {
            Target::Remote(r) => (r.addresses.clone(), r.fingerprint),
            Target::Local => return,
        };
        if addresses.is_empty() {
            continue;
        }
        // The pings go on while the addresses are tried: a try can take a while (on Windows a refused connection
        // is tried again for about 2 s), longer than the relay may let the stream be quiet.
        let probe = remote::direct_answers(&addresses, fingerprint);
        tokio::pin!(probe);
        let answered = loop {
            tokio::select! {
                a = &mut probe => break a,
                _ = tokio::time::sleep(every) => {
                    if !ping() {
                        return;
                    }
                }
            }
        };
        if answered && !*inner.paused.borrow() {
            inner.switching.store(true, Ordering::SeqCst);
            Client { inner: inner.clone() }.drop_connection();
            return;
        }
    }
}

/// Waits for the connection to drop, then reconnects with a growing pause (`retry_first` doubling to `retry_most`),
/// never while paused, at once when kicked. With no reader (from [`Client::start`]) it connects first.
async fn keep(inner: Arc<Inner>, mut reader: Option<tokio::task::JoinHandle<()>>) {
    let mut paused = inner.paused.subscribe();
    let mut pause = inner.opts.retry_first;
    loop {
        let mut first = true;
        if let Some(r) = reader.take() {
            let connected = tokio::time::Instant::now();
            let _ = r.await;
            if let Some(k) = inner.keepalive.lock().unwrap().take() {
                k.abort();
            }
            if inner.closed.load(Ordering::SeqCst) {
                return;
            }
            let _ = inner.events.send(ClientEvent::Disconnected);
            if let Some(tap) = inner.preview_tap.lock().unwrap().as_ref() {
                let _ = tap.send(None);
            }
            if !inner.opts.reconnect {
                return;
            }
            // Dropped to go back to the network: connect again at once.
            first = inner.switching.swap(false, Ordering::SeqCst);
            // A handshake followed immediately by a failed re-open isn't
            // recovery. Keep backing off until the connection actually lasts.
            if first || connected.elapsed() >= Duration::from_secs(10) {
                pause = inner.opts.retry_first;
            }
        }
        loop {
            if !first {
                tokio::select! {
                    _ = tokio::time::sleep(pause) => {
                        pause = (pause * 2).min(inner.opts.retry_most);
                    }
                    _ = inner.kick.notified() => { pause = inner.opts.retry_first; }
                }
            }
            first = false;
            // Never while paused: wait to be let go (a kick lets go too).
            let _ = paused.wait_for(|p| !*p).await;
            if inner.closed.load(Ordering::SeqCst) || inner.events.is_closed() {
                return;
            }
            match connect_once(&inner, true).await {
                Ok((r, _, _)) => {
                    reader = Some(r);
                    break;
                }
                Err(Error::Refused) => {
                    inner.closed.store(true, Ordering::SeqCst);
                    let _ = inner.events.send(ClientEvent::Refused);
                    return;
                }
                Err(e) => {
                    let _ = inner.events.send(ClientEvent::Unreachable(e));
                }
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn silent_setup_replies_time_out_without_replaying_or_leaking_pending_calls() {
    let (inner, _events) = new_inner(Options::default(), Auth::Hello);
    let (tx, mut sent) = mpsc::unbounded_channel();
    *inner.out.lock().unwrap() = Some(tx);
    for method in [Hello::NAME, Sync::NAME, ThreadOpen::NAME] {
        let result = startup_call(&inner, method, serde_json::json!({})).await;
        assert!(matches!(result, Err(Error::Connection(m)) if m.contains(method)));
        assert!(inner.pending.lock().unwrap().is_empty());
        assert!(sent.try_recv().is_ok());
        assert!(sent.try_recv().is_err());
    }
}

#[tokio::test]
async fn cutting_a_stalled_socket_discards_unwritten_requests() {
    use tokio::io::AsyncReadExt;
    use tokio_tungstenite::tungstenite::protocol::Role;

    let (inner, _events) = new_inner(Options::default(), Auth::Hello);
    let (io, mut peer) = tokio::io::duplex(16);
    let ws = remote::Socket::from_raw_socket(Box::new(io), Role::Client, None).await;
    let reader = run_socket(&inner, ws);
    *inner.reader.lock().unwrap() = Some(reader.abort_handle());
    let out = inner.out.lock().unwrap().clone().unwrap();
    out.send(Message::Text("x".repeat(1024).into())).unwrap();
    out.send(Message::Text("queued".into())).unwrap();
    drop(out);
    // A partial frame has left the client. No room for the rest until the peer resumes.
    tokio::time::timeout(Duration::from_secs(2), peer.read_u8()).await.unwrap().unwrap();
    Client { inner }.drop_connection();
    let _ = reader.await;
    let mut rest = Vec::new();
    tokio::time::timeout(Duration::from_secs(2), peer.read_to_end(&mut rest)).await.unwrap().unwrap();
    assert!(rest.len() <= 16, "old writer sent {} bytes after disconnect", rest.len());
}

#[tokio::test(start_paused = true)]
async fn overlapping_network_callbacks_share_one_ping_and_never_wake_a_sleeping_phone() {
    let (inner, _events) = new_inner(Options::default(), Auth::Hello);
    let (out, mut rx) = mpsc::unbounded_channel();
    *inner.out.lock().unwrap() = Some(out);
    *inner.gate.lock().unwrap() = None;
    let phone = Client { inner };
    let first = phone.clone();
    let check = tokio::spawn(async move { first.network_changed().await });
    assert!(matches!(rx.recv().await, Some(Message::Text(_))));
    phone.network_changed().await;
    assert!(rx.try_recv().is_err());
    phone.set_paused(true);
    tokio::time::advance(Duration::from_secs(4)).await;
    check.await.unwrap();
    assert!(*phone.inner.paused.borrow());
    assert!(!phone.is_connected());
    assert!(matches!(rx.recv().await, Some(Message::Close(_))));
}

#[tokio::test]
async fn forgetting_a_paused_client_releases_the_reconnect_task() {
    let (inner, _events) = new_inner(Options::default(), Auth::Hello);
    let phone = Client { inner };
    phone.set_paused(true);
    let task = tokio::spawn(keep(phone.inner.clone(), None));
    tokio::task::yield_now().await;
    phone.close();
    tokio::time::timeout(Duration::from_secs(1), task).await.unwrap().unwrap();
}
