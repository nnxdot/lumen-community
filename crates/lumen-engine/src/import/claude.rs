//! Claude Code's own history (IMPORT.md): one JSON Lines file per session in `~/.claude/projects/<folder>/`, the
//! folder named for the directory it ran in. Each line is one record: `type` `user` or `assistant` with `message`
//! (`role`, `content`: a string or blocks `text`, `tool_use`, `tool_result`, `thinking`), `uuid`, `timestamp`,
//! `cwd`, `sessionId`; `isSidechain` lines are a sub-agent's own and `isMeta` lines Claude Code's, neither hers;
//! `custom-title` and `summary` lines name the session. A sub-agent's transcript (`agent-*.jsonl`) is not a thread.
//! Claude Code carries a session on by its id in the folder it ran in (`--resume`).

use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};

use lumen_proto::*;
use serde_json::Value;

use super::model::*;
use super::{Source, file_item, files_in};

pub struct Claude {
    root: PathBuf,
}

impl Claude {
    pub fn open(home: &Path) -> Option<Claude> {
        let root = home.join(".claude").join("projects");
        root.is_dir().then_some(Claude { root })
    }
}

impl Source for Claude {
    fn place(&self) -> String {
        "~/.claude/projects".into()
    }

    fn items(&mut self) -> Result<Vec<Item>, String> {
        let mut out = vec![];
        for dir in files_in(&self.root)? {
            if !dir.is_dir() {
                continue;
            }
            for f in files_in(&dir).unwrap_or_default() {
                let name = f.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !name.ends_with(".jsonl") || name.starts_with("agent-") {
                    continue;
                }
                let id = name.trim_end_matches(".jsonl").to_string();
                if let Some(it) = file_item(id, &f) {
                    out.push(it);
                }
            }
        }
        Ok(out)
    }

    fn head(&mut self, it: &Item) -> Result<Head, String> {
        let f = std::fs::File::open(it.file.as_ref().ok_or("no file")?).map_err(|e| e.to_string())?;
        for line in BufReader::new(f).lines().take(200) {
            let Ok(line) = line else { break };
            if !line.contains("\"cwd\"") {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<Value>(&line)
                && let Some(c) = v["cwd"].as_str()
            {
                return Ok(Head { folder: Some(c.to_string()) });
            }
        }
        Ok(Head::default())
    }

    fn read(&mut self, it: &Item) -> Result<Foreign, String> {
        let text = std::fs::read(it.file.as_ref().ok_or("no file")?).map_err(|e| e.to_string())?;
        read_session(&it.id, &String::from_utf8_lossy(&text))
    }
}

/// One session's lines as a thread. Lines that do not read are passed over; a file with none that does is an error.
pub fn read_session(id: &str, text: &str) -> Result<Foreign, String> {
    let mut f = Foreign {
        source_id: id.to_string(),
        agent: "claude".into(),
        session: Some(id.to_string()),
        ..Default::default()
    };
    let mut t = Turns::new(ImportApp::Claude, id, "claude");
    let (mut good, mut bad) = (0u32, 0u32);
    let mut custom: Option<String> = None;
    let mut summary: Option<String> = None;
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            bad += 1;
            continue;
        };
        good += 1;
        let at = time_of(&v["timestamp"]);
        if at > 0 {
            if f.created == 0 || at < f.created {
                f.created = at;
            }
            f.updated = f.updated.max(at);
        }
        if f.cwd.is_none()
            && let Some(c) = v["cwd"].as_str()
        {
            f.cwd = Some(c.to_string());
        }
        let kind = v["type"].as_str().unwrap_or("");
        match kind {
            "custom-title" => {
                if let Some(c) = v["customTitle"].as_str() {
                    custom = Some(c.to_string());
                }
                continue;
            }
            "summary" => {
                if let Some(c) = v["summary"].as_str() {
                    summary = Some(c.to_string());
                }
                continue;
            }
            "user" | "assistant" => {}
            _ => continue,
        }
        if v["isSidechain"].as_bool() == Some(true) || v["isMeta"].as_bool() == Some(true) {
            continue;
        }
        let key = v["uuid"].as_str().map(str::to_string).unwrap_or_else(|| format!("L{n}"));
        let msg = &v["message"];
        let cwd = f.cwd.clone().unwrap_or_default();
        if kind == "user" {
            let mut words = vec![];
            match &msg["content"] {
                Value::String(s) => words.push(s.clone()),
                Value::Array(blocks) => {
                    for b in blocks {
                        match b["type"].as_str() {
                            Some("text") => words.push(b["text"].as_str().unwrap_or("").to_string()),
                            Some("tool_result") => t.result(
                                b["tool_use_id"].as_str().unwrap_or(""),
                                at,
                                &text_of(&b["content"]),
                                b["is_error"].as_bool() == Some(true),
                            ),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            let said = words.join("\n");
            let said = said.trim();
            if said.starts_with("[Request interrupted") {
                t.stopped(&key, at);
            } else if let Some(cmd) = slash_command(said) {
                t.user(&key, at, &cmd);
            } else if !said.is_empty()
                && !said.starts_with("<local-command")
                && !said.starts_with("<system-reminder>")
                && !said.starts_with("Caveat:")
            {
                t.user(&key, at, said);
            }
            continue;
        }
        // An assistant line: one or more of its message's blocks.
        let model = msg["model"].as_str().filter(|m| !m.starts_with('<'));
        if v["isApiErrorMessage"].as_bool() == Some(true) {
            t.fail(&key, at, &text_of(&msg["content"]));
            continue;
        }
        if let Value::Array(blocks) = &msg["content"] {
            for (i, b) in blocks.iter().enumerate() {
                let bk = format!("{key}:{i}");
                match b["type"].as_str() {
                    Some("text") => t.text(&bk, at, b["text"].as_str().unwrap_or(""), model),
                    Some("tool_use") => {
                        t.call(
                            &bk,
                            b["id"].as_str().unwrap_or(""),
                            at,
                            b["name"].as_str().unwrap_or("tool"),
                            &b["input"],
                            &cwd,
                        );
                        if let Some(m) = model {
                            t.model(&bk, at, m);
                        }
                    }
                    _ => {}
                }
            }
        } else if let Some(s) = msg["content"].as_str() {
            t.text(&key, at, s, model);
        }
    }
    if good == 0 && bad > 0 {
        return Err("no line reads".into());
    }
    f.title = custom.or(summary);
    f.folder = f.cwd.clone();
    f.entries = t.finish();
    Ok(f)
}

/// A slash command she typed, as Claude Code records it (`<command-name>/review</command-name>…`): the command.
fn slash_command(s: &str) -> Option<String> {
    let start = s.find("<command-name>")? + "<command-name>".len();
    let end = s[start..].find("</command-name>")? + start;
    let name = s[start..end].trim();
    let args = s
        .find("<command-args>")
        .and_then(|a| {
            let a = a + "<command-args>".len();
            s[a..].find("</command-args>").map(|e| s[a..a + e].trim().to_string())
        })
        .unwrap_or_default();
    Some(if args.is_empty() { name.to_string() } else { format!("{name} {args}") })
}
