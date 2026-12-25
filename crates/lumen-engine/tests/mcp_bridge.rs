//! r17-terms: `lumen-engine mcp-stdio`, Lumen's tools over stdio for an ACP agent that takes no MCP by address
//! (Antigravity when `agy acp` doesn't say `mcpCapabilities.http`). A stand-in HTTP server on 127.0.0.1 plays Lumen's
//! tools server; nothing else is reached.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    process::{Command, Stdio},
};

/// Answers each POST with its JSON-RPC id echoed back; a notification with 202. Returns the bodies it was sent.
fn stand_in(n: usize) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}/mcp/runtoken", l.local_addr().unwrap().port());
    let h = std::thread::spawn(move || {
        let mut bodies = vec![];
        for _ in 0..n {
            let (mut s, _) = l.accept().unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut len = 0usize;
            let mut path = String::new();
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if path.is_empty() {
                    path = line.clone();
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
                if line == "\r\n" {
                    break;
                }
            }
            assert!(path.starts_with("POST /mcp/runtoken "), "{path}");
            let mut body = vec![0; len];
            r.read_exact(&mut body).unwrap();
            let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
            bodies.push(v.to_string());
            if v.get("id").is_some() {
                let a = serde_json::json!({"jsonrpc": "2.0", "id": v["id"], "result": {"echo": v["method"]}}).to_string();
                write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{a}", a.len()).unwrap();
            } else {
                write!(s, "HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\n\r\n").unwrap();
            }
        }
        bodies
    });
    (url, h)
}

#[test]
fn the_bridge_passes_each_message_to_lumen_s_tools_and_writes_each_answer_back() {
    let (url, server) = stand_in(3);
    let mut child = Command::new(env!("CARGO_BIN_EXE_lumen-engine"))
        .arg("mcp-stdio")
        .env("LUMEN_NEXT_MCP_URL", &url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    writeln!(input, r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#).unwrap();
    let mut line = String::new();
    out.read_line(&mut line).unwrap();
    let a: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!((a["id"].as_i64(), a["result"]["echo"].as_str()), (Some(1), Some("initialize")));
    // A notification is passed on and has no answer; the next request's answer is the next line.
    writeln!(input, r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#).unwrap();
    writeln!(input, r#"{{"jsonrpc":"2.0","id":"t2","method":"tools/list"}}"#).unwrap();
    line.clear();
    out.read_line(&mut line).unwrap();
    let a: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!((a["id"].as_str(), a["result"]["echo"].as_str()), (Some("t2"), Some("tools/list")));
    drop(input);
    assert!(child.wait().unwrap().success(), "it ends when its input ends");
    let bodies = server.join().unwrap();
    assert_eq!(bodies.len(), 3);
    assert!(bodies[1].contains("notifications/initialized"));
}

#[test]
fn the_bridge_reaches_nothing_but_this_computer() {
    let st = Command::new(env!("CARGO_BIN_EXE_lumen-engine"))
        .arg("mcp-stdio")
        .env("LUMEN_NEXT_MCP_URL", "http://example.com/mcp/x")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(st.code(), Some(2));
    let st = Command::new(env!("CARGO_BIN_EXE_lumen-engine"))
        .arg("mcp-stdio")
        .env_remove("LUMEN_NEXT_MCP_URL")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(st.code(), Some(2));
}
