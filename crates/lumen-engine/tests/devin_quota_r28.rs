//! Round 28, lane endcard (items 112, 118): Devin's weekly quota, as Sam's picture shows it. Its words come with exit 0,
//! either as its answer to the prompt (a JSON-RPC error) or as the turn's own words, and its standard error is pages of
//! its own INFO log (`chisel_agent::session_db: close time.busy=…`, "Saved 127 message nodes…"). Either way the turn
//! is a limit whose message is Devin's words as it sent them, and none of its log is in the thread. Against a
//! stand-in only (`lumen-standin` playing `devin acp`).
#![cfg(unix)]

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const QUOTA: &str = "Your weekly usage quota has been exhausted. Visit https://app.devin.ai/settings/usage to purchase on-demand usage or turn on auto-reload.";
const SIGNED_IN: &str = "Logged in as sam@example.com";

/// Devin's own log, in the shape of her picture (with the colour codes a terminal's log has, on some lines).
fn its_log() -> Vec<Value> {
    let mut out = Vec::new();
    for i in 0..12 {
        out.push(json!({"err": format!("2026-12-08T01:05:07.{:06}Z  INFO session_db_call:session_db_job: chisel_agent::session_db: close time.busy=26.3ms time.idle=30.3µs", 581211 + i * 41)}));
        out.push(json!({"err": format!("\u{1b}[2m2026-12-08T01:05:07.{:06}Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m session_db_call: chisel_agent::session_db: Saved 127 message nodes for session shared-ghost", 608737 + i * 41)}));
    }
    out
}

fn start() -> Vec<Value> {
    vec![
        json!({"expect": "\"method\":\"initialize\"", "reply": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": []}}),
        json!({"expect": "\"method\":\"session/new\"", "reply": {"sessionId": "dv"}}),
    ]
}

fn thread(text: &str) -> ThreadCreateParams {
    let mut p = create(None, Access::Auto, text);
    p.agent_id = "devin".into();
    p
}

fn is_its_limit(e: &AgentEntry) {
    assert_eq!(e.state, AgentEntryState::Failed, "{e:?}");
    assert_eq!(e.failure_kind, Some(FailureKind::Limit), "{:?}", e.failure);
    let f = e.failure.as_ref().unwrap();
    assert_eq!(f.message, QUOTA, "its words, as it sent them, link and all");
    let log = f.log.clone().unwrap_or_default();
    assert!(!log.iter().any(|l| l.contains("chisel_agent") || l.contains("INFO")), "its own log stays out of the thread: {log:?}");
    assert!(!e.text.contains("quota"), "not as the reply's words too: {:?}", e.text);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn devins_quota_with_exit_0_is_a_limit_in_its_own_words_and_its_log_stays_out() {
    // 1: its answer to the prompt is the quota (a JSON-RPC error), its log on standard error, then it ends with 0.
    let mut as_error = start();
    as_error.push(json!({"expect": "\"method\":\"session/prompt\""}));
    as_error.extend(its_log());
    as_error.push(json!({"out": {"jsonrpc": "2.0", "id": 3, "error": {"code": -32603, "message": QUOTA}}}));
    as_error.push(json!({"waitEof": true}));
    as_error.push(json!({"exit": 0}));
    // 2: the quota as the turn's own words, the turn ended cleanly, its log, exit 0.
    let mut as_words = start();
    as_words.extend(its_log());
    as_words.push(json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "dv", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": QUOTA}}}}}));
    as_words.push(json!({"expect": "\"method\":\"session/prompt\"", "reply": {"stopReason": "end_turn"}}));
    as_words.push(json!({"waitEof": true}));
    as_words.push(json!({"exit": 0}));
    // 3: an answer that talks about a quota is still an answer.
    let mut answer = start();
    answer.push(json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "dv", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "The API's quota is 100 calls a minute; I added a retry."}}}}}));
    answer.push(json!({"expect": "\"method\":\"session/prompt\"", "reply": {"stopReason": "end_turn"}}));
    answer.push(json!({"waitEof": true}));

    let tmp = TempDir::new("r28-devin-quota");
    let s = StandIn::new(tmp.path(), &["devin"]);
    s.script("devin", json!({"version": "devin 2026.11.30", "probes": {"auth status": [{"out": SIGNED_IN}]}, "runs": [as_error, as_words, answer]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("devin").await;

    let tid = c.create_thread(thread("hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let e = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    is_its_limit(&e);
    assert_eq!(e.failure.as_ref().unwrap().exit_code, Some(0));

    let tid = c.create_thread(thread("again")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let e = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    is_its_limit(&e);

    let tid = c.create_thread(thread("and the API?")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let e = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!(e.state, AgentEntryState::Done, "{:?}", e.failure);
    assert!(e.text.contains("quota is 100 calls"));
}
