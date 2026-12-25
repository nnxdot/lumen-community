//! Pi (pi.dev, the `pi` coding agent CLI of Earendil Works), driven through its RPC mode (`docs/rpc.md`,
//! `docs/rpc-commands.md` and `docs/json.md` in its repository): one `pi --mode rpc` process per message, JSON lines
//! both ways. The message goes in as a `prompt` command, a message sent while it works as `steer`, Stop as `abort`;
//! its events (`message_update` with text and thinking deltas, `tool_execution_start` / `_end`, `message_end` with
//! the reply's usage and cost) are read until `agent_settled`, which is the turn's one end. Then `get_session_stats`
//! says how full the context is, and its input is closed so it ends by itself.
//!
//! Its session is one of Lumen's choosing, `--session-id <uuid>` (Pi opens the folder's session with that id, or makes
//! it), so the thread's session is known before Pi says anything; a fork is `--fork <old> --session-id <new>`.
//!
//! Pi has no permission prompts and no plan mode (pi.dev, "What we didn't build"): it never asks through Lumen. What
//! Lumen can hold it to is the tools it is given (`--tools`, an allowlist that also turns off its extensions' tools,
//! and Lumen's own extension, which holds MCP calls to the read-only ones): Plan reads only (`read`, `grep`, `find`, `ls`), Auto-edit
//! reads and edits with no shell, Auto and Full access have its own default tools, the shell among them, and run
//! commands without asking. The notes beside those levels say so.
//!
//! Every shape read here is from Pi's documentation and its RPC code as published; none was seen from a real `pi` by
//! this engine (`docs/reports/R13-AGENTS.md`).

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};

use lumen_proto::*;
use serde_json::{Value, json};

use super::{
    AgentDriver, BoxFuture, RunCtx, RunOutcome, RunSink,
    child::AgentChild,
    describe,
    line_turn::{self, Turn, fail},
};
use crate::{probe::Found, proc::Search};

pub struct Pi;

/// r17-agents: the message as Pi's RPC `prompt` command takes it, with the pictures as its images.
pub fn prompt_command(text: String, ctx: &RunCtx) -> Value {
    let images: Vec<Value> =
        ctx.pictures().into_iter().map(|(_, mime, data)| json!({"type": "image", "data": data, "mimeType": mime})).collect();
    let mut c = json!({"id": "lumen-prompt", "type": "prompt", "message": text});
    if !images.is_empty() {
        c["images"] = Value::Array(images);
    }
    c
}

pub const ID: &str = "pi";
pub const PROGRAM: &str = "pi";
/// Pi signs in to each provider on its own (`pi auth login <provider>`, or `/login` inside it); with no provider named
/// it asks which.
pub const SIGN_IN: &str = "pi auth login";
/// Steered while it works (`steer`), files named by their path, its session forked (`--fork`), an effort
/// (`--thinking`), Lumen's tools and her servers (round 16, lane mcp: through an extension of Lumen's own for the run,
/// `tools::hand::pi`, as Pi 1.x registers MCP servers from extensions). No plan rows, no slash commands through Lumen.
/// r17-agents: and pictures, as the images of its `prompt` command.
pub const ABILITIES: &[AgentAbility] = &[
    AgentAbility::Steer,
    AgentAbility::Images,
    AgentAbility::Files,
    AgentAbility::Fork,
    AgentAbility::Effort,
    AgentAbility::Tools,
];
/// Its thinking levels (`--thinking`), lowest first; a model that thinks less is clamped by Pi itself. `max` is only
/// some models' and left out.
pub const EFFORTS: &[&str] = &["off", "minimal", "low", "medium", "high", "xhigh"];
/// The tools each held level is given, by Pi's own names (`docs/cli.md`, "Tools").
/// Round 16, lane mcp: with `tool_search` and every MCP tool (`mcp__*`), which Lumen's extension then holds to those
/// their server marks read-only (`tools::hand::pi`). Pi has no `--exclude-tools` before 1.x: an old Pi stopped at once
/// on the flag this level once carried.
const READ_TOOLS: &str = "read,grep,find,ls,tool_search,mcp__*";
const EDIT_TOOLS: &str = "read,grep,find,ls,edit,write,tool_search,mcp__*";
/// After the turn's end, how long it has to answer `get_session_stats`.
const STATS_WAIT: Duration = Duration::from_secs(3);

pub fn access_table() -> AccessTable {
    use AccessKind::*;
    super::table(Asks, Asks, Unasked, Unasked)
}

pub fn access_notes() -> AccessNotes {
    AccessNotes {
        plan: Some("Pi has no plan mode: here it is given only its tools that read, so it reads, searches and answers.".into()),
        accept_edits: Some(
            "Pi can't ask you while it works, so at this level it is given no shell: it reads, edits files and answers."
                .into(),
        ),
        auto: Some(
            "Pi never asks before it runs a command and has no judge of its own: here it runs commands without asking, \
             as at Full access."
                .into(),
        ),
        ..AccessNotes::default()
    }
}

/// The arguments each access level adds.
pub fn level_args(access: Access) -> Vec<String> {
    let a: &[&str] = match access {
        // A level this engine does not know is never run; were it reached, it is the narrowest, never Full access.
        Access::Plan | Access::Unknown => &["--tools", READ_TOOLS],
        Access::AcceptEdits => &["--tools", EDIT_TOOLS],
        Access::Auto | Access::FullAccess => &[],
    };
    a.iter().map(|s| s.to_string()).collect()
}

/// The whole command line for a run, in session `session` (forked from `from` on a fork's first run).
pub fn args(ctx: &RunCtx, session: &str, from: Option<&str>) -> Vec<String> {
    let mut a: Vec<String> = vec!["--mode".into(), "rpc".into()];
    if let Some(f) = from {
        a.extend(["--fork".into(), f.to_string()]);
    }
    a.extend(["--session-id".into(), session.to_string()]);
    a.extend(level_args(ctx.access));
    if let Some(m) = ctx.model.as_ref().filter(|m| !m.is_empty() && *m != "default") {
        a.extend(["--model".into(), m.clone()]);
    }
    if let Some(e) = ctx.effort.as_ref().filter(|e| !e.is_empty()) {
        a.extend(["--thinking".into(), e.clone()]);
    }
    a
}

impl AgentDriver for Pi {
    fn id(&self) -> &str {
        ID
    }

    fn detect(&self, search: &Search) -> BoxFuture<Agent> {
        let search = search.clone();
        Box::pin(async move {
            let (name, mark, access) = describe(ID);
            let found = search.find(PROGRAM);
            let version = match &found {
                Some(p) => line_turn::version(p, &["pi coding agent", "pi"]).await,
                None => None,
            };
            Agent {
                id: ID.into(),
                name: name.into(),
                mark: mark.into(),
                installed: found.is_some(),
                problem: (found.is_some() && version.is_none()).then_some(AgentProblem::FailedToStart),
                version,
                // Until its own list has been read (`probe`): the model it chooses.
                models: vec![],
                default_model: None,
                efforts: Some(EFFORTS.iter().map(|e| e.to_string()).collect()),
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
                return fail("Pi is not installed", None, vec![]);
            };
            // A session of Lumen's choosing, kept at once; a fork's first run makes a new one from the old.
            let (session, from) = match (&ctx.session, ctx.fork_session) {
                (Some(s), false) => (s.clone(), None),
                (Some(s), true) => (line_turn::new_uuid(), Some(s.clone())),
                (None, _) => (line_turn::new_uuid(), None),
            };
            if ctx.session.as_deref() != Some(session.as_str()) {
                sink.session(&session);
            }
            // Round 16, lane mcp: Lumen's tools and her servers, and the level's hold on every tool call, in an
            // extension of Lumen's own for this run alone (`tools::hand::pi`), removed when it ends.
            let handed = crate::tools::hand::pi(&ctx);
            let mut args = args(&ctx, &session, from.as_deref());
            args.extend(handed.args.iter().cloned());
            let mut env = vec![("LUMEN_NEXT_THREAD".to_string(), Some(ctx.thread_id.clone()))];
            env.extend(handed.env.iter().cloned());
            let out = run(&ctx, &sink, &program, &args, &env).await;
            drop(handed);
            out
        })
    }
}

async fn run(ctx: &RunCtx, sink: &RunSink, program: &Path, args: &[String], env: &[(String, Option<String>)]) -> RunOutcome {
    let mut child = match AgentChild::start_for(ctx, program, args, &ctx.cwd, env).await {
        Ok(c) => c,
        Err(e) => {
            sink.problem(ID, AgentProblem::FailedToStart);
            return fail(format!("Pi did not start: {e}"), None, vec![]);
        }
    };
    let mut turn = Turn::new(sink.clone(), &ctx.cwd);
    let mut p = Parser::default();
    // r17-agents: pictures as Pi's own images (`docs/rpc.md`, `prompt`: `images`, each `{type: "image", data,
    // mimeType}`), not named in its words.
    sink.offer_compact(true);
    let compact = sink.control().is_some_and(|p| p.action == "compact");
    if compact {
        sink.compacting(true);
        child.send(json!({"id":"lumen-compact","type":"compact"}).to_string());
    } else {
        let text = ctx.prompt_text(true, ctx.session.is_none() || ctx.fork_session, false);
        child.send(prompt_command(text, &ctx).to_string());
    }
    let mut steers: HashMap<String, crate::queue::SteerReply> = HashMap::new();
    let mut next_steer = 0u32;
    let mut stats_until: Option<tokio::time::Instant> = None;
    loop {
        tokio::select! {
            line = child.next_line() => match line {
                Some(l) => {
                    let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
                    if v["type"] == "response" && let Some(id) = v["id"].as_str() && let Some(reply) = steers.remove(id) {
                        let _ = reply.send(v["success"] == true);
                        continue;
                    }
                    if compact && p.result.is_none() {
                        if v["type"] != "response" || v["id"] != "lumen-compact" || v["command"] != "compact" {
                            continue;
                        }
                        p.result = Some(if v["success"] == true {
                            sink.compacted(v["data"]["tokensBefore"].as_u64());
                            Ok(())
                        } else {
                            Err(said(&v["error"]).unwrap_or_else(|| "Pi could not compact this session.".into()))
                        });
                    } else {
                        p.record(&mut turn, &v);
                    }
                    if p.stats_read || (p.result.is_some() && v["id"] == "lumen-stats") {
                        break;
                    }
                    if p.result.is_some() && stats_until.is_none() {
                        child.send(json!({"id": "lumen-stats", "type": "get_session_stats"}).to_string());
                        stats_until = Some(tokio::time::Instant::now() + STATS_WAIT);
                    }
                }
                None => break,
            },
            _ = ctx.stopped() => {
                turn.end_thinking();
                // Its own way to stop: abort, then its input closed (an orderly end), then its tree if it lingers.
                child.send(json!({"type": "abort"}).to_string());
                child.stop_gently(Duration::from_secs(2)).await;
                return RunOutcome::Stopped;
            }
            steer = ctx.next_steer() => {
                if compact || p.result.is_some() {
                    let _ = steer.reply.send(false);
                } else {
                    next_steer += 1;
                    let id = format!("lumen-steer-{next_steer}");
                    child.send(json!({"id": id, "type": "steer", "message": steer.text}).to_string());
                    steers.insert(id, steer.reply);
                }
            }
            _ = async { tokio::time::sleep_until(stats_until.unwrap()).await }, if stats_until.is_some() => break,
        }
    }
    turn.end_thinking();
    // Done: its input closed, it ends by itself (writing its session), its tree ended if it lingers.
    child.close_input();
    let code = if p.result.is_some() { None } else { child.finish().await };
    let log = child.stderr_lines(50);
    if p.result.is_some() {
        child.retire(sink);
    }
    let outcome = match p.result.take() {
        Some(r) => r,
        None => Err(line_turn::last_line(&log).unwrap_or_else(|| "Pi stopped without saying why.".into())),
    };
    match outcome {
        Ok(()) => RunOutcome::Done,
        Err(text) => {
            if signed_out(&text) || log.iter().any(|l| signed_out(l)) {
                sink.problem(ID, AgentProblem::NotSignedIn);
            }
            fail(text, code, log)
        }
    }
}

/// Words that mean Pi has no credentials for the model it was to use.
pub fn signed_out(text: &str) -> bool {
    let t = text.to_lowercase();
    super::claude::signed_out(text)
        || t.contains("no api key")
        || t.contains("pi auth login")
        || t.contains("/login")
        || (t.contains("no model") && t.contains("available"))
}

/// Reads Pi's RPC records for one turn.
#[derive(Default)]
pub struct Parser {
    /// What the reply has used so far, over every assistant message of the turn.
    spent: Spent,
    /// The last assistant message ended in an error (its words), or was aborted.
    error: Option<String>,
    /// A retry that ran out, with its last error.
    retry_failed: Option<String>,
    /// The turn's end as Pi said it.
    pub result: Option<Result<(), String>>,
    /// The context's fill was read after the end.
    pub stats_read: bool,
    /// Thinking deltas came for the current assistant message.
    thought: bool,
}

impl Parser {
    pub fn record(&mut self, turn: &mut Turn, v: &Value) {
        match v["type"].as_str().unwrap_or("") {
            "response" => {
                let ok = v["success"] == true;
                match v["command"].as_str().unwrap_or("") {
                    "prompt" if !ok => {
                        self.result = Some(Err(said(&v["error"]).unwrap_or_else(|| "Pi did not take the message.".into())));
                    }
                    // `handled`: an extension's command took it and no turn began.
                    "prompt" if v["data"]["disposition"] == "handled" => self.result = Some(Ok(())),
                    "get_session_stats" if ok => {
                        let u = &v["data"]["contextUsage"];
                        turn.sink.context(u["tokens"].as_u64(), u["contextWindow"].as_u64());
                        self.stats_read = true;
                    }
                    "get_session_stats" => self.stats_read = true,
                    _ => {}
                }
            }
            "compaction_start" | "auto_compaction_start" => turn.sink.compacting(true),
            "compaction_end" | "auto_compaction_end" => {
                if v["aborted"] != true && v["result"].is_object() {
                    turn.sink.compacted(v["result"]["tokensBefore"].as_u64());
                } else {
                    turn.sink.compacting(false);
                }
            }
            "message_update" => {
                let e = &v["assistantMessageEvent"];
                match e["type"].as_str().unwrap_or("") {
                    "text_delta" => {
                        if let Some(t) = e["delta"].as_str() {
                            turn.text(t);
                        }
                    }
                    "thinking_delta" => {
                        if let Some(t) = e["delta"].as_str() {
                            self.thought = true;
                            turn.think(t);
                        }
                    }
                    "text_start" | "toolcall_start" => turn.end_thinking(),
                    _ => {}
                }
            }
            "message_start" if v["message"]["role"] == "assistant" => {
                turn.break_text();
                self.thought = false;
            }
            "message_end" if v["message"]["role"] == "assistant" => {
                let m = &v["message"];
                turn.end_thinking();
                self.add_usage(turn, &m["usage"]);
                if let (Some(p), Some(id)) = (m["provider"].as_str(), m["model"].as_str()) {
                    turn.sink.model(&format!("{p}/{id}"));
                }
                self.error = match m["stopReason"].as_str() {
                    Some("error") => Some(
                        m["errorMessage"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or("Pi's model answered with an error.").to_string(),
                    ),
                    _ => None,
                };
            }
            "tool_execution_start" => {
                if let Some(id) = v["toolCallId"].as_str() {
                    turn.tool_use(id, v["toolName"].as_str().unwrap_or("tool"), &v["args"], None);
                }
            }
            "tool_execution_end" => {
                if let Some(id) = v["toolCallId"].as_str() {
                    if !turn.has_tool(id) {
                        turn.tool_use(id, v["toolName"].as_str().unwrap_or("tool"), &v["args"], None);
                    }
                    let state = if v["isError"] == true { StepState::Failed } else { StepState::Ok };
                    turn.tool_result(id, &result_text(&v["result"]), state);
                }
            }
            "auto_retry_end" if v["success"] == false => {
                self.retry_failed = v["finalError"].as_str().map(str::to_string);
            }
            "agent_settled" => {
                turn.end_thinking();
                self.result = Some(if v["aborted"] == true {
                    Err("Pi stopped this turn itself.".into())
                } else {
                    match self.error.take().or(self.retry_failed.take()) {
                        Some(e) => Err(e),
                        None => Ok(()),
                    }
                });
            }
            _ => {}
        }
    }

    fn add_usage(&mut self, turn: &mut Turn, u: &Value) {
        if !u.is_object() {
            return;
        }
        let add = |a: Option<u64>, k: &str| Some(a.unwrap_or(0) + u[k].as_u64().unwrap_or(0));
        self.spent.input = add(self.spent.input, "input");
        self.spent.output = add(self.spent.output, "output");
        self.spent.cache_read = add(self.spent.cache_read, "cacheRead");
        self.spent.cache_write = add(self.spent.cache_write, "cacheWrite");
        if let Some(c) = u["cost"]["total"].as_f64().filter(|c| c.is_finite() && *c > 0.0) {
            self.spent.cost_usd = Some(self.spent.cost_usd.unwrap_or(0.0) + c);
        }
        turn.spent(self.spent.clone());
    }
}

/// A tool's result as text: its text blocks, one after another.
fn result_text(r: &Value) -> String {
    let parts: Vec<&str> = r["content"].as_array().into_iter().flatten().filter_map(|c| c["text"].as_str()).collect();
    if parts.is_empty() { line_turn::tool_text(Some(r).filter(|r| !r.is_null() && !r.is_object())) } else { parts.join("\n") }
}

fn said(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.trim().is_empty()).map(str::to_string)
}

// ---------- what is read without a turn ----------

/// Where Pi keeps its setup and sign-in: `$PI_CODING_AGENT_DIR`, else `~/.pi/agent` (`docs/configuration.md`).
pub fn agent_dir() -> Option<PathBuf> {
    if !line_turn::user_home_overridden()
        && let Some(d) = std::env::var_os("PI_CODING_AGENT_DIR").filter(|d| !d.is_empty())
    {
        return Some(PathBuf::from(d));
    }
    line_turn::user_home().map(|h| h.join(".pi").join("agent"))
}

/// Whether Pi keeps a sign-in file (`auth.json`) in its folder. r17-terms: only looked for, never opened: what is in it
/// (its sign-ins' tokens) is Pi's own.
pub fn has_auth_file(dir: Option<&Path>) -> bool {
    dir.is_some_and(|d| d.join("auth.json").is_file())
}

/// A provider's id as a name ("openai" is "OpenAI").
pub fn provider_name(id: &str) -> String {
    match id {
        "anthropic" => "Anthropic".into(),
        "openai" => "OpenAI".into(),
        "openai-codex" => "ChatGPT".into(),
        "google" | "google-gemini" => "Google Gemini".into(),
        "google-vertex" => "Google Vertex AI".into(),
        "github-copilot" => "GitHub Copilot".into(),
        "openrouter" => "OpenRouter".into(),
        "xai" => "xAI".into(),
        "deepseek" => "DeepSeek".into(),
        "mistral" => "Mistral".into(),
        "groq" => "Groq".into(),
        "amazon-bedrock" | "bedrock" => "Amazon Bedrock".into(),
        "azure" => "Azure OpenAI".into(),
        "radius" => "Radius".into(),
        "ollama" => "Ollama".into(),
        other => {
            let mut c = other.chars();
            match c.next() {
                Some(f) => f.to_uppercase().chain(c).collect::<String>().replace('-', " "),
                None => String::new(),
            }
        }
    }
}

/// Its models from `get_available_models` (only the providers it holds credentials for: `ModelRuntime`'s
/// `available`), each `provider/id` with its provider and how it is paid for where `how` says (r17-terms: Lumen no
/// longer reads that from Pi's sign-in file, so the probe passes none).
pub fn models_from(list: &Value, how: &[(String, String)]) -> Vec<Model> {
    let mut out: Vec<Model> = Vec::new();
    for m in list.as_array().into_iter().flatten() {
        let (Some(p), Some(id)) = (m["provider"].as_str(), m["id"].as_str()) else { continue };
        let full = format!("{p}/{id}");
        if out.iter().any(|x| x.id == full) {
            continue;
        }
        let paid = match how.iter().find(|(k, _)| k == p).map(|(_, t)| t.as_str()) {
            Some("oauth") => Some(ModelPaid::Plan),
            Some(_) => Some(ModelPaid::Api),
            None => None,
        };
        out.push(Model {
            fast_tier: None,
            name: m["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(id).to_string(),
            id: full,
            provider: Some(provider_name(p)),
            // A model that does not reason takes no thinking level.
            efforts: (m["reasoning"] == false).then(Vec::new),
            paid,
        });
    }
    out
}

/// What is read without a turn: its sign-in (its `auth.json`, a provider's key in the environment, or any model it
/// can use), its models from its RPC mode's `get_available_models`, offline (`--offline`: no catalogue fetched) and in
/// a session kept nowhere (`--no-session`).
pub async fn probe(search: &Search, home: &Path) -> Option<Found> {
    let exe = search.find(PROGRAM)?;
    // Another instance's own agent directory, else its own values' or this computer's.
    let dir = search
        .instance_env()
        .into_iter()
        .rev()
        .find(|(k, v)| k == "PI_CODING_AGENT_DIR" && v.as_deref().is_some_and(|v| !v.is_empty()))
        .and_then(|(_, v)| v.map(PathBuf::from))
        .or_else(agent_dir);
    let has_file = has_auth_file(dir.as_deref());
    let got = crate::probe::exchange_lines(
        &exe,
        &["--mode", "rpc", "--no-session", "--offline"],
        home,
        &[json!({"id": "lumen-models", "type": "get_available_models"})],
        |v| v["id"] == "lumen-models",
    )
    .await;
    let mut found = Found::default();
    if let Some(r) = got.iter().find(|v| v["id"] == "lumen-models" && v["success"] == true) {
        found.models = models_from(&r["data"]["models"], &[]);
    }
    // The providers it can use, as its own answer names them (never its sign-in file's contents).
    let mut names: Vec<String> = Vec::new();
    for m in &found.models {
        if let Some(p) = &m.provider
            && !names.contains(p)
        {
            names.push(p.clone());
        }
    }
    found.signed_in = Some(!found.models.is_empty() || has_file);
    found.plan = match names.len() {
        0 => None,
        1..=3 => Some(names.join(", ")),
        n => Some(format!("{}, and {} more", names[..2].join(", "), n - 2)),
    };
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_level_gives_pi_only_the_tools_it_may_use() {
        assert_eq!(level_args(Access::Plan), ["--tools", "read,grep,find,ls,tool_search,mcp__*"]);
        assert_eq!(level_args(Access::AcceptEdits), ["--tools", "read,grep,find,ls,edit,write,tool_search,mcp__*"]);
        assert!(level_args(Access::Auto).is_empty());
        assert!(level_args(Access::FullAccess).is_empty());
        assert_eq!(level_args(Access::Unknown), level_args(Access::Plan));
        let t = access_table();
        assert_eq!((t.plan, t.accept_edits, t.auto, t.full_access), (AccessKind::Asks, AccessKind::Asks, AccessKind::Unasked, AccessKind::Unasked));
    }

    #[test]
    fn models_are_provider_and_id_with_their_provider_named() {
        let list = json!([
            {"id": "claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "provider": "anthropic", "reasoning": true},
            {"id": "gpt-5.4", "name": "GPT-5.4", "provider": "openai-codex", "reasoning": true},
            {"id": "llama", "provider": "ollama", "reasoning": false},
            {"id": "claude-sonnet-4-5", "name": "again", "provider": "anthropic"}
        ]);
        let how = vec![("anthropic".to_string(), "api_key".to_string()), ("openai-codex".to_string(), "oauth".to_string())];
        let ms = models_from(&list, &how);
        let got: Vec<(&str, &str, Option<&str>, Option<ModelPaid>)> =
            ms.iter().map(|m| (m.id.as_str(), m.name.as_str(), m.provider.as_deref(), m.paid)).collect();
        assert_eq!(
            got,
            vec![
                ("anthropic/claude-sonnet-4-5", "Claude Sonnet 4.5", Some("Anthropic"), Some(ModelPaid::Api)),
                ("openai-codex/gpt-5.4", "GPT-5.4", Some("ChatGPT"), Some(ModelPaid::Plan)),
                ("ollama/llama", "llama", Some("Ollama"), None),
            ]
        );
        assert_eq!(ms[2].efforts, Some(vec![]), "a model that does not reason takes no level");
        assert_eq!(ms[0].efforts, None);
    }

    #[test]
    fn its_auth_file_is_looked_for_never_read() {
        let dir = std::env::temp_dir().join(format!("lumen-pi-auth-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!has_auth_file(Some(&dir)));
        std::fs::write(dir.join("auth.json"), "not json").unwrap();
        assert!(has_auth_file(Some(&dir)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn words_that_mean_no_credentials() {
        assert!(signed_out("No API key found for anthropic. Use /login or set ANTHROPIC_API_KEY"));
        assert!(!signed_out("The tests passed."));
    }
}
