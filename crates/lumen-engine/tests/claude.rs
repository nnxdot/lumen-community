//! The Claude Code driver against a stand-in that replays Claude Code's stream-json output and
//! logs what it was started with and sent. No real Claude Code is ever started.

mod common;

use std::time::{Duration, Instant};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const S: &str = "sess-123";

fn init() -> Value {
    json!({"out": {"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":["Bash"]}})
}
fn delta(t: &str) -> Value {
    json!({"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}}}})
}
fn text_start() -> Value {
    json!({"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}})
}
fn assistant(content: Value) -> Value {
    json!({"out": {"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","model":"claude-opus-5-5","content":content}}})
}
fn tool_result(id: &str, content: &str, error: bool) -> Value {
    json!({"out": {"type":"user","session_id":S,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":content,"is_error":error}]}}})
}
fn result_ok() -> Value {
    json!({"out": {"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done","total_cost_usd":0.25}})
}
fn wait_init() -> Value {
    json!({"expect": "\"subtype\":\"initialize\""})
}
fn wait_user() -> Value {
    json!({"expect": "\"type\":\"user\""})
}

async fn setup() -> (StandIn, Harness) {
    let tmp = TempDir::new("claude");
    let standin = StandIn::new(tmp.path(), &["claude"]);
    standin.script("claude", json!({"version": "2.1.40 (Claude Code)", "runs": []}));
    let h = Harness::with_agents(&standin, tmp).await;
    (standin, h)
}

fn claude(project: Option<&str>, access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(project, access, text);
    p.agent_id = "claude".into();
    p
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn it_is_found_with_its_version() {
    let (_s, h) = setup().await;
    let (_c, snap, _e) = h.client_for("claude").await;
    let a = snap.agents.iter().find(|a| a.id == "claude").unwrap();
    assert!(a.installed);
    assert_eq!(a.version.as_deref(), Some("2.1.40"));
    assert_eq!(a.problem, None);
    assert_eq!(
        a.access,
        AccessTable {
            plan: AccessKind::Asks,
            accept_edits: AccessKind::Asks,
            auto: AccessKind::Reviewed,
            full_access: AccessKind::Unasked
        }
    );
    assert!(!snap.agents.iter().find(|a| a.id == "codex").unwrap().installed);
}

/// Lumen's access table: only `--permission-mode` changes with the level, and below Full access
/// the settings deny Claude Code's Read and Edit the engine's secret files.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_access_level_starts_it_as_the_table_says() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let run = json!([init(), wait_init(), wait_user(), text_start(), delta("ok"), result_ok(), {"waitEof": true}]);
    s.script("claude", json!({"version": "2.1.40", "runs": [run, run, run, run]}));
    let mut lines = Vec::new();
    let tid = c.create_thread(claude(None, Access::Plan, "hi")).await.unwrap();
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
        let argv = s.argv("claude", i);
        let mode = argv
            .iter()
            .position(|a| a == "--permission-mode")
            .map(|p| argv[p + 1].clone())
            .unwrap_or_else(|| panic!("{i}: {:?}", s.log("claude")));
        let want = match level {
            Access::Plan => "plan",
            Access::AcceptEdits => "acceptEdits",
            Access::Auto => "auto",
            _ => "bypassPermissions",
        };
        assert_eq!(mode, want);
        let set = argv.iter().position(|a| a == "--settings").map(|p| argv[p + 1].clone()).unwrap();
        let settings: Value = serde_json::from_str(&std::fs::read_to_string(&set).unwrap()).unwrap();
        assert_eq!(settings["includeCoAuthoredBy"], false);
        assert_eq!(settings["attribution"]["commit"], "");
        let deny = settings["permissions"]["deny"].as_array().cloned().unwrap_or_default();
        if *level == Access::FullAccess || cfg!(windows) {
            assert!(deny.is_empty(), "{level:?}: {settings}");
        } else {
            assert!(
                deny.iter()
                    .any(|r| r.as_str().unwrap().starts_with("Read(//")
                        && r.as_str().unwrap().ends_with("/engine.json)")),
                "{settings}"
            );
        }
        // Everything but the level's own arguments is the same at every level.
        let mut rest = argv.clone();
        let p = rest.iter().position(|a| a == "--permission-mode").unwrap();
        rest.drain(p..p + 2);
        if let Some(p) = rest.iter().position(|a| a == "--resume") {
            rest.drain(p..p + 2);
        }
        // Round 9, lanes cards (THREAD-52) and mcp (TOOLS.md): Lumen's tools for a thread, at an address of each run's
        // own, in a file of Lumen's own removed when the run ends (the token is never on the command line), beside the
        // person's own MCP servers (never --strict-mcp-config), every Lumen tool allowed unasked (the engine judges).
        let p = rest.iter().position(|a| a == "--mcp-config").expect("Lumen's tools for a thread");
        let file = std::path::PathBuf::from(&rest[p + 1]);
        assert!(file.starts_with(h.home().join("runs")) && rest[p + 1].ends_with("-claude-mcp.json"), "{}", rest[p + 1]);
        assert!(!file.exists(), "the file goes with the run");
        assert_eq!(rest[p + 2..p + 4], ["--allowedTools".to_string(), "mcp__lumen".to_string()]);
        assert!(!rest.contains(&"--strict-mcp-config".to_string()));
        assert!(!rest.iter().any(|a| a.contains("/mcp/")), "no token on the command line");
        rest.drain(p..p + 4);
        lines.push(rest);
        assert!(argv.windows(2).any(|w| w[0] == "--permission-prompt-tool" && w[1] == "stdio"));
        assert!(argv.contains(&"stream-json".to_string()) && argv.contains(&"-p".to_string()));
    }
    assert!(lines.windows(2).all(|w| w[0] == w[1]), "{lines:?}");
    // Initialize comes first, then the message; the input is closed after the result.
    let log = s.log("claude");
    let first: Vec<&Value> = log.iter().take_while(|e| e.get("start").is_none_or(|n| n == 0)).collect();
    let stdin: Vec<Value> =
        first.iter().filter_map(|e| e["stdin"].as_str()).map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(stdin[0]["request"]["subtype"], "initialize");
    assert_eq!(stdin[1]["type"], "user");
    assert_eq!(stdin[1]["message"]["content"][0]["text"], "hi");
    assert_eq!(stdin[1]["session_id"], "");
    assert!(first.iter().any(|e| e["eof"] == true));
    let start = log.iter().find(|e| e["start"] == 0).unwrap();
    assert!(start["env"]["LUMEN_NEXT_THREAD"].as_str().is_some());
    // The second run continues the session.
    let argv = s.argv("claude", 1);
    assert!(argv.windows(2).any(|w| w[0] == "--resume" && w[1] == S), "{argv:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_whole_reply_with_a_request_a_plan_and_usage() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let repo = h.repo("work");
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    // The folder as the engine hands it to an agent (on Windows without canonicalize's `\\?\`).
    let cwd = lumen_engine::proc::display_path(&std::fs::canonicalize(&repo).unwrap());
    let run = json!([
        init(), wait_init(), wait_user(),
        {"out": {"type":"rate_limit_event","rate_limit_info":{"status":"allowed","rateLimitType":"five_hour","utilization":0.25,"resetsAt":1900000000}}},
        text_start(), delta("Hello "), delta("world."),
        assistant(json!([{"type":"text","text":"Hello world."}])),
        {"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":1,"content_block":{"type":"thinking","thinking":""}}}},
        {"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":1,"delta":{"type":"thinking_delta","thinking":"Let me look."}}}},
        assistant(json!([{"type":"thinking","thinking":"Let me look."}])),
        assistant(json!([{"type":"tool_use","id":"toolu_todo","name":"TodoWrite","input":{"todos":[{"content":"Clean","status":"in_progress","activeForm":"Cleaning"},{"content":"Build","status":"pending","activeForm":"Building"}]}}])),
        assistant(json!([{"type":"tool_use","id":"toolu_read","name":"Read","input":{"file_path": format!("{cwd}/README.md")}}])),
        tool_result("toolu_read", "# A project", false),
        assistant(json!([{"type":"tool_use","id":"toolu_rm","name":"Bash","input":{"command":"rm -rf build","description":"Clean up"}}])),
        {"out": {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"Bash","tool_use_id":"toolu_rm","input":{"command":"rm -rf build","description":"Clean up"}}}},
        {"expect": "\"request_id\":\"perm-1\""},
        tool_result("toolu_rm", "removed\nall of it", false),
        {"out": {"type":"assistant","session_id":S,"parent_tool_use_id":"toolu_task","message":{"role":"assistant","content":[{"type":"text","text":"inside a sub-agent"}]}}},
        assistant(json!([{"type":"tool_use","id":"toolu_edit","name":"Edit","input":{"file_path": format!("{cwd}/README.md"),"old_string":"Hello.","new_string":"Hello.\nMore."}}])),
        tool_result("toolu_edit", "ok", false),
        text_start(), delta("Done."),
        result_ok(), {"waitEof": true}
    ]);
    s.script("claude", json!({"version": "2.1.40", "runs": [run]}));
    let tid = c.create_thread(claude(Some(&p.id), Access::AcceptEdits, "clean the build")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    assert_eq!(
        (r.tool, r.command.as_deref(), r.reason.as_deref()),
        (RequestTool::Run, Some("rm -rf build"), Some("Clean up"))
    );
    assert_eq!(r.cwd.as_deref(), Some(cwd.as_str()));
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert_eq!(a.text, "Hello world.\n\nDone.");
    assert_eq!(a.model.as_deref(), Some("claude-opus-5-5"));
    let kinds: Vec<StepKind> = a.steps.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, vec![StepKind::Think, StepKind::Read, StepKind::Run, StepKind::Edit]);
    assert_eq!(a.steps[0].detail.as_deref(), Some("Let me look."));
    assert_eq!(a.steps[1].path.as_deref(), Some("README.md"));
    let run = &a.steps[2];
    assert_eq!(
        (run.state, run.output.clone().unwrap()),
        (StepState::Ok, vec!["removed".to_string(), "all of it".to_string()])
    );
    // HELPERS.md (THREAD-02): an edit counts the lines its own change adds and removes, as its diff shows them.
    assert_eq!((a.steps[3].add, a.steps[3].del), (Some(1), Some(0)));
    let diff = a.steps[3].diff.clone().unwrap();
    assert_eq!(diff.iter().map(|l| (l.kind, l.text.as_str())).collect::<Vec<_>>(), vec![(DiffKind::Context, "Hello."), (DiffKind::Add, "More.")]);
    assert!(!a.text.contains("sub-agent"));
    let plan = a.plan.unwrap();
    assert_eq!(
        plan,
        vec![
            PlanRow { text: "Clean".into(), state: PlanState::Doing },
            PlanRow { text: "Build".into(), state: PlanState::Todo }
        ]
    );
    let (_c2, snap, _e2) = h.client().await;
    let cu = snap.usage.iter().find(|u| u.agent_id == "claude").unwrap();
    assert!(cu.readable);
    assert!(cu.read_at.is_some(), "the time the figures were read");
    assert_eq!(
        cu.windows,
        vec![UsageWindow {
            name: UsageWindowName::FiveHours,
            used_pct: 25.0,
            resets_at: Some(1_900_000_000_000),
            model: None,
            group: None,
            group_models: vec![],
        }]
    );
    // What it was sent: the allow carries the input as it was.
    let sent = s.stdin("claude");
    let allow = sent.iter().find(|m| m["type"] == "control_response").unwrap();
    assert_eq!(allow["response"]["request_id"], "perm-1");
    assert_eq!(allow["response"]["response"]["behavior"], "allow");
    assert_eq!(allow["response"]["response"]["updatedInput"]["command"], "rm -rf build");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_denial_and_a_question() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let deny_run = json!([
        init(), wait_init(), wait_user(),
        assistant(json!([{"type":"tool_use","id":"toolu_w","name":"Write","input":{"file_path":"/tmp/x.txt","content":"a\nb\n"}}])),
        {"out": {"type":"control_request","request_id":"perm-9","request":{"subtype":"can_use_tool","tool_name":"Write","input":{"file_path":"/tmp/x.txt","content":"a\nb\n"}}}},
        {"expect": "perm-9"},
        tool_result("toolu_w", "The user denied this.", true),
        result_ok(), {"waitEof": true}
    ]);
    let ask_run = json!([
        init(), wait_init(), wait_user(),
        {"out": {"type":"control_request","request_id":"ask-1","request":{"subtype":"can_use_tool","tool_name":"AskUserQuestion","input":{"questions":[{"question":"Which runner?","header":"Runner","options":[{"label":"Vitest","description":"Already here"},{"label":"Jest"}],"multiSelect":false}]}}}},
        {"expect": "ask-1"},
        text_start(), delta("Using it."), result_ok(), {"waitEof": true}
    ]);
    s.script("claude", json!({"version": "2.1.40", "runs": [deny_run, ask_run]}));
    let tid = c.create_thread(claude(None, Access::Plan, "write it")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!() };
    assert_eq!((r.tool, r.path.as_deref()), (RequestTool::Write, Some("/tmp/x.txt")));
    c.answer(PendingAnswerParams {
        id: r.id,
        decision: Some(Decision::Deny),
        note: Some("not there".into()),
        ..Default::default()
    })
    .await
    .unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.steps[0].state, StepState::Failed);
    let deny = s.stdin("claude").into_iter().find(|m| m["type"] == "control_response").unwrap();
    assert_eq!(deny["response"]["response"]["behavior"], "deny");
    assert_eq!(deny["response"]["response"]["message"], "The user denied this. They said: not there");

    c.send(&tid, "ask me").await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("a question") };
    assert_eq!(q.text, "Which runner?");
    assert_eq!(q.choices.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), vec!["Vitest", "Jest"]);
    assert_eq!(q.choices[0].detail.as_deref(), Some("Already here"));
    c.answer(PendingAnswerParams { id: q.id, choice_id: Some(q.choices[0].id.clone()), ..Default::default() })
        .await
        .unwrap();
    ev.until_idle(&tid).await;
    let allow = s.stdin("claude").into_iter().rfind(|m| m["type"] == "control_response").unwrap();
    assert_eq!(allow["response"]["request_id"], "ask-1");
    assert_eq!(allow["response"]["response"]["behavior"], "allow");
    assert_eq!(allow["response"]["response"]["updatedInput"]["answers"]["Which runner?"], "Vitest");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failures() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let signed_out = json!([{"err": "Invalid API key · Please run /login"}, {"exit": 1}]);
    let error_result = json!([init(), wait_init(), wait_user(),
        {"out": {"type":"result","subtype":"error_during_execution","is_error":true,"session_id":S,"result":"API Error: 500 overloaded"}},
        {"waitEof": true}]);
    s.script("claude", json!({"version": "2.1.40", "runs": [signed_out, error_result]}));
    let tid = c.create_thread(claude(None, Access::Auto, "hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Failed);
    let f = a.failure.unwrap();
    assert_eq!(f.message, "Invalid API key · Please run /login");
    assert_eq!(f.exit_code, Some(1));
    let (_c2, snap, _e2) = h.client().await;
    assert_eq!(snap.agents.iter().find(|a| a.id == "claude").unwrap().problem, Some(AgentProblem::NotSignedIn));

    c.call::<ThreadRetry>(IdParams { id: tid.clone() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.failure.unwrap().message, "API Error: 500 overloaded");
    let sh = *shells(&evs, &tid).last().unwrap();
    assert_eq!((sh.run, sh.attention.kind), (RunState::Failed, AttentionKind::Failure));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_ends_the_process() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    s.script(
        "claude",
        json!({"version": "2.1.40", "runs": [[init(), wait_init(), wait_user(), {"spawn": 30000}, text_start(), delta("Working"), {"sleep": 30000}]]}),
    );
    let tid = c.create_thread(claude(None, Access::FullAccess, "a long job")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("Working"))).await;
    let pid = s.log("claude").iter().find_map(|e| e["pid"].as_u64()).unwrap();
    let left = s.spawned("claude");
    assert_eq!(left.len(), 1);
    assert!(alive(left[0]));
    let t0 = Instant::now();
    c.stop(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Stopped);
    assert!(t0.elapsed() < Duration::from_secs(1));
    // The agent and what it started.
    until_gone(&[pid, left[0]]).await;
}

/// What an agent started and left running when it ended by itself (a dev server) goes on after its turn, on a PC as
/// on a Mac: the run's Job Object is released, not closed with them in it. A stop still ends them
/// (`stop_ends_the_process`). Before, on Windows, every turn's end took the dev server with it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_an_agent_left_running_outlives_a_turn_it_ended_itself() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    s.script(
        "claude",
        json!({"version": "2.1.40", "runs": [[init(), wait_init(), wait_user(), {"spawn": 30000}, text_start(), delta("Done."), result_ok(), {"exit": 0}]]}),
    );
    let tid = c.create_thread(claude(None, Access::FullAccess, "start a server")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    let left = s.spawned("claude");
    assert_eq!(left.len(), 1);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(alive(left[0]), "the dev server it left goes on");
    kill_pid(left[0]);
}

/// Ends a process a test left (the stand-in's sleeper), on any system.
fn kill_pid(pid: u64) {
    #[cfg(unix)]
    let _ = std::process::Command::new("kill").arg(pid.to_string()).status();
    #[cfg(windows)]
    let _ = std::process::Command::new("taskkill").args(["/F", "/PID", &pid.to_string()]).status();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn compaction_belongs_to_the_live_reply() {
    let (s, h) = setup().await;
    let (c, _, mut ev) = h.client_for("claude").await;
    let run = json!([
        init(), wait_init(), wait_user(), text_start(), delta("📝"),
        {"out":{"type":"system","subtype":"status","status":"compacting","parent_tool_use_id":"kid"}},
        {"out":{"type":"system","subtype":"status","status":"compacting"}},
        {"sleep":400},
        {"out":{"type":"system","subtype":"compact_boundary","compact_metadata":{"pre_tokens":11000}}},
        {"out":{"type":"system","subtype":"status","status":null}},
        delta("after"), result_ok(), {"waitEof":true}
    ]);
    s.script("claude", json!({"version":"2.1.40","runs":[run]}));
    let tid = c.create_thread(claude(None, Access::Plan, "go")).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.compacting)).await;
    assert!(c.open_thread(&tid).await.unwrap().shell.compacting);
    ev.until_idle(&tid).await;
    let d = c.open_thread(&tid).await.unwrap();
    assert!(!d.shell.compacting);
    let reply = d.entries.iter().find_map(|e| if let Entry::Agent(a) = e { Some(a) } else { None }).unwrap();
    let receipt = d.entries.iter().find_map(|e| match e {
        Entry::Notice(n) if n.notice == Notice::Context => Some(n),
        _ => None,
    }).unwrap();
    assert_eq!(receipt.related_entry.as_ref(), Some(&reply.id));
    assert_eq!(receipt.context_at, Some([2, 0]));
    assert_eq!(reply.text, "📝after");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_prediction_reads_the_post_result_frame_only_on_opt_in() {
    let (s,h) = setup().await;
    let (c,_,mut ev) = h.client_for("claude").await;
    let steps = vec![
        wait_init(),wait_user(),init(),text_start(),delta("It works."),result_ok(),
        json!({"waitEof":true}), json!({"sleep":150}),
        json!({"out":{"type":"prompt_suggestion","suggestion":"Show me on mobile","session_id":S}}),
    ];
    s.script("claude", json!({"probes":{"--help":[{"out":"--prompt-suggestions [value]"}]},"runs":[steps,steps]}));
    let mut input = serde_json::to_value(claude(None,Access::Plan,"test it")).unwrap();
    input["promptSuggestion"] = json!(true);
    let reply = c.call_value("thread.create",input).await.unwrap();
    let tid = reply["threadId"].as_str().unwrap();
    c.open_thread(tid).await.unwrap();
    let events = ev.until_run_ends(tid).await;
    assert!(events.iter().any(|e| matches!(e,Event::PromptSuggestion(p) if p.text=="Show me on mobile")));
    assert!(s.argv("claude",0).contains(&"--prompt-suggestions".into()));
    c.call::<ThreadSend>(ThreadSendParams::new(tid,"more")).await.unwrap();
    let events = ev.until_run_ends(tid).await;
    assert!(!events.iter().any(|e| matches!(e,Event::PromptSuggestion(_))));
    assert!(!s.argv("claude",1).contains(&"--prompt-suggestions".into()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_follow_up_waits_for_claude_to_finish_saving_the_session() {
    let (s, h) = setup().await;
    let (c, _, mut ev) = h.client_for("claude").await;
    let first = vec![
        wait_init(), wait_user(), init(), result_ok(), json!({"waitEof":true}),
        json!({"sleep":5800}), json!({"mark":"released"}),
    ];
    let second = vec![wait_init(), wait_user(), init(), result_ok(), json!({"waitEof":true})];
    s.script("claude", json!({"runs":[first, second]}));
    let tid = c.create_thread(claude(None, Access::Plan, "start")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    c.send(&tid, "continue").await.unwrap();
    assert_eq!(last_agent_entry(&ev.until_run_ends(&tid).await).unwrap().state, AgentEntryState::Done);
    let log = s.log("claude");
    let released = log.iter().position(|e| e["mark"] == "released").unwrap();
    assert!(released < log.iter().position(|e| e["start"] == 1).unwrap());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_helper_followup_is_last() {
    let (s, h) = setup().await;
    let turn = json!([init(), wait_init(), wait_user(), text_start(), delta("ok"), result_ok(), {"waitEof": true}]);
    s.script("claude", json!({"version":"2.1.40","runs":[turn, turn]}));
    assert_helper_followup(&h, "claude").await;
}
