//! Round 26, lane helpers, against the ACP stand-in (`lumen-standin`): an agent's own sub-agents shown as Lumen's
//! helpers are (a call of its own sub-agent tool, ACP's child sessions, Claude Code's adapter linking its Task's
//! calls), a turn that waits on a child session still at work after its answer, and Always that stops the asking
//! (Antigravity's and Gemini's titled commands). No real agent is ever started.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

/// Short waits: a held turn's answer wait is 700 ms, its longest quiet 4 s.
fn fast() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    // SAFETY: set once, before any engine of this test binary reads it.
    ONCE.call_once(|| unsafe { std::env::set_var("LUMEN_NEXT_HELPER_MS", "60000,60000,700,4000") });
}

fn update(u: Value) -> Value {
    json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "acp_1", "update": u}}})
}
fn on(session: &str, u: Value) -> Value {
    json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": u}}})
}
fn handshake() -> Vec<Value> {
    vec![
        json!({"expect": "\"method\":\"initialize\"", "reply": {"agentCapabilities": {"loadSession": true}, "authMethods": []}}),
        json!({"expect": "\"method\":\"session/", "reply": {"sessionId": "acp_1"}}),
    ]
}
fn prompt_reply() -> Value {
    json!({"expect": "\"method\":\"session/prompt\"", "reply": {"stopReason": "end_turn"}})
}
fn said(t: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": t}})
}

async fn setup() -> (StandIn, Harness) {
    fast();
    let tmp = TempDir::new("acp-r26");
    let standin = StandIn::new(tmp.path(), &["myagent"]);
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let cmd = standin.dir.join("myagent");
    std::fs::write(
        home.join("acp-agents.json"),
        json!([{"id": "test", "name": "Test Agent", "command": cmd.to_string_lossy(), "arguments": ["--acp"]}])
            .to_string(),
    )
    .unwrap();
    standin.script("myagent", json!({"runs": []}));
    let h = Harness::with_agents(&standin, tmp).await;
    (standin, h)
}

fn acp(access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(None, access, text);
    p.agent_id = "acp:test".into();
    p
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn its_own_sub_agents_are_helpers() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("acp:test").await;
    let mut run = handshake();
    run.extend([
        // Devin's own sub-agent tool, and the child session it shows the sub-agent's work in (ACP "Subagents").
        update(json!({"sessionUpdate": "tool_call", "toolCallId": "d1", "title": "Callers", "kind": "other", "status": "pending",
            "rawInput": {"title": "Callers", "task": "Find every caller of foo\nand say where", "profile": "subagent_explore"}, "_meta": {"toolName": "run_subagent"}})),
        update(json!({"sessionUpdate": "subagent_update", "sessionId": "kid_1", "title": "Callers", "description": "Finds callers", "state": {"state": "running"}})),
        on("kid_1", json!({"sessionUpdate": "tool_call", "toolCallId": "k1", "title": "grep", "kind": "execute", "status": "pending", "rawInput": {"command": "grep -rn foo"}})),
        on("kid_1", json!({"sessionUpdate": "tool_call_update", "toolCallId": "k1", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "a.rs:1"}}]})),
        on("kid_1", json!({"sessionUpdate": "plan", "entries": [{"content": "Its own plan", "status": "in_progress"}]})),
        on("kid_1", said("Two callers: a.rs and b.rs.")),
        update(json!({"sessionUpdate": "subagent_update", "sessionId": "kid_1", "state": {"state": "idle", "stopReason": "end_turn"}})),
        update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "d1", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "Started."}}]})),
        // Claude Code's adapter: its Task titled by its description, its own calls linked by `_meta`.
        update(json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_2", "title": "Check the tests", "kind": "think", "status": "pending",
            "rawInput": {"description": "Check the tests", "prompt": "Run the tests and say what fails", "subagent_type": "Explore"}, "_meta": {"claudeCode": {"toolName": "Task"}}})),
        update(json!({"sessionUpdate": "tool_call", "toolCallId": "toolu_3", "title": "Read a.rs", "kind": "read", "status": "completed", "locations": [{"path": "a.rs"}],
            "_meta": {"claudeCode": {"toolName": "Read", "parentToolUseId": "toolu_2"}}})),
        update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "toolu_2", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "All tests pass."}}]})),
        update(said("Done.")),
        prompt_reply(),
        json!({"waitEof": true}),
    ]);
    s.script("myagent", json!({"runs": [run]}));

    let tid = c.create_thread(acp(Access::Auto, "look")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    // r17-subagents: once its sub-agents handed back, what it writes goes on in a new part of the reply below their
    // card (`run.rs` `part_after_hand_back`): the reply is read whole, across its parts.
    let a = whole_reply(&evs).unwrap();
    assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "Done."));
    let last = last_agent_entry(&evs).unwrap();
    assert!(last.steps.is_empty() && last.text == "Done.", "the part after the hand back: {last:?}");
    let step = |id: &str| a.steps.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("no step {id}: {:?}", a.steps));
    let devin = step("d1");
    assert_eq!((devin.kind, devin.parent.as_deref(), devin.state), (StepKind::Agent, None, StepState::Ok));
    assert_eq!((devin.title.as_deref(), devin.detail.as_deref()), (Some("Callers"), Some("Find every caller of foo")));
    assert_eq!(devin.answer.as_deref(), Some("Two callers: a.rs and b.rs."), "what its child session said");
    let grep = step("kid_1_k1");
    assert_eq!(
        (grep.kind, grep.parent.as_deref(), grep.command.as_deref()),
        (StepKind::Run, Some("d1"), Some("grep -rn foo"))
    );
    let claude = step("toolu_2");
    assert_eq!(
        (claude.kind, claude.title.as_deref(), claude.detail.as_deref()),
        (StepKind::Agent, Some("Explore"), Some("Check the tests"))
    );
    assert_eq!((claude.state, claude.answer.as_deref()), (StepState::Ok, Some("All tests pass.")));
    assert_eq!(step("toolu_3").parent.as_deref(), Some("toolu_2"));
    // The child's plan is its own, never the thread's; nothing of it is a plain step of the thread.
    assert!(a.plan.is_none());
    assert_eq!(a.steps.iter().filter(|s| s.parent.is_none() && s.kind != StepKind::Agent).count(), 0, "{:?}", a.steps);

    let sent = s.stdin("myagent");
    assert_eq!(sent[0]["params"]["clientCapabilities"]["subagents"], json!({}), "Lumen says it shows child sessions");
    // r26-engine: the words every run is given reach an ACP agent's first prompt of a new session: start a helper
    // with Lumen's spawn_agent.
    let prompt = sent.iter().find(|m| m["method"] == "session/prompt").expect("a prompt");
    let words: String =
        prompt["params"]["prompt"].as_array().unwrap().iter().filter_map(|b| b["text"].as_str()).collect();
    assert!(words.contains("spawn_agent") && words.contains("rather than a sub-agent tool of your own"), "{words}");
    assert!(words.ends_with("look"), "her words last: {words}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_turn_waits_on_a_child_still_at_work() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("acp:test").await;
    let mut run = handshake();
    run.extend([
        update(json!({"sessionUpdate": "subagent_update", "sessionId": "kid_9", "title": "Watcher", "state": {"state": "running"}})),
        prompt_reply(),
        json!({"sleep": 1500}),
        on("kid_9", said("Nothing changed.")),
        update(json!({"sessionUpdate": "subagent_update", "sessionId": "kid_9", "state": {"state": "idle"}})),
        update(said("The watcher found nothing.")),
        json!({"waitEof": true}),
    ]);
    s.script("myagent", json!({"runs": [run]}));

    let tid = c.create_thread(acp(Access::Auto, "watch")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    // After its answer, the thread only waits on its sub-agent.
    ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.waiting_on.as_ref().is_some_and(|w| w.agents == 1)))
        .await;
    let evs = ev.until_idle(&tid).await;
    // What it wrote once its sub-agent ended is a part of its own (r17-subagents): the reply is read whole.
    let a = whole_reply(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert!(a.text.contains("The watcher found nothing."), "what it said after its sub-agent ended: {}", a.text);
    let w = a.steps.iter().find(|s| s.kind == StepKind::Agent).unwrap();
    assert_eq!(
        (w.title.as_deref(), w.state, w.answer.as_deref()),
        (Some("Watcher"), StepState::Ok, Some("Nothing changed."))
    );
    assert!(w.background, "it worked on after the turn's answer");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn always_stops_the_asking() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("acp:test").await;
    let options = json!([
        {"optionId": "once", "kind": "allow_once", "name": "Allow"},
        {"optionId": "every", "kind": "allow_always", "name": "Always allow all commands"},
        {"optionId": "always", "kind": "allow_always", "name": "Always allow npm"},
        {"optionId": "no", "kind": "reject_once", "name": "Deny"}
    ]);
    let ask = |id: u64, title: &str| {
        json!({"out": {"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {"sessionId": "acp_1",
            "toolCall": {"toolCallId": format!("t{id}"), "title": title, "kind": "execute"}, "options": options}}})
    };
    let mut first = handshake();
    first.extend([
        ask(7, "npm test [current working directory /w] (Run the tests)"),
        json!({"expect": "\"id\":7"}),
        prompt_reply(),
        json!({"waitEof": true}),
    ]);
    let mut second = handshake();
    second.extend([
        ask(8, "npm test -- --watch [current working directory /w] (Watch them)"),
        json!({"expect": "\"id\":8"}),
        prompt_reply(),
        json!({"waitEof": true}),
    ]);
    s.script("myagent", json!({"runs": [first, second]}));

    let tid = c.create_thread(acp(Access::Auto, "test it")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    // Antigravity's title, its command alone what she allows; Always covers `npm test` whatever follows.
    assert_eq!((r.tool, r.command.as_deref()), (RequestTool::Run, Some("npm test")));
    assert_eq!(r.title.as_deref(), Some("npm test [current working directory /w] (Run the tests)"));
    assert_eq!(r.always.as_deref(), Some("npm test"));
    c.answer(PendingAnswerParams {
        id: r.id,
        decision: Some(Decision::Allow),
        scope: Some(Scope::Thread),
        ..Default::default()
    })
    .await
    .unwrap();
    ev.until_idle(&tid).await;
    let reply = |id: u64| s.stdin("myagent").into_iter().find(|m| m["id"] == id).unwrap()["result"]["outcome"].clone();
    assert_eq!(reply(7), json!({"outcome": "selected", "optionId": "always"}), "its own narrowest always");

    // The next of its kind is allowed without asking, and the agent is told always again.
    c.send(&tid, "again").await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert!(!evs.iter().any(|e| matches!(e, Event::Pending(_))), "not asked again");
    assert_eq!(reply(8), json!({"outcome": "selected", "optionId": "always"}));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acp_helper_followup_is_last() {
    let (s, h) = setup().await;
    // The harness has warm sessions off, so the second process loads the first session.
    let runs: Vec<_> = ["Started.", "Done."].into_iter().map(|text| {
        let mut run = handshake();
        run.extend([update(said(text)), prompt_reply(), json!({"waitEof":true})]);
        run
    }).collect();
    s.script("myagent", json!({"runs":runs}));
    assert_helper_followup(&h, "acp:test").await;
}
