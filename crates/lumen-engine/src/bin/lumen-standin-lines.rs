//! A stand-in for the agent CLIs that run one headless turn per process and write one JSON event per line
//! (Antigravity's `agy`, Muse's `muse`), for tests only: it plays a recorded script and logs what it was started
//! with. Nothing real is ever run.
//!
//! Installed in a test's folder under the agent's name, it reads `<folder>/<name>.script.json`:
//!
//! ```json
//! {"version": "1.4.2", "runs": [[step, …], …], "probes": {"<first argument>": [step, …]}}
//! ```
//!
//! `--version` prints `version`. Started with `LUMEN_NEXT_PROBE` set it plays `probes[<first argument>]` (or exits
//! 1), uncounted. Every other start plays the next run. Steps:
//! - `{"out": <json or text>}` writes a line; `{"outLong": {"bytes": n, "wrap": <json with "@@" in a string>}}`
//!   writes `wrap` with its `"@@"` replaced by `n` letters (a very long line);
//! - `{"err": "text"}` writes a line to standard error;
//! - `{"sleep": ms}`; `{"exit": code}`;
//! - `{"write": {"path": "relative/to/its/folder", "text": "…"}}` writes a file in the folder it was started in (a
//!   real change, for review);
//! - `{"spawn": ms}` starts a copy of itself that only sleeps (a process it leaves behind) and logs its pid;
//! - `{"read": true}` reads its standard input to the end and logs that it ended;
//! - `{"mcp": {"tool": name, "args": {…}, "id": "c1"}}` calls Lumen's tools as Muse does in a bot's job: from the
//!   server its command line gave it (`-c mcpServers.lumen={"transport":"streamable_http","url":…}`), and writes the
//!   call as Muse's `tool.call.started` and `tool.call.completed` records (`failed` when refused or not given).
//!
//! It logs to `<folder>/<name>.log.jsonl`: each start's arguments, folder and pid, and, when an argument is
//! "Read the file <path> and do what it says.", that file's length and first 100 characters.

use std::{
    fs::OpenOptions,
    io::{Read, Write},
    path::PathBuf,
};

use serde_json::{Value, json};

#[path = "../standin_mcp.rs"]
mod mcp;

/// The URL of the `lumen` MCP server Muse's command line gives it, if any.
fn muse_mcp(argv: &[String]) -> Option<String> {
    argv.windows(2).find_map(|w| {
        let v = w[1].strip_prefix("mcpServers.lumen=").filter(|_| w[0] == "-c")?;
        let s: Value = serde_json::from_str(v).ok()?;
        (s["transport"] == "streamable_http").then(|| s["url"].as_str().map(str::to_string)).flatten()
    })
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let me = PathBuf::from(&argv[0]);
    let dir = me.parent().map(PathBuf::from).unwrap_or_default();
    let name = me.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if argv.get(1).map(String::as_str) == Some("--sleep") {
        let ms = argv.get(2).and_then(|m| m.parse().ok()).unwrap_or(0);
        std::thread::sleep(std::time::Duration::from_millis(ms));
        return;
    }
    let script: Value = std::fs::read_to_string(dir.join(format!("{name}.script.json")))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(json!({}));
    if argv.get(1).map(String::as_str) == Some("--version") {
        println!("{}", script["version"].as_str().unwrap_or("1.0.0"));
        return;
    }
    let log_path = dir.join(format!("{name}.log.jsonl"));
    let log = |v: Value| {
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&log_path) {
            let _ = f.write_all(format!("{v}\n").as_bytes());
        }
    };
    if std::env::var_os("LUMEN_NEXT_PROBE").is_some() {
        let key = argv.get(1).cloned().unwrap_or_default();
        log(json!({ "probe": key, "argv": &argv[1..] }));
        match script["probes"][&key].as_array() {
            Some(steps) => play(steps.clone(), &log, &me, None),
            None => std::process::exit(1),
        }
        return;
    }
    let count_path = dir.join(format!("{name}.count"));
    let n: usize = std::fs::read_to_string(&count_path).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    let _ = std::fs::write(&count_path, (n + 1).to_string());
    let prompt_file = argv.iter().find_map(|a| {
        let path = a.strip_prefix("Read the file ")?.strip_suffix(" and do what it says.")?;
        let text = std::fs::read_to_string(path).ok()?;
        Some(json!({"path": path, "len": text.len(), "head": text.chars().take(100).collect::<String>()}))
    });
    log(json!({
        "start": n,
        "argv": &argv[1..],
        "cwd": std::env::current_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        "pid": std::process::id(),
        "promptFile": prompt_file,
    }));
    let steps = script["runs"][n].as_array().cloned().unwrap_or_default();
    let server = muse_mcp(&argv);
    play(steps, &log, &me, server.as_deref());
}

fn play(steps: Vec<Value>, log: &dyn Fn(Value), me: &std::path::Path, server: Option<&str>) {
    let mut out = std::io::stdout();
    for step in steps {
        if let Some(v) = step.get("out") {
            let line = match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            let _ = writeln!(out, "{line}");
            let _ = out.flush();
        } else if let Some(l) = step.get("outLong") {
            let n = l["bytes"].as_u64().unwrap_or(0) as usize;
            let line = l["wrap"].to_string().replace("@@", &"x".repeat(n));
            let _ = writeln!(out, "{line}");
            let _ = out.flush();
        } else if let Some(e) = step.get("err").and_then(Value::as_str) {
            eprintln!("{e}");
        } else if let Some(ms) = step.get("sleep").and_then(Value::as_u64) {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        } else if let Some(w) = step.get("write") {
            let path = w["path"].as_str().unwrap_or("standin.txt");
            let _ = std::fs::write(path, w["text"].as_str().unwrap_or(""));
        } else if step.get("read").is_some() {
            let mut s = String::new();
            let _ = std::io::stdin().read_to_string(&mut s);
            log(json!({ "eof": true, "read": s.len() }));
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
        } else if let Some(m) = step.get("mcp") {
            let name = m["tool"].as_str().unwrap_or("list_threads");
            let id = m["id"].as_str().unwrap_or("mcp-1");
            let call = json!({"call_id": id, "tool_name": format!("mcp__lumen__{name}"), "input": m["args"]});
            let rec = |kind: &str, p: Value| json!({"payload_type": kind, "payload": p, "stream": {"kind": "run", "id": "run-1"}});
            let _ = writeln!(out, "{}", rec("tool.call.started", json!({ "call": call })));
            let (text, failed) = match server {
                Some(u) => mcp::call(u, name, &m["args"]),
                None => ("No MCP server named lumen.".to_string(), true),
            };
            log(json!({ "mcp": server, "tool": name, "failed": failed }));
            let mut done = call.clone();
            done["output"] = json!(text);
            done["status"] = json!(if failed { "failed" } else { "completed" });
            let _ = writeln!(out, "{}", rec("tool.call.completed", json!({ "call": done })));
            let _ = out.flush();
        } else if let Some(code) = step.get("exit").and_then(Value::as_i64) {
            std::process::exit(code as i32);
        }
    }
}
