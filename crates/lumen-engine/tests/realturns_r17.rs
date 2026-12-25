//! Round 17, lane realturns: the faults of the real run on Sam's PC (`docs/realrun/r17`), against stand-ins built from
//! the real agents' shapes. No real agent is ever started.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const S: &str = "sess-rt";

/// Short waits, as in `helpers.rs`: a held turn's longest quiet is 4 s.
fn fast() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    // SAFETY: set once, before any engine of this test binary reads it.
    ONCE.call_once(|| unsafe { std::env::set_var("LUMEN_NEXT_HELPER_MS", "1500,1500,700,4000") });
}

fn out(v: Value) -> Value {
    json!({ "out": v })
}
fn init() -> Value {
    out(json!({"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5"}))
}
fn assistant(content: Value) -> Value {
    out(json!({"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","content":content}}))
}
fn sub(parent: &str, content: Value) -> Value {
    out(json!({"type":"assistant","session_id":S,"parent_tool_use_id":parent,"message":{"role":"assistant","content":content}}))
}
fn result_of(id: &str, content: &str, extra: Value) -> Value {
    out(json!({"type":"user","session_id":S,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":content}]},"tool_use_result":extra}))
}
fn sub_result(parent: &str, id: &str, content: &str) -> Value {
    out(json!({"type":"user","session_id":S,"parent_tool_use_id":parent,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":content}]}}))
}
fn text(t: &str) -> Value {
    assistant(json!([{"type":"text","text":t}]))
}
fn result() -> Value {
    out(json!({"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done"}))
}
fn system(subtype: &str, fields: Value) -> Value {
    let mut v = fields;
    v["type"] = json!("system");
    v["subtype"] = json!(subtype);
    out(v)
}
fn begin() -> Vec<Value> {
    vec![init(), json!({"expect": "\"subtype\":\"initialize\""}), json!({"expect": "\"type\":\"user\""})]
}

async fn setup(names: &[&str]) -> (StandIn, Harness) {
    fast();
    let tmp = TempDir::new("realturns");
    let standin = StandIn::new(tmp.path(), names);
    for n in names {
        standin.script(n, json!({"version": "1.0.0", "runs": []}));
    }
    let h = Harness::with_agents(&standin, tmp).await;
    (standin, h)
}

fn thread(agent: &str, access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(None, access, text);
    p.agent_id = agent.into();
    p
}

/// The background helper of `claude-sub.jsonl` (S2), as Claude Code 2.1.332 told it: the Agent call in the
/// background, its task named (`notice`) BEFORE the call's result ties the task to the call, the helper's own
/// PowerShell, SendMessage to it, a result while it works (held), its end, the lead's last words and result.
fn helper_run(notice: Value) -> Vec<Value> {
    let mut run = begin();
    run.extend([
        assistant(json!([{"type":"tool_use","id":"toolu_0141","name":"Agent","input":{"subagent_type":"general-purpose","description":"Run ping and report","prompt":"Run ping -n 15 127.0.0.1 and report done.","run_in_background":true}}])),
        notice,
        result_of("toolu_0141", "Async agent launched successfully.\nagentId: a82833a088c98ab07", json!({"status":"async_launched","agentId":"a82833a088c98ab07","description":"Run ping and report"})),
        assistant(json!([{"type":"tool_use","id":"toolu_0153","name":"SendMessage","input":{"to":"a82833a088c98ab07","message":"also say the word banana","summary":"ask helper to say banana"}}])),
        json!({"sleep": 600}),
        sub("toolu_0141", json!([{"type":"tool_use","id":"toolu_01P2","name":"PowerShell","input":{"command":"ping -n 15 127.0.0.1","description":"Ping localhost 15 times"}}])),
        result_of("toolu_0153", "Message sent", json!({})),
        text("The helper is running the ping now."),
        result(),
        json!({"sleep": 200}),
        sub_result("toolu_0141", "toolu_01P2", "Reply from 127.0.0.1"),
        system("task_notification", json!({"task_id":"a82833a088c98ab07","status":"completed","summary":"Agent \"Run ping and report\" completed","result":{"content":[{"type":"text","text":"done, banana"}]}})),
        text("The helper finished the ping and said \"done, banana\"."),
        result(),
        json!({"waitEof": true}),
    ]);
    run
}

/// S2: the turn ends when Claude Code ends, with one helper shown for its one sub-agent, and the message queued
/// meanwhile goes next. Before: a second `task-…` helper nothing ever ended held the turn (2 h; 4 s here) and said it
/// waited on two agents.
async fn a_background_helper_never_holds_the_turn(notice: Value) {
    let (s, h) = setup(&["claude"]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut second = begin();
    second.extend([text("2 + 2 = 4."), result(), json!({"waitEof": true})]);
    s.script("claude", json!({"version": "1.0.0", "runs": [helper_run(notice), second]}));
    let tid = c.create_thread(thread("claude", Access::AcceptEdits, "start a helper in the background")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Step(x) if x.thread_id == tid && x.step.title.as_deref() == Some("SendMessage"))).await;
    // Sent while its SendMessage call is open and before its first result: queued, as on her PC.
    assert!(c.send(&tid, "Also: what is 2+2? One line.").await.unwrap());
    let t0 = std::time::Instant::now();
    let evs = ev.until_idle(&tid).await;
    let took = t0.elapsed();
    // The queued message went next, in a run of its own, as soon as the turn ended (no idle between them).
    let a = last_agent_entry(&evs).unwrap();
    assert!(a.text.contains("2 + 2 = 4.") && a.state == AgentEntryState::Done, "{a:#?}");
    assert!(took < std::time::Duration::from_millis(3500), "the turn was held {took:?}");
    let all = c.open_thread(&tid).await.unwrap().entries;
    let first = all.iter().find_map(|e| if let Entry::Agent(x) = e { Some(x) } else { None }).unwrap();
    assert_eq!(first.state, AgentEntryState::Done, "{first:#?}");
    let steps: Vec<Step> =
        all.iter().filter_map(|e| if let Entry::Agent(x) = e { Some(x.steps.clone()) } else { None }).flatten().collect();
    let agents: Vec<&Step> = steps.iter().filter(|s| s.kind == StepKind::Agent && s.parent.is_none()).collect();
    assert_eq!(agents.len(), 1, "one helper for one sub-agent: {agents:#?}");
    assert_eq!((agents[0].id.as_str(), agents[0].state), ("toolu_0141", StepState::Ok));
    assert_eq!(agents[0].answer.as_deref(), Some("done, banana"));
    assert!(steps.iter().all(|s| s.state != StepState::Stopped), "{steps:#?}");
    assert!(shells(&evs, &tid).last().is_some_and(|s| s.waiting_on.is_none()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn s2_a_task_named_before_its_call_is_tied_to_it() {
    // `task_started` with no tool call of its own, the same words as the Agent call.
    a_background_helper_never_holds_the_turn(system(
        "task_started",
        json!({"task_id":"a82833a088c98ab07","description":"Run ping and report","task_type":"local_agent"}),
    ))
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn s2_a_twin_helper_made_before_the_call_result_leaves_again() {
    // Claude Code's own list of background tasks, in other words than the call's: a helper is made, and the
    // call's result (`agentId`) shows it is the same one.
    a_background_helper_never_holds_the_turn(system(
        "background_tasks_changed",
        json!({"tasks":[{"task_id":"a82833a088c98ab07","description":"general-purpose: ping","task_type":"local_agent"}]}),
    ))
    .await;
}
