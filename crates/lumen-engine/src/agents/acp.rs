//! Any Agent Client Protocol agent, driven as Lumen drives one (`Server/lumen-server.py`,
//! `ACPRun`): one process per message, JSON-RPC over its standard streams: `initialize`,
//! `session/new` (or `session/load` to continue), `session/set_mode` for the access level,
//! `session/prompt`, `session/update` notifications, and `session/request_permission` asked of
//! the person. Lumen offers the agent no file system and no terminal: it does its own work.
//!
//! Agents are listed in `acp-agents.json` in the engine's data folder:
//! `[{"id": "goose", "name": "Goose", "command": "goose", "arguments": ["acp"], "environment": {}}]`.
//! `"bot": true` marks one a bot (ICONS.md).
//! Each is the agent `acp:<id>`. The file is read when the engine starts.

use std::{collections::HashMap, path::Path, path::PathBuf, time::Duration};

use lumen_proto::*;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    AgentDriver, Ask, Asked, BoxFuture, QuestionAsk, Questioned, RunCtx, RunOutcome, RunSink,
    child::{AgentChild, Input},
    claude::{short_path, signed_out, step_id},
    describe, one_line,
};
use crate::{proc::Search, util::now_ms};

pub(crate) mod catalogue;

#[derive(Debug, Clone, Deserialize)]
pub struct AcpConfig {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    pub command: String,
    #[serde(default)]
    pub arguments: Vec<String>,
    #[serde(default)]
    pub environment: HashMap<String, String>,
    /// ICONS.md: `"bot": true` marks a bot (a round face and the bot label); an agent has no picture.
    #[serde(default)]
    pub bot: bool,
}

pub struct Acp {
    id: String,
    config: AcpConfig,
}

/// The file's entries as written, readable or not (`acp.put` and `acp.remove` keep the ones they do not touch).
pub fn entries(home: &Path) -> Vec<Value> {
    std::fs::read_to_string(home.join("acp-agents.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok())
        .unwrap_or_default()
}

/// The readable entries, as Settings lists them.
pub fn configs(home: &Path) -> Vec<AcpConfig> {
    entries(home).into_iter().filter_map(|v| serde_json::from_value::<AcpConfig>(v).ok()).filter(valid).collect()
}

/// An entry the engine can use: an id of letters, digits, `-` and `_`, and a command.
pub fn valid(c: &AcpConfig) -> bool {
    !c.id.is_empty()
        && c.id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        && !c.command.is_empty()
}

impl Acp {
    pub fn new(config: AcpConfig) -> Acp {
        Acp { id: format!("acp:{}", config.id), config }
    }
}

/// The agents in `acp-agents.json`; entries that cannot be read are left out.
pub fn configured(home: &Path) -> Vec<Acp> {
    let Ok(text) = std::fs::read_to_string(home.join("acp-agents.json")) else { return vec![] };
    let Ok(list) = serde_json::from_str::<Vec<Value>>(&text) else {
        eprintln!("lumen-engine: acp-agents.json is not a list");
        return vec![];
    };
    list.into_iter()
        .filter_map(|v| serde_json::from_value::<AcpConfig>(v).ok())
        .filter(|c| {
            !c.id.is_empty()
                && c.id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
                && !c.command.is_empty()
        })
        .map(|config| Acp { id: format!("acp:{}", config.id), config })
        .collect()
}

/// The session modes asked for at each level, in Lumen's order: the first the agent lists wins.
pub fn mode_candidates(access: Access) -> &'static [&'static str] {
    match access {
        // A level this engine does not know is never run; were it reached, it is the narrowest, never Full access.
        Access::Plan | Access::Unknown => &["plan", "read-only", "readonly"],
        Access::AcceptEdits => &["acceptEdits", "accept-edits", "auto-edit", "default"],
        // r13-agents: Devin's own names too (its `/smart`, `/normal`, `/bypass`; docs "Modes"), after the others'.
        Access::Auto => &["auto", "default", "smart", "normal"],
        Access::FullAccess => &["bypassPermissions", "full-access", "yolo", "danger-full-access", "bypass", "dangerous"],
    }
}

pub fn choose_mode(access: Access, available: &[String]) -> Option<String> {
    mode_candidates(access).iter().find(|c| available.iter().any(|a| a == *c)).map(|c| c.to_string())
}

impl Acp {
    fn program(&self, search: &Search) -> Option<PathBuf> {
        let p = Path::new(&self.config.command);
        if p.is_absolute() {
            return crate::proc::program_at(p);
        }
        search.find(&self.config.command)
    }

    fn label(&self) -> String {
        self.config.name.clone().unwrap_or_else(|| self.config.id.clone())
    }
}

impl AgentDriver for Acp {
    fn id(&self) -> &str {
        &self.id
    }

    fn detect(&self, search: &Search) -> BoxFuture<Agent> {
        let found = self.program(search).is_some();
        let id = self.id.clone();
        let name = self.label();
        let bot = self.config.bot;
        Box::pin(async move {
            let (mark, access) = {
                let (_, m, a) = describe(&id);
                (m.to_string(), a)
            };
            let can = super::abilities(&id);
            Agent {
                id,
                name,
                mark,
                installed: found,
                version: None,
                problem: None,
                models: vec![],
                default_model: None,
                efforts: None,
                access,
                can,
                sign_in: None,
                bot,
                access_notes: None,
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
        let program = self.program(&ctx.search);
        let config = self.config.clone();
        let id = self.id.clone();
        let label = self.label();
        Box::pin(async move {
            let Some(program) = program else {
                return fail(format!("{} is not installed", config.command), None, vec![]);
            };
            run(ctx, sink, program, config, id, label).await
        })
    }
}

fn fail(message: impl Into<String>, exit_code: Option<i32>, log: Vec<String>) -> RunOutcome {
    RunOutcome::Failed(Failure { message: message.into(), exit_code, log: (!log.is_empty()).then_some(log) })
}

/// r17-agy: what a built-in agent driven over ACP needs beyond the protocol (Antigravity's `agy acp`).
#[derive(Debug, Clone, Default)]
pub struct AcpOpts {
    /// Lumen's tools and her servers by address even when `initialize` doesn't say `mcpCapabilities.http`: `agy acp`
    /// takes `type: "http"` in `session/new` without saying so (antigravity-cli issue 1604). A session refused with
    /// them is asked again once with only the servers that run on this computer, so the turn still runs.
    pub http_always: bool,
    /// The model to choose in the session, where it lists it: a `model` config option, or ACP's `session/set_model`
    /// over its `models`. Matched by id, then by name without regard to case.
    pub model: Option<String>,
    /// The agent's own question tool (`agents::is_own_question_tool`) seen as a tool call is put to her as a card, as
    /// the `agy -p` route does (r17-ask).
    pub own_questions: bool,
}

/// r17-realagents (A2): a tool call of Lumen's own server, as an ACP agent names it in a permission request (`Run
/// mcp_lumen_ask_user`, `mcp__lumen__theme`): only a tool Lumen has.
pub fn lumens_own_tool(call: &Value) -> bool {
    let name = [&call["_meta"]["toolName"], &call["title"]].into_iter().find_map(|v| v.as_str()).unwrap_or("").trim();
    let name = name.strip_prefix("Run ").unwrap_or(name).trim();
    let tool = name.strip_prefix("mcp__lumen__").or_else(|| name.strip_prefix("mcp_lumen_"));
    tool.is_some_and(|t| crate::tools::tool(t).is_some())
}

/// One run of an ACP agent: `config`'s command line and environment, as `agent_id` (an ACP agent of the file's, or
/// a built-in one that speaks ACP: Devin, `devin.rs`).
pub(crate) async fn run(
    ctx: RunCtx,
    sink: RunSink,
    program: PathBuf,
    config: AcpConfig,
    agent_id: String,
    label: String,
) -> RunOutcome {
    run_with(ctx, sink, program, config, agent_id, label, AcpOpts::default()).await
}

/// [`run`], with what a built-in agent needs beyond the protocol.
///
/// r18-warm (`warm.rs`): where the run may keep its process, a process kept from the thread's last turn, started the
/// same way and holding the thread's session, is used for this prompt; one that doesn't answer its ping, ends, or
/// fails before it has said anything is let go and the turn starts fresh, once, as before. A fresh process whose turn
/// ended cleanly is kept for the next one.
pub(crate) async fn run_with(
    ctx: RunCtx,
    sink: RunSink,
    program: PathBuf,
    config: AcpConfig,
    agent_id: String,
    label: String,
    opts: AcpOpts,
) -> RunOutcome {
    // R25-LIMITS.md: Lumen's calls from this agent wait as long as its program waits for one (`tools::call_wait`).
    crate::tools::note_acp_program(&agent_id, &program, &config.arguments);
    let mut env: Vec<(String, Option<String>)> =
        config.environment.iter().map(|(k, v)| (k.clone(), Some(v.clone()))).collect();
    env.push(("LUMEN_NEXT_THREAD".into(), Some(ctx.thread_id.clone())));
    let warm = ctx.warm.clone().filter(|_| ctx.keep.is_none() && ctx.tools.is_none() && !ctx.fork_session);
    let key = warm.as_ref().map(|w| {
        let mut all = env.clone();
        all.extend(ctx.search.instance_env());
        let model = format!("{:?} {:?} {} {}", ctx.model, opts.model, opts.http_always, opts.own_questions);
        crate::warm::key(
            &agent_id,
            &program,
            &config.arguments,
            &all,
            &ctx.cwd,
            ctx.access,
            Some(&model),
            ctx.effort.as_deref(),
            &ctx.servers,
            (ctx.thread_tools.is_some(), w.tools_on),
        )
    });
    if let (Some(w), Some(k)) = (&warm, key)
        && let Some(parked) = w.pool.take(&ctx.thread_id, k, ctx.session.as_deref()).await
        && let Some(out) = warm_turn(&ctx, &sink, parked, w, k, &agent_id, &label, &opts).await
    {
        return out;
    }
    let mut child = match AgentChild::start_for(&ctx, &program, &config.arguments, &ctx.cwd, &env).await {
        Ok(c) => c,
        Err(e) => {
            sink.problem(&agent_id, AgentProblem::FailedToStart);
            return fail(format!("{label} did not start: {e}"), None, vec![]);
        }
    };
    let mut p = Parser::new(sink.clone(), child.input(), &ctx, agent_id.clone(), label.clone());
    p.opts = opts;
    if agent_id.starts_with("acp:") {
        p.catalogue_key = Some(catalogue::key(&config));
        p.opts.model = ctx.model.clone();
    }
    p.call(
        "initialize",
        json!({
            "protocolVersion": 1,
            // r26-helpers (item 1): Lumen shows an agent's own sub-agents as child sessions (ACP "Subagents").
            "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false, "subagents": {}},
            "clientInfo": {"name": "lumen-next", "title": "Lumen Next", "version": env!("CARGO_PKG_VERSION")},
        }),
    );
    match drive(&ctx, &mut child, &mut p, warm.is_some()).await {
        Drive::Stopped => return RunOutcome::Stopped,
        Drive::Keep => {
            if let (Some(w), Some(k)) = (&warm, key) {
                let acp = p.kept_state();
                w.pool.keep(&ctx.thread_id, k, crate::warm::Parked { child, acp, tools: w.tools.clone() });
            }
            return RunOutcome::Done;
        }
        Drive::Ended => {}
    }
    ended(&mut child, &mut p, &sink, &agent_id, &label).await
}

/// How a turn's reading ended.
enum Drive {
    /// The turn ended cleanly and its process may be kept: it is still running, its input open.
    Keep,
    /// Its output ended (or it was ended a few seconds after its answer, as before).
    Ended,
    Stopped,
}

/// Reads a turn to its end. With `may_keep`, a turn that ended cleanly ends here with its process running; otherwise
/// its input is closed at its answer and it has five seconds to end by itself, as before.
async fn drive(ctx: &RunCtx, child: &mut AgentChild, p: &mut Parser, may_keep: bool) -> Drive {
    let mut after_end: Option<tokio::time::Instant> = None;
    // A turn that may keep its process reads on for a moment after its answer (an update the agent sends after it,
    // its usage, still belongs to the turn, as when it had five seconds to end), then is kept if it still may be.
    let mut keep_at: Option<tokio::time::Instant> = None;
    // r26-helpers (item 1, HELPERS.md "Held open"): after its answer, while one of its own sub-agents' child sessions
    // still works, the turn waits on them (ACP: a parent's prompt ending doesn't stop its children); since its last
    // line. Once none works it has a minute (`answer_wait`) to say what they found, then ends as before; held with no
    // word at all for two hours (`held_quiet`), it ends and what still works is stopped with the turn.
    let mut held: Option<tokio::time::Instant> = None;
    let times = crate::helpers::times();
    loop {
        let commands_by = p.compact_wait;
        let deadline = after_end.map(|t| t + Duration::from_secs(5));
        let keep_by = keep_at.map(|t| t + Duration::from_millis(200));
        let held_by = held.map(|t| t + if p.kids_working() { times.held_quiet } else { times.answer_wait });
        tokio::select! {
            line = child.next_line() => match line {
                Some(l) => {
                    p.line(&l);
                    if p.outcome.is_some() && after_end.is_none() && keep_at.is_none() {
                        if matches!(p.outcome, Some(Ok(()))) && (held.is_some() || p.kids_working()) {
                            if held.is_none() {
                                p.sink.held(true);
                            }
                            held = Some(tokio::time::Instant::now());
                            continue;
                        }
                        if may_keep && p.keepable(ctx) {
                            keep_at = Some(tokio::time::Instant::now());
                            continue;
                        }
                        child.close_input();
                        after_end = Some(tokio::time::Instant::now());
                    }
                }
                None => return Drive::Ended,
            },
            _ = async { tokio::time::sleep_until(held_by.unwrap()).await }, if held_by.is_some() => {
                held = None;
                p.sink.held(false);
                if may_keep && !p.kids_working() && p.keepable(ctx) {
                    keep_at = Some(tokio::time::Instant::now());
                    continue;
                }
                child.close_input();
                after_end = Some(tokio::time::Instant::now());
            }
            _ = async { tokio::time::sleep_until(keep_by.unwrap()).await }, if keep_by.is_some() => {
                if p.keepable(ctx) {
                    return Drive::Keep;
                }
                keep_at = None;
                child.close_input();
                after_end = Some(tokio::time::Instant::now());
            }
            _ = ctx.stopped() => {
                if let Some(s) = &p.session {
                    p.input.send(json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": s}}).to_string());
                }
                child.stop_gently(Duration::from_secs(2)).await;
                return Drive::Stopped;
            }
            _ = async { tokio::time::sleep_until(commands_by.unwrap()).await }, if commands_by.is_some() => {
                p.sink.offer_compact(false);
                p.outcome = Some(Err(format!("{} did not offer /compact in this session.", p.label)));
                child.stop(Duration::from_secs(1)).await;
                return Drive::Ended;
            }
            change = ctx.next_access_change() => p.change_access(change),
            _ = async { tokio::time::sleep_until(deadline.unwrap()).await }, if deadline.is_some() => {
                child.stop(Duration::from_secs(1)).await;
                return Drive::Ended;
            }
        }
    }
}

/// The turn's outcome once its process has ended, as before.
async fn ended(child: &mut AgentChild, p: &mut Parser, sink: &RunSink, agent_id: &str, label: &str) -> RunOutcome {
    let code = child.finish().await;
    let log = child.stderr_lines(50);
    match p.outcome.take() {
        Some(Ok(())) => {
            // A successful ACP prompt alone is not a compaction receipt. Require
            // a smaller reported fill for the same window, never parse chat text.
            if let (Some((old, size)), Some((used, new_size))) = (p.before, p.after)
                && size == new_size && size > 0 && used < old
            {
                sink.compacted(Some(old));
                sink.context(Some(used), Some(size));
            }
            RunOutcome::Done
        },
        Some(Err(text)) => {
            if signed_out(&text) {
                sink.problem(agent_id, AgentProblem::NotSignedIn);
            }
            fail(text, code, log)
        }
        // Round 28 (item 112): the last line that is not the agent's own diagnostic log (Devin's INFO lines).
        None => {
            let said = log.iter().rev().find(|l| !crate::cards::own_log_line(l)).cloned();
            fail(said.unwrap_or_else(|| format!("{label} ended without an answer")), code, log)
        }
    }
}

/// r18-warm: a turn in a kept process: its ping answered, the prompt straight into its session. `None` when it is
/// let go before it said anything (it didn't answer, ended, or refused the prompt): the turn then starts fresh.
#[allow(clippy::too_many_arguments)]
async fn warm_turn(
    ctx: &RunCtx,
    sink: &RunSink,
    parked: crate::warm::Parked,
    w: &crate::warm::WarmRun,
    key: crate::warm::Key,
    agent_id: &str,
    label: &str,
    opts: &AcpOpts,
) -> Option<RunOutcome> {
    let crate::warm::Parked { mut child, mut acp, tools } = parked;
    if !crate::warm::answers_ping(&mut child, &mut acp, crate::warm::PING_USE).await {
        eprintln!("lumen-engine: a kept {label} didn't answer; starting it afresh");
        child.stop(Duration::from_secs(1)).await;
        return None;
    }
    // Lumen's tools at the address the process was given serve this run now (and only while it runs).
    if let Some(t) = &tools {
        t.rebind(&ctx.thread_id, w.run, &ctx.cwd);
    }
    let mut p = Parser::new(sink.clone(), child.input(), ctx, agent_id.to_string(), label.to_string());
    p.opts = opts.clone();
    p.from_kept(&acp);
    p.prompt(false);
    let how = drive(ctx, &mut child, &mut p, true).await;
    let early = !p.compact && !p.touched && !matches!(p.outcome, Some(Ok(())));
    match how {
        Drive::Stopped => Some(RunOutcome::Stopped),
        Drive::Keep => {
            let acp = p.kept_state();
            w.pool.keep(&ctx.thread_id, key, crate::warm::Parked { child, acp, tools });
            Some(RunOutcome::Done)
        }
        Drive::Ended if early => {
            eprintln!("lumen-engine: a kept {label} ended before its answer; starting it afresh");
            child.stop(Duration::from_secs(1)).await;
            None
        }
        Drive::Ended => Some(ended(&mut child, &mut p, sink, agent_id, label).await),
    }
}

/// r17-agents: a session's config option of an ACP category (`mode`, `model`, `thought_level`; by its id where it
/// names no category), as its id and its values in its own order (grouped or not; `value`, else `id`).
pub fn config_option(result: &Value, category: &str) -> Option<(String, Vec<String>)> {
    let opts = result["configOptions"].as_array()?;
    let o = opts
        .iter()
        .find(|o| o["category"] == category)
        .or_else(|| opts.iter().find(|o| o["category"].is_null() && o["id"] == category))?;
    let id = o["id"].as_str()?.to_string();
    let mut values: Vec<String> = Vec::new();
    let mut push = |x: &Value| {
        if let Some(v) = x["value"].as_str().or(x["id"].as_str()).filter(|v| !v.is_empty())
            && !values.iter().any(|w| w == v)
        {
            values.push(v.to_string());
        }
    };
    for x in o["options"].as_array().into_iter().flatten() {
        match x["options"].as_array() {
            Some(group) => group.iter().for_each(&mut push),
            None => push(x),
        }
    }
    Some((id, values))
}

/// r16-devin: the way Devin offers in its `initialize` that it does by itself (an ACP auth method of type `agent`, or
/// none given), to try when a session asks for a sign-in. Only Devin's: its docs name ACP `authenticate` as a way in;
/// other ACP agents' ways (a browser on the computer, a key) are theirs to start, never Lumen's.
fn devin_auth(agent: &str, methods: &Value) -> Option<String> {
    if lumen_proto::base_of(agent) != super::devin::ID {
        return None;
    }
    methods.as_array()?.iter().find(|m| m["type"].as_str().is_none_or(|t| t == "agent"))?["id"].as_str().map(str::to_string)
}

/// The prompt must wait for the agent to acknowledge the chosen model and then its effort.
struct Selection {
    request: u64,
    fresh: bool,
    /// Only the model request can have a follow-up effort request.
    next_effort: Option<(String, Vec<String>)>,
}

struct Parser {
    sink: RunSink,
    input: Input,
    cwd: String,
    access: Access,
    /// Current thread level, including changes made while a tool is preparing to run.
    access_now: tokio::sync::watch::Receiver<Access>,
    /// AGENTS-11: the session's modes, and the `session/set_mode` calls a level change waits on.
    modes: Vec<String>,
    /// r17-agents: where the session's modes are a config option (ACP `configOptions`, category `mode`, as Devin
    /// 3000.15 lists them) rather than `modes`, that option's id: a mode is then set with `session/set_config_option`.
    mode_option: Option<String>,
    /// r17-agents: the thread's effort, set where the session lists it among a `thought_level` option's values.
    effort: Option<String>,
    mode_replies: HashMap<u64, (Access, crate::run::AccessAnswer)>,
    text: String,
    /// The prompt for a session started afresh though one was asked to continue (MEMORY.md).
    fresh_text: String,
    resume: Option<String>,
    agent_id: String,
    label: String,
    next_id: u64,
    calls: HashMap<u64, &'static str>,
    session: Option<String>,
    can_load: bool,
    // On a control turn we must reload the existing session and wait for its own
    // commands. ACP may publish them before or after the load response.
    compact: bool,
    compact_command: Option<(String, bool)>,
    compact_wait: Option<tokio::time::Instant>,
    compact_sent: bool,
    before: Option<(u64, u64)>,
    after: Option<(u64, u64)>,
    replaying: bool,
    steps: HashMap<String, Step>,
    thinking: Option<(Step, String)>,
    last_was_text: bool,
    wrote_any: bool,
    outcome: Option<Result<(), String>>,
    /// BOTS.md: a bot's job reaches Lumen's tools here.
    tools: Option<crate::bots::ToolsCtx>,
    /// TOOLS.md: a thread's run: Lumen's tools for it, and her own servers.
    thread_tools: Option<String>,
    servers: Vec<crate::tools::servers::Given>,
    /// r16-devin: the way in its `initialize` offered that it does by itself, tried once when a session asks for a
    /// sign-in (ACP `authenticate`), and the session call asked again after it. Devin's alone (`devin_auth`).
    auth: Option<String>,
    asked_session: Option<(&'static str, Value)>,
    /// r17-agy: what this agent needs beyond the protocol; the session asked again without servers by address once.
    opts: AcpOpts,
    catalogue_key: Option<[u8; 32]>,
    selection: Option<Selection>,
    retried_local: bool,
    own_asked: std::collections::HashSet<String>,
    /// r17-realagents (A1): its own question tool's calls that came with no question in them (Antigravity over ACP
    /// gives none), and the words written since the first: the question it then writes is put to her at the turn's end.
    own_bare: Vec<String>,
    since_own: Option<String>,
    /// r18-warm: the message with its pictures sent apart (as ACP image blocks), for an agent whose `initialize` said
    /// `promptCapabilities.image`; and those pictures (name, type, base64), each under the attachment cap.
    text_apart: String,
    fresh_apart: String,
    pictures: Vec<(String, String, String)>,
    images: bool,
    /// r18-warm: the agent has said something of this turn (an update or a request): a kept process that fails after
    /// this is not started again behind her back.
    touched: bool,
    /// r18-warm: her answers still awaited (a request or a question put to her): the process isn't kept meanwhile.
    open_asks: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    /// r26-helpers (item 1): the agent's own sub-agents, by the key of what shows each: the tool call that started it
    /// (its `toolCallId`), or `kid:<session>` for a child session announced with no call of its own.
    subs: HashMap<String, Sub>,
    /// Child sessions (ACP `subagent_update`), by their session id: the key of the sub-agent each is shown as.
    kids: HashMap<String, String>,
}

/// r26-helpers (item 1): one of the agent's own sub-agents, as its step shows it.
struct Sub {
    step: Step,
    /// The call that started it has not answered yet.
    call_open: bool,
    /// How that call ended, and what it answered.
    call_end: Option<(StepState, Option<String>)>,
    /// Its child session's state, where the agent reports one (`subagent_update`).
    kid: Option<Kid>,
    /// What its child session last said: its answer.
    said: String,
    /// A tool call of its own came after its words: the next words start its answer afresh.
    said_done: bool,
}

/// A child session's state as its parent reports it.
#[derive(Clone)]
enum Kid {
    Working,
    Ended(StepState, Option<String>),
}

/// r26-helpers: the name an ACP agent gives a tool call: its own name for the tool where its `_meta` says it (Claude
/// Code's adapter: `_meta.claudeCode.toolName`), else its title.
fn call_name(u: &Value) -> &str {
    [&u["_meta"]["toolName"], &u["_meta"]["claudeCode"]["toolName"], &u["title"]].into_iter().find_map(|v| v.as_str()).unwrap_or("")
}

/// r26-helpers: a tool call that starts one of the agent's own sub-agents (never one of Lumen's tools).
pub fn starts_sub(u: &Value) -> bool {
    !lumens_own_tool(u) && (super::subagent::is_own(call_name(u)) || super::subagent::looks_own(&u["rawInput"]))
}

/// The text a finished tool call gave back: its content's text, else its raw output.
fn call_text(u: &Value) -> String {
    let text: Vec<String> = u["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["type"] == "content")
        .filter_map(|c| c["content"]["text"].as_str().map(str::to_string))
        .collect();
    if text.is_empty() { u["rawOutput"].as_str().map(str::to_string).unwrap_or_default() } else { text.join("\n") }
}

/// A child session's state (`state` of `subagent_update`): `None` when it can't be told (`unknown`).
fn kid_state(s: &Value, label: &str) -> Option<Kid> {
    match s["state"].as_str()? {
        "running" | "requires_action" => Some(Kid::Working),
        "idle" => Some(match s["stopReason"].as_str().unwrap_or("end_turn") {
            "cancelled" => Kid::Ended(StepState::Stopped, Some(format!("{label} stopped it."))),
            "error" => Kid::Ended(
                StepState::Failed,
                Some(s["error"]["message"].as_str().map(str::to_string).unwrap_or_else(|| "It failed.".into())),
            ),
            "refusal" => Kid::Ended(StepState::Failed, Some("It declined to go on.".into())),
            "max_tokens" | "max_turn_requests" => Kid::Ended(StepState::Failed, Some("It stopped at its own limit.".into())),
            _ => Kid::Ended(StepState::Ok, None),
        }),
        _ => None,
    }
}

impl Parser {
    fn new(sink: RunSink, input: Input, ctx: &RunCtx, agent_id: String, label: String) -> Parser {
        let compact = sink.control().is_some_and(|p| p.action == "compact");
        let before = if compact {
            sink.with(|_, st| st.threads[sink.thread_id()].rec.shell.context.as_ref().map(|c| (c.used, c.size))).flatten()
        } else { None };
        Parser {
            sink,
            input,
            cwd: ctx.cwd.to_string_lossy().into_owned(),
            access: ctx.access,
            access_now: ctx.access_now.clone(),
            modes: vec![],
            mode_option: None,
            effort: ctx.effort.clone(),
            mode_replies: HashMap::new(),
            text: ctx.prompt_text(false, ctx.session.is_none(), false),
            fresh_text: ctx.prompt_text(false, true, true),
            resume: ctx.session.clone(),
            tools: ctx.tools.clone(),
            thread_tools: ctx.thread_tools.clone(),
            servers: ctx.servers.clone(),
            agent_id,
            label,
            next_id: 1,
            calls: HashMap::new(),
            session: None,
            can_load: false,
            compact,
            compact_command: None,
            compact_wait: None,
            compact_sent: false,
            before,
            after: None,
            replaying: false,
            steps: HashMap::new(),
            thinking: None,
            last_was_text: false,
            wrote_any: false,
            outcome: None,
            auth: None,
            asked_session: None,
            opts: AcpOpts::default(),
            catalogue_key: None,
            selection: None,
            retried_local: false,
            own_asked: Default::default(),
            own_bare: vec![],
            since_own: None,
            text_apart: ctx.prompt_text(true, ctx.session.is_none(), false),
            fresh_apart: ctx.prompt_text(true, true, true),
            pictures: if ctx.attachments.iter().any(|(a, _)| a.kind == AttachmentKind::Image) { ctx.pictures() } else { vec![] },
            images: false,
            touched: false,
            open_asks: Default::default(),
            subs: HashMap::new(),
            kids: HashMap::new(),
        }
    }

    /// r26-helpers: one of its own sub-agents' child sessions still works.
    fn kids_working(&self) -> bool {
        self.subs.values().any(|s| matches!(s.kid, Some(Kid::Working)))
    }

    /// r26-helpers: the step a tool call is under where its agent links it to the call that started a sub-agent
    /// (Claude Code's adapter: `_meta.claudeCode.parentToolUseId`; others: `_meta.parentToolCallId`).
    fn meta_parent(&self, u: &Value) -> Option<Id> {
        let m = &u["_meta"];
        let p = m["claudeCode"]["parentToolUseId"].as_str().or(m["parentToolCallId"].as_str())?;
        self.subs.get(p).map(|s| s.step.id.clone())
    }

    /// r26-helpers: a sub-agent's step as it stands: at work while its child session works (or, with none reported,
    /// while its call is open); else as its session or its call ended, with what it said as its answer.
    fn settle(&mut self, key: &str) {
        let Some(sub) = self.subs.get_mut(key) else { return };
        let working = match &sub.kid {
            Some(Kid::Working) => true,
            Some(Kid::Ended(..)) => false,
            None => sub.call_open,
        };
        let s = &mut sub.step;
        if working {
            s.state = StepState::Running;
            s.ms = None;
            s.why = None;
            // Its call has answered and it works on: a helper working apart from the turn.
            if !sub.call_open {
                s.background = true;
            }
        } else {
            let (state, why) = match &sub.kid {
                Some(Kid::Ended(st, why)) => (*st, why.clone()),
                _ => (sub.call_end.as_ref().map(|e| e.0).unwrap_or(StepState::Ok), None),
            };
            s.state = state;
            s.ms = Some((now_ms() - s.started_at).max(0));
            s.why = why;
            let said = super::subagent::answer(&sub.said);
            s.answer = said.or_else(|| sub.call_end.as_ref().and_then(|e| e.1.clone()));
        }
        self.sink.step(s.clone());
    }

    /// r26-helpers: a tool call that starts (or started) one of its own sub-agents: its step follows the call, and
    /// its child session once the agent announces one.
    fn sub_call(&mut self, key: &str, u: &Value) {
        let Some(sub) = self.subs.get_mut(key) else { return };
        // An update may carry what the call was missing.
        if u["rawInput"].is_object() {
            let fresh = super::subagent::step(sub.step.id.clone(), call_name(u), &u["rawInput"], None);
            if sub.step.detail.is_none() {
                sub.step.detail = fresh.detail;
            }
            if sub.step.title.as_deref() == Some("Sub-agent") && fresh.title.as_deref() != Some("Sub-agent") {
                sub.step.title = fresh.title;
            }
            sub.step.background |= fresh.background;
        }
        let status = u["status"].as_str().unwrap_or("");
        if matches!(status, "completed" | "failed") && sub.call_open {
            sub.call_open = false;
            let text = call_text(u);
            sub.call_end = Some(if status == "failed" {
                (StepState::Failed, Some(text.trim().to_string()).filter(|t| !t.is_empty()))
            } else {
                (StepState::Ok, super::subagent::answer(&text))
            });
        }
        self.settle(key);
    }

    /// r26-helpers (ACP "Subagents"): a child session announced or changed on `parent`'s session (`None`: the
    /// thread's own). Shown in the call that started it (the oldest sub-agent call still open with no session yet),
    /// else as a sub-agent of its own; its title and state follow what the agent says of it.
    fn announce(&mut self, u: &Value, parent: Option<Id>) {
        let Some(child) = u["sessionId"].as_str().filter(|s| !s.is_empty()).map(str::to_string) else { return };
        if Some(child.as_str()) == self.session.as_deref() {
            return;
        }
        self.end_thinking();
        self.last_was_text = false;
        let key = match self.kids.get(&child) {
            Some(k) => k.clone(),
            None => {
                let call = {
                    let linked: std::collections::HashSet<&String> = self.kids.values().collect();
                    self.subs
                        .iter()
                        .filter(|(k, s)| s.call_open && s.kid.is_none() && s.step.parent == parent && !linked.contains(k))
                        .min_by_key(|(_, s)| s.step.started_at)
                        .map(|(k, _)| k.clone())
                };
                let key = call.unwrap_or_else(|| {
                    let key = format!("kid:{child}");
                    let mut step = Step::new(step_id(&format!("acp-kid-{child}")), StepKind::Agent, now_ms());
                    step.title = Some("Sub-agent".into());
                    step.parent = parent.clone();
                    let sub = Sub { step, call_open: false, call_end: None, kid: None, said: String::new(), said_done: false };
                    self.subs.insert(key.clone(), sub);
                    key
                });
                self.kids.insert(child.clone(), key.clone());
                key
            }
        };
        let label = self.label.clone();
        let Some(sub) = self.subs.get_mut(&key) else { return };
        if let Some(t) = u["title"].as_str().map(str::trim).filter(|t| !t.is_empty()) {
            sub.step.title = Some(crate::util::cap_chars(&one_line(t), 80));
        }
        if sub.step.detail.is_none()
            && let Some(d) = u["description"].as_str().map(super::subagent::first_line).filter(|d| !d.is_empty())
        {
            sub.step.detail = Some(crate::util::cap_chars(&d, 200));
        }
        if let Some(s) = u.get("state") {
            sub.kid = if s.is_object() { kid_state(s, &label) } else { None };
        }
        self.settle(&key);
    }

    /// r26-helpers (ACP "Subagents"): an update on one of its child sessions: its tool calls are steps under its
    /// sub-agent, its words its answer, a child of its own one more sub-agent under it. Its plan, thoughts and usage
    /// are its own, never the thread's.
    fn kid_update(&mut self, key: &str, child: &str, u: &Value) {
        let Some(parent) = self.subs.get(key).map(|s| s.step.id.clone()) else { return };
        match u["sessionUpdate"].as_str().unwrap_or("") {
            "agent_message_chunk" => {
                if let Some(t) = u["content"]["text"].as_str()
                    && let Some(sub) = self.subs.get_mut(key)
                {
                    if sub.said_done {
                        sub.said.clear();
                        sub.said_done = false;
                    }
                    if sub.said.len() < 16_000 {
                        sub.said.push_str(t);
                    }
                }
            }
            "tool_call" | "tool_call_update" => {
                if let Some(sub) = self.subs.get_mut(key) {
                    sub.said_done = !sub.said.is_empty();
                }
                self.tool(u, Some((child, parent)));
            }
            "subagent_update" => self.announce(u, Some(parent)),
            // What it was asked, where its call didn't say (ACP `session_message` from its parent).
            "session_message" => {
                let words = u["content"].as_array().and_then(|c| c.iter().find_map(|b| b["text"].as_str())).map(super::subagent::first_line);
                if let Some(sub) = self.subs.get_mut(key)
                    && sub.step.detail.is_none()
                    && let Some(w) = words.filter(|w| !w.is_empty())
                {
                    sub.step.detail = Some(crate::util::cap_chars(&w, 200));
                    self.settle(key);
                }
            }
            _ => {}
        }
    }

    /// r18-warm: the prompt, into the session: the words, and the pictures as image blocks where the agent takes them
    /// (otherwise named by their paths, as before). `fresh`: a session started afresh though one was asked to continue.
    fn prompt(&mut self, fresh: bool) {
        if self.compact {
            if self.compact_sent { return; }
            let Some(session) = self.session.clone().filter(|s| Some(s) == self.resume.as_ref() && !fresh) else {
                self.outcome = Some(Err("Cannot compact a new session.".into()));
                return;
            };
            match self.compact_command.as_ref().filter(|(id, _)| id == &session) {
                None => self.compact_wait = Some(tokio::time::Instant::now() + Duration::from_secs(5)),
                Some((_, false)) => {
                    self.compact_wait = None;
                    self.outcome = Some(Err(format!("{} does not offer /compact in this session.", self.label)));
                }
                Some((_, true)) => {
                    self.compact_wait = None;
                    self.compact_sent = true;
                    self.sink.compacting(true);
                    self.call("session/prompt", json!({"sessionId":session,"prompt":[{"type":"text","text":"/compact"}]}));
                }
            }
            return;
        }
        let session = self.session.clone().unwrap_or_default();
        let apart = self.images && !self.pictures.is_empty();
        let text = match (fresh, apart) {
            (true, true) => self.fresh_apart.clone(),
            (true, false) => self.fresh_text.clone(),
            (false, true) => self.text_apart.clone(),
            (false, false) => self.text.clone(),
        };
        let mut blocks = vec![json!({"type": "text", "text": text})];
        if apart {
            for (_, mime, data) in &self.pictures {
                blocks.push(json!({"type": "image", "mimeType": mime, "data": data}));
            }
        }
        self.call("session/prompt", json!({"sessionId": session, "prompt": blocks}));
    }

    /// r18-warm: a turn that may leave its process running for the next: it ended cleanly, in a session a fresh start
    /// would load again, at the level it began at, with nothing of hers awaited.
    fn keepable(&self, ctx: &RunCtx) -> bool {
        matches!(self.outcome, Some(Ok(())))
            && self.can_load
            && self.session.is_some()
            && self.access == ctx.access
            && ctx.access_now() == ctx.access
            && self.mode_replies.is_empty()
            && self.open_asks.load(std::sync::atomic::Ordering::SeqCst) == 0
            && !ctx.is_stopped()
    }

    fn kept_state(&self) -> crate::warm::AcpState {
        crate::warm::AcpState {
            session: self.session.clone().unwrap_or_default(),
            next_id: self.next_id,
            modes: self.modes.clone(),
            mode_option: self.mode_option.clone(),
            images: self.images,
        }
    }

    fn from_kept(&mut self, k: &crate::warm::AcpState) {
        self.session = Some(k.session.clone());
        self.next_id = k.next_id;
        self.modes = k.modes.clone();
        self.mode_option = k.mode_option.clone();
        self.images = k.images;
        self.can_load = true;
    }

    /// A session mode, the way the session listed its modes.
    fn set_mode(&mut self, session: &str, mode: &str) {
        match self.mode_option.clone() {
            Some(id) => self.call("session/set_config_option", json!({"sessionId": session, "configId": id, "value": mode})),
            None => self.call("session/set_mode", json!({"sessionId": session, "modeId": mode})),
        }
    }

    /// r17-agy: the model asked for, by a `model` config option or `session/set_model`, where the session lists it
    /// (by id, else by name without regard to case); otherwise the agent's own choice stands.
    fn choose_model(&mut self, session: &str, result: &Value, want: &str) {
        let same = |x: &Value| {
            x["value"].as_str().or(x["id"].as_str()).or(x["modelId"].as_str()) == Some(want)
                || x["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(want))
        };
        let pick = |list: &[Value]| -> Option<String> {
            let flat: Vec<&Value> =
                list.iter().flat_map(|x| x["options"].as_array().map(|g| g.iter().collect()).unwrap_or_else(|| vec![x])).collect();
            let hit = flat.iter().find(|x| same(x))?;
            hit["value"].as_str().or(hit["id"].as_str()).or(hit["modelId"].as_str()).map(str::to_string)
        };
        if let Some(opts) = result["configOptions"].as_array()
            && let Some(o) = opts.iter().find(|o| o["category"] == "model" || (o["category"].is_null() && o["id"] == "model"))
            && let (Some(id), Some(v)) = (o["id"].as_str(), pick(o["options"].as_array().map(Vec::as_slice).unwrap_or(&[])))
        {
            if o["currentValue"].as_str() != Some(v.as_str()) {
                self.call("session/set_config_option", json!({"sessionId": session, "configId": id, "value": v}));
            }
            return;
        }
        if let Some(list) = result["models"]["availableModels"].as_array()
            && let Some(v) = pick(list)
            && result["models"]["currentModelId"].as_str() != Some(v.as_str())
        {
            self.call("session/set_model", json!({"sessionId": session, "modelId": v}));
        }
    }

    fn configure_custom(&mut self, session: &str, result: &Value, key: [u8; 32], loading: bool) {
        let fresh = !loading && self.resume.is_some();
        let catalogue = self.sink.with(|_, st| st.session_catalogue(&self.agent_id, key, result, loading)).flatten();
        let levels = config_option(result, "thought_level").or_else(|| catalogue.as_ref()?.effort.clone());
        if let (Some(want), Some(c)) = (self.opts.model.as_deref(), catalogue.as_ref()) {
            let Some(id) = c.resolve(want) else {
                self.outcome =
                    Some(Err(format!("{} does not list the selected model {want}. Choose another model.", self.label)));
                return;
            };
            let current = match c.option() {
                Some(option) => result["configOptions"]
                    .as_array()
                    .and_then(|opts| opts.iter().find(|o| o["id"] == option))
                    .and_then(|o| o["currentValue"].as_str()),
                None => result["models"]["currentModelId"].as_str(),
            };
            if current != Some(id) {
                self.selection = Some(Selection { request: self.next_id, fresh, next_effort: levels });
                match c.option() {
                    Some(option) => self
                        .call("session/set_config_option", json!({"sessionId":session,"configId":option,"value":id})),
                    None => self.call("session/set_model", json!({"sessionId":session,"modelId":id})),
                }
                return;
            }
        }
        self.effort_or_prompt(fresh, levels);
    }

    fn effort_or_prompt(&mut self, fresh: bool, levels: Option<(String, Vec<String>)>) {
        if let (Some((id, levels)), Some(value)) = (levels, self.effort.take()) {
            if !levels.contains(&value) {
                self.outcome = Some(Err(format!("{} does not offer {value} effort for this model.", self.label)));
                return;
            }
            self.selection = Some(Selection { request: self.next_id, fresh, next_effort: None });
            self.call("session/set_config_option", json!({"sessionId":self.session,"configId":id,"value":value}));
        } else {
            self.prompt(fresh);
        }
    }

    fn call(&mut self, method: &'static str, params: Value) {
        let id = self.next_id;
        self.next_id += 1;
        self.calls.insert(id, method);
        if matches!(method, "session/new" | "session/load") {
            self.asked_session = Some((method, params.clone()));
        }
        self.input.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string());
    }

    fn line(&mut self, line: &str) {
        let Ok(m) = serde_json::from_str::<Value>(line) else { return };
        let method = m["method"].as_str();
        let has_id = m.get("id").is_some_and(|i| !i.is_null());
        match (method, has_id) {
            (Some(method), true) => {
                self.touched = true;
                self.agent_request(method.to_string(), m["id"].clone(), m["params"].clone())
            }
            (Some("session/update"), false) => {
                let params = &m["params"];
                let u = &params["update"];
                if let Some(id) = params["sessionId"].as_str().filter(|s| !s.is_empty()) {
                    if self.can_load && u["sessionUpdate"] == "available_commands_update"
                        && self.session.as_deref().is_none_or(|session| session == id)
                    {
                        let offered = u["availableCommands"].as_array()
                            .is_some_and(|commands| commands.iter().any(|c| c["name"] == "compact"));
                        self.compact_command = Some((id.to_string(), offered));
                        if self.session.is_some() && !self.replaying {
                            self.sink.offer_compact(offered);
                            if self.compact_wait.is_some() { self.prompt(false); }
                        }
                        return;
                    }
                    if self.compact && self.session.as_deref() != Some(id) { return; }
                    if u["sessionUpdate"] == "usage_update" && self.session.as_deref() != Some(id) { return; }
                } else if self.compact { return; }
                if !self.replaying {
                    self.touched = true;
                    // r26-helpers (item 1): an update of one of its own sub-agents' child sessions is that sub-agent's.
                    let on = m["params"]["sessionId"].as_str().unwrap_or("");
                    match self.kids.get(on).cloned() {
                        Some(key) => self.kid_update(&key, on, &m["params"]["update"]),
                        None => self.update(&m["params"]["update"]),
                    }
                }
            }
            (None, true) => self.reply(&m),
            _ => {}
        }
    }

    /// AGENTS-11: a new level, told to the agent where its session has a mode for it.
    fn change_access(&mut self, c: super::AccessChange) {
        let mode = self.session.clone().filter(|_| self.outcome.is_none()).zip(choose_mode(c.level, &self.modes));
        match mode {
            Some((session, mode)) => {
                let id = self.next_id;
                self.set_mode(&session, &mode);
                self.mode_replies.insert(id, (c.level, c.answer));
            }
            None => c.answer.reply(false),
        }
    }

    fn reply(&mut self, m: &Value) {
        let Some(id) = m["id"].as_u64() else { return };
        let Some(method) = self.calls.remove(&id) else { return };
        let err = m.get("error").filter(|e| !e.is_null());
        if let Some((level, reply)) = self.mode_replies.remove(&id) {
            if err.is_none() {
                self.access = level;
            }
            reply.reply(err.is_none());
            return;
        }
        let err_text = err.map(|e| e["message"].as_str().unwrap_or("The agent reported an error").to_string());
        let auth = err.is_some_and(|e| e["code"] == -32000);
        if let Some(selected) = self.selection.take_if(|s| s.request == id) {
            if let Some(e) = err_text {
                self.outcome = Some(Err(format!("{} rejected the selected model or effort: {e}", self.label)));
            } else {
                // A model switch can replace the effort selector and its allowed values.
                let levels = if m["result"]["configOptions"].is_array() {
                    config_option(&m["result"], "thought_level")
                } else {
                    selected.next_effort
                };
                if self.effort.is_some() && levels.is_none() {
                    self.outcome = Some(Err(format!("{} offers no effort setting for this model.", self.label)));
                    return;
                }
                self.effort_or_prompt(selected.fresh, levels);
            }
            return;
        }
        match method {
            "initialize" => {
                self.auth = devin_auth(&self.agent_id, &m["result"]["authMethods"]);
                if let Some(e) = err_text {
                    self.outcome = Some(Err(e));
                    return;
                }
                self.can_load = m["result"]["agentCapabilities"]["loadSession"] == true;
                self.images = m["result"]["agentCapabilities"]["promptCapabilities"]["image"] == true;
                let http = m["result"]["agentCapabilities"]["mcpCapabilities"]["http"] == true || self.opts.http_always;
                // TOOLS.md: Lumen's tools (a bot's job's address or the thread's) and her servers, either way.
                let lumen = self.tools.as_ref().map(|t| t.url.as_str()).or(self.thread_tools.as_deref());
                let servers = crate::tools::hand::acp(lumen, &self.servers, http, crate::tools::hand::bridge());
                match self.resume.clone().filter(|_| self.can_load) {
                    Some(s) => {
                        self.replaying = true;
                        self.session = Some(s.clone());
                        self.call("session/load", json!({"sessionId": s, "cwd": self.cwd, "mcpServers": servers}));
                    }
                    None if self.compact => {
                        self.sink.offer_compact(false);
                        self.outcome = Some(Err(format!("{} cannot load this session for compaction.", self.label)));
                    }
                    None => self.call("session/new", json!({"cwd": self.cwd, "mcpServers": servers})),
                }
            }
            "session/new" | "session/load" => {
                self.replaying = false;
                if let Some(e) = err_text.clone()
                    && !auth
                    && self.opts.http_always
                    && !self.retried_local
                    && let Some((again, mut params)) = self.asked_session.clone()
                    && params["mcpServers"].as_array().is_some_and(|a| a.iter().any(|x| x["type"] == "http"))
                {
                    // r17-agy: refused with servers by address: asked again with only those that run here.
                    eprintln!("lumen-engine: {} refused MCP servers by address ({e}); asking again without them", self.label);
                    self.retried_local = true;
                    let local: Vec<Value> =
                        params["mcpServers"].as_array().unwrap().iter().filter(|x| x["type"] != "http").cloned().collect();
                    params["mcpServers"] = Value::Array(local);
                    self.call(again, params);
                    return;
                }
                if let Some(e) = err_text {
                    // r16-devin: signed out, Devin is asked to sign itself in once, then the session asked again.
                    if auth && let Some(way) = self.auth.take() {
                        self.call("authenticate", json!({"methodId": way}));
                        return;
                    }
                    if auth {
                        self.sink.problem(&self.agent_id, AgentProblem::NotSignedIn);
                        self.outcome = Some(Err(format!("{} needs you to sign in", self.label)));
                    } else {
                        self.outcome = Some(Err(e));
                    }
                    return;
                }
                if method == "session/new" {
                    match m["result"]["sessionId"].as_str() {
                        Some(s) => self.session = Some(s.to_string()),
                        None => {
                            self.outcome = Some(Err(format!("{} could not start a session", self.label)));
                            return;
                        }
                    }
                }
                let session = self.session.clone().unwrap_or_default();
                self.sink.session(&session);
                self.sink.offer_compact(self.compact_command.as_ref().is_some_and(|(id, on)| id == &session && *on));
                let mut modes: Vec<String> = m["result"]["modes"]["availableModes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|x| x["id"].as_str().map(str::to_string))
                    .collect();
                // r17-agents: modes given as a config option only (ACP `configOptions`, category `mode`).
                if modes.is_empty()
                    && let Some((id, values)) = config_option(&m["result"], "mode")
                {
                    self.mode_option = Some(id);
                    modes = values;
                }
                if let Some(mode) = choose_mode(self.access, &modes) {
                    self.set_mode(&session, &mode);
                }
                self.modes = modes;
                if let Some(key) = self.catalogue_key {
                    self.configure_custom(&session, &m["result"], key, method == "session/load");
                    return;
                }
                // r17-agy: the thread's model, where the session lists it.
                if let Some(want) = self.opts.model.clone() {
                    self.choose_model(&session, &m["result"], &want);
                }
                // r17-agents: the thread's effort, where the session offers it as a `thought_level` option.
                if let Some(effort) = self.effort.clone()
                    && let Some((id, values)) = config_option(&m["result"], "thought_level")
                    && values.contains(&effort)
                {
                    self.call("session/set_config_option", json!({"sessionId": session, "configId": id, "value": effort}));
                }
                // MEMORY.md: asked to continue a session it could not load, it starts afresh with the block as it is now.
                self.prompt(method == "session/new" && self.resume.is_some());
            }
            "authenticate" => match (err_text, self.asked_session.take()) {
                (None, Some((again, params))) => self.call(again, params),
                _ => {
                    self.sink.problem(&self.agent_id, AgentProblem::NotSignedIn);
                    self.outcome = Some(Err(format!("{} needs you to sign in", self.label)));
                }
            },
            "session/prompt" => {
                self.end_thinking();
                // Round 9, lane spend (AGENTS-12): the turn's tokens, where the agent says them in its answer.
                if let Some(s) = prompt_spent(&m["result"]["usage"]) {
                    self.sink.spent(s);
                }
                if let Some(e) = err_text {
                    self.outcome = Some(Err(e));
                    return;
                }
                self.own_question_in_words();
                let label = &self.label;
                self.outcome = Some(match m["result"]["stopReason"].as_str().unwrap_or("end_turn") {
                    "refusal" => Err(format!("{label} declined to continue")),
                    "max_turn_requests" => Err(format!("{label} stopped at its own limit of steps for one turn")),
                    "max_tokens" => Err(format!("{label} stopped: its reply hit the model's length limit")),
                    "cancelled" => Err(format!("{label} stopped this turn itself")),
                    _ => Ok(()),
                });
            }
            _ => {}
        }
    }

    /// r17-realagents (A1): the turn ends after its own question tool gave it nobody to ask: the question it wrote
    /// instead is her card (her answer goes to it as her next message), and the tool's step ends.
    fn own_question_in_words(&mut self) {
        let Some(words) = self.since_own.take() else { return };
        let bare = std::mem::take(&mut self.own_bare);
        if let Some(q) = super::question_in_words(&words) {
            self.sink.question_left(q);
        }
        for id in bare {
            if let Some(mut s) = self.steps.remove(&id) {
                s.state = StepState::Ok;
                s.ms = Some(now_ms() - s.started_at);
                self.sink.step(s);
            }
        }
    }

    fn end_thinking(&mut self) {
        if let Some((mut s, t)) = self.thinking.take() {
            s.state = StepState::Ok;
            s.ms = Some(now_ms() - s.started_at);
            if !t.trim().is_empty() {
                s.detail = Some(one_line(&t));
                s.answer = Some(t.trim().to_string()); // r18-stream: the whole thought, its paragraphs kept.
            }
            self.sink.step(s);
        }
    }

    fn update(&mut self, u: &Value) {
        let content_text = |u: &Value| u["content"]["text"].as_str().map(str::to_string);
        match u["sessionUpdate"].as_str().unwrap_or("") {
            "agent_message_chunk" => {
                if let Some(t) = content_text(u) {
                    self.end_thinking();
                    if !self.last_was_text && self.wrote_any {
                        self.sink.text("\n\n");
                    }
                    self.sink.text(&t);
                    if let Some(w) = self.since_own.as_mut().filter(|w| w.len() < 8_000) {
                        w.push_str(&t);
                    }
                    self.last_was_text = true;
                    self.wrote_any = true;
                }
            }
            "agent_thought_chunk" => {
                if let Some(t) = content_text(u) {
                    self.last_was_text = false;
                    let th = self.thinking.get_or_insert_with(|| {
                        let s = Step::new(crate::util::new_id("s"), StepKind::Think, now_ms());
                        self.sink.step(s.clone());
                        (s, String::new())
                    });
                    if th.1.len() < lumen_proto::THOUGHT_CHARS {
                        th.1.push_str(&t);
                    }
                }
            }
            "tool_call" | "tool_call_update" => self.tool(u, None),
            // r26-helpers (item 1): one of its own sub-agents, as a child session (ACP "Subagents").
            "subagent_update" => self.announce(u, None),
            // Round 9, lane spend (AGENTS-12, AGENTS-14): ACP's usage update: how full the context is, and what the
            // session has cost so far where the agent says it in dollars.
            "usage_update" => {
                let fill = u["used"].as_u64().zip(u["size"].as_u64());
                if self.compact_sent {
                    self.after = fill.or(self.after);
                } else if self.compact {
                    self.before = fill.or(self.before);
                }
                self.sink.context(u["used"].as_u64(), u["size"].as_u64());
                if let Some(c) = session_usd(&u["cost"]) {
                    self.sink.session_cost(c);
                }
            }
            "plan" => {
                let plan = u["entries"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|e| PlanRow {
                        text: e["content"].as_str().unwrap_or("").to_string(),
                        state: match e["status"].as_str() {
                            Some("completed") => PlanState::Done,
                            Some("in_progress") => PlanState::Doing,
                            _ => PlanState::Todo,
                        },
                    })
                    .collect();
                self.sink.plan(plan);
            }
            _ => {}
        }
    }

    /// A tool call, begun or changed. `kid`: one of its sub-agents' child sessions made it (that session, and the
    /// sub-agent's step it goes under); its ids are that session's own (r26-helpers).
    fn tool(&mut self, u: &Value, kid: Option<(&str, Id)>) {
        let Some(call) = u["toolCallId"].as_str() else { return };
        let id = match &kid {
            Some((session, _)) => format!("{session}/{call}"),
            None => call.to_string(),
        };
        if kid.is_none() {
            self.end_thinking();
            self.last_was_text = false;
        }
        // r26-helpers (item 1): a call that starts one of its own sub-agents is that sub-agent's step, in the block of
        // sub-agents, never a plain tool step.
        if self.subs.contains_key(&id) {
            self.sub_call(&id, u);
            return;
        }
        if !self.steps.contains_key(&id) && starts_sub(u) {
            let fallback = u["title"].as_str().map(str::trim).filter(|t| !t.is_empty() && !super::subagent::is_own(t));
            let mut step = super::subagent::step(step_id(&id), call_name(u), &u["rawInput"], fallback);
            step.parent = kid.as_ref().map(|k| k.1.clone()).or_else(|| self.meta_parent(u));
            let sub = Sub { step, call_open: true, call_end: None, kid: None, said: String::new(), said_done: false };
            self.subs.insert(id.clone(), sub);
            self.sub_call(&id, u);
            return;
        }
        // r17-agy: its own question tool, put to her as a card once its words are there (r17-ask's way for `agy -p`).
        if kid.is_none() && self.opts.own_questions && !self.own_asked.contains(&id) {
            let name = u["_meta"]["toolName"].as_str().or(u["rawInput"]["name"].as_str()).or(u["title"].as_str()).unwrap_or("");
            if super::is_own_question_tool(name) {
                if let Some(q) = super::own_question(&u["rawInput"]) {
                    self.own_asked.insert(id.clone());
                    self.own_bare.retain(|b| *b != id);
                    self.sink.question_left(q);
                } else if !self.own_bare.contains(&id) {
                    self.own_bare.push(id.clone());
                    self.since_own.get_or_insert_with(String::new);
                }
            }
        }
        let mut s = match self.steps.remove(&id) {
            Some(s) => s,
            None => {
                let mut s = tool_step(step_id(&id), u, &self.cwd);
                // r26-helpers: a sub-agent's own call goes under its step.
                s.parent = kid.as_ref().map(|k| k.1.clone()).or_else(|| self.meta_parent(u));
                s
            }
        };
        // An update may carry what the call was missing.
        if u.get("title").is_some() || u.get("rawInput").is_some() || u.get("kind").is_some() {
            let fresh = tool_step(s.id.clone(), u, &self.cwd);
            if s.command.is_none() {
                s.command = fresh.command;
            }
            if s.path.is_none() {
                s.path = fresh.path;
            }
            if s.add.is_none() {
                s.add = fresh.add;
                s.del = fresh.del;
            }
        }
        let status = u["status"].as_str().unwrap_or("");
        if matches!(status, "completed" | "failed") {
            s.state = if status == "failed" { StepState::Failed } else { StepState::Ok };
            s.ms = Some(now_ms() - s.started_at);
            let text = call_text(u);
            if s.kind == StepKind::Run {
                s.output = Some(text.lines().map(str::to_string).collect());
            } else if status == "failed" && !text.trim().is_empty() {
                s.detail = Some(one_line(&text));
            }
            self.sink.step(s);
        } else {
            self.sink.step(s.clone());
            self.steps.insert(id, s);
        }
    }

    fn agent_request(&mut self, method: String, id: Value, p: Value) {
        if method != "session/request_permission" {
            self.input.send(
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Not supported by Lumen"}})
                    .to_string(),
            );
            return;
        }
        let options: Vec<(String, String)> = p["options"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|o| (o["optionId"].as_str().unwrap_or("").to_string(), o["kind"].as_str().unwrap_or("").to_string()))
            .collect();
        let names: Vec<String> = p["options"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|o| o["name"].as_str().or(o["optionId"].as_str()).unwrap_or("").trim().to_string())
            .collect();
        let pick = |kinds: &[&str]| {
            kinds.iter().find_map(|k| options.iter().find(|(_, ok)| ok == k).map(|(id, _)| id.clone()))
        };
        let out = self.input.clone();
        let reply = move |outcome: Value| {
            out.send(json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": outcome}}).to_string())
        };
        let selected = |o: String| json!({"outcome": "selected", "optionId": o});
        // At Full access an allow is chosen without asking (Lumen's table: permissions "allowed").
        // agy acp delegates each permission to us even when it advertises no
        // Full mode. The CLI's launch level is fixed, but this particular
        // decision is live. Never answer a question or infer permission from
        // an option's display text. Downgrades still take effect immediately.
        let live_agy = self.agent_id == super::antigravity::ID;
        if (self.access == Access::FullAccess || live_agy)
            && *self.access_now.borrow() == Access::FullAccess
            && let Some(o) = pick(&["allow_once", "allow_always"])
                .filter(|id| !id.is_empty())
        {
            reply(selected(o));
            return;
        }
        // r17-realagents (A2): Lumen's own tools are judged by Lumen at the call, at every level: Antigravity asked her
        // to allow each one at Auto-edit (`Run mcp_lumen_ask_user`, five cards for one theme).
        if lumens_own_tool(&p["toolCall"])
            && let Some(o) = pick(&["allow_once"])
        {
            reply(selected(o));
            return;
        }
        let ask = permission_ask(&p["toolCall"], &self.cwd);
        let allow = pick(&["allow_once", "allow_always"]);
        // r26-helpers (item 11): what she allowed always is answered with the agent's own "always", where it has one,
        // so the agent stops asking by itself as well: its narrowest (Gemini's and Antigravity's "Always allow <tool>"
        // before "Always allow all of the server's tools").
        let broad = |n: &str| n.to_ascii_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "all" | "server" | "every" | "any"));
        let always = options
            .iter()
            .zip(&names)
            .filter(|((_, k), _)| k == "allow_always")
            .min_by_key(|(_, n)| broad(n))
            .map(|((id, _), _)| id.clone())
            .or_else(|| allow.clone());
        let reject = pick(&["reject_once", "reject_always"]);
        let sink = self.sink.clone();
        // r17-ask: options none of which is an allow or a reject (an agent asking her to pick, through the only request
        // ACP has) are put to her as a question with each option a choice, and her pick goes back by its id. Asked as
        // Allow or Deny there was nothing to send for either, and Lumen answered `cancelled` in her place.
        if allow.is_none() && reject.is_none() && !options.is_empty() {
            let text = p["toolCall"]["title"]
                .as_str()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .unwrap_or("The agent asks you to choose")
                .to_string();
            let choices: Vec<Choice> = names
                .iter()
                .zip(&options)
                .take(9)
                .enumerate()
                .map(|(i, (n, (id, _)))| Choice {
                    id: format!("c{}", i + 1),
                    title: crate::util::cap_chars(if n.is_empty() { id } else { n }, 200),
                    detail: None,
                })
                .collect();
            let ids: Vec<String> = options.iter().take(9).map(|(id, _)| id.clone()).collect();
            let q = QuestionAsk { text, choices, allow_text: false, ..QuestionAsk::default() };
            let open = Open::new(&self.open_asks);
            tokio::spawn(async move {
                let _open = open;
                let outcome = match sink.question(q).await {
                    Questioned::Answered { choice_id: Some(c), .. } => c
                        .strip_prefix('c')
                        .and_then(|n| n.parse::<usize>().ok())
                        .and_then(|n| ids.get(n.wrapping_sub(1)).cloned())
                        .map(selected),
                    // Skipped: a reject where there is one; otherwise the agent is told the ask was cancelled.
                    Questioned::Skipped => reject.map(selected),
                    _ => None,
                };
                reply(outcome.unwrap_or_else(|| json!({"outcome": "cancelled"})));
            });
            return;
        }
        let open = Open::new(&self.open_asks);
        tokio::spawn(async move {
            let _open = open;
            let outcome = match sink.request(ask).await {
                Asked::Allowed { remembered: true, .. } => always.map(selected),
                Asked::Allowed { .. } => allow.map(selected),
                Asked::Denied { .. } => reject.map(selected),
                Asked::Withdrawn => None,
            };
            reply(outcome.unwrap_or_else(|| json!({"outcome": "cancelled"})));
        });
    }
}

/// r18-warm: one of her answers awaited, counted while it is.
struct Open(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl Open {
    fn new(n: &std::sync::Arc<std::sync::atomic::AtomicUsize>) -> Open {
        n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Open(n.clone())
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// An ACP tool call as a step.
pub fn tool_step(id: Id, u: &Value, cwd: &str) -> Step {
    let raw = &u["rawInput"];
    let title = u["title"].as_str().map(str::to_string);
    let path = u["locations"][0]["path"]
        .as_str()
        .or(raw["path"].as_str())
        .or(raw["file_path"].as_str())
        .map(|p| short_path(p, cwd));
    let mut s = Step::new(id, StepKind::Tool, now_ms());
    match u["kind"].as_str().unwrap_or("other") {
        "execute" => {
            s.kind = StepKind::Run;
            s.command = raw["command"].as_str().map(str::to_string).or(title.clone());
            s.cwd = Some(cwd.to_string());
            s.detail = title;
        }
        "edit" | "delete" | "move" => {
            s.kind = StepKind::Edit;
            s.path = path;
            if let Some(d) = u["content"].as_array().and_then(|c| c.iter().find(|x| x["type"] == "diff")) {
                let lines = |k: &str| {
                    d[k].as_str().map(|t| if t.is_empty() { 0 } else { t.lines().count() as u32 }).unwrap_or(0)
                };
                s.del = Some(lines("oldText"));
                s.add = Some(lines("newText"));
                if d["oldText"].is_null() {
                    s.kind = StepKind::Write;
                }
            }
        }
        "read" => {
            s.kind = StepKind::Read;
            s.path = path;
        }
        "search" => {
            s.kind = StepKind::Search;
            s.title = title;
        }
        "fetch" => {
            s.kind = StepKind::Fetch;
            s.detail = raw["url"].as_str().map(str::to_string).or(title);
        }
        "think" => s.kind = StepKind::Think,
        _ => {
            s.title = title;
            s.path = path;
        }
    }
    s
}

fn permission_ask(tc: &Value, cwd: &str) -> Ask {
    let raw = &tc["rawInput"];
    let title = tc["title"].as_str().map(str::to_string);
    let path =
        tc["locations"][0]["path"].as_str().or(raw["path"].as_str()).or(raw["file_path"].as_str()).map(str::to_string);
    let mut ask = Ask { reason: None, ..Ask::default() };
    match tc["kind"].as_str().unwrap_or("other") {
        "execute" => {
            ask.tool = Some(RequestTool::Run);
            // r26-helpers (item 11): Gemini and Antigravity send no `rawInput`; their title is the command with its
            // folder and their own description of the call after it ("npm test [current working directory /p] (Run
            // the tests)"). The command alone is what she allows; the whole title stays to be read.
            ask.command = match raw["command"].as_str() {
                Some(c) => Some(c.to_string()),
                None => {
                    let bare = title.as_deref().map(crate::always::bare_command).filter(|c| !c.is_empty());
                    if bare.is_some() && bare != title {
                        ask.title = title;
                    }
                    bare
                }
            };
            ask.cwd = Some(cwd.to_string());
        }
        "edit" | "delete" | "move" => {
            ask.tool = Some(RequestTool::Edit);
            ask.path = path;
        }
        "read" => {
            ask.tool = Some(RequestTool::Read);
            ask.path = path;
        }
        "fetch" => {
            ask.tool = Some(RequestTool::Fetch);
            ask.url = raw["url"].as_str().map(str::to_string);
        }
        _ => {
            ask.tool = Some(RequestTool::Other);
            ask.title = title;
            ask.path = path;
        }
    }
    ask
}

/// Round 9, lane spend: an ACP cost (`{amount, currency}`) as dollars; another currency is not counted as money.
pub fn session_usd(cost: &Value) -> Option<f64> {
    let amount = cost["amount"].as_f64()?;
    cost["currency"].as_str().is_none_or(|c| c.eq_ignore_ascii_case("USD")).then_some(amount)
}

/// Round 9, lane spend: a prompt's `usage` (`inputTokens`, `outputTokens`, `cachedReadTokens`, `cachedWriteTokens`)
/// as what the reply used; `None` when it says none.
pub fn prompt_spent(u: &Value) -> Option<Spent> {
    let n = |k: &str| u[k].as_u64();
    let s = Spent {
        input: n("inputTokens"),
        output: n("outputTokens"),
        cache_read: n("cachedReadTokens"),
        cache_write: n("cachedWriteTokens"),
        cost_usd: None,
    };
    (s != Spent::default()).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_follow_lumens_order() {
        let have = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(choose_mode(Access::Plan, &have(&["default", "plan"])).as_deref(), Some("plan"));
        assert_eq!(
            choose_mode(Access::AcceptEdits, &have(&["default", "accept-edits"])).as_deref(),
            Some("accept-edits")
        );
        assert_eq!(choose_mode(Access::Auto, &have(&["default"])).as_deref(), Some("default"));
        assert_eq!(choose_mode(Access::FullAccess, &have(&["default", "plan"])), None);
        assert_eq!(
            choose_mode(Access::FullAccess, &have(&["yolo", "bypassPermissions"])).as_deref(),
            Some("bypassPermissions")
        );
    }
}
