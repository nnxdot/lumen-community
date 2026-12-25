//! r22-updates (AGENTSETUP.md, "Knowing there is an update" and "Updating by itself"): each agent's newest version
//! from a stand-in for npm's registry on this computer, whether and how Lumen can update it, Devin's "from" read just
//! before its update, and an update by itself that waits for the agent's turn to end. Stand-ins only: the agents are
//! `lumen-standin`, the registry a small server on 127.0.0.1 (never the real one), and the engine runs the fake agent,
//! so it calls no address that isn't this computer's.

mod common;

use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use common::*;
use lumen_proto::*;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// A stand-in for npm's registry: `/<package>/latest` answers `{"version": …}` for the packages it holds, 404 for
/// the others, and 500 for all while it is made to fail.
struct Registry {
    url: String,
    versions: Arc<Mutex<Option<Vec<(String, String)>>>>,
    hits: Arc<AtomicUsize>,
}

impl Registry {
    async fn new(versions: &[(&str, &str)]) -> Registry {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let versions = Arc::new(Mutex::new(Some(
            versions.iter().map(|(p, v)| (p.to_string(), v.to_string())).collect::<Vec<_>>(),
        )));
        let hits = Arc::new(AtomicUsize::new(0));
        let (vs, hs) = (versions.clone(), hits.clone());
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = listener.accept().await else { return };
                let (vs, hs) = (vs.clone(), hs.clone());
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 2048];
                    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                        match s.read(&mut chunk).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => buf.extend_from_slice(&chunk[..n]),
                        }
                    }
                    hs.fetch_add(1, Ordering::SeqCst);
                    let head = String::from_utf8_lossy(&buf).to_string();
                    let path = head.split_whitespace().nth(1).unwrap_or("").to_string();
                    let (status, body) = match vs.lock().unwrap().clone() {
                        None => ("500 Internal Server Error", "{}".to_string()),
                        Some(list) => match list.iter().find(|(p, _)| path == format!("/{p}/latest")) {
                            Some((p, v)) => ("200 OK", json!({"name": p, "version": v}).to_string()),
                            None => ("404 Not Found", json!({"error": "Not found"}).to_string()),
                        },
                    };
                    let answer = format!(
                        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = s.write_all(answer.as_bytes()).await;
                });
            }
        });
        Registry { url, versions, hits }
    }

    fn fail(&self) {
        *self.versions.lock().unwrap() = None;
    }
}

/// An engine on the stand-ins' folder, with the registry (if any), a quick tick, and these agents turned off.
async fn engine(tmp: TempDir, dir: &Path, registry: Option<&Registry>, off: &[&str]) -> Harness {
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    if !off.is_empty() {
        std::fs::write(home.join("agent-updates.json"), json!({ "off": off }).to_string()).unwrap();
    }
    let mut cfg = config(&home, Some(dir.as_os_str().to_owned()));
    cfg.agent_registry = registry.map(|r| r.url.clone());
    cfg.agent_update_tick = Duration::from_millis(100);
    let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
    Harness { tmp, running: Some(running) }
}

fn find<'a>(agents: &'a [Agent], id: &str) -> &'a Agent {
    agents.iter().find(|a| a.id == id).unwrap_or_else(|| panic!("no agent {id}"))
}

async fn agents_until(ev: &mut Events, f: impl Fn(&[Agent]) -> bool) -> Vec<Agent> {
    match ev.until(|e| matches!(e, Event::Agents(a) if f(&a.agents))).await.pop() {
        Some(Event::Agents(a)) => a.agents,
        _ => unreachable!(),
    }
}

// client_for can already have consumed the update when it finds the installed agent.
// Wait for an event only if the same state isn't in that initial snapshot yet.
async fn latest_claude(snap: Snapshot, ev: &mut Events) -> Vec<Agent> {
    let ready = |agents: &[Agent]| agents.iter().any(|a| a.id == "claude" && a.latest.is_some() && a.can_update);
    if ready(&snap.agents) {
        return snap.agents;
    }
    agents_until(ev, ready).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_newest_comes_from_its_registry_and_goes_when_it_cant_be_read() {
    let reg = Registry::new(&[("@anthropic-ai/claude-code", "2.1.41")]).await;
    let tmp = TempDir::new("r22-latest");
    let s = StandIn::new(tmp.path(), &["claude"]);
    s.script("claude", json!({"version": "2.1.40 (Claude Code)", "runs": []}));
    let mut h = engine(tmp, &s.dir.clone(), Some(&reg), &["claude"]).await;
    let (c, snap, mut ev) = h.client_for("claude").await;
    let list = latest_claude(snap, &mut ev).await;
    let claude = find(&list, "claude");
    assert_eq!(claude.latest.as_deref(), Some("2.1.41"));
    assert!(claude.can_update);
    assert_eq!(claude.update_way.as_deref(), Some("its own updater"));
    assert!(!claude.auto_update, "turned off in its file");
    // Not installed: nothing to update; no package of its own at the registry: no newest, never guessed.
    assert!(!find(&list, "codex").can_update);
    assert!(find(&list, "codex").latest.is_none(), "the stand-in has no @openai/codex");
    assert!(find(&list, "muse").latest.is_none());
    // Turned off: it never updates by itself.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!ev.drain().iter().any(|e| matches!(e, Event::AgentJob(_))));
    // The registry fails: a look now leaves its newest out.
    let before = reg.hits.load(Ordering::SeqCst);
    reg.fail();
    c.call::<AgentCheckLatest>(Empty {}).await.unwrap();
    let list = agents_until(&mut ev, |a| a.iter().any(|x| x.id == "claude" && x.latest.is_none())).await;
    assert!(find(&list, "claude").can_update, "its way stays");
    assert!(reg.hits.load(Ordering::SeqCst) > before);
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_a_registry_nothing_is_looked_for() {
    let tmp = TempDir::new("r22-none");
    let s = StandIn::new(tmp.path(), &["claude"]);
    s.script("claude", json!({"version": "2.1.40 (Claude Code)", "runs": []}));
    let mut h = engine(tmp, &s.dir.clone(), None, &[]).await;
    let (c, snap, mut ev) = h.client_for("claude").await;
    c.call::<AgentCheckLatest>(Empty {}).await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    let mut list = snap.agents.clone();
    for e in ev.drain() {
        assert!(!matches!(e, Event::AgentJob(_)), "no update without a newest");
        if let Event::Agents(a) = e {
            list = a.agents;
        }
    }
    assert!(find(&list, "claude").latest.is_none());
    assert!(find(&list, "claude").auto_update);
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auto_update_is_kept_and_an_unknown_agent_is_refused() {
    let tmp = TempDir::new("r22-auto");
    let s = StandIn::new(tmp.path(), &["claude"]);
    s.script("claude", json!({"version": "2.1.40 (Claude Code)", "runs": []}));
    let mut h = engine(tmp, &s.dir.clone(), None, &[]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let file = h.home().join("agent-updates.json");
    c.call::<AgentAutoUpdate>(AgentAutoUpdateParams { id: "claude".into(), on: false }).await.unwrap();
    let list = agents_until(&mut ev, |a| a.iter().any(|x| x.id == "claude" && !x.auto_update)).await;
    assert!(find(&list, "codex").auto_update, "each its own");
    let kept: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(kept, json!({"off": ["claude"]}));
    c.call::<AgentAutoUpdate>(AgentAutoUpdateParams { id: "claude".into(), on: true }).await.unwrap();
    agents_until(&mut ev, |a| a.iter().any(|x| x.id == "claude" && x.auto_update)).await;
    assert!(!file.exists(), "on is the default and is not written");
    let e = c.call::<AgentAutoUpdate>(AgentAutoUpdateParams { id: "nobody".into(), on: false }).await.unwrap_err();
    assert!(format!("{e:?}").contains("nobody"), "{e:?}");
    h.shutdown().await;
}

fn turn() -> serde_json::Value {
    let sid = "sess-r22";
    json!([
        {"out": {"type":"system","subtype":"init","session_id":sid,"model":"claude-opus-5-5","tools":[]}},
        {"expect": "\"subtype\":\"initialize\""},
        {"expect": "\"type\":\"user\""},
        {"out": {"type":"stream_event","session_id":sid,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}},
        {"out": {"type":"stream_event","session_id":sid,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"working on it"}}}},
        {"sleep": 1500},
        {"out": {"type":"result","subtype":"success","is_error":false,"session_id":sid,"result":"done","total_cost_usd":0.01}},
        {"waitEof": true}
    ])
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_updates_by_itself_only_between_its_turns_and_once_for_a_version() {
    let reg = Registry::new(&[("@anthropic-ai/claude-code", "2.1.41")]).await;
    let tmp = TempDir::new("r22-between");
    let s = StandIn::new(tmp.path(), &["claude"]);
    s.script(
        "claude",
        json!({
            "version": "2.1.40 (Claude Code)",
            "runs": [turn()],
            "byArgs": {"update": [{"out": "Current version: 2.1.40"}, {"out": "Checking for updates..."}, {"sleep": 200}]}
        }),
    );
    // Off at start, so the update can't begin before the turn does.
    let mut h = engine(tmp, &s.dir.clone(), Some(&reg), &["claude"]).await;
    let (c, snap, mut ev) = h.client_for("claude").await;
    latest_claude(snap, &mut ev).await;
    let mut p = create(None, Access::Plan, "hi");
    p.agent_id = "claude".into();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.run == RunState::Working)).await;
    // Turned on while its turn runs: the update waits for the turn to end.
    c.call::<AgentAutoUpdate>(AgentAutoUpdateParams { id: "claude".into(), on: true }).await.unwrap();
    let seen = ev.until(|e| matches!(e, Event::AgentJob(j) if j.job.agent_id == "claude")).await;
    let idle_at = seen
        .iter()
        .position(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.run == RunState::Idle))
        .expect("the turn ended before the update began");
    let job_at = seen.len() - 1;
    assert!(idle_at < job_at);
    let Some(Event::AgentJob(j)) = seen.last() else { unreachable!() };
    assert_eq!(j.job.kind, AgentJobKind::Update);
    assert_eq!(j.job.steps[0].command.as_deref(), Some("claude update"));
    let id = j.job.id.clone();
    let done = match ev
        .until(|e| matches!(e, Event::AgentJob(j) if j.job.id == id && j.job.state != AgentJobState::Working))
        .await
        .pop()
    {
        Some(Event::AgentJob(j)) => j.job,
        _ => unreachable!(),
    };
    assert_eq!(done.state, AgentJobState::Failed, "{done:#?}");
    assert_eq!(done.after.as_deref(), Some("2.1.40"));
    assert!(done.words.as_deref().unwrap().contains("2.1.41"));
    // Still behind the newest (the stand-in stays on 2.1.40): never tried again for that version within six hours.
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert!(
        !ev.drain().iter().any(|e| matches!(e, Event::AgentJob(j) if j.job.id != id)),
        "one try per newest version"
    );
    let starts = s.log("claude").iter().filter(|e| e["argv"][0] == "update").count();
    assert_eq!(starts, 1);
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn devins_from_is_read_just_before_its_update_and_up_to_date_is_said() {
    let tmp = TempDir::new("r22-devin");
    let s = StandIn::new(tmp.path(), &["devin"]);
    s.script("devin", json!({"version": "3000.16.11", "runs": []}));
    let mut h = engine(tmp, &s.dir.clone(), None, &[]).await;
    let (c, snap, mut ev) = h.client_for("devin").await;
    assert_eq!(find(&snap.agents, "devin").version.as_deref(), Some("3000.16.11"));
    // Devin updated itself while Lumen wasn't looking; its updater says so.
    s.script(
        "devin",
        json!({"version": "3000.16.16", "runs": [], "byArgs": {"update": [{"out": "You are already on the latest version (3000.16.16)"}]}}),
    );
    let job = c.call::<AgentUpdate>(AgentIdParams { agent_id: "devin".into() }).await.unwrap().job;
    let id = job.id.clone();
    let done = match ev
        .until(|e| matches!(e, Event::AgentJob(j) if j.job.id == id && j.job.state != AgentJobState::Working))
        .await
        .pop()
    {
        Some(Event::AgentJob(j)) => j.job,
        _ => unreachable!(),
    };
    assert_eq!(done.state, AgentJobState::Done, "{done:#?}");
    assert_eq!(done.before.as_deref(), Some("3000.16.16"), "read again just before");
    assert_eq!(done.words.as_deref(), Some("Devin was up to date already (3000.16.16)."));
    h.shutdown().await;
}

/// An agent Lumen can't update says so in its data, so the update key never lists it.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_agent_with_no_way_here_cant_be_updated() {
    let tmp = TempDir::new("r22-noway");
    let dir = tmp.path().join("opt").join("homebrew").join("bin");
    std::fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_lumen-standin"), dir.join("muse")).unwrap();
    std::fs::write(dir.join("muse.script.json"), json!({"version": "1.4.25", "runs": []}).to_string()).unwrap();
    let reg = Registry::new(&[]).await;
    let mut h = engine(tmp, &dir, Some(&reg), &[]).await;
    let (c, snap, mut ev) = h.client_for("muse").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let mut list = snap.agents.clone();
    for e in ev.drain() {
        if let Event::Agents(a) = e {
            list = a.agents;
        }
    }
    let muse = find(&list, "muse");
    assert!(muse.installed);
    assert!(!muse.can_update && muse.update_way.is_none(), "{muse:#?}");
    let e = c.call::<AgentUpdate>(AgentIdParams { agent_id: "muse".into() }).await.unwrap_err();
    assert!(format!("{e:?}").contains("Homebrew"), "{e:?}");
    h.shutdown().await;
}
