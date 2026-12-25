//! Agents that outlive a restart (PROTOCOL-2.md, "Agents that outlive a restart"): an engine ends for a restart while
//! an agent works, and the next one on the same data folder picks the turn up where it is: its reply as it was, then
//! read on; nothing sent to the agent twice; a request answered before the restart answered the same, one waiting
//! asked again. Against the Claude Code stand-in under a keeper (this crate's own `lumen-engine keep`). No real agent
//! is ever started.

#![cfg(unix)]

mod common;

use std::path::{Path, PathBuf};

use common::*;
use lumen_client::{Client, Options};
use lumen_proto::*;
use serde_json::{Value, json};

const S: &str = "sess-k";

fn init() -> Value {
    json!({"out": {"type":"system","subtype":"init","session_id":S,"model":"m","tools":["Bash"]}})
}
fn delta(t: &str) -> Value {
    json!({"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}}}})
}
fn text_start() -> Value {
    json!({"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}})
}
fn result_ok() -> Value {
    json!({"out": {"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done"}})
}

fn cfg(home: &Path, standin: &StandIn) -> lumen_engine::Config {
    let mut c = config(home, Some(standin.dir.clone().into_os_string()));
    c.keeper = Some(PathBuf::from(env!("CARGO_BIN_EXE_lumen-engine")));
    c
}

async fn client(home: &Path) -> (Client, Events) {
    let opts = Options { home: Some(home.to_path_buf()), client_name: "test".into(), ..Options::default() };
    let (c, snap, rx) = Client::connect(opts).await.expect("client connects");
    let mut ev = Events(rx);
    if !snap.agents.iter().any(|a| a.id == "claude" && a.installed) {
        ev.until(|e| matches!(e, Event::Agents(a) if a.agents.iter().any(|a| a.id == "claude" && a.installed))).await;
    }
    (c, ev)
}

fn create_claude(access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(None, access, text);
    p.agent_id = "claude".into();
    p
}

/// The engine ends as it does for a restart: its kept agents go on.
async fn restart(r: lumen_engine::Running) {
    r.engine.keep_agents();
    r.shutdown().await;
}

fn lines_sent(s: &StandIn, has: &str) -> usize {
    s.log("claude").iter().filter(|e| e["stdin"].as_str().is_some_and(|l| l.contains(has))).count()
}

async fn detail(c: &Client, tid: &str) -> ThreadDetail {
    c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap()
}

fn carried_on(d: &ThreadDetail) -> bool {
    d.entries.iter().any(|e| {
        matches!(e, Entry::Notice(n) if n.notice == Notice::EngineRestarted && n.detail.as_deref() == Some("carried-on"))
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_working_turn_carries_on_through_a_restart() {
    let tmp = TempDir::new("kept");
    let s = StandIn::new(tmp.path(), &["claude"]);
    let run = json!([
        init(), {"expect": "\"subtype\":\"initialize\""}, {"expect": "\"type\":\"user\""},
        text_start(), delta("before "), {"sleep": 2500}, delta("after"), result_ok(), {"waitEof": true}
    ]);
    s.script("claude", json!({"version": "2.1.40", "runs": [run]}));
    let home = tmp.path().join("home");
    let r1 = lumen_engine::start(cfg(&home, &s), Some(0)).await.unwrap();
    let (c, mut ev) = client(&home).await;
    let tid = c.create_thread(create_claude(Access::FullAccess, "work on")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("before"))).await;
    let kept = lumen_engine::keep::thread_dir(&home, &tid);
    assert!(kept.is_dir(), "the run is kept");
    drop(c);
    restart(r1).await;

    // The next engine on the same folder: the turn carries on, its reply whole, the agent started once.
    let r2 = lumen_engine::start(cfg(&home, &s), Some(0)).await.unwrap();
    let (c, mut ev) = client(&home).await;
    c.open_thread(&tid).await.unwrap();
    let d = detail(&c, &tid).await;
    if d.shell.run != RunState::Idle {
        ev.until_idle(&tid).await;
    }
    let d = detail(&c, &tid).await;
    let a = d
        .entries
        .iter()
        .find_map(|e| match e {
            Entry::Agent(a) => Some(a.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "before after"), "{:?}", d.entries);
    assert!(carried_on(&d), "{:?}", d.entries);
    let starts = s.log("claude").iter().filter(|e| e.get("start").is_some()).count();
    assert_eq!(starts, 1, "the agent was started once: {:?}", s.log("claude"));
    assert_eq!(lines_sent(&s, "\"subtype\":\"initialize\""), 1, "nothing sent twice");
    assert_eq!(lines_sent(&s, "work on"), 1, "the message went once");
    assert!(!kept.join(&a.id).exists(), "the run's folder goes with its turn");
    // A next turn starts as ever (not kept twice, not adopted).
    r2.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_answer_given_before_a_restart_stands_and_a_waiting_request_is_asked_again() {
    let tmp = TempDir::new("kept-ask");
    let s = StandIn::new(tmp.path(), &["claude"]);
    let ask = |id: &str, cmd: &str| {
        json!({"out": {"type":"control_request","request_id":id,"request":{"subtype":"can_use_tool","tool_name":"Bash","tool_use_id":format!("toolu_{id}"),"input":{"command":cmd}}}})
    };
    let run = json!([
        init(), {"expect": "\"subtype\":\"initialize\""}, {"expect": "\"type\":\"user\""},
        ask("p1", "npm test"), {"expect": "\"request_id\":\"p1\""},
        text_start(), delta("tested; "), {"sleep": 1500},
        ask("p2", "npm run build"), {"expect": "\"request_id\":\"p2\""},
        delta("built"), result_ok(), {"waitEof": true}
    ]);
    s.script("claude", json!({"version": "2.1.40", "runs": [run]}));
    let home = tmp.path().join("home");
    let r1 = lumen_engine::start(cfg(&home, &s), Some(0)).await.unwrap();
    let (c, mut ev) = client(&home).await;
    let tid = c.create_thread(create_claude(Access::AcceptEdits, "test then build")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Request(first) = ev.until_pending(&tid).await else { panic!("a request") };
    assert_eq!(first.command.as_deref(), Some("npm test"));
    c.answer(PendingAnswerParams { id: first.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    // The second request comes, and the engine restarts while it waits on the person.
    let Pending::Request(second) = ev.until_pending(&tid).await else { panic!("a request") };
    assert_eq!(second.command.as_deref(), Some("npm run build"));
    drop(c);
    restart(r1).await;

    let r2 = lumen_engine::start(cfg(&home, &s), Some(0)).await.unwrap();
    let (c, mut ev) = client(&home).await;
    c.open_thread(&tid).await.unwrap();
    let d = detail(&c, &tid).await;
    let waiting = match d.pending.first() {
        Some(Pending::Request(r)) => r.clone(),
        _ => {
            let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
            r
        }
    };
    assert_eq!(waiting.command.as_deref(), Some("npm run build"), "only the one waiting is asked again");
    c.answer(PendingAnswerParams { id: waiting.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    ev.until_idle(&tid).await;
    let d = detail(&c, &tid).await;
    let a = d
        .entries
        .iter()
        .find_map(|e| match e {
            Entry::Agent(a) => Some(a.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "tested; built"));
    assert_eq!(lines_sent(&s, "\"request_id\":\"p1\""), 1, "the first answer went once");
    assert_eq!(lines_sent(&s, "\"request_id\":\"p2\""), 1, "the second once");
    r2.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_turn_whose_agent_went_ends_as_stopped_and_says_so_and_a_quit_stops_it() {
    let tmp = TempDir::new("kept-gone");
    let s = StandIn::new(tmp.path(), &["claude"]);
    let run = json!([
        init(), {"expect": "\"subtype\":\"initialize\""}, {"expect": "\"type\":\"user\""},
        text_start(), delta("working"), {"sleep": 20000}, result_ok(), {"waitEof": true}
    ]);
    s.script("claude", json!({"version": "2.1.40", "runs": [run.clone(), run]}));
    let home = tmp.path().join("home");
    let r1 = lumen_engine::start(cfg(&home, &s), Some(0)).await.unwrap();
    let (c, mut ev) = client(&home).await;
    let tid = c.create_thread(create_claude(Access::FullAccess, "long one")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("working"))).await;
    // Its keeper and agent end while the engine is away (the computer restarting does this).
    let spool = std::fs::read_dir(lumen_engine::keep::thread_dir(&home, &tid)).unwrap().next().unwrap().unwrap().path().join("0");
    let port = std::fs::read_to_string(spool.join("port")).unwrap();
    let agent: i32 = port.split_whitespace().nth(1).unwrap().parse().unwrap();
    drop(c);
    restart(r1).await;
    // The keeper first (nothing is left to write the agent's end), then the agent: as a computer restarting.
    let ppid = std::process::Command::new("ps").args(["-o", "ppid=", "-p", &agent.to_string()]).output().unwrap();
    let keeper: i32 = String::from_utf8_lossy(&ppid.stdout).trim().parse().unwrap();
    // SAFETY: test only: ends the keeper, then the stand-in's group (its own, under the keeper's session).
    unsafe {
        libc::kill(keeper, libc::SIGKILL);
    }
    until_gone(&[keeper as u64]).await;
    unsafe {
        libc::killpg(agent, libc::SIGKILL);
    }
    until_gone(&[agent as u64]).await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    let r2 = lumen_engine::start(cfg(&home, &s), Some(0)).await.unwrap();
    let (c, mut ev) = client(&home).await;
    let d = detail(&c, &tid).await;
    assert_eq!(d.shell.run, RunState::Idle, "{:#?}", d.entries.last());
    assert_eq!(d.shell.attention.kind, AttentionKind::Stopped);
    assert!(
        d.entries.iter().any(|e| matches!(e, Entry::Notice(n) if n.notice == Notice::EngineRestarted && n.detail.as_deref() == Some("gone"))),
        "{:?}",
        d.entries
    );

    // A quit (no restart) stops a kept agent as before.
    c.open_thread(&tid).await.unwrap();
    c.send(&tid, "again").await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("working"))).await;
    let pids: Vec<u64> = s.log("claude").iter().filter(|e| e.get("start").is_some()).filter_map(|e| e["pid"].as_u64()).collect();
    drop(c);
    r2.shutdown().await;
    until_gone(&pids).await;
}


/// THREAD-52 meets AGENTS-16 (round 9, lane fix): a run the person gave a secret is not carried on through a restart,
/// since the next engine holds no value to hide in what the agent says. Its agent is stopped, the turn ends stopped
/// and the notice says why (`detail: 'secret'`); the run's folder goes. The mark is what an answered secret writes
/// (`keep::SECRET_GIVEN`, never the value); it is put there by hand, as the stand-in cannot call Lumen's tools.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_run_given_a_secret_is_not_carried_on_and_says_why() {
    let tmp = TempDir::new("kept-secret");
    let s = StandIn::new(tmp.path(), &["claude"]);
    let run = json!([
        init(), {"expect": "\"subtype\":\"initialize\""}, {"expect": "\"type\":\"user\""},
        text_start(), delta("working"), {"sleep": 20000}, result_ok(), {"waitEof": true}
    ]);
    s.script("claude", json!({"version": "2.1.40", "runs": [run]}));
    let home = tmp.path().join("home");
    let r1 = lumen_engine::start(cfg(&home, &s), Some(0)).await.unwrap();
    let (c, mut ev) = client(&home).await;
    let tid = c.create_thread(create_claude(Access::FullAccess, "with a secret")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("working"))).await;
    let run_dir = std::fs::read_dir(lumen_engine::keep::thread_dir(&home, &tid)).unwrap().next().unwrap().unwrap().path();
    std::fs::write(run_dir.join(lumen_engine::keep::SECRET_GIVEN), "").unwrap();
    let pids: Vec<u64> = s.log("claude").iter().filter(|e| e.get("start").is_some()).filter_map(|e| e["pid"].as_u64()).collect();
    drop(c);
    restart(r1).await;

    let r2 = lumen_engine::start(cfg(&home, &s), Some(0)).await.unwrap();
    let (c, _ev) = client(&home).await;
    let d = detail(&c, &tid).await;
    assert_eq!(d.shell.run, RunState::Idle, "{:#?}", d.entries.last());
    assert_eq!(d.shell.attention.kind, AttentionKind::Stopped);
    assert!(
        d.entries.iter().any(|e| matches!(e, Entry::Notice(n) if n.notice == Notice::EngineRestarted && n.detail.as_deref() == Some("secret"))),
        "{:?}",
        d.entries
    );
    assert!(!carried_on(&d));
    assert!(!run_dir.exists(), "the run's folder goes");
    // The agent the keeper still held is stopped, not left running.
    until_gone(&pids).await;
    drop(c);
    r2.shutdown().await;
}
