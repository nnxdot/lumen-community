//! Round 17, lane agy (picture 40): Antigravity gets Lumen's tools and her servers through `agy acp` (`mcpServers` in
//! `session/new`), where its `agy` has it, and a theme file an agent writes straight into the themes folder is checked
//! and offered with no restart. Against `lumen-standin` playing `agy acp`'s Agent Client Protocol; no real `agy` is ever
//! started, and her servers are never reached.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn update(u: Value) -> Value {
    json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "agy-1", "update": u}}})
}

/// `agy acp`'s answers as the third-party adapters and its issue tracker describe them: no `mcpCapabilities.http` in
/// `initialize` (antigravity-cli issue 1604), its modes, and its models as a `model` config option.
fn session_reply() -> Value {
    json!({
        "sessionId": "agy-1",
        "modes": {"currentModeId": "accept-edits", "availableModes": [{"id": "plan"}, {"id": "accept-edits"}, {"id": "auto"}]},
        "configOptions": [{"id": "model", "category": "model", "currentValue": "gemini-3-pro", "options": [
            {"value": "gemini-3-pro", "name": "Gemini 3 Pro"},
            {"value": "claude-opus-5-5-high", "name": "Claude Opus 5.5 (High)"}
        ]}]
    })
}

fn init() -> Value {
    json!({"expect": "\"method\":\"initialize\"", "reply": {"protocolVersion": 1, "agentCapabilities": {"loadSession": true}, "authMethods": []}})
}

fn agy_thread(access: Access, model: Option<&str>, text: &str) -> ThreadCreateParams {
    let mut p = create(None, access, text);
    p.agent_id = "antigravity".into();
    p.model = model.map(str::to_string);
    p
}

async fn her_servers(c: &lumen_client::Client) {
    let local: McpServerPut = serde_json::from_value(
        json!({"name": "docs", "transport": "stdio", "command": "npx", "args": ["-y", "docs-server"]}),
    )
    .unwrap();
    c.call::<McpPut>(local).await.unwrap();
    let web: McpServerPut =
        serde_json::from_value(json!({"name": "web", "transport": "http", "url": "https://web.example/mcp"})).unwrap();
    c.call::<McpPut>(web).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn antigravity_over_acp_gets_lumens_tools_her_servers_its_model_and_her_question() {
    // r17-terms: Lumen's tools through the stdio bridge (this build's own engine program) where `agy` takes no MCP by
    // address.
    lumen_engine::tools::hand::set_bridge(std::path::PathBuf::from(env!("CARGO_BIN_EXE_lumen-engine")));
    let tmp = TempDir::new("agy-r17");
    let s = StandIn::new(tmp.path(), &["agy"]);
    let run = json!([
        init(),
        {"expect": "\"method\":\"session/new\"", "reply": session_reply()},
        {"expect": "\"method\":\"session/prompt\""},
        // Its own question tool, as a tool call: a card for her (r17-ask's way, kept on this route).
        update(json!({"sessionUpdate": "tool_call", "toolCallId": "q1", "title": "ask_user", "kind": "other", "status": "pending",
            "rawInput": {"questions": [{"question": "Which colour?", "options": [{"label": "Red"}, {"label": "Blue"}]}]}})),
        update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "q1", "status": "completed"})),
        update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Made it."}})),
        {"out": {"jsonrpc": "2.0", "id": 5, "result": {"stopReason": "end_turn"}}},
        {"waitEof": true}
    ]);
    s.script("agy", json!({"version": "agy 1.6.0", "runs": [run]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, snap, mut ev) = h.client_for("antigravity").await;
    let a = snap.agents.iter().find(|a| a.id == "antigravity").unwrap();
    assert_eq!(a.version.as_deref(), Some("1.6.0"));
    // Over ACP its approvals reach her: no level says "Lumen can't tell". r20-lumiask: at Auto its own auto mode
    // decides what is safe to run unasked, and the note says so; no other level has one.
    assert_eq!(
        (a.access.plan, a.access.accept_edits, a.access.auto, a.access.full_access),
        (AccessKind::Asks, AccessKind::Asks, AccessKind::Reviewed, AccessKind::Unasked)
    );
    let notes = a.access_notes.clone().expect("Auto's note");
    assert_eq!(
        notes.auto.as_deref(),
        Some(
            "Antigravity's auto mode runs what it judges safe without asking; risky commands come to you. At Auto-edit it asks before each command."
        )
    );
    assert!(notes.plan.is_none() && notes.accept_edits.is_none() && notes.full_access.is_none());
    assert!(a.can.contains(&AgentAbility::Tools));
    her_servers(&c).await;

    let tid = c.create_thread(agy_thread(Access::AcceptEdits, Some("claude-opus-5-5-high"), "make a theme")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("her question") };
    assert_eq!(q.text, "Which colour?");
    assert_eq!(q.choices.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), vec!["Red", "Blue"]);
    let evs = ev.until_idle(&tid).await;
    let entry = last_agent_entry(&evs).unwrap();
    assert_eq!(entry.state, AgentEntryState::Done);
    assert_eq!(entry.text, "Made it.");

    assert_eq!(s.argv("agy", 0), vec!["acp".to_string()]);
    let sent = s.stdin("agy");
    let methods: Vec<&str> = sent.iter().filter_map(|m| m["method"].as_str()).collect();
    assert_eq!(
        methods,
        vec!["initialize", "session/new", "session/set_mode", "session/set_config_option", "session/prompt"],
        "{sent:#?}"
    );
    let new = &sent[1]["params"];
    let servers = new["mcpServers"].as_array().unwrap();
    // r17-terms: `initialize` said no `mcpCapabilities.http`, so nothing goes by address: Lumen's tools through the
    // stdio bridge (its address, with its token, in the bridge's environment only), her stdio server as it is, and
    // her HTTP server not at all.
    let lumen = servers.iter().find(|x| x["name"] == "lumen").expect("Lumen's tools");
    assert!(lumen.get("type").is_none(), "{lumen}");
    assert_eq!(lumen["command"], env!("CARGO_BIN_EXE_lumen-engine"));
    assert_eq!(lumen["args"], json!(["mcp-stdio"]));
    assert_eq!(lumen["env"][0]["name"], "LUMEN_NEXT_MCP_URL");
    assert!(lumen["env"][0]["value"].as_str().unwrap().starts_with("http://127.0.0.1:"), "{lumen}");
    assert!(servers.iter().any(|x| x["name"] == "docs" && x["command"] == "npx"), "{servers:?}");
    assert!(!servers.iter().any(|x| x["type"] == "http"), "{servers:?}");
    assert_eq!(sent[2]["params"]["modeId"], "accept-edits");
    assert_eq!(sent[3]["params"], json!({"sessionId": "agy-1", "configId": "model", "value": "claude-opus-5-5-high"}));
    // Nothing of hers or Lumen's on its command line.
    assert!(s.argv("agy", 0).iter().all(|a| !a.contains("127.0.0.1")));
}

/// r17-terms: an `agy` that says it takes MCP by address (`mcpCapabilities.http`) gets Lumen's tools and her HTTP
/// servers that way, beside her stdio ones. (Lumen no longer sends them to one that doesn't say so, so the old retry
/// without them is never needed for Antigravity.)
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agy_that_says_it_takes_http_gets_servers_by_address() {
    let tmp = TempDir::new("agy-r17-http");
    let s = StandIn::new(tmp.path(), &["agy"]);
    let run = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"protocolVersion": 1, "agentCapabilities": {"loadSession": true, "mcpCapabilities": {"http": true}}, "authMethods": []}},
        {"expect": "\"method\":\"session/new\"", "reply": {"sessionId": "agy-1"}},
        {"expect": "\"method\":\"session/prompt\""},
        update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "ok"}})),
        {"out": {"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}},
        {"waitEof": true}
    ]);
    s.script("agy", json!({"version": "1.5.9", "runs": [run]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("antigravity").await;
    her_servers(&c).await;
    let tid = c.create_thread(agy_thread(Access::FullAccess, None, "hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().text, "ok");
    let sent = s.stdin("agy");
    let news: Vec<&Value> = sent.iter().filter(|m| m["method"] == "session/new").collect();
    assert_eq!(news.len(), 1);
    let servers = news[0]["params"]["mcpServers"].as_array().unwrap();
    assert!(servers.iter().any(|x| x["name"] == "lumen" && x["type"] == "http"), "{servers:?}");
    assert!(servers.iter().any(|x| x["name"] == "web" && x["type"] == "http"), "{servers:?}");
    assert!(servers.iter().any(|x| x["name"] == "docs" && x["command"] == "npx"), "{servers:?}");
}

/// An `agy` older than `agy acp` runs as before: `agy -p`, its stream, its conversation.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_older_agy_keeps_its_print_mode() {
    let tmp = TempDir::new("agy-r17-old");
    let s = StandIn::new(tmp.path(), &["agy"]);
    let run = json!([{"out": {"event": "result", "result": {"status": "SUCCESS", "response": "old way"}}}]);
    s.script("agy", json!({"version": "agy 1.4.2", "runs": [run]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, snap, mut ev) = h.client_for("antigravity").await;
    let a = snap.agents.iter().find(|a| a.id == "antigravity").unwrap();
    assert!(a.access_notes.is_some() && !a.can.contains(&AgentAbility::Tools));
    let tid = c.create_thread(agy_thread(Access::Auto, None, "hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().text, "old way");
    let argv = s.argv("agy", 0);
    assert_eq!(argv[0], "-p");
    assert!(argv.iter().any(|a| a == "stream-json"));
}

fn theme_file(id: &str, name: &str, tx: Option<&str>) -> String {
    let mut t = base_theme().clone();
    t.id = id.into();
    t.name = name.into();
    t.by = ThemeBy::Agent;
    t.modes.light.clear();
    t.modes.dark.clear();
    t.modes.light.insert("acc".into(), "#7a3e8e".into());
    if let Some(tx) = tx {
        t.modes.light.insert("tx".into(), tx.into());
    }
    serde_json::to_string_pretty(&t).unwrap()
}

/// Picture 40: the agent wrote `bile-geocities.json` (and a `versions/` file of its own shape) into the themes folder
/// by hand. The engine takes it at the end of the turn and on the next list, checked as the tool checks, with no
/// restart; a file that fails the checks is left and said why; an edit by hand is a new version.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_theme_file_written_into_the_folder_is_checked_and_offered_without_a_restart() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let dir = h.home().join("themes");
    std::fs::create_dir_all(dir.join("versions")).unwrap();
    std::fs::write(dir.join("bile-geocities.json"), theme_file("bile-geocities", "Bile & GeoCities", None)).unwrap();
    // Its own guess at a versions file: not the engine's shape, replaced when the theme is kept.
    std::fs::write(dir.join("versions").join("bile-geocities.json"), "{\"version\": 1}").unwrap();
    // Unreadable text: refused, as the tool would.
    std::fs::write(dir.join("faint.json"), theme_file("faint", "Faint", Some("#f7f5f1"))).unwrap();
    std::fs::write(dir.join("notes.json"), "not a theme").unwrap();

    // The end of a turn takes it (a Demo agent's turn): its versions file is the engine's own soon after, before any
    // list is asked for.
    let tid = c.create_thread(create(None, Access::Plan, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let versions = dir.join("versions").join("bile-geocities.json");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    let kept: Vec<ThemeKept> = loop {
        if let Some(k) = std::fs::read_to_string(&versions).ok().and_then(|t| serde_json::from_str(&t).ok()) {
            break k;
        }
        assert!(std::time::Instant::now() < deadline, "the turn's end took it");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    };
    assert_eq!(kept.len(), 1);
    assert_eq!((kept[0].version, kept[0].saved_by), (1, ThemeBy::Agent));
    assert!(kept[0].note.as_deref().unwrap().contains("themes folder"));

    let l = c.call::<ThemeList>(Empty {}).await.unwrap();
    let ids: Vec<&str> = l.themes.iter().map(|k| k.theme.id.as_str()).collect();
    assert!(ids.contains(&"bile-geocities"), "{ids:?}");
    assert!(!ids.contains(&"faint") && !ids.contains(&"notes"), "{ids:?}");
    // Taken once: the same file again is no new version.
    let l2 = c.call::<ThemeList>(Empty {}).await.unwrap();
    assert_eq!(l2.themes.iter().find(|k| k.theme.id == "bile-geocities").unwrap().version, 1);
    // It can be put on like any other.
    c.call::<ThemeUse>(ThemeUseParams { id: "bile-geocities".into() }).await.unwrap();

    // Edited by hand later: a new version, with History.
    std::thread::sleep(std::time::Duration::from_millis(30));
    std::fs::write(dir.join("bile-geocities.json"), theme_file("bile-geocities", "Bile & GeoCities 2", None)).unwrap();
    let l3 = c.call::<ThemeList>(Empty {}).await.unwrap();
    let k = l3.themes.iter().find(|k| k.theme.id == "bile-geocities").unwrap();
    assert_eq!((k.version, k.theme.name.as_str()), (2, "Bile & GeoCities 2"));
    // Every device hears it as it hears a theme saved through the tool.
    ev.until(|e| matches!(e, Event::Theme(t) if t.theme.theme.id == "bile-geocities" && t.theme.version == 2)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn compact_rechecks_the_loaded_session_and_requires_a_smaller_window_fill() {
    for scenario in ["ok", "unchanged", "removed", "unloadable"] {
        let tmp = TempDir::new("compact-agy");
        let s = StandIn::new(tmp.path(), &["agy"]);
        let commands = update(json!({"sessionUpdate":"available_commands_update","availableCommands":[{"name":"compact"}]}));
        let usage = |used:u64| update(json!({"sessionUpdate":"usage_update","used":used,"size":100000}));
        let initial = json!([
            init(),
            {"expect":"session/new","reply":{"sessionId":"agy-1"}},
            commands, usage(90000),
            {"expect":"session/prompt","reply":{"stopReason":"end_turn"}},
            {"waitEof":true}
        ]);
        let mut second = vec![init(),json!({"expect":"session/load","reply":{}})];
        if scenario == "unloadable" {
            second = vec![json!({"expect":"initialize","reply":{"protocolVersion":1,"agentCapabilities":{}}})];
        } else if scenario == "removed" {
            second.push(update(json!({"sessionUpdate":"available_commands_update","availableCommands":[]})));
        } else {
            second.push(commands);
            second.push(json!({"expect":"\"text\":\"/compact\""}));
            second.push(json!({"out":{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"wrong",
                "update":{"sessionUpdate":"usage_update","used":12,"size":100000}}}}));
            second.push(usage(if scenario=="ok" { 9000 } else { 90000 }));
            second.push(json!({"out":{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}}));
        }
        second.push(json!({"waitEof":true}));
        s.script("agy",json!({"version":"agy 1.6.2","runs":[initial,second]}));
        let h = Harness::with_agents(&s,tmp).await;
        let (c,_,mut ev) = h.client_for("antigravity").await;
        let tid = c.create_thread(agy_thread(Access::Auto,None,"start")).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        ev.until_idle(&tid).await;
        let first = c.open_thread(&tid).await.unwrap();
        assert!(first.shell.can_compact,"{scenario}: {:?}",s.stdin("agy"));
        c.call::<ThreadContext>(ContextParams{id:tid.clone(),action:"compact".into(),window:None,objective:None}).await.unwrap();
        let events = ev.until_run_ends(&tid).await;
        let d = c.open_thread(&tid).await.unwrap();
        let sent = matches!(scenario,"ok"|"unchanged");
        assert_eq!(s.stdin("agy").iter().filter(|r|r["method"]=="session/prompt").count(),if sent {2} else {1});
        assert_eq!(s.stdin("agy").iter().filter(|r|r["method"]=="session/new").count(),1);
        assert_eq!(events.iter().any(|e|matches!(e,Event::Shell(s) if s.thread.compacting)),sent);
        assert_eq!(d.shell.can_compact,sent);
        assert!(!d.shell.compacting);
        assert_eq!(d.shell.run==RunState::Idle,scenario=="ok","{scenario}: {:?}",last_agent_entry(&events));
        assert_eq!(d.shell.context.unwrap().used,if scenario=="ok" {9000} else {90000});
        assert_eq!(d.entries.iter().filter(|e|matches!(e,Entry::Notice(n) if n.detail.as_deref().is_some_and(|s|s.starts_with("Context compacted")))).count(),usize::from(scenario=="ok"));
    }
}
