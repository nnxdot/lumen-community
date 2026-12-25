//! A stand-in for an agent CLI, for tests only: it plays a recorded script and logs what it was
//! started with and what it was sent. Nothing real is ever run.
//!
//! It is installed in a test's folder under the agent's name (`claude`, `codex`, …). It reads
//! `<folder>/<name>.script.json`:
//!
//! ```json
//! {"version": "2.1.40 (Claude Code)", "runs": [[step, …], [step, …]]}
//! ```
//!
//! `--version` prints `version`. Every other start plays the next run, or the run under
//! `"byArgs": {"<first two arguments>": [step, …]}` when the script has one for them. Steps:
//! `{"out": <json or text>}` writes a line; `{"err": "text"}` writes to stderr;
//! `{"expect": "text", "reply": <json>?}` reads lines until one contains the text (and answers a
//! JSON-RPC request with `reply` as its result); `{"sleep": ms}`; `{"waitEof": true}`;
//! `{"exit": code}`; `{"spawn": ms}` starts a copy of itself that only sleeps `ms` (a process the
//! agent leaves behind, for the tests that a stop ends the whole tree) and logs its pid as
//! `{"spawned": pid}`. It logs to `<folder>/<name>.log.jsonl`: its arguments, folder and pid, each
//! line it reads, and the end of its input.
//!
//! Started with `LUMEN_NEXT_PROBE` set (the engine reading models, sign-in or a side answer), it plays
//! `"probes": {"<first two arguments>": [step, …]}` instead, and does not count it as a run; with no such probe it
//! says it is signed in (`auth status`, `login status`) or exits 1.

use std::{
    fs::OpenOptions,
    io::{BufRead, Write},
    path::PathBuf,
};

use serde_json::{Value, json};

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let me = PathBuf::from(&argv[0]);
    let dir = me.parent().map(PathBuf::from).unwrap_or_default();
    let name = me.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let script: Value = std::fs::read_to_string(dir.join(format!("{name}.script.json")))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(json!({}));
    if argv.get(1).map(String::as_str) == Some("--sleep") {
        let ms = argv.get(2).and_then(|m| m.parse().ok()).unwrap_or(0);
        std::thread::sleep(std::time::Duration::from_millis(ms));
        return;
    }
    if argv.get(1).map(String::as_str) == Some("--version") {
        println!("{}", script["version"].as_str().unwrap_or("1.0.0"));
        return;
    }
    let log_path = dir.join(format!("{name}.log.jsonl"));
    // One write per line: a probe and a run may log at the same moment, and their lines must not mix.
    let log = |v: Value| {
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&log_path) {
            let _ = f.write_all(format!("{v}\n").as_bytes());
        }
    };
    let env: serde_json::Map<String, Value> = std::env::vars()
        .filter(|(k, _)| {
            ["CLAUDE", "LUMEN", "CODEX", "ANTHROPIC", "OPENAI", "PI_", "DEVIN", "WINDSURF", "AGENT_TEST", "GH_", "GIT_CONFIG", "MCP_"]
                .iter()
                .any(|p| k.starts_with(p))
        })
        .map(|(k, v)| (k, Value::String(v)))
        .collect();
    if std::env::var_os("LUMEN_NEXT_PROBE").is_some() {
        let key = argv[1..].iter().take(2).cloned().collect::<Vec<_>>().join(" ");
        log(json!({ "probe": key, "argv": &argv[1..], "env": &env }));
        match script["probes"][&key].as_array() {
            Some(steps) => play(steps.clone(), &log, &me),
            // Signed in, unless a script says otherwise; nothing else is known.
            None if key == "auth status" => println!(r#"{{"loggedIn": true, "authMethod": "claude.ai"}}"#),
            None if key == "login status" => println!("Logged in using ChatGPT"),
            None => std::process::exit(1),
        }
        return;
    }
    let count_path = dir.join(format!("{name}.count"));
    let n: usize = std::fs::read_to_string(&count_path).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    let _ = std::fs::write(&count_path, (n + 1).to_string());
    log(json!({
        "start": n,
        "argv": &argv[1..],
        "cwd": std::env::current_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        "pid": std::process::id(),
        "env": env,
    }));
    // A run picked by its first two arguments (`"byArgs": {"pr create": [step, …]}`), when the script has one for
    // them; otherwise the next of `runs`. The start is counted and logged either way.
    let key = argv[1..].iter().take(2).cloned().collect::<Vec<_>>().join(" ");
    let steps = script["byArgs"][&key].as_array().or_else(|| script["runs"][n].as_array()).cloned().unwrap_or_default();
    play(steps, &log, &me);
}

fn play(steps: Vec<Value>, log: &dyn Fn(Value), me: &std::path::Path) {
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    let mut out = std::io::stdout();
    let mut backlog: Vec<String> = Vec::new();
    for step in steps {
        if let Some(v) = step.get("out") {
            let line = match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            let _ = writeln!(out, "{line}");
            let _ = out.flush();
        } else if let Some(e) = step.get("err").and_then(Value::as_str) {
            eprintln!("{e}");
        } else if let Some(want) = step.get("expect").and_then(Value::as_str) {
            // Lines read before but not matched yet are looked at first.
            let found = match backlog.iter().position(|l: &String| l.contains(want)) {
                Some(i) => Some(backlog.remove(i)),
                None => loop {
                    match lines.next() {
                        Some(Ok(l)) => {
                            log(json!({ "stdin": l }));
                            if l.contains(want) {
                                break Some(l);
                            }
                            backlog.push(l);
                        }
                        _ => break None,
                    }
                },
            };
            let Some(l) = found else {
                log(json!({ "eof": true, "missing": want }));
                eprintln!("stand-in: input ended before {want:?}");
                std::process::exit(97);
            };
            if let Some(reply) = step.get("reply") {
                let id = serde_json::from_str::<Value>(&l).ok().map(|v| v["id"].clone()).unwrap_or(Value::Null);
                let _ = writeln!(out, "{}", json!({ "jsonrpc": "2.0", "id": id, "result": reply }));
                let _ = out.flush();
            }
        } else if let Some(flag) = step.get("dumpArg").and_then(Value::as_str) {
            // TOOLS.md: the file a flag names (Claude Code's `--mcp-config`), read while the run lives and logged.
            let argv: Vec<String> = std::env::args().collect();
            let file = argv.iter().position(|a| a == flag).and_then(|i| argv.get(i + 1)).cloned().unwrap_or_default();
            log(json!({ "dumped": std::fs::read_to_string(&file).unwrap_or_default(), "file": file }));
        } else if let Some(mark) = step.get("mark") {
            log(json!({"mark": mark}));
        } else if let Some(ms) = step.get("sleep").and_then(Value::as_u64) {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        } else if step.get("waitEof").is_some() {
            for l in lines.by_ref() {
                match l {
                    Ok(l) => log(json!({ "stdin": l })),
                    Err(_) => break,
                }
            }
            log(json!({ "eof": true }));
        } else if let Some(ms) = step.get("spawn").and_then(Value::as_u64) {
            let exe = std::env::current_exe().unwrap_or_else(|_| me.to_path_buf());
            let spawned = std::process::Command::new(exe)
                .args(["--sleep", &ms.to_string()])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
            if let Ok(c) = spawned {
                log(json!({ "spawned": c.id() }));
            }
        } else if let Some(code) = step.get("exit").and_then(Value::as_i64) {
            std::process::exit(code as i32);
        }
    }
}
