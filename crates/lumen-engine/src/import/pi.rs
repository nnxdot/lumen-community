//! Pi (IMPORT.md): one JSON Lines file per session in `~/.pi/agent/sessions/<folder>/` (`$PI_CODING_AGENT_DIR/
//! sessions` where that is set), as its own `docs/session.md` describes them. The first line is the header,
//! `{"type": "session", "id", "timestamp", "cwd"}`; then entries, each with `id`, `parentId` and `timestamp`:
//! `message` with `message` {`role` `user`/`assistant`/`toolResult`, `content`: a string or parts `text`, `thinking`,
//! `toolCall` (`id`, `name`, `arguments`), `model`, `stopReason`, `errorMessage`; a result's `toolCallId` and
//! `isError`}, and `session_info` with its `name`. A session is a tree (a branch is an entry whose parent is not the
//! one before it): the branch read is the one that ends with the file's last entry. Every shape here is from Pi's
//! documentation; no real session file was seen. Pi carries a session on by its id in its folder (`--session-id`).

use std::path::{Path, PathBuf};

use lumen_proto::*;
use serde_json::Value;

use super::model::*;
use super::{Source, file_item, files_in};

pub struct Pi {
    root: PathBuf,
}

impl Pi {
    pub fn open(home: &Path, dir: Option<PathBuf>) -> Option<Pi> {
        let root = dir.unwrap_or_else(|| home.join(".pi").join("agent")).join("sessions");
        root.is_dir().then_some(Pi { root })
    }
}

impl Source for Pi {
    fn place(&self) -> String {
        "~/.pi/agent/sessions".into()
    }

    fn items(&mut self) -> Result<Vec<Item>, String> {
        let mut out = vec![];
        for dir in files_in(&self.root)? {
            for f in files_in(&dir).unwrap_or_default() {
                let Some(name) = f.file_name().and_then(|n| n.to_str()) else { continue };
                if !name.ends_with(".jsonl") {
                    continue;
                }
                // `<time>_<id>.jsonl`: the id after the last underscore.
                let stem = name.trim_end_matches(".jsonl");
                let id = stem.rsplit('_').next().unwrap_or(stem).to_string();
                if let Some(it) = file_item(id, &f) {
                    out.push(it);
                }
            }
        }
        Ok(out)
    }

    fn head(&mut self, it: &Item) -> Result<Head, String> {
        use std::io::BufRead;
        let f = std::fs::File::open(it.file.as_ref().ok_or("no file")?).map_err(|e| e.to_string())?;
        let first = std::io::BufReader::new(f).lines().next().and_then(Result::ok).unwrap_or_default();
        let v: Value = serde_json::from_str(&first).unwrap_or(Value::Null);
        Ok(Head { folder: v["cwd"].as_str().map(str::to_string) })
    }

    fn read(&mut self, it: &Item) -> Result<Foreign, String> {
        let text = std::fs::read(it.file.as_ref().ok_or("no file")?).map_err(|e| e.to_string())?;
        read_session(&it.id, &String::from_utf8_lossy(&text))
    }
}

/// One session file as a thread.
pub fn read_session(id: &str, text: &str) -> Result<Foreign, String> {
    let all: Vec<Value> = text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).collect();
    let Some(head) = all.first().filter(|h| h["type"] == "session") else {
        return Err(if text.trim().is_empty() { "empty".into() } else { "no header".into() });
    };
    let sid = head["id"].as_str().unwrap_or(id).to_string();
    let cwd = head["cwd"].as_str().map(str::to_string);
    let mut f = Foreign {
        source_id: id.to_string(),
        folder: cwd.clone(),
        cwd: cwd.clone(),
        agent: "pi".into(),
        created: time_of(&head["timestamp"]),
        session: Some(sid),
        ..Default::default()
    };
    // The branch that ends with the last entry, root first; a file with no parents is read in order.
    let entries = &all[1..];
    let by_id: std::collections::HashMap<&str, usize> =
        entries.iter().enumerate().filter_map(|(i, e)| e["id"].as_str().map(|x| (x, i))).collect();
    let mut path = vec![];
    if entries.iter().any(|e| e.get("parentId").is_some()) {
        let mut at = entries.len().checked_sub(1);
        let mut guard = 0;
        while let Some(i) = at {
            path.push(i);
            guard += 1;
            if guard > entries.len() {
                break;
            }
            at = entries[i]["parentId"].as_str().and_then(|p| by_id.get(p).copied());
        }
        path.reverse();
    } else {
        path = (0..entries.len()).collect();
    }
    let mut t = Turns::new(ImportApp::Pi, id, "pi");
    let dir = cwd.unwrap_or_default();
    for i in path {
        let e = &entries[i];
        let at = time_of(&e["timestamp"]);
        f.updated = f.updated.max(at);
        let key = e["id"].as_str().map(str::to_string).unwrap_or_else(|| format!("e{i}"));
        match e["type"].as_str() {
            Some("session_info") => {
                if let Some(n) = e["name"].as_str() {
                    f.title = Some(n.to_string());
                }
            }
            Some("message") => {
                let m = &e["message"];
                match m["role"].as_str() {
                    Some("user") => t.user(&key, at, &text_of(&m["content"])),
                    Some("assistant") => {
                        let model = m["model"].as_str();
                        if f.model.is_none() {
                            f.model = model.map(str::to_string);
                        }
                        match &m["content"] {
                            Value::Array(parts) => {
                                for (j, p) in parts.iter().enumerate() {
                                    let pk = format!("{key}:{j}");
                                    match p["type"].as_str() {
                                        Some("text") => t.text(&pk, at, p["text"].as_str().unwrap_or(""), model),
                                        Some("toolCall") => t.call(
                                            &pk,
                                            p["id"].as_str().unwrap_or(""),
                                            at,
                                            p["name"].as_str().unwrap_or("tool"),
                                            &p["arguments"],
                                            &dir,
                                        ),
                                        _ => {}
                                    }
                                }
                            }
                            other => t.text(&key, at, &text_of(other), model),
                        }
                        match m["stopReason"].as_str() {
                            Some("error") => {
                                t.fail(&key, at, m["errorMessage"].as_str().unwrap_or("Pi stopped with an error."))
                            }
                            Some("aborted") => t.stopped(&key, at),
                            _ => {}
                        }
                    }
                    Some("toolResult") => t.result(
                        m["toolCallId"].as_str().unwrap_or(""),
                        at,
                        &text_of(&m["content"]),
                        m["isError"].as_bool() == Some(true),
                    ),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    f.entries = t.finish();
    Ok(f)
}
