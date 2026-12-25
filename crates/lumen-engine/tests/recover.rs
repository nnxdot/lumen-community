//! Round 16 (recover): the engine recovers by itself. Its own files that can't be read are set aside (kept, named with
//! the time), never written over, and listed in Health; a damaged database is started from the newest backup; one
//! request that hangs lets go of its connection's line, so the app's other requests are answered; `engine.ping` is
//! answered at once. On the real engine through the client, with the fake agent and the keystore's stand-in in memory.
#![allow(dead_code)]

mod common;

use std::{path::Path, time::Duration};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn init() {
    // SAFETY: set before any engine of this test binary starts; every test here wants the same.
    unsafe {
        std::env::set_var("LUMEN_KEYSTORE_STANDIN", "memory");
        std::env::set_var("LUMEN_NEXT_TEST_STALL", "1");
        std::env::set_var("LUMEN_NEXT_LINE_LIMIT_MS", "400");
    }
}

fn damaged(home: &Path, name: &str) -> Vec<String> {
    std::fs::read_dir(home)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(&format!("{name}.damaged-")))
        .collect()
}

async fn recovered(c: &lumen_client::Client) -> Vec<String> {
    let st = c.call_value("health.get", json!({})).await.unwrap();
    st["did"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["check"] == "recovered")
        .map(|d| d["words"].as_str().unwrap().to_string())
        .collect()
}

fn plain(k: &str, v: &str) -> McpValue {
    McpValue { key: k.into(), value: Some(v.into()), secret: false, set: false }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn its_own_files_that_cant_be_read_are_set_aside_at_start_and_listed_in_health() {
    init();
    let tmp = TempDir::new("recover-start");
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    // Half-written, empty, the wrong shape, and far too big.
    std::fs::write(home.join("agent-env.json"), b"{\"fake\": [{\"key\": \"A\", \"val").unwrap();
    std::fs::write(home.join("agent-env-secrets.json"), b"").unwrap();
    std::fs::write(home.join("agent-instances.json"), b"{\"not\": \"a list\"}").unwrap();
    std::fs::write(home.join("path.json"), vec![b' '; 17 << 20]).unwrap();
    // A file the engine holds is never set aside (PROTOCOL.md "A held engine").
    std::fs::write(home.join("set.json"), b"{ not json").unwrap();
    let mut h = Harness { tmp, running: Some(lumen_engine::start(common::config(&home, None), Some(0)).await.expect("it starts")) };
    let (c, _, _ev) = h.client().await;
    for name in ["agent-env.json", "agent-env-secrets.json", "agent-instances.json", "path.json"] {
        assert!(!home.join(name).exists(), "{name} set aside");
        assert_eq!(damaged(&home, name).len(), 1, "{name} kept beside it");
    }
    assert_eq!(std::fs::read(home.join(&damaged(&home, "agent-env.json")[0])).unwrap(), b"{\"fake\": [{\"key\": \"A\", \"val", "kept byte for byte");
    assert!(home.join("set.json").exists() && damaged(&home, "set.json").is_empty(), "held, not set aside");
    let said = recovered(&c).await;
    assert_eq!(said.len(), 4, "{said:?}");
    assert!(said.iter().any(|w| w.contains("agent-env.json") && w.contains("half-written")), "{said:?}");
    assert!(said.iter().any(|w| w.contains("path.json") && w.contains("MB")), "{said:?}");
    assert!(!home.join(lumen_engine::setup::recover::NOTES).exists(), "the notes moved into Health's list");
    // The part starts empty and works.
    let r = c.call::<AgentEnv>(AgentEnvParams { agent_id: "fake".into() }).await.unwrap();
    assert!(r.values.is_empty());
    c.call::<AgentEnvSet>(AgentEnvSetParams { agent_id: "fake".into(), values: vec![plain("A", "1")] }).await.unwrap();
    // Said once: a second engine on the same folder says nothing new.
    h.shutdown().await;
    let r2 = lumen_engine::start(common::config(&home, None), Some(0)).await.unwrap();
    let opts = lumen_client::Options { home: Some(home.clone()), client_name: "test".into(), ..Default::default() };
    let (c2, _, _) = lumen_client::Client::connect(opts).await.unwrap();
    assert_eq!(recovered(&c2).await.len(), 4, "listed once");
    r2.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_env_file_that_goes_bad_while_running_is_set_aside_never_written_over() {
    init();
    let mut h = Harness::new().await;
    let (c, _, _ev) = h.client().await;
    let home = h.home();
    c.call::<AgentEnvSet>(AgentEnvSetParams { agent_id: "fake".into(), values: vec![plain("KEEP_ME", "yes")] }).await.unwrap();
    // Damaged on disk (a half-written copy, a tool that wrote over it).
    let bad = b"{\"fake\": [{\"key\": \"KEEP_ME\", \"value\": \"yes\", \"sec";
    std::fs::write(home.join("agent-env.json"), bad).unwrap();
    // Her next change: before round 16 it wrote a new file over the damaged one.
    c.call::<AgentEnvSet>(AgentEnvSetParams { agent_id: "fake".into(), values: vec![plain("OTHER", "2")] }).await.unwrap();
    let kept = damaged(&home, "agent-env.json");
    assert_eq!(kept.len(), 1);
    assert_eq!(std::fs::read(home.join(&kept[0])).unwrap(), bad, "what was there is kept");
    let now: Value = serde_json::from_slice(&std::fs::read(home.join("agent-env.json")).unwrap()).unwrap();
    assert_eq!(now["fake"][0]["key"], "OTHER");
    let said = recovered(&c).await;
    assert!(said.iter().any(|w| w.contains("agent-env.json") && w.contains("kept as")), "{said:?}");
    h.shutdown().await;
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unreadable_env_file_is_set_aside() {
    use std::os::unix::fs::PermissionsExt;
    init();
    let tmp = TempDir::new("recover-perm");
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("agent-env.json"), b"{}").unwrap();
    std::fs::set_permissions(home.join("agent-env.json"), std::fs::Permissions::from_mode(0o000)).unwrap();
    // Root reads anything: then there is nothing to see.
    if std::fs::read(home.join("agent-env.json")).is_ok() {
        return;
    }
    let mut h = Harness { tmp, running: Some(lumen_engine::start(common::config(&home, None), Some(0)).await.unwrap()) };
    let (c, _, _) = h.client().await;
    assert!(!home.join("agent-env.json").exists());
    assert!(recovered(&c).await.iter().any(|w| w.contains("can't be read")));
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_damaged_database_starts_from_the_newest_backup() {
    init();
    let mut h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let home = h.home();
    let repo = h.repo("kept");
    let p = c.call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None }).await.unwrap();
    let tid = c.call::<ThreadCreate>(create(Some(&p.project.id), Access::AcceptEdits, "in the backup")).await.unwrap().thread_id;
    ev.until_idle(&tid).await;
    c.call::<BackupMake>(Empty {}).await.unwrap();
    drop(c);
    h.shutdown().await;
    for side in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(home.join(format!("lumen-next.db{side}")));
    }
    std::fs::write(home.join("lumen-next.db"), vec![b'x'; 8192]).unwrap();
    h.running = Some(lumen_engine::start(common::config(&home, None), Some(0)).await.expect("it starts all the same"));
    let (c, snap, _) = h.client().await;
    assert!(snap.threads.iter().any(|t| t.id == tid), "the backup's thread is back");
    assert_eq!(damaged(&home, "lumen-next.db").len(), 1, "the damaged database kept");
    let said = recovered(&c).await;
    assert!(said.iter().any(|w| w.contains("database") && w.contains("backup of")), "{said:?}");
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_damaged_database_with_no_backup_starts_empty() {
    init();
    let tmp = TempDir::new("recover-db");
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("lumen-next.db"), vec![b'x'; 8192]).unwrap();
    let mut h = Harness { tmp, running: Some(lumen_engine::start(common::config(&home, None), Some(0)).await.expect("it starts")) };
    let (c, snap, _) = h.client().await;
    assert!(snap.threads.is_empty());
    assert!(recovered(&c).await.iter().any(|w| w.contains("empty workspace")));
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_request_that_hangs_lets_go_of_the_line_and_a_ping_is_answered_at_once() {
    init();
    let mut h = Harness::new().await;
    let (c, _, _ev) = h.client().await;
    // One request on the line that takes 6 s.
    let slow = {
        let c = c.clone();
        tokio::spawn(async move { c.call_value("test.stall", json!({"how": "line", "ms": 6000})).await })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    // A ping goes past it at once.
    let t = std::time::Instant::now();
    c.call_value("engine.ping", json!({})).await.unwrap();
    assert!(t.elapsed() < Duration::from_millis(300), "ping took {:?}", t.elapsed());
    // The next request on the same line is answered once the limit (400 ms here) lets go of the line.
    let t = std::time::Instant::now();
    tokio::time::timeout(Duration::from_secs(3), c.call_value("health.get", json!({}))).await.expect("answered").unwrap();
    assert!(t.elapsed() < Duration::from_secs(2), "health.get took {:?}", t.elapsed());
    // The slow one still gets its own answer.
    tokio::time::timeout(Duration::from_secs(10), slow).await.unwrap().unwrap().unwrap();
    // And Health says what was slow, once.
    let said = recovered(&c).await;
    assert_eq!(said.iter().filter(|w| w.contains("test.stall")).count(), 1, "{said:?}");
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn requests_on_the_line_still_keep_their_order() {
    init();
    let mut h = Harness::new().await;
    let (c, _, _ev) = h.client().await;
    let a = {
        let c = c.clone();
        tokio::spawn(async move {
            c.call::<AgentEnvSet>(AgentEnvSetParams { agent_id: "fake".into(), values: vec![plain("N", "1")] }).await
        })
    };
    tokio::time::sleep(Duration::from_millis(5)).await;
    c.call::<AgentEnvSet>(AgentEnvSetParams { agent_id: "fake".into(), values: vec![plain("N", "2")] }).await.unwrap();
    a.await.unwrap().unwrap();
    let r = c.call::<AgentEnv>(AgentEnvParams { agent_id: "fake".into() }).await.unwrap();
    assert_eq!(r.values[0].value.as_deref(), Some("2"), "the second change came last");
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_backlog_does_not_hide_a_running_agents_events_while_pings_still_work() {
    init();
    let mut h = Harness::new().await;
    let (viewer, _, mut events) = h.client().await;
    let (sender, _, _rx) = h.client().await;
    // Several slow requests from the viewer. Only the one doing work may hold its events.
    let mut tasks = vec![];
    for _ in 0..6 {
        let c = viewer.clone();
        tasks.push(tokio::spawn(async move {
            c.call_value("test.stall", json!({"how":"line","ms":3000})).await
        }));
    }
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert!(viewer.check(Duration::from_millis(250)).await, "a slow request caused a false disconnect on resume");
    let id = sender.call::<ThreadCreate>(create(None, Access::Auto, "hello")).await.unwrap().thread_id;
    let updates = tokio::time::timeout(Duration::from_millis(1200), events.until(|e|
        matches!(e, Event::Shell(s) if s.thread.id == id))).await;
    assert!(updates.is_ok(), "a healthy ping masked a blocked event stream");
    for task in tasks { task.abort(); }
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_paired_viewer_repeatedly_reconnects_without_restarting_work_or_losing_live_updates() {
    init();
    let mut h = Harness::with(|cfg| {
        cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
        cfg.remote_port = Some(0);
    }).await;
    let (local, _, mut desktop) = h.client().await;
    let (phone, mut events) = paired_android(&local).await;
    let tid = local.create_thread(create(None, Access::Auto, "hello")).await.unwrap();
    desktop.until_idle(&tid).await;
    phone.open_thread(&tid).await.unwrap();
    for i in 0..3 {
        let text = format!("one delivery {i}");
        phone.send(&tid, &text).await.unwrap();
        phone.drop_connection();
        desktop.until_run_ends(&tid).await;
        tokio::time::timeout(Duration::from_secs(8), async {
            while let Some(event) = events.0.recv().await {
                if matches!(event, lumen_client::ClientEvent::Reopened(d) if d.shell.id == tid) { return; }
            }
            panic!("phone event stream closed");
        }).await.expect("phone reopened the conversation");
        assert!(phone.check(Duration::from_secs(2)).await);
        let d = phone.open_thread(&tid).await.unwrap();
        assert_eq!(d.entries.iter().filter(|e| matches!(e, Entry::User(u) if u.text == text)).count(), 1);
        assert!(whole_reply_in(&d.entries).unwrap().text.contains(&text));
        events.drain();
        local.send(&tid, "live again").await.unwrap();
        let seen = events.until_run_ends(&tid).await;
        assert!(seen.iter().any(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid)));
        desktop.until_run_ends(&tid).await;
    }
    phone.close();
    h.shutdown().await;
}
