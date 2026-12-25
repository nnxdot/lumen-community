//! Only locally decoded PNGs enter the provider protocol. No Discord URLs,
//! local filenames, saved sessions, bot tools or filesystem capabilities.
use super::*;

async fn blocks(base: &str, prompt: &str, images: &[String]) -> Option<Vec<Value>> {
    let mut content = vec![json!({"type":"text","text":prompt})];
    for path in images {
        let bytes = tokio::fs::read(path).await.ok()?;
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.len() > 5 * 1024 * 1024 {
            return None;
        }
        let data = crate::util::b64_encode(&bytes);
        content.push(if base == "claude" {
            json!({"type":"image","source":{"type":"base64","media_type":"image/png","data":data}})
        } else {
            json!({"type":"image","mimeType":"image/png","data":data})
        });
    }
    Some(content)
}

pub(super) async fn claude(prompt: &str, images: &[String]) -> Option<String> {
    let content = blocks("claude", prompt, images).await?;
    Some(
        json!({"type":"user","message":{"role":"user","content":content},"parent_tool_use_id":null,"session_id":""})
            .to_string(),
    )
}

// A single-use ACP client. It never serves a permission, terminal or file
// request, and discards the turn on any tool activity.
struct Session {
    child: AgentChild,
    budget: usize,
    session: Option<String>,
    text: String,
}

fn update(event: &Value, session: Option<&str>, answering: bool, text: &mut String) -> Option<()> {
    let params = &event["params"];
    if event.get("id").is_some()
        || event["method"] != "session/update"
        || session.is_some_and(|s| params["sessionId"] != s)
    {
        return None;
    }
    let u = &params["update"];
    match u["sessionUpdate"].as_str()? {
        "agent_message_chunk" if answering && u["content"]["type"] == "text" => {
            text.push_str(u["content"]["text"].as_str()?)
        }
        "available_commands_update"
        | "agent_thought_chunk"
        | "usage_update"
        | "session_info_update"
        | "user_message_chunk"
        | "config_option_update"
        | "plan" => (),
        "current_mode_update" if !answering || u["currentModeId"] == "plan" => (),
        _ => return None,
    }
    Some(())
}

impl Session {
    async fn call(&mut self, id: u64, method: &str, params: Value) -> Option<Value> {
        self.child.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}).to_string());
        while let Some(line) = self.child.next_line().await {
            self.budget = self.budget.checked_sub(line.len() + 1)?;
            let v: Value = serde_json::from_str(&line).ok()?;
            if v["jsonrpc"] != "2.0" {
                return None;
            }
            if v.get("id").is_some() {
                if v["id"] != id || v.get("method").is_some() || v.get("error").is_some() {
                    return None;
                }
                return v.get("result").filter(|r| r.is_object()).cloned();
            }
            update(&v, self.session.as_deref(), method == "session/prompt", &mut self.text)?;
        }
        None
    }
}

pub(super) async fn agy(
    exe: &Path,
    cwd: &Path,
    model: Option<&str>,
    prompt: &str,
    images: &[String],
) -> Option<String> {
    // --settings is a global flag and must come before the acp subcommand.
    let args = [
        "--settings",
        AGY_SETTINGS,
        "acp",
        "--include-default-customizations=false",
        "--disable-telemetry",
        "--sandbox",
    ]
    .map(str::to_owned);
    let child = AgentChild::start(exe, &args, cwd, &super::super::env()).await.ok()?;
    let mut s = Session { child, budget: 2 * 1024 * 1024, session: None, text: String::new() };
    let init = s
        .call(
            1,
            "initialize",
            json!({"protocolVersion":1,"clientCapabilities":{},"clientInfo":{"name":"lumen","version":"47"}}),
        )
        .await?;
    if init["agentCapabilities"]["promptCapabilities"]["image"] != true {
        return None;
    }
    let new = s.call(2, "session/new", json!({"cwd":cwd,"mcpServers":[]})).await?;
    let sid = new["sessionId"].as_str().filter(|s| !s.is_empty())?;
    s.session = Some(sid.to_owned());
    if let Some(m) = model.filter(|m| !m.is_empty()) {
        let (id, choices) = crate::agents::acp::config_option(&new, "model")?;
        if !choices.iter().any(|id| id == m) {
            return None;
        }
        s.call(3, "session/set_config_option", json!({"sessionId":sid,"configId":id,"value":m})).await?;
    }
    s.call(4, "session/set_mode", json!({"sessionId":sid,"modeId":"plan"})).await?;
    let content = blocks("antigravity", prompt, images).await?;
    let end = s.call(5, "session/prompt", json!({"sessionId":sid,"prompt":content})).await?;
    s.child.close_input();
    if end["stopReason"] != "end_turn" || s.text.trim().is_empty() {
        return None;
    }
    Some(s.text.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_tools_permissions_or_other_sessions() {
        let mut text = String::new();
        let mut v = json!({"method":"session/update","params":{"sessionId":"mine","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"answer"}}}});
        update(&v, Some("mine"), true, &mut text).unwrap();
        assert!(update(&v, Some("other"), true, &mut text).is_none());
        assert!(update(&v, Some("mine"), false, &mut text).is_none());
        for event in ["tool_call", "tool_call_update", "agent_thought_chunk"] {
            v["params"]["update"]["sessionUpdate"] = json!(event);
            assert_eq!(update(&v, Some("mine"), true, &mut text).is_some(), event == "agent_thought_chunk");
        }
        v["method"] = json!("session/request_permission");
        assert!(update(&v, Some("mine"), true, &mut text).is_none());
        assert_eq!(text, "answer");
    }

    #[tokio::test]
    async fn inline_png_without_path() {
        let dir = Scratch::new(&std::env::temp_dir());
        let path = dir.0.join("private.png");
        image::RgbImage::new(2, 2).save(&path).unwrap();
        let files = [path.to_str().unwrap().to_owned()];
        let c = claude("question", &files).await.unwrap();
        assert!(!c.contains("private.png"));
        let c: Value = serde_json::from_str(&c).unwrap();
        let a = blocks("antigravity", "question", &files).await.unwrap();
        assert_eq!(a[1]["mimeType"], "image/png");
        assert_eq!(c["message"]["content"][1]["source"]["data"], a[1]["data"]);
        assert!(a[1]["data"].as_str().unwrap().starts_with("iVBOR"));
    }
}
