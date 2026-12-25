//! One bounded MCP session per operation. The child dies with the call, including cancellation.
use super::{mcp_icons::rpc_answer, servers::Given};
use crate::bots::channels::http;
use serde_json::{Value, json};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines, Take},
    process::{Child, ChildStdin, ChildStdout},
};

pub(super) type Reply<T> = Result<T, &'static str>;
const TIME: Duration = Duration::from_secs(30);
const VERSION: &str = "2025-11-25";

enum Wire {
    Local { _child: Child, input: ChildStdin, output: Lines<BufReader<Take<ChildStdout>>> },
    Remote { url: String, headers: Vec<(String, String)>, local: bool },
}

pub(super) struct Session {
    wire: Wire,
    seq: u64,
    pub info: Value,
}

impl Session {
    pub async fn connect(g: Given, cwd: &Path, local: bool) -> Reply<Self> {
        let wire = if let Some(url) = g.url {
            let mut headers = vec![("Accept".into(), "application/json, text/event-stream".into())];
            for (k, v, _) in g.headers {
                if matches!(
                    k.to_ascii_lowercase().as_str(),
                    "host"
                        | "connection"
                        | "content-length"
                        | "transfer-encoding"
                        | "mcp-session-id"
                        | "mcp-protocol-version"
                        | "content-type"
                        | "accept"
                ) || v.contains(['\r', '\n'])
                {
                    return Err("Reserved or invalid gateway header");
                }
                headers.push((k, v));
            }
            Wire::Remote { url, headers, local }
        } else {
            let mut cmd = crate::proc::command(Path::new(&g.command.ok_or("Missing program")?));
            cmd.current_dir(cwd)
                .args(g.args)
                .kill_on_drop(true)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            for (k, v, _) in g.env {
                cmd.env(k, v);
            }
            let mut child = cmd.spawn().map_err(|_| "Server did not start")?;
            let input = child.stdin.take().ok_or("No input")?;
            let output = BufReader::new(child.stdout.take().ok_or("No output")?.take(8 << 20)).lines();
            Wire::Local { _child: child, input, output }
        };
        let mut s = Self { wire, seq: 0, info: Value::Null };
        let init = s.rpc("initialize", json!({
            "protocolVersion":VERSION, "clientInfo":{"name":"lumen-next","version":env!("CARGO_PKG_VERSION")},
            "capabilities":{"extensions":{"io.modelcontextprotocol/ui":{"mimeTypes":["text/html;profile=mcp-app"]}}}
        })).await?;
        if let Wire::Remote { headers, .. } = &mut s.wire {
            let v = init["protocolVersion"].as_str().unwrap_or(VERSION);
            if v.len() > 32 || !v.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
                return Err("Invalid MCP version");
            }
            headers.push(("MCP-Protocol-Version".into(), v.into()));
        }
        s.rpc("notifications/initialized", json!({})).await?;
        s.info = init;
        Ok(s)
    }

    pub async fn rpc(&mut self, method: &str, params: Value) -> Reply<Value> {
        let notify = method.starts_with("notifications/");
        let mut msg = json!({"jsonrpc":"2.0","method":method,"params":params});
        if !notify {
            self.seq += 1;
            msg["id"] = self.seq.into();
        }
        let answer = match &mut self.wire {
            Wire::Remote { url, headers, local } => {
                let refs: Vec<_> = headers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
                let a =
                    http::json(url, *local, "POST", &refs, Some(&msg), TIME).await.map_err(|_| "Server unavailable")?;
                if matches!(a.status, 401 | 403) {
                    return Err("Sign in to this server in Skills & MCP");
                }
                if !a.ok() {
                    return Err("Server refused the request");
                }
                if notify {
                    return Ok(Value::Null);
                }
                if method == "initialize"
                    && let Some((_, sid)) = a.headers.iter().find(|(k, _)| k == "mcp-session-id")
                {
                    if sid.len() > 1024 || !sid.bytes().all(|b| b.is_ascii_graphic()) {
                        return Err("Invalid session");
                    }
                    headers.push(("Mcp-Session-Id".into(), sid.clone()));
                }
                rpc_answer(&a.body, self.seq).ok_or("No matching response")?
            }
            Wire::Local { input, output, .. } => {
                input.write_all(format!("{msg}\n").as_bytes()).await.map_err(|_| "Server stopped")?;
                if notify {
                    return Ok(Value::Null);
                }
                loop {
                    let line = output.next_line().await.ok().flatten().ok_or("Server stopped or response too large")?;
                    if let Ok(v) = serde_json::from_str::<Value>(&line)
                        && v["id"] == self.seq
                        && v.get("method").is_none()
                    {
                        break v;
                    }
                }
            }
        };
        answer.get("result").filter(|v| v.is_object()).cloned().ok_or("MCP request failed")
    }

    pub async fn tools(&mut self) -> Reply<Vec<Value>> {
        let mut tools = vec![];
        let mut params = json!({});
        for _ in 0..8 {
            let page = self.rpc("tools/list", params).await?;
            let items = page["tools"].as_array().ok_or("No tool list")?;
            if tools.len() + items.len() > 512 {
                return Err("Too many tools");
            }
            tools.extend(items.iter().cloned());
            let Some(next) = page["nextCursor"].as_str().filter(|s| !s.is_empty()) else { return Ok(tools) };
            params = json!({"cursor":next});
        }
        Err("Too many tool pages")
    }
}
