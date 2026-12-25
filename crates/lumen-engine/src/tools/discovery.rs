//! Read-only inventory. No client-supplied paths, config expansion, provider writes or program launches.
use crate::engine::{ApiError, ApiResult, Engine};
use lumen_proto::*;
use serde_json::Value;
use std::{fs, io::Read, path::Path};

impl Engine {
    pub(crate) async fn mcp_discover(&self, p: McpDiscoverParams) -> ApiResult<Value> {
        let home = self
            .import_home
            .clone()
            .or_else(|| if self.agent_registry_standins_only { None } else { crate::agents::line_turn::user_home() });
        tokio::task::spawn_blocking(move || {
            let mut out = McpDiscoverReply::default();
            if let Some(home) = home {
                discover(&home, p.skill.as_deref(), &mut out);
            }
            if p.skill.is_some() && out.body.is_none() {
                return Err(ApiError::not_found("Skill no longer installed"));
            }
            Ok(serde_json::to_value(out).expect("inventory"))
        })
        .await
        .map_err(|_| ApiError::bad("Could not scan installed skills"))?
    }
}

fn read(path: &Path, limit: u64) -> Option<String> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    let mut text = String::new();
    fs::File::open(path).ok()?.take(limit + 1).read_to_string(&mut text).ok()?;
    (text.len() as u64 <= limit).then_some(text)
}

fn discover(home: &Path, skill: Option<&str>, out: &mut McpDiscoverReply) {
    let mut budget = 6000;
    for (source, dir) in [
        ("Shared", ".agents/skills"),
        ("Codex", ".codex/skills"),
        ("Claude Code", ".claude/skills"),
        ("OpenCode", ".config/opencode/skills"),
        ("Cursor", ".cursor/skills"),
        ("Gemini", ".gemini/skills"),
        ("Pi", ".pi/agent/skills"),
        ("Antigravity", ".gemini/antigravity/skills"),
        ("Codex plugins", ".codex/plugins/cache"),
        ("Claude plugins", ".claude/plugins/cache"),
    ] {
        let root = home.join(dir);
        if !root.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            continue;
        }
        let mut stack = vec![(root, 0)];
        while let Some((folder, depth)) = stack.pop() {
            if budget == 0 || out.skills.len() >= 500 {
                break;
            }
            let file = folder.join("SKILL.md");
            if let Some(body) = read(&file, 256 * 1024) {
                let path = file.strip_prefix(home).unwrap_or(&file).to_string_lossy().into_owned();
                let hash = ring::digest::digest(&ring::digest::SHA256, path.as_bytes());
                let id =
                    format!("skill_{}", hash.as_ref()[..12].iter().map(|b| format!("{b:02x}")).collect::<String>());
                if let Some(wanted) = skill {
                    if wanted == id {
                        out.body = Some(body);
                        return;
                    }
                } else {
                    let fallback = folder.file_name().and_then(|s| s.to_str()).unwrap_or("Skill");
                    let (name, description) = metadata(&body, fallback);
                    out.skills.push(InstalledSkill { id, source: source.into(), path, name, description });
                }
                continue;
            }
            if depth == 7 {
                continue;
            }
            let Ok(entries) = fs::read_dir(folder) else { continue };
            for entry in entries.flatten().take(budget) {
                budget -= 1;
                if entry.file_type().is_ok_and(|t| t.is_dir())
                    && !matches!(entry.file_name().to_str(), Some("node_modules" | ".git" | "target" | "dist"))
                {
                    stack.push((entry.path(), depth + 1));
                }
            }
        }
    }
    if skill.is_some() {
        return;
    }
    out.skills.sort_by_key(|s| s.name.to_lowercase());
    for (source, path) in [
        ("Codex", ".codex/config.toml"),
        ("Claude Code", ".claude.json"),
        ("Cursor", ".cursor/mcp.json"),
        ("Gemini", ".gemini/settings.json"),
        ("OpenCode", ".config/opencode/opencode.json"),
        ("Claude Desktop", "Library/Application Support/Claude/claude_desktop_config.json"),
        ("Claude Desktop", "AppData/Roaming/Claude/claude_desktop_config.json"),
        ("VS Code", ".config/Code/User/mcp.json"),
        ("VS Code", "Library/Application Support/Code/User/mcp.json"),
        ("VS Code", "AppData/Roaming/Code/User/mcp.json"),
        ("Antigravity", ".gemini/antigravity/mcp_config.json"),
    ] {
        let Some(raw) = read(&home.join(path), 2 << 20) else { continue };
        let config = if path.ends_with(".toml") {
            toml::from_str::<Value>(&raw).ok()
        } else {
            serde_json::from_str::<Value>(&raw).ok()
        };
        let Some(config) = config else { continue };
        let map = ["mcpServers", "mcp_servers", "mcp", "servers"].iter().find_map(|k| config[*k].as_object());
        for (name, spec) in map.into_iter().flatten().take(100) {
            if let Some(c) = candidate(source, name, spec) {
                out.candidates.push(c);
            }
        }
    }
}

fn metadata(body: &str, fallback: &str) -> (String, String) {
    let mut lines = body.trim_start_matches('\u{feff}').lines();
    let mut name = fallback.to_owned();
    let mut desc = String::new();
    if lines.next().map(str::trim) == Some("---") {
        let mut continuation = false;
        for line in lines.take(100) {
            if line.trim() == "---" {
                break;
            }
            if continuation && line.starts_with(' ') {
                desc.push(' ');
                desc.push_str(line.trim());
                continue;
            }
            continuation = false;
            if let Some((key, value)) = line.split_once(':') {
                let v = value.trim().trim_matches(['\'', '"']);
                if key == "name" && !v.is_empty() {
                    name = v.into();
                }
                if key == "description" {
                    continuation = true;
                    if !matches!(v, ">" | "|" | ">-" | "|-") {
                        desc = v.into();
                    }
                }
            }
        }
    }
    (name.chars().take(120).collect(), desc.trim().chars().take(600).collect())
}

// Keep only the program and common package-launch forms. Arbitrary argv, env, header values,
// query strings and credentials may contain tokens. Ask the person to supply those in the editor.
fn candidate(source: &str, name: &str, spec: &Value) -> Option<McpCandidate> {
    let mut server =
        McpServerPut { name: name.chars().take(80).collect(), on: false, gateway: Some(true), ..Default::default() };
    let mut omitted = false;
    let http = spec.get("url").or_else(|| spec.get("httpUrl")).and_then(Value::as_str);
    if let Some(url) = http {
        server.transport = Some(McpTransport::Http);
        if url.starts_with("https://")
            && !url.contains(['?', '#', '@', '$', '{'])
            && crate::bots::channels::http::parse(url).is_ok()
            && url.len() <= 2048
        {
            server.url = Some(url.into());
        } else {
            omitted = true;
        }
    } else {
        let cmd = &spec["command"];
        let program = cmd.as_str().or_else(|| cmd.get(0)?.as_str())?;
        server.transport = Some(McpTransport::Stdio);
        if program.len() <= 512 && !program.contains(['\n', '\r', '$', '=', '"', '\'']) {
            server.command = Some(program.into());
        } else {
            omitted = true;
        }
        let args =
            cmd.as_array().map(|a| &a[1..]).or_else(|| spec["args"].as_array().map(Vec::as_slice)).unwrap_or_default();
        let mut package = matches!(program, "npx" | "npx.cmd" | "uvx" | "bunx");
        for arg in args {
            let Some(a) = arg.as_str() else {
                omitted = true;
                break;
            };
            if !package
                || a.len() > 160
                || !a.chars().all(|c| c.is_ascii_alphanumeric() || "-_./@".contains(c))
                || (a.starts_with('-') && !matches!(a, "-y" | "--yes"))
            {
                omitted = true;
                break;
            }
            if !a.starts_with('-') {
                package = false;
            }
            server.args.push(a.into());
        }
    }
    let keys = if http.is_some() { ["headers", "http_headers"] } else { ["env", "environment"] };
    for k in keys {
        if let Some(values) = spec[k].as_object() {
            for key in values.keys().take(32) {
                omitted = true;
                let field = McpValue { key: key.chars().take(120).collect(), value: None, secret: true, set: false };
                if http.is_some() {
                    server.headers.push(field);
                } else {
                    server.env.push(field);
                }
            }
        }
    }
    omitted |= ["bearer_token_env_var", "env_http_headers", "oauth", "cwd"].iter().any(|k| spec.get(*k).is_some());
    Some(McpCandidate { source: source.into(), server, omitted })
}
