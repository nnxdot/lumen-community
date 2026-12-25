//! OpenCode 2, driven as today's Lumen drives it (`Server/lumen-server.py`, `LineRun`, `OpenCodeParser`,
//! `opencode_standalone`, `opencode_ask_through_lumen`): one `opencode run --format json --thinking --standalone`
//! process per message, its message on standard input, the session continued with `-s` (and forked with `--fork`),
//! the model as `-m provider/model#variant`. The access level is held by permission settings for that run alone, in
//! `OPENCODE_CONFIG_CONTENT` (which OpenCode 2 reads only with `--standalone`), never in a file of the person's or the
//! project's: Plan denies edits and commands; Auto-edit allows edits and makes commands ask; Auto allows both (OpenCode
//! has no reviewer of its own); Full access adds `--auto`. OpenCode's own question tool is denied at every level, as
//! `opencode run` cancels every question it raises.
//!
//! `opencode run` has nobody to ask, so a command that asks at Auto-edit is refused. The driver makes that refusal a
//! request of the person's: when they allow it, the same reply goes on in the same session with exactly that command
//! allowed in the run's settings, and OpenCode is told so (AGENTS-A.md, "Requests"). Nothing else is widened.
//!
//! Every shape read here comes from today's Lumen's parser, its tests and fakes, or from OpenCode's documentation as
//! remembered; none was seen from a real `opencode` by this engine. The report lists each.
//!
//! r16-opencode: a turn now goes through OpenCode's own server first (`opencode_server.rs`, `serve_run` below), as
//! OpenCode's TUI and T3 Code drive it: a message sent while it works goes into the running reply (OpenCode's
//! `delivery: "steer"`), a command that asks at Auto-edit is a real request OpenCode waits on, and Stop interrupts the
//! reply in place. Where the server will not start, the turn runs `opencode run` as before (said once), and OpenCode
//! is then not offered Send now. In both, OpenCode's own retry status shows in the thread, and a long silence says
//! that the reply waits on OpenCode.

use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::Duration,
};

use lumen_proto::*;
use serde_json::{Value, json};

use super::{
    AgentDriver, Ask, Asked, BoxFuture, QuestionAsk, Questioned, RunCtx, RunOutcome, RunSink,
    child::AgentChild,
    opencode_server::{self as server, Server},
    claude::{signed_out, step_id},
    cursor::{last_line, output_lines, plan_rows, step_for, tool_input, tool_name},
    describe, one_line,
};
use crate::{probe::Found, proc::Search, util::now_ms};

pub struct OpenCode;

/// The levels Lumen can rank, to pick the nearest variant a model has (Lumen's `Catalog.EFFORT_LEVELS`).
pub const EFFORT_ORDER: [&str; 6] = ["minimal", "low", "medium", "high", "xhigh", "max"];
/// How many times one reply goes on after the person allowed what OpenCode was refused.
const MAX_ROUNDS: usize = 3;

/// Each model's variants, as the last probe of that program read them (its path and `provider/model` -> its variants).
type Variants = HashMap<(std::path::PathBuf, String), Vec<String>>;

fn variants() -> &'static Mutex<Variants> {
    static V: OnceLock<Mutex<Variants>> = OnceLock::new();
    V.get_or_init(Default::default)
}

/// The model as OpenCode takes it with an effort (Lumen's `opencode_model`): `provider/model#variant`, with only a
/// variant the model has: the thread's, else the nearest one Lumen can rank. A model with none, one the probe did not
/// list, one already written with a variant, or no effort chosen: the model alone, at OpenCode's own default.
pub fn model_arg(model: &str, effort: Option<&str>, levels: Option<&[String]>) -> String {
    let (Some(effort), Some(levels)) = (effort, levels) else { return model.to_string() };
    if levels.is_empty() || model.contains('#') {
        return model.to_string();
    }
    if levels.iter().any(|l| l == effort) {
        return format!("{model}#{effort}");
    }
    let rank = |l: &str| EFFORT_ORDER.iter().position(|x| *x == l);
    let Some(want) = rank(effort) else { return model.to_string() };
    let best = levels.iter().filter_map(|l| rank(l).map(|r| (r.abs_diff(want), l))).min_by_key(|(d, _)| *d);
    match best {
        Some((_, l)) => format!("{model}#{l}"),
        None => model.to_string(),
    }
}

/// A JSON object whose keys keep their order (OpenCode reads a permission's patterns in order, the last that matches
/// winning; serde_json's map would sort them).
enum J {
    S(String),
    M(Vec<(String, J)>),
    /// A number or `true`/`false`, written as it is.
    R(&'static str),
    /// Any JSON value, written as it is (TOOLS.md: her own MCP servers).
    V(Value),
}

impl J {
    fn s(v: &str) -> J {
        J::S(v.to_string())
    }
    fn write(&self, out: &mut String) {
        match self {
            J::S(s) => out.push_str(&Value::String(s.clone()).to_string()),
            J::R(r) => out.push_str(r),
            J::V(v) => out.push_str(&v.to_string()),
            J::M(m) => {
                out.push('{');
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&Value::String(k.clone()).to_string());
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
        }
    }
}

/// Whether OpenCode's rules can name this command exactly: they read `*` and `?` as wildcards.
pub fn nameable(command: &str) -> bool {
    !command.contains(['*', '?']) && !command.trim().is_empty()
}

/// The permission settings for a level: `allowed` are commands the person allowed in this reply (at Auto-edit),
/// `folders` the folders of files Lumen handed the agent, which OpenCode would otherwise refuse as outside the project.
fn permission(access: Access, allowed: &[String], folders: &[String]) -> J {
    let mut p: Vec<(String, J)> = match access {
        // A level this engine does not know is never run; were it reached, it is the narrowest, never Full access.
        Access::Plan | Access::Unknown => vec![("edit".into(), J::s("deny")), ("bash".into(), J::s("deny"))],
        Access::AcceptEdits => {
            let bash = if allowed.is_empty() {
                J::s("ask")
            } else {
                let mut m = vec![("*".to_string(), J::s("ask"))];
                m.extend(allowed.iter().filter(|c| nameable(c)).map(|c| (c.clone(), J::s("allow"))));
                J::M(m)
            };
            vec![("edit".into(), J::s("allow")), ("bash".into(), bash)]
        }
        Access::Auto => vec![("edit".into(), J::s("allow")), ("bash".into(), J::s("allow"))],
        Access::FullAccess => vec![],
    };
    p.push(("question".into(), J::s("deny")));
    if access != Access::FullAccess && !folders.is_empty() {
        let sep = if cfg!(windows) { "\\*" } else { "/*" };
        let dirs =
            folders.iter().map(|f| (format!("{}{sep}", f.trim_end_matches(['/', '\\'])), J::s("allow"))).collect();
        p.push(("external_directory".into(), J::M(dirs)));
    }
    J::M(p)
}

/// `OPENCODE_CONFIG_CONTENT` for a run: the level's permission settings at the top and again for OpenCode's `build`
/// agent (the one `opencode run` runs when not told one), and the question tool denied to its `plan` agent too. An
/// agent's own rules come after the top-level ones and the run's config is read last, so a rule a repository's
/// `opencode.json` gives `build` cannot undo the thread's level.
///
/// A bot's job (BOTS.md) gets Lumen's tools here too, as OpenCode's remote MCP server `lumen` for this run alone (as
/// today's Lumen gives them), out of Code Mode so they are tools of their own (`lumen_list_threads`), under a long
/// time-out (`ask_bot` waits up to 10 minutes). Never in OpenCode's own config files.
pub fn config(access: Access, allowed: &[String], folders: &[String], tools: Option<&str>) -> String {
    config_with(access, allowed, folders, tools, vec![])
}

/// `config` with her own MCP servers for a thread's run (TOOLS.md), beside Lumen's.
pub fn config_with(
    access: Access,
    allowed: &[String],
    folders: &[String],
    tools: Option<&str>,
    servers: Vec<(String, serde_json::Value)>,
) -> String {
    let mut c = vec![
        ("permission".into(), permission(access, allowed, folders)),
        (
            "agent".into(),
            J::M(vec![
                ("build".into(), J::M(vec![("permission".into(), permission(access, allowed, folders))])),
                ("plan".into(), J::M(vec![("permission".into(), J::M(vec![("question".into(), J::s("deny"))]))])),
            ]),
        ),
    ];
    if let Some(url) = tools {
        let lumen = J::M(vec![
            ("type".into(), J::s("remote")),
            ("url".into(), J::s(url)),
            ("enabled".into(), J::R("true")),
            ("timeout".into(), J::R("1800000")),
            ("codemode".into(), J::R("false")),
        ]);
        let mut mcp = vec![("lumen".into(), lumen)];
        for (name, s) in &servers {
            mcp.push((name.clone(), J::V(s.clone())));
        }
        c.push(("mcp".into(), J::M(mcp)));
    } else if !servers.is_empty() {
        c.push(("mcp".into(), J::M(servers.iter().map(|(n, s)| (n.clone(), J::V(s.clone()))).collect())));
    }
    let mut out = String::new();
    J::M(c).write(&mut out);
    out
}

/// The command line for a run. The message is not on it: `opencode run` reads it from standard input when none is.
pub fn args(access: Access, model: Option<&str>, session: Option<&str>, fork: bool) -> Vec<String> {
    let mut a: Vec<String> = ["run", "--format", "json", "--thinking"].iter().map(|s| s.to_string()).collect();
    if access == Access::FullAccess {
        a.push("--auto".into());
    }
    a.push("--standalone".into());
    if let Some(m) = model {
        a.extend(["-m".into(), m.to_string()]);
    }
    if let Some(s) = session {
        a.extend(["-s".into(), s.to_string()]);
        if fork {
            a.push("--fork".into());
        }
    }
    a
}

/// "opencode v2.2.6" or "2.2.6" -> "2.2.6".
pub fn version_of(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let v = line.rsplit(' ').next()?.trim_start_matches('v').to_string();
    v.chars().next().is_some_and(|c| c.is_ascii_digit()).then_some(v)
}

/// OpenCode before 2 reads its config without `--standalone`, and refuses that option: too old here.
pub fn too_old(version: &str) -> bool {
    version.split('.').next().and_then(|m| m.parse::<u32>().ok()).is_some_and(|m| m < 2)
}

impl AgentDriver for OpenCode {
    fn id(&self) -> &str {
        "opencode"
    }

    fn detect(&self, search: &Search) -> BoxFuture<Agent> {
        let search = search.clone();
        Box::pin(async move {
            let (name, mark, access) = describe("opencode");
            let found = search.find("opencode");
            let version = match &found {
                Some(p) => {
                    let (exe, mut pre) = crate::proc::launch(p);
                    pre.push("--version".into());
                    let pre: Vec<&str> = pre.iter().map(String::as_str).collect();
                    crate::proc::output(&exe, &pre, Duration::from_secs(10)).await
                }
                None => None,
            };
            let version = version.and_then(|v| version_of(&v));
            let problem = match (&found, &version) {
                (None, _) => None,
                (Some(_), None) => Some(AgentProblem::FailedToStart),
                (Some(_), Some(v)) if too_old(v) => Some(AgentProblem::TooOld),
                _ => None,
            };
            Agent {
                id: "opencode".into(),
                name: name.into(),
                mark: mark.into(),
                installed: found.is_some(),
                problem,
                version,
                models: vec![],
                default_model: None,
                efforts: None,
                access,
                can: abilities_for(found.as_deref()),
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
        if let Some(refused) = super::refuse_unknown(&ctx) {
            return Box::pin(async move { refused });
        }
        Box::pin(run(ctx, sink))
    }
}

/// r16-opencode: OpenCode is told while it works only through its own server: where this program's server would
/// not start, Send now is not offered for it.
pub fn abilities_for(program: Option<&std::path::Path>) -> Vec<AgentAbility> {
    let mut can = super::abilities("opencode");
    if !serve_wanted(program) {
        can.retain(|a| *a != AgentAbility::Steer);
    }
    can
}

/// Whether a turn tries OpenCode's server first: not where it would not start for this program, nor with
/// `LUMEN_NEXT_OPENCODE_SERVE=0` (a way back to `opencode run` alone).
fn serve_wanted(program: Option<&std::path::Path>) -> bool {
    std::env::var("LUMEN_NEXT_OPENCODE_SERVE").as_deref() != Ok("0")
        && program.is_none_or(|p| server::refused_for(p).is_none())
}

/// How long OpenCode may say nothing before the thread says its reply waits on OpenCode (tests set
/// `LUMEN_NEXT_OPENCODE_QUIET_MS`).
fn quiet_wait() -> Duration {
    std::env::var("LUMEN_NEXT_OPENCODE_QUIET_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .map(Duration::from_millis)
        .unwrap_or(Duration::from_secs(60))
}

fn fail(message: impl Into<String>, exit_code: Option<i32>, log: Vec<String>) -> RunOutcome {
    RunOutcome::Failed(Failure { message: message.into(), exit_code, log: (!log.is_empty()).then_some(log) })
}

/// What OpenCode is told when the person allowed what it was refused.
pub fn allowed_text(commands: &[String]) -> String {
    let list: Vec<String> = commands.iter().map(|c| format!("- `{c}`")).collect();
    format!(
        "You were refused these commands at this access level, and the person has now allowed them:\n{}\n\nRun them now if you still need them, then carry on with the task.",
        list.join("\n")
    )
}

/// The folders outside the project OpenCode is let into: the attachments' folders, and (r20-mentions) a project named
/// with "@" at Plan, where its edits and commands are denied, so it only reads there.
pub fn folders_for(ctx: &RunCtx) -> Vec<String> {
    let mut v: Vec<String> =
        crate::attach::folders(&ctx.attachments).iter().map(|d| crate::proc::display_path(d)).collect();
    v.extend(
        crate::mention_kinds::dirs_for_start("opencode", ctx.access, &ctx.read_dirs)
            .iter()
            .map(|d| crate::proc::display_path(d)),
    );
    v
}

async fn run(ctx: RunCtx, sink: RunSink) -> RunOutcome {
    let Some(program) = ctx.search.find("opencode") else {
        return fail("OpenCode is not installed", None, vec![]);
    };
    let model = ctx.model.as_deref().map(|m| {
        let v = variants().lock().unwrap_or_else(|p| p.into_inner());
        model_arg(m, ctx.effort.as_deref(), v.get(&(program.clone(), m.to_string())).map(Vec::as_slice))
    });
    let folders = folders_for(&ctx);
    if serve_wanted(Some(&program)) {
        match serve_run(&ctx, &sink, &program, model.as_deref(), &folders).await {
            Ok(outcome) => return outcome,
            Err(why) if sink.control().is_some() => {
                return fail(format!("OpenCode could not open the server for compaction: {why}"), None, vec![]);
            }
            Err(why) => {
                // Said once: from here this program's turns run `opencode run`, and Send now is not offered.
                if server::mark_refused(&program, &why) {
                    let mut s = Step::new(sink.step_id(), StepKind::Tool, now_ms());
                    s.title = Some("OpenCode's own server".into());
                    s.detail = Some(crate::util::cap_chars(
                        &format!(
                            "OpenCode's server did not start ({}), so Lumen runs `opencode run` for it. A message sent while it works now waits for the end of its reply.",
                            one_line(&why)
                        ),
                        DETAIL_CHARS,
                    ));
                    s.state = StepState::Ok;
                    s.ms = Some(0);
                    sink.step(s);
                }
                sink.abilities("opencode", abilities_for(Some(&program)));
            }
        }
    }
    sink.offer_compact(false);
    if sink.control().is_some() {
        return fail("Compaction requires OpenCode’s server.", None, vec![]);
    }
    line_run(ctx, sink, program, model, folders).await
}

/// r16-opencode: the turn as `opencode run` plays it (the way before OpenCode's server, and its fallback).
async fn line_run(
    ctx: RunCtx,
    sink: RunSink,
    program: std::path::PathBuf,
    model: Option<String>,
    folders: Vec<String>,
) -> RunOutcome {
    let mut p = Parser::new(sink.clone(), &ctx);
    let mut allowed: Vec<String> = Vec::new();
    // r17-agents: pictures go as files of the message (`-f`), not named in its words.
    let mut message = ctx.prompt_text(true, ctx.session.is_none(), false);
    let pictures = ctx.picture_paths();
    let mut session = ctx.session.clone();
    let mut fork = ctx.fork_session;
    for round in 0..=MAX_ROUNDS {
        let env = vec![
            ("CLAUDECODE".to_string(), None),
            ("CLAUDE_CODE_ENTRYPOINT".to_string(), None),
            (
                "OPENCODE_CONFIG_CONTENT".to_string(),
                Some(config_with(
                    ctx.access,
                    &allowed,
                    &folders,
                    ctx.tools.as_ref().map(|t| t.url.as_str()).or(ctx.thread_tools.as_deref()),
                    crate::tools::hand::opencode(&ctx),
                )),
            ),
            ("LUMEN_NEXT_THREAD".to_string(), Some(ctx.thread_id.clone())),
        ];
        let mut argv = args(ctx.access, model.as_deref(), session.as_deref(), fork);
        for p in &pictures {
            argv.extend(["-f".into(), p.to_string_lossy().into_owned()]);
        }
        let mut child = match AgentChild::start_for(&ctx, &program, &argv, &ctx.cwd, &env).await {
            Ok(c) => c,
            Err(e) => {
                sink.problem("opencode", AgentProblem::FailedToStart);
                return fail(format!("OpenCode did not start: {e}"), None, vec![]);
            }
        };
        child.send(std::mem::take(&mut message));
        child.close_input();
        // r14 (docs/TURNS.md): OpenCode's last step said it finished; a program that has not left a little after
        // that (a server it started for its tools keeping it alive) is ended, and the turn ends as it said.
        let mut finished_at: Option<tokio::time::Instant> = None;
        let mut left = false;
        let mut heard = tokio::time::Instant::now();
        let mut said_quiet = false;
        loop {
            let deadline = finished_at.map(|t| t + super::line_turn::LINGER);
            let quiet_at = heard + quiet_wait();
            tokio::select! {
                line = child.next_line() => match line {
                    Some(l) => {
                        heard = tokio::time::Instant::now();
                        said_quiet = false;
                        p.line(&l);
                        // A line after its last step (a tool call, more text, another step) means it goes on: the
                        // count starts again at its next last step. A tool call still open never ends it.
                        finished_at = if p.finished && p.steps.is_empty() && p.background.is_empty() {
                            finished_at.or_else(|| Some(tokio::time::Instant::now()))
                        } else { None };
                    }
                    None => break,
                },
                _ = ctx.stopped() => {
                    child.stop(Duration::from_secs(2)).await;
                    p.end_open(StepState::Stopped);
                    return RunOutcome::Stopped;
                }
                _ = async { tokio::time::sleep_until(deadline.unwrap()).await }, if deadline.is_some() => {
                    child.stop(Duration::from_secs(2)).await;
                    left = true;
                    break;
                }
                // r16-opencode: a long silence says the reply waits on OpenCode (with Stop and another model).
                _ = tokio::time::sleep_until(quiet_at), if !said_quiet && !p.waiting => {
                    said_quiet = true;
                    p.say_quiet(quiet_since(heard));
                }
            }
        }
        let code = if left { Some(0) } else { child.finish().await };
        let log = child.stderr_lines(50);
        if code != Some(0) || p.error.is_some() {
            p.end_open(StepState::Stopped);
            let text = p
                .error
                .take()
                .or_else(|| last_line(&log))
                .unwrap_or_else(|| "OpenCode stopped without saying why".into());
            if signed_out(&text) || log.iter().any(|l| signed_out(l)) {
                sink.problem("opencode", AgentProblem::NotSignedIn);
            }
            return fail(text, code, log);
        }
        // The JSON CLI waits for the whole job tree but doesn't print individual synthetic reports.
        p.end_open(StepState::Ok);
        // What OpenCode was refused and the person was asked about: the reply waits for their answers.
        let mut newly = Vec::new();
        for (command, ask) in std::mem::take(&mut p.asks) {
            let answer = tokio::select! {
                a = ask => a.unwrap_or(Asked::Withdrawn),
                _ = ctx.stopped() => return RunOutcome::Stopped,
            };
            match answer {
                Asked::Allowed { .. } => newly.push(command),
                Asked::Withdrawn if ctx.is_stopped() => return RunOutcome::Stopped,
                _ => {}
            }
        }
        if newly.is_empty() || round == MAX_ROUNDS {
            return RunOutcome::Done;
        }
        let Some(s) = p.session.clone() else { return RunOutcome::Done };
        message = allowed_text(&newly);
        allowed.extend(newly);
        session = Some(s);
        fork = false;
        p.gap = true;
    }
    RunOutcome::Done
}

/// When something last came, in the engine's clock, from when it came on tokio's.
fn quiet_since(heard: tokio::time::Instant) -> lumen_proto::Time {
    now_ms() - heard.elapsed().as_millis() as i64
}

/// r16-opencode: a turn through OpenCode's own server. `Err` with the reason only when the server would not start
/// (nothing was sent: the turn then runs `opencode run`); once it took the message, every end is the turn's own.
async fn serve_run(
    ctx: &RunCtx,
    sink: &RunSink,
    program: &std::path::Path,
    model: Option<&str>,
    folders: &[String],
) -> Result<RunOutcome, String> {
    let mut env = vec![
        ("CLAUDECODE".to_string(), None),
        ("CLAUDE_CODE_ENTRYPOINT".to_string(), None),
        (
            "OPENCODE_CONFIG_CONTENT".to_string(),
            Some(server_config(
                ctx.tools.as_ref().map(|t| t.url.as_str()).or(ctx.thread_tools.as_deref()),
                crate::tools::hand::opencode(ctx),
            )),
        ),
        ("LUMEN_NEXT_THREAD".to_string(), Some(ctx.thread_id.clone())),
    ];
    env.extend(ctx.search.instance_env());
    // Lumen's tools at an address of this run's own: no other turn has these settings.
    let reusable = ctx.tools.is_none() && ctx.thread_tools.is_none();
    let lease = server::acquire(program, &quiet_folder(&ctx.home), &env, reusable).await?;
    let srv = lease.0.clone();
    let mut events = srv.events().await?;
    // Its first event says the stream is open (`server.connected`); what comes after it is not missed.
    match tokio::time::timeout(Duration::from_secs(10), events.recv()).await {
        Ok(Some(v)) if v["type"] == "server.connected" => {}
        Ok(Some(_)) => {}
        _ => return Err("its event stream did not open".into()),
    }
    let out = serve_turn(ctx, sink, &srv, &mut events, model, folders).await;
    drop(lease);
    Ok(out)
}

/// r17-agents: the message as OpenCode 2's `session.prompt` takes it: its words, and each picture as a file of the
/// prompt, so the model sees it. r17-realagents (O1): OpenCode 2.4.2 refused `{data, mime, source: inline, name}` with
/// "Missing key at [\"files\"][0][\"uri\"]": each file is its address, the bytes as a `data:` URL, with its type and
/// name (the shape of OpenCode's documented file parts: `mime` and an address, `source` optional and only for files
/// and symbols in the project).
pub fn prompt_body(text: String, ctx: &RunCtx) -> Value {
    let files: Vec<Value> = ctx
        .pictures()
        .into_iter()
        .map(|(name, mime, data)| json!({"uri": format!("data:{mime};base64,{data}"), "mime": mime, "name": name}))
        .collect();
    if files.is_empty() { json!({"text": text}) } else { json!({"text": text, "files": files}) }
}

/// Session ids in a path are OpenCode's own (`ses_…`); anything else is refused rather than put in a path.
fn path_id(id: &str) -> Option<&str> {
    (!id.is_empty() && id.len() <= 200 && id.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))).then_some(id)
}

/// The words of an error OpenCode's API answered with.
fn api_error(code: u16, v: &Value) -> String {
    v["message"]
        .as_str()
        .or(v["error"]["message"].as_str())
        .or(v["data"]["message"].as_str())
        .map(str::to_string)
        .unwrap_or_else(|| format!("OpenCode's server answered {code}"))
}

async fn serve_turn(
    ctx: &RunCtx,
    sink: &RunSink,
    srv: &std::sync::Arc<Server>,
    events: &mut tokio::sync::mpsc::UnboundedReceiver<Value>,
    model: Option<&str>,
    folders: &[String],
) -> RunOutcome {
    let cwd = crate::proc::display_path(&ctx.cwd);
    let can_compact = srv.supports_compact().await;
    if sink.control().is_some() {
        let Some(sid) = ctx.session.as_deref().and_then(path_id).filter(|_| can_compact && !ctx.fork_session) else {
            sink.offer_compact(false);
            return fail("OpenCode does not support compacting this session.", None, vec![]);
        };
        // Never recreate a missing session, interrupt another turn to start a
        // compact, or send a normal prompt if the native operation is refused.
        match srv.call("GET", "/api/session/active", None).await {
            Ok((200, v)) if v["data"].is_object() && v["data"].get(sid).is_none() => {}
            _ => return fail("OpenCode could not confirm that this session is idle.", None, vec![]),
        }
        let mut parser = Parser::new(sink.clone(), ctx);
        let request = match srv.call("POST", &format!("/api/session/{sid}/compact"), Some(&json!({}))).await {
            Ok((200, v)) if v["data"]["sessionID"] == sid && v["data"]["id"].is_string() => v["data"]["id"].clone(),
            Ok((code, v)) => return fail(api_error(code, &v), None, vec![]),
            Err(e) => return fail(e, None, vec![]),
        };
        sink.compacting(true);
        let mut started = false;
        let deadline = tokio::time::sleep(Duration::from_secs(600));
        tokio::pin!(deadline);
        loop {
            tokio::select! {
                _ = ctx.stopped() => {
                    if started {
                        let _ = srv.call("POST", &format!("/api/session/{sid}/interrupt"), None).await;
                    } else if let Some(id) = request.as_str().and_then(path_id) {
                        let _ = srv.call("DELETE", &format!("/api/session/{sid}/inbox/{id}"), None).await;
                    }
                    return RunOutcome::Stopped;
                }
                _ = &mut deadline => return RunOutcome::Done, // unconfirmed
                event = events.recv() => {
                    let Some(ev) = event else { return RunOutcome::Done };
                    let d = &ev["data"];
                    if d["sessionID"] != sid { continue; }
                    match ev["type"].as_str().unwrap_or("") {
                        "session.compaction.started" => started = d["inputID"] == request,
                        "session.compaction.ended" if started && d["reason"] == "manual" => {
                            parser.finished_step(d);
                            sink.compacted(None);
                            return RunOutcome::Done;
                        }
                        "session.compaction.failed" if started || d["inputID"] == request => {
                            parser.finished_step(d);
                            return fail(api_error(400, d), None, vec![]);
                        }
                        "session.inbox.cancelled" if d["inboxID"] == request => return RunOutcome::Stopped,
                        "session.execution.interrupted" | "session.execution.failed" | "session.execution.succeeded" => return RunOutcome::Done,
                        _ => {}
                    }
                }
            }
        }
    }
    let rules = server::rules(ctx.access, folders);
    let create = || async {
        let body = json!({"location": {"directory": cwd}, "permissions": rules, "metadata": {"lumenThread": ctx.thread_id}});
        match srv.call("POST", "/api/session", Some(&body)).await {
            Ok((200, v)) => v["data"]["id"].as_str().map(str::to_string).ok_or_else(|| "OpenCode made no session".to_string()),
            Ok((code, v)) => Err(api_error(code, &v)),
            Err(e) => Err(e),
        }
    };
    // The session: the thread's own (a session `opencode run` made carries on too), its fork, or a new one.
    let mut fresh = false;
    let session = match ctx.session.as_deref().and_then(path_id) {
        Some(s) => match srv.call("GET", &format!("/api/session/{s}"), None).await {
            Ok((200, _)) if ctx.fork_session => match srv.call("POST", &format!("/api/session/{s}/fork"), Some(&json!({}))).await {
                Ok((200, v)) => v["data"]["id"].as_str().map(str::to_string).ok_or_else(|| "OpenCode made no fork".to_string()),
                Ok((code, v)) => Err(api_error(code, &v)),
                Err(e) => Err(e),
            },
            Ok((200, _)) => Ok(s.to_string()),
            Ok((404, _)) => {
                fresh = true;
                create().await
            }
            Ok((code, v)) => Err(api_error(code, &v)),
            Err(e) => Err(e),
        },
        None => create().await,
    };
    let sid = match session {
        Ok(s) => s,
        Err(e) => return fail(format!("OpenCode did not open its session: {e}"), None, vec![]),
    };
    sink.session(&sid);
    sink.offer_compact(can_compact);
    // The thread's level now, whatever the session was made at (`opencode run`'s sessions have no rules of their
    // own; a level changed since is the session's from this turn).
    if let Err(e) = patch(srv, &sid, &json!({"permissions": rules})).await {
        return fail(format!("OpenCode did not take this thread's access level: {e}"), None, vec![]);
    }
    if let Some(r) = model.and_then(server::model_ref)
        && let Err(e) = post_ok(srv, &format!("/api/session/{sid}/model"), &json!({"model": r})).await
    {
        return fail(format!("OpenCode did not take the model {}: {e}", model.unwrap_or_default()), None, vec![]);
    }
    // r16-opencode, cause (b): Lumen runs one turn of a thread at a time, so a reply still running in this session
    // is one an earlier turn left (its program ended without ending it). It is interrupted first, or this message
    // would wait behind it.
    if let Ok((200, v)) = srv.call("GET", "/api/session/active", None).await
        && v["data"].get(&sid).is_some()
    {
        let _ = srv.call("POST", &format!("/api/session/{sid}/interrupt"), None).await;
        let _ = tokio::time::timeout(Duration::from_secs(3), async {
            while let Some(e) = events.recv().await {
                if e["data"]["sessionID"] == sid.as_str()
                    && matches!(e["type"].as_str(), Some("session.execution.interrupted" | "session.execution.succeeded" | "session.execution.failed"))
                {
                    break;
                }
            }
        })
        .await;
    }
    let mut p = Parser::new(sink.clone(), ctx);
    p.server = true;
    p.session = Some(sid.clone());
    let message = ctx.prompt_text(true, ctx.session.is_none() || fresh, fresh);
    let mut pending: std::collections::HashSet<String> = Default::default();
    let first = match srv.call("POST", &format!("/api/session/{sid}/prompt"), Some(&prompt_body(message, ctx))).await {
        Ok((200, v)) => v["data"]["id"].as_str().map(str::to_string),
        Ok((code, v)) => return fail(format!("OpenCode did not take the message: {}", api_error(code, &v)), None, vec![]),
        Err(e) => return fail(format!("OpenCode did not take the message: {e}"), None, vec![]),
    };
    if let Some(f) = &first {
        pending.insert(f.clone());
    }
    let mut children: std::collections::HashSet<String> = Default::default();
    let mut tools: HashMap<String, (String, Value)> = HashMap::new();
    let mut heard = tokio::time::Instant::now();
    let mut said_quiet = false;
    // r17-realagents (O2): OpenCode takes a steer at its next model call, so one sent while it writes waited for the
    // whole reply (46 s and 9,900 characters of story after her "hey nvm, stop"). While it writes, Send now stops the
    // reply and sends her words as the next one, as Claude Code's interrupt does: here, the steer waiting for the stop.
    let mut writing = false;
    let mut restart: Option<(crate::queue::Steer, tokio::time::Instant)> = None;
    loop {
        let quiet_at = heard + quiet_wait();
        let restart_at = restart.as_ref().map(|(_, at)| *at);
        tokio::select! {
            ev = events.recv() => {
                let Some(ev) = ev else {
                    // The stream ended: the server died, or dropped this stream.
                    let died = tokio::time::timeout(Duration::from_secs(2), srv.died()).await.is_ok();
                    p.end_open(StepState::Stopped);
                    let log = srv.stderr_lines(20);
                    let why = if died {
                        match last_line(&log) {
                            Some(l) => format!("OpenCode's server stopped while it worked: {l}"),
                            None => "OpenCode's server stopped while it worked.".to_string(),
                        }
                    } else {
                        "Lumen lost OpenCode's event stream while it worked.".to_string()
                    };
                    return fail(why, None, log);
                };
                let ty = ev["type"].as_str().unwrap_or("");
                let d = &ev["data"];
                let of = d["sessionID"].as_str().or(d["form"]["sessionID"].as_str()).unwrap_or("");
                if ty == "session.created"
                    && let Some(parent) = d["parentID"].as_str()
                    && (parent == sid || children.contains(parent))
                {
                    children.insert(d["sessionID"].as_str().unwrap_or("").to_string());
                }
                let ours = of == sid;
                if !ours && !children.contains(of) {
                    continue;
                }
                // What a sub-agent's own session asks is answered as this reply's; the rest of it is not read here.
                match ty {
                    "permission.asked" => {
                        answer_permission(ctx, sink, srv, d);
                        continue;
                    }
                    "form.created" => {
                        // r17-ask: OpenCode's own question (its `question` tool, or a form an MCP server asks for) is
                        // put to her as a card and her answer goes back on its form; one Lumen can't draw (no field
                        // it can ask) is cancelled, as `opencode run` does, so the reply never waits on it.
                        if let (Some(s), Some(f)) = (path_id(of), d["form"]["id"].as_str().and_then(path_id)) {
                            match form_question(&d["form"]) {
                                Some((q, fields)) => answer_form(sink, srv, s, f, q, fields),
                                None => {
                                    let _ = srv.call("DELETE", &format!("/api/session/{s}/form/{f}"), None).await;
                                }
                            }
                        }
                        continue;
                    }
                    _ => {}
                }
                if !ours {
                    continue;
                }
                heard = tokio::time::Instant::now();
                said_quiet = false;
                match ty {
                    "session.text.delta" => writing = true,
                    "session.text.ended" | "session.tool.input.started" | "session.tool.called" | "session.step.ended" => {
                        writing = false
                    }
                    _ => {}
                }
                if matches!(ty, "session.execution.interrupted" | "session.execution.succeeded")
                    && let Some((steer, _)) = restart.take()
                {
                    // The reply stopped for her words: they start the next one, in this same turn.
                    writing = false;
                    let took = prompt_now(srv, &sid, &steer.text, None, &mut pending).await;
                    let _ = steer.reply.send(took);
                    if took {
                        continue;
                    }
                }
                if let Some(outcome) = p.event(ty, d, &mut tools, &mut pending, model) {
                    p.end_open(StepState::Stopped);
                    return outcome;
                }
            }
            _ = ctx.stopped() => {
                // Interrupt the parent and its live children together. Only target sessions OpenCode identified
                // as children of this turn, never an ID from tool output alone.
                let sessions = std::iter::once(&sid).chain(p.background.keys().filter(|id| children.contains(*id)));
                let stops = sessions.filter_map(|s| path_id(s)).map(|id| async move {
                    let _ = srv.call("POST", &format!("/api/session/{id}/interrupt"), None).await;
                });
                let _ = tokio::time::timeout(Duration::from_secs(2), futures_util::future::join_all(stops)).await;
                p.end_open(StepState::Stopped);
                return RunOutcome::Stopped;
            }
            steer = ctx.next_steer(), if restart.is_none() => {
                // r24-steer: never while a message of hers is still in OpenCode's inbox, not yet read by a model call
                // (the turn's own message, or one steered in before): stopping the reply then could lose it. Her words
                // go in as a steer instead, read at its next model call with the rest.
                if writing && pending.is_empty() {
                    let stopped = tokio::time::timeout(
                        Duration::from_secs(2),
                        srv.call("POST", &format!("/api/session/{sid}/interrupt"), None),
                    )
                    .await;
                    if matches!(stopped, Ok(Ok((200, _)))) {
                        restart = Some((steer, tokio::time::Instant::now() + Duration::from_secs(5)));
                        continue;
                    }
                }
                // Send now: into the running reply, before OpenCode's next model call (its `steer` delivery).
                let took = prompt_now(srv, &sid, &steer.text, Some("steer"), &mut pending).await;
                let _ = steer.reply.send(took);
            }
            _ = async { tokio::time::sleep_until(restart_at.unwrap()).await }, if restart_at.is_some() => {
                // The stop was not heard of in time: her words go in as a steer all the same.
                if let Some((steer, _)) = restart.take() {
                    let took = prompt_now(srv, &sid, &steer.text, Some("steer"), &mut pending).await;
                    let _ = steer.reply.send(took);
                }
            }
            _ = srv.died() => {
                p.end_open(StepState::Stopped);
                let log = srv.stderr_lines(20);
                let why = match last_line(&log) {
                    Some(l) => format!("OpenCode's server stopped while it worked: {l}"),
                    None => "OpenCode's server stopped while it worked.".to_string(),
                };
                return fail(why, None, log);
            }
            _ = tokio::time::sleep_until(quiet_at), if !said_quiet && !p.waiting => {
                said_quiet = true;
                // Its message not taken yet: the session still finishes something before it.
                if first.as_ref().is_some_and(|f| pending.contains(f)) {
                    p.say_wait(AgentWait {
                        since: quiet_since(heard),
                        attempt: None,
                        next_at: None,
                        message: Some("OpenCode has not taken this message yet: its session is still busy.".into()),
                        model: model.map(str::to_string),
                    });
                } else {
                    p.say_quiet(quiet_since(heard));
                }
            }
        }
    }
}

/// Her words to the session at once (`delivery` "steer" for a running reply), the id OpenCode gave them kept as still
/// to come; whether it took them.
async fn prompt_now(
    srv: &Server,
    sid: &str,
    text: &str,
    delivery: Option<&str>,
    pending: &mut std::collections::HashSet<String>,
) -> bool {
    let mut body = json!({"text": text});
    if let Some(d) = delivery {
        body["delivery"] = json!(d);
    }
    match srv.call("POST", &format!("/api/session/{sid}/prompt"), Some(&body)).await {
        Ok((200, v)) => {
            if let Some(id) = v["data"]["id"].as_str() {
                pending.insert(id.to_string());
            }
            true
        }
        _ => false,
    }
}

async fn patch(srv: &Server, sid: &str, body: &Value) -> Result<(), String> {
    match srv.call("PATCH", &format!("/api/session/{sid}"), Some(body)).await {
        Ok((c, _)) if (200..300).contains(&c) => Ok(()),
        Ok((c, v)) => Err(api_error(c, &v)),
        Err(e) => Err(e),
    }
}

async fn post_ok(srv: &Server, path: &str, body: &Value) -> Result<(), String> {
    match srv.call("POST", path, Some(body)).await {
        Ok((c, _)) if (200..300).contains(&c) => Ok(()),
        Ok((c, v)) => Err(api_error(c, &v)),
        Err(e) => Err(e),
    }
}

/// A permission OpenCode asks for (`permission.asked`): at Full access allowed at once, as `opencode run --auto`
/// does; otherwise a real request of the person's, which OpenCode waits on. The answer goes back as OpenCode's
/// `once` or `reject` (with the person's note, or words saying they did not allow it).
/// r17-ask: one field of an OpenCode form as Lumen asks it: its key, its type, and its options' values in order.
pub struct FormField {
    pub key: String,
    pub kind: String,
    pub values: Vec<(String, String)>,
}

/// r17-ask: an OpenCode form (`@opencode/schema` 2.4.3 `Form.Info`: `{id, sessionID, title, metadata, fields}`, each
/// field `string` (with `options` and `custom`), `multiselect`, `boolean`, `number`, `integer` or `external`) as a
/// question card: one question for each field it can ask, in order. `None` when it has none (an `external` field
/// only, or no fields).
pub fn form_question(form: &Value) -> Option<(QuestionAsk, Vec<FormField>)> {
    let title = form["title"].as_str().map(str::trim).unwrap_or("");
    let mut parts: Vec<(QuestionPart, FormField)> = Vec::new();
    for f in form["fields"].as_array().into_iter().flatten().take(9) {
        let kind = f["type"].as_str().unwrap_or("");
        let Some(key) = f["key"].as_str() else { continue };
        if f["hidden"] == true || !matches!(kind, "string" | "multiselect" | "boolean" | "number" | "integer") {
            continue;
        }
        // r17-realturns (O3): OpenCode 2.4.2's own question came as a field titled "Topic", its header: where a field
        // has both, the description is the question and the title its header.
        let field_title = f["title"].as_str().map(str::trim).filter(|t| !t.is_empty());
        let asked = f["description"].as_str().map(str::trim).filter(|t| !t.is_empty());
        let header = field_title.filter(|_| asked.is_some()).map(|t| crate::util::cap_chars(t, 60));
        let text = [asked, field_title, Some(title)]
            .into_iter()
            .flatten()
            .map(str::trim)
            .find(|t| !t.is_empty())
            .unwrap_or("OpenCode asks")
            .to_string();
        let mut values: Vec<(String, String)> = f["options"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|o| {
                let label = o["label"].as_str().or(o["value"].as_str())?.trim().to_string();
                Some((o["value"].as_str().unwrap_or(&label).to_string(), label))
            })
            .take(9)
            .collect();
        if kind == "boolean" {
            values = vec![("true".into(), "Yes".into()), ("false".into(), "No".into())];
        }
        let details: Vec<Option<String>> = f["options"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|o| o["description"].as_str().map(|d| crate::util::cap_chars(d.trim(), 300)).filter(|d| !d.is_empty()))
            .collect();
        let choices = values
            .iter()
            .enumerate()
            .map(|(i, (_, label))| Choice {
                id: format!("c{}", i + 1),
                title: crate::util::cap_chars(label, 200),
                detail: if kind == "boolean" { None } else { details.get(i).cloned().flatten() },
            })
            .collect::<Vec<_>>();
        let allow_text = choices.is_empty() || (kind != "boolean" && f["custom"] == true);
        let part = QuestionPart {
            text: crate::util::cap_chars(&text, 1_000),
            allow_text,
            multi: kind == "multiselect" && !choices.is_empty(),
            header,
            choices,
        };
        parts.push((part, FormField { key: key.to_string(), kind: kind.to_string(), values }));
    }
    let mut it = parts.into_iter();
    let (first, field) = it.next()?;
    let (more, mut fields): (Vec<QuestionPart>, Vec<FormField>) = it.unzip();
    fields.insert(0, field);
    let q = QuestionAsk {
        text: first.text,
        choices: first.choices,
        allow_text: first.allow_text,
        multi: first.multi,
        header: first.header,
        more,
    };
    Some((q, fields))
}

/// r17-ask: her answers as an OpenCode form's `answer` (`Form.Answer`: each field's key to a string, a number, a
/// boolean or a list of strings), by each field's type. A field she left empty is left out.
pub fn form_answer(fields: &[FormField], answers: &[crate::run::QuestionAnswered]) -> Value {
    let mut out = serde_json::Map::new();
    for (f, a) in fields.iter().zip(answers) {
        let value_of = |title: &str| {
            f.values.iter().find(|(_, l)| l == title).map(|(v, _)| v.clone()).unwrap_or_else(|| title.to_string())
        };
        let words = a.text.as_deref().map(str::trim).filter(|t| !t.is_empty());
        let v = match f.kind.as_str() {
            "multiselect" => {
                let mut list: Vec<Value> = a.titles.iter().map(|t| Value::String(value_of(t))).collect();
                list.extend(words.map(|w| Value::String(w.to_string())));
                if list.is_empty() { continue } else { Value::Array(list) }
            }
            "boolean" => match a.titles.first().map(|t| value_of(t)) {
                Some(v) => Value::Bool(v == "true"),
                None => continue,
            },
            "number" | "integer" => {
                let Some(w) = words.or(a.titles.first().map(String::as_str)) else { continue };
                match w.replace(',', "").parse::<f64>() {
                    Ok(n) if f.kind == "integer" => json!(n.round() as i64),
                    Ok(n) => json!(n),
                    Err(_) => Value::String(w.to_string()),
                }
            }
            _ => match (a.titles.first(), words) {
                (Some(t), _) => Value::String(value_of(t)),
                (None, Some(w)) => Value::String(w.to_string()),
                (None, None) => continue,
            },
        };
        out.insert(f.key.clone(), v);
    }
    Value::Object(out)
}

/// r17-ask: puts an OpenCode form to her and sends her answer back on it; skipped or withdrawn, the form is cancelled
/// (OpenCode tells its model nobody answered). OpenCode waits on the form meanwhile.
fn answer_form(sink: &RunSink, srv: &std::sync::Arc<Server>, sid: &str, fid: &str, q: QuestionAsk, fields: Vec<FormField>) {
    let (sink, srv) = (sink.clone(), srv.clone());
    let base = format!("/api/session/{sid}/form/{fid}");
    tokio::spawn(async move {
        match sink.question(q).await {
            Questioned::Answered { answers, .. } => {
                let body = json!({"answer": form_answer(&fields, &answers)});
                let _ = srv.call("POST", &format!("{base}/reply"), Some(&body)).await;
            }
            _ => {
                let _ = srv.call("DELETE", &base, None).await;
            }
        }
    });
}

fn answer_permission(ctx: &RunCtx, sink: &RunSink, srv: &std::sync::Arc<Server>, d: &Value) {
    let (Some(sid), Some(rid)) = (d["sessionID"].as_str().and_then(path_id), d["id"].as_str().and_then(path_id)) else {
        return;
    };
    let path = format!("/api/session/{sid}/permission/{rid}/reply");
    let srv = srv.clone();
    if ctx.access_now() == Access::FullAccess {
        tokio::spawn(async move {
            let _ = srv.call("POST", &path, Some(&json!({"decision": "once"}))).await;
        });
        return;
    }
    let ask = ask_of(d, &crate::proc::display_path(&ctx.cwd));
    let sink = sink.clone();
    tokio::spawn(async move {
        let answer = sink.request(ask).await;
        let body = match answer {
            Asked::Allowed { .. } => json!({"decision": "once"}),
            Asked::Denied { note } => json!({"decision": "reject", "message": note.unwrap_or_else(|| "The person did not allow this.".into())}),
            Asked::Withdrawn => json!({"decision": "reject", "message": "The reply was stopped."}),
        };
        let _ = srv.call("POST", &path, Some(&body)).await;
    });
}

/// What OpenCode asks to do, as Lumen asks the person: a command, an edit, a read, a fetch, or another action by its
/// own name, with OpenCode's own words for why where it gives them.
pub fn ask_of(d: &Value, cwd: &str) -> Ask {
    let action = d["action"].as_str().unwrap_or("");
    let first = d["resources"].as_array().and_then(|r| r.first()).and_then(Value::as_str).map(str::to_string);
    let reason = d["message"].as_str().map(str::to_string).or_else(|| Some("OpenCode asks before this at this access level.".into()));
    let mut ask = Ask { reason, cwd: Some(cwd.to_string()), ..Ask::default() };
    match action {
        "shell" | "bash" => {
            ask.tool = Some(RequestTool::Run);
            ask.command = first;
        }
        "edit" | "write" | "patch" => {
            ask.tool = Some(RequestTool::Edit);
            ask.path = first;
        }
        "read" => {
            ask.tool = Some(RequestTool::Read);
            ask.path = first;
        }
        "webfetch" => {
            ask.tool = Some(RequestTool::Fetch);
            ask.url = first;
        }
        "external_directory" => {
            ask.tool = Some(RequestTool::Read);
            ask.title = Some("Reach a folder outside the project".into());
            ask.path = first.map(|f| f.trim_end_matches("/*").trim_end_matches("\\*").to_string());
        }
        other => {
            ask.tool = Some(RequestTool::Other);
            ask.title = Some(if other.is_empty() { "OpenCode asks".into() } else { other.to_string() });
            ask.command = first;
        }
    }
    ask
}

/// `OPENCODE_CONFIG_CONTENT` for a server: what is the same for every session on it (OpenCode's own question tool
/// denied, to its `plan` agent too) and the tools it reaches; each session's level is its own rules.
pub fn server_config(tools: Option<&str>, servers: Vec<(String, serde_json::Value)>) -> String {
    // r17-ask: through the server OpenCode's own question reaches her as a card (`form_question`), so it is allowed.
    let mut c = vec![
        ("permission".into(), J::M(vec![("question".into(), J::s("allow"))])),
        (
            "agent".into(),
            J::M(vec![
                ("build".into(), J::M(vec![("permission".into(), J::M(vec![("question".into(), J::s("allow"))]))])),
                ("plan".into(), J::M(vec![("permission".into(), J::M(vec![("question".into(), J::s("allow"))]))])),
            ]),
        ),
    ];
    let mut mcp: Vec<(String, J)> = Vec::new();
    if let Some(url) = tools {
        mcp.push((
            "lumen".into(),
            J::M(vec![
                ("type".into(), J::s("remote")),
                ("url".into(), J::s(url)),
                ("enabled".into(), J::R("true")),
                ("timeout".into(), J::R("1800000")),
                ("codemode".into(), J::R("false")),
            ]),
        ));
    }
    for (name, s) in servers {
        mcp.push((name, J::V(s)));
    }
    if !mcp.is_empty() {
        c.push(("mcp".into(), J::M(mcp)));
    }
    let mut out = String::new();
    J::M(c).write(&mut out);
    out
}

/// Whether a tool's error is OpenCode refusing it by its permission settings (a rule's `deny`, or an `ask` that a run
/// with nobody to answer turns down), not the tool failing. The words are OpenCode's as remembered (AGENTS-A.md).
pub fn refused(error: &str) -> bool {
    let t = error.to_lowercase();
    t.contains("rejected permission")
        || t.contains("permission denied by")
        || t.contains("prevents you from using")
        || t.contains("specified a rule")
        || (t.contains("permission") && (t.contains("rejected") || t.contains("denied") || t.contains("not allowed")))
}

struct Parser {
    sink: RunSink,
    cwd: String,
    access: Access,
    session: Option<String>,
    wrote_any: bool,
    gap: bool,
    steps: HashMap<String, Step>,
    /// OpenCode 2.5 returns from the tool as soon as it starts the child. Reports use the child session ID.
    background: HashMap<String, Step>,
    cost: f64,
    spent: Spent,
    error: Option<String>,
    /// r14: its last step ended with a reason that is not more tool calls: OpenCode has finished its answer.
    finished: bool,
    /// Commands OpenCode was refused at Auto-edit, each with the person's answer to come.
    asks: Vec<(String, tokio::task::JoinHandle<Asked>)>,
    asked: Vec<String>,
    /// r16-opencode: through OpenCode's server, where asks are real requests (not refusals asked about after).
    server: bool,
    /// r16-opencode: the text part written last (`message:ordinal`), and the parts that came as pieces.
    text_key: Option<String>,
    streamed: std::collections::HashSet<String>,
    /// r16-opencode: the thread shows what the reply waits on (a retry, a silence).
    waiting: bool,
    model: Option<String>,
    /// r18-live: the thought OpenCode's server is giving now (`session.reasoning.started` / `.delta`), shown as a
    /// running think step from its start, its words growing; `.ended` closes it. Before, a thought showed only at
    /// `.ended`, which can come at the end of the reply's step (her GLM run: 44.9 s, after every word), so a model
    /// that thinks 20 s first read "Starting OpenCode… 20s" and then its whole reply.
    thinking: Option<Thinking>,
    /// r18-live: the thought closed last (by the reply's words or a tool coming), so its late `.ended` fills it in
    /// rather than adding a second one.
    thought: Option<(String, Step)>,
}

/// r18-live: a thought being given.
struct Thinking {
    key: String,
    step: Step,
    text: String,
    /// When its words were last sent to the thread (at most every [`THINK_EVERY`]).
    sent: std::time::Instant,
}

/// r18-live: how often a growing thought's words go to the thread.
const THINK_EVERY: Duration = Duration::from_millis(250);

impl Parser {
    fn new(sink: RunSink, ctx: &RunCtx) -> Parser {
        Parser {
            sink,
            cwd: ctx.cwd.to_string_lossy().into_owned(),
            access: ctx.access,
            session: None,
            wrote_any: false,
            gap: false,
            steps: HashMap::new(),
            background: HashMap::new(),
            cost: 0.0,
            spent: Spent::default(),
            error: None,
            finished: false,
            asks: vec![],
            asked: vec![],
            server: false,
            text_key: None,
            streamed: Default::default(),
            waiting: false,
            model: ctx.model.clone(),
            thinking: None,
            thought: None,
        }
    }

    /// r16-opencode: what the reply waits on, shown in the thread until OpenCode says anything more.
    fn say_wait(&mut self, w: AgentWait) {
        self.waiting = true;
        self.sink.agent_wait(Some(w));
    }

    /// r16-opencode: OpenCode has said nothing since `since`.
    fn say_quiet(&mut self, since: lumen_proto::Time) {
        let model = self.model.clone();
        self.say_wait(AgentWait { since, attempt: None, next_at: None, message: None, model });
    }

    /// r16-opencode: OpenCode is trying its provider again (`session.retry.scheduled`, `session.status` `retry`,
    /// `opencode run`'s `retry` line): which try, when the next is, and the provider's words.
    fn retry(&mut self, attempt: Option<u64>, next_at: Option<i64>, message: Option<&str>) {
        let model = self.model.clone();
        self.say_wait(AgentWait {
            since: now_ms(),
            attempt: attempt.map(|a| a.min(u32::MAX as u64) as u32),
            next_at,
            message: message.map(|m| crate::util::cap_chars(&one_line(m), 300)),
            model,
        });
    }

    /// Anything OpenCode said ends what the thread showed it waiting on.
    fn heard(&mut self) {
        if self.waiting {
            self.waiting = false;
            self.sink.agent_wait(None);
        }
    }

    /// A piece of a text part as it streams: parts are joined by a blank line.
    fn delta(&mut self, key: &str, d: &str) {
        if d.is_empty() {
            return;
        }
        // r18-live: the reply's words come once it has thought.
        self.reasoning_closed(None);
        if self.text_key.as_deref() != Some(key) {
            if self.wrote_any {
                self.sink.text("\n\n");
            }
            self.text_key = Some(key.to_string());
        }
        self.gap = false;
        self.sink.text(d);
        self.wrote_any = true;
    }

    fn reasoning(&mut self, t: &str) {
        if t.trim().is_empty() {
            return;
        }
        let mut s = Step::new(self.sink.step_id(), StepKind::Think, now_ms());
        s.state = StepState::Ok;
        s.ms = Some(0);
        s.detail = Some(crate::util::cap_chars(&one_line(t), 4_000));
        s.answer = Some(t.trim().to_string()); // r18-stream: the whole thought, its paragraphs kept.
        self.sink.step(s);
    }

    /// r18-live: a thought begins (`session.reasoning.started`): a running think step at once, so the thread says
    /// "Thinking" from the start. A second start closes the one before.
    fn reasoning_started(&mut self, key: String) {
        self.reasoning_closed(None);
        let s = Step::new(self.sink.step_id(), StepKind::Think, now_ms());
        self.sink.step(s.clone());
        self.thinking = Some(Thinking { key, step: s, text: String::new(), sent: std::time::Instant::now() });
    }

    /// r18-live: a piece of the thought (`session.reasoning.delta`); one that comes with no start opens one.
    fn reasoning_delta(&mut self, key: String, d: &str) {
        if d.is_empty() {
            return;
        }
        if self.thinking.as_ref().is_none_or(|t| t.key != key) {
            self.reasoning_started(key);
        }
        let th = self.thinking.as_mut().expect("thinking");
        if th.text.chars().count() < lumen_proto::THOUGHT_CHARS {
            th.text.push_str(d);
        }
        if th.sent.elapsed() >= THINK_EVERY {
            th.sent = std::time::Instant::now();
            th.step.detail = Some(crate::util::cap_chars(&one_line(&th.text), 4_000));
            th.step.answer = Some(th.text.trim().to_string());
            self.sink.step(th.step.clone());
        }
    }

    /// r18-live: the thought ends (`session.reasoning.ended`, with its whole text, or the reply ending with one
    /// open): the running step closed with its time and words. Whether there was one open to close.
    fn reasoning_closed(&mut self, text: Option<&str>) -> bool {
        let Some(mut th) = self.thinking.take() else { return false };
        let words = text.filter(|t| !t.trim().is_empty()).map(str::to_string).unwrap_or(th.text);
        th.step.state = StepState::Ok;
        th.step.ms = Some((now_ms() - th.step.started_at).max(0));
        th.step.detail = (!words.trim().is_empty()).then(|| crate::util::cap_chars(&one_line(&words), 4_000));
        th.step.answer = (!words.trim().is_empty()).then(|| words.trim().to_string());
        self.sink.step(th.step.clone());
        self.thought = Some((th.key, th.step));
        true
    }

    /// r18-live: `session.reasoning.ended` for `key`: closes the open thought, fills in one closed early, or (no
    /// start was heard) adds it whole as before.
    fn reasoning_ended(&mut self, key: String, t: &str) {
        if self.thinking.as_ref().is_some_and(|th| th.key == key) {
            self.reasoning_closed(Some(t));
            return;
        }
        if let Some((k, mut step)) = self.thought.take() {
            if k == key {
                if !t.trim().is_empty() {
                    step.detail = Some(crate::util::cap_chars(&one_line(t), 4_000));
                    step.answer = Some(t.trim().to_string());
                    self.sink.step(step.clone());
                }
                self.thought = Some((k, step));
                return;
            }
            self.thought = Some((k, step));
        }
        self.reasoning(t);
    }

    /// A step's cost and tokens (`step_finish`'s part, `session.step.ended`'s data), added to the reply's.
    fn finished_step(&mut self, part: &Value) {
        self.cost += part["cost"].as_f64().unwrap_or(0.0);
        let t = &part["tokens"];
        let add = |was: Option<u64>, v: &Value| match v.as_u64().or_else(|| v.as_f64().map(|f| f as u64)) {
            Some(n) => Some(was.unwrap_or(0) + n),
            None => was,
        };
        self.spent.input = add(self.spent.input, &t["input"]);
        self.spent.output = add(self.spent.output, &t["output"]);
        self.spent.cache_read = add(self.spent.cache_read, &t["cache"]["read"]);
        self.spent.cache_write = add(self.spent.cache_write, &t["cache"]["write"]);
        self.spent.cost_usd = (self.cost > 0.0).then_some((self.cost * 1e6).round() / 1e6);
        self.sink.spent(self.spent.clone());
    }

    /// r16-opencode: one event of OpenCode's server for this reply's session (OpenCode 2.4's `SessionEvent` and
    /// `SessionStatus`). `Some` when the reply has ended.
    fn event(
        &mut self,
        ty: &str,
        d: &Value,
        tools: &mut HashMap<String, (String, Value)>,
        pending: &mut std::collections::HashSet<String>,
        model: Option<&str>,
    ) -> Option<RunOutcome> {
        let _ = model;
        let key = || format!("{}:{}", d["assistantMessageID"].as_str().unwrap_or(""), d["ordinal"]);
        match ty {
            "session.retry.scheduled" => {
                self.retry(d["attempt"].as_u64(), d["at"].as_i64(), d["error"]["message"].as_str());
                return None;
            }
            "session.status" => {
                let st = &d["status"];
                if st["type"] == "retry" {
                    self.retry(st["attempt"].as_u64(), st["next"].as_i64(), st["message"].as_str());
                }
                return None;
            }
            _ => {}
        }
        self.heard();
        match ty {
            "session.text.delta" => {
                let k = key();
                self.streamed.insert(k.clone());
                self.delta(&k, d["delta"].as_str().unwrap_or(""));
            }
            "session.text.ended" => {
                let k = key();
                if !self.streamed.contains(&k) {
                    self.delta(&k, d["text"].as_str().unwrap_or(""));
                }
            }
            "session.reasoning.started" => self.reasoning_started(reasoning_key(d)),
            "session.reasoning.delta" => self.reasoning_delta(reasoning_key(d), d["delta"].as_str().unwrap_or("")),
            "session.reasoning.ended" => self.reasoning_ended(reasoning_key(d), d["text"].as_str().unwrap_or("")),
            "session.tool.input.started" => {
                self.reasoning_closed(None);
                let id = d["id"].as_str().unwrap_or("").to_string();
                tools.insert(id, (d["name"].as_str().unwrap_or("tool").to_string(), json!({})));
            }
            "session.tool.called" => {
                let id = d["id"].as_str().unwrap_or("").to_string();
                let name = tools.get(&id).map(|t| t.0.clone()).unwrap_or_else(|| "tool".into());
                tools.insert(id.clone(), (name.clone(), d["input"].clone()));
                self.tool(&json!({"id": id, "tool": v1_name(&name), "state": {"status": "running", "input": d["input"]}}));
            }
            "session.tool.success" | "session.tool.failed" => {
                let id = d["id"].as_str().unwrap_or("").to_string();
                let (name, input) = tools.remove(&id).unwrap_or_else(|| ("tool".into(), json!({})));
                let output: Vec<&str> = d["content"]
                    .as_array()
                    .map(|c| c.iter().filter(|x| x["type"] == "text").filter_map(|x| x["text"].as_str()).collect())
                    .unwrap_or_default();
                let state = if ty == "session.tool.success" {
                    json!({"status": "completed", "input": input, "output": output.join("\n"), "metadata": d["metadata"]})
                } else {
                    let e = &d["error"];
                    let msg = e["message"].as_str().unwrap_or("The tool failed");
                    let kind = e["type"].as_str().unwrap_or("").to_lowercase();
                    // A refusal by the session's rules or the person reads as one.
                    let words = if ["permission", "reject", "denied", "blocked"].iter().any(|w| kind.contains(w)) && !refused(msg) {
                        format!("Permission rejected: {msg}")
                    } else {
                        msg.to_string()
                    };
                    json!({"status": "error", "input": input, "error": words, "metadata": d["metadata"]})
                };
                self.tool(&json!({"id": id, "tool": v1_name(&name), "state": state}));
            }
            "session.compaction.started" => self.sink.compacting(true),
            "session.compaction.failed" => self.sink.compacting(false),
            "session.compaction.ended" => {
                self.finished_step(d);
                self.sink.compacted(None);
            }
            "session.step.ended" => self.finished_step(d),
            "session.inbox.enqueued" if d["item"]["type"] == "synthetic" => {
                // 2.5 sends the report in the inbox payload. Keep listening until its wake is delivered
                // even if the previous parent round ends between enqueue and delivery.
                if self.background_result(&d["item"]["payload"]).is_some()
                    && let Some(id) = d["inboxID"].as_str()
                {
                    pending.insert(id.to_owned());
                }
            }
            "session.synthetic" => {
                self.background_result(d);
            }
            "session.inbox.delivered" | "session.inbox.cancelled" => {
                if let Some(i) = d["inboxID"].as_str() {
                    pending.remove(i);
                }
            }
            "session.execution.succeeded" => {
                // The parent also goes idle between launching a child and waking for its report.
                if pending.is_empty() && self.background.is_empty() {
                    return Some(RunOutcome::Done);
                }
            }
            "session.execution.failed" => {
                let msg = d["error"]["message"].as_str().unwrap_or("OpenCode reported an error").to_string();
                if signed_out(&msg) {
                    self.sink.problem("opencode", AgentProblem::NotSignedIn);
                }
                return Some(fail(msg, None, vec![]));
            }
            "session.execution.interrupted" => {
                return match d["reason"].as_str().unwrap_or("") {
                    "superseded" => None,
                    "inactivity" => Some(fail("OpenCode stopped the reply: it had made no progress for too long.", None, vec![])),
                    "shutdown" => Some(fail("OpenCode's server shut down while it worked.", None, vec![])),
                    _ => Some(RunOutcome::Stopped),
                };
            }
            _ => {}
        }
        None
    }

    fn text(&mut self, t: &str) {
        if t.is_empty() {
            return;
        }
        if self.wrote_any {
            self.sink.text("\n\n");
        }
        self.gap = false;
        self.sink.text(t);
        self.wrote_any = true;
    }

    fn line(&mut self, line: &str) {
        let Ok(ev) = serde_json::from_str::<Value>(line) else { return };
        let Some(kind) = ev["type"].as_str() else { return };
        if self.session.is_none()
            && let Some(s) = ev["sessionID"].as_str().filter(|s| !s.is_empty())
        {
            self.session = Some(s.to_string());
            self.sink.session(s);
        }
        let part = &ev["part"];
        if !matches!(kind, "retry" | "background_wait") {
            self.heard();
        }
        // Anything after a finishing step means it goes on.
        self.finished = kind == "step_finish"
            && part["reason"].as_str().is_some_and(|r| !matches!(r, "tool-calls" | "tool_calls" | "unknown" | ""));
        match kind {
            "text" => {
                if let Some(t) = part["text"].as_str() {
                    self.text(t);
                }
            }
            "reasoning" => {
                let t = part["text"].as_str().unwrap_or("").to_string();
                self.reasoning(&t);
            }
            "tool_use" => self.tool(part),
            "step_finish" => self.finished_step(part),
            // r16-opencode: OpenCode 2.4's `run --format json` says when it tries its provider again
            // (`{"type":"retry","attempt","nextRetryAt","error"}`) and when it only waits on background jobs
            // (`{"type":"background_wait","jobs":[{"id","kind","title"}]}`); both show in the thread.
            "retry" => {
                let msg = ev["error"]["message"].as_str().map(str::to_string);
                self.retry(ev["attempt"].as_u64(), ev["nextRetryAt"].as_i64(), msg.as_deref());
                return;
            }
            "background_wait" => {
                let titles: Vec<String> = ev["jobs"]
                    .as_array()
                    .map(|j| j.iter().filter_map(|x| x["title"].as_str().map(str::to_string)).collect())
                    .unwrap_or_default();
                let model = self.model.clone();
                self.say_wait(AgentWait {
                    since: now_ms(),
                    attempt: None,
                    next_at: None,
                    message: Some(crate::util::cap_chars(
                        &if titles.is_empty() {
                            "OpenCode waits for its background work to finish.".to_string()
                        } else {
                            format!("OpenCode waits for: {}", titles.join(", "))
                        },
                        300,
                    )),
                    model,
                });
                return;
            }
            "error" => {
                let e = &ev["error"];
                let msg = e["message"]
                    .as_str()
                    .or(e["data"]["message"].as_str())
                    .or(e.as_str())
                    .unwrap_or("OpenCode reported an error");
                self.error = Some(msg.to_string());
            }
            _ => {}
        }
    }

    fn background_result(&mut self, d: &Value) -> Option<()> {
        let meta = &d["metadata"];
        if meta["source"] != "subagent" {
            return None;
        }
        let child = meta["childID"].as_str()?;
        let (header, body) = d["text"].as_str()?.trim().split_once(">\n")?;
        let body = body.strip_suffix("\n</background-result>")?;
        // The job can say "completed" in metadata while the report says "running" (nested work).
        let prefix = format!("<background-result kind=\"subagent\" sessionID=\"{child}\" state=\"");
        let (status, _) = header.strip_prefix(&prefix)?.split_once('"')?;
        let state = match status {
            "completed" => StepState::Ok,
            "error" => StepState::Failed,
            "cancelled" => StepState::Stopped,
            _ => return None,
        };
        let mut step = self.background.remove(child)?;
        step.state = state;
        step.ms = Some(now_ms() - step.started_at);
        step.output = Some(output_lines(body));
        step.answer = super::subagent::answer(body);
        self.sink.step(step);
        Some(())
    }

    /// Unfinished tool calls are interrupted. Only a clean JSON CLI exit settles unreported background jobs.
    fn end_open(&mut self, background_state: StepState) {
        self.reasoning_closed(None);
        for (_, mut s) in self.steps.drain().chain(self.background.drain()) {
            s.state = if s.background { background_state } else { StepState::Stopped };
            s.ms = Some(now_ms() - s.started_at);
            self.sink.step(s);
        }
    }

    fn tool(&mut self, part: &Value) {
        let Some(id) = part["id"].as_str().or(part["callID"].as_str()).map(str::to_string) else { return };
        let raw = part["tool"].as_str().unwrap_or("tool");
        // Lumen's own tools in a bot's job, named as every agent's are (`mcp__lumen__list_threads`).
        let name = match raw.strip_prefix("lumen_").filter(|r| !r.is_empty()) {
            Some(t) => format!("mcp__lumen__{t}"),
            None => tool_name(v1_name(raw)),
        };
        let st = &part["state"];
        let input = tool_input(&st["input"]);
        let status = st["status"].as_str().unwrap_or("completed");
        if name == "TodoWrite" {
            if let Some(rows) = plan_rows(&input) {
                self.sink.plan(rows);
            }
            return;
        }
        let mut step = self.steps.remove(&id).unwrap_or_else(|| step_for(step_id(&id), &name, &input, &self.cwd));
        if name == "AskQuestion" {
            step.title = Some("question".into());
        }
        self.gap = true;
        if matches!(status, "pending" | "running") {
            // A follow-up to a busy child joins its current round.
            if step.kind == StepKind::Agent && input["sessionID"].as_str().is_some_and(|s| self.background.contains_key(s)) {
                return;
            }
            self.sink.step(step.clone());
            self.steps.insert(id, step);
            return;
        }
        if step.kind == StepKind::Agent && status == "completed" && let Some(child) = launched_child(st) {
            if !self.background.contains_key(child) {
                step.background = true;
                self.sink.step(step.clone());
                self.background.insert(child.to_string(), step);
            }
            return;
        }
        step.ms = Some(match (st["time"]["start"].as_i64(), st["time"]["end"].as_i64()) {
            (Some(a), Some(b)) if b >= a => b - a,
            _ => now_ms() - step.started_at,
        });
        let meta = &st["metadata"];
        if status == "error" {
            let err = st["error"].as_str().map(str::to_string).unwrap_or_else(|| st["error"].to_string());
            if refused(&err) {
                step.state = StepState::Denied;
                step.detail = Some(crate::util::cap_chars(&one_line(&err), 300));
                // Through OpenCode's server the person was asked for real; `opencode run` refused, so they are asked now.
                if !self.server && self.access == Access::AcceptEdits && step.kind == StepKind::Run {
                    self.ask_for(&mut step);
                }
            } else {
                step.state = StepState::Failed;
                step.detail = Some(crate::util::cap_chars(&one_line(&err), 300));
            }
        } else {
            step.state = StepState::Ok;
            let out = st["output"].as_str().unwrap_or("");
            match step.kind {
                StepKind::Run => {
                    if !out.is_empty() {
                        step.output = Some(output_lines(out));
                    }
                    if let Some(c) = meta["exit"].as_i64().or(meta["exitCode"].as_i64()) {
                        step.exit_code = Some(c as i32);
                        if c != 0 {
                            step.state = StepState::Failed;
                        }
                    }
                }
                StepKind::Edit | StepKind::Write => {
                    let d = &meta["filediff"];
                    if let (Some(a), Some(r)) = (d["additions"].as_u64(), d["deletions"].as_u64()) {
                        step.add = Some(a as u32);
                        step.del = Some(r as u32);
                    }
                }
                StepKind::Agent if !out.is_empty() => {
                    step.output = Some(output_lines(out));
                    // r26-helpers: what its sub-agent found is its answer, as Lumen's helpers' is.
                    step.answer = super::subagent::answer(out);
                }
                _ => {}
            }
        }
        self.sink.step(step);
    }

    /// A command OpenCode was refused at Auto-edit, where it would have asked: the person is asked now, once a reply.
    fn ask_for(&mut self, step: &mut Step) {
        let Some(command) = step.command.clone() else { return };
        if !nameable(&command) {
            step.detail = Some(
                "OpenCode did not run this at Auto-edit, and its rules cannot name this command exactly (they read * and ? as wildcards), so it cannot be allowed alone."
                    .into(),
            );
            return;
        }
        if self.asked.contains(&command) {
            return;
        }
        self.asked.push(command.clone());
        let ask = Ask {
            tool: Some(RequestTool::Run),
            command: Some(command.clone()),
            cwd: step.cwd.clone().or_else(|| Some(self.cwd.clone())),
            reason: Some("OpenCode cannot ask from here, so at Auto-edit it was refused this command. Allow it and OpenCode goes on to run it, and only it.".into()),
            ..Ask::default()
        };
        let sink = self.sink.clone();
        self.asks.push((command, tokio::spawn(async move { sink.request(ask).await })));
    }
}

/// Older foreground tasks also return a session ID, so an ID alone isn't a launch.
fn launched_child(state: &Value) -> Option<&str> {
    let meta = &state["metadata"];
    if meta["status"] == "running" && let Some(id) = meta["sessionID"].as_str().and_then(path_id) {
        return Some(id);
    }
    let receipt = state["output"].as_str()?.strip_prefix("The subagent is working in the background (sessionID: ")?;
    let (id, _) = receipt.split_once("). You will receive a <background-result kind=\"subagent\">")?;
    path_id(id)
}

/// r18-live: which thought an event of OpenCode's server is about: its `reasoningID` (the published SDK's
/// `reasoning_id`), else its message and place, as text parts are keyed.
fn reasoning_key(d: &Value) -> String {
    match d["reasoningID"].as_str().or(d["reasoningId"].as_str()) {
        Some(r) => r.to_string(),
        None => format!("{}:{}", d["assistantMessageID"].as_str().unwrap_or(""), d["ordinal"]),
    }
}

/// OpenCode 2's tool names as the ones the parser reads.
fn v1_name(name: &str) -> &str {
    match name {
        "shell" => "bash",
        "subagent" => "task",
        n => n,
    }
}

/// `opencode auth list --format json`: signed in when it lists a credential (Lumen's `SignIns.status`, `opencode`).
pub fn signed_in_from(code: i32, text: &str) -> Option<bool> {
    if code != 0 {
        return Some(false);
    }
    let start = [text.find('['), text.find('{')].into_iter().flatten().min()?;
    let v: Value = serde_json::from_str(text[start..].trim()).ok()?;
    Some(match v {
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
        _ => false,
    })
}

/// A model row's variants (Lumen's `opencode_variants`): a list of `{"id"}` (OpenCode 2) or of names, or an object
/// keyed by name (OpenCode 1), in its own order; only names that can be passed. `[]` for a model with none; `None`
/// when the row does not say.
pub fn variants_of(row: &Value) -> Option<Vec<String>> {
    let names: Vec<String> = match &row["variants"] {
        Value::Object(o) => o.keys().cloned().collect(),
        Value::Array(a) => a
            .iter()
            .filter_map(|v| match v {
                Value::String(s) => Some(s.clone()),
                Value::Object(o) => o.get("id").and_then(Value::as_str).map(str::to_string),
                _ => None,
            })
            .collect(),
        _ => return None,
    };
    let mut out: Vec<String> = Vec::new();
    for n in names {
        let ok = (1..=32).contains(&n.len()) && n.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c));
        if ok && !out.contains(&n) {
            out.push(n);
        }
    }
    Some(out)
}

/// OpenCode's catalog (`/api/model` with `/api/provider`'s names) as models: `provider/model`, the provider named,
/// each with its variants as its effort levels. Disabled and deprecated models are left out.
pub fn models_from(rows: &[Value], providers: &[Value]) -> Vec<Model> {
    let names: HashMap<&str, String> = providers
        .iter()
        .filter_map(|p| {
            let id = p["id"].as_str()?;
            let n = p["name"].as_str().map(|n| n.split_whitespace().collect::<Vec<_>>().join(" "));
            Some((id, n.filter(|n| !n.is_empty()).map(|n| crate::util::cap_chars(&n, 40)).unwrap_or(id.to_string())))
        })
        .collect();
    let mut out: Vec<Model> = Vec::new();
    for r in rows {
        let (Some(p), Some(m)) = (r["providerID"].as_str(), r["modelID"].as_str().or(r["id"].as_str())) else {
            continue;
        };
        if r["enabled"] == false || r["status"] == "deprecated" {
            continue;
        }
        let id = format!("{p}/{m}");
        if out.iter().any(|x| x.id == id) {
            continue;
        }
        let name = r["name"].as_str().unwrap_or(m).to_string();
        let provider = names.get(p).cloned().unwrap_or_else(|| p.to_string());
        out.push(Model {
            fast_tier: None,
            paid: Some(paid_of(p, &provider, m, &name, &r["cost"])),
            name,
            provider: Some(provider),
            efforts: variants_of(r),
            id,
        });
    }
    out
}

/// r11-more: how a model of OpenCode's is paid for, from its provider and its price (`cost.input`, `cost.output`
/// per million tokens, as OpenCode's catalog gives them): a plan's provider (a coding plan, OpenCode Go, GitHub
/// Copilot) is the plan's; a model named free, or priced at nothing, is free; one priced is billed through a key.
/// With no price said: the plan's where its provider is a plan's, else billed through a key (OpenRouter, OpenCode
/// Zen, a model maker's own API), which is what most providers are.
pub fn paid_of(provider_id: &str, provider: &str, model: &str, name: &str, cost: &Value) -> ModelPaid {
    let p = format!("{} {}", provider_id.to_lowercase(), provider.to_lowercase());
    let plan = p.contains("coding plan")
        || p.contains("coding-plan")
        || p.contains("copilot")
        || p.contains("subscription")
        || provider_id == "go"
        || provider_id.ends_with("-go")
        || provider.to_lowercase().ends_with(" go");
    if plan {
        return ModelPaid::Plan;
    }
    let n = name.to_lowercase();
    let m = model.to_lowercase();
    if n.ends_with(" free") || n.ends_with("(free)") || m.ends_with(":free") || m.ends_with("-free") || n == "free" {
        return ModelPaid::Free;
    }
    match (cost["input"].as_f64(), cost["output"].as_f64()) {
        (Some(i), Some(o)) if i == 0.0 && o == 0.0 => ModelPaid::Free,
        _ => ModelPaid::Api,
    }
}

/// `opencode models`: `provider/model` a line, when the service gives nothing.
pub fn models_listed(output: &str) -> Vec<Model> {
    super::cursor::models_listed(output)
        .into_iter()
        .map(|mut m| {
            if let Some((p, rest)) = m.id.split_once('/') {
                m.provider = Some(p.to_string());
                m.name = rest.to_string();
            }
            m
        })
        .collect()
}

/// r12-settings: OpenCode's own copy of its catalogue (models.dev's), which it keeps on this computer and reads its
/// model names from: `$XDG_CACHE_HOME/opencode/models.json`, else `~/.cache/opencode/models.json` (OpenCode uses that
/// folder on a PC too). Read only; never fetched.
pub fn catalogue_path() -> Option<std::path::PathBuf> {
    if !super::line_turn::user_home_overridden()
        && let Some(x) = std::env::var_os("XDG_CACHE_HOME").filter(|x| !x.is_empty())
    {
        return Some(std::path::PathBuf::from(x).join("opencode").join("models.json"));
    }
    super::line_turn::user_home().map(|h| h.join(".cache").join("opencode").join("models.json"))
}

/// r12-settings: names from OpenCode's catalogue for the models `opencode models` listed by id only
/// (`provider/model`): each model's own name ("DeepSeek V4 Pro"), its provider's ("OpenCode Go"), and how it is paid
/// for by its price. A model the catalogue does not hold keeps what it had; the app tidies its id.
pub fn named_from_catalogue(models: &mut [Model], catalogue: &Value) {
    let Some(providers) = catalogue.as_object() else { return };
    for m in models.iter_mut() {
        let Some((p, id)) = m.id.split_once('/') else { continue };
        let Some(prov) = providers.get(p) else { continue };
        let pname = prov["name"].as_str().map(|n| n.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|n| !n.is_empty());
        let row = &prov["models"][id];
        let name = row["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).map(|n| crate::util::cap_chars(n, 60));
        if let Some(n) = &name {
            m.name = n.clone();
        }
        if let Some(pn) = &pname {
            m.provider = Some(crate::util::cap_chars(pn, 40));
        }
        if name.is_some() || pname.is_some() {
            let provider = m.provider.clone().unwrap_or_else(|| p.to_string());
            m.paid = Some(paid_of(p, &provider, id, &m.name, &row["cost"]));
        }
    }
}

/// r12-settings: the providers OpenCode is signed in to, from `auth list --format json` (a list of entries, or an
/// object keyed by provider), each by its name where the catalogue gives one, as its plan line ("OpenCode Go,
/// OpenRouter"). Nothing when it lists none.
pub fn providers_plan(text: &str, names: &HashMap<String, String>) -> Option<String> {
    let start = [text.find('['), text.find('{')].into_iter().flatten().min()?;
    let v: Value = serde_json::from_str(text[start..].trim()).ok()?;
    let ids: Vec<String> = match &v {
        Value::Array(a) => a
            .iter()
            .filter_map(|e| match e {
                Value::String(s) => Some(s.clone()),
                o => ["provider", "providerID", "id", "name"].iter().find_map(|k| o[*k].as_str().map(String::from)),
            })
            .collect(),
        Value::Object(o) => o.keys().cloned().collect(),
        _ => vec![],
    };
    let mut shown: Vec<String> = Vec::new();
    for id in ids.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let n = names.get(id).cloned().unwrap_or_else(|| id.to_string());
        if !shown.contains(&n) {
            shown.push(n);
        }
    }
    match shown.len() {
        0 => None,
        1..=3 => Some(shown.join(", ")),
        n => Some(format!("{}, and {} more", shown[..2].join(", "), n - 2)),
    }
}

/// OpenCode's own limits (`/api/experimental/usage/limits`, Lumen's `opencode_limits`): its Go plan's rolling five
/// hours, week and month. A console budget has no window of the protocol's and is left out. r27-usage: read first; the
/// Go key's reading (`opencode_go.rs`) only where it gives none. The plan's block is `go` (as OpenCode reports it) or `usage` (the
/// shape opencode.ai's own usage answer has, should a version pass that through); a reset is milliseconds or an
/// ISO 8601 time.
pub fn usage_from(info: &Value) -> Vec<UsageWindow> {
    let go = if info["go"].is_object() { &info["go"] } else { &info["usage"] };
    [("rolling", UsageWindowName::FiveHours), ("weekly", UsageWindowName::Week), ("monthly", UsageWindowName::Month)]
        .into_iter()
        .filter_map(|(k, name)| {
            let m = &go[k];
            let pct = m["percent"].as_f64()?;
            Some(UsageWindow {
                name,
                used_pct: pct.clamp(0.0, 100.0),
                resets_at: match &m["resetsAt"] {
                    Value::String(t) => super::antigravity::rfc3339_ms(t),
                    v => v.as_f64().map(|t| t as i64),
                },
                model: None,
                group: None,
                group_models: vec![],
            })
        })
        .collect()
}

/// An empty folder of the engine's own that OpenCode's service is asked about, so that asking never makes it carry
/// on the unfinished sessions of some folder of the person's (Lumen's `opencode_quiet_folder`).
fn quiet_folder(home: &std::path::Path) -> std::path::PathBuf {
    let p = home.join("opencode-quiet");
    let _ = std::fs::create_dir_all(&p);
    p
}

/// What a server of Lumen's own told the probe: OpenCode's catalogue (models, providers) and its limits report.
struct Served {
    rows: Vec<Value>,
    providers: Vec<Value>,
    /// r26-usage: `/api/experimental/usage/limits`' `data`, where it answered 200 (`Null`: not signed in to Console).
    limits: Option<Value>,
}

/// r17-agents: OpenCode's catalogue (`/api/model`, `/api/provider`) read from a server of Lumen's own for the
/// question, stopped when read; `None` where it will not start (the probe then asks `opencode api`). r18-effort:
/// `Err` when its server did not start at all (worth one more try), `Ok(None)` when it answered with no models.
/// r26-usage: its limits report is asked of the same server, before it stops (`limits_of`).
async fn served_catalogue(
    exe: &std::path::Path,
    home: &std::path::Path,
    search: &Search,
) -> Result<Option<Served>, ()> {
    if !serve_wanted(Some(exe)) {
        return Ok(None);
    }
    let mut env = vec![("CLAUDECODE".to_string(), None), ("CLAUDE_CODE_ENTRYPOINT".to_string(), None)];
    env.extend(search.instance_env());
    let lease = match server::acquire(exe, &quiet_folder(home), &env, false).await {
        Ok(l) => l,
        Err(why) => {
            // r18-effort: said, so a real run's log tells why a look fell back to `opencode models` (no levels).
            eprintln!("lumen-engine: OpenCode's catalogue server did not start for its levels: {why}");
            return Err(());
        }
    };
    let list = |v: Value| {
        let v = if v.get("data").is_some() { v["data"].clone() } else { v };
        v.as_array().cloned().unwrap_or_default()
    };
    let rows = match lease.0.call("GET", "/api/model", None).await {
        Ok((200, v)) => list(v),
        _ => vec![],
    };
    let providers = match lease.0.call("GET", "/api/provider", None).await {
        Ok((200, v)) => list(v),
        _ => vec![],
    };
    let limits = match lease.0.call("GET", LIMITS_PATH, None).await {
        Ok((200, v)) => Some(answer_data(v)),
        _ => None,
    };
    drop(lease);
    Ok((!rows.is_empty() || limits.is_some()).then_some(Served { rows, providers, limits }))
}

/// OpenCode's limits report (OpenCode 2.4's `experimental.usage.limits`).
const LIMITS_PATH: &str = "/api/experimental/usage/limits";

/// An OpenCode answer's own value: its `data` where it is wrapped (`{location, data}` or `{data}`), else itself.
fn answer_data(v: Value) -> Value {
    if v.get("data").is_some() { v["data"].clone() } else { v }
}

/// r26-usage: the first JSON value in what `opencode api` wrote, whatever comes after it. `probe::ask` gives its
/// standard output then its standard error, and a line there after the answer (a warning of OpenCode's) made the
/// whole answer unreadable.
pub fn first_json(text: &str) -> Option<Value> {
    let start = [text.find('{'), text.find('[')].into_iter().flatten().min()?;
    serde_json::Deserializer::from_str(&text[start..]).into_iter::<Value>().next()?.ok()
}

/// r26-usage: the windows of OpenCode's limits report, from Lumen's own server first (as the catalogue is read), else
/// from `opencode api`, which goes through OpenCode's background service. `None` when neither gave a window.
fn limits_of(served: Option<&Value>, asked: Option<&Value>) -> Option<Vec<UsageWindow>> {
    [served, asked].into_iter().flatten().map(usage_from).find(|w| !w.is_empty())
}

/// r18-effort: the levels OpenCode's catalogue last gave each model, kept in the data folder so a look that can only
/// list the models (`opencode models`, no variants) still offers them, also after the engine starts again.
fn levels_file(home: &std::path::Path) -> std::path::PathBuf {
    home.join("opencode-levels.json")
}

/// Keeps what a read of the catalogue said of each model's levels (`[]` too: a model that has none).
pub fn keep_levels(home: &std::path::Path, models: &[Model]) {
    let map: serde_json::Map<String, Value> =
        models.iter().filter_map(|m| Some((m.id.clone(), json!(m.efforts.as_ref()?)))).collect();
    if !map.is_empty() {
        let _ = std::fs::write(levels_file(home), Value::Object(map).to_string());
    }
}

/// A model listed with no word on its levels takes those last read for it: this run's (`variants`), else the kept file's.
pub fn known_levels(exe: &std::path::Path, home: &std::path::Path, models: &mut [Model]) {
    let kept: Value = std::fs::read(levels_file(home)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    let v = variants().lock().unwrap_or_else(|p| p.into_inner());
    for m in models.iter_mut().filter(|m| m.efforts.is_none()) {
        m.efforts = v.get(&(exe.to_path_buf(), m.id.clone())).cloned().or_else(|| variants_of(&json!({"variants": kept[&m.id]})));
    }
}

async fn api(exe: &std::path::Path, home: &std::path::Path, cwd: &std::path::Path, path: &str) -> Option<Value> {
    let header = format!("x-opencode-directory:{}", crate::proc::display_path(&quiet_folder(home)));
    let (code, text) =
        crate::probe::ask(exe, &["api", "GET", path, "-H", &header], cwd, None, Duration::from_secs(30)).await?;
    if code != 0 {
        return None;
    }
    first_json(&text).map(answer_data)
}

/// The probe: signed in (`auth list`), the models with their variants and providers (OpenCode's service, else
/// `opencode models`), and its limits: what its own service reports first, else (r27-usage) OpenCode Go's meters from
/// its usage address with the key OpenCode itself uses (`opencode_go.rs`, read-only). None of it starts a session.
pub async fn probe(search: &Search, home: &std::path::Path, go: &super::opencode_go::GoReach) -> Option<Found> {
    let exe = search.find("opencode")?;
    let scratch = crate::probe::Scratch::new(home);
    let mut found = Found::default();
    let limit = Duration::from_secs(20);
    let mut auth = None;
    if let Some((code, text)) =
        crate::probe::ask(&exe, &["auth", "list", "--format", "json"], &scratch.0, None, limit).await
    {
        found.signed_in = signed_in_from(code, &text);
        auth = Some(text);
    }
    // r12-settings: OpenCode's own catalogue on this computer, for names (never fetched).
    let catalogue: Value = catalogue_path()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    let mut names: HashMap<String, String> = catalogue
        .as_object()
        .map(|o| o.iter().filter_map(|(k, p)| Some((k.clone(), p["name"].as_str()?.trim().to_string()))).collect())
        .unwrap_or_default();
    // r17-agents: through a server of Lumen's own first (`opencode serve`, as a turn does): `opencode api` asks a
    // server already running and gives nothing where none is, which left every model with no levels.
    let mut served = served_catalogue(&exe, home, search).await;
    if served.is_err() && serve_wanted(Some(&exe)) {
        // r18-effort: once more after a moment (a look beside another `opencode serve` starting, as several refreshes
        // at once do, came back with nothing on her PC), before the list with no levels.
        tokio::time::sleep(Duration::from_millis(1_500)).await;
        served = served_catalogue(&exe, home, search).await;
    }
    let served = served.ok().flatten();
    let mut rows = served.as_ref().map(|s| s.rows.clone()).unwrap_or_default();
    if rows.is_empty() {
        rows = api(&exe, home, &scratch.0, "/api/model").await.and_then(|v| v.as_array().cloned()).unwrap_or_default();
    }
    let read_levels = !rows.is_empty();
    if rows.is_empty() {
        if let Some((0, text)) = crate::probe::ask(&exe, &["models"], &scratch.0, None, limit).await {
            found.models = models_listed(&text);
            named_from_catalogue(&mut found.models, &catalogue);
            // r18-effort (Sam's 06, "no effort levels almost all the time"): `opencode models` says no variants, and
            // this list replaced the whole of the last one (probe.rs), so every model lost the levels OpenCode's own
            // catalogue gave a look before. Each keeps the levels last read for it: this run's, else the data folder's.
            known_levels(&exe, home, &mut found.models);
            // Round 19 (addfix): at a fresh start nothing is kept yet, so no model has levels: read again by itself.
            found.levels_later = !found.models.is_empty() && found.models.iter().all(|m| m.efforts.is_none());
        }
    } else {
        let providers = match served.as_ref().map(|s| s.providers.clone()).filter(|p| !p.is_empty()) {
            Some(p) => p,
            None => api(&exe, home, &scratch.0, "/api/provider").await.and_then(|v| v.as_array().cloned()).unwrap_or_default(),
        };
        for p in &providers {
            if let (Some(id), Some(n)) = (p["id"].as_str(), p["name"].as_str()) {
                names.insert(id.to_string(), n.trim().to_string());
            }
        }
        found.models = models_from(&rows, &providers);
        keep_levels(home, &found.models);
    }
    // r17-agents: the agent's list too, every model's levels merged, as the other agents give it (an app that reads
    // only `Agent.efforts`, and a model a list gives none for).
    for m in &found.models {
        crate::probe::merge_levels(&mut found.efforts, m.efforts.as_deref());
    }
    found.efforts.sort_by_key(|e| EFFORT_ORDER.iter().position(|x| x == e).unwrap_or(EFFORT_ORDER.len()));
    if found.signed_in == Some(true) {
        found.plan = auth.as_deref().and_then(|t| providers_plan(t, &names));
    }
    {
        let mut v = variants().lock().unwrap_or_else(|p| p.into_inner());
        for m in &found.models {
            let key = (exe.clone(), m.id.clone());
            match &m.efforts {
                Some(e) => {
                    v.insert(key, e.clone());
                }
                // r18-effort: only a read of the catalogue says a model has lost its levels; a list without them does not.
                None if read_levels => {
                    v.remove(&key);
                }
                None => {}
            }
        }
    }
    // r24-usage: the Go plan's meters from OpenCode's own report first (r27-usage: the Go key after it, below). Where
    // neither gives meters the usage stays unread, which the app words as limits it can't read. r26-usage (Sam's 2, "OpenCode lost
    // its usage"): asked of Lumen's own server first, as the catalogue is; `opencode api` answers only through
    // OpenCode's background service, which may be down, still starting or of an older version (it is used whatever
    // its version), and then the meters were gone.
    let from_served = served.as_ref().and_then(|s| s.limits.clone());
    let asked = match limits_of(from_served.as_ref(), None) {
        Some(_) => None,
        None => api(&exe, home, &scratch.0, LIMITS_PATH).await,
    };
    found.usage = limits_of(from_served.as_ref(), asked.as_ref());
    // r27-usage (Sam's answer 2, "Yes read Opencode sign in files"): a Go key alone (no Console sign-in) has no report
    // (`data: null`), so the Go plan's meters are asked of its usage address with that key, as old Lumen did.
    if found.usage.is_none() {
        found.usage = super::opencode_go::read(go, search.instance_env()).await;
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// r17-realturns (O3): a field with a title and a description asks the description, the title its header; a field
    /// with only a title asks the title, as before.
    #[test]
    fn a_form_field_asks_its_description_under_its_title() {
        let form = json!({"title": "A question", "fields": [
            {"key": "topic", "type": "string", "title": "Topic", "description": "What would you like to look into?", "custom": true,
             "options": [{"label": "Something recent", "description": "Current news or events from the web"}, {"label": "Help me choose"}]},
            {"key": "tests", "type": "boolean", "title": "Run the tests after?"}
        ]});
        let (q, _) = form_question(&form).unwrap();
        assert_eq!((q.text.as_str(), q.header.as_deref()), ("What would you like to look into?", Some("Topic")));
        assert_eq!((q.more[0].text.as_str(), q.more[0].header.as_deref()), ("Run the tests after?", None));
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    /// R25-LIMITS.md: Lumen's server is given OpenCode's `timeout` of `hand::OPENCODE_CALL_SECS` in a thread's run and a
    /// server's, which OpenCode 2.4 makes the call's limit (measured: a 900-second call was waited for), and never
    /// codemode, whose own wrapper the measuring run went through when it was left on.
    #[test]
    fn lumen_s_server_has_opencode_s_call_limit() {
        let want = format!("\"timeout\":{}", crate::tools::hand::OPENCODE_CALL_SECS * 1000);
        let thread = config(Access::Auto, &[], &[], Some("http://127.0.0.1:9/mcp/t"));
        let served = server_config(Some("http://127.0.0.1:9/mcp/t"), vec![]);
        for c in [&thread, &served] {
            let v: serde_json::Value = serde_json::from_str(c).unwrap();
            assert_eq!(v["mcp"]["lumen"]["timeout"].as_u64(), Some(crate::tools::hand::OPENCODE_CALL_SECS * 1000), "{c}");
            assert_eq!(v["mcp"]["lumen"]["codemode"], serde_json::json!(false), "{c}");
            assert!(c.replace(' ', "").contains(&want), "{c}");
        }
        assert!(crate::tools::hand::OPENCODE_CALL_SECS >= crate::tools::hand::CALL_SECS);
    }

    #[test]
    fn a_threads_effort_is_a_variant_the_model_has() {
        let spark = s(&["low", "medium", "high"]);
        let own = s(&["fast", "deep"]);
        assert_eq!(model_arg("go/spark", Some("high"), Some(&spark)), "go/spark#high");
        assert_eq!(model_arg("go/spark", Some("max"), Some(&spark)), "go/spark#high");
        assert_eq!(model_arg("go/spark", Some("minimal"), Some(&spark)), "go/spark#low");
        assert_eq!(model_arg("go/spark", None, Some(&spark)), "go/spark");
        assert_eq!(model_arg("go/own", Some("deep"), Some(&own)), "go/own#deep");
        assert_eq!(model_arg("go/own", Some("high"), Some(&own)), "go/own");
        assert_eq!(model_arg("go/plain", Some("high"), Some(&[])), "go/plain");
        assert_eq!(model_arg("x/unknown", Some("high"), None), "x/unknown");
        assert_eq!(model_arg("go/spark#low", Some("high"), Some(&spark)), "go/spark#low");
    }

    #[test]
    fn every_level_is_held_by_the_runs_own_settings() {
        let c = |a| serde_json::from_str::<Value>(&config(a, &[], &[], None)).unwrap();
        assert_eq!(c(Access::Plan)["permission"], json!({"edit": "deny", "bash": "deny", "question": "deny"}));
        assert_eq!(c(Access::AcceptEdits)["permission"], json!({"edit": "allow", "bash": "ask", "question": "deny"}));
        assert_eq!(c(Access::Auto)["permission"], json!({"edit": "allow", "bash": "allow", "question": "deny"}));
        assert_eq!(c(Access::FullAccess)["permission"], json!({"question": "deny"}));
        for a in Access::ALL {
            assert_eq!(c(a)["agent"]["build"]["permission"], c(a)["permission"]);
            assert_eq!(c(a)["agent"]["plan"]["permission"], json!({"question": "deny"}));
        }
        assert_eq!(
            args(Access::FullAccess, None, None, false),
            s(&["run", "--format", "json", "--thinking", "--auto", "--standalone"])
        );
        assert_eq!(
            args(Access::Plan, Some("a/b#high"), Some("ses_1"), true),
            s(&["run", "--format", "json", "--thinking", "--standalone", "-m", "a/b#high", "-s", "ses_1", "--fork"])
        );
    }

    #[test]
    fn an_allowed_command_is_allowed_exactly_and_last() {
        let text = config(Access::AcceptEdits, &s(&["npm test", "rm *.o"]), &s(&["/tmp/att"]), None);
        assert!(text.starts_with(
            r#"{"permission":{"edit":"allow","bash":{"*":"ask","npm test":"allow"},"question":"deny","external_directory":{"#
        ));
        assert!(nameable("npm test") && !nameable("rm *.o") && !nameable(" "));
    }

    #[test]
    fn variants_models_limits_and_sign_in() {
        let rows = vec![
            json!({"providerID": "go", "modelID": "spark", "name": "Spark", "variants": [{"id": "low"}, {"id": "high"}, {"id": "high"}, {"id": "two words"}]}),
            json!({"providerID": "openai", "modelID": "gpt-6", "name": "GPT-6", "variants": {"minimal": {}, "high": {}}}),
            json!({"providerID": "x", "modelID": "old", "status": "deprecated"}),
            json!({"providerID": "x", "modelID": "off", "enabled": false}),
            json!({"providerID": "zen", "id": "free", "name": "Free"}),
        ];
        let m = models_from(&rows, &[json!({"id": "go", "name": "OpenCode  Go"})]);
        type Row<'a> = (&'a str, &'a str, Option<&'a str>, Option<Vec<String>>);
        let got: Vec<Row> =
            m.iter().map(|m| (m.id.as_str(), m.name.as_str(), m.provider.as_deref(), m.efforts.clone())).collect();
        assert_eq!(
            got,
            vec![
                ("go/spark", "Spark", Some("OpenCode Go"), Some(s(&["low", "high"]))),
                ("openai/gpt-6", "GPT-6", Some("openai"), Some(s(&["high", "minimal"]))),
                ("zen/free", "Free", Some("zen"), None),
            ]
        );
        let w = usage_from(
            &json!({"go": {"rolling": {"percent": 40, "resetsAt": 1900000000000i64}, "monthly": {"percent": 120}}}),
        );
        assert_eq!(w.len(), 2);
        assert_eq!(
            (w[0].name, w[0].used_pct, w[0].resets_at),
            (UsageWindowName::FiveHours, 40.0, Some(1_900_000_000_000))
        );
        assert_eq!((w[1].name, w[1].used_pct), (UsageWindowName::Month, 100.0));
        assert_eq!(signed_in_from(0, "[]"), Some(false));
        assert_eq!(signed_in_from(0, "Credentials\n[{\"name\":\"OpenCode Go\"}]"), Some(true));
        assert_eq!(signed_in_from(1, ""), Some(false));
        assert_eq!(version_of("opencode v2.2.6").as_deref(), Some("2.2.6"));
        assert!(too_old("1.4.0") && !too_old("2.2.6"));
        let l = models_listed("anthropic/claude-opus-5-5\nopenai/gpt-6-sol");
        assert_eq!(
            (l[0].id.as_str(), l[0].name.as_str(), l[0].provider.as_deref()),
            ("anthropic/claude-opus-5-5", "claude-opus-5-5", Some("anthropic"))
        );
    }

    /// r24-usage: OpenCode's report in either shape, with resets as milliseconds or ISO 8601; nothing without one.
    #[test]
    fn opencode_gos_meters_from_its_own_report_only() {
        let w = usage_from(&json!({"usage": {
            "rolling": {"status": "ok", "percent": 12.5, "resetsAt": "2026-12-04T15:30:00Z"},
            "weekly": {"status": "ok", "percent": 3, "resetsAt": "soon"},
            "monthly": {"status": "ok", "percent": 140, "resetsAt": 1_900_000_000_000i64},
        }}));
        let got: Vec<_> = w.iter().map(|w| (w.name, w.used_pct, w.resets_at)).collect();
        assert_eq!(
            got,
            [
                (UsageWindowName::FiveHours, 12.5, Some(1_796_398_200_000)),
                (UsageWindowName::Week, 3.0, None),
                (UsageWindowName::Month, 100.0, Some(1_900_000_000_000)),
            ]
        );
        assert!(usage_from(&json!({})).is_empty(), "no report: no meters, never a guess");
        assert!(usage_from(&json!({"go": {"rolling": {"status": "ok"}}})).is_empty(), "no percent: no meter");
    }

    /// r26-usage (Sam's 2): OpenCode 2.4.2's answer as its server gives it (`Location.response`: `{location, data}`),
    /// each window with its own reset; `data: null` (not signed in to OpenCode Console) is no meter; Lumen's own
    /// server's report comes before `opencode api`'s, which is read only when that one gave none.
    #[test]
    fn opencodes_report_from_its_server_with_every_reset() {
        let m = |p: f64, at: i64| json!({"percent": p, "limited": false, "resetsAt": at});
        let answer = json!({"location": {"directory": "/q"}, "data": {
            "workspace": {"id": "wrk_1", "usageURL": "https://example.invalid/wrk_1/activity/overview"},
            "go": {"rolling": m(40.0, 1_900_000_000_000), "weekly": m(12.0, 1_900_300_000_000), "monthly": m(5.0, 1_901_000_000_000)},
            "budgets": []
        }});
        let w = limits_of(Some(&answer_data(answer)), None).unwrap();
        let got: Vec<_> = w.iter().map(|w| (w.name, w.used_pct, w.resets_at)).collect();
        assert_eq!(
            got,
            [
                (UsageWindowName::FiveHours, 40.0, Some(1_900_000_000_000)),
                (UsageWindowName::Week, 12.0, Some(1_900_300_000_000)),
                (UsageWindowName::Month, 5.0, Some(1_901_000_000_000)),
            ]
        );
        let none = answer_data(json!({"location": {"directory": "/q"}, "data": null}));
        assert!(limits_of(Some(&none), None).is_none(), "not signed in to Console: no meter, never a guess");
        let asked = json!({"go": {"rolling": m(7.0, 1)}});
        let asked_only = limits_of(Some(&none), Some(&asked)).unwrap();
        assert_eq!(asked_only[0].used_pct, 7.0, "opencode api's when the server gave none");
        let served = json!({"go": {"weekly": m(9.0, 1)}});
        assert_eq!(limits_of(Some(&served), Some(&asked)).unwrap()[0].used_pct, 9.0, "Lumen's own server's first");
    }

    /// r26-usage: what `opencode api` wrote is read up to its answer's end; a line after it (its standard error, as
    /// `probe::ask` gives it) no longer loses the whole answer.
    #[test]
    fn opencode_apis_answer_is_read_whatever_follows_it() {
        let text = "{\"data\":{\"go\":{\"rolling\":{\"percent\":25,\"resetsAt\":1}}}}\nWarning: Server at http://127.0.0.1:4096 has version 2.3.2; this client is 2.4.2. Continuing anyway.\n";
        let v = answer_data(first_json(text).unwrap());
        assert_eq!(usage_from(&v)[0].used_pct, 25.0);
        assert_eq!(first_json("notice: starting\n[1, 2]\n{tail").unwrap(), json!([1, 2]));
        assert!(first_json("HTTP 404 Not Found").is_none());
    }

    /// r27-usage: the probe asks OpenCode's own report first and reads OpenCode Go's key only after it gave no meters;
    /// the key is read only in `opencode_go.rs` (read-only, sent only to the usage address), never in the probe itself.
    #[test]
    fn the_probe_reads_the_go_key_only_after_opencodes_own_report() {
        let src = include_str!("opencode.rs");
        let probe = &src[src.find("pub async fn probe(").unwrap()..src.find("#[cfg(test)]").unwrap()];
        let own = probe.find("found.usage = limits_of(").expect("OpenCode's own report");
        let go = probe.find("opencode_go::read(").expect("the Go key's reading");
        assert!(own < go && probe[own..go].contains("if found.usage.is_none()"), "the Go key only after the report gave none");
        for elsewhere in ["auth.json", "opencode.db", "OPENCODE_API_KEY", "opencode.ai"] {
            assert!(!probe.contains(elsewhere), "the probe itself names {elsewhere}");
        }
        let go = include_str!("opencode_go.rs");
        let code = &go[..go.find("#[cfg(test)]").unwrap()];
        assert!(code.contains("SQLITE_OPEN_READ_ONLY"), "OpenCode's database is opened read-only");
        for never in ["fs::write", "eprintln!", "println!", "log::", "tracing::"] {
            assert!(!code.contains(never), "opencode_go.rs must not {never}");
        }
    }

    #[test]
    fn each_model_is_grouped_by_how_it_is_paid() {
        let c = |i: f64, o: f64| json!({"input": i, "output": o});
        let none = Value::Null;
        assert_eq!(paid_of("zai-coding-plan", "Z.AI Coding Plan", "glm-5.4", "GLM-5.4", &c(1.0, 2.0)), ModelPaid::Plan);
        assert_eq!(paid_of("opencode-go", "OpenCode Go", "hungerg-free", "HungerG Free", &none), ModelPaid::Plan);
        assert_eq!(paid_of("github-copilot", "GitHub Copilot", "gpt-6", "GPT-6", &none), ModelPaid::Plan);
        assert_eq!(paid_of("opencode", "OpenCode", "seaglass-alpha-free", "Seaglass Alpha Free", &none), ModelPaid::Free);
        assert_eq!(paid_of("openrouter", "OpenRouter", "x/y:free", "Y", &c(0.5, 1.0)), ModelPaid::Free);
        assert_eq!(paid_of("openrouter", "OpenRouter", "solar-mini", "Solar Mini 4.5", &c(0.0, 0.0)), ModelPaid::Free);
        assert_eq!(paid_of("openrouter", "OpenRouter", "gemini-4-neon", "Gemini 4 Neon", &c(1.25, 10.0)), ModelPaid::Api);
        assert_eq!(paid_of("openrouter", "OpenRouter", "daisyrose", "DaisyRose 27B", &none), ModelPaid::Api);
        let m = models_from(&[json!({"providerID": "zen", "modelID": "free", "name": "Free", "cost": {"input": 0, "output": 0}})], &[]);
        assert_eq!(m[0].paid, Some(ModelPaid::Free));
    }

    #[test]
    fn refusals_are_told_from_failures() {
        assert!(refused("The user rejected permission to use this specific tool call."));
        assert!(refused("The user has specified a rule which prevents you from using this specific tool call."));
        assert!(!refused("Command failed with exit code 1"));
    }
}
