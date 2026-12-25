//! Round 18, lane speed: the engine's own share of a turn's start, with stand-in agents that answer at once (so all
//! the time measured is Lumen's: preparing the turn, the checkpoint, starting the program, the handshake, reading its
//! first words). Claude Code (stream-json) and Antigravity (`agy acp`, ACP), each in a git project so the checkpoint
//! is taken as on her PC. No real agent is started. Run with `--nocapture` to see the table.

mod common;

use std::time::{Duration, Instant};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const S: &str = "sess-speed";

fn claude_run() -> Value {
    json!([
        {"expect": "\"subtype\":\"initialize\""},
        {"expect": "\"type\":\"user\""},
        {"out": {"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":[]}},
        {"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}},
        {"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hi"}}}},
        {"out": {"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","model":"claude-opus-5-5","content":[{"type":"text","text":"Hi"}]}}},
        {"out": {"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"Hi","total_cost_usd":0.0}},
        {"waitEof": true}
    ])
}

fn agy_run() -> Value {
    let up = |u: Value| json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "agy-1", "update": u}}});
    json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"protocolVersion": 1, "agentCapabilities": {"loadSession": false}, "authMethods": []}},
        {"expect": "\"method\":\"session/new\"", "reply": {"sessionId": "agy-1"}},
        {"expect": "\"method\":\"session/prompt\""},
        up(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Hi"}})),
        {"out": {"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}},
        {"waitEof": true}
    ])
}

#[derive(Default, Debug, Clone, Copy)]
struct Times {
    working: Option<Duration>,
    checkpoint: Option<Duration>,
    first_text: Option<Duration>,
    end: Option<Duration>,
}

/// From the moment the message is sent: its thread's `run: working`, the checkpoint on its message, the reply's first
/// words, the turn's end.
async fn measure(ev: &mut Events, tid: &str, sent: Instant) -> Times {
    let mut t = Times::default();
    let tid = tid.to_string();
    ev.until(|e| {
        let at = sent.elapsed();
        match e {
            Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Working && t.working.is_none() => t.working = Some(at),
            Event::Entry(x) if x.thread_id == tid && matches!(&x.entry, Entry::User(u) if u.checkpoint.is_some()) && t.checkpoint.is_none() => t.checkpoint = Some(at),
            Event::EntryText(x) if x.thread_id == tid && t.first_text.is_none() => t.first_text = Some(at),
            Event::Entry(x) if x.thread_id == tid && t.first_text.is_none() && matches!(&x.entry, Entry::Agent(a) if !a.text.is_empty()) => t.first_text = Some(at),
            _ => {}
        }
        let end = matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Idle && t.working.is_some());
        if end {
            t.end = Some(at);
        }
        end
    })
    .await;
    t
}

fn ms(d: Option<Duration>) -> String {
    d.map_or("-".into(), |d| format!("{:.0} ms", d.as_secs_f64() * 1000.0))
}

async fn turns(agent: &str, program: &str, version: &str, run: Value) -> Vec<Times> {
    lumen_engine::tools::hand::set_bridge(std::path::PathBuf::from(env!("CARGO_BIN_EXE_lumen-engine")));
    let tmp = TempDir::new(&format!("speed-{agent}"));
    let s = StandIn::new(tmp.path(), &[program]);
    s.script(program, json!({"version": version, "runs": [run.clone(), run.clone(), run]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for(agent).await;
    let dir = h.repo("proj");
    let project = c
        .call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    let mut p = create(Some(&project.id), Access::AcceptEdits, "hi");
    p.agent_id = agent.into();
    let sent = Instant::now();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let mut all = vec![measure(&mut ev, &tid, sent).await];
    for text in ["again", "and again"] {
        let sent = Instant::now();
        c.send(&tid, text).await.unwrap();
        all.push(measure(&mut ev, &tid, sent).await);
    }
    for (i, t) in all.iter().enumerate() {
        eprintln!(
            "r18speed {agent:12} turn {} working {:>7} checkpoint {:>7} first words {:>7} end {:>7}",
            i + 1,
            ms(t.working),
            ms(t.checkpoint),
            ms(t.first_text),
            ms(t.end)
        );
    }
    all
}

fn check(agent: &str, all: &[Times]) {
    for t in all {
        // The thread reads "working" at once, before the agent has said anything.
        assert!(t.working.is_some_and(|d| d < Duration::from_millis(150)), "{agent}: working at once, {t:?}");
        assert!(t.first_text.is_some(), "{agent}: its words came, {t:?}");
        // With an agent that answers at once, the engine's own share of the first words stays small.
        assert!(t.first_text.unwrap() < Duration::from_secs(3), "{agent}: first words {t:?}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn claude_codes_first_words_with_a_stand_in_that_answers_at_once() {
    let all = turns("claude", "claude", "2.1.40 (Claude Code)", claude_run()).await;
    check("claude", &all);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn antigravitys_first_words_over_acp_with_a_stand_in_that_answers_at_once() {
    let all = turns("antigravity", "agy", "agy 1.6.0", agy_run()).await;
    check("antigravity", &all);
}
