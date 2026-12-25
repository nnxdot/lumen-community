//! The Codex driver against a stand-in that plays `codex app-server`'s JSON-RPC and logs what it
//! was started with and sent. No real Codex is ever started.

mod common;

use std::time::{Duration, Instant};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn note(method: &str, params: Value) -> Value {
    let mut p = params;
    p["threadId"] = json!("thr_1");
    p["turnId"] = json!("turn_1");
    json!({"out": {"method": method, "params": p}})
}
fn handshake() -> Vec<Value> {
    vec![
        json!({"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}}),
        json!({"expect": "\"method\":\"initialized\""}),
        json!({"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}}),
        json!({"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}}),
    ]
}
fn completed(status: &str) -> Value {
    note(
        "turn/completed",
        json!({"turn": {"id": "turn_1", "status": status, "error": {"message": "The model refused"}}}),
    )
}
fn run(mut middle: Vec<Value>) -> Value {
    let mut steps = handshake();
    steps.append(&mut middle);
    steps.push(json!({"waitEof": true}));
    Value::Array(steps)
}

async fn setup() -> (StandIn, Harness) {
    let tmp = TempDir::new("codex");
    let standin = StandIn::new(tmp.path(), &["codex"]);
    standin.script("codex", json!({"version": "codex-cli 0.98.0", "runs": []}));
    let h = Harness::with_agents(&standin, tmp).await;
    (standin, h)
}

fn codex(project: Option<&str>, access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(project, access, text);
    p.agent_id = "codex".into();
    p
}

/// What the stand-in was sent, by method.
fn sent(s: &StandIn, method: &str) -> Vec<Value> {
    s.stdin("codex").into_iter().filter(|m| m["method"] == method).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn it_is_found_with_its_version() {
    let (_s, h) = setup().await;
    let (_c, snap, _e) = h.client_for("codex").await;
    let a = snap.agents.iter().find(|a| a.id == "codex").unwrap();
    assert!(a.installed);
    assert_eq!(a.version.as_deref(), Some("0.98.0"));
    assert_eq!(a.access.auto, AccessKind::Reviewed);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_access_level_starts_it_as_the_table_says() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let one =
        run(vec![note("item/agentMessage/delta", json!({"itemId": "m1", "delta": "ok"})), completed("completed")]);
    s.script("codex", json!({"version": "codex-cli 0.98.0", "runs": [one, one, one, one]}));
    let mut p = codex(None, Access::Plan, "hi");
    p.model = Some("gpt-test".into());
    p.effort = Some("high".into());
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    for (i, level) in Access::ALL.iter().enumerate() {
        if i > 0 {
            c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), access: Some(*level), ..Default::default() })
                .await
                .unwrap();
            ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.access == *level)).await;
            c.send(&tid, "hi").await.unwrap();
        }
        let evs = ev.until_idle(&tid).await;
        assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done, "{level:?}");
        let mut argv = s.argv("codex", i);
        // Round 9, lane cards (THREAD-52) and lane mcp (TOOLS.md): Lumen's tools for a thread, at the one server's
        // address with the run's own token in Codex's environment (never on its command line), waiting as long as the
        // person may take; left out of the table's comparison and checked here.
        let p = argv.iter().position(|a| a.starts_with("mcp_servers.lumen.url=")).expect("Lumen's tools for a thread");
        assert!(argv[p].starts_with("mcp_servers.lumen.url=\"http://127.0.0.1:") && argv[p].ends_with("/mcp\""), "{}", argv[p]);
        assert_eq!(
            (argv[p - 1].as_str(), argv[p + 1].as_str(), argv[p + 2].as_str(), argv[p + 4].as_str()),
            ("-c", "-c", "mcp_servers.lumen.bearer_token_env_var=\"LUMEN_TOOLS_TOKEN\"", "mcp_servers.lumen.tool_timeout_sec=900")
        );
        argv.drain(p - 1..p + 5);
        let mut want = vec![
            "app-server",
            "-c",
            "features.default_mode_request_user_input=true",
            "-c",
            "suppress_unstable_features_warning=true",
        ];
        if *level == Access::Auto {
            want.extend(["-c", "approvals_reviewer=\"auto_review\""]);
        }
        assert_eq!(argv, want, "{level:?}");
        let (sandbox, approval) = match level {
            Access::Plan => ("read-only", "untrusted"),
            Access::AcceptEdits => ("workspace-write", "untrusted"),
            Access::Auto => ("workspace-write", "on-request"),
            _ => ("danger-full-access", "never"),
        };
        let method = if i == 0 { "thread/start" } else { "thread/resume" };
        let start = sent(&s, method).pop().unwrap_or_else(|| panic!("{level:?}: no {method}"));
        assert_eq!(start["params"]["sandbox"], sandbox);
        assert_eq!(start["params"]["approvalPolicy"], approval);
        assert_eq!(start["params"]["model"], "gpt-test");
        assert_eq!(start["params"]["developerInstructions"], lumen_engine::visuals::VISUALS, "what Lumen draws, with no memory");
        assert!(start["params"]["cwd"].as_str().is_some());
        if i > 0 {
            assert_eq!(start["params"]["threadId"], "thr_1");
        }
        let turn = sent(&s, "turn/start").pop().unwrap();
        assert_eq!(turn["params"]["threadId"], "thr_1");
        assert_eq!(turn["params"]["input"][0], json!({"type": "text", "text": "hi"}));
        assert_eq!(turn["params"]["effort"], "high");
        assert!(turn["params"].get("sandbox").is_none() && turn["params"].get("approvalPolicy").is_none());
    }
    let init = sent(&s, "initialize").pop().unwrap();
    assert_eq!(init["jsonrpc"], "2.0");
    assert!(sent(&s, "initialized")[0].get("params").is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_whole_reply_with_an_approval_a_plan_and_usage() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let repo = h.repo("work");
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    let cwd = std::fs::canonicalize(&repo).unwrap().to_string_lossy().into_owned();
    s.script(
        "codex",
        json!({"version": "codex-cli 0.98.0", "runs": [run(vec![
            note("account/rateLimits/updated", json!({"rateLimits": {"primary": {"usedPercent": 40, "windowDurationMins": 300, "resetsAt": 1900000000}, "secondary": {"usedPercent": 12.5, "windowDurationMins": 10080}}})),
            note("turn/plan/updated", json!({"plan": [{"step": "Look", "status": "completed"}, {"step": "Fix", "status": "inProgress"}]})),
            note("item/started", json!({"item": {"id": "r1", "type": "reasoning"}})),
            note("item/reasoning/summaryTextDelta", json!({"itemId": "r1", "delta": "Checking the tests."})),
            note("item/completed", json!({"item": {"id": "r1", "type": "reasoning", "summary": ["Checking the tests."]}})),
            note("item/started", json!({"item": {"id": "m1", "type": "agentMessage"}})),
            note("item/agentMessage/delta", json!({"itemId": "m1", "delta": "Hello "})),
            note("item/agentMessage/delta", json!({"itemId": "m1", "delta": "world."})),
            note("item/completed", json!({"item": {"id": "m1", "type": "agentMessage", "text": "Hello world."}})),
            note("item/started", json!({"item": {"id": "c1", "type": "commandExecution", "command": "/bin/zsh -lc 'npm test'"}})),
            json!({"out": {"id": 41, "method": "item/commandExecution/requestApproval", "params": {"itemId": "c1", "command": "/bin/zsh -lc 'npm test'", "reason": "Run the tests", "threadId": "thr_1", "turnId": "turn_1"}}}),
            json!({"expect": "\"id\":41"}),
            note("item/commandExecution/outputDelta", json!({"itemId": "c1", "delta": "ok 1\nok "})),
            note("item/commandExecution/outputDelta", json!({"itemId": "c1", "delta": "2\n"})),
            note("item/completed", json!({"item": {"id": "c1", "type": "commandExecution", "command": "npm test", "status": "completed", "exitCode": 0, "aggregatedOutput": "ok 1\nok 2"}})),
            note("item/started", json!({"item": {"id": "p1", "type": "fileChange", "changes": [{"path": format!("{cwd}/src/a.py"), "kind": {"type": "update"}, "diff": "@@ -1 +1,2 @@\n-a\n+b\n+c\n"}]}})),
            note("item/completed", json!({"item": {"id": "p1", "type": "fileChange", "status": "completed", "changes": [{"path": format!("{cwd}/src/a.py"), "kind": {"type": "update"}, "diff": "@@ -1 +1,2 @@\n-a\n+b\n+c\n"}]}})),
            note("item/started", json!({"item": {"id": "img1", "type": "imageView", "path": format!("{cwd}/preview.png")}})),
            note("item/completed", json!({"item": {"id": "img1", "type": "imageView", "path": format!("{cwd}/preview.png")}})),
            json!({"out": {"method": "item/started", "params": {"threadId": "thr_child", "item": {"id": "x1", "type": "agentMessage"}}}}),
            json!({"out": {"method": "item/agentMessage/delta", "params": {"threadId": "thr_child", "itemId": "x1", "delta": "a sub-agent"}}}),
            json!({"out": {"id": 77, "method": "item/tool/call", "params": {}}}),
            json!({"expect": "\"id\":77"}),
            note("item/started", json!({"item": {"id": "m2", "type": "agentMessage"}})),
            note("item/completed", json!({"item": {"id": "m2", "type": "agentMessage", "text": "Done."}})),
            completed("completed"),
        ])]}),
    );
    let tid = c.create_thread(codex(Some(&p.id), Access::AcceptEdits, "run the tests")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    assert_eq!(
        (r.tool, r.command.as_deref(), r.reason.as_deref()),
        (RequestTool::Run, Some("npm test"), Some("Run the tests"))
    );
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert_eq!(a.text, "Hello world.\n\nDone.");
    let kinds: Vec<StepKind> = a.steps.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, vec![StepKind::Think, StepKind::Run, StepKind::Edit, StepKind::Read]);
    assert_eq!(a.steps[3].path.as_deref(), Some("preview.png"));
    assert_eq!(a.steps[3].state, StepState::Ok);
    assert_eq!(a.steps[0].detail.as_deref(), Some("Checking the tests."));
    let run = &a.steps[1];
    assert_eq!((run.command.as_deref(), run.exit_code, run.state), (Some("npm test"), Some(0), StepState::Ok));
    assert_eq!(run.output.clone().unwrap(), vec!["ok 1".to_string(), "ok 2".to_string()]);
    // The output streamed before the command ended (in one or two batches).
    assert!(
        evs.iter().any(|e| matches!(e, Event::StepOutput(o) if o.lines.first().map(String::as_str) == Some("ok 1")))
    );
    let edit = &a.steps[2];
    assert_eq!((edit.path.as_deref(), edit.add, edit.del), (Some("src/a.py"), Some(2), Some(1)));
    assert_eq!(
        a.plan.unwrap(),
        vec![
            PlanRow { text: "Look".into(), state: PlanState::Done },
            PlanRow { text: "Fix".into(), state: PlanState::Doing }
        ]
    );
    let replies: Vec<Value> = s.stdin("codex").into_iter().filter(|m| m.get("method").is_none()).collect();
    assert_eq!(replies.iter().find(|m| m["id"] == 41).unwrap()["result"], json!({"decision": "accept"}));
    assert_eq!(replies.iter().find(|m| m["id"] == 77).unwrap()["error"]["code"], -32601);
    let (_c2, snap, _e2) = h.client().await;
    let u = snap.usage.iter().find(|u| u.agent_id == "codex").unwrap();
    assert!(u.readable);
    assert_eq!(
        u.windows,
        vec![
            UsageWindow {
                name: UsageWindowName::FiveHours,
                used_pct: 40.0,
                resets_at: Some(1_900_000_000_000),
                model: None,
                group: None,
                group_models: vec![],
            },
            UsageWindow { name: UsageWindowName::Week, used_pct: 12.5, resets_at: None, model: None, group: None, group_models: vec![] },
        ]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_denial_a_question_and_failures() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let deny = run(vec![
        note(
            "item/started",
            json!({"item": {"id": "p1", "type": "fileChange", "changes": [{"path": "new.txt", "kind": {"type": "add"}, "diff": "+x\n"}]}}),
        ),
        json!({"out": {"id": "req-a", "method": "item/fileChange/requestApproval", "params": {"itemId": "p1", "threadId": "thr_1"}}}),
        json!({"expect": "req-a"}),
        note("item/completed", json!({"item": {"id": "p1", "type": "fileChange", "status": "declined"}})),
        completed("completed"),
    ]);
    let question = run(vec![
        json!({"out": {"id": 42, "method": "item/tool/requestUserInput", "params": {"itemId": "q1", "questions": [{"id": "db", "question": "Which database?", "header": "Database", "options": [{"label": "Postgres", "description": "Relational"}, {"label": "SQLite"}]}]}}}),
        json!({"expect": "\"id\":42"}),
        completed("completed"),
    ]);
    let failed = run(vec![
        note("error", json!({"error": {"message": "You've hit your usage limit."}, "willRetry": false})),
        completed("failed"),
    ]);
    let crashed = json!([{"err": "error: not logged in, run codex login"}, {"exit": 2}]);
    s.script("codex", json!({"version": "codex-cli 0.98.0", "runs": [deny, question, failed, crashed]}));

    // r17-realagents: at Plan the engine refuses an edit itself and at Auto-edit allows one in the project; at Auto
    // Codex asks only past its sandbox, and that reaches her.
    let tid = c.create_thread(codex(None, Access::Auto, "write a file")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!() };
    assert_eq!((r.tool, r.path.as_deref()), (RequestTool::Write, Some("new.txt")));
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Deny), ..Default::default() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().steps[0].state, StepState::Denied);
    let reply = s.stdin("codex").into_iter().find(|m| m["id"] == "req-a").unwrap();
    assert_eq!(reply["result"], json!({"decision": "decline"}));

    c.send(&tid, "ask").await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!() };
    assert_eq!(q.text, "Which database?");
    c.answer(PendingAnswerParams { id: q.id, choice_id: Some(q.choices[0].id.clone()), ..Default::default() })
        .await
        .unwrap();
    ev.until_idle(&tid).await;
    let reply = s.stdin("codex").into_iter().find(|m| m["id"] == 42).unwrap();
    assert_eq!(reply["result"], json!({"answers": {"db": {"answers": ["Postgres"]}}}));

    c.send(&tid, "fail").await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().failure.unwrap().message, "The model refused");

    c.call::<ThreadRetry>(IdParams { id: tid.clone() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let f = last_agent_entry(&evs).unwrap().failure.unwrap();
    assert_eq!((f.message.as_str(), f.exit_code), ("error: not logged in, run codex login", Some(2)));
    let (_c2, snap, _e2) = h.client().await;
    assert_eq!(snap.agents.iter().find(|a| a.id == "codex").unwrap().problem, Some(AgentProblem::NotSignedIn));
}

/// r13 (Sam's 1 and 7): Codex answered and the thread said Working until she stopped it. One cause reasoned out (not
/// seen on a real Codex): a `turn/start` answered with an id that nothing after it carries: `turn/started`,
/// the items and `turn/completed` all carry the turn at work. Its end is this message's end, and a stop interrupts it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_turn_answered_with_another_id_ends_with_the_turn_codex_started() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let handshake_as = |answered: &str| {
        vec![
            json!({"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}}),
            json!({"expect": "\"method\":\"initialized\""}),
            json!({"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}}),
            json!({"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": answered, "status": "inProgress"}}}),
        ]
    };
    let mut ends = handshake_as("sub_S");
    ends.extend([
        note("turn/started", json!({"turn": {"id": "turn_A", "status": "inProgress"}})),
        note("item/agentMessage/delta", json!({"itemId": "m1", "delta": "Hi! What can I help you with?"})),
        note("thread/tokenUsage/updated", json!({"tokenUsage": {"last": {"inputTokens": 20792, "outputTokens": 13}}})),
        note("turn/completed", json!({"turn": {"id": "turn_A", "status": "completed"}})),
        json!({"waitEof": true}),
    ]);
    // Its started turn before the answer: the answer's id does not replace it, and the stop interrupts that one.
    let mut stops = vec![
        json!({"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}}),
        json!({"expect": "\"method\":\"initialized\""}),
        json!({"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}}),
        json!({"expect": "\"method\":\"turn/start\""}),
        note("turn/started", json!({"turn": {"id": "turn_B", "status": "inProgress"}})),
    ];
    stops.extend([
        json!({"out": {"id": 3, "result": {"turn": {"id": "sub_S2"}}}}),
        note("item/agentMessage/delta", json!({"itemId": "m2", "delta": "Looking"})),
        json!({"expect": "turn/interrupt"}),
        json!({"sleep": 30000}),
    ]);
    s.script("codex", json!({"version": "codex-cli 0.146.0", "runs": [Value::Array(ends), Value::Array(stops)]}));
    let tid = c.create_thread(codex(None, Access::FullAccess, "hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let t0 = Instant::now();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "Hi! What can I help you with?"));
    assert!(t0.elapsed() < Duration::from_secs(8), "the turn's end was seen at once ({:?})", t0.elapsed());

    c.send(&tid, "look").await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("Looking"))).await;
    c.stop(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Stopped);
    // The stand-in writes down what it read a moment after the engine has moved on: wait for it, briefly.
    let mut interrupted = sent(&s, "turn/interrupt");
    for _ in 0..40 {
        if !interrupted.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        interrupted = sent(&s, "turn/interrupt");
    }
    assert_eq!(interrupted.first().map(|m| &m["params"]), Some(&json!({"threadId": "thr_1", "turnId": "turn_B"})));
}

/// r13: a turn whose end Codex never says, while Codex says the thread is idle, ends a moment after the idle; a
/// failure said before it is the turn's failure.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_idle_thread_ends_a_turn_whose_end_never_came() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let quiet = |middle: Vec<Value>| {
        let mut steps = handshake();
        steps.extend(middle);
        steps.push(note("thread/status/changed", json!({"status": {"type": "idle"}})));
        steps.push(json!({"sleep": 30000}));
        Value::Array(steps)
    };
    let done = quiet(vec![note("item/agentMessage/delta", json!({"itemId": "m1", "delta": "Hi there."}))]);
    let failed =
        quiet(vec![note("error", json!({"error": {"message": "You've hit your usage limit."}, "willRetry": false}))]);
    s.script("codex", json!({"version": "codex-cli 0.146.0", "runs": [done, failed]}));
    let tid = c.create_thread(codex(None, Access::FullAccess, "hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "Hi there."));
    c.send(&tid, "again").await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().failure.unwrap().message, "You've hit your usage limit.");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_interrupts_and_ends_the_process() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    s.script(
        "codex",
        json!({"version": "codex-cli 0.98.0", "runs": [run(vec![
            note("item/agentMessage/delta", json!({"itemId": "m1", "delta": "Working"})),
            json!({"expect": "turn/interrupt"}),
            json!({"sleep": 30000}),
        ])]}),
    );
    let tid = c.create_thread(codex(None, Access::FullAccess, "long job")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("Working"))).await;
    let pid = s.log("codex").iter().find_map(|e| e["pid"].as_u64()).unwrap();
    c.stop(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Stopped);
    let t0 = Instant::now();
    loop {
        let interrupted = sent(&s, "turn/interrupt");
        if !interrupted.is_empty() && !alive(pid) {
            assert_eq!(interrupted[0]["params"], json!({"threadId": "thr_1", "turnId": "turn_1"}));
            break;
        }
        assert!(t0.elapsed() < Duration::from_secs(6), "not interrupted or still running");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn compaction_clears_on_failure_and_stop_without_a_receipt() {
    let (s, h) = setup().await;
    let (c, _, mut ev) = h.client_for("codex").await;
    let item = json!({"type":"contextCompaction","id":"ctx"});
    let one = run(vec![
        note("item/started", json!({"item":item})),
        note("item/completed", json!({"item":{"type":"contextCompaction","id":"ctx","status":"failed"}})),
        note("item/started", json!({"item":{"type":"contextCompaction","id":"retry"}})),
        json!({"sleep":30000}),
    ]);
    s.script("codex", json!({"version":"codex-cli 0.98.0","runs":[one]}));
    let tid = c.create_thread(codex(None, Access::Plan, "go")).await.unwrap();
    for active in [true, false, true] {
        ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.compacting == active)).await;
    }
    c.stop(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    let detail = c.open_thread(&tid).await.unwrap();
    assert!(!detail.shell.compacting);
    assert!(!detail.entries.iter().any(|e| matches!(e, Entry::Notice(n) if n.notice == Notice::Context)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_retry_is_visible_until_progress_and_diagnostics_keep_no_provider_text() {
    let (s, h) = setup().await;
    let (c, _, mut ev) = h.client_for("codex").await;
    let retry = note("error", json!({"willRetry":true,"error":{"message":"PRIVATE_PROVIDER_DETAIL"}}));
    let one = run(vec![
        retry.clone(), retry,
        note("item/agentMessage/delta", json!({"itemId":"m1","delta":"back"})),
        completed("completed"),
    ]);
    s.script("codex", json!({"version":"codex-cli 0.98.0","runs":[one]}));
    let tid = c.create_thread(codex(None, Access::Plan, "PRIVATE_PROMPT")).await.unwrap();
    let events = ev.until_idle(&tid).await;
    let states = shells(&events, &tid);
    assert!(states.iter().any(|s| s.agent_wait.is_some()));
    assert!(states.last().unwrap().agent_wait.is_none());
    assert!(!format!("{states:?}").contains("PRIVATE_PROVIDER_DETAIL"));
    assert_eq!(sent(&s, "turn/start").len(), 1);
    let r = c.call::<HealthReportGet>(HealthReportParams { log:false, paths:false, names:false }).await.unwrap();
    assert!(r.text.contains("Codex reported a retry"));
    assert!(!r.text.contains("PRIVATE_PROVIDER_DETAIL") && !r.text.contains("PRIVATE_PROMPT"));
    assert_eq!(std::fs::read_to_string(h.home().join("health.json")).unwrap().matches("CodexRetry").count(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
#[ignore = "waits through the real 90 second silence threshold"]
async fn long_silence_is_diagnosed_and_the_original_turn_can_still_finish() {
    let (s, h) = setup().await;
    let (c, _, mut ev) = h.client_for("codex").await;
    let one = run(vec![
        json!({"sleep": 98000}),
        note("item/agentMessage/delta", json!({"itemId":"m1","delta":"resumed"})),
        completed("completed"),
    ]);
    s.script("codex", json!({"version":"codex-cli 0.98.0","runs":[one]}));
    let id = c.create_thread(codex(None, Access::Plan, "slow test")).await.unwrap();
    c.open_thread(&id).await.unwrap();
    tokio::time::sleep(Duration::from_secs(93)).await;
    let run = c.call::<HealthCheckRun>(Empty {}).await.unwrap();
    let progress = run.checks.iter().find(|ch| ch.id == "progress").unwrap();
    assert_eq!(progress.level, HealthLevel::Warn, "{progress:?}");
    assert!(progress.words.contains("No first agent output"), "{progress:?}");
    ev.until_idle(&id).await;
    assert!(whole_reply_in(&c.open_thread(&id).await.unwrap().entries).unwrap().text.contains("resumed"));
    assert_eq!(sent(&s, "turn/start").len(), 1);
    let run = c.call::<HealthCheckRun>(Empty {}).await.unwrap();
    assert_eq!(run.checks.iter().find(|ch| ch.id == "progress").unwrap().level, HealthLevel::Ok);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_prediction_is_optional_ephemeral_and_never_holds_the_reply() {
    let (s, h) = setup().await;
    let (c, _, mut ev) = h.client_for("codex").await;
    let delta = note("item/agentMessage/delta", json!({"itemId":"msg","delta":"Build finished."}));
    let first = run(vec![delta.clone(), completed("completed")]);
    let second = run(vec![
        delta, completed("completed"), json!({"sleep": 900}),
        json!({"expect":"thread/sample","reply":{"sourceTurnId":"turn_1","text":"Check Windows too?"}}),
    ]);
    s.script("codex", json!({"runs":[first,second]}));
    let tid = c.create_thread(codex(None, Access::Plan, "build it")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    assert!(sent(&s, "thread/sample").is_empty());
    c.call_value("thread.send", json!({"id":tid,"text":"and again","promptSuggestion":true})).await.unwrap();
    let seen = ev.until_run_ends(&tid).await;
    assert!(!seen.iter().any(|e| matches!(e, Event::PromptSuggestion(_))));
    let result = ev.until(|e| matches!(e, Event::PromptSuggestion(_))).await;
    let Some(Event::PromptSuggestion(suggestion)) = result.last() else { unreachable!() };
    let detail = c.open_thread(&tid).await.unwrap();
    assert_eq!(suggestion.text,"Check Windows too?");
    assert!(matches!(detail.entries.last(), Some(Entry::Agent(a)) if a.id == suggestion.entry_id && a.text == "Build finished."));
    assert!(!serde_json::to_string(&detail).unwrap().contains("Check Windows too?"));
    let sample = sent(&s, "thread/sample");
    assert_eq!(sample.len(),1);
    assert_eq!(sample[0]["params"]["threadId"],"thr_1");
    assert_eq!(sample[0]["params"]["expectedTurnId"],"turn_1");
    assert_eq!(sample[0]["params"]["effort"], "low");
    assert_eq!(sample[0]["params"]["disableMcp"], true);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daybreak_is_checked_on_the_running_account_and_selected_per_turn() {
    let (s, h) = setup().await;
    let (c, _, mut ev) = h.client_for("codex").await;
    let turn = |program: &str| {
        let mut steps = handshake();
        steps.insert(2, json!({"expect":"model/list", "reply":{"data":[],"nextCursor":"page-two"}}));
        steps.insert(3, json!({"expect":"page-two", "reply":{"data":[{"id":"gpt-test",
            "availableAccessPrograms":{"cyber":[program],"daybreakAvailability":"available"}}]}}));
        steps[4]["reply"]["model"] = json!("gpt-test");
        steps[4]["reply"]["thread"]["daybreakEnabled"] = json!(true);
        steps.push(note("item/agentMessage/delta", json!({"itemId":"m1","delta":"ok"})));
        steps.push(completed("completed"));
        steps.push(json!({"waitEof":true}));
        steps
    };
    let mut normal = run(vec![completed("completed")]);
    normal[2]["reply"]["thread"]["daybreakEnabled"] = json!(true);
    normal.as_array_mut().unwrap().insert(3, json!({"expect":"thread/metadata/update","reply":{}}));
    let mut denied = handshake();
    denied.truncate(2);
    denied.push(json!({"expect":"model/list","reply":{"data":[{"id":"gpt-test","availableAccessPrograms":{
        "cyber":["daybreakBlue"],"daybreakAvailability":"available"}}]}}));
    denied.push(json!({"waitEof":true}));
    s.script("codex", json!({"version":"codex-cli 0.177.4","runs":[turn("daybreakBlue"),turn("daybreakRed"),normal,denied]}));
    let mut p = codex(None, Access::Plan, "hi");
    p.model = Some("daybreakBlue:gpt-test".into());
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    for (i, (id, mode)) in [
        ("daybreakBlue:gpt-test","daybreakBlue"), ("daybreakRed:gpt-test","daybreakRed"),
        ("gpt-test","standard"), ("daybreakRed:gpt-test","denied"),
    ].into_iter().enumerate() {
        if i > 0 {
            c.call::<ThreadUpdate>(ThreadUpdateParams { id:tid.clone(),model:Some(id.into()),..Default::default() }).await.unwrap();
            c.send(&tid,"hi").await.unwrap();
        }
        let events = ev.until_run_ends(&tid).await;
        let entry = last_agent_entry(&events).unwrap();
        if mode == "denied" {
            assert_eq!(entry.state,AgentEntryState::Failed);
            assert_eq!(sent(&s,"turn/start").len(),3);
            assert_eq!(sent(&s,"thread/metadata/update")[0]["params"]["daybreakEnabled"],false);
        } else {
            assert_eq!(entry.state,AgentEntryState::Done, "{:?}",entry.failure);
            assert_eq!(entry.model.as_deref(),Some(id));
            assert_eq!(sent(&s,"turn/start")[i]["params"]["cyberAccessProgram"],mode);
            assert_eq!(sent(&s,"initialize")[i]["params"]["capabilities"]["experimentalApi"],true);
            let opened=sent(&s,if i==0 {"thread/start"} else {"thread/resume"}).pop().unwrap();
            assert_eq!(opened["params"]["model"],"gpt-test");
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn immediate_follow_up_cancels_prediction_and_waits_for_the_writer() {
    let (s, h) = setup().await;
    let (c, _, mut ev) = h.client_for("codex").await;
    let delta = note("item/agentMessage/delta", json!({"itemId":"msg","delta":"Ready."}));
    let first = run(vec![
        delta.clone(), completed("completed"), json!({"expect":"thread/sample"}),
        // No sample reply. Release the session a little after stdin closes.
        json!({"waitEof":true}), json!({"sleep":350}), json!({"mark":"released"}),
    ]);
    let second = run(vec![delta, completed("completed")]);
    s.script("codex", json!({"runs":[first, second]}));
    let mut input = serde_json::to_value(codex(None, Access::Plan, "start")).unwrap();
    input["promptSuggestion"] = json!(true);
    let reply = c.call_value("thread.create", input).await.unwrap();
    let tid = reply["threadId"].as_str().unwrap();
    c.open_thread(tid).await.unwrap();
    ev.until_run_ends(tid).await;
    c.send(tid, "continue").await.unwrap();
    let events = tokio::time::timeout(Duration::from_secs(6), ev.until_run_ends(tid)).await.unwrap();
    assert_eq!(last_agent_entry(&events).unwrap().state, AgentEntryState::Done);
    let log = s.log("codex");
    let released = log.iter().position(|e| e["mark"] == "released").unwrap();
    assert!(released < log.iter().position(|e| e["start"] == 1).unwrap());
    assert_eq!(sent(&s, "thread/sample").len(), 1);
    assert_eq!(sent(&s, "thread/resume").len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_transient_writer_conflict_retries_only_resume_and_never_resends_input() {
    let (s, h) = setup().await;
    let (c, _, mut ev) = h.client_for("codex").await;
    let first = run(vec![completed("completed")]);
    let mut retry = handshake();
    for id in [2, 3] {
        retry.insert((id - 1) * 2, json!({"expect":"thread/resume"}));
        retry.insert((id - 1) * 2 + 1, json!({"out":{"id":id,"error":{"message":"thread-store conflict: thread thr_1 already has an active writer"}}}));
    }
    retry.extend([completed("completed"), json!({"waitEof":true})]);
    s.script("codex", json!({"runs":[first, retry]}));
    let tid = c.create_thread(codex(None, Access::Plan, "first")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    c.send(&tid, "once").await.unwrap();
    let events = ev.until_run_ends(&tid).await;
    assert_eq!(last_agent_entry(&events).unwrap().state, AgentEntryState::Done);
    assert_eq!(sent(&s, "thread/resume").len(), 3);
    assert_eq!(sent(&s, "thread/start").len(), 1);
    assert_eq!(sent(&s, "turn/start").len(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn helper_news_resumes_codex_without_competing_with_prediction() {
    let (s, h) = setup().await;
    let (c, _, mut ev) = h.client_for("codex").await;
    let turn = run(vec![
        note("item/agentMessage/delta", json!({"itemId":"msg","delta":"Ready."})),
        completed("completed"),
    ]);
    s.script("codex", json!({"runs":[turn, turn]}));
    let mut p = codex(None, Access::FullAccess, "say hi with @Thorough");
    p.mentions = Some(vec![Mention::model("fake", "thorough", "Thorough")]);
    let mut input = serde_json::to_value(p).unwrap();
    input["promptSuggestion"] = json!(true);
    let reply = c.call_value("thread.create", input).await.unwrap();
    let tid = reply["threadId"].as_str().unwrap();
    c.open_thread(tid).await.unwrap();
    ev.until_run_ends(tid).await;
    ev.until_run_ends(tid).await;
    let detail = c.open_thread(tid).await.unwrap();
    assert!(detail.entries.iter().any(|e| matches!(e, Entry::Notice(n) if n.notice == Notice::HelpersTold)));
    assert!(matches!(detail.entries.last(), Some(Entry::Agent(a)) if a.state == AgentEntryState::Done));
    assert!(sent(&s, "thread/sample").is_empty());
    assert_eq!(sent(&s, "thread/resume").len(), 1);
    assert_eq!(sent(&s, "turn/start").len(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_then_send_waits_for_shutdown_before_resuming() {
    let (s, h) = setup().await;
    let (c, _, mut ev) = h.client_for("codex").await;
    let first = run(vec![
        note("item/agentMessage/delta", json!({"itemId":"msg","delta":"Working"})),
        json!({"expect":"turn/interrupt"}), json!({"sleep":400}), json!({"mark":"released"}),
    ]);
    s.script("codex", json!({"runs":[first, run(vec![completed("completed")])]}));
    let tid = c.create_thread(codex(None, Access::Plan, "first")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("Working"))).await;
    c.stop(&tid).await.unwrap();
    c.send(&tid, "next").await.unwrap();
    assert_eq!(last_agent_entry(&ev.until_run_ends(&tid).await).unwrap().state, AgentEntryState::Done);
    let log = s.log("codex");
    let released = log.iter().position(|e| e["mark"] == "released").unwrap();
    assert!(released < log.iter().position(|e| e["start"] == 1).unwrap());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn codex_helper_followup_is_last() {
    let (s, h) = setup().await;
    let turn = run(vec![note("item/agentMessage/delta", json!({"itemId":"m1","delta":"ok"})), completed("completed")]);
    s.script("codex", json!({"version":"codex-cli 0.98.0","runs":[turn, turn]}));
    assert_helper_followup(&h, "codex").await;
}
