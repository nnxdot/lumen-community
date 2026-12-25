//! Codex, driven as Lumen drives it (`Server/lumen-server.py`, `CodexRun`): one
//! `codex app-server` process per message, JSON-RPC over its standard streams: `initialize`,
//! `thread/start` (or `thread/resume` with the saved thread), `turn/start`, notifications until
//! `turn/completed`, approvals answered as they come. What each access level passes is
//! `Server/testdata/access-levels.json`: the sandbox and approval policy on `thread/start`, and
//! `-c approvals_reviewer="auto_review"` at Auto.

use std::{collections::HashMap, time::Duration};

use lumen_proto::*;
use serde_json::{Value, json};

use super::{
    AgentDriver, Ask, Asked, BoxFuture, QuestionAsk, Questioned, RunCtx, RunOutcome, RunSink,
    child::{AgentChild, Input},
    claude::{short_path, signed_out, step_id},
    describe, one_line,
};
use crate::{daybreak, helpers, proc::Search, util::now_ms};

pub struct Codex;

/// The sandbox and approval policy `thread/start` is given at each level.
pub fn thread_policy(access: Access) -> (&'static str, &'static str) {
    match access {
        // A level this engine does not know is never run; were it reached, it is the narrowest, never Full access.
        // r17-realagents (AC1): at Plan with `on-request` Codex 0.172 ran six commands on her PC without asking
        // (`side-op.jsonl`), the read-only sandbox its only guard. `untrusted` has it ask for every command it does not
        // itself hold as a plain read (on Windows, every one: it asked for `Get-Content` at Auto-edit), so Plan asks
        // as the table says; an edit at Plan is refused by the engine without asking (`server_request`).
        Access::Plan | Access::Unknown => ("read-only", "untrusted"),
        Access::AcceptEdits => ("workspace-write", "untrusted"),
        Access::Auto => ("workspace-write", "on-request"),
        Access::FullAccess => ("danger-full-access", "never"),
    }
}

/// `codex app-server`'s command line.
pub fn args(access: Access) -> Vec<String> {
    let mut a: Vec<String> = [
        "app-server",
        "-c",
        "features.default_mode_request_user_input=true",
        "-c",
        "suppress_unstable_features_warning=true",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if access == Access::Auto {
        a.extend(["-c".into(), "approvals_reviewer=\"auto_review\"".into()]);
    }
    a
}

/// r18-live: for a second opinion, the `-c` lines that turn off each MCP server of her own Codex setup
/// (`[mcp_servers.<name>]` in `config.toml`), by Codex's documented per-server `enabled = false`. A second opinion at
/// Plan ran her `node_repl` server's `js` tool (a JavaScript runtime) on her PC with no card. Codex's docs give no
/// read-only policy for MCP tools, so each server is off; Lumen's own (`lumen`) is never one of hers.
pub fn own_servers_off(config: &str) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for line in config.lines() {
        let l = line.trim();
        let Some(rest) = l.strip_prefix("[mcp_servers.") else { continue };
        let Some(end) = rest.find(']') else { continue };
        let key = &rest[..end];
        // `[mcp_servers.name]`, `[mcp_servers."a name"]`; not `[mcp_servers.name.env]`.
        let name = if let Some(q) = key.strip_prefix('"') {
            match q.find('"') {
                Some(e) if q[e + 1..].is_empty() => q[..e].to_string(),
                _ => continue,
            }
        } else if key.contains('.') || key.is_empty() {
            continue;
        } else {
            key.to_string()
        };
        if name != "lumen" && !names.contains(&name) {
            names.push(name);
        }
    }
    names
        .into_iter()
        .flat_map(|n| {
            let k = if n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') { n } else { format!("\"{}\"", n.replace('"', "")) };
            ["-c".to_string(), format!("mcp_servers.{k}.enabled=false")]
        })
        .collect()
}

/// Whether Codex has a sign-in: its `auth.json` in `CODEX_HOME` (or `~/.codex`), or an API key
/// in the environment. Read without starting Codex.
pub fn signed_in(codex_home: Option<std::path::PathBuf>, key_in_env: bool) -> bool {
    key_in_env || codex_home.is_some_and(|h| h.join("auth.json").is_file())
}

fn codex_home() -> Option<std::path::PathBuf> {
    if let Some(h) = std::env::var_os("CODEX_HOME").filter(|v| !v.is_empty()) {
        return Some(h.into());
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    Some(std::path::PathBuf::from(home).join(".codex"))
}

impl AgentDriver for Codex {
    fn id(&self) -> &str {
        "codex"
    }

    fn detect(&self, search: &Search) -> BoxFuture<Agent> {
        let search = search.clone();
        Box::pin(async move {
            let (name, mark, access) = describe("codex");
            let found = search.find("codex");
            let version = match &found {
                Some(p) => {
                    let (exe, mut pre) = crate::proc::launch(p);
                    pre.push("--version".into());
                    let pre: Vec<&str> = pre.iter().map(String::as_str).collect();
                    crate::proc::output(&exe, &pre, Duration::from_secs(10)).await
                }
                None => None,
            };
            // "codex-cli 0.98.0" -> "0.98.0"
            let version = version
                .and_then(|v| v.lines().next().map(|l| l.trim().rsplit(' ').next().unwrap_or("").to_string()))
                .filter(|v| !v.is_empty());
            let key = std::env::var_os("OPENAI_API_KEY").is_some() || std::env::var_os("CODEX_API_KEY").is_some();
            let problem = match (&found, &version) {
                (None, _) => None,
                (Some(_), None) => Some(AgentProblem::FailedToStart),
                (Some(_), Some(_)) if !signed_in(codex_home(), key) => Some(AgentProblem::NotSignedIn),
                _ => None,
            };
            Agent {
                id: "codex".into(),
                name: name.into(),
                mark: mark.into(),
                installed: found.is_some(),
                version,
                problem,
                models: vec![],
                default_model: None,
                efforts: Some(["low", "medium", "high"].map(String::from).to_vec()),
                access,
                can: super::abilities("codex"),
                sign_in: (problem == Some(AgentProblem::NotSignedIn)).then(|| "codex login".to_string()),
                bot: false,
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
        Box::pin(run(ctx, sink))
    }
}

fn fail(message: impl Into<String>, exit_code: Option<i32>, log: Vec<String>) -> RunOutcome {
    RunOutcome::Failed(Failure { message: message.into(), exit_code, log: (!log.is_empty()).then_some(log) })
}

async fn run(ctx: RunCtx, sink: RunSink) -> RunOutcome {
    let Some(program) = ctx.search.find("codex") else {
        return fail("Codex is not installed", None, vec![]);
    };
    // TOOLS.md: Lumen's tools and her own MCP servers for a thread's run; their secrets in Codex's environment.
    let handed = crate::tools::hand::codex(&ctx);
    let mut env = vec![
        ("CLAUDECODE".to_string(), None),
        ("CLAUDE_CODE_ENTRYPOINT".to_string(), None),
        ("CLAUDE_CODE_SSE_PORT".to_string(), None),
        ("LUMEN_NEXT_THREAD".to_string(), Some(ctx.thread_id.clone())),
    ];
    env.extend(handed.env.iter().cloned());
    let mut line = [args(ctx.access), handed.args.clone()].concat();
    // Do not force-install or turn on a plugin. Suppress both bundled
    // generations when Lumen must enforce per-app rules or tools are off.
    if matches!(ctx.bot_desktop, Some(crate::bots::Desktop::Off | crate::bots::Desktop::Cua)) {
        for key in ["plugins.unified-computer-use@openai-bundled", "plugins.computer-use@openai-bundled"] {
            line.extend(["-c".into(), format!("{key}.enabled=false")]);
        }
    }
    if ctx.own_mcp_off
        && let Some(cfg) = codex_home().and_then(|h| std::fs::read_to_string(h.join("config.toml")).ok())
    {
        line.extend(own_servers_off(&cfg));
    }
    let mut child = match AgentChild::start_for(&ctx, &program, &line, &ctx.cwd, &env).await {
        Ok(c) => c,
        Err(e) => {
            sink.problem("codex", AgentProblem::FailedToStart);
            return fail(format!("Codex did not start: {e}"), None, vec![]);
        }
    };
    let search = ctx.search.clone();
    let limits = tokio::task::spawn_blocking(move || Limits::read(&search)).await.unwrap_or_default();
    let mut p = Parser::new(sink.clone(), child.input(), &ctx, limits);
    let mut init = json!({"clientInfo": {"name": "lumen-next", "title": "Lumen Next", "version": env!("CARGO_PKG_VERSION")}});
    // Explicit standard and Daybreak selections both require the experimental capability.
    init["capabilities"] = json!({"experimentalApi": true});
    p.call("initialize", init);
    let mut after_end: Option<tokio::time::Instant> = None;
    // HELPERS.md (AGENTS-09): a lead whose own sub-agents still work when its turn ends is held for them.
    let times = helpers::times();
    let mut held = false;
    let mut last_word = tokio::time::Instant::now();
    loop {
        let deadline =
            if held { Some(last_word + times.held_quiet) } else { after_end.map(|t| t + Duration::from_secs(5)) };
        // r13: Codex said the thread is idle and no turn's end came within IDLE_GRACE: the turn is over.
        let idle_end = p.idle_at.filter(|_| p.outcome.is_none()).map(|t| t + IDLE_GRACE);
        let kid_end = p.kid_idle_end();
        let resume_at = p.resume_at;
        tokio::select! {
            _ = async { tokio::time::sleep_until(resume_at.unwrap()).await }, if resume_at.is_some() => {
                p.resume_at = None;
                if p.outcome.is_none() && p.thread.is_none() {
                    p.open_session();
                }
            }
            line = child.next_line() => match line {
                Some(l) => {
                    if !l.contains("account/rateLimits/updated") {
                        last_word = tokio::time::Instant::now();
                    }
                    p.line(&l);
                    settle(&p, &child, &sink, &mut held, &mut after_end);
                }
                None => break,
            },
            _ = async { tokio::time::sleep_until(kid_end.unwrap()).await }, if kid_end.is_some() => {
                p.end_idle_kids();
                settle(&p, &child, &sink, &mut held, &mut after_end);
            }
            _ = async { tokio::time::sleep_until(idle_end.unwrap()).await }, if idle_end.is_some() => {
                p.outcome = Some(p.last_error.clone().map_or(Ok(()), Err));
                settle(&p, &child, &sink, &mut held, &mut after_end);
            }
            _ = ctx.stopped() => {
                if let (Some(thread), Some(turn)) = (&p.thread, &p.turn) {
                    let (t, u) = (thread.clone(), turn.clone());
                    p.call("turn/interrupt", json!({"threadId": t, "turnId": u}));
                }
                // As Lumen: the interrupt, the input closed, then the tree ended if it lingers.
                child.stop_gently(Duration::from_secs(2)).await;
                return RunOutcome::Stopped;
            }
            steer = ctx.next_steer() => {
                // `turn/steer` into the turn at work; its answer says whether Codex took it.
                match (&p.thread, &p.turn, p.outcome.is_none()) {
                    // r24-steer: its turn ended and it is held for its own sub-agents: her words start its next turn
                    // on the same thread now (`turn/start`), and the sub-agents, in threads of their own, keep working.
                    // Its answer says whether Codex took them; the run is held again at that turn's end while they work.
                    (Some(t), _, false) if held && matches!(p.outcome, Some(Ok(()))) => {
                        let t = t.clone();
                        let mut params = json!({"threadId": t, "input": [{"type": "text", "text": steer.text}], "summary": "detailed"});
                        if let Some(e) = &p.effort {
                            params["effort"] = json!(e);
                        }
                        p.outcome = None;
                        p.turn = None;
                        p.sample_turn = None;
                        p.idle_at = None;
                        if std::mem::take(&mut held) {
                            sink.held(false);
                        }
                        let id = p.next_id;
                        p.call("turn/start", params);
                        p.steers.insert(id, steer.reply);
                    }
                    (Some(t), Some(u), true) => {
                        let (t, u) = (t.clone(), u.clone());
                        let id = p.next_id;
                        p.call("turn/steer", json!({"threadId": t, "expectedTurnId": u, "input": [{"type": "text", "text": steer.text}]}));
                        p.steers.insert(id, steer.reply);
                    }
                    _ => {
                        let _ = steer.reply.send(false);
                    }
                }
            }
            _ = async { tokio::time::sleep_until(deadline.unwrap()).await }, if deadline.is_some() => {
                if held {
                    p.stop_kids(&format!("Lumen stopped it: Codex had said nothing for {}.", helpers::span(times.held_quiet)));
                }
                // It had five seconds to end by itself after the turn.
                child.stop(Duration::from_secs(1)).await;
                break;
            }
        }
        if after_end.is_some() && sink.predict && let Some(turn) = p.sample_turn.take() {
            if matches!(p.outcome, Some(Ok(())))
                && let (Some(thread), Some(target)) = (&p.thread, sink.suggestion_target())
            {
                // A sample has no tool execution or transcript entry. Never let its latency,
                // an older server's method error or an empty result hold up the real turn.
                let id = p.next_id;
                child.send(json!({"jsonrpc":"2.0","id":id,"method":"thread/sample","params":{
                    "threadId":thread,"expectedTurnId":turn,"effort":"low","disableMcp":true,
                    "prompt":"Write just the user's most likely next message in their language and style, under 12 words. No tools, commands, quotes or explanations. Return nothing if unsure."
                }}).to_string());
                sink.retire(move |mut cancel| async move {
                    tokio::select! {
                        _ = cancel.changed() => child.stop_gently(Duration::from_secs(1)).await,
                        _ = sample(&mut child, id, turn, target) => {
                            child.close_input();
                            if child.wait(Duration::from_secs(5)).await.is_none() {
                                child.stop(Duration::from_secs(1)).await;
                            }
                        }
                    }
                });
                return RunOutcome::Done;
            }
            child.close_input();
        }
    }
    let code = child.finish().await;
    let log = child.stderr_lines(50);
    match p.outcome.take() {
        Some(Ok(())) => RunOutcome::Done,
        Some(Err(text)) => {
            if signed_out(&text) {
                sink.problem("codex", AgentProblem::NotSignedIn);
            }
            fail(text, code, log)
        }
        None => {
            if log.iter().any(|l| signed_out(l)) {
                sink.problem("codex", AgentProblem::NotSignedIn);
            }
            let text = log.last().cloned().unwrap_or_else(|| "Codex ended without an answer".into());
            fail(text, code, log)
        }
    }
}

async fn sample(child: &mut AgentChild, id: u64, turn: String, target: crate::run::SuggestionTarget) {
    let _ = tokio::time::timeout(Duration::from_secs(10), async {
        while let Some(line) = child.next_line().await {
            let Ok(m) = serde_json::from_str::<Value>(&line) else { continue };
            if m["id"] != id || m.get("method").is_some() { continue; }
            let result = &m["result"];
            if m.get("error").is_none() && result["sourceTurnId"] == turn
                && let Some(text) = result["text"].as_str()
            {
                target.offer(text);
            }
            break;
        }
    }).await;
}

/// How long after Codex says the thread is idle its turn's own end may still come (with a failure's words) before the
/// idle alone ends the turn.
const IDLE_GRACE: Duration = Duration::from_secs(2);

/// Once the turn has an outcome: held for its sub-agents still at work, or its input closed and five seconds to end.
fn settle(
    p: &Parser,
    child: &AgentChild,
    sink: &RunSink,
    held: &mut bool,
    after_end: &mut Option<tokio::time::Instant>,
) {
    if p.outcome.is_none() || after_end.is_some() {
        return;
    }
    if p.live_kids() && matches!(p.outcome, Some(Ok(()))) {
        if !*held {
            *held = true;
            sink.held(true);
        }
    } else {
        if std::mem::take(held) {
            sink.held(false);
        }
        // Keep stdin only for the sample request, sent immediately below the select.
        if !sink.predict || p.sample_turn.is_none() {
            child.close_input();
        }
        *after_end = Some(tokio::time::Instant::now());
    }
}

/// The message as Codex's input items: the words (with attached files named) and pictures as local images.
pub fn input_items(ctx: &RunCtx) -> Vec<Value> {
    let mut v = vec![json!({"type": "text", "text": ctx.message_text(true)})];
    for (a, path) in &ctx.attachments {
        if a.kind == AttachmentKind::Image {
            v.push(json!({"type": "localImage", "path": crate::proc::display_path(path)}));
        }
    }
    v
}

/// `/bin/zsh -lc 'npm test'` or `powershell.exe -Command "npm test"` -> `npm test`.
pub fn unwrap_shell(cmd: &str) -> String {
    let t = cmd.trim();
    for flag in [" -lc ", " -c ", " -Command ", " -command "] {
        if let Some(i) = t.find(flag) {
            let shell = &t[..i];
            let looks_like_shell = ["sh", "bash", "zsh", "powershell", "pwsh", "cmd"].iter().any(|s| {
                shell.rsplit(['/', '\\']).next().unwrap_or("").trim_end_matches(".exe").eq_ignore_ascii_case(s)
            });
            if !looks_like_shell {
                continue;
            }
            let inner = t[i + flag.len()..].trim();
            let unquoted = inner
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
                .or_else(|| inner.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
                .unwrap_or(inner);
            return unquoted.to_string();
        }
    }
    t.to_string()
}

fn command_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(unwrap_shell(s)),
        Value::Array(a) => {
            let parts: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
            if parts.len() >= 3 && matches!(parts[parts.len() - 2], "-lc" | "-c" | "-Command") {
                Some(parts[parts.len() - 1].to_string())
            } else {
                Some(parts.join(" "))
            }
        }
        _ => None,
    }
}

/// Lines a unified diff adds and removes.
fn diff_counts(diff: &str) -> (u32, u32) {
    let (mut add, mut del) = (0, 0);
    for l in diff.lines() {
        if l.starts_with("+++") || l.starts_with("---") {
            continue;
        }
        if l.starts_with('+') {
            add += 1;
        } else if l.starts_with('-') {
            del += 1;
        }
    }
    (add, del)
}

/// Codex's limit windows as usage windows.
pub fn usage_windows(limits: &Value) -> Vec<UsageWindow> {
    ["primary", "secondary"]
        .iter()
        .filter_map(|k| {
            let w = &limits[*k];
            let used = w["usedPercent"].as_f64()?;
            let name = match w["windowDurationMins"].as_i64().unwrap_or(0) {
                300 => UsageWindowName::FiveHours,
                10080 => UsageWindowName::Week,
                43200 => UsageWindowName::Month,
                _ => return None,
            };
            Some(UsageWindow {
                name,
                used_pct: used.clamp(0.0, 100.0),
                resets_at: w["resetsAt"].as_f64().map(|s| (s * 1000.0) as i64),
                model: None,
                group: None,
                group_models: vec![],
            })
        })
        .collect()
}

// Keep the negotiated read and temp restrictions. A missing or unexpected sandbox
// must not fall back to a newly constructed (possibly less restrictive) policy.
fn linked_policy(result: &Value, access: Access, roots: &[String]) -> Option<Value> {
    let mut policy = result.get("sandbox")?.clone();
    if access != Access::AcceptEdits || roots.is_empty() || policy["type"] != "workspaceWrite"
        || result.get("approvalsReviewer").is_some_and(|r| r != "user")
        || result["approvalPolicy"] != thread_policy(access).1 || !policy["writableRoots"].is_array()
    {
        return None;
    }
    policy["writableRoots"] = json!(roots);
    policy["networkAccess"] = json!(false);
    Some(policy)
}

// Use the active instance's settings once per session, never per token update.
// The server can report an effective (reserved) window rather than the raw size.
#[derive(Default, serde::Deserialize)]
struct Limits {
    model_auto_compact_token_limit: Option<u64>,
    model_auto_compact_token_limit_scope: Option<String>,
    model_context_window: Option<u64>,
    #[serde(skip)]
    catalog: Vec<Window>,
}

#[derive(serde::Deserialize)]
struct Window {
    slug: String,
    context_window: Option<u64>,
    max_context_window: Option<u64>,
    effective_context_window_percent: Option<u64>,
    auto_compact_token_limit: Option<u64>,
}

impl Limits {
    fn read(search: &Search) -> Self {
        #[derive(serde::Deserialize)]
        struct Catalog { models: Vec<Window> }
        let home = search.instance_env().into_iter().rev().find(|(k, _)| k == "CODEX_HOME")
            .and_then(|(_, v)| v).map(std::path::PathBuf::from).or_else(codex_home);
        let Some(home) = home else { return Self::default() };
        let file = |name: &str| {
            let path = home.join(name);
            let meta = path.metadata().ok()?;
            if !meta.is_file() || meta.len() > 4 * 1024 * 1024 { return None; }
            std::fs::read_to_string(path).ok()
        };
        let mut limits: Self = file("config.toml").and_then(|s| toml::from_str(&s).ok()).unwrap_or_default();
        if let Some(c) = file("models_cache.json").and_then(|s| serde_json::from_str::<Catalog>(&s).ok()) {
            limits.catalog = c.models;
        }
        limits
    }

    fn resolved(&self, model: Option<&str>, reported: u64) -> Option<u64> {
        // A prefix-relative limit cannot be compared to total usage.
        if self.model_auto_compact_token_limit_scope.as_deref() == Some("body_after_prefix") { return None; }
        let info = self.catalog.iter().find(|w| Some(w.slug.as_str()) == model);
        let raw = self.model_context_window.or_else(|| info?.context_window.or(info?.max_context_window));
        let matching = raw.filter(|n| *n == reported || info.and_then(|w| w.effective_context_window_percent)
            .is_some_and(|pct| n.saturating_mul(pct) / 100 == reported));
        // Codex caps its automatic threshold at nine tenths of the resolved window.
        let cap = matching.map(|n| n.saturating_mul(9) / 10);
        let explicit = self.model_auto_compact_token_limit.or_else(|| matching.and_then(|_| info?.auto_compact_token_limit));
        cap.into_iter().chain(explicit).filter(|v| *v > 0).min()
    }
}

struct Parser {
    limits: Limits,
    sink: RunSink,
    input: Input,
    cwd: String,
    access: Access,
    /// The message's input items: its words, and pictures as local images.
    input_items: Vec<Value>,
    linked_dirs: Vec<String>,
    instructions: Option<String>,
    /// Steers sent, by request id, waiting for Codex's answer.
    steers: HashMap<u64, crate::queue::SteerReply>,
    model: Option<String>,
    program: Option<daybreak::Program>,
    model_pages: std::collections::HashSet<String>,
    fast_tier: Option<String>,
    effort: Option<String>,
    session: Option<String>,
    next_id: u64,
    calls: HashMap<u64, &'static str>,
    thread: Option<String>,
    /// The turn at work: Codex's own id from `turn/started`, else what `turn/start` answered.
    turn: Option<String>,
    sample_turn: Option<String>,
    resume_retries: usize,
    resume_at: Option<tokio::time::Instant>,
    /// r13: the turns Codex said started on this thread. A `turn/start` answered with an id nothing after it carries (a
    /// cause reasoned out, not seen on a real Codex) must still end: the started turn's end is this message's end.
    turns: std::collections::HashSet<String>,
    /// r13: when Codex said this thread went idle after the turn was asked for, and nothing has started since.
    idle_at: Option<tokio::time::Instant>,
    steps: HashMap<String, Step>,
    changes: HashMap<String, Vec<Value>>,
    out_tail: HashMap<String, String>,
    streamed: HashMap<String, usize>,
    wrote_any: bool,
    thinking: HashMap<String, (Step, String)>,
    last_error: Option<String>,
    outcome: Option<Result<(), String>>,
    /// HELPERS.md (AGENTS-09): Codex's own sub-agents, by their Codex thread, as their steps were last sent.
    kids: HashMap<String, Step>,
    /// While one of its sub-agents' events is read: that sub-agent's thread and its step, which its own steps go under.
    under: Option<(String, Id)>,
    /// The lead is in Codex's own `wait` for its sub-agents.
    waits: u32,
    /// r14 (docs/TURNS.md): the sub-agents seen at work in their own threads. One of these that Codex then says is
    /// idle has ended, though no `turn/completed` or state of it came: the lead is not held for it.
    kids_seen: std::collections::HashSet<String>,
    /// r14: sub-agents Codex said went idle (`true`: with an error), since when; their end once IDLE_GRACE passes with
    /// nothing more from them.
    kid_idle: HashMap<String, (tokio::time::Instant, bool)>,
    /// r14: sub-agents ended by their idle alone: one that works again is open again.
    kid_idle_ended: std::collections::HashSet<String>,
    /// Round 9, lane spend (AGENTS-12): the tokens of every model call of this turn, its sub-agents' with them.
    used: Spent,
}

impl Parser {
    fn new(sink: RunSink, input: Input, ctx: &RunCtx, limits: Limits) -> Parser {
        Parser {
            limits,
            sink,
            input,
            cwd: ctx.cwd.to_string_lossy().into_owned(),
            access: ctx.access,
            input_items: input_items(ctx),
            linked_dirs: ctx.linked_dirs.iter().map(|p| crate::proc::display_path(p)).collect(),
            instructions: Some(match daybreak::program(ctx.model.as_deref()) {
                Some(mode) => format!("{}\n\nLumen Daybreak for this turn: {}.", ctx.system_text(), mode.label()),
                None => ctx.system_text(),
            }),
            steers: HashMap::new(),
            model: ctx.model.as_deref().map(|m| daybreak::split(m).1.to_owned()),
            program: daybreak::program(ctx.model.as_deref()),
            model_pages: Default::default(),
            fast_tier: ctx.fast_tier.clone(),
            effort: ctx.effort.clone(),
            session: ctx.session.clone(),
            next_id: 1,
            calls: HashMap::new(),
            thread: None,
            turn: None,
            sample_turn: None,
            resume_retries: 0,
            resume_at: None,
            turns: Default::default(),
            idle_at: None,
            steps: HashMap::new(),
            changes: HashMap::new(),
            out_tail: HashMap::new(),
            streamed: HashMap::new(),
            wrote_any: false,
            thinking: HashMap::new(),
            last_error: None,
            outcome: None,
            kids: HashMap::new(),
            under: None,
            waits: 0,
            kids_seen: Default::default(),
            kid_idle: HashMap::new(),
            kid_idle_ended: Default::default(),
            used: Spent::default(),
        }
    }

    /// A step as the run is told it: under the sub-agent whose events are being read, if any.
    fn emit(&self, mut s: Step) {
        if let Some((_, parent)) = &self.under {
            s.parent = Some(parent.clone());
        }
        self.sink.step(s);
    }

    /// Whether any of its sub-agents still works.
    fn live_kids(&self) -> bool {
        self.kids.values().any(|s| s.state == StepState::Running)
    }

    /// r14: when the first sub-agent said idle has had its grace.
    fn kid_idle_end(&self) -> Option<tokio::time::Instant> {
        self.kid_idle.values().map(|(t, _)| *t + IDLE_GRACE).min()
    }

    /// r14: the sub-agents idle for IDLE_GRACE with nothing more from them have ended.
    fn end_idle_kids(&mut self) {
        let now = tokio::time::Instant::now();
        let due: Vec<(String, bool)> =
            self.kid_idle.iter().filter(|(_, (t, _))| *t + IDLE_GRACE <= now).map(|(k, (_, e))| (k.clone(), *e)).collect();
        for (k, error) in due {
            self.kid_idle.remove(&k);
            let running = self.kids.get(&k).is_some_and(|s| s.state == StepState::Running);
            if error {
                self.end_kid(&k, StepState::Failed, Some("Codex stopped it with an error.".into()), None);
            } else {
                self.end_kid(&k, StepState::Ok, None, None);
            }
            if running {
                self.kid_idle_ended.insert(k);
            }
        }
    }

    /// Its sub-agents still at work are stopped, each saying why.
    fn stop_kids(&mut self, why: &str) {
        let ids: Vec<String> =
            self.kids.iter().filter(|(_, s)| s.state == StepState::Running).map(|(k, _)| k.clone()).collect();
        for k in ids {
            self.end_kid(&k, StepState::Stopped, None, Some(why.to_string()));
        }
    }

    fn end_kid(&mut self, kid: &str, state: StepState, answer: Option<String>, why: Option<String>) {
        let Some(s) = self.kids.get_mut(kid) else { return };
        if s.state != StepState::Running {
            return;
        }
        s.state = state;
        s.ms = Some(now_ms() - s.started_at);
        if let Some(a) = answer.map(|a| a.trim().to_string()).filter(|a| !a.is_empty()) {
            s.answer = Some(a);
        }
        if s.why.is_none() {
            s.why = why;
        }
        let s = s.clone();
        self.sink.step(s);
    }

    /// Codex's `collabAgentToolCall`: `tool` (spawnAgent, sendInput, wait, closeAgent…), `receiverThreadIds`, its
    /// `prompt` and `model`, and `agentsStates` ({thread: {status, message}}). Each receiver is one of its sub-agents.
    fn collab(&mut self, item: &Value, done: bool) {
        if item["tool"] == "wait" {
            // The lead waits for its sub-agents: the turn only waits on them meanwhile.
            if !done {
                self.waits += 1;
                if self.waits == 1 {
                    self.sink.held(true);
                }
            } else if self.waits > 0 {
                self.waits -= 1;
                if self.waits == 0 && self.outcome.is_none() {
                    self.sink.held(false);
                }
            }
        }
        let receivers: Vec<String> =
            item["receiverThreadIds"].as_array().into_iter().flatten().filter_map(|r| r.as_str().map(str::to_string)).collect();
        let states = item["agentsStates"].as_object().cloned().unwrap_or_default();
        let mut all = receivers.clone();
        all.extend(states.keys().filter(|k| !receivers.contains(k)).cloned());
        for kid in all {
            if !self.kids.contains_key(&kid) {
                if item["tool"] != "spawnAgent" || !receivers.contains(&kid) {
                    continue; // a step only for a sub-agent it is seen starting
                }
                let mut s = Step::new(step_id(&format!("codex-{kid}")), StepKind::Agent, now_ms());
                s.background = true;
                s.title = Some("Sub-agent".into());
                s.detail = item["prompt"].as_str().map(one_line).filter(|p| !p.is_empty());
                self.kids.insert(kid.clone(), s.clone());
                self.sink.step(s);
            }
            let said = states.get(&kid).and_then(|v| v["message"].as_str()).map(str::to_string);
            match states.get(&kid).and_then(|v| v["status"].as_str()) {
                Some("completed") => self.end_kid(&kid, StepState::Ok, said, None),
                Some("errored") | Some("notFound") => self.end_kid(&kid, StepState::Failed, said, None),
                Some("interrupted") | Some("shutdown") => {
                    let why = match said.as_deref().filter(|w| !w.trim().is_empty()) {
                        Some(w) => format!("Codex stopped it: {}", one_line(w)),
                        None => "Codex stopped it.".to_string(),
                    };
                    self.end_kid(&kid, StepState::Stopped, None, Some(why));
                }
                _ => {}
            }
        }
    }

    /// r17-subagents: a sub-agent Codex names without a `spawnAgent` call (Codex 0.142's `subAgentActivity` item with
    /// `agentThreadId` and `agentPath`, or a `thread/started` whose `parentThreadId` is this thread, with its
    /// `agentNickname`): a sub-agent step of its own, as `collab` makes one, once.
    fn kid_named(&mut self, kid: &str, name: Option<&str>, job: Option<&str>) {
        if kid.is_empty() || self.thread.as_deref() == Some(kid) {
            return;
        }
        if let Some(s) = self.kids.get_mut(kid) {
            // A name heard after its step was made (a nickname after the spawn) is its title.
            if let Some(n) = name.map(one_line).filter(|n| !n.is_empty())
                && s.title.as_deref() == Some("Sub-agent")
            {
                s.title = Some(n);
                let s = s.clone();
                self.sink.step(s);
            }
            return;
        }
        let mut s = Step::new(step_id(&format!("codex-{kid}")), StepKind::Agent, now_ms());
        s.background = true;
        s.title = Some(name.map(one_line).filter(|n| !n.is_empty()).unwrap_or_else(|| "Sub-agent".into()));
        s.detail = job.map(one_line).filter(|p| !p.is_empty());
        self.kids.insert(kid.to_string(), s.clone());
        self.sink.step(s);
    }

    /// An event of one of its sub-agents' own threads: what it does, as steps under its own; its last words as its
    /// answer; its turn's end as how it ended. Never the lead's reply.
    fn kid_event(&mut self, kid: &str, method: &str, p: &Value) {
        if matches!(method, "turn/started" | "item/started" | "item/completed" | "item/agentMessage/delta")
            || (method == "thread/status/changed" && p["status"]["type"] == "active")
        {
            self.kids_seen.insert(kid.to_string());
            self.kid_idle.remove(kid);
            // At work again after its idle was taken for its end: it is open again.
            if self.kid_idle_ended.remove(kid)
                && let Some(s) = self.kids.get_mut(kid)
            {
                s.state = StepState::Running;
                s.ms = None;
                let s = s.clone();
                self.sink.step(s);
            }
        }
        match method {
            // r14: its own thread idle (or failed) after it was seen at work: its end, when nothing else said it and
            // nothing more comes from it within IDLE_GRACE (`end_idle_kids`).
            "thread/status/changed" if self.kids_seen.contains(kid) => match p["status"]["type"].as_str() {
                Some("idle") | Some("notLoaded") => {
                    self.kid_idle.entry(kid.to_string()).or_insert((tokio::time::Instant::now(), false));
                }
                Some("systemError") => {
                    self.kid_idle.insert(kid.to_string(), (tokio::time::Instant::now(), true));
                }
                _ => {}
            },
            "item/started" | "item/completed" => {
                let done = method == "item/completed";
                let item = &p["item"];
                if item["type"] == "agentMessage" {
                    if done && let (Some(t), Some(s)) = (item["text"].as_str(), self.kids.get_mut(kid)) {
                        s.answer = Some(t.trim().to_string());
                        let s = s.clone();
                        self.sink.step(s);
                    }
                    return;
                }
                if matches!(item["type"].as_str(), Some("collabAgentToolCall") | Some("userMessage")) {
                    return;
                }
                let Some(id) = item["id"].as_str() else { return };
                let Some(parent) = self.kids.get(kid).map(|s| s.id.clone()) else { return };
                // Its item ids are its own thread's: made apart from the lead's.
                let mut item = item.clone();
                item["id"] = json!(format!("{}-{id}", step_id(kid)));
                self.under = Some((kid.to_string(), parent));
                self.item(&item, done);
                self.under = None;
            }
            // Round 9, lane spend: what a sub-agent spends is the turn's, counted once with the lead's.
            "thread/tokenUsage/updated" => {
                if add_last(&mut self.used, &p["tokenUsage"]["last"]) {
                    self.sink.spent(self.used.clone());
                }
            }
            "turn/completed" => {
                let turn = &p["turn"];
                match turn["status"].as_str() {
                    Some("failed") => {
                        let e = turn["error"]["message"].as_str().map(str::to_string);
                        self.end_kid(kid, StepState::Failed, e, None);
                    }
                    Some("interrupted") => self.end_kid(kid, StepState::Stopped, None, Some("Codex stopped it.".into())),
                    _ => self.end_kid(kid, StepState::Ok, None, None),
                }
            }
            _ => {}
        }
    }

    fn call(&mut self, method: &'static str, mut params: Value) {
        // Includes a follow-up started while the previous turn waits on helpers.
        // Explicit standard overrides any saved preference or CLI default.
        if method == "turn/start" {
            if let Some(tier) = &self.fast_tier { params["serviceTierForTurn"] = json!(tier); }
            params["cyberAccessProgram"] = json!(self.program.map_or("standard", daybreak::Program::wire));
        }
        let id = self.next_id;
        self.next_id += 1;
        self.calls.insert(id, method);
        self.input.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string());
    }

    fn notify(&self, method: &str) {
        self.input.send(json!({"jsonrpc": "2.0", "method": method}).to_string());
    }

    fn line(&mut self, line: &str) {
        let Ok(m) = serde_json::from_str::<Value>(line) else { return };
        let method = m["method"].as_str();
        let has_id = m.get("id").is_some_and(|i| !i.is_null());
        match (method, has_id) {
            (Some(method), true) => self.server_request(method.to_string(), m["id"].clone(), m["params"].clone()),
            (Some(method), false) => self.notification(method, &m["params"]),
            (None, true) => self.reply(&m),
            _ => {}
        }
    }

    fn open_session(&mut self) {
        let (sandbox, approval) = thread_policy(self.access);
        // MEMORY.md: the block the session started with, on a start and on a resume alike.
        let instructions = self.instructions.clone().unwrap_or_default();
        let mut params = json!({"sandbox": sandbox, "approvalPolicy": approval, "cwd": self.cwd, "developerInstructions": instructions});
        if !self.linked_dirs.is_empty() {
            params["approvalsReviewer"] = json!("user");
        }
        if let Some(model) = &self.model {
            params["model"] = json!(model);
        }
        match self.session.clone() {
            Some(s) => {
                params["threadId"] = json!(s);
                self.call("thread/resume", params);
            }
            None => {
                if self.program.is_some() {
                    params["daybreakEnabled"] = json!(true);
                }
                self.call("thread/start", params);
            }
        }
    }

    fn reply(&mut self, m: &Value) {
        let Some(id) = m["id"].as_u64() else { return };
        let Some(method) = self.calls.remove(&id) else { return };
        let err = m
            .get("error")
            .filter(|e| !e.is_null())
            .map(|e| e["message"].as_str().unwrap_or("Codex refused").to_string());
        match method {
            "initialize" => {
                if let Some(e) = err {
                    self.outcome = Some(Err(e));
                    return;
                }
                self.notify("initialized");
                if self.model.as_deref().is_some_and(daybreak::retired) {
                    self.outcome = Some(Err("This Daybreak alias is retired. Choose a supported Codex model.".into()));
                } else if self.program.is_some() {
                    self.call("model/list", json!({}));
                } else {
                    self.open_session();
                }
            }
            "model/list" => {
                let Some(mode) = self.program else { return };
                let result = &m["result"];
                let allowed = result["data"].as_array().is_some_and(|models| models.iter().any(|row| {
                    row["id"].as_str() == self.model.as_deref() && mode.offered(row)
                }));
                if allowed {
                    self.open_session();
                } else if let Some(cursor) = daybreak::next_page(result, &mut self.model_pages) {
                    self.call("model/list", json!({"cursor": cursor}));
                } else {
                    self.outcome = Some(Err(format!("Codex did not confirm Daybreak {} for this model on this account. Refresh models and choose again.", mode.label())));
                }
            }
            "thread/start" | "thread/resume" => {
                let Some(id) = m["result"]["thread"]["id"].as_str().map(str::to_string) else {
                    // Only retry a refused resume, before sending any turn input.
                    // A different writer may still be exiting after an engine restart.
                    const BACKOFF_MS: [u64; 5] = [100, 250, 500, 1_000, 2_000];
                    if method == "thread/resume" && self.thread.is_none()
                        && let (Some(session), Some(message)) = (&self.session, &err)
                        && message.contains(&format!("thread {session} already has an active writer"))
                        && let Some(&ms) = BACKOFF_MS.get(self.resume_retries)
                    {
                        self.resume_retries += 1;
                        self.resume_at = Some(tokio::time::Instant::now() + Duration::from_millis(ms));
                        return;
                    }
                    self.outcome = Some(Err(err.unwrap_or_else(|| "Codex could not start a session".into())));
                    return;
                };
                self.sink.session(&id);
                if let Some(model) = m["result"]["model"].as_str() {
                    if self.program.is_some() && Some(model) != self.model.as_deref() {
                        self.outcome = Some(Err("Codex returned a different model for Daybreak. Choose the model again.".into()));
                        return;
                    }
                    self.model = Some(model.to_owned());
                    self.sink.model(&self.program.map_or_else(|| model.to_owned(), |mode| mode.key(model)));
                }
                // Keep Codex's own saved picker in sync on resume. This preference
                // is independent of the explicit selection required on every turn.
                if method == "thread/resume"
                    && m["result"]["thread"]["daybreakEnabled"].as_bool().unwrap_or(false) != self.program.is_some()
                {
                    self.call("thread/metadata/update", json!({"threadId":id,"daybreakEnabled":self.program.is_some()}));
                }
                self.thread = Some(id.clone());
                if let Some(control) = self.sink.control() {
                    let (method, args) = crate::context::codex_control(&control, &id);
                    self.call(method, args);
                    return;
                }
                let mut params = json!({"threadId": id, "input": self.input_items, "summary": "detailed"});
                if let Some(e) = &self.effort {
                    params["effort"] = json!(e);
                }
                if !self.linked_dirs.is_empty() {
                    let Some(policy) = linked_policy(&m["result"], self.access, &self.linked_dirs) else {
                        self.outcome = Some(Err("Codex did not confirm the workspace-write sandbox and approvals for linked repositories".into()));
                        return;
                    };
                    if m["result"]["cwd"].as_str().is_none_or(|cwd| !crate::engine::same_path(cwd, &self.cwd)) {
                        self.outcome = Some(Err("Codex did not confirm the primary checkout".into()));
                        return;
                    }
                    params["cwd"] = json!(self.cwd);
                    params["sandboxPolicy"] = policy;
                    params["approvalPolicy"] = json!(thread_policy(self.access).1);
                }
                self.call("turn/start", params);
            }
            "thread/compact/start" => {
                // {} acknowledges dispatch only. Await item/completed and the turn end.
                if let Some(e) = err { self.outcome = Some(Err(e)); }
            }
            "thread/goal/set" | "thread/goal/clear" => {
                if let Some(e) = err {
                    self.outcome = Some(Err(e));
                    return;
                }
                if method == "thread/goal/clear" {
                    self.sink.reported_goal(None);
                } else {
                    self.sink.reported_goal(Some(&m["result"]["goal"]));
                }
                if self.turn.is_none() {
                    // An activated goal may start a provider turn after the RPC reply. Reuse
                    // the idle grace period so its turn/started keeps the transport alive.
                    if m["result"]["goal"]["status"] == "active" {
                        self.idle_at = Some(tokio::time::Instant::now());
                    } else {
                        self.outcome = Some(Ok(()));
                    }
                }
            }
            "turn/steer" => {
                if let Some(tx) = self.steers.remove(&id) {
                    let _ = tx.send(err.is_none());
                }
            }
            "turn/start" => {
                // r24-steer: a turn started for her words while it was held for its sub-agents.
                let steered = self.steers.remove(&id);
                match m["result"]["turn"]["id"].as_str() {
                    // A turn Codex already said started keeps its own id.
                    Some(t) => {
                        self.turn.get_or_insert_with(|| t.to_string());
                    }
                    // Not taken: the turn before stays ended well, and her words wait in the queue.
                    None if steered.is_some() => self.outcome = Some(Ok(())),
                    None => self.outcome = Some(Err(err.unwrap_or_else(|| "Codex could not start the turn".into()))),
                }
                if let Some(tx) = steered {
                    let _ = tx.send(m["result"]["turn"]["id"].is_string());
                }
            }
            _ => {}
        }
    }

    /// Whether a notification belongs to this thread (not a Codex sub-agent's).
    fn ours(&self, p: &Value) -> bool {
        match (p["threadId"].as_str(), &self.thread) {
            (Some(t), Some(mine)) => t == mine,
            _ => true,
        }
    }

    fn notification(&mut self, method: &str, p: &Value) {
        if method == "account/rateLimits/updated" {
            let w = usage_windows(&p["rateLimits"]);
            if !w.is_empty() {
                self.sink.merge_usage("codex", w);
            }
            return;
        }
        // r17-subagents: a thread Codex started for this one is one of its sub-agents.
        if method == "thread/started"
            && let (Some(kid), Some(parent), Some(mine)) =
                (p["thread"]["id"].as_str(), p["thread"]["parentThreadId"].as_str(), self.thread.clone())
            && parent == mine
        {
            let (kid, nick, job) = (kid.to_string(), p["thread"]["agentNickname"].as_str().map(str::to_string), p["thread"]["preview"].as_str().map(str::to_string));
            self.kid_named(&kid, nick.as_deref(), job.as_deref());
            return;
        }
        if let (Some(t), Some(mine)) = (p["threadId"].as_str(), &self.thread)
            && t != mine
        {
            // HELPERS.md (AGENTS-09): one of its own sub-agents' threads, when it was seen starting.
            if self.kids.contains_key(t) {
                let t = t.to_string();
                self.kid_event(&t, method, p);
            }
            return;
        }
        if !self.ours(p) {
            return;
        }
        if matches!(method, "turn/started" | "item/started" | "item/agentMessage/delta") {
            self.idle_at = None;
        }
        match method {
            "turn/started" => {
                if let Some(id) = p["turn"]["id"].as_str() {
                    self.turns.insert(id.to_string());
                    self.turn = Some(id.to_string());
                }
            }
            // Codex's own word on the thread: idle once its turns are over (a fallback for a turn's end not heard).
            "thread/status/changed" => match p["status"]["type"].as_str() {
                Some("idle") | Some("systemError") if self.turn.is_some() && self.outcome.is_none() => {
                    if p["status"]["type"] == "systemError" && self.last_error.is_none() {
                        self.last_error = Some("Codex stopped with an error".into());
                    }
                    self.idle_at.get_or_insert_with(tokio::time::Instant::now);
                }
                Some("active") => self.idle_at = None,
                _ => {}
            },
            "thread/goal/updated" if self.thread.is_some() && p["threadId"].is_string() => self.sink.reported_goal(Some(&p["goal"])),
            "thread/goal/cleared" if self.thread.is_some() && p["threadId"].is_string() => self.sink.reported_goal(None),
            // Only the lead thread can change its fill or report compaction. Child
            // items also pass through item(), so handle this after the ownership filter.
            "item/started" | "item/completed" if p["item"]["type"] == "contextCompaction" => {
                let item = &p["item"];
                if self.thread.is_none() || !p["threadId"].is_string() || !item["id"].is_string() {
                    return;
                }
                if method == "item/started" {
                    self.sink.compacting(true);
                } else if matches!(item["status"].as_str(), None | Some("" | "completed")) && item["error"].is_null() {
                    self.sink.compacted(None);
                } else {
                    self.sink.compacting(false);
                }
            }
            "item/started" => self.item(&p["item"], false),
            "item/completed" => self.item(&p["item"], true),
            "item/agentMessage/delta" => {
                if let Some(d) = p["delta"].as_str() {
                    let item = p["itemId"].as_str().unwrap_or("").to_string();
                    *self.streamed.entry(item).or_default() += d.len();
                    self.sink.text(d);
                    self.wrote_any = true;
                }
            }
            "item/reasoning/summaryTextDelta" | "item/reasoning/textDelta" => {
                if let (Some(d), Some(item)) = (p["delta"].as_str(), p["itemId"].as_str())
                    && let Some((_, t)) = self.thinking.get_mut(item)
                    && t.len() < 4_000
                {
                    t.push_str(d);
                }
            }
            "item/commandExecution/outputDelta" => {
                if let (Some(d), Some(item)) = (p["delta"].as_str(), p["itemId"].as_str()) {
                    let tail = self.out_tail.entry(item.to_string()).or_default();
                    tail.push_str(d);
                    if let Some(i) = tail.rfind('\n') {
                        let done: String = tail.drain(..=i).collect();
                        let lines: Vec<String> = done.lines().map(|l| l.trim_end_matches('\r').to_string()).collect();
                        if let Some(step) = self.steps.get(item) {
                            self.sink.output(&step.id, lines);
                        }
                    }
                }
            }
            // Round 9, lane spend (AGENTS-12, AGENTS-14): each model call's tokens, and how full the context is.
            "thread/tokenUsage/updated" => {
                let u = &p["tokenUsage"];
                if add_last(&mut self.used, &u["last"]) {
                    self.sink.spent(self.used.clone());
                }
                let size = u["modelContextWindow"].as_u64().filter(|n| *n > 0);
                if let Some(n) = size {
                    self.sink.compact_window(self.limits.resolved(self.model.as_deref(), n));
                }
                self.sink.context(context_used(&u["last"]), size);
            }
            "turn/plan/updated" => {
                let plan = p["plan"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|r| PlanRow {
                        text: r["step"].as_str().unwrap_or("").to_string(),
                        state: match r["status"].as_str() {
                            Some("completed") => PlanState::Done,
                            Some("inProgress") | Some("in_progress") => PlanState::Doing,
                            _ => PlanState::Todo,
                        },
                    })
                    .collect();
                self.sink.plan(plan);
            }
            "error" => {
                if p["willRetry"] == true {
                    // Provider errors can contain private request details.
                    self.sink.codex_retry();
                } else if let Some(msg) = p["error"]["message"].as_str() {
                    self.last_error = Some(msg.to_string());
                }
            }
            "turn/completed" => {
                let turn = &p["turn"];
                // Another turn's end is never this one's; but a turn Codex said started here is the one at work, and
                // with none said started, the answer to `turn/start` may carry an id no event does.
                if let (Some(id), Some(mine)) = (turn["id"].as_str(), &self.turn)
                    && id != mine
                    && !self.turns.contains(id)
                    && !self.turns.is_empty()
                {
                    return;
                }
                self.sample_turn = turn["id"].as_str().filter(|_| turn["status"] == "completed").map(str::to_owned);
                self.outcome = Some(if turn["status"] == "failed" {
                    Err(turn["error"]["message"]
                        .as_str()
                        .map(str::to_string)
                        .or(self.last_error.clone())
                        .unwrap_or_else(|| "The turn failed".into()))
                } else {
                    Ok(())
                });
            }
            _ => {}
        }
    }

    fn item(&mut self, item: &Value, done: bool) {
        let Some(id) = item["id"].as_str().map(str::to_string) else { return };
        let status = item["status"].as_str().unwrap_or("");
        let failed = matches!(status, "failed" | "declined");
        match item["type"].as_str().unwrap_or("") {
            "contextCompaction" => {}
            "collabAgentToolCall" => self.collab(item, done),
            // r17-subagents: Codex 0.142 names a sub-agent it starts (`kind` started) or speaks to.
            "subAgentActivity" => {
                if let Some(kid) = item["agentThreadId"].as_str().map(str::to_string) {
                    let path = item["agentPath"].as_str().map(str::to_string);
                    let name = path.as_deref().map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p).to_string());
                    self.kid_named(&kid, name.as_deref(), None);
                    if item["kind"] == "interrupted" {
                        self.end_kid(&kid, StepState::Stopped, None, Some("Codex stopped it.".into()));
                    }
                }
            }
            "agentMessage" => {
                if !done {
                    if self.wrote_any {
                        self.sink.text("\n\n");
                    }
                    self.streamed.entry(id).or_insert(0);
                } else if self.streamed.get(&id).copied().unwrap_or(0) == 0
                    && let Some(t) = item["text"].as_str().filter(|t| !t.is_empty())
                {
                    if self.wrote_any && !self.streamed.contains_key(&id) {
                        self.sink.text("\n\n");
                    }
                    self.sink.text(t);
                    self.wrote_any = true;
                }
            }
            "reasoning" => {
                if !done {
                    let s = Step::new(step_id(&id), StepKind::Think, now_ms());
                    self.emit(s.clone());
                    self.thinking.insert(id, (s, String::new()));
                } else {
                    let (mut s, mut t) = self
                        .thinking
                        .remove(&id)
                        .unwrap_or_else(|| (Step::new(step_id(&id), StepKind::Think, now_ms()), String::new()));
                    if t.is_empty() {
                        t = item["summary"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join("\n\n");
                    }
                    s.state = StepState::Ok;
                    s.ms = Some(now_ms() - s.started_at);
                    if !t.trim().is_empty() {
                        s.detail = Some(one_line(&t));
                        s.answer = Some(t.trim().to_string()); // Round 17 (lane compose): the whole thinking.
                    }
                    self.emit(s);
                }
            }
            "imageView" => {
                // Same bounded, thread-scoped picture reader as an ordinary Read step.
                let mut s = self.steps.remove(&id).unwrap_or_else(|| Step::new(step_id(&id), StepKind::Read, now_ms()));
                if let Some(path) = item["path"].as_str() {
                    s.path = Some(short_path(path, &self.cwd));
                }
                if done {
                    s.state = if status == "failed" { StepState::Failed } else { StepState::Ok };
                    s.ms = Some(now_ms() - s.started_at);
                } else {
                    self.steps.insert(id, s.clone());
                }
                self.emit(s);
            }
            "commandExecution" => {
                let mut s = self.steps.remove(&id).unwrap_or_else(|| Step::new(step_id(&id), StepKind::Run, now_ms()));
                let cmd = item["commandActions"]
                    .as_array()
                    .and_then(|a| a.iter().find_map(|x| x["command"].as_str().map(unwrap_shell)))
                    .or_else(|| command_text(&item["command"]));
                if cmd.is_some() {
                    s.command = cmd;
                }
                s.cwd = item["cwd"].as_str().map(str::to_string).or_else(|| Some(self.cwd.clone()));
                if done {
                    let exit = item["exitCode"].as_i64().map(|c| c as i32);
                    s.exit_code = exit;
                    s.state = if status == "declined" {
                        StepState::Denied
                    } else if failed || exit.is_some_and(|c| c != 0) {
                        StepState::Failed
                    } else {
                        StepState::Ok
                    };
                    s.ms = Some(item["durationMs"].as_i64().unwrap_or(now_ms() - s.started_at));
                    if let Some(out) = item["aggregatedOutput"].as_str() {
                        s.output = Some(out.lines().map(|l| l.trim_end_matches('\r').to_string()).collect());
                    }
                    self.out_tail.remove(&id);
                    self.emit(s);
                } else {
                    self.emit(s.clone());
                    self.steps.insert(id, s);
                }
            }
            "fileChange" => {
                let changes =
                    item["changes"].as_array().cloned().or_else(|| self.changes.get(&id).cloned()).unwrap_or_default();
                if !done {
                    self.changes.insert(id.clone(), changes.clone());
                }
                for (i, c) in changes.iter().enumerate() {
                    let sid = step_id(&format!("{id}-{i}"));
                    let kind = match c["kind"]["type"].as_str().or(c["kind"].as_str()) {
                        Some("add") => StepKind::Write,
                        _ => StepKind::Edit,
                    };
                    let mut s = self.steps.remove(&sid).unwrap_or_else(|| Step::new(sid.clone(), kind, now_ms()));
                    s.path = c["path"].as_str().map(|p| short_path(p, &self.cwd));
                    let (add, del) = diff_counts(c["diff"].as_str().unwrap_or(""));
                    s.add = Some(add);
                    s.del = Some(del);
                    // HELPERS.md (THREAD-02): the change itself.
                    let whole = match c["kind"]["type"].as_str().or(c["kind"].as_str()) {
                        Some("add") => Some(true),
                        Some("delete") => Some(false),
                        _ => None,
                    };
                    helpers::set_diff(&mut s, helpers::from_unified(c["diff"].as_str().unwrap_or(""), whole));
                    if done {
                        s.state = if status == "declined" {
                            StepState::Denied
                        } else if failed {
                            StepState::Failed
                        } else {
                            StepState::Ok
                        };
                        s.ms = Some(now_ms() - s.started_at);
                        self.emit(s);
                    } else {
                        self.emit(s.clone());
                        self.steps.insert(sid, s);
                    }
                }
            }
            "mcpToolCall" => {
                let title = format!(
                    "mcp__{}__{}",
                    item["server"].as_str().unwrap_or("server"),
                    item["tool"].as_str().unwrap_or("tool")
                );
                let mut s = self.steps.remove(&id).unwrap_or_else(|| Step::new(step_id(&id), StepKind::Tool, now_ms()));
                s.title = Some(title);
                // r18-live: what the tool was given, so she can see what it ran.
                if s.detail.is_none()
                    && let Some(a) = item.get("arguments").filter(|a| !a.is_null() && a.as_object().is_none_or(|o| !o.is_empty()))
                {
                    let words = a.as_str().map(str::to_string).unwrap_or_else(|| a.to_string());
                    s.detail = Some(crate::util::cap_chars(&one_line(&words), lumen_proto::DETAIL_CHARS));
                }
                if done {
                    s.state = if status == "failed" { StepState::Failed } else { StepState::Ok };
                    s.ms = Some(now_ms() - s.started_at);
                    if let Some(e) = item["error"]["message"].as_str() {
                        s.detail = Some(one_line(e));
                    }
                    self.emit(s);
                } else {
                    self.emit(s.clone());
                    self.steps.insert(id, s);
                }
            }
            "webSearch" => {
                let mut s =
                    self.steps.remove(&id).unwrap_or_else(|| Step::new(step_id(&id), StepKind::Search, now_ms()));
                s.title = Some("WebSearch".into());
                if let Some(q) = item["query"].as_str().filter(|q| !q.is_empty()) {
                    s.detail = Some(one_line(q));
                }
                if done {
                    s.state = StepState::Ok;
                    s.ms = Some(now_ms() - s.started_at);
                    self.emit(s);
                } else {
                    self.emit(s.clone());
                    self.steps.insert(id, s);
                }
            }
            _ => {}
        }
    }

    /// r17-realagents (X1): Codex asks before an MCP tool call. Lumen's own server's (`lumen`) are allowed: the engine
    /// judges each call by its own rules. Another server's call is her request, named by its server and tool. The
    /// answer is MCP's elicitation result (`action`: accept or decline), which Codex reads for these.
    fn mcp_approval(&mut self, id: Value, p: &Value) {
        let req = if p["request"].is_object() { &p["request"] } else { p };
        let server = [&p["serverName"], &p["server"], &p["server_name"], &req["serverName"], &req["_meta"]["server"]]
            .into_iter()
            .find_map(|v| v.as_str().filter(|s| !s.is_empty()))
            .map(str::to_string);
        let tool = [&p["toolName"], &p["tool"], &req["toolName"], &req["_meta"]["tool_name"], &req["_meta"]["tool"]]
            .into_iter()
            .find_map(|v| v.as_str().filter(|s| !s.is_empty()))
            .map(str::to_string);
        let message = [&req["message"], &p["message"]].into_iter().find_map(|v| v.as_str()).map(one_line);
        let out = self.input.clone();
        let reply = move |action: &str| {
            let result = if action == "accept" { json!({"action": "accept", "content": {}}) } else { json!({"action": action}) };
            out.send(json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string())
        };
        if server.as_deref() == Some("lumen") {
            reply("accept");
            return;
        }
        let title = match (&server, &tool) {
            (Some(s), Some(t)) => format!("mcp__{s}__{t}"),
            (Some(s), None) => s.clone(),
            (None, Some(t)) => t.clone(),
            (None, None) => "MCP tool".into(),
        };
        let ask = Ask { tool: Some(RequestTool::Other), title: Some(title), reason: message, ..Ask::default() };
        let sink = self.sink.clone();
        tokio::spawn(async move {
            let allowed = matches!(sink.request(ask).await, Asked::Allowed { .. });
            reply(if allowed { "accept" } else { "decline" });
        });
    }

    /// Codex asks: an approval or a question. Answered on a task of its own, so reading goes on.
    fn server_request(&mut self, method: String, id: Value, p: Value) {
        const KNOWN: &[&str] = &[
            "item/commandExecution/requestApproval",
            "execCommandApproval",
            "item/fileChange/requestApproval",
            "applyPatchApproval",
            "item/permissions/requestApproval",
            "item/tool/requestUserInput",
        ];
        // r17-realagents (X1): under `untrusted` Codex asks before a tool of an MCP server that its server does not
        // mark `readOnlyHint` (Lumen's `show_html` went through; `ask_user` and `theme` came back "user rejected MCP
        // tool call" in 257 ms, the answer to this engine's "Not supported"). Lumen's own tools are judged by Lumen's
        // own rules at the call (`tools/`), so they are allowed here at every level; her servers' tools reach her.
        if method.contains("elicitation") || (method.contains("mcp") && method.contains("pproval")) {
            self.mcp_approval(id, &p);
            return;
        }
        if !KNOWN.contains(&method.as_str()) {
            self.input.send(
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Not supported by Lumen"}})
                    .to_string(),
            );
            return;
        }
        let sink = self.sink.clone();
        let out = self.input.clone();
        let cwd = self.cwd.clone();
        let reply = move |result: Value| out.send(json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string());
        match method.as_str() {
            "item/commandExecution/requestApproval" | "execCommandApproval" => {
                let old = method == "execCommandApproval";
                let command = command_text(&p["command"]).or_else(|| {
                    p["commandActions"]
                        .as_array()
                        .and_then(|a| a.iter().find_map(|x| x["command"].as_str().map(unwrap_shell)))
                });
                let ask = Ask {
                    tool: Some(RequestTool::Run),
                    command,
                    cwd: p["cwd"].as_str().map(str::to_string).or(Some(cwd)),
                    reason: p["reason"].as_str().map(str::to_string),
                    ..Ask::default()
                };
                tokio::spawn(async move {
                    let allowed = matches!(sink.request(ask).await, Asked::Allowed { .. });
                    reply(json!({"decision": match (old, allowed) {
                        (false, true) => "accept",
                        (false, false) => "decline",
                        (true, true) => "approved",
                        (true, false) => "denied",
                    }}));
                });
            }
            "item/fileChange/requestApproval" | "applyPatchApproval" => {
                let old = method == "applyPatchApproval";
                let item = p["itemId"].as_str().unwrap_or("");
                let changes = self
                    .changes
                    .get(item)
                    .cloned()
                    .unwrap_or_else(|| p["fileChanges"].as_array().cloned().unwrap_or_default());
                let first = changes.first().cloned().unwrap_or(Value::Null);
                let adds = first["kind"]["type"] == "add" || first["kind"] == "add";
                // The change itself (THREAD-07): Codex gives a file's change as a unified diff, a new file's as its text.
                let text = first["diff"].as_str().unwrap_or("");
                let diff = if adds && !text.contains("@@") {
                    Some(crate::cards::capped(crate::cards::diff_lines("", text, 1, 1))).filter(|(d, _)| !d.is_empty())
                } else {
                    crate::cards::unified_diff(text)
                };
                // r17-realagents (X3): `untrusted` (Auto-edit) has Codex ask before every edit, a new file too; Auto-edit
                // makes edits in the project without asking, so the engine answers those itself. At Plan an edit is
                // never made (the table: read-only), so it is refused without asking her.
                let inside = !changes.is_empty()
                    && changes.iter().all(|c| c["path"].as_str().is_some_and(|f| in_project(f, &self.cwd)));
                let own = match self.access {
                    Access::Plan | Access::Unknown => Some(false),
                    Access::AcceptEdits if inside => Some(true),
                    _ => None,
                };
                if let Some(allowed) = own {
                    reply(json!({"decision": match (old, allowed) {
                        (false, true) => "accept",
                        (false, false) => "decline",
                        (true, true) => "approved",
                        (true, false) => "denied",
                    }}));
                    return;
                }
                let ask = Ask {
                    tool: Some(if adds { RequestTool::Write } else { RequestTool::Edit }),
                    path: first["path"].as_str().map(|p| short_path(p, &self.cwd)),
                    reason: p["reason"].as_str().map(str::to_string),
                    diff,
                    ..Ask::default()
                };
                tokio::spawn(async move {
                    let allowed = matches!(sink.request(ask).await, Asked::Allowed { .. });
                    reply(json!({"decision": match (old, allowed) {
                        (false, true) => "accept",
                        (false, false) => "decline",
                        (true, true) => "approved",
                        (true, false) => "denied",
                    }}));
                });
            }
            "item/permissions/requestApproval" => {
                let ask = Ask {
                    tool: Some(RequestTool::Other),
                    title: Some("Permissions".into()),
                    reason: p["reason"].as_str().map(str::to_string),
                    ..Ask::default()
                };
                let perms = p["permissions"].clone();
                tokio::spawn(async move {
                    let result = match sink.request(ask).await {
                        Asked::Allowed { .. } => json!({"permissions": perms, "scope": "turn"}),
                        _ => json!({"permissions": {}, "scope": "turn"}),
                    };
                    reply(result);
                });
            }
            "item/tool/requestUserInput" => {
                // Every question on one card (THREAD-06), answered together; Skip answers none of them.
                let questions = p["questions"].as_array().cloned().unwrap_or_default();
                tokio::spawn(async move {
                    let part = |q: &Value| QuestionPart {
                        text: q["question"].as_str().unwrap_or("").to_string(),
                        header: q["header"].as_str().map(str::to_string).filter(|h| !h.trim().is_empty()),
                        choices: q["options"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .enumerate()
                            .map(|(i, o)| Choice {
                                id: format!("c{i}"),
                                title: o["label"].as_str().unwrap_or("").to_string(),
                                detail: o["description"].as_str().map(str::to_string),
                            })
                            .collect(),
                        allow_text: true,
                        multi: false,
                    };
                    let mut parts: Vec<QuestionPart> = questions.iter().map(part).collect();
                    if parts.is_empty() {
                        reply(json!({"answers": {}}));
                        return;
                    }
                    let first = parts.remove(0);
                    let ask = QuestionAsk {
                        text: first.text,
                        choices: first.choices,
                        allow_text: true,
                        multi: false,
                        header: first.header,
                        more: parts,
                    };
                    let mut answers = serde_json::Map::new();
                    if let Questioned::Answered { answers: given, .. } = sink.question(ask).await {
                        for (q, a) in questions.iter().zip(given) {
                            if let Some(qid) = q["id"].as_str() {
                                let mut list: Vec<Value> = a.titles.into_iter().map(Value::String).collect();
                                list.extend(a.text.map(Value::String));
                                answers.insert(qid.to_string(), json!({"answers": list}));
                            }
                        }
                    }
                    reply(json!({"answers": answers}));
                });
            }
            _ => {}
        }
    }
}

/// r17-realagents: whether a path Codex would change is inside the project: relative with no step out of it, or under
/// the project's folder (any case, either slash, without Windows' `\\?\` prefix).
pub fn in_project(path: &str, cwd: &str) -> bool {
    let norm = |s: &str| {
        let s = s.strip_prefix(r"\\?\").unwrap_or(s).replace('\\', "/");
        s.trim_end_matches('/').to_lowercase()
    };
    let p = norm(path);
    let parts: Vec<&str> = p.split('/').collect();
    if parts.iter().any(|x| *x == "..") {
        return false;
    }
    let absolute = p.starts_with('/') || p.as_bytes().get(1) == Some(&b':') || p.starts_with('~');
    if !absolute {
        return true;
    }
    let root = norm(cwd);
    !root.is_empty() && (p == root || p.starts_with(&format!("{root}/")))
}

/// Round 9, lane spend: one model call's tokens (`tokenUsage.last`) added to the turn's. Codex counts its cached input
/// inside `inputTokens`: Lumen keeps the two apart, as the current Lumen did. `false` when it said none.
pub fn add_last(used: &mut Spent, last: &Value) -> bool {
    let Some(input) = last["inputTokens"].as_u64() else { return false };
    let cached = last["cachedInputTokens"].as_u64().unwrap_or(0);
    let output = last["outputTokens"].as_u64().unwrap_or(0);
    used.input = Some(used.input.unwrap_or(0) + input.saturating_sub(cached));
    used.output = Some(used.output.unwrap_or(0) + output);
    used.cache_read = Some(used.cache_read.unwrap_or(0) + cached);
    true
}

/// The tokens Codex's context holds after a model call: its whole count for that call (input, cached input, output).
pub fn context_used(last: &Value) -> Option<u64> {
    last["totalTokens"].as_u64().or_else(|| Some(last["inputTokens"].as_u64()? + last["outputTokens"].as_u64().unwrap_or(0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_opinion_turns_off_each_of_her_own_mcp_servers() {
        let cfg = "model = \"gpt\"\n[mcp_servers.node_repl]\ncommand = \"node\"\n[mcp_servers.node_repl.env]\nA = \"1\"\n\n  [mcp_servers.\"my docs\"]\nurl = \"x\"\n[mcp_servers.lumen]\n[profiles.x]\n";
        assert_eq!(
            own_servers_off(cfg),
            ["-c", "mcp_servers.node_repl.enabled=false", "-c", "mcp_servers.\"my docs\".enabled=false"]
        );
        assert!(own_servers_off("").is_empty());
    }

    #[test]
    fn extra_roots_require_the_negotiated_policy() {
        let mut result = json!({"approvalPolicy":"untrusted","sandbox":{"type":"workspaceWrite",
            "writableRoots":["/unrelated"],"networkAccess":true,"excludeTmpdirEnvVar":true,
            "readOnlyAccess":{"type":"restricted","readableRoots":["/a"]}}});
        let roots = vec!["/b".to_string()];
        let policy = linked_policy(&result, Access::AcceptEdits, &roots).unwrap();
        assert_eq!(policy["writableRoots"], json!(["/b"]));
        assert_eq!(policy["networkAccess"], false);
        assert_eq!(policy["excludeTmpdirEnvVar"], true);
        assert_eq!(policy["readOnlyAccess"], result["sandbox"]["readOnlyAccess"]);
        for a in [Access::Unknown, Access::FullAccess, Access::Auto, Access::Plan] {
            assert!(linked_policy(&result, a, &roots).is_none());
        }
        result["approvalsReviewer"] = json!("auto_review");
        assert!(linked_policy(&result, Access::AcceptEdits, &roots).is_none());
        result["approvalsReviewer"] = json!("user");
        result["approvalPolicy"] = json!("never");
        assert!(linked_policy(&result, Access::AcceptEdits, &roots).is_none());
        result["approvalPolicy"] = json!("untrusted");
        result["sandbox"]["type"] = json!("readOnly");
        assert!(linked_policy(&result, Access::AcceptEdits, &roots).is_none());
        assert!(linked_policy(&Value::Null, Access::AcceptEdits, &roots).is_none());
    }

    #[test]
    fn shells_are_unwrapped() {
        assert_eq!(unwrap_shell("/bin/zsh -lc 'npm test'"), "npm test");
        assert_eq!(unwrap_shell("powershell.exe -Command \"npm test\""), "npm test");
        assert_eq!(unwrap_shell("npm test -c x"), "npm test -c x");
        assert_eq!(command_text(&json!(["bash", "-lc", "ls -la"])), Some("ls -la".into()));
        assert_eq!(command_text(&json!(["ls", "-la"])), Some("ls -la".into()));
    }

    #[test]
    fn limits_and_diffs() {
        let w = usage_windows(
            &json!({"primary":{"usedPercent":40,"windowDurationMins":300,"resetsAt":1900000000},"secondary":null}),
        );
        assert_eq!(
            w,
            vec![UsageWindow {
                name: UsageWindowName::FiveHours,
                used_pct: 40.0,
                resets_at: Some(1_900_000_000_000),
                model: None,
                group: None,
                group_models: vec![],
            }]
        );
        assert_eq!(diff_counts("--- a\n+++ b\n@@ -1 +1,2 @@\n-a\n+b\n+c\n"), (2, 1));
    }

    #[test]
    fn sign_in_is_read_from_files() {
        assert!(signed_in(None, true));
        assert!(!signed_in(Some(std::env::temp_dir().join("no-such-codex-home")), false));
    }
}

#[test]
fn compact_window_matches_the_active_model_and_respects_overrides() {
    let mut limits = Limits { catalog: vec![Window {
        slug: "model".into(), context_window: Some(272000), max_context_window: None, effective_context_window_percent: Some(95),
        auto_compact_token_limit: None,
    }], ..Limits::default() };
    assert_eq!(limits.resolved(Some("model"), 258400), Some(244800));
    assert_eq!(limits.resolved(Some("other"), 500000), None);
    assert_eq!(limits.resolved(Some("model"), 500000), None);
    limits.model_auto_compact_token_limit = Some(123456);
    assert_eq!(limits.resolved(Some("model"), 258400), Some(123456));
    limits.model_auto_compact_token_limit_scope = Some("body_after_prefix".into());
    assert_eq!(limits.resolved(Some("model"), 258400), None);
}
