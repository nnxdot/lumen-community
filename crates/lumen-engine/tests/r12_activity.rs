//! r12-activity: a thread's change says where it came from (`fromAgentId`, `fromModel`, `model` on `agent-changed`,
//! `fromAccess` on `access-changed`), one agent on another model or effort writes `model-changed` or `effort-changed`
//! (only once the thread has something in it), each further instance keeps its own tint, and a command's clock starts
//! once it is allowed. With the demo agent and a Claude Code stand-in only.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::json;

fn notices(d: &ThreadDetail, kind: Notice) -> Vec<NoticeEntry> {
    d.entries
        .iter()
        .filter_map(|e| match e {
            Entry::Notice(n) if n.notice == kind => Some(n.clone()),
            _ => None,
        })
        .collect()
}

async fn update(c: &lumen_client::Client, p: ThreadUpdateParams) {
    c.call::<ThreadUpdate>(p).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_change_says_what_it_came_from() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let two = c
        .call::<InstancePut>(InstancePutParams { base: Some("fake".into()), name: "Two".into(), ..Default::default() })
        .await
        .unwrap();
    assert_eq!((two.agent.id.as_str(), two.agent.tint), ("fake~two", Some(0)));

    let tid = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;

    // The same agent on another model: from its default to the one picked.
    update(&c, ThreadUpdateParams { id: tid.clone(), model: Some("thorough".into()), ..Default::default() }).await;
    // On another effort, twice: the first from nothing chosen, the second from the first.
    update(&c, ThreadUpdateParams { id: tid.clone(), effort: Some("high".into()), ..Default::default() }).await;
    update(&c, ThreadUpdateParams { id: tid.clone(), effort: Some("low".into()), ..Default::default() }).await;
    // The same effort again says nothing.
    update(&c, ThreadUpdateParams { id: tid.clone(), effort: Some("low".into()), ..Default::default() }).await;
    // Another level.
    update(&c, ThreadUpdateParams { id: tid.clone(), access: Some(Access::Plan), ..Default::default() }).await;
    // Another agent: what it was on, and the new one's model (its default, none being picked).
    update(&c, ThreadUpdateParams { id: tid.clone(), agent_id: Some("fake~two".into()), ..Default::default() }).await;

    let d = c.open_thread(&tid).await.unwrap();
    let m = notices(&d, Notice::ModelChanged);
    assert_eq!(m.len(), 1, "{m:?}");
    assert_eq!((m[0].agent_id.as_deref(), m[0].from_model.as_deref(), m[0].model.as_deref()), (Some("fake"), Some("fast"), Some("thorough")));
    let e = notices(&d, Notice::EffortChanged);
    assert_eq!(e.iter().map(|n| (n.from_effort.as_deref(), n.effort.as_deref())).collect::<Vec<_>>(), [(None, Some("high")), (Some("high"), Some("low"))]);
    let a = notices(&d, Notice::AccessChanged);
    assert_eq!((a.len(), a[0].from_access, a[0].access), (1, Some(Access::FullAccess), Some(Access::Plan)));
    let g = notices(&d, Notice::AgentChanged);
    assert_eq!(g.len(), 1);
    assert_eq!(
        (g[0].agent_id.as_deref(), g[0].from_agent_id.as_deref(), g[0].from_model.as_deref(), g[0].model.as_deref()),
        (Some("fake~two"), Some("fake"), Some("thorough"), Some("fast"))
    );
    // Changing the agent and its model at once is one notice, not two.
    update(&c, ThreadUpdateParams { id: tid.clone(), agent_id: Some("fake".into()), model: Some("thorough".into()), ..Default::default() }).await;
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(notices(&d, Notice::ModelChanged).len(), 1);
    let g = notices(&d, Notice::AgentChanged);
    assert_eq!((g.len(), g[1].from_agent_id.as_deref(), g[1].model.as_deref()), (2, Some("fake~two"), Some("thorough")));

    // A further instance keeps its tint when another is removed; the next takes the freed one.
    let three = c
        .call::<InstancePut>(InstancePutParams { base: Some("fake".into()), name: "Three".into(), ..Default::default() })
        .await
        .unwrap();
    assert_eq!(three.agent.tint, Some(1));
    c.call::<InstanceRemove>(IdParams { id: "fake~two".into() }).await.unwrap();
    let four = c
        .call::<InstancePut>(InstancePutParams { base: Some("fake".into()), name: "Four".into(), ..Default::default() })
        .await
        .unwrap();
    assert_eq!(four.agent.tint, Some(0));
    let kept = std::fs::read_to_string(h.home().join("agent-instances.json")).unwrap();
    let kept: serde_json::Value = serde_json::from_str(&kept).unwrap();
    let tints: Vec<(String, u64)> = kept
        .as_array()
        .unwrap()
        .iter()
        .map(|d| (d["id"].as_str().unwrap().to_string(), d["tint"].as_u64().unwrap()))
        .collect();
    assert_eq!(tints, [("fake~three".to_string(), 1), ("fake~four".to_string(), 0)]);
}

/// The demo agent's command asks first; the time it shows is the command's own, not the wait for Allow.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_commands_clock_starts_once_it_is_allowed() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Auto, "request without a project")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    let allowed = now();
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let run = last_agent_entry(&evs).unwrap().steps.into_iter().find(|s| s.kind == StepKind::Run).unwrap();
    assert_eq!(run.state, StepState::Ok);
    assert!(run.started_at >= allowed - 5, "started {} before it was allowed at {allowed}", allowed - run.started_at);
    assert!(run.ms.unwrap() < 600, "its time holds the wait: {:?}", run.ms);
}

/// Claude Code shows its command as a running step before it asks; once allowed, the engine starts that step's clock
/// again, and the time Claude Code's end gives it (from its own start) is counted from the answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_codes_step_counts_from_its_answer() {
    const S: &str = "sess-r12";
    let tmp = TempDir::new("r12-clock");
    let s = StandIn::new(tmp.path(), &["claude"]);
    let out = |v: serde_json::Value| json!({ "out": v });
    s.script(
        "claude",
        json!({"version": "2.1.40", "runs": [[
            out(json!({"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":["Bash"]})),
            {"expect": "\"subtype\":\"initialize\""}, {"expect": "\"type\":\"user\""},
            out(json!({"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_1","name":"Bash","input":{"command":"npm test"}}]}})),
            out(json!({"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"Bash","tool_use_id":"toolu_1","input":{"command":"npm test"}}})),
            {"expect": "perm-1"},
            out(json!({"type":"user","session_id":S,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_1","content":"ok","is_error":false}]}})),
            out(json!({"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done"})),
            {"waitEof": true}
        ]]}),
    );
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut p = create(None, Access::AcceptEdits, "run the tests");
    p.agent_id = "claude".into();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    let allowed = now();
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let run = last_agent_entry(&evs).unwrap().steps.into_iter().find(|s| s.kind == StepKind::Run).unwrap();
    assert_eq!(run.state, StepState::Ok);
    assert!(run.started_at >= allowed - 5, "started {} ms before it was allowed", allowed - run.started_at);
    assert!(run.ms.unwrap() < 600, "its time holds the wait: {:?}", run.ms);
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}
