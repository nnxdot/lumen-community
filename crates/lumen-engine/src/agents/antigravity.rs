//! Antigravity, Google's agent CLI, driven as Lumen drives it (`Server/lumen-server.py`, `LineRun` and
//! `AntigravityParser`): one `agy -p <prompt> --output-format stream-json` process per message, its
//! `step_update` events (the agent's reply, its tool calls) and one `result`, the conversation continued with
//! `--conversation`. What each access level passes is `Server/testdata/access-levels.json` (its `gemini` row).
//!
//! It runs headless with nothing to answer an approval, so it never asks through Lumen: at Plan it can change
//! nothing, at Full access it is asked nothing, and at Auto-edit and Auto whether a command it would ask about is
//! refused or run cannot be told. Those two levels carry a note that says so ([`access_notes`]).
//!
//! Every shape read here is from Lumen's code and the CLI's headless documentation as Lumen quotes it; none was seen
//! from a real `agy` by this engine (AGENTS-B.md).
//!
//! r17-agy: an `agy` that has `agy acp` (1.5.3 and later, [`ACP_FROM`]) is driven over the Agent Client Protocol
//! instead, through Lumen's ACP driver (`acp.rs`), because that is the one way Antigravity takes MCP servers for one
//! run: `mcpServers` in `session/new` (Lumen's tools by address, her servers). `agy -p` reads servers only from its
//! own settings file (no `--mcp-config`; antigravity-cli issue 342), which Lumen never writes. Over ACP its approvals
//! come to her as requests, a model is chosen in the session where it lists it, the effort where it offers one, Stop
//! is `session/cancel`, and its own question tool is a card as on the `-p` route. An older `agy`, or one whose version
//! can't be read, runs as before.

use std::path::{Path, PathBuf};

use lumen_proto::*;
use serde_json::{Value, json};

use super::{
    AgentDriver, BoxFuture, RunCtx, RunOutcome, RunSink, describe,
    line_turn::{self, LineParser, Turn, fail, parsed_arguments, said, tool_text},
};
use crate::{probe::Found, proc::Search};

pub struct Antigravity;

pub const ID: &str = "antigravity";
pub const PROGRAM: &str = "agy";
/// Signing in happens inside its own screen: run it, and sign in there.
pub const SIGN_IN: &str = "agy";
/// Files are named in the message by their path; pictures too on the `agy -p` route (it is not given them as images
/// there; over `agy acp` they are, `Images` in `detect`). No steering, no fork of its conversation (a fork starts a
/// new one, briefed), no plan rows, no slash commands.
pub const ABILITIES: &[AgentAbility] = &[AgentAbility::Files, AgentAbility::Effort];
/// The effort levels Lumen ranks, in order (`Catalog.EFFORT_LEVELS`).
pub const EFFORT_LEVELS: &[&str] = &["minimal", "low", "medium", "high", "xhigh", "max"];
/// Gemini CLI's model aliases, which Antigravity does not take.
const ALIASES: &[&str] = &["auto", "pro", "flash", "flash-lite"];
/// r17-agy: the first `agy` with `agy acp` taking `mcpServers` in `session/new` (third-party adapters' word; 1.5.0 lists
/// `acp` in its help).
pub const ACP_FROM: (u32, u32, u32) = (1, 5, 3);

/// r18-agyuse: the first `agy` seen with `agy usage` (her 1.5.22, 2026-12-02; Google's note: "`agy usage`: same quota
/// check as `agy -p "/usage"`, less typing. `--json` works too"). An older `agy`, or one whose version can't be read,
/// is never asked: one without the command could take `usage` for a prompt, which is a turn.
pub const USAGE_FROM: (u32, u32, u32) = (1, 5, 22);

/// r17-agy: whether a version `agy --version` printed (`1.5.9`, `agy 1.6.0`, `v1.5.3-beta`) has `agy acp`.
pub fn has_acp(version: &str) -> bool {
    at_least(version, ACP_FROM)
}

/// r18-agyuse: whether a version `agy --version` printed has `agy usage`.
pub fn has_usage(version: &str) -> bool {
    at_least(version, USAGE_FROM)
}

fn at_least(version: &str, from: (u32, u32, u32)) -> bool {
    let start = version.find(|c: char| c.is_ascii_digit());
    let Some(start) = start else { return false };
    let nums: Vec<u32> = version[start..]
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .next()
        .unwrap_or("")
        .split('.')
        .filter_map(|n| n.parse().ok())
        .collect();
    let v = (nums.first().copied().unwrap_or(0), nums.get(1).copied().unwrap_or(0), nums.get(2).copied().unwrap_or(0));
    !nums.is_empty() && v >= from
}

/// r17-agy: the version of the `agy` at a path, read once for each build of the file (by its size and modified time).
async fn version_of(program: &Path) -> Option<String> {
    use std::sync::{Mutex, OnceLock};
    type Seen = std::collections::HashMap<PathBuf, (Option<std::time::SystemTime>, u64, Option<String>)>;
    static SEEN: OnceLock<Mutex<Seen>> = OnceLock::new();
    let meta = std::fs::metadata(program).ok();
    let stamp = (meta.as_ref().and_then(|m| m.modified().ok()), meta.as_ref().map(|m| m.len()).unwrap_or(0));
    let seen = SEEN.get_or_init(Default::default);
    if let Some((t, n, v)) = seen.lock().unwrap().get(program)
        && (*t, *n) == stamp
    {
        return v.clone();
    }
    let v = line_turn::version(program, &["antigravity", "agy"]).await;
    // r18-speed: a version that could not be read (an `agy` busy updating itself, a slow first start) is asked again
    // next time, never kept: kept, it held every later turn on the older `agy -p` route until the file changed.
    if v.is_some() {
        seen.lock().unwrap().insert(program.to_path_buf(), (stamp.0, stamp.1, v.clone()));
    }
    v
}

/// r17-agy: over ACP its approvals reach her (a request in the thread), at Full access Lumen allows them itself.
///
/// r20-lumiask: at Auto the agent decides (`Reviewed`, as Claude Code's and Codex's auto modes). Lumen passes
/// Antigravity's own `auto` mode there (`acp.rs` `choose_mode`), which runs what it judges safe without asking and
/// sends only what it judges risky as a request: realrun r18 (`docs/realrun/r18/2606e9fa/helper-req2.jsonl` on
/// `realrun/r17`) saw a helper at Auto run `cmd /c echo hi` with no request. Its `accept-edits` mode (Auto-edit)
/// asked even for a read-only `git status` (realrun r17, R17-AGY item 6), so Auto-edit stays `Asks`.
pub fn access_table_acp() -> AccessTable {
    use AccessKind::*;
    super::table(Asks, Asks, Reviewed, Unasked)
}

/// r20-lumiask: what the access menu says of Antigravity over ACP at Auto.
pub const AUTO_DECIDES: &str = "Antigravity's auto mode runs what it judges safe without asking; risky commands come to you. At Auto-edit it asks before each command.";

/// r20-lumiask: the notes over ACP: Auto alone, where the agent decides.
pub fn access_notes_acp() -> AccessNotes {
    AccessNotes { auto: Some(AUTO_DECIDES.into()), ..AccessNotes::default() }
}

/// r17-agy: the model a run asks for in its ACP session: the thread's, with the effort in it where the model lists
/// each effort as a model of its own (`<model>-<effort>`), as the `-p` route's `--model` says it.
pub fn acp_model(ctx: &RunCtx, levels: Option<&[String]>) -> Option<String> {
    let m = ctx.model.clone().filter(|m| !m.is_empty() && m != "default" && !ALIASES.contains(&m.as_str()))?;
    Some(match levels.filter(|l| !l.is_empty()) {
        Some(levels) => format!("{m}-{}", nearest(ctx.effort.as_deref(), levels)),
        None => m,
    })
}

pub fn access_table() -> AccessTable {
    use AccessKind::*;
    super::table(Asks, Unknown, Unknown, Unasked)
}

pub fn access_notes() -> AccessNotes {
    AccessNotes {
        accept_edits: Some(
            "Antigravity runs here with nobody to answer it: whether a command it would ask about is refused or run, \
             Lumen can't tell."
                .into(),
        ),
        auto: Some(
            "Antigravity's auto mode runs here with nobody to answer it: whether what it would ask about is refused or \
             run, Lumen can't tell."
                .into(),
        ),
        full_access: Some(
            "On an Antigravity without `agy acp` (before 1.5.3), Full access runs as Auto: Lumen doesn't skip its own \
             checks there. With `agy acp`, Lumen answers each check itself."
                .into(),
        ),
        ..AccessNotes::default()
    }
}

/// The arguments each access level adds.
pub fn level_args(access: Access) -> Vec<String> {
    let a: &[&str] = match access {
        // A level this engine does not know is never run; were it reached, it is the narrowest, never Full access.
        Access::Plan | Access::Unknown => &["--mode", "plan"],
        Access::AcceptEdits => &["--mode", "accept-edits"],
        // r17-terms: the old `agy -p` route goes up to Auto. Full access skips Antigravity's own checks only on the
        // ACP route, where each one comes to Lumen as `session/request_permission` and is answered there; Lumen never
        // passes `--dangerously-skip-permissions`, a flag no published page says an integration may use.
        Access::Auto | Access::FullAccess => &["--mode", "auto"],
    };
    a.iter().map(|s| s.to_string()).collect()
}

/// The effort a model takes for the thread's, or the nearest it has (Lumen's `LineRun.nearest`).
pub fn nearest(effort: Option<&str>, levels: &[String]) -> String {
    if let Some(e) = effort
        && levels.iter().any(|l| l == e)
    {
        return e.to_string();
    }
    let rank = |l: &str| EFFORT_LEVELS.iter().position(|x| *x == l);
    if let Some(want) = effort.and_then(rank)
        && let Some(best) =
            levels.iter().filter_map(|l| rank(l).map(|r| (r, l))).min_by_key(|(r, _)| r.abs_diff(want)).map(|x| x.1)
    {
        return best.clone();
    }
    if levels.iter().any(|l| l == "medium") { "medium".into() } else { levels[levels.len() / 2].clone() }
}

/// The whole command line for a run, `prompt` as its argument says it. `levels`: the effort levels the thread's
/// model takes, when its listing said (each is then a model of its own, `<model>-<effort>`).
pub fn args(ctx: &RunCtx, prompt: String, levels: Option<&[String]>) -> Vec<String> {
    let mut a: Vec<String> = vec!["-p".into(), prompt, "--output-format".into(), "stream-json".into()];
    a.extend(level_args(ctx.access));
    let model = ctx.model.clone().filter(|m| !m.is_empty() && m != "default" && !ALIASES.contains(&m.as_str()));
    let mut effort_in_model = false;
    if let Some(mut m) = model {
        if let Some(levels) = levels.filter(|l| !l.is_empty()) {
            m = format!("{m}-{}", nearest(ctx.effort.as_deref(), levels));
            effort_in_model = true;
        }
        a.extend(["--model".into(), m]);
    }
    if let Some(e) = ctx.effort.as_ref().filter(|e| !e.is_empty())
        && !effort_in_model
    {
        a.extend(["--effort".into(), e.clone()]);
    }
    if let Some(s) = &ctx.session {
        a.extend(["--conversation".into(), s.clone()]);
    }
    a
}

impl AgentDriver for Antigravity {
    fn id(&self) -> &str {
        ID
    }

    fn detect(&self, search: &Search) -> BoxFuture<Agent> {
        let search = search.clone();
        Box::pin(async move {
            let (name, mark, access) = describe(ID);
            let found = search.find(PROGRAM);
            let version = match &found {
                Some(p) => version_of(p).await,
                None => None,
            };
            // r17-agy: over ACP its approvals reach her, so no level needs the note that Lumen can't tell; r20-lumiask:
            // Auto says the agent decides.
            let acp = version.as_deref().is_some_and(has_acp);
            let access = if acp { access_table_acp() } else { access };
            Agent {
                id: ID.into(),
                name: name.into(),
                mark: mark.into(),
                installed: found.is_some(),
                problem: (found.is_some() && version.is_none()).then_some(AgentProblem::FailedToStart),
                version,
                // Until `agy models` has been read: its own model only.
                models: vec![],
                default_model: None,
                efforts: None,
                access,
                // r17-agy: over ACP it has Lumen's tools, in a thread and a bot's job. r26-helpers (item 14): and it sees
                // pictures there: `agy acp` says `promptCapabilities.image` (1.5.9 on), and each comes as an image block
                // of the prompt (`acp.rs` `prompt`); an `agy acp` that didn't say so is told each one's path.
                can: if acp { [ABILITIES, &[AgentAbility::Images, AgentAbility::Tools]].concat() } else { ABILITIES.to_vec() },
                sign_in: None,
                bot: false,
                access_notes: Some(if acp { access_notes_acp() } else { access_notes() }),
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
                return fail("Antigravity is not installed", None, vec![]);
            };
            // r17-agy: Lumen's tools and her servers reach Antigravity only through `agy acp`.
            if version_of(&program).await.as_deref().is_some_and(has_acp) {
                let levels = ctx.model.as_deref().and_then(|m| model_levels(&ctx.home, &ctx.search, m));
                let opts = super::acp::AcpOpts {
                    // r17-terms: servers by address only where `agy` says it takes them (`mcpCapabilities.http`);
                    // otherwise Lumen's tools go through the stdio bridge and her stdio servers as they are.
                    http_always: false,
                    model: acp_model(&ctx, levels.as_deref()),
                    own_questions: true,
                };
                let config = super::acp::AcpConfig {
                    id: ID.into(),
                    name: Some("Antigravity".into()),
                    command: program.to_string_lossy().into_owned(),
                    arguments: vec!["acp".into()],
                    environment: Default::default(),
                    bot: false,
                };
                return super::acp::run_with(ctx, sink, program, config, ID.into(), "Antigravity".into(), opts).await;
            }
            sink.offer_compact(false);
            if sink.control().is_some() {
                return fail("Antigravity needs ACP to compact this session.", None, vec![]);
            }
            let (launched, _) = crate::proc::launch(&program);
            let prompt = ctx.prompt_text(false, ctx.session.is_none(), false);
            let prompt = match line_turn::prompt_argument(&ctx, &launched, ID, &prompt) {
                Ok(p) => p,
                Err(e) => return fail(format!("The message could not be written for Antigravity: {e}"), None, vec![]),
            };
            let levels = ctx.model.as_deref().and_then(|m| model_levels(&ctx.home, &ctx.search, m));
            let args = args(&ctx, prompt, levels.as_deref());
            let env = vec![("LUMEN_NEXT_THREAD".to_string(), Some(ctx.thread_id.clone()))];
            let mut parser = Parser::new(ctx.access == Access::Plan);
            line_turn::run(&ctx, &sink, ID, "Antigravity", &program, &args, &env, &mut parser).await
        })
    }
}

/// Reads `agy -p --output-format stream-json`.
pub struct Parser {
    /// At Plan it presents a plan for review and ends WAITING on it: a normal end there.
    plan: bool,
    conversation: Option<String>,
    /// The reply's text so far, by step index (a step's `text_delta` may repeat the whole reply when it is done).
    replies: std::collections::HashMap<i64, String>,
    result: Option<Result<(), String>>,
    results: u32,
    status: Option<String>,
    /// r17-ask: the steps of its own question tool already put to her as a card.
    asked: std::collections::HashSet<i64>,
}

/// r17-ask: what its own question tool's step says, in place of the "User Skipped" `agy -p` answers by itself.
pub const ASKED_YOU: &str = "Antigravity's own question tool can't wait for an answer here, so it went on without one. \
                             The question is on your screen: your answer goes to Antigravity as your next message.";
const ASKED_NOTHING: &str = "Antigravity's own question tool can't wait for an answer here, so it went on without one.";

impl Parser {
    pub fn new(plan: bool) -> Parser {
        Parser {
            plan,
            conversation: None,
            replies: Default::default(),
            result: None,
            results: 0,
            status: None,
            asked: Default::default(),
        }
    }

    fn conversation(&mut self, turn: &mut Turn, v: &Value) {
        if self.conversation.is_none()
            && let Some(c) = v["conversation_id"].as_str().filter(|c| !c.is_empty())
        {
            self.conversation = Some(c.to_string());
            turn.sink.session(c);
        }
    }

    fn step(&mut self, turn: &mut Turn, step: &Value) {
        self.conversation(turn, step);
        let index = step["step_index"].as_i64().unwrap_or(-1);
        let done = step["state"] == "DONE";
        match step["step_type"].as_str() {
            Some("agent_response") => {
                let Some(delta) = step["text_delta"].as_str().filter(|d| !d.is_empty()) else { return };
                let sofar = self.replies.get(&index).cloned();
                if sofar.is_none() {
                    turn.break_text();
                }
                let new = match &sofar {
                    Some(s) if delta.starts_with(s.as_str()) => &delta[s.len()..],
                    _ => delta,
                };
                self.replies.entry(index).or_default().push_str(new);
                turn.text(new);
            }
            Some("tool") => {
                let id = format!("agy-step-{index}");
                let info = &step["tool_info"];
                let name = step["tool_name"].as_str().or(info["name"].as_str()).unwrap_or("tool");
                let input = ["parameters", "input", "arguments", "args"]
                    .iter()
                    .find_map(|k| info.get(*k))
                    .map(parsed_arguments)
                    .unwrap_or(json!({}));
                // r17-ask (picture 25): its own question tool, which `agy -p` answers by itself as "User Skipped" with
                // nobody to ask. The question is put to her as a card all the same (once, as soon as its words are
                // there), and her answer goes to Antigravity as her next message.
                let own = super::is_own_question_tool(name);
                if own
                    && !self.asked.contains(&index)
                    && let Some(q) = super::own_question(&input)
                {
                    self.asked.insert(index);
                    turn.sink.question_left(q);
                }
                if !turn.has_tool(&id) {
                    turn.tool_use(&id, name, &input, None);
                }
                if own && done {
                    let words = if self.asked.contains(&index) { ASKED_YOU } else { ASKED_NOTHING };
                    // Drawn as Cursor's own question is: a step the agent's own tool could not do, with why.
                    turn.tool_result(&id, words, StepState::Denied);
                    return;
                }
                if done {
                    let status = info["status"].as_str().unwrap_or("").to_ascii_lowercase();
                    let error = info.get("error").filter(|e| !e.is_null());
                    let state = match status.as_str() {
                        "denied" | "rejected" => StepState::Denied,
                        "error" | "failed" => StepState::Failed,
                        _ if error.is_some() => StepState::Failed,
                        _ => StepState::Ok,
                    };
                    let output = if state == StepState::Ok {
                        tool_text(info.get("output").or(info.get("result")))
                    } else {
                        said(error).unwrap_or_else(|| "Failed".into())
                    };
                    turn.tool_result(&id, &output, state);
                }
            }
            _ => {}
        }
    }

    fn result_event(&mut self, turn: &mut Turn, r: &Value) {
        self.conversation(turn, r);
        if !turn.wrote
            && let Some(t) = r["response"].as_str()
        {
            turn.text(t);
        }
        if let Some(u) = r["usage"].as_object() {
            turn.spent(Spent {
                input: u.get("input_tokens").and_then(Value::as_u64),
                output: u.get("output_tokens").and_then(Value::as_u64),
                cache_read: u.get("cache_read_tokens").and_then(Value::as_u64),
                cache_write: None,
                cost_usd: None,
            });
        }
        let status = r["status"].as_str().unwrap_or("SUCCESS").to_ascii_uppercase();
        let ok = status == "SUCCESS" || (status == "WAITING" && self.plan);
        let error = said(r.get("error"));
        self.result = Some(if ok { Ok(()) } else { Err(status_words(&status, error)) });
        self.status = Some(status);
        self.results += 1;
    }
}

/// What each status but SUCCESS says (the headless docs' "Status values", as Lumen words them).
pub fn status_words(status: &str, error: Option<String>) -> String {
    match status {
        "ERROR" => error.unwrap_or_else(|| "Antigravity ended with an error.".into()),
        "CANCELED" | "CANCELLED" => "Antigravity cancelled the turn itself.".into(),
        "WAITING" => "Antigravity stopped: it was waiting for input it can't ask for here, such as a permission this \
                      access level doesn't give."
            .into(),
        "RUNNING" => "Antigravity ended before finishing.".into(),
        "INTERRUPTED" => "Antigravity was interrupted before finishing.".into(),
        "INVALID" => "Antigravity stopped: it reached a state it couldn't go on from.".into(),
        other => error.unwrap_or_else(|| format!("Antigravity ended with status {other}.")),
    }
}

impl LineParser for Parser {
    fn line(&mut self, turn: &mut Turn, line: &str) {
        let Ok(v) = serde_json::from_str::<Value>(line) else { return };
        match v["event"].as_str() {
            Some("step_update") => self.step(turn, &v["step_update"]),
            // The headless docs put it under "result"; it is read flat too.
            Some("result") => {
                let r = if v["result"].is_object() { v["result"].clone() } else { v.clone() };
                self.result_event(turn, &r);
            }
            _ => {}
        }
    }

    fn result(&self) -> Option<&Result<(), String>> {
        self.result.as_ref()
    }

    fn results(&self) -> u32 {
        self.results
    }

    /// Whether `agy -p` can write its result while sub-agents of its still work is unknown (CUT-10): one that goes on
    /// writing after its result is read on while it does.
    fn reads_on(&self) -> bool {
        true
    }

    fn finish(&mut self, turn: &mut Turn, code: Option<i32>, stderr: &[String]) -> Result<(), String> {
        let said = line_turn::last_line(stderr);
        if self.status.is_some() {
            // Its result was read, then a failed exit: its reason from stderr, where agy writes it (CUT-06).
            return match said {
                Some(s) if code.is_some_and(|c| c != 0) => Err(s),
                _ => Ok(()),
            };
        }
        match code {
            Some(0) if !turn.wrote => Err(said.unwrap_or_else(|| {
                "Antigravity finished without replying. Check it's signed in, or its API key, on this computer.".into()
            })),
            Some(0) => Ok(()),
            _ => Err(said.unwrap_or_else(|| "Antigravity stopped without saying why.".into())),
        }
    }
}

// ---------- what is read without a turn ----------

/// Where Antigravity keeps its own setup: a listing is only asked for once it is set up (or has a key), since
/// `agy models` may open a browser to sign in otherwise.
fn set_up_places() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(h) = line_turn::user_home() {
        out.push(h.join(".gemini").join("antigravity-cli"));
    }
    if !line_turn::user_home_overridden() {
        for var in ["APPDATA", "LOCALAPPDATA"] {
            if let Some(v) = std::env::var_os(var) {
                let v = PathBuf::from(v);
                out.push(v.join(".gemini").join("antigravity-cli"));
                out.push(v.join("antigravity-cli"));
            }
        }
    }
    out
}

fn configured(search: &Search) -> bool {
    let env = search.instance_env();
    if has_key()
        || env.iter().any(|(k, v)| {
            matches!(k.as_str(), "GEMINI_API_KEY" | "GOOGLE_API_KEY") && v.as_ref().is_some_and(|s| !s.is_empty())
        })
    {
        return true;
    }
    if let Some((_, Some(dir))) = env.iter().rev().find(|(k, _)| k == "HOME" || k == "USERPROFILE") {
        return Path::new(dir).join(".gemini").join("antigravity-cli").is_dir();
    }
    set_up_places().iter().any(|p| p.is_dir())
}

fn has_key() -> bool {
    !line_turn::user_home_overridden()
        && ["GEMINI_API_KEY", "GOOGLE_API_KEY"].iter().any(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty()))
}

// Scope both the picker and turn-time suffix rules to the exact installation and account.
// The file never contains credentials or paths. Ignore the old shared catalogue and failure stamp.
#[derive(serde::Serialize, serde::Deserialize)]
struct Catalogue {
    models: Vec<Model>,
    efforts: Vec<String>,
    default: Option<String>,
    by_option: Vec<String>,
}

pub(crate) fn listing_path(home: &Path, search: &Search) -> Option<PathBuf> {
    let exe = search.find(PROGRAM)?;
    let id = search.instance.as_ref().map_or(ID, |i| &i.id);
    let env = search.instance_env();
    let vars = ["HOME", "USERPROFILE", "GEMINI_API_KEY", "GOOGLE_API_KEY"].map(std::env::var_os);
    let bytes = serde_json::to_vec(&(id, exe, env, vars)).ok()?;
    let key = ring::digest::digest(&ring::digest::SHA256, &bytes);
    let name = key.as_ref().iter().map(|b| format!("{b:02x}")).collect::<String>();
    Some(home.join("agents").join(format!("agy-{name}.json")))
}

fn cached(path: &Path) -> Option<Catalogue> {
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub(crate) fn restore(path: &Path, agent: &mut Agent) {
    if let Some(c) = cached(path) {
        agent.models = c.models;
        agent.efforts = (!c.efforts.is_empty()).then_some(c.efforts);
        agent.default_model = c.default;
    }
}

fn model_levels(home: &Path, search: &Search, model: &str) -> Option<Vec<String>> {
    let c = cached(&listing_path(home, search)?)?;
    if c.by_option.iter().any(|m| m == model) {
        return None;
    }
    c.models.into_iter().find(|m| m.id == model)?.efforts.filter(|v| !v.is_empty())
}

/// A listed model: its id as `--model` takes it, its name, and the effort levels it has when each was listed as a
/// model of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub efforts: Vec<String>,
}

/// `agy models`: one model per line, named the way `--model` takes it ("Gemini 3.1 Pro (High)"), maybe bulleted,
/// marked as current or under a heading; a line with " - " is an id and its name; one in columns keeps its first
/// column (Lumen's `ModelLists.antigravity`).
pub fn parse_models(output: &str) -> Vec<Listed> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for raw in strip_ansi(output).lines() {
        let line = strip_bullet(raw.trim());
        let line = strip_marker(line);
        let line = first_column(line).trim().to_string();
        let lower = line.to_lowercase();
        let skip =
            ["available", "models", "loading", "fetching", "error", "usage", "warning", "note", "you ", "sign", "run ", "use "];
        if line.is_empty()
            || line.ends_with(':')
            || line.chars().count() > 80
            || !line.chars().next().is_some_and(char::is_alphanumeric)
            || skip.iter().any(|s| lower.starts_with(s))
            // r17-realagents: `agy models` 1.5.21 listed "Fetching available models..." as a model on her PC.
            || line.ends_with("...")
            || line.ends_with('…')
        {
            continue;
        }
        let (id, name) = match line.split_once(" - ") {
            Some((i, n)) => (i.trim().to_string(), n.trim().to_string()),
            None => (line.clone(), line.clone()),
        };
        let name = if name.is_empty() { id.clone() } else { name };
        if seen.insert(id.clone()) {
            out.push(Listed { id, name, efforts: vec![] });
        }
    }
    grouped(out)
}

/// Each effort listed as a model (`claude-opus-5-5-low`, `-high`) becomes one model with those efforts
/// (Lumen's `Catalog.grouped`).
pub fn grouped(models: Vec<Listed>) -> Vec<Listed> {
    let split = |id: &str| {
        let (base, effort) = id.rsplit_once('-')?;
        EFFORT_LEVELS.contains(&effort).then(|| (base.to_string(), effort.to_string()))
    };
    let mut levels: std::collections::HashMap<String, Vec<String>> = Default::default();
    for m in &models {
        if let Some((b, e)) = split(&m.id) {
            levels.entry(b).or_default().push(e);
        }
    }
    let grouped = |base: &str| levels.get(base).is_some_and(|l| l.len() >= 2);
    // r24-tools: a model listed alone as well as by each level (`gemini-4-neon` beside `gemini-4-neon-high`) is that
    // one model with its levels, named as the listing named it, wherever in the list it came: taken first alone, it
    // used to hide its levels.
    let names: std::collections::HashMap<String, String> =
        models.iter().filter(|m| grouped(&m.id) && m.name != m.id).map(|m| (m.id.clone(), m.name.clone())).collect();
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for m in models {
        let group = match split(&m.id) {
            Some((base, _)) if grouped(&base) => Some(base),
            _ if grouped(&m.id) => Some(m.id.clone()),
            _ => None,
        };
        match group {
            Some(base) => {
                if seen.insert(base.clone()) {
                    let efforts: Vec<String> = EFFORT_LEVELS
                        .iter()
                        .filter(|e| levels[&base].iter().any(|x| x.as_str() == **e))
                        .map(|e| e.to_string())
                        .collect();
                    let name = names.get(&base).cloned().unwrap_or_else(|| pretty_name(&base));
                    out.push(Listed { name, id: base, efforts });
                }
            }
            None => {
                if seen.insert(m.id.clone()) {
                    out.push(m);
                }
            }
        }
    }
    out
}

/// "claude-opus-5-5" → "Claude Opus 5.5", "gpt-oss-120b" → "GPT OSS 120B" (Lumen's `Catalog.pretty_name`).
pub fn pretty_name(id: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for part in id.split('-').filter(|p| !p.is_empty()) {
        let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
        if let Some(last) = words.last_mut()
            && digits(last)
            && digits(part)
            && part.len() <= 2
        {
            *last = format!("{last}.{part}");
        } else if part == "gpt"
            || part == "oss"
            || (part.starts_with(|c: char| c.is_ascii_digit()) && part.ends_with(|c: char| c.is_ascii_alphabetic()))
        {
            words.push(part.to_uppercase());
        } else {
            let mut c = part.chars();
            words.push(c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default());
        }
    }
    words.join(" ")
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' && it.peek() == Some(&'[') {
            it.next();
            for d in it.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn strip_bullet(s: &str) -> &str {
    for b in ["*", "-", "•", ">", "›", "→", "✓", "✔", "●", "○", "◉"] {
        if let Some(rest) = s.strip_prefix(b)
            && rest.starts_with(char::is_whitespace)
        {
            return rest.trim_start();
        }
    }
    let digits = s.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 {
        let rest = &s[digits..];
        if let Some(r) = rest.strip_prefix('.').or_else(|| rest.strip_prefix(')'))
            && r.starts_with(char::is_whitespace)
        {
            return r.trim_start();
        }
    }
    s
}

fn strip_marker(s: &str) -> &str {
    let t = s.trim_end();
    // A marker at the end, matched without regard to ASCII case.
    let cut = |mark: &str| {
        let n = t.len().checked_sub(mark.len())?;
        (t.is_char_boundary(n) && t[n..].eq_ignore_ascii_case(mark)).then(|| t[..n].trim_end())
    };
    for m in ["current", "default", "selected", "active", "in use"] {
        for (open, close) in [("(", ")"), ("[", "]")] {
            if let Some(r) = cut(&format!("{open}{m}{close}")) {
                return r;
            }
        }
        for arrow in ["←", "<-", "<"] {
            if let Some(r) = cut(&format!("{arrow} {m}")) {
                return r;
            }
        }
    }
    for c in ["✓", "✔", "*"] {
        if let Some(r) = t.strip_suffix(c) {
            return r.trim_end();
        }
    }
    t
}

fn first_column(s: &str) -> &str {
    let tab = s.find('\t');
    let spaces = s.find("  ");
    match (tab, spaces) {
        (Some(a), Some(b)) => &s[..a.min(b)],
        (Some(a), None) | (None, Some(a)) => &s[..a],
        _ => s,
    }
}

/// Discover models without waiting for quota. A failed listing never replaces a working one.
pub(crate) async fn models(search: &Search, home: &Path, interactive_retry: bool) -> Option<Found> {
    let exe = search.find(PROGRAM)?;
    let path = listing_path(home, search)?;
    // A recent successful listing is already in the picker. Avoid spawning another
    // ACP session on Windows when reopening the app. Manual checks always go live.
    let saved = cfg!(windows) && !interactive_retry && cached(&path).is_some_and(|c| !c.models.is_empty());
    if saved
        && std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age.as_secs() < 900)
    {
        return None;
    }
    let mut found = Found::default();
    let set_up = configured(search);
    // r27-steer (Sam's 91: "antigravity models dont even show"): an `agy` with `agy acp` is asked what its own ACP
    // session offers (`initialize`, then `session/new` in an empty folder of Lumen's own: no prompt, nothing spent),
    // the way every run of it chooses: its models and each one's thinking levels. `agy models` (an older `agy`, or a
    // session that listed none) as before, and only once it is set up: it may open a window to sign in.
    let acp = version_of(&exe).await.as_deref().is_some_and(has_acp);
    let mut listed: Vec<Listed> = Vec::new();
    let mut by_option: Vec<String> = Vec::new();
    if acp {
        let (l, current, own) = acp_listing(&exe, home).await;
        listed = l;
        by_option = own;
        found.default_model = current;
    }
    // The legacy command can open a sign-in flow. Never launch that fallback
    // on a background ACP failure when we already have a usable Windows picker.
    if listed.is_empty() && set_up && !(acp && saved) {
        if let Some((0, text)) = crate::probe::ask_text(&exe, &["models"], home).await {
            listed = parse_models(&text);
        }
        found.default_model = None;
        by_option.clear();
    }
    if listed.is_empty() {
        return None;
    }
    // Round 15 (lane keys): each model keeps its own levels (none where `agy models` lists it alone); the agent's
    // list is all of them merged, for older apps. r27-steer: a model its session offers with no levels of its own
    // is left to the agent's list (`None`), never "no levels".
    for m in &listed {
        let efforts = (!m.efforts.is_empty() || !acp).then(|| m.efforts.clone());
        found.models.push(Model { id: m.id.clone(), name: m.name.clone(), efforts, ..Default::default() });
        crate::probe::merge_levels(&mut found.efforts, Some(&m.efforts));
    }
    found.efforts.sort_by_key(|e| EFFORT_LEVELS.iter().position(|x| x == e));
    if listing_path(home, search).as_ref() == Some(&path) {
        let c = Catalogue {
            models: found.models.clone(),
            efforts: found.efforts.clone(),
            default: found.default_model.clone(),
            by_option,
        };
        if let Ok(bytes) = serde_json::to_vec(&c) {
            let _ = std::fs::create_dir_all(home.join("agents"));
            let _ = crate::setup::health::write_atomic(&path, &bytes);
        }
    }
    Some(found)
}

/// r27-steer (Sam's 91): the models and thinking levels an `agy acp` session offers: `initialize`, then `session/new`
/// in an empty folder of Lumen's own (no prompt, nothing spent). Returns the models (each with its levels), the one the
/// session opened with, and the ids whose levels came from the session's `thought_level` option (set there, not as a
/// model id of their own).
async fn acp_listing(exe: &Path, home: &Path) -> (Vec<Listed>, Option<String>, Vec<String>) {
    let scratch = crate::probe::Scratch::new(home);
    let cwd = scratch.0.to_string_lossy().into_owned();
    let got = crate::probe::exchange_in_turn(
        exe,
        &["acp"],
        home,
        &[
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": 1, "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false}, "clientInfo": {"name": "lumen-next", "title": "Lumen Next", "version": env!("CARGO_PKG_VERSION")}}}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "session/new", "params": {"cwd": cwd, "mcpServers": []}}),
        ],
    )
    .await;
    match got.iter().find(|v| v["id"] == 2 && v.get("result").is_some()) {
        Some(r) => session_models(&r["result"]),
        None => (vec![], None, vec![]),
    }
}

/// r27-steer (Sam's 91): a `session/new` result's models as Lumen lists them. Its `model` config option names each
/// model (base ids, `gemini-4-neon`); ACP's `models.availableModels` may list each level as a model of its own
/// (`gemini-4-neon-high`), which become that model's levels; the `thought_level` option gives the levels of the model
/// the session opened with where nothing else does.
pub fn session_models(result: &Value) -> (Vec<Listed>, Option<String>, Vec<String>) {
    let mut ids: Vec<Listed> = Vec::new();
    let mut push = |id: &str, name: Option<&str>| {
        if !id.is_empty() && !ids.iter().any(|m| m.id == id) {
            ids.push(Listed { id: id.into(), name: name.filter(|n| !n.is_empty()).unwrap_or(id).into(), efforts: vec![] });
        }
    };
    // Its `model` config option first (the names it gives each), then the legacy list beside it.
    let opts = result["configOptions"].as_array();
    let option = opts.and_then(|o| o.iter().find(|o| o["category"] == "model" || (o["category"].is_null() && o["id"] == "model")));
    for o in option.and_then(|o| o["options"].as_array()).into_iter().flatten() {
        match o["options"].as_array() {
            Some(group) => group.iter().for_each(|g| push(g["value"].as_str().unwrap_or(""), g["name"].as_str())),
            None => push(o["value"].as_str().unwrap_or(""), o["name"].as_str()),
        }
    }
    for x in result["models"]["availableModels"].as_array().into_iter().flatten() {
        push(x["modelId"].as_str().unwrap_or(""), x["name"].as_str());
    }
    let mut current = option
        .and_then(|o| o["currentValue"].as_str())
        .or(result["models"]["currentModelId"].as_str())
        .map(str::to_string);
    ids.retain(|m| !ALIASES.contains(&m.id.as_str()));
    let mut listed = grouped(ids);
    // The model it opened with, as Lumen lists it (a level variant is its model).
    current = current.map(|c| match c.rsplit_once('-') {
        Some((b, e)) if EFFORT_LEVELS.contains(&e) && listed.iter().any(|m| m.id == b) => b.to_string(),
        _ => c,
    });
    // That model takes the session's `thought_level` levels where its own list gave it none.
    let mut by_option = Vec::new();
    if let Some((_, levels)) = super::acp::config_option(result, "thought_level") {
        let levels: Vec<String> = EFFORT_LEVELS.iter().filter(|e| levels.iter().any(|l| l == *e)).map(|e| e.to_string()).collect();
        if let Some(m) = listed.iter_mut().find(|m| Some(&m.id) == current.as_ref())
            && m.efforts.is_empty()
            && !levels.is_empty()
        {
            m.efforts = levels;
            by_option.push(m.id.clone());
        }
    }
    (listed, current, by_option)
}

// ---------- r18-agyuse: its limits, from `agy usage --json` ----------

/// Its limits from `agy usage --json`, where its version has the command and it is set up; `None` (usage left as it
/// is) for anything else: an older or unreadable version, a failed answer, an answer with no window Lumen can name.
/// `agy -p "/usage"` is never used: that is a turn.
pub(crate) async fn read_usage(search: &Search, home: &Path) -> Option<Vec<UsageWindow>> {
    let exe = search.find(PROGRAM)?;
    if !version_of(&exe).await.as_deref().is_some_and(has_usage) {
        return None;
    }
    if !configured(search) {
        return None;
    }
    let (code, text) = crate::probe::ask_text(&exe, &["usage", "--json"], home).await?;
    if code != 0 {
        return None;
    }
    let start = text.find('{')?;
    let v: Value = serde_json::Deserializer::from_str(&text[start..]).into_iter::<Value>().next()?.ok()?;
    let w = usage_windows(&v);
    (!w.is_empty()).then_some(w)
}

/// `agy usage --json`'s answer as usage windows (her 1.5.22's, `docs/realrun/r18/agy-usage.json` on the real-run
/// branch): `command.data.groups[]`, each a group of models sharing its limits (`name`, `description`: "Models within
/// this group: A, B"), with `buckets[]` of `{window: "weekly" | "5h", remaining_fraction, reset_time}`. Each window
/// carries its group's name (also as `model`, for apps from before) and its models; a `reset_time` at or before 1970
/// is none (a window not used yet, all of it left). The groups in its order, each one's shortest window first.
pub fn usage_windows(v: &Value) -> Vec<UsageWindow> {
    if v["status"].as_str().is_some_and(|s| !s.eq_ignore_ascii_case("success")) {
        return vec![];
    }
    let mut out = Vec::new();
    for g in v["command"]["data"]["groups"].as_array().into_iter().flatten() {
        let Some(name) = g["name"].as_str().map(str::trim).filter(|n| !n.is_empty()) else { continue };
        let models = group_models(g["description"].as_str().unwrap_or(""));
        let mut windows: Vec<UsageWindow> = g["buckets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|b| {
                let window = match b["window"].as_str()?.to_ascii_lowercase().as_str() {
                    "5h" | "five_hour" | "five-hour" => UsageWindowName::FiveHours,
                    "weekly" | "week" => UsageWindowName::Week,
                    "monthly" | "month" => UsageWindowName::Month,
                    _ => return None,
                };
                let left = b["remaining_fraction"].as_f64().filter(|f| f.is_finite())?.clamp(0.0, 1.0);
                Some(UsageWindow {
                    name: window,
                    used_pct: ((1.0 - left) * 10_000.0).round() / 100.0,
                    resets_at: b["reset_time"].as_str().and_then(rfc3339_ms).filter(|t| *t > 0),
                    model: Some(name.to_string()),
                    group: Some(name.to_string()),
                    group_models: models.clone(),
                })
            })
            .collect();
        windows.sort_by_key(|w| match w.name {
            UsageWindowName::FiveHours => 0,
            UsageWindowName::Week => 1,
            _ => 2,
        });
        out.extend(windows);
    }
    out
}

/// The models a group's description names ("Models within this group: Gemini 4 Neon, Orchestrator (Neon)").
fn group_models(description: &str) -> Vec<String> {
    let Some((_, list)) = description.split_once(':') else { return vec![] };
    list.split(',')
        .map(|m| m.trim().trim_end_matches('.').trim())
        .filter(|m| !m.is_empty())
        .map(str::to_string)
        .collect()
}

/// An RFC 3339 time ("2026-12-08T19:58:32Z", with or without a fraction or an offset) in milliseconds.
pub(crate) fn rfc3339_ms(t: &str) -> Option<i64> {
    let t = t.trim();
    let num = |s: &str| s.parse::<i64>().ok();
    let (date, rest) = t.split_once(['T', 't', ' '])?;
    let mut d = date.split('-');
    let (y, mo, da) = (num(d.next()?)?, num(d.next()?)?, num(d.next()?)?);
    let split = rest.find(['Z', 'z', '+', '-']).unwrap_or(rest.len());
    let (clock, zone) = rest.split_at(split);
    let mut c = clock.split(':');
    let (h, mi) = (num(c.next()?)?, num(c.next()?)?);
    let sec: f64 = c.next().unwrap_or("0").parse().ok()?;
    let offset = match zone.chars().next() {
        None | Some('Z') | Some('z') => 0,
        Some(sign) => {
            let (oh, om) = zone[1..].split_once(':').unwrap_or((&zone[1..], "0"));
            let m = num(oh)? * 60 + num(om)?;
            if sign == '-' { -m } else { m }
        }
    };
    if !(1..=12).contains(&mo) || !(1..=31).contains(&da) {
        return None;
    }
    // Days from the civil date (Howard Hinnant's algorithm).
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if mo > 2 { mo - 3 } else { mo + 9 }) + 2) / 5 + da - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let secs = days * 86_400 + h * 3_600 + mi * 60 - offset * 60;
    Some(secs * 1_000 + (sec * 1_000.0).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_as_it_lists_them() {
        assert!(parse_models("Gemini 4 Carbon\nFetching available models...\n").iter().all(|m| !m.name.contains("Fetching")));
        let out = "\u{1b}[1mAvailable models:\u{1b}[0m\n  * Gemini 3.1 Pro (High)  (current)\n  - claude-opus-5-5-low\n  - claude-opus-5-5-high\n  gemini-flash - Gemini Flash\n  Run `agy models --help` for more\n  solo-max\n";
        let m = parse_models(out);
        assert_eq!(
            m,
            vec![
                Listed { id: "Gemini 3.1 Pro (High)".into(), name: "Gemini 3.1 Pro (High)".into(), efforts: vec![] },
                Listed {
                    id: "claude-opus-5-5".into(),
                    name: "Claude Opus 5.5".into(),
                    efforts: vec!["low".into(), "high".into()]
                },
                Listed { id: "gemini-flash".into(), name: "Gemini Flash".into(), efforts: vec![] },
                Listed { id: "solo-max".into(), name: "solo-max".into(), efforts: vec![] },
            ]
        );
    }

    /// r24-tools (Sam's item 12): `agy models` as her 1.5.22 listed it, rebuilt from what her engine made of it
    /// (`docs/realrun/r18/agy-model.jsonl` on `realrun/r17`: the raw text was not kept; each level is listed as a
    /// model of its own, `<model>-<level>`). Gemini 4 Neon takes low, medium, high and xhigh, as T3 Code lists it.
    const HER_MODELS_1_5_22: &str = "Available models:\n  gemini-4-neon-low\n  gemini-4-neon-medium\n  gemini-4-neon-high\n  gemini-4-neon-xhigh\n  gemini-4-carbon-low\n  gemini-4-carbon-medium\n  gemini-4-carbon-high\n  gemini-4-hydrogen-low\n  gemini-4-hydrogen-medium\n  gemini-4-hydrogen-high\n  gemini-4-hydrogen-xhigh\n  gemini-pro-orchestrator-neon\n  gemini-pro-orchestrator\n  gemini-pro-orchestrator-argon\n  claude-opus-5-5-low\n  claude-opus-5-5-medium\n  claude-opus-5-5-high\n  claude-sonnet-5-5-low\n  claude-sonnet-5-5-medium\n  claude-sonnet-5-5-high\n";

    #[test]
    fn neon_takes_its_four_levels_from_her_listing() {
        let got: Vec<(String, String, Vec<String>)> =
            parse_models(HER_MODELS_1_5_22).into_iter().map(|m| (m.id, m.name, m.efforts)).collect();
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let row = |id: &str, name: &str, e: &[&str]| (id.to_string(), name.to_string(), l(e));
        assert_eq!(
            got,
            vec![
                row("gemini-4-neon", "Gemini 4 Neon", &["low", "medium", "high", "xhigh"]),
                row("gemini-4-carbon", "Gemini 4 Carbon", &["low", "medium", "high"]),
                row("gemini-4-hydrogen", "Gemini 4 Hydrogen", &["low", "medium", "high", "xhigh"]),
                row("gemini-pro-orchestrator-neon", "gemini-pro-orchestrator-neon", &[]),
                row("gemini-pro-orchestrator", "gemini-pro-orchestrator", &[]),
                row("gemini-pro-orchestrator-argon", "gemini-pro-orchestrator-argon", &[]),
                row("claude-opus-5-5", "Claude Opus 5.5", &["low", "medium", "high"]),
                row("claude-sonnet-5-5", "Claude Sonnet 5.5", &["low", "medium", "high"]),
            ]
        );
        // A helper asked for Neon on high runs Neon's own high model, on both routes.
        let mut ctx = RunCtx::for_tests(std::env::temp_dir(), Access::Auto);
        ctx.model = Some("gemini-4-neon".into());
        ctx.effort = Some("high".into());
        let neon = l(&["low", "medium", "high", "xhigh"]);
        let a = args(&ctx, "hi".into(), Some(neon.as_slice()));
        assert!(a.windows(2).any(|w| w[0] == "--model" && w[1] == "gemini-4-neon-high"), "{a:?}");
        assert!(!a.contains(&"--effort".to_string()), "{a:?}");
        assert_eq!(acp_model(&ctx, Some(neon.as_slice())).as_deref(), Some("gemini-4-neon-high"));
        ctx.effort = Some("xhigh".into());
        assert_eq!(acp_model(&ctx, Some(neon.as_slice())).as_deref(), Some("gemini-4-neon-xhigh"));
    }

    #[test]
    fn a_model_listed_alone_as_well_keeps_its_levels_wherever_it_comes() {
        for out in [
            "gemini-4-neon - Gemini 4 Neon\ngemini-4-neon-low\ngemini-4-neon-high\ngemini-4-neon-xhigh\n",
            "gemini-4-neon-low\ngemini-4-neon-high\ngemini-4-neon-xhigh\ngemini-4-neon - Gemini 4 Neon\n",
        ] {
            let m = parse_models(out);
            assert_eq!(m.len(), 1, "{out:?}: {m:?}");
            assert_eq!((m[0].id.as_str(), m[0].name.as_str()), ("gemini-4-neon", "Gemini 4 Neon"));
            assert_eq!(m[0].efforts, vec!["low".to_string(), "high".into(), "xhigh".into()]);
        }
    }

    #[test]
    fn a_session_offers_its_models_and_the_levels_of_the_one_it_opened_with() {
        // r27-steer (Sam's 91): only the config options (no legacy list): the model it opened with takes the
        // `thought_level` levels, set there (not as a model id of its own); the others keep the agent's list.
        let r = json!({"configOptions": [
            {"id": "model", "category": "model", "currentValue": "gemini-4-neon", "options": [{"value": "gemini-4-neon", "name": "Gemini 4 Neon"}, {"value": "auto", "name": "Auto"}, {"value": "gemini-4-hydrogen", "name": "Gemini 4 Hydrogen"}]},
            {"id": "thought_level", "category": "thought_level", "currentValue": "high", "options": [{"value": "high"}, {"value": "low"}]}
        ]});
        let (listed, current, by_option) = session_models(&r);
        let got: Vec<(&str, &str, Vec<String>)> = listed.iter().map(|m| (m.id.as_str(), m.name.as_str(), m.efforts.clone())).collect();
        assert_eq!(got, vec![("gemini-4-neon", "Gemini 4 Neon", vec!["low".to_string(), "high".into()]), ("gemini-4-hydrogen", "Gemini 4 Hydrogen", vec![])]);
        assert_eq!(current.as_deref(), Some("gemini-4-neon"));
        assert_eq!(by_option, vec!["gemini-4-neon".to_string()]);
        // Only ACP's legacy list: each level a model of its own, grouped, and the current one is its model.
        let r = json!({"models": {"currentModelId": "gemini-4-carbon-high", "availableModels": [{"modelId": "gemini-4-carbon-low"}, {"modelId": "gemini-4-carbon-high"}]}});
        let (listed, current, by_option) = session_models(&r);
        assert_eq!(listed.iter().map(|m| (m.id.as_str(), m.efforts.len())).collect::<Vec<_>>(), vec![("gemini-4-carbon", 2)]);
        assert_eq!(current.as_deref(), Some("gemini-4-carbon"));
        assert!(by_option.is_empty());
        // Nothing offered: nothing listed.
        assert!(session_models(&json!({"sessionId": "s"})).0.is_empty());
    }

    #[test]
    fn the_nearest_effort() {
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(nearest(Some("high"), &l(&["low", "high"])), "high");
        assert_eq!(nearest(Some("max"), &l(&["low", "high"])), "high");
        assert_eq!(nearest(Some("minimal"), &l(&["low", "high"])), "low");
        assert_eq!(nearest(None, &l(&["low", "medium", "high"])), "medium");
        assert_eq!(nearest(Some("odd"), &l(&["a", "b", "c"])), "b");
    }

    /// r18-agyuse: synthetic `agy usage --json` example.
    const SAMPLE_USAGE: &str = include_str!("../../tests/data/agy-usage-1.5.22.json");

    #[test]
    fn sample_usage_as_windows_by_group() {
        let v: Value = serde_json::from_str(SAMPLE_USAGE).unwrap();
        let w = usage_windows(&v);
        let got: Vec<_> = w.iter().map(|w| (w.group.as_deref().unwrap(), w.name, w.used_pct, w.resets_at)).collect();
        assert_eq!(
            got,
            vec![
                ("Gemini Models", UsageWindowName::FiveHours, 12.34, rfc3339_ms("2025-01-03T05:00:00Z")),
                ("Gemini Models", UsageWindowName::Week, 34.57, rfc3339_ms("2025-01-08T00:00:00Z")),
                // 1970-01-01: never used, all of it left, no reset.
                ("Claude and GPT models", UsageWindowName::FiveHours, 0.0, None),
                ("Claude and GPT models", UsageWindowName::Week, 40.0, rfc3339_ms("2025-01-09T00:00:00Z")),
            ]
        );
        assert_eq!(w[0].model.as_deref(), Some("Gemini Models"));
        assert_eq!(w[0].group_models.len(), 6);
        assert_eq!(w[0].group_models[3], "Orchestrator (Neon)");
        assert_eq!(w[2].group_models, vec!["Claude Opus 5.5", "Claude Sonnet 5.5"]);
        // The same order after a merge's sort: each group together, in the order first seen, shortest first.
        let mut sorted = vec![w[1].clone(), w[0].clone(), w[3].clone(), w[2].clone()];
        crate::usage::sort(&mut sorted);
        assert_eq!(sorted, w);
    }

    #[test]
    fn a_failed_or_strange_usage_answer_is_no_windows() {
        assert!(usage_windows(&json!({"status": "ERROR", "command": {"data": {"groups": []}}})).is_empty());
        assert!(usage_windows(&json!({"response": "Unknown command"})).is_empty());
        let odd = json!({"status": "SUCCESS", "command": {"data": {"groups": [
            {"name": "G", "buckets": [{"window": "daily", "remaining_fraction": 0.5}, {"window": "5h"}, {"window": "weekly", "remaining_fraction": 1.4}]}
        ]}}});
        let w = usage_windows(&odd);
        assert_eq!(w.len(), 1);
        assert_eq!((w[0].name, w[0].used_pct, w[0].group_models.len()), (UsageWindowName::Week, 0.0, 0));
    }

    #[test]
    fn times_and_versions_for_usage() {
        assert_eq!(rfc3339_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(rfc3339_ms("2026-12-08T19:58:32Z"), Some(1_796_759_912_000));
        assert_eq!(rfc3339_ms("2026-12-08T20:58:32.5+01:00"), Some(1_796_759_912_500));
        assert_eq!(rfc3339_ms("soon"), None);
        assert!(has_usage("1.5.22") && has_usage("agy 1.6.0") && !has_usage("1.5.21") && !has_usage("unknown"));
    }

    #[test]
    fn which_agy_has_acp() {
        for v in ["1.5.3", "1.5.9", "agy 1.6.0", "v1.10.0-beta", "2.0", "Antigravity CLI 1.5.12 (abc 2026-11-30)"] {
            assert!(has_acp(v), "{v}");
        }
        for v in ["1.4.2", "1.5.2", "1.5", "", "unknown", "0.9.9"] {
            assert!(!has_acp(v), "{v}");
        }
    }

    #[test]
    fn statuses_in_words() {
        assert_eq!(status_words("ERROR", Some("Quota exceeded".into())), "Quota exceeded");
        assert!(status_words("WAITING", None).contains("can't ask for here"));
        assert_eq!(status_words("ODD", None), "Antigravity ended with status ODD.");
    }
}
