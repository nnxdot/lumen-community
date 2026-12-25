//! One held connection between two computers of the set (SET.md, "How computers reach each other").
//!
//! - **Where.** TLS 1.3 to the other's remote listener at `wss://…/v1/link`: its addresses first (3 s each), then its
//!   relay (`lumen_relay_link::dial` to its host id). The same listener and relay stream that devices use.
//! - **Who.** Both sides sign `"lumen-set-hello-v1\n" + 32 bytes the TLS session exports + role` with their member
//!   keys. A certificate is checked by nothing else: a connection whose two ends are not the same TLS session (anything
//!   in the middle, the relay included) cannot be signed for, so the link is end to end between the two engines' keys.
//! - **One a pair.** Both computers try; when two links come up at once the one dialled by the smaller member id stays.
//! - **Frames.** The engine's own frames both ways: requests (`{"id","method","params"}`), replies and events, plus
//!   `{"t":"set"}` (statements) and `{"t":"reach"}`. A link's requests are its computer's own and are never passed on.
//! - **Timers.** While up: a ping every 4 minutes from the side that dialled (under the relay's 10-minute idle limit),
//!   and each side closes a link it has heard nothing on for two pings and a half. While down: the pause before trying
//!   again, 1 s doubling to 60 s with a fifth of jitter. Nothing else; no polling.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering},
    },
    time::Duration,
};

use futures_util::{SinkExt, StreamExt};
use lumen_proto::{link::PairLink, *};
use serde_json::Value;
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::{Notify, mpsc, oneshot},
};
use tokio_rustls::{
    TlsConnector,
    rustls::{
        self, ClientConfig, DigitallySignedStruct, SignatureScheme,
        client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
        crypto::WebPkiSupportedAlgorithms,
        pki_types::{CertificateDer, ServerName, UnixTime},
    },
};
use tokio_tungstenite::{
    WebSocketStream, client_async_with_config,
    tungstenite::{Message, Utf8Bytes, protocol::WebSocketConfig},
};

use super::{LinkState, Waiting, door, list, unavailable};
use crate::engine::{ApiError, ApiResult, Engine, State};

pub const LINK_PATH: &str = "/v1/link";
/// A link's own method: the computer's own lists.
pub const LINK_SYNC: &str = "link.sync";
/// R19-TICKET: a link's own method: a ticket for Lumen's relay, fetched by a signed-in computer for one that isn't.
pub const LINK_RELAY_TICKET: &str = "link.relayTicket";
const HELLO_CONTEXT: &[u8] = b"lumen-set-hello-v1\n";
const EXPORTER_LABEL: &[u8] = b"lumen-set-v1";
/// Each address gets this long to answer, then this long for TLS, the WebSocket and the hello.
const ADDRESS_TIME: Duration = Duration::from_secs(3);
const HANDSHAKE_TIME: Duration = Duration::from_secs(10);
/// Calls passed on: most answer at once; git and the like may take minutes.
const CALL_TIME: Duration = Duration::from_secs(60);
const LONG_CALL_TIME: Duration = Duration::from_secs(600);
/// Calls waiting on one link at once.
const CALLS_MAX: usize = 1024;

static PING_MS: AtomicU64 = AtomicU64::new(240_000);
static FIRST_MS: AtomicU64 = AtomicU64::new(1_000);
static MOST_MS: AtomicU64 = AtomicU64::new(60_000);

/// For tests: this process dials links as an older build did, with classic key exchange only (CRYPTO.md "Links").
static TEST_CLASSIC: AtomicBool = AtomicBool::new(false);

#[doc(hidden)]
pub fn set_test_classic(on: bool) {
    TEST_CLASSIC.store(on, Ordering::SeqCst);
}

/// For tests: the ping and the pauses before trying again, in milliseconds (the whole process).
pub fn set_test_timing(ping_ms: u64, first_ms: u64, most_ms: u64) {
    PING_MS.store(ping_ms, Ordering::SeqCst);
    FIRST_MS.store(first_ms, Ordering::SeqCst);
    MOST_MS.store(most_ms, Ordering::SeqCst);
}

fn ms(a: &AtomicU64) -> Duration {
    Duration::from_millis(a.load(Ordering::SeqCst))
}

/// A link that is up.
pub(crate) struct LinkRt {
    pub id: u64,
    pub conn: u64,
    /// The member id of the computer that dialled.
    pub dialer: Id,
    pub relay: bool,
    pub calls: Arc<Calls>,
    /// CRYPTO.md "Links": its TLS agreed on the post-quantum hybrid.
    pub pq: bool,
    /// r24-tailscale: the route a link this computer dialled came up on.
    pub route: Option<RouteInUse>,
}

/// The task that keeps trying another computer while there is no link to it.
pub(crate) struct Dialer {
    pub task: tokio::task::AbortHandle,
    pub kick: Arc<Notify>,
    pub down: Arc<Notify>,
}

#[derive(Default)]
pub(crate) struct Calls {
    next: AtomicU64,
    pending: Mutex<HashMap<u64, PendingCall>>,
}

struct PendingCall {
    initial_sync: bool,
    tx: oneshot::Sender<ApiResult<Value>>,
}

impl Calls {
    fn fail_all(&self, why: &str) {
        let waiting: Vec<_> = self.pending.lock().unwrap_or_else(|p| p.into_inner()).drain().map(|(_, call)| call.tx).collect();
        for t in waiting {
            let _ = t.send(Err(unavailable(why.to_string())));
        }
    }
}

/// The 32 bytes this TLS session exports for the set's hello.
pub(crate) fn exporter<D>(c: &rustls::ConnectionCommon<D>) -> Option<[u8; 32]> {
    c.export_keying_material([0u8; 32], EXPORTER_LABEL, None).ok()
}

fn hello_bytes(exporter: &[u8; 32], role: &str) -> Vec<u8> {
    let mut m = HELLO_CONTEXT.to_vec();
    m.extend_from_slice(exporter);
    m.extend_from_slice(role.as_bytes());
    m
}

/// R20-PQ-IDS: a hello's ML-DSA-65 signature, base64url, under `lumen-set-hello-pq-v1` over the same 32 exported
/// bytes and role as the Ed25519 one (without its context line, which the ML-DSA context replaces).
fn pq_hello(st: &State, exporter: &[u8; 32], role: &str) -> Option<String> {
    let k = st.set.pq.as_ref()?;
    let mut m = exporter.to_vec();
    m.extend_from_slice(role.as_bytes());
    Some(k.sign_b64(lumen_client::pq::CTX_SET_HELLO, &m))
}

/// R20-PQ-IDS: whether `v`'s `pq` is the hello the list needs from `who`: required when the list gives it a key,
/// refused when the list gives it two; not looked at when it has none (an engine before round 20, or one whose key
/// file is held).
fn pq_hello_ok(
    st: &State,
    view: &list::View,
    who: &str,
    v: &Value,
    exporter: &[u8; 32],
    role: &str,
) -> Result<(), String> {
    if st.set.before_pq {
        return Ok(());
    }
    pq_hello_check(view, who, v, exporter, role)
}

fn pq_hello_check(view: &list::View, who: &str, v: &Value, exporter: &[u8; 32], role: &str) -> Result<(), String> {
    match view.pq_of(who) {
        list::PqOf::None => Ok(()),
        list::PqOf::Conflict => Err("the set holds two post-quantum keys for it".into()),
        list::PqOf::Key(k) => {
            let sig = v.get("pq").and_then(Value::as_str).unwrap_or_default();
            let mut m = exporter.to_vec();
            m.extend_from_slice(role.as_bytes());
            if lumen_client::pq::verify_b64(&k, lumen_client::pq::CTX_SET_HELLO, &m, sig) {
                Ok(())
            } else {
                Err("its post-quantum proof was missing or wrong".into())
            }
        }
    }
}

fn ws_config() -> WebSocketConfig {
    // R20-PQ-IDS: 16 MB (4 before): every statement carries a 3,309-byte ML-DSA signature now, and a hello carries the
    // whole list. An engine before round 20 still takes 4 MB: about 800 such statements, far past any set so far.
    let mut c = WebSocketConfig::default();
    c.max_message_size = Some(16 << 20);
    c.max_frame_size = Some(16 << 20);
    c
}

/// Takes any certificate, or only the one with `pin`'s fingerprint (a join, where the link carries it); the
/// handshake's own signature is always checked, so the session's exported bytes are this server's.
#[derive(Debug)]
struct Cert {
    pin: Option<[u8; 32]>,
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for Cert {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _i: &[CertificateDer<'_>],
        _n: &ServerName<'_>,
        _o: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        match self.pin {
            Some(f) if crate::remote::sha256(end_entity.as_ref()) != f => {
                Err(rustls::Error::InvalidCertificate(rustls::CertificateError::ApplicationVerificationFailure))
            }
            _ => Ok(ServerCertVerified::assertion()),
        }
    }
    fn verify_tls12_signature(
        &self,
        _m: &[u8],
        _c: &CertificateDer<'_>,
        _d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.2 is not offered".into()))
    }
    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(m, c, d, &self.algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

fn connector(pin: Option<[u8; 32]>) -> Result<TlsConnector, String> {
    let provider =
        if TEST_CLASSIC.load(Ordering::SeqCst) { lumen_tls::classic_provider() } else { lumen_tls::provider() };
    let algorithms = provider.signature_verification_algorithms;
    let config = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Cert { pin, algorithms }))
        .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(config)))
}

type Ws<S> = WebSocketStream<tokio_rustls::client::TlsStream<S>>;

/// TLS and the WebSocket over a stream already open to the other computer's listener (directly or through a relay).
async fn open_over<S>(stream: S, pin: Option<[u8; 32]>) -> Result<(Ws<S>, [u8; 32], bool), String>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let tls =
        connector(pin)?.connect(ServerName::try_from("lumen-next").expect("a name"), stream).await.map_err(|e| {
            if e.to_string().contains("ApplicationVerificationFailure") {
                "another computer answered there (its certificate is not the one in the link)".to_string()
            } else {
                format!("TLS: {e}")
            }
        })?;
    let ex = exporter(tls.get_ref().1).ok_or("TLS gave no session bytes")?;
    // CRYPTO.md "Links": whether this link's key exchange was the post-quantum hybrid.
    let pq = lumen_tls::is_pq(tls.get_ref().1);
    lumen_tls::note("a link to another computer", tls.get_ref().1);
    let (ws, _) = client_async_with_config("wss://lumen-next/v1/link", tls, Some(ws_config()))
        .await
        .map_err(|e| format!("the link: {e}"))?;
    Ok((ws, ex, pq))
}

async fn send_json<S>(ws: &mut WebSocketStream<S>, v: &Value) -> Result<(), String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    ws.send(Message::Text(Utf8Bytes::from(v.to_string()))).await.map_err(|e| e.to_string())
}

async fn read_json<S>(ws: &mut WebSocketStream<S>) -> Result<Value, String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    loop {
        match tokio::time::timeout(HANDSHAKE_TIME, ws.next()).await {
            Err(_) => return Err("it did not answer in time".into()),
            Ok(None) => return Err("it closed the connection".into()),
            Ok(Some(Err(e))) => return Err(e.to_string()),
            Ok(Some(Ok(Message::Text(t)))) => return serde_json::from_str(&t).map_err(|e| e.to_string()),
            Ok(Some(Ok(Message::Close(c)))) => {
                return Err(c
                    .map(|c| c.reason.to_string())
                    .filter(|r| !r.is_empty())
                    .unwrap_or("it closed the link".into()));
            }
            Ok(Some(Ok(_))) => continue,
        }
    }
}

/// The next text frame, with no limit of its own (the caller sets one).
async fn read_json_long<S>(ws: &mut WebSocketStream<S>) -> Result<Value, String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    loop {
        match ws.next().await {
            None => return Err("it closed the connection".into()),
            Some(Err(e)) => return Err(e.to_string()),
            Some(Ok(Message::Text(t))) => return serde_json::from_str(&t).map_err(|e| e.to_string()),
            Some(Ok(Message::Close(c))) => {
                return Err(c
                    .map(|c| c.reason.to_string())
                    .filter(|r| !r.is_empty())
                    .unwrap_or("it closed the link".into()));
            }
            Some(Ok(_)) => continue,
        }
    }
}

fn b64(sig: &[u8]) -> String {
    lumen_proto::link::b64url_encode(sig)
}

/// This computer's own reach: where its listener is, its relay, its certificate's fingerprint.
pub(crate) fn my_reach(engine: &Engine, st: &State) -> Reach {
    let addresses = match (&st.set.test_addresses, st.remote.port) {
        (Some(a), _) => a.clone(),
        (None, _) if !st.remote.enabled => vec![],
        // A listener on loopback alone is reached there only.
        (None, Some(port)) if engine.remote_bind.is_loopback() => {
            vec![std::net::SocketAddr::new(engine.remote_bind, port).to_string()]
        }
        (None, _) => st.remote.addresses.clone(),
    };
    Reach {
        addresses,
        relay: st.link_relay().map(|r| ReachRelay { address: r.address, host_id: r.host_id }),
        fingerprint: engine.remote_fingerprint().unwrap_or_default(),
        at: engine.clock.now(),
    }
}

fn reach_map(engine: &Engine, st: &State) -> Value {
    let mut m = serde_json::Map::new();
    for (k, r) in &st.set.reach {
        if st.set.is_member(k) {
            m.insert(k.clone(), serde_json::to_value(r).expect("serializes"));
        }
    }
    m.insert(st.set.me.clone(), serde_json::to_value(my_reach(engine, st)).expect("serializes"));
    Value::Object(m)
}

/// Reach heard from another computer (`from`): the newest of each is kept (never about this one). What a computer
/// says of itself over its own link comes in the order it said it, so a change it said within the same millisecond
/// as the one before is still taken.
fn take_reach(engine: &Engine, st: &mut State, v: Option<&Value>, from: &str) -> bool {
    let Some(Value::Object(m)) = v else { return false };
    let mut changed = false;
    for (k, r) in m {
        if *k == st.set.me || !st.set.is_member(k) {
            continue;
        }
        let Ok(r) = serde_json::from_value::<Reach>(r.clone()) else { continue };
        let newer = |old: &Reach| old.at < r.at || (k == from && old.at == r.at && *old != r);
        if st.set.reach.get(k).is_none_or(newer) {
            st.set.reach.insert(k.clone(), r);
            changed = true;
            if let Some(d) = st.set.dialers.get(k) {
                d.kick.notify_one();
            }
        }
    }
    if changed {
        engine.set_save(st);
    }
    changed
}

fn statements_of(v: &Value) -> Vec<Statement> {
    v.get("statements").and_then(|s| serde_json::from_value(s.clone()).ok()).unwrap_or_default()
}

/// How another computer of the set stands now.
pub(crate) fn state_of(st: &State, id: &str) -> LinkState {
    if id == st.set.me {
        return LinkState::This;
    }
    if let Some(l) = st.set.links.get(id) {
        return if l.relay { LinkState::Relay } else { LinkState::Direct };
    }
    match st.set.waiting.get(id) {
        Some(Waiting::Unreachable { since, why }) => LinkState::Unreachable { since: *since, why: why.clone() },
        _ => LinkState::Connecting,
    }
}

/// Sends statements on to every link but the one they came from.
pub(crate) fn spread(st: &mut State, statements: &[Statement], from: Option<&str>) {
    let frame = Utf8Bytes::from(serde_json::json!({ "t": "set", "statements": statements }).to_string());
    let conns: Vec<u64> = st.set.links.iter().filter(|(p, _)| Some(p.as_str()) != from).map(|(_, l)| l.conn).collect();
    for c in conns {
        st.push_to(c, frame.clone());
    }
}

/// A computer left the set: its link closes and nothing tries it again.
pub(crate) fn forget_peer(st: &mut State, id: &str) {
    if let Some(d) = st.set.dialers.remove(id) {
        d.task.abort();
    }
    if let Some(l) = st.set.links.remove(id) {
        st.set.peer_conns.remove(&l.conn);
        st.drop_conn(l.conn);
        l.calls.fail_all("that computer left the set");
    }
    st.set.waiting.remove(id);
}

/// A request to another computer, its answer not waited for (a reply to an id nobody waits for is dropped).
pub(crate) fn tell(st: &mut State, peer: &str, method: &str, params: Value) {
    let Some(l) = st.set.links.get(peer) else { return };
    let id = l.calls.next.fetch_add(1, Ordering::SeqCst) + 1;
    let conn = l.conn;
    let f = RequestFrame { id, method: method.to_string(), params };
    st.push_to(conn, Utf8Bytes::from(serde_json::to_string(&f).expect("serializes")));
}

/// A request to another computer of the set, and its answer.
pub(crate) async fn call(engine: &Arc<Engine>, peer: &str, method: &str, params: Value) -> ApiResult<Value> {
    let (rx, id, calls) = {
        let mut st = engine.lock();
        let Some(l) = st.set.links.get(peer) else { return Err(door::cannot_reach(&st, peer)) };
        let calls = l.calls.clone();
        let conn = l.conn;
        let id = calls.next.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = oneshot::channel();
        {
            let mut p = calls.pending.lock().unwrap_or_else(|p| p.into_inner());
            if p.len() >= CALLS_MAX {
                return Err(unavailable("too many requests wait on that computer now; try again in a moment"));
            }
            p.insert(id, PendingCall { initial_sync: method == LINK_SYNC, tx });
        }
        let f = RequestFrame { id, method: method.to_string(), params };
        if !st.push_to(conn, Utf8Bytes::from(serde_json::to_string(&f).expect("serializes"))) {
            calls.pending.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            return Err(door::cannot_reach(&st, peer));
        }
        (rx, id, calls)
    };
    let limit = if crate::server::concurrent(method) { LONG_CALL_TIME } else { CALL_TIME };
    match tokio::time::timeout(limit, rx).await {
        Ok(Ok(r)) => r,
        Ok(Err(_)) => {
            Err(unavailable("The link to that computer dropped before it answered; it may have been done there."))
        }
        Err(_) => {
            calls.pending.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            Err(unavailable("That computer did not answer in time; it may have been done there."))
        }
    }
}

// ------------------------------------------------------------------------------------------------------------------
// The listening side

/// A connection on the remote listener (or a relay stream) at `/v1/link`: a computer of the set saying hello, or one
/// joining with a code.
pub(crate) async fn serve<S>(
    engine: Arc<Engine>,
    mut ws: WebSocketStream<S>,
    ex: [u8; 32],
    mut stranger: crate::server::Stranger,
    pq: bool,
) where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let Ok(first) = read_json(&mut ws).await else { return };
    let refuse = |why: &str| serde_json::json!({ "t": "no", "why": why });
    let (peer, reply) = match first.get("t").and_then(Value::as_str) {
        Some("hello") => match listen_hello(&engine, &first, &ex) {
            Ok(x) => x,
            Err(why) => {
                let _ = send_json(&mut ws, &refuse(&why)).await;
                return;
            }
        },
        Some("ask") => match listen_ask(&engine, &first, &ex).await {
            Ok(x) => x,
            Err(why) => {
                let _ = send_json(&mut ws, &refuse(&why)).await;
                return;
            }
        },
        Some("join") => match listen_join(&engine, &first, &ex) {
            Ok(x) => x,
            Err(why) => {
                let _ = send_json(&mut ws, &refuse(&why)).await;
                return;
            }
        },
        // CLOUD.md: a new cloud server says how its setting up goes (cloud/setup.rs). It changes only what the card
        // shows, and the connection ends with the answer.
        Some("cloud-report") => {
            let _ = send_json(&mut ws, &engine.cloud_report(&first)).await;
            return;
        }
        _ => return,
    };
    stranger.known();
    if send_json(&mut ws, &reply).await.is_err() {
        return;
    }
    let relay = first.get("route").and_then(Value::as_str) == Some("relay");
    run(engine, ws, peer.clone(), peer, relay, pq, None).await;
}

fn listen_hello(engine: &Arc<Engine>, v: &Value, ex: &[u8; 32]) -> Result<(Id, Value), String> {
    let peer = v.get("me").and_then(Value::as_str).unwrap_or_default().to_string();
    let sig = v.get("sig").and_then(Value::as_str).unwrap_or_default();
    let incoming = statements_of(v);
    let mut st = engine.lock();
    if !st.set.loaded {
        return Err("this computer's set is not ready".into());
    }
    if v.get("set").and_then(Value::as_str) != Some(st.set.view.set_id.as_str()) {
        return Err("this computer is not in that set".into());
    }
    // The dialler may be newer than this computer's list: its statements are read with this list's before it is
    // judged (each is signed; nothing is kept unless the hello checks out).
    let mut all = st.set.statements.clone();
    all.extend(incoming.iter().take(list::MAX_STATEMENTS).cloned());
    let view = list::evaluate(&st.set.view.set_id, &all);
    let Some(m) = view.member(&peer).filter(|m| m.kind == MemberKind::Computer) else {
        return Err("that computer is not in this set (it may have been removed)".into());
    };
    let Some(key) = m.key.clone() else { return Err("no key".into()) };
    // Round 28 (Sam's 120): a hello from this computer itself is a route that came back here: an address another
    // computer said for itself is this one's too (a VPN gives every computer the same one, 10.2.0.2 for one). Said
    // so, rather than as a hello that did not check out.
    if peer == st.set.me {
        return Err(OWN_ADDRESS.into());
    }
    if !list::verify(&key, &hello_bytes(ex, "dial"), sig) {
        return Err("the hello did not check out".into());
    }
    // R20-PQ-IDS: and its ML-DSA hello, when the list (with what it brought) gives it a post-quantum key.
    pq_hello_ok(&st, &view, &peer, v, ex, "dial")?;
    engine.set_merge(&mut st, incoming, Some(&peer));
    take_reach(engine, &mut st, v.get("reach"), &peer);
    let me_key = st.set.key.clone().ok_or("no key")?;
    let mut reply = serde_json::json!({
        "t": "hello",
        "me": st.set.me,
        "sig": b64(&me_key.sign(&hello_bytes(ex, "listen"))),
        "statements": st.set.statements,
        "reach": reach_map(engine, &st),
    });
    if let Some(pq) = pq_hello(&st, ex, "listen") {
        reply["pq"] = Value::String(pq);
    }
    Ok((peer, reply))
}

/// A code shown here, taken by a computer joining: the same code a device pairs with (REMOTE.md's rules: once, ten
/// minutes, five wrong tries). A guest code is a device's.
fn take_code(engine: &Engine, st: &mut State, now: Time, given: &str) -> Result<(), String> {
    let Some(code) = st.remote.pairing.as_mut() else { return Err("no code is waiting there; show a new one".into()) };
    if code.expires_at <= now {
        engine.cancel_code(st);
        return Err("the code has run out; show a new one".into());
    }
    let given = given.trim().to_ascii_uppercase();
    if !crate::util::same_secret(given.as_bytes(), code.code.as_bytes()) {
        code.tries += 1;
        if code.tries >= crate::remote::CODE_TRIES {
            engine.cancel_code(st);
        }
        return Err("wrong code".into());
    }
    if code.guest.is_some() {
        return Err("that is a guest's code, for someone else's phone; show a code to join instead".into());
    }
    st.void_code();
    st.emit_remote();
    Ok(())
}

fn listen_join(engine: &Arc<Engine>, v: &Value, ex: &[u8; 32]) -> Result<(Id, Value), String> {
    let code = v.get("code").and_then(Value::as_str).unwrap_or_default();
    let sig = v.get("sig").and_then(Value::as_str).unwrap_or_default();
    let m: Member = v.get("member").and_then(|m| serde_json::from_value(m.clone()).ok()).ok_or("no member")?;
    let key = m.key.clone().ok_or("no key")?;
    if !list::verify(&key, &hello_bytes(ex, "join"), sig) {
        return Err("the join did not check out".into());
    }
    let mut st = engine.lock();
    if !st.set.loaded || !st.remote.enabled {
        return Err("this computer is not ready".into());
    }
    let now = engine.clock.now();
    // CLOUD.md: a code made for one cloud machine, in its own slot; it names the member as she made it.
    let cloud = engine.cloud_take_code(code, now);
    let mut m = m;
    match &cloud {
        Some((_, name)) => m.name = name.clone(),
        None => take_code(engine, &mut st, now, code)?,
    }
    let machine = m.machine.clone();
    let r = admit(engine, &mut st, m, key, v, ex)?;
    if let Some((rid, _)) = cloud {
        engine.cloud_joined(&mut st, &rid, &r.0, machine);
    }
    Ok(r)
}

/// How long an ask waits for a member's answer, and how many may wait at once.
const ASK_TIME: Duration = Duration::from_secs(300);
const ASKS_MAX: usize = 4;

/// Four plain words from the TLS session both ends share: the asking screen and the answering one show the same four
/// when nothing stands between them.
pub(crate) fn words_of(ex: &[u8; 32]) -> String {
    const WORDS: [&str; 64] = [
        "amber", "anchor", "apple", "arrow", "aspen", "badge", "basket", "beacon", "birch", "bridge", "cabin",
        "candle", "canyon", "cedar", "cobalt", "comet", "copper", "coral", "crane", "delta", "ember", "fable",
        "falcon", "fern", "garnet", "glacier", "harbor", "hazel", "heron", "indigo", "island", "jasper", "juniper",
        "kettle", "lagoon", "lantern", "maple", "meadow", "mesa", "nectar", "oasis", "orbit", "otter", "pebble",
        "pepper", "pine", "pocket", "prairie", "quartz", "raven", "river", "saffron", "sierra", "sparrow", "summit",
        "thistle", "timber", "tulip", "velvet", "walnut", "willow", "winter", "yarrow", "zephyr",
    ];
    let mut m = b"lumen-set-words\n".to_vec();
    m.extend_from_slice(ex);
    let h = crate::remote::sha256(&m);
    (0..4).map(|i| WORDS[(h[i] & 63) as usize]).collect::<Vec<_>>().join(" ")
}

async fn listen_ask(engine: &Arc<Engine>, v: &Value, ex: &[u8; 32]) -> Result<(Id, Value), String> {
    let sig = v.get("sig").and_then(Value::as_str).unwrap_or_default();
    let m: Member = v.get("member").and_then(|m| serde_json::from_value(m.clone()).ok()).ok_or("no member")?;
    let key = m.key.clone().ok_or("no key")?;
    if !list::verify(&key, &hello_bytes(ex, "join"), sig) {
        return Err("the ask did not check out".into());
    }
    let (tx, rx) = oneshot::channel();
    let id = crate::util::new_id("a");
    {
        let mut st = engine.lock();
        if !st.set.loaded || !st.remote.enabled {
            return Err("this computer is not ready".into());
        }
        if st.set.asks.len() >= ASKS_MAX {
            return Err("as many computers as may ask are asking already; try again in a few minutes".into());
        }
        let name: String = m.name.trim().chars().take(100).collect();
        let ask = JoinAsk {
            id: id.clone(),
            kind: MemberKind::Computer,
            name: if name.is_empty() { "A computer".into() } else { name },
            os: m.os,
            words: words_of(ex),
            at: engine.clock.now(),
        };
        st.set.asks.push(super::Ask { ask, answer: Some(tx) });
        engine.emit_set(&mut st);
    }
    let answer = tokio::time::timeout(ASK_TIME, rx).await;
    let mut st = engine.lock();
    let had = st.set.asks.len();
    st.set.asks.retain(|a| a.ask.id != id);
    if st.set.asks.len() != had {
        engine.emit_set(&mut st);
    }
    match answer {
        Ok(Ok(true)) => admit(engine, &mut st, m, key, v, ex),
        Ok(Ok(false)) => Err("a member said no".into()),
        _ => Err("nobody answered in five minutes".into()),
    }
}

/// A computer let in (by a code, or a member's answer): added to the set, signed here, and told the whole list.
fn admit(
    engine: &Arc<Engine>,
    st: &mut State,
    m: Member,
    key: String,
    v: &Value,
    ex: &[u8; 32],
) -> Result<(Id, Value), String> {
    let id = crate::util::new_id("s");
    // Its join goes on as the link to it (`serve`): the dialer the new member starts here waits for that.
    st.set.coming.insert(id.clone());
    let name: String = m.name.trim().chars().take(100).collect();
    let member = Member {
        id: id.clone(),
        kind: MemberKind::Computer,
        name: if name.is_empty() { "Computer".into() } else { name },
        os: m.os,
        key: Some(key),
        token_hash: None,
        machine: m.machine.clone().filter(|x| x.len() <= 64),
        pq: None,
    };
    let s = engine.set_statement(st, StatementKind::Add, member, vec![]);
    engine.set_merge(st, vec![s], None);
    take_reach_for(engine, st, &id, v.get("reach"));
    let me_key = st.set.key.clone().ok_or("no key")?;
    let mut reply = serde_json::json!({
        "t": "joined",
        "you": id,
        "me": st.set.me,
        "setId": st.set.view.set_id,
        "sig": b64(&me_key.sign(&hello_bytes(ex, "listen"))),
        "statements": st.set.statements,
        "reach": reach_map(engine, st),
    });
    if let Some(pq) = pq_hello(st, ex, "listen") {
        reply["pq"] = Value::String(pq);
    }
    Ok((id, reply))
}

/// A joining computer's own reach, said under the name it is given.
fn take_reach_for(engine: &Engine, st: &mut State, id: &str, v: Option<&Value>) {
    if let Some(r) = v.and_then(|r| serde_json::from_value::<Reach>(r.clone()).ok()) {
        st.set.reach.insert(id.to_string(), r);
        engine.set_save(st);
    }
}

// ------------------------------------------------------------------------------------------------------------------
// The dialling side

enum Route {
    Direct,
    Relay,
}

/// How long a dialer waits for the link a join makes before it dials itself.
const JOIN_GRACE: Duration = Duration::from_secs(10);

/// One try at every way to another computer: a link that came up (and has ended now), or why none did.
///
/// r24-tailscale (TAILSCALE.md): its routes (what it says of itself, and the ones she added, in her order) are raced
/// as `lumen_client::routes::race` does: every direct one at once with a shared 500 ms head start, 2.5 s each; none in
/// time, the relay at once beside them. A route whose hello fails (another computer answered there) is left out and
/// the rest raced again. A link that came up through the relay keeps looking for a direct route (`upgrade`).
async fn dial_once(engine: &Arc<Engine>, peer: &str) -> Result<(), String> {
    let (reach, routes, order, own) = {
        let st = engine.lock();
        let (routes, order) = st.peer_routes(peer);
        // Round 28 (Sam's 120): an address this computer listens on itself never reaches another one.
        let routes = not_own(routes, &my_reach(engine, &st).addresses);
        (st.set.reach.get(peer).cloned(), routes, order.unwrap_or(RouteOrder::Fastest), st.own_tailnet())
    };
    let relay = reach.and_then(|r| r.relay);
    if routes.is_empty() && relay.is_none() {
        return Err("no address is known for it yet".into());
    }
    let mut why: Vec<String> = Vec::new();
    let mut left: Vec<usize> = (0..routes.len()).collect();
    let mut relay_left = relay.is_some();
    loop {
        if left.is_empty() && !relay_left {
            break;
        }
        let tried = left.clone();
        let won = lumen_client::routes::race(
            tried.len(),
            |k| open_direct(routes[tried[k]].address.clone()),
            relay_left.then(|| open_relay(relay.clone().expect("relay_left"))),
            order,
            lumen_client::routes::Timing::default(),
        )
        .await;
        let won = match won {
            Ok(w) => w,
            Err(errs) => {
                why.extend(errs.into_iter().map(|(_, e)| e));
                break;
            }
        };
        match (won.conn, won.index) {
            (Dialled::Direct(ws, ex, pq), Some(k)) => {
                let r = &routes[tried[k]];
                let used = RouteInUse {
                    address: r.address.clone(),
                    kind: lumen_client::routes::kind_in_use(&r.address, r.added, own),
                };
                match hello(engine, ws, ex, pq, peer, Route::Direct, Some(used)).await {
                    Ok(()) => return Ok(()),
                    Err(e) => {
                        why.push(format!("{}: {e}", r.address));
                        left.retain(|i| *i != tried[k]);
                    }
                }
            }
            (Dialled::Relay(ws, ex, pq), _) => {
                let r = relay.as_ref().expect("relay");
                let used = RouteInUse { address: r.address.clone(), kind: RouteKind::Relay };
                match hello(engine, ws, ex, pq, peer, Route::Relay, Some(used)).await {
                    Ok(()) => return Ok(()),
                    Err(e) => {
                        why.push(format!("through the relay: {e}"));
                        relay_left = false;
                    }
                }
            }
            _ => break,
        }
    }
    Err(if why.is_empty() { "no way to reach it is known".into() } else { why.join("; ") })
}

/// What a listener says to a hello from the computer itself (round 28).
const OWN_ADDRESS: &str = "that address is this computer's own";

/// The routes to another computer without the addresses this one listens on: two computers behind the same kind of
/// VPN are each given the same address (10.2.0.2), and a try there reached this computer's own listener (round 28).
fn not_own(mut routes: Vec<PeerRoute>, own: &[String]) -> Vec<PeerRoute> {
    routes.retain(|r| !own.iter().any(|a| a.eq_ignore_ascii_case(&r.address)));
    routes
}

/// A connection open to another computer, before its hello: directly, or through its relay.
enum Dialled<A, B> {
    Direct(A, [u8; 32], bool),
    Relay(B, [u8; 32], bool),
}

/// TCP, TLS and the WebSocket to one route (the race bounds it).
async fn open_direct<B>(a: String) -> Result<Dialled<Ws<tokio::net::TcpStream>, B>, String> {
    let tcp = tokio::net::TcpStream::connect(a.as_str()).await.map_err(|_| format!("nothing answers at {a}"))?;
    let _ = tcp.set_nodelay(true);
    let (ws, ex, pq) = open_over(tcp, None).await.map_err(|e| format!("{a}: {e}"))?;
    Ok(Dialled::Direct(ws, ex, pq))
}

/// The relay's stream to the computer's host id, then TLS and the WebSocket over it.
async fn open_relay<A>(r: ReachRelay) -> Result<Dialled<A, Ws<lumen_relay_link::RelayStream>>, String> {
    let relay = lumen_relay_link::Relay::parse(&r.address).map_err(|e| format!("the relay: {e}"))?;
    let stream = match tokio::time::timeout(HANDSHAKE_TIME, lumen_relay_link::dial(&relay, &r.host_id)).await {
        Ok(Ok(s)) => s,
        Ok(Err(lumen_relay_link::Error::Closed { code: 4404, .. })) => {
            return Err("the relay says it is not connected (asleep, off, or Lumen Next is closed)".into());
        }
        Ok(Err(e)) => return Err(format!("the relay: {e}")),
        Err(_) => return Err("the relay did not answer in time".into()),
    };
    match tokio::time::timeout(HANDSHAKE_TIME, open_over(stream, None)).await {
        Ok(Ok((ws, ex, pq))) => Ok(Dialled::Relay(ws, ex, pq)),
        Ok(Err(e)) => Err(format!("through the relay: {e}")),
        Err(_) => Err("through the relay: no answer in time".into()),
    }
}

/// r24-tailscale: a link this computer dialled through the relay looks for a direct route: 3 s after it came up (a
/// route that missed the head start), then at each ping. When one answers (TLS to the end, then let go), the relay's
/// link is dropped and the dial loop dials again at once, where the direct route wins the head start.
async fn upgrade(engine: Arc<Engine>, peer: Id, conn: u64) {
    let mut wait = Duration::from_secs(3);
    loop {
        tokio::time::sleep(wait).await;
        wait = ms(&PING_MS).max(Duration::from_millis(50));
        let routes = {
            let st = engine.lock();
            if !st.set.links.get(&peer).is_some_and(|l| l.conn == conn) {
                return;
            }
            st.peer_routes(&peer).0
        };
        if routes.is_empty() {
            continue;
        }
        let answered = lumen_client::routes::race(
            routes.len(),
            |i| {
                let a = routes[i].address.clone();
                async move {
                    let tcp = tokio::net::TcpStream::connect(a.as_str()).await.map_err(|e| e.to_string())?;
                    open_over(tcp, None).await.map(|_| ())
                }
            },
            None::<std::future::Ready<Result<(), String>>>,
            RouteOrder::Fastest,
            lumen_client::routes::Timing::default(),
        )
        .await
        .is_ok();
        if answered {
            let mut st = engine.lock();
            if st.set.links.get(&peer).is_some_and(|l| l.conn == conn) {
                st.drop_conn(conn);
            }
            return;
        }
    }
}

/// Says hello over a fresh connection and runs the link until it ends.
async fn hello<S>(
    engine: &Arc<Engine>,
    mut ws: Ws<S>,
    ex: [u8; 32],
    pq: bool,
    peer: &str,
    route: Route,
    used: Option<RouteInUse>,
) -> Result<(), String>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let msg = {
        let st = engine.lock();
        let key = st.set.key.clone().ok_or("no key")?;
        let mut m = serde_json::json!({
            "t": "hello",
            "me": st.set.me,
            "set": st.set.view.set_id,
            "sig": b64(&key.sign(&hello_bytes(&ex, "dial"))),
            "route": if matches!(route, Route::Relay) { "relay" } else { "direct" },
            "statements": st.set.statements,
            "reach": reach_map(engine, &st),
        });
        if let Some(pq) = pq_hello(&st, &ex, "dial") {
            m["pq"] = Value::String(pq);
        }
        m
    };
    send_json(&mut ws, &msg).await?;
    let reply = read_json(&mut ws).await?;
    if reply.get("t").and_then(Value::as_str) == Some("no") {
        return Err(format!("it refused this computer: {}", reply.get("why").and_then(Value::as_str).unwrap_or("")));
    }
    let me = {
        let mut st = engine.lock();
        if reply.get("me").and_then(Value::as_str) != Some(peer) {
            return Err("another computer answered there".into());
        }
        let key = st.set.view.member(peer).and_then(|m| m.key.clone()).ok_or("not in the set")?;
        if !list::verify(&key, &hello_bytes(&ex, "listen"), reply.get("sig").and_then(Value::as_str).unwrap_or("")) {
            return Err("its hello did not check out".into());
        }
        // R20-PQ-IDS: judged by this list with what it sent (a key it gave since this computer last heard counts).
        let mut all = st.set.statements.clone();
        all.extend(statements_of(&reply).into_iter().take(list::MAX_STATEMENTS));
        let view = list::evaluate(&st.set.view.set_id, &all);
        pq_hello_ok(&st, &view, peer, &reply, &ex, "listen")?;
        engine.set_merge(&mut st, statements_of(&reply), Some(peer));
        take_reach(engine, &mut st, reply.get("reach"), peer);
        st.set.me.clone()
    };
    if !run(engine.clone(), ws, peer.to_string(), me, matches!(route, Route::Relay), pq, used).await {
        return Err(crate::pq::REFUSED_COMPUTER.into());
    }
    Ok(())
}

/// `set.join`: this computer joins the set of the computer that showed this link's code. Its own devices come
/// with it (re-added by it into the new set); its guests stay its guests. A computer already in a set with others
/// leaves that one first.
pub(crate) async fn join(engine: &Arc<Engine>, link_text: &str) -> ApiResult<()> {
    let link = PairLink::parse(link_text.trim()).map_err(|e| ApiError::bad(e.to_string()))?;
    join_to(
        engine,
        Target { addresses: link.addresses, fingerprint: link.fingerprint, relay: link.relay, code: Some(link.code) },
    )
    .await
}

/// `set.ask`: this computer asks the computer at `target` to let it join its set; a member answers on any device
/// connected to that computer, within five minutes.
pub(crate) async fn ask(engine: &Arc<Engine>, target: Target) -> ApiResult<()> {
    join_to(engine, target).await
}

/// CLOUD.md: a cloud machine joins with the parts its user data gave it (no addresses: its owner's computer is
/// reached through the relay).
pub(crate) async fn join_target(engine: &Arc<Engine>, link: Target) -> ApiResult<()> {
    join_to(engine, link).await
}

async fn join_to(engine: &Arc<Engine>, link: Target) -> ApiResult<()> {
    let set_joining = |state: JoiningState, message: Option<String>| {
        let mut st = engine.lock();
        st.set.joining = Some(Joining { state, message, at: engine.clock.now() });
        engine.emit_set(&mut st);
    };
    {
        let st = engine.lock();
        if !st.set.loaded {
            return Err(unavailable("the set is not ready"));
        }
        if !st.set.others().is_empty() {
            return Err(ApiError::conflict(
                "This computer is in a set with other computers already. Remove it from that set first (Settings → Devices).",
            ));
        }
    }
    set_joining(JoiningState::Trying, None);
    let undo = ready_to_be_reached(engine, &link);
    let r = join_inner(engine, &link).await;
    match &r {
        Ok(()) => set_joining(JoiningState::Joined, None),
        Err(e) => {
            undo.undo(engine);
            set_joining(JoiningState::Failed, Some(e.message.clone()))
        }
    }
    r
}

/// What a join turned on so that the set can reach this computer, to turn off again if the join fails.
struct Undo {
    listener: bool,
    relay: bool,
}

impl Undo {
    fn undo(&self, engine: &Arc<Engine>) {
        let mut st = engine.lock();
        if self.relay {
            let _ = engine.relay_set(&mut st, "");
        }
        if self.listener {
            engine.remote_off(&mut st);
        }
        if self.relay || self.listener {
            st.emit_remote();
        }
    }
}

/// Before a join is sent: the listener on and, with no relay of its own, the relay the link came with, so the set
/// reaches this computer away from home too. Before, not after: the join carries this computer's reach, and the
/// computer it joins keeps that reach before it answers "joined". Said with the listener still off it held no
/// address, and that computer could never dial this one (r6link's race, round 7).
fn ready_to_be_reached(engine: &Arc<Engine>, link: &Target) -> Undo {
    let mut st = engine.lock();
    let mut undo = Undo { listener: false, relay: false };
    if !st.remote.enabled {
        match engine.remote_on(&mut st) {
            Ok(()) => undo.listener = true,
            Err(e) => eprintln!("lumen-engine: {}", e.message),
        }
    }
    if st.remote.relay.address.is_none()
        && let Some(r) = &link.relay
    {
        match engine.relay_set(&mut st, &r.address) {
            Ok(changed) => undo.relay = changed,
            Err(e) => eprintln!("lumen-engine: the relay: {}", e.message),
        }
    }
    if undo.listener || undo.relay {
        st.emit_remote();
    }
    undo
}

/// This computer's reach, told to every computer it is linked with: when its listener or its relay changes, and as
/// each link starts (what either side said in its hello may be older than the link).
pub(crate) fn tell_reach(engine: &Engine, st: &mut State, only: Option<u64>) {
    if !st.set.loaded {
        return;
    }
    let f = Utf8Bytes::from(serde_json::json!({ "t": "reach", "reach": reach_map(engine, st) }).to_string());
    let conns: Vec<u64> = match only {
        Some(c) => vec![c],
        None => st.set.links.values().map(|l| l.conn).collect(),
    };
    for c in conns {
        st.push_to(c, f.clone());
    }
}

/// Where a join goes: a pairing link's parts, with its code, or none for an ask.
#[derive(Clone)]
pub(crate) struct Target {
    pub addresses: Vec<String>,
    pub fingerprint: [u8; 32],
    pub relay: Option<lumen_proto::link::LinkRelay>,
    pub code: Option<String>,
}

async fn join_inner(engine: &Arc<Engine>, link: &Target) -> ApiResult<()> {
    let mut why: Vec<String> = Vec::new();
    for a in &link.addresses {
        let Ok(Ok(tcp)) = tokio::time::timeout(ADDRESS_TIME, tokio::net::TcpStream::connect(a.as_str())).await else {
            why.push(format!("nothing answers at {a}"));
            continue;
        };
        let _ = tcp.set_nodelay(true);
        match tokio::time::timeout(HANDSHAKE_TIME, open_over(tcp, Some(link.fingerprint))).await {
            Ok(Ok((ws, ex, pq))) => return join_over(engine, ws, ex, pq, link, false).await,
            Ok(Err(e)) => why.push(format!("{a}: {e}")),
            Err(_) => why.push(format!("{a}: no answer in time")),
        }
    }
    if let Some(r) = &link.relay {
        let relay = lumen_relay_link::Relay::parse(&r.address).map_err(|e| ApiError::bad(e.to_string()))?;
        match tokio::time::timeout(HANDSHAKE_TIME, lumen_relay_link::dial(&relay, &r.host_id)).await {
            Ok(Ok(stream)) => {
                match tokio::time::timeout(HANDSHAKE_TIME, open_over(stream, Some(link.fingerprint))).await {
                    Ok(Ok((ws, ex, pq))) => return join_over(engine, ws, ex, pq, link, true).await,
                    Ok(Err(e)) => why.push(format!("through the relay: {e}")),
                    Err(_) => why.push("through the relay: no answer in time".into()),
                }
            }
            Ok(Err(e)) => why.push(format!("the relay: {e}")),
            Err(_) => why.push("the relay did not answer in time".into()),
        }
    }
    Err(unavailable(format!("The computer that showed the code can't be reached: {}.", why.join("; "))))
}

async fn join_over<S>(
    engine: &Arc<Engine>,
    mut ws: Ws<S>,
    ex: [u8; 32],
    pq: bool,
    link: &Target,
    relay: bool,
) -> ApiResult<()>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let msg = {
        let st = engine.lock();
        let key = st.set.key.clone().expect("loaded");
        let mut me = st.set.my_member().cloned().ok_or_else(|| unavailable("the set is not ready"))?;
        me.id = String::new();
        serde_json::json!({
            "t": if link.code.is_some() { "join" } else { "ask" },
            "code": link.code,
            "member": me,
            "route": if relay { "relay" } else { "direct" },
            "sig": b64(&key.sign(&hello_bytes(&ex, "join"))),
            "reach": my_reach(engine, &st),
        })
    };
    let bad = |e: String| unavailable(e);
    send_json(&mut ws, &msg).await.map_err(bad)?;
    let reply = if link.code.is_some() {
        read_json(&mut ws).await.map_err(bad)?
    } else {
        // An ask: both screens show the same four words while a member answers.
        {
            let mut st = engine.lock();
            st.set.joining =
                Some(Joining { state: JoiningState::Trying, message: Some(words_of(&ex)), at: engine.clock.now() });
            engine.emit_set(&mut st);
        }
        match tokio::time::timeout(ASK_TIME + HANDSHAKE_TIME, read_json_long(&mut ws)).await {
            Ok(r) => r.map_err(bad)?,
            Err(_) => return Err(bad("Nobody answered in five minutes.".into())),
        }
    };
    if reply.get("t").and_then(Value::as_str) == Some("no") {
        return Err(ApiError::new(
            ErrorCode::Unauthorized,
            format!("It said no: {}.", reply.get("why").and_then(Value::as_str).unwrap_or("")),
        ));
    }
    let you = reply.get("you").and_then(Value::as_str).unwrap_or_default().to_string();
    let them = reply.get("me").and_then(Value::as_str).unwrap_or_default().to_string();
    let set_id = reply.get("setId").and_then(Value::as_str).unwrap_or_default().to_string();
    let statements = statements_of(&reply);
    let statements = if engine.lock().set.before_pq { super::as_before_pq(statements) } else { statements };
    let view = list::evaluate(&set_id, &statements);
    let their_key =
        view.member(&them).and_then(|m| m.key.clone()).ok_or_else(|| bad("its answer did not check out".into()))?;
    if !list::verify(&their_key, &hello_bytes(&ex, "listen"), reply.get("sig").and_then(Value::as_str).unwrap_or("")) {
        return Err(bad("its answer did not check out".into()));
    }
    {
        let st = engine.lock();
        pq_hello_ok(&st, &view, &them, &reply, &ex, "listen")
            .map_err(|e| bad(format!("its answer did not check out: {e}")))?;
    }
    if !view.is_member(&you) {
        return Err(bad("it did not add this computer".into()));
    }
    {
        let mut st = engine.lock();
        // The devices of this computer's set of one come along, re-added by it into the new set.
        let mine: Vec<Member> = st
            .set
            .view
            .members
            .values()
            .filter(|m| m.member.kind == MemberKind::Device)
            .map(|m| m.member.clone())
            .collect();
        st.set.me = you.clone();
        st.set.view = view;
        st.set.statements = list::prune(statements, &st.set.view);
        st.set.reach.clear();
        st.set.peers.clear();
        st.set.index.clear();
        let re: Vec<Statement> = mine
            .into_iter()
            .filter(|m| !st.set.view.is_member(&m.id) && !st.set.view.removed.contains(&m.id))
            .map(|m| engine.set_statement(&st, StatementKind::Add, m, vec![]))
            .collect();
        take_reach(engine, &mut st, reply.get("reach"), &them);
        if !re.is_empty() {
            engine.set_merge(&mut st, re, None);
        }
        // R20-PQ-IDS: this computer's post-quantum key into its new set.
        engine.set_pq_announce(&mut st);
        engine.set_save(&st);
        // The listener and the relay were made ready before the join was sent (`ready_to_be_reached`).
        // The link this join made goes on as the link to that computer: its dialer waits for it.
        st.set.coming.insert(them.clone());
        for o in st.set.others() {
            start_dialer(engine, &mut st, &o);
        }
        door::emit_machines(&mut st);
        engine.emit_set(&mut st);
    }
    // The link this join made goes on as the link to that computer.
    let e = engine.clone();
    tokio::spawn(async move { run(e, ws, them, you, relay, pq, None).await });
    Ok(())
}

/// Starts the task that keeps trying another computer of the set, if there is none.
pub(crate) fn start_dialer(engine: &Arc<Engine>, st: &mut State, peer: &str) {
    if st.set.dialers.contains_key(peer) || peer == st.set.me {
        return;
    }
    let kick = Arc::new(Notify::new());
    let down = Arc::new(Notify::new());
    let e = engine.clone();
    let (k, d, p) = (kick.clone(), down.clone(), peer.to_string());
    let task = tokio::spawn(async move { dial_loop(e, p, k, d).await });
    st.set.dialers.insert(peer.to_string(), Dialer { task: task.abort_handle(), kick, down });
}

fn jitter(d: Duration) -> Duration {
    let r: [u8; 2] = crate::remote::random_bytes();
    let f = 0.8 + (u16::from_le_bytes(r) as f64 / u16::MAX as f64) * 0.4;
    Duration::from_millis((d.as_millis() as f64 * f) as u64)
}

async fn dial_loop(engine: Arc<Engine>, peer: String, kick: Arc<Notify>, down: Arc<Notify>) {
    let mut pause = ms(&FIRST_MS);
    loop {
        // While a link is up (whoever dialled), wait for it to go.
        loop {
            let gone = down.notified();
            tokio::pin!(gone);
            gone.as_mut().enable();
            {
                let st = engine.lock();
                if !st.set.is_member(&peer) {
                    return;
                }
                if !st.set.links.contains_key(&peer) {
                    break;
                }
            }
            gone.await;
        }
        // A computer at the other end of a join going on as a link now: wait for that link, then go round again.
        let coming = engine.lock().set.coming.remove(&peer);
        if coming {
            let _ = tokio::time::timeout(JOIN_GRACE, kick.notified()).await;
            continue;
        }
        match dial_once(&engine, &peer).await {
            Ok(()) => pause = ms(&FIRST_MS),
            Err(why) => {
                if std::env::var_os("LUMEN_NEXT_SET_DEBUG").is_some() {
                    eprintln!("set: dial {peer}: {why}");
                }
                {
                    let mut st = engine.lock();
                    if st.set.links.contains_key(&peer) {
                        continue;
                    }
                    let since = match st.set.waiting.get(&peer) {
                        Some(Waiting::Unreachable { since, .. }) => *since,
                        _ => engine.clock.now(),
                    };
                    let next = Waiting::Unreachable { since, why };
                    if st.set.waiting.get(&peer) != Some(&next) {
                        st.set.waiting.insert(peer.clone(), next);
                        door::emit_machines(&mut st);
                        engine.emit_set(&mut st);
                    }
                }
                tokio::select! {
                    _ = tokio::time::sleep(jitter(pause)) => {}
                    _ = kick.notified() => {}
                }
                pause = (pause * 2).min(ms(&MOST_MS));
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------------------------
// A link that is up

/// Takes a link in, or not: one per pair of computers; when two are up at once the one the smaller member id dialled
/// stays (both sides choose the same), and a newer one from the same dialler replaces an older.
fn link_up(st: &mut State, peer: &str, l: LinkRt) -> bool {
    if std::env::var_os("LUMEN_NEXT_SET_DEBUG").is_some() {
        eprintln!(
            "set: {} link up to {peer}, dialled by {}, had one: {}",
            st.set.me,
            l.dialer,
            st.set.links.contains_key(peer)
        );
    }
    if !st.set.is_member(peer) {
        return false;
    }
    if let Some(old) = st.set.links.get(peer) {
        let smaller = if st.set.me.as_str() < peer { st.set.me.clone() } else { peer.to_string() };
        let keep_new = old.dialer == l.dialer || l.dialer == smaller;
        if !keep_new {
            return false;
        }
        let old = st.set.links.remove(peer).expect("there");
        st.set.peer_conns.remove(&old.conn);
        st.drop_conn(old.conn);
        old.calls.fail_all("the link was replaced by another");
    }
    st.set.peer_conns.insert(l.conn, peer.to_string());
    st.set.links.insert(peer.to_string(), l);
    st.set.waiting.remove(peer);
    st.set.coming.remove(peer);
    if let Some(d) = st.set.dialers.get(peer) {
        d.kick.notify_one();
    }
    true
}

fn link_down(engine: &Engine, peer: &str, id: u64) {
    let mut st = engine.lock();
    let mine = st.set.links.get(peer).is_some_and(|l| l.id == id);
    if std::env::var_os("LUMEN_NEXT_SET_DEBUG").is_some() {
        eprintln!("set: {} link {id} to {peer} down (the one held: {mine})", st.set.me);
    }
    if !mine {
        return;
    }
    let l = st.set.links.remove(peer).expect("there");
    st.set.peer_conns.remove(&l.conn);
    l.calls.fail_all("The link to that computer dropped before it answered; it may have been done there.");
    door::link_lost_sockets(&mut st, peer);
    if st.set.is_member(peer) {
        st.set.waiting.insert(peer.to_string(), Waiting::Connecting);
        door::save_cache(engine, &st);
        if let Some(d) = st.set.dialers.get(peer) {
            d.down.notify_waiters();
        }
        door::emit_machines(&mut st);
        engine.emit_set(&mut st);
    }
}

fn reply_frame(id: u64, r: ApiResult<Value>) -> Utf8Bytes {
    let f = match r {
        Ok(v) => ReplyFrame { id, ok: Some(v), err: None },
        Err(e) => ReplyFrame { id, ok: None, err: Some(ErrorBody { code: e.code, message: e.message }) },
    };
    Utf8Bytes::from(serde_json::to_string(&f).expect("serializes"))
}

/// False when the link was refused before it started: the downgrade guard (CRYPTO.md "Links"), or another link won.
async fn run<S>(
    engine: Arc<Engine>,
    ws: WebSocketStream<S>,
    peer: Id,
    dialer: Id,
    relay: bool,
    pq: bool,
    used: Option<RouteInUse>,
) -> bool
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut sink, mut rd) = ws.split();
    let (tx, mut rx) = mpsc::channel::<Utf8Bytes>(engine.conn_queue);
    let closed = Arc::new(Notify::new());
    let conn = engine.add_conn(tx, closed.clone());
    let calls = Arc::new(Calls::default());
    let i_dialled = {
        let mut st = engine.lock();
        // CRYPTO.md "Links": a computer that has linked post-quantum before is refused a classic link from now on.
        let store = st.store.clone();
        let now = engine.clock.now();
        if st.pq.check(&store, &peer, pq, now) == crate::pq::Verdict::Refuse {
            eprintln!("lumen-engine: {peer} linked without post-quantum protection after it had with it; refused");
            st.drop_conn(conn);
            engine.emit_set(&mut st);
            return false;
        }
        st.set.next_link += 1;
        let id = st.set.next_link;
        let i_dialled = dialer == st.set.me;
        if !link_up(&mut st, &peer, LinkRt { id, conn, dialer: dialer.clone(), relay, calls: calls.clone(), pq, route: used }) {
            st.drop_conn(conn);
            return false;
        }
        // Each side sends all it has once more: what either made between the hello and now is not missed.
        let all = st.set.statements.clone();
        spread_one(&mut st, conn, &all);
        tell_reach(&engine, &mut st, Some(conn));
        super::heard::tell(&mut st, Some(conn), None);
        // PUSH.md in the set: the member devices' registrations, both ways.
        st.push_tell(Some(conn));
        st.tell_desktop(Some(conn));
        st.themes_tell(Some(conn));
        door::emit_machines(&mut st);
        engine.emit_set(&mut st);
        (id, i_dialled)
    };
    let (link_id, i_dialled) = i_dialled;
    // r24-tailscale: a link this computer dialled through the relay keeps looking for a direct route.
    if relay && i_dialled {
        tokio::spawn(upgrade(engine.clone(), peer.clone(), conn));
    }
    // R19-TICKET: a computer waiting for a ticket for Lumen's relay asks the computer it just linked with.
    engine.relay_ticket_peer_link_up();
    {
        let e = engine.clone();
        let p = peer.clone();
        tokio::spawn(async move {
            match call(&e, &p, LINK_SYNC, serde_json::json!({})).await {
                Ok(_) => door::reopen(&e, &p).await,
                Err(err) => eprintln!("lumen-engine: link.sync: {}", err.message),
            }
        });
    }
    let heard = Arc::new(AtomicI64::new(0));
    let start = tokio::time::Instant::now();
    let since = move || start.elapsed().as_millis() as i64;
    let writer = {
        let heard = heard.clone();
        async move {
            let ping = ms(&PING_MS).max(Duration::from_millis(20));
            let quiet = ping * 5 / 2;
            let mut next = tokio::time::Instant::now() + ping;
            loop {
                tokio::select! {
                    f = rx.recv() => match f {
                        Some(f) => if sink.send(Message::Text(f)).await.is_err() { break },
                        None => break,
                    },
                    _ = closed.notified() => break,
                    _ = tokio::time::sleep_until(next) => {
                        if since() - heard.load(Ordering::SeqCst) > quiet.as_millis() as i64 {
                            break;
                        }
                        if i_dialled && sink.send(Message::Ping(Vec::new().into())).await.is_err() {
                            break;
                        }
                        next += ping;
                    }
                }
            }
            let _ = tokio::time::timeout(Duration::from_secs(1), sink.close()).await;
        }
    };
    let reader = {
        let engine = engine.clone();
        let peer = peer.clone();
        let calls = calls.clone();
        async move {
            while let Some(m) = rd.next().await {
                heard.store(since(), Ordering::SeqCst);
                match m {
                    Ok(Message::Text(t)) => frame(&engine, &peer, conn, &calls, &t).await,
                    Ok(Message::Close(_)) | Err(_) => break,
                    Ok(_) => {}
                }
            }
        }
    };
    tokio::select! {
        _ = writer => {}
        _ = reader => {}
    }
    link_down(&engine, &peer, link_id);
    engine.remove_conn(conn);
    true
}

fn spread_one(st: &mut State, conn: u64, statements: &[Statement]) {
    let f = Utf8Bytes::from(serde_json::json!({ "t": "set", "statements": statements }).to_string());
    st.push_to(conn, f);
}

/// A link's request, done here. Boxed with its type named: the engine's methods lead to a link again (a join goes on
/// as a link), and the compiler needs the circle broken somewhere.
fn call_here<'a>(
    engine: &'a Arc<Engine>,
    conn: u64,
    method: String,
    params: Value,
    late: Option<&'a crate::engine::Late>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = ApiResult<Value>> + Send + 'a>> {
    Box::pin(async move { engine.call(conn, &method, params, late).await })
}

async fn frame(engine: &Arc<Engine>, peer: &str, conn: u64, calls: &Arc<Calls>, text: &str) {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return };
    if let Some(t) = v.get("t").and_then(Value::as_str) {
        let mut st = engine.lock();
        match t {
            "set" => {
                engine.set_merge(&mut st, statements_of(&v), Some(peer));
            }
            "reach" => {
                take_reach(engine, &mut st, v.get("reach"), peer);
            }
            "desktop" => engine.desktop_heard(&mut st, peer, conn, &v),
            "push" => st.push_heard(&v),
            // THEMES.md in the set: each theme's newest version and the deletions.
            "themes" => st.themes_heard(&engine.home, &v),
            "heard" => {
                super::heard::take(engine, &mut st, &v, peer);
            }
            _ => {}
        }
        return;
    }
    if v.get("method").is_some() {
        let Ok(req) = serde_json::from_value::<RequestFrame>(v) else { return };
        if crate::server::concurrent(&req.method) {
            let e = engine.clone();
            tokio::spawn(async move {
                let late = crate::engine::Late::new(conn);
                let work = async {
                    let r = call_here(&e, conn, req.method.clone(), req.params, Some(&late)).await;
                    reply_frame(req.id, r)
                };
                late.finish(&e, &req.method, work).await;
            });
        } else {
            engine.hold(conn);
            let r = call_here(engine, conn, req.method, req.params, None).await;
            engine.reply(conn, reply_frame(req.id, r), true);
        }
        return;
    }
    if let Some(name) = v.get("event").and_then(Value::as_str) {
        door::peer_event(engine, peer, name, v.get("data").cloned().unwrap_or(Value::Null));
        return;
    }
    if let Ok(r) = serde_json::from_value::<ReplyFrame>(v) {
        let tx = calls.pending.lock().unwrap_or_else(|p| p.into_inner()).remove(&r.id);
        if let Some(PendingCall { initial_sync, tx }) = tx {
            let res = match (r.ok, r.err) {
                (_, Some(e)) => Err(ApiError::new(e.code, e.message)),
                // Commit the snapshot in wire order. Applying it in the caller task
                // can erase a newer project or thread event the reader already handled.
                (Some(v), None) if initial_sync => match serde_json::from_value::<door::LinkSync>(v) {
                    Ok(s) => {
                        door::apply_sync(engine, peer, conn, s);
                        Ok(Value::Null)
                    }
                    Err(_) => Err(unavailable("The computer sent an invalid initial snapshot.".to_string())),
                },
                (Some(v), None) => Ok(v),
                (None, None) => Ok(Value::Object(Default::default())),
            };
            let _ = tx.send(res);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r28_a_route_to_this_computers_own_address_is_never_tried() {
        let r = |a: &str, added: bool| PeerRoute { address: a.into(), kind: RouteKind::Network, added };
        let routes = vec![r("10.2.0.2:47611", false), r("192.168.1.31:47611", false), r("air.local:47611", true)];
        let own = vec!["10.2.0.2:47611".to_string(), "192.168.1.20:47611".to_string()];
        let left: Vec<String> = not_own(routes.clone(), &own).into_iter().map(|x| x.address).collect();
        assert_eq!(left, vec!["192.168.1.31:47611".to_string(), "air.local:47611".to_string()]);
        // Nothing of its own known (no listener): every route is tried, in its order.
        assert_eq!(not_own(routes.clone(), &[]), routes);
        assert_eq!(OWN_ADDRESS, "that address is this computer's own");
    }

    #[test]
    fn a_hello_needs_the_pq_proof_of_a_member_with_a_key() {
        let (k, _) = lumen_client::pq::PqKey::make();
        let (other, _) = lumen_client::pq::PqKey::make();
        let mut view = list::View::default();
        let member = Member {
            id: "sB".into(),
            kind: MemberKind::Computer,
            name: "b".into(),
            os: None,
            key: Some("k".into()),
            token_hash: None,
            machine: None,
            pq: Some(k.public_b64()),
        };
        view.members.insert(
            "sB".into(),
            list::InList { member, added_at: 1, added_by: "sA".into(), add_id: "x".into() },
        );
        let ex = [3u8; 32];
        let sig = |key: &lumen_client::pq::PqKey, ex: &[u8; 32], role: &str| {
            let mut m = ex.to_vec();
            m.extend_from_slice(role.as_bytes());
            key.sign_b64(lumen_client::pq::CTX_SET_HELLO, &m)
        };
        let good = serde_json::json!({ "pq": sig(&k, &ex, "dial") });
        assert!(pq_hello_check(&view, "sB", &good, &ex, "dial").is_ok());
        // Missing, another key's, another session's, another role's: refused.
        assert!(pq_hello_check(&view, "sB", &serde_json::json!({}), &ex, "dial").is_err());
        assert!(pq_hello_check(&view, "sB", &serde_json::json!({ "pq": sig(&other, &ex, "dial") }), &ex, "dial").is_err());
        assert!(pq_hello_check(&view, "sB", &serde_json::json!({ "pq": sig(&k, &[4; 32], "dial") }), &ex, "dial").is_err());
        assert!(pq_hello_check(&view, "sB", &good, &ex, "listen").is_err());
        // A member without a key (an engine before round 20): nothing asked.
        assert!(pq_hello_check(&view, "sC", &serde_json::json!({}), &ex, "dial").is_ok());
        // Two keys for it: refused whatever it sends.
        view.pq_conflict.insert("sB".into());
        assert!(pq_hello_check(&view, "sB", &good, &ex, "dial").is_err());
    }
}
