//! r17-subagents: a sub-agent's hand-back read apart from the wrapper its agent puts round it, its totals kept as
//! fields; what the main agent writes after a hand-back goes on in a new part below the card; a sub-agent's steps that
//! succeeded never draw as failed and the ones that failed carry their reason; Codex 0.142's sub-agents
//! (`subAgentActivity`, a child `thread/started` with `parentThreadId`) show in the same card. Against the stand-ins
//! that replay Claude Code's stream-json and Codex's app-server; no real agent is ever started.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const S: &str = "sess-r17s";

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
/// A sub-agent's own tool result, as Claude Code nests it (`parent_tool_use_id`), with `is_error` when `bad`.
fn sub_result(parent: &str, id: &str, content: &str, bad: bool) -> Value {
    let mut b = json!({"type":"tool_result","tool_use_id":id,"content":[{"type":"text","text":content}]});
    if bad {
        b["is_error"] = json!(true);
    }
    out(json!({"type":"user","session_id":S,"parent_tool_use_id":parent,"message":{"role":"user","content":[b]}}))
}
fn text(t: &str) -> Value {
    assistant(json!([{"type":"text","text":t}]))
}
fn result() -> Value {
    out(json!({"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done"}))
}
fn begin() -> Vec<Value> {
    vec![init(), json!({"expect": "\"subtype\":\"initialize\""}), json!({"expect": "\"type\":\"user\""})]
}

async fn setup(names: &[&str]) -> (StandIn, Harness) {
    let tmp = TempDir::new("subagents-r17");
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

fn agents(es: &[Entry]) -> Vec<&AgentEntry> {
    es.iter().filter_map(|e| if let Entry::Agent(a) = e { Some(a) } else { None }).collect()
}

/// Claude Code's hand-back exactly as Sam's picture 32 and 33 show it.
const HAND_BACK: &str = "<tools-used-before-summary>mcp__lumen__theme</tools-used-before-summary>\n\n[Subagent hand-back] The text below is the final report of a subagent this session delegated to.\n\nMade **Cosmic Candy** (`cosmic-candy`) and saved it.\n\nagentId: a7c1f0e2 (for resuming to continue this agent's work if needed)\n<usage>subagent_tokens: 48538 tool_uses: 4 duration_ms: 39814</usage>";

/// Pictures 32, 33, 34, 36, 38: the card's report without the wrapper, its totals as fields; a theme call that
/// succeeded is ok, one that failed is failed with its reason; and the words after the hand-back are a new part.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_hand_back_is_clean_and_the_reply_goes_on_below_the_card() {
    let (s, h) = setup(&["claude"]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut run = begin();
    run.extend([
        text("I will start a helper agent."),
        assistant(json!([{"type":"tool_use","id":"toolu_ag","name":"Agent","input":{"subagent_type":"general-purpose","description":"Create a fun Lumen test theme","prompt":"Make a theme"}}])),
        sub("toolu_ag", json!([{"type":"tool_use","id":"toolu_ts","name":"ToolSearch","input":{"query":"select:mcp__lumen__theme"}}])),
        sub_result("toolu_ag", "toolu_ts", "loaded", false),
        sub("toolu_ag", json!([{"type":"tool_use","id":"toolu_t1","name":"mcp__lumen__theme","input":{"action":"make"}}])),
        sub_result("toolu_ag", "toolu_t1", "Refused: the text on the ground is 1.9:1; it must be 4.5:1.\nFix the text colour and try again.", true),
        sub("toolu_ag", json!([{"type":"tool_use","id":"toolu_t2","name":"mcp__lumen__theme","input":{"action":"make"}}])),
        sub_result("toolu_ag", "toolu_t2", "Saved cosmic-candy.", false),
        // One it started and never heard the end of.
        sub("toolu_ag", json!([{"type":"tool_use","id":"toolu_t3","name":"mcp__lumen__theme","input":{"action":"list"}}])),
        out(json!({"type":"user","session_id":S,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_ag","content":[{"type":"text","text":HAND_BACK}]}]},"tool_use_result":{"status":"completed","agentId":"a7c1f0e2","totalTokens":48538,"totalToolUseCount":4,"totalDurationMs":39814}})),
        text("The helper agent made the theme. I checked it."),
        result(),
        json!({"waitEof": true}),
    ]);
    s.script("claude", json!({"version": "1.0.0", "runs": [run]}));
    let tid = c.create_thread(thread("claude", "make a theme with a helper")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    let es = c.open_thread(&tid).await.unwrap().entries;
    let a = agents(&es);
    assert_eq!(a.len(), 2, "two parts: {a:#?}");
    // What it said, the card, then what it said after.
    assert!(a[0].goes_on);
    assert_eq!(a[0].text.trim(), "I will start a helper agent.");
    assert_eq!(a[1].text.trim(), "The helper agent made the theme. I checked it.");
    assert!(a[1].steps.iter().all(|s| s.kind != StepKind::Agent));
    let ag = a[0].steps.iter().find(|s| s.id == "toolu_ag").expect("the card is in the first part");
    assert_eq!(ag.state, StepState::Ok);
    assert_eq!(ag.answer.as_deref(), Some("Made **Cosmic Candy** (`cosmic-candy`) and saved it."));
    let used = ag.used.as_ref().expect("used");
    assert_eq!((used.tokens, used.tool_uses, used.ms), (Some(48538), Some(4), Some(39814)));
    assert_eq!(used.tools, vec!["mcp__lumen__theme".to_string()]);
    let kid = |id: &str| a[0].steps.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("{id}"));
    // A success is ok, never failed; a failure says why, in full when opened.
    assert_eq!(kid("toolu_ts").state, StepState::Ok);
    assert_eq!(kid("toolu_t2").state, StepState::Ok);
    let bad = kid("toolu_t1");
    assert_eq!((bad.state, bad.parent.as_deref()), (StepState::Failed, Some("toolu_ag")));
    assert!(bad.detail.as_deref().is_some_and(|d| d.starts_with("Refused: the text on the ground is 1.9:1")), "{bad:#?}");
    assert!(bad.answer.as_deref().is_some_and(|t| t.contains("Fix the text colour")), "{bad:#?}");
    // The one never answered is settled with its sub-agent, not left at work.
    assert_eq!(kid("toolu_t3").state, StepState::Ok);
}

fn note(thread: &str, method: &str, params: Value) -> Value {
    let mut p = params;
    p["threadId"] = json!(thread);
    json!({"out": {"method": method, "params": p}})
}

/// Picture 35: Codex 0.142 names its sub-agent with a `thread/started` whose `parentThreadId` is the lead's, and a
/// `subAgentActivity` item; no `spawnAgent` call. The card shows, with its steps and what it said; the lead's words
/// after it go on below it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn codex_sub_agents_named_by_activity_show_in_the_card() {
    let (s, h) = setup(&["codex"]).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let run = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}},
        {"expect": "\"method\":\"initialized\""},
        {"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}},
        {"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}},
        note("thr_1", "item/agentMessage/delta", json!({"itemId": "m1", "delta": "I'll ask a subagent to say \u{201c}h i.\u{201d}"})),
        note("thr_1", "item/completed", json!({"item": {"type": "agentMessage", "id": "m1", "text": "I'll ask a subagent to say \u{201c}h i.\u{201d}"}})),
        {"out": {"method": "thread/started", "params": {"thread": {"id": "thr_kid", "parentThreadId": "thr_1", "agentNickname": "Hopper", "preview": "Say h i"}}}},
        note("thr_1", "item/started", json!({"item": {"type": "subAgentActivity", "id": "sa1", "kind": "started", "agentThreadId": "thr_kid", "agentPath": "/root/hopper"}})),
        note("thr_1", "item/completed", json!({"item": {"type": "subAgentActivity", "id": "sa1", "kind": "started", "agentThreadId": "thr_kid", "agentPath": "/root/hopper"}})),
        note("thr_1", "item/started", json!({"item": {"type": "collabAgentToolCall", "id": "w1", "tool": "wait", "receiverThreadIds": ["thr_kid"], "agentsStates": {}}})),
        note("thr_kid", "turn/started", json!({"turn": {"id": "turn_k"}})),
        note("thr_kid", "item/completed", json!({"item": {"type": "commandExecution", "id": "x1", "command": "echo h i", "status": "completed", "exitCode": 0, "aggregatedOutput": "h i"}})),
        note("thr_kid", "item/completed", json!({"item": {"type": "agentMessage", "id": "x2", "text": "h i"}})),
        note("thr_kid", "turn/completed", json!({"turn": {"id": "turn_k", "status": "completed"}})),
        note("thr_1", "item/completed", json!({"item": {"type": "collabAgentToolCall", "id": "w1", "tool": "wait", "receiverThreadIds": ["thr_kid"], "agentsStates": {"thr_kid": {"status": "completed", "message": "h i"}}}})),
        note("thr_1", "item/agentMessage/delta", json!({"itemId": "m2", "delta": "The subagent said \u{201c}h i.\u{201d}"})),
        note("thr_1", "turn/completed", json!({"turn": {"id": "turn_1", "status": "completed"}})),
        {"waitEof": true}
    ]);
    s.script("codex", json!({"version": "codex-cli 0.142.0", "runs": [run]}));
    let tid = c.create_thread(thread("codex", "can you run a subagent to say h i")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    let es = c.open_thread(&tid).await.unwrap().entries;
    let a = agents(&es);
    assert_eq!(a.len(), 2, "two parts: {a:#?}");
    let kid = a[0].steps.iter().find(|s| s.kind == StepKind::Agent).expect("a sub-agent card");
    assert_eq!(kid.title.as_deref(), Some("Hopper"));
    assert_eq!(kid.detail.as_deref(), Some("Say h i"));
    assert_eq!((kid.state, kid.answer.as_deref()), (StepState::Ok, Some("h i")));
    let ran = a[0].steps.iter().find(|s| s.kind == StepKind::Run).expect("its step");
    assert_eq!((ran.parent.as_ref(), ran.command.as_deref()), (Some(&kid.id), Some("echo h i")));
    assert!(a[0].text.contains("I'll ask a subagent"));
    assert!(a[1].text.contains("The subagent said"), "{:?}", a[1].text);
    assert!(a.iter().all(|e| e.steps.iter().filter(|s| s.kind == StepKind::Agent).count() <= 1));
}
