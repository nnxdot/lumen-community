//! A stand-in for Cursor's `cursor-agent` and OpenCode's `opencode`, for tests only (AGENTS-A.md). Nothing real is
//! ever run: commands are never run, their output is made up; the only file it touches is `lumen-standin.md` in its
//! folder, when an edit is allowed.
//!
//! Unlike `lumen-standin`, which replays a script, this one acts as the CLI does as far as the engine can tell: it
//! reads its flags and, for OpenCode, the permission settings in `OPENCODE_CONFIG_CONTENT` (only with `--standalone`,
//! as OpenCode 2), and allows, refuses or denies each tool call by them. It is installed under the CLI's name
//! (`cursor-agent`, `agent` or `opencode`) and plays what the words in its message ask for, in this order:
//! `signedout`, `crash` (exits before a result), `think`, `read`, `edit`, `command` (`npm test`), `danger`
//! (`rm -rf build`), `todo`, `agent` (a sub-agent), `question` (its own question tool), `garbage` (a line that is
//! not JSON), `huge` (a 3 MB line), `dangling` (a tool call that never ends), `slow` (30 s of output and a child left
//! behind), `noresult`, `fail`, `after` (output after its result or last step). A message that names allowed commands
//! ("the person has now allowed them") runs each, under the same rules.
//!
//! In a bot's job (BOTS.md), a message whose lines read `tool: <name> <json>` makes only those calls to Lumen's tools,
//! over MCP, where the run was given them as the real CLI is: Cursor from `<workspace>/.cursor/mcp.json` with
//! `--approve-mcps`, OpenCode from `mcp.lumen` in `OPENCODE_CONFIG_CONTENT` (with `--standalone`). Each is a tool
//! step (Cursor's `mcpToolCall`, OpenCode's `lumen_<name>`); without the server it is refused as the CLI would.
//!
//! `<name>.state.json` beside it may say `{"version", "signedIn": false, "noApi": true, "limitsNull": true}`. It logs each start to
//! `<name>.log.jsonl`: its arguments, folder, pid, the settings it read, and what came on its input.

use std::{
    fs::OpenOptions,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::{Value, json};

/// The person's own words in what came on its input: Lumen's briefing on visuals (`<lumen-visuals>`, put ahead of a new
/// session's first message) is left out, so a word in it never plays a part here (R17-FIX: "run a `lumen` command" in
/// it made every first turn run `npm test`).
fn heard(input: &str) -> String {
    match (input.find("<lumen-visuals>"), input.find("</lumen-visuals>")) {
        (Some(a), Some(b)) if b > a => format!("{}{}", &input[..a], &input[b + "</lumen-visuals>".len()..]),
        _ => input.to_string(),
    }
}

#[path = "../standin_mcp.rs"]
mod mcp;
#[path = "../standin_opencode_serve.rs"]
mod serve;

struct Ctx {
    dir: PathBuf,
    name: String,
    state: Value,
}

impl Ctx {
    fn log(&self, v: Value) {
        if let Ok(mut f) =
            OpenOptions::new().create(true).append(true).open(self.dir.join(format!("{}.log.jsonl", self.name)))
        {
            let _ = f.write_all(format!("{v}\n").as_bytes());
        }
    }
}

fn out(v: Value) {
    let mut o = std::io::stdout();
    let _ = writeln!(o, "{v}");
    let _ = o.flush();
}

fn opt(argv: &[String], name: &str) -> Option<String> {
    argv.iter().position(|a| a == name).and_then(|i| argv.get(i + 1)).cloned()
}

fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn spawn_sleeper(c: &Ctx) {
    let exe = std::env::current_exe().unwrap_or_default();
    if let Ok(ch) = std::process::Command::new(exe)
        .args(["--sleep", "30000"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        c.log(json!({"spawned": ch.id()}));
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    if argv.get(1).map(String::as_str) == Some("--sleep") {
        sleep(argv.get(2).and_then(|m| m.parse().ok()).unwrap_or(0));
        return;
    }
    let me = PathBuf::from(&argv[0]);
    let dir = me.parent().map(Path::to_path_buf).unwrap_or_default();
    let name = me.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let state: Value = std::fs::read_to_string(dir.join(format!("{name}.state.json")))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(json!({}));
    let c = Ctx { dir, name: name.clone(), state };
    let args = &argv[1..];
    if name == "opencode" { opencode(&c, args) } else { cursor(&c, args) }
}

fn read_input() -> String {
    let mut s = String::new();
    let _ = std::io::stdin().read_to_string(&mut s);
    s
}

fn start_log(c: &Ctx, args: &[String], input: &str) -> usize {
    let count = c.dir.join(format!("{}.count", c.name));
    let n: usize = std::fs::read_to_string(&count).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    let _ = std::fs::write(&count, (n + 1).to_string());
    let env: serde_json::Map<String, Value> = std::env::vars()
        .filter(|(k, _)| {
            k.starts_with("OPENCODE") || k.starts_with("LUMEN") || k.starts_with("CLAUDE") || k == "NO_COLOR"
        })
        .map(|(k, v)| (k, Value::String(v)))
        .collect();
    // Round 15, lane visuals: what Lumen draws, ahead of a new session's first message, is logged as a flag; what is
    // logged of the input is what follows it.
    let (visuals, input) = match input.strip_prefix("<lumen-visuals>\n").and_then(|r| r.split_once("\n</lumen-visuals>\n\n")) {
        Some((_, rest)) => (true, rest),
        None => (false, input),
    };
    let head: String = input.chars().take(400).collect();
    let tail: String = input.chars().rev().take(200).collect::<Vec<_>>().into_iter().rev().collect();
    c.log(json!({
        "start": n,
        "argv": args,
        "cwd": std::env::current_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        "pid": std::process::id(),
        "env": env,
        "inputLen": input.len(),
        "inputHead": head,
        "inputTail": tail,
        "visuals": visuals,
    }));
    n
}

fn signed_in(c: &Ctx) -> bool {
    c.state["signedIn"] != false
}

/// The commands a message says the person allowed, each in backticks on a line of its own.
fn allowed_in(text: &str) -> Vec<String> {
    if !text.contains("the person has now allowed them") {
        return vec![];
    }
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("- `").and_then(|r| r.strip_suffix('`')).map(str::to_string))
        .collect()
}

// ------------------------------------------------------------------ cursor ----

fn cursor(c: &Ctx, args: &[String]) {
    match args.first().map(String::as_str) {
        Some("--version") => {
            println!("{}", c.state["version"].as_str().unwrap_or("2026.11.05-standin"));
            return;
        }
        Some("status") => {
            c.log(json!({"probe": "status"}));
            if signed_in(c) {
                println!("Logged in as someone@example.invalid");
            } else {
                println!("Not logged in");
                std::process::exit(1);
            }
            return;
        }
        Some("models") => {
            c.log(json!({"probe": "models"}));
            println!("Available models\n\nauto - Auto\n* composer-2 - Composer 2 (current)\ngpt-6-sol - GPT-6 Sol");
            return;
        }
        _ => {}
    }
    if !args.iter().any(|a| a == "-p") {
        std::process::exit(2);
    }
    let input = read_input();
    let n = start_log(c, args, &input);
    let force = args.iter().any(|a| a == "--force");
    let review = args.iter().any(|a| a == "--auto-review");
    let session = opt(args, "--resume").unwrap_or_else(|| format!("cur_{n}"));
    let heard = heard(&input);
    let says = |w: &str| heard.contains(w);
    if says("signedout") {
        eprintln!("Error: Not logged in");
        std::process::exit(1);
    }
    out(
        json!({"type": "system", "subtype": "init", "session_id": session, "model": opt(args, "--model").unwrap_or("Composer 2".into()), "cwd": opt(args, "--workspace")}),
    );
    out(
        json!({"type": "user", "message": {"role": "user", "content": [{"type": "text", "text": input}]}, "session_id": session}),
    );
    let calls = mcp::lines(&input);
    if !calls.is_empty() {
        // Cursor loads a workspace's MCP servers in print mode only when told to approve them.
        let url = opt(args, "--workspace")
            .filter(|_| args.iter().any(|a| a == "--approve-mcps"))
            .and_then(|w| std::fs::read_to_string(Path::new(&w).join(".cursor").join("mcp.json")).ok())
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v["mcpServers"]["lumen"]["url"].as_str().map(str::to_string));
        c.log(json!({"mcp": url}));
        for (i, (name, a)) in calls.iter().enumerate() {
            let id = format!("t-mcp-{i}");
            let body =
                json!({"name": format!("lumen-{name}"), "toolName": name, "providerIdentifier": "lumen", "args": a});
            out(
                json!({"type": "tool_call", "subtype": "started", "call_id": id, "tool_call": {"mcpToolCall": {"args": body}}, "session_id": session}),
            );
            let result = match &url {
                Some(u) => match mcp::call(u, name, a) {
                    (text, false) => json!({"success": {"content": [{"text": {"text": text}}], "isError": false}}),
                    (text, true) => json!({"error": {"message": text}}),
                },
                None => json!({"rejected": {"reason": "There is no MCP server named lumen."}}),
            };
            out(
                json!({"type": "tool_call", "subtype": "completed", "call_id": id, "tool_call": {"mcpToolCall": {"args": body, "result": result}}, "session_id": session}),
            );
        }
        out(
            json!({"type": "assistant", "timestamp_ms": 1, "message": {"content": [{"type": "text", "text": "Done with Lumen's tools"}]}, "session_id": session}),
        );
        out(
            json!({"type": "result", "subtype": "success", "is_error": false, "result": "Done with Lumen's tools", "session_id": session}),
        );
        return;
    }
    if says("crash") {
        eprintln!("TypeError: Cannot read properties of undefined\n    at run (cli.js:10:5)\nNode.js v22.15.0");
        std::process::exit(3);
    }
    let call = |id: &str, family: &str, args: Value, result: Option<Value>| {
        out(
            json!({"type": "tool_call", "subtype": "started", "call_id": id, "tool_call": {(family): {"args": args}}, "session_id": session}),
        );
        if let Some(r) = result {
            out(
                json!({"type": "tool_call", "subtype": "completed", "call_id": id, "tool_call": {(family): {"args": args, "result": r}}, "session_id": session}),
            );
        }
    };
    let run_ok = |command: &str| force || (review && !command.contains("rm "));
    let shell = |id: &str, command: &str| {
        let r = if run_ok(command) {
            json!({"success": {"stdout": "ok 1\nok 2", "stderr": "", "exitCode": 0}})
        } else {
            json!({"rejected": {"reason": "This command needs approval, and print mode cannot ask."}})
        };
        call(id, "shellToolCall", json!({"command": command}), Some(r));
    };
    if says("think") {
        out(json!({"type": "thinking", "subtype": "delta", "text": "Looking at ", "session_id": session}));
        out(json!({"type": "thinking", "subtype": "delta", "text": "the tests", "session_id": session}));
        out(json!({"type": "thinking", "subtype": "completed", "session_id": session}));
    }
    if says("read") {
        call(
            "t-read",
            "readToolCall",
            json!({"path": "README.md"}),
            Some(json!({"success": {"content": "# A project", "totalLines": 3}})),
        );
    }
    if says("edit") {
        let r = if force || review {
            let _ = std::fs::write("lumen-standin.md", "Written by the stand-in.\nA second line.\n");
            json!({"success": {"path": "lumen-standin.md", "linesAdded": 2, "linesRemoved": 0}})
        } else {
            json!({"rejected": {"reason": "Print mode proposes edits without --force."}})
        };
        call("t-edit", "editToolCall", json!({"path": "lumen-standin.md"}), Some(r));
    }
    if says("command") {
        shell("t-cmd", "npm test");
    }
    if says("danger") {
        shell("t-danger", "rm -rf build");
    }
    if says("todo") {
        call(
            "t-todo",
            "updateTodosToolCall",
            json!({"todos": [{"content": "Look", "status": "TODO_STATUS_COMPLETED"}, {"content": "Fix", "status": "TODO_STATUS_IN_PROGRESS"}]}),
            Some(json!({"success": {}})),
        );
    }
    if says("agent") {
        call(
            "t-task",
            "taskToolCall",
            json!({"description": "Find flaky tests", "prompt": "Find them.", "subagentType": "explore"}),
            Some(json!({"success": {"text": "Two tests are flaky."}})),
        );
    }
    if says("question") {
        let qargs =
            json!({"questions": [{"prompt": "Which colour?", "options": [{"label": "Red"}, {"label": "Blue"}]}]});
        out(
            json!({"type": "tool_call", "subtype": "started", "call_id": "t-q", "tool_call": {"askQuestionToolCall": {"args": qargs}}}),
        );
        out(
            json!({"type": "interaction_query", "subtype": "request", "query_type": "askQuestionInteractionQuery", "query": {"id": 3, "query": {"case": "askQuestionInteractionQuery", "value": {"args": qargs}}}}),
        );
        out(
            json!({"type": "interaction_query", "subtype": "response", "query_type": "askQuestionInteractionQuery", "response": {"result": {"rejected": {"reason": "Questions skipped by the user"}}}}),
        );
        out(
            json!({"type": "tool_call", "subtype": "completed", "call_id": "t-q", "tool_call": {"askQuestionToolCall": {"args": qargs, "result": {"rejected": {"reason": "Questions skipped by the user"}}}}}),
        );
    }
    if says("garbage") {
        println!("this is not json {{");
    }
    if says("huge") {
        out(
            json!({"type": "assistant", "timestamp_ms": 1, "message": {"content": [{"type": "text", "text": "x".repeat(3 * 1024 * 1024)}]}}),
        );
    }
    if says("dangling") {
        out(
            json!({"type": "tool_call", "subtype": "started", "call_id": "t-dang", "tool_call": {"grepToolCall": {"args": {"pattern": "TODO"}}}}),
        );
    }
    if says("slow") {
        spawn_sleeper(c);
        for i in 0..300 {
            out(
                json!({"type": "assistant", "timestamp_ms": i, "message": {"content": [{"type": "text", "text": format!("line {i}\n")}]}}),
            );
            sleep(100);
        }
    }
    out(
        json!({"type": "assistant", "timestamp_ms": 1, "message": {"content": [{"type": "text", "text": "Hello "}]}, "session_id": session}),
    );
    out(
        json!({"type": "assistant", "timestamp_ms": 2, "message": {"content": [{"type": "text", "text": "from Cursor"}]}, "session_id": session}),
    );
    out(
        json!({"type": "assistant", "model_call_id": "m1", "message": {"content": [{"type": "text", "text": "Hello from Cursor"}]}, "session_id": session}),
    );
    if says("noresult") {
        return;
    }
    if says("fail") {
        out(
            json!({"type": "result", "subtype": "error", "is_error": true, "result": "The model refused", "session_id": session}),
        );
        return;
    }
    out(
        json!({"type": "result", "subtype": "success", "is_error": false, "result": "Hello from Cursor", "session_id": session, "duration_ms": 1200, "usage": {"inputTokens": 100, "outputTokens": 10}}),
    );
    if says("linger-after-result") {
        sleep(350);
        c.log(json!({"released": session}));
    }
    if says("after") {
        out(
            json!({"type": "assistant", "timestamp_ms": 3, "message": {"content": [{"type": "text", "text": " (and after)"}]}, "session_id": session}),
        );
    }
}

// ---------------------------------------------------------------- opencode ----

fn wildcard(pattern: &str, text: &str) -> bool {
    fn go(p: &[char], t: &[char]) -> bool {
        match p.first() {
            None => t.is_empty(),
            Some('*') => go(&p[1..], t) || (!t.is_empty() && go(p, &t[1..])),
            Some('?') => !t.is_empty() && go(&p[1..], &t[1..]),
            Some(c) => t.first() == Some(c) && go(&p[1..], &t[1..]),
        }
    }
    go(&pattern.chars().collect::<Vec<_>>(), &text.chars().collect::<Vec<_>>())
}

/// A rule's action for a key and the thing asked: a string, or patterns of which the last that matches wins. The
/// file's own key order is kept by reading it as text (serde_json would sort the keys).
fn action(rule: &Value, raw: Option<&str>, what: &str) -> Option<String> {
    match rule {
        Value::String(s) => Some(s.clone()),
        Value::Object(_) => {
            let order = raw.map(keys_in_order).unwrap_or_default();
            let mut found = None;
            for k in order {
                if wildcard(&k, what)
                    && let Some(a) = rule[&k].as_str()
                {
                    found = Some(a.to_string());
                }
            }
            found
        }
        _ => None,
    }
}

/// An object's keys in the order its text gives them.
fn keys_in_order(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    // A small reader: `{"k": "v", …}` with string values only.
    let b = text.trim();
    let mut i = 1;
    let chars: Vec<char> = b.chars().collect();
    while i < chars.len() {
        if chars[i] == '"' {
            let mut j = i + 1;
            let mut k = String::new();
            while j < chars.len() && chars[j] != '"' {
                if chars[j] == '\\' && j + 1 < chars.len() {
                    j += 1;
                }
                k.push(chars[j]);
                j += 1;
            }
            out.push(k);
            // skip ':' and the value string
            j += 1;
            while j < chars.len() && chars[j] != '"' {
                j += 1;
            }
            j += 1;
            while j < chars.len() && chars[j] != '"' {
                if chars[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            i = j + 1;
        } else {
            i += 1;
        }
    }
    out
}

/// The raw text of `"bash":{…}` inside the config, for its key order.
fn raw_object<'a>(config: &'a str, from: usize, key: &str) -> Option<&'a str> {
    let at = config[from..].find(&format!("\"{key}\":{{"))? + from + key.len() + 3;
    let end = config[at..].find('}')? + at + 1;
    Some(&config[at..end])
}

fn opencode(c: &Ctx, args: &[String]) {
    match args.first().map(String::as_str) {
        Some("--version") => {
            println!("opencode v{}", c.state["version"].as_str().unwrap_or("2.2.6"));
            return;
        }
        Some("auth") => {
            c.log(json!({"probe": "auth", "argv": args}));
            println!("{}", if signed_in(c) { r#"[{"name":"OpenCode Go","type":"api"}]"# } else { "[]" });
            return;
        }
        Some("models") => {
            c.log(json!({"probe": "models"}));
            println!("opencode-go/spark\nanthropic/claude-opus-5-5");
            return;
        }
        Some("api") => {
            c.log(json!({"probe": "api", "argv": args}));
            if c.state["noApi"] == true {
                std::process::exit(1);
            }
            let data = match args.get(2).map(String::as_str) {
                Some("/api/model") => json!([
                    {"providerID": "opencode-go", "modelID": "spark", "name": "Spark", "variants": [{"id": "low"}, {"id": "medium"}, {"id": "high"}]},
                    {"providerID": "anthropic", "modelID": "claude-opus-5-5", "name": "Claude Opus 5.5", "variants": [{"id": "high"}, {"id": "max"}]},
                    {"providerID": "openai", "modelID": "gpt-6-sol", "name": "GPT-6 Sol", "variants": []},
                    {"providerID": "openai", "modelID": "old", "name": "Old", "status": "deprecated"}
                ]),
                Some("/api/provider") => {
                    json!([{"id": "opencode-go", "name": "OpenCode Go"}, {"id": "anthropic", "name": "Anthropic"}, {"id": "openai", "name": "OpenAI"}])
                }
                // r27-usage: `"limitsNull": true` is OpenCode with a Go key alone (no Console sign-in): `data: null`.
                Some("/api/experimental/usage/limits") if c.state["limitsNull"] == true => Value::Null,
                Some("/api/experimental/usage/limits") => {
                    json!({"go": {"rolling": {"percent": 25, "resetsAt": 1900000000000i64}, "weekly": {"percent": 10}}})
                }
                _ => std::process::exit(1),
            };
            println!("{}", json!({"data": data}));
            return;
        }
        Some("run") => {}
        Some("serve") => return serve::serve(c, args),
        _ => std::process::exit(2),
    }
    let input = read_input();
    let n = start_log(c, args, &input);
    let heard = heard(&input);
    let says = |w: &str| heard.contains(w);
    let auto = args.iter().any(|a| a == "--auto");
    // OpenCode 2 reads the config it is given only in a server of its own.
    let raw = if args.iter().any(|a| a == "--standalone") {
        std::env::var("OPENCODE_CONFIG_CONTENT").unwrap_or_default()
    } else {
        String::new()
    };
    let config: Value = serde_json::from_str(&raw).unwrap_or(json!({}));
    let session = match (opt(args, "-s"), args.iter().any(|a| a == "--fork")) {
        (Some(_), true) => format!("ses_fork_{n}"),
        (Some(s), false) => s,
        (None, _) => format!("ses_{n}"),
    };
    // The agent's own rules come after the top-level ones; the last that says wins.
    let decide = |key: &str, what: &str| -> String {
        let build_at = raw.find("\"build\":").unwrap_or(raw.len());
        let agent = action(&config["agent"]["build"]["permission"][key], raw_object(&raw, build_at, key), what);
        let top = action(&config["permission"][key], raw_object(&raw, 0, key), what);
        let a = agent.or(top).unwrap_or_else(|| "allow".into());
        if a == "ask" && auto { "allow".into() } else { a }
    };
    if says("signedout") {
        eprintln!("Error: ProviderAuthError: not logged in to any provider");
        std::process::exit(1);
    }
    let ev = |kind: &str, part: Value| out(json!({"type": kind, "timestamp": 1, "sessionID": session, "part": part}));
    let tool = |id: &str, name: &str, input: Value, outcome: Result<(String, Value), String>| {
        let state = match outcome {
            Ok((o, meta)) => {
                json!({"status": "completed", "input": input, "output": o, "metadata": meta, "title": name, "time": {"start": 1000, "end": 1040}})
            }
            Err(e) => json!({"status": "error", "input": input, "error": e, "time": {"start": 1000, "end": 1001}}),
        };
        ev("tool_use", json!({"id": id, "callID": id, "type": "tool", "tool": name, "state": state}));
    };
    let refused = |a: &str| -> Result<(String, Value), String> {
        if a == "deny" {
            Err("The user has specified a rule which prevents you from using this specific tool call. Here are some of the relevant rules: …".to_string())
        } else {
            Err("The user rejected permission to use this specific tool call. You may try again with different parameters.".to_string())
        }
    };
    let bash = |id: &str, command: &str| {
        let a = decide("bash", command);
        c.log(json!({"bash": command, "decided": a}));
        let r = if a == "allow" {
            Ok(("ok 1\nok 2".to_string(), json!({"exit": 0, "output": "ok 1\nok 2"})))
        } else {
            refused(&a)
        };
        tool(id, "bash", json!({"command": command, "description": "Runs it"}), r);
    };
    ev("step_start", json!({"type": "step-start"}));
    let calls = mcp::lines(&input);
    if !calls.is_empty() {
        // OpenCode's remote MCP server `lumen`, from this run's own config: its tools are `lumen_<name>`.
        let server = &config["mcp"]["lumen"];
        let url = (server["type"] == "remote" && server["enabled"] != false)
            .then(|| server["url"].as_str().map(str::to_string))
            .flatten();
        c.log(json!({"mcp": url, "codemode": server["codemode"]}));
        for (i, (name, a)) in calls.iter().enumerate() {
            let r = match &url {
                Some(u) => match mcp::call(u, name, a) {
                    (text, false) => Ok((text, json!({}))),
                    (text, true) => Err(text),
                },
                None => Err(format!("Model tried to call unavailable tool 'lumen_{name}'.")),
            };
            tool(&format!("t-mcp-{i}"), &format!("lumen_{name}"), a.clone(), r);
        }
        ev("text", json!({"type": "text", "text": "Done with Lumen's tools"}));
        ev("step_finish", json!({"type": "step-finish", "cost": 0.01, "tokens": {"input": 10, "output": 1}}));
        return;
    }
    if says("crash") {
        eprintln!("TypeError: undefined is not a function\n    at run (index.js:3:3)\nNode.js v22.15.0");
        std::process::exit(1);
    }
    // A message saying what the person allowed: those commands, and nothing of the words it happens to hold.
    let allowed = allowed_in(&input);
    for (i, cmd) in allowed.iter().enumerate() {
        bash(&format!("t-allowed-{i}"), cmd);
    }
    let says = |w: &str| allowed.is_empty() && heard.contains(w);
    if says("think") {
        ev("reasoning", json!({"type": "reasoning", "text": "Considering the tests"}));
    }
    if says("read") {
        tool(
            "t-read",
            "read",
            json!({"filePath": format!("{}/README.md", std::env::current_dir().unwrap_or_default().display())}),
            Ok(("# A project".into(), json!({}))),
        );
    }
    if says("edit") {
        let a = decide("edit", "lumen-standin.md");
        let r = if a == "allow" {
            let _ = std::fs::write("lumen-standin.md", "Written by the stand-in.\nA second line.\n");
            Ok(("Edit applied".into(), json!({"filediff": {"additions": 2, "deletions": 0}})))
        } else {
            refused(&a)
        };
        tool(
            "t-edit",
            "edit",
            json!({"filePath": "lumen-standin.md", "oldString": "", "newString": "Written by the stand-in.\nA second line.\n"}),
            r,
        );
    }
    if says("command") {
        bash("t-cmd", "npm test");
    }
    if says("danger") {
        bash("t-danger", "rm -rf build");
    }
    if says("todo") {
        tool(
            "t-todo",
            "todowrite",
            json!({"todos": [{"content": "Look", "status": "completed", "id": "1"}, {"content": "Fix", "status": "in_progress", "id": "2"}]}),
            Ok(("2 todos".into(), json!({}))),
        );
    }
    if says("backgroundcrew") {
        tool("t-bg", "subagent", json!({"description":"Inventory"}), Ok(("Launched".into(), json!({"sessionID":"ses_inventory","status":"running"}))));
        ev("step_finish", json!({"reason":"stop"}));
        out(json!({"type":"background_wait","jobs":[{"id":"job1","kind":"subagent","title":"Inventory"}]}));
        sleep(150);
    }
    if says("agent") {
        tool(
            "t-task",
            "task",
            json!({"description": "Map the routes", "prompt": "List them.", "subagent_type": "general"}),
            Ok(("Six routes.".into(), json!({"sessionId": "ses_child"}))),
        );
    }
    if says("question") {
        let a = decide("question", "*");
        let r = if a == "deny" {
            refused(&a)
        } else {
            Err("This non-interactive run cannot ask the user questions, so the question was cancelled.".into())
        };
        tool("t-q", "question", json!({"questions": [{"question": "Which colour?"}]}), r);
    }
    if says("garbage") {
        println!("{{ not json");
    }
    if says("huge") {
        ev("text", json!({"type": "text", "text": "y".repeat(3 * 1024 * 1024)}));
    }
    if says("dangling") {
        ev(
            "tool_use",
            json!({"id": "t-dang", "tool": "grep", "state": {"status": "running", "input": {"pattern": "TODO"}}}),
        );
    }
    if says("slow") {
        spawn_sleeper(c);
        for i in 0..300 {
            ev("text", json!({"type": "text", "text": format!("line {i}")}));
            sleep(100);
        }
    }
    if says("fail") {
        out(
            json!({"type": "error", "sessionID": session, "error": {"name": "APIError", "data": {"message": "The model refused"}}}),
        );
        std::process::exit(1);
    }
    // r16-opencode: OpenCode 2.4's `run --format json` line for a provider tried again, then a pause.
    if says("retry") {
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) + 12_000;
        out(json!({"type": "retry", "timestamp": 1, "sessionID": session, "messageID": "msg_1", "attempt": 3, "nextRetryAt": at, "error": {"type": "provider.rate-limit", "message": "GLM-5.3-Flash is busy"}}));
        sleep(c.state["retryMs"].as_u64().unwrap_or(1500));
    }
    if says("silent") {
        sleep(c.state["silentMs"].as_u64().unwrap_or(1500));
    }
    ev("text", json!({"type": "text", "text": "Hello from OpenCode"}));
    ev(
        "step_finish",
        json!({"type": "step-finish", "cost": 0.02, "tokens": {"input": 100, "output": 10, "cache": {"read": 5, "write": 0}}}),
    );
    if says("after") {
        ev("step_start", json!({"type": "step-start"}));
        ev("text", json!({"type": "text", "text": "And one more thing."}));
        ev("step_finish", json!({"type": "step-finish", "cost": 0.01, "tokens": {"input": 50, "output": 5}}));
    }
    if says("noresult") {
        std::process::exit(0);
    }
}
