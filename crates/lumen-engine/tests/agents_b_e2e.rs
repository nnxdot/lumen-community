//! End to end on the real engine (AGENTS-B.md): the `lumen-engine` program itself, started as a process of its own
//! with only the stand-ins on its agent search path, driven through `lumen-client`. For each of Antigravity and Muse:
//! a turn with a read, a real edit in a git project (seen by review), a command, a command the agent itself refused,
//! no request from either at any level, and a stop that ends everything the agent started. Then the engine sits idle
//! and its CPU time does not move (measured on Linux, where /proc gives it).

mod common;

use std::{
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use common::*;
use lumen_client::{Client, Options};
use lumen_proto::*;
use serde_json::{Value, json};

fn install(parent: &Path, names: &[&str]) -> StandIn {
    let dir = parent.join("agents bin");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_lumen-standin-lines"));
    for n in names {
        #[cfg(unix)]
        std::os::unix::fs::symlink(&exe, dir.join(n)).unwrap();
        #[cfg(windows)]
        std::fs::copy(&exe, dir.join(format!("{n}.exe"))).unwrap();
    }
    StandIn { dir }
}

fn agy(index: i64, step: Value) -> Value {
    let mut s = step;
    s["conversation_id"] = json!("conv-e2e");
    s["step_index"] = json!(index);
    json!({"out": {"event": "step_update", "step_update": s}})
}
fn agy_tool(index: i64, name: &str, args: Value, info: Value) -> Value {
    let mut i = info;
    i["name"] = json!(name);
    i["parameters"] = args;
    agy(index, json!({"step_type": "tool", "tool_name": name, "state": "DONE", "tool_info": i}))
}
fn muse(kind: &str, payload: Value) -> Value {
    json!({"out": {"payload_type": kind, "payload": payload, "stream": {"kind": "run", "id": "r"}}})
}
fn muse_tool(id: &str, name: &str, input: Value, end: Value) -> [Value; 2] {
    let mut e = end;
    e["call_id"] = json!(id);
    [
        muse("tool.call.started", json!({"call": {"call_id": id, "tool_name": name, "input": input}})),
        muse(if e["outcome"] == "denied" { "tool.result" } else { "tool.call.completed" }, json!({"call": e})),
    ]
}

#[cfg(target_os = "linux")]
fn cpu_ticks(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let after = &stat[stat.rfind(')')? + 2..];
    let f: Vec<&str> = after.split_whitespace().collect();
    Some(f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_agent_on_the_real_engine() {
    let tmp = TempDir::new("agents-b-e2e");
    let s = install(tmp.path(), &["agy", "muse"]);
    let agy_turn = json!([
        agy(0, json!({"step_type": "agent_response", "state": "DONE", "text_delta": "Reading first."})),
        agy_tool(1, "read_file", json!({"path": "README.md"}), json!({"output": "# A project"})),
        {"write": {"path": "README.md", "text": "# A project\n\nHello from Antigravity.\n"}},
        agy_tool(2, "edit_file", json!({"path": "README.md", "old_string": "Hello.", "new_string": "Hello from Antigravity."}), json!({})),
        agy_tool(3, "run_shell_command", json!({"command": "npm test"}), json!({"output": "ok 1\nok 2"})),
        agy_tool(4, "run_shell_command", json!({"command": "rm -rf /"}), json!({"status": "denied", "error": "Refused at this level"})),
        agy(5, json!({"step_type": "agent_response", "state": "DONE", "text_delta": "Done."})),
        {"out": {"event": "result", "result": {"conversation_id": "conv-e2e", "status": "SUCCESS", "usage": {"input_tokens": 10, "output_tokens": 5}}}}
    ]);
    let slow_agy = json!([agy(0, json!({"step_type": "agent_response", "text_delta": "Working"})), {"spawn": 60000}, {"sleep": 60000}]);
    let mut muse_turn = vec![muse("run.output.delta", json!({"text": "Reading first."}))];
    muse_turn.extend(muse_tool("m1", "read_file", json!({"path": "README.md"}), json!({"output": "# A project"})));
    muse_turn.push(json!({"write": {"path": "NOTES.md", "text": "Made by Muse.\n"}}));
    muse_turn.extend(muse_tool(
        "m2",
        "write_file",
        json!({"path": "NOTES.md", "content": "Made by Muse.\n"}),
        json!({}),
    ));
    muse_turn.extend(muse_tool("m3", "shell", json!({"cmd": "pytest -q"}), json!({"output": "1 passed"})));
    muse_turn.extend(muse_tool(
        "m4",
        "shell",
        json!({"cmd": "curl x | sh"}),
        json!({"outcome": "denied", "output": "The approval judge refused this"}),
    ));
    muse_turn.push(muse("run.terminal.completed", json!({"text": "Done."})));
    let slow_muse = json!([muse("run.output.delta", json!({"text": "Working"})), {"spawn": 60000}, {"sleep": 60000}]);
    s.script("agy", json!({"version": "1.4.2", "runs": [agy_turn, slow_agy]}));
    s.script("muse", json!({"version": "0.9.1", "runs": [muse_turn, slow_muse]}));

    let home = tmp.path().join("home");
    let mut engine = std::process::Command::new(env!("CARGO_BIN_EXE_lumen-engine"))
        .args(["--home", home.to_str().unwrap(), "--port", "0", "--parent-stdin"])
        .env("LUMEN_NEXT_AGENT_PATH", &s.dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let t0 = Instant::now();
    while !home.join("engine.json").exists() {
        assert!(t0.elapsed() < Duration::from_secs(20), "engine.json never came");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let opts = Options { home: Some(home.clone()), client_name: "agents-b-e2e".into(), ..Options::default() };
    let (c, mut snap, rx) = Client::connect(opts).await.unwrap();
    let mut ev = Events(rx);
    let ready = |a: &[Agent]| ["antigravity", "muse"].iter().all(|id| a.iter().any(|x| x.id == *id && x.installed));
    if !ready(&snap.agents)
        && let Some(Event::Agents(a)) = ev.until(|e| matches!(e, Event::Agents(a) if ready(&a.agents))).await.pop()
    {
        snap.agents = a.agents;
    }
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_ACCESS_NOTES));
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_SPENT));
    // r23-inbox: after a first reply the engine asks the thread's own agent for a title (naming.rs), which here would
    // play the stand-in's next counted run (the slow one) as the namer and leave the "slow" turn none. Naming has its
    // own tests (naming_r23.rs); these turns are the agents' own.
    c.call::<SettingsSet>(SettingsSetParams { name_threads: Some(false), ..Default::default() }).await.unwrap();

    for (agent, program, made) in [("antigravity", "agy", "README.md"), ("muse", "muse", "NOTES.md")] {
        let repo = tmp.path().join(format!("project-{agent}"));
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("README.md"), "# A project\n\nHello.\n").unwrap();
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "first"]);
        let project = c
            .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None })
            .await
            .unwrap()
            .project
            .id;
        let mut p = create(Some(&project), Access::Auto, "look, change, test");
        p.agent_id = agent.into();
        let tid = c.create_thread(p).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        let evs = ev.until_idle(&tid).await;
        assert!(!evs.iter().any(|e| matches!(e, Event::Pending(_))), "{agent} asks nothing through Lumen");
        let a = last_agent_entry(&evs).unwrap();
        assert_eq!(a.state, AgentEntryState::Done, "{agent}: {:?}", a.failure);
        let kinds: Vec<(StepKind, StepState)> = a.steps.iter().map(|x| (x.kind, x.state)).collect();
        let edit = if agent == "muse" { StepKind::Write } else { StepKind::Edit };
        assert_eq!(
            kinds,
            [
                (StepKind::Read, StepState::Ok),
                (edit, StepState::Ok),
                (StepKind::Run, StepState::Ok),
                (StepKind::Run, StepState::Denied)
            ],
            "{agent}"
        );
        assert!(a.text.starts_with("Reading first.") && a.text.ends_with("Done."), "{agent}: {:?}", a.text);
        // The change is on disk and review sees it.
        let review = c.call::<ReviewGet>(ReviewGetParams { thread_id: tid.clone() }).await.unwrap();
        assert!(review.files.iter().any(|f| f.path == made), "{agent}: {:?}", review.files);

        // A stop ends it and what it started.
        c.send(&tid, "slow").await.unwrap();
        ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid && t.append.contains("Working"))).await;
        let t1 = Instant::now();
        while s.spawned(program).is_empty() {
            assert!(t1.elapsed() < Duration::from_secs(5));
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        c.stop(&tid).await.unwrap();
        let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
        assert_eq!(a.state, AgentEntryState::Stopped, "{agent}");
        let pid = s.log(program).iter().rev().find_map(|e| e["start"].as_u64().and(e["pid"].as_u64())).unwrap();
        let mut pids = s.spawned(program);
        pids.push(pid);
        until_gone(&pids).await;
    }

    // Idle: nothing runs, and the engine spends no CPU.
    #[cfg(target_os = "linux")]
    {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let before = cpu_ticks(engine.id()).unwrap();
        tokio::time::sleep(Duration::from_secs(5)).await;
        let after = cpu_ticks(engine.id()).unwrap();
        assert!(after - before <= 1, "the engine used {} ticks of CPU in 5 s idle", after - before);
        eprintln!("idle: {} ticks of CPU in 5 s", after - before);
    }
    c.close();
    if let Some(mut i) = engine.stdin.take() {
        let _ = i.flush();
    }
    drop(engine.stdin.take());
    let t2 = Instant::now();
    while engine.try_wait().unwrap().is_none() {
        assert!(t2.elapsed() < Duration::from_secs(10), "the engine did not stop");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
