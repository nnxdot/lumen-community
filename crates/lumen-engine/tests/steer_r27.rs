//! r27-steer (Sam's 90): "'Send now' (Steering) doesn't work". A message queued while Claude Code works, then its
//! Send now key: it goes into the working reply (marked steered in) and leaves the queue; the answer is never
//! "Queued". Against the stand-in only; no real Claude Code is ever started.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const S: &str = "sess-steer27";

fn init() -> Value {
    json!({"out": {"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":["Bash"]}})
}
fn text_start() -> Value {
    json!({"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}})
}
fn delta(t: &str) -> Value {
    json!({"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}}}})
}
fn result_ok() -> Value {
    json!({"out": {"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done","total_cost_usd":0.01}})
}
fn interrupted() -> Value {
    json!({"out": {"type":"result","subtype":"error_during_execution","is_error":true,"session_id":S}})
}
fn expect(w: &str) -> Value {
    json!({"expect": w})
}
fn bash_open() -> Value {
    json!({"out": {"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_1","name":"Bash","input":{"command":"npm test","description":"Run the tests"}}]}}})
}
fn bash_done() -> Value {
    json!({"out": {"type":"user","session_id":S,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_1","content":"ok","is_error":false}]}}})
}

async fn setup() -> (StandIn, Harness) {
    let tmp = TempDir::new("steer27");
    let standin = StandIn::new(tmp.path(), &["claude"]);
    standin.script("claude", json!({"version": "2.1.40 (Claude Code)", "runs": []}));
    let h = Harness::with_agents(&standin, tmp).await;
    (standin, h)
}

fn claude(text: &str) -> ThreadCreateParams {
    let mut p = create(None, Access::AcceptEdits, text);
    p.agent_id = "claude".into();
    p
}

fn stdin(s: &StandIn) -> Vec<String> {
    s.log("claude").iter().filter_map(|e| e["stdin"].as_str().map(str::to_string)).collect()
}

/// Queues her message with a plain Send and returns its queued id.
async fn queue_one(c: &lumen_client::Client, tid: &str, text: &str) -> Id {
    assert!(c.send(tid, text).await.unwrap(), "queued while it works");
    let d = c.open_thread(tid).await.unwrap();
    d.queue.iter().find(|q| q.text == text).expect("in the queue").id.clone()
}

/// Her picture: Claude Code runs a command; her queued message's Send now goes in (no interrupt: the command is not
/// cut), it leaves the queue, and it is read at the command's end.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn send_now_on_a_queued_message_during_a_command_goes_in() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    s.script(
        "claude",
        json!({"version": "2.1.40", "runs": [[
            init(), expect("\"subtype\":\"initialize\""), expect("run the tests"),
            bash_open(), expect("also lint"), bash_done(),
            text_start(), delta("Tests pass; linting too."), result_ok(), {"waitEof": true}
        ]]}),
    );
    let tid = c.create_thread(claude("run the tests")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Step(st) if st.thread_id == tid && st.step.state == StepState::Running)).await;
    let qid = queue_one(&c, &tid, "also lint").await;
    let r = c.call::<ThreadSendNow>(ThreadSendNowParams { id: tid.clone(), queued_id: qid, stop: false }).await.unwrap();
    assert!(!r.queued, "Send now took it into the reply");
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    let d = c.open_thread(&tid).await.unwrap();
    assert!(d.queue.is_empty(), "{:?}", d.queue);
    assert!(d.entries.iter().any(|e| matches!(e, Entry::User(u) if u.text == "also lint" && u.steered.is_some() && u.unread.is_none())));
    assert!(!stdin(&s).iter().any(|l| l.contains("\"interrupt\"")), "{:?}", stdin(&s));
}

/// While it writes: Send now interrupts the reply and her words are its next turn in the same run.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn send_now_on_a_queued_message_while_it_writes_changes_its_course() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    s.script(
        "claude",
        json!({"version": "2.1.40", "runs": [[
            init(), expect("\"subtype\":\"initialize\""), expect("write something long"),
            text_start(), delta("Once upon a time, a long story began."),
            expect("\"subtype\":\"interrupt\""), interrupted(),
            expect("stop that"), {"sleep": 200},
            text_start(), delta("Stopped."), result_ok(), {"waitEof": true}
        ]]}),
    );
    let tid = c.create_thread(claude("write something long")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("long story began"))).await;
    let qid = queue_one(&c, &tid, "stop that").await;
    let r = c.call::<ThreadSendNow>(ThreadSendNowParams { id: tid.clone(), queued_id: qid, stop: false }).await.unwrap();
    assert!(!r.queued, "Send now took it into the reply");
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    let d = c.open_thread(&tid).await.unwrap();
    assert!(d.queue.is_empty());
    assert!(d.entries.iter().any(|e| matches!(e, Entry::Agent(a) if a.text.contains("Stopped."))));
}

/// Her case as the code shows it: a message with a picture (and a file), queued while Claude Code runs a command.
/// Before, its Send now always answered "Queued" ("reads it when this reply ends") and nothing happened. Now it goes
/// into the reply: her words with the file named, the picture as an image, marked steered in with its attachments,
/// and the queue empties.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn send_now_on_a_queued_message_with_a_picture_goes_in() {
    let (s, h) = setup().await;
    let (c, snap, mut ev) = h.client_for("claude").await;
    assert!(snap.engine.features.iter().any(|f| f == "steer-files"), "the app is told");
    s.script(
        "claude",
        json!({"version": "2.1.40", "runs": [[
            init(), expect("\"subtype\":\"initialize\""), expect("run the tests"),
            bash_open(), expect("look at this"), bash_done(),
            text_start(), delta("Seen the picture."), result_ok(), {"waitEof": true}
        ]]}),
    );
    let tid = c.create_thread(claude("run the tests")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Step(st) if st.thread_id == tid && st.step.state == StepState::Running)).await;
    let png = h.tmp.path().join("shot.png");
    std::fs::write(&png, [137u8, 80, 78, 71, 13, 10, 26, 10]).unwrap();
    let pic = c
        .call::<AttachmentFromPath>(AttachmentFromPathParams { path: png.to_string_lossy().into_owned() })
        .await
        .unwrap()
        .attachment;
    let txt = h.tmp.path().join("notes.txt");
    std::fs::write(&txt, "notes\n").unwrap();
    let file = c
        .call::<AttachmentFromPath>(AttachmentFromPathParams { path: txt.to_string_lossy().into_owned() })
        .await
        .unwrap()
        .attachment;
    let r = c
        .call::<ThreadSend>(ThreadSendParams {
            id: tid.clone(),
            text: "look at this".into(),
            attachments: Some(vec![pic.id.clone(), file.id.clone()]),
            at: None,
            mentions: None,
        })
        .await
        .unwrap();
    assert!(r.queued, "a plain send while it works is queued");
    let qid = c.open_thread(&tid).await.unwrap().queue[0].id.clone();
    let r = c.call::<ThreadSendNow>(ThreadSendNowParams { id: tid.clone(), queued_id: qid, stop: false }).await.unwrap();
    assert!(!r.queued, "Send now took it into the reply");
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    let d = c.open_thread(&tid).await.unwrap();
    assert!(d.queue.is_empty());
    let u = d
        .entries
        .iter()
        .find_map(|e| match e {
            Entry::User(u) if u.text == "look at this" => Some(u.clone()),
            _ => None,
        })
        .expect("her message");
    assert!(u.steered.is_some());
    assert_eq!(u.attachments.as_ref().map(Vec::len), Some(2), "{u:?}");
    // What Claude Code was given: her words with the file named, and the picture as an image.
    let sent: Vec<Value> = s.stdin("claude").into_iter().filter(|m| m["type"] == "user").collect();
    let steer = sent.iter().find(|m| m.to_string().contains("look at this")).expect("her message in its input");
    let content = steer["message"]["content"].as_array().unwrap();
    assert!(content[0]["text"].as_str().unwrap().contains("notes.txt"), "{content:?}");
    assert!(!content[0]["text"].as_str().unwrap().contains("shot.png"), "the picture goes as an image");
    assert!(content.iter().any(|b| b["type"] == "image"), "{content:?}");
    assert!(!stdin(&s).iter().any(|l| l.contains("\"interrupt\"")));
}
