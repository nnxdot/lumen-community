//! Round 24, lane reply: a reply drawn in the order it happened. Each top-level step (a sub-agent too) carries
//! `textAt`, how much of its reply's words came before it, in UTF-16 code units (what the app's strings count), and
//! keeps it through its later changes; a sub-agent's own steps carry none. Against the stand-in that replays Claude
//! Code's stream-json; no real agent is ever started.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const S: &str = "sess-order";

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
fn result_of(id: &str, content: &str) -> Value {
    out(json!({"type":"user","session_id":S,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":content}]}}))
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

/// The reply's words before a step, as the app cuts them: the first `at` UTF-16 units.
fn before(text: &str, at: u32) -> String {
    let units: Vec<u16> = text.encode_utf16().take(at as usize).collect();
    String::from_utf16(&units).expect("textAt never cuts a character in two")
}

/// A step that comes after some words carries how much of them came before it; a step before any words carries 0; a
/// sub-agent carries its own place and its own steps none; a step's later change (its end) keeps the place it first
/// had. The words hold a character outside the BMP (two UTF-16 units) so the count is UTF-16's, not bytes' or chars'.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_step_carries_where_it_fell_among_the_words() {
    let tmp = TempDir::new("reply-order");
    let s = StandIn::new(tmp.path(), &["claude"]);
    let mut run = vec![init(), json!({"expect": "\"subtype\":\"initialize\""}), json!({"expect": "\"type\":\"user\""})];
    run.extend([
        assistant(json!([{"type":"tool_use","id":"toolu_r0","name":"Read","input":{"file_path":"/tmp/first.ts"}}])),
        result_of("toolu_r0", "1 line"),
        text("Héllo 🌍 I'll look at how usage is read first."),
        assistant(json!([{"type":"tool_use","id":"toolu_r1","name":"Read","input":{"file_path":"/tmp/usage.ts"}}])),
        result_of("toolu_r1", "40 lines"),
        text("Three places read it. I'll send a helper."),
        assistant(json!([{"type":"tool_use","id":"toolu_ag","name":"Agent","input":{"subagent_type":"Explore","description":"Find the engine reader","prompt":"Look"}}])),
        sub("toolu_ag", json!([{"type":"tool_use","id":"toolu_s1","name":"Grep","input":{"pattern":"used_pct"}}])),
        sub_result("toolu_ag", "toolu_s1", "1 file"),
        result_of("toolu_ag", "It reads used_pct."),
        text("All three came back."),
        result(),
        json!({"waitEof": true}),
    ]);
    s.script("claude", json!({"version": "1.0.0", "runs": [run]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let mut p = create(None, Access::FullAccess, "why is usage 0%");
    p.agent_id = "claude".into();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    // Every part of the reply, its steps with the words of its own part.
    let parts: Vec<AgentEntry> = c
        .open_thread(&tid)
        .await
        .unwrap()
        .entries
        .into_iter()
        .filter_map(|e| if let Entry::Agent(x) = e { Some(x) } else { None })
        .collect();
    let find = |id: &str| -> (AgentEntry, Step) {
        for a in &parts {
            if let Some(st) = a.steps.iter().find(|x| x.id == id) {
                return (a.clone(), st.clone());
            }
        }
        panic!("no step {id}: {parts:#?}")
    };
    // Before any words.
    let (_, r0) = find("toolu_r0");
    assert_eq!(r0.text_at, Some(0), "{r0:#?}");
    // After the first words, the emoji counted as two units.
    let (a1, r1) = find("toolu_r1");
    let at1 = r1.text_at.expect("a step after words carries textAt");
    let b1 = before(&a1.text, at1);
    assert!(b1.trim_end().ends_with("I'll look at how usage is read first."), "{b1:?}");
    assert!(!b1.contains("Three places"), "{b1:?}");
    // UTF-16 units: the emoji counts twice, so the count is past the characters'.
    assert_eq!(at1 as usize, b1.encode_utf16().count());
    assert!(at1 as usize > b1.chars().count(), "{at1} for {b1:?}");
    // Its end kept the place it had when it began.
    assert_eq!(r1.state, StepState::Ok);
    // The sub-agent: after the second words, before the last; its own step carries none.
    let (a2, ag) = find("toolu_ag");
    let at2 = ag.text_at.expect("a sub-agent carries textAt");
    let b2 = before(&a2.text, at2);
    assert!(b2.contains("Three places read it."), "{b2:?}");
    assert!(!b2.contains("All three came back."), "{b2:?}");
    let (_, kid) = find("toolu_s1");
    assert_eq!(kid.parent.as_deref(), Some("toolu_ag"));
    assert_eq!(kid.text_at, None, "a sub-agent's own step carries no textAt");
    // The steps of each part never point past that part's words.
    for a in &parts {
        let n = a.text.encode_utf16().count() as u32;
        for st in &a.steps {
            if let Some(at) = st.text_at {
                assert!(at <= n, "{} at {at} past {n} units of {:?}", st.id, a.text);
            }
        }
    }
}

/// `textAt` goes over the wire as `textAt`, and a step without it (a reply kept before round 24) reads as none.
#[test]
fn text_at_is_camel_case_and_optional() {
    let mut st = Step::new("s1".into(), StepKind::Read, 1);
    assert!(!serde_json::to_string(&st).unwrap().contains("textAt"));
    st.text_at = Some(12);
    let v: Value = serde_json::to_value(&st).unwrap();
    assert_eq!(v["textAt"], 12);
    let old: Step = serde_json::from_value(json!({"id":"s2","kind":"run","state":"ok","startedAt":5})).unwrap();
    assert_eq!(old.text_at, None);
}
