//! CRYPTO.md "Links", a device and its computer: the post-quantum hybrid on the remote listener, an older build's
//! classic connection still let in, the downgrade guard once a device has connected post-quantum, and the rotation of
//! a token that crossed a classic link. An older build is stood in for by a TLS client with ring's classic provider,
//! which is what every build before round 20 had.

mod common;

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use common::*;
use futures_util::{SinkExt, StreamExt};
use lumen_client::{
    Client, ClientEvent, Keeper, Options, PairLink, RemotePq, RemoteTarget, Target, join::MemberKey, pq::PqKey, remote,
};
use lumen_proto::*;
use tokio_rustls::{
    TlsConnector,
    rustls::{
        self, ClientConfig, DigitallySignedStruct, SignatureScheme,
        client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
        pki_types::{CertificateDer, ServerName, UnixTime},
    },
};
use tokio_tungstenite::{WebSocketStream, client_async, tungstenite::Message};

struct Remote {
    _h: Harness,
    local: Client,
}

impl Remote {
    async fn new() -> Remote {
        let tmp = TempDir::new("pq-links");
        let mut cfg = config(&tmp.path().join("home"), None);
        cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
        cfg.remote_port = Some(0);
        let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
        let h = Harness { tmp, running: Some(running) };
        let (local, _snap, _ev) = h.client().await;
        Remote { _h: h, local }
    }

    /// A code's link: a member device's (the set's), or a guest's.
    async fn link_for(&self, guest: bool) -> PairLink {
        let st = if guest {
            self.local.call::<RemotePairGuest>(Default::default()).await.unwrap()
        } else {
            self.local.call::<RemotePairStart>(Empty {}).await.unwrap()
        };
        let mut link = PairLink::parse(&st.pairing.as_ref().unwrap().link).unwrap();
        link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
        link
    }

    async fn device(&self) -> Device {
        let st = self.local.call::<RemoteGet>(Empty {}).await.unwrap();
        assert_eq!(st.devices.len(), 1, "{:?}", st.devices);
        st.devices[0].clone()
    }

    async fn until_device(&self, what: &str, f: impl Fn(&Device) -> bool) -> Device {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        loop {
            let d = self.device().await;
            if f(&d) {
                return d;
            }
            assert!(tokio::time::Instant::now() < deadline, "timed out waiting for: {what}: {d:?}");
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }
}

/// An older build's certificate check: the pin only, as REMOTE.md says.
#[derive(Debug)]
struct Pin([u8; 32]);

impl ServerCertVerifier for Pin {
    fn verify_server_cert(
        &self,
        c: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if remote::sha256(c.as_ref()) == self.0 {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::General("another certificate".into()))
        }
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.3 only".into()))
    }
    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let algs = rustls::crypto::ring::default_provider().signature_verification_algorithms;
        rustls::crypto::verify_tls13_signature(m, c, d, &algs)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::crypto::ring::default_provider().signature_verification_algorithms.supported_schemes()
    }
}

type Classic = WebSocketStream<tokio_rustls::client::TlsStream<tokio::net::TcpStream>>;

/// A connection as an older build makes it: classic key exchange only (X25519, P-256, P-384).
async fn classic(link: &PairLink) -> Classic {
    let config = ClientConfig::builder_with_provider(lumen_tls::classic_provider())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Pin(link.fingerprint)))
        .with_no_client_auth();
    let tcp = tokio::net::TcpStream::connect(&link.addresses[0]).await.unwrap();
    let tls = TlsConnector::from(Arc::new(config))
        .connect(ServerName::try_from("lumen-next").unwrap(), tcp)
        .await
        .unwrap();
    assert!(!lumen_tls::is_pq(tls.get_ref().1), "an older build's TLS is classic");
    client_async("wss://lumen-next/v1", tls).await.unwrap().0
}

/// One request, its reply as JSON.
async fn ask<S>(ws: &mut WebSocketStream<S>, method: &str, params: serde_json::Value) -> serde_json::Value
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let frame = serde_json::json!({ "id": 1, "method": method, "params": params });
    ws.send(Message::Text(frame.to_string().into())).await.unwrap();
    loop {
        match tokio::time::timeout(Duration::from_secs(10), ws.next()).await.expect("an answer") {
            Some(Ok(Message::Text(t))) => {
                let v: serde_json::Value = serde_json::from_str(&t).unwrap();
                if v.get("id").is_some() {
                    return v;
                }
            }
            Some(Ok(_)) => continue,
            other => panic!("no answer to {method}: {other:?}"),
        }
    }
}

fn client() -> serde_json::Value {
    serde_json::json!({ "name": "old-phone", "version": "0.1.0" })
}

fn hello(token: &str, rotate: bool) -> serde_json::Value {
    serde_json::json!({ "token": token, "client": client(), "rotate": rotate })
}

/// Pairs as an older build would: classic TLS, then `pair`. Its token, and the connection (still open).
async fn pair_classic(r: &Remote, guest: bool) -> (PairLink, String, Classic) {
    let link = r.link_for(guest).await;
    let mut ws = classic(&link).await;
    let v = ask(
        &mut ws,
        "pair",
        serde_json::json!({ "code": link.code, "device": { "name": "Old Fold", "os": "android" }, "client": client() }),
    )
    .await;
    let token = v["ok"]["token"].as_str().unwrap_or_else(|| panic!("paired: {v}")).to_string();
    assert_eq!(v["ok"]["engine"]["pq"], false, "the pair reply says the connection is classic");
    (link, token, ws)
}

fn target(link: &PairLink, token: &str) -> RemoteTarget {
    RemoteTarget { addresses: link.addresses.clone(), fingerprint: link.fingerprint, token: token.into(), relay: None, pq: Default::default() }
}

fn opts(target: RemoteTarget, keeper: Keeper) -> Options {
    Options {
        client_name: "phone".into(),
        target: Target::Remote(target),
        retry_first: Duration::from_millis(100),
        retry_most: Duration::from_millis(400),
        keeper,
        ..Options::default()
    }
}

/// A hybrid hello straight to the listener: the reply.
async fn hello_pq(link: &PairLink, token: &str, rotate: bool) -> serde_json::Value {
    let (mut ws, pq) = remote::open_one(&link.addresses[0], link.fingerprint).await.unwrap();
    assert!(pq, "this build's TLS is post-quantum");
    ask(&mut ws, "hello", hello(token, rotate)).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_device_of_this_build_is_post_quantum_and_listed_so() {
    let r = Remote::new().await;
    let link = r.link_for(false).await;
    let dev = DeviceHello { name: "Fold".into(), os: DeviceOs::Android };
    let (c, paired, _snap, _rx) = Client::pair_with(link.clone(), dev, opts(target(&link, ""), Keeper::default()))
        .await
        .expect("pairs");
    assert_eq!(c.pq(), Some(true), "the client says its connection is post-quantum");
    let d = r.until_device("listed as post-quantum", |d| d.online && d.pq == Some(true)).await;
    assert!(d.pq_seen && d.pq_refused_at.is_none());
    // Hello's reply says it to the device too.
    let v = hello_pq(&link, &paired.target.token, true).await;
    assert_eq!(v["ok"]["engine"]["pq"], true, "{v}");
    assert!(v["ok"].get("newToken").is_none(), "a token issued post-quantum is not rotated: {v}");
    // This computer's own app has no TLS: no pq said.
    assert!(r.local.pq().is_none());
    c.close();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_older_device_gets_in_classic_and_is_shown_as_not_yet() {
    let r = Remote::new().await;
    let (link, token, _ws) = pair_classic(&r, false).await;
    let d = r.until_device("online, classic", |d| d.online).await;
    assert_eq!(d.pq, Some(false));
    assert!(!d.pq_seen, "never post-quantum: shown as Not post-quantum yet");
    // And it says hello again, classic, as often as it likes: an older build keeps working.
    for _ in 0..2 {
        let mut ws = classic(&link).await;
        let v = ask(&mut ws, "hello", hello(&token, false)).await;
        assert_eq!(v["ok"]["engine"]["pq"], false, "{v}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_guard_refuses_classic_once_the_device_was_post_quantum() {
    let r = Remote::new().await;
    let (link, token, ws) = pair_classic(&r, false).await;
    drop(ws);
    // The device updates: its next connection is post-quantum (no rotation asked, so the token stays).
    let v = hello_pq(&link, &token, false).await;
    assert_eq!(v["ok"]["engine"]["pq"], true, "{v}");
    r.until_device("seen post-quantum", |d| d.pq_seen).await;
    // Then a classic hello with the same token: refused, as `unavailable` (an older build keeps its pairing and tries
    // again quietly), and the card says so in her words.
    let mut ws = classic(&link).await;
    let v = ask(&mut ws, "hello", hello(&token, false)).await;
    assert_eq!(v["err"]["code"], "unavailable", "{v}");
    assert_eq!(v["err"]["message"], lumen_engine::pq::REFUSED);
    let d = r.until_device("the refusal shown", |d| d.pq_refused_at.is_some()).await;
    assert!(d.pq_seen);
    // Post-quantum again: let in, and the note goes.
    let v = hello_pq(&link, &token, false).await;
    assert!(v.get("ok").is_some(), "{v}");
    r.until_device("the note gone", |d| d.pq_refused_at.is_none()).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_token_that_crossed_a_classic_link_is_rotated_and_the_old_one_dies() {
    let r = Remote::new().await;
    // A guest's token: a member device's is signed into the set's list (below).
    let (link, old, ws) = pair_classic(&r, true).await;
    drop(ws);
    // The device's own storage, as the phone's pairing.json is.
    let kept: Arc<Mutex<String>> = Arc::new(Mutex::new(old.clone()));
    let (k1, k2) = (kept.clone(), kept.clone());
    let keeper = Keeper {
        load: Some(Arc::new(move || Some(k1.lock().unwrap().clone()))),
        save: Some(Arc::new(move |t: &str| {
            *k2.lock().unwrap() = t.to_string();
            true
        })),
    };
    let (c, _snap, _rx) = Client::connect(opts(target(&link, &old), keeper)).await.expect("connects");
    assert_eq!(c.pq(), Some(true));
    let new = kept.lock().unwrap().clone();
    assert_ne!(new, old, "a new token was given inside the post-quantum session and kept");
    // device.tokenSaved has gone (connect returns after the handshake, which waited for it): the old one is dead,
    // on a post-quantum connection too, and the new one works.
    let v = hello_pq(&link, &old, false).await;
    assert_eq!(v["err"]["code"], "unauthorized", "the old token is dead: {v}");
    let v = hello_pq(&link, &new, true).await;
    assert!(v.get("ok").is_some() && v["ok"].get("newToken").is_none(), "the new one works, and is not rotated: {v}");
    // A recording of the old classic session holds only the old token: it opens nothing, classic or not.
    let mut ws = classic(&link).await;
    let v = ask(&mut ws, "hello", hello(&old, false)).await;
    assert!(v.get("err").is_some(), "{v}");
    c.close();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lost_confirmation_keeps_the_old_token_until_the_new_one_is_used() {
    let r = Remote::new().await;
    let (link, old, ws) = pair_classic(&r, true).await;
    drop(ws);
    // A rotation whose `device.tokenSaved` never came (the app stopped as it was writing).
    let v = hello_pq(&link, &old, true).await;
    let first = v["ok"]["newToken"].as_str().expect("a new token").to_string();
    // The old one still works, and the next hello is given another new one (the first was never confirmed).
    let v = hello_pq(&link, &old, true).await;
    let second = v["ok"]["newToken"].as_str().expect("another new token").to_string();
    assert_ne!(first, second);
    let v = hello_pq(&link, &first, false).await;
    assert_eq!(v["err"]["code"], "unauthorized", "only the newest waits: {v}");
    // A hello with the newest takes it, and the old one dies.
    let v = hello_pq(&link, &second, false).await;
    assert!(v.get("ok").is_some(), "{v}");
    let v = hello_pq(&link, &old, false).await;
    assert_eq!(v["err"]["code"], "unauthorized", "{v}");
    // A hello that asks for none (an older shell, or the shell's quick check) never gets one.
    let (link2, old2) = (link.clone(), second.clone());
    let v = hello_pq(&link2, &old2, false).await;
    assert!(v["ok"].get("newToken").is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_member_device_s_token_is_not_rotated_here() {
    // A member device's token is taken on every computer of the set by the hash its signed add carries, and the
    // first valid add wins in every build (set/list.rs): a token changed here alone would be refused on the set's
    // other computers, which a phone falls back to. So it is left as it is, and CRYPTO.md says so.
    let r = Remote::new().await;
    let (link, old, ws) = pair_classic(&r, false).await;
    drop(ws);
    let v = hello_pq(&link, &old, true).await;
    assert!(v.get("ok").is_some() && v["ok"].get("newToken").is_none(), "{v}");
    let v = hello_pq(&link, &old, false).await;
    assert!(v.get("ok").is_some(), "the token still works: {v}");
}

/// R20-JOIN (CRYPTO.md "Links", "What is left classic"): a member device's token is not rotated, but once the device
/// has a post-quantum key (lane ids) the engine needs its proof on every hello. So the token a classic pairing
/// carried, recorded and later read, no longer gets in alone once both ends are updated: not over the hybrid, not over
/// classic TLS. The token with the device's proof does.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_member_device_s_old_token_alone_is_refused_once_its_pq_key_is_known() {
    let r = Remote::new().await;
    // Paired before round 20: classic TLS, no post-quantum key. A member of the set; its token is not rotated.
    let (link, old, ws) = pair_classic(&r, false).await;
    drop(ws);
    let v = hello_pq(&link, &old, false).await;
    assert!(v.get("ok").is_some(), "before the device has a key its token alone works: {v}");
    // Both updated: the phone makes its key and connects with its old token and its proof.
    let key = Arc::new(PqKey::make().0);
    let with_key = RemoteTarget { pq: RemotePq { key: Some(key.clone()), engine: None }, ..target(&link, &old) };
    let (phone, mut rx) = Client::start(opts(with_key.clone(), Keeper::default()));
    connected(&mut rx).await.expect("the updated phone connects with its token and its proof");
    // As its shell does: the member key, then the post-quantum key into the set (`set.pqkey`).
    let id = r.device().await.id;
    let mk = MemberKey::make();
    phone.call::<SetKey>(SetKeyParams { key: mk.public_b64() }).await.unwrap();
    let draft = phone
        .call::<SetPqKey>(SetPqKeyParams { key: key.public_b64(), statement: None })
        .await
        .unwrap()
        .statement
        .expect("a draft");
    let signed = mk.sign_pqkey(draft, &id, &key).unwrap();
    phone.call::<SetPqKey>(SetPqKeyParams { key: key.public_b64(), statement: Some(signed) }).await.unwrap();
    phone.close();
    // The old token alone, over the hybrid: refused (`conflict`, so a real phone keeps its pairing), not rotated.
    let v = hello_pq(&link, &old, true).await;
    assert_eq!(v["err"]["code"], "conflict", "the token alone is refused: {v}");
    assert!(v["err"]["message"].as_str().unwrap_or("").contains("post-quantum"), "{v}");
    // The old token alone, over classic TLS as it was recorded: refused too.
    let mut ws = classic(&link).await;
    let v = ask(&mut ws, "hello", hello(&old, false)).await;
    assert!(v.get("ok").is_none(), "the token alone over classic TLS is refused: {v}");
    // The token with the device's proof: let in.
    let (phone, mut rx) = Client::start(opts(with_key, Keeper::default()));
    connected(&mut rx).await.expect("the token with its proof gets in");
    assert_eq!(phone.pq(), Some(true));
    phone.close();
}

/// The first try of a client: connected, or how it was refused.
async fn connected(rx: &mut tokio::sync::mpsc::UnboundedReceiver<ClientEvent>) -> Result<(), String> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        match tokio::time::timeout_at(deadline, rx.recv()).await {
            Ok(Some(ClientEvent::Reconnected(_))) => return Ok(()),
            Ok(Some(ClientEvent::Unreachable(e))) => return Err(format!("{e:?}")),
            Ok(Some(ClientEvent::Refused)) => return Err("refused".into()),
            Ok(Some(_)) => continue,
            _ => return Err("no answer".into()),
        }
    }
}
