//! For the stand-in CLIs only (`src/bin/lumen-standin-cli.rs`, `lumen-standin-lines.rs`): a call to Lumen's tools over
//! MCP's streamable HTTP, as a real agent makes it in a bot's job (BOTS.md), with blocking std I/O so the stand-ins
//! need nothing but serde_json. Never compiled into the engine.

use std::{
    io::{Read, Write},
    net::TcpStream,
    time::Duration,
};

use serde_json::{Value, json};

fn post(url: &str, body: &Value) -> Result<Value, String> {
    let rest = url.strip_prefix("http://").ok_or("not http")?;
    let (host, path) = rest.split_once('/').map(|(h, p)| (h, format!("/{p}"))).unwrap_or((rest, "/".into()));
    let mut s = TcpStream::connect(host).map_err(|e| e.to_string())?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(60)));
    let b = body.to_string();
    let req = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}",
        b.len()
    );
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    s.read_to_end(&mut out).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out);
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    if !head.starts_with("HTTP/1.1 200") {
        return Err(head.lines().next().unwrap_or("").to_string());
    }
    serde_json::from_str(body).map_err(|e| e.to_string())
}

/// `initialize`, then `tools/call`: the tool's text and whether it failed (an error, or `isError`).
pub fn call(url: &str, name: &str, args: &Value) -> (String, bool) {
    let init = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "lumen-standin", "version": "1"}}});
    let _ = post(url, &init);
    let c = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
    match post(url, &c) {
        Ok(r) => (
            r["result"]["content"][0]["text"].as_str().unwrap_or("").to_string(),
            r["result"]["isError"] == true || r.get("error").is_some(),
        ),
        Err(e) => (format!("Lumen's tools did not answer: {e}"), true),
    }
}

/// The calls a message asks for, one a line: `tool: <name> <json>` (as the Demo agent reads them).
#[allow(dead_code)]
pub fn lines(text: &str) -> Vec<(String, Value)> {
    text.lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("tool: ")?;
            let (name, args) = rest.split_once(' ').unwrap_or((rest, "{}"));
            Some((name.to_string(), serde_json::from_str(args).unwrap_or(json!({}))))
        })
        .collect()
}
