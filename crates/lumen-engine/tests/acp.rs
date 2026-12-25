//! The ACP driver against a stand-in that plays an Agent Client Protocol agent. No real agent is
//! ever started.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn update(u: Value) -> Value {
    json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "acp_1", "update": u}}})
}
fn handshake(modes: &[&str]) -> Vec<Value> {
    let modes: Vec<Value> = modes.iter().map(|m| json!({"id": m})).collect();
    vec![
        json!({"expect": "\"method\":\"initialize\"", "reply": {"agentCapabilities": {"loadSession": true}, "authMethods": []}}),
        json!({"expect": "\"method\":\"session/", "reply": {"sessionId": "acp_1", "modes": {"currentModeId": "default", "availableModes": modes}}}),
    ]
}
fn prompt_reply(stop: &str) -> Value {
    json!({"expect": "\"method\":\"session/prompt\"", "reply": {"stopReason": stop}})
}

async fn setup() -> (StandIn, Harness) {
    let tmp = TempDir::new("acp");
    let standin = StandIn::new(tmp.path(), &["myagent"]);
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let cmd = standin.dir.join("myagent");
    std::fs::write(
        home.join("acp-agents.json"),
        json!([
            {"id": "test", "name": "Test Agent", "command": cmd.to_string_lossy(), "arguments": ["--acp"], "environment": {"LUMEN_TEST_TOKEN": "t1"}},
            {"id": "missing", "command": "no-such-agent-anywhere"},
            {"id": "bad id!", "command": "x"}
        ])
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
async fn modes_per_level_a_reply_and_permissions() {
    let (s, h) = setup().await;
    let (c, snap, mut ev) = h.client_for("acp:test").await;
    let a = snap.agents.iter().find(|a| a.id == "acp:test").unwrap();
    assert_eq!(a.name, "Test Agent");
    assert_eq!(a.access.full_access, AccessKind::Unasked);
    assert_eq!(a.access.plan, AccessKind::Unknown);
    assert!(!snap.agents.iter().find(|a| a.id == "acp:missing").unwrap().installed);
    assert!(!snap.agents.iter().any(|a| a.id.contains("bad")));

    let mut first = handshake(&["default", "plan"]);
    first.extend([
        update(json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "Thinking"}})),
        update(json!({"sessionUpdate": "plan", "entries": [{"content": "Step one", "status": "in_progress", "priority": "high"}, {"content": "Two", "status": "pending"}]})),
        update(json!({"sessionUpdate": "tool_call", "toolCallId": "t1", "title": "List files", "kind": "execute", "status": "pending", "rawInput": {"command": "ls"}})),
        update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "content": [{"type": "content", "content": {"type": "text", "text": "a.py\nb.py"}}]})),
        update(json!({"sessionUpdate": "tool_call", "toolCallId": "t2", "title": "Edit", "kind": "edit", "locations": [{"path": "a.py"}], "content": [{"type": "diff", "path": "a.py", "oldText": "a", "newText": "b\nc"}], "status": "completed"})),
        json!({"out": {"jsonrpc": "2.0", "id": 77, "method": "session/request_permission", "params": {"sessionId": "acp_1", "toolCall": {"toolCallId": "t3", "title": "rm -rf", "kind": "execute", "rawInput": {"command": "rm -rf build"}}, "options": [{"optionId": "yes", "kind": "allow_once"}, {"optionId": "always", "kind": "allow_always"}, {"optionId": "no", "kind": "reject_once"}]}}}),
        json!({"expect": "\"id\":77"}),
        json!({"out": {"jsonrpc": "2.0", "id": 78, "method": "fs/read_text_file", "params": {}}}),
        json!({"expect": "\"id\":78"}),
        update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Hello "}})),
        update(json!({"sessionUpdate": "agent_message_chunk", "content": {"text": "world."}})),
        prompt_reply("end_turn"),
        json!({"waitEof": true}),
    ]);
    let mut full = handshake(&["default", "yolo"]);
    full.extend([
        json!({"out": {"jsonrpc": "2.0", "id": 5, "method": "session/request_permission", "params": {"toolCall": {"toolCallId": "t9", "kind": "execute", "rawInput": {"command": "make"}}, "options": [{"optionId": "always", "kind": "allow_always"}, {"optionId": "once", "kind": "allow_once"}]}}}),
        json!({"expect": "\"id\":5"}),
        prompt_reply("end_turn"),
        json!({"waitEof": true}),
    ]);
    s.script("myagent", json!({"runs": [first, full]}));

    let tid = c.create_thread(acp(Access::Plan, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    assert_eq!((r.tool, r.command.as_deref()), (RequestTool::Run, Some("rm -rf build")));
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert_eq!(a.text, "Hello world.");
    let kinds: Vec<StepKind> = a.steps.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, vec![StepKind::Think, StepKind::Run, StepKind::Edit]);
    assert_eq!(a.steps[0].detail.as_deref(), Some("Thinking"));
    // Round 17 (lane compose): a thought keeps its whole thinking for "Thought it through" to open to.
    assert_eq!(a.steps[0].answer.as_deref(), Some("Thinking"));
    assert_eq!((a.steps[1].command.as_deref(), a.steps[1].output.clone().unwrap().len()), (Some("ls"), 2));
    assert_eq!((a.steps[2].path.as_deref(), a.steps[2].add, a.steps[2].del), (Some("a.py"), Some(2), Some(1)));
    assert_eq!(a.plan.unwrap()[0], PlanRow { text: "Step one".into(), state: PlanState::Doing });

    let sent = s.stdin("myagent");
    let methods: Vec<&str> = sent.iter().filter_map(|m| m["method"].as_str()).collect();
    assert_eq!(methods, vec!["initialize", "session/new", "session/set_mode", "session/prompt"]);
    assert_eq!(sent[0]["params"]["protocolVersion"], 1);
    assert_eq!(sent[0]["params"]["clientCapabilities"]["terminal"], false);
    assert_eq!(sent[2]["params"], json!({"sessionId": "acp_1", "modeId": "plan"}));
    // Round 15, lane visuals: a new session begins with what Lumen draws.
    assert_eq!(sent[3]["params"]["prompt"], json!([{"type": "text", "text": format!("{}\n\nhello", lumen_engine::visuals::VISUALS)}]));
    let allow = sent.iter().find(|m| m["id"] == 77).unwrap();
    assert_eq!(allow["result"], json!({"outcome": {"outcome": "selected", "optionId": "yes"}}));
    assert_eq!(sent.iter().find(|m| m["id"] == 78).unwrap()["error"]["code"], -32601);
    let start = s.log("myagent").into_iter().find(|e| e["start"] == 0).unwrap();
    assert_eq!(start["argv"], json!(["--acp"]));
    assert_eq!(start["env"]["LUMEN_TEST_TOKEN"], "t1");

    // Full access: the mode it lists, the session loaded, a permission chosen without asking.
    c.call::<ThreadUpdate>(ThreadUpdateParams {
        id: tid.clone(),
        access: Some(Access::FullAccess),
        ..Default::default()
    })
    .await
    .unwrap();
    ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.access == Access::FullAccess)).await;
    c.send(&tid, "go").await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert!(!evs.iter().any(|e| matches!(e, Event::Pending(_))));
    let sent = s.stdin("myagent");
    let load = sent.iter().find(|m| m["method"] == "session/load").expect("the session is loaded");
    assert_eq!(load["params"]["sessionId"], "acp_1");
    assert_eq!(sent.iter().rfind(|m| m["method"] == "session/set_mode").unwrap()["params"]["modeId"], "yolo");
    assert_eq!(sent.iter().find(|m| m["id"] == 5).unwrap()["result"]["outcome"]["optionId"], "once");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_reasons_denial_sign_in_and_stop() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("acp:test").await;
    let mut refusal = handshake(&[]);
    refusal.extend([prompt_reply("refusal"), json!({"waitEof": true})]);
    let mut deny = handshake(&[]);
    deny.extend([
        json!({"out": {"jsonrpc": "2.0", "id": 9, "method": "session/request_permission", "params": {"toolCall": {"toolCallId": "t1", "kind": "edit", "locations": [{"path": "x.txt"}]}, "options": [{"optionId": "ok", "kind": "allow_once"}, {"optionId": "never", "kind": "reject_always"}]}}}),
        json!({"expect": "\"id\":9"}),
        prompt_reply("end_turn"),
        json!({"waitEof": true}),
    ]);
    let auth = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"agentCapabilities": {}, "authMethods": []}},
        {"expect": "session/new"},
        {"out": {"jsonrpc": "2.0", "id": 2, "error": {"code": -32000, "message": "Authentication required"}}},
        {"waitEof": true}
    ]);
    let mut slow = handshake(&[]);
    slow.extend([
        update(json!({"sessionUpdate": "agent_message_chunk", "content": {"text": "Working"}})),
        json!({"expect": "session/cancel"}),
        json!({"sleep": 30000}),
    ]);
    s.script("myagent", json!({"runs": [refusal, deny, auth, slow]}));

    let tid = c.create_thread(acp(Access::Auto, "hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().failure.unwrap().message, "Test Agent declined to continue");

    c.send(&tid, "edit").await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!() };
    assert_eq!((r.tool, r.path.as_deref()), (RequestTool::Edit, Some("x.txt")));
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Deny), ..Default::default() }).await.unwrap();
    ev.until_idle(&tid).await;
    let deny = s.stdin("myagent").into_iter().find(|m| m["id"] == 9).unwrap();
    assert_eq!(deny["result"]["outcome"], json!({"outcome": "selected", "optionId": "never"}));

    c.send(&tid, "sign in").await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().failure.unwrap().message, "Test Agent needs you to sign in");
    let (_c2, snap, _e2) = h.client().await;
    assert_eq!(snap.agents.iter().find(|a| a.id == "acp:test").unwrap().problem, Some(AgentProblem::NotSignedIn));

    c.send(&tid, "slow").await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("Working"))).await;
    c.stop(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Stopped);
    let t0 = std::time::Instant::now();
    while !s.stdin("myagent").iter().any(|m| m["method"] == "session/cancel") {
        assert!(t0.elapsed() < std::time::Duration::from_secs(5), "no session/cancel");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

/// A custom ACP agent may only publish models in its live session. No separate probe should be required.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn custom_catalogue_reaches_clients_survives_restart_and_drives_selection() {
    let (s, mut h) = setup().await;
    let (c, snap, mut ev) = h.client_for("acp:test").await;
    assert!(snap.agents.iter().find(|a| a.id == "acp:test").unwrap().models.is_empty());
    let mut models: Vec<_> =
        (0..26).map(|n| json!({"modelId":format!("wb-{n}"),"name":format!("Choice {n}")})).collect();
    models.extend([json!({"modelId":"wb-8"}), json!({"modelId":""}), json!({"name":"bad"})]);
    let mut first = handshake(&[]);
    first[1]["reply"]["models"] = json!({"availableModels":models,"currentModelId":"wb-3"});
    first[1]["reply"]["configOptions"] =
        json!([{"id":"reason","category":"thought_level","options":[{"value":"low"},{"value":"high"}]}]);
    let mut select = first.clone();
    first.extend([prompt_reply("end_turn"), json!({"waitEof":true})]);
    select.extend([
        json!({"expect":"session/set_model","reply":{"configOptions":[{"id":"new-level","category":"thought_level","options":[{"value":"high"}]}]}}),
        json!({"expect":"session/set_config_option","reply":{}}),
        prompt_reply("end_turn"),json!({"waitEof":true}),
    ]);
    let mut loaded = handshake(&[]);
    loaded.extend([prompt_reply("end_turn"), json!({"waitEof":true})]);
    s.script("myagent", json!({"runs":[first,loaded,select]}));
    let tid = c.create_thread(acp(Access::Auto, "discover")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let events = ev.until_idle(&tid).await;
    let agent = events
        .iter()
        .find_map(|e| match e {
            Event::Agents(x) => x.agents.iter().find(|a| a.id == "acp:test" && !a.models.is_empty()),
            _ => None,
        })
        .expect("live agent catalogue event");
    assert_eq!(agent.models.len(), 26);
    assert_eq!(agent.models[8].name, "Choice 8");
    assert_eq!(agent.default_model.as_deref(), Some("wb-3"));
    assert_eq!(agent.efforts.as_ref().unwrap(), &["low", "high"]);
    assert!(agent.can.contains(&AgentAbility::Effort));
    // Exercise the actual list_agents tool, not only the Sync snapshot.
    let tools = c.create_thread(create(None, Access::FullAccess, "tools-address")).await.unwrap();
    c.open_thread(&tools).await.unwrap();
    let address =
        ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tools && t.append.contains("/mcp/"))).await;
    let Some(Event::EntryText(t)) = address.last() else { unreachable!() };
    let url = t.append.split('<').nth(1).unwrap().split('>').next().unwrap();
    let call = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_agents","arguments":{"agentId":"acp:test"}}});
    let reply = lumen_engine::tools::mcp_post(url, &call).await.unwrap();
    let text = reply["result"]["content"][0]["text"].as_str().unwrap();
    let list: Value = serde_json::from_str(text.split_once('\n').unwrap().1).unwrap();
    assert_eq!(list[0]["models"].as_array().unwrap().len(), 26);
    assert_eq!(list[0]["models"][25]["efforts"], json!(["low", "high"]));
    assert!(list[0].get("modelsNote").is_none());
    c.stop(&tools).await.unwrap();
    c.send(&tid, "resume").await.unwrap();
    ev.until_run_ends(&tid).await;
    assert!(s.stdin("myagent").iter().any(|m| m["method"] == "session/load"));
    let agents = c.call::<Sync>(Empty {}).await.unwrap().agents;
    assert_eq!(agents.iter().find(|a| a.id == "acp:test").unwrap().models, agent.models);
    assert!(agents.iter().find(|a| a.id == "acp:missing").unwrap().models.is_empty());
    drop(c);
    h.shutdown().await;
    let mut h = Harness::with_agents(&s, h.tmp).await;
    let (c, snap, mut ev) = h.client_for("acp:test").await;
    assert_eq!(snap.agents.iter().find(|a| a.id == "acp:test").unwrap().models, agent.models);
    let mut p = acp(Access::Auto, "select");
    p.model = Some("wb-25".into());
    p.effort = Some("high".into());
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    assert_eq!(last_agent_entry(&ev.until_idle(&tid).await).unwrap().state, AgentEntryState::Done);
    let sent = s.stdin("myagent");
    let selected = sent.iter().find(|m| m["method"] == "session/set_model").unwrap();
    assert_eq!(selected["params"], json!({"sessionId":"acp_1","modelId":"wb-25"}));
    let effort = sent.iter().find(|m| m["method"] == "session/set_config_option").unwrap();
    assert_eq!(effort["params"], json!({"sessionId":"acp_1","configId":"new-level","value":"high"}));
    drop(c);
    h.shutdown().await;
    std::fs::write(
        h.home().join("acp-agents.json"),
        json!([{"id":"test","command":"myagent","arguments":["--different"]}]).to_string(),
    )
    .unwrap();
    let h = Harness::with_agents(&s, h.tmp).await;
    let (_, snap, _) = h.client_for("acp:test").await;
    assert!(snap.agents.iter().find(|a| a.id == "acp:test").unwrap().models.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn grouped_selector_uses_exact_id_and_rejection_never_sends_the_prompt() {
    let (s, h) = setup().await;
    let (c, _, mut ev) = h.client_for("acp:test").await;
    let mut run = handshake(&[]);
    run[1]["reply"]["models"] = json!({"availableModels":[]});
    run[1]["reply"]["configOptions"] = json!([{"category":"model","id":"engine","currentValue":"basic","options":[
        {"value":"basic","name":"pro"},
        {"group":"other","options":[{"value":"pro","name":"Pro Plus"}]}
    ]}]);
    run.extend([
        json!({"expect":"session/set_config_option"}),
        json!({"out":{"jsonrpc":"2.0","id":3,"error":{"code":-32602,"message":"Model unavailable"}}}),
        json!({"waitEof":true}),
    ]);
    s.script("myagent", json!({"runs":[run]}));
    let mut p = acp(Access::Auto, "select");
    p.model = Some("pro".into());
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert!(a.failure.unwrap().message.contains("Model unavailable"));
    let sent = s.stdin("myagent");
    assert_eq!(sent[2]["params"], json!({"sessionId":"acp_1","configId":"engine","value":"pro"}));
    assert!(!sent.iter().any(|m| m["method"] == "session/prompt"));
}
