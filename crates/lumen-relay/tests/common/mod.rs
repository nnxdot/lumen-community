//! What the relay's tests share: a relay on 127.0.0.1, hosts that echo, and a raw WebSocket client.
#![allow(dead_code)]

use std::{net::SocketAddr, sync::Arc, time::Duration};

use futures_util::{SinkExt, StreamExt};
use lumen_relay::{Server, Settings, StatsHandle};
use lumen_relay_link::{Host, HostKey, HostOptions, HostStatus, Relay, RelayStream, wire};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::oneshot,
    task::JoinHandle,
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

pub struct TestRelay {
    pub addr: SocketAddr,
    pub stats: StatsHandle,
    stop: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<()>>,
}

impl TestRelay {
    pub async fn start(change: impl FnOnce(&mut Settings)) -> TestRelay {
        Self::start_at(SocketAddr::from(([127, 0, 0, 1], 0)), change).await
    }

    pub async fn start_at(listen: SocketAddr, change: impl FnOnce(&mut Settings)) -> TestRelay {
        let mut s = Settings { listen, quiet: true, shutdown_grace: Duration::from_secs(2), ..Settings::default() };
        change(&mut s);
        let server = Server::bind(s).await.expect("bind on 127.0.0.1");
        let addr = server.local_addr().unwrap();
        let stats = server.stats();
        let (tx, rx) = oneshot::channel();
        let task = tokio::spawn(server.run(async {
            let _ = rx.await;
        }));
        TestRelay { addr, stats, stop: Some(tx), task: Some(task) }
    }

    pub fn relay(&self) -> Relay {
        Relay::parse(&format!("ws://{}", self.addr)).unwrap()
    }

    pub fn url(&self, path: &str) -> String {
        format!("ws://{}{path}", self.addr)
    }

    pub async fn stop(mut self) {
        let _ = self.stop.take().unwrap().send(());
        self.task.take().unwrap().await.unwrap();
    }
}

pub fn quick() -> HostOptions {
    HostOptions {
        ping: Duration::from_secs(25),
        min_pause: Duration::from_millis(50),
        max_pause: Duration::from_millis(400),
        backlog: 64,
        ticket: None,
    }
}

pub async fn online(host: &Host) {
    wait_status(host, |s| *s == HostStatus::Online).await;
}

pub async fn wait_status(host: &Host, f: impl Fn(&HostStatus) -> bool) -> HostStatus {
    let mut rx = host.status();
    let found = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            {
                let s = rx.borrow_and_update();
                if f(&s) {
                    return s.clone();
                }
            }
            rx.changed().await.unwrap();
        }
    })
    .await;
    found.expect("the host's status in time")
}

/// A host on the relay whose every stream echoes what it reads.
pub async fn echo_host(relay: Relay) -> (String, JoinHandle<()>) {
    let host = Host::start(relay, HostKey::generate().unwrap(), quick());
    online(&host).await;
    let id = host.host_id().to_string();
    let task = tokio::spawn(async move {
        let mut host = host;
        while let Some(s) = host.accept().await {
            tokio::spawn(echo(s));
        }
    });
    (id, task)
}

pub async fn echo(s: RelayStream) {
    let (mut r, mut w) = tokio::io::split(s);
    let _ = tokio::io::copy(&mut r, &mut w).await;
    let _ = w.shutdown().await;
}

pub async fn wait_until(what: &str, f: impl Fn() -> bool) {
    for _ in 0..500 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("never: {what}");
}

pub type Raw = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// A WebSocket to the relay with nothing of the library's, and extra headers.
pub async fn raw(url: &str, headers: &[(&str, &str)]) -> Raw {
    let mut req = url.into_client_request().unwrap();
    for (k, v) in headers {
        let name = tokio_tungstenite::tungstenite::http::HeaderName::from_bytes(k.as_bytes()).unwrap();
        req.headers_mut().insert(name, v.parse().unwrap());
    }
    connect_async(req).await.expect("upgrade").0
}

/// The close code the relay ends a raw socket with, skipping anything else.
pub async fn close_code(ws: &mut Raw) -> u16 {
    let found = tokio::time::timeout(Duration::from_secs(10), async {
        while let Some(m) = ws.next().await {
            match m {
                Ok(Message::Close(Some(f))) => return u16::from(f.code),
                Ok(Message::Close(None)) => return 1005,
                Ok(_) => continue,
                Err(_) => return 0,
            }
        }
        0
    })
    .await;
    found.expect("a close in time")
}

/// Proves `key` on a raw control socket, as the library does.
pub async fn raw_host(relay: &TestRelay, key: &HostKey) -> Raw {
    let mut ws = raw(&relay.url(wire::HOST_PATH), &[]).await;
    let Some(Ok(Message::Text(t))) = ws.next().await else { panic!("no challenge") };
    let c: wire::Challenge = serde_json::from_str(&t).unwrap();
    let proof = key.prove(&wire::unb64(&c.challenge).unwrap(), "127.0.0.1");
    ws.send(Message::text(serde_json::to_string(&proof).unwrap())).await.unwrap();
    let Some(Ok(Message::Text(t))) = ws.next().await else { panic!("not accepted") };
    assert!(t.contains(key.host_id()));
    ws
}

/// One plain HTTP request; returns the status line and the body.
pub async fn get(addr: SocketAddr, path: &str) -> (String, String) {
    let mut tcp = TcpStream::connect(addr).await.unwrap();
    tcp.write_all(format!("GET {path} HTTP/1.1\r\nHost: relay\r\n\r\n").as_bytes()).await.unwrap();
    let mut out = String::new();
    tcp.read_to_string(&mut out).await.unwrap();
    let (head, body) = out.split_once("\r\n\r\n").unwrap();
    (head.lines().next().unwrap().to_string(), body.to_string())
}

/// Bytes that are not all one value, so a reordering or a lost frame shows.
pub fn pattern(n: usize, seed: u64) -> Vec<u8> {
    let mut x = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}

pub fn tls_pair() -> (Arc<rustls::ServerConfig>, Arc<rustls::ClientConfig>, rcgen::CertifiedKey<rcgen::KeyPair>) {
    let made = rcgen::generate_simple_self_signed(vec!["lumen-next".to_string(), "localhost".to_string()]).unwrap();
    let provider = lumen_tls::provider();
    let cert = rustls::pki_types::CertificateDer::from(made.cert.der().to_vec());
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(made.signing_key.serialize_der().into());
    let server = rustls::ServerConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert.clone()], key)
        .unwrap();
    let mut roots = rustls::RootCertStore::empty();
    roots.add(cert).unwrap();
    let client = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    (Arc::new(server), Arc::new(client), made)
}

/// DER as PEM, with standard base64 made from the URL-safe one.
pub fn pem(label: &str, der: &[u8]) -> String {
    let mut b = wire::b64(der).replace('-', "+").replace('_', "/");
    while !b.len().is_multiple_of(4) {
        b.push('=');
    }
    let lines: Vec<&str> = b.as_bytes().chunks(64).map(|c| std::str::from_utf8(c).unwrap()).collect();
    format!("-----BEGIN {label}-----\n{}\n-----END {label}-----\n", lines.join("\n"))
}
