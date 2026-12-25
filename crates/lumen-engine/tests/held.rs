//! A held engine (PROTOCOL.md "A held engine"): a file the engine keeps that is there and cannot be read, or does
//! not parse, is held rather than made again over. The file stays byte for byte as it was, the part it is for stays
//! off, and the engine's info says so to every client that says hello or syncs. A file that is not there is made,
//! as before.

mod common;

use common::*;
use lumen_client::{Client, Error, Options};
use lumen_engine::Running;
use lumen_proto::*;

/// An engine started on a data folder made beforehand, its remote listener on loopback at any port.
async fn start_at(home: &std::path::Path) -> Running {
    let mut cfg = config(home, None);
    cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    cfg.remote_port = Some(0);
    lumen_engine::start(cfg, Some(0)).await.expect("engine starts")
}

async fn connect(home: &std::path::Path) -> (Client, Snapshot) {
    let opts = Options { home: Some(home.to_path_buf()), client_name: "test".into(), ..Options::default() };
    let (c, snap, _rx) = Client::connect(opts).await.expect("client connects");
    (c, snap)
}

fn home_with(tag: &str, files: &[(&str, &[u8])]) -> (TempDir, std::path::PathBuf) {
    let tmp = TempDir::new(tag);
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    for (name, bytes) in files {
        std::fs::write(home.join(name), bytes).unwrap();
    }
    (tmp, home)
}

#[tokio::test]
async fn a_fresh_engine_holds_nothing_and_says_nothing_of_it() {
    let (_tmp, home) = home_with("held-none", &[]);
    let running = start_at(&home).await;
    let (c, snap) = connect(&home).await;
    assert!(snap.engine.held.is_empty());
    let json = serde_json::to_value(&snap.engine).unwrap();
    assert!(json.get("held").is_none(), "an engine with nothing held leaves the field out: {json}");
    // The listener comes on and makes its certificate: nothing was there, so nothing is held.
    c.call::<RemoteSet>(RemoteSetParams { enabled: Some(true), relay: None }).await.expect("the listener comes on");
    assert!(home.join("remote-cert.der").exists() && home.join("remote-key.der").exists());
    assert!(home.join("set.json").exists() && home.join("relay-key.der").exists());
    drop(c);
    running.shutdown().await;
}

#[tokio::test]
async fn a_set_file_that_does_not_parse_is_held_and_left_as_it_was() {
    let junk: &[u8] = b"{\"v\":1,\"me\":\"s_1\",\"setId\"";
    let (_tmp, home) = home_with("held-set", &[("set.json", junk)]);
    let running = start_at(&home).await;
    let (c, snap) = connect(&home).await;
    assert_eq!(snap.engine.held.len(), 1, "{:?}", snap.engine.held);
    let h = &snap.engine.held[0];
    assert_eq!((h.part, h.file.as_str()), (HeldPart::Set, "set.json"));
    assert!(!h.why.is_empty());
    // Hello says it too.
    let hello = c
        .call::<Hello>(HelloParams {
            token: String::new(),
            client: ClientInfo { name: "t".into(), version: "1".into() },
            pq: None,
            rotate: false,
        })
        .await;
    if let Ok(r) = hello {
        assert_eq!(r.engine.held, snap.engine.held);
    }
    drop(c);
    running.shutdown().await;
    assert_eq!(std::fs::read(home.join("set.json")).unwrap(), junk, "a held set.json is never written over");
}

#[tokio::test]
async fn a_set_file_of_a_version_this_engine_does_not_know_is_held() {
    let later: &[u8] = br#"{"v":2,"me":"s_1","setId":"x","statements":[]}"#;
    let (_tmp, home) = home_with("held-set-v2", &[("set.json", later)]);
    let running = start_at(&home).await;
    let (c, snap) = connect(&home).await;
    assert_eq!(snap.engine.held.iter().map(|h| h.part).collect::<Vec<_>>(), [HeldPart::Set]);
    assert!(snap.engine.held[0].why.contains('2'), "{:?}", snap.engine.held);
    drop(c);
    running.shutdown().await;
    assert_eq!(std::fs::read(home.join("set.json")).unwrap(), later);
}

#[tokio::test]
async fn a_key_that_is_not_a_key_is_held_and_the_set_stays_off() {
    let junk: &[u8] = b"not a key at all";
    let (_tmp, home) = home_with("held-key", &[("relay-key.der", junk)]);
    let running = start_at(&home).await;
    let (c, snap) = connect(&home).await;
    assert_eq!(
        snap.engine.held.iter().map(|h| (h.part, h.file.as_str())).collect::<Vec<_>>(),
        [(HeldPart::Key, "relay-key.der")]
    );
    assert!(!home.join("set.json").exists(), "no set is made beside a held key");
    drop(c);
    running.shutdown().await;
    assert_eq!(std::fs::read(home.join("relay-key.der")).unwrap(), junk);
}

#[tokio::test]
async fn an_empty_key_file_is_held() {
    let (_tmp, home) = home_with("held-key-empty", &[("relay-key.der", b"")]);
    let running = start_at(&home).await;
    let (c, snap) = connect(&home).await;
    assert_eq!(snap.engine.held.iter().map(|h| h.part).collect::<Vec<_>>(), [HeldPart::Key]);
    drop(c);
    running.shutdown().await;
    assert_eq!(std::fs::read(home.join("relay-key.der")).unwrap(), b"");
}

#[tokio::test]
async fn a_certificate_that_is_there_and_empty_is_held_and_the_listener_stays_off() {
    let key: &[u8] = b"some key bytes";
    let (_tmp, home) = home_with("held-cert", &[("remote-cert.der", b""), ("remote-key.der", key)]);
    let running = start_at(&home).await;
    let (c, snap) = connect(&home).await;
    assert!(snap.engine.held.is_empty(), "the certificate is read only when the listener is wanted");
    match c.call::<RemoteSet>(RemoteSetParams { enabled: Some(true), relay: None }).await {
        Err(Error::Api { code, message }) => {
            assert_eq!(code, ErrorCode::Unavailable);
            assert!(message.contains("held"), "{message}");
        }
        other => panic!("the listener must not come on over a held certificate: {other:?}"),
    }
    drop(c);
    // A client that syncs from now on hears it.
    let (c, snap) = connect(&home).await;
    assert_eq!(
        snap.engine.held.iter().map(|h| (h.part, h.file.as_str())).collect::<Vec<_>>(),
        [(HeldPart::Certificate, "remote-cert.der")]
    );
    assert!(!c.call::<RemoteGet>(Empty {}).await.unwrap().enabled, "the listener stays off");
    drop(c);
    running.shutdown().await;
    assert_eq!(std::fs::read(home.join("remote-cert.der")).unwrap(), b"");
    assert_eq!(std::fs::read(home.join("remote-key.der")).unwrap(), key);
}

#[tokio::test]
async fn a_key_that_does_not_match_its_certificate_is_held() {
    // A good pair first, then a key from another pair beside the first one's certificate.
    let (_a, first) = home_with("held-pair-a", &[]);
    let (_b, second) = home_with("held-pair-b", &[]);
    for h in [&first, &second] {
        let r = start_at(h).await;
        let (c, _) = connect(h).await;
        c.call::<RemoteSet>(RemoteSetParams { enabled: Some(true), relay: None }).await.unwrap();
        drop(c);
        r.shutdown().await;
    }
    let cert = std::fs::read(first.join("remote-cert.der")).unwrap();
    let other_key = std::fs::read(second.join("remote-key.der")).unwrap();
    let (_tmp, home) = home_with("held-pair", &[("remote-cert.der", &cert), ("remote-key.der", &other_key)]);
    let running = start_at(&home).await;
    let (c, _) = connect(&home).await;
    assert!(c.call::<RemoteSet>(RemoteSetParams { enabled: Some(true), relay: None }).await.is_err());
    drop(c);
    let (c, snap) = connect(&home).await;
    assert_eq!(snap.engine.held.iter().map(|h| h.part).collect::<Vec<_>>(), [HeldPart::Certificate]);
    drop(c);
    running.shutdown().await;
    assert_eq!(std::fs::read(home.join("remote-cert.der")).unwrap(), cert);
    assert_eq!(std::fs::read(home.join("remote-key.der")).unwrap(), other_key);
}

#[cfg(unix)]
#[tokio::test]
async fn a_key_this_user_may_not_read_is_held() {
    use std::os::unix::fs::PermissionsExt;
    let (_tmp, home) = home_with("held-key-perm", &[("relay-key.der", b"secret")]);
    let path = home.join("relay-key.der");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&path).is_ok() {
        // Run as root, which reads it anyway: nothing to test here.
        return;
    }
    let running = start_at(&home).await;
    let (c, snap) = connect(&home).await;
    assert_eq!(snap.engine.held.len(), 1);
    assert_eq!(snap.engine.held[0].part, HeldPart::Key);
    assert!(snap.engine.held[0].why.contains("may not read"), "{:?}", snap.engine.held);
    drop(c);
    running.shutdown().await;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"secret");
}
