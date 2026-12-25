//! The Antigravity and Muse drivers (AGENTS-B.md) against `lumen-standin-lines`, which plays each CLI's stream as
//! Lumen's code reads it, awkward cases included. No real agent is ever started.

mod common;

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

/// The home folder the drivers read for the agents' own setup and sign-in: one per test process, set up as a person
/// who has run `agy` once and signed in to Muse with a Meta account.
fn user_home() -> PathBuf {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let h = std::env::temp_dir().join(format!("lumen-next-agents-b-home-{}", std::process::id()));
        std::fs::create_dir_all(h.join(".gemini").join("antigravity-cli")).unwrap();
        std::fs::create_dir_all(h.join(".config").join("muse")).unwrap();
        std::fs::write(
            h.join(".config").join("muse").join("auth.json"),
            json!({"providers": {"meta": {"mechanism": "oauth", "access_token": "test-token-made-here"}}}).to_string(),
        )
        .unwrap();
        lumen_engine::agents::line_turn::set_user_home_for_tests(h.clone());
        h
    })
    .clone()
}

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

async fn setup(scripts: &[(&str, Value)]) -> (StandIn, Harness) {
    user_home();
    let tmp = TempDir::new("agents-b");
    let s = install(tmp.path(), &["agy", "muse"]);
    for (name, script) in scripts {
        s.script(name, script.clone());
    }
    let h = Harness::with_agents(&s, tmp).await;
    (s, h)
}

fn thread(agent: &str, access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(None, access, text);
    p.agent_id = agent.into();
    p
}

async fn set_access(c: &lumen_client::Client, ev: &mut Events, tid: &str, level: Access) {
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.into(), access: Some(level), ..Default::default() })
        .await
        .unwrap();
    ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.access == level)).await;
}

// ---------- Antigravity's stream, as `AntigravityParser` reads it ----------

fn agy_text(index: i64, delta: &str, done: bool) -> Value {
    json!({"out": {"event": "step_update", "step_update": {"conversation_id": "conv-1", "step_index": index, "step_type": "agent_response", "state": if done {"DONE"} else {"RUNNING"}, "text_delta": delta}}})
}
fn agy_tool(index: i64, name: &str, args: Value, done: Option<Value>) -> Value {
    let mut info = json!({"name": name, "parameters": args});
    if let Some(d) = &done {
        for (k, v) in d.as_object().unwrap() {
            info[k] = v.clone();
        }
    }
    json!({"out": {"event": "step_update", "step_update": {"conversation_id": "conv-1", "step_index": index, "step_type": "tool", "tool_name": name, "state": if done.is_some() {"DONE"} else {"RUNNING"}, "tool_info": info}}})
}
fn agy_result(status: &str, extra: Value) -> Value {
    let mut r = json!({"conversation_id": "conv-1", "status": status, "usage": {"input_tokens": 1200, "output_tokens": 340, "cache_read_tokens": 800}});
    for (k, v) in extra.as_object().unwrap() {
        r[k] = v.clone();
    }
    json!({"out": {"event": "result", "result": r}})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn both_are_found_with_their_versions_tables_notes_and_abilities() {
    let models =
        "Available models:\n  * Gemini 3.1 Pro (High)  (current)\n  - claude-opus-5-5-low\n  - claude-opus-5-5-high\n";
    let (s, h) = setup(&[
        ("agy", json!({"version": "agy 1.4.2", "runs": [], "probes": {"models": [{"out": models}]}})),
        (
            "muse",
            json!({"version": "muse 0.9.1", "runs": [], "probes": {"serve": [{"out": {"jsonrpc": "2.0", "id": 2, "result": {"models": [
                {"modelId": "muse-spark-1.4", "displayLabel": "Muse Spark 1.4", "variants": ["low", "medium", "high"], "isDefault": true},
                {"modelId": "muse-spark-1.3", "displayLabel": "Muse Spark 1.3", "variants": ["low", "high"]}
            ]}}}]}}),
        ),
    ])
    .await;
    let (_c, snap, mut ev) = h.client_for("muse").await;
    let ready = |a: &[Agent]| {
        a.iter().any(|x| x.id == "antigravity" && x.models.len() == 2)
            && a.iter().any(|x| x.id == "muse" && x.default_model.is_some())
    };
    let agents = if ready(&snap.agents) {
        snap.agents
    } else {
        match ev.until(|e| matches!(e, Event::Agents(a) if ready(&a.agents))).await.pop() {
            Some(Event::Agents(a)) => a.agents,
            _ => unreachable!(),
        }
    };
    let agy = agents.iter().find(|a| a.id == "antigravity").unwrap();
    assert!(agy.installed);
    assert_eq!((agy.name.as_str(), agy.mark.as_str(), agy.version.as_deref()), ("Antigravity", "AG", Some("1.4.2")));
    assert_eq!(
        agy.access,
        AccessTable {
            plan: AccessKind::Asks,
            accept_edits: AccessKind::Unknown,
            auto: AccessKind::Unknown,
            full_access: AccessKind::Unasked
        }
    );
    let notes = agy.access_notes.clone().unwrap();
    assert!(notes.accept_edits.unwrap().contains("can't tell") && notes.auto.is_some() && notes.plan.is_none());
    assert_eq!(agy.can, vec![AgentAbility::Files, AgentAbility::Effort]);
    assert_eq!(
        agy.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        ["Gemini 3.1 Pro (High)", "claude-opus-5-5"]
    );
    assert_eq!(agy.models[1].name, "Claude Opus 5.5");
    assert_eq!(agy.efforts.clone().unwrap(), ["low", "high"]);
    // Round 15 (lane keys): each model its own levels; one listed alone has none.
    assert_eq!(agy.models[0].efforts, Some(vec![]));
    assert_eq!(agy.models[1].efforts, Some(vec!["low".to_string(), "high".into()]));
    assert_eq!(agy.problem, None);

    let muse = agents.iter().find(|a| a.id == "muse").unwrap();
    assert_eq!((muse.name.as_str(), muse.mark.as_str(), muse.version.as_deref()), ("Muse", "MU", Some("0.9.1")));
    assert_eq!(
        muse.access,
        AccessTable {
            plan: AccessKind::Asks,
            accept_edits: AccessKind::Asks,
            auto: AccessKind::Reviewed,
            full_access: AccessKind::Unasked
        }
    );
    assert!(muse.access_notes.clone().unwrap().accept_edits.unwrap().contains("runs no commands"));
    assert_eq!(muse.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["muse-spark-1.4", "muse-spark-1.3"]);
    assert_eq!(muse.default_model.as_deref(), Some("muse-spark-1.4"));
    assert_eq!(muse.efforts.clone().unwrap(), ["low", "medium", "high"]);
    // Round 15 (lane keys): each model keeps its own variants, which differ.
    assert_eq!(muse.models[0].efforts, Some(vec!["low".to_string(), "medium".into(), "high".into()]));
    assert_eq!(muse.models[1].efforts, Some(vec!["low".to_string(), "high".into()]));
    assert_eq!(muse.problem, None, "signed in by its own file");
    assert!(!muse.can.contains(&AgentAbility::Steer) && !muse.can.contains(&AgentAbility::Fork));
    // The probes ran as probes, never as a turn.
    assert!(s.log("agy").iter().all(|e| e.get("start").is_none()));
    assert!(s.log("muse").iter().any(|e| e["probe"] == "serve"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn antigravity_at_every_level_and_its_conversation_continued() {
    let ok = json!([agy_text(0, "ok", true), agy_result("SUCCESS", json!({}))]);
    let models = "claude-opus-5-5-low\nclaude-opus-5-5-high\n";
    let (s, h) = setup(&[(
        "agy",
        json!({"version": "1.4.2", "runs": [ok, ok, ok, ok, ok, ok], "probes": {"models": [{"out": models}]}}),
    )])
    .await;
    let (c, _snap, mut ev) = h.client_for("antigravity").await;
    let tid = c.create_thread(thread("antigravity", Access::Plan, "hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    for (i, level) in Access::ALL.iter().enumerate() {
        if i > 0 {
            set_access(&c, &mut ev, &tid, *level).await;
            c.send(&tid, if i == 1 { "-dash first" } else { "hi" }).await.unwrap();
        }
        let evs = ev.until_idle(&tid).await;
        let a = last_agent_entry(&evs).unwrap();
        assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "ok"), "{level:?}");
        let argv = s.argv("agy", i);
        // Round 15, lane visuals: a new conversation begins with what Lumen draws; a continued one doesn't again.
        let said = match i {
            0 => format!("{}\n\nhi", lumen_engine::visuals::VISUALS),
            1 => " -dash first".into(), // must not be interpreted as an option
            _ => "hi".into(),
        };
        assert_eq!(&argv[..4], ["-p", said.as_str(), "--output-format", "stream-json"]);
        let want: &[&str] = match level {
            Access::Plan => &["--mode", "plan"],
            Access::AcceptEdits => &["--mode", "accept-edits"],
            // r17-terms: the old route goes up to Auto; Full access never passes the skip-permissions flag.
            _ => &["--mode", "auto"],
        };
        assert_eq!(&argv[4..4 + want.len()], want, "{level:?}");
        assert!(!argv.iter().any(|a| a == "--dangerously-skip-permissions"), "{argv:?}");
        // The first run starts a conversation; every later one continues it.
        let conv = argv.iter().position(|a| a == "--conversation").map(|p| argv[p + 1].clone());
        assert_eq!(conv.as_deref(), if i == 0 { None } else { Some("conv-1") }, "{argv:?}");
        assert_eq!(
            a.spent,
            Some(Box::new(Spent { input: Some(1200), output: Some(340), cache_read: Some(800), cache_write: None, cost_usd: None }))
        );
    }
    // A model whose efforts are listed as models of their own: the nearest effort in its id.
    c.call::<ThreadUpdate>(ThreadUpdateParams {
        id: tid.clone(),
        model: Some("claude-opus-5-5".into()),
        effort: Some("max".into()),
        ..Default::default()
    })
    .await
    .unwrap();
    c.send(&tid, "-dash first").await.unwrap();
    ev.until_run_ends(&tid).await;
    let argv = s.argv("agy", 4);
    // The new model has no known context window, so it gets a fresh session with a briefing.
    assert!(!argv.contains(&"--conversation".to_string()));
    assert!(argv[1].starts_with(lumen_engine::visuals::VISUALS));
    assert!(argv[1].ends_with("\n\n-dash first"));
    let m = argv.iter().position(|a| a == "--model").unwrap();
    assert_eq!(argv[m + 1], "claude-opus-5-5-high");
    assert!(!argv.contains(&"--effort".to_string()));
    // A model it does not list efforts for: --effort; a Gemini CLI alias: no --model.
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), model: Some("flash".into()), ..Default::default() })
        .await
        .unwrap();
    c.send(&tid, "again").await.unwrap();
    ev.until_run_ends(&tid).await;
    let argv = s.argv("agy", 5);
    assert!(!argv.contains(&"--model".to_string()), "{argv:?}");
    let e = argv.iter().position(|a| a == "--effort").unwrap();
    assert_eq!(argv[e + 1], "max");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn antigravity_reads_text_tools_and_ends_as_it_says() {
    let first = json!([
        "not json at all",
        agy_text(0, "Looking", false),
        agy_text(0, "Looking at it.", true),
        agy_tool(1, "read_file", json!({"path": "src/a.rs"}), None),
        agy_tool(1, "read_file", json!({"path": "src/a.rs"}), Some(json!({"output": "fn a() {}"}))),
        agy_tool(2, "edit_file", json!({"path": "src/a.rs", "old_string": "a", "new_string": "b\nc"}), Some(json!({"status": "ok"}))),
        agy_tool(3, "write_file", json!({"path": "notes.md", "content": "one\ntwo\nthree"}), Some(json!({}))),
        agy_tool(4, "run_shell_command", json!({"command": "npm test"}), Some(json!({"output": "pass 1\npass 2"}))),
        agy_tool(5, "run_command", json!({"CommandLine": "rm -rf build"}), Some(json!({"status": "denied", "error": "Not allowed at this level"}))),
        agy_tool(6, "view_file", json!({"path": "never.rs"}), None),
        {"outLong": {"bytes": 300000, "wrap": {"event": "step_update", "step_update": {"step_index": 7, "step_type": "agent_response", "text_delta": "@@"}}}},
        agy_text(8, "Done.", true),
        agy_result("SUCCESS", json!({"response": "ignored, it wrote already"})),
    ]);
    let waiting = json!([agy_text(0, "I need to run a command.", true), agy_result("WAITING", json!({}))]);
    let plan = json!([agy_text(0, "Here is the plan.", true), agy_result("WAITING", json!({}))]);
    let error = json!([agy_result("ERROR", json!({"error": {"message": "Quota exceeded for this project"}}))]);
    let silent = json!([{"err": "Error: could not reach the model"}, {"exit": 0}]);
    let early = json!([agy_text(0, "Start", false), {"err": "    at main (agy.js:1)"}, {"err": "TypeError: x is undefined"}, {"err": "Node.js v22.15.0"}, {"exit": 3}]);
    let after = json!([agy_text(0, "Result first.", true), agy_result("SUCCESS", json!({})), {"err": "Error: lost the sign-in"}, {"exit": 2}]);
    let response_only = json!([agy_result("SUCCESS", json!({"response": "Only in the result."}))]);
    let (_s, h) =
        setup(&[("agy", json!({"runs": [first, waiting, plan, error, silent, early, after, response_only]}))]).await;
    let (c, _snap, mut ev) = h.client_for("antigravity").await;
    let tid = c.create_thread(thread("antigravity", Access::Auto, "look")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert!(!evs.iter().any(|e| matches!(e, Event::Pending(_))), "Antigravity never asks through Lumen");
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert!(a.text.starts_with("Looking at it.\n\n"), "a repeated delta is not written twice: {:?}", &a.text[..40]);
    assert!(a.text.ends_with("\n\nDone."));
    assert!(a.text.len() > 300_000, "a very long line is read");
    let kinds: Vec<(StepKind, StepState)> = a.steps.iter().map(|s| (s.kind, s.state)).collect();
    assert_eq!(
        kinds,
        [
            (StepKind::Read, StepState::Ok),
            (StepKind::Edit, StepState::Ok),
            (StepKind::Write, StepState::Ok),
            (StepKind::Run, StepState::Ok),
            (StepKind::Run, StepState::Denied),
            (StepKind::Tool, StepState::Ok),
        ]
    );
    assert_eq!(a.steps[0].path.as_deref(), Some("src/a.rs"));
    assert_eq!((a.steps[1].add, a.steps[1].del), (Some(2), Some(1)));
    assert_eq!((a.steps[2].path.as_deref(), a.steps[2].add), (Some("notes.md"), Some(3)));
    assert_eq!((a.steps[3].command.as_deref(), a.steps[3].output.clone().unwrap().len()), (Some("npm test"), 2));
    assert_eq!(a.steps[4].command.as_deref(), Some("rm -rf build"));
    assert_eq!(a.steps[5].title.as_deref(), Some("view_file"), "a tool with no result ends with the turn");

    let next = |text: &'static str| {
        let c = &c;
        let tid = tid.clone();
        async move { c.send(&tid, text).await.unwrap() }
    };
    next("go").await;
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!(a.state, AgentEntryState::Failed);
    assert!(a.failure.unwrap().message.contains("waiting for input it can't ask for here"));

    set_access(&c, &mut ev, &tid, Access::Plan).await;
    next("plan it").await;
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!(
        (a.state, a.text.as_str()),
        (AgentEntryState::Done, "Here is the plan."),
        "WAITING is a plan's end at Plan"
    );

    next("x").await;
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!(a.failure.unwrap().message, "Quota exceeded for this project");

    next("x").await;
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!(a.failure.unwrap().message, "Error: could not reach the model", "finished without a word");

    next("x").await;
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    let f = a.failure.unwrap();
    assert_eq!((f.message.as_str(), f.exit_code), ("TypeError: x is undefined", Some(3)), "an early exit says why");
    assert_eq!(a.text, "Start");

    next("x").await;
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!(a.failure.unwrap().message, "Error: lost the sign-in", "a failed exit after its result (CUT-06)");

    next("x").await;
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "Only in the result."));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn antigravity_is_read_on_after_its_result_and_left_when_quiet() {
    // Words after its result are read on (CUT-10); a program quiet after its result is left after LINGER.
    let more = json!([agy_text(0, "First.", true), agy_result("SUCCESS", json!({})), {"sleep": 1500}, agy_text(1, "And more after.", true), {"sleep": 500}]);
    let quiet =
        json!([agy_text(0, "Quiet.", true), agy_result("SUCCESS", json!({})), {"spawn": 60000}, {"sleep": 60000}]);
    let (s, h) = setup(&[("agy", json!({"runs": [more, quiet]}))]).await;
    let (c, _snap, mut ev) = h.client_for("antigravity").await;
    let tid = c.create_thread(thread("antigravity", Access::FullAccess, "go")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!(a.text, "First.\n\nAnd more after.");
    let t0 = Instant::now();
    c.send(&tid, "again").await.unwrap();
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "Quiet."));
    let took = t0.elapsed();
    assert!(took >= Duration::from_secs(4) && took < Duration::from_secs(15), "{took:?}");
    // It was left to end by itself; what it started is still its own until LEAVE (not waited for here).
    assert_eq!(s.spawned("agy").len(), 1);
}

// ---------- Muse's records, as `MuseParser` reads them ----------

fn rec(kind: &str, payload: Value) -> Value {
    json!({"out": {"payload_type": kind, "payload": payload, "stream": {"kind": "run", "id": "run-1"}}})
}
fn child(kind: &str, stream: &str, payload: Value) -> Value {
    json!({"out": {"payload_type": kind, "payload": payload, "stream": {"kind": "task", "id": stream}}})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn muse_at_every_level_with_its_own_session() {
    let ok = json!([rec("run.output.delta", json!({"text": "ok"})), rec("run.terminal.completed", json!({}))]);
    let (s, h) = setup(&[("muse", json!({"runs": [ok, ok, ok, ok, ok]}))]).await;
    let (c, _snap, mut ev) = h.client_for("muse").await;
    let tid = c.create_thread(thread("muse", Access::Plan, "hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let mut session = String::new();
    for (i, level) in Access::ALL.iter().enumerate() {
        if i > 0 {
            set_access(&c, &mut ev, &tid, *level).await;
            c.send(&tid, "hi").await.unwrap();
        }
        let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
        assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "ok"));
        let argv = s.argv("muse", i);
        assert_eq!(&argv[..4], ["exec", "--json", "--trust-workspace", "--disable-request-user-input"]);
        let want: &[&str] = match level {
            Access::Plan => &["--disable-write", "--disable-shell", "--disable-approval"],
            Access::AcceptEdits => &["--disable-shell", "--disable-approval"],
            Access::Auto => &["--approval-mode", "on-request", "--approval-judge", "on"],
            _ => &["--yolo"],
        };
        assert_eq!(&argv[4..4 + want.len()], want, "{level:?}");
        let sid = argv[argv.iter().position(|a| a == "--session-id").unwrap() + 1].clone();
        if i == 0 {
            assert_eq!(sid.len(), 36, "a session id chosen here: {sid}");
            session = sid;
        } else {
            assert_eq!(sid, session, "the same session continued");
        }
        let ws = argv.iter().position(|a| a == "--workspace").unwrap();
        assert!(Path::new(&argv[ws + 1]).is_dir());
        // Round 15, lane visuals: a new session begins with what Lumen draws.
        let said = if i == 0 { format!("{}\n\nhi", lumen_engine::visuals::VISUALS) } else { "hi".to_string() };
        assert_eq!(argv.last().unwrap(), &said);
    }
    c.call::<ThreadUpdate>(ThreadUpdateParams {
        id: tid.clone(),
        model: Some("muse-spark-1.3".into()),
        effort: Some("high".into()),
        ..Default::default()
    })
    .await
    .unwrap();
    c.send(&tid, "go").await.unwrap();
    ev.until_run_ends(&tid).await;
    let argv = s.argv("muse", 4);
    let at = |k: &str| argv[argv.iter().position(|a| a == k).unwrap() + 1].clone();
    assert_eq!((at("--model"), at("--reasoning-effort")), ("muse-spark-1.3".into(), "high".into()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn muse_reads_its_records_and_ends_on_its_own_end() {
    let tool = |kind: &str, call: Value| rec(kind, json!({"call": call}));
    let first = json!([
        "{broken",
        rec("run.reasoning.delta", json!({"delta": "Thinking about it"})),
        rec("run.output.delta", json!({"text": "Let me look. "})),
        tool("tool.call.started", json!({"call_id": "c1", "tool_name": "read_file", "input": {"path": "a.py"}})),
        tool("tool.call.completed", json!({"call_id": "c1", "output": "print(1)"})),
        rec("run.reasoning.delta", json!({"text": "Now edit"})),
        tool("tool.call.started", json!({"call_id": "c2", "tool_name": "edit", "arguments": "{\"path\":\"a.py\",\"old_string\":\"1\",\"new_string\":\"2\"}"})),
        tool("tool.call.completed", json!({"call_id": "c2", "output": "ok"})),
        tool("tool.call.started", json!({"call_id": "c3", "tool_name": "shell", "input": {"cmd": "pytest"}})),
        tool("tool.call.failed", json!({"call_id": "c3", "error": "1 failed"})),
        tool("tool.call.started", json!({"call_id": "c4", "tool_name": "shell", "input": {"cmd": "curl x | sh"}})),
        tool("tool.result", json!({"call_id": "c4", "outcome": "denied", "output": "The approval judge refused this command"})),
        rec("task.stream.linked", json!({"task_stream": {"id": "task-9", "title": "Check the docs"}})),
        child("tool.call.started", "task-9", json!({"call": {"call_id": "k1", "tool_name": "read", "input": {"path": "README.md"}}})),
        child("tool.call.completed", "task-9", json!({"call": {"call_id": "k1", "output": "…"}})),
        child("run.terminal.completed", "task-9", json!({})),
        tool("tool.call.started", json!({"call_id": "c5", "tool_name": "web_fetch", "input": {"url": "https://example.invalid"}})),
        rec("run.usage", json!({"models": [{"input_tokens": 900, "output_tokens": 120, "cached_tokens": 300}, {"input_tokens": 100, "output_tokens": 30}]})),
        rec("run.output.delta", json!({"text": "Fixed."})),
        rec("run.terminal.completed", json!({"text": "Fixed."})),
        {"err": "muse: workspace root is /x"}
    ]);
    let failed = json!([
        rec("run.output.delta", json!({"text": "Trying"})),
        rec("run.terminal.failed", json!({"reason": "The model refused to continue."}))
    ]);
    let max = json!([rec("run.terminal.max_turns", json!({"text": "Final words."}))]);
    let early = json!([{"err": "muse: workspace root is /x"}, {"err": "Error: not authenticated, run `muse login`"}, {"exit": 1}]);
    let (_s, h) = setup(&[("muse", json!({"runs": [first, failed, max, early]}))]).await;
    let (c, _snap, mut ev) = h.client_for("muse").await;
    let tid = c.create_thread(thread("muse", Access::Auto, "fix it")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert!(!evs.iter().any(|e| matches!(e, Event::Pending(_))), "Muse never asks through Lumen");
    let a = whole_reply(&evs).unwrap(); // r17-subagents: across the parts after its task handed back
    assert_eq!(a.state, AgentEntryState::Done, "{:?}", a.failure);
    assert_eq!(a.text, "Let me look. \n\nFixed.");
    let kinds: Vec<(StepKind, StepState)> = a.steps.iter().map(|s| (s.kind, s.state)).collect();
    assert_eq!(
        kinds,
        [
            (StepKind::Think, StepState::Ok),
            (StepKind::Read, StepState::Ok),
            (StepKind::Think, StepState::Ok),
            (StepKind::Edit, StepState::Ok),
            (StepKind::Run, StepState::Failed),
            (StepKind::Run, StepState::Denied),
            (StepKind::Agent, StepState::Ok),
            (StepKind::Read, StepState::Ok),
            (StepKind::Fetch, StepState::Ok),
        ]
    );
    assert_eq!(a.steps[0].detail.as_deref(), Some("Thinking about it"));
    assert_eq!(a.steps[2].detail.as_deref(), Some("Now edit"), "thinking after a tool is a block of its own");
    assert_eq!((a.steps[3].path.as_deref(), a.steps[3].add, a.steps[3].del), (Some("a.py"), Some(1), Some(1)));
    assert_eq!(a.steps[4].command.as_deref(), Some("pytest"));
    assert_eq!(a.steps[6].title.as_deref(), Some("Check the docs"));
    assert_eq!(a.steps[7].parent.as_deref(), Some(a.steps[6].id.as_str()), "the linked task's own tool is under it");
    assert_eq!(
        a.spent,
        Some(Box::new(Spent { input: Some(1000), output: Some(150), cache_read: Some(300), cache_write: None, cost_usd: None }))
    );

    c.send(&tid, "x").await.unwrap();
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!(a.failure.unwrap().message, "The model refused to continue.");
    c.send(&tid, "x").await.unwrap();
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!((a.text.as_str(), a.failure.unwrap().message.as_str()), ("Final words.", "Muse stopped: max_turns."));
    c.send(&tid, "x").await.unwrap();
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!(a.failure.unwrap().message, "Error: not authenticated, run `muse login`");
    let (_c2, snap, _e2) = h.client().await;
    let m = snap.agents.iter().find(|a| a.id == "muse").unwrap();
    assert_eq!((m.problem, m.sign_in.as_deref()), (Some(AgentProblem::NotSignedIn), Some("muse login")));
}

// ---------- both: a long prompt, a stop ----------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_200_kb_prompt_goes_in_a_file_for_both() {
    let agy = json!([agy_text(0, "read it", true), agy_result("SUCCESS", json!({}))]);
    let muse = json!([rec("run.output.delta", json!({"text": "read it"})), rec("run.terminal.completed", json!({}))]);
    let (s, h) = setup(&[("agy", json!({"runs": [agy]})), ("muse", json!({"runs": [muse]}))]).await;
    let (c, _snap, mut ev) = h.client_for("muse").await;
    let big: String = format!("START {}", "word ".repeat(40_000));
    assert!(big.len() > 200_000);
    for (agent, name) in [("antigravity", "agy"), ("muse", "muse")] {
        let tid = c.create_thread(thread(agent, Access::Auto, &big)).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
        assert_eq!(a.state, AgentEntryState::Done, "{agent}");
        let start = s.log(name).into_iter().find(|e| e["start"] == 0).unwrap();
        let file = &start["promptFile"];
        // Round 15, lane visuals: what Lumen draws, then the message.
        assert_eq!(file["len"].as_u64().unwrap() as usize, lumen_engine::visuals::VISUALS.len() + 2 + big.len(), "{agent}: {start}");
        assert!(file["head"].as_str().unwrap().starts_with("<lumen-visuals>"));
        assert!(
            start["argv"].as_array().unwrap().iter().all(|a| a.as_str().unwrap().len() < 1_000),
            "nothing long on its command line"
        );
        #[cfg(unix)]
        assert_private(Path::new(file["path"].as_str().unwrap()));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_ends_each_and_everything_it_started() {
    let agy = json!([agy_text(0, "Working", false), {"spawn": 60000}, {"sleep": 60000}]);
    let muse = json!([rec("run.output.delta", json!({"text": "Working"})), {"spawn": 60000}, {"sleep": 60000}]);
    let (s, h) = setup(&[("agy", json!({"runs": [agy]})), ("muse", json!({"runs": [muse]}))]).await;
    let (c, _snap, mut ev) = h.client_for("muse").await;
    for (agent, name) in [("antigravity", "agy"), ("muse", "muse")] {
        let tid = c.create_thread(thread(agent, Access::FullAccess, "slow")).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid && t.append.contains("Working"))).await;
        let t0 = Instant::now();
        while s.spawned(name).is_empty() {
            assert!(t0.elapsed() < Duration::from_secs(5));
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let pid = s.log(name).iter().find_map(|e| e["start"].as_u64().and(e["pid"].as_u64())).unwrap();
        c.stop(&tid).await.unwrap();
        let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
        assert_eq!(a.state, AgentEntryState::Stopped, "{agent}");
        let mut pids = s.spawned(name);
        pids.push(pid);
        until_gone(&pids).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_on_disk_and_a_fork_that_starts_afresh() {
    // A real edit by the stand-in (for review), and a fork: neither agent forks its own session, so the fork's first
    // run starts a new one (Muse: a new id; Antigravity: no --conversation).
    let muse = json!([
        {"write": {"path": "made-by-muse.txt", "text": "hello\n"}},
        rec("tool.call.started", json!({"call": {"call_id": "w", "tool_name": "write_file", "input": {"path": "made-by-muse.txt", "content": "hello\n"}}})),
        rec("tool.call.completed", json!({"call": {"call_id": "w"}})),
        rec("run.terminal.completed", json!({"text": "Wrote it."}))
    ]);
    let again = json!([rec("run.terminal.completed", json!({"text": "Forked."}))]);
    let (s, h) = setup(&[("muse", json!({"runs": [muse, again]}))]).await;
    let (c, _snap, mut ev) = h.client_for("muse").await;
    let repo = h.repo("proj");
    let pid = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project
        .id;
    let tid = c
        .create_thread({
            let mut p = thread("muse", Access::AcceptEdits, "write it");
            p.project_id = Some(pid);
            p
        })
        .await
        .unwrap();
    c.open_thread(&tid).await.unwrap();
    let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "Wrote it."));
    assert_eq!(std::fs::read_to_string(repo.join("made-by-muse.txt")).unwrap(), "hello\n");
    let first_session =
        s.argv("muse", 0).iter().position(|a| a == "--session-id").map(|p| s.argv("muse", 0)[p + 1].clone());
    let fork = c.call::<ThreadFork>(ThreadForkParams { id: tid.clone(), entry_id: None }).await.unwrap().thread_id;
    c.open_thread(&fork).await.unwrap();
    c.send(&fork, "go on").await.unwrap();
    ev.until_run_ends(&fork).await;
    let argv = s.argv("muse", 1);
    let second = argv.iter().position(|a| a == "--session-id").map(|p| argv[p + 1].clone());
    assert_ne!(first_session, second, "a fork does not continue the original's session");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn antigravity_helper_followup_is_last() {
    let turn = json!([agy_text(0, "ok", true), agy_result("SUCCESS", json!({}))]);
    let (_s, h) = setup(&[("agy", json!({"version": "1.4.2", "runs": [turn, turn]}))]).await;
    assert_helper_followup(&h, "antigravity").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn muse_helper_followup_is_last() {
    let turn = json!([rec("run.output.delta", json!({"text": "ok"})), rec("run.terminal.completed", json!({}))]);
    let (_s, h) = setup(&[("muse", json!({"runs": [turn, turn]}))]).await;
    assert_helper_followup(&h, "muse").await;
}
