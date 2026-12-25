//! The tools' one server: HTTP/1.1 on 127.0.0.1, each request a JSON-RPC message or a batch (streamable HTTP with
//! JSON answers only). A request reaches a run by its token, in the path (`/mcp/<token>`) or as a bearer token on
//! `/mcp`; any other is `404`. A request from a web page (it carries `Origin`) is `403`: a page the person has open
//! can never call the tools, whatever it guesses.

use std::{sync::Weak, time::Duration};

use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpStream,
};

use crate::engine::Engine;

/// The most a request's body may be.
const BODY_CAP: usize = 1024 * 1024;
/// The most one request's head may be.
const HEAD_CAP: usize = 16 * 1024;

/// Starts the listener; its port.
pub(super) fn listen(engine: Weak<Engine>) -> Option<u16> {
    let std_l = std::net::TcpListener::bind(("127.0.0.1", 0)).ok()?;
    std_l.set_nonblocking(true).ok()?;
    let port = std_l.local_addr().ok()?.port();
    let listener = tokio::net::TcpListener::from_std(std_l).ok()?;
    tokio::spawn(async move {
        while let Ok((stream, peer)) = listener.accept().await {
            // Bound to 127.0.0.1: only this computer reaches it. Said again here, in case.
            if !peer.ip().is_loopback() {
                continue;
            }
            let w = engine.clone();
            tokio::spawn(async move { serve(w, stream).await });
        }
    });
    Some(port)
}

/// Threads and bots advertise the same bundled icon, even to offline clients.
pub(crate) fn initialize(params: &Value, instructions: &str) -> Value {
    let png = crate::util::b64_encode(include_bytes!("../../../../app/static/favicon-32.png"));
    json!({
        "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or("2025-06-18"),
        "capabilities": {"tools": {"listChanged": false}},
        "serverInfo": {
            "name": "lumen", "title": "Lumen", "version": env!("CARGO_PKG_VERSION"),
            "icons": [{"src": format!("data:image/png;base64,{png}"), "mimeType": "image/png", "sizes": ["32x32"]}]
        },
        "instructions": instructions
    })
}

/// Whose a token is.
enum Route {
    Bot,
    Thread,
}

async fn serve(engine: Weak<Engine>, stream: TcpStream) {
    let (r, mut w) = stream.into_split();
    let mut r = BufReader::new(r);
    loop {
        let mut line = String::new();
        match tokio::time::timeout(Duration::from_secs(300), r.read_line(&mut line)).await {
            Ok(Ok(n)) if n > 0 => {}
            _ => return,
        }
        let mut parts = line.split_whitespace();
        let (method, path) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
        let (mut length, mut close, mut origin, mut bearer, mut head) = (0usize, false, false, None::<String>, 0usize);
        loop {
            let mut h = String::new();
            let n = r.read_line(&mut h).await.unwrap_or(0);
            head += n;
            if n == 0 || head > HEAD_CAP {
                return;
            }
            let h = h.trim_end();
            if h.is_empty() {
                break;
            }
            if let Some((k, v)) = h.split_once(':') {
                let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
                match k.as_str() {
                    "content-length" => length = v.parse().unwrap_or(usize::MAX),
                    "connection" if v.eq_ignore_ascii_case("close") => close = true,
                    "origin" => origin = true,
                    "authorization" => {
                        bearer = v
                            .strip_prefix("Bearer ")
                            .or_else(|| v.strip_prefix("bearer "))
                            .map(|t| t.trim().to_string())
                    }
                    _ => {}
                }
            }
        }
        if length > BODY_CAP {
            let _ = respond(&mut w, 413, "").await;
            return;
        }
        let mut body = vec![0u8; length];
        if r.read_exact(&mut body).await.is_err() {
            return;
        }
        let token = match path.strip_prefix("/mcp/") {
            Some(t) => t.to_string(),
            None if path == "/mcp" => bearer.unwrap_or_default(),
            None => String::new(),
        };
        let Some(engine) = engine.upgrade() else { return };
        let route = if token.is_empty() {
            None
        } else {
            let st = engine.lock();
            if st.bots.jobs.contains_key(&token) {
                Some(Route::Bot)
            } else if engine.thread_caller(&st, &token).is_some() {
                Some(Route::Thread)
            } else {
                None
            }
        };
        // r16-answer: a caller that closes its connection has given up on the call (tools/inflight.rs): it is dropped.
        let answer = async { match (method.as_str(), route) {
            _ if origin => (403, String::new()),
            (_, None) => (404, String::new()),
            ("POST", Some(route)) => match serde_json::from_slice::<Value>(&body) {
                Ok(Value::Array(ms)) => {
                    let mut replies = Vec::new();
                    for m in ms {
                        replies.extend(one(&engine, &route, &token, m).await);
                    }
                    if replies.is_empty() { (202, String::new()) } else { (200, Value::Array(replies).to_string()) }
                }
                Ok(m) => match one(&engine, &route, &token, m).await {
                    Some(r) => (200, r.to_string()),
                    None => (202, String::new()),
                },
                Err(_) => (400, String::new()),
            },
            ("DELETE", Some(_)) => (200, String::new()),
            _ => (405, String::new()),
        } };
        let (status, out) = tokio::select! {
            out = answer => out,
            _ = gone(&mut r) => return,
        };
        drop(engine);
        if respond(&mut w, status, &out).await.is_err() || close {
            return;
        }
    }
}

/// Ends when the caller has closed its side of the connection; never while it is open, whatever it sends next.
async fn gone(r: &mut BufReader<tokio::net::tcp::OwnedReadHalf>) {
    match r.fill_buf().await {
        Ok([]) | Err(_) => {}
        Ok(_) => std::future::pending::<()>().await,
    }
}

async fn one(engine: &std::sync::Arc<Engine>, route: &Route, token: &str, m: Value) -> Option<Value> {
    match route {
        Route::Bot => engine.bot_mcp(token, m).await,
        Route::Thread => engine.thread_mcp(token, m).await,
    }
}

async fn respond(w: &mut tokio::net::tcp::OwnedWriteHalf, status: u16, body: &str) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        _ => "Error",
    };
    let ty = if body.is_empty() { "" } else { "Content-Type: application/json\r\n" };
    let head = format!("HTTP/1.1 {status} {reason}\r\n{ty}Content-Length: {}\r\n\r\n", body.len());
    w.write_all(head.as_bytes()).await?;
    w.write_all(body.as_bytes()).await?;
    w.flush().await
}

/// A small MCP client for the Demo agent and the tests: one JSON-RPC call over one HTTP request.
pub async fn mcp_post(url: &str, body: &Value) -> std::io::Result<Value> {
    mcp_post_with(url, body, &[]).await
}

/// The same with extra headers (`Authorization`, `Origin`), for the tests.
pub async fn mcp_post_with(url: &str, body: &Value, headers: &[(&str, &str)]) -> std::io::Result<Value> {
    let rest = url.strip_prefix("http://").ok_or_else(|| std::io::Error::other("not http"))?;
    let (host, path) = rest.split_once('/').map(|(h, p)| (h, format!("/{p}"))).unwrap_or((rest, "/".into()));
    let mut s = TcpStream::connect(host).await?;
    let b = body.to_string();
    let extra: String = headers.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect();
    let req = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{b}",
        b.len()
    );
    s.write_all(req.as_bytes()).await?;
    let mut out = Vec::new();
    s.read_to_end(&mut out).await?;
    let text = String::from_utf8_lossy(&out);
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    if !head.starts_with("HTTP/1.1 200") {
        return Err(std::io::Error::other(head.lines().next().unwrap_or("").to_string()));
    }
    serde_json::from_str(body).map_err(std::io::Error::other)
}

#[test]
fn mcp_initialize_offers_the_app_icon_for_both_themes() {
    use super::mcp_icons::{choices, data_uri, offered};

    let reply = initialize(&json!({"protocolVersion": "2025-11-25"}), "instructions");
    assert_eq!(reply["protocolVersion"], "2025-11-25");
    assert_eq!(reply["instructions"], "instructions");
    let icons = offered(&reply["serverInfo"]["icons"]);
    for theme in ["light", "dark"] {
        let icon = choices(&icons, theme)[0];
        assert_eq!(icon.sizes, ["32x32"]);
        let (mime, bytes) = data_uri(&icon.src).unwrap();
        assert_eq!(mime, "image/png");
        assert_eq!(icon.mime.as_deref(), Some(mime.as_str()));
        assert_eq!(bytes.as_slice(), include_bytes!("../../../../app/src-tauri/icons/32x32.png"));
    }
}
