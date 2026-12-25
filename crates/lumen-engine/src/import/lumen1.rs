//! Old Lumen (Lumen 1.x, IMPORT.md): its engine (`Server/lumen-server.py`) keeps everything in `~/.lumen-server/
//! workspace/` on a Mac, a PC and Linux alike: `workspace.json` holds `projects` (`id`, `name`, `path`; `isChats` for
//! its project of chats with no folder), and `threads/<id>.json` one thread each as `{"thread": {…}}` with `id`,
//! `projectID`, `title`, `provider` (`claudeCode`, `codex`, `opencode`, `cursor`, `antigravity`, `muse`), `model`,
//! `sessionID` (the agent's own), `createdAt` and `updatedAt` (seconds since 2001, Swift's reference date), `sideOf`
//! (a side chat) and `messages`: each `id`, `role` (`user`, `assistant`, `bot`), `createdAt` and `blocks`, every block
//! one key with its value under `_0`: `text` (`text`), `thinking`, `tool` (`id`, `name`, `input`, `status`
//! `running`/`success`/`failure`, `startedAt`, `finishedAt`, `output`), `error` (`text`), `attachment`. When a thread's
//! file does not read, its last safe copy (`<id>.json.prev`) is read instead, as old Lumen itself does.

use std::path::{Path, PathBuf};

use lumen_proto::*;
use serde_json::Value;

use super::model::*;
use super::{Source, file_item, files_in};

/// Swift's reference date, 2001-01-01, in Unix seconds.
const APPLE_EPOCH: f64 = 978_307_200.0;

pub struct Lumen1 {
    root: PathBuf,
    /// Project id → its folder; `None` for its chats with no folder.
    projects: std::collections::HashMap<String, Option<String>>,
}

impl Lumen1 {
    pub fn open(home: &Path) -> Option<Lumen1> {
        let root = home.join(".lumen-server").join("workspace");
        if !root.join("threads").is_dir() {
            return None;
        }
        let mut projects = std::collections::HashMap::new();
        if let Ok(text) = std::fs::read_to_string(root.join("workspace.json"))
            && let Ok(v) = serde_json::from_str::<Value>(&text)
        {
            for p in v["projects"].as_array().cloned().unwrap_or_default() {
                if let Some(id) = p["id"].as_str() {
                    let path = (p["isChats"].as_bool() != Some(true))
                        .then(|| p["path"].as_str().map(str::to_string))
                        .flatten();
                    projects.insert(id.to_string(), path.filter(|x| !x.is_empty()));
                }
            }
        }
        Some(Lumen1 { root, projects })
    }

    fn record(&self, it: &Item) -> Result<Value, String> {
        let path = it.file.as_ref().ok_or("no file")?;
        let read = |p: &Path| -> Option<Value> {
            let v: Value = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
            v["thread"]["messages"].is_array().then_some(v)
        };
        read(path)
            .or_else(|| read(&PathBuf::from(format!("{}.prev", path.display()))))
            .ok_or_else(|| "the thread's file does not read".to_string())
    }
}

/// Seconds since 2001 as Unix milliseconds.
fn swift_ms(v: &Value) -> Time {
    v.as_f64().map(|s| ((s + APPLE_EPOCH) * 1000.0) as i64).unwrap_or(0)
}

impl Source for Lumen1 {
    fn place(&self) -> String {
        "~/.lumen-server/workspace".into()
    }

    fn items(&mut self) -> Result<Vec<Item>, String> {
        let mut out = vec![];
        let mut seen = std::collections::HashSet::new();
        for f in files_in(&self.root.join("threads"))? {
            let name = f.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            let stem = name.strip_suffix(".json").or_else(|| name.strip_suffix(".json.prev"));
            let Some(stem) = stem else { continue };
            if !seen.insert(stem.to_string()) {
                continue;
            }
            // The file itself where it is there; its safe copy only when it is not.
            let main = self.root.join("threads").join(format!("{stem}.json"));
            let at = if main.is_file() { main } else { f.clone() };
            if let Some(mut it) = file_item(stem.to_string(), &at) {
                it.file = Some(self.root.join("threads").join(format!("{stem}.json")));
                out.push(it);
            }
        }
        Ok(out)
    }

    fn head(&mut self, it: &Item) -> Result<Head, String> {
        let v = self.record(it)?;
        Ok(Head { folder: self.folder_of(&v["thread"]) })
    }

    fn read(&mut self, it: &Item) -> Result<Foreign, String> {
        let v = self.record(it)?;
        let th = &v["thread"];
        let id = th["id"].as_str().unwrap_or(&it.id).to_string();
        let agent = agent_of(th["provider"].as_str().unwrap_or("claudeCode"));
        let folder = self.folder_of(th);
        let mut f = Foreign {
            source_id: id.clone(),
            title: th["title"].as_str().map(str::to_string),
            folder: folder.clone(),
            cwd: folder.clone(),
            agent: agent.clone(),
            model: th["model"].as_str().filter(|m| !m.is_empty()).map(str::to_string),
            created: swift_ms(&th["createdAt"]),
            updated: swift_ms(&th["updatedAt"]),
            session: th["sessionID"].as_str().filter(|s| !s.is_empty()).map(str::to_string),
            side: th["sideOf"].is_string() || th["sideOf"].is_object(),
            entries: vec![],
        };
        let cwd = folder.unwrap_or_default();
        let mut t = Turns::new(ImportApp::Lumen, &id, &agent);
        for (n, m) in th["messages"].as_array().cloned().unwrap_or_default().iter().enumerate() {
            let key = m["id"].as_str().map(str::to_string).unwrap_or_else(|| format!("m{n}"));
            let at = swift_ms(&m["createdAt"]);
            let blocks = m["blocks"].as_array().cloned().unwrap_or_default();
            match m["role"].as_str() {
                Some("user") => {
                    let words: Vec<&str> = blocks.iter().filter_map(|b| b["text"]["_0"]["text"].as_str()).collect();
                    t.user(&key, at, &words.join("\n\n"));
                }
                Some("assistant") => {
                    for (i, b) in blocks.iter().enumerate() {
                        let bk = format!("{key}:{i}");
                        if let Some(w) = b["text"]["_0"]["text"].as_str() {
                            t.text(&bk, at, w, f.model.as_deref());
                        } else if let Some(c) = b.get("tool").map(|x| &x["_0"]) {
                            let call = c["id"].as_str().unwrap_or(&bk).to_string();
                            let started = swift_ms(&c["startedAt"]);
                            t.call(
                                &bk,
                                &call,
                                if started > 0 { started } else { at },
                                c["name"].as_str().unwrap_or("tool"),
                                &c["input"],
                                &cwd,
                            );
                            match c["status"].as_str() {
                                Some("running") => {}
                                status => t.result(
                                    &call,
                                    swift_ms(&c["finishedAt"]),
                                    &text_of(&c["output"]),
                                    status == Some("failure"),
                                ),
                            }
                        } else if let Some(e) = b["error"]["_0"]["text"].as_str() {
                            t.fail(&bk, at, e);
                        }
                    }
                }
                _ => {}
            }
        }
        f.entries = t.finish();
        if f.updated == 0 {
            f.updated = f.entries.iter().filter_map(entry_at).max().unwrap_or(it.at);
        }
        if f.created == 0 {
            f.created = f.entries.iter().filter_map(entry_at).min().unwrap_or(f.updated);
        }
        Ok(f)
    }
}

impl Lumen1 {
    fn folder_of(&self, th: &Value) -> Option<String> {
        th["projectID"].as_str().and_then(|p| self.projects.get(p).cloned().flatten())
    }
}

fn entry_at(e: &Entry) -> Option<Time> {
    match e {
        Entry::User(u) => Some(u.at),
        Entry::Agent(a) => Some(a.at),
        _ => None,
    }
    .filter(|t| *t > 0)
}
