//! AGENTS-11 and the unknown level: an access change made while a reply works reaches it (Claude Code is told at
//! once; an agent that cannot change is held there by the engine, or the new level waits for the next message), and
//! a level this engine does not know is never run. Against stand-ins only: no real agent is ever started.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const S: &str = "sess-held";

fn claude_init() -> Value {
    json!({"out": {"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":["Bash"]}})
}
fn claude_text(t: &str) -> Vec<Value> {
    vec![
        json!({"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}}),
        json!({"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}}}}),
    ]
}
fn claude_bash(id: &str, command: &str) -> Value {
    json!({"out": {"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":id,"name":"Bash","input":{"command":command}}]}}})
}
fn claude_tool_result(id: &str) -> Value {
    json!({"out": {"type":"user","session_id":S,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":"ok","is_error":false}]}}})
}
fn claude_result() -> Value {
    json!({"out": {"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done"}})
}

fn codex_note(method: &str, params: Value) -> Value {
    let mut p = params;
    p["threadId"] = json!("thr_1");
    p["turnId"] = json!("turn_1");
    json!({"out": {"method": method, "params": p}})
}
fn codex_run(middle: Vec<Value>) -> Value {
    let mut steps = vec![
        json!({"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}}),
        json!({"expect": "\"method\":\"initialized\""}),
        json!({"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}}),
        json!({"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}}),
        codex_note("item/agentMessage/delta", json!({"itemId": "m1", "delta": "Looking first."})),
    ];
    steps.extend(middle);
    steps.push(codex_note("turn/completed", json!({"turn": {"id": "turn_1", "status": "completed"}})));
    steps.push(json!({"waitEof": true}));
    Value::Array(steps)
}
fn codex_command(id: &str, command: &str) -> Value {
    codex_note("item/started", json!({"item": {"id": id, "type": "commandExecution", "command": command}}))
}

async fn setup(names: &[&str]) -> (StandIn, Harness) {
    let tmp = TempDir::new("access-live");
    let standin = StandIn::new(tmp.path(), names);
    for n in names {
        standin.script(n, json!({"version": "1.0.0", "runs": []}));
    }
    let h = Harness::with_agents(&standin, tmp).await;
    (standin, h)
}

fn thread(agent: &str, access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(None, access, text);
    p.agent_id = agent.into();
    p
}

async fn lower(c: &lumen_client::Client, tid: &str, access: Access) {
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.into(), access: Some(access), ..Default::default() })
        .await
        .unwrap();
}

fn notices(evs: &[Event], kind: Notice) -> Vec<NoticeEntry> {
    evs.iter()
        .filter_map(|e| match e {
            Event::Entry(EntryEvent { entry: Entry::Notice(n), .. }) if n.notice == kind => Some(n.clone()),
            _ => None,
        })
        .collect()
}

fn texted(e: &Event, tid: &str) -> bool {
    matches!(e, Event::EntryText(t) if t.thread_id == tid)
}

/// Claude Code is told the lower level while it works (`set_permission_mode`), answers that it took it, and the
/// thread says the level reaches the reply now. Before AGENTS-11 it kept Full access to the end of the reply.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_code_takes_a_lower_level_at_once() {
    let (s, h) = setup(&["claude"]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut run =
        vec![claude_init(), json!({"expect": "\"subtype\":\"initialize\""}), json!({"expect": "\"type\":\"user\""})];
    run.extend(claude_text("Looking first."));
    run.extend([
        json!({"expect": "\"subtype\":\"set_permission_mode\""}),
        json!({"out": {"type":"control_response","response":{"subtype":"success","request_id":"lumen-access-1","response":{}}}}),
        claude_bash("toolu_ls", "ls"),
        claude_tool_result("toolu_ls"),
        claude_result(),
        json!({"waitEof": true}),
    ]);
    s.script("claude", json!({"version": "2.1.40", "runs": [run]}));
    let tid = c.create_thread(thread("claude", Access::FullAccess, "look around")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| texted(e, &tid)).await;
    lower(&c, &tid, Access::Plan).await;
    let evs = ev.until_idle(&tid).await;
    let told: Vec<Value> = s
        .stdin("claude")
        .into_iter()
        .filter(|m| m["type"] == "control_request" && m["request"]["subtype"] == "set_permission_mode")
        .collect();
    assert_eq!(told.len(), 1, "told once");
    assert_eq!(told[0]["request"]["mode"], "plan");
    let changed = notices(&evs, Notice::AccessChanged);
    assert_eq!(changed.len(), 1);
    assert_eq!((changed[0].access, changed[0].applies), (Some(Access::Plan), Some(AccessApplies::Now)));
    assert!(notices(&evs, Notice::AccessHeld).is_empty());
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
}

/// A Claude Code that does not answer `set_permission_mode` is held to the lower level by the engine: the thread
/// says so, and the reply stops at the first command the lower level would not run unasked.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_claude_code_that_does_not_take_it_is_held_and_stopped() {
    let (s, h) = setup(&["claude"]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut run =
        vec![claude_init(), json!({"expect": "\"subtype\":\"initialize\""}), json!({"expect": "\"type\":\"user\""})];
    run.extend(claude_text("Looking first."));
    run.extend([
        json!({"expect": "\"subtype\":\"set_permission_mode\""}),
        json!({"sleep": 2600}),
        claude_bash("toolu_rm", "rm -rf build"),
        json!({"sleep": 8000}),
        claude_result(),
        json!({"waitEof": true}),
    ]);
    s.script("claude", json!({"version": "2.1.40", "runs": [run]}));
    let tid = c.create_thread(thread("claude", Access::FullAccess, "clean up")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| texted(e, &tid)).await;
    lower(&c, &tid, Access::Plan).await;
    let evs = ev.until_idle(&tid).await;
    let changed = notices(&evs, Notice::AccessChanged);
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].applies, Some(AccessApplies::Held));
    let held = notices(&evs, Notice::AccessHeld);
    assert_eq!(held.len(), 1, "stopped once, with a notice");
    assert_eq!((held[0].access, held[0].detail.as_deref()), (Some(Access::Plan), Some("rm -rf build")));
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Stopped);
    assert_eq!(a.steps.last().map(|s| s.state), Some(StepState::Stopped));
}

/// Codex's level is fixed when it starts: lowered while it works, the engine holds it at once, and the first command
/// it begins unasked stops the reply. Before AGENTS-11 it ran on at Full access.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn codex_is_held_to_a_lower_level_and_stopped_at_its_first_command() {
    let (s, h) = setup(&["codex"]).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let run = codex_run(vec![json!({"sleep": 1500}), codex_command("c1", "rm -rf build"), json!({"sleep": 8000})]);
    s.script("codex", json!({"version": "codex-cli 0.98.0", "runs": [run]}));
    let tid = c.create_thread(thread("codex", Access::FullAccess, "clean up")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| texted(e, &tid)).await;
    lower(&c, &tid, Access::AcceptEdits).await;
    let evs = ev.until_idle(&tid).await;
    let changed = notices(&evs, Notice::AccessChanged);
    assert_eq!(changed[0].applies, Some(AccessApplies::Held));
    let held = notices(&evs, Notice::AccessHeld);
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].access, Some(Access::AcceptEdits));
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Stopped);
}

/// Held, what the person allows goes on: a Codex that asks about a command (here at Auto, held to Accept edits)
/// runs it once allowed; one it runs on unasked stops the reply.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn held_codex_goes_on_with_what_is_allowed() {
    let (s, h) = setup(&["codex"]).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let asked = codex_run(vec![
        json!({"sleep": 1500}),
        codex_command("c1", "npm test"),
        json!({"out": {"id": 41, "method": "item/commandExecution/requestApproval", "params": {"itemId": "c1", "command": "npm test", "threadId": "thr_1", "turnId": "turn_1"}}}),
        json!({"expect": "\"id\":41"}),
        codex_note("item/commandExecution/outputDelta", json!({"itemId": "c1", "delta": "ok\n"})),
        codex_note(
            "item/completed",
            json!({"item": {"id": "c1", "type": "commandExecution", "command": "npm test", "status": "completed", "exitCode": 0}}),
        ),
        // Sandboxed and unasked: the held level would ask, so it stops here.
        codex_command("c2", "ls"),
        codex_note("item/commandExecution/outputDelta", json!({"itemId": "c2", "delta": "a\n"})),
        json!({"sleep": 8000}),
    ]);
    s.script("codex", json!({"version": "codex-cli 0.98.0", "runs": [asked]}));
    let tid = c.create_thread(thread("codex", Access::Auto, "test it")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| texted(e, &tid)).await;
    lower(&c, &tid, Access::AcceptEdits).await;
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Stopped);
    let states: Vec<(Option<&str>, StepState)> = a.steps.iter().map(|s| (s.command.as_deref(), s.state)).collect();
    assert_eq!(states, vec![(Some("npm test"), StepState::Ok), (Some("ls"), StepState::Stopped)]);
    let held = notices(&evs, Notice::AccessHeld);
    assert_eq!(held.iter().map(|n| n.detail.as_deref()).collect::<Vec<_>>(), vec![Some("ls")]);
}

/// Raised while it works, an agent whose level is fixed goes on at the level it began at, the thread says the new
/// one applies from the next message, and the next message starts it there.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_higher_level_waits_for_the_next_message() {
    let (s, h) = setup(&["codex"]).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let first = codex_run(vec![json!({"sleep": 1200}), codex_command("c1", "ls")]);
    let second = codex_run(vec![]);
    s.script("codex", json!({"version": "codex-cli 0.98.0", "runs": [first, second]}));
    let tid = c.create_thread(thread("codex", Access::Plan, "look")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| texted(e, &tid)).await;
    lower(&c, &tid, Access::FullAccess).await;
    let evs = ev.until_idle(&tid).await;
    let changed = notices(&evs, Notice::AccessChanged);
    assert_eq!(changed[0].applies, Some(AccessApplies::Next));
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    c.send(&tid, "go on").await.unwrap();
    ev.until_idle(&tid).await;
    let resumed: Vec<Value> = s.stdin("codex").into_iter().filter(|m| m["method"] == "thread/resume").collect();
    assert_eq!(resumed.last().unwrap()["params"]["sandbox"], "danger-full-access");
}

/// Changed with nothing working, the notice says nothing about when (there is no reply to reach).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_with_nothing_working_carries_no_when() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    lower(&c, &tid, Access::Plan).await;
    let evs = ev.until(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::Notice(_), .. }))).await;
    let changed = notices(&evs, Notice::AccessChanged);
    assert_eq!((changed[0].access, changed[0].applies), (Some(Access::Plan), None));
}

/// A level this engine does not know (a thread written by a newer version) is refused with words before its agent
/// starts. Before, Claude Code was started with `bypassPermissions`: Full access.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_level_this_engine_does_not_know_is_never_run() {
    let (s, mut h) = setup(&["claude"]).await;
    let mut run =
        vec![claude_init(), json!({"expect": "\"subtype\":\"initialize\""}), json!({"expect": "\"type\":\"user\""})];
    run.extend(claude_text("hi"));
    run.extend([claude_result(), json!({"waitEof": true})]);
    s.script("claude", json!({"version": "2.1.40", "runs": [run.clone(), run]}));
    let tid = {
        let (c, _snap, mut ev) = h.client_for("claude").await;
        let tid = c.create_thread(thread("claude", Access::Plan, "hello")).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        ev.until_idle(&tid).await;
        tid
    };
    let started = s.log("claude").iter().filter(|e| e.get("start").is_some() && e.get("argv").is_some()).count();
    h.shutdown().await;
    let db = rusqlite::Connection::open(h.home().join("lumen-next.db")).unwrap();
    let json: String = db.query_row("SELECT json FROM threads WHERE id = ?1", [&tid], |r| r.get(0)).unwrap();
    let mut rec: Value = serde_json::from_str(&json).unwrap();
    rec["shell"]["access"] = json!("readOnly");
    db.execute("UPDATE threads SET json = ?1 WHERE id = ?2", rusqlite::params![rec.to_string(), tid]).unwrap();
    drop(db);
    let cfg = config(&h.home(), Some(s.dir.clone().into_os_string()));
    h.running = Some(lumen_engine::start(cfg, Some(0)).await.expect("engine starts again"));
    let (c, _snap, mut ev) = h.client_for("claude").await;
    c.open_thread(&tid).await.unwrap();
    c.send(&tid, "again").await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Failed);
    assert!(a.failure.unwrap().message.contains("not one this version of Lumen knows"));
    let now = s.log("claude").iter().filter(|e| e.get("start").is_some() && e.get("argv").is_some()).count();
    assert_eq!(now, started, "the agent was never started at a level it does not know");
}
