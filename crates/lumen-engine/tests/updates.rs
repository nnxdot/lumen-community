//! Updates through the protocol (docs/UPDATES.md): an engine the app carries, with a key made for the test and a
//! release list served on 127.0.0.1. It chooses, says so in its `update` event, gives the app its download, keeps what
//! changed when the app installs, and refuses a list signed by another key. A build without a key never looks.

mod common;

use std::{
    collections::HashMap,
    io::{Read, Write},
    net::TcpListener,
    sync::Arc,
};

use common::*;
use lumen_proto::*;
use lumen_update::{
    Keys,
    key::{HybridSecretKey, Label, SecretKey, engine_extra},
    release::{AppArtifact, Artifact, KIND, Manifest, Release},
};

fn serve(files: HashMap<String, Vec<u8>>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let files = Arc::new(files);
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let files = files.clone();
            std::thread::spawn(move || {
                let mut buf = [0u8; 2048];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = req.split_whitespace().nth(1).unwrap_or("/").trim_start_matches('/').to_string();
                match files.get(&path) {
                    Some(b) => {
                        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", b.len());
                        let _ = s.write_all(b);
                    }
                    None => {
                        let _ = write!(s, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                    }
                }
            });
        }
    });
    format!("http://127.0.0.1:{port}")
}

/// A site with build 1 for everyone, signed by `k` (Ed25519 only, as before round 20).
fn site(k: &SecretKey) -> HashMap<String, Vec<u8>> {
    site_signed(&|l, d, e| (k.sign(l, d, e), None))
}

/// A site signed with all three (`release.json.pq.sig` and the program's `.pq.sig` beside the Ed25519 ones).
fn hybrid_site(k: &HybridSecretKey) -> HashMap<String, Vec<u8>> {
    site_signed(&|l, d, e| {
        let (ed, pq) = k.sign(l, d, e);
        (ed, Some(pq))
    })
}

type Signer<'a> = dyn Fn(Label, &[u8; 32], &str) -> (String, Option<String>) + 'a;

fn site_signed(k: &Signer) -> HashMap<String, Vec<u8>> {
    let p = lumen_update::platform();
    let app = b"an app's download".to_vec();
    let prog = b"#!/bin/sh\necho lumen-engine self-check: ok build 1\n".to_vec();
    let d = lumen_update::sha256(&prog);
    let release = Release {
        version: "0.1.0".into(),
        build: 1,
        date: 1,
        notes: "Build one.\nIt updates.".into(),
        engine: [(
            p.clone(),
            Artifact {
                url: "engine/1/x".into(),
                sha256: hex(&d),
                size: prog.len() as u64,
                sig: k(Label::Engine, &d, &engine_extra(&p, 1)).0,
            },
        )]
        .into(),
        app: [(
            format!("{p}-appimage"),
            AppArtifact {
                url: format!("app/1/{p}/Lumen.AppImage"),
                sha256: hex(&lumen_update::sha256(&app)),
                size: app.len() as u64,
                signature: "c2ln".into(),
                format: "appimage".into(),
            },
        )]
        .into(),
    };
    let m = Manifest { kind: KIND.into(), v: 1, issued: 10, stable: Some(release), staged: None, pulled: vec![] };
    let list = serde_json::to_vec(&m).unwrap();
    let (sig, pq) = k(Label::Release, &lumen_update::sha256(&list), "");
    let mut files = HashMap::from([
        ("release.json".to_string(), list),
        ("release.json.sig".to_string(), sig.into_bytes()),
        (format!("app/1/{p}/Lumen.AppImage"), app),
        ("engine/1/x".to_string(), prog),
    ]);
    if let Some(pq) = pq {
        files.insert("release.json.pq.sig".into(), pq.into_bytes());
        let (_, epq) = k(Label::Engine, &d, &engine_extra(&p, 1));
        files.insert("engine/1/x.pq.sig".into(), epq.unwrap().into_bytes());
    }
    files
}

/// What an engine with `keys` built in says of the site at `url` after Check now: the build offered, or the words.
async fn look(keys: Keys, url: String) -> Result<u64, String> {
    let mut h = Harness::with(|c| {
        c.updates = lumen_engine::update::Setup {
            keys,
            base: Some(url),
            carrier: UpdateCarrier::App,
            exe: None,
            service: false,
        };
    })
    .await;
    let (c, _, mut ev) = h.client().await;
    c.call::<UpdateCheck>(Empty {}).await.unwrap();
    let s = until_update(&mut ev, |s| s.phase == UpdatePhase::Idle && (s.offer.is_some() || s.error.is_some())).await;
    h.shutdown().await;
    match (s.offer, s.error) {
        (Some(o), None) => Ok(o.build),
        (_, e) => Err(e.unwrap_or_default()),
    }
}

/// Round 20 (docs/CRYPTO.md, "Releases"): the mixed cases between builds with and without the post-quantum keys.
#[tokio::test]
async fn hybrid_signatures_old_and_new_builds() {
    let k = HybridSecretKey::generate();
    let new = k.keys();
    let old = Keys::classic(vec![k.ed.public.clone()]);
    let hybrid = hybrid_site(&k);

    // A new build reads a list signed with all three.
    assert_eq!(look(new.clone(), serve(hybrid.clone())).await, Ok(1));
    // An old build (Ed25519 only, as builds 10 and older) reads the same list: release.json and its .sig are as ever.
    assert_eq!(look(old.clone(), serve(hybrid.clone())).await, Ok(1));
    // A new build refuses a list signed the old way (no release.json.pq.sig): a signature taken off is an attack.
    let ed_only = site(&k.ed);
    let e = look(new.clone(), serve(ed_only.clone())).await.unwrap_err();
    assert!(e.contains("not signed by Lumen's key"), "{e}");
    // ...which an old build still reads.
    assert_eq!(look(old.clone(), serve(ed_only)).await, Ok(1));
    // Each signature tampered with alone: refused by a new build.
    let flip = |s: &[u8], part: usize| -> Vec<u8> {
        let mut parts: Vec<String> = String::from_utf8_lossy(s).trim().split(':').map(str::to_string).collect();
        let i = parts[part].len() / 2;
        let c = if &parts[part][i..i + 1] == "0" { "1" } else { "0" };
        parts[part].replace_range(i..i + 1, c);
        parts.join(":").into_bytes()
    };
    for (file, part) in [("release.json.sig", 1), ("release.json.pq.sig", 1), ("release.json.pq.sig", 2)] {
        let mut site = hybrid.clone();
        let bad = flip(&site[file], part);
        site.insert(file.into(), bad);
        let e = look(new.clone(), serve(site)).await.unwrap_err();
        assert!(e.contains("not signed by Lumen's key"), "{file} part {part}: {e}");
    }
}

fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

async fn until_update(ev: &mut Events, f: impl Fn(&UpdateState) -> bool) -> UpdateState {
    let seen = ev.until(|e| matches!(e, Event::Update(u) if f(&u.update))).await;
    match seen.into_iter().last() {
        Some(Event::Update(u)) => u.update,
        _ => unreachable!(),
    }
}

#[tokio::test]
async fn the_app_s_engine_chooses_hands_over_the_download_and_keeps_what_changed() {
    let k = SecretKey::generate();
    let url = serve(site(&k));
    let mut h = Harness::with(|c| {
        c.updates = lumen_engine::update::Setup {
            keys: Keys::classic(vec![k.public.clone()]),
            base: Some(url),
            carrier: UpdateCarrier::App,
            exe: None,
            service: false,
        };
    })
    .await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_UPDATES));
    let s = c.call::<UpdateGet>(Empty {}).await.unwrap();
    assert!(s.set_up && s.carrier == UpdateCarrier::App && s.auto && !s.first);
    c.call::<UpdateCheck>(Empty {}).await.unwrap();
    let s = until_update(&mut ev, |s| s.phase == UpdatePhase::Idle && s.offer.is_some()).await;
    let offer = s.offer.unwrap();
    assert_eq!((offer.build, offer.notes.as_str()), (1, "Build one.\nIt updates."));
    assert!(s.checked_at.is_some() && s.error.is_none());
    // A requested restart is visible to the desktop and can be canceled or retried after a failure.
    let request = |restart| UpdateSetParams { channel: None, auto: None, first: None, restart: Some(restart) };
    assert!(c.call::<UpdateSet>(request(true)).await.unwrap().restart_asked.is_some());
    assert!(c.call::<UpdateSet>(request(false)).await.unwrap().restart_asked.is_none());
    c.call::<UpdateSet>(request(true)).await.unwrap();
    let failed = c.call::<UpdateReport>(UpdateReportParams {
        build: 1, phase: UpdatePhase::Failed, error: Some("interrupted".into()), progress: None,
    }).await.unwrap();
    assert!(failed.restart_asked.is_none());
    let retry = c.call::<UpdateSet>(request(true)).await.unwrap();
    assert!(retry.restart_asked.is_some() && retry.error.is_none() && retry.phase == UpdatePhase::Idle);
    // The app's download in the format it was installed from; none in another.
    let d = c.call::<UpdateDownloadGet>(UpdateDownloadParams { format: "appimage".into() }).await.unwrap();
    assert!(d.url.ends_with("/Lumen.AppImage") && d.size == 17 && d.build == 1);
    assert!(c.call::<UpdateDownloadGet>(UpdateDownloadParams { format: "deb".into() }).await.is_err());
    // The app carries the engine: the engine does not install.
    assert!(c.call::<UpdateApply>(Empty {}).await.is_err());
    // Build 16: the download's bytes so far reach every device while it downloads, and go once it is done.
    let s = c
        .call::<UpdateReport>(UpdateReportParams {
            build: 1,
            phase: UpdatePhase::Downloading,
            error: None,
            progress: Some(lumen_proto::UpdateProgress { done: 5, total: Some(17) }),
        })
        .await
        .unwrap();
    assert_eq!(s.progress, Some(lumen_proto::UpdateProgress { done: 5, total: Some(17) }));
    // The app's progress, and what changed kept for the new build.
    let s =
        c.call::<UpdateReport>(UpdateReportParams { build: 1, phase: UpdatePhase::Ready, error: None, progress: None }).await.unwrap();
    assert_eq!(s.phase, UpdatePhase::Ready);
    assert_eq!(s.progress, None, "no bytes once the download is done");
    assert!(
        c.call::<UpdateReport>(UpdateReportParams { build: 9, phase: UpdatePhase::Ready, error: None, progress: None }).await.is_err()
    );
    c.call::<UpdateReport>(UpdateReportParams { build: 1, phase: UpdatePhase::Installing, error: None, progress: None }).await.unwrap();
    let kept: serde_json::Value =
        serde_json::from_slice(&std::fs::read(h.home().join("updates.json")).unwrap()).unwrap();
    assert_eq!(kept["changed"]["build"], 1);
    assert_eq!(kept["changed"]["from"], 0);
    // The settings.
    let s = c.call::<UpdateSet>(UpdateSetParams { channel: None, auto: Some(false), first: Some(true), restart: None }).await.unwrap();
    assert!(!s.auto && s.first);
    h.shutdown().await;
}

#[tokio::test]
async fn a_list_signed_by_another_key_changes_nothing() {
    let k = SecretKey::generate();
    let other = SecretKey::generate();
    let url = serve(site(&other));
    let mut h = Harness::with(|c| {
        c.updates = lumen_engine::update::Setup {
            keys: Keys::classic(vec![k.public.clone()]),
            base: Some(url),
            carrier: UpdateCarrier::App,
            exe: None,
            service: false,
        };
    })
    .await;
    let (c, _, mut ev) = h.client().await;
    c.call::<UpdateCheck>(Empty {}).await.unwrap();
    let s = until_update(&mut ev, |s| s.phase == UpdatePhase::Idle && s.error.is_some()).await;
    assert!(s.offer.is_none());
    assert!(s.error.unwrap().contains("not signed by Lumen's key"));
    h.shutdown().await;
}

#[tokio::test]
async fn a_build_without_a_key_never_looks() {
    let mut h = Harness::new().await;
    let (c, _, _) = h.client().await;
    let s = c.call::<UpdateGet>(Empty {}).await.unwrap();
    assert!(!s.set_up);
    let e = c.call::<UpdateCheck>(Empty {}).await.unwrap_err();
    assert!(e.to_string().contains("not set up"), "{e}");
    h.shutdown().await;
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn paired_phone_requests_desktop_restart_and_installs_a_signed_server_update() {
    for carrier in [UpdateCarrier::App, UpdateCarrier::Engine] {
        let tmp = TempDir::new("phone-update");
        let exe = tmp.path().join("server");
        let k = SecretKey::generate();
        let mut h = Harness::with(|c| {
            c.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
            c.remote_port = Some(0);
            c.updates = lumen_engine::update::Setup {
                keys: Keys::classic(vec![k.public.clone()]),
                base: Some(serve(site(&k))),
                carrier,
                exe: Some(exe.clone()),
                service: false,
            };
        }).await;
        let (local, _, mut desktop) = h.client().await;
        let (phone, mut events) = paired_android(&local).await;
        phone.call::<UpdateCheck>(Empty {}).await.unwrap();
        let offer = until_update(&mut events, |u| u.offer.is_some()).await;
        assert_eq!(offer.offer.unwrap().build, 1);
        if carrier == UpdateCarrier::App {
            let req = UpdateSetParams { channel: None, auto: None, first: None, restart: Some(true) };
            let reply = phone.call::<UpdateSet>(req).await.unwrap();
            let asked = until_update(&mut desktop, |u| u.restart_asked.is_some()).await;
            assert_eq!(asked.restart_asked, reply.restart_asked);
        } else {
            // A check on a server goes straight to installation. With no original to
            // rename this attempt must fail, leaving the offer available to retry.
            let failed = until_update(&mut events, |u| u.phase == UpdatePhase::Failed).await;
            assert!(failed.error.unwrap().contains("could not be put in place"));
            std::fs::write(&exe, b"old").unwrap();
            let retry = phone.call::<UpdateApply>(Empty {}).await.unwrap();
            assert_eq!(retry.phase, UpdatePhase::Downloading);
            let installed = until_update(&mut events, |u| matches!(u.phase, UpdatePhase::Installing | UpdatePhase::Failed)).await;
            assert_eq!(installed.phase, UpdatePhase::Installing, "{installed:?}");
            assert_eq!(std::fs::read(lumen_update::swap::previous_path(&exe)).unwrap(), b"old");
        }
        phone.close();
        h.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn machines_inspection_never_installs_and_queue_requires_explicit_selection() {
    use chrono::Timelike;
    use serde_json::json;
    for carrier in [UpdateCarrier::App, UpdateCarrier::Engine] {
        let tmp = TempDir::new("fleet-update");
        let exe = tmp.path().join("server");
        std::fs::write(&exe, b"old").unwrap();
        let key = SecretKey::generate();
        let mut h = Harness::with(|c| {
            c.updates = lumen_engine::update::Setup {
                keys: Keys::classic(vec![key.public.clone()]),
                base: Some(serve(site(&key))),
                carrier,
                exe: Some(exe.clone()),
                service: false,
            };
        }).await;
        let (local, snap, mut events) = h.client().await;
        let id = &snap.machines.iter().find(|m| m.is_self).unwrap().id;
        let state = local.call::<UpdateGet>(Empty {}).await.unwrap();
        let checked = local.call::<MachineInspect>(json!({"machineId":id, "check":true})).await.unwrap();
        assert_eq!(checked["update"]["offer"]["build"], 1);
        assert_eq!(serde_json::to_value(local.call::<UpdateGet>(Empty {}).await.unwrap()).unwrap(), serde_json::to_value(state).unwrap());
        let later = (chrono::Local::now().num_seconds_from_midnight()/60 + 60) % 1440;
        let mut job = json!({"machineId":id, "key":"lumen", "version":"1", "minute":later});
        let queued = local.call::<MachineQueue>(job.clone()).await.unwrap();
        assert_eq!(queued["jobs"][0]["minute"], later);
        let cancel = json!({"machineId":id,"key":"lumen","cancel":true});
        let removed = local.call::<MachineQueue>(cancel).await.unwrap();
        assert_eq!(removed["jobs"], json!([]));
        assert_eq!(std::fs::read(&exe).unwrap(), b"old");
        job["minute"] = json!(null);
        local.call::<MachineQueue>(job).await.unwrap();
        if carrier == UpdateCarrier::App {
            until_update(&mut events, |u| u.restart_asked.is_some()).await;
        } else {
            let result = until_update(&mut events, |u| matches!(u.phase, UpdatePhase::Installing | UpdatePhase::Failed)).await;
            assert_eq!(result.phase, UpdatePhase::Installing, "{result:?}");
            assert_eq!(std::fs::read(lumen_update::swap::previous_path(&exe)).unwrap(), b"old");
        }
        h.shutdown().await;
    }
}

#[tokio::test]
async fn beta_is_persistent_and_leaving_invalidates_the_ready_restart() {
    let key = HybridSecretKey::generate();
    let mut files = hybrid_site(&key);
    let mut feed: serde_json::Value = serde_json::from_slice(&files["release.json"]).unwrap();
    let mut beta = feed["stable"].clone();
    beta["build"] = 2.into();
    beta["notes"] = "Beta notes".into();
    feed["beta"] = beta;
    let body = serde_json::to_vec(&feed).unwrap();
    let (sig, pq) = key.sign(Label::Release, &lumen_update::sha256(&body), "");
    files.insert("release.json".into(), body);
    files.insert("release.json.sig".into(), sig.into_bytes());
    files.insert("release.json.pq.sig".into(), pq.into_bytes());
    let mut h = Harness::with(|c| {
        c.updates = lumen_engine::update::Setup {
            keys: key.keys(),
            base: Some(serve(files)),
            carrier: UpdateCarrier::App,
            exe: None,
            service: false,
        };
    }).await;
    let (c, _, mut ev) = h.client().await;
    let set = |channel| UpdateSetParams { channel: Some(channel), ..Default::default() };
    assert_eq!(c.call::<UpdateGet>(Empty {}).await.unwrap().channel, Some(UpdateChannel::Stable));
    c.call::<UpdateSet>(set(UpdateChannel::Beta)).await.unwrap();
    assert!(lumen_update::state::Kept::load(&h.home()).beta);
    c.call::<UpdateCheck>(Empty {}).await.unwrap();
    let s = until_update(&mut ev, |u| u.offer.is_some()).await;
    assert_eq!(s.offer.unwrap().notes, "Beta notes");
    let report = |phase| UpdateReportParams { build: 2, phase, error: None, progress: None };
    c.call::<UpdateReport>(report(UpdatePhase::Ready)).await.unwrap();
    c.call::<UpdateSet>(UpdateSetParams { restart: Some(true), ..Default::default() }).await.unwrap();
    let stable = c.call::<UpdateSet>(set(UpdateChannel::Stable)).await.unwrap();
    assert!(stable.restart_asked.is_none() && stable.offer.is_none());
    assert_eq!(stable.phase, UpdatePhase::Idle);
    assert!(!lumen_update::state::Kept::load(&h.home()).beta);
    assert!(c.call::<UpdateReport>(report(UpdatePhase::Installing)).await.is_err());
    c.call::<UpdateCheck>(Empty {}).await.unwrap();
    let s = until_update(&mut ev, |u| u.channel == Some(UpdateChannel::Stable) && u.offer.is_some()).await;
    assert_eq!(s.offer.unwrap().build, 1);
    h.shutdown().await;
}
