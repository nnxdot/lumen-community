//! Round 18, lane warm: an ACP agent's process kept between a thread's turns (`src/warm.rs`), against the stand-in
//! playing an ACP agent. Every change that must start the agent fresh, Stop, a process that dies, hangs or answers
//! wrongly, the idle end, the cap, the engine stopping, and pictures as image blocks. No real agent is started.
//!
//! JSON-RPC ids the engine sends, in order: a fresh start `initialize` 1, `session/new` or `session/load` 2,
//! `session/prompt` 3, the ping when it is kept 4; each kept turn then its ping, its prompt and the next keep's ping.

mod common;

use std::time::{Duration, Instant};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const SID: &str = "w1";
const AGENT: &str = "acp:warm";

fn up(text: &str) -> Value {
    json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": SID, "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}}}}})
}
fn init(images: bool) -> Value {
    json!({"expect": "\"method\":\"initialize\"", "reply": {"protocolVersion": 1, "agentCapabilities": {"loadSession": true, "promptCapabilities": {"image": images}}, "authMethods": []}})
}
fn new() -> Value {
    json!({"expect": "\"method\":\"session/new\"", "reply": {"sessionId": SID}})
}
fn load() -> Value {
    json!({"expect": "\"method\":\"session/load\"", "reply": {}})
}
fn ping() -> Value {
    json!({"expect": "_lumen/ping", "reply": {}})
}
/// A prompt answered with `text`, its answer under `id`.
fn answer(id: u64, text: &str) -> Vec<Value> {
    vec![
        json!({"expect": "\"method\":\"session/prompt\""}),
        up(text),
        json!({"out": {"jsonrpc": "2.0", "id": id, "result": {"stopReason": "end_turn"}}}),
    ]
}
fn run(parts: Vec<Vec<Value>>) -> Value {
    Value::Array(parts.into_iter().flatten().collect())
}
/// A first start whose process is kept, then ended: the next turn must start fresh.
fn kept_once() -> Value {
    run(vec![vec![init(false), new()], answer(3, "One"), vec![ping(), json!({"waitEof": true})]])
}
/// A fresh start that loads the session and answers "Two".
fn loaded() -> Value {
    run(vec![vec![init(false), load()], answer(3, "Two"), vec![ping(), json!({"waitEof": true})]])
}
/// A process kept for three turns.
fn kept_thrice() -> Value {
    run(vec![
        vec![init(false), new()],
        answer(3, "One"),
        vec![ping(), ping()],
        answer(6, "Two"),
        vec![ping(), ping()],
        answer(9, "Three"),
        vec![ping(), json!({"waitEof": true})],
    ])
}

struct Setup {
    s: StandIn,
    h: Harness,
    project: String,
}

async fn setup_with(runs: Vec<Value>, change: impl FnOnce(&mut lumen_engine::engine::Config)) -> Setup {
    let tmp = TempDir::new("warm");
    let s = StandIn::new(tmp.path(), &["myagent"]);
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(
        home.join("acp-agents.json"),
        json!([{"id": "warm", "name": "Warm Agent", "command": "myagent", "arguments": ["acp"]}]).to_string(),
    )
    .unwrap();
    s.script("myagent", json!({"runs": runs}));
    let mut cfg = config(&home, Some(s.dir.clone().into_os_string()));
    cfg.warm = true;
    change(&mut cfg);
    let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
    let h = Harness { tmp, running: Some(running) };
    let dir = h.tmp.path().join("proj");
    std::fs::create_dir_all(&dir).unwrap();
    let (c, _, _) = h.client_for(AGENT).await;
    let project = c
        .call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project
        .id;
    Setup { s, h, project }
}

async fn setup(runs: Vec<Value>) -> Setup {
    setup_with(runs, |_| {}).await
}

impl Setup {
    fn starts(&self) -> usize {
        self.s.log("myagent").iter().filter(|e| e["start"].is_number()).count()
    }
    fn pool(&self) -> &lumen_engine::warm::Warm {
        &self.h.engine().engine.warm
    }
    fn stdin_of(&self, start: usize) -> Vec<Value> {
        // Lines are logged in order; those after a start's log line until the next start are its own.
        let mut out = vec![];
        let mut at: Option<usize> = None;
        for e in self.s.log("myagent") {
            if let Some(n) = e["start"].as_u64() {
                at = Some(n as usize);
            } else if at == Some(start)
                && let Some(l) = e["stdin"].as_str()
                && let Ok(v) = serde_json::from_str::<Value>(l)
            {
                out.push(v);
            }
        }
        out
    }
    fn pids(&self) -> Vec<u64> {
        self.s.log("myagent").iter().filter_map(|e| e["pid"].as_u64()).collect()
    }
}

/// The reply's words have come, as a text event or a reply entry with text.
fn words(e: &Event, tid: &str) -> bool {
    match e {
        Event::EntryText(x) => x.thread_id == tid,
        Event::Entry(x) => x.thread_id == tid && matches!(&x.entry, Entry::Agent(a) if !a.text.is_empty()),
        _ => false,
    }
}

/// Sends a message (or makes the thread with it) and returns the reply's text once the turn has ended.
async fn turn(c: &lumen_client::Client, ev: &mut Events, tid: &str, text: &str) -> AgentEntry {
    c.send(tid, text).await.unwrap();
    let evs = ev.until_run_ends(tid).await;
    whole_reply(&evs).or_else(|| last_agent_entry(&evs)).expect("a reply")
}

async fn first(st: &Setup, access: Access) -> (lumen_client::Client, Events, String, AgentEntry) {
    let (c, _, mut ev) = st.h.client_for(AGENT).await;
    let mut p = create(Some(&st.project), access, "first");
    p.agent_id = AGENT.into();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_run_ends(&tid).await;
    let reply = whole_reply(&evs).or_else(|| last_agent_entry(&evs)).expect("a reply");
    (c, ev, tid, reply)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_next_turns_go_to_the_kept_process() {
    let st = setup(vec![kept_thrice()]).await;
    let (c, mut ev, tid, r1) = first(&st, Access::AcceptEdits).await;
    assert_eq!(r1.text, "One");
    assert!(st.pool().holds(&tid), "kept after a clean turn");
    let r2 = turn(&c, &mut ev, &tid, "second").await;
    assert_eq!(r2.text, "Two");
    assert_eq!(r2.state, AgentEntryState::Done);
    let r3 = turn(&c, &mut ev, &tid, "third").await;
    assert_eq!(r3.text, "Three");
    assert_eq!(st.starts(), 1, "one process for three turns");
    // The second prompt went into the same session, after a ping, with nothing started again.
    let sent = st.stdin_of(0);
    let methods: Vec<&str> = sent.iter().filter_map(|m| m["method"].as_str()).collect();
    assert_eq!(
        methods,
        ["initialize", "session/new", "session/prompt", "_lumen/ping", "_lumen/ping", "session/prompt", "_lumen/ping", "_lumen/ping", "session/prompt", "_lumen/ping"]
    );
    let prompts: Vec<&Value> = sent.iter().filter(|m| m["method"] == "session/prompt").collect();
    assert!(prompts.iter().all(|p| p["params"]["sessionId"] == SID));
    assert!(prompts[1]["params"]["prompt"][0]["text"].as_str().unwrap().ends_with("second"));
    assert_eq!(st.pool().used.load(std::sync::atomic::Ordering::SeqCst), 2);
}

/// One change of the thread's or the agent's, made between two turns: the second turn starts fresh and loads the
/// session, as before.
async fn starts_fresh_after(change: impl AsyncFnOnce(&Setup, &lumen_client::Client, &str)) {
    let st = setup(vec![kept_once(), loaded()]).await;
    let (c, mut ev, tid, r1) = first(&st, Access::AcceptEdits).await;
    assert_eq!(r1.text, "One");
    assert!(st.pool().holds(&tid));
    change(&st, &c, &tid).await;
    let r2 = turn(&c, &mut ev, &tid, "second").await;
    assert_eq!(r2.text, "Two", "{r2:?}");
    assert_eq!(st.starts(), 2, "started again");
    let second = st.stdin_of(1);
    assert!(second.iter().any(|m| m["method"] == "session/load" && m["params"]["sessionId"] == SID), "{second:?}");
    // The first process was ended (its input closed).
    until_gone(&st.pids()[..1]).await;
}

async fn update(c: &lumen_client::Client, tid: &str, v: Value) {
    let mut p = json!({"id": tid});
    p.as_object_mut().unwrap().extend(v.as_object().unwrap().clone());
    c.call_value("thread.update", p).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_access_level_starts_it_fresh() {
    starts_fresh_after(async |_, c, tid| update(c, tid, json!({"access": "auto"})).await).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_model_starts_it_fresh() {
    // An unknown model window starts a new session carrying the earlier words.
    let second = run(vec![vec![init(false), new()], answer(3, "Two"), vec![ping(), json!({"waitEof": true})]]);
    let st = setup(vec![kept_once(), second]).await;
    let (c, mut ev, tid, _) = first(&st, Access::AcceptEdits).await;
    assert!(st.pool().holds(&tid));
    update(&c, &tid, json!({"model": "other-model"})).await;
    assert_eq!(turn(&c, &mut ev, &tid, "second").await.text, "Two");
    assert_eq!(st.starts(), 2);
    let sent = st.stdin_of(1);
    assert!(sent.iter().any(|m| m["method"] == "session/new"));
    let prompt = sent.iter().find(|m| m["method"] == "session/prompt").unwrap();
    let text = prompt["params"]["prompt"][0]["text"].as_str().unwrap();
    assert!(text.contains("One") && text.ends_with("second"));
    until_gone(&st.pids()[..1]).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_effort_starts_it_fresh() {
    starts_fresh_after(async |_, c, tid| update(c, tid, json!({"effort": "high"})).await).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn lumens_tools_turned_off_start_it_fresh() {
    starts_fresh_after(async |_, c, tid| update(c, tid, json!({"lumenTools": false})).await).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn her_mcp_servers_changed_start_it_fresh() {
    starts_fresh_after(async |_, c, _| {
        c.call_value("mcp.put", json!({"name": "notes", "transport": "stdio", "command": "notes-server", "args": ["--x"]}))
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn new_environment_values_start_it_fresh() {
    starts_fresh_after(async |_, c, _| {
        c.call_value("agent.envSet", json!({"agentId": AGENT, "values": [{"key": "AGENT_TEST_X", "value": "1"}]}))
            .await
            .unwrap();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_updated_program_starts_it_fresh() {
    starts_fresh_after(async |st, _, _| {
        // The agent's program file replaced (an update): a copy in its place, with its own time.
        let at = st.s.dir.join("myagent");
        std::thread::sleep(Duration::from_millis(20));
        let bytes = std::fs::read(&at).unwrap();
        std::fs::remove_file(&at).unwrap();
        std::fs::write(&at, bytes).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    })
    .await;
}

/// A call on the thread that ends its kept process at once.
async fn ended_by(method: &str, params: impl FnOnce(&str) -> Value) {
    let st = setup(vec![kept_once(), loaded()]).await;
    let (c, _ev, tid, _) = first(&st, Access::AcceptEdits).await;
    assert!(st.pool().holds(&tid));
    // Whether the call itself succeeds on this thread doesn't matter here: the kept process goes either way.
    let _ = c.call_value(method, params(&tid)).await;
    assert!(!st.pool().holds(&tid), "{method} ends the kept process");
    until_gone(&st.pids()[..1]).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fork_ends_it() {
    ended_by("thread.fork", |t| json!({"id": t})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_undo_ends_it() {
    ended_by("thread.undoTurn", |t| json!({"id": t})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_edit_and_resend_ends_it() {
    ended_by("thread.editResend", |t| json!({"id": t, "entryId": "e-none", "text": "edited"})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_retry_ends_it() {
    ended_by("thread.retry", |t| json!({"id": t})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deleting_the_thread_ends_it() {
    ended_by("thread.delete", |t| json!({"id": t})).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stop_in_a_kept_turn_ends_the_turn_and_the_process() {
    let long = run(vec![
        vec![init(false), new()],
        answer(3, "One"),
        vec![ping(), ping(), json!({"expect": "\"method\":\"session/prompt\""}), up("Working on it"), json!({"waitEof": true})],
    ]);
    let st = setup(vec![long, loaded()]).await;
    let (c, mut ev, tid, _) = first(&st, Access::AcceptEdits).await;
    c.send(&tid, "long").await.unwrap();
    ev.until(|e| words(e, &tid)).await;
    c.stop(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let r = last_agent_entry(&evs).unwrap();
    assert_eq!(r.state, AgentEntryState::Stopped, "{r:?}");
    assert!(!st.pool().holds(&tid), "a stopped turn's process isn't kept");
    // Idle can arrive before the stand-in has flushed its final input to the log.
    until_gone(&st.pids()[..1]).await;
    assert!(st.stdin_of(0).iter().any(|m| m["method"] == "session/cancel"));
    // The next turn starts fresh, as after any stop.
    let r2 = turn(&c, &mut ev, &tid, "again").await;
    assert_eq!(r2.text, "Two");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_kept_process_that_dies_while_idle_is_let_go_and_the_turn_starts_fresh() {
    let dies = run(vec![vec![init(false), new()], answer(3, "One"), vec![ping(), json!({"sleep": 100}), json!({"exit": 0})]]);
    let st = setup(vec![dies, loaded()]).await;
    let (c, mut ev, tid, _) = first(&st, Access::AcceptEdits).await;
    until_gone(&st.pids()[..1]).await;
    let r2 = turn(&c, &mut ev, &tid, "second").await;
    assert_eq!((r2.text.as_str(), r2.state), ("Two", AgentEntryState::Done), "no fault shown: {r2:?}");
    assert!(r2.failure.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_kept_process_that_dies_at_the_prompt_is_started_fresh_once_without_a_fault() {
    let dies = run(vec![
        vec![init(false), new()],
        answer(3, "One"),
        vec![ping(), ping(), json!({"expect": "\"method\":\"session/prompt\""}), json!({"exit": 1})],
    ]);
    let st = setup(vec![dies, loaded()]).await;
    let (c, mut ev, tid, _) = first(&st, Access::AcceptEdits).await;
    let r2 = turn(&c, &mut ev, &tid, "second").await;
    assert_eq!((r2.text.as_str(), r2.state), ("Two", AgentEntryState::Done), "{r2:?}");
    assert!(r2.failure.is_none());
    assert_eq!(st.starts(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_kept_process_that_refuses_the_prompt_is_started_fresh_once() {
    let wrong = run(vec![
        vec![init(false), new()],
        answer(3, "One"),
        vec![
            ping(),
            ping(),
            json!({"expect": "\"method\":\"session/prompt\""}),
            json!({"out": {"jsonrpc": "2.0", "id": 6, "error": {"code": -32602, "message": "Session not found"}}}),
            json!({"waitEof": true}),
        ],
    ]);
    let st = setup(vec![wrong, loaded()]).await;
    let (c, mut ev, tid, _) = first(&st, Access::AcceptEdits).await;
    let r2 = turn(&c, &mut ev, &tid, "second").await;
    assert_eq!((r2.text.as_str(), r2.state), ("Two", AgentEntryState::Done), "{r2:?}");
    assert_eq!(st.starts(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_kept_process_that_hangs_is_let_go_and_the_turn_starts_fresh() {
    // It answers the ping when kept, then never again.
    let hangs = run(vec![vec![init(false), new()], answer(3, "One"), vec![ping(), json!({"waitEof": true})]]);
    let st = setup(vec![hangs, loaded()]).await;
    let (c, mut ev, tid, _) = first(&st, Access::AcceptEdits).await;
    let at = Instant::now();
    let r2 = turn(&c, &mut ev, &tid, "second").await;
    assert_eq!((r2.text.as_str(), r2.state), ("Two", AgentEntryState::Done), "{r2:?}");
    assert!(at.elapsed() < Duration::from_secs(8), "let go after its ping's limit: {:?}", at.elapsed());
    until_gone(&st.pids()[..1]).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_process_that_never_answers_the_ping_is_never_kept() {
    // An agent that doesn't answer requests it doesn't know: ended after the ping's limit, as a turn's agent is today.
    let mute = run(vec![vec![init(false), new()], answer(3, "One"), vec![json!({"waitEof": true})]]);
    let st = setup(vec![mute, loaded()]).await;
    let (_c, _ev, tid, _) = first(&st, Access::AcceptEdits).await;
    until_gone(&st.pids()[..1]).await;
    assert!(!st.pool().holds(&tid));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_idle_process_ends_after_the_limit() {
    let st = setup_with(vec![kept_once(), loaded()], |c| c.warm_idle = Duration::from_millis(400)).await;
    let (c, mut ev, tid, _) = first(&st, Access::AcceptEdits).await;
    assert!(st.pool().holds(&tid));
    until_gone(&st.pids()[..1]).await;
    assert!(!st.pool().holds(&tid));
    let r2 = turn(&c, &mut ev, &tid, "second").await;
    assert_eq!(r2.text, "Two");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn at_most_six_are_kept_and_the_oldest_idle_goes_first() {
    let st = setup(vec![kept_once(); 7]).await;
    let (c, _, mut ev) = st.h.client_for(AGENT).await;
    let mut tids = vec![];
    for i in 0..7 {
        let mut p = create(Some(&st.project), Access::AcceptEdits, &format!("thread {i}"));
        p.agent_id = AGENT.into();
        let tid = c.create_thread(p).await.unwrap();
        ev.until_run_ends(&tid).await;
        tids.push(tid);
    }
    assert_eq!(st.pool().count(), 6);
    assert!(!st.pool().holds(&tids[0]), "the oldest idle one was ended");
    assert!(tids[1..].iter().all(|t| st.pool().holds(t)));
    until_gone(&st.pids()[..1]).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_kept_process_ends_when_the_engine_stops() {
    let mut st = setup(vec![kept_once(), kept_once()]).await;
    let (c, _, mut ev) = st.h.client_for(AGENT).await;
    for i in 0..2 {
        let mut p = create(Some(&st.project), Access::AcceptEdits, &format!("thread {i}"));
        p.agent_id = AGENT.into();
        let tid = c.create_thread(p).await.unwrap();
        ev.until_run_ends(&tid).await;
    }
    assert_eq!(st.pool().count(), 2);
    let pids = st.pids();
    st.h.shutdown().await;
    until_gone(&pids).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn with_warm_off_every_turn_starts_as_before() {
    let st = setup_with(vec![kept_once(), loaded()], |c| c.warm = false).await;
    let (c, mut ev, tid, _) = first(&st, Access::AcceptEdits).await;
    assert!(!st.pool().holds(&tid));
    let r2 = turn(&c, &mut ev, &tid, "second").await;
    assert_eq!(r2.text, "Two");
    assert_eq!(st.starts(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pictures_go_as_image_blocks_to_an_agent_that_takes_them() {
    for images in [true, false] {
        let script = run(vec![vec![init(images), new()], answer(3, "Seen"), vec![ping(), json!({"waitEof": true})]]);
        let st = setup(vec![script]).await;
        let (c, _, mut ev) = st.h.client_for(AGENT).await;
        let png = st.h.tmp.path().join("dot.png");
        // A one-pixel PNG.
        std::fs::write(
            &png,
            [
                0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1,
                8, 6, 0, 0, 0, 0x1f, 0x15, 0xc4, 0x89, 0, 0, 0, 0x0a, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0, 1, 0, 0,
                5, 0, 1, 0x0d, 0x0a, 0x2d, 0xb4, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
            ],
        )
        .unwrap();
        let att = c
            .call::<AttachmentFromPath>(AttachmentFromPathParams { path: png.to_string_lossy().into_owned() })
            .await
            .unwrap();
        let mut p = create(Some(&st.project), Access::AcceptEdits, "what is this");
        p.agent_id = AGENT.into();
        p.attachments = Some(vec![att.attachment.id.clone()]);
        let tid = c.create_thread(p).await.unwrap();
        ev.until_run_ends(&tid).await;
        let prompt = st.stdin_of(0).into_iter().find(|m| m["method"] == "session/prompt").unwrap();
        let blocks = prompt["params"]["prompt"].as_array().unwrap().clone();
        let text = blocks[0]["text"].as_str().unwrap();
        if images {
            assert_eq!(blocks.len(), 2, "{blocks:?}");
            assert_eq!(blocks[1]["type"], "image");
            assert_eq!(blocks[1]["mimeType"], "image/png");
            assert!(blocks[1]["data"].as_str().unwrap().starts_with("iVBOR"));
            assert!(!text.contains("dot.png"), "not named by its path too: {text}");
        } else {
            assert_eq!(blocks.len(), 1);
            assert!(text.contains("dot.png"), "named by its path, as before: {text}");
        }
    }
}

/// The first words of three turns with a stand-in that takes `start_ms` to start (an agent's own start), kept or not.
async fn timings(warm: bool, start_ms: u64) -> Vec<Duration> {
    let slow = |parts: Vec<Vec<Value>>| {
        let mut all = vec![json!({"sleep": start_ms})];
        all.extend(parts.into_iter().flatten());
        Value::Array(all)
    };
    let runs = if warm {
        vec![slow(vec![
            vec![init(false), new()],
            answer(3, "One"),
            vec![ping(), ping()],
            answer(6, "Two"),
            vec![ping(), ping()],
            answer(9, "Three"),
            vec![ping(), json!({"waitEof": true})],
        ])]
    } else {
        let again = |t: &str| slow(vec![vec![init(false), load()], answer(3, t), vec![json!({"waitEof": true})]]);
        vec![slow(vec![vec![init(false), new()], answer(3, "One"), vec![json!({"waitEof": true})]]), again("Two"), again("Three")]
    };
    let st = setup_with(runs, |c| c.warm = warm).await;
    let (c, _, mut ev) = st.h.client_for(AGENT).await;
    let mut p = create(Some(&st.project), Access::AcceptEdits, "one");
    p.agent_id = AGENT.into();
    let mut out = vec![];
    let sent = Instant::now();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| words(e, &tid)).await;
    out.push(sent.elapsed());
    ev.until_idle(&tid).await;
    for t in ["two", "three"] {
        let sent = Instant::now();
        c.send(&tid, t).await.unwrap();
        ev.until(|e| words(e, &tid)).await;
        out.push(sent.elapsed());
        ev.until_idle(&tid).await;
    }
    out
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn first_words_before_and_after_with_a_stand_in_that_takes_its_time_to_start() {
    for start in [0u64, 400] {
        let before = timings(false, start).await;
        let after = timings(true, start).await;
        let ms = |d: &Duration| format!("{:.0} ms", d.as_secs_f64() * 1000.0);
        eprintln!(
            "r18warm start {start:>3} ms: fresh each turn {} / {} / {}; kept {} / {} / {}",
            ms(&before[0]),
            ms(&before[1]),
            ms(&before[2]),
            ms(&after[0]),
            ms(&after[1]),
            ms(&after[2])
        );
        if start > 0 {
            // The second and third turns no longer wait for the agent's own start.
            assert!(after[1] < Duration::from_millis(start), "{after:?}");
            assert!(after[2] < Duration::from_millis(start), "{after:?}");
            assert!(before[1] >= Duration::from_millis(start), "{before:?}");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_cold_reload_waits_for_the_previous_acp_writer_to_exit() {
    let mut one = kept_once();
    one.as_array_mut().unwrap().extend([json!({"sleep":350}), json!({"mark":"released"})]);
    let st = setup(vec![one, loaded()]).await;
    let (c, mut ev, tid, _) = first(&st, Access::AcceptEdits).await;
    update(&c, &tid, json!({"access":"auto"})).await;
    assert_eq!(turn(&c, &mut ev, &tid, "second").await.text, "Two");
    let log = st.s.log("myagent");
    let released = log.iter().position(|e| e["mark"] == "released").unwrap();
    assert!(released < log.iter().position(|e| e["start"] == 1).unwrap());
}
