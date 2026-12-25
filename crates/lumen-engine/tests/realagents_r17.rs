//! r17-realagents: the drivers against stand-ins built from the real run on Sam's PC (`realrun/r17` events, quoted in
//! `docs/reports/R17-REALAGENTS.md`). No real agent is ever started.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn note(method: &str, params: Value) -> Value {
    let mut p = params;
    p["threadId"] = json!("thr_1");
    p["turnId"] = json!("turn_1");
    json!({"out": {"method": method, "params": p}})
}
fn codex_run(mut middle: Vec<Value>) -> Value {
    let mut steps = vec![
        json!({"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}}),
        json!({"expect": "\"method\":\"initialized\""}),
        json!({"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}}),
        json!({"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}}),
    ];
    steps.append(&mut middle);
    steps.push(note("turn/completed", json!({"turn": {"id": "turn_1", "status": "completed"}})));
    steps.push(json!({"waitEof": true}));
    Value::Array(steps)
}
fn codex(access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(None, access, text);
    p.agent_id = "codex".into();
    p
}
/// Her first request or question in a thread just made: one asked before the thread was opened is in what opening it
/// gives, as an app sees it; otherwise the next one asked.
async fn first_pending(c: &lumen_client::Client, ev: &mut Events, tid: &str) -> Pending {
    match c.open_thread(tid).await.unwrap().pending.into_iter().next() {
        Some(p) => p,
        None => ev.until_pending(tid).await,
    }
}

fn replies(s: &StandIn, name: &str) -> Vec<Value> {
    s.stdin(name).into_iter().filter(|m| m.get("method").is_none()).collect()
}

/// X3 and AC1: at Auto-edit Codex (`untrusted`) asked before writing a new file in the project, `visuals\gallery-fox.svg`;
/// at Plan a change is never made. Neither reaches her: the engine answers.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn codex_edits_are_answered_by_the_level_itself() {
    let tmp = TempDir::new("codex-edits");
    let s = StandIn::new(tmp.path(), &["codex"]);
    let write = |id: &str, path: &str| {
        vec![
            note("item/started", json!({"item": {"id": "p1", "type": "fileChange", "changes": [{"path": path, "kind": {"type": "add"}, "diff": "<svg/>\n"}]}})),
            json!({"out": {"id": id, "method": "item/fileChange/requestApproval", "params": {"itemId": "p1", "threadId": "thr_1", "turnId": "turn_1"}}}),
            json!({"expect": id}),
            note("item/completed", json!({"item": {"id": "p1", "type": "fileChange", "status": "completed", "changes": [{"path": path, "kind": {"type": "add"}, "diff": "<svg/>\n"}]}})),
        ]
    };
    let mut outside = write("w-out", "C:\\Users\\amber\\.gitconfig");
    let in_edit = codex_run(write("w-in", "visuals\\gallery-fox.svg").into_iter().chain(outside.drain(..)).collect());
    let at_plan = codex_run(write("w-plan", "visuals\\gallery-fox.svg"));
    s.script("codex", json!({"version": "codex-cli 0.172.0", "runs": [in_edit, at_plan]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let tid = c.create_thread(codex(Access::AcceptEdits, "draw a fox")).await.unwrap();
    // Only the change outside the project reaches her.
    let Pending::Request(r) = first_pending(&c, &mut ev, &tid).await else { panic!("a request") };
    assert_eq!(r.tool, RequestTool::Write);
    assert!(r.path.as_deref().unwrap_or("").contains(".gitconfig"), "{:?}", r.path);
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Deny), ..Default::default() }).await.unwrap();
    ev.until_idle(&tid).await;
    let got = replies(&s, "codex");
    assert_eq!(got.iter().find(|m| m["id"] == "w-in").unwrap()["result"], json!({"decision": "accept"}));
    assert_eq!(got.iter().find(|m| m["id"] == "w-out").unwrap()["result"], json!({"decision": "decline"}));

    c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), access: Some(Access::Plan), ..Default::default() })
        .await
        .unwrap();
    ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.access == Access::Plan)).await;
    c.send(&tid, "draw it again").await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert!(!evs.iter().any(|e| matches!(e, Event::Pending(_))), "Plan never asks her to allow an edit");
    let got = replies(&s, "codex");
    assert_eq!(got.iter().find(|m| m["id"] == "w-plan").unwrap()["result"], json!({"decision": "decline"}));
}

/// X1: under `untrusted` Codex asks before an MCP tool its server does not mark read-only, and took this engine's
/// "Not supported" as "user rejected MCP tool call" (257 ms). Lumen's own are allowed (the engine judges each call);
/// her own server's call is her request, named by server and tool.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn codex_mcp_approvals_allow_lumen_and_ask_her_for_her_servers() {
    let tmp = TempDir::new("codex-mcp");
    let s = StandIn::new(tmp.path(), &["codex"]);
    let one = codex_run(vec![
        note("item/started", json!({"item": {"id": "exec-1", "type": "mcpToolCall", "server": "lumen", "tool": "ask_user", "status": "inProgress", "arguments": {"header": "Weekend", "question": "Where would you most like to spend a weekend?"}}})),
        json!({"out": {"id": 51, "method": "mcpServer/elicitation/request", "params": {"threadId": "thr_1", "turnId": "turn_1", "serverName": "lumen", "message": "Allow the lumen MCP server to run tool \"ask_user\"?", "requestedSchema": {"type": "object", "properties": {}}}}}),
        json!({"expect": "\"id\":51"}),
        note("item/completed", json!({"item": {"id": "exec-1", "type": "mcpToolCall", "server": "lumen", "tool": "ask_user", "status": "completed"}})),
        json!({"out": {"id": 52, "method": "mcpServer/elicitation/request", "params": {"threadId": "thr_1", "turnId": "turn_1", "serverName": "echo", "request": {"message": "Allow the echo MCP server to run tool \"echo\"?", "_meta": {"tool_name": "echo"}}}}}),
        json!({"expect": "\"id\":52"}),
        json!({"out": {"id": 53, "method": "mcpServer/elicitation/request", "params": {"threadId": "thr_1", "turnId": "turn_1", "serverName": "echo", "message": "Allow the echo MCP server to run tool \"shout\"?"}}}),
        json!({"expect": "\"id\":53"}),
    ]);
    s.script("codex", json!({"version": "codex-cli 0.172.0", "runs": [one]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let tid = c.create_thread(codex(Access::AcceptEdits, "ask me")).await.unwrap();
    let Pending::Request(r) = first_pending(&c, &mut ev, &tid).await else { panic!("a request") };
    assert_eq!((r.tool, r.title.as_deref()), (RequestTool::Other, Some("mcp__echo__echo")));
    assert_eq!(r.reason.as_deref(), Some("Allow the echo MCP server to run tool \"echo\"?"));
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a second request") };
    assert_eq!(r.title.as_deref(), Some("echo"));
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Deny), ..Default::default() }).await.unwrap();
    ev.until_idle(&tid).await;
    let got = replies(&s, "codex");
    assert_eq!(got.iter().find(|m| m["id"] == 51).unwrap()["result"], json!({"action": "accept", "content": {}}));
    assert_eq!(got.iter().find(|m| m["id"] == 52).unwrap()["result"], json!({"action": "accept", "content": {}}));
    assert_eq!(got.iter().find(|m| m["id"] == 53).unwrap()["result"], json!({"action": "decline"}));
}

/// A1: over ACP Antigravity 1.5.21 called its own question tool as `Run ask_question` with nothing in it Lumen could
/// read, then wrote the question as words and ended its turn. That question is her card at the turn's end.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn antigravitys_own_question_over_acp_is_her_card() {
    let tmp = TempDir::new("agy-ask");
    let s = StandIn::new(tmp.path(), &["agy"]);
    let update = |u: Value| json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "agy-1", "update": u}}});
    let run = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"protocolVersion": 1, "agentCapabilities": {"loadSession": true}, "authMethods": []}},
        {"expect": "\"method\":\"session/new\"", "reply": {
            "sessionId": "agy-1",
            "modes": {"currentModeId": "accept-edits", "availableModes": [{"id": "plan"}, {"id": "accept-edits"}, {"id": "auto"}]},
            "configOptions": [{"id": "model", "category": "model", "currentValue": "gemini-4-carbon", "options": [
                {"value": "gemini-4-carbon", "name": "Gemini 4 Carbon"}, {"value": "gemini-4-flash", "name": "Gemini 4 Flash"}]}]}},
        {"expect": "\"method\":\"session/prompt\""},
        update(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "The user requests a specific interaction using an internal questioning mechanism."}})),
        update(json!({"sessionUpdate": "tool_call", "toolCallId": "call_2166737053031482719", "title": "Run ask_question", "kind": "other", "status": "pending"})),
        update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "\nWhich kind of tea do you like best?\n- [1] (Recommended) Green tea\n- [2] Black tea\n- [3] Herbal tea\n"}})),
        {"out": {"jsonrpc": "2.0", "id": 5, "result": {"stopReason": "end_turn"}}},
        {"waitEof": true}
    ]);
    s.script("agy", json!({"version": "agy 1.5.21", "runs": [run]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("antigravity").await;
    let mut p = create(None, Access::AcceptEdits, "Use your own built-in question tool to ask me a question with three choices.");
    p.agent_id = "antigravity".into();
    p.model = Some("gemini-4-flash".into());
    let tid = c.create_thread(p).await.unwrap();
    let Pending::Question(q) = first_pending(&c, &mut ev, &tid).await else { panic!("her question") };
    assert_eq!(q.text, "Which kind of tea do you like best?");
    assert_eq!(
        q.choices.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(),
        vec!["Green tea", "Black tea", "Herbal tea"]
    );
    let evs = ev.until_idle(&tid).await;
    let entry = last_agent_entry(&evs).unwrap();
    let ask = entry.steps.iter().find(|s| s.title.as_deref() == Some("Run ask_question")).expect("its step");
    assert_eq!(ask.state, StepState::Ok, "its step ends with the turn");
}

/// A2: Antigravity at Auto-edit asked her to allow each of Lumen's own tools (`Run mcp_lumen_ask_user`); they are
/// Lumen's, judged at the call, so they are allowed. Another server's tool still reaches her.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn antigravity_runs_lumens_own_tools_without_asking_her() {
    let tmp = TempDir::new("agy-lumen-tools");
    let s = StandIn::new(tmp.path(), &["agy"]);
    let perm = |id: &str, title: &str| {
        json!({"out": {"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {"sessionId": "agy-1",
            "toolCall": {"toolCallId": format!("call-{id}"), "title": title, "kind": "other"},
            "options": [{"optionId": "allow", "name": "Allow", "kind": "allow_once"}, {"optionId": "reject", "name": "Reject", "kind": "reject_once"}]}}})
    };
    let run = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"protocolVersion": 1, "agentCapabilities": {"loadSession": true}, "authMethods": []}},
        {"expect": "\"method\":\"session/new\"", "reply": {"sessionId": "agy-1",
            "modes": {"currentModeId": "accept-edits", "availableModes": [{"id": "plan"}, {"id": "accept-edits"}, {"id": "auto"}]}}},
        {"expect": "\"method\":\"session/prompt\""},
        perm("p1", "Run mcp_lumen_theme"),
        {"expect": "\"id\":\"p1\""},
        perm("p2", "Run mcp_echo_echo"),
        {"expect": "\"id\":\"p2\""},
        {"out": {"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}},
        {"waitEof": true}
    ]);
    s.script("agy", json!({"version": "agy 1.5.21", "runs": [run]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("antigravity").await;
    let mut p = create(None, Access::AcceptEdits, "make a theme");
    p.agent_id = "antigravity".into();
    let tid = c.create_thread(p).await.unwrap();
    let Pending::Request(r) = first_pending(&c, &mut ev, &tid).await else { panic!("her request") };
    assert_eq!(r.title.as_deref(), Some("Run mcp_echo_echo"), "only her server's tool asks");
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    ev.until_idle(&tid).await;
    let got = replies(&s, "agy");
    assert_eq!(got.iter().find(|m| m["id"] == "p1").unwrap()["result"]["outcome"]["optionId"], "allow");
    assert_eq!(got.iter().find(|m| m["id"] == "p2").unwrap()["result"]["outcome"]["optionId"], "allow");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn antigravity_honors_live_full_access_for_subsequent_permissions() {
    let tmp = TempDir::new("agy-live-full");
    let s = StandIn::new(tmp.path(), &["agy"]);
    let perm = |id: &str, title: &str| {
        json!({"out": {"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {"sessionId": "agy-1",
            "toolCall": {"toolCallId": format!("call-{id}"), "title": title, "kind": "other"},
            "options": [{"optionId": "allow", "name": "Allow", "kind": "allow_once"}, {"optionId": "reject", "name": "Reject", "kind": "reject_once"}]}}})
    };
    let run = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"protocolVersion": 1, "agentCapabilities": {"loadSession": true}, "authMethods": []}},
        {"expect": "\"method\":\"session/new\"", "reply": {"sessionId": "agy-1",
            "modes": {"currentModeId": "accept-edits", "availableModes": [{"id": "plan"}, {"id": "accept-edits"}, {"id": "auto"}]}}},
        {"expect": "\"method\":\"session/prompt\""},
        perm("p1", "Run first tool"),
        {"expect": "\"id\":\"p1\""},
        perm("p2", "Run second tool"),
        {"expect": "\"id\":\"p2\""},
        {"out": {"jsonrpc": "2.0", "id": 4, "result": {"stopReason": "end_turn"}}},
        {"waitEof": true}
    ]);
    s.script("agy", json!({"version": "agy 1.5.21", "runs": [run]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("antigravity").await;
    let mut p = create(None, Access::AcceptEdits, "make a theme");
    p.agent_id = "antigravity".into();
    let tid = c.create_thread(p).await.unwrap();
    let Pending::Request(r) = first_pending(&c, &mut ev, &tid).await else { panic!("her request") };
    assert_eq!(r.title.as_deref(), Some("Run first tool"));
    c.call::<ThreadUpdate>(ThreadUpdateParams {
        id: tid.clone(), access: Some(Access::FullAccess), ..Default::default()
    }).await.unwrap();
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    ev.until_idle(&tid).await;
    let got = replies(&s, "agy");
    assert_eq!(got.iter().find(|m| m["id"] == "p1").unwrap()["result"]["outcome"]["optionId"], "allow");
    assert_eq!(got.iter().find(|m| m["id"] == "p2").unwrap()["result"]["outcome"]["optionId"], "allow");
}
