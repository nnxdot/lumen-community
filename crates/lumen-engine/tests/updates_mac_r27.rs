//! Round 27 (lane updates, Sam's 67: "updating a mac from the updater doesnt work"). A Mac's entry in the release list
//! as `scripts/release.mjs` writes it (`darwin-aarch64-app.tar.gz`, format `app.tar.gz`), served on 127.0.0.1 by a
//! stand-in, never the live feed. Build 17's list was published first with no Mac part and the Mac's attached two
//! hours later: an engine that looked in between says so, and takes the build at its next look, and hands the app the
//! Mac's download, whose bytes are the ones the list names.

mod common;

use std::{
    collections::HashMap,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
};

use common::*;
use lumen_proto::*;
use lumen_update::{
    Keys,
    key::{Label, SecretKey},
    release::{AppArtifact, KIND, Manifest, Release},
};

type Files = Arc<Mutex<HashMap<String, Vec<u8>>>>;

fn serve(files: Files) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let files = files.clone();
            std::thread::spawn(move || {
                // The whole request head, however it arrives, so nothing is left unread when the socket closes.
                let mut head = Vec::new();
                let mut buf = [0u8; 1024];
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => head.extend_from_slice(&buf[..n]),
                    }
                }
                let req = String::from_utf8_lossy(&head).to_string();
                let path = req.split_whitespace().nth(1).unwrap_or("/").trim_start_matches('/').to_string();
                let got = files.lock().unwrap().get(&path).cloned();
                match got {
                    Some(b) => {
                        let mut out = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len()).into_bytes();
                        out.extend_from_slice(&b);
                        let _ = s.write_all(&out);
                    }
                    None => {
                        let _ = write!(s, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    }
                }
            });
        }
    });
    format!("http://127.0.0.1:{port}")
}

fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// The list for build 2, signed by `k`, with the Mac's download for this computer's platform or without it.
fn list(k: &SecretKey, mac: Option<&[u8]>, issued: i64) -> HashMap<String, Vec<u8>> {
    let p = lumen_update::platform();
    let win = b"windows setup".to_vec();
    let mut app: Vec<(String, AppArtifact)> = Vec::new();
    app.push((
        "windows-x86_64-nsis".to_string(),
        AppArtifact { url: "app/2/windows-x86_64/Lumen-b2-setup.exe".into(), sha256: hex(&lumen_update::sha256(&win)), size: win.len() as u64, signature: "c2ln".into(), format: "nsis".into() },
    ));
    let mut files = HashMap::new();
    if let Some(bytes) = mac {
        let url = format!("app/2/{p}/Lumen-b2-mac.app.tar.gz");
        app.push((
            format!("{p}-app.tar.gz"),
            AppArtifact { url: url.clone(), sha256: hex(&lumen_update::sha256(bytes)), size: bytes.len() as u64, signature: "c2ln".into(), format: "app.tar.gz".into() },
        ));
        files.insert(url, bytes.to_vec());
    }
    let release = Release { version: "0.1.0".into(), build: 2, date: 1, notes: "Build two.".into(), engine: Default::default(), app: app.into_iter().collect() };
    let m = Manifest { kind: KIND.into(), v: 1, issued, stable: Some(release), staged: None, pulled: vec![] };
    let bytes = serde_json::to_vec(&m).unwrap();
    let sig = k.sign(Label::Release, &lumen_update::sha256(&bytes), "");
    files.insert("release.json".into(), bytes);
    files.insert("release.json.sig".into(), sig.into_bytes());
    files
}

fn get(url: &str) -> Vec<u8> {
    let rest = url.strip_prefix("http://").unwrap();
    let (host, path) = rest.split_once('/').unwrap();
    let mut s = TcpStream::connect(host).unwrap();
    s.write_all(format!("GET /{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").as_bytes()).unwrap();
    let mut all = Vec::new();
    s.read_to_end(&mut all).unwrap();
    let at = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
    all[at..].to_vec()
}

async fn until_update(ev: &mut Events, f: impl Fn(&UpdateState) -> bool) -> UpdateState {
    let seen = ev.until(|e| matches!(e, Event::Update(u) if f(&u.update))).await;
    match seen.into_iter().last() {
        Some(Event::Update(u)) => u.update,
        _ => unreachable!(),
    }
}

#[tokio::test]
async fn a_mac_takes_a_build_whose_mac_part_was_attached_after_it_looked() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let k = SecretKey::generate();
    let files: Files = Arc::new(Mutex::new(list(&k, None, 10)));
    let url = serve(files.clone());
    let mut h = Harness::with(|c| {
        c.updates = lumen_engine::update::Setup { keys: Keys::classic(vec![k.public.clone()]), base: Some(url), carrier: UpdateCarrier::App, exe: None, service: false };
    })
    .await;
    let (c, _, mut ev) = h.client().await;
    // First look: build 2 has no Mac part yet.
    c.call::<UpdateCheck>(Empty {}).await.unwrap();
    let s = until_update(&mut ev, |s| s.phase == UpdatePhase::Idle && s.error.is_some()).await;
    assert!(s.offer.is_none() && s.error.as_deref().unwrap().contains("no download for darwin"), "{:?}", s.error);
    assert!(c.call::<UpdateDownloadGet>(UpdateDownloadParams { format: "app.tar.gz".into() }).await.is_err());
    // The Mac's part attached, the list signed again later: the next look takes it.
    let archive = b"\x1f\x8b a Mac's .app.tar.gz".to_vec();
    *files.lock().unwrap() = list(&k, Some(&archive), 20);
    c.call::<UpdateCheck>(Empty {}).await.unwrap();
    let s = until_update(&mut ev, |s| s.phase == UpdatePhase::Idle && s.offer.is_some()).await;
    assert_eq!(s.offer.as_ref().map(|o| (o.build, o.size)), Some((2, archive.len() as u64)));
    assert!(s.error.is_none());
    // The app asks in the format a Mac installed from a disk image is (`app.tar.gz`): the Mac's entry, its bytes.
    let d = c.call::<UpdateDownloadGet>(UpdateDownloadParams { format: "app.tar.gz".into() }).await.unwrap();
    assert_eq!((d.build, d.format.as_str(), d.version.as_str()), (2, "app.tar.gz", "0.1.0"));
    assert!(d.url.ends_with("/Lumen-b2-mac.app.tar.gz"), "{}", d.url);
    let bytes = get(&d.url);
    assert!(lumen_update::release::download_matches(&bytes, d.size, &d.sha256), "the bytes are the ones the list names");
    // Windows' setup is never handed to a Mac.
    assert!(c.call::<UpdateDownloadGet>(UpdateDownloadParams { format: "nsis".into() }).await.is_err());
    h.shutdown().await;
}
