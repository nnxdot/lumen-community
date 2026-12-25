//! Codex's own history (IMPORT.md): one JSON Lines "rollout" file per session in `~/.codex/sessions/YYYY/MM/DD/`
//! (and `~/.codex/archived_sessions/`), named `rollout-<time>-<id>.jsonl`. Each line is `{timestamp, type, payload}`:
//! `session_meta` (`id`, `cwd`), `turn_context` (`model`), `response_item` (`message` with `role` and `content` parts
//! `input_text`/`output_text`; `function_call`, `custom_tool_call` and `local_shell_call` with their `call_id`, and their
//! `*_output`), and `event_msg` (`item_completed` with the app server's items: `UserMessage`, `AgentMessage`,
//! `CommandExecution`, `FileChange`, `McpToolCall`; `turn_aborted`, `error`). A file that has `item_completed` items is
//! read from them alone (newer Codex writes each thing both ways). `~/.codex/session_index.jsonl` names sessions
//! (`id`, `thread_name`). Codex carries a session on by its id (`codex exec resume`).
//!
//! Newer Codex keeps its threads in SQLite as well, and may keep them there alone (its rollout files gone): the
//! threads in `~/.codex/state_5.sqlite` (`threads`: `id`, `cwd`, `title`, `model`, `created_at_ms`, `updated_at_ms`,
//! `archived`) and what each said and did in `~/.codex/thread_history_1.sqlite` (`thread_items`: `thread_id`, `item_id`,
//! `rollout_ordinal`, `created_at_ms`, `item_json`, an app server item as above, `userMessage` with `content` parts,
//! `agentMessage` with `text`). Both are read from copies (`Copied`), as Codex may have them open. A thread with items
//! there is read from them; one with none from its rollout file.

use std::path::{Path, PathBuf};

use lumen_proto::*;
use serde_json::Value;

use super::model::*;
use super::{Copied, Source, file_item, files_in};

pub struct Codex {
    root: PathBuf,
    names: std::collections::HashMap<String, String>,
    scratch: PathBuf,
    /// The copies of its two databases (state, history), opened when first needed; `None` inside when it has none.
    dbs: Option<Option<(Copied, rusqlite::Connection, Copied, rusqlite::Connection)>>,
}

impl Codex {
    pub fn open(home: &Path, scratch: &Path) -> Option<Codex> {
        let root = home.join(".codex");
        if !root.join("sessions").is_dir() && !root.join("archived_sessions").is_dir() && !root.join(STATE).is_file() {
            return None;
        }
        let mut names = std::collections::HashMap::new();
        if let Ok(text) = std::fs::read_to_string(root.join("session_index.jsonl")) {
            for line in text.lines() {
                if let Ok(v) = serde_json::from_str::<Value>(line)
                    && let (Some(id), Some(n)) = (v["id"].as_str(), v["thread_name"].as_str())
                    && !n.trim().is_empty()
                {
                    names.insert(id.to_string(), n.to_string());
                }
            }
        }
        Some(Codex { root, names, scratch: scratch.to_path_buf(), dbs: None })
    }

    /// Its databases, copied, when it has both with the tables read here.
    fn dbs(&mut self) -> Option<&(Copied, rusqlite::Connection, Copied, rusqlite::Connection)> {
        if self.dbs.is_none() {
            let open = || -> Option<(Copied, rusqlite::Connection, Copied, rusqlite::Connection)> {
                let (a, sdb) = Copied::open(&self.root.join(STATE), &self.scratch).ok()?;
                let (b, hdb) = Copied::open(&self.root.join(HISTORY), &self.scratch).ok()?;
                let has = |db: &rusqlite::Connection, t: &str| {
                    db.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1", [t], |r| {
                        r.get::<_, i64>(0)
                    })
                    .unwrap_or(0)
                        > 0
                };
                (has(&sdb, "threads") && has(&hdb, "thread_items")).then_some((a, sdb, b, hdb))
            };
            let opened =
                if self.root.join(STATE).is_file() && self.root.join(HISTORY).is_file() { open() } else { None };
            self.dbs = Some(opened);
        }
        self.dbs.as_ref().and_then(|d| d.as_ref())
    }

    /// The threads its databases hold items for: id → (updated, how many items).
    fn db_threads(&mut self) -> std::collections::HashMap<String, (i64, i64)> {
        let Some((_, sdb, _, hdb)) = self.dbs() else { return Default::default() };
        let mut counts = std::collections::HashMap::new();
        if let Ok(mut st) = hdb.prepare("SELECT thread_id, count(*) FROM thread_items GROUP BY thread_id")
            && let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
        {
            for (id, n) in rows.flatten() {
                counts.insert(id, n);
            }
        }
        let mut out = std::collections::HashMap::new();
        if let Ok(mut st) = sdb.prepare("SELECT id, updated_at_ms FROM threads")
            && let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?)))
        {
            for (id, up) in rows.flatten() {
                if let Some(n) = counts.get(&id) {
                    out.insert(id, (up.unwrap_or(0), *n));
                }
            }
        }
        out
    }

    fn db_head(&mut self, id: &str) -> Option<String> {
        let (_, sdb, _, _) = self.dbs()?;
        sdb.query_row("SELECT cwd FROM threads WHERE id=?1", [id], |r| r.get::<_, Option<String>>(0)).ok().flatten()
    }

    #[allow(clippy::type_complexity)]
    fn db_read(&mut self, id: &str) -> Result<Foreign, String> {
        let (_, sdb, _, hdb) = self.dbs().ok_or("no database")?;
        let (cwd, title, model, created, updated): (
            Option<String>,
            Option<String>,
            Option<String>,
            Option<i64>,
            Option<i64>,
        ) = sdb
            .query_row("SELECT cwd, title, model, created_at_ms, updated_at_ms FROM threads WHERE id=?1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .map_err(|e| e.to_string())?;
        let mut st = hdb
            .prepare("SELECT item_id, created_at_ms, item_json FROM thread_items WHERE thread_id=?1 ORDER BY rollout_ordinal, created_at_ms")
            .map_err(|e| e.to_string())?;
        let rows: Vec<(String, Option<i64>, Option<String>)> = st
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();
        let mut f = Foreign {
            source_id: id.to_string(),
            title: title.filter(|t| !t.trim().is_empty()),
            folder: cwd.clone(),
            cwd: cwd.clone(),
            agent: "codex".into(),
            model: model.filter(|m| !m.is_empty()),
            created: created.unwrap_or(0),
            updated: updated.unwrap_or(0),
            session: Some(id.to_string()),
            ..Default::default()
        };
        let mut t = Turns::new(ImportApp::Codex, id, "codex");
        let dir = cwd.unwrap_or_default();
        for (key, at, json) in rows {
            let Some(v) = json.and_then(|j| serde_json::from_str::<Value>(&j).ok()) else { continue };
            item(&mut t, &key, at.unwrap_or(0), &v, f.model.as_deref(), &dir);
        }
        f.entries = t.finish();
        Ok(f)
    }
}

const STATE: &str = "state_5.sqlite";
const HISTORY: &str = "thread_history_1.sqlite";

/// A rollout's session id, from its name: the last 36 characters before `.jsonl`.
fn id_of(name: &str) -> Option<String> {
    let stem = name.strip_prefix("rollout-")?.strip_suffix(".jsonl")?;
    let id = stem.get(stem.len().checked_sub(36)?..)?;
    (id.len() == 36 && id.chars().filter(|c| *c == '-').count() == 4).then(|| id.to_string())
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    for p in files_in(dir).unwrap_or_default() {
        if p.is_dir() {
            if depth < 4 {
                walk(&p, depth + 1, out);
            }
        } else if p
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("rollout-") && n.ends_with(".jsonl"))
        {
            out.push(p);
        }
    }
}

impl Source for Codex {
    fn place(&self) -> String {
        "~/.codex/sessions".into()
    }

    fn items(&mut self) -> Result<Vec<Item>, String> {
        let mut files = vec![];
        walk(&self.root.join("sessions"), 0, &mut files);
        walk(&self.root.join("archived_sessions"), 3, &mut files);
        // The databases' threads first; a rollout only for a thread they hold nothing of.
        let mut out: Vec<Item> = self
            .db_threads()
            .into_iter()
            .map(|(id, (up, n))| Item { id, at: up, mark: format!("db:{up}:{n}"), file: None })
            .collect();
        let mut seen: std::collections::HashSet<String> = out.iter().map(|i| i.id.clone()).collect();
        out.extend(files.into_iter().filter_map(|f| {
            let id = id_of(f.file_name()?.to_str()?)?;
            if !seen.insert(id.clone()) {
                return None;
            }
            file_item(id, &f)
        }));
        Ok(out)
    }

    fn head(&mut self, it: &Item) -> Result<Head, String> {
        use std::io::BufRead;
        let Some(file) = it.file.as_ref() else { return Ok(Head { folder: self.db_head(&it.id) }) };
        let f = std::fs::File::open(file).map_err(|e| e.to_string())?;
        for line in std::io::BufReader::new(f).lines().take(20) {
            let Ok(line) = line else { break };
            if let Ok(v) = serde_json::from_str::<Value>(&line)
                && let Some(c) = v["payload"]["cwd"].as_str()
            {
                return Ok(Head { folder: Some(c.to_string()) });
            }
        }
        Ok(Head::default())
    }

    fn read(&mut self, it: &Item) -> Result<Foreign, String> {
        let mut f = match it.file.as_ref() {
            None => self.db_read(&it.id)?,
            Some(file) => {
                read_rollout(&it.id, &String::from_utf8_lossy(&std::fs::read(file).map_err(|e| e.to_string())?))?
            }
        };
        if let Some(n) = self.names.get(&it.id) {
            f.title = Some(n.clone());
        }
        Ok(f)
    }
}

/// Words Codex sends the model that are not hers: its environment, her instructions file, its own notes.
fn not_hers(s: &str) -> bool {
    let s = s.trim_start();
    [
        "<environment_context>",
        "<user_instructions>",
        "<permissions",
        "<INSTRUCTIONS>",
        "# AGENTS.md",
        "<user_shell_command>",
        "<turn_aborted>",
    ]
    .iter()
    .any(|p| s.starts_with(p))
}

/// One rollout as a thread.
pub fn read_rollout(id: &str, text: &str) -> Result<Foreign, String> {
    let mut f = Foreign {
        source_id: id.to_string(),
        agent: "codex".into(),
        session: Some(id.to_string()),
        ..Default::default()
    };
    let mut t = Turns::new(ImportApp::Codex, id, "codex");
    let lines: Vec<(usize, Value)> =
        text.lines().enumerate().filter_map(|(n, l)| serde_json::from_str::<Value>(l).ok().map(|v| (n, v))).collect();
    if lines.is_empty() {
        return Err(if text.trim().is_empty() { "empty".into() } else { "no line reads".into() });
    }
    let items = lines.iter().any(|(_, v)| v["type"] == "event_msg" && v["payload"]["type"] == "item_completed");
    let mut model: Option<String> = None;
    for (n, v) in &lines {
        let at = time_of(&v["timestamp"]);
        if at > 0 {
            if f.created == 0 || at < f.created {
                f.created = at;
            }
            f.updated = f.updated.max(at);
        }
        let p = &v["payload"];
        let key = format!("L{n}");
        let cwd = f.cwd.clone().unwrap_or_default();
        match (v["type"].as_str().unwrap_or(""), p["type"].as_str().unwrap_or("")) {
            ("session_meta", _) => {
                if let Some(c) = p["cwd"].as_str() {
                    f.cwd = Some(c.to_string());
                }
            }
            ("turn_context", _) => model = p["model"].as_str().map(str::to_string),
            ("event_msg", "turn_aborted") => t.stopped(&key, at),
            ("event_msg", "error") => t.fail(&key, at, p["message"].as_str().unwrap_or("Codex stopped with an error.")),
            ("event_msg", "task_complete") => t.touch(at),
            ("event_msg", "item_completed") if items => item(&mut t, &key, at, &p["item"], model.as_deref(), &cwd),
            ("response_item", kind) if !items => match kind {
                "message" => {
                    let words = parts_text(&p["content"]);
                    match p["role"].as_str() {
                        Some("user") if !not_hers(&words) => t.user(&key, at, &words),
                        Some("assistant") => t.text(&key, at, &words, model.as_deref()),
                        _ => {}
                    }
                }
                "function_call" => t.call(
                    &key,
                    p["call_id"].as_str().unwrap_or(""),
                    at,
                    p["name"].as_str().unwrap_or("tool"),
                    &p["arguments"],
                    &cwd,
                ),
                "custom_tool_call" => t.call(
                    &key,
                    p["call_id"].as_str().unwrap_or(""),
                    at,
                    p["name"].as_str().unwrap_or("tool"),
                    &serde_json::json!({"input": p["input"]}),
                    &cwd,
                ),
                "local_shell_call" => {
                    t.call(&key, p["call_id"].as_str().unwrap_or(""), at, "shell", &p["action"], &cwd)
                }
                "function_call_output" | "custom_tool_call_output" | "local_shell_call_output" => {
                    let (words, failed) = output_of(&p["output"]);
                    t.result(p["call_id"].as_str().unwrap_or(""), at, &words, failed);
                }
                _ => {}
            },
            _ => {}
        }
    }
    f.folder = f.cwd.clone();
    f.model = model;
    f.entries = t.finish();
    Ok(f)
}

/// A message's words from its content parts.
fn parts_text(v: &Value) -> String {
    match v {
        Value::Array(a) => a.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"),
        other => text_of(other),
    }
}

/// A call's output: its words and whether it failed. Codex writes a command's as JSON (`{"output", "metadata":
/// {"exit_code"}}`) or as words.
fn output_of(v: &Value) -> (String, bool) {
    let parsed = v.as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()).filter(Value::is_object);
    let v = parsed.as_ref().unwrap_or(v);
    let code = v["metadata"]["exit_code"].as_i64().or_else(|| v["exit_code"].as_i64());
    (text_of(v), code.is_some_and(|c| c != 0) || v["success"].as_bool() == Some(false))
}

/// One of the app server's items (`item_completed`).
fn item(t: &mut Turns, key: &str, at: Time, it: &Value, model: Option<&str>, cwd: &str) {
    match it["type"].as_str().unwrap_or("") {
        "UserMessage" | "userMessage" => {
            let words = parts_text(&it["content"]);
            if !not_hers(&words) {
                t.user(key, at, &words);
            }
        }
        "AgentMessage" | "agentMessage" => {
            let words = it["text"].as_str().map(str::to_string).unwrap_or_else(|| parts_text(&it["content"]));
            t.text(key, at, &words, model)
        }
        "CommandExecution" | "commandExecution" => {
            let ms = it["duration"].as_i64().or_else(|| it["durationMs"].as_i64());
            let code = it["exit_code"].as_i64().or_else(|| it["exitCode"].as_i64());
            let out =
                it["aggregated_output"].as_str().or_else(|| it["aggregatedOutput"].as_str()).unwrap_or("").to_string();
            let command = command_of(it);
            let dir = it["cwd"].as_str().unwrap_or(cwd).to_string();
            t.step(key, at - ms.unwrap_or(0), |s| {
                s.kind = StepKind::Run;
                s.command = Some(command);
                s.cwd = Some(dir);
                s.ms = ms;
                s.exit_code = code.map(|c| c as i32);
                if !out.trim().is_empty() {
                    s.output = Some(lines(&out));
                }
                if code.is_some_and(|c| c != 0) || it["status"] == "failed" {
                    s.state = StepState::Failed;
                }
            });
        }
        "FileChange" | "fileChange" => {
            for (i, c) in it["changes"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                let path = c["path"].as_str().unwrap_or("").to_string();
                let added = c["kind"]["type"].as_str().or_else(|| c["kind"].as_str()) == Some("add");
                let diff = c["diff"].as_str().unwrap_or("");
                let (add, del) = counts(diff);
                t.step(&format!("{key}:{i}"), at, |s| {
                    s.kind = if added { StepKind::Write } else { StepKind::Edit };
                    s.path = Some(path);
                    s.add = Some(add);
                    s.del = Some(del);
                    if it["status"] == "failed" {
                        s.state = StepState::Failed;
                    }
                });
            }
        }
        "McpToolCall" | "mcpToolCall" => {
            let name = format!("{}.{}", it["server"].as_str().unwrap_or("mcp"), it["tool"].as_str().unwrap_or("tool"));
            t.call(key, key, at, &name, &it["arguments"], cwd);
            t.result(key, at, &text_of(&it["result"]), it["status"] == "failed");
        }
        "Extension" | "WebSearch" | "webSearch" => {
            let q = it["query"].as_str().unwrap_or("").to_string();
            t.step(key, at, |s| {
                s.kind = StepKind::Search;
                s.detail = (!q.is_empty()).then_some(q);
            });
        }
        _ => {}
    }
}

/// A unified diff's added and removed lines.
pub fn counts(diff: &str) -> (u32, u32) {
    let mut a = 0;
    let mut d = 0;
    for l in diff.lines() {
        if l.starts_with("+++") || l.starts_with("---") {
            continue;
        }
        if l.starts_with('+') {
            a += 1;
        } else if l.starts_with('-') {
            d += 1;
        }
    }
    (a, d)
}

#[cfg(test)]
mod tests {
    #[test]
    fn ids_come_from_names() {
        assert_eq!(
            super::id_of("rollout-2025-05-07T17-24-21-5973b6c0-94b8-487b-a530-2aeb6098ae0e.jsonl").as_deref(),
            Some("5973b6c0-94b8-487b-a530-2aeb6098ae0e")
        );
        assert_eq!(super::id_of("notes.jsonl"), None);
    }
}
