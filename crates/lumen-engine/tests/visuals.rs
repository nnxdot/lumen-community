//! Round 15, lane visuals: every agent is told what Lumen draws in a reply (`visuals.rs`), memory or not. The other
//! drivers' tests check it where they read each first message (acp, agents_a, agents_b, agents_r13, codex, memory,
//! bots_agents); here, Claude Code with no memory at all, and `show_html` through Lumen's tools. Stand-ins only.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const S: &str = "sess-visuals";

fn claude_run() -> Value {
    json!([
        {"out": {"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":[]}},
        {"expect": "\"subtype\":\"initialize\""},
        {"expect": "\"type\":\"user\""},
        {"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}},
        {"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"ok"}}}},
        {"out": {"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done"}},
        {"waitEof": true}
    ])
}

/// Claude Code, in a thread with no project and so no memory: its system prompt is what Lumen draws, on the first
/// run and on a resumed one, and the message is the person's words alone.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_code_with_no_memory_is_told_what_lumen_draws() {
    let tmp = TempDir::new("visuals-claude");
    let s = StandIn::new(tmp.path(), &["claude"]);
    s.script("claude", json!({"version": "2.1.321 (Claude Code)", "runs": [claude_run(), claude_run()]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut p = create(None, Access::FullAccess, "hello");
    p.agent_id = "claude".into();
    let tid = c.create_thread(p).await.unwrap();
    ev.until_idle(&tid).await;
    c.send(&tid, "again").await.unwrap();
    ev.until_run_ends(&tid).await;
    for n in 0..2 {
        let argv = s.argv("claude", n);
        let at = argv.iter().position(|a| a == "--append-system-prompt-file").expect("the flag, memory or not");
        assert_eq!(std::fs::read_to_string(&argv[at + 1]).unwrap(), lumen_engine::visuals::VISUALS, "run {n}");
    }
    let users: Vec<Value> = s.stdin("claude").into_iter().filter(|m| m["type"] == "user").collect();
    assert_eq!(users[0]["message"]["content"][0]["text"], "hello", "the message is the person's words alone");
}

/// `show_html` through a thread's own Lumen tools: the block it returns is one the app reads as an HTML card, and a
/// page that is not there is refused in words.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn show_html_returns_a_card_block_the_app_reads() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let calls = [
        format!("tool: show_html {}", json!({"html": "<p id=\"x\">Made by `a tool`</p>", "title": "A card", "height": 2000})),
        format!("tool: show_html {}", json!({"path": "gone.html"})),
    ];
    let tid = c.create_thread(create(None, Access::Plan, &calls.join("\n"))).await.unwrap();
    ev.until_idle(&tid).await;
    let d = c.open_thread(&tid).await.unwrap();
    let text = d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None }).expect("a reply");
    let block = text.split("```lumen-visual\n").nth(1).expect(&format!("a block in {text}")).split("\n```").next().unwrap();
    let v: Value = serde_json::from_str(block).unwrap();
    assert_eq!(v, json!({"type": "html", "html": "<p id=\"x\">Made by `a tool`</p>", "title": "A card", "height": 900}));
    assert!(!block.contains('`'), "nothing in it closes the fence");
    assert!(text.contains("There is no file at"), "{text}");
}
