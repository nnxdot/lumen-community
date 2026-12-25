//! What Antigravity and Muse share (`Server/lumen-server.py`, `LineRun`): one headless turn per process, one JSON
//! event per line on its standard output, the prompt as an argument (or, when it is long, in a file the agent is told
//! to read), and the same way of reading the end of a turn.
//!
//! - [`Turn`] turns what a parser read into the run's text, thinking, steps and spend.
//! - [`run`] plays one process to its end: Stop, the time after its result, and what its exit says.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};

use lumen_proto::*;
use serde_json::Value;

use super::{RunCtx, RunOutcome, RunSink, child::AgentChild, claude, one_line};
use crate::util::now_ms;

/// Past this many bytes a prompt goes in a file (Windows caps a command line, Linux one argument), as in Lumen.
pub const LONG_PROMPT: usize = 8_000;
/// After its result, how long a program that says nothing more is still read from as it ends by itself.
pub const LINGER: Duration = Duration::from_secs(5);
/// Then, its input closed, how long it has to leave (writing its session, its sign-in) before its tree is ended.
pub const LEAVE: Duration = Duration::from_secs(60);
/// A program that goes on writing after its result is read on until it is quiet this long (Lumen's `SILENCE`).
pub const SILENCE: Duration = Duration::from_secs(15 * 60);

/// Another CLI's tool names as Claude Code's, which the steps know (Lumen's `TOOL_NAMES`, from MoreCLIs.swift).
pub fn tool_name(name: &str) -> String {
    let n = match name.to_ascii_lowercase().as_str() {
        "read" | "read_file" | "readfile" | "view" => "Read",
        "write" | "write_file" | "writefile" | "create" => "Write",
        "edit" | "replace" | "edit_file" | "str_replace" | "patch" | "apply_patch" => "Edit",
        "bash" | "shell" | "run_shell_command" | "run_terminal_cmd" | "terminal" => "Bash",
        "grep" | "search_file_content" | "search" => "Grep",
        "glob" | "find" | "list" | "ls" | "list_directory" => "Glob",
        "webfetch" | "web_fetch" | "fetch" => "WebFetch",
        "websearch" | "web_search" | "google_web_search" => "WebSearch",
        "todowrite" | "todo_write" | "write_todos" => "TodoWrite",
        _ => return name.to_string(),
    };
    n.to_string()
}

/// A tool's arguments with other CLIs' field names as Claude Code's (Lumen's `tool_input`).
pub fn tool_input(v: &Value) -> Value {
    let Some(obj) = v.as_object() else { return v.clone() };
    let mut out = obj.clone();
    for (from, to) in
        [("path", "file_path"), ("absolute_path", "file_path"), ("filePath", "file_path"), ("cmd", "command")]
    {
        if !out.contains_key(to)
            && let Some(x) = obj.get(from)
        {
            out.insert(to.to_string(), x.clone());
        }
    }
    Value::Object(out)
}

/// A tool's arguments, which some CLIs send as JSON inside a string.
pub fn parsed_arguments(v: &Value) -> Value {
    match v.as_str() {
        Some(s) => serde_json::from_str(s).unwrap_or_else(|_| v.clone()),
        None => v.clone(),
    }
}

/// A tool's output as text.
pub fn tool_text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

/// The text of a field that is a string, or of `{message}`.
pub fn said(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
        Value::Object(o) => {
            o.get("message").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).map(str::to_string)
        }
        _ => None,
    }
}

/// What went wrong, from what a CLI printed as it failed (Lumen's `last_line`): its last line that names an error,
/// else its last line that is not a stack frame, a caret or Node's version footer.
pub fn last_line(lines: &[String]) -> Option<String> {
    let noise = |l: &str| {
        let t = l.trim();
        t.starts_with("at ")
            || (!t.is_empty() && t.chars().all(|c| c == '^'))
            || t.starts_with("Node.js v")
            || t.starts_with("(Use `node --trace")
            || matches!(t, "}" | "{" | "")
            || t.starts_with("code:")
            || t.starts_with("errno:")
            || t.starts_with("syscall:")
    };
    let words = [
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
        "err_",
    ];
    let lines: Vec<&String> = lines.iter().filter(|l| !l.trim().is_empty()).collect();
    let meaningful: Vec<&&String> = lines.iter().filter(|l| !noise(l)).collect();
    let named: Vec<&&&String> =
        meaningful.iter().filter(|l| words.iter().any(|w| l.to_lowercase().contains(w))).collect();
    named
        .last()
        .map(|l| l.trim().to_string())
        .or_else(|| meaningful.last().map(|l| l.trim().to_string()))
        .or_else(|| lines.last().map(|l| l.trim().to_string()))
}

/// The prompt as the agent's command line takes it: on the line itself, or, when it is long or would pass through
/// `cmd.exe` (a `.cmd` or `.bat` that is not an npm shim Lumen can open), in a private file under the data folder that
/// the agent is told to read. A prompt that starts with a dash gets a space first, so it is not taken for an option.
pub fn prompt_argument(ctx: &RunCtx, launched: &Path, agent: &str, prompt: &str) -> std::io::Result<String> {
    let ext = launched.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    // r17-realagents (M1): a PowerShell launcher (`powershell -File <script>`) loses an argument's inner quotes too.
    let stem = launched.file_stem().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let through_cmd = cfg!(windows) && (ext == "cmd" || ext == "bat" || stem == "powershell" || stem == "pwsh");
    if prompt.len() > LONG_PROMPT || through_cmd {
        let path = prompt_path(ctx, agent);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        claude::write_private(&path, prompt)?;
        return Ok(format!("Read the file {} and do what it says.", crate::proc::display_path(&path)));
    }
    Ok(if prompt.starts_with('-') { format!(" {prompt}") } else { prompt.to_string() })
}

/// Where a long prompt for this thread's run is kept (one file per thread and agent, replaced by the next).
pub fn prompt_path(ctx: &RunCtx, agent: &str) -> PathBuf {
    ctx.home.join("runs").join(format!("{}-{agent}-prompt.md", ctx.thread_id))
}

/// What one turn has shown so far, and the calls that show more.
pub struct Turn {
    pub sink: RunSink,
    pub cwd: String,
    /// Tool steps by the agent's own id, until they end.
    steps: HashMap<String, Step>,
    /// Sub-agents and linked tasks by their own id: their step, open until they end.
    agents: HashMap<String, Step>,
    thinking: Option<(Step, String)>,
    last_was_text: bool,
    /// Some text has been written.
    pub wrote: bool,
}

impl Turn {
    pub fn new(sink: RunSink, cwd: &Path) -> Turn {
        Turn {
            sink,
            cwd: cwd.to_string_lossy().into_owned(),
            steps: HashMap::new(),
            agents: HashMap::new(),
            thinking: None,
            last_was_text: false,
            wrote: false,
        }
    }

    /// More of the reply. Text after a step or a thought starts a paragraph of its own.
    pub fn text(&mut self, t: &str) {
        if t.is_empty() {
            return;
        }
        self.end_thinking();
        if !self.last_was_text && self.wrote {
            self.sink.text("\n\n");
        }
        self.sink.text(t);
        self.last_was_text = true;
        self.wrote = true;
    }

    /// A new paragraph begins with the next text (a reply of its own in the same turn).
    pub fn break_text(&mut self) {
        self.last_was_text = false;
    }

    /// More thinking: one step while it lasts, its words as the step's detail.
    pub fn think(&mut self, t: &str) {
        if t.is_empty() {
            return;
        }
        self.last_was_text = false;
        let th = self.thinking.get_or_insert_with(|| {
            let s = Step::new(crate::util::new_id("s"), StepKind::Think, now_ms());
            self.sink.step(s.clone());
            (s, String::new())
        });
        if th.1.len() < lumen_proto::THOUGHT_CHARS {
            th.1.push_str(t);
        }
    }

    pub fn thinking(&self) -> bool {
        self.thinking.is_some()
    }

    pub fn end_thinking(&mut self) {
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

    /// A tool call began (or was seen again: then nothing changes). `parent`: the sub-agent or linked task it is in.
    pub fn tool_use(&mut self, id: &str, name: &str, input: &Value, parent: Option<&str>) {
        if self.steps.contains_key(id) {
            return;
        }
        self.end_thinking();
        self.last_was_text = false;
        let mut s = step_for(claude::step_id(id), &tool_name(name), &tool_input(input), &self.cwd);
        s.parent = parent.and_then(|p| self.agents.get(p)).map(|a| a.id.clone());
        self.sink.step(s.clone());
        self.steps.insert(id.to_string(), s);
    }

    pub fn has_tool(&self, id: &str) -> bool {
        self.steps.contains_key(id)
    }

    /// A tool call ended. `state`: `Ok`, `Failed` or `Denied`.
    pub fn tool_result(&mut self, id: &str, output: &str, state: StepState) {
        let Some(mut s) = self.steps.remove(id) else { return };
        s.state = state;
        s.ms = Some(now_ms() - s.started_at);
        if s.kind == StepKind::Run {
            s.output = Some(output.lines().map(str::to_string).collect());
        } else if s.kind == StepKind::Agent && state == StepState::Ok {
            // r26-helpers: what its own sub-agent found is its answer, as a sub-agent's is.
            s.answer = super::subagent::answer(output);
        } else if state != StepState::Ok && !output.trim().is_empty() {
            s.detail = Some(one_line(output));
        }
        self.sink.step(s);
    }

    /// A sub-agent or linked task the agent started, as a step of kind `agent`.
    pub fn agent_start(&mut self, id: &str, title: &str, detail: Option<String>) {
        if self.agents.contains_key(id) {
            return;
        }
        self.end_thinking();
        self.last_was_text = false;
        let mut s = Step::new(claude::step_id(&format!("task-{id}")), StepKind::Agent, now_ms());
        s.title = Some(title.to_string());
        s.detail = detail.map(|d| one_line(&d));
        self.sink.step(s.clone());
        self.agents.insert(id.to_string(), s);
    }

    pub fn is_agent(&self, id: &str) -> bool {
        self.agents.contains_key(id)
    }

    pub fn agent_end(&mut self, id: &str, state: StepState) {
        let Some(s) = self.agents.get_mut(id) else { return };
        if s.state != StepState::Running {
            return;
        }
        s.state = state;
        s.ms = Some(now_ms() - s.started_at);
        self.sink.step(s.clone());
    }

    /// What the reply has used, as the agent last reported it for the whole reply.
    pub fn spent(&mut self, spent: Spent) {
        if spent != Spent::default() {
            self.sink.spent(spent);
        }
    }
}

/// A tool call as a step: by its name as Claude Code's (`claude::tool_step`), and for a name that is none of those,
/// by what its arguments hold (a command is a command run, a path with content a file written, a path with the text
/// replaced an edit, a path alone a read). That second rule is this engine's, not Lumen's.
pub fn step_for(id: Id, name: &str, input: &Value, cwd: &str) -> Step {
    const KNOWN: &[&str] = &[
        "Task",
        "Agent",
        "Bash",
        "Read",
        "Edit",
        "MultiEdit",
        "NotebookEdit",
        "Write",
        "Grep",
        "Glob",
        "LS",
        "WebFetch",
        "WebSearch",
    ];
    if KNOWN.contains(&name) {
        return claude::tool_step(id, name, input, cwd);
    }
    // r26-helpers (item 1): a sub-agent started with the agent's own tool, by any agent's name for it.
    if super::subagent::is_own(name) {
        return super::subagent::step(id, name, input, None);
    }
    let has = |k: &str| input.get(k).is_some_and(|v| v.is_string());
    let like = if has("command") || has("CommandLine") {
        let mut i = input.clone();
        if !has("command")
            && let Some(o) = i.as_object_mut()
        {
            let c = o.get("CommandLine").cloned().unwrap_or(Value::Null);
            o.insert("command".into(), c);
        }
        Some(("Bash", i))
    } else if has("file_path") && (has("old_string") || has("new_string")) {
        Some(("Edit", input.clone()))
    } else if has("file_path") && has("content") {
        Some(("Write", input.clone()))
    } else {
        None
    };
    match like {
        Some((n, i)) => {
            let mut s = claude::tool_step(id, n, &i, cwd);
            if n == "Bash" {
                s.detail = Some(name.to_string());
            }
            s
        }
        None => claude::tool_step(id, name, input, cwd),
    }
}

static USER_HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// The person's home folder, where these agents keep their own setup and sign-in.
pub fn user_home() -> Option<PathBuf> {
    if let Some(h) = USER_HOME.get() {
        return Some(h.clone());
    }
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// Tests only: the home folder these drivers read instead of the person's (and no environment variable then counts).
#[doc(hidden)]
pub fn set_user_home_for_tests(home: PathBuf) {
    let _ = USER_HOME.set(home);
}

pub fn user_home_overridden() -> bool {
    USER_HOME.get().is_some()
}

/// A new random session id in the UUID form (version 4).
pub fn new_uuid() -> String {
    let mut b = [0u8; 16];
    let _ = getrandom::fill(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// What a line parser tells the loop.
pub trait LineParser: Send {
    /// One line of the agent's output.
    fn line(&mut self, turn: &mut Turn, line: &str);
    /// The turn's end as the agent said it, once it has: `Ok`, or `Err` with what it ended with.
    fn result(&self) -> Option<&Result<(), String>>;
    /// How many results it has read (a later one counts what comes after it afresh).
    fn results(&self) -> u32;
    /// It may go on working after its result: what it writes then is read on (Antigravity, CUT-10).
    fn reads_on(&self) -> bool {
        false
    }
    /// The program ended without a result (`code` its exit code, `None` if unknown), or with a failed exit after one.
    fn finish(&mut self, turn: &mut Turn, code: Option<i32>, stderr: &[String]) -> Result<(), String>;
    /// Words in what it wrote that mean it must be signed in again.
    fn signed_out(&self, text: &str) -> bool {
        claude::signed_out(text)
    }
}

/// Plays one process to its end. `agent`: its id; `label`: its name.
#[allow(clippy::too_many_arguments)]
pub async fn run(
    ctx: &RunCtx,
    sink: &RunSink,
    agent: &str,
    label: &str,
    program: &Path,
    args: &[String],
    env: &[(String, Option<String>)],
    parser: &mut dyn LineParser,
) -> RunOutcome {
    let mut child = match AgentChild::start_for(ctx, program, args, &ctx.cwd, env).await {
        Ok(c) => c,
        Err(e) => {
            sink.problem(agent, AgentProblem::FailedToStart);
            return fail(format!("{label} did not start: {e}"), None, vec![]);
        }
    };
    // Its prompt is on its command line: nothing goes to its input, which is closed so it never waits on it.
    child.close_input();
    let mut turn = Turn::new(sink.clone(), &ctx.cwd);
    // Once a result is read: when, how many lines came after it, and when the last line came.
    let mut result_at: Option<tokio::time::Instant> = None;
    let mut after = 0u32;
    let mut heard = tokio::time::Instant::now();
    let mut left = false;
    loop {
        let deadline = result_at.map(|t| if after > 0 && parser.reads_on() { heard + SILENCE } else { t + LINGER });
        tokio::select! {
            line = child.next_line() => match line {
                Some(l) => {
                    heard = tokio::time::Instant::now();
                    let before = parser.results();
                    if result_at.is_some() {
                        after += 1;
                    }
                    parser.line(&mut turn, &l);
                    if parser.results() != before {
                        result_at = Some(heard);
                        after = 0;
                    }
                }
                None => break,
            },
            _ = ctx.stopped() => {
                turn.end_thinking();
                child.stop(Duration::from_secs(2)).await;
                return RunOutcome::Stopped;
            }
            _ = async { tokio::time::sleep_until(deadline.unwrap()).await }, if deadline.is_some() => {
                left = true;
                break;
            }
        }
    }
    turn.end_thinking();
    let code = if left { None } else { child.finish().await };
    let log = child.stderr_lines(50);
    if left {
        // Done and quiet: the turn ends now, and the program has a while to leave by itself (writing its session or
        // its sign-in) before its whole tree is ended.
        child.retire(sink);
    }
    let outcome = match parser.result().cloned() {
        Some(Ok(())) if code.is_some_and(|c| c != 0) => parser.finish(&mut turn, code, &log),
        Some(r) => r,
        None => parser.finish(&mut turn, code, &log),
    };
    match outcome {
        Ok(()) => RunOutcome::Done,
        Err(text) => {
            if parser.signed_out(&text) || log.iter().any(|l| parser.signed_out(l)) {
                sink.problem(agent, AgentProblem::NotSignedIn);
            }
            fail(text, code, log)
        }
    }
}

pub fn fail(message: impl Into<String>, exit_code: Option<i32>, log: Vec<String>) -> RunOutcome {
    RunOutcome::Failed(Failure { message: message.into(), exit_code, log: (!log.is_empty()).then_some(log) })
}

/// The program's version from `--version`: its first line, without the agent's name around it.
pub async fn version(program: &Path, name_words: &[&str]) -> Option<String> {
    let (exe, mut pre) = crate::proc::launch(program);
    pre.push("--version".into());
    let pre: Vec<&str> = pre.iter().map(String::as_str).collect();
    let out = crate::proc::output(&exe, &pre, Duration::from_secs(10)).await?;
    version_from(&out, name_words)
}

/// A program's version from what its `--version` printed: its first line, without its own name.
pub fn version_from(out: &str, name_words: &[&str]) -> Option<String> {
    let mut v = out.lines().find(|l| !l.trim().is_empty())?.trim().to_string();
    for w in name_words {
        let lower = v.to_ascii_lowercase();
        if let Some(i) = lower.find(&w.to_ascii_lowercase())
            && v.is_char_boundary(i)
            && v.is_char_boundary(i + w.len())
        {
            v.replace_range(i..i + w.len(), "");
        }
    }
    let v = v.trim().trim_matches(|c: char| c == '(' || c == ')' || c == ',').trim().to_string();
    // r17-agents: a build's own words after the number go (Devin 3000.15.14 says `devin 3000.15.14 (cfa79668e1a5
    // 2026-11-25)`, which a row showed cut as "3000.15.14 (cfa79668e1a5").
    let v = match v.find(" (") {
        Some(i) if v[..i].chars().any(|c| c.is_ascii_digit()) => v[..i].trim().to_string(),
        _ => v,
    };
    let v = v.strip_prefix('v').filter(|r| r.starts_with(|c: char| c.is_ascii_digit())).unwrap_or(&v).to_string();
    (!v.is_empty()).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_version_is_its_number_alone() {
        assert_eq!(version_from("devin 3000.15.14 (cfa79668e1a5 2026-11-25)\n", &["devin cli", "devin"]).as_deref(), Some("3000.15.14"));
        assert_eq!(version_from("2.0.14 (Claude Code)", &["claude code"]).as_deref(), Some("2.0.14"));
        assert_eq!(version_from("opencode v2.4.2", &["opencode"]).as_deref(), Some("2.4.2"));
        assert_eq!(version_from("(beta)", &[]).as_deref(), Some("beta"));
    }

    #[test]
    fn other_names_become_claude_codes() {
        assert_eq!(tool_name("run_shell_command"), "Bash");
        assert_eq!(tool_name("read_file"), "Read");
        assert_eq!(tool_name("view_file"), "view_file");
        assert_eq!(
            tool_input(&json!({"path": "a", "cmd": "ls"})),
            json!({"path": "a", "file_path": "a", "cmd": "ls", "command": "ls"})
        );
        assert_eq!(parsed_arguments(&json!("{\"a\":1}")), json!({"a": 1}));
        assert_eq!(parsed_arguments(&json!("not json")), json!("not json"));
    }

    #[test]
    fn unknown_tools_by_their_arguments() {
        let s = step_for("t".into(), "run_command", &json!({"CommandLine": "npm test"}), "/w");
        assert_eq!(
            (s.kind, s.command.as_deref(), s.detail.as_deref()),
            (StepKind::Run, Some("npm test"), Some("run_command"))
        );
        let s = step_for(
            "t".into(),
            "replace_file_content",
            &json!({"file_path": "/w/a.rs", "old_string": "a", "new_string": "b\nc"}),
            "/w",
        );
        assert_eq!((s.kind, s.path.as_deref(), s.add, s.del), (StepKind::Edit, Some("a.rs"), Some(2), Some(1)));
        let s = step_for("t".into(), "write_to_file", &json!({"file_path": "/w/n.md", "content": "x"}), "/w");
        assert_eq!(s.kind, StepKind::Write);
        let s = step_for("t".into(), "Read", &json!({"file_path": "/w/a.rs"}), "/w");
        assert_eq!((s.kind, s.path.as_deref()), (StepKind::Read, Some("a.rs")));
        let s = step_for("t".into(), "mystery", &json!({"x": 1}), "/w");
        assert_eq!((s.kind, s.title.as_deref()), (StepKind::Tool, Some("mystery")));
    }

    /// r26-engine (item 1): a sub-agent the agent starts with a tool of its own (Pi's and Muse's `subagent`,
    /// Antigravity's `delegate_to_agent` through `agy -p`) is a sub-agent's step, named and with its job, never a
    /// plain tool step; Lumen's own spawn_agent stays a tool call (its helper has a card of its own).
    #[test]
    fn its_own_sub_agent_tool_is_a_sub_agent() {
        for name in ["subagent", "delegate_to_agent", "task"] {
            let s = step_for("t".into(), &tool_name(name), &tool_input(&json!({"agent": "scout", "task": "Find the callers\nof foo"})), "/w");
            assert_eq!(
                (s.kind, s.title.as_deref(), s.detail.as_deref()),
                (StepKind::Agent, Some("scout"), Some("Find the callers")),
                "{name}"
            );
        }
        let s = step_for("t".into(), &tool_name("codebase_investigator"), &json!({"objective": "Map it"}), "/w");
        assert_eq!((s.kind, s.title.as_deref()), (StepKind::Agent, Some("codebase_investigator")));
        let s = step_for("t".into(), &tool_name("mcp__lumen__spawn_agent"), &json!({"text": "Find it"}), "/w");
        assert_ne!(s.kind, StepKind::Agent);
    }

    #[test]
    fn the_line_that_says_what_went_wrong() {
        let l = |v: &[&str]| last_line(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(
            l(&["Starting", "Error: quota exceeded", "    at foo (x.js:1)", "Node.js v22.15.0"]).as_deref(),
            Some("Error: quota exceeded")
        );
        assert_eq!(l(&["one", "two", "   at x"]).as_deref(), Some("two"));
        assert_eq!(l(&[]), None);
    }
}
