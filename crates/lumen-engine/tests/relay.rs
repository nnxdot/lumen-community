//! The relay wired in (docs/RELAY.md, REMOTE.md "A relay"): the engine keeps a host connection to a relay on
//! 127.0.0.1 and serves each stream through it as a connection on its remote listener; a device pairs and connects
//! through it when the link's own addresses do not answer, and goes back to them when they do. All on 127.0.0.1 with
//! port 0, the relay in this process, temp data folders in the system temp folder.

mod common;

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use common::*;
use lumen_client::{Client, ClientEvent, Error, Options, PairLink, Route};
use lumen_proto::*;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::watch,
};

/// A relay on 127.0.0.1 that can be stopped and started again on the same port.
struct TestRelay {
    addr: SocketAddr,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl TestRelay {
    async fn start_at(addr: SocketAddr) -> TestRelay {
        Self::start_with(addr, |_| {}).await
    }
    async fn start_with(addr: SocketAddr, change: impl FnOnce(&mut lumen_relay::Settings)) -> TestRelay {
        let mut s = lumen_relay::Settings {
            listen: addr,
            quiet: true,
            shutdown_grace: Duration::from_millis(500),
            ..Default::default()
        };
        change(&mut s);
        let server = lumen_relay::Server::bind(s).await.expect("the relay binds");
        let addr = server.local_addr().unwrap();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(server.run(async {
            let _ = rx.await;
        }));
        TestRelay { addr, stop: Some(tx), task: Some(task) }
    }
    async fn start() -> TestRelay {
        Self::start_at(SocketAddr::from(([127, 0, 0, 1], 0))).await
    }
    fn address(&self) -> String {
        format!("ws://{}", self.addr)
    }
    async fn stop(mut self) {
        let _ = self.stop.take().unwrap().send(());
        let _ = self.task.take().unwrap().await;
    }
}

/// A port nothing listens on.
async fn dead_address() -> String {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = l.local_addr().unwrap();
    drop(l);
    a.to_string()
}

/// A TCP proxy on 127.0.0.1 that can be cut (its port closed and every connection through it dropped) and opened
/// again on the same port; with `tap`, it records what passes each way, per connection.
struct Proxy {
    addr: SocketAddr,
    stop: watch::Sender<bool>,
    task: tokio::task::JoinHandle<()>,
}

type Tap = Arc<Mutex<Vec<(Vec<u8>, Vec<u8>)>>>;

impl Proxy {
    async fn start(listen: SocketAddr, to: SocketAddr, tap: Option<Tap>) -> Proxy {
        let l = TcpListener::bind(listen).await.unwrap();
        let addr = l.local_addr().unwrap();
        let (stop, rx) = watch::channel(false);
        let task = tokio::spawn(async move {
            let mut conns = tokio::task::JoinSet::new();
            let mut rx2 = rx.clone();
            loop {
                tokio::select! {
                    a = l.accept() => {
                        let Ok((inbound, _)) = a else { break };
                        let tap = tap.clone();
                        let mut stop = rx.clone();
                        conns.spawn(async move {
                            let Ok(outbound) = TcpStream::connect(to).await else { return };
                            let slot = tap.as_ref().map(|t| {
                                let mut t = t.lock().unwrap();
                                t.push((Vec::new(), Vec::new()));
                                t.len() - 1
                            });
                            let (mut ir, mut iw) = inbound.into_split();
                            let (mut or, mut ow) = outbound.into_split();
                            let t1 = tap.clone();
                            let up = async move {
                                let mut b = vec![0u8; 16 * 1024];
                                while let Ok(n) = ir.read(&mut b).await {
                                    if n == 0 { break }
                                    if let (Some(t), Some(i)) = (&t1, slot) { t.lock().unwrap()[i].0.extend_from_slice(&b[..n]); }
                                    if ow.write_all(&b[..n]).await.is_err() { break }
                                }
                                let _ = ow.shutdown().await;
                            };
                            let t2 = tap.clone();
                            let down = async move {
                                let mut b = vec![0u8; 16 * 1024];
                                while let Ok(n) = or.read(&mut b).await {
                                    if n == 0 { break }
                                    if let (Some(t), Some(i)) = (&t2, slot) { t.lock().unwrap()[i].1.extend_from_slice(&b[..n]); }
                                    if iw.write_all(&b[..n]).await.is_err() { break }
                                }
                                let _ = iw.shutdown().await;
                            };
                            tokio::select! {
                                _ = async { tokio::join!(up, down) } => {}
                                _ = stop.wait_for(|s| *s) => {}
                            }
                        });
                    }
                    _ = rx2.wait_for(|s| *s) => break,
                }
            }
            conns.abort_all();
        });
        Proxy { addr, stop, task }
    }
    /// Closes the port and drops every connection through it.
    async fn cut(self) -> SocketAddr {
        let _ = self.stop.send(true);
        let _ = self.task.await;
        self.addr
    }
}

/// An engine with its remote listener on 127.0.0.1 and a relay set; returns once it is online at the relay.
struct Host {
    h: Harness,
    local: Client,
    ev: Events,
}

async fn host(relay: &TestRelay) -> Host {
    let h = Harness::with(|c| {
        c.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
        c.remote_port = Some(0);
    })
    .await;
    let (local, _snap, mut ev) = h.client().await;
    let st =
        local.call::<RemoteSet>(RemoteSetParams { enabled: Some(true), relay: Some(relay.address()) }).await.unwrap();
    let r = st.relay.expect("the relay is set");
    assert_eq!(r.address, relay.address());
    assert_eq!(r.host_id.len(), 32);
    if r.reach != RelayReach::Online {
        ev.until(
            |e| matches!(e, Event::Remote(x) if x.remote.relay.as_ref().is_some_and(|r| r.reach == RelayReach::Online)),
        )
        .await;
    }
    Host { h, local, ev }
}

impl Host {
    async fn link(&self) -> (PairLink, RemoteState) {
        let st = self.local.call::<RemotePairStart>(Empty {}).await.unwrap();
        (PairLink::parse(&st.pairing.as_ref().unwrap().link).unwrap(), st)
    }
    async fn remote(&self) -> RemoteState {
        self.local.call::<RemoteGet>(Empty {}).await.unwrap()
    }
}

fn device_opts() -> Options {
    Options {
        client_name: "phone".into(),
        retry_first: Duration::from_millis(100),
        retry_most: Duration::from_millis(400),
        ..Options::default()
    }
}

async fn pair(link: PairLink, opts: Options) -> Result<(Client, lumen_client::Paired, Events), Error> {
    let dev = DeviceHello { name: "Fold".into(), os: DeviceOs::Android };
    let (c, p, _s, rx) = Client::pair_with(link, dev, opts).await?;
    Ok((c, p, Events(rx)))
}

async fn until_route(c: &Client, want: impl Fn(&Route) -> bool) -> Route {
    for _ in 0..400 {
        if let Some(r) = c.route()
            && want(&r)
        {
            return r;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("never reached the route; it is {:?}", c.route());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_device_pairs_through_the_relay_only_and_a_thread_streams() {
    let relay = TestRelay::start().await;
    let mut h = host(&relay).await;
    let (mut link, _st) = h.link().await;
    let lr = link.relay.clone().expect("the link carries the relay");
    assert_eq!(lr.address, relay.address());
    assert_eq!(Some(lr.host_id.clone()), h.remote().await.relay.map(|r| r.host_id));
    // None of the link's own addresses answers: only the relay is left.
    link.addresses = vec![dead_address().await];
    let (dev, paired, mut dev_ev) = pair(link, device_opts()).await.unwrap();
    assert_eq!(dev.route(), Some(Route::Relay));
    assert_eq!(paired.target.relay.as_ref(), Some(&lr));
    h.ev.until(|e| matches!(e, Event::Remote(x) if x.remote.devices.iter().any(|d| d.online))).await;

    // A thread started on the computer streams to the device through the relay.
    let tid = h.local.create_thread(create(None, Access::FullAccess, "run the command")).await.unwrap();
    dev.open_thread(&tid).await.unwrap();
    let evs = dev_ev.until_run_ends(&tid).await;
    let lines: usize =
        evs.iter().filter_map(|e| if let Event::StepOutput(o) = e { Some(o.lines.len()) } else { None }).sum();
    assert!(lines > 0, "no output came through the relay");
    assert!(last_agent_entry(&evs).is_some_and(|a| a.state == AgentEntryState::Done));
    // And a message from the device reaches the agent.
    assert!(!dev.send(&tid, "thanks from the relay").await.unwrap());
    let evs = dev_ev.until_run_ends(&tid).await;
    assert!(last_agent_entry(&evs).unwrap().text.contains("You said: thanks from the relay"));
    dev.close();
    h.h.shutdown().await;
    relay.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_device_comes_back_after_the_relay_restarts() {
    let relay = TestRelay::start().await;
    let mut h = host(&relay).await;
    let (mut link, _) = h.link().await;
    link.addresses = vec![dead_address().await];
    let (dev, _paired, mut dev_ev) = pair(link, device_opts()).await.unwrap();
    let addr = relay.addr;
    relay.stop().await;
    dev_ev.until_any(|e| matches!(e, ClientEvent::Disconnected)).await;
    h.ev.until(
        |e| matches!(e, Event::Remote(x) if x.remote.relay.as_ref().is_some_and(|r| r.reach == RelayReach::Waiting)),
    )
    .await;
    let st = h.remote().await.relay.unwrap();
    assert_eq!((st.reach, st.problem), (RelayReach::Waiting, Some(RelayProblem::Unreachable)));
    assert!(st.retry_at.is_some());
    // The relay starts again on the same port; the engine is online there again, and the device back, by themselves.
    let relay = TestRelay::start_at(addr).await;
    dev_ev.until_any(|e| matches!(e, ClientEvent::Reconnected(_))).await;
    assert_eq!(dev.route(), Some(Route::Relay));
    assert_eq!(h.remote().await.relay.unwrap().reach, RelayReach::Online);
    let tid = h.local.create_thread(create(None, Access::FullAccess, "hello again")).await.unwrap();
    dev.open_thread(&tid).await.unwrap();
    let evs = dev_ev.until_run_ends(&tid).await;
    assert!(last_agent_entry(&evs).unwrap().text.contains("You said: hello again"));
    dev.close();
    h.h.shutdown().await;
    relay.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_relay_when_the_direct_address_stops_answering_and_back_when_it_can() {
    let relay = TestRelay::start().await;
    let mut h = host(&relay).await;
    let (mut link, st) = h.link().await;
    let engine_addr: SocketAddr = format!("127.0.0.1:{}", st.port.unwrap()).parse().unwrap();
    // The device's direct address is a proxy to the listener, so the test can make it stop answering.
    let proxy = Proxy::start("127.0.0.1:0".parse().unwrap(), engine_addr, None).await;
    link.addresses = vec![proxy.addr.to_string()];
    let opts = Options { relay_keepalive: Duration::from_millis(300), ..device_opts() };
    let (dev, _paired, mut dev_ev) = pair(link, opts).await.unwrap();
    assert_eq!(dev.route(), Some(Route::Direct(proxy.addr.to_string())));

    // The network goes: the device falls back to the relay by itself.
    let at = proxy.cut().await;
    dev_ev.until_any(|e| matches!(e, ClientEvent::Disconnected)).await;
    until_route(&dev, |r| *r == Route::Relay).await;
    let tid = h.local.create_thread(create(None, Access::FullAccess, "over the relay")).await.unwrap();
    dev.open_thread(&tid).await.unwrap();
    let evs = dev_ev.until_run_ends(&tid).await;
    assert!(last_agent_entry(&evs).unwrap().text.contains("You said: over the relay"));

    // It comes back: the device's keepalive finds it and goes back to the network.
    let proxy = Proxy::start(at, engine_addr, None).await;
    until_route(&dev, |r| matches!(r, Route::Direct(_))).await;
    dev_ev.until_any(|e| matches!(e, ClientEvent::Reconnected(_))).await;
    assert!(dev.open_thread(&tid).await.is_ok());
    dev.close();
    proxy.cut().await;
    h.h.shutdown().await;
    relay.stop().await;
}

/// The WebSocket frames in one direction of a recorded connection, after its HTTP head: (opcode, payload unmasked).
fn frames(bytes: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let Some(head) = bytes.windows(4).position(|w| w == b"\r\n\r\n") else { return vec![] };
    let mut b = &bytes[head + 4..];
    let mut out = Vec::new();
    while b.len() >= 2 {
        let op = b[0] & 0x0f;
        let masked = b[1] & 0x80 != 0;
        let (mut len, mut p) = ((b[1] & 0x7f) as usize, 2);
        if len == 126 {
            len = u16::from_be_bytes([b[2], b[3]]) as usize;
            p = 4;
        } else if len == 127 {
            len = u64::from_be_bytes(b[2..10].try_into().unwrap()) as usize;
            p = 10;
        }
        let mask = if masked {
            let m = [b[p], b[p + 1], b[p + 2], b[p + 3]];
            p += 4;
            Some(m)
        } else {
            None
        };
        if b.len() < p + len {
            break;
        }
        let mut payload = b[p..p + len].to_vec();
        if let Some(m) = mask {
            for (i, x) in payload.iter_mut().enumerate() {
                *x ^= m[i % 4];
            }
        }
        out.push((op, payload));
        b = &b[p + len..];
    }
    out
}

/// Whether bytes are whole TLS records, one after another.
fn tls_records(mut b: &[u8]) -> bool {
    while !b.is_empty() {
        if b.len() < 5 || !matches!(b[0], 20..=23) || b[1] != 3 {
            return false;
        }
        let len = u16::from_be_bytes([b[3], b[4]]) as usize;
        if b.len() < 5 + len {
            return false;
        }
        b = &b[5 + len..];
    }
    true
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_relay_sees_only_tls_records_and_never_a_word() {
    let relay = TestRelay::start().await;
    let mut h = host(&relay).await;
    let (mut link, _) = h.link().await;
    // The device reaches the relay through a tap that records every byte of its connection, both ways.
    let tap: Tap = Arc::default();
    let proxy = Proxy::start("127.0.0.1:0".parse().unwrap(), relay.addr, Some(tap.clone())).await;
    link.addresses = vec![dead_address().await];
    let code = link.code.clone();
    link.relay.as_mut().unwrap().address = format!("ws://{}", proxy.addr);
    let (dev, paired, mut dev_ev) = pair(link, device_opts()).await.unwrap();
    let tid = h.local.create_thread(create(None, Access::FullAccess, "the secret word is periwinkle")).await.unwrap();
    dev.open_thread(&tid).await.unwrap();
    dev_ev.until_run_ends(&tid).await;
    dev.close();
    tokio::time::sleep(Duration::from_millis(200)).await;
    proxy.cut().await;

    let recorded = tap.lock().unwrap().clone();
    assert!(!recorded.is_empty());
    let words: [&[u8]; 4] = [b"periwinkle", paired.target.token.as_bytes(), code.as_bytes(), b"You said"];
    for (up, down) in &recorded {
        for dir in [up, down] {
            let fs = frames(dir);
            let texts: Vec<String> =
                fs.iter().filter(|(op, _)| *op == 1).map(|(_, p)| String::from_utf8_lossy(p).into_owned()).collect();
            assert!(texts.iter().all(|t| t == r#"{"joined":true}"#), "text the relay could read: {texts:?}");
            let binary: Vec<u8> = fs.iter().filter(|(op, _)| *op == 2).flat_map(|(_, p)| p.clone()).collect();
            assert!(tls_records(&binary), "a binary frame that is not TLS records");
            for w in words {
                assert!(!dir.windows(w.len()).any(|x| x == w), "{} on the wire", String::from_utf8_lossy(w));
                assert!(!binary.windows(w.len()).any(|x| x == w), "{} in a frame", String::from_utf8_lossy(w));
            }
        }
    }
    assert!(recorded.iter().any(|(up, _)| frames(up).iter().any(|(op, _)| *op == 2)), "nothing went through the tap");
    h.h.shutdown().await;
    relay.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_wrong_fingerprint_through_the_relay_is_refused() {
    let relay = TestRelay::start().await;
    let mut h = host(&relay).await;
    let (mut link, _) = h.link().await;
    link.addresses = vec![dead_address().await];
    let mut wrong = link.clone();
    wrong.fingerprint[0] ^= 1;
    let r = pair(wrong, device_opts()).await;
    assert!(matches!(r, Err(Error::WrongCertificate)), "{:?}", r.err());
    // Nothing was sent to the engine: the code still works.
    let (dev, _, _) = pair(link, device_opts()).await.unwrap();
    assert_eq!(dev.route(), Some(Route::Relay));
    dev.close();
    h.h.shutdown().await;
    relay.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_relay_is_a_setting_off_by_default_and_follows_the_listener() {
    let relay = TestRelay::start().await;
    let h = Harness::with(|c| {
        c.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
        c.remote_port = Some(0);
    })
    .await;
    let (local, _s, mut ev) = h.client().await;
    let engine = h.engine().engine.clone();
    // Off by default: nothing kept, no relay in the state or the link.
    let st = local.call::<RemotePairStart>(Empty {}).await.unwrap();
    assert!(st.relay.is_none() && !engine.relay_kept());
    assert!(PairLink::parse(&st.pairing.unwrap().link).unwrap().relay.is_none());
    // A bad address, and a plain one away from this network, are refused.
    for bad in ["not a relay", "ws://relay.example", "wss://relay.example/v1"] {
        let r = local.call::<RemoteSet>(RemoteSetParams { enabled: None, relay: Some(bad.into()) }).await;
        assert!(matches!(r, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{bad}: {r:?}");
    }
    // Set: online; the key is the user's only.
    local.call::<RemoteSet>(RemoteSetParams { enabled: None, relay: Some(relay.address()) }).await.unwrap();
    ev.until(
        |e| matches!(e, Event::Remote(x) if x.remote.relay.as_ref().is_some_and(|r| r.reach == RelayReach::Online)),
    )
    .await;
    assert_private(&h.home().join("relay-key.der"));
    assert!(engine.relay_kept());
    // The listener off: no host connection, the relay kept as a setting and shown as off.
    let st = local.call::<RemoteSet>(RemoteSetParams { enabled: Some(false), relay: None }).await.unwrap();
    assert_eq!(st.relay.as_ref().map(|r| r.reach), Some(RelayReach::Off));
    assert!(!engine.relay_kept());
    // On again: online again with the same host id.
    let id = st.relay.unwrap().host_id;
    local.call::<RemoteSet>(RemoteSetParams { enabled: Some(true), relay: None }).await.unwrap();
    ev.until(
        |e| matches!(e, Event::Remote(x) if x.remote.relay.as_ref().is_some_and(|r| r.reach == RelayReach::Online)),
    )
    .await;
    assert_eq!(local.call::<RemoteGet>(Empty {}).await.unwrap().relay.unwrap().host_id, id);
    // Cleared: nothing kept, the relay gone from the state.
    let st = local.call::<RemoteSet>(RemoteSetParams { enabled: None, relay: Some(String::new()) }).await.unwrap();
    assert!(st.relay.is_none() && !engine.relay_kept());
    relay.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_idle_device_is_kept_by_its_keepalive_and_cut_without_it() {
    // A relay that closes a stream after one second without a byte (its default is ten minutes).
    let relay =
        TestRelay::start_with(SocketAddr::from(([127, 0, 0, 1], 0)), |s| s.stream_idle = Duration::from_secs(1)).await;
    let mut h = host(&relay).await;
    let (mut link, _) = h.link().await;
    link.addresses = vec![dead_address().await];
    // A ping every 300 ms: still connected after two and a half idle times.
    let (kept, _, mut kept_ev) =
        pair(link.clone(), Options { relay_keepalive: Duration::from_millis(300), ..device_opts() }).await.unwrap();
    // Without (a keepalive far off): cut at the relay's idle time.
    let (link2, _) = h.link().await;
    let mut link2 = link2;
    link2.addresses = link.addresses.clone();
    let (cut, _, mut cut_ev) =
        pair(link2, Options { relay_keepalive: Duration::from_secs(3600), ..device_opts() }).await.unwrap();
    let dropped =
        tokio::time::timeout(Duration::from_millis(2500), cut_ev.until_any(|e| matches!(e, ClientEvent::Disconnected)))
            .await;
    assert!(dropped.is_ok(), "the relay did not close the quiet stream");
    tokio::time::sleep(Duration::from_millis(200)).await;
    let gone: Vec<_> =
        std::iter::from_fn(|| kept_ev.0.try_recv().ok()).filter(|e| matches!(e, ClientEvent::Disconnected)).collect();
    assert!(gone.is_empty() && kept.is_connected(), "the keepalive did not keep the stream");
    kept.close();
    cut.close();
    h.h.shutdown().await;
    relay.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn foreground_network_change_finds_direct_route_before_next_relay_ping() {
    let relay = TestRelay::start().await;
    let mut h = host(&relay).await;
    let (mut link, st) = h.link().await;
    let engine_addr = format!("127.0.0.1:{}", st.port.unwrap()).parse().unwrap();
    let address = dead_address().await;
    link.addresses = vec![address.clone()];
    let opts = Options { relay_keepalive: Duration::from_secs(240), ..device_opts() };
    let (dev, _, _events) = pair(link, opts).await.unwrap();
    assert_eq!(dev.route(), Some(Route::Relay));
    dev.set_paused(true);
    let proxy = Proxy::start(address.parse().unwrap(), engine_addr, None).await;
    dev.network_changed().await;
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(dev.route(), Some(Route::Relay));
    dev.set_paused(false);
    tokio::join!(dev.network_changed(), dev.network_changed());
    until_route(&dev, |r| matches!(r, Route::Direct(_))).await;
    assert!(dev.check(Duration::from_secs(3)).await);
    dev.close();
    proxy.cut().await;
    h.h.shutdown().await;
    relay.stop().await;
}
