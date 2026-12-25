//! r26-usage (Sam's 2, "OpenCode lost its usage"): OpenCode's limits are read from the server Lumen starts for its
//! look (`opencode serve`, as the catalogue is), not only through `opencode api`, which answers through OpenCode's
//! background service and gave nothing when that service was down, still starting or of another version. Played by
//! `lumen-standin-cli` (its `api` refuses with `noApi`, as with no service to answer; its server answers OpenCode
//! 2.4.2's `{location, data}`). No real OpenCode is started and nothing leaves this computer. A file of its own: the
//! other OpenCode usage tests turn the server off for the whole process (`LUMEN_NEXT_OPENCODE_SERVE=0`).

mod common;

use std::path::PathBuf;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn user_home() -> PathBuf {
    let h = std::env::temp_dir().join(format!("lumen-next-oc-usage-home-{}", std::process::id()));
    std::fs::create_dir_all(&h).unwrap();
    lumen_engine::agents::line_turn::set_user_home_for_tests(h.clone());
    h
}

async fn engine(tag: &str, state: Value) -> Harness {
    unsafe { std::env::remove_var("LUMEN_NEXT_OPENCODE_SERVE") };
    let _home = user_home();
    let tmp = TempDir::new(tag);
    let dir = tmp.path().join("agents bin");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_lumen-standin-cli"));
    #[cfg(unix)]
    std::os::unix::fs::symlink(&exe, dir.join("opencode")).unwrap();
    #[cfg(windows)]
    std::fs::copy(&exe, dir.join("opencode.exe")).unwrap();
    std::fs::write(dir.join("opencode.state.json"), state.to_string()).unwrap();
    let cfg = config(&tmp.path().join("home"), Some(dir.clone().into_os_string()));
    let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
    Harness { tmp, running: Some(running) }
}

/// With `opencode api` giving nothing, OpenCode's meters still come, each with its own reset, from Lumen's own server.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opencodes_meters_come_from_lumens_own_server_when_opencode_api_gives_nothing() {
    let h = engine("oc-usage-served", json!({"noApi": true, "consoleGo": true})).await;
    let (_c, snap, mut ev) = h.client().await;
    let pick = |u: &[Usage]| u.iter().find(|u| u.agent_id == "opencode" && u.readable).cloned();
    let u = match pick(&snap.usage) {
        Some(u) => u,
        None => {
            let evs = ev.until(|e| matches!(e, Event::Usage(u) if pick(&u.usage).is_some())).await;
            let Some(Event::Usage(u)) = evs.last() else { unreachable!() };
            pick(&u.usage).unwrap()
        }
    };
    assert!(!u.no_limits);
    let got: Vec<_> = u.windows.iter().map(|w| (w.name, w.used_pct, w.resets_at)).collect();
    assert_eq!(
        got,
        [
            (UsageWindowName::FiveHours, 40.0, Some(1_900_000_000_000)),
            (UsageWindowName::Week, 12.0, Some(1_900_300_000_000)),
            (UsageWindowName::Month, 5.0, Some(1_901_000_000_000)),
        ]
    );
}

/// OpenCode not signed in to its Console (`data: null`) and no `opencode api`: the meter stays unread, never a guess.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_console_sign_in_opencodes_meter_stays_unread() {
    let h = engine("oc-usage-none", json!({"noApi": true})).await;
    let (c, _snap, _ev) = h.client().await;
    c.call::<UsageRefresh>(Empty {}).await.unwrap();
    // Time for that look to end (the stand-in answers at once).
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    let snap = h.client().await.1;
    let u = snap.usage.iter().find(|u| u.agent_id == "opencode");
    assert!(u.is_none_or(|u| !u.readable && u.windows.is_empty() && !u.no_limits), "{u:?}");
}
