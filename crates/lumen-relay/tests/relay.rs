//! The relay and the library together, on 127.0.0.1.

mod common;

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use common::*;
use futures_util::{SinkExt, StreamExt};
use lumen_relay_link::{Error, Host, HostKey, HostStatus, Relay, dial, wire, wire::code};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
use tokio_tungstenite::tungstenite::Message;

/// The relay's error behind an io::Error from a stream.
fn relay_error(e: &std::io::Error) -> Option<Error> {
    e.get_ref().and_then(|i| i.downcast_ref::<Error>()).cloned()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn bytes_pass_both_ways_unchanged_and_in_order() {
    let relay = TestRelay::start(|s| {
        s.host_bytes_per_second = 0;
        s.host_bytes_per_day = 0;
    })
    .await;
    let mut host = Host::start(relay.relay(), HostKey::generate().unwrap(), quick());
    online(&host).await;
    let id = host.host_id().to_string();

    let device = tokio::spawn({
        let r = relay.relay();
        async move { dial(&r, &id).await }
    });
    let at_host = host.accept().await.unwrap();
    let mut at_device = device.await.unwrap().unwrap();
    let (mut hr, mut hw) = tokio::io::split(at_host);

    at_device.write_all(b"hello").await.unwrap();
    let mut buf = [0u8; 5];
    hr.read_exact(&mut buf).await.unwrap();
    assert_eq!(&buf, b"hello");
    hw.write_all(b"there").await.unwrap();
    at_device.read_exact(&mut buf).await.unwrap();
    assert_eq!(&buf, b"there");

    // 24 MiB each way at once, in writes of odd sizes.
    const N: usize = 24 << 20;
    let up = pattern(N, 1);
    let down = pattern(N, 2);
    let (mut dr, mut dw) = tokio::io::split(at_device);
    let started = Instant::now();
    let w1 = tokio::spawn({
        let up = up.clone();
        async move {
            for chunk in up.chunks(100_003) {
                dw.write_all(chunk).await.unwrap();
            }
            dw.flush().await.unwrap();
            dw
        }
    });
    let w2 = tokio::spawn({
        let down = down.clone();
        async move {
            for chunk in down.chunks(70_001) {
                hw.write_all(chunk).await.unwrap();
            }
            hw.flush().await.unwrap();
            hw
        }
    });
    let r1 = tokio::spawn(async move {
        let mut got = vec![0u8; N];
        hr.read_exact(&mut got).await.unwrap();
        (got, hr)
    });
    let r2 = tokio::spawn(async move {
        let mut got = vec![0u8; N];
        dr.read_exact(&mut got).await.unwrap();
        (got, dr)
    });
    let (got_up, _) = r1.await.unwrap();
    let (got_down, _) = r2.await.unwrap();
    let secs = started.elapsed().as_secs_f64();
    assert!(got_up == up, "the host got the device's bytes in order");
    assert!(got_down == down, "the device got the host's bytes in order");
    eprintln!("24 MiB each way at once in {secs:.2} s");
    drop((w1.await.unwrap(), w2.await.unwrap()));
    assert_eq!(relay.stats.now().bytes, 2 * N as u64 + 10);
}

/// One recorded TCP connection through the tap: what went to the relay and what came back.
type Recorded = Arc<Mutex<Vec<(Vec<u8>, Vec<u8>)>>>;

/// A TCP proxy in front of the relay that keeps a copy of every byte, both ways.
async fn tap(relay: std::net::SocketAddr) -> (std::net::SocketAddr, Recorded) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen: Recorded = Arc::default();
    let keep = seen.clone();
    tokio::spawn(async move {
        while let Ok((client, _)) = listener.accept().await {
            let server = TcpStream::connect(relay).await.unwrap();
            let i = {
                let mut v = keep.lock().unwrap();
                v.push((Vec::new(), Vec::new()));
                v.len() - 1
            };
            let (mut cr, mut cw) = client.into_split();
            let (mut sr, mut sw) = server.into_split();
            let k1 = keep.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 65536];
                while let Ok(n) = cr.read(&mut buf).await {
                    if n == 0 || sw.write_all(&buf[..n]).await.is_err() {
                        break;
                    }
                    k1.lock().unwrap()[i].0.extend_from_slice(&buf[..n]);
                }
                let _ = sw.shutdown().await;
            });
            let k2 = keep.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 65536];
                while let Ok(n) = sr.read(&mut buf).await {
                    if n == 0 || cw.write_all(&buf[..n]).await.is_err() {
                        break;
                    }
                    k2.lock().unwrap()[i].1.extend_from_slice(&buf[..n]);
                }
                let _ = cw.shutdown().await;
            });
        }
    });
    (addr, seen)
}

/// The WebSocket frames in `bytes` after the HTTP head: (opcode, payload unmasked).
fn frames(bytes: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let start = bytes.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
    let mut b = &bytes[start..];
    let mut out = Vec::new();
    while b.len() >= 2 {
        let op = b[0] & 0x0f;
        let masked = b[1] & 0x80 != 0;
        let (len, mut at) = match b[1] & 0x7f {
            126 => (u16::from_be_bytes([b[2], b[3]]) as usize, 4),
            127 => (u64::from_be_bytes(b[2..10].try_into().unwrap()) as usize, 10),
            n => (n as usize, 2),
        };
        let mask = if masked {
            at += 4;
            Some([b[at - 4], b[at - 3], b[at - 2], b[at - 1]])
        } else {
            None
        };
        let mut payload = b[at..at + len].to_vec();
        if let Some(m) = mask {
            payload.iter_mut().enumerate().for_each(|(i, x)| *x ^= m[i % 4]);
        }
        out.push((op, payload));
        b = &b[at + len..];
    }
    out
}

/// Checks that `bytes` are nothing but whole TLS records. Returns how many.
fn tls_records(bytes: &[u8]) -> usize {
    let mut b = bytes;
    let mut n = 0;
    while !b.is_empty() {
        assert!(b.len() >= 5, "a cut record");
        assert!(matches!(b[0], 0x14..=0x17), "record type {}", b[0]);
        assert!(b[1] == 3 && matches!(b[2], 1 | 3), "record version {}.{}", b[1], b[2]);
        let len = u16::from_be_bytes([b[3], b[4]]) as usize;
        assert!(len <= 16384 + 256 && b.len() >= 5 + len, "record length {len}");
        b = &b[5 + len..];
        n += 1;
    }
    n
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tls_13_runs_end_to_end_and_the_relay_sees_only_records() {
    let relay = TestRelay::start(|_| {}).await;
    let (tapped, seen) = tap(relay.addr).await;
    let (server_tls, client_tls, _) = tls_pair();

    // The host reaches the relay through the tap, so every byte the relay sends it or reads from it is recorded.
    let mut host = Host::start(Relay::parse(&format!("ws://{tapped}")).unwrap(), HostKey::generate().unwrap(), quick());
    online(&host).await;
    let id = host.host_id().to_string();
    let acceptor = tokio_rustls::TlsAcceptor::from(server_tls);
    let engine = tokio::spawn(async move {
        let s = host.accept().await.unwrap();
        let mut tls = acceptor.accept(s).await.unwrap();
        let mut line = [0u8; 27];
        tls.read_exact(&mut line).await.unwrap();
        assert_eq!(&line, b"secret words from the phone");
        tls.write_all(b"secret words from the engine").await.unwrap();
        tls.shutdown().await.unwrap();
        let (_, conn) = tls.get_ref();
        assert_eq!(conn.protocol_version(), Some(rustls::ProtocolVersion::TLSv1_3));
    });

    let stream = dial(&relay.relay(), &id).await.unwrap();
    let connector = tokio_rustls::TlsConnector::from(client_tls);
    let name = rustls::pki_types::ServerName::try_from("lumen-next").unwrap();
    let mut tls = connector.connect(name, stream).await.unwrap();
    tls.write_all(b"secret words from the phone").await.unwrap();
    let mut back = Vec::new();
    tls.read_to_end(&mut back).await.unwrap();
    assert_eq!(back, b"secret words from the engine");
    engine.await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;

    let seen = seen.lock().unwrap();
    let stream_conn = seen
        .iter()
        .find(|(to, _)| to.starts_with(format!("GET {}", wire::HOST_STREAM_PATH).as_bytes()))
        .expect("the host's stream went through the tap");
    let mut records = 0;
    for side in [&stream_conn.0, &stream_conn.1] {
        let mut data = Vec::new();
        for (op, payload) in frames(side) {
            match op {
                2 => data.extend_from_slice(&payload),
                1 => assert_eq!(payload, wire::JOINED.as_bytes(), "the only text is the relay's own"),
                8..=10 => {}
                op => panic!("frame opcode {op}"),
            }
        }
        records += tls_records(&data);
    }
    assert!(records >= 4, "a handshake and data each way: {records} records");
    for (to, from) in seen.iter() {
        for side in [to, from] {
            for (_, p) in frames(side) {
                assert!(!p.windows(12).any(|w| w == b"secret words"), "plain words passed through the relay");
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_device_for_a_host_not_there_hears_so() {
    let relay = TestRelay::start(|_| {}).await;
    let key = HostKey::generate().unwrap();
    assert_eq!(dial(&relay.relay(), key.host_id()).await.unwrap_err(), Error::HostNotThere);
    assert!(matches!(dial(&relay.relay(), "nope").await.unwrap_err(), Error::BadAddress(_)));
    // Upper case is the same id.
    assert_eq!(dial(&relay.relay(), &key.host_id().to_uppercase()).await.unwrap_err(), Error::HostNotThere);
    let mut ws = raw(&relay.url("/v1/device/not-an-id"), &[]).await;
    assert_eq!(close_code(&mut ws).await, code::BAD_REQUEST);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_host_without_the_right_signature_is_refused() {
    let relay = TestRelay::start(|_| {}).await;
    let key = HostKey::generate().unwrap();
    let other = HostKey::generate().unwrap();

    // A signature of another challenge.
    let mut ws = raw(&relay.url(wire::HOST_PATH), &[]).await;
    let _challenge = ws.next().await.unwrap().unwrap();
    let proof = key.prove(&[0u8; 32], "127.0.0.1");
    ws.send(Message::text(serde_json::to_string(&proof).unwrap())).await.unwrap();
    assert_eq!(close_code(&mut ws).await, code::BAD_SIGNATURE);

    // The right signature with another key named.
    let mut ws = raw(&relay.url(wire::HOST_PATH), &[]).await;
    let Some(Ok(Message::Text(t))) = ws.next().await else { panic!() };
    let c: wire::Challenge = serde_json::from_str(&t).unwrap();
    let mut proof = key.prove(&wire::unb64(&c.challenge).unwrap(), "127.0.0.1");
    proof.key = wire::b64(other.public_key());
    ws.send(Message::text(serde_json::to_string(&proof).unwrap())).await.unwrap();
    assert_eq!(close_code(&mut ws).await, code::BAD_SIGNATURE);

    // A right signature of this challenge, made for another relay: a proof given to one relay is no good at another.
    let mut ws = raw(&relay.url(wire::HOST_PATH), &[]).await;
    let Some(Ok(Message::Text(t))) = ws.next().await else { panic!() };
    let c: wire::Challenge = serde_json::from_str(&t).unwrap();
    let proof = key.prove(&wire::unb64(&c.challenge).unwrap(), "other-relay.example");
    ws.send(Message::text(serde_json::to_string(&proof).unwrap())).await.unwrap();
    assert_eq!(close_code(&mut ws).await, code::BAD_SIGNATURE);

    // Not JSON at all.
    let mut ws = raw(&relay.url(wire::HOST_PATH), &[]).await;
    let _ = ws.next().await;
    ws.send(Message::text("hello")).await.unwrap();
    assert_eq!(close_code(&mut ws).await, code::BAD_SIGNATURE);

    assert_eq!(relay.stats.now().hosts, 0);
    assert_eq!(dial(&relay.relay(), key.host_id()).await.unwrap_err(), Error::HostNotThere);
    assert_eq!(dial(&relay.relay(), other.host_id()).await.unwrap_err(), Error::HostNotThere);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_newer_control_socket_replaces_the_older() {
    let relay = TestRelay::start(|_| {}).await;
    let dir = std::env::temp_dir().join(format!("lumen-relay-replace-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("key");
    let _ = std::fs::remove_file(&path);
    let mut opts = quick();
    opts.max_pause = Duration::from_secs(60);

    let older = Host::start(relay.relay(), HostKey::load_or_make(&path).unwrap(), opts.clone());
    online(&older).await;
    let mut newer = Host::start(relay.relay(), HostKey::load_or_make(&path).unwrap(), opts);
    assert_eq!(older.host_id(), newer.host_id());
    online(&newer).await;
    let s = wait_status(&older, |s| matches!(s, HostStatus::Waiting { .. })).await;
    // The replaced one waits the longest pause, so two engines with one key do not take turns every second.
    assert_eq!(s, HostStatus::Waiting { error: Error::Replaced, retry_in: Duration::from_secs(60) });
    assert_eq!(relay.stats.now().hosts, 1);

    let id = newer.host_id().to_string();
    let d = tokio::spawn({
        let r = relay.relay();
        async move { dial(&r, &id).await }
    });
    let s = tokio::time::timeout(Duration::from_secs(5), newer.accept()).await.unwrap();
    assert!(s.is_some());
    d.await.unwrap().unwrap();
    drop(older);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn either_side_closing_closes_the_other() {
    let relay = TestRelay::start(|_| {}).await;
    let mut host = Host::start(relay.relay(), HostKey::generate().unwrap(), quick());
    online(&host).await;

    for device_closes in [true, false] {
        let id = host.host_id().to_string();
        let r = relay.relay();
        let d = tokio::spawn(async move { dial(&r, &id).await });
        let mut at_host = host.accept().await.unwrap();
        let mut at_device = d.await.unwrap().unwrap();
        wait_until("a joined stream", || relay.stats.now().streams == 1).await;
        let (closer, other) =
            if device_closes { (&mut at_device, &mut at_host) } else { (&mut at_host, &mut at_device) };
        closer.write_all(b"last").await.unwrap();
        closer.shutdown().await.unwrap();
        let mut got = Vec::new();
        tokio::time::timeout(Duration::from_secs(5), other.read_to_end(&mut got)).await.unwrap().unwrap();
        assert_eq!(got, b"last", "the other side reads what came, then the end");
        wait_until("the stream gone", || relay.stats.now().streams == 0).await;
    }

    // A side that vanishes without closing ends the stream too.
    let id = host.host_id().to_string();
    let r = relay.relay();
    let d = tokio::spawn(async move { dial(&r, &id).await });
    let at_host = host.accept().await.unwrap();
    let mut at_device = d.await.unwrap().unwrap();
    drop(at_host);
    let mut got = Vec::new();
    let r = tokio::time::timeout(Duration::from_secs(5), at_device.read_to_end(&mut got)).await.unwrap();
    assert!(r.is_ok() || r.is_err(), "it ends");
    wait_until("the stream gone", || relay.stats.now().streams == 0).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn too_many_streams_for_a_host() {
    let relay = TestRelay::start(|s| s.streams_per_host = 2).await;
    let (id, _host) = echo_host(relay.relay()).await;
    let a = dial(&relay.relay(), &id).await.unwrap();
    let b = dial(&relay.relay(), &id).await.unwrap();
    assert_eq!(dial(&relay.relay(), &id).await.unwrap_err(), Error::TooManyStreams);
    drop(a);
    wait_until("a slot given back", || relay.stats.now().streams == 1).await;
    let _c = dial(&relay.relay(), &id).await.unwrap();
    drop(b);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_frame_too_big_closes_the_stream() {
    let relay = TestRelay::start(|s| s.frame_max = 4096).await;
    let mut host = Host::start(relay.relay(), HostKey::generate().unwrap(), quick());
    online(&host).await;
    let id = host.host_id().to_string();
    let r = relay.relay();
    let d = tokio::spawn(async move { dial(&r, &id).await });
    let mut at_host = host.accept().await.unwrap();
    let mut at_device = d.await.unwrap().unwrap();
    // The library writes up to 64 KB a frame; this relay takes 4 KB.
    at_device.write_all(&[7u8; 10_000]).await.unwrap();
    let mut buf = [0u8; 16];
    let e = at_host.read(&mut buf).await.unwrap_err();
    assert_eq!(relay_error(&e).and_then(|e| e.close_code()), Some(code::FRAME_TOO_BIG));
    let e = at_device.read(&mut buf).await.unwrap_err();
    assert_eq!(relay_error(&e).and_then(|e| e.close_code()), Some(code::FRAME_TOO_BIG));

    // The control socket has the same limit.
    let key = HostKey::generate().unwrap();
    let mut ws = raw_host(&relay, &key).await;
    ws.send(Message::text("x".repeat(5000))).await.unwrap();
    assert_eq!(close_code(&mut ws).await, code::FRAME_TOO_BIG);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn too_many_new_connections_from_one_address() {
    let relay = TestRelay::start(|s| s.device_connects_per_minute = 3).await;
    let nobody = HostKey::generate().unwrap();
    for _ in 0..3 {
        assert_eq!(dial(&relay.relay(), nobody.host_id()).await.unwrap_err(), Error::HostNotThere);
    }
    assert_eq!(dial(&relay.relay(), nobody.host_id()).await.unwrap_err(), Error::TooManyConnects);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn too_many_new_connections_for_one_host() {
    // Each device from another address, as a proxy in front would say.
    let relay = TestRelay::start(|s| {
        s.device_connects_per_minute = 3;
        s.client_address_header = Some("x-forwarded-for".into());
    })
    .await;
    let (id, _host) = echo_host(relay.relay()).await;
    let url = relay.url(&format!("{}{id}", wire::DEVICE_PATH));
    for i in 0..3 {
        let addr = format!("10.0.0.9, 192.0.2.{i}");
        let mut ws = raw(&url, &[("x-forwarded-for", &addr)]).await;
        let Some(Ok(Message::Text(t))) = ws.next().await else { panic!("not joined") };
        assert_eq!(t.as_str(), wire::JOINED);
        ws.close(None).await.unwrap();
    }
    let mut ws = raw(&url, &[("x-forwarded-for", "192.0.2.200")]).await;
    assert_eq!(close_code(&mut ws).await, code::TOO_MANY_CONNECTS);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_host_is_held_to_its_pace_and_stopped_at_its_day() {
    let relay = TestRelay::start(|s| {
        s.host_bytes_per_second = 1 << 20;
        s.host_bytes_per_day = 6 << 20;
    })
    .await;
    let (id, _host) = echo_host(relay.relay()).await;
    let s = dial(&relay.relay(), &id).await.unwrap();
    let (mut r, mut w) = tokio::io::split(s);
    // 1.5 MiB each way through an echo: 3 MiB counted at 1 MiB a second, the first second's worth at once.
    let data = pattern(3 << 19, 3);
    let started = Instant::now();
    let writer = tokio::spawn({
        let data = data.clone();
        async move {
            w.write_all(&data).await.unwrap();
            w
        }
    });
    let mut got = vec![0u8; data.len()];
    r.read_exact(&mut got).await.unwrap();
    let took = started.elapsed();
    assert!(got == data);
    assert!(took >= Duration::from_millis(1700), "paced: {took:?}");
    assert!(took < Duration::from_secs(6), "but not stopped: {took:?}");
    let mut w = writer.await.unwrap();

    // 3 MiB used of 6: the next 3.5 MiB passes the day.
    let more = pattern(7 << 19, 4);
    let feed = tokio::spawn(async move {
        let _ = w.write_all(&more).await;
        w
    });
    let mut sink = vec![0u8; 65536];
    let e = loop {
        match r.read(&mut sink).await {
            Ok(0) => panic!("ended without the day's code"),
            Ok(_) => continue,
            Err(e) => break e,
        }
    };
    assert_eq!(relay_error(&e), Some(Error::DayLimit));
    drop(feed.await);
    assert_eq!(dial(&relay.relay(), &id).await.unwrap_err(), Error::DayLimit);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_idle_stream_is_closed() {
    let relay = TestRelay::start(|s| s.stream_idle = Duration::from_millis(600)).await;
    let (id, _host) = echo_host(relay.relay()).await;
    let mut s = dial(&relay.relay(), &id).await.unwrap();
    // Bytes keep it open past the idle time.
    for _ in 0..4 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        s.write_all(b"x").await.unwrap();
        let mut b = [0u8; 1];
        s.read_exact(&mut b).await.unwrap();
    }
    let started = Instant::now();
    let mut b = [0u8; 1];
    let e = s.read(&mut b).await.unwrap_err();
    assert_eq!(relay_error(&e), Some(Error::Closed { code: code::IDLE, reason: "no bytes for the idle time".into() }));
    let after = started.elapsed();
    assert!(after >= Duration::from_millis(500) && after < Duration::from_secs(3), "{after:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_control_socket_that_misses_two_pings_is_closed() {
    let relay = TestRelay::start(|s| s.host_ping = Duration::from_millis(400)).await;
    let key = HostKey::generate().unwrap();
    let mut ws = raw_host(&relay, &key).await;
    let started = Instant::now();
    assert_eq!(close_code(&mut ws).await, code::MISSED_PINGS);
    let after = started.elapsed();
    assert!(after >= Duration::from_millis(900) && after < Duration::from_secs(3), "{after:?}");

    // The library's host pings, so it stays.
    let mut opts = quick();
    opts.ping = Duration::from_millis(400);
    let host = Host::start(relay.relay(), HostKey::generate().unwrap(), opts);
    online(&host).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(*host.status().borrow(), HostStatus::Online);
    assert_eq!(relay.stats.now().hosts, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_host_that_does_not_open_the_stream() {
    let relay = TestRelay::start(|s| s.open_wait = Duration::from_millis(500)).await;
    let key = HostKey::generate().unwrap();
    let mut ws = raw_host(&relay, &key).await;
    let started = Instant::now();
    assert_eq!(dial(&relay.relay(), key.host_id()).await.unwrap_err(), Error::HostNoAnswer);
    assert!(started.elapsed() >= Duration::from_millis(450));
    // The host was asked, with a stream id; opening it now is too late.
    let Some(Ok(Message::Text(t))) = ws.next().await else { panic!() };
    let open: wire::Open = serde_json::from_str(&t).unwrap();
    let mut late = raw(&relay.url(&format!("{}{}", wire::HOST_STREAM_PATH, open.open)), &[]).await;
    assert_eq!(close_code(&mut late).await, code::STREAM_GONE);
    let mut unknown = raw(&relay.url(&format!("{}{}", wire::HOST_STREAM_PATH, wire::new_stream_id())), &[]).await;
    assert_eq!(close_code(&mut unknown).await, code::STREAM_GONE);
    assert_eq!(relay.stats.now().streams + relay.stats.now().waiting, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_host_comes_back_after_the_relay_restarts() {
    let relay = TestRelay::start(|_| {}).await;
    let addr = relay.addr;
    let mut host = Host::start(relay.relay(), HostKey::generate().unwrap(), quick());
    online(&host).await;
    relay.stop().await;
    let s = wait_status(&host, |s| matches!(s, HostStatus::Waiting { .. })).await;
    assert!(matches!(s, HostStatus::Waiting { error: Error::RelayStopping, .. }), "{s:?}");

    let relay = TestRelay::start_at(addr, |_| {}).await;
    online(&host).await;
    let id = host.host_id().to_string();
    let r = relay.relay();
    let d = tokio::spawn(async move { dial(&r, &id).await });
    assert!(host.accept().await.is_some());
    d.await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn many_streams_at_once() {
    let relay = TestRelay::start(|s| {
        s.host_bytes_per_second = 0;
        s.device_connects_per_minute = 0;
        s.host_sockets_per_address = 0;
    })
    .await;
    let mut ids = Vec::new();
    let mut hosts = Vec::new();
    for _ in 0..20 {
        let (id, h) = echo_host(relay.relay()).await;
        ids.push(id);
        hosts.push(h);
    }
    let mut tasks = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        for j in 0..5 {
            let (r, id) = (relay.relay(), id.clone());
            tasks.push(tokio::spawn(async move {
                let s = dial(&r, &id).await.unwrap();
                let (mut rd, mut wr) = tokio::io::split(s);
                let data = pattern(200_000, (i * 10 + j) as u64);
                let w = tokio::spawn({
                    let data = data.clone();
                    async move {
                        wr.write_all(&data).await.unwrap();
                        wr
                    }
                });
                let mut got = vec![0u8; data.len()];
                rd.read_exact(&mut got).await.unwrap();
                assert!(got == data);
                (rd, w.await.unwrap())
            }));
        }
    }
    let mut open = Vec::new();
    for t in tasks {
        open.push(t.await.unwrap());
    }
    assert_eq!(relay.stats.now().streams, 100);
    assert_eq!(relay.stats.now().hosts, 20);
    drop(open);
    wait_until("every stream closed", || relay.stats.now().streams == 0).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn info_and_health() {
    let relay = TestRelay::start(|_| {}).await;
    let (status, body) = get(relay.addr, "/healthz").await;
    assert_eq!((status.as_str(), body.as_str()), ("HTTP/1.1 200 OK", "ok\n"));
    let (status, body) = get(relay.addr, "/v1/info").await;
    assert_eq!(status, "HTTP/1.1 200 OK");
    let info: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(info["relay"], "lumen-relay");
    assert_eq!(info["limits"]["streamsPerHost"], 8);
    assert_eq!(info["limits"]["frameBytes"], 65536);
    assert_eq!(info["limits"]["hostBytesPerSecond"], 4 << 20);
    assert_eq!(info["limits"]["hostBytesPerDay"], 512 << 20);
    assert_eq!(info["limits"]["deviceConnectsPerMinute"], 20);
    assert_eq!(info["limits"]["streamIdleSeconds"], 600);
    let (status, _) = get(relay.addr, "/elsewhere").await;
    assert_eq!(status, "HTTP/1.1 404 Not Found");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_relay_serves_wss_itself_from_a_certificate_file() {
    let (_, client_tls, made) = tls_pair();
    let dir = std::env::temp_dir().join(format!("lumen-relay-tls-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("cert.pem"), pem("CERTIFICATE", made.cert.der())).unwrap();
    std::fs::write(dir.join("key.pem"), pem("PRIVATE KEY", &made.signing_key.serialize_der())).unwrap();
    let relay = TestRelay::start(|s| {
        s.tls_cert = Some(dir.join("cert.pem"));
        s.tls_key = Some(dir.join("key.pem"));
    })
    .await;
    let r = Relay::parse(&format!("wss://localhost:{}", relay.addr.port())).unwrap().with_tls(client_tls);
    let (id, _host) = echo_host(r.clone()).await;
    let mut s = dial(&r, &id).await.unwrap();
    s.write_all(b"through two layers").await.unwrap();
    let mut b = [0u8; 18];
    s.read_exact(&mut b).await.unwrap();
    assert_eq!(&b, b"through two layers");
    // Without trusting that certificate, the relay is not reached.
    let plain = Relay::parse(&format!("wss://localhost:{}", relay.addr.port())).unwrap();
    assert!(matches!(dial(&plain, &id).await.unwrap_err(), Error::Unreachable(_)));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stopping_relay_closes_everything() {
    let relay = TestRelay::start(|_| {}).await;
    let (id, _host) = echo_host(relay.relay()).await;
    let mut s = dial(&relay.relay(), &id).await.unwrap();
    let stats = relay.stats.clone();
    let started = Instant::now();
    relay.stop().await;
    assert!(started.elapsed() < Duration::from_secs(2), "closed without waiting out the grace");
    let mut got = Vec::new();
    s.read_to_end(&mut got).await.unwrap();
    assert_eq!(stats.now().connections, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn too_many_control_sockets_from_one_address() {
    let relay = TestRelay::start(|s| s.host_sockets_per_address = 2).await;
    let a = HostKey::generate().unwrap();
    let b = HostKey::generate().unwrap();
    let c = HostKey::generate().unwrap();
    let ws_a = raw_host(&relay, &a).await;
    let ws_b = raw_host(&relay, &b).await;
    // The third from 127.0.0.1 is refused before any challenge, with its own code.
    let mut third = raw(&relay.url(wire::HOST_PATH), &[]).await;
    assert_eq!(close_code(&mut third).await, code::TOO_MANY_HOSTS);
    assert_eq!(relay.stats.now().hosts, 2);
    // Closing one gives its place back.
    drop(ws_a);
    wait_until("the closed control socket is let go", || relay.stats.now().hosts == 1).await;
    let _ws_c = raw_host(&relay, &c).await;
    drop(ws_b);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_proof_is_bound_to_the_name_the_relay_is_given() {
    // A relay told its name takes proofs made for that name only, whatever the Host header says.
    let relay = TestRelay::start(|s| s.names = vec!["relay.example".into()]).await;
    let key = HostKey::generate().unwrap();
    let mut ws = raw(&relay.url(wire::HOST_PATH), &[]).await;
    let Some(Ok(Message::Text(t))) = ws.next().await else { panic!() };
    let c: wire::Challenge = serde_json::from_str(&t).unwrap();
    let proof = key.prove(&wire::unb64(&c.challenge).unwrap(), "127.0.0.1");
    ws.send(Message::text(serde_json::to_string(&proof).unwrap())).await.unwrap();
    assert_eq!(close_code(&mut ws).await, code::BAD_SIGNATURE);

    let mut ws = raw(&relay.url(wire::HOST_PATH), &[]).await;
    let Some(Ok(Message::Text(t))) = ws.next().await else { panic!() };
    let c: wire::Challenge = serde_json::from_str(&t).unwrap();
    let proof = key.prove(&wire::unb64(&c.challenge).unwrap(), "Relay.Example:443");
    ws.send(Message::text(serde_json::to_string(&proof).unwrap())).await.unwrap();
    let Some(Ok(Message::Text(t))) = ws.next().await else { panic!("not accepted") };
    assert!(t.contains(key.host_id()));
}
