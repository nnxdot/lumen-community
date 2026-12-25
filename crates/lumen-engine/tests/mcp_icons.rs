//! Round 16, lane mcp (docs/TOOLS.md, "Which server a step used"): the engine reads her MCP servers' own pictures.
//! Against stand-ins only: an HTTP MCP server and an `https:` icon host on this computer (the host reached through
//! `LUMEN_MCP_ICON_STANDIN`, as no real address is ever called from a test), and `lumen-standin` as a stdio server.
//! What is taken: a `data:` SVG for the light look, a fetched PNG for the dark, a tool's own PNG; what is refused: a
//! picture of 200 KB, a redirect, an SVG with a script, and a `data:` PNG that says it is a JPEG.

mod common;

use std::sync::{Arc, Mutex};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

fn png() -> Vec<u8> {
    let mut out = Vec::new();
    image::RgbaImage::from_pixel(8, 8, image::Rgba([20, 120, 200, 255]))
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .unwrap();
    out
}

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect width="16" height="16" fill="navy"/></svg>"#;
const BAD_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)"><script>alert(1)</script></svg>"#;

fn b64(b: &[u8]) -> String {
    lumen_engine::util::b64_encode(b)
}

/// One loopback stand-in for both: the MCP server at `/mcp`, and `https://icons.example/<x>` asked as
/// `/icons.example/<x>`. Every request's first line and headers are kept.
async fn standin(seen: Arc<Mutex<Vec<String>>>) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            let seen = seen.clone();
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let mut chunk = [0u8; 8192];
                // The head, then as much body as it says.
                let (head, body) = loop {
                    let n = s.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..i]).to_string();
                        let len = head
                            .lines()
                            .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                            .unwrap_or(0);
                        while buf.len() < i + 4 + len {
                            let n = s.read(&mut chunk).await.unwrap_or(0);
                            if n == 0 {
                                break;
                            }
                            buf.extend_from_slice(&chunk[..n]);
                        }
                        break (head, buf[i + 4..].to_vec());
                    }
                };
                seen.lock().unwrap().push(head.clone());
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
                let answer = |status: &str, kind: &str, extra: &str, body: &[u8]| {
                    let mut a = format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n", body.len()).into_bytes();
                    a.extend_from_slice(body);
                    a
                };
                let out = match path.as_str() {
                    "/mcp" => {
                        let m: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                        let session = head.to_ascii_lowercase().contains("mcp-session-id: s-1");
                        match m["method"].as_str() {
                            Some("initialize") => {
                                let r = json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": "2025-11-25", "capabilities": {"tools": {}},
                                    "serverInfo": {"name": "gh", "version": "1", "icons": [
                                        {"src": format!("data:image/svg+xml;base64,{}", b64(SVG.as_bytes())), "mimeType": "image/svg+xml", "sizes": ["any"], "theme": "light"},
                                        {"src": "https://icons.example/huge.png", "mimeType": "image/png", "sizes": ["16x16"], "theme": "dark"},
                                        {"src": "https://icons.example/dark.png", "mimeType": "image/png", "sizes": ["32x32"], "theme": "dark"}]}}});
                                // As an event stream, as a streamable HTTP server may answer.
                                answer("200 OK", "text/event-stream", "Mcp-Session-Id: s-1\r\n", format!("event: message\ndata: {r}\n\n").as_bytes())
                            }
                            Some("tools/list") if session => {
                                let r = json!({"jsonrpc": "2.0", "id": 2, "result": {"tools": [
                                    {"name": "get_issue", "inputSchema": {"type": "object"}, "icons": [{"src": "https://icons.example/tool.png", "mimeType": "image/png"}]},
                                    {"name": "create_issue", "inputSchema": {"type": "object"}, "icons": [{"src": "https://icons.example/moved.png", "mimeType": "image/png"}]},
                                    {"name": "search", "inputSchema": {"type": "object"}, "icons": [{"src": format!("data:image/svg+xml;base64,{}", b64(BAD_SVG.as_bytes()))}]},
                                    {"name": "list", "inputSchema": {"type": "object"}, "icons": [{"src": format!("data:image/jpeg;base64,{}", b64(&png()))}]},
                                    {"name": "plain", "inputSchema": {"type": "object"}}]}});
                                answer("200 OK", "application/json", "", r.to_string().as_bytes())
                            }
                            Some("tools/list") => answer("400 Bad Request", "text/plain", "", b"no session"),
                            _ => answer("202 Accepted", "text/plain", "", b""),
                        }
                    }
                    "/icons.example/dark.png" | "/icons.example/tool.png" => answer("200 OK", "image/png", "", &png()),
                    "/icons.example/huge.png" => answer("200 OK", "image/png", "", &vec![0x89u8; 200 * 1024]),
                    "/icons.example/moved.png" => answer("302 Found", "text/plain", "Location: https://elsewhere.example/x.png\r\n", b""),
                    _ => answer("404 Not Found", "text/plain", "", b""),
                };
                let _ = s.write_all(&out).await;
                let _ = s.shutdown().await;
            });
        }
    });
    port
}

fn put(v: Value) -> McpServerPut {
    serde_json::from_value(v).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn her_servers_own_pictures_are_read_checked_and_sent_as_data() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let port = standin(log.clone()).await;
    // SAFETY: set before the engine starts, in this test binary alone.
    unsafe {
        std::env::set_var("LUMEN_KEYSTORE_STANDIN", "memory");
        std::env::set_var("LUMEN_MCP_ICON_STANDIN", format!("http://127.0.0.1:{port}"));
    }
    let tmp = TempDir::new("mcp-icons");
    let s = StandIn::new(tmp.path(), &["mcp-local"]);
    let pic = b64(&png());
    s.script(
        "mcp-local",
        json!({"runs": [[
            {"expect": "\"method\":\"initialize\""},
            {"out": {"jsonrpc": "2.0", "id": 1, "result": {"serverInfo": {"name": "local", "version": "1", "icons": [{"src": format!("data:image/png;base64,{pic}"), "mimeType": "image/png"}]}}}},
            {"expect": "\"method\":\"tools/list\""},
            {"out": {"jsonrpc": "2.0", "id": 2, "result": {"tools": []}}},
            {"waitEof": true}
        ]]}),
    );
    let mut cfg = config(&tmp.path().join("home"), Some(s.dir.clone().into_os_string()));
    cfg.mcp_icons = true;
    let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
    let h = Harness { tmp, running: Some(running) };
    let (c, _snap, mut ev) = h.client().await;
    c.call::<McpPut>(put(json!({"name": "github", "transport": "http", "url": format!("http://127.0.0.1:{port}/mcp"),
        "headers": [{"key": "Authorization", "value": "Bearer s3cret-token", "secret": true}]})))
        .await
        .unwrap();
    let local = s.dir.join("mcp-local").to_string_lossy().into_owned();
    c.call::<McpPut>(put(json!({"name": "local", "transport": "stdio", "command": local}))).await.unwrap();
    let both = |icons: &[McpServerIcons]| icons.len() == 2;
    let evs = ev.until(|e| matches!(e, Event::Mcp(m) if both(&m.icons))).await;
    let Some(Event::Mcp(m)) = evs.last() else { unreachable!() };
    let gh = m.icons.iter().find(|i| i.server == "github").expect("github's");
    let icon = gh.icon.as_ref().unwrap();
    assert!(icon.light.as_deref().unwrap().starts_with("data:image/svg+xml;base64,"), "the light look's own SVG");
    assert!(icon.dark.as_deref().unwrap().starts_with("data:image/png;base64,"), "the dark look's, fetched once, the huge one passed over");
    let tools: Vec<&str> = gh.tools.iter().map(|t| t.tool.as_str()).collect();
    assert_eq!(tools, ["get_issue"], "a redirect, a script and a PNG named a JPEG are refused; a tool with none has none");
    assert!(gh.tools[0].icon.light.as_deref().unwrap().starts_with("data:image/png;base64,"));
    let lo = m.icons.iter().find(|i| i.server == "local").expect("the stdio server's");
    assert!(lo.icon.as_ref().unwrap().light.as_deref().unwrap().starts_with("data:image/png;base64,"));
    // Her header reached her server; the icon host was asked only for pictures and never told her secret; the
    // redirect was not followed (nothing asked of elsewhere.example).
    let seen = log.lock().unwrap().clone();
    assert!(seen.iter().any(|h| h.starts_with("POST /mcp") && h.contains("Authorization: Bearer s3cret-token")), "{seen:?}");
    assert!(seen.iter().filter(|h| h.starts_with("GET /icons.example/")).all(|h| !h.contains("s3cret")), "{seen:?}");
    assert!(!seen.iter().any(|h| h.contains("elsewhere.example")), "{seen:?}");
    assert_eq!(seen.iter().filter(|h| h.starts_with("GET /icons.example/dark.png")).count(), 1, "fetched once");
    // The list says the same, and asking again reads nothing again.
    let l = c.call::<McpList>(Empty {}).await.unwrap();
    assert_eq!(l.icons.len(), 2);
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let n = log.lock().unwrap().len();
    c.call::<McpList>(Empty {}).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(log.lock().unwrap().len(), n, "read once, not at every list");
    // The stdio server was started once, with nothing of Lumen's on its command line, and stopped once it answered
    // (the engine ends it: it never gets to its own end of input).
    let started: Vec<Value> = s.log("mcp-local").into_iter().filter(|e| e.get("start").is_some()).collect();
    assert_eq!(started.len(), 1, "{started:?}");
    assert!(!s.log("mcp-local").iter().any(|e| e["eof"] == true));
}
