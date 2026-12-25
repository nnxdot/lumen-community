//! HELPERS.md: an agent's own helpers kept with the turn, a turn held open while they work, what it only waits on,
//! a quiet turn that may be stuck, the note to the next turn, and an edit's own change. Against the stand-ins that
//! replay Claude Code's stream-json and Codex's app-server; no real agent is ever started.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const S: &str = "sess-h";

/// Every test here runs with short waits: a minute's answer wait is 700 ms, the quiet that may be stuck 1.5 s, a held
/// turn's longest quiet 4 s.
fn fast() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    // SAFETY: set once, before any engine of this test binary reads it.
    ONCE.call_once(|| unsafe { std::env::set_var("LUMEN_NEXT_HELPER_MS", "1500,1500,700,4000") });
}

fn out(v: Value) -> Value {
    json!({ "out": v })
}
fn init() -> Value {
    out(json!({"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5"}))
}
fn assistant(content: Value) -> Value {
    out(json!({"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","content":content}}))
}
fn sub(parent: &str, content: Value) -> Value {
    out(json!({"type":"assistant","session_id":S,"parent_tool_use_id":parent,"message":{"role":"assistant","content":content}}))
}
fn result_of(id: &str, content: &str, extra: Value) -> Value {
    out(json!({"type":"user","session_id":S,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":content}]},"tool_use_result":extra}))
}
fn sub_result(parent: &str, id: &str, content: &str) -> Value {
    out(json!({"type":"user","session_id":S,"parent_tool_use_id":parent,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":content}]}}))
}
fn text(t: &str) -> Value {
    assistant(json!([{"type":"text","text":t}]))
}
fn result() -> Value {
    out(json!({"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done"}))
}
fn system(subtype: &str, fields: Value) -> Value {
    let mut v = fields;
    v["type"] = json!("system");
    v["subtype"] = json!(subtype);
    out(v)
}
fn begin() -> Vec<Value> {
    vec![init(), json!({"expect": "\"subtype\":\"initialize\""}), json!({"expect": "\"type\":\"user\""})]
}

async fn setup(names: &[&str]) -> (StandIn, Harness) {
    fast();
    let tmp = TempDir::new("helpers");
    let standin = StandIn::new(tmp.path(), names);
    for n in names {
        standin.script(n, json!({"version": "1.0.0", "runs": []}));
    }
    let h = Harness::with_agents(&standin, tmp).await;
    (standin, h)
}

fn thread(agent: &str, text: &str) -> ThreadCreateParams {
    let mut p = create(None, Access::FullAccess, text);
    p.agent_id = agent.into();
    p
}

fn step<'a>(a: &'a AgentEntry, id: &str) -> &'a Step {
    a.steps.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("no step {id}: {:#?}", a.steps))
}

/// The last shell of the thread among the events.
fn last_shell(evs: &[Event], tid: &str) -> Option<ThreadShell> {
    shells(evs, tid).last().map(|s| (*s).clone())
}

/// AGENTS-08, AGENTS-10, THREAD-19: a background sub-agent and a background command are kept with the turn; its
/// result comes while they work and the turn stays open, waiting on them; a message goes in at once; their ends wake
/// it, it answers, and only then its input closes. Claude Code's own ten-minute cut is lifted.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_turn_is_held_open_while_its_helpers_work() {
    let (s, h) = setup(&["claude"]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut run = begin();
    run.extend([
        assistant(json!([{"type":"tool_use","id":"toolu_ag","name":"Agent","input":{"subagent_type":"Explore","description":"Find where the list loads its rows","prompt":"Look","run_in_background":true}}])),
        result_of("toolu_ag", "Async agent launched", json!({"status":"async_launched","agentId":"ag1"})),
        system("task_started", json!({"task_id":"ag1","tool_use_id":"toolu_ag","description":"Find where the list loads its rows","task_type":"local_agent"})),
        assistant(json!([{"type":"tool_use","id":"toolu_dev","name":"Bash","input":{"command":"npm run dev","description":"Start the dev server","run_in_background":true}}])),
        result_of("toolu_dev", "Command running in background with ID: bg1", json!({"backgroundTaskId":"bg1"})),
        sub("toolu_ag", json!([{"type":"tool_use","id":"toolu_s1","name":"Grep","input":{"pattern":"loadThreads"}}])),
        sub_result("toolu_ag", "toolu_s1", "2 files"),
        text("Two helpers are at work."),
        result(),
        // Held: a message goes in now.
        json!({"expect": "and check the phone"}),
        system("task_notification", json!({"task_id":"ag1","tool_use_id":"toolu_ag","status":"completed","summary":"Found it","result":{"content":[{"type":"text","text":"ThreadList.kt loads every row at once."}]}})),
        system("task_notification", json!({"task_id":"bg1","status":"completed","summary":"Background command \"npm run dev\" completed (exit code 0)"})),
        text("Both are done."),
        result(),
        json!({"waitEof": true}),
    ]);
    s.script("claude", json!({"version": "1.0.0", "runs": [run]}));
    let tid = c.create_thread(thread("claude", "start them")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    // Held after its first result: working, waiting on one agent and one command.
    let evs = ev
        .until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.waiting_on.as_ref().is_some_and(|w| w.agents == 1 && w.commands == 1)))
        .await;
    let w = last_shell(&evs, &tid).unwrap();
    assert_eq!(w.run, RunState::Working);
    assert_eq!(w.waiting_on.as_ref().unwrap().what.as_deref(), Some("npm run dev"));
    // A plain send goes in at once rather than waiting in the queue.
    assert!(!c.send(&tid, "and check the phone").await.unwrap());
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert!(a.text.contains("Both are done."), "{}", a.text);
    // r17-subagents: what it said after its helpers handed back is a part of its own, below the card; the steps are
    // the reply's, across its parts.
    let all = c.open_thread(&tid).await.unwrap().entries;
    let mut a = a.clone();
    a.steps = all.iter().filter_map(|e| if let Entry::Agent(x) = e { Some(x.steps.clone()) } else { None }).flatten().collect();
    let ag = step(&a, "toolu_ag");
    assert_eq!((ag.kind, ag.state, ag.background), (StepKind::Agent, StepState::Ok, true));
    assert_eq!(ag.title.as_deref(), Some("Explore"));
    assert_eq!(ag.answer.as_deref(), Some("ThreadList.kt loads every row at once."));
    let kid = step(&a, "toolu_s1");
    assert_eq!((kid.parent.as_deref(), kid.state), (Some("toolu_ag"), StepState::Ok));
    let dev = step(&a, "toolu_dev");
    assert_eq!((dev.kind, dev.state, dev.background, dev.exit_code), (StepKind::Run, StepState::Ok, true, Some(0)));
    let shell = last_shell(&evs, &tid).unwrap();
    assert_eq!((shell.waiting_on, shell.quiet_since), (None, None));
    // The message went into the held program, and Claude Code's own cut was lifted.
    let stdin = s.stdin("claude");
    assert!(stdin.iter().any(|m| m["type"] == "user" && m["message"]["content"][0]["text"] == "and check the phone"));
    let start = s.log("claude").into_iter().find(|e| e["start"] == 0).unwrap();
    assert_eq!(start["env"]["CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS"], "0");
    // R25-WAKE.md: and its tool time limit is named, so a Lumen call that waits is never cut at a minute.
    if std::env::var_os("MCP_TOOL_TIMEOUT").is_none() {
        assert_eq!(start["env"]["MCP_TOOL_TIMEOUT"], "100000000");
    }
    // The steer is the person's message in the thread.
    let d = c.open_thread(&tid).await.unwrap();
    assert!(d.entries.iter().any(|e| matches!(e, Entry::User(u) if u.text == "and check the phone")));
}

/// AGENTS-10: held, its helpers end and it says nothing more: its input closes after the answer wait.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_held_turn_closes_a_while_after_its_helpers_end() {
    let (s, h) = setup(&["claude"]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut run = begin();
    run.extend([
        assistant(json!([{"type":"tool_use","id":"toolu_w","name":"Monitor","input":{"command":"gh pr checks 12 --watch","description":"gh pr checks 12"}}])),
        result_of("toolu_w", "Watching", json!({"taskId":"w1"})),
        result(),
        json!({"sleep": 300}),
        system("task_notification", json!({"task_id":"w1","status":"completed","summary":"All checks passed"})),
        json!({"waitEof": true}),
    ]);
    s.script("claude", json!({"version": "1.0.0", "runs": [run]}));
    let tid = c.create_thread(thread("claude", "watch it")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev
        .until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.waiting_on.as_ref().is_some_and(|w| w.watches == 1)))
        .await;
    assert_eq!(last_shell(&evs, &tid).unwrap().waiting_on.unwrap().what.as_deref(), Some("gh pr checks 12"));
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    let w = step(&a, "toolu_w");
    assert_eq!((w.watch, w.state, w.answer.as_deref()), (true, StepState::Ok, Some("All checks passed")));
}

/// AGENTS-32: helpers stopped with the turn say why, and the agent's next message starts with a note naming them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn helpers_stopped_with_a_turn_are_named_to_the_next() {
    let (s, h) = setup(&["claude"]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut first = begin();
    first.extend([
        assistant(json!([{"type":"tool_use","id":"toolu_ag","name":"Agent","input":{"subagent_type":"Explore","description":"Read the store","prompt":"Read","run_in_background":true}}])),
        result_of("toolu_ag", "launched", json!({"status":"async_launched","agentId":"ag1"})),
        text("Working on it."),
        json!({"sleep": 30000}),
    ]);
    let mut second = begin();
    second.extend([text("Again."), result(), json!({"waitEof": true})]);
    s.script("claude", json!({"version": "1.0.0", "runs": [first, second]}));
    let tid = c.create_thread(thread("claude", "look")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Step(x) if x.thread_id == tid && x.step.id == "toolu_ag" && x.step.background)).await;
    c.stop(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    let ag = step(&a, "toolu_ag");
    assert_eq!(ag.state, StepState::Stopped);
    assert_eq!(ag.why.as_deref(), Some("Stopped with the turn, when you stopped it."));
    c.send(&tid, "go on").await.unwrap();
    ev.until_idle(&tid).await;
    let msg = s.stdin("claude").into_iter().rfind(|m| m["type"] == "user").unwrap();
    let said = msg["message"]["content"][0]["text"].as_str().unwrap().to_string();
    assert!(said.starts_with("(From Lumen, not the user: when your last turn ended"), "{said}");
    assert!(said.contains("\u{201c}Read the store\u{201d}: stopped. Stopped with the turn, when you stopped it."), "{said}");
    assert!(said.ends_with("\n\ngo on"), "{said}");
    // Told once: the thread shows the person's words alone.
    let d = c.open_thread(&tid).await.unwrap();
    assert!(d.entries.iter().any(|e| matches!(e, Entry::User(u) if u.text == "go on")));
}

/// AGENTS-31: a turn with no word for the quiet's length, nothing waiting on the person, says it may be stuck; its
/// next word takes that back.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_quiet_turn_says_it_may_be_stuck() {
    let (s, h) = setup(&["claude"]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut run = begin();
    run.extend([text("Thinking."), json!({"sleep": 2600}), text(" Back."), result(), json!({"waitEof": true})]);
    s.script("claude", json!({"version": "1.0.0", "runs": [run]}));
    let tid = c.create_thread(thread("claude", "think")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.quiet_since.is_some())).await;
    assert_eq!(last_shell(&evs, &tid).unwrap().run, RunState::Working);
    let evs = ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.quiet_since.is_none())).await;
    assert!(last_shell(&evs, &tid).is_some());
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
}

/// THREAD-02: an edit's step carries its own change, with line numbers once Claude Code's result gives them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_edit_carries_its_change() {
    let (s, h) = setup(&["claude"]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut run = begin();
    run.extend([
        assistant(json!([{"type":"tool_use","id":"toolu_e","name":"Edit","input":{"file_path":"/w/a.kt","old_string":"val n = 60","new_string":"val n = PAGE\nval more = 10"}}])),
        result_of("toolu_e", "ok", json!({"filePath":"/w/a.kt","structuredPatch":[{"oldStart":12,"oldLines":2,"newStart":12,"newLines":3,"lines":[" fun page() {","-val n = 60","+val n = PAGE","+val more = 10"]}]})),
        result(),
        json!({"waitEof": true}),
    ]);
    s.script("claude", json!({"version": "1.0.0", "runs": [run]}));
    let tid = c.create_thread(thread("claude", "edit")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    let e = step(&a, "toolu_e");
    let d = e.diff.clone().unwrap();
    assert_eq!(d.iter().map(|l| l.kind).collect::<Vec<_>>(), vec![DiffKind::Hunk, DiffKind::Context, DiffKind::Del, DiffKind::Add, DiffKind::Add]);
    assert_eq!((d[2].old, d[3].new, d[4].new), (Some(13), Some(13), Some(14)));
    assert_eq!((e.add, e.del, e.diff_more), (Some(2), Some(1), None));
}

fn note(thread: &str, method: &str, params: Value) -> Value {
    let mut p = params;
    p["threadId"] = json!(thread);
    json!({"out": {"method": method, "params": p}})
}

/// AGENTS-09: Codex's own sub-agents are shown with what they do under them and what they found; a sub-agent's turn
/// is never taken for its lead's, and a lead whose sub-agents still work at its turn's end is held for them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn codex_sub_agents_are_shown_and_waited_for() {
    let (s, h) = setup(&["codex"]).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let run = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}},
        {"expect": "\"method\":\"initialized\""},
        {"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}},
        {"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}},
        note("thr_1", "item/completed", json!({"item": {"type": "collabAgentToolCall", "id": "c1", "tool": "spawnAgent", "receiverThreadIds": ["thr_kid"], "prompt": "Write PagedListTest against the 9,000-row fixture", "agentsStates": {"thr_kid": {"status": "running"}}}})),
        note("thr_kid", "turn/started", json!({"turn": {"id": "turn_k"}})),
        note("thr_kid", "item/completed", json!({"item": {"type": "commandExecution", "id": "x1", "command": "./gradlew test", "status": "completed", "exitCode": 0, "aggregatedOutput": "BUILD SUCCESSFUL"}})),
        note("thr_1", "item/agentMessage/delta", json!({"itemId": "m1", "delta": "I started a helper."})),
        note("thr_1", "turn/completed", json!({"turn": {"id": "turn_1", "status": "completed"}})),
        {"sleep": 400},
        note("thr_kid", "item/completed", json!({"item": {"type": "agentMessage", "id": "x2", "text": "The test passes."}})),
        note("thr_kid", "turn/completed", json!({"turn": {"id": "turn_k", "status": "completed"}})),
        {"waitEof": true}
    ]);
    s.script("codex", json!({"version": "codex-cli 0.98.0", "runs": [run]}));
    let tid = c.create_thread(thread("codex", "test it")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.waiting_on.as_ref().is_some_and(|w| w.agents == 1))).await;
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert_eq!(a.text, "I started a helper.");
    let kid = a.steps.iter().find(|s| s.kind == StepKind::Agent).unwrap();
    assert_eq!(kid.state, StepState::Ok);
    assert_eq!(kid.answer.as_deref(), Some("The test passes."));
    assert_eq!(kid.detail.as_deref(), Some("Write PagedListTest against the 9,000-row fixture"));
    let ran = a.steps.iter().find(|s| s.kind == StepKind::Run).unwrap();
    assert_eq!((ran.parent.as_ref(), ran.command.as_deref()), (Some(&kid.id), Some("./gradlew test")));
}
