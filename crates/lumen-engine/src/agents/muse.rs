//! Muse (Meta's Muse Code), driven as Lumen drives it (`Server/lumen-server.py`, `LineRun` and `MuseParser`): one
//! `muse exec --json … <prompt>` process per message, each line a record envelope (`payload_type`, `payload`,
//! `stream`), the session continued by giving it the same `--session-id` (a new one gets an id chosen here).
//!
//! Headless Muse cannot stop for approval, so it never asks through Lumen. Where a level can be held by its own
//! switches it is: Plan has no shell and no writes; Auto-edit has no shell (it edits, and runs no command at all, as a
//! command that would need asking is refused with nobody to ask), where Lumen today lets it run commands in its
//! sandbox; Auto leaves the judgement to its own approval judge, whose no is a no; Full access is `--yolo`.
//!
//! Its turn ends on its own `run.terminal.*`, never a linked task's (CUT-11): a linked task or sub-agent is a step of
//! kind `agent` with its own tool calls under it.
//!
//! Every shape read here is from Lumen's code; none was seen from a real `muse` by this engine (AGENTS-B.md).

use std::path::{Path, PathBuf};

use lumen_proto::*;
use serde_json::{Value, json};

use super::{
    AgentDriver, BoxFuture, RunCtx, RunOutcome, RunSink, describe,
    line_turn::{self, LineParser, Turn, fail, parsed_arguments, tool_text},
};
use crate::{probe::Found, proc::Search};

pub struct Muse;

pub const ID: &str = "muse";
pub const PROGRAM: &str = "muse";
pub const SIGN_IN: &str = "muse login";
/// Files are named in the message by their path (pictures too); an effort per run (`--reasoning-effort`). No steering,
/// no fork of its session (a fork starts a new one, briefed), no plan rows, no slash commands.
/// r26-helpers (item 14): a picture is named by its path, with words that it can open it with its own tools.
pub const ABILITIES: &[AgentAbility] = &[AgentAbility::Images, AgentAbility::Files, AgentAbility::Effort, AgentAbility::Tools];

/// Lumen's own list, for before `muse serve` has been asked (`Catalog.MUSE`).
const BUILT_IN: &[(&str, &str)] = &[
    ("muse-spark-1.3", "Muse Spark 1.3"),
    ("muse-spark-1.3-contributor", "Muse Spark 1.3 Contributor"),
    ("muse-spark-1.2", "Muse Spark 1.2"),
    ("muse-spark-1.2-contributor", "Muse Spark 1.2 Contributor"),
];

pub fn access_table() -> AccessTable {
    use AccessKind::*;
    super::table(Asks, Asks, Reviewed, Unasked)
}

pub fn access_notes() -> AccessNotes {
    AccessNotes {
        accept_edits: Some(
            "Muse can't ask you while it works here, so at this level it runs no commands at all: it reads, edits \
             files and answers."
                .into(),
        ),
        auto: Some(
            "Muse's own judge decides what it may run; nobody can be asked here, so what the judge refuses is refused."
                .into(),
        ),
        ..AccessNotes::default()
    }
}

/// The arguments each access level adds.
pub fn level_args(access: Access) -> Vec<String> {
    let a: &[&str] = match access {
        // A level this engine does not know is never run; were it reached, it is the narrowest, never Full access.
        Access::Plan | Access::Unknown => &["--disable-write", "--disable-shell", "--disable-approval"],
        Access::AcceptEdits => &["--disable-shell", "--disable-approval"],
        Access::Auto => &["--approval-mode", "on-request", "--approval-judge", "on"],
        Access::FullAccess => &["--yolo"],
    };
    a.iter().map(|s| s.to_string()).collect()
}

/// The whole command line for a run.
pub fn args(ctx: &RunCtx, session: &str, prompt: String) -> Vec<String> {
    let mut a: Vec<String> =
        ["exec", "--json", "--trust-workspace", "--disable-request-user-input"].iter().map(|s| s.to_string()).collect();
    a.extend(level_args(ctx.access));
    if let Some(m) = ctx.model.as_ref().filter(|m| !m.is_empty() && *m != "default") {
        a.extend(["--model".into(), m.clone()]);
    }
    if let Some(e) = ctx.effort.as_ref().filter(|e| !e.is_empty()) {
        a.extend(["--reasoning-effort".into(), e.clone()]);
    }
    a.extend(["--session-id".into(), session.to_string()]);
    a.extend(["--workspace".into(), crate::proc::display_path(&ctx.cwd)]);
    a.extend(crate::bots::muse_args(ctx.tools.as_ref()));
    // TOOLS.md: a thread's run gets Lumen's tools the same way.
    if ctx.tools.is_none()
        && let Some(url) = &ctx.thread_tools
    {
        a.extend(crate::bots::muse_args(Some(&crate::bots::ToolsCtx { url: url.clone() })));
    }
    // Round 16, lane mcp: her servers that hold no secret, above Plan, in a thread or a bot's job (`hand::muse`).
    a.extend(crate::tools::hand::muse(ctx).0);
    a.push(prompt);
    a
}

impl AgentDriver for Muse {
    fn id(&self) -> &str {
        ID
    }

    fn detect(&self, search: &Search) -> BoxFuture<Agent> {
        let search = search.clone();
        Box::pin(async move {
            let (name, mark, access) = describe(ID);
            let found = search.find(PROGRAM);
            let version = match &found {
                Some(p) => line_turn::version(p, &["muse code", "muse"]).await,
                None => None,
            };
            Agent {
                id: ID.into(),
                name: name.into(),
                mark: mark.into(),
                installed: found.is_some(),
                // r11-more: Lumen does not run Muse on Windows (setup/plans.rs): there it is "not here", not broken.
                problem: if cfg!(windows) && version.is_none() {
                    Some(AgentProblem::NotHere)
                } else {
                    (found.is_some() && version.is_none()).then_some(AgentProblem::FailedToStart)
                },
                version,
                models: BUILT_IN
                    .iter()
                    .map(|(id, name)| Model { id: id.to_string(), name: name.to_string(), ..Default::default() })
                    .collect(),
                default_model: None,
                efforts: None,
                access,
                can: ABILITIES.to_vec(),
                sign_in: None,
                bot: false,
                access_notes: Some(access_notes()),
                signed_out_at: None,
                checking: false,
                plan: None,
                base: None,
                tint: None,
                api_key: None,
                latest: None,
                can_update: false,
                update_way: None,
                auto_update: true,
            }
        })
    }

    fn run(&self, ctx: RunCtx, sink: RunSink) -> BoxFuture<RunOutcome> {
        if let Some(refused) = super::refuse_unknown(&ctx) {
            return Box::pin(async move { refused });
        }
        Box::pin(async move {
            let Some(program) = ctx.search.find(PROGRAM) else {
                return fail("Muse is not installed", None, vec![]);
            };
            let (launched, _) = crate::proc::launch(&program);
            let prompt = ctx.prompt_text(false, ctx.session.is_none(), false);
            let prompt = match line_turn::prompt_argument(&ctx, &launched, ID, &prompt) {
                Ok(p) => p,
                Err(e) => return fail(format!("The message could not be written for Muse: {e}"), None, vec![]),
            };
            // Muse continues a session given the same id; a new one gets an id chosen here, kept at once.
            let session = match &ctx.session {
                Some(s) => s.clone(),
                None => {
                    let s = line_turn::new_uuid();
                    sink.session(&s);
                    s
                }
            };
            let args = args(&ctx, &session, prompt);
            let env = vec![("LUMEN_NEXT_THREAD".to_string(), Some(ctx.thread_id.clone()))];
            let mut parser = Parser::new(session);
            line_turn::run(&ctx, &sink, ID, "Muse", &program, &args, &env, &mut parser).await
        })
    }
}

/// Its own tool calls' records, by their exact types: a linked task's (`task.lifecycle.tool_delta`) is not one.
const TOOL_STARTS: &[&str] = &["tool.call.started", "tool.execution.started"];
const TOOL_ENDS: &[&str] =
    &["tool.call.completed", "tool.call.failed", "tool.call.finished", "tool.result", "tool.execution.terminal"];
/// A stream that is a task's or a sub-agent's, never the turn's.
const CHILD_KINDS: &[&str] = &["task", "subagent", "child", "workflow_child"];

/// Reads `muse exec --json`.
pub struct Parser {
    session: String,
    /// Text has streamed since the last tool call (a terminal's own text is then not written again).
    streamed: bool,
    /// Streams a `task.stream.linked` named: a task's own, whose records are not the turn's.
    linked: std::collections::HashSet<String>,
    result: Option<Result<(), String>>,
    results: u32,
}

impl Parser {
    pub fn new(session: String) -> Parser {
        Parser { session, streamed: false, linked: Default::default(), result: None, results: 0 }
    }

    fn child_of(&self, stream: &Value) -> Option<(String, String)> {
        let id = stream["id"].as_str().unwrap_or("").to_string();
        let kind = stream["kind"].as_str().unwrap_or("");
        if self.linked.contains(&id) {
            return Some((id, "Linked task".into()));
        }
        CHILD_KINDS.contains(&kind).then(|| {
            let title = match kind {
                "subagent" => "Sub-agent",
                "workflow_child" => "Workflow step",
                _ => "Task",
            };
            (if id.is_empty() { kind.to_string() } else { id }, title.to_string())
        })
    }

    fn tool(&mut self, turn: &mut Turn, kind: &str, payload: &Value, parent: Option<&str>) {
        let call = ["call", "tool_call"].iter().map(|k| &payload[*k]).find(|c| c.is_object()).unwrap_or(payload);
        let Some(id) =
            ["call_id", "tool_call_id", "id"].iter().find_map(|k| call[*k].as_str()).filter(|s| !s.is_empty())
        else {
            return;
        };
        let id = match parent {
            Some(p) => format!("{p}:{id}"),
            None => id.to_string(),
        };
        if !turn.has_tool(&id) {
            let name = ["tool_name", "name", "tool"].iter().find_map(|k| call[*k].as_str()).unwrap_or("tool");
            let input = match (call.get("input"), call.get("arguments")) {
                (Some(i), _) => i.clone(),
                (None, Some(a)) => parsed_arguments(a),
                _ => json!({}),
            };
            turn.tool_use(&id, name, &input, parent);
        }
        if TOOL_ENDS.contains(&kind) {
            let word = |k: &str| call[k].as_str().unwrap_or("").to_ascii_lowercase();
            let (outcome, status) = (word("outcome"), word("status"));
            let state = if ["denied", "rejected"].contains(&outcome.as_str())
                || ["denied", "rejected"].contains(&status.as_str())
            {
                StepState::Denied
            } else if kind.ends_with("failed") || outcome == "failed" || status == "failed" || status == "error" {
                StepState::Failed
            } else {
                StepState::Ok
            };
            let output = call.get("output").or(call.get("result")).or(call.get("error"));
            turn.tool_result(&id, &tool_text(output), state);
        }
    }
}

impl LineParser for Parser {
    fn line(&mut self, turn: &mut Turn, line: &str) {
        let Ok(record) = serde_json::from_str::<Value>(line) else { return };
        let Some(kind) = record["payload_type"].as_str().filter(|k| !k.is_empty()) else { return };
        let payload = &record["payload"];
        let stream = &record["stream"];
        let is_tool = TOOL_STARTS.contains(&kind) || TOOL_ENDS.contains(&kind);
        if kind == "task.stream.linked" {
            let linked = &payload["task_stream"];
            let id = linked.as_str().or(linked["id"].as_str()).unwrap_or("");
            if !id.is_empty() {
                self.linked.insert(id.to_string());
                let title = ["title", "name"].iter().find_map(|k| payload[*k].as_str().or(linked[*k].as_str()));
                let detail = ["description", "prompt", "task"]
                    .iter()
                    .find_map(|k| payload[*k].as_str().or(linked[*k].as_str()))
                    .map(str::to_string);
                turn.agent_start(id, title.unwrap_or("Linked task"), detail);
            }
            return;
        }
        if let Some((child, title)) = self.child_of(stream) {
            // A task's or a sub-agent's own record: its tools go under its step, its end is its own, never the turn's.
            if !turn.is_agent(&child) {
                turn.agent_start(&child, &title, None);
            }
            if is_tool {
                self.tool(turn, kind, payload, Some(&child));
            } else if let Some(t) = kind.strip_prefix("run.terminal.") {
                let terminal = payload["terminal"].as_str().unwrap_or(t);
                turn.agent_end(&child, if terminal == "completed" { StepState::Ok } else { StepState::Failed });
            }
            return;
        }
        if stream["kind"] == "session"
            && let Some(s) = stream["id"].as_str().filter(|s| !s.is_empty() && *s != self.session)
        {
            self.session = s.to_string();
            turn.sink.session(s);
        }
        // Muse never says its thinking is over: it is when text, a tool or the end comes.
        if kind == "run.output.delta" {
            if let Some(t) = payload["text"].as_str().filter(|t| !t.is_empty()) {
                self.streamed = true;
                turn.text(t);
            }
        } else if kind == "run.usage" {
            let (mut input, mut output, mut cached) = (0u64, 0u64, 0u64);
            let models = payload["models"].as_array().cloned().unwrap_or_default();
            for m in &models {
                input += m["input_tokens"].as_u64().unwrap_or(0);
                output += m["output_tokens"].as_u64().unwrap_or(0);
                cached += m["cached_tokens"].as_u64().unwrap_or(0);
            }
            if !models.is_empty() {
                turn.spent(Spent {
                    input: Some(input),
                    output: Some(output),
                    cache_read: Some(cached),
                    cache_write: None,
                    cost_usd: None,
                });
            }
        } else if let Some(t) = kind.strip_prefix("run.terminal.") {
            turn.end_thinking();
            let terminal = payload["terminal"].as_str().unwrap_or(t);
            if !self.streamed
                && let Some(text) = payload["text"].as_str()
            {
                turn.text(text);
            }
            self.result = Some(if terminal == "completed" {
                Ok(())
            } else {
                Err(payload["reason"]
                    .as_str()
                    .filter(|r| !r.trim().is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("Muse stopped: {terminal}.")))
            });
            self.results += 1;
        } else if kind.contains("reasoning") || kind.contains("thinking") {
            if let Some(t) = payload["text"].as_str().or(payload["delta"].as_str()) {
                turn.think(t);
            }
        } else if is_tool {
            self.streamed = false;
            self.tool(turn, kind, payload, None);
        }
    }

    fn result(&self) -> Option<&Result<(), String>> {
        self.result.as_ref()
    }

    fn results(&self) -> u32 {
        self.results
    }

    fn finish(&mut self, _turn: &mut Turn, code: Option<i32>, stderr: &[String]) -> Result<(), String> {
        if self.result.is_some() || code == Some(0) {
            return Ok(());
        }
        let lines: Vec<String> = stderr.iter().filter(|l| !l.starts_with("muse: workspace root")).cloned().collect();
        Err(line_turn::last_line(&lines).unwrap_or_else(|| "Muse stopped without saying why.".into()))
    }

    fn signed_out(&self, text: &str) -> bool {
        let t = text.to_lowercase();
        super::claude::signed_out(text) || t.contains("muse login") || t.contains("not authenticated")
    }
}

// ---------- what is read without a turn ----------

/// Where Muse keeps its sign-in: `$MUSE_AUTH_PATH`, else `muse/auth.json` in the config folder.
fn auth_path() -> Option<PathBuf> {
    if !line_turn::user_home_overridden() {
        if let Some(p) = std::env::var_os("MUSE_AUTH_PATH") {
            return Some(PathBuf::from(p));
        }
        if let Some(x) = std::env::var_os("XDG_CONFIG_HOME") {
            return Some(PathBuf::from(x).join("muse").join("auth.json"));
        }
    }
    line_turn::user_home().map(|h| h.join(".config").join("muse").join("auth.json"))
}

/// Signed in: `META_API_KEY` in the environment, which it uses before an account, or its own sign-in file there.
/// r17-terms: the file is only looked for, never opened (it holds its sign-in's token, which is Muse's own).
pub fn signed_in(path: Option<&Path>) -> bool {
    if !line_turn::user_home_overridden() && std::env::var_os("META_API_KEY").is_some_and(|v| !v.is_empty()) {
        return true;
    }
    path.is_some_and(Path::is_file)
}

/// r12-settings: how Muse is signed in, where Lumen can tell without opening its sign-in file (r17-terms): a key in
/// the environment (`META_API_KEY`). Otherwise nothing is said.
pub fn plan_of(_path: Option<&Path>) -> Option<String> {
    if !line_turn::user_home_overridden() && std::env::var_os("META_API_KEY").is_some_and(|v| !v.is_empty()) {
        return Some("Meta API key".into());
    }
    None
}

/// What is read without a turn: its sign-in from its file, and its models from `muse serve`'s `model/list` (each with
/// the effort levels it takes, which Muse calls its variants, and the one it runs by default).
pub async fn probe(search: &Search, home: &Path) -> Option<Found> {
    let exe = search.find(PROGRAM)?;
    let mut found = Found { signed_in: Some(signed_in(auth_path().as_deref())), ..Found::default() };
    if found.signed_in == Some(true) {
        found.plan = plan_of(auth_path().as_deref());
    }
    let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"clientInfo": {"name": "lumen-next", "version": env!("CARGO_PKG_VERSION")}}});
    let got = crate::probe::exchange_lines(
        &exe,
        &["serve"],
        home,
        &[
            hello,
            json!({"jsonrpc": "2.0", "method": "initialized"}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "model/list", "params": {}}),
        ],
        |v| v["id"] == 2,
    )
    .await;
    if let Some(r) = got.iter().find(|v| v["id"] == 2) {
        for row in r["result"]["models"].as_array().into_iter().flatten() {
            let Some(id) = row["modelId"].as_str().filter(|s| !s.is_empty()) else { continue };
            if found.models.iter().any(|m| m.id == id) {
                continue;
            }
            // Round 15 (lane keys): each model keeps its own variants as its levels; the agent's list merged.
            let efforts = crate::probe::own_levels(
                &Value::Null,
                row["variants"].as_array().map(|l| l.iter().filter_map(Value::as_str).collect()),
            );
            crate::probe::merge_levels(&mut found.efforts, efforts.as_deref());
            found.models.push(Model {
                id: id.to_string(),
                name: row["displayLabel"].as_str().unwrap_or(id).to_string(),
                efforts,
                ..Default::default()
            });
            if row["isDefault"] == true {
                found.default_model = Some(id.to_string());
            }
        }
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_sign_in_file_is_looked_for_never_read() {
        let dir = std::env::temp_dir().join(format!("lumen-muse-auth-{}", crate::util::random_chars(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("auth.json");
        assert!(!signed_in(Some(&p)) || std::env::var_os("META_API_KEY").is_some());
        // Whatever it holds, even nothing Lumen could read, is Muse's own: its being there is all that is told.
        std::fs::write(&p, "not json at all").unwrap();
        assert!(signed_in(Some(&p)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_level_holds_what_it_can() {
        assert_eq!(level_args(Access::Plan), ["--disable-write", "--disable-shell", "--disable-approval"]);
        assert_eq!(level_args(Access::AcceptEdits), ["--disable-shell", "--disable-approval"]);
        assert_eq!(level_args(Access::Auto), ["--approval-mode", "on-request", "--approval-judge", "on"]);
        assert_eq!(level_args(Access::FullAccess), ["--yolo"]);
    }
}
