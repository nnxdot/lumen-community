//! Round 27 (lane updates, Sam's 64: "boat plugin should be OFF by default"). The built-in Boat add-on is off on a
//! fresh install and stays off when boat is found (a stand-in script, never boat itself); one she turned on stays on
//! across a restart; one the engine of build 17 turned on by itself, untouched since, goes off once.
mod common;

use std::{ffi::OsString, path::Path, time::Duration};

use common::{TempDir, config};
use lumen_client::{Client, Options};
use lumen_proto::*;
use serde_json::{Value, json};

/// A stand-in for boat: an empty list for every command.
#[cfg(unix)]
fn stand_in(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join("boat");
    std::fs::write(&p, "#!/bin/sh\necho '{\"ok\":true,\"type\":\"sandbox.list\",\"sandboxes\":[]}'\n").unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

async fn start(home: &Path, bin: &Path) -> lumen_engine::Running {
    lumen_engine::start(config(home, Some(OsString::from(bin))), Some(0)).await.expect("engine starts")
}

async fn client(home: &Path) -> Client {
    let opts = Options { home: Some(home.to_path_buf()), client_name: "test".into(), ..Options::default() };
    Client::connect(opts).await.expect("client connects").0
}

/// The add-on's state once the engine has looked for boat.
async fn found(c: &Client) -> Value {
    for _ in 0..100 {
        let v = c.call_value(BOAT_GET, json!({})).await.unwrap();
        if v["found"] == true {
            return v;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("boat was never found");
}

async fn boat_on(c: &Client) -> bool {
    c.call::<AddonsList>(Empty {}).await.unwrap().addons.iter().find(|a| a.id == BOAT_ADDON_ID).expect("boat is listed").enabled
}

/// As build 17 left an add-on it turned on itself when it found boat: on, `foundOnce` at its change time.
fn as_build_17(home: &Path, found_at: i64, changed_at: i64) {
    let d = home.join("addons").join(BOAT_ADDON_ID);
    let mut k: Value = serde_json::from_slice(&std::fs::read(d.join("addon.json")).unwrap()).unwrap();
    k["enabled"] = json!(true);
    k["updatedAt"] = json!(changed_at);
    std::fs::write(d.join("addon.json"), serde_json::to_vec_pretty(&k).unwrap()).unwrap();
    std::fs::write(d.join("storage.json"), serde_json::to_vec(&json!({ "foundOnce": found_at })).unwrap()).unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn boat_is_off_by_default_even_when_boat_is_found() {
    let tmp = TempDir::new("boat-off");
    let (home, bin) = (tmp.path().join("home"), tmp.path().join("bin"));
    stand_in(&bin);
    let e = start(&home, &bin).await;
    let c = client(&home).await;
    let s = found(&c).await;
    assert_eq!(s["on"], false, "found, and still off");
    assert!(!boat_on(&c).await);
    let activity = json!({"id":"bx_unknown", "threadId":"t-unknown"});
    assert!(c.call_value(BOAT_ACTIVITY, activity.clone()).await.is_err());
    // She turns it on: it stays on after a restart.
    c.call::<AddonEnable>(AddonEnableParams { id: BOAT_ADDON_ID.into(), enabled: true, device: None }).await.unwrap();
    assert_eq!(c.call_value(BOAT_ACTIVITY, activity).await.unwrap(), json!({}));
    drop(c);
    e.shutdown().await;
    let e = start(&home, &bin).await;
    let c = client(&home).await;
    found(&c).await;
    assert!(boat_on(&c).await, "her choice is kept");
    drop(c);
    e.shutdown().await;
}

#[cfg(unix)]
#[tokio::test]
async fn the_engine_s_own_turning_on_is_taken_back_once_and_hers_is_kept() {
    let tmp = TempDir::new("boat-b17");
    let (home, bin) = (tmp.path().join("home"), tmp.path().join("bin"));
    stand_in(&bin);
    let t = lumen_engine::util::now_ms() - 86_400_000;
    // Turned on by build 17's engine, untouched: off now, and only once.
    let e = start(&home, &bin).await;
    e.shutdown().await;
    as_build_17(&home, t, t + 2);
    let e = start(&home, &bin).await;
    let c = client(&home).await;
    found(&c).await;
    assert!(!boat_on(&c).await, "the engine's own turning on is taken back");
    c.call::<AddonEnable>(AddonEnableParams { id: BOAT_ADDON_ID.into(), enabled: true, device: None }).await.unwrap();
    drop(c);
    e.shutdown().await;
    let e = start(&home, &bin).await;
    let c = client(&home).await;
    found(&c).await;
    assert!(boat_on(&c).await, "turned on by her after: kept");
    drop(c);
    e.shutdown().await;

    // Turned on by her ten minutes after the engine found boat: kept on.
    let tmp2 = TempDir::new("boat-hers");
    let home2 = tmp2.path().join("home");
    let e = start(&home2, &bin).await;
    e.shutdown().await;
    as_build_17(&home2, t, t + 10 * 60_000);
    let e = start(&home2, &bin).await;
    let c = client(&home2).await;
    found(&c).await;
    assert!(boat_on(&c).await, "her own switch is kept");
    drop(c);
    e.shutdown().await;
}
