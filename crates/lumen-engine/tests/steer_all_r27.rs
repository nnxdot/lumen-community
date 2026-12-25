//! r27-steer, second task (Sam's 97 and 98). 97: an agent that can't take words mid-reply (an ACP agent, as Cursor,
//! Antigravity, Muse and Devin are) is steered as T3 Code steers one by interrupt and restart: its reply ends quietly
//! where it stands (no Stop notice, nothing stopped in the shell) and the same session goes on with her words, marked
//! steered in. Where it has no session to go on in yet, the message waits for the reply's end. 98: a thread's agent
//! tells a helper something while it works (`steer_helper`), shown as a quiet step under the helper's card. Against
//! the stand-ins and the built-in demo agent only; no real agent is ever started.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn update(u: Value) -> Value {
    json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "acp_1", "update": u}}})
}
fn said(t: &str) -> Value {
    update(json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": t}}))
}

async fn setup() -> (StandIn, Harness) {
    let tmp = TempDir::new("steer-all-r27");
    let standin = StandIn::new(tmp.path(), &["myagent"]);
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let cmd = standin.dir.join("myagent");
    std::fs::write(
        home.join("acp-agents.json"),
        json!([{"id": "test", "name": "Test Agent", "command": cmd.to_string_lossy(), "arguments": ["--acp"]}]).to_string(),
    )
    .unwrap();
    standin.script("myagent", json!({"runs": []}));
    let h = Harness::with_agents(&standin, tmp).await;
    (standin, h)
}

fn acp(text: &str) -> ThreadCreateParams {
    let mut p = create(None, Access::Auto, text);
    p.agent_id = "acp:test".into();
    p
}

fn stdin(s: &StandIn) -> Vec<String> {
    s.log("myagent").iter().filter_map(|e| e["stdin"].as_str().map(str::to_string)).collect()
}

async fn queue_one(c: &lumen_client::Client, tid: &str, text: &str) -> Id {
    assert!(c.send(tid, text).await.unwrap(), "queued while it works");
    let d = c.open_thread(tid).await.unwrap();
    d.queue.iter().find(|q| q.text == text).expect("in the queue").id.clone()
}

/// Sam's picture (her/97-stop-and-send.png): a queued "ho are yiu" under a working reply. Its Send now steers the
/// agent that can't be told mid-reply: the reply ends quietly where it stands and goes on in the same session.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn send_now_steers_an_agent_without_mid_reply_input_by_carrying_its_session_on() {
    let (s, h) = setup().await;
    let (c, snap, mut ev) = h.client_for("acp:test").await;
    assert!(snap.engine.features.iter().any(|f| f == "steer-all"), "{:?}", snap.engine.features);
    assert!(
        !snap.agents.iter().find(|a| a.id == "acp:test").unwrap().can.contains(&AgentAbility::Steer),
        "an agent that can't be told mid-reply"
    );
    s.script(
        "myagent",
        json!({"runs": [
            [
                {"expect": "\"method\":\"initialize\"", "reply": {"agentCapabilities": {"loadSession": true}, "authMethods": []}},
                {"expect": "\"method\":\"session/new\"", "reply": {"sessionId": "acp_1"}},
                {"expect": "\"method\":\"session/prompt\""},
                said("Looking through the files first."),
                {"expect": "\"method\":\"session/cancel\""},
                {"waitEof": true}
            ],
            [
                {"expect": "\"method\":\"initialize\"", "reply": {"agentCapabilities": {"loadSession": true}, "authMethods": []}},
                {"expect": "\"method\":\"session/load\"", "reply": {}},
                {"expect": "ho are yiu", "reply": {"stopReason": "end_turn"}},
                {"waitEof": true}
            ]
        ]}),
    );
    let tid = c.create_thread(acp("tidy the readme")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(x) if x.thread_id == tid)).await;
    let qid = queue_one(&c, &tid, "ho are yiu").await;

    let r: ThreadSendReply = c.call::<ThreadSendNow>(ThreadSendNowParams { id: tid.clone(), queued_id: qid, stop: false }).await.unwrap();
    assert!(!r.queued, "steered, never queued for the reply's end");
    ev.until_idle(&tid).await;

    let d = c.open_thread(&tid).await.unwrap();
    assert!(d.queue.is_empty(), "it left the queue: {:?}", d.queue);
    // No Stop notice, no stopped reply: the part before her words goes on below them.
    assert!(!d.entries.iter().any(|e| matches!(e, Entry::Notice(n) if n.notice == Notice::Stopped)), "{:?}", d.entries);
    let i = d
        .entries
        .iter()
        .position(|e| matches!(e, Entry::User(u) if u.text == "ho are yiu"))
        .expect("her words in the thread");
    let Entry::User(u) = &d.entries[i] else { unreachable!() };
    assert!(u.steered.is_some(), "marked steered in: {u:?}");
    let before = d.entries[..i].iter().rev().find_map(|e| match e {
        Entry::Agent(a) => Some(a.clone()),
        _ => None,
    });
    let before = before.expect("the reply before her words");
    assert_eq!(before.state, AgentEntryState::Done, "ended quietly, not stopped: {before:?}");
    assert!(before.goes_on, "it goes on below her words");
    assert!(before.text.contains("Looking through the files first."), "what it said is kept");
    assert!(d.entries[i + 1..].iter().any(|e| matches!(e, Entry::Agent(_))), "the reply goes on after her words");
    assert_ne!(d.shell.attention.kind, AttentionKind::Stopped);

    // The same session, resumed, with her words and why its reply stopped.
    let lines = stdin(&s);
    assert!(lines.iter().any(|l| l.contains("session/load") && l.contains("acp_1")), "{lines:#?}");
    let prompt = lines.iter().rev().find(|l| l.contains("session/prompt")).unwrap();
    assert!(prompt.contains("ho are yiu") && prompt.contains("your reply stopped where it stood"), "{prompt}");
    assert!(!lines.iter().filter(|l| l.contains("session/new")).nth(1).is_some(), "never a new session: {lines:#?}");
}

/// Where the agent has no session to go on in yet (it hasn't said one), the message waits for the reply's end, and
/// the answer says it was queued (the app's quiet line says why).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_with_no_session_yet_gets_it_at_the_reply_s_end() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("acp:test").await;
    s.script(
        "myagent",
        json!({"runs": [[
            {"expect": "\"method\":\"initialize\"", "reply": {"agentCapabilities": {"loadSession": true}, "authMethods": []}},
            {"expect": "\"method\":\"session/new\""},
            {"sleep": 4000},
            {"waitEof": true}
        ]]}),
    );
    let tid = c.create_thread(acp("tidy the readme")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.run == RunState::Working)).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let qid = queue_one(&c, &tid, "also the changelog").await;
    let r: ThreadSendReply =
        c.call::<ThreadSendNow>(ThreadSendNowParams { id: tid.clone(), queued_id: qid.clone(), stop: false }).await.unwrap();
    assert!(r.queued, "nothing to carry on yet: it waits");
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(d.queue.first().map(|q| q.id.as_str()), Some(qid.as_str()), "first in the queue");
    assert_eq!(d.shell.run, RunState::Working, "the reply was not stopped");
    assert!(!d.entries.iter().any(|e| matches!(e, Entry::Notice(n) if n.notice == Notice::Stopped)));
    c.call::<ThreadStop>(IdParams { id: tid.clone() }).await.unwrap();
}

fn calls(lines: &[Value]) -> String {
    lines.iter().map(|v| format!("tool: {} {}", v["name"].as_str().unwrap(), v["args"])).collect::<Vec<_>>().join("\n")
}

/// 98: the main agent tells its helper something while it works: it goes in (the demo agent takes words mid-reply),
/// the helper's thread shows it steered in, the tool says so, and the caller's reply has a quiet line under the
/// helper's card.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_main_agent_steers_its_helper() {
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    // The helper's job picks the demo agent's slow script; the caller's own text is written escaped.
    let text = format!(
        "{}\n{}",
        r#"tool: spawn_agent {"text": "a slow job", "access": "auto"}"#,
        calls(&[json!({"name": "steer_helper", "args": {"helperId": "$helper", "text": "Only look in src/ please."}})])
    );
    let tid = c.create_thread(create(None, Access::FullAccess, &text)).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    // The Demo agent's reply streams on long after its calls: the tool's answer and the told step are enough.
    let mut reply = None;
    for _ in 0..100 {
        let d = c.open_thread(&tid).await.unwrap();
        if let Some(r) = whole_reply_in(&d.entries).filter(|r| r.text.contains("**steer_helper**: Told: ") && r.steps.iter().any(|s| s.told.is_some())) {
            reply = Some(r);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }
    let reply = reply.expect("the tool answered and the told step is in the reply");
    let card = reply.steps.iter().find(|s| s.thread.is_some()).expect("the helper's card").clone();
    let hid = card.thread.clone().unwrap();
    let told = reply.steps.iter().find(|s| s.told.is_some()).expect("the told line");
    assert_eq!(told.told.as_deref(), Some(hid.as_str()));
    assert_eq!(told.parent.as_deref(), Some(card.id.as_str()), "under the helper's card");
    assert_eq!(told.detail.as_deref(), Some("Only look in src/ please."));
    assert_eq!(told.state, StepState::Ok);

    let hd = c.open_thread(&hid).await.unwrap();
    let u = hd
        .entries
        .iter()
        .find_map(|e| match e {
            Entry::User(u) if u.text.contains("Only look in src/ please.") => Some(u.clone()),
            _ => None,
        })
        .expect("the helper has the words");
    assert!(u.steered.is_some(), "steered into its work: {u:?}");
    assert!(u.text.starts_with("From the thread"), "it says who it is from: {}", u.text);
    c.call::<ThreadStop>(IdParams { id: hid }).await.unwrap();
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();
}

/// 98: only its own helpers: another thread is refused and nothing is sent.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn only_its_own_helpers_are_steered() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let other = c.create_thread(create(None, Access::FullAccess, "a slow job")).await.unwrap();
    let text = calls(&[json!({"name": "steer_helper", "args": {"helperId": other, "text": "Stop that."}})]);
    let tid = c.create_thread(create(None, Access::FullAccess, &text)).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    let d = c.open_thread(&tid).await.unwrap();
    let reply = whole_reply_in(&d.entries).unwrap();
    assert!(reply.text.contains("not one of your helpers"), "{}", reply.text);
    assert!(!reply.steps.iter().any(|s| s.told.is_some()));
    let od = c.open_thread(&other).await.unwrap();
    assert!(!od.entries.iter().any(|e| matches!(e, Entry::User(u) if u.text.contains("Stop that."))));
    c.call::<ThreadStop>(IdParams { id: other }).await.unwrap();
}
