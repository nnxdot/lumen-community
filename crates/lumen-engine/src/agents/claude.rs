//! Claude Code, driven as Lumen drives it (`Server/lumen-server.py`, `ClaudeRun` and
//! `ClaudeParser`): one `claude -p` process per message, stream-json both ways, permission
//! requests answered on its standard input (`--permission-prompt-tool stdio`), the session
//! continued with `--resume`. What each access level passes is `Server/testdata/access-levels.json`.

use std::{
    collections::{HashMap, HashSet},
    path::Path,
    time::Duration,
};

use lumen_proto::*;
use serde_json::{Value, json};

use super::{
    AgentDriver, Ask, Asked, BoxFuture, QuestionAsk, Questioned, RunCtx, RunOutcome, RunSink,
    child::{AgentChild, Input},
    describe, one_line,
};
use crate::{helpers, proc::Search, util::now_ms};

pub struct Claude;

/// Claude Code's `--permission-mode` (and `set_permission_mode`) for each level. A level this engine does not know
/// is never run ([`super::refuse_unknown`]); were it reached, it would be the narrowest, never Full access.
pub fn permission_mode(access: Access) -> &'static str {
    match access {
        Access::Plan | Access::Unknown => "plan",
        Access::AcceptEdits => "acceptEdits",
        Access::Auto => "auto",
        Access::FullAccess => "bypassPermissions",
    }
}

/// AGENTS-11: the control request that moves a running Claude Code to another level.
pub fn set_permission_mode(request_id: &str, access: Access) -> Value {
    json!({"type": "control_request", "request_id": request_id, "request": {"subtype": "set_permission_mode", "mode": permission_mode(access)}})
}

/// Below Full access Claude Code's own Read and Edit are denied the engine's secret files (its
/// token and database), as Lumen does for its state folder. Not on Windows, as in Lumen.
fn deny_rules(access: Access, home: &Path) -> Option<Value> {
    if access == Access::FullAccess || cfg!(windows) {
        return None;
    }
    let home = std::fs::canonicalize(home).unwrap_or_else(|_| home.to_path_buf());
    let home = home.to_string_lossy();
    let mut rules = Vec::new();
    for tool in ["Read", "Edit"] {
        for pattern in ["engine.json", "engine.json.*", "lumen-next.db", "lumen-next.db-*"] {
            rules.push(Value::String(format!("{tool}(/{home}/{pattern})")));
        }
    }
    Some(json!({ "deny": rules }))
}

/// The `--settings` JSON: no attribution in commits and pull requests, and the deny rules.
pub fn settings(access: Access, home: &Path) -> String {
    turn_settings(access, home, None)
}

fn turn_settings(access: Access, home: &Path, tier: Option<&str>) -> String {
    let mut s = json!({ "attribution": { "commit": "", "pr": "" }, "includeCoAuthoredBy": false });
    if let Some(tier) = tier { s["fastMode"] = json!(tier == "fast"); }
    if let Some(p) = deny_rules(access, home) {
        s["permissions"] = p;
    }
    s.to_string()
}

/// The file the session's memory block is written to (MEMORY.md), beside the settings.
pub fn system_path(ctx: &RunCtx) -> std::path::PathBuf {
    ctx.home.join("runs").join(format!("{}-claude-system.md", ctx.thread_id))
}

/// The whole command line for a run.
pub fn args(ctx: &RunCtx, settings_path: &str) -> Vec<String> {
    let mut a: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--permission-prompt-tool",
        "stdio",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if let Some(m) = &ctx.model {
        a.extend(["--model".into(), m.clone()]);
    }
    a.extend(["--permission-mode".into(), permission_mode(ctx.access).into()]);
    if let Some(s) = &ctx.session {
        a.extend(["--resume".into(), s.clone()]);
        if ctx.fork_session {
            a.push("--fork-session".into());
        }
    }
    for dir in crate::attach::folders(&ctx.attachments) {
        a.extend(["--add-dir".into(), crate::proc::display_path(&dir)]);
    }
    if ctx.access == Access::AcceptEdits {
        for dir in &ctx.linked_dirs {
            a.extend(["--add-dir".into(), crate::proc::display_path(dir)]);
        }
    }
    // r20-mentions: a project named with "@", to read: at Plan only, where Claude Code never writes.
    for dir in crate::mention_kinds::dirs_for_start("claude", ctx.access, &ctx.read_dirs) {
        a.extend(["--add-dir".into(), crate::proc::display_path(&dir)]);
    }
    if let Some(e) = &ctx.effort {
        a.extend(["--effort".into(), e.clone()]);
    }
    a.extend(["--settings".into(), settings_path.to_string(), "--thinking-display".into(), "summarized".into()]);
    // Round 15, lane visuals: always, for what Lumen draws; with the memory block when the session holds one.
    a.extend(["--append-system-prompt-file".into(), system_path(ctx).to_string_lossy().into_owned()]);
    a
}

impl AgentDriver for Claude {
    fn id(&self) -> &str {
        "claude"
    }

    fn detect(&self, search: &Search) -> BoxFuture<Agent> {
        let search = search.clone();
        Box::pin(async move {
            let (name, mark, access) = describe("claude");
            let found = search.find("claude");
            let version = match &found {
                Some(p) => {
                    let (exe, mut pre) = crate::proc::launch(p);
                    pre.push("--version".into());
                    let pre: Vec<&str> = pre.iter().map(String::as_str).collect();
                    crate::proc::output(&exe, &pre, Duration::from_secs(10)).await
                }
                None => None,
            };
            let version = version
                .and_then(|v| v.lines().next().map(|l| l.trim().trim_end_matches("(Claude Code)").trim().to_string()));
            Agent {
                id: "claude".into(),
                name: name.into(),
                mark: mark.into(),
                installed: found.is_some(),
                problem: (found.is_some() && version.is_none()).then_some(AgentProblem::FailedToStart),
                version: version.filter(|v| !v.is_empty()),
                models: vec![
                    Model { id: "opus".into(), name: "Opus".into(), ..Default::default() },
                    Model { id: "sonnet".into(), name: "Sonnet".into(), ..Default::default() },
                    Model { id: "haiku".into(), name: "Haiku".into(), ..Default::default() },
                ],
                default_model: None,
                efforts: Some(["low", "medium", "high", "max"].map(String::from).to_vec()),
                access,
                can: super::abilities("claude"),
                sign_in: None,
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
        Box::pin(run(ctx, sink))
    }
}

/// Words in a failure that mean the agent needs to be signed in again (Lumen's `SIGNED_OUT`).
pub const SIGNED_OUT: &[&str] = &[
    "please run /login",
    "login expired",
    "not logged in",
    "oauth token has expired",
    "token expired",
    "invalid api key",
    "authentication_error",
    "please log in",
    "not signed in",
];

pub fn signed_out(text: &str) -> bool {
    let t = text.to_lowercase();
    SIGNED_OUT.iter().any(|w| t.contains(w))
}

fn fail(message: impl Into<String>, exit_code: Option<i32>, log: Vec<String>) -> RunOutcome {
    RunOutcome::Failed(Failure { message: message.into(), exit_code, log: (!log.is_empty()).then_some(log) })
}

// An unknown CLI flag would break the actual message. Probe only when opted in,
// then reuse the result until the executable changes.
async fn supports_suggestions(program: &Path, home: &Path) -> bool {
    use std::{path::PathBuf, sync::Mutex, time::SystemTime};
    static CACHE: Mutex<Option<(PathBuf, SystemTime, bool)>> = Mutex::new(None);
    let Ok(modified) = program.metadata().and_then(|m| m.modified()) else { return false };
    if let Some((path, time, yes)) = CACHE.lock().unwrap().as_ref()
        && path == program && *time == modified
    {
        return *yes;
    }
    let Ok(Some((0, help))) = tokio::time::timeout(Duration::from_secs(2),
        crate::probe::ask_text(program, &["--help"], home)).await else { return false };
    let yes = help.split_whitespace().any(|s| s == "--prompt-suggestions");
    *CACHE.lock().unwrap() = Some((program.to_owned(), modified, yes));
    yes
}

async fn run(ctx: RunCtx, sink: RunSink) -> RunOutcome {
    if let Some(refused) = super::refuse_unknown(&ctx) {
        return refused;
    }
    let Some(program) = ctx.search.find("claude") else {
        return fail("Claude Code is not installed", None, vec![]);
    };
    // The settings go in a private file, so that nothing long or quoted is on the command line.
    let runs = ctx.home.join("runs");
    let _ = std::fs::create_dir_all(&runs);
    let settings_path = runs.join(format!("{}-claude-settings.json", ctx.thread_id));
    if let Err(e) = write_private(&settings_path, &turn_settings(ctx.access, &ctx.home, ctx.fast_tier.as_deref())) {
        return fail(format!("{}: {e}", settings_path.display()), None, vec![]);
    }
    let system = system_path(&ctx);
    if let Err(e) = write_private(&system, &ctx.system_text()) {
        return fail(format!("{}: {e}", system.display()), None, vec![]);
    }
    // TOOLS.md: Lumen's tools and her own MCP servers for a thread's run, in a file of Lumen's own removed at the end.
    let handed = crate::tools::hand::claude(&ctx);
    let mut args = args(&ctx, &settings_path.to_string_lossy());
    if sink.predict && supports_suggestions(&program, &ctx.home).await {
        args.extend(["--prompt-suggestions".into(), "true".into()]);
    }
    args.extend(handed.args.iter().cloned());
    let env = vec![
        ("CLAUDECODE".to_string(), None),
        ("CLAUDE_CODE_ENTRYPOINT".to_string(), None),
        ("CLAUDE_CODE_SSE_PORT".to_string(), None),
        ("LUMEN_NEXT_THREAD".to_string(), Some(ctx.thread_id.clone())),
    ];
    let mut env = env;
    env.extend(handed.env.iter().cloned());
    if let Some(window) = sink.auto_window() {
        env.push(("CLAUDE_CODE_AUTO_COMPACT_WINDOW".into(), Some(window.to_string())));
    }
    // HELPERS.md: Lumen bounds the agent's background work, not Claude Code, which by itself stops whatever still runs
    // ten minutes after its last turn once its input is closed. The person's own setting, where there is one, stands.
    if std::env::var_os(BG_CEILING).is_none() {
        env.push((BG_CEILING.to_string(), Some("0".to_string())));
    }
    env.extend(call_time_env(|k| std::env::var_os(k).is_some()));
    let mut child = match AgentChild::start_for(&ctx, &program, &args, &ctx.cwd, &env).await {
        Ok(c) => c,
        Err(e) => {
            sink.problem("claude", AgentProblem::FailedToStart);
            return fail(format!("Claude Code did not start: {e}"), None, vec![]);
        }
    };
    child.send(
        json!({"type":"control_request","request_id":"lumen-1","request":{"subtype":"initialize","hooks":null}})
            .to_string(),
    );
    let mut message = user_message(&ctx);
    if sink.control().is_some_and(|p| p.action == "compact") {
        // A memory change or helper prefix must never turn a command into ordinary prose.
        message["message"]["content"] = json!("/compact");
    }
    child.send(message.to_string());
    let mut p = Parser::new(sink.clone(), child.input(), ctx.cwd.to_string_lossy().into_owned());
    let times = crate::helpers::times();
    // After its input is closed, the turn ends within LINGER, and the program has a minute to end by itself.
    let mut quiet_since_result: Option<tokio::time::Instant> = None;
    // HELPERS.md (AGENTS-10): held open after a result while its own helpers work, so it can be steered and their
    // ends wake it; closed once they have ended and it has had its say, or said nothing for a minute since.
    // `quiet_since_result` is when its input closed.
    let mut held = false;
    let mut helpers_gone: Option<(tokio::time::Instant, u32)> = None;
    let mut last_word = tokio::time::Instant::now();
    let mut left = false;
    let mut suggestion = None;
    // The last real line after its input closed.
    let mut real_at: Option<tokio::time::Instant> = None;
    // r17-steer: Claude Code reads a message sent while it writes only once its reply ends, so a steer while it thinks
    // or writes (no tool call of its own open) interrupts it first and the message is its next turn in the same run.
    // `owed`: the interrupted reply's result is still to come; `steered_since`: that result came and the steered turn
    // has not said a word yet (its input stays open for it, at most STEER_TURN_WAIT).
    let mut owed = false;
    let mut steered_since: Option<tokio::time::Instant> = None;
    loop {
        let deadline = if held {
            Some(match helpers_gone {
                Some((at, _)) => (at.max(last_word) + times.answer_wait).min(last_word + times.held_quiet),
                None => last_word + times.held_quiet,
            })
        } else {
            // r14 (docs/TURNS.md): its input closed after its result, the turn ends LINGER after its last real line
            // (Claude Code can write a result and carry on: more text, a tool call and its result, a second result).
            // While a tool call it began has no result yet, it may be quiet up to the silence limit. Bookkeeping never
            // counts. Once the turn has ended, the program is read on and let go apart from it (`let_go`).
            quiet_since_result
                .map(|t| {
                    let from = real_at.map_or(t, |r| r.max(t));
                    from + if p.tool_open() { times.quiet } else { super::line_turn::LINGER }
                })
                .or(steered_since.map(|t| t + STEER_TURN_WAIT))
        };
        tokio::select! {
            line = child.next_line() => match line {
                Some(l) => {
                    if let Some(text) = prompt_suggestion(&l) {
                        if quiet_since_result.is_some() && sink.predict {
                            suggestion = Some(text);
                        }
                        continue;
                    }
                    let real = !bookkeeping(&l);
                    if real {
                        suggestion = None;
                        last_word = tokio::time::Instant::now();
                        steered_since = None;
                    }
                    let results = p.results;
                    p.line(&l);
                    let result_now = p.results > results;
                    let live = p.live_helpers();
                    if quiet_since_result.is_none() && result_now {
                        if live {
                            // Its result came with its own helpers at work: the turn stays open for them.
                            held = true;
                            sink.held(true);
                        } else if owed {
                            // The interrupted reply's end: the message steered in is its next turn, still to come.
                            owed = false;
                            steered_since = Some(tokio::time::Instant::now());
                        } else if p.owes_a_turn() {
                            // r24-steer: a message that went in with no interrupt and was not read in this turn is
                            // Claude Code's next turn: its input stays open for it as for one steered in.
                            steered_since = Some(tokio::time::Instant::now());
                        } else if !held || helpers_gone.is_some_and(|(_, r)| p.results > r) {
                            // Its say after its helpers ended, or a result with none: its input closes.
                            close(&child, &sink, &mut held);
                            quiet_since_result = Some(tokio::time::Instant::now());
                        }
                    }
                    if held {
                        if live {
                            helpers_gone = None;
                        } else if helpers_gone.is_none() {
                            helpers_gone = Some((tokio::time::Instant::now(), p.results));
                        }
                    }
                    if real && quiet_since_result.is_some() {
                        real_at = Some(tokio::time::Instant::now());
                    }
                }
                None => break,
            },
            _ = ctx.stopped() => {
                p.stopping = true;
                child.stop(Duration::from_secs(2)).await;
                return RunOutcome::Stopped;
            }
            steer = ctx.next_steer() => {
                // Into the turn while its input is open (held open for its helpers too, or for a turn steered in);
                // after that it waits in the queue instead.
                let open = quiet_since_result.is_none();
                // r17-steer: thinking or writing, it would read this only after its reply: it is interrupted first,
                // so it can change course now. In a tool call of its own (a sub-agent's too) it reads it at the
                // call's end, with the call's result: nothing is cut, and her message says it waits to be read.
                // r24-steer: never before the turn's first real line (interrupted before its first model call,
                // Claude Code drops the message the turn began with), and never while its own helpers work (sub-agents
                // and commands in the background keep working): then the message goes in as its next one, unread
                // until a model call of its own reads it.
                let cut = open && !held && !owed && steered_since.is_none() && !p.tool_open() && p.began && !p.live_helpers();
                let unread = open && !held && !cut;
                if open {
                    if cut {
                        p.interrupts += 1;
                        child.send(interrupt(&format!("lumen-steer-{}", p.interrupts)).to_string());
                        owed = true;
                    }
                    child.send(steer_message(&steer).to_string());
                }
                if unread {
                    p.went_in(steer.reply.later());
                } else {
                    let _ = steer.reply.send(open);
                }
            }
            change = ctx.next_access_change() => {
                // AGENTS-11: told while its input is open, and answered by its own control response; after its
                // result the engine holds the rest of the reply to the level instead.
                if p.result.is_none() && quiet_since_result.is_none() {
                    p.modes_asked += 1;
                    let id = format!("lumen-access-{}", p.modes_asked);
                    child.send(set_permission_mode(&id, change.level).to_string());
                    p.mode_replies.insert(id, change.answer);
                } else {
                    change.answer.reply(false);
                }
            }
            _ = async { tokio::time::sleep_until(deadline.unwrap()).await }, if deadline.is_some() => {
                if held && last_word.elapsed() >= times.held_quiet {
                    // Held, and not a word for so long: it is ended with what it started, its helpers saying why.
                    p.stop_helpers(&format!("Lumen stopped it: Claude Code had said nothing for {}.", crate::helpers::span(times.held_quiet)));
                    child.stop(Duration::from_secs(2)).await;
                    break;
                }
                if held || steered_since.take().is_some() {
                    close(&child, &sink, &mut held);
                    quiet_since_result = Some(tokio::time::Instant::now());
                    continue;
                }
                left = true;
                break;
            }
        }
    }
    if p.live_helpers() && child.stderr_lines(50).iter().any(|l| l.contains("Background tasks still running")) {
        p.stop_helpers("Claude Code stopped it at its own time limit for background work.");
    }
    let code = if left { None } else { child.finish().await };
    let log = child.stderr_lines(50);
    let mut target = if matches!(p.result, Some(Ok(()))) { sink.suggestion_target() } else { None };
    if let Some(text) = suggestion && let Some(dest) = target.take() {
        dest.offer(&text);
    }
    if left {
        sink.retire(move |mut cancel| async move {
            tokio::select! {
                _ = cancel.changed() => child.stop_gently(Duration::from_secs(2)).await,
                _ = let_go(&mut child, target) => { child.finish().await; }
            }
        });
    }
    match p.result.take() {
        Some(Ok(())) => RunOutcome::Done,
        Some(Err(text)) => {
            if signed_out(&text) {
                sink.problem("claude", AgentProblem::NotSignedIn);
            }
            fail(text, code, log)
        }
        None => {
            let text = log.last().cloned().unwrap_or_else(|| "Claude Code ended without an answer".into());
            if log.iter().any(|l| signed_out(l)) {
                sink.problem("claude", AgentProblem::NotSignedIn);
            }
            fail(text, code, log)
        }
    }
}

/// Claude Code's own limit on waiting for its background work once its input is closed (600,000 ms unless set; 0:
/// none).
pub const BG_CEILING: &str = "CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS";

/// R25-WAKE.md: Claude Code's limit on one MCP tool call, across servers (its docs: about 28 hours when unset).
pub const TOOL_TIMEOUT: &str = "MCP_TOOL_TIMEOUT";
/// Claude Code's own default for [`TOOL_TIMEOUT`], in milliseconds ("about 28 hours").
pub const TOOL_TIMEOUT_DEFAULT_MS: &str = "100000000";

/// R25-WAKE.md: what Claude Code's environment is given so none of Lumen's calls is cut by its own limit, for every
/// run Lumen starts (a thread's turn, a side chat, a helper, a bot's job). Lumen's own server has a time limit of its
/// own in the run's MCP file (`tools::hand::CALL_SECS`), which also lifts the 60 seconds Claude Code gives an HTTP call
/// to its first byte. This names Claude Code's default for every server explicitly, so the per-request timer reads
/// the same where an older Claude Code reads only the variable. Her own value, where she set one, stands (`set`).
/// Only the child's environment: never her config files.
pub fn call_time_env(set: impl Fn(&str) -> bool) -> Vec<(String, Option<String>)> {
    if set(TOOL_TIMEOUT) { vec![] } else { vec![(TOOL_TIMEOUT.to_string(), Some(TOOL_TIMEOUT_DEFAULT_MS.to_string()))] }
}

/// r17-steer: how long the input stays open for a steered turn that has not begun once the interrupted reply ended.
const STEER_TURN_WAIT: Duration = Duration::from_secs(30);

/// r24-steer: a message in its input it has not read yet: told once a model call of its own numbered `need` (in the
/// run) has begun. `carry`: not read by the turn's result either (it went in outside a tool call of its own), so it is
/// Claude Code's next turn.
struct Unread {
    tx: tokio::sync::oneshot::Sender<()>,
    need: u32,
    carry: bool,
}

/// Claude Code's own interrupt: the reply at work ends (its result says so) and the run reads its next message.
fn interrupt(id: &str) -> Value {
    json!({"type": "control_request", "request_id": id, "request": {"subtype": "interrupt"}})
}

/// Its input closes: no more messages go in, and it ends by itself once it has done.
fn close(child: &AgentChild, sink: &RunSink, held: &mut bool) {
    child.close_input();
    if std::mem::take(held) {
        sink.held(false);
    }
}

/// r14 (docs/TURNS.md): a program whose turn has ended is read on (so it never blocks on its output) and left to
/// end by itself until the next turn or LEAVE without a real line. One that ends by itself leaves what
/// it started running, as an agent always may.
async fn let_go(child: &mut AgentChild, mut target: Option<crate::run::SuggestionTarget>) {
    let mut quiet_from = tokio::time::Instant::now();
    loop {
        tokio::select! {
            line = child.next_line() => match line {
                Some(l) => {
                    if let Some(text) = prompt_suggestion(&l) {
                        if let Some(dest) = target.take() { dest.offer(&text); }
                        continue;
                    }
                    if !bookkeeping(&l) {
                        target = None;
                        quiet_from = tokio::time::Instant::now();
                    }
                }
                None => return,
            },
            _ = tokio::time::sleep_until(quiet_from + super::line_turn::LEAVE) => return,
        }
    }
}

fn prompt_suggestion(line: &str) -> Option<String> {
    if !line.contains("prompt_suggestion") { return None; }
    let frame: Value = serde_json::from_str(line).ok()?;
    if frame["type"] != "prompt_suggestion" { return None; }
    Some(frame["suggestion"].as_str()?.to_owned())
}

/// A line that is bookkeeping, not the agent at work: it never counts as a word.
fn bookkeeping(line: &str) -> bool {
    ["\"type\":\"rate_limit_event\"", "\"type\":\"keep_alive\"", "\"type\":\"control_response\""]
        .iter()
        .any(|k| line.contains(k))
}

/// The person's message as Claude Code reads it: the words (with attached files named) and pictures as images.
pub fn user_message(ctx: &RunCtx) -> Value {
    let mut content = vec![json!({"type": "text", "text": ctx.message_text(true)})];
    for (a, path) in &ctx.attachments {
        if a.kind != AttachmentKind::Image {
            continue;
        }
        if let Ok(bytes) = std::fs::read(path) {
            content.push(json!({"type": "image", "source": {"type": "base64", "media_type": a.mime, "data": crate::util::b64_encode(&bytes)}}));
        }
    }
    json!({
        "type": "user",
        "message": {"role": "user", "content": content},
        "parent_tool_use_id": null,
        "session_id": ctx.session.clone().unwrap_or_default(),
    })
}

/// r27-steer (Sam's 90): her words steered into the working reply, as a message in its input: the words with any
/// files she attached named by their paths, and her pictures as images, as a message that starts a turn has them.
pub fn steer_message(steer: &crate::queue::Steer) -> Value {
    let mut pictures = Vec::new();
    for (a, path) in &steer.files {
        if a.kind == AttachmentKind::Image
            && let Ok(bytes) = std::fs::read(path)
        {
            pictures.push(json!({"type": "image", "source": {"type": "base64", "media_type": a.mime, "data": crate::util::b64_encode(&bytes)}}));
        }
    }
    // A picture that could not be read is named by its path instead, so nothing she attached goes missing.
    let all_read = pictures.len() == steer.files.iter().filter(|(a, _)| a.kind == AttachmentKind::Image).count();
    let mut content = vec![json!({"type": "text", "text": steer.text_with_files(all_read)})];
    if all_read {
        content.extend(pictures);
    }
    json!({
        "type": "user",
        "message": {"role": "user", "content": content},
        "parent_tool_use_id": null,
        "session_id": "",
    })
}

/// Writes a file only this user can read: mode 0600 on Unix, an access list of this user alone on Windows.
pub(crate) fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    std::io::Write::write_all(&mut crate::util::create_private(path)?, text.as_bytes())
}

/// Lines in a text, as Claude Code counts what an edit adds or removes.
fn count_lines(s: &str) -> u32 {
    if s.is_empty() { 0 } else { s.lines().count() as u32 }
}

/// A step id from an agent's own id: only `[A-Za-z0-9_-]`.
pub fn step_id(raw: &str) -> Id {
    let s: String =
        raw.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
    if s.is_empty() { crate::util::new_id("s") } else { s }
}

/// A path as the person reads it: relative to the folder when it is inside it.
/// On Windows the two may differ in a `\\?\` prefix, in letter case and in `/` against `\`
/// (`c:/w/a.rs` is inside `\\?\C:\w`), and a path outside the folder loses its `\\?\`.
pub fn short_path(path: &str, cwd: &str) -> String {
    let (path, cwd) = if cfg!(windows) {
        (crate::proc::display_path(Path::new(path)), crate::proc::display_path(Path::new(cwd)))
    } else {
        (path.to_string(), cwd.to_string())
    };
    let cwd = cwd.trim_end_matches(['/', '\\']);
    if let Some(rest) = strip_folder(&path, cwd)
        && let Some(rest) = rest.strip_prefix(['/', '\\'])
        && !rest.is_empty()
    {
        return rest.to_string();
    }
    path
}

/// `path` without `folder` at its start; on Windows the comparison ignores ASCII case and treats
/// `/` and `\` as one.
fn strip_folder<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    if !cfg!(windows) {
        return path.strip_prefix(folder);
    }
    let n = folder.len();
    if path.len() < n || !path.is_char_boundary(n) {
        return None;
    }
    let sep = |b: u8| b == b'/' || b == b'\\';
    let same = path.as_bytes()[..n]
        .iter()
        .zip(folder.as_bytes())
        .all(|(a, b)| a.eq_ignore_ascii_case(b) || (sep(*a) && sep(*b)));
    same.then(|| &path[n..])
}

/// r17-subagents: a sub-agent's totals from its hand-back's text, else from its result's own fields (`totalTokens`,
/// `totalToolUseCount`, `totalDurationMs`; a task notice's `usage` has `total_tokens`, `tool_uses`, `duration_ms`).
fn merge_used(from_text: Option<HelperUsed>, r: &Value) -> Option<HelperUsed> {
    let mut u = from_text.unwrap_or_default();
    let n = |keys: &[&str]| keys.iter().find_map(|k| r.get(*k).and_then(Value::as_i64));
    u.tokens = u.tokens.or(n(&["totalTokens", "total_tokens"]).map(|t| t.max(0) as u64));
    u.tool_uses = u.tool_uses.or(n(&["totalToolUseCount", "tool_uses"]).map(|t| t.clamp(0, u32::MAX as i64) as u32));
    u.ms = u.ms.or(n(&["totalDurationMs", "duration_ms"]).map(|t| t.max(0)));
    (u != HelperUsed::default()).then_some(u)
}

/// What a Claude Code tool call is, as a step.
pub fn tool_step(id: Id, name: &str, input: &Value, cwd: &str) -> Step {
    let s = |k: &str| input.get(k).and_then(Value::as_str).map(str::to_string);
    let path = s("file_path").or_else(|| s("notebook_path")).or_else(|| s("path")).map(|p| short_path(&p, cwd));
    let mut step = Step::new(id, StepKind::Tool, now_ms());
    match name {
        "Task" | "Agent" => {
            step.kind = StepKind::Agent;
            step.title = s("subagent_type").or_else(|| Some(name.to_string()));
            step.detail = s("description").or_else(|| s("prompt"));
            step.background = input.get("run_in_background") == Some(&Value::Bool(true));
        }
        // r17-realturns (C1w): on Windows Claude Code's shell tool is `PowerShell`, with Bash's own input.
        "Bash" | "PowerShell" => {
            step.kind = StepKind::Run;
            step.command = s("command");
            step.cwd = Some(cwd.to_string());
            step.detail = s("description");
            step.background = input.get("run_in_background") == Some(&Value::Bool(true));
        }
        "Read" => {
            step.kind = StepKind::Read;
            step.path = path;
        }
        "Edit" => {
            step.kind = StepKind::Edit;
            step.path = path;
            step.del = Some(count_lines(&s("old_string").unwrap_or_default()));
            step.add = Some(count_lines(&s("new_string").unwrap_or_default()));
            // HELPERS.md (THREAD-02): the edit's own change, until its result gives it with line numbers.
            helpers::set_diff(
                &mut step,
                helpers::line_diff(&s("old_string").unwrap_or_default(), &s("new_string").unwrap_or_default()),
            );
        }
        "MultiEdit" => {
            step.kind = StepKind::Edit;
            step.path = path;
            let edits = input.get("edits").and_then(Value::as_array).cloned().unwrap_or_default();
            let n = |k: &str| {
                edits.iter().map(|e| count_lines(e.get(k).and_then(Value::as_str).unwrap_or(""))).sum::<u32>()
            };
            step.del = Some(n("old_string"));
            step.add = Some(n("new_string"));
            let mut lines = Vec::new();
            for e in &edits {
                let t = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                if !lines.is_empty() {
                    lines.push(DiffLine { kind: DiffKind::Hunk, old: None, new: None, text: "@@".into() });
                }
                lines.extend(helpers::line_diff(&t("old_string"), &t("new_string")));
            }
            helpers::set_diff(&mut step, lines);
        }
        "NotebookEdit" => {
            step.kind = StepKind::Edit;
            step.path = path;
        }
        "Write" => {
            step.kind = StepKind::Write;
            step.path = path;
            step.add = Some(count_lines(&s("content").unwrap_or_default()));
            step.del = Some(0);
            helpers::set_diff(&mut step, helpers::from_unified(&s("content").unwrap_or_default(), Some(true)));
        }
        "Monitor" => {
            // HELPERS.md: a watch it keeps in the background.
            step.kind = StepKind::Run;
            step.background = true;
            step.watch = true;
            step.command = s("command");
            step.detail = s("description").or_else(|| input.get("ws").and_then(|w| w["url"].as_str()).map(str::to_string));
        }
        "Grep" | "Glob" | "LS" => {
            step.kind = StepKind::Search;
            step.title = Some(name.to_string());
            step.detail = s("pattern").or(path);
        }
        "WebFetch" => {
            step.kind = StepKind::Fetch;
            step.detail = s("url");
        }
        "WebSearch" => {
            step.kind = StepKind::Search;
            step.title = Some(name.to_string());
            step.detail = s("query");
        }
        // r17-subagents: a message to one of its helpers: whom (the step's `command`, its line in the lists) and what.
        "SendMessage" => {
            step.title = Some(name.to_string());
            step.command = s("to").or_else(|| s("recipient")).or_else(|| s("agent_id"));
            step.detail = s("message").or_else(|| s("content")).or_else(|| s("summary"));
        }
        _ => {
            step.title = Some(name.to_string());
            step.detail = s("description")
                .or_else(|| s("prompt"))
                .or_else(|| s("command"))
                .or(path)
                .or_else(|| s("url"))
                .or_else(|| s("query"));
        }
    }
    if let Some(d) = &step.detail {
        step.detail = Some(one_line(d));
    }
    step
}

/// r17-rerunfix: a foreground command's exit code from Claude Code's result. A number it names is taken
/// (`exitCode`, `returnCode`); otherwise a command that exits non-zero comes back as an error whose words begin
/// "Exit code N", and one it calls a success, not interrupted, exited 0. Anything else (refused, interrupted, an error
/// without a code) has none.
pub(crate) fn command_exit(failed: bool, text: &str, r: &Value) -> Option<i32> {
    if let Some(c) = ["exitCode", "exit_code", "returnCode"].iter().find_map(|k| r[*k].as_i64()) {
        return i32::try_from(c).ok();
    }
    if failed {
        let first = text.trim_start().lines().next().unwrap_or("");
        return first.strip_prefix("Exit code ").and_then(|c| c.trim().parse::<i32>().ok());
    }
    (r["interrupted"] != true).then_some(0)
}

/// A permission request as Lumen shows it.
pub fn ask_for(name: &str, input: &Value, cwd: &str) -> Ask {
    let s = |k: &str| input.get(k).and_then(Value::as_str).map(str::to_string);
    let path = s("file_path").or_else(|| s("notebook_path")).or_else(|| s("path"));
    let mut ask = Ask { reason: s("description"), ..Ask::default() };
    match name {
        "Bash" | "PowerShell" => {
            ask.tool = Some(RequestTool::Run);
            ask.command = s("command");
            ask.cwd = Some(cwd.to_string());
        }
        "Edit" | "MultiEdit" | "NotebookEdit" => {
            ask.tool = Some(RequestTool::Edit);
            ask.path = path;
            ask.diff = crate::cards::claude_edit_diff(name, input, cwd);
        }
        "Write" => {
            ask.tool = Some(RequestTool::Write);
            ask.path = path;
            ask.diff = crate::cards::claude_edit_diff(name, input, cwd);
        }
        "Read" | "Grep" | "Glob" | "LS" => {
            ask.tool = Some(RequestTool::Read);
            ask.path = path.or_else(|| s("pattern"));
        }
        "WebFetch" => {
            ask.tool = Some(RequestTool::Fetch);
            ask.url = s("url");
        }
        "ExitPlanMode" => {
            // The plan approval card (THREAD-05): the plan itself, never a scope.
            ask.tool = Some(RequestTool::Plan);
            ask.plan = s("plan");
            ask.reason = None;
        }
        _ => {
            ask.tool = Some(RequestTool::Other);
            ask.title = Some(name.to_string());
        }
    }
    ask
}

/// Claude Code's limit windows as Lumen's usage windows (`ClaudeParser.limits`). Its weekly limits for one model
/// (`seven_day_opus`, `seven_day_sonnet`) are weeks with that model; windows it keeps for other products
/// (`seven_day_oauth_apps`, `seven_day_cowork`…) are not Lumen's to show.
pub fn usage_windows(info: &Value) -> Vec<UsageWindow> {
    let mut raw: Vec<(String, Value)> = Vec::new();
    if let Some(w) = info.get("unifiedWindows").and_then(Value::as_object) {
        raw.extend(w.iter().map(|(k, v)| (k.clone(), v.clone())));
    } else if let Some(t) = info.get("rateLimitType").and_then(Value::as_str) {
        raw.push((t.to_string(), info.clone()));
    }
    let mut out: Vec<UsageWindow> = raw
        .into_iter()
        .filter_map(|(id, v)| {
            let (name, model) = match id.as_str() {
                "five_hour" => (UsageWindowName::FiveHours, None),
                "seven_day" => (UsageWindowName::Week, None),
                "thirty_day" => (UsageWindowName::Month, None),
                "seven_day_opus" => (UsageWindowName::Week, Some("opus")),
                "seven_day_sonnet" => (UsageWindowName::Week, Some("sonnet")),
                // AGENTS-15: what Claude Code calls Fable's week (Lumen's `seven_day_overage_included`).
                "seven_day_overage_included" | "seven_day_fable" => (UsageWindowName::Week, Some("fable")),
                _ => return None,
            };
            let used = v.get("utilization").and_then(Value::as_f64).unwrap_or(0.0);
            let resets_at = v.get("resetsAt").and_then(Value::as_f64).map(|s| (s * 1000.0) as i64);
            Some(UsageWindow {
                name,
                used_pct: (used * 100.0).clamp(0.0, 100.0),
                resets_at,
                model: model.map(str::to_string),
                group: None,
                group_models: vec![],
            })
        })
        .collect();
    crate::usage::sort(&mut out);
    out
}

/// Claude Code's commands as it lists them in its answer to `initialize`: `{"name", "description", "argumentHint"}`.
pub fn slash_commands(list: &[Value]) -> Vec<SlashCommand> {
    list.iter()
        .filter_map(|c| {
            let name = c["name"].as_str()?.trim_start_matches('/').trim();
            (!name.is_empty() && !name.contains(char::is_whitespace)).then(|| SlashCommand {
                name: name.to_string(),
                description: c["description"]
                    .as_str()
                    .map(|d| crate::util::cap_chars(d.trim(), 300))
                    .filter(|d| !d.is_empty()),
                source: CommandSource::Agent,
            })
        })
        .collect()
}

/// Reads Claude Code's output and tells the run what happened.
struct Parser {
    active_model: Option<String>,
    context_query: bool,
    context_limit: Option<u64>,
    sink: RunSink,
    input: Input,
    cwd: String,
    steps: HashMap<String, Step>,
    /// Text streamed for the current text block.
    streamed: usize,
    wrote_any: bool,
    thinking: Option<Step>,
    thinking_text: String,
    /// `Ok`: the run's result; `Err`: the error it ended with.
    result: Option<Result<(), String>>,
    /// How many results it has given (a turn held open for its helpers gives more than one).
    results: u32,
    stopping: bool,
    /// HELPERS.md: its own helpers whose tool call has its result (a sub-agent or a command in the background, a
    /// watch), by their tool call's id (or `task:<id>` for a task it never showed starting), as last sent.
    helpers: HashMap<String, Step>,
    /// Claude Code's task ids, and the helper each is.
    tasks: HashMap<String, String>,
    /// Task ids seen in its live set of background tasks: one that leaves it has ended.
    leveled: HashSet<String>,
    /// AGENTS-11: `set_permission_mode` requests sent, and the answers they wait for, by request id.
    modes_asked: u32,
    /// r17-steer: interrupts sent for messages steered in.
    interrupts: u32,
    /// r17-steer: messages steered in while a tool call of its own was open, told when it reads them (its next model
    /// call of its own, or its result). r24-steer: and those that went in with no interrupt before the turn's first
    /// real line, or while its own helpers work (`Unread`).
    unread: Vec<Unread>,
    /// r24-steer: the turn has produced its first real line (a model call of its own began writing: text, thinking or
    /// a tool call). Until then a message steered in never interrupts it: interrupted before its first model call,
    /// Claude Code drops the message the turn began with (Sam's "hi", then "how are you" at once).
    began: bool,
    /// r24-steer: model calls of its own begun in this run (`message_start`, or the first block after a tool's result
    /// or a turn's start where the stream has no `message_start`), and in this turn.
    calls: u32,
    turn_calls: u32,
    /// r24-steer: the next block of its own begins a new model call (the run's or a turn's start, a tool's result).
    fresh_call: bool,
    mode_replies: HashMap<String, crate::run::AccessAnswer>,
    /// Round 9, lane spend: the tokens this run's results said, added up (each result counts its own part).
    used: Spent,
}

impl Parser {
    fn new(sink: RunSink, input: Input, cwd: String) -> Parser {
        Parser {
            active_model: None,
            context_query: false,
            context_limit: None,
            sink,
            input,
            cwd,
            steps: HashMap::new(),
            streamed: 0,
            wrote_any: false,
            thinking: None,
            thinking_text: String::new(),
            result: None,
            results: 0,
            stopping: false,
            helpers: HashMap::new(),
            tasks: HashMap::new(),
            leveled: HashSet::new(),
            modes_asked: 0,
            interrupts: 0,
            unread: Vec::new(),
            began: false,
            calls: 0,
            turn_calls: 0,
            fresh_call: true,
            mode_replies: HashMap::new(),
            used: Spent::default(),
        }
    }

    /// r14: whether a tool call it began has no result yet (a command, a sub-agent's call, one of Lumen's tools).
    fn tool_open(&self) -> bool {
        !self.steps.is_empty()
    }

    /// r24-steer: a message that went into its input with no interrupt, told when Claude Code reads it. In a tool call
    /// of its own it reads it at the call's end (its next model call). Otherwise (before the turn's first real line,
    /// after an interrupt it still owes, or while it writes beside its own helpers) the model call at work never reads
    /// it: the next one does, or, when none comes, its next turn. A turn's first model call (none begun yet) never
    /// reads it either.
    fn went_in(&mut self, tx: tokio::sync::oneshot::Sender<()>) {
        let in_call = self.tool_open();
        let need = self.calls + 1 + u32::from(!in_call && self.turn_calls == 0);
        self.unread.push(Unread { tx, need, carry: !in_call });
    }

    /// r24-steer: whether a message it has not read yet is held by Claude Code for its next turn (the turn's result
    /// came first): the run keeps its input open for that turn.
    fn owes_a_turn(&self) -> bool {
        self.unread.iter().any(|u| u.carry)
    }

    /// r24-steer: a model call of its own began (`call`) or a result came: the messages it has now read are told so.
    fn read_now(&mut self, result: bool) {
        let calls = self.calls;
        let mut kept = Vec::new();
        for mut u in self.unread.drain(..) {
            if u.need <= calls || (result && !u.carry) {
                let _ = u.tx.send(());
            } else {
                if result {
                    // Held for its next turn: that turn's first model call reads it.
                    u.need = u.need.min(calls + 1);
                }
                kept.push(u);
            }
        }
        self.unread = kept;
    }

    /// HELPERS.md: whether any of its own helpers still works.
    fn live_helpers(&self) -> bool {
        self.helpers.values().any(|s| s.state == StepState::Running)
    }

    /// Its helpers still at work are stopped, each saying why.
    fn stop_helpers(&mut self, why: &str) {
        let keys: Vec<String> =
            self.helpers.iter().filter(|(_, s)| s.state == StepState::Running).map(|(k, _)| k.clone()).collect();
        for k in keys {
            self.end_helper(&k, StepState::Stopped, None, Some(why.to_string()));
        }
    }

    /// A helper by its key, while its tool call waits for its result or after.
    fn helper(&mut self, key: &str) -> Option<&mut Step> {
        if self.helpers.contains_key(key) {
            return self.helpers.get_mut(key);
        }
        self.steps.get_mut(key).filter(|s| helpers::is_helper(s))
    }

    /// A helper ends (or is said to): its state, how long it worked, what it found or why it stopped.
    fn end_helper(&mut self, key: &str, state: StepState, answer: Option<String>, why: Option<String>) {
        let Some(step) = self.helper(key) else { return };
        if step.state != StepState::Running && state == StepState::Ok {
            return;
        }
        step.state = state;
        step.ms = Some(now_ms() - step.started_at);
        if let Some(a) = answer.map(|a| a.trim().to_string()).filter(|a| !a.is_empty()) {
            step.answer = Some(a);
        }
        if why.is_some() && step.why.is_none() {
            step.why = why;
        }
        let step = step.clone();
        self.sink.step(step);
    }

    /// Claude Code's task notices (`system` `task_started`, `task_updated`, `task_notification`,
    /// `background_tasks_changed`): its helpers' states and answers.
    fn task(&mut self, m: &Value) {
        let sub = m["subtype"].as_str().unwrap_or("");
        if sub == "background_tasks_changed" {
            let Some(tasks) = m["tasks"].as_array() else { return };
            let live: HashSet<String> = tasks.iter().filter_map(|t| t["task_id"].as_str().map(str::to_string)).collect();
            for gone in self.leveled.difference(&live).cloned().collect::<Vec<_>>() {
                if let Some(k) = self.tasks.get(&gone).cloned() {
                    self.end_helper(&k, StepState::Ok, None, None);
                }
            }
            for t in tasks {
                if t["ambient"] == true {
                    continue;
                }
                if let Some(id) = t["task_id"].as_str()
                    && !self.tasks.contains_key(id)
                {
                    self.new_task(id, t);
                }
            }
            self.leveled = live;
            return;
        }
        let Some(task) = m["task_id"].as_str() else { return };
        let tool = m["tool_use_id"].as_str().filter(|t| self.helpers.contains_key(*t) || self.steps.contains_key(*t));
        let key = self.tasks.get(task).cloned().or_else(|| tool.map(str::to_string));
        match sub {
            "task_started" => {
                if m["ambient"] == true || m["skip_transcript"] == true {
                    return; // housekeeping, not work (Claude Code's own word for these)
                }
                match key {
                    Some(k) => {
                        self.tasks.insert(task.to_string(), k);
                    }
                    None => self.new_task(task, m),
                }
            }
            "task_updated" => {
                let Some(k) = key else { return };
                let error = m["patch"]["error"].as_str().map(str::to_string);
                match m["patch"]["status"].as_str() {
                    Some("completed") => self.end_helper(&k, StepState::Ok, None, None),
                    Some("failed") => self.end_helper(&k, StepState::Failed, error, None),
                    Some("killed") => self.end_helper(&k, StepState::Stopped, None, Some("Claude Code stopped it.".into())),
                    _ => {}
                }
            }
            "task_notification" => {
                let Some(k) = key else { return };
                let summary = m["summary"].as_str().unwrap_or("").to_string();
                let result = match &m["result"]["content"] {
                    Value::String(t) => t.clone(),
                    Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"),
                    _ => String::new(),
                };
                let is_agent = self.helper(&k).is_some_and(|s| s.kind == StepKind::Agent);
                // r17-subagents: a sub-agent's report without its wrapper, its totals as fields.
                let (result, used) = if is_agent { helpers::hand_back(&result) } else { (result, None) };
                if let (Some(u), Some(step)) = (merge_used(used, &m["usage"]), self.helper(&k)) {
                    step.used = Some(u);
                }
                let answer = if is_agent && !result.trim().is_empty() { result } else { summary.clone() };
                // A command's end says its exit code: "… (exit code 1)".
                let exit = summary
                    .find("(exit code ")
                    .and_then(|i| summary[i + 11..].split(')').next())
                    .and_then(|c| c.trim().parse::<i64>().ok())
                    .map(|c| ((c + (1 << 31)).rem_euclid(1 << 32) - (1 << 31)) as i32);
                if let (Some(c), Some(step)) = (exit, self.helper(&k)) {
                    step.exit_code = Some(c);
                }
                match m["status"].as_str() {
                    Some("completed") if exit.is_some_and(|c| c != 0) => self.end_helper(&k, StepState::Failed, Some(answer), None),
                    Some("completed") => self.end_helper(&k, StepState::Ok, Some(answer), None),
                    Some("failed") => self.end_helper(&k, StepState::Failed, Some(answer), None),
                    Some("stopped") => self.end_helper(&k, StepState::Stopped, Some(answer), Some("Claude Code stopped it.".into())),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// A task it never showed starting with a tool call of its own: a helper of its own, in the background.
    fn new_task(&mut self, task: &str, t: &Value) {
        let what = t["description"].as_str().map(one_line);
        // r17-realturns (S2): Claude Code 2.1.332 names a background sub-agent's task before the Agent call's result
        // ties the two: the task is that open call's (the same words), not a helper of its own.
        if let Some(w) = what.as_deref() {
            let tied: HashSet<&String> = self.tasks.values().collect();
            let open = self
                .steps
                .iter()
                .chain(self.helpers.iter())
                .find(|(k, s)| {
                    !tied.contains(k)
                        && s.parent.is_none()
                        && s.state == StepState::Running
                        && helpers::is_helper(s)
                        && (s.detail.as_deref() == Some(w) || s.command.as_deref() == Some(w))
                })
                .map(|(k, _)| k.clone());
            if let Some(k) = open {
                self.tasks.insert(task.to_string(), k);
                return;
            }
        }
        let kind = t["task_type"].as_str().unwrap_or("");
        let mut step = Step::new(step_id(&format!("task-{task}")), StepKind::Run, now_ms());
        step.background = true;
        if matches!(kind, "local_agent" | "local_workflow" | "remote_agent" | "in_process_teammate")
            || (kind.is_empty() && t["subagent_type"].is_string())
        {
            step.kind = StepKind::Agent;
            step.title = t["subagent_type"].as_str().map(str::to_string).or_else(|| Some("Agent".into()));
            step.detail = what;
        } else if matches!(kind, "monitor_mcp" | "monitor_ws") || t["shell_kind"] == "monitor" {
            step.watch = true;
            step.detail = what;
        } else {
            step.command = what;
        }
        let key = format!("task:{task}");
        self.tasks.insert(task.to_string(), key.clone());
        self.helpers.insert(key, step.clone());
        self.sink.step(step);
    }

    fn text(&mut self, t: &str) {
        if t.is_empty() {
            return;
        }
        self.sink.text(t);
        self.streamed += t.len();
        self.wrote_any = true;
    }

    fn end_thinking(&mut self) {
        if let Some(mut s) = self.thinking.take() {
            s.state = StepState::Ok;
            s.ms = Some(now_ms() - s.started_at);
            let t = self.thinking_text.trim();
            if !t.is_empty() {
                s.detail = Some(one_line(t));
                s.answer = Some(t.to_string()); // Round 17 (lane compose): the whole thinking, its paragraphs kept.
            }
            self.thinking_text.clear();
            self.sink.step(s);
        }
    }

    fn request_context(&mut self) {
        if self.context_query && self.active_model.is_some() {
            self.context_query = false;
            self.input.send(json!({"type":"control_request","request_id":"lumen-context",
                "request":{"subtype":"get_context_usage"}}).to_string());
        }
    }

    /// Handles one line. Returns true when the agent's input should be closed (a result came).
    fn line(&mut self, line: &str) -> bool {
        let Ok(m) = serde_json::from_str::<Value>(line) else { return false };
        let kind = m.get("type").and_then(Value::as_str).unwrap_or("");
        match kind {
            "control_request" => {
                self.control(&m);
                return false;
            }
            "control_response" => {
                // AGENTS-11: the answer to a `set_permission_mode`: whether it now works at the new level.
                if let Some(reply) = m["response"]["request_id"].as_str().and_then(|id| self.mode_replies.remove(id)) {
                    reply.reply(m["response"]["subtype"] == "success");
                    return false;
                }
                let response = &m["response"];
                let r = &response["response"];
                if response["request_id"] == "lumen-context" {
                    if response["subtype"] == "success" {
                        let raw = r["rawMaxTokens"].as_u64().filter(|n| *n > 0);
                        self.context_limit = if r["isAutoCompactEnabled"] == false {
                            None
                        } else {
                            r["autoCompactThreshold"].as_u64().filter(|n| *n > 0)
                        };
                        self.sink.compact_window(self.context_limit);
                        // The async snapshot may predate a streamed message. Never
                        // overwrite its usage with a stale total from the probe.
                        if raw.is_some() { self.sink.context(None, raw); }
                    }
                    return false;
                }
                // Query only an initialized SDK session. Older clients may ignore
                // or reject this optional request. Never hold a turn open for it.
                if response["request_id"] == "lumen-1" && response["subtype"] == "success" {
                    self.context_query = true;
                    self.request_context();
                }
                // The answer to `initialize`: the commands this Claude Code offers.
                if let Some(list) = r["commands"].as_array() {
                    self.sink.commands("claude", slash_commands(list));
                }
                return false;
            }
            "rate_limit_event" => {
                let windows = usage_windows(&m["rate_limit_info"]);
                if !windows.is_empty() {
                    self.sink.merge_usage("claude", windows);
                }
                return false;
            }
            _ => {}
        }
        // A sub-agent's own messages are not the reply: only its tool calls are kept, as steps under its own.
        if let Some(parent) = m.get("parent_tool_use_id").and_then(Value::as_str) {
            let parent = step_id(parent);
            match kind {
                "assistant" => {
                    for b in m["message"]["content"].as_array().into_iter().flatten() {
                        if b["type"] == "tool_use"
                            && let (Some(id), Some(name)) = (b["id"].as_str(), b["name"].as_str())
                        {
                            self.sub_tool(id, name, &b["input"], &parent);
                        }
                    }
                }
                "user" => self.tool_results(&m),
                _ => {}
            }
            return false;
        }
        // r17-steer: a model call of its own begins (or its result comes): it has read what was steered in meanwhile.
        // r24-steer: and the turn's first real line (a block of its own: text, thinking or a tool call) is noted.
        let ev = m["event"]["type"].as_str().unwrap_or("");
        let call_start = kind == "stream_event" && ev == "message_start";
        let block = (kind == "stream_event"
            && ev == "content_block_start"
            && matches!(m["event"]["content_block"]["type"].as_str(), Some("text" | "thinking" | "tool_use")))
            || (kind == "assistant" && m["message"]["content"].as_array().is_some_and(|c| !c.is_empty()));
        if call_start || (block && self.fresh_call) {
            self.calls += 1;
            self.turn_calls += 1;
            self.fresh_call = false;
            self.read_now(false);
        }
        if block {
            self.began = true;
            self.fresh_call = false;
        }
        if kind == "user" {
            // A tool's result: its next block is a model call of its own.
            self.fresh_call = true;
        }
        if kind == "result" {
            self.read_now(true);
            self.began = false;
            self.turn_calls = 0;
            self.fresh_call = true;
        }
        match kind {
            "system" if m["subtype"].as_str().is_some_and(|s| s.starts_with("task_") || s == "background_tasks_changed") => {
                self.task(&m);
            }
            "system" if m["subtype"] == "status" && m["parent_tool_use_id"].is_null() => {
                match m.get("status") {
                    Some(status) if status == "compacting" => self.sink.compacting(true),
                    Some(Value::Null) => self.sink.compacting(false),
                    _ => {}
                }
            }
            "system" if m["subtype"] == "compact_boundary" && m["parent_tool_use_id"].is_null() => {
                self.sink.compacted(m["compact_metadata"]["pre_tokens"].as_u64());
            }
            "system" => {
                if m["subtype"] == "init" {
                    if let Some(s) = m["session_id"].as_str().filter(|s| !s.is_empty()) {
                        self.sink.session(s);
                    }
                    if let Some(model) = m["model"].as_str() {
                        self.active_model = Some(model.to_owned());
                        self.sink.model(model);
                        self.request_context();
                    }
                }
            }
            "stream_event" => self.stream_event(&m["event"]),
            "assistant" => self.assistant(&m["message"]),
            "user" => self.tool_results(&m),
            "result" => {
                self.end_thinking();
                self.results += 1;
                // Round 9, lane spend (AGENTS-12): its tokens, its context window, and what the session has cost.
                add_result(&mut self.used, &m["usage"]);
                if self.used != Spent::default() {
                    self.sink.spent(self.used.clone());
                }
                self.sink.compact_window(self.context_limit);
                self.sink.context(None, reported_window(&m["modelUsage"], self.active_model.as_deref()));
                if let Some(c) = m["total_cost_usd"].as_f64() {
                    self.sink.session_cost(c);
                }
                let is_error = m["is_error"].as_bool().unwrap_or(m["subtype"] != "success");
                self.result = Some(if is_error {
                    Err(m["result"].as_str().or(m["subtype"].as_str()).unwrap_or("Claude Code failed").to_string())
                } else {
                    Ok(())
                });
                return true;
            }
            _ => {}
        }
        false
    }

    fn stream_event(&mut self, e: &Value) {
        match e["type"].as_str().unwrap_or("") {
            "content_block_start" => {
                let b = &e["content_block"];
                match b["type"].as_str().unwrap_or("") {
                    "text" => {
                        self.end_thinking();
                        self.streamed = 0;
                        if self.wrote_any {
                            self.sink.text("\n\n");
                        }
                    }
                    "thinking" => {
                        self.end_thinking();
                        self.thinking = Some(Step::new(self.sink.step_id(), StepKind::Think, now_ms()));
                        if let Some(s) = &self.thinking {
                            self.sink.step(s.clone());
                        }
                    }
                    "tool_use" => {
                        self.end_thinking();
                        if let (Some(id), Some(name)) = (b["id"].as_str(), b["name"].as_str()) {
                            self.tool_use(id, name, &Value::Object(Default::default()), false);
                        }
                    }
                    _ => {}
                }
            }
            "content_block_delta" => {
                let d = &e["delta"];
                match d["type"].as_str().unwrap_or("") {
                    "text_delta" => {
                        let t = d["text"].as_str().unwrap_or("").to_string();
                        self.text(&t);
                    }
                    "thinking_delta" if self.thinking_text.len() < lumen_proto::THOUGHT_CHARS => {
                        self.thinking_text.push_str(d["thinking"].as_str().unwrap_or(""));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn assistant(&mut self, msg: &Value) {
        if let Some(model) = msg["model"].as_str() {
            self.active_model = Some(model.to_owned());
            self.sink.model(model);
        }
        // Round 9, lane spend (AGENTS-14): what the context holds now, as Lumen reads it from each message.
        if let Some(n) = context_used(&msg["usage"]) {
            self.sink.context(Some(n), None);
        }
        for b in msg["content"].as_array().into_iter().flatten() {
            match b["type"].as_str().unwrap_or("") {
                "text" => {
                    // Already streamed piece by piece unless the stream had none of it.
                    if self.streamed == 0 {
                        let t = b["text"].as_str().unwrap_or("").to_string();
                        if !t.is_empty() && self.wrote_any {
                            self.sink.text("\n\n");
                        }
                        self.text(&t);
                    }
                    self.streamed = 0;
                }
                "thinking" => {
                    if self.thinking.is_none() {
                        self.thinking = Some(Step::new(self.sink.step_id(), StepKind::Think, now_ms()));
                    }
                    if self.thinking_text.is_empty() {
                        self.thinking_text = b["thinking"].as_str().unwrap_or("").chars().take(lumen_proto::THOUGHT_CHARS).collect();
                    }
                    self.end_thinking();
                }
                "tool_use" => {
                    self.end_thinking();
                    if let (Some(id), Some(name)) = (b["id"].as_str(), b["name"].as_str()) {
                        self.tool_use(id, name, &b["input"], true);
                    }
                }
                _ => {}
            }
        }
    }

    /// A tool call a sub-agent made, under the sub-agent's own step.
    fn sub_tool(&mut self, id: &str, name: &str, input: &Value, parent: &str) {
        if matches!(name, "TodoWrite" | "AskUserQuestion") || self.steps.contains_key(id) {
            return;
        }
        let mut step = tool_step(step_id(id), name, input, &self.cwd);
        step.parent = Some(parent.to_string());
        self.steps.insert(id.to_string(), step.clone());
        self.sink.step(step);
    }

    fn tool_use(&mut self, id: &str, name: &str, input: &Value, complete: bool) {
        if name == "TodoWrite" {
            if complete {
                let plan = input["todos"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|t| PlanRow {
                        text: t["content"].as_str().unwrap_or("").to_string(),
                        state: match t["status"].as_str() {
                            Some("completed") => PlanState::Done,
                            Some("in_progress") => PlanState::Doing,
                            _ => PlanState::Todo,
                        },
                    })
                    .collect();
                self.sink.plan(plan);
            }
            return;
        }
        if name == "AskUserQuestion" {
            return; // asked through can_use_tool, shown as a question
        }
        let mut step = tool_step(step_id(id), name, input, &self.cwd);
        if let Some(old) = self.steps.get(id) {
            step.started_at = old.started_at;
        }
        self.steps.insert(id.to_string(), step.clone());
        self.sink.step(step);
    }

    fn tool_results(&mut self, m: &Value) {
        let blocks: Vec<&Value> =
            m["message"]["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "tool_result").collect();
        let single = blocks.len() == 1;
        for b in blocks {
            let Some(id) = b["tool_use_id"].as_str() else { continue };
            let Some(mut step) = self.steps.remove(id) else { continue };
            let failed = b["is_error"].as_bool() == Some(true);
            let r = if single { &m["tool_use_result"] } else { &Value::Null };
            let mut text = match &b["content"] {
                Value::String(s) => s.clone(),
                Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"),
                _ => String::new(),
            };
            if text.trim().is_empty() && single {
                let r = &m["tool_use_result"];
                text = match r {
                    Value::String(s) => s.clone(),
                    Value::Object(o) => ["stdout", "stderr", "error", "message"]
                        .iter()
                        .filter_map(|k| o.get(*k).and_then(Value::as_str))
                        .filter(|s| !s.trim().is_empty())
                        .collect::<Vec<_>>()
                        .join("\n"),
                    _ => String::new(),
                };
            }
            if step.parent.is_none() && helpers::is_helper(&step) {
                // HELPERS.md: a sub-agent in the foreground has finished with its answer; one in the background, a
                // background command or a watch has only started, and works on.
                let task = ["agentId", "backgroundTaskId", "taskId"].iter().find_map(|k| r[*k].as_str());
                if let Some(t) = task
                    && let Some(old) = self.tasks.insert(t.to_string(), id.to_string())
                    && old != id
                    && let Some(twin) = self.helpers.remove(&old)
                {
                    // r17-realturns (S2): its task was named before this result tied it to the call, and shown as
                    // a helper of its own that nothing would end: one helper, this call's.
                    self.sink.drop_step(&twin.id);
                }
                let launched = r["status"] == "async_launched"
                    || (r.is_null() && text.chars().take(200).collect::<String>().contains("async_launched"));
                if !failed && (step.background || launched || step.watch) {
                    step.background = true;
                    let step = self.helpers.entry(id.to_string()).or_insert(step).clone();
                    self.sink.step(step);
                    continue;
                }
                step.state = if failed { StepState::Failed } else { StepState::Ok };
                step.ms = Some(now_ms() - step.started_at);
                if step.kind == StepKind::Agent {
                    // r17-subagents: its report without the wrapper Claude Code hands it back in, its totals as fields.
                    let (t, used) = helpers::hand_back(&text);
                    if !t.is_empty() {
                        step.answer = Some(t);
                    }
                    step.used = merge_used(used, r);
                } else if failed && !text.trim().is_empty() {
                    step.answer = Some(text.trim().to_string());
                }
                self.sink.step(step);
                continue;
            }
            step.state = if failed { StepState::Failed } else { StepState::Ok };
            step.ms = Some(now_ms() - step.started_at);
            // HELPERS.md (THREAD-02): the change with its line numbers, as Claude Code applied it.
            if !failed
                && matches!(step.kind, StepKind::Edit | StepKind::Write)
                && let Some(d) = r["structuredPatch"].as_array().and_then(|h| helpers::from_hunks(h))
            {
                helpers::set_diff(&mut step, d);
            }
            if step.kind == StepKind::Run {
                // r17-rerunfix: its exit code, as Codex's and Cursor's run steps carry one (Bash and, on Windows,
                // PowerShell alike: the real run's ping came back `ok` with output and none).
                step.exit_code = command_exit(failed, &text, r);
                let lines: Vec<String> = text.lines().map(str::to_string).collect();
                step.output = Some(lines);
            } else if failed && !text.trim().is_empty() {
                step.detail = Some(one_line(&text));
                // r17-subagents: the whole reason, for the row opened.
                step.answer = Some(text.trim().to_string());
            }
            self.sink.step(step);
        }
    }

    /// A permission request: asked of the person (or answered by a remembered scope) on a task
    /// of its own, so that reading goes on.
    fn control(&mut self, m: &Value) {
        let req = &m["request"];
        if req["subtype"] != "can_use_tool" {
            return;
        }
        let Some(request_id) = m["request_id"].as_str().map(str::to_string) else { return };
        let Some(name) = req["tool_name"].as_str().filter(|n| !n.is_empty()).map(str::to_string) else { return };
        let input = req["input"].clone();
        let sink = self.sink.clone();
        let out = self.input.clone();
        let cwd = self.cwd.clone();
        tokio::spawn(async move {
            let respond = |behavior: Value| {
                out.send(
                    json!({"type":"control_response","response":{"subtype":"success","request_id":request_id,"response":behavior}})
                        .to_string(),
                );
            };
            if name == "AskUserQuestion" {
                // Every question of the call on one card (THREAD-06), each single or any that apply, with words of
                // the person's own beside them and Skip. Claude Code takes each answer as one line of words.
                let qs: Vec<Value> = input["questions"].as_array().cloned().unwrap_or_default();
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
                    multi: q["multiSelect"].as_bool().unwrap_or(false),
                };
                let mut parts: Vec<QuestionPart> = qs.iter().map(part).collect();
                if parts.is_empty() {
                    respond(json!({"behavior":"allow","updatedInput":input}));
                    return;
                }
                let first = parts.remove(0);
                let ask = QuestionAsk {
                    text: first.text,
                    choices: first.choices,
                    allow_text: true,
                    multi: first.multi,
                    header: first.header,
                    more: parts,
                };
                match sink.question(ask).await {
                    Questioned::Answered { answers: given, .. } => {
                        let mut answers = serde_json::Map::new();
                        for (q, a) in qs.iter().zip(given) {
                            answers.insert(q["question"].as_str().unwrap_or("").to_string(), Value::String(a.words()));
                        }
                        let mut updated = input.clone();
                        updated["answers"] = Value::Object(answers);
                        respond(json!({"behavior":"allow","updatedInput":updated}));
                    }
                    Questioned::Skipped => respond(json!({"behavior":"deny","message":crate::cards::SKIPPED})),
                    Questioned::Withdrawn => {
                        respond(json!({"behavior":"deny","message":"The user stopped the agent."}));
                    }
                }
                return;
            }
            let plan = name == "ExitPlanMode";
            match sink.request(ask_for(&name, &input, &cwd)).await {
                // Allowed with a level (a plan approved to build, Full access): the session moves to it at once.
                Asked::Allowed { access: Some(a), .. } if a != Access::Unknown => respond(json!({
                    "behavior":"allow","updatedInput":input,
                    "updatedPermissions":[{"type":"setMode","mode":permission_mode(a),"destination":"session"}],
                })),
                Asked::Allowed { .. } => respond(json!({"behavior":"allow","updatedInput":input})),
                Asked::Denied { note } => {
                    let message = match (note.filter(|n| !n.trim().is_empty()), plan) {
                        (Some(n), true) => format!("The user wants changes to the plan before you build. They said: {n}"),
                        (None, true) => "The user wants to keep planning.".to_string(),
                        (Some(n), false) => format!("The user denied this. They said: {n}"),
                        (None, false) => "The user denied this.".to_string(),
                    };
                    respond(json!({"behavior":"deny","message":message}));
                }
                Asked::Withdrawn => respond(json!({"behavior":"deny","message":"The user stopped the agent."})),
            }
        });
    }
}

/// Round 9, lane spend (AGENTS-14): the tokens a message's context held, as Lumen counts them: its input, read from
/// the cache and written to it.
pub fn context_used(usage: &Value) -> Option<u64> {
    let n: u64 = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"]
        .iter()
        .filter_map(|k| usage[k].as_u64())
        .sum();
    (n > 0).then_some(n)
}

// A helper can have a larger window than the model writing the reply.
fn reported_window(usage: &Value, active: Option<&str>) -> Option<u64> {
    let entries = usage.as_object()?;
    let selected = active.and_then(|id| entries.get(id).or_else(|| entries.get(id.trim_end_matches("[1m]"))));
    let selected = selected.or_else(|| if entries.len() == 1 { entries.values().next() } else { None })?;
    selected["contextWindow"].as_u64().filter(|n| *n > 0)
}

/// A single-model result's reported window.
#[cfg(test)]
pub fn context_window(model_usage: &Value) -> Option<u64> {
    reported_window(model_usage, None)
}

/// A result's `usage` added to the run's: each result counts what its own part used.
pub fn add_result(used: &mut Spent, usage: &Value) {
    let add = |was: Option<u64>, v: &Value| match v.as_u64() {
        Some(n) => Some(was.unwrap_or(0) + n),
        None => was,
    };
    used.input = add(used.input, &usage["input_tokens"]);
    used.output = add(used.output, &usage["output_tokens"]);
    used.cache_read = add(used.cache_read, &usage["cache_read_input_tokens"]);
    used.cache_write = add(used.cache_write, &usage["cache_creation_input_tokens"]);
}

#[cfg(test)]
mod tests {
    /// R25-WAKE.md: Claude Code's child is given the tool time limit unless she set her own.
    #[test]
    fn the_child_gets_the_tool_time_limit_unless_she_set_one() {
        assert_eq!(call_time_env(|_| false), vec![("MCP_TOOL_TIMEOUT".to_string(), Some("100000000".to_string()))]);
        assert!(call_time_env(|k| k == "MCP_TOOL_TIMEOUT").is_empty(), "her own value stands");
        let ms: u64 = super::TOOL_TIMEOUT_DEFAULT_MS.parse().unwrap();
        assert!(ms >= crate::tools::hand::CALL_SECS * 1000, "it covers Lumen's longest call");
    }

    use super::*;

    #[test]
    fn tools_become_steps() {
        let s = tool_step(
            "t1".into(),
            "Edit",
            &json!({"file_path":"/w/src/a.rs","old_string":"a\nb","new_string":"a\nB\nc"}),
            "/w",
        );
        assert_eq!((s.kind, s.path.as_deref(), s.add, s.del), (StepKind::Edit, Some("src/a.rs"), Some(2), Some(1)));
        let s = tool_step("t2".into(), "Bash", &json!({"command":"npm test","description":"Run the tests"}), "/w");
        assert_eq!(
            (s.kind, s.command.as_deref(), s.detail.as_deref()),
            (StepKind::Run, Some("npm test"), Some("Run the tests"))
        );
        // r17-realturns (C1w): Claude Code's PowerShell on Windows is a command, on its step and on her card.
        let ps = json!({"command":"ping -n 25 127.0.0.1","description":"Ping localhost 25 times"});
        let s = tool_step("t2w".into(), "PowerShell", &ps, r"B:\p");
        assert_eq!((s.kind, s.command.as_deref(), s.detail.as_deref()), (StepKind::Run, Some("ping -n 25 127.0.0.1"), Some("Ping localhost 25 times")));
        let a = ask_for("PowerShell", &ps, r"B:\p");
        assert_eq!((a.tool, a.command.as_deref(), a.reason.as_deref(), a.title), (Some(RequestTool::Run), Some("ping -n 25 127.0.0.1"), Some("Ping localhost 25 times"), None));
        // r17-rerunfix: its exit code (the real ping came back `ok` with output and none).
        assert_eq!(command_exit(false, "Lost = 0", &json!({"stdout":"Lost = 0","stderr":"","interrupted":false})), Some(0));
        assert_eq!(command_exit(true, "Exit code 2\nnope", &Value::Null), Some(2));
        assert_eq!(command_exit(true, "  Exit code -1", &Value::Null), Some(-1));
        assert_eq!(command_exit(false, "", &json!({"exitCode": 3})), Some(3));
        assert_eq!(command_exit(false, "", &json!({"interrupted": true})), None);
        assert_eq!(command_exit(true, "The user doesn't want to proceed with this tool use.", &Value::Null), None);
        let s = tool_step("t3".into(), "mcp__github__get_issue", &json!({}), "/w");
        assert_eq!((s.kind, s.title.as_deref()), (StepKind::Tool, Some("mcp__github__get_issue")));
        assert_eq!(short_path("C:\\w\\a.rs", "C:\\w"), "a.rs");
        #[cfg(windows)]
        {
            assert_eq!(short_path(r"\\?\C:\w\src/a.rs", r"C:\w"), "src/a.rs");
            assert_eq!(short_path("c:/w/a.rs", r"\\?\C:\w\"), "a.rs");
            assert_eq!(short_path(r"\\?\D:\x\a.rs", r"C:\w"), r"D:\x\a.rs");
            assert_eq!(short_path(r"C:\wx\a.rs", r"C:\w"), r"C:\wx\a.rs");
        }
        assert_eq!(step_id("toolu_01:x"), "toolu_01_x");
    }

    #[test]
    fn limits_become_usage() {
        let w = usage_windows(
            &json!({"status":"allowed","rateLimitType":"five_hour","utilization":0.25,"resetsAt":1900000000}),
        );
        assert_eq!(
            w,
            vec![UsageWindow {
                name: UsageWindowName::FiveHours,
                used_pct: 25.0,
                resets_at: Some(1_900_000_000_000),
                model: None,
                group: None,
                group_models: vec![],
            }]
        );
        let w = usage_windows(&json!({"unifiedWindows":{
            "seven_day_opus":{"utilization":0.9,"resetsAt":1900000000},
            "seven_day":{"utilization":0.5},
            "seven_day_oauth_apps":{"utilization":0.1},
            "five_hour":{"utilization":0.25}
        }}));
        let got: Vec<_> = w.iter().map(|w| (w.name, w.used_pct, w.model.as_deref())).collect();
        assert_eq!(
            got,
            vec![
                (UsageWindowName::FiveHours, 25.0, None),
                (UsageWindowName::Week, 50.0, None),
                (UsageWindowName::Week, 90.0, Some("opus"))
            ]
        );
        assert_eq!(w[2].resets_at, Some(1_900_000_000_000));
        // One event for one model's week alone.
        let w = usage_windows(&json!({"rateLimitType":"seven_day_sonnet","utilization":0.4}));
        assert_eq!((w[0].name, w[0].model.as_deref()), (UsageWindowName::Week, Some("sonnet")));
    }

    #[test]
    fn signed_out_words() {
        assert!(signed_out("Invalid API key · Please run /login"));
        assert!(!signed_out("all good"));
    }
}

#[test]
fn compact_window_uses_the_lead_model() {
    let usage = json!({"lead":{"contextWindow":200000}, "helper":{"contextWindow":1000000}});
    assert_eq!(reported_window(&usage, Some("lead")), Some(200000));
    assert_eq!(reported_window(&usage, Some("helper")), Some(1000000));
    assert_eq!(reported_window(&usage, Some("unknown")), None);
}
