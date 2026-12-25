//! Round 16, lane mcp (docs/TOOLS.md, "How each agent is given the tools, and her own servers"): a bot's job is given
//! her Lumen Settings servers as a thread's run is (never `--strict-mcp-config`), and Pi is given Lumen's tools, her
//! servers and the level's hold through an extension of Lumen's own for the run. Against `lumen-standin` only; no real
//! agent or MCP server is ever started, and no secret is ever on a command line.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const SECRET: &str = "ghp_s3cretvalue";

/// Her two servers: `github` for every project, with a secret; `docs` for one project only.
async fn her_servers(c: &lumen_client::Client, project: &str) {
    let gh: McpServerPut = serde_json::from_value(json!({"name": "github", "transport": "stdio", "command": "npx",
        "args": ["-y", "server-github"], "env": [{"key": "GITHUB_TOKEN", "value": SECRET, "secret": true}]}))
    .unwrap();
    c.call::<McpPut>(gh).await.unwrap();
    let docs: McpServerPut = serde_json::from_value(json!({"name": "docs", "transport": "http",
        "url": "https://docs.example/mcp", "projects": [project]}))
    .unwrap();
    c.call::<McpPut>(docs).await.unwrap();
}

fn start_env(log: &[Value]) -> serde_json::Map<String, Value> {
    log.iter().find(|e| e["start"] == 0).and_then(|e| e["env"].as_object().cloned()).unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_bot_s_job_on_claude_code_keeps_every_server_and_gets_hers() {
    // SAFETY: set before the engine starts; the stand-in keystore is this process's memory alone.
    unsafe { std::env::set_var("LUMEN_KEYSTORE_STANDIN", "memory") };
    let tmp = TempDir::new("mcp-r16-claude");
    let standin = StandIn::new(tmp.path(), &["claude"]);
    let run = json!([
        {"out": {"type": "system", "subtype": "init", "session_id": "s1", "model": "claude-opus-5-5", "tools": []}},
        {"expect": "\"subtype\":\"initialize\""},
        {"expect": "\"type\":\"user\""},
        {"dumpArg": "--mcp-config"},
        {"out": {"type": "result", "subtype": "success", "is_error": false, "session_id": "s1", "result": "done"}},
        {"waitEof": true}
    ]);
    standin.script("claude", json!({"version": "2.1.40", "runs": [run]}));
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let repo = h.repo("work");
    let p = c.call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None }).await.unwrap();
    her_servers(&c, &p.project.id).await;
    let bot = c
        .call::<BotsPut>(BotPutParams {
            id: None,
            name: Some("Scout".into()),
            face: None,
            agent_id: Some("claude".into()),
            model: None,
            effort: None,
            brief: Some("Short.".into()),
            access: Some(Access::AcceptEdits),
            caps: None,
            on: None,
            watch: None,
            order: None,
            talk: None,
        })
        .await
        .unwrap()
        .bot;
    let r = c
        .call::<BotSend>(BotSendParams { id: bot.id.clone(), text: "look at my threads".into(), attachments: vec![] })
        .await
        .unwrap();
    assert!(r.started, "{r:?}");
    // Its job's reply, once it has ended.
    loop {
        ev.until(|e| matches!(e, Event::Bot(b) if b.bot.id == bot.id && b.bot.run != RunState::Working)).await;
        let d = c.open_thread(&bot.thread_id).await.unwrap();
        c.call::<ThreadClose>(IdParams { id: bot.thread_id.clone() }).await.unwrap();
        let done = d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.state) } else { None });
        if done.is_some_and(|s| s != AgentEntryState::Working) {
            break;
        }
    }
    let log = standin.log("claude");
    let argv = standin.argv("claude", 0);
    assert!(!argv.iter().any(|a| a == "--strict-mcp-config"), "the servers she set up in Claude Code still load");
    assert!(argv.windows(2).any(|w| w[0] == "--allowedTools" && w[1] == "mcp__lumen"), "{argv:?}");
    assert!(!argv.iter().any(|a| a.contains("/mcp/") || a.contains(SECRET)), "no token or secret on its command line");
    let dumped = log.iter().find_map(|e| e["dumped"].as_str()).expect("the stand-in read the file");
    let cfg: Value = serde_json::from_str(dumped).unwrap();
    let lumen = cfg["mcpServers"]["lumen"]["url"].as_str().unwrap();
    assert!(lumen.starts_with("http://127.0.0.1:") && lumen.contains("/mcp/"), "the job's own address: {lumen}");
    assert_eq!(cfg["mcpServers"]["github"]["command"], "npx", "her server for every project");
    assert!(cfg["mcpServers"].get("docs").is_none(), "a server for some projects stays with their threads");
    let var = cfg["mcpServers"]["github"]["env"]["GITHUB_TOKEN"].as_str().unwrap().to_string();
    assert!(var.starts_with("${LUMEN_MCP_1_") && !dumped.contains(SECRET), "{dumped}");
    assert_eq!(start_env(&log).get(&var[2..var.len() - 1]).and_then(Value::as_str), Some(SECRET));
    let file = argv.iter().position(|a| a == "--mcp-config").map(|i| argv[i + 1].clone()).unwrap();
    assert!(!std::path::Path::new(&file).exists(), "the file goes with the job");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pi_at_plan_gets_lumen_s_tools_her_servers_and_the_hold_in_an_extension_of_lumen_s() {
    // SAFETY: as above.
    unsafe { std::env::set_var("LUMEN_KEYSTORE_STANDIN", "memory") };
    let tmp = TempDir::new("mcp-r16-pi");
    let standin = StandIn::new(tmp.path(), &["pi"]);
    let out = |v: Value| json!({"out": v});
    let run = json!([
        {"expect": "\"type\":\"prompt\""},
        {"dumpArg": "-e"},
        out(json!({"id": "lumen-prompt", "type": "response", "command": "prompt", "success": true})),
        out(json!({"type": "agent_start"})),
        out(json!({"type": "message_start", "message": {"role": "assistant", "content": []}})),
        out(json!({"type": "message_update", "assistantMessageEvent": {"type": "text_delta", "contentIndex": 0, "delta": "Read."}})),
        out(json!({"type": "message_end", "message": {"role": "assistant", "content": [{"type": "text", "text": "Read."}], "stopReason": "stop"}})),
        out(json!({"type": "agent_end", "messages": []})),
        out(json!({"type": "agent_settled"})),
        {"expect": "\"type\":\"get_session_stats\""},
        out(json!({"id": "lumen-stats", "type": "response", "command": "get_session_stats", "success": true, "data": {}})),
        {"waitEof": true}
    ]);
    standin.script("pi", json!({"version": "pi 1.7.0", "runs": [run]}));
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, _snap, mut ev) = h.client_for("pi").await;
    let repo = h.repo("work");
    let p = c.call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None }).await.unwrap();
    her_servers(&c, &p.project.id).await;
    let mut t = create(Some(&p.project.id), Access::Plan, "look");
    t.agent_id = "pi".into();
    let tid = c.create_thread(t).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    let log = standin.log("pi");
    let argv = standin.argv("pi", 0);
    assert!(!argv.iter().any(|a| a == "--exclude-tools"));
    assert!(!argv.iter().any(|a| a.contains("/mcp/") || a.contains(SECRET)), "{argv:?}");
    let code = log.iter().find_map(|e| e["dumped"].as_str()).expect("the stand-in read the extension").to_string();
    assert!(code.contains(r#"const HELD = ["read","grep","find","ls"];"#), "{code}");
    assert!(code.contains(r#""lumen":{"#) && code.contains("Bearer ${LUMEN_TOOLS_TOKEN}"), "{code}");
    assert!(code.contains(r#""github":{"#) && code.contains(r#""docs":{"#), "both, in her project: {code}");
    assert!(!code.contains(SECRET) && !code.contains("/mcp/"), "{code}");
    let env = start_env(&log);
    assert_eq!(env.get("LUMEN_TOOLS_TOKEN").and_then(Value::as_str).map(str::len), Some(32));
    assert_eq!(env.get("LUMEN_MCP_1_GITHUB_TOKEN").and_then(Value::as_str), Some(SECRET));
    let file = argv.iter().position(|a| a == "-e").map(|i| argv[i + 1].clone()).unwrap();
    assert!(!std::path::Path::new(&file).exists(), "the extension goes with the run");
}
