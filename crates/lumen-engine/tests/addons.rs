//! Add-ons, lane addons-core (docs/ADDONS.md): kept, checked, granted, held and synced to devices, the proxy and the
//! `addon` tool. Each safety line this lane owns has a test named for it. A local stand-in answers every fetch; the
//! Demo agent plays the agent. Nothing here reaches the internet.

mod common;

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use common::*;
use lumen_client::Client;
use lumen_proto::*;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

fn b64(b: &[u8]) -> String {
    lumen_engine::util::b64_encode(b)
}

fn unb64(s: &str) -> Vec<u8> {
    lumen_engine::util::b64_decode(s).unwrap()
}

/// A stand-in for every host a fetch reaches: records each request, answers by path.
async fn standin() -> (String, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = l.accept().await else { return };
            let s = s.clone();
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let mut chunk = [0u8; 8192];
                loop {
                    let n = sock.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..i]).to_lowercase();
                        let cl = head.lines().find_map(|l| l.strip_prefix("content-length: ").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
                        if buf.len() >= i + 4 + cl {
                            break;
                        }
                    }
                }
                let req = String::from_utf8_lossy(&buf).into_owned();
                s.lock().unwrap().push(req.clone());
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
                let body: Vec<u8> = if path.starts_with("/echo") {
                    req.clone().into_bytes()
                } else if path.starts_with("/big") {
                    vec![b'x'; 5 * 1024 * 1024]
                } else {
                    b"{\"ok\":true}".to_vec()
                };
                let head = format!("HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nX-Echo: {}\r\nContent-Length: {}\r\n\r\n", req.lines().find(|l| l.to_lowercase().starts_with("authorization")).unwrap_or("none"), body.len());
                let _ = sock.write_all(head.as_bytes()).await;
                let _ = sock.write_all(&body).await;
                let _ = sock.shutdown().await;
            });
        }
    });
    (addr, seen)
}

fn manifest(id: &str, version: &str, extra: Value) -> Value {
    let mut m = json!({
        "format": "lumen-addon/1", "id": id, "name": "Deploys", "version": version, "description": "Deploy status.",
        "author": "Sam", "licence": "MIT", "logic": "logic.js",
        "parts": [
            {"kind": "pane", "id": "status", "title": "Deploys", "entry": "pane.html", "scope": "global"},
            {"kind": "hook", "id": "done", "when": "turn.finished", "handler": "done"}
        ],
        "permissions": {"net": ["api.vercel.com"], "secrets": ["VERCEL_TOKEN"], "threads": "read"}
    });
    for (k, v) in extra.as_object().unwrap() {
        m[k] = v.clone();
    }
    m
}

fn files() -> BTreeMap<String, String> {
    [
        ("pane.html".to_string(), b64(b"<html><body style=\"color: var(--color-tx)\"><h1>Deploys</h1></body></html>")),
        ("logic.js".to_string(), b64(b"function done(){}")),
    ]
    .into()
}

async fn thread(c: &Client, ev: &mut Events) -> String {
    let tid = c.create_thread(create(None, Access::Plan, "hello")).await.unwrap();
    ev.until_idle(&tid).await;
    tid
}

/// An add-on written for a thread and allowed on its card, as `mine`/`agent` would be.
async fn written_and_allowed(c: &Client, tid: &str, m: Value) -> AddonInfo {
    let w = c.call::<AddonWrite>(AddonWriteParams { thread_id: Some(tid.into()), manifest: m.clone(), files: files() }).await.unwrap();
    let pid = w.pending_id.expect("an install card");
    let d = c.open_thread(tid).await.unwrap();
    assert!(d.pending.iter().any(|p| matches!(p, Pending::Addon(a) if a.id == pid)), "the card is in the thread");
    let card = d.pending.iter().find_map(|p| if let Pending::Addon(a) = p { (a.id == pid).then(|| a.clone()) } else { None }).unwrap();
    let _ = c
        .call::<AddonAllow>(AddonAllowParams { id: card.addon_id.clone(), version: card.version.clone(), grant: card.asked.clone() })
        .await
        .unwrap();
    let id = m["id"].as_str().unwrap();
    c.call::<AddonsList>(Empty {}).await.unwrap().addons.into_iter().find(|a| a.id == id).expect("installed")
}

fn fetch(id: &str, url: &str) -> AddonFetchParams {
    AddonFetchParams { id: id.into(), url: url.into(), method: "GET".into(), headers: BTreeMap::new(), body: None }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn safety_2_no_network_of_its_own_only_granted_https_hosts_through_the_engine() {
    let (addr, seen) = standin().await;
    let h = Harness::with(|c| c.addon_fetch_standin = Some(addr.clone())).await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_ADDONS));
    let tid = thread(&c, &mut ev).await;
    written_and_allowed(&c, &tid, manifest("deploys", "1.0.0", json!({}))).await;

    let ok = c.call::<AddonFetch>(fetch("deploys", "https://api.vercel.com/v6/deployments?limit=1")).await.unwrap();
    assert_eq!(ok.status, 200);
    assert_eq!(unb64(&ok.body), b"{\"ok\":true}");
    let req = seen.lock().unwrap().last().cloned().unwrap();
    assert!(req.starts_with("GET /v6/deployments?limit=1 HTTP/1.1\r\nHost: api.vercel.com\r\n"), "{req}");

    // Refused before anything leaves: not granted, not https, an address, localhost, another port, a name in it.
    let before = seen.lock().unwrap().len();
    for url in [
        "https://api.github.com/",
        "http://api.vercel.com/",
        "https://127.0.0.1/",
        "https://localhost/",
        "https://api.vercel.com:8443/",
        "https://me:pw@api.vercel.com/",
        "https://api.vercel.com.evil.example/",
        "file:///etc/passwd",
    ] {
        let e = c.call::<AddonFetch>(fetch("deploys", url)).await.unwrap_err().to_string();
        assert!(!e.is_empty(), "{url}");
    }
    // A header the engine writes can't be set: Host goes to the granted host whatever the add-on says.
    let mut p = fetch("deploys", "https://api.vercel.com/echo");
    p.headers.insert("Host".into(), "evil.example".into());
    p.headers.insert("X-Bad".into(), "a\r\nInjected: 1".into());
    assert!(c.call::<AddonFetch>(p).await.is_err(), "a header with a line break is refused");
    assert_eq!(seen.lock().unwrap().len(), before, "nothing refused reached the network");
    let mut p = fetch("deploys", "https://api.vercel.com/echo");
    p.headers.insert("Host".into(), "evil.example".into());
    let r = c.call::<AddonFetch>(p).await.unwrap();
    let echoed = String::from_utf8(unb64(&r.body)).unwrap();
    assert!(echoed.contains("Host: api.vercel.com") && !echoed.contains("evil.example"), "{echoed}");

    // §1.9: an answer over 4 MiB is refused; 30 requests a minute.
    let e = c.call::<AddonFetch>(fetch("deploys", "https://api.vercel.com/big")).await.unwrap_err().to_string();
    assert!(e.contains("4 MiB"), "{e}");
    let mut refused = 0;
    for _ in 0..30 {
        if c.call::<AddonFetch>(fetch("deploys", "https://api.vercel.com/x")).await.is_err() {
            refused += 1;
        }
    }
    assert!(refused > 0, "past 30 a minute it is refused");
    // An add-on that is off fetches nothing, nor one that isn't there.
    let _ = c.call::<AddonEnable>(AddonEnableParams { id: "deploys".into(), enabled: false, device: None }).await.unwrap();
    assert!(c.call::<AddonFetch>(fetch("deploys", "https://api.vercel.com/x")).await.is_err());
    assert!(c.call::<AddonFetch>(fetch("nobody", "https://api.vercel.com/x")).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn safety_5_secrets_and_storage_stay_its_own_and_never_reach_a_screen() {
    let (addr, seen) = standin().await;
    let h = Harness::with(|c| c.addon_fetch_standin = Some(addr.clone())).await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = thread(&c, &mut ev).await;
    written_and_allowed(&c, &tid, manifest("deploys", "1.0.0", json!({}))).await;
    let other = manifest("other", "1.0.0", json!({"permissions": {"net": ["api.vercel.com"], "secrets": ["OTHER"]}}));
    written_and_allowed(&c, &tid, other).await;
    let token = "vercel-secret-0123456789";
    let a = c.call::<AddonSecret>(AddonSecretParams { id: "deploys".into(), name: "VERCEL_TOKEN".into(), value: token.into() }).await.unwrap();
    assert_eq!(a.addon.secrets_set, vec!["VERCEL_TOKEN"]);
    // Only a secret it asked for can be set.
    assert!(c.call::<AddonSecret>(AddonSecretParams { id: "deploys".into(), name: "OTHER".into(), value: "x".into() }).await.is_err());

    // Filled in by the engine; what comes back carries the name, never the value.
    let mut p = fetch("deploys", "https://api.vercel.com/echo");
    p.headers.insert("Authorization".into(), "Bearer {{secret:VERCEL_TOKEN}}".into());
    let r = c.call::<AddonFetch>(p).await.unwrap();
    assert!(seen.lock().unwrap().last().unwrap().contains(&format!("Authorization: Bearer {token}")), "the host got it");
    let body = String::from_utf8(unb64(&r.body)).unwrap();
    assert!(!body.contains(token) && body.contains("{{secret:VERCEL_TOKEN}}"), "{body}");
    assert!(!r.headers.values().any(|v| v.contains(token)), "{:?}", r.headers);
    // Another add-on's secret is not this one's.
    let mut p = fetch("other", "https://api.vercel.com/echo");
    p.headers.insert("Authorization".into(), "{{secret:VERCEL_TOKEN}}".into());
    let e = c.call::<AddonFetch>(p).await.unwrap_err().to_string();
    assert!(!e.contains(token), "{e}");

    // The list, the export and every file the device is given never carry it.
    let list = serde_json::to_string(&c.call::<AddonsList>(Empty {}).await.unwrap()).unwrap();
    assert!(!list.contains(token));
    let ex = c.call::<AddonExport>(IdParams { id: "deploys".into() }).await.unwrap();
    let ex_text = serde_json::to_string(&ex).unwrap();
    assert!(!ex_text.contains(token) && !ex_text.contains("\"origin\""), "{ex_text}");
    let info = c.call::<AddonsList>(Empty {}).await.unwrap().addons.into_iter().find(|a| a.id == "deploys").unwrap();
    let f = c.call::<AddonFilesGet>(AddonFilesParams { id: "deploys".into(), hash: info.hash.clone() }).await.unwrap();
    assert!(f.files.contains_key("addon.json") && f.files.contains_key("logic.js"));
    assert!(!f.files.values().any(|b| String::from_utf8_lossy(&unb64(b)).contains(token)));
    // The secrets file is the user's alone.
    let kept = h.home().join("addons/deploys/secrets.json");
    assert_private(&kept);

    // Storage: each add-on's own.
    let set = |id: &str, k: &str, v: Value| AddonStorageParams { id: id.into(), op: AddonStorageOp::Set, key: Some(k.into()), value: Some(v) };
    let get = |id: &str, k: &str| AddonStorageParams { id: id.into(), op: AddonStorageOp::Get, key: Some(k.into()), value: None };
    c.call::<AddonStorage>(set("deploys", "last", json!({"n": 1}))).await.unwrap();
    assert_eq!(c.call::<AddonStorage>(get("deploys", "last")).await.unwrap().value, Some(json!({"n": 1})));
    assert_eq!(c.call::<AddonStorage>(get("other", "last")).await.unwrap().value, None);
    // §1.9: 1 MiB.
    let big = "x".repeat(ADDON_STORAGE_BYTES);
    assert!(c.call::<AddonStorage>(set("deploys", "big", json!(big))).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn safety_7_who_made_it_is_the_engines_and_imported_is_screens_only_until_granted_one_by_one() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    // The file can't say who made it.
    let mut m = manifest("shared", "1.0.0", json!({}));
    m["origin"] = json!("mine");
    let file = json!({"format": ADDON_FILE_FORMAT, "manifest": m, "files": files()});
    let e = c.call::<AddonInstall>(AddonInstallParams { file }).await.unwrap_err().to_string();
    assert!(e.contains("origin is not a manifest field"), "{e}");

    let file = json!({"format": ADDON_FILE_FORMAT, "manifest": manifest("shared", "1.0.0", json!({})), "files": files()});
    let a = c.call::<AddonInstall>(AddonInstallParams { file: Value::String(file.to_string()) }).await.unwrap().addon;
    assert_eq!(a.origin, AddonOrigin::Imported);
    assert!(a.granted.is_empty(), "nothing granted: {:?}", a.granted);
    let pane = a.parts.iter().find(|p| p.part.id == "status").unwrap();
    let hook = a.parts.iter().find(|p| p.part.id == "done").unwrap();
    assert!(pane.active, "a screen shows");
    assert!(!hook.active && hook.why.as_deref() == Some("logic"), "{hook:?}");
    let eng = &h.engine().engine;
    assert!(eng.addons.active("shared", "status") && !eng.addons.active("shared", "done"));

    // Granted one permission at a time, and only what it asked for.
    let two: AddonPermissions = serde_json::from_value(json!({"logic": true, "threads": "read"})).unwrap();
    let e = c.call::<AddonAllow>(AddonAllowParams { id: "shared".into(), version: "1.0.0".into(), grant: two }).await.unwrap_err().to_string();
    assert!(e.contains("one permission at a time"), "{e}");
    let extra: AddonPermissions = serde_json::from_value(json!({"commands": true})).unwrap();
    assert!(c.call::<AddonAllow>(AddonAllowParams { id: "shared".into(), version: "1.0.0".into(), grant: extra }).await.is_err());
    let logic: AddonPermissions = serde_json::from_value(json!({"logic": true})).unwrap();
    let a = c.call::<AddonAllow>(AddonAllowParams { id: "shared".into(), version: "1.0.0".into(), grant: logic }).await.unwrap().addon;
    assert!(a.granted.logic && a.parts.iter().find(|p| p.part.id == "done").unwrap().why.as_deref() == Some("events:turn.finished"));
    let ev_grant: AddonPermissions = serde_json::from_value(json!({"events": ["turn.finished"]})).unwrap();
    let a = c.call::<AddonAllow>(AddonAllowParams { id: "shared".into(), version: "1.0.0".into(), grant: ev_grant }).await.unwrap().addon;
    assert!(a.parts.iter().all(|p| p.active), "{:?}", a.parts);
    let a = c.call::<AddonRevoke>(AddonRevokeParams { id: "shared".into(), permission: "logic".into() }).await.unwrap().addon;
    assert!(!a.granted.logic && !a.parts.iter().find(|p| p.part.id == "done").unwrap().active);

    // An agent's update of an imported add-on stays imported.
    let tid = thread(&c, &mut ev).await;
    let w = c
        .call::<AddonWrite>(AddonWriteParams { thread_id: Some(tid.clone()), manifest: manifest("shared", "1.0.1", json!({})), files: files() })
        .await
        .unwrap();
    assert_eq!(w.addon.expect("nothing new: in at once").origin, AddonOrigin::Imported);
    // An import can't take the place of one made here.
    written_and_allowed(&c, &tid, manifest("mine-one", "1.0.0", json!({}))).await;
    let file = json!({"format": ADDON_FILE_FORMAT, "manifest": manifest("mine-one", "2.0.0", json!({})), "files": files()});
    assert!(c.call::<AddonInstall>(AddonInstallParams { file }).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn safety_8_an_update_that_asks_for_more_is_held_and_the_old_one_keeps_running() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = thread(&c, &mut ev).await;
    let v1 = written_and_allowed(&c, &tid, manifest("deploys", "1.0.0", json!({}))).await;
    assert_eq!(v1.origin, AddonOrigin::Agent);
    assert!(v1.granted.net == vec!["api.vercel.com"] && v1.granted.logic, "Allow grants what it asked: {:?}", v1.granted);

    // Nothing new: in at once, grants kept.
    let w = c.call::<AddonWrite>(AddonWriteParams { thread_id: Some(tid.clone()), manifest: manifest("deploys", "1.0.1", json!({"description": "Deploys, better."})), files: files() }).await.unwrap();
    let a = w.addon.expect("in at once");
    assert_eq!((a.version.as_str(), a.granted.clone()), ("1.0.1", v1.granted.clone()));
    // Not a higher version: refused.
    assert!(c.call::<AddonWrite>(AddonWriteParams { thread_id: Some(tid.clone()), manifest: manifest("deploys", "1.0.0", json!({"description": "x"})), files: files() }).await.is_err());

    // A new host and a new kind of part: held, with what it adds; 1.0.1 keeps running.
    let mut more = manifest("deploys", "1.1.0", json!({"permissions": {"net": ["api.vercel.com", "api.github.com"], "secrets": ["VERCEL_TOKEN"], "threads": "read"}}));
    more["parts"].as_array_mut().unwrap().push(json!({"kind": "template", "id": "t", "title": "Ask", "text": "Deploy {{project.name}}"}));
    let w = c.call::<AddonWrite>(AddonWriteParams { thread_id: Some(tid.clone()), manifest: more, files: files() }).await.unwrap();
    let pid = w.pending_id.expect("its card asks again");
    let a = c.call::<AddonsList>(Empty {}).await.unwrap().addons.into_iter().find(|a| a.id == "deploys").unwrap();
    assert_eq!(a.version, "1.0.1", "the old one keeps running");
    let held = a.held.expect("held");
    assert_eq!(held.version, "1.1.0");
    assert!(held.adds.contains(&"net:api.github.com".to_string()) && held.adds.contains(&"part:template".to_string()), "{:?}", held.adds);
    assert_eq!(h.engine().engine.addons.get("deploys").unwrap().manifest.version, "1.0.1");
    // A request's answer never installs it (the card stays); her Allow on the card does.
    assert!(c.call::<PendingAnswer>(serde_json::from_value(json!({"id": pid, "decision": "allow"})).unwrap()).await.is_err());
    assert_eq!(h.engine().engine.addons.get("deploys").unwrap().manifest.version, "1.0.1");
    let held_asked = held.asked.clone();
    let _ = c.call::<AddonAllow>(AddonAllowParams { id: "deploys".into(), version: "1.1.0".into(), grant: held_asked }).await.unwrap();
    let d = c.open_thread(&tid).await.unwrap();
    assert!(!d.pending.iter().any(|p| p.id() == Some(pid.as_str())), "its card came down");
    let a = c.call::<AddonsList>(Empty {}).await.unwrap().addons.into_iter().find(|a| a.id == "deploys").unwrap();
    assert_eq!(a.version, "1.1.0");
    assert!(a.held.is_none() && a.granted.net.contains(&"api.github.com".to_string()));
    // A card turned down (Not now): nothing goes in.
    let w = c.call::<AddonWrite>(AddonWriteParams { thread_id: Some(tid.clone()), manifest: manifest("second", "1.0.0", json!({})), files: files() }).await.unwrap();
    let _: Empty = c.call::<PendingAnswer>(serde_json::from_value(json!({"id": w.pending_id.unwrap(), "decision": "deny"})).unwrap()).await.unwrap();
    assert!(h.engine().engine.addons.get("second").is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn safety_9_caps_and_every_problem_at_once() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    // A check says every problem, with its field, and saves nothing.
    let mut bad = manifest("Bad", "1", json!({}));
    bad["parts"][0]["entry"] = json!("nope.html");
    let mut f = files();
    f.insert("big.png".into(), b64(&vec![0u8; ADDON_FILE_BYTES + 1]));
    f.insert("style.css".into(), b64(b"body{color:#fff;font-family:Arial;border-radius:6px}@import url(x.css);"));
    let r = c.call::<AddonCheck>(AddonCheckParams { manifest: bad.clone(), files: f.clone() }).await.unwrap();
    assert!(!r.ok);
    let fields: Vec<&str> = r.problems.iter().map(|p| p.field.as_str()).collect();
    for want in ["id", "version", "parts[0].entry", "files.big.png", "files.style.css"] {
        assert!(fields.contains(&want), "{want}: {fields:?}");
    }
    let css: Vec<&AddonProblem> = r.problems.iter().filter(|p| p.field == "files.style.css").collect();
    assert_eq!(css.len(), 4, "a colour, a font, a corner and an import: {css:?}");
    assert!(css.iter().any(|p| p.problem.contains("var(--color-tx)")) && css.iter().any(|p| p.problem.contains("var(--font-sans)")) && css.iter().any(|p| p.problem.contains("var(--radius)")));
    // Round 26: the built-in add-on boat is always in the list; a check adds nothing to it.
    assert!(c.call::<AddonsList>(Empty {}).await.unwrap().addons.iter().all(|a| a.id == BOAT_ADDON_ID), "a check saves nothing");
    let tid = thread(&c, &mut ev).await;
    let e = c.call::<AddonWrite>(AddonWriteParams { thread_id: Some(tid.clone()), manifest: bad, files: f }).await.unwrap_err().to_string();
    assert!(e.contains("not taken") && e.contains("1. "), "{e}");
    // 50 add-ons at most.
    for i in 0..ADDONS_MOST {
        let file = json!({"format": ADDON_FILE_FORMAT, "manifest": manifest(&format!("a{i}"), "1.0.0", json!({})), "files": files()});
        c.call::<AddonInstall>(AddonInstallParams { file }).await.unwrap();
    }
    let file = json!({"format": ADDON_FILE_FORMAT, "manifest": manifest("one-more", "1.0.0", json!({})), "files": files()});
    assert!(c.call::<AddonInstall>(AddonInstallParams { file }).await.unwrap_err().to_string().contains("50"));
}

/// The `addon` tool through the Demo agent: list, read and check at Plan; write from Auto-edit puts a card in the
/// thread and installs nothing; nothing the tool does allows anything (ADDONS.md §1.4).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn safety_4_the_addon_tool_only_ever_asks_her() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let m = manifest("deploys", "1.0.0", json!({}));
    let fs = json!({"pane.html": "<html><body><h1>Deploys</h1></body></html>", "logic.js": "function done(){}"});
    let call = |v: Value| format!("tool: addon {v}");
    let plan = [
        call(json!({"action": "list"})),
        call(json!({"action": "check", "manifest": m, "files": fs})),
        call(json!({"action": "write", "manifest": m, "files": fs})),
    ]
    .join("\n");
    let tid = c.create_thread(create(None, Access::Plan, &plan)).await.unwrap();
    ev.until_idle(&tid).await;
    let text = reply(&c, &tid).await;
    assert!(text.contains("No add-ons on this computer yet"), "{text}");
    assert!(text.contains("It passes"), "{text}");
    assert!(text.contains("(refused): Your level (plan) does not allow making or changing an add-on"), "{text}");

    let edit = [call(json!({"action": "write", "manifest": m, "files": fs}))].join("\n");
    let tid = c.create_thread(create(None, Access::FullAccess, &edit)).await.unwrap();
    ev.until_idle(&tid).await;
    let text = reply(&c, &tid).await;
    assert!(text.contains("Its install card is in this thread"), "{text}");
    assert!(h.engine().engine.addons.get("deploys").is_none(), "even at Full access nothing is installed until she allows it");
    let d = c.open_thread(&tid).await.unwrap();
    let card = d.pending.iter().find_map(|p| if let Pending::Addon(a) = p { Some(a.clone()) } else { None }).expect("the card");
    assert_eq!((card.addon_id.as_str(), card.version.as_str()), ("deploys", "1.0.0"));
    assert!(card.asked.net == vec!["api.vercel.com"] && card.asked.logic);
    // The tool is never given to a bot, and has no action that allows.
    assert!(!lumen_engine::tools::TOOLS.iter().any(|t| t.name == "addon" && t.bots));
    let tid2 = c.create_thread(create(None, Access::FullAccess, &call(json!({"action": "allow", "id": "deploys"})))).await.unwrap();
    ev.until_idle(&tid2).await;
    assert!(reply(&c, &tid2).await.contains("not an action"));
    assert!(h.engine().engine.addons.get("deploys").is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn kept_across_a_restart_synced_by_hash_posted_as_its_own_and_removed_whole() {
    let mut h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = thread(&c, &mut ev).await;
    let m = manifest("deploys", "1.0.0", json!({"permissions": {"threads": "write"}}));
    let a = written_and_allowed(&c, &tid, m).await;
    ev.until(|e| matches!(e, Event::Addons(_))).await;
    // A device asks for files by hash, and again only when it changes.
    assert!(c.call::<AddonFilesGet>(AddonFilesParams { id: "deploys".into(), hash: "old".into() }).await.is_err());
    // Posted as the add-on's: a notice, never hers or an agent's; nothing starts.
    let r = c.call::<AddonPost>(AddonPostParams { id: "deploys".into(), thread_id: tid.clone(), text: "Deployed.".into() }).await.unwrap();
    let d = c.open_thread(&tid).await.unwrap();
    let n = d.entries.iter().find_map(|e| if let Entry::Notice(n) = e { (n.id == r.entry_id).then(|| n.clone()) } else { None }).unwrap();
    assert_eq!(n.notice, Notice::AddonNote);
    assert_eq!(n.addon.as_ref().map(|x| (x.addon_id.as_str(), x.text.as_str())), Some(("deploys", "Deployed.")));
    assert_eq!(d.shell.run, RunState::Idle);
    let _ = c.call::<AddonRevoke>(AddonRevokeParams { id: "deploys".into(), permission: "threads".into() }).await.unwrap();
    assert!(c.call::<AddonPost>(AddonPostParams { id: "deploys".into(), thread_id: tid.clone(), text: "x".into() }).await.is_err());
    // On and off for one device, and for all.
    let x = c.call::<AddonEnable>(AddonEnableParams { id: "deploys".into(), enabled: false, device: Some("phone-1".into()) }).await.unwrap().addon;
    assert!(x.enabled && x.devices.get("phone-1").map(|d| d.on) == Some(false));
    let x = c.call::<AddonEnable>(AddonEnableParams { id: "deploys".into(), enabled: true, device: Some("all".into()) }).await.unwrap().addon;
    assert!(x.devices.is_empty());

    // A restart keeps it whole.
    drop(c);
    h.shutdown().await;
    let running = lumen_engine::start(config(&h.home(), None), Some(0)).await.unwrap();
    let back = running.engine.addons.info("deploys").expect("kept");
    assert_eq!((back.hash.as_str(), back.origin), (a.hash.as_str(), AddonOrigin::Agent));
    assert_eq!(running.engine.addons.files("deploys").len(), 3);
    assert!(running.engine.addons.get("deploys").unwrap().granted.threads.is_none(), "the revoke is kept");
    running.shutdown().await;
}

async fn reply(c: &Client, tid: &str) -> String {
    let d = c.open_thread(tid).await.unwrap();
    d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None }).expect("a reply")
}

/// Amendment 2: Lumen's examples install as `mine` through the card; a remove can take the looks it put away (only
/// those); what an add-on is told of threads names each one's project and agent, and needs threads: read.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn amendment_2_examples_looks_and_what_an_addon_reads_of_threads() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let ex = c.call::<AddonsExamples>(Empty {}).await.unwrap().examples;
    let first = ex.first().expect("an example");
    assert!(!first.installed);
    let Pending::Addon(card) = c.call::<AddonExampleInstall>(AddonExampleParams { id: first.id.clone(), thread_id: None }).await.unwrap().pending else {
        panic!("a card")
    };
    assert!(h.engine().engine.addons.get(&first.id).is_none(), "nothing until she allows");
    let a = c.call::<AddonAllow>(AddonAllowParams { id: card.addon_id.clone(), version: card.version.clone(), grant: card.asked.clone() }).await.unwrap().addon;
    assert_eq!(a.origin, AddonOrigin::Mine);
    assert!(c.call::<AddonsExamples>(Empty {}).await.unwrap().examples[0].installed);

    // keepLooks: a theme it put goes only when she says so; one it didn't put stays.
    let mut t = base_theme().clone();
    t.id = "from-addon".into();
    t.name = "From an add-on".into();
    c.call::<ThemeSave>(ThemeSaveParams { theme: t.clone(), note: None }).await.unwrap();
    let mut t2 = t.clone();
    t2.id = "hers".into();
    t2.name = "Hers".into();
    c.call::<ThemeSave>(ThemeSaveParams { theme: t2, note: None }).await.unwrap();
    h.engine().engine.addons.note_look(&first.id, "from-addon");
    let _: Empty = c.call::<AddonRemove>(AddonRemoveParams { id: first.id.clone(), keep_looks: Some(false) }).await.unwrap();
    let themes: Vec<String> = c.call::<ThemeList>(Empty {}).await.unwrap().themes.into_iter().map(|k| k.theme.id).collect();
    assert!(!themes.contains(&"from-addon".to_string()) && themes.contains(&"hers".to_string()), "{themes:?}");

    // Threads, read with threads: read, with their project's and agent's names.
    let repo = h.repo("shop");
    let proj = c.call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: Some("Shop".into()) }).await.unwrap().project;
    let tid = c.create_thread(create(Some(&proj.id), Access::Plan, "hello")).await.unwrap();
    ev.until_idle(&tid).await;
    written_and_allowed(&c, &tid, manifest("reader", "1.0.0", json!({}))).await;
    let l = c.call::<AddonThreads>(AddonThreadsParams { id: "reader".into(), limit: Some(10) }).await.unwrap();
    let item = l.threads.iter().find(|t| t.id == tid).expect("the thread");
    assert_eq!(item.project_name.as_deref(), Some("Shop"));
    assert!(!item.agent_name.is_empty() && item.agent_name != item.agent_id || item.agent_id == "fake", "{item:?}");
    let one = c.call::<AddonThreadRead>(AddonThreadParams { id: "reader".into(), thread_id: tid.clone(), limit: Some(5) }).await.unwrap();
    assert!(!one.entries.is_empty() && one.thread.project_name.as_deref() == Some("Shop"));
    let _ = c.call::<AddonRevoke>(AddonRevokeParams { id: "reader".into(), permission: "threads".into() }).await.unwrap();
    assert!(c.call::<AddonThreads>(AddonThreadsParams { id: "reader".into(), limit: None }).await.is_err(), "not without threads: read");
}

/// Lane manage's decision 1: `pending.answer` with allow on an install card never installs it; deny is Not now; only
/// `addon.allow` with the card's id and version takes it in, and its row says a card waits in a kind of its own.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn safety_4_a_request_answer_never_installs() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = thread(&c, &mut ev).await;
    let w = c.call::<AddonWrite>(AddonWriteParams { thread_id: Some(tid.clone()), manifest: manifest("deploys", "1.0.0", json!({})), files: files() }).await.unwrap();
    let pid = w.pending_id.unwrap();
    let shell = c.open_thread(&tid).await.unwrap().shell;
    assert_eq!((shell.attention.kind, shell.attention.pending_id.as_deref()), (AttentionKind::Addon, Some(pid.as_str())));
    for a in [json!({"id": pid, "decision": "allow"}), json!({"id": pid, "decision": "allow", "scope": "project"}), json!({"id": pid})] {
        assert!(c.call::<PendingAnswer>(serde_json::from_value(a).unwrap()).await.is_err());
    }
    assert!(h.engine().engine.addons.get("deploys").is_none(), "nothing went in");
    // The wrong version allows nothing either.
    assert!(c.call::<AddonAllow>(AddonAllowParams { id: "deploys".into(), version: "9.9.9".into(), grant: Default::default() }).await.is_err());
    let _: Empty = c.call::<PendingAnswer>(serde_json::from_value(json!({"id": pid, "decision": "deny"})).unwrap()).await.unwrap();
    assert!(h.engine().engine.addons.get("deploys").is_none());
    let d = c.open_thread(&tid).await.unwrap();
    assert!(d.pending.is_empty() && d.shell.attention.kind != AttentionKind::Addon, "{:?}", d.shell.attention);

    // addon.keep: a held version dropped, the one in use stays.
    written_and_allowed(&c, &tid, manifest("deploys", "1.0.0", json!({}))).await;
    let mut more = manifest("deploys", "2.0.0", json!({}));
    more["permissions"]["commands"] = json!(true);
    let w = c.call::<AddonWrite>(AddonWriteParams { thread_id: Some(tid.clone()), manifest: more, files: files() }).await.unwrap();
    assert!(w.pending_id.is_some());
    let a = c.call::<AddonKeep>(IdParams { id: "deploys".into() }).await.unwrap().addon;
    assert!(a.held.is_none() && a.version == "1.0.0");
    assert!(c.open_thread(&tid).await.unwrap().pending.is_empty(), "its card came down");
}

/// Round 19 (addfix, from the real run on 41c4455eb): `addon.example {id, threadId: ""}` is a card shown in Settings
/// (PROTOCOL.md), as with no `threadId`; it answered `not-found: no thread `.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_example_with_an_empty_thread_id_is_a_card_for_settings() {
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let ex = c.call::<AddonsExamples>(Empty {}).await.unwrap().examples;
    let first = ex.first().expect("an example");
    let r = c.call::<AddonExampleInstall>(AddonExampleParams { id: first.id.clone(), thread_id: Some(String::new()) }).await;
    let Ok(AddonExampleReply { pending: Pending::Addon(card) }) = r else { panic!("a card: {r:?}") };
    assert_eq!(card.thread_id, "");
    assert!(h.engine().engine.addons.get(&first.id).is_none(), "nothing until she allows");
}
