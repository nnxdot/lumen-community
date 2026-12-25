//! Round 23 settings (polish 17, feature `mcp-state`): Settings → Tools says of each of her MCP servers whether it
//! started, how many tools it gives, or why not. The engine learns it on the same connection that reads a server's
//! icons (`initialize` and `tools/list`, never a tool called). Against stand-ins only: an HTTP MCP server on this
//! computer that lists three tools, one that refuses its sign-in with a 401 until it is told otherwise, and a stdio
//! server whose program is not there.

mod common;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

/// `/ok` answers as an MCP server with three tools; `/locked` answers 401 while `locked` holds, then as `/ok`.
async fn standin(locked: Arc<AtomicBool>) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            let locked = locked.clone();
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let mut chunk = [0u8; 8192];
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
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
                let answer = |status: &str, body: &[u8]| {
                    let mut a = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).into_bytes();
                    a.extend_from_slice(body);
                    a
                };
                let out = if path == "/locked" && locked.load(Ordering::SeqCst) {
                    answer("401 Unauthorized", b"{}")
                } else if path == "/ok" || path == "/locked" {
                    let m: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                    match m["method"].as_str() {
                        Some("initialize") => answer(
                            "200 OK",
                            json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": "2025-11-25", "capabilities": {"tools": {}}, "serverInfo": {"name": "x", "version": "1"}}})
                                .to_string()
                                .as_bytes(),
                        ),
                        Some("tools/list") => answer(
                            "200 OK",
                            json!({"jsonrpc": "2.0", "id": 2, "result": {"tools": [
                                {"name": "a", "inputSchema": {"type": "object"}},
                                {"name": "b", "inputSchema": {"type": "object"}},
                                {"name": "c", "inputSchema": {"type": "object"}}]}})
                            .to_string()
                            .as_bytes(),
                        ),
                        Some("tools/call") => panic!("a tool was called"),
                        _ => answer("202 Accepted", b""),
                    }
                } else {
                    answer("404 Not Found", b"")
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
async fn each_server_says_whether_it_started_how_many_tools_or_why_not() {
    let locked = Arc::new(AtomicBool::new(true));
    let port = standin(locked.clone()).await;
    // SAFETY: set before the engine starts, in this test binary alone.
    unsafe {
        std::env::set_var("LUMEN_KEYSTORE_STANDIN", "memory");
    }
    let tmp = TempDir::new("mcp-state");
    let missing = tmp.path().join("no-such-server").to_string_lossy().into_owned();
    let mut cfg = config(&tmp.path().join("home"), None);
    cfg.mcp_icons = true;
    let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
    let h = Harness { tmp, running: Some(running) };
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_MCP_STATE));
    let ok = c.call::<McpPut>(put(json!({"name": "ok", "transport": "http", "url": format!("http://127.0.0.1:{port}/ok")}))).await.unwrap().server;
    let locked_s = c
        .call::<McpPut>(put(json!({"name": "locked", "transport": "http", "url": format!("http://127.0.0.1:{port}/locked"),
            "headers": [{"key": "Authorization", "value": "Bearer old-token", "secret": true}]})))
        .await
        .unwrap()
        .server;
    let gone = c.call::<McpPut>(put(json!({"name": "gone", "transport": "stdio", "command": missing}))).await.unwrap().server;
    let off = c.call::<McpPut>(put(json!({"name": "off", "on": false, "transport": "http", "url": format!("http://127.0.0.1:{port}/ok")}))).await.unwrap().server;

    let all = |s: &[McpServerState]| s.len() == 3;
    let evs = ev.until(|e| matches!(e, Event::Mcp(m) if all(&m.states))).await;
    let Some(Event::Mcp(m)) = evs.last() else { unreachable!() };
    let by = |id: &str| m.states.iter().find(|s| s.server == id).cloned().unwrap_or_else(|| panic!("{id}: {:?}", m.states));
    let a = by(&ok.id);
    assert!(a.started && a.tools == Some(3) && a.why.is_none(), "{a:?}");
    let b = by(&locked_s.id);
    assert!(!b.started && b.why == Some(McpFail::SignIn), "{b:?}");
    assert!(!b.detail.as_deref().unwrap_or("").contains("old-token"), "never a secret in its words: {b:?}");
    let g = by(&gone.id);
    assert!(!g.started && g.why == Some(McpFail::NoStart), "{g:?}");
    assert!(!m.states.iter().any(|s| s.server == off.id), "a server that is off is not asked");

    // The list says the same.
    let l = c.call::<McpList>(Empty {}).await.unwrap();
    assert_eq!(l.states.len(), 3);

    // Its sign-in mended, Try again asks it again at once (not a day later).
    locked.store(false, Ordering::SeqCst);
    c.call::<McpCheck>(IdParams { id: locked_s.id.clone() }).await.unwrap();
    let id = locked_s.id.clone();
    let evs = ev.until(|e| matches!(e, Event::Mcp(m) if m.states.iter().any(|s| s.server == id && s.started))).await;
    let Some(Event::Mcp(m)) = evs.last() else { unreachable!() };
    let b = m.states.iter().find(|s| s.server == id).unwrap();
    assert_eq!(b.tools, Some(3));
    assert!(c.call::<McpCheck>(IdParams { id: "mcp_nope".into() }).await.is_err(), "no such server");

    // A server changed is not said to have started until it is asked again as it is now.
    let changed = c
        .call::<McpPut>(put(json!({"id": ok.id, "name": "ok", "transport": "http", "url": format!("http://127.0.0.1:{port}/nothing")})))
        .await
        .unwrap()
        .server;
    let cid = changed.id.clone();
    let evs = ev.until(|e| matches!(e, Event::Mcp(m) if m.states.iter().any(|s| s.server == cid && !s.started))).await;
    let Some(Event::Mcp(m)) = evs.last() else { unreachable!() };
    let s = m.states.iter().find(|s| s.server == cid).unwrap();
    assert_eq!(s.why, Some(McpFail::NoAnswer), "a 404: {s:?}");
}
