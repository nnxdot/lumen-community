//! r27-usage (Sam's answer 2, "Yes read Opencode sign in files"): OpenCode Go's meters on the real engine. OpenCode's
//! own report (`opencode api GET /api/experimental/usage/limits`, played by `lumen-standin-cli`) comes first; where it
//! has none (`data: null`: a Go key alone, no Console sign-in) the Go key OpenCode itself keeps is read, read-only, from
//! a fake OpenCode data folder in this test's own home (`set_user_home_for_tests`; the person's OpenCode files are never
//! read), and a stand-in for opencode.ai on 127.0.0.1 (`Services::standins`) is asked with it. No real OpenCode is
//! started and nothing leaves this computer.

mod common;

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

type Seen = Arc<Mutex<Vec<(String, String)>>>;

/// The stand-in for opencode.ai: answers each key with its own answer (else 401), and keeps each request's path and
/// bearer.
async fn standin(answers: Vec<(&'static str, u16, Value)>) -> (String, Seen) {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let seen: Seen = Arc::default();
    let s2 = seen.clone();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = l.accept().await {
            let mut buf = vec![0u8; 8192];
            let n = s.read(&mut buf).await.unwrap_or(0);
            let head = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = head.split_whitespace().nth(1).unwrap_or("").to_string();
            let key =
                head.lines().find_map(|l| l.strip_prefix("Authorization: Bearer ")).unwrap_or("").trim().to_string();
            s2.lock().unwrap().push((path, key.clone()));
            let (status, body) = answers
                .iter()
                .find(|(k, _, _)| *k == key)
                .map(|(_, s, b)| (*s, b.to_string()))
                .unwrap_or((401, json!({"error": "api_key_expired"}).to_string()));
            let reply = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(reply.as_bytes()).await;
        }
    });
    (base, seen)
}

/// This test's home, with OpenCode's data folder as OpenCode 2 keeps it: the Go key in its database (`credential`), an
/// older `auth.json` beside it. The same for every test here (the home is set once per process).
fn user_home() -> PathBuf {
    static MADE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    MADE.get_or_init(make_home).clone()
}

fn make_home() -> PathBuf {
    let h = std::env::temp_dir().join(format!("lumen-next-go27-home-{}", std::process::id()));
    let data = h.join(".local").join("share").join("opencode");
    std::fs::create_dir_all(&data).unwrap();
    let db = rusqlite::Connection::open(data.join("opencode.db")).unwrap();
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS credential (id TEXT PRIMARY KEY, integration_id TEXT, value TEXT NOT NULL, active INTEGER, time_created INTEGER NOT NULL)",
    )
    .unwrap();
    db.execute(
        "INSERT OR REPLACE INTO credential VALUES ('c1', 'opencode-go', ?1, 1, 1)",
        [json!({"type": "key", "key": "go-db-key"}).to_string()],
    )
    .unwrap();
    drop(db);
    std::fs::write(data.join("auth.json"), auth()).unwrap();
    lumen_engine::agents::line_turn::set_user_home_for_tests(h.clone());
    h
}

fn auth() -> String {
    json!({"opencode-go": {"type": "api", "key": "go-auth-key"}}).to_string()
}

fn data(home: &Path) -> PathBuf {
    home.join(".local").join("share").join("opencode")
}

/// An engine whose `opencode` is the stand-in CLI with `state`, calling `base` for opencode.ai.
async fn engine(tag: &str, state: Option<Value>, base: &str) -> Harness {
    unsafe { std::env::set_var("LUMEN_NEXT_OPENCODE_SERVE", "0") };
    let tmp = TempDir::new(tag);
    let dir = tmp.path().join("agents bin");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_lumen-standin-cli"));
    #[cfg(unix)]
    std::os::unix::fs::symlink(&exe, dir.join("opencode")).unwrap();
    #[cfg(windows)]
    std::fs::copy(&exe, dir.join("opencode.exe")).unwrap();
    if let Some(s) = state {
        std::fs::write(dir.join("opencode.state.json"), s.to_string()).unwrap();
    }
    let mut cfg = config(&tmp.path().join("home"), Some(dir.clone().into_os_string()));
    cfg.services = lumen_engine::bots::Services::standins(base);
    let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
    Harness { tmp, running: Some(running) }
}

/// OpenCode's usage once `want` holds: from the snapshot when it already does, else from the events that follow.
async fn opencode_usage(snap: &[Usage], ev: &mut Events, want: impl Fn(&Usage) -> bool) -> Usage {
    let pick = |u: &[Usage]| u.iter().find(|u| u.agent_id == "opencode" && want(u)).cloned();
    if let Some(u) = pick(snap) {
        return u;
    }
    let evs = ev.until(|e| matches!(e, Event::Usage(u) if pick(&u.usage).is_some())).await;
    let Some(Event::Usage(u)) = evs.last() else { unreachable!() };
    pick(&u.usage).unwrap()
}

fn untouched(home: &Path, db_before: &[u8]) {
    assert_eq!(std::fs::read_to_string(data(home).join("auth.json")).unwrap(), auth(), "auth.json is only read");
    assert_eq!(std::fs::read(data(home).join("opencode.db")).unwrap(), db_before, "OpenCode's database is only read");
}

/// OpenCode's own report has meters: they are shown, and opencode.ai is never asked (the key is not even sent).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opencodes_own_report_first() {
    let home = user_home();
    let before = std::fs::read(data(&home).join("opencode.db")).unwrap();
    let (base, seen) = standin(vec![("go-db-key", 200, json!({"usage": {"rolling": {"percent": 62}}}))]).await;
    let h = engine("go27-report", None, &base).await;
    let (c, snap, mut ev) = h.client().await;
    let u = opencode_usage(&snap.usage, &mut ev, |u| u.windows.iter().any(|w| w.used_pct == 25.0)).await;
    assert!(u.readable && !u.no_limits);
    let got: Vec<_> = u.windows.iter().map(|w| (w.name, w.used_pct, w.resets_at)).collect();
    assert_eq!(got, [(UsageWindowName::FiveHours, 25.0, Some(1_900_000_000_000)), (UsageWindowName::Week, 10.0, None)]);
    c.call::<UsageRefresh>(Empty {}).await.unwrap();
    let _ = opencode_usage(&[], &mut ev, |u| u.windows.iter().any(|w| w.used_pct == 25.0)).await;
    assert!(seen.lock().unwrap().is_empty(), "opencode.ai was asked: {:?}", seen.lock().unwrap());
    untouched(&home, &before);
}

/// A Go key alone: OpenCode's report says `data: null`, so the Go plan's meters come from opencode.ai with the key in
/// OpenCode's database (before the older auth.json's), with the 5 h, Week and Month the reply holds.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_go_key_alone_reads_the_meters_from_opencode_ai() {
    let home = user_home();
    let before = std::fs::read(data(&home).join("opencode.db")).unwrap();
    let meters = json!({"usage": {
        "rolling": {"status": "ok", "percent": 62, "resetsAt": "2026-12-04T15:30:00Z"},
        "weekly": {"status": "ok", "percent": 30, "resetsAt": "2026-12-08T00:00:00Z"},
        "monthly": {"status": "ok", "percent": 8, "resetsAt": "2027-01-01T00:00:00Z"},
    }});
    let (base, seen) = standin(vec![("go-db-key", 200, meters)]).await;
    let h = engine("go27-key", Some(json!({"limitsNull": true})), &base).await;
    let (_c, snap, mut ev) = h.client().await;
    let u = opencode_usage(&snap.usage, &mut ev, |u| u.windows.iter().any(|w| w.used_pct == 62.0)).await;
    assert!(u.readable && u.read_at.is_some() && !u.no_limits);
    let got: Vec<_> = u.windows.iter().map(|w| (w.name, w.used_pct, w.resets_at)).collect();
    assert_eq!(
        got,
        [
            (UsageWindowName::FiveHours, 62.0, Some(1_796_398_200_000)),
            (UsageWindowName::Week, 30.0, Some(1_796_688_000_000)),
            (UsageWindowName::Month, 8.0, Some(1_798_761_600_000)),
        ]
    );
    let asked = seen.lock().unwrap().clone();
    assert!(!asked.is_empty() && asked.iter().all(|(p, k)| p == "/opencode-go/usage" && k == "go-db-key"), "{asked:?}");
    // The key never reaches the app: nothing the engine sends holds it.
    let snap = h.client().await.1;
    assert!(!serde_json::to_string(&snap).unwrap().contains("go-db-key"), "the key left the engine");
    untouched(&home, &before);
}

/// Neither gives meters (no report at all, and every key turned away): the meter stays unread, never a guess and never
/// "no limits"; each of OpenCode's keys was tried once, in order.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_report_or_a_go_plan_the_meter_is_unread() {
    let home = user_home();
    let before = std::fs::read(data(&home).join("opencode.db")).unwrap();
    let (base, seen) = standin(vec![("go-db-key", 403, json!({"error": "no go plan"}))]).await;
    let h = engine("go27-none", Some(json!({"noApi": true})), &base).await;
    let (c, _snap, _ev) = h.client().await;
    c.call::<UsageRefresh>(Empty {}).await.unwrap();
    let snap = h.client().await.1;
    let u = snap.usage.iter().find(|u| u.agent_id == "opencode");
    assert!(u.is_none_or(|u| !u.readable && u.windows.is_empty() && !u.no_limits), "{u:?}");
    // The probe's reading may end after the refresh answers: wait for both keys to be tried (20 s at most).
    let mut keys: Vec<String> = vec![];
    for _ in 0..200 {
        keys = seen.lock().unwrap().iter().map(|(_, k)| k.clone()).collect();
        if keys.len() >= 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    // The engine's first look and the refresh may both ask: each tries the database's key, then auth.json's.
    assert_eq!(keys.first().map(String::as_str), Some("go-db-key"), "{keys:?}");
    assert!(
        keys.iter().any(|k| k == "go-auth-key") && keys.iter().all(|k| k == "go-db-key" || k == "go-auth-key"),
        "{keys:?}"
    );
    untouched(&home, &before);
}
