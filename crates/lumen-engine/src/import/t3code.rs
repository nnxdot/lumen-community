//! T3 Code (IMPORT.md): its state is one SQLite database, `~/.t3/userdata/statev2.sqlite`, in use while T3 Code runs,
//! so it is read from a copy (`Copied`) and never opened in place. What is read, by table and column only:
//! `orchestration_v2_projection_threads` (`thread_id`, `project_id`, `title`, `default_provider`, `created_at`,
//! `updated_at`, `deleted_at`, `payload_json` with `modelSelection` {`instanceId`, `model`} and `worktreePath`);
//! `projection_projects` (`project_id`, `workspace_root`); `orchestration_v2_projection_turn_items` (`thread_id`,
//! `ordinal`, `type`, `status`, `parent_item_id`, `payload_json`: `text`, `input`, `output`, `exitCode`, `fileName`,
//! `diffStr`, `toolName`, `startedAt`, `completedAt`, `failure`) for what each thread said and did, in order; with
//! `orchestration_v2_projection_messages` (`thread_id`, `role`, `created_at`, `payload_json` `text`) for a thread that
//! has no items; and `orchestration_v2_projection_provider_threads` (`thread_id`, `last_run_ordinal`,
//! `payload_json.nativeThreadRef` {`driver`, `nativeId`}) for the agent's own session. Times are ISO 8601.

use std::path::Path;

use lumen_proto::*;
use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;

use super::model::*;
use super::{Copied, Source};

pub struct T3Code {
    db: Option<(Copied, Connection)>,
    file: std::path::PathBuf,
    scratch: std::path::PathBuf,
}

impl T3Code {
    pub fn open(home: &Path, scratch: &Path) -> Option<T3Code> {
        let file = home.join(".t3").join("userdata").join("statev2.sqlite");
        file.is_file().then(|| T3Code { db: None, file, scratch: scratch.to_path_buf() })
    }

    fn db(&mut self) -> Result<&Connection, String> {
        if self.db.is_none() {
            let (c, db) = Copied::open(&self.file, &self.scratch)?;
            let has: i64 = db
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE name='orchestration_v2_projection_threads'",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if has == 0 {
                return Err("newer".into());
            }
            self.db = Some((c, db));
        }
        Ok(&self.db.as_ref().expect("opened").1)
    }
}

fn payload(s: Option<String>) -> Value {
    s.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)
}

impl Source for T3Code {
    fn place(&self) -> String {
        "~/.t3/userdata".into()
    }

    fn items(&mut self) -> Result<Vec<Item>, String> {
        let db = self.db()?;
        let mut st = db
            .prepare("SELECT thread_id, updated_at FROM orchestration_v2_projection_threads WHERE deleted_at IS NULL")
            .map_err(|e| e.to_string())?;
        let rows = st
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))
            .map_err(|e| e.to_string())?;
        let out: Vec<Item> = rows
            .filter_map(Result::ok)
            .map(|(id, up)| {
                let up = up.unwrap_or_default();
                Item { id, at: iso_ms(&up), mark: up, file: None }
            })
            .collect();
        Ok(out)
    }

    fn head(&mut self, it: &Item) -> Result<Head, String> {
        let db = self.db()?;
        let root: Option<String> = db
            .query_row(
                "SELECT p.workspace_root FROM orchestration_v2_projection_threads t LEFT JOIN projection_projects p ON p.project_id = t.project_id WHERE t.thread_id = ?1",
                [&it.id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .flatten();
        Ok(Head { folder: root.filter(|r| !r.is_empty()) })
    }

    fn read(&mut self, it: &Item) -> Result<Foreign, String> {
        let db = self.db()?;
        let row = db
            .query_row(
                "SELECT t.title, t.default_provider, t.created_at, t.updated_at, t.payload_json, p.workspace_root
                 FROM orchestration_v2_projection_threads t LEFT JOIN projection_projects p ON p.project_id = t.project_id
                 WHERE t.thread_id = ?1",
                [&it.id],
                |r| {
                    Ok((
                        r.get::<_, Option<String>>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, Option<String>>(5)?,
                    ))
                },
            )
            .map_err(|e| e.to_string())?;
        let (title, provider, created, updated, pay, root) = row;
        let pay = payload(pay);
        let sel = &pay["modelSelection"];
        let agent = agent_of(sel["instanceId"].as_str().or(provider.as_deref()).unwrap_or("claudeAgent"));
        let root = root.filter(|r| !r.is_empty());
        let cwd = pay["worktreePath"].as_str().filter(|w| !w.is_empty()).map(str::to_string).or_else(|| root.clone());
        let mut f = Foreign {
            source_id: it.id.clone(),
            title,
            folder: root,
            cwd: cwd.clone(),
            agent: agent.clone(),
            model: sel["model"].as_str().filter(|m| !m.is_empty()).map(str::to_string),
            created: created.as_deref().map(iso_ms).unwrap_or(0),
            updated: updated.as_deref().map(iso_ms).unwrap_or(0),
            ..Default::default()
        };
        // The agent's own session: the provider thread of the latest run, where it is the same agent's.
        let native: Option<String> = db
            .query_row(
                "SELECT payload_json FROM orchestration_v2_projection_provider_threads WHERE thread_id = ?1 ORDER BY last_run_ordinal DESC LIMIT 1",
                [&it.id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .flatten();
        let native = payload(native);
        let r = &native["nativeThreadRef"];
        if let (Some(d), Some(n)) = (r["driver"].as_str(), r["nativeId"].as_str())
            && agent_of(d) == agent
            && !n.is_empty()
        {
            f.session = Some(n.to_string());
        }
        let cwd = cwd.unwrap_or_default();
        let mut t = Turns::new(ImportApp::T3code, &it.id, &agent);
        let mut st = db
            .prepare_cached(
                "SELECT turn_item_id, type, status, payload_json FROM orchestration_v2_projection_turn_items
                 WHERE thread_id = ?1 AND parent_item_id IS NULL ORDER BY ordinal",
            )
            .map_err(|e| e.to_string())?;
        let items: Vec<(String, String, Option<String>, Value)> = st
            .query_map([&it.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, payload(r.get(3)?))))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        drop(st);
        let mut any = false;
        for (key, kind, status, p) in &items {
            any = true;
            let at = time_of(&p["startedAt"]).max(time_of(&p["createdAt"]));
            let end = time_of(&p["completedAt"]);
            let failed = status.as_deref() == Some("failed");
            match kind.as_str() {
                "user_message" => t.user(key, at, p["text"].as_str().unwrap_or("")),
                "assistant_message" => t.text(key, at, p["text"].as_str().unwrap_or(""), f.model.as_deref()),
                "command_execution" => {
                    let out = text_of(&p["output"]);
                    let code = p["exitCode"].as_i64();
                    let command = command_of(&serde_json::json!({"command": p["input"]}));
                    let dir = cwd.clone();
                    t.step(key, at, |s| {
                        s.kind = StepKind::Run;
                        s.command = Some(command);
                        s.cwd = Some(dir);
                        s.exit_code = code.map(|c| c as i32);
                        if end > at {
                            s.ms = Some(end - at);
                        }
                        if !out.trim().is_empty() {
                            s.output = Some(lines(&out));
                        }
                        if failed || code.is_some_and(|c| c != 0) {
                            s.state = StepState::Failed;
                        }
                    });
                }
                "file_change" => {
                    let (add, del) = super::codex::counts(p["diffStr"].as_str().unwrap_or(""));
                    let path = p["fileName"].as_str().unwrap_or("").to_string();
                    let new = p["oldStr"].is_null() && p["diffStr"].is_null();
                    t.step(key, at, |s| {
                        s.kind = if new { StepKind::Write } else { StepKind::Edit };
                        s.path = Some(path);
                        s.add = Some(add);
                        s.del = Some(del);
                        if failed {
                            s.state = StepState::Failed;
                        }
                    });
                }
                "dynamic_tool" => {
                    t.call(key, key, at, p["toolName"].as_str().unwrap_or("tool"), &p["input"], &cwd);
                    if status.as_deref() != Some("running") {
                        t.result(key, end.max(at), &text_of(&p["output"]), failed);
                    }
                }
                "web_search" | "file_search" => {
                    let what = match &p["patterns"] {
                        Value::Array(a) => a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "),
                        other => text_of(other),
                    };
                    t.step(key, at, |s| {
                        s.kind = StepKind::Search;
                        s.detail = (!what.is_empty()).then_some(what);
                    });
                }
                "subagent" => {
                    let title = p["title"].as_str().map(str::to_string);
                    t.step(key, at, |s| {
                        s.kind = StepKind::Agent;
                        s.title = title;
                        if end > at {
                            s.ms = Some(end - at);
                        }
                    });
                }
                "error" => {
                    let words =
                        p["failure"]["message"].as_str().map(str::to_string).unwrap_or_else(|| text_of(&p["failure"]));
                    t.fail(key, at, if words.is_empty() { "It failed." } else { &words });
                }
                "run_interrupt_result" => t.stopped(key, at),
                _ => t.touch(end.max(at)),
            }
        }
        if !any {
            // An older thread with its messages only.
            let mut st = db
                .prepare_cached("SELECT message_id, role, created_at, payload_json FROM orchestration_v2_projection_messages WHERE thread_id = ?1 ORDER BY created_at")
                .map_err(|e| e.to_string())?;
            let rows: Vec<(String, String, Option<String>, Value)> = st
                .query_map([&it.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, payload(r.get(3)?))))
                .map_err(|e| e.to_string())?
                .filter_map(Result::ok)
                .collect();
            for (key, role, at, p) in rows {
                let at = at.as_deref().map(iso_ms).unwrap_or(0);
                let words = p["text"].as_str().unwrap_or("");
                if role == "user" { t.user(&key, at, words) } else { t.text(&key, at, words, None) }
            }
        }
        f.entries = t.finish();
        Ok(f)
    }
}
