//! The `lumen` command in a terminal (`docs/HEALTH.md`; CONNECT-53, 54, 55, 56): the engine's own program run by the
//! name `lumen` (the link Settings, Health puts on PATH) or as `lumen-engine cli`. It speaks to the engine of this
//! computer through `engine.json` and the local token, as the app does, so it works only at the computer itself;
//! `repair`, `check` and `path` also work with no engine running.
//!
//! A command that changes who can reach this computer (`devices remove`, `devices rename`) is refused when an agent of
//! a thread runs it (its environment has `LUMEN_NEXT_THREAD`): only a person at the computer.

use std::{
    io::{BufRead, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    time::Duration,
};

use futures_util::{SinkExt, StreamExt};
use lumen_proto::*;
use serde_json::{Value, json};
use tokio_tungstenite::{client_async, tungstenite::Message};

pub const HELP: &str = "lumen: Lumen Next in a terminal, on this computer

Threads
  lumen \"<words>\"               start a thread with these words (in the project of this folder, if any)
  lumen new [--project <name>] [--agent <id>] <words>
  lumen list [--all]            threads, newest first (20, or every one)
  lumen show <thread>           a thread's last messages
  lumen send <thread> <words>   send a message to a thread
  lumen wait <thread>           wait until it stops working
  lumen stop <thread>           stop it
  A thread is named by its title's start or its id.

This computer
  lumen status                  the engine, the agents, threads working, devices
  lumen devices                 the devices paired with this computer
  lumen devices rename <device> <name>
  lumen devices remove <device> remove a device: it can't reach this computer any more
  lumen settings                every setting
  lumen settings <name>=<value> change one (defaultAgent=codex, defaultWorktree=true, machineName=\"Studio\")
  lumen restart                 restart the engine (working threads stop and pick up again)

Health
  lumen check                   Check Lumen: each check, and what Repair would do
  lumen repair                  Repair: fix what is safe, and say what it could not
  lumen did                     what Repair by itself did
  lumen report [--log] [--paths] [--names] [-o <file>]
                                the diagnostics file (on screen, or into a file); Lumen sends nothing
  lumen backup                  the backups
  lumen backup now              make one
  lumen backup restore <name>   put one back (what is here now is kept as a backup first)
  lumen backup reset            empty projects and threads (asks twice; a backup is made first)
  lumen path [--remove]         put lumen on PATH for new terminals, or take it out

  --json                        what the engine answered, as JSON
";

/// Run as `lumen`: everything after the program's name.
pub fn main(args: Vec<String>) -> ExitCode {
    let json = args.iter().any(|a| a == "--json");
    let args: Vec<String> = args.into_iter().filter(|a| a != "--json").collect();
    let Some(home) = home_of(&args) else {
        eprintln!("lumen: no data folder: set LUMEN_COMMUNITY_HOME");
        return ExitCode::from(2);
    };
    let args: Vec<String> = strip_home(args);
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("the runtime");
    match rt.block_on(run(&home, &args, json)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Said::Usage(m)) => {
            eprintln!("lumen: {m}\n\n{HELP}");
            ExitCode::from(2)
        }
        Err(Said::No(m)) => {
            eprintln!("lumen: {m}");
            ExitCode::from(1)
        }
    }
}

fn home_of(args: &[String]) -> Option<PathBuf> {
    args.iter().position(|a| a == "--home").and_then(|i| args.get(i + 1)).map(PathBuf::from).or_else(data_dir)
}

fn strip_home(args: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        if a == "--home" {
            it.next();
        } else {
            out.push(a);
        }
    }
    out
}

#[derive(Debug)]
pub enum Said {
    Usage(String),
    No(String),
}

impl From<String> for Said {
    fn from(s: String) -> Said {
        Said::No(s)
    }
}

/// The engine of this computer, through `engine.json`.
pub struct Conn {
    ws: tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>,
    next: u64,
}

impl Conn {
    pub async fn open(home: &Path) -> Result<Conn, String> {
        let text = std::fs::read_to_string(home.join("engine.json")).map_err(|_| not_running())?;
        let f: EngineFile = serde_json::from_str(&text).map_err(|_| not_running())?;
        let tcp = tokio::time::timeout(Duration::from_secs(5), tokio::net::TcpStream::connect(("127.0.0.1", f.port)))
            .await
            .map_err(|_| not_running())?
            .map_err(|_| not_running())?;
        let (ws, _) = client_async(format!("ws://127.0.0.1:{}/v1", f.port), tcp).await.map_err(|e| e.to_string())?;
        let mut c = Conn { ws, next: 1 };
        c.call("hello", json!({"token": f.token, "client": {"name": "lumen command", "version": env!("CARGO_PKG_VERSION")}}))
            .await?;
        Ok(c)
    }

    pub async fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next;
        self.next += 1;
        let frame = json!({"id": id, "method": method, "params": params}).to_string();
        self.ws.send(Message::text(frame)).await.map_err(|e| e.to_string())?;
        loop {
            let m = tokio::time::timeout(Duration::from_secs(120), self.ws.next())
                .await
                .map_err(|_| format!("the engine did not answer {method}"))?
                .ok_or("the engine closed the connection")?
                .map_err(|e| e.to_string())?;
            let Message::Text(t) = m else { continue };
            let Ok(r) = serde_json::from_str::<ReplyFrame>(&t) else { continue };
            if r.id != id {
                continue;
            }
            if let Some(e) = r.err {
                return Err(e.message);
            }
            return Ok(r.ok.unwrap_or(Value::Null));
        }
    }
}

fn not_running() -> String {
    "Lumen Next's engine isn't running on this computer. Open Lumen Next, or run: lumen-engine install".into()
}

fn need<'a>(args: &'a [String], i: usize, what: &str) -> Result<&'a str, Said> {
    args.get(i).map(String::as_str).ok_or_else(|| Said::Usage(format!("{what} is missing")))
}

fn rest(args: &[String], from: usize) -> String {
    args.get(from..).map(|a| a.join(" ")).unwrap_or_default()
}

fn by_agent() -> bool {
    std::env::var_os("LUMEN_NEXT_THREAD").is_some()
}

fn show(json: bool, v: &Value) -> bool {
    if json {
        println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
    }
    json
}

async fn run(home: &Path, args: &[String], json: bool) -> Result<(), Said> {
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    match cmd {
        "help" | "--help" | "-h" => {
            print!("{HELP}");
            Ok(())
        }
        "path" => path(home, args.iter().any(|a| a == "--remove")),
        "check" | "repair" if crate::setup::health::no_engine(home) => offline(home, cmd == "repair" && !args.iter().any(|a| a == "--check")),
        _ => {
            let mut c = Conn::open(home).await?;
            online(&mut c, home, cmd, args, json).await
        }
    }
}

/// `lumen path`: on this computer, with or without its engine.
fn path(home: &Path, remove: bool) -> Result<(), Said> {
    let before = crate::setup::path::state(home);
    if !remove && before.on_path {
        println!("lumen already works in a new terminal ({}).", before.command.unwrap_or_default());
        return Ok(());
    }
    let s = crate::setup::path::set(home, !remove)?;
    if remove {
        println!("Took out what Lumen had put on PATH.");
    } else {
        println!("lumen is at {}.", s.command.clone().unwrap_or_default());
        match &before.file {
            Some(f) if before.lines.is_some() => println!("Added these lines to {f}:\n{}", before.lines.unwrap_or_default()),
            _ => {}
        }
        println!("Open a new terminal and type: lumen status");
    }
    Ok(())
}

fn level(l: HealthLevel) -> &'static str {
    match l {
        HealthLevel::Ok => "ok       ",
        HealthLevel::Warn => "look     ",
        HealthLevel::Fail => "wrong    ",
        HealthLevel::Fixed => "fixed    ",
        HealthLevel::Couldnt => "not fixed",
        _ => "?        ",
    }
}

fn print_checks(checks: &[HealthCheck], repair: bool) {
    for c in checks {
        println!("{}  {}: {}", level(c.level), c.title, c.words);
        if !repair && let Some(f) = &c.fix {
            println!("           Repair would: {f}");
        }
    }
    let wrong = checks.iter().filter(|c| matches!(c.level, HealthLevel::Warn | HealthLevel::Fail | HealthLevel::Couldnt)).count();
    if wrong == 0 {
        println!("\nAll is well.");
    } else if !repair && checks.iter().any(|c| c.fix.is_some()) {
        println!("\nlumen repair fixes what it safely can.");
    }
}

/// `check` and `repair` with no engine: the checks on files alone.
fn offline(home: &Path, repair: bool) -> Result<(), Said> {
    use crate::setup::health::{Mode, file_checks};
    println!("Lumen Next's engine isn't running: these are the checks on its files alone.\n");
    let checks = file_checks(home, if repair { Mode::Repair } else { Mode::Look }, false);
    print_checks(&checks, repair);
    println!("\nOpen Lumen Next, or run lumen-engine install, to start the engine.");
    Ok(())
}

fn short(id: &str) -> &str {
    id.rsplit('-').next().unwrap_or(id)
}

/// A thread by its id, the end of its id, or its title's start.
fn find_thread<'a>(threads: &'a [Value], name: &str) -> Result<&'a Value, Said> {
    let n = name.to_lowercase();
    let hits: Vec<&Value> = threads
        .iter()
        .filter(|t| {
            let id = t["id"].as_str().unwrap_or("");
            id == name || short(id) == name || t["title"].as_str().unwrap_or("").to_lowercase().starts_with(&n)
        })
        .collect();
    match hits.len() {
        1 => Ok(hits[0]),
        0 => Err(Said::No(format!("no thread is named {name:?}: lumen list shows them"))),
        k => Err(Said::No(format!("{k} threads start with {name:?}: give more of the title, or the id"))),
    }
}

async fn online(c: &mut Conn, home: &Path, cmd: &str, args: &[String], json: bool) -> Result<(), Said> {
    match cmd {
        "status" => {
            let s = c.call("sync", json!({})).await?;
            let h = c.call("health.get", json!({})).await.unwrap_or(Value::Null);
            let r = c.call("remote.get", json!({})).await.unwrap_or(Value::Null);
            if show(json, &json!({"sync": s, "health": h, "remote": r})) {
                return Ok(());
            }
            let me = s["machines"].as_array().and_then(|m| m.iter().find(|x| x["self"] == true)).cloned().unwrap_or(Value::Null);
            println!(
                "Lumen Next on {}: engine {} (protocol {}).",
                me["name"].as_str().unwrap_or("this computer"),
                s["engine"]["version"].as_str().unwrap_or("?"),
                s["engine"]["protocol"]
            );
            let threads = s["threads"].as_array().cloned().unwrap_or_default();
            let working = threads.iter().filter(|t| t["run"] == "working").count();
            let waiting = threads.iter().filter(|t| t["run"] == "waiting").count();
            println!("{} threads: {working} working, {waiting} waiting for you.", threads.len());
            for a in s["agents"].as_array().cloned().unwrap_or_default().iter().filter(|a| a["bot"] != true) {
                let state = if a["problem"] == "not-here" {
                    if cfg!(windows) { "not on Windows" } else { "not on this system" }
                } else if a["installed"] != true {
                    "not found"
                } else {
                    match a["problem"].as_str() {
                        Some("not-signed-in") => "signed out",
                        Some("too-old") => "too old",
                        Some("failed-to-start") => "would not start",
                        _ => "ready",
                    }
                };
                println!("  {} {}: {state}", a["name"].as_str().unwrap_or(""), a["version"].as_str().unwrap_or(""));
            }
            let devices = r["devices"].as_array().map(Vec::len).unwrap_or(0);
            let online = r["devices"].as_array().map(|d| d.iter().filter(|x| x["online"] == true).count()).unwrap_or(0);
            println!(
                "Other devices: {}; {devices} paired, {online} connected now{}.",
                if r["enabled"] == true { "open" } else { "closed" },
                r["relay"]["reach"].as_str().map(|x| format!("; the relay is {x}")).unwrap_or_default()
            );
            if h["selfRepair"] == false {
                println!("Repair by itself is off.");
            }
            Ok(())
        }
        "list" => {
            let s = c.call("sync", json!({})).await?;
            let mut threads = s["threads"].as_array().cloned().unwrap_or_default();
            threads.sort_by_key(|t| std::cmp::Reverse(t["updatedAt"].as_i64().unwrap_or(0)));
            if !args.iter().any(|a| a == "--all") {
                threads.truncate(20);
            }
            if show(json, &Value::Array(threads.clone())) {
                return Ok(());
            }
            if threads.is_empty() {
                println!("No threads yet: lumen \"<words>\" starts one.");
            }
            let projects = s["projects"].as_array().cloned().unwrap_or_default();
            for t in &threads {
                let p = projects.iter().find(|p| p["id"] == t["projectId"]).and_then(|p| p["name"].as_str()).unwrap_or("");
                println!(
                    "{:<8} {:<8} {}{}",
                    short(t["id"].as_str().unwrap_or("")),
                    t["run"].as_str().unwrap_or(""),
                    t["title"].as_str().unwrap_or(""),
                    if p.is_empty() { String::new() } else { format!("  ({p})") }
                );
            }
            Ok(())
        }
        "show" => {
            let s = c.call("sync", json!({})).await?;
            let t = find_thread(s["threads"].as_array().map(Vec::as_slice).unwrap_or(&[]), need(args, 1, "the thread")?)?.clone();
            let id = t["id"].as_str().unwrap_or("").to_string();
            let d = c.call("thread.open", json!({"id": id})).await?;
            let _ = c.call("thread.close", json!({"id": id})).await;
            if show(json, &d) {
                return Ok(());
            }
            println!("{} ({})\n", t["title"].as_str().unwrap_or(""), t["run"].as_str().unwrap_or(""));
            let entries = d["entries"].as_array().cloned().unwrap_or_default();
            let said: Vec<&Value> = entries.iter().filter(|e| e["type"] == "user" || e["type"] == "agent").collect();
            for e in said.iter().rev().take(10).rev() {
                let who = if e["type"] == "user" { "You" } else { "Agent" };
                let text = e["text"].as_str().unwrap_or("").trim();
                if !text.is_empty() {
                    println!("{who}: {}\n", crate::util::cap_chars(text, 2000));
                }
            }
            Ok(())
        }
        "send" => {
            let s = c.call("sync", json!({})).await?;
            let t = find_thread(s["threads"].as_array().map(Vec::as_slice).unwrap_or(&[]), need(args, 1, "the thread")?)?;
            let words = rest(args, 2);
            if words.trim().is_empty() {
                return Err(Said::Usage("the words to send are missing".into()));
            }
            c.call("thread.send", json!({"id": t["id"], "text": words})).await?;
            println!("Sent to {}.", t["title"].as_str().unwrap_or("the thread"));
            Ok(())
        }
        "stop" => {
            let s = c.call("sync", json!({})).await?;
            let t = find_thread(s["threads"].as_array().map(Vec::as_slice).unwrap_or(&[]), need(args, 1, "the thread")?)?;
            c.call("thread.stop", json!({"id": t["id"]})).await?;
            println!("Stopped {}.", t["title"].as_str().unwrap_or("the thread"));
            Ok(())
        }
        "wait" => {
            let name = need(args, 1, "the thread")?.to_string();
            loop {
                let s = c.call("sync", json!({})).await?;
                let t = find_thread(s["threads"].as_array().map(Vec::as_slice).unwrap_or(&[]), &name)?.clone();
                let run = t["run"].as_str().unwrap_or("");
                if run != "working" {
                    println!("{}: {}.", t["title"].as_str().unwrap_or(""), if run == "waiting" { "waiting for you" } else { run });
                    return Ok(());
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
        "devices" => devices(c, args, json).await,
        "settings" => settings(c, args, json).await,
        "restart" => {
            let h = c.call("health.get", json!({})).await?;
            let n = h["working"].as_u64().unwrap_or(0);
            c.call("engine.restart", json!({})).await?;
            println!(
                "The engine is restarting{}.",
                if n > 0 { format!("; {n} working threads stop and pick up again") } else { String::new() }
            );
            Ok(())
        }
        "check" | "repair" => {
            let repair = cmd == "repair" && !args.iter().any(|a| a == "--check");
            let r = c.call(if repair { "health.repair" } else { "health.check" }, json!({})).await?;
            if show(json, &r) {
                return Ok(());
            }
            let run: HealthRun = serde_json::from_value(r).map_err(|e| e.to_string())?;
            print_checks(&run.checks, repair);
            Ok(())
        }
        "did" => {
            let h = c.call("health.get", json!({})).await?;
            if show(json, &h["did"]) {
                return Ok(());
            }
            let st: HealthState = serde_json::from_value(h).map_err(|e| e.to_string())?;
            println!("Repair by itself is {}.", if st.self_repair { "on" } else { "off" });
            if st.did.is_empty() {
                println!("It has done nothing yet.");
            }
            for d in &st.did {
                println!("{}  {}", crate::setup::report::when(d.at), d.words);
            }
            Ok(())
        }
        "report" => {
            let has = |f: &str| args.iter().any(|a| a == f);
            let r = c.call("health.report", json!({"log": has("--log"), "paths": has("--paths"), "names": has("--names")})).await?;
            let rep: HealthReport = serde_json::from_value(r).map_err(|e| e.to_string())?;
            let text = format!("{}\n\n{}\n", report_head(has("--paths"), has("--names")), rep.text);
            match args.iter().position(|a| a == "-o").and_then(|i| args.get(i + 1)) {
                Some(f) => {
                    std::fs::write(f, &text).map_err(|e| e.to_string())?;
                    println!("Wrote {f}. Read it before you send it anywhere: Lumen sends nothing.");
                }
                None => print!("{text}"),
            }
            Ok(())
        }
        "backup" => backup(c, home, args, json).await,
        "new" => {
            let mut project: Option<String> = None;
            let mut agent: Option<String> = None;
            let mut words: Vec<String> = Vec::new();
            let mut it = args.iter().skip(1);
            while let Some(a) = it.next() {
                match a.as_str() {
                    "--project" => project = it.next().cloned(),
                    "--agent" => agent = it.next().cloned(),
                    _ => words.push(a.clone()),
                }
            }
            new_thread(c, project, agent, words.join(" ")).await
        }
        _ if args.len() == 1 && cmd.contains(' ') => new_thread(c, None, None, cmd.to_string()).await,
        other => Err(Said::Usage(format!("no command {other:?}"))),
    }
}

/// The head of the diagnostics file, as Lumen's app writes it too.
fn report_head(paths: bool, names: bool) -> String {
    let mut left = Vec::new();
    if !names {
        left.push("the names of your computers, devices and projects");
    }
    if !paths {
        left.push("paths outside Lumen's folder");
    }
    let out = if left.is_empty() {
        "Left out: keys, tokens and pairings, and the words of threads. You chose to put in names and paths.".to_string()
    } else {
        format!("Left out: keys, tokens and pairings, the words of threads, {}.", left.join(", and "))
    };
    format!(
        "Lumen Next: diagnostics\nMade {} by the lumen command. Lumen sends nothing: this file goes where you choose.\n{out}",
        crate::setup::report::when(crate::util::now_ms())
    )
}

async fn new_thread(c: &mut Conn, project: Option<String>, agent: Option<String>, words: String) -> Result<(), Said> {
    if words.trim().is_empty() {
        return Err(Said::Usage("the words to start with are missing".into()));
    }
    let s = c.call("sync", json!({})).await?;
    let set = c.call("settings.get", json!({})).await?;
    let projects = s["projects"].as_array().cloned().unwrap_or_default();
    let here = std::env::current_dir().ok();
    let pick = match &project {
        Some(n) => {
            let n = n.to_lowercase();
            projects.iter().find(|p| p["name"].as_str().is_some_and(|x| x.to_lowercase() == n) || p["path"].as_str() == Some(n.as_str())).cloned()
        }
        // The project whose folder holds this one (the longest).
        None => here.as_ref().and_then(|h| {
            projects
                .iter()
                .filter(|p| p["path"].as_str().is_some_and(|x| h.starts_with(x)))
                .max_by_key(|p| p["path"].as_str().map(str::len).unwrap_or(0))
                .cloned()
        }),
    };
    if project.is_some() && pick.is_none() {
        return Err(Said::No(format!("no project is named {:?}", project.unwrap_or_default())));
    }
    let ready = |a: &Value| a["installed"] == true && a["problem"].is_null() && a["bot"] != true;
    let agents = s["agents"].as_array().cloned().unwrap_or_default();
    let agent_id = agent
        .or_else(|| set["settings"]["defaultAgent"].as_str().map(str::to_string))
        .or_else(|| agents.iter().find(|a| ready(a)).and_then(|a| a["id"].as_str().map(str::to_string)))
        .ok_or_else(|| Said::No("no agent is ready on this computer: lumen status says why".into()))?;
    let access = set["settings"]["defaultAccess"].as_str().unwrap_or("acceptEdits").to_string();
    let mut p = json!({"agentId": agent_id, "access": access, "text": words});
    if let Some(pr) = &pick {
        p["projectId"] = pr["id"].clone();
    }
    let r = c.call("thread.create", p).await?;
    let id = r["threadId"].as_str().unwrap_or("");
    println!(
        "Started {}{}. lumen wait {} waits for it; lumen show {} reads it.",
        short(id),
        pick.as_ref().and_then(|p| p["name"].as_str()).map(|n| format!(" in {n}")).unwrap_or_default(),
        short(id),
        short(id)
    );
    Ok(())
}

async fn devices(c: &mut Conn, args: &[String], json: bool) -> Result<(), Said> {
    let r = c.call("remote.get", json!({})).await?;
    let list = r["devices"].as_array().cloned().unwrap_or_default();
    let find = |n: &str| -> Result<Value, Said> {
        let l = n.to_lowercase();
        let hits: Vec<&Value> =
            list.iter().filter(|d| d["id"] == n || d["name"].as_str().is_some_and(|x| x.to_lowercase().starts_with(&l))).collect();
        match hits.len() {
            1 => Ok(hits[0].clone()),
            0 => Err(Said::No(format!("no device is named {n:?}: lumen devices lists them"))),
            k => Err(Said::No(format!("{k} devices start with {n:?}: give more of the name"))),
        }
    };
    match args.get(1).map(String::as_str) {
        None => {
            if show(json, &Value::Array(list.clone())) {
                return Ok(());
            }
            if list.is_empty() {
                println!("No device is paired with this computer.");
            }
            for d in &list {
                println!(
                    "{:<24} {:<8} {}",
                    d["name"].as_str().unwrap_or(""),
                    d["os"].as_str().unwrap_or(""),
                    if d["online"] == true { "connected now".to_string() } else { d["lastSeenAt"].as_i64().map(|t| format!("last seen {}", crate::setup::health::ago(crate::util::now_ms() - t))).unwrap_or_default() }
                );
            }
            Ok(())
        }
        Some(sub @ ("remove" | "rename")) => {
            if by_agent() {
                return Err(Said::No("who can reach this computer is changed by a person at it, not by an agent".into()));
            }
            let d = find(need(args, 2, "the device")?)?;
            if sub == "remove" {
                if !ask(&format!("Remove {}? It can't reach this computer any more until it pairs again.", d["name"].as_str().unwrap_or("")))? {
                    println!("Nothing was changed.");
                    return Ok(());
                }
                c.call("device.remove", json!({"id": d["id"]})).await?;
                println!("Removed {}.", d["name"].as_str().unwrap_or("the device"));
            } else {
                let name = rest(args, 3);
                if name.trim().is_empty() {
                    return Err(Said::Usage("the new name is missing".into()));
                }
                c.call("device.update", json!({"id": d["id"], "name": name.trim()})).await?;
                println!("{} is now called {}.", d["name"].as_str().unwrap_or(""), name.trim());
            }
            Ok(())
        }
        Some(other) => Err(Said::Usage(format!("lumen devices has no {other:?}"))),
    }
}

async fn settings(c: &mut Conn, args: &[String], json: bool) -> Result<(), Said> {
    if args.len() == 1 {
        let r = c.call("settings.get", json!({})).await?;
        if show(json, &r["settings"]) {
            return Ok(());
        }
        let h = c.call("health.get", json!({})).await.unwrap_or(Value::Null);
        if let Some(m) = r["settings"].as_object() {
            for (k, v) in m {
                println!("{k}={}", if v.is_string() { v.as_str().unwrap_or("").to_string() } else { v.to_string() });
            }
        }
        if let Some(on) = h["selfRepair"].as_bool() {
            println!("selfRepair={on}");
        }
        return Ok(());
    }
    let mut set = serde_json::Map::new();
    for a in &args[1..] {
        let Some((k, v)) = a.split_once('=') else { return Err(Said::Usage(format!("{a:?} is not name=value"))) };
        let k = camel(k);
        if k == "selfRepair" {
            let on = v == "true" || v == "on";
            c.call("health.set", json!({"selfRepair": on})).await?;
            println!("Repair by itself is {}.", if on { "on" } else { "off" });
            continue;
        }
        let value = match v {
            "true" | "on" => Value::Bool(true),
            "false" | "off" => Value::Bool(false),
            _ if v.starts_with('{') => serde_json::from_str(v).map_err(|_| Said::Usage(format!("{v} is not JSON")))?,
            _ => Value::String(v.trim_matches('"').to_string()),
        };
        set.insert(k, value);
    }
    if set.is_empty() {
        return Ok(());
    }
    let r = c.call("settings.set", Value::Object(set.clone())).await?;
    if show(json, &r) {
        return Ok(());
    }
    for k in set.keys() {
        println!("{k}={}", r["settings"][k]);
    }
    Ok(())
}

/// `default-agent` and `default_agent` as `defaultAgent`.
fn camel(k: &str) -> String {
    let mut out = String::new();
    let mut up = false;
    for ch in k.chars() {
        if ch == '-' || ch == '_' {
            up = true;
        } else if up {
            out.extend(ch.to_uppercase());
            up = false;
        } else {
            out.push(ch);
        }
    }
    out
}

/// Asks at the terminal; anything but y or yes is no. With no terminal to ask (standard input closed or not a
/// terminal), `--yes` must have been given.
fn ask(q: &str) -> Result<bool, Said> {
    if std::env::args().any(|a| a == "--yes") {
        return Ok(true);
    }
    print!("{q} [y/N] ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).map_err(|e| e.to_string())?;
    let a = line.trim().to_lowercase();
    Ok(a == "y" || a == "yes")
}

async fn backup(c: &mut Conn, home: &Path, args: &[String], json: bool) -> Result<(), Said> {
    let _ = home;
    match args.get(1).map(String::as_str) {
        None | Some("list") => {
            let h = c.call("health.get", json!({})).await?;
            if show(json, &h["backups"]) {
                return Ok(());
            }
            let st: HealthState = serde_json::from_value(h).map_err(|e| e.to_string())?;
            if st.backups.is_empty() {
                println!("No backups yet: lumen backup now makes one.");
            }
            for b in &st.backups {
                println!(
                    "{}  {}  {} projects, {} threads, {}",
                    b.id,
                    crate::setup::report::when(b.at),
                    b.counts.projects,
                    b.counts.threads,
                    crate::setup::health::bytes_words(b.bytes)
                );
            }
            Ok(())
        }
        Some("now") => {
            let b: BackupInfo = serde_json::from_value(c.call("backup.make", json!({})).await?).map_err(|e| e.to_string())?;
            println!("Made {} ({}).", b.id, crate::setup::health::bytes_words(b.bytes));
            Ok(())
        }
        Some("restore") => {
            let id = need(args, 2, "the backup")?;
            let look: BackupLook =
                serde_json::from_value(c.call("backup.look", json!({"id": id})).await?).map_err(|e| e.to_string())?;
            println!(
                "This puts back {} projects and {} threads from {}, in place of the {} projects and {} threads here now.",
                look.backup.counts.projects,
                look.backup.counts.threads,
                crate::setup::report::when(look.backup.at),
                look.now.projects,
                look.now.threads
            );
            println!("What is here now is kept first as {}. Pairings stay as they are. The engine restarts.", look.kept_as);
            if look.working > 0 {
                println!("{} working threads stop.", look.working);
            }
            if !ask("Restore it?")? {
                println!("Nothing was changed.");
                return Ok(());
            }
            c.call("backup.restore", json!({"id": id})).await?;
            println!("Restoring: the engine restarts into the backup.");
            Ok(())
        }
        Some("reset") => {
            println!("Reset Workspace empties every project and thread from Lumen. Your projects' own files are not touched;");
            println!("settings, saved prompts, bots and pairings stay. A backup is made first, so Restore can bring it back.");
            if !ask("Reset the workspace?")? || !ask("Sure? Every thread goes from the list.")? {
                println!("Nothing was changed.");
                return Ok(());
            }
            c.call("backup.reset", json!({"sure": true})).await?;
            println!("Resetting: the engine restarts with an empty workspace.");
            Ok(())
        }
        Some(other) => Err(Said::Usage(format!("lumen backup has no {other:?}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_take_their_camel_case() {
        assert_eq!(camel("default-agent"), "defaultAgent");
        assert_eq!(camel("default_worktree"), "defaultWorktree");
        assert_eq!(camel("machineName"), "machineName");
    }

    #[test]
    fn a_thread_is_found_by_its_title_or_its_id() {
        let t = vec![json!({"id": "t-Zp4mQ1", "title": "Fix the upload test"}), json!({"id": "t-Aa1", "title": "Fix the lint"})];
        assert_eq!(find_thread(&t, "Zp4mQ1").unwrap()["id"], "t-Zp4mQ1");
        assert_eq!(find_thread(&t, "fix the u").unwrap()["id"], "t-Zp4mQ1");
        assert!(matches!(find_thread(&t, "fix"), Err(Said::No(m)) if m.contains("2 threads")));
    }
}
