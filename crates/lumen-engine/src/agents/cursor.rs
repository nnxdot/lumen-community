//! Cursor, driven as today's Lumen drives it (`Server/lumen-server.py`, `LineRun` and `CursorParser`): one
//! `cursor-agent -p` process per message, its message on standard input, `--output-format stream-json
//! --stream-partial-output` read line by line, the session continued with `--resume`. What each access level passes
//! is `Server/testdata/access-levels.json`: nothing at Plan (print mode proposes edits and runs no command it would
//! need a yes for), `--force` at Auto-edit and Full access, `--auto-review` at Auto.
//!
//! Cursor's print mode has nobody to ask, and nothing on its command line holds it to one command: below Full access
//! it runs commands without asking at Auto-edit (`Agent.access.acceptEdits` is `unasked`), and its own classifier
//! decides at Auto. So the driver raises no request; what Cursor refused shows as a denied step. AGENTS-A.md.
//!
//! Every shape read here comes from today's Lumen's parser and its test fakes, or from Cursor's documentation of
//! stream-json as remembered; none was seen from a real `cursor-agent` by this engine. The report lists each.

use std::{collections::HashMap, path::PathBuf, time::Duration};

use lumen_proto::*;
use serde_json::Value;

use super::{
    AgentDriver, BoxFuture, RunCtx, RunOutcome, RunSink,
    child::AgentChild,
    claude::{short_path, signed_out, step_id},
    describe, one_line,
};
use crate::{probe::Found, proc::Search, util::now_ms};

pub struct Cursor;

/// The program's names, in the order they are looked for (its installer makes both).
pub const NAMES: [&str; 2] = ["cursor-agent", "agent"];

/// After its result, how long the program has to end by itself; what it writes meanwhile is still read.
const AFTER_RESULT: Duration = Duration::from_secs(10);

pub fn find(search: &Search) -> Option<PathBuf> {
    NAMES.iter().find_map(|n| search.find(n))
}

/// What each level adds to the command line (`access-levels.json`, `cursor`).
pub fn level_args(access: Access) -> &'static [&'static str] {
    match access {
        // A level this engine does not know is never run; were it reached, it is the narrowest, never Full access.
        Access::Plan | Access::Unknown => &[],
        Access::Auto => &["--auto-review"],
        Access::AcceptEdits | Access::FullAccess => &["--force"],
    }
}

/// The whole command line for a run. The message is not on it: it goes in on standard input, which print mode reads
/// when no message is on its command line (any length, and nothing passes through `cmd.exe` on Windows).
pub fn args(ctx: &RunCtx) -> Vec<String> {
    let mut a: Vec<String> = ["-p", "--output-format", "stream-json", "--stream-partial-output", "--trust"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    a.extend(level_args(ctx.access).iter().map(|s| s.to_string()));
    if let Some(m) = &ctx.model {
        a.extend(["--model".into(), m.clone()]);
    }
    if let Some(s) = &ctx.session {
        a.extend(["--resume".into(), s.clone()]);
    }
    a.extend(["--workspace".into(), crate::proc::display_path(&ctx.cwd)]);
    // A bot's job: Lumen's tools are in its folder's `.cursor/mcp.json` (`run`), loaded without asking.
    if ctx.tools.is_some() {
        a.push("--approve-mcps".into());
    }
    a
}

/// What Cursor is told: in a new session the memory block first, then the message with the attached files named.
pub fn prompt(ctx: &RunCtx) -> String {
    ctx.prompt_text(false, ctx.session.is_none(), false)
}

impl AgentDriver for Cursor {
    fn id(&self) -> &str {
        "cursor"
    }

    fn detect(&self, search: &Search) -> BoxFuture<Agent> {
        let search = search.clone();
        Box::pin(async move {
            let (name, mark, access) = describe("cursor");
            let found = find(&search);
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
            Agent {
                id: "cursor".into(),
                name: name.into(),
                mark: mark.into(),
                installed: found.is_some(),
                problem: (found.is_some() && version.is_none()).then_some(AgentProblem::FailedToStart),
                version,
                models: vec![],
                default_model: None,
                efforts: None,
                access,
                can: super::abilities("cursor"),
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

/// "2026.11.05-1a2b3c" or "cursor-agent 2026.11.05" -> its last word.
pub fn version_of(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let v = line.rsplit(' ').next()?.trim_start_matches('v').to_string();
    v.chars().next().is_some_and(|c| c.is_ascii_digit()).then_some(v)
}

fn fail(message: impl Into<String>, exit_code: Option<i32>, log: Vec<String>) -> RunOutcome {
    RunOutcome::Failed(Failure { message: message.into(), exit_code, log: (!log.is_empty()).then_some(log) })
}

/// A run; for a bot's job with Lumen's tools written in its folder's `.cursor/mcp.json` for the run alone.
async fn run(ctx: RunCtx, sink: RunSink) -> RunOutcome {
    let (file, secrets) = crate::bots::cursor_mcp_file(&ctx).unzip();
    let out = run_inner(ctx, sink, secrets.unwrap_or_default()).await;
    if let Some(f) = file {
        let _ = std::fs::remove_file(f);
    }
    out
}

async fn run_inner(ctx: RunCtx, sink: RunSink, secrets: Vec<(String, Option<String>)>) -> RunOutcome {
    let Some(program) = find(&ctx.search) else {
        return fail("Cursor is not installed", None, vec![]);
    };
    let env = vec![
        ("CLAUDECODE".to_string(), None),
        ("CLAUDE_CODE_ENTRYPOINT".to_string(), None),
        ("NO_COLOR".to_string(), Some("1".to_string())),
        ("LUMEN_NEXT_THREAD".to_string(), Some(ctx.thread_id.clone())),
    ];
    let mut env = env;
    env.extend(secrets);
    let mut child = match AgentChild::start_for(&ctx, &program, &args(&ctx), &ctx.cwd, &env).await {
        Ok(c) => c,
        Err(e) => {
            sink.problem("cursor", AgentProblem::FailedToStart);
            return fail(format!("Cursor did not start: {e}"), None, vec![]);
        }
    };
    child.send(prompt(&ctx));
    child.close_input();
    let mut p = Parser::new(sink.clone(), ctx.cwd.to_string_lossy().into_owned());
    let mut result_at: Option<tokio::time::Instant> = None;
    loop {
        let deadline = result_at.map(|t| t + AFTER_RESULT);
        tokio::select! {
            line = child.next_line() => match line {
                Some(l) => {
                    p.line(&l);
                    if p.outcome.is_some() && result_at.is_none() {
                        result_at = Some(tokio::time::Instant::now());
                    }
                }
                None => break,
            },
            _ = ctx.stopped() => {
                child.stop(Duration::from_secs(2)).await;
                return RunOutcome::Stopped;
            }
            _ = async { tokio::time::sleep_until(deadline.unwrap()).await }, if deadline.is_some() => {
                child.stop(Duration::from_secs(2)).await;
                break;
            }
        }
    }
    p.end_open();
    let code = child.finish().await;
    let log = child.stderr_lines(50);
    match p.outcome.take() {
        Some(Ok(())) => RunOutcome::Done,
        Some(Err(text)) => {
            if signed_out(&text) || log.iter().any(|l| signed_out(l)) {
                sink.problem("cursor", AgentProblem::NotSignedIn);
            }
            fail(text, code, log)
        }
        None => {
            if log.iter().any(|l| signed_out(l)) {
                sink.problem("cursor", AgentProblem::NotSignedIn);
            }
            let said = last_line(&log);
            let text = match code {
                Some(0) => said.unwrap_or_else(|| "Cursor ended without a result".into()),
                _ => said.unwrap_or_else(|| "Cursor stopped. Check that it is signed in (cursor-agent login).".into()),
            };
            fail(text, code, log)
        }
    }
}

/// What went wrong, from what a CLI printed as it failed (Lumen's `last_line`): its last line that names an error,
/// else its last line that is not a stack frame, a caret or Node's version footer.
pub fn last_line(lines: &[String]) -> Option<String> {
    let lines: Vec<&str> = lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    let noise = |l: &str| {
        l.starts_with("at ")
            || l.chars().all(|c| c == '^')
            || l.starts_with("Node.js v")
            || l.starts_with("(Use `node --trace")
            || l == "{"
            || l == "}"
            || l == "},"
            || ["code:", "errno:", "syscall:"].iter().any(|p| l.starts_with(p))
    };
    let named = |l: &str| {
        let t = l.to_lowercase();
        [
            "error",
            "exception",
            "failed",
            "denied",
            "not found",
            "invalid",
            "unauthorized",
            "unauthorised",
            "forbidden",
            "api key",
            "quota",
            "not logged in",
        ]
        .iter()
        .any(|w| t.contains(w))
    };
    let meaningful: Vec<&str> = lines.iter().copied().filter(|l| !noise(l)).collect();
    meaningful
        .iter()
        .rev()
        .find(|l| named(l))
        .or_else(|| meaningful.last())
        .or_else(|| lines.last())
        .map(|l| l.to_string())
}

/// A tool's name as Lumen knows it (Lumen's `TOOL_NAMES`): another CLI's `read_file`, `run_terminal_cmd`, `shell`… as
/// Claude Code's `Read`, `Bash` and the rest.
pub fn tool_name(name: &str) -> String {
    let n = name.to_ascii_lowercase();
    let known = match n.as_str() {
        "read" | "read_file" | "readfile" | "view" => "Read",
        "write" | "write_file" | "writefile" | "create" => "Write",
        "edit" | "replace" | "edit_file" | "str_replace" | "patch" | "apply_patch" | "multiedit" | "search_replace" => {
            "Edit"
        }
        "bash" | "shell" | "run_shell_command" | "run_terminal_cmd" | "terminal" => "Bash",
        "grep" | "search_file_content" | "search" | "codebase_search" => "Grep",
        "glob" | "find" | "list" | "ls" | "list_directory" | "list_dir" => "Glob",
        "webfetch" | "web_fetch" | "fetch" => "WebFetch",
        "websearch" | "web_search" | "google_web_search" => "WebSearch",
        "todowrite" | "todo_write" | "write_todos" | "updatetodos" | "update_todos" => "TodoWrite",
        "task" => "Task",
        "delete" | "delete_file" => "Delete",
        "askquestion" | "ask_question" | "question" => "AskQuestion",
        _ => return name.to_string(),
    };
    known.to_string()
}

/// Another CLI's argument names as Claude Code's (Lumen's `tool_input`): `path`, `filePath` -> `file_path`, `cmd` ->
/// `command`, `oldString` -> `old_string`.
pub fn tool_input(v: &Value) -> Value {
    let Some(o) = v.as_object() else { return v.clone() };
    let mut o = o.clone();
    for (from, to) in [
        ("path", "file_path"),
        ("absolute_path", "file_path"),
        ("filePath", "file_path"),
        ("target_file", "file_path"),
        ("cmd", "command"),
        ("oldString", "old_string"),
        ("newString", "new_string"),
        ("fileText", "content"),
        ("subagentType", "subagent_type"),
    ] {
        if !o.contains_key(to)
            && let Some(x) = o.get(from).cloned()
        {
            o.insert(to.to_string(), x);
        }
    }
    Value::Object(o)
}

/// Lines in a text.
pub fn count_lines(s: &str) -> u32 {
    if s.is_empty() { 0 } else { s.lines().count() as u32 }
}

/// A todo list (Claude Code's `TodoWrite` shape, and the others' like it) as plan rows.
pub fn plan_rows(input: &Value) -> Option<Vec<PlanRow>> {
    let todos = input.get("todos").and_then(Value::as_array)?;
    Some(
        todos
            .iter()
            .filter_map(|t| {
                let text = t["content"].as_str().or(t["text"].as_str()).or(t["title"].as_str())?.to_string();
                let s = t["status"].as_str().unwrap_or("").to_ascii_lowercase();
                let state = if s.contains("complet") || s.contains("done") {
                    PlanState::Done
                } else if s.contains("progress") {
                    PlanState::Doing
                } else {
                    PlanState::Todo
                };
                Some(PlanRow { text, state })
            })
            .collect(),
    )
}

/// A tool call as a step, from its Claude Code-like name and arguments.
pub fn step_for(id: Id, name: &str, input: &Value, cwd: &str) -> Step {
    // r26-helpers (item 1): a sub-agent by another of its agents' names for it (OpenCode 2's `subagent`, …).
    if name != "Task" && super::subagent::is_own(name) {
        return super::subagent::step(id, name, input, None);
    }
    let s = |k: &str| input.get(k).and_then(Value::as_str).map(str::to_string);
    let path = s("file_path").or_else(|| s("notebook_path")).map(|p| short_path(&p, cwd));
    let mut step = Step::new(id, StepKind::Tool, now_ms());
    match name {
        "Bash" => {
            step.kind = StepKind::Run;
            step.command = s("command");
            step.cwd = s("workingDirectory").or_else(|| s("cwd")).or_else(|| Some(cwd.to_string()));
            step.detail = s("description");
        }
        "Read" => {
            step.kind = StepKind::Read;
            step.path = path;
        }
        "Edit" => {
            step.kind = StepKind::Edit;
            step.path = path;
            if input.get("old_string").is_some() || input.get("new_string").is_some() {
                step.del = Some(count_lines(&s("old_string").unwrap_or_default()));
                step.add = Some(count_lines(&s("new_string").unwrap_or_default()));
            }
        }
        "Write" => {
            step.kind = StepKind::Write;
            step.path = path;
            if let Some(c) = s("content") {
                step.add = Some(count_lines(&c));
                step.del = Some(0);
            }
        }
        "Grep" | "Glob" => {
            step.kind = StepKind::Search;
            step.title = Some(name.to_string());
            step.detail = s("pattern").or_else(|| s("query")).or(path).or_else(|| s("globPattern"));
        }
        "WebFetch" => {
            step.kind = StepKind::Fetch;
            step.detail = s("url");
        }
        "WebSearch" => {
            step.kind = StepKind::Search;
            step.title = Some(name.to_string());
            step.detail = s("query").or_else(|| s("searchTerm"));
        }
        "Task" => {
            step.kind = StepKind::Agent;
            step.title = s("subagent_type").or_else(|| Some("Task".into()));
            step.detail = s("description").or_else(|| s("prompt"));
        }
        _ => {
            step.title = Some(name.to_string());
            step.path = path.clone();
            step.detail = s("description").or_else(|| s("command")).or_else(|| s("url")).or_else(|| s("query"));
        }
    }
    if let Some(d) = &step.detail {
        step.detail = Some(one_line(d));
    }
    step
}

/// A result's words for a step's output, at most 200 lines (the engine keeps that many).
pub fn output_lines(text: &str) -> Vec<String> {
    let v: Vec<String> = text.lines().map(|l| l.trim_end_matches('\r').to_string()).collect();
    let n = v.len().saturating_sub(200);
    v[n..].to_vec()
}

fn text_of(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Null => None,
        other => Some(other.to_string()),
    }
}

/// Cursor's AskQuestion arguments' questions, wherever they sit in what it wrote (Lumen's `cursor_questions`).
pub fn questions_in(v: &Value) -> Vec<Value> {
    if let Some(o) = v.as_object() {
        if let Some(list) = o.get("questions").and_then(Value::as_array)
            && list.iter().any(|q| q["prompt"].as_str().is_some())
        {
            return list.iter().filter(|q| q["prompt"].as_str().is_some()).cloned().collect();
        }
        for inner in o.values() {
            let found = questions_in(inner);
            if !found.is_empty() {
                return found;
            }
        }
    } else if let Some(a) = v.as_array() {
        for inner in a {
            let found = questions_in(inner);
            if !found.is_empty() {
                return found;
            }
        }
    }
    vec![]
}

struct Parser {
    sink: RunSink,
    cwd: String,
    /// Text arrived as deltas since the last tool call: the whole message that follows repeats it.
    streamed: bool,
    wrote_any: bool,
    /// A tool call came between this text and the last: a blank line goes before it.
    gap: bool,
    thinking: Option<(Step, String)>,
    steps: HashMap<String, Step>,
    /// Its own AskQuestion, already said.
    told: bool,
    asked: Vec<Value>,
    outcome: Option<Result<(), String>>,
}

impl Parser {
    fn new(sink: RunSink, cwd: String) -> Parser {
        Parser {
            sink,
            cwd,
            streamed: false,
            wrote_any: false,
            gap: false,
            thinking: None,
            steps: HashMap::new(),
            told: false,
            asked: vec![],
            outcome: None,
        }
    }

    fn text(&mut self, t: &str) {
        if t.is_empty() {
            return;
        }
        if self.gap && self.wrote_any {
            self.sink.text("\n\n");
        }
        self.gap = false;
        self.sink.text(t);
        self.wrote_any = true;
    }

    fn line(&mut self, line: &str) {
        let Ok(ev) = serde_json::from_str::<Value>(line) else { return };
        let kind = ev["type"].as_str().unwrap_or("");
        if let Some(s) = ev["session_id"].as_str().filter(|s| !s.is_empty())
            && kind == "system"
        {
            self.sink.session(s);
        }
        match kind {
            "system" => {
                if ev["subtype"] == "init"
                    && let Some(m) = ev["model"].as_str().filter(|m| !m.is_empty())
                {
                    self.sink.model(m);
                }
            }
            "interaction_query" => self.own_question(&ev),
            "thinking" => {
                let text = ev["text"].as_str().or(ev["thinking"].as_str()).unwrap_or("");
                let completed = ev["subtype"] == "completed";
                if self.thinking.is_none() && (!text.is_empty() || completed) {
                    let s = Step::new(self.sink.step_id(), StepKind::Think, now_ms());
                    self.sink.step(s.clone());
                    self.thinking = Some((s, String::new()));
                }
                if let Some((_, t)) = &mut self.thinking {
                    if completed && !text.is_empty() {
                        // The completed event repeats the whole thought.
                        *t = text.to_string();
                    } else if t.len() < lumen_proto::THOUGHT_CHARS {
                        t.push_str(text);
                    }
                }
                if completed {
                    self.end_thinking();
                }
            }
            "assistant" => {
                self.end_thinking();
                let text: String = ev["message"]["content"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|c| c["text"].as_str())
                    .collect();
                if text.is_empty() {
                    return;
                }
                let delta = ev.get("timestamp_ms").is_some() && ev.get("model_call_id").is_none();
                if delta {
                    self.streamed = true;
                    self.text(&text);
                } else if !self.streamed {
                    self.text(&text);
                }
            }
            "tool_call" => {
                self.end_thinking();
                self.streamed = false;
                self.tool_call(&ev);
            }
            "result" => {
                self.end_thinking();
                if let Some(s) = ev["session_id"].as_str().filter(|s| !s.is_empty()) {
                    self.sink.session(s);
                }
                let spent = spent_of(&ev["usage"]);
                if spent != Spent::default() {
                    self.sink.spent(spent);
                }
                if self.outcome.is_none() {
                    self.outcome = Some(if ev["is_error"] == true {
                        Err(ev["result"]
                            .as_str()
                            .filter(|r| !r.trim().is_empty())
                            .map(str::to_string)
                            .unwrap_or_else(|| "Cursor ended with an error".into()))
                    } else {
                        Ok(())
                    });
                }
            }
            _ => {}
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

    /// At the end: a thought still open is closed, and a tool call that never got its result ends as stopped.
    fn end_open(&mut self) {
        self.end_thinking();
        for (_, mut s) in self.steps.drain() {
            s.state = StepState::Stopped;
            s.ms = Some(now_ms() - s.started_at);
            self.sink.step(s);
        }
    }

    fn tool_call(&mut self, ev: &Value) {
        let Some(call_id) = ev["call_id"].as_str().filter(|c| !c.is_empty()) else { return };
        let Some((family, body)) = ev["tool_call"].as_object().and_then(|o| o.iter().next()) else { return };
        let name = if family.as_str() == "function" {
            tool_name(body["name"].as_str().unwrap_or("tool"))
        } else if family.as_str() == "mcpToolCall" {
            // An MCP server's tool (Lumen's, in a bot's job), named as every agent's are: `mcp__lumen__list_threads`.
            let a = &body["args"];
            let server = a["providerIdentifier"].as_str().unwrap_or("mcp");
            let tool = a["toolName"].as_str().or(a["name"].as_str()).unwrap_or("tool");
            format!("mcp__{server}__{tool}")
        } else {
            tool_name(family.trim_end_matches("ToolCall"))
        };
        let raw_args = if body.get("args").is_some() {
            body["args"].clone()
        } else {
            match &body["arguments"] {
                Value::String(s) => serde_json::from_str(s).unwrap_or(Value::String(s.clone())),
                other => other.clone(),
            }
        };
        let input = tool_input(&raw_args);
        let completed = ev["subtype"] == "completed";
        if name == "TodoWrite" {
            if let Some(rows) = plan_rows(&input) {
                self.sink.plan(rows);
            }
            return;
        }
        if name == "AskQuestion" {
            if completed && body["result"].get("rejected").is_some() {
                let mut q = questions_in(&body["args"]);
                if q.is_empty() {
                    q = self.asked.clone();
                }
                self.skipped(&q);
            }
            return;
        }
        let mut step = match self.steps.remove(call_id) {
            Some(s) if completed => s,
            _ => {
                let s = step_for(step_id(call_id), &name, &input, &self.cwd);
                if !completed {
                    self.gap = true;
                    self.sink.step(s.clone());
                    self.steps.insert(call_id.to_string(), s);
                    return;
                }
                s
            }
        };
        if !completed {
            return;
        }
        self.gap = true;
        let result = &body["result"];
        let success = result.get("success").filter(|s| !s.is_null());
        step.ms = Some(now_ms() - step.started_at);
        if let Some(r) = result.get("rejected") {
            step.state = StepState::Denied;
            step.detail =
                r["reason"].as_str().map(one_line).or_else(|| Some("Cursor did not run it at this level".into()));
        } else if let Some(ok) = success {
            step.state = StepState::Ok;
            match step.kind {
                StepKind::Run => {
                    let mut out = String::new();
                    if let Some(o) = ok["stdout"].as_str() {
                        out.push_str(o);
                    }
                    if let Some(e) = ok["stderr"].as_str().filter(|e| !e.is_empty()) {
                        if !out.is_empty() && !out.ends_with('\n') {
                            out.push('\n');
                        }
                        out.push_str(e);
                    }
                    if !out.is_empty() {
                        step.output = Some(output_lines(&out));
                    }
                    if let Some(c) = ok["exitCode"].as_i64() {
                        step.exit_code = Some(c as i32);
                        if c != 0 {
                            step.state = StepState::Failed;
                        }
                    }
                    if ok["isBackground"] == true {
                        step.detail = Some("Left running in the background".into());
                    }
                }
                StepKind::Edit => {
                    if let Some(a) = ok["linesAdded"].as_u64() {
                        step.add = Some(a as u32);
                    }
                    if let Some(d) = ok["linesRemoved"].as_u64() {
                        step.del = Some(d as u32);
                    }
                    if step.add.is_none()
                        && let Some(diff) = ok["diffString"].as_str()
                    {
                        let (a, d) = diff_counts(diff);
                        step.add = Some(a);
                        step.del = Some(d);
                    }
                }
                StepKind::Write => {
                    if let Some(n) = ok["linesCreated"].as_u64() {
                        step.add = Some(n as u32);
                        step.del = Some(0);
                    }
                }
                StepKind::Agent => {
                    if let Some(t) = ok["text"].as_str() {
                        step.output = Some(output_lines(t));
                        // r26-helpers: what its sub-agent found is its answer, as Lumen's helpers' is.
                        step.answer = super::subagent::answer(t);
                    }
                }
                _ => {}
            }
        } else if result.is_null() {
            step.state = StepState::Ok;
        } else {
            step.state = StepState::Failed;
            let said = result.get("error").or(result.get("failure")).and_then(text_of).or_else(|| text_of(result));
            if let Some(e) = said {
                step.detail = Some(crate::util::cap_chars(&one_line(&e), 300));
            }
        }
        self.sink.step(step);
    }

    /// Cursor's own AskQuestion, which print mode answers by itself as skipped (Lumen's `own_question`): the thread
    /// says so with the question, as a step, so the person can answer in their next message.
    fn own_question(&mut self, ev: &Value) {
        if !ev["query_type"].as_str().unwrap_or("").to_ascii_lowercase().contains("askquestion") {
            return;
        }
        if ev["subtype"] == "request" {
            let q = questions_in(&ev["query"]);
            if !q.is_empty() {
                self.asked = q;
            }
        } else if ev["subtype"] == "response" && ev["response"].to_string().contains("rejected") {
            let q = self.asked.clone();
            self.skipped(&q);
        }
    }

    fn skipped(&mut self, questions: &[Value]) {
        if self.told {
            return;
        }
        self.told = true;
        let asked: Vec<String> = questions
            .iter()
            .map(|q| {
                let opts: Vec<&str> =
                    q["options"].as_array().into_iter().flatten().filter_map(|o| o["label"].as_str()).collect();
                let p = q["prompt"].as_str().unwrap_or("").trim().to_string();
                if opts.is_empty() { p } else { format!("{p} ({})", opts.join(" / ")) }
            })
            .collect();
        let mut s = Step::new(self.sink.step_id(), StepKind::Tool, now_ms());
        s.title = Some("AskQuestion".into());
        s.state = StepState::Denied;
        s.ms = Some(0);
        // r17-ask: the question is put to her as a card all the same; her answer goes to Cursor as her next message.
        let card = super::own_question(&serde_json::json!({ "questions": questions }));
        let carded = card.is_some();
        if let Some(q) = card {
            self.sink.question_left(q);
        }
        s.detail = Some(if carded {
            format!(
                "Cursor asked you this with its own question tool, which can't wait for an answer here, so it went on without one. The question is on your screen: your answer goes to Cursor as your next message. Its question: {}",
                asked.join(" ")
            )
        } else if asked.is_empty() {
            "Cursor tried to ask you something with its own question tool, which cannot reach you from Lumen, so it went on as if you had skipped it.".into()
        } else {
            format!(
                "Cursor tried to ask you something with its own question tool, which cannot reach you from Lumen, so it went on as if you had skipped it. Its question: {}",
                asked.join(" ")
            )
        });
        self.gap = true;
        self.sink.step(s);
    }
}

/// Lines a unified diff adds and removes.
pub fn diff_counts(diff: &str) -> (u32, u32) {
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

/// Tokens from a result's `usage`, in either case of names (never seen from a real Cursor: AGENTS-A.md).
fn spent_of(u: &Value) -> Spent {
    let n = |a: &str, b: &str| u[a].as_u64().or(u[b].as_u64());
    Spent {
        input: n("inputTokens", "input_tokens"),
        output: n("outputTokens", "output_tokens"),
        cache_read: n("cacheReadTokens", "cache_read_tokens"),
        cache_write: n("cacheWriteTokens", "cache_write_tokens"),
        cost_usd: None,
    }
}

/// `cursor-agent models`: one model per line, an id first, sometimes " - " and a name (Lumen's `listed`).
pub fn models_listed(output: &str) -> Vec<Model> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for raw in strip_ansi(output).lines() {
        let line = raw.trim().replace("* ", "");
        let line = line.trim();
        let Some(first) = line.split_whitespace().next() else { continue };
        let ok = first.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
            && first.chars().all(|c| c.is_ascii_alphanumeric() || "._:/-".contains(c));
        if !ok
            || ["Available", "Models", "Error:", "Loading", "Tip:"].contains(&first)
            || !seen.insert(first.to_string())
        {
            continue;
        }
        let named = line.split_once(" - ").map(|x| x.1.trim().to_string()).filter(|n| !n.is_empty());
        let name = named.unwrap_or_else(|| first.rsplit('/').next().unwrap_or(first).to_string());
        out.push(Model { id: first.to_string(), name, ..Default::default() });
    }
    out
}

/// Text without terminal colour codes.
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            if it.peek() == Some(&'[') {
                it.next();
                for d in it.by_ref() {
                    if d.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Whether `cursor-agent status` says it is signed in (Lumen's `SignIns.status`, `cursor`).
/// r12-settings: Cursor's plan, where its `status` names one on a line of its own ("Plan: Pro", "Subscription: Pro",
/// "Tier: Business"). The versions read so far say only who is signed in, so this is mostly nothing; never guessed.
pub fn plan_from(text: &str) -> Option<String> {
    strip_ansi(text).lines().find_map(|l| {
        let l = l.trim().trim_start_matches(|c: char| !c.is_alphanumeric());
        let (k, v) = l.split_once(':')?;
        let k = k.trim().to_lowercase();
        let v = v.trim().trim_matches(['"', '\'']);
        let named = ["plan", "subscription", "tier", "membership", "subscription tier", "plan type"].contains(&k.as_str());
        (named && !v.is_empty() && v.len() <= 40 && !v.eq_ignore_ascii_case("unknown") && !v.eq_ignore_ascii_case("none"))
            .then(|| {
                let v = v.to_string();
                if v.to_lowercase().starts_with("cursor") { v } else { format!("Cursor {v}") }
            })
    })
}

pub fn signed_in_from(code: i32, text: &str) -> bool {
    let t = text.to_lowercase();
    code == 0 && !t.contains("not logged in") && !t.contains("not authenticated") && !t.contains("logged out")
}

/// The probe: `status` (signed in, without a session) and `models`. Cursor reports no limits of its own; today's Lumen
/// reads them from cursor.com with the sign-in it finds on the computer, which this engine does not (AGENTS-A.md).
pub async fn probe(search: &Search, home: &std::path::Path) -> Option<Found> {
    let exe = find(search)?;
    let scratch = crate::probe::Scratch::new(home);
    let mut found = Found::default();
    let limit = Duration::from_secs(20);
    if let Some((code, text)) = crate::probe::ask(&exe, &["status"], &scratch.0, None, limit).await {
        found.signed_in = Some(signed_in_from(code, &text));
        if found.signed_in == Some(true) {
            found.plan = plan_from(&text);
        }
    }
    if let Some((0, text)) = crate::probe::ask(&exe, &["models"], &scratch.0, None, limit).await {
        found.models = models_listed(&text);
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn levels_and_versions() {
        assert_eq!(level_args(Access::Plan), &[] as &[&str]);
        assert_eq!(level_args(Access::AcceptEdits), &["--force"]);
        assert_eq!(level_args(Access::Auto), &["--auto-review"]);
        assert_eq!(level_args(Access::FullAccess), &["--force"]);
        assert_eq!(version_of("2026.11.05-1a2b3c\n").as_deref(), Some("2026.11.05-1a2b3c"));
        assert_eq!(version_of("cursor-agent v2026.11.05").as_deref(), Some("2026.11.05"));
        assert_eq!(version_of("usage: agent [options]"), None);
    }

    #[test]
    fn models_are_read_from_lines() {
        let m = models_listed(
            "Available models\n\n* auto - Auto\ngpt-6 - GPT-6 (current)\nanthropic/sonnet-5\nLoading models\ngpt-6 - again\n\u{1b}[1mcomposer-2\u{1b}[0m - Composer 2",
        );
        let got: Vec<(&str, &str)> = m.iter().map(|m| (m.id.as_str(), m.name.as_str())).collect();
        assert_eq!(
            got,
            vec![
                ("auto", "Auto"),
                ("gpt-6", "GPT-6 (current)"),
                ("anthropic/sonnet-5", "sonnet-5"),
                ("composer-2", "Composer 2")
            ]
        );
    }

    #[test]
    fn failures_say_why_in_a_line() {
        let l = |v: &[&str]| last_line(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(
            l(&["Error: Not logged in", "    at main (cli.js:1:2)", "Node.js v22.15.0"]).as_deref(),
            Some("Error: Not logged in")
        );
        assert_eq!(l(&["something odd", "}"]).as_deref(), Some("something odd"));
        assert_eq!(l(&[]), None);
        assert!(signed_in_from(0, "Logged in as sam@example.invalid"));
        assert!(!signed_in_from(0, "Not logged in"));
        assert!(!signed_in_from(1, ""));
    }

    #[test]
    fn tool_names_and_questions() {
        assert_eq!(tool_name("run_terminal_cmd"), "Bash");
        assert_eq!(tool_name("shell"), "Bash");
        assert_eq!(tool_name("mcp_thing"), "mcp_thing");
        let q = questions_in(
            &json!({"id": 3, "query": {"case": "askQuestionInteractionQuery", "value": {"args": {"questions": [{"prompt": "Which?", "options": [{"label": "A"}]}]}}}}),
        );
        assert_eq!(q.len(), 1);
        assert_eq!(tool_input(&json!({"path": "a.rs"}))["file_path"], "a.rs");
    }
}
