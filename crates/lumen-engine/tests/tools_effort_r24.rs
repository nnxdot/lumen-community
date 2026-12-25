//! r24-tools (Sam's item 12: an agent told her Antigravity's Gemini 4 Neon "has no high choice, so it will likely run
//! on Medium"): Lumen's tools give agents the same live list of models and effort levels as the app's model menu, and
//! `spawn_agent`, `configure_thread` and `create_schedule` take an effort checked against it. A level the model lacks
//! is refused with the ones it has; one it has reaches the agent's own command line. The Demo agent and the stand-in
//! only (`lumen-standin` playing Claude Code); nothing leaves 127.0.0.1, and no real agent is started.

mod common;

use common::*;
use lumen_client::Client;
use lumen_proto::*;
use serde_json::{Value, json};

/// A run of the Demo agent at Full access that holds its tools' address open: the address.
async fn caller(c: &Client, ev: &mut Events) -> (String, String) {
    let tid = c.create_thread(create(None, Access::FullAccess, "tools-address")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid && t.append.contains("/mcp/"))).await;
    let Some(Event::EntryText(t)) = evs.last() else { unreachable!() };
    let url = t.append.split('<').nth(1).and_then(|r| r.split('>').next()).unwrap().to_string();
    (tid, url)
}

/// One tool call through the run's address: its text, whether it failed, and its refusal.
async fn tool(url: &str, name: &str, args: Value) -> (String, bool, Option<String>) {
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
    let r = lumen_engine::tools::mcp_post(url, &call).await.unwrap();
    (
        r["result"]["content"][0]["text"].as_str().unwrap_or("").to_string(),
        r["result"]["isError"] == true,
        r["result"]["_meta"]["lumen"]["refused"].as_str().map(str::to_string),
    )
}

async fn helpers_of(c: &Client, tid: &str) -> Vec<ThreadShell> {
    c.call::<SideList>(SideListParams { thread_id: tid.into() })
        .await
        .unwrap()
        .sides
        .into_iter()
        .filter(|s| s.side_of.as_ref().is_some_and(|o| o.kind == SideKind::Helper))
        .collect()
}

/// A thread's reply once it has ended, read from the engine.
async fn replied(c: &Client, tid: &str) -> AgentEntry {
    for _ in 0..200 {
        let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap();
        if let Some(a) = whole_reply_in(&d.entries).filter(|a| a.state != AgentEntryState::Working) {
            return a;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("{tid} never ended its reply");
}

fn listed(text: &str) -> Vec<Value> {
    // The list follows the first line (whose words hold a "[]").
    serde_json::from_str(text.split_once('\n').expect("a list").1).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn list_agents_carries_each_models_levels_and_her_defaults() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    c.call::<SettingsSet>(SettingsSetParams {
        default_efforts: Some([("fake".to_string(), "high".to_string())].into()),
        ..Default::default()
    })
    .await
    .unwrap();
    let (tid, url) = caller(&c, &mut ev).await;
    let (text, failed, _) = tool(&url, "list_agents", json!({"agentId": "fake"})).await;
    assert!(!failed, "{text}");
    assert!(text.contains("read live from each agent's own program"), "where the levels come from: {text}");
    let rows = listed(&text);
    assert_eq!(rows.len(), 1, "only the agent asked for");
    let fake = &rows[0];
    assert_eq!(fake["efforts"], json!(["low", "medium", "high"]));
    assert_eq!(fake["defaultModel"], "fast");
    assert_eq!(fake["defaultEffort"], "high", "her default for new threads with it");
    assert_eq!(fake["signedOut"], false);
    // Each model with its own levels (the Demo agent's models give none of their own: the agent's).
    assert_eq!(fake["models"][0], json!({"id": "fast", "name": "Fast", "efforts": ["low", "medium", "high"]}));
    // The whole list, and an agent that isn't here.
    let (all, _, _) = tool(&url, "list_agents", json!({})).await;
    assert!(listed(&all).iter().any(|a| a["agentId"] == "fake"));
    let (_, failed, refused) = tool(&url, "list_agents", json!({"agentId": "nobody"})).await;
    assert!(failed && refused.as_deref() == Some("not-found"));
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spawn_agent_refuses_a_level_the_model_lacks_and_runs_one_it_has() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let (tid, url) = caller(&c, &mut ev).await;

    // A level the Demo agent's models don't take: refused with the ones they do, and nothing started.
    let (text, failed, refused) = tool(&url, "spawn_agent", json!({"text": "hello there", "effort": "max"})).await;
    assert!(failed && refused.as_deref() == Some("bad"), "{text}");
    assert!(text.contains("takes low, medium, high") && text.contains("Nothing was started"), "{text}");
    assert!(helpers_of(&c, &tid).await.is_empty(), "no helper for a refused call");

    // One it has, said loosely, on a model named by its name: the helper runs on it.
    let (text, failed, _) =
        tool(&url, "spawn_agent", json!({"text": "hello there", "model": "Thorough", "effort": "High"})).await;
    assert!(!failed, "{text}");
    assert!(text.contains("Thorough, high effort"), "the answer says what it runs on: {text}");
    let helper = helpers_of(&c, &tid).await.remove(0);
    assert_eq!((helper.model.as_deref(), helper.effort.as_deref()), (Some("thorough"), Some("high")));
    let reply = replied(&c, &helper.id).await;
    assert_eq!(reply.effort.as_deref(), Some("high"), "its run had the effort");
    assert_eq!(reply.model.as_deref(), Some("thorough"));

    // configure_thread is checked the same way.
    let (text, failed, refused) =
        tool(&url, "configure_thread", json!({"threadId": helper.id, "effort": "ultra"})).await;
    assert!(failed && refused.as_deref() == Some("bad") && text.contains("Nothing was changed"), "{text}");
    let (text, failed, _) = tool(&url, "configure_thread", json!({"threadId": helper.id, "effort": "low"})).await;
    assert!(!failed, "{text}");
    let side = helpers_of(&c, &tid).await.remove(0);
    assert_eq!(side.effort.as_deref(), Some("low"));

    // A thread of its own: on her default model for the agent, at the level asked.
    let (text, failed, _) =
        tool(&url, "spawn_agent", json!({"text": "hello there", "separate": true, "effort": "medium"})).await;
    assert!(!failed, "{text}");
    let started = text.strip_prefix("Started thread ").and_then(|r| r.split_whitespace().next()).unwrap().to_string();
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    let t = snap.threads.iter().find(|t| t.id == started).expect("the thread it started");
    assert_eq!((t.model.as_deref(), t.effort.as_deref()), (Some("fast"), Some("medium")));

    // create_schedule takes a model and an effort, checked; left out, each run follows her defaults.
    let at =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64 + 86_400_000;
    let when = json!({"kind": "once", "at": at});
    let (text, failed, refused) =
        tool(&url, "create_schedule", json!({"name": "Tidy", "text": "tidy", "when": when, "effort": "xhigh"})).await;
    assert!(failed && refused.as_deref() == Some("bad") && text.contains("Nothing was made"), "{text}");
    let (text, failed, _) = tool(
        &url,
        "create_schedule",
        json!({"name": "Tidy", "text": "tidy", "when": when, "model": "thorough", "effort": "high"}),
    )
    .await;
    assert!(!failed, "{text}");
    let list = c.call::<ScheduleList>(Empty {}).await.unwrap();
    let s = list.schedules.iter().find(|s| s.name == "Tidy").unwrap();
    assert_eq!((s.model.as_deref(), s.effort.as_deref()), (Some("thorough"), Some("high")));
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();
}

/// The level reaches the agent's own command line: a helper on Claude Code (the stand-in) asked for high runs with
/// `--effort high`; a level Claude Code's list doesn't hold is refused before anything starts.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_helpers_effort_reaches_the_agents_command_line() {
    const S: &str = "sess-r24";
    let tmp = TempDir::new("r24-tools-effort");
    let s = StandIn::new(tmp.path(), &["claude"]);
    let run = json!([
        {"out": {"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":[]}},
        {"expect": "\"subtype\":\"initialize\""},
        {"expect": "\"type\":\"user\""},
        {"out": {"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done","total_cost_usd":0.0}},
        {"waitEof": true}
    ]);
    s.script("claude", json!({"version": "2.1.40 (Claude Code)", "runs": [run]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let (tid, url) = caller(&c, &mut ev).await;

    let (text, failed, _) =
        tool(&url, "spawn_agent", json!({"agentId": "claude", "text": "hi", "effort": "ultra"})).await;
    assert!(failed && text.contains("has no effort level \"ultra\""), "{text}");
    assert!(s.argv("claude", 0).is_empty(), "nothing started");

    let (text, failed, _) =
        tool(&url, "spawn_agent", json!({"agentId": "claude", "text": "hi", "effort": "high"})).await;
    assert!(!failed, "{text}");
    let helper = helpers_of(&c, &tid).await.remove(0);
    assert_eq!(helper.effort.as_deref(), Some("high"));
    let mut argv = Vec::new();
    for _ in 0..200 {
        argv = s.argv("claude", 0);
        if !argv.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(argv.windows(2).any(|w| w[0] == "--effort" && w[1] == "high"), "{argv:?}");
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();
}
