//! r17-rerunfix: the re-run's two faults on 4f468549 (`realrun/r17:Next/docs/realrun/r17/4f468549/`), against
//! stand-ins built from the real events. No real agent is ever started.
//!
//! 1. `side-op-r3b.jsonl`: a Codex second opinion at Plan asked to run `"…pwsh.exe" -Command 'git status …'`, was
//!    denied, answered, and its watcher (which had opened only the side thread) never heard it end.
//! 2. `claude-r3.jsonl`: Claude Code's PowerShell step came back `ok` with its output and no `exitCode`.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn note(method: &str, params: Value) -> Value {
    let mut p = params;
    p["threadId"] = json!("thr_1");
    p["turnId"] = json!("turn_1");
    json!({"out": {"method": method, "params": p}})
}
fn codex_run(mut middle: Vec<Value>) -> Value {
    let mut steps = vec![
        json!({"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}}),
        json!({"expect": "\"method\":\"initialized\""}),
        json!({"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}}),
        json!({"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}}),
    ];
    steps.append(&mut middle);
    steps.push(note("turn/completed", json!({"turn": {"id": "turn_1", "status": "completed"}})));
    steps.push(json!({"waitEof": true}));
    Value::Array(steps)
}
fn says(id: &str, t: &str) -> Vec<Value> {
    vec![
        note("item/started", json!({"item": {"id": id, "type": "agentMessage"}})),
        note("item/agentMessage/delta", json!({"itemId": id, "delta": t})),
        note("item/completed", json!({"item": {"id": id, "type": "agentMessage", "text": t}})),
    ]
}
/// The real request of `side-op-r3b.jsonl`: Codex 0.172.0 at Plan on Windows asks for its read-only look, wrapped in
/// PowerShell, then (declined) says so and ends its turn.
const PWSH: &str = r#""C:\\Users\\amber\\AppData\\Local\\Microsoft\\WindowsApps\\Microsoft.PowerShell_8wekyb3d8bbwe\\pwsh.exe" -Command 'git status --short --branch; git diff --stat; git diff --cached --stat; git worktree list --porcelain; git log -6 --oneline --decorate'"#;
fn asks_git(rid: &str) -> Vec<Value> {
    let inner = "git status --short --branch; git diff --stat; git diff --cached --stat; git worktree list --porcelain; git log -6 --oneline --decorate";
    let mut v = says("m0", "I'll read the Git status and diffs, check any changed code, and leave files untouched.");
    v.extend([
        note("item/started", json!({"item": {"id": "exec-d83b", "type": "commandExecution", "command": PWSH, "commandActions": [{"type": "unknown", "command": inner}], "cwd": "B:\\Development\\realrun\\project"}})),
        json!({"out": {"id": rid, "method": "item/commandExecution/requestApproval", "params": {"itemId": "exec-d83b", "command": PWSH, "cwd": "B:\\Development\\realrun\\project", "threadId": "thr_1", "turnId": "turn_1"}}}),
        json!({"expect": rid}),
        note("item/completed", json!({"item": {"id": "exec-d83b", "type": "commandExecution", "command": PWSH, "status": "declined"}})),
    ]);
    v.extend(says("m1", "Verdict: `BLUE-WHALE` is the correct and complete answer."));
    v
}
fn codex(access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(None, access, text);
    p.agent_id = "codex".into();
    p
}
fn replies(s: &StandIn) -> Vec<Value> {
    s.stdin("codex").into_iter().filter(|m| m.get("method").is_none()).collect()
}
fn side_of(e: &Event, sid: &str, run: RunState) -> bool {
    matches!(e, Event::Side(x) if x.side.id == sid && x.side.run == run)
}

/// Fault 1: the second opinion's command request never reaches her (its card under the reply has no Allow), Codex is
/// told no at once, and a connection that opened ONLY the side thread (as the real run's watcher did, and a window of
/// its own) hears it work and end. Before: `side` went only to connections with the owner thread open.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_opinion_never_asks_her_and_its_end_is_heard_where_it_is_open() {
    let tmp = TempDir::new("rerun-op");
    let s = StandIn::new(tmp.path(), &["codex"]);
    let owner = codex_run(says("a1", "BLUE-WHALE."));
    s.script("codex", json!({"version": "codex-cli 0.172.0", "runs": [owner, codex_run(asks_git("op-1"))]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let tid = c.create_thread(codex(Access::AcceptEdits, "What is the secret word? One line.")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    // A watcher of its own, with nothing open but the side thread.
    let (w, _, mut wev) = h.client_for("codex").await;
    let op = c
        .call::<SideOpinion>(SideOpinionParams { thread_id: tid.clone(), agent_id: Some("codex".into()), ..Default::default() })
        .await
        .unwrap()
        .side;
    assert_eq!(op.access, Access::Plan);
    w.open_thread(&op.id).await.unwrap();
    let seen = wev.until(|e| side_of(e, &op.id, RunState::Idle)).await;
    assert!(seen.iter().any(|e| side_of(e, &op.id, RunState::Working) || matches!(e, Event::Entry(_))), "{seen:?}");
    assert!(!seen.iter().any(|e| matches!(e, Event::Pending(_))), "no card: {seen:?}");
    assert!(!seen.iter().any(|e| side_of(e, &op.id, RunState::Waiting)), "never waiting on her");
    // Codex was told no at once.
    let got = replies(&s);
    assert_eq!(got.iter().find(|m| m["id"] == "op-1").unwrap()["result"], json!({"decision": "decline"}));
    // Its prompt says commands are declined; the answer is there and the step says it was refused.
    let prompt = s.stdin("codex").into_iter().filter(|m| m["method"] == "turn/start").last().unwrap().to_string();
    assert!(prompt.contains("Lumen runs no shell lines for a second opinion"), "{prompt}");
    let d = w.open_thread(&op.id).await.unwrap();
    let reply = d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.clone()) } else { None }).unwrap();
    assert_eq!(reply.state, AgentEntryState::Done);
    assert!(reply.text.contains("BLUE-WHALE"), "{}", reply.text);
    assert!(reply.steps.iter().any(|s| s.kind == StepKind::Run && s.state == StepState::Denied), "{:#?}", reply.steps);
    // One turn: nothing was queued after it (the real run's note made a second).
    assert_eq!(d.entries.iter().filter(|e| matches!(e, Entry::Agent(_))).count(), 1);
    assert!(d.pending.is_empty());
    // The owner's own connection heard the end too.
    ev.until(|e| side_of(e, &op.id, RunState::Idle)).await;
}

/// Fault 1, the same for a normal thread, as the brief asks: Codex at Plan asks for the command, she denies it with a
/// note, the turn ends (its shell idle), and her words go next as a turn of their own that ends too.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_thread_denied_with_a_note_ends_and_the_note_goes_next() {
    let tmp = TempDir::new("rerun-deny");
    let s = StandIn::new(tmp.path(), &["codex"]);
    let second = codex_run(says("m2", "Answering from the conversation: BLUE-WHALE."));
    s.script("codex", json!({"version": "codex-cli 0.172.0", "runs": [codex_run(asks_git("th-1")), second]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let tid = c.create_thread(codex(Access::Plan, "review it")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    assert_eq!(r.tool, RequestTool::Run);
    c.answer(PendingAnswerParams {
        id: r.id,
        decision: Some(Decision::Deny),
        note: Some("Read-only review: do not run commands. Answer from the conversation.".into()),
        ..Default::default()
    })
    .await
    .unwrap();
    let evs = ev.until(|e| matches!(e, Event::Entry(x) if matches!(&x.entry, Entry::Agent(a) if a.text.contains("Answering from the conversation") && a.state == AgentEntryState::Done))).await;
    let mut evs = evs;
    evs.extend(ev.until_idle(&tid).await);
    assert_eq!(replies(&s).iter().find(|m| m["id"] == "th-1").unwrap()["result"], json!({"decision": "decline"}));
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(d.shell.run, RunState::Idle);
    let agents: Vec<&AgentEntry> = d.entries.iter().filter_map(|e| if let Entry::Agent(a) = e { Some(a) } else { None }).collect();
    assert_eq!(agents.len(), 2);
    assert!(agents.iter().all(|a| a.state == AgentEntryState::Done), "{agents:#?}");
}

// ---------------------------------------------------------------------------------------------------------------
// Fault 2: Claude Code's PowerShell step and its exit code

const S: &str = "sess-rf";
fn out(v: Value) -> Value {
    json!({ "out": v })
}
fn tool(id: &str, name: &str, command: &str) -> Value {
    out(json!({"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","content":[{"type":"tool_use","id":id,"name":name,"input":{"command":command,"description":"Ping localhost 25 times"}}]}}))
}
fn tool_result(id: &str, content: &str, is_error: bool, extra: Value) -> Value {
    out(json!({"type":"user","session_id":S,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":content,"is_error":is_error}]},"tool_use_result":extra}))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claudes_powershell_and_bash_steps_carry_their_exit_codes() {
    let tmp = TempDir::new("rerun-ps");
    let s = StandIn::new(tmp.path(), &["claude"]);
    let ping = "Pinging 127.0.0.1 with 32 bytes of data:\nPackets: Sent = 25, Received = 25, Lost = 0 (0% loss),";
    let run = json!([
        out(json!({"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5"})),
        {"expect": "\"subtype\":\"initialize\""},
        {"expect": "\"type\":\"user\""},
        tool("toolu_ps", "PowerShell", "ping -n 25 127.0.0.1"),
        tool_result("toolu_ps", ping, false, json!({"stdout": ping, "stderr": "", "interrupted": false})),
        tool("toolu_ps2", "PowerShell", "ping -n 1 192.0.2.1"),
        tool_result("toolu_ps2", "Exit code 1\nRequest timed out.", true, json!(null)),
        tool("toolu_sh", "Bash", "false"),
        tool_result("toolu_sh", "Exit code 1", true, json!(null)),
        out(json!({"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","content":[{"type":"text","text":"The ping finished."}]}})),
        out(json!({"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done"})),
        {"waitEof": true}
    ]);
    s.script("claude", json!({"version": "2.1.332", "runs": [run]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut p = create(None, Access::FullAccess, "Run the shell command ping -n 25 127.0.0.1");
    p.agent_id = "claude".into();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    let d = c.open_thread(&tid).await.unwrap();
    let a = d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.clone()) } else { None }).unwrap();
    let got: Vec<(&str, Option<&str>, StepState, Option<i32>)> =
        a.steps.iter().map(|s| (s.id.as_str(), s.command.as_deref(), s.state, s.exit_code)).collect();
    assert_eq!(
        got,
        [
            ("toolu_ps", Some("ping -n 25 127.0.0.1"), StepState::Ok, Some(0)),
            ("toolu_ps2", Some("ping -n 1 192.0.2.1"), StepState::Failed, Some(1)),
            ("toolu_sh", Some("false"), StepState::Failed, Some(1)),
        ]
    );
    assert!(a.steps[0].output.as_ref().is_some_and(|o| o.iter().any(|l| l.contains("Lost = 0"))));
}
