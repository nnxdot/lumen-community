//! Round 14, lane bugs (docs/TURNS.md): every turn ends, and its end reaches the thread, however its agent leaves
//! it. Each against a stand-in that plays the agent's stream (no real agent is ever started), and each the way the
//! turn's end was missed or late before: Claude Code that stays after its result, OpenCode that stays after its last
//! step, Codex's sub-agent whose end is said only by its thread going idle; and a thread with no project (item 4).

mod common;

use std::time::{Duration, Instant};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn agent(id: &str, text: &str) -> ThreadCreateParams {
    let mut p = create(None, Access::FullAccess, text);
    p.agent_id = id.into();
    p
}

async fn setup(names: &[&str], scripts: &[(&str, Value)]) -> (StandIn, Harness) {
    // r16-opencode: these play `opencode run` (the fallback); `opencode_serve.rs` plays OpenCode's own server.
    unsafe { std::env::set_var("LUMEN_NEXT_OPENCODE_SERVE", "0") };
    let tmp = TempDir::new("turn-ends");
    let s = StandIn::new(tmp.path(), names);
    for (n, v) in scripts {
        s.script(n, v.clone());
    }
    let h = Harness::with_agents(&s, tmp).await;
    (s, h)
}

// ---------------------------------------------------------------------------------------------------- Claude Code

const S: &str = "sess-r14";

/// Claude Code gives its result and does not leave (its input closed, something it started keeping it there): the
/// turn ends a few seconds after the result, with its answer, not after a minute of quiet.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_code_that_stays_after_its_result_ends_its_turn_at_once() {
    let run = json!([
        {"expect": "\"subtype\":\"initialize\""},
        {"expect": "\"type\":\"user\""},
        {"out": {"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":["Bash"]}},
        {"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}},
        {"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"All done."}}}},
        {"out": {"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"All done.","total_cost_usd":0.01}},
        {"out": {"type":"system","subtype":"status","session_id":S}},
        {"sleep": 30000}
    ]);
    let (_s, h) = setup(&["claude"], &[("claude", json!({"version": "2.1.40 (Claude Code)", "runs": [run]}))]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let t0 = Instant::now();
    let tid = c.create_thread(agent("claude", "finish up")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "All done."));
    assert!(t0.elapsed() < Duration::from_secs(12), "ended after {:?}", t0.elapsed());
}

// ---------------------------------------------------------------------------------------------------------- Codex

fn codex_note(thread: &str, method: &str, mut params: Value) -> Value {
    params["threadId"] = json!(thread);
    json!({"out": {"method": method, "params": params}})
}

/// Codex's lead ends its turn while a sub-agent it started still says "running"; the sub-agent's own thread then goes
/// idle and nothing else about it comes. Before, the lead was held for it for two hours; now its idle is its end.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_codex_sub_agent_whose_thread_goes_idle_has_ended() {
    let spawn = json!({"type": "collabAgentToolCall", "id": "c1", "tool": "spawnAgent", "receiverThreadIds": ["kid_1"], "prompt": "Look at the tests"});
    let mut spawned = spawn.clone();
    spawned["agentsStates"] = json!({"kid_1": {"status": "running"}});
    let run = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}},
        {"expect": "\"method\":\"initialized\""},
        {"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}},
        {"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}},
        codex_note("thr_1", "turn/started", json!({"turn": {"id": "turn_1"}})),
        codex_note("thr_1", "item/started", json!({"item": spawn})),
        codex_note("thr_1", "item/completed", json!({"item": spawned})),
        codex_note("kid_1", "turn/started", json!({"turn": {"id": "kid_turn"}})),
        codex_note("thr_1", "item/agentMessage/delta", json!({"itemId": "m1", "delta": "Started a helper."})),
        codex_note("thr_1", "turn/completed", json!({"turn": {"id": "turn_1", "status": "completed"}})),
        {"sleep": 300},
        codex_note("kid_1", "thread/status/changed", json!({"status": {"type": "idle"}})),
        {"waitEof": true}
    ]);
    let (_s, h) = setup(&["codex"], &[("codex", json!({"version": "codex-cli 0.146.0", "runs": [run]}))]).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let t0 = Instant::now();
    let tid = c.create_thread(agent("codex", "go")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    let kid = a.steps.iter().find(|s| s.kind == StepKind::Agent).expect("the sub-agent's step");
    assert_eq!(kid.state, StepState::Ok, "{kid:?}");
    assert!(t0.elapsed() < Duration::from_secs(15), "ended after {:?}", t0.elapsed());
}

/// A sub-agent's thread said idle before it was seen at work is not its end (Codex makes a thread, then starts it).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_codex_sub_agent_idle_before_it_starts_is_not_its_end() {
    let spawn = json!({"type": "collabAgentToolCall", "id": "c1", "tool": "spawnAgent", "receiverThreadIds": ["kid_1"], "prompt": "Look"});
    let mut done = spawn.clone();
    done["agentsStates"] = json!({"kid_1": {"status": "completed", "message": "Found it."}});
    let run = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}},
        {"expect": "\"method\":\"initialized\""},
        {"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}},
        {"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}},
        codex_note("thr_1", "turn/started", json!({"turn": {"id": "turn_1"}})),
        codex_note("thr_1", "item/started", json!({"item": spawn})),
        codex_note("kid_1", "thread/status/changed", json!({"status": {"type": "idle"}})),
        codex_note("kid_1", "turn/started", json!({"turn": {"id": "kid_turn"}})),
        codex_note("thr_1", "item/completed", json!({"item": done})),
        codex_note("thr_1", "turn/completed", json!({"turn": {"id": "turn_1", "status": "completed"}})),
        {"waitEof": true}
    ]);
    let (_s, h) = setup(&["codex"], &[("codex", json!({"version": "codex-cli 0.146.0", "runs": [run]}))]).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let tid = c.create_thread(agent("codex", "go")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let kid = last_agent_entry(&evs).unwrap().steps.into_iter().find(|s| s.kind == StepKind::Agent).unwrap();
    assert_eq!((kid.state, kid.answer.as_deref()), (StepState::Ok, Some("Found it.")));
}

// ------------------------------------------------------------------------------------------------------- OpenCode

fn oc(kind: &str, part: Value) -> Value {
    json!({"out": {"type": kind, "sessionID": "ses_r14", "part": part}})
}

/// OpenCode's last step says it finished (`reason: stop`) and the program stays: the turn ends a few seconds after,
/// with its answer, rather than when the program is stopped.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opencode_that_stays_after_its_last_step_ends_its_turn() {
    let run = json!([
        oc("step_start", json!({"type": "step-start"})),
        oc("text", json!({"type": "text", "text": "Fixed it."})),
        oc("step_finish", json!({"type": "step-finish", "reason": "stop", "cost": 0, "tokens": {"input": 3, "output": 2}})),
        {"sleep": 30000}
    ]);
    let (_s, h) = setup(&["opencode"], &[("opencode", json!({"version": "1.4.0", "runs": [run]}))]).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    let t0 = Instant::now();
    let tid = c.create_thread(agent("opencode", "fix it")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "Fixed it."));
    assert!(t0.elapsed() < Duration::from_secs(12), "ended after {:?}", t0.elapsed());
}

/// A step that ends to call tools is not the last: a quiet longer than the linger after it does not end the turn.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opencode_between_its_steps_is_not_ended() {
    let run = json!([
        oc("text", json!({"type": "text", "text": "Looking."})),
        oc("step_finish", json!({"type": "step-finish", "reason": "tool-calls", "cost": 0})),
        {"sleep": 6500},
        oc("step_start", json!({"type": "step-start"})),
        oc("text", json!({"type": "text", "text": "Found it."})),
        oc("step_finish", json!({"type": "step-finish", "reason": "stop", "cost": 0})),
        {"exit": 0}
    ]);
    let (_s, h) = setup(&["opencode"], &[("opencode", json!({"version": "1.4.0", "runs": [run]}))]).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    let tid = c.create_thread(agent("opencode", "look")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "Looking.\n\nFound it."));
}

// ------------------------------------------------------------------------------------- a thread with no project

/// Item 4: a thread with no project works in its own folder (`<home>/threads/<id>`), made when it runs, runs to its
/// end and is Finished. With the engine's data inside some repository (a home folder kept in git), nothing of that
/// repository is the thread's change (and since round 14 git is not read there at all).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_thread_with_no_project_runs_in_its_own_folder_and_counts_no_other_repository() {
    let tmp = TempDir::new("turn-ends-noproject");
    git(tmp.path(), &["init", "-q"]);
    std::fs::write(tmp.path().join("someone-elses.txt"), "not the thread's\n").unwrap();
    let cfg = config(&tmp.path().join("home"), None);
    let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
    let h = Harness { tmp, running: Some(running) };
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::AcceptEdits, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let shell = shells(&evs, &tid).into_iter().last().unwrap().clone();
    assert_eq!(shell.project_id, None);
    assert_eq!(shell.change, None, "{shell:?}");
    assert_eq!(shell.attention.kind, AttentionKind::Finished);
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    assert!(h.home().join("threads").join(&tid).is_dir(), "its own folder");
}

// ------------------------------------------------------------------- round 14, second pass: carrying on after an end

fn cc(v: Value) -> Value {
    json!({ "out": v })
}
fn cc_text(t: &str) -> Vec<Value> {
    vec![
        cc(json!({"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}})),
        cc(json!({"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}}})),
    ]
}
fn cc_result(t: &str) -> Value {
    cc(json!({"type":"result","subtype":"success","is_error":false,"session_id":S,"result":t,"total_cost_usd":0.01}))
}
fn cc_tool(id: &str, cmd: &str) -> Value {
    cc(json!({"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":id,"name":"Bash","input":{"command":cmd}}]}}))
}
fn cc_tool_result(id: &str, out: &str) -> Value {
    cc(json!({"type":"user","session_id":S,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":out,"is_error":false}]}}))
}
fn cc_run(middle: Vec<Value>) -> Value {
    let mut v = vec![
        json!({"expect": "\"subtype\":\"initialize\""}),
        json!({"expect": "\"type\":\"user\""}),
        cc(json!({"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":["Bash"]})),
    ];
    v.extend(middle);
    v.push(json!({"sleep": 30000}));
    Value::Array(v)
}

/// (a) The Server 27 case: Claude Code writes a result, then carries on (a tool call 2 s later, its result 10 s after
/// that, more words, a second result). The turn stays open through all of it, shows all of it, stops nothing, and
/// ends only after the second result.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_code_that_carries_on_after_its_result_is_read_to_its_real_end() {
    let mut m = cc_text("First part.");
    m.push(cc_result("First part."));
    m.push(json!({"sleep": 2000}));
    m.push(cc_tool("tu1", "npm run dev"));
    m.push(json!({"sleep": 10000}));
    m.push(cc_tool_result("tu1", "ready on http://localhost:5173"));
    m.extend(cc_text("Then the rest."));
    m.push(cc_result("Then the rest."));
    let (_s, h) = setup(&["claude"], &[("claude", json!({"version": "2.1.40 (Claude Code)", "runs": [cc_run(m)]}))]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let t0 = Instant::now();
    let tid = c.create_thread(agent("claude", "start it")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    // Its tool call after the first result: the turn is still at work then.
    let seen = ev.until(|e| matches!(e, Event::Step(s) if s.thread_id == tid && s.step.command.as_deref() == Some("npm run dev"))).await;
    assert!(!seen.iter().any(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Idle)), "ended at its first result");
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert!(a.text.contains("First part.") && a.text.contains("Then the rest."), "{}", a.text);
    let step = a.steps.iter().find(|s| s.command.as_deref() == Some("npm run dev")).expect("its tool call");
    assert_eq!(step.state, StepState::Ok, "{step:?}");
    assert!(!a.steps.iter().any(|s| s.state == StepState::Stopped), "nothing stopped");
    assert!(t0.elapsed() >= Duration::from_secs(12), "ended after {:?}", t0.elapsed());
}

/// (b) After its result only bookkeeping comes (keep-alives, rate limits, every half second): that is not work, and
/// the turn ends LINGER after the result.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_code_bookkeeping_after_its_result_does_not_hold_the_turn() {
    let mut m = cc_text("Done.");
    m.push(cc_result("Done."));
    for i in 0..30 {
        m.push(json!({"sleep": 500}));
        m.push(if i % 2 == 0 {
            cc(json!({"type": "keep_alive"}))
        } else {
            cc(json!({"type": "rate_limit_event", "session_id": S, "rate_limit_info": {"status": "allowed"}}))
        });
    }
    let (_s, h) = setup(&["claude"], &[("claude", json!({"version": "2.1.40 (Claude Code)", "runs": [cc_run(m)]}))]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let t0 = Instant::now();
    let tid = c.create_thread(agent("claude", "go")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    assert!(t0.elapsed() < Duration::from_secs(12), "ended after {:?}", t0.elapsed());
}

/// (c) After its result it begins a tool call and is quiet for longer than LINGER waiting on it: the turn stays open
/// (up to the silence limit), and ends after the call's result and its next result.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_code_with_a_tool_call_open_after_its_result_stays_open() {
    let mut m = cc_text("Starting the build.");
    m.push(cc_result("Starting the build."));
    m.push(json!({"sleep": 300}));
    m.push(cc_tool("tu2", "cargo build"));
    m.push(json!({"sleep": 8000}));
    m.push(cc_tool_result("tu2", "Finished"));
    m.extend(cc_text("Built."));
    m.push(cc_result("Built."));
    let (_s, h) = setup(&["claude"], &[("claude", json!({"version": "2.1.40 (Claude Code)", "runs": [cc_run(m)]}))]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let t0 = Instant::now();
    let tid = c.create_thread(agent("claude", "build")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert!(t0.elapsed() >= Duration::from_secs(8), "ended after {:?} with its tool call open", t0.elapsed());
    assert!(a.text.contains("Built."), "{}", a.text);
    assert_eq!(a.steps.iter().find(|s| s.command.as_deref() == Some("cargo build")).unwrap().state, StepState::Ok);
}

/// (d) OpenCode's last step, then 2 s later more work: a tool call open for 7 s, more words and another last step.
/// The turn stays open through it and shows all of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opencode_that_carries_on_after_its_last_step_is_read_to_its_real_end() {
    let tool = |status: &str| oc("tool_use", json!({"type": "tool", "id": "t1", "callID": "t1", "tool": "bash", "state": {"status": status, "input": {"command": "npm test"}, "output": "ok"}}));
    let run = json!([
        oc("text", json!({"type": "text", "text": "Fixed it."})),
        oc("step_finish", json!({"type": "step-finish", "reason": "stop", "cost": 0})),
        {"sleep": 2000},
        oc("step_start", json!({"type": "step-start"})),
        tool("running"),
        {"sleep": 7000},
        tool("completed"),
        oc("text", json!({"type": "text", "text": "Tests pass."})),
        oc("step_finish", json!({"type": "step-finish", "reason": "stop", "cost": 0})),
        {"sleep": 30000}
    ]);
    let (_s, h) = setup(&["opencode"], &[("opencode", json!({"version": "1.4.0", "runs": [run]}))]).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    let t0 = Instant::now();
    let tid = c.create_thread(agent("opencode", "fix it")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert!(a.text.contains("Fixed it.") && a.text.contains("Tests pass."), "{}", a.text);
    assert!(!a.steps.iter().any(|s| s.state == StepState::Stopped), "{:?}", a.steps);
    assert!(t0.elapsed() >= Duration::from_secs(9), "ended after {:?}", t0.elapsed());
}

/// A Codex sub-agent that goes idle and then works again within the grace is not ended by its idle: the lead stays
/// held for it until its real end.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_codex_sub_agent_idle_then_at_work_again_is_not_ended_by_its_idle() {
    let spawn = json!({"type": "collabAgentToolCall", "id": "c1", "tool": "spawnAgent", "receiverThreadIds": ["kid_1"], "prompt": "Look"});
    let mut spawned = spawn.clone();
    spawned["agentsStates"] = json!({"kid_1": {"status": "running"}});
    let run = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}},
        {"expect": "\"method\":\"initialized\""},
        {"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}},
        {"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}},
        codex_note("thr_1", "turn/started", json!({"turn": {"id": "turn_1"}})),
        codex_note("thr_1", "item/started", json!({"item": spawn})),
        codex_note("thr_1", "item/completed", json!({"item": spawned})),
        codex_note("kid_1", "turn/started", json!({"turn": {"id": "kt1"}})),
        codex_note("thr_1", "turn/completed", json!({"turn": {"id": "turn_1", "status": "completed"}})),
        codex_note("kid_1", "thread/status/changed", json!({"status": {"type": "idle"}})),
        {"sleep": 500},
        codex_note("kid_1", "turn/started", json!({"turn": {"id": "kt2"}})),
        {"sleep": 4000},
        codex_note("kid_1", "turn/completed", json!({"turn": {"id": "kt2", "status": "completed"}})),
        {"waitEof": true}
    ]);
    let (_s, h) = setup(&["codex"], &[("codex", json!({"version": "codex-cli 0.146.0", "runs": [run]}))]).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let t0 = Instant::now();
    let tid = c.create_thread(agent("codex", "go")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert_eq!(a.steps.iter().find(|s| s.kind == StepKind::Agent).unwrap().state, StepState::Ok);
    assert!(t0.elapsed() >= Duration::from_secs(4), "the lead was let go at its sub-agent's idle: {:?}", t0.elapsed());
}
