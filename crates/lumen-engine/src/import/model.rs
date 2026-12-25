//! What every source reads into (IMPORT.md): a thread as another app kept it, already in Lumen's entries, with ids
//! that come from the source's own (the same source item gives the same entry id on every import, so a later import
//! knows what it has). And the small readers the sources share: times, tool calls as steps, a capped line.

use lumen_proto::*;
use serde_json::Value;

use crate::agents::line_turn;

/// A thread another app kept, read whole.
#[derive(Debug, Clone, Default)]
pub struct Foreign {
    /// Its id in the source (with the source, the import's key).
    pub source_id: String,
    pub title: Option<String>,
    /// The folder its project is: the one it ran in, or for a worktree the repository it was made from.
    pub folder: Option<String>,
    /// The folder it ran in, where its agent's session belongs (Claude Code's are kept by folder).
    pub cwd: Option<String>,
    /// Lumen's id for its agent (`claude`, `codex`, …).
    pub agent: String,
    pub model: Option<String>,
    pub created: Time,
    pub updated: Time,
    /// Its agent's own session, where Lumen's driver for that agent can carry it on.
    pub session: Option<String>,
    /// A side chat of another thread (old Lumen's `sideOf`): not imported.
    pub side: bool,
    pub entries: Vec<Entry>,
}

impl Foreign {
    /// How many messages it holds, hers and the agent's.
    pub fn messages(&self) -> u32 {
        self.entries.iter().filter(|e| matches!(e, Entry::User(_) | Entry::Agent(_))).count() as u32
    }

    /// The title it shows: its own, or the first words of its first message, or "".
    pub fn title_or_first(&self) -> String {
        if let Some(t) = self.title.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            return crate::util::title_from(t);
        }
        self.entries
            .iter()
            .find_map(|e| match e {
                Entry::User(u) if !u.text.trim().is_empty() => Some(crate::util::title_from(&u.text)),
                _ => None,
            })
            .unwrap_or_default()
    }
}

/// A thread's id and where it changed, listed before it is read: enough to count it and to tell whether it changed
/// since it was last imported.
#[derive(Debug, Clone)]
pub struct Item {
    pub id: String,
    /// When it last changed, as well as the source can tell.
    pub at: Time,
    /// Anything that changes when it does (a file's size and time, a row's update time).
    pub mark: String,
    pub file: Option<std::path::PathBuf>,
}

/// Enough of a thread for the plan: its folder. Read quickly (a file's first lines, a row).
#[derive(Debug, Clone, Default)]
pub struct Head {
    pub folder: Option<String>,
}

/// An entry's id from its source's key: the same key, the same id, on every import.
pub fn entry_id(app: ImportApp, source_id: &str, key: &str) -> Id {
    let d =
        ring::digest::digest(&ring::digest::SHA256, format!("{}\u{0}{source_id}\u{0}{key}", app.as_str()).as_bytes());
    let h: String = d.as_ref()[..9].iter().map(|b| format!("{b:02x}")).collect();
    format!("i-{h}")
}

/// Builds a thread's entries from a source's items in order: a message of hers starts a turn; everything the agent
/// said and did until her next message is one reply.
pub struct Turns {
    app: ImportApp,
    source: String,
    agent: String,
    pub entries: Vec<Entry>,
    /// The reply being built, as an index into `entries`.
    open: Option<usize>,
    /// Tool calls by their id in the source, to give each its result.
    calls: std::collections::HashMap<String, (usize, usize)>,
    last_at: Time,
}

impl Turns {
    pub fn new(app: ImportApp, source: &str, agent: &str) -> Turns {
        Turns {
            app,
            source: source.to_string(),
            agent: agent.to_string(),
            entries: vec![],
            open: None,
            calls: Default::default(),
            last_at: 0,
        }
    }

    fn id(&self, key: &str) -> Id {
        entry_id(self.app, &self.source, key)
    }

    fn seen(&mut self, at: Time) {
        if at > self.last_at {
            self.last_at = at;
        }
    }

    /// A message of hers.
    pub fn user(&mut self, key: &str, at: Time, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        self.end_reply();
        let at = if at > 0 { at } else { self.last_at };
        self.seen(at);
        let mut t = text.to_string();
        crate::util::cap_bytes(&mut t, 512 * 1024);
        self.entries.push(Entry::User(UserEntry::new(self.id(key), at, t)));
    }

    /// The reply being built, begun at `at` if there is none (keyed by what began it).
    fn reply(&mut self, key: &str, at: Time) -> &mut AgentEntry {
        let at = if at > 0 { at } else { self.last_at };
        if self.open.is_none() {
            let id = self.id(&format!("{key}:reply"));
            self.entries.push(Entry::Agent(AgentEntry {
                id,
                at,
                agent_id: self.agent.clone(),
                model: None,
                effort: None,
                state: AgentEntryState::Done,
                text: String::new(),
                steps: vec![],
                plan: None,
                plan_at: None,
                worked_ms: None,
                failure: None,
                offers: None,
                spent: None,
                failure_kind: None,
                resets_at: None,
                goes_on: false,
            }));
            self.open = Some(self.entries.len() - 1);
        }
        self.seen(at);
        let i = self.open.expect("a reply");
        match &mut self.entries[i] {
            Entry::Agent(a) => a,
            _ => unreachable!("the open entry is a reply"),
        }
    }

    /// Words the agent wrote, after any it wrote before in the same reply.
    pub fn text(&mut self, key: &str, at: Time, text: &str, model: Option<&str>) {
        if text.trim().is_empty() {
            return;
        }
        let r = self.reply(key, at);
        if !r.text.is_empty() {
            r.text.push_str("\n\n");
        }
        r.text.push_str(text.trim_end());
        crate::util::cap_bytes(&mut r.text, 1024 * 1024);
        if r.model.is_none()
            && let Some(m) = model.filter(|m| !m.is_empty())
        {
            r.model = Some(m.to_string());
        }
    }

    /// The model the reply ran on, where the source says it apart from the words.
    pub fn model(&mut self, key: &str, at: Time, model: &str) {
        if model.is_empty() {
            return;
        }
        let r = self.reply(key, at);
        if r.model.is_none() {
            r.model = Some(model.to_string());
        }
    }

    /// A tool call, as Lumen draws it: `name` as the agent named it, `input` its arguments. `call` is its id in the
    /// source, for its result to find it.
    pub fn call(&mut self, key: &str, call: &str, at: Time, name: &str, input: &Value, cwd: &str) {
        let id = self.id(key);
        let mut step = tool_step(id, name, input, cwd);
        step.started_at = if at > 0 { at } else { self.last_at };
        let plan = plan_of(name, input);
        let r = self.reply(key, at);
        if let Some(p) = plan {
            r.plan = Some(p);
            return;
        }
        r.steps.push(step);
        let ri = self.open.expect("a reply");
        let si = match &self.entries[ri] {
            Entry::Agent(a) => a.steps.len() - 1,
            _ => return,
        };
        if !call.is_empty() {
            self.calls.insert(call.to_string(), (ri, si));
        }
    }

    /// A step made whole by the source (a command with its output, an edit with its counts).
    pub fn step(&mut self, key: &str, at: Time, f: impl FnOnce(&mut Step)) {
        let id = self.id(key);
        let mut step = Step::new(id, StepKind::Tool, if at > 0 { at } else { self.last_at });
        step.state = StepState::Ok;
        f(&mut step);
        cap_step(&mut step);
        if let Some(end) = step.ms.map(|ms| step.started_at + ms) {
            self.seen(end);
        }
        self.reply(key, at).steps.push(step);
    }

    /// A tool call's result: its words, and whether it failed.
    pub fn result(&mut self, call: &str, at: Time, output: &str, failed: bool) {
        let Some(&(ri, si)) = self.calls.get(call) else { return };
        self.seen(at);
        if let Some(Entry::Agent(a)) = self.entries.get_mut(ri)
            && let Some(s) = a.steps.get_mut(si)
        {
            s.state = if failed { StepState::Failed } else { StepState::Ok };
            if at > s.started_at {
                s.ms = Some(at - s.started_at);
            }
            if matches!(s.kind, StepKind::Run) && !output.trim().is_empty() {
                s.output = Some(lines(output));
            } else if matches!(s.kind, StepKind::Agent) && !output.trim().is_empty() {
                s.answer = Some(capped(output, 4000));
            } else if failed && s.detail.is_none() && !output.trim().is_empty() {
                s.detail = Some(capped(output.lines().next().unwrap_or(""), 500));
            }
        }
    }

    /// The reply failed, in the source's words.
    pub fn fail(&mut self, key: &str, at: Time, message: &str) {
        let message = capped(message.trim(), 2000);
        let r = self.reply(key, at);
        r.state = AgentEntryState::Failed;
        r.failure = Some(Failure { message, exit_code: None, log: None });
    }

    /// The reply was stopped part way.
    pub fn stopped(&mut self, key: &str, at: Time) {
        let r = self.reply(key, at);
        if r.state != AgentEntryState::Failed {
            r.state = AgentEntryState::Stopped;
        }
    }

    /// Something else happened at `at` (the source's own end of a turn): it counts toward the reply's time.
    pub fn touch(&mut self, at: Time) {
        self.seen(at);
    }

    fn end_reply(&mut self) {
        let Some(i) = self.open.take() else { return };
        let last = self.last_at;
        if let Some(Entry::Agent(a)) = self.entries.get_mut(i) {
            for s in a.steps.iter_mut() {
                // A call with no result in the source: it was cut short there.
                if s.state == StepState::Running {
                    s.state = StepState::Stopped;
                }
            }
            if last > a.at && a.worked_ms.is_none() {
                a.worked_ms = Some(last - a.at);
            }
        }
        self.calls.clear();
    }

    /// Every entry, the last reply ended. A reply with nothing in it is left out.
    pub fn finish(mut self) -> Vec<Entry> {
        self.end_reply();
        self.entries.retain(|e| match e {
            Entry::Agent(a) => {
                !a.text.trim().is_empty() || !a.steps.is_empty() || a.plan.is_some() || a.failure.is_some()
            }
            _ => true,
        });
        self.entries
    }

    /// When the last thing in it happened.
    pub fn last_at(&self) -> Time {
        self.last_at
    }
}

/// A tool call as a step. OpenCode's, Pi's and Codex's names (`bash`, `read`, `exec_command`, …) are read as Claude
/// Code's, with their arguments' names, so every agent's steps draw alike.
pub fn tool_step(id: Id, name: &str, input: &Value, cwd: &str) -> Step {
    let input = if let Value::String(s) = input {
        serde_json::from_str::<Value>(s)
            .ok()
            .filter(Value::is_object)
            .unwrap_or_else(|| serde_json::json!({"input": s}))
    } else {
        input.clone()
    };
    let lower = name.to_ascii_lowercase();
    let (claude, input) = match lower.as_str() {
        "bash" | "shell" | "exec" | "exec_command" | "local_shell" | "run_shell_command" | "command" => {
            let mut i = input.clone();
            let cmd = command_of(&input);
            if let Some(o) = i.as_object_mut() {
                o.insert("command".into(), Value::String(cmd));
            }
            ("Bash", i)
        }
        "read" | "read_file" | "view" => ("Read", renamed(&input)),
        "edit" | "str_replace" | "replace" | "apply_patch" | "patch" => ("Edit", renamed(&input)),
        "multiedit" => ("MultiEdit", renamed(&input)),
        "write" | "write_file" | "create" => ("Write", renamed(&input)),
        "grep" | "search" | "search_file_content" => ("Grep", input.clone()),
        "glob" | "find" => ("Glob", input.clone()),
        "ls" | "list" | "list_directory" => ("LS", renamed(&input)),
        "webfetch" | "fetch" | "web_fetch" => ("WebFetch", input.clone()),
        "websearch" | "web_search" | "google_web_search" => ("WebSearch", input.clone()),
        "task" | "agent" | "spawn_agent" => ("Task", input.clone()),
        _ => (name, input.clone()),
    };
    let mut s = line_turn::step_for(id, claude, &input, cwd);
    if s.kind == StepKind::Tool && s.title.is_none() {
        s.title = Some(name.to_string());
    }
    if s.kind == StepKind::Edit && s.path.is_none() {
        // apply_patch: the first file the patch names.
        if let Some(p) = input.get("input").and_then(Value::as_str).and_then(patch_path) {
            s.path = Some(p);
        }
    }
    cap_step(&mut s);
    s
}

/// The command a call ran, from the shapes agents write it in: a string, or an argv (`["bash", "-lc", "ls"]`).
pub fn command_of(input: &Value) -> String {
    for k in ["command", "cmd", "CommandLine"] {
        match input.get(k) {
            Some(Value::String(s)) => return s.clone(),
            Some(Value::Array(a)) => {
                let parts: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
                // The shell's own wrapper: its last argument is the command.
                if parts.len() == 3 && matches!(parts[1], "-lc" | "-c") {
                    return parts[2].to_string();
                }
                return parts.join(" ");
            }
            _ => {}
        }
    }
    input.get("input").and_then(Value::as_str).unwrap_or("").to_string()
}

/// Arguments with OpenCode's and Pi's names put as Claude Code's (`filePath` as `file_path`).
fn renamed(input: &Value) -> Value {
    let mut i = input.clone();
    if let Some(o) = i.as_object_mut() {
        for (from, to) in
            [("filePath", "file_path"), ("path", "file_path"), ("oldString", "old_string"), ("newString", "new_string")]
        {
            if !o.contains_key(to)
                && let Some(v) = o.get(from).cloned()
            {
                o.insert(to.into(), v);
            }
        }
    }
    i
}

fn patch_path(patch: &str) -> Option<String> {
    patch.lines().find_map(|l| {
        ["*** Update File: ", "*** Add File: ", "*** Delete File: "]
            .iter()
            .find_map(|p| l.strip_prefix(p))
            .map(|p| p.trim().to_string())
    })
}

/// A plan the agent wrote with its to-do tool (Claude Code's `TodoWrite`, Codex's `update_plan`, OpenCode's
/// `todowrite`).
fn plan_of(name: &str, input: &Value) -> Option<Vec<PlanRow>> {
    let input = match input {
        Value::String(s) => serde_json::from_str::<Value>(s).ok()?,
        v => v.clone(),
    };
    let rows = match name.to_ascii_lowercase().as_str() {
        "todowrite" => input.get("todos")?.as_array()?.clone(),
        "update_plan" => input.get("plan")?.as_array()?.clone(),
        _ => return None,
    };
    let rows: Vec<PlanRow> = rows
        .iter()
        .filter_map(|r| {
            let text = r.get("content").or_else(|| r.get("step")).and_then(Value::as_str)?.to_string();
            let state = match r.get("status").and_then(Value::as_str) {
                Some("completed") | Some("done") => PlanState::Done,
                Some("in_progress") | Some("in-progress") | Some("doing") => PlanState::Doing,
                _ => PlanState::Todo,
            };
            Some(PlanRow { text: capped(&text, 500), state })
        })
        .collect();
    (!rows.is_empty()).then_some(rows)
}

/// A step's text held to the protocol's sizes.
pub fn cap_step(s: &mut Step) {
    if let Some(d) = s.detail.as_mut() {
        *d = capped(d, 500);
    }
    if let Some(o) = s.output.as_mut() {
        let n = o.len().saturating_sub(200);
        o.drain(..n);
        for l in o.iter_mut() {
            *l = capped(l, 2000);
        }
    }
    if let Some(c) = s.command.as_mut() {
        crate::util::cap_bytes(c, 64 * 1024);
    }
}

/// A command's output as the step keeps it: its last 200 lines.
pub fn lines(text: &str) -> Vec<String> {
    let v: Vec<String> = text.lines().map(|l| capped(l.trim_end_matches('\r'), 2000)).collect();
    let n = v.len().saturating_sub(200);
    v[n..].to_vec()
}

/// At most `n` characters.
pub fn capped(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n).collect() }
}

/// A tool result's words, from the shapes agents write it in: a string, a list of text parts, an object with
/// `output` or `content`.
pub fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .filter_map(|p| match p {
                Value::String(s) => Some(s.clone()),
                Value::Object(_) => p.get("text").and_then(Value::as_str).map(str::to_string),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Object(o) => {
            for k in ["output", "content", "text", "stdout", "result"] {
                if let Some(x) = o.get(k) {
                    let t = text_of(x);
                    if !t.is_empty() {
                        return t;
                    }
                }
            }
            String::new()
        }
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// An ISO 8601 time (`2026-11-25T10:20:30.123Z`, or with an offset) in Unix milliseconds; 0 when it is not one.
pub fn iso_ms(s: &str) -> Time {
    let whole = crate::github::iso_ms(s);
    if whole == 0 {
        return 0;
    }
    let frac = s.get(19..).and_then(|t| t.strip_prefix('.')).map(|t| {
        let digits: String = t.chars().take_while(char::is_ascii_digit).take(3).collect();
        format!("{digits:0<3}").parse::<i64>().unwrap_or(0)
    });
    whole + frac.unwrap_or(0)
}

/// A time as sources write it: Unix seconds or milliseconds as a number, or ISO 8601.
pub fn time_of(v: &Value) -> Time {
    match v {
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(0.0);
            if x > 1e11 { x as i64 } else { (x * 1000.0) as i64 }
        }
        Value::String(s) => s.parse::<f64>().map(|x| time_of(&serde_json::json!(x))).unwrap_or_else(|_| iso_ms(s)),
        _ => 0,
    }
}

/// Lumen's id for an agent another app named (old Lumen's `claudeCode`, T3 Code's `claudeAgent_2`).
pub fn agent_of(name: &str) -> String {
    let n = name.to_ascii_lowercase();
    let n = n.split(['_', '~']).find(|p| !p.is_empty() && *p != "acpregistry").unwrap_or(&n).to_string();
    match n.as_str() {
        "claudecode" | "claudeagent" | "claude" => "claude".into(),
        "codex" => "codex".into(),
        "opencode" => "opencode".into(),
        "cursor" | "cursor-agent" => "cursor".into(),
        "antigravity" | "agy" | "gemini" => "antigravity".into(),
        "muse" => "muse".into(),
        "devin" => "devin".into(),
        "pi" => "pi".into(),
        _ => "claude".into(),
    }
}

/// The agents whose sessions Lumen's drivers carry on by id.
pub fn resumes(agent: &str) -> bool {
    matches!(agent, "claude" | "codex" | "opencode" | "pi")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_every_way() {
        assert_eq!(iso_ms("2026-11-25T10:20:30.123Z"), 1_795_602_030_123);
        assert_eq!(iso_ms("2026-11-25T10:20:30Z"), 1_795_602_030_000);
        assert_eq!(time_of(&serde_json::json!(1_795_602_030)), 1_795_602_030_000);
        assert_eq!(time_of(&serde_json::json!(1_795_602_030_123i64)), 1_795_602_030_123);
        assert_eq!(time_of(&serde_json::json!("nope")), 0);
    }

    #[test]
    fn agents_are_lumens() {
        assert_eq!(agent_of("claudeCode"), "claude");
        assert_eq!(agent_of("claudeAgent_2"), "claude");
        assert_eq!(agent_of("acpRegistry_devin"), "devin");
        assert_eq!(agent_of("opencode"), "opencode");
    }

    #[test]
    fn a_turn_is_her_message_and_the_reply_after_it() {
        let mut t = Turns::new(ImportApp::Claude, "s1", "claude");
        t.user("u1", 1000, "Fix the build");
        t.text("a1", 2000, "Looking.", Some("opus"));
        t.call("a2", "c1", 3000, "Bash", &serde_json::json!({"command": "make"}), "/p");
        t.result("c1", 4000, "ok\nbuilt", false);
        t.text("a3", 5000, "Done.", None);
        t.user("u2", 6000, "Thanks");
        let e = t.finish();
        assert_eq!(e.len(), 3);
        let Entry::Agent(a) = &e[1] else { panic!("a reply") };
        assert_eq!(a.text, "Looking.\n\nDone.");
        assert_eq!(a.steps[0].kind, StepKind::Run);
        assert_eq!(a.steps[0].command.as_deref(), Some("make"));
        assert_eq!(a.steps[0].output.as_ref().unwrap().len(), 2);
        assert_eq!(a.steps[0].ms, Some(1000));
        assert_eq!(a.worked_ms, Some(3000));
        assert_eq!(a.model.as_deref(), Some("opus"));
        // The same keys give the same ids.
        let mut again = Turns::new(ImportApp::Claude, "s1", "claude");
        again.user("u1", 1000, "Fix the build");
        assert_eq!(again.finish()[0].id(), e[0].id());
    }

    #[test]
    fn opencode_names_read_as_claudes() {
        let s = tool_step("x".into(), "read", &serde_json::json!({"filePath": "/p/a.rs"}), "/p");
        assert_eq!(s.kind, StepKind::Read);
        let s =
            tool_step("x".into(), "exec_command", &serde_json::json!(r#"{"cmd": ["bash", "-lc", "ls -la"]}"#), "/p");
        assert_eq!(s.kind, StepKind::Run);
        assert_eq!(s.command.as_deref(), Some("ls -la"));
        let s = tool_step("x".into(), "frobnicate", &serde_json::json!({}), "/p");
        assert_eq!(s.kind, StepKind::Tool);
        assert_eq!(s.title.as_deref(), Some("frobnicate"));
    }
}
