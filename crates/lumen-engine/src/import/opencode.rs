//! OpenCode (IMPORT.md): its sessions are in one SQLite database, `~/.local/share/opencode/opencode.db` (the same
//! place on a Mac, a PC and Linux; `$XDG_DATA_HOME/opencode` where that is set), in use while OpenCode runs, so it is
//! read from a copy (`Copied`). Two shapes, by table and column only:
//! - newer: `session_v2` (`id`, `parent_id`, `directory`, `title`, `time_created`, `time_updated`, ms) and
//!   `session_message` (`session_id`, `type` `user`/`assistant`/…, `seq`, `time_created`, `data`): a user's `text`;
//!   an assistant's `model` {`id`} and `content`, parts `text` (`text`), `reasoning`, `tool` (`id`, `name`, `state`
//!   {`status` `completed`/`error`, `input`, `content`, `error`}, `time`), and its `error`.
//! - older: `session` (the same columns), `message` (`id`, `session_id`, `time_created`, `data`: `role`, `modelID`,
//!   `error`) and `part` (`message_id`, `time_created`, `data`: `type` `text`/`tool`/…, `text`, `tool`, `callID`,
//!   `state` {`status`, `input`, `output`, `error`}).
//!
//! A session with a parent is a sub-agent's, not a thread. OpenCode carries a session on by its id (`run -s`).

use std::path::{Path, PathBuf};

use lumen_proto::*;
use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;

use super::model::*;
use super::{Copied, Source};

pub struct OpenCode {
    db: Option<(Copied, Connection, bool)>,
    file: PathBuf,
    scratch: PathBuf,
}

impl OpenCode {
    pub fn open(home: &Path, scratch: &Path, xdg: Option<PathBuf>) -> Option<OpenCode> {
        let base = xdg.unwrap_or_else(|| home.join(".local").join("share"));
        let file = base.join("opencode").join("opencode.db");
        file.is_file().then(|| OpenCode { db: None, file, scratch: scratch.to_path_buf() })
    }

    /// The copy, and whether it has the newer tables.
    fn db(&mut self) -> Result<(&Connection, bool), String> {
        if self.db.is_none() {
            let (c, db) = Copied::open(&self.file, &self.scratch)?;
            let count =
                |t: &str| -> i64 { db.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0)).unwrap_or(-1) };
            let (v2, v1) = (count("session_v2"), count("session"));
            if v2 < 0 && v1 < 0 {
                return Err("newer".into());
            }
            let newer = v2 > 0 || v1 <= 0;
            self.db = Some((c, db, newer));
        }
        let (_, db, newer) = self.db.as_ref().expect("opened");
        Ok((db, *newer))
    }
}

fn data(s: Option<String>) -> Value {
    s.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)
}

impl Source for OpenCode {
    fn place(&self) -> String {
        "~/.local/share/opencode".into()
    }

    fn items(&mut self) -> Result<Vec<Item>, String> {
        let (db, newer) = self.db()?;
        let table = if newer { "session_v2" } else { "session" };
        let mut st = db
            .prepare(&format!("SELECT id, time_updated FROM {table} WHERE parent_id IS NULL"))
            .map_err(|e| e.to_string())?;
        let rows = st
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?)))
            .map_err(|e| e.to_string())?;
        let out: Vec<Item> = rows
            .filter_map(Result::ok)
            .map(|(id, up)| Item {
                id,
                at: time_of(&serde_json::json!(up.unwrap_or(0))),
                mark: up.unwrap_or(0).to_string(),
                file: None,
            })
            .collect();
        Ok(out)
    }

    fn head(&mut self, it: &Item) -> Result<Head, String> {
        let (db, newer) = self.db()?;
        let table = if newer { "session_v2" } else { "session" };
        let dir: Option<String> = db
            .query_row(&format!("SELECT directory FROM {table} WHERE id = ?1"), [&it.id], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?
            .flatten();
        Ok(Head { folder: dir.filter(|d| !d.is_empty()) })
    }

    fn read(&mut self, it: &Item) -> Result<Foreign, String> {
        let (db, newer) = self.db()?;
        let table = if newer { "session_v2" } else { "session" };
        let (title, dir, created, updated): (Option<String>, Option<String>, Option<i64>, Option<i64>) = db
            .query_row(
                &format!("SELECT title, directory, time_created, time_updated FROM {table} WHERE id = ?1"),
                [&it.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .map_err(|e| e.to_string())?;
        let dir = dir.filter(|d| !d.is_empty());
        let mut f = Foreign {
            source_id: it.id.clone(),
            title,
            folder: dir.clone(),
            cwd: dir.clone(),
            agent: "opencode".into(),
            created: time_of(&serde_json::json!(created.unwrap_or(0))),
            updated: time_of(&serde_json::json!(updated.unwrap_or(0))),
            session: Some(it.id.clone()),
            ..Default::default()
        };
        let cwd = dir.unwrap_or_default();
        let mut t = Turns::new(ImportApp::Opencode, &it.id, "opencode");
        if newer {
            let mut st = db
                .prepare_cached("SELECT id, type, time_created, data FROM session_message WHERE session_id = ?1 ORDER BY seq, time_created")
                .map_err(|e| e.to_string())?;
            let rows: Vec<(String, String, Option<i64>, Value)> = st
                .query_map([&it.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, data(r.get(3)?))))
                .map_err(|e| e.to_string())?
                .filter_map(Result::ok)
                .collect();
            for (key, kind, at, d) in rows {
                let at = time_of(&serde_json::json!(at.unwrap_or(0))).max(time_of(&d["time"]["created"]));
                match kind.as_str() {
                    "user" => t.user(&key, at, d["text"].as_str().unwrap_or("")),
                    "assistant" => {
                        let model = d["model"]["id"].as_str().map(str::to_string);
                        if f.model.is_none() {
                            f.model.clone_from(&model);
                        }
                        for (i, p) in d["content"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                            let pk = format!("{key}:{i}");
                            part(&mut t, &pk, at, p, model.as_deref(), &cwd);
                        }
                        if !d["error"].is_null() {
                            t.fail(&key, at, &error_words(&d["error"]));
                        }
                        t.touch(time_of(&d["time"]["completed"]));
                    }
                    _ => {}
                }
            }
        } else {
            let mut st = db
                .prepare_cached(
                    "SELECT id, time_created, data FROM message WHERE session_id = ?1 ORDER BY time_created, id",
                )
                .map_err(|e| e.to_string())?;
            let msgs: Vec<(String, Option<i64>, Value)> = st
                .query_map([&it.id], |r| Ok((r.get(0)?, r.get(1)?, data(r.get(2)?))))
                .map_err(|e| e.to_string())?
                .filter_map(Result::ok)
                .collect();
            let mut ps = db
                .prepare_cached("SELECT id, data FROM part WHERE message_id = ?1 ORDER BY time_created, id")
                .map_err(|e| e.to_string())?;
            for (key, at, m) in msgs {
                let at = time_of(&serde_json::json!(at.unwrap_or(0))).max(time_of(&m["time"]["created"]));
                let parts: Vec<(String, Value)> = ps
                    .query_map([&key], |r| Ok((r.get(0)?, data(r.get(1)?))))
                    .map_err(|e| e.to_string())?
                    .filter_map(Result::ok)
                    .collect();
                if m["role"] == "user" {
                    let words: Vec<String> = parts
                        .iter()
                        .filter(|(_, p)| p["type"] == "text" && p["synthetic"] != true)
                        .filter_map(|(_, p)| p["text"].as_str().map(str::to_string))
                        .collect();
                    t.user(&key, at, &words.join("\n"));
                    continue;
                }
                let model = m["modelID"].as_str().map(str::to_string);
                if f.model.is_none() {
                    f.model.clone_from(&model);
                }
                for (pk, p) in &parts {
                    // The older parts keep a tool's words in `output` and its id in `callID`.
                    let mut p = p.clone();
                    if p["type"] == "tool" {
                        p["name"] = p["tool"].clone();
                        p["id"] = p["callID"].clone();
                        p["state"]["content"] = p["state"]["output"].clone();
                    }
                    part(&mut t, pk, at, &p, model.as_deref(), &cwd);
                }
                if !m["error"].is_null() {
                    t.fail(&key, at, &error_words(&m["error"]));
                }
                t.touch(time_of(&m["time"]["completed"]));
            }
        }
        f.entries = t.finish();
        Ok(f)
    }
}

/// One part of an assistant's message.
fn part(t: &mut Turns, key: &str, at: Time, p: &Value, model: Option<&str>, cwd: &str) {
    match p["type"].as_str() {
        Some("text") => t.text(key, at, p["text"].as_str().unwrap_or(""), model),
        Some("tool") => {
            let call = p["id"].as_str().unwrap_or(key).to_string();
            let st = &p["state"];
            let start = time_of(&p["time"]["start"]).max(time_of(&st["time"]["start"]));
            t.call(
                key,
                &call,
                if start > 0 { start } else { at },
                p["name"].as_str().unwrap_or("tool"),
                &st["input"],
                cwd,
            );
            match st["status"].as_str() {
                Some("pending") | Some("running") => {}
                status => {
                    let end = time_of(&p["time"]["end"]).max(time_of(&st["time"]["end"]));
                    let failed = status == Some("error");
                    let words = if failed && !st["error"].is_null() {
                        error_words(&st["error"])
                    } else {
                        text_of(&st["content"])
                    };
                    t.result(&call, end.max(at), &words, failed);
                }
            }
        }
        _ => {}
    }
}

fn error_words(e: &Value) -> String {
    e["data"]["message"].as_str().or_else(|| e["message"].as_str()).map(str::to_string).unwrap_or_else(|| match e {
        Value::String(s) => s.clone(),
        other => other["name"].as_str().unwrap_or("OpenCode stopped with an error.").to_string(),
    })
}
