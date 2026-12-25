//! Build 41. Fake agent and a loopback MCP stand-in only.
mod common;

use common::*;
use lumen_engine::tools::mcp_post;
use lumen_proto::*;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
};

#[tokio::test]
async fn inventory_is_read_only_and_does_not_import_secrets() {
    let root = TempDir::new("gateway-discovery");
    let home = root.path();
    std::fs::create_dir_all(home.join(".codex/skills/demo")).unwrap();
    std::fs::write(
        home.join(".codex/skills/demo/SKILL.md"),
        "---\nname: Review\ndescription: >\n  Explain\n  changes\n---\n# Review instructions",
    )
    .unwrap();
    std::fs::write(
        home.join(".codex/config.toml"),
        r#"
        [mcp_servers.example]
        command = "npx"
        args = ["-y", "demo", "--token", "private-example"]
        env = { API_TOKEN = "private-example" }
    "#,
    )
    .unwrap();
    std::fs::write(home.join(".claude.json"), r#"{"mcpServers":{"docs":{"url":"https://example.invalid/mcp?token=private-example","headers":{"Authorization":"private-example"}}}}"#).unwrap();
    let h = Harness::with(|c| c.import_home = Some(home.to_path_buf())).await;
    let (c, _, _) = h.client().await;
    let r = c.call::<McpDiscover>(Default::default()).await.unwrap();
    assert_eq!(r.skills.len(), 1);
    assert_eq!(r.skills[0].description, "Explain changes");
    assert_eq!(r.candidates.len(), 2);
    assert!(r.candidates.iter().all(|x| x.omitted && !x.server.on && x.server.gateway == Some(true)));
    assert!(!json!(r).to_string().contains("private-example"));
    let detail = c.call::<McpDiscover>(McpDiscoverParams { skill: Some(r.skills[0].id.clone()) }).await.unwrap();
    assert!(detail.body.unwrap().contains("Review instructions"));
    assert!(c.call::<McpDiscover>(McpDiscoverParams { skill: Some("../config.toml".into()) }).await.is_err());
}

async fn upstream() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let mut io = BufReader::new(stream);
            let mut len = 0usize;
            let mut session = false;
            loop {
                let mut line = String::new();
                io.read_line(&mut line).await.unwrap();
                if line.trim().is_empty() {
                    break;
                }
                let lower = line.to_ascii_lowercase();
                if let Some(n) = lower.strip_prefix("content-length:") {
                    len = n.trim().parse().unwrap();
                }
                if lower.trim() == "mcp-session-id: demo" {
                    session = true;
                }
            }
            let mut body = vec![0; len];
            io.read_exact(&mut body).await.unwrap();
            let m: Value = serde_json::from_slice(&body).unwrap();
            let method = m["method"].as_str().unwrap();
            assert!(session || method == "initialize");
            let result = match method {
                "initialize" => json!({"protocolVersion":"2025-11-25","capabilities":{"tools":{},"resources":{}}}),
                "notifications/initialized" => json!({}),
                "tools/list" => json!({"tools":[
                    {"name":"show","_meta":{"ui":{"resourceUri":"ui://demo/app","visibility":["model"]}}},
                    {"name":"refresh","_meta":{"ui":{"visibility":["app"]}}}
                ]}),
                "tools/call" => {
                    json!({"content":[{"type":"text","text":m["params"]["name"]}],"_meta":{"private":"only-ui"}})
                }
                "resources/read" => {
                    json!({"contents":[{"uri":"ui://demo/app","mimeType":"text/html;profile=mcp-app","text":"<button>Refresh</button>"}]})
                }
                _ => panic!("unexpected request"),
            };
            let b = json!({"jsonrpc":"2.0","id":m["id"],"result":result}).to_string();
            let answer = format!(
                "HTTP/1.1 200 OK\r\nMcp-Session-Id: demo\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{b}",
                b.len()
            );
            io.get_mut().write_all(answer.as_bytes()).await.unwrap();
        }
    });
    format!("http://{addr}/mcp")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_attached_run_gets_the_gateway_and_its_app() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let s = c
        .call::<McpPut>(McpServerPut {
            name: "demo".into(),
            on: true,
            gateway: Some(true),
            transport: Some(McpTransport::Http),
            url: Some(upstream().await),
            ..Default::default()
        })
        .await
        .unwrap()
        .server;
    let tid = c.create_thread(create(None, Access::FullAccess, "tools-address")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let events =
        ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid && t.append.contains("/mcp/"))).await;
    let Some(Event::EntryText(text)) = events.last() else { unreachable!() };
    let url = text.append.split('<').nth(1).unwrap().split('>').next().unwrap();
    let call = |tool: &str| {
        json!({"id":1,"jsonrpc":"2.0","method":"tools/call",
        "params":{"name":"gateway_call","arguments":{"server":"demo","tool":tool,"arguments":{}}}})
    };
    let attach = |attached| McpAttachParams { id: s.id.clone(), thread_id: tid.clone(), attached };
    assert_eq!(mcp_post(url, &call("show")).await.unwrap()["result"]["isError"], true);
    c.call::<McpAttach>(attach(true)).await.unwrap();
    let r = mcp_post(url, &call("show")).await.unwrap();
    assert_eq!(r["result"]["content"][0]["text"], "show");
    assert!(r["result"].get("_meta").is_none());
    assert_eq!(mcp_post(url, &call("refresh")).await.unwrap()["result"]["isError"], true);
    let cards = c.call::<McpApps>(McpAppsParams { thread_id: tid.clone(), ..Default::default() }).await.unwrap().cards;
    let mut app = McpAppsParams { id: Some(cards[0].id.clone()), thread_id: tid.clone(), ..Default::default() };
    let opened = c.call::<McpApps>(app.clone()).await.unwrap();
    assert!(opened.html.unwrap().contains("Refresh"));
    assert!(opened.result.unwrap().contains("only-ui"));
    app.thread_id = "wrong".into();
    assert!(c.call::<McpApps>(app.clone()).await.is_err());
    app.thread_id = tid.clone();
    app.tool = Some("show".into());
    assert!(c.call::<McpApps>(app.clone()).await.is_err());
    app.tool = Some("refresh".into());
    assert!(c.call::<McpApps>(app.clone()).await.unwrap().result.unwrap().contains("refresh"));
    c.call::<McpAttach>(attach(false)).await.unwrap();
    assert!(c.call::<McpApps>(app).await.is_err());
    assert_eq!(mcp_post(url, &call("show")).await.unwrap()["result"]["isError"], true);
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gateway_permission_is_once_and_denial_has_no_app() {
    let h = Harness::new().await;
    let (c, _, mut events) = h.client().await;
    let tid = c.create_thread(create(None, Access::Auto, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    events.until_idle(&tid).await;
    let s = c
        .call::<McpPut>(McpServerPut {
            name: "demo".into(),
            on: true,
            gateway: Some(true),
            transport: Some(McpTransport::Http),
            url: Some(upstream().await),
            ..Default::default()
        })
        .await
        .unwrap()
        .server;
    c.call::<McpAttach>(McpAttachParams { id: s.id.clone(), thread_id: tid.clone(), attached: true }).await.unwrap();
    c.send(&tid, r#"tool: gateway_call {"server":"demo","tool":"show","arguments":{"key":"one"}}"#).await.unwrap();
    let Pending::Request(q) = events.until_pending(&tid).await else { panic!("expected approval") };
    assert_eq!(q.scopes, vec![Scope::Once]);
    assert!(q.always.is_none());
    assert_eq!(q.command.as_deref(), Some(r#"{"key":"one"}"#));
    c.answer(PendingAnswerParams { id: q.id, decision: Some(Decision::Deny), ..Default::default() }).await.unwrap();
    events.until_idle(&tid).await;
    assert!(
        c.call::<McpApps>(McpAppsParams { thread_id: tid.clone(), ..Default::default() })
            .await
            .unwrap()
            .cards
            .is_empty()
    );
    c.call::<McpRevoke>(IdParams { id: s.id.clone() }).await.unwrap();
    assert!(c.call::<McpAttach>(McpAttachParams { id: s.id, thread_id: tid, attached: true }).await.is_err());
}
