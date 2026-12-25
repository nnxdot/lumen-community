//! r24-steer, against the stand-ins only (no real Claude Code or Codex is ever started).
//!
//! Item 9: a message steered in before the turn's first real line never interrupts it. Sam sent "hi", then "how are
//! you" at once; Claude Code answered only the second and never had the first: the steer's interrupt came before its
//! first model call. Now both go in, in order, and Claude Code's next turn (the second message) is read in the same
//! run, its input kept open for it. A steer once it has begun (a thought, words, a tool call) still interrupts it.
//!
//! Item 2: a message reaches the main agent while any of its helpers work: a plain Send while Claude Code writes beside
//! a command it left running goes in at once with no interrupt (the command keeps running), and Codex held for its own
//! sub-agent takes her words as its next turn while the sub-agent keeps working.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const S: &str = "sess-steer24";

fn out(v: Value) -> Value {
    json!({ "out": v })
}
fn init() -> Value {
    out(json!({"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":["Bash"]}))
}
fn message_start() -> Value {
    out(json!({"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"message_start","message":{"id":"msg","role":"assistant","content":[]}}}))
}
fn block(kind: &str) -> Value {
    let b = if kind == "thinking" { json!({"type":"thinking","thinking":""}) } else { json!({"type":"text","text":""}) };
    out(json!({"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":b}}))
}
fn delta(t: &str) -> Value {
    out(json!({"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}}}))
}
fn result_ok() -> Value {
    out(json!({"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done","total_cost_usd":0.01}))
}
fn interrupted() -> Value {
    out(json!({"type":"result","subtype":"error_during_execution","is_error":true,"session_id":S}))
}
fn assistant(content: Value) -> Value {
    out(json!({"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","model":"claude-opus-5-5","content":content}}))
}
fn result_of(id: &str, content: &str, extra: Value) -> Value {
    out(json!({"type":"user","session_id":S,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":content}]},"tool_use_result":extra}))
}
fn expect(w: &str) -> Value {
    json!({ "expect": w })
}

async fn setup(names: &[&str]) -> (StandIn, Harness) {
    let tmp = TempDir::new("steer24");
    let standin = StandIn::new(tmp.path(), names);
    for n in names {
        standin.script(n, json!({"version": "1.0.0", "runs": []}));
    }
    let h = Harness::with_agents(&standin, tmp).await;
    (standin, h)
}

fn thread(agent: &str, text: &str) -> ThreadCreateParams {
    let mut p = create(None, Access::AcceptEdits, text);
    p.agent_id = agent.into();
    p
}

/// What went into the stand-in's input, line by line.
fn stdin_lines(s: &StandIn, name: &str) -> Vec<String> {
    s.log(name).iter().filter_map(|e| e["stdin"].as_str().map(str::to_string)).collect()
}

/// The entries in order as short lines: hers marked when steered in.
async fn told(c: &lumen_client::Client, tid: &str) -> Vec<String> {
    c.open_thread(tid)
        .await
        .unwrap()
        .entries
        .iter()
        .filter_map(|e| match e {
            Entry::User(u) => Some(format!("you{}: {}", if u.steered.is_some() { "(steered)" } else { "" }, u.text)),
            Entry::Agent(a) => Some(format!("agent: {}", a.text.trim())),
            _ => None,
        })
        .collect()
}

/// Her message's `unread` marks as they came.
fn unread_marks(evs: &[Event], text: &str) -> Vec<Option<bool>> {
    evs.iter()
        .filter_map(|e| match e {
            Event::Entry(x) => match &x.entry {
                Entry::User(u) if u.text == text => Some(u.unread),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// Item 9, Sam's case (her-fast-steer.png): her first message, then a second steered in before Claude Code has said a
/// word. No interrupt goes in; both messages go into its input in order; the turn's own message is answered, and the
/// second is its next turn in the same run (its input kept open for it past LINGER), marked unread until read.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_steer_before_the_first_line_never_interrupts_and_both_messages_are_read() {
    let (s, h) = setup(&["claude"]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    s.script(
        "claude",
        json!({"version": "2.1.40", "runs": [[
            init(), expect("\"subtype\":\"initialize\""), expect("hi, Sam here"),
            // Nothing of its own yet when her second message comes.
            expect("how are you"),
            message_start(), block("text"), delta("Hi Sam!"), result_ok(),
            // Its next turn, for the second message, begins later than LINGER (5 s) after the first result: a run that
            // closed its input at that result would have let it go unread.
            {"sleep": 5600},
            message_start(), block("text"), delta("I'm good, thanks."), result_ok(), {"waitEof": true}
        ]]}),
    );
    let tid = c.create_thread(thread("claude", "hi, Sam here")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.run == RunState::Working)).await;
    let r = c.call::<ThreadSteer>(ThreadSteerParams { id: tid.clone(), text: "how are you".into() }).await.unwrap();
    assert!(!r.queued, "it went into its input");
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    // No interrupt, and both messages went in, in order.
    let ins = stdin_lines(&s, "claude");
    assert!(!ins.iter().any(|l| l.contains("\"interrupt\"")), "{ins:?}");
    let first = ins.iter().position(|l| l.contains("hi, Sam here")).expect("the first message");
    let second = ins.iter().position(|l| l.contains("how are you")).expect("the second message");
    assert!(first < second, "{ins:?}");
    // Both are hers in the thread, in order: the first the turn's own, the second marked as steered in.
    let l = told(&c, &tid).await;
    let a = l.iter().position(|x| x == "you: hi, Sam here").unwrap_or_else(|| panic!("{l:?}"));
    let b = l.iter().position(|x| x == "you(steered): how are you").unwrap_or_else(|| panic!("{l:?}"));
    assert!(a < b, "{l:?}");
    // What came after the second message, its answer too, is below it; the second turn was read in this run.
    assert!(l[b + 1..].iter().any(|x| x.contains("I'm good, thanks.")), "{l:?}");
    // In its input and not read until a model call of its own could read it: then marked taken.
    let marks = unread_marks(&evs, "how are you");
    assert_eq!((marks.first(), marks.last()), (Some(&Some(true)), Some(&None)), "{marks:?}");
}

/// Item 9: once the turn has begun (here a thought), a steer still interrupts it as r17-steer does, so it changes
/// course now.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_steer_after_its_first_line_still_interrupts() {
    let (s, h) = setup(&["claude"]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    s.script(
        "claude",
        json!({"version": "2.1.40", "runs": [[
            init(), expect("\"subtype\":\"initialize\""), expect("think it over"),
            message_start(), block("thinking"),
            expect("\"subtype\":\"interrupt\""), interrupted(),
            expect("never mind"), {"sleep": 200},
            message_start(), block("text"), delta("OK, stopped."), result_ok(), {"waitEof": true}
        ]]}),
    );
    let tid = c.create_thread(thread("claude", "think it over")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Step(x) if x.thread_id == tid && x.step.kind == StepKind::Think)).await;
    let r = c.call::<ThreadSteer>(ThreadSteerParams { id: tid.clone(), text: "never mind".into() }).await.unwrap();
    assert!(!r.queued);
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    let ins = stdin_lines(&s, "claude");
    let i = ins.iter().position(|l| l.contains("\"interrupt\"")).expect("an interrupt");
    let w = ins.iter().position(|l| l.contains("never mind")).expect("her words");
    assert!(i < w, "{ins:?}");
    let l = told(&c, &tid).await;
    let b = l.iter().position(|x| x == "you(steered): never mind").unwrap_or_else(|| panic!("{l:?}"));
    assert!(l[b + 1..].iter().any(|x| x.contains("OK, stopped.")), "{l:?}");
}

/// Item 2: a plain Send while Claude Code writes beside a command it left running in the background goes in at once
/// (not queued for the reply's end), with no interrupt: the command keeps running and ends well; Claude Code reads the
/// message with its next turn, held open for its helper.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_message_while_it_writes_beside_a_background_command_goes_in_without_cutting_anything() {
    let (s, h) = setup(&["claude"]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    s.script(
        "claude",
        json!({"version": "2.1.40", "runs": [[
            init(), expect("\"subtype\":\"initialize\""), expect("start the dev server"),
            message_start(),
            assistant(json!([{"type":"tool_use","id":"toolu_dev","name":"Bash","input":{"command":"npm run dev","description":"Start the dev server","run_in_background":true}}])),
            result_of("toolu_dev", "Command running in background with ID: bg1", json!({"backgroundTaskId":"bg1"})),
            message_start(), block("text"), delta("The server is starting. "),
            expect("is it up yet"),
            delta("I'll check it next."), result_ok(),
            {"sleep": 300},
            message_start(), block("text"), delta("Yes, it is up on port 5173."),
            out(json!({"type":"system","subtype":"task_notification","task_id":"bg1","status":"completed","summary":"Background command \"npm run dev\" completed (exit code 0)"})),
            result_ok(), {"waitEof": true}
        ]]}),
    );
    let tid = c.create_thread(thread("claude", "start the dev server")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    // It writes beside its command: not only waiting, so the old rule would have queued her message.
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("The server is starting"))).await;
    assert!(!c.send(&tid, "is it up yet").await.unwrap(), "not queued for the reply's end");
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    assert!(!stdin_lines(&s, "claude").iter().any(|l| l.contains("\"interrupt\"")), "nothing is cut");
    let marks = unread_marks(&evs, "is it up yet");
    assert_eq!((marks.first(), marks.last()), (Some(&Some(true)), Some(&None)), "{marks:?}");
    let es = c.open_thread(&tid).await.unwrap().entries;
    let dev = es
        .iter()
        .filter_map(|e| if let Entry::Agent(a) = e { Some(a.steps.clone()) } else { None })
        .flatten()
        .find(|s| s.id == "toolu_dev")
        .expect("the command's step");
    assert_eq!((dev.background, dev.state), (true, StepState::Ok), "the command kept running and ended well");
    let l = told(&c, &tid).await;
    let b = l.iter().position(|x| x == "you(steered): is it up yet").unwrap_or_else(|| panic!("{l:?}"));
    assert!(l[b + 1..].iter().any(|x| x.contains("Yes, it is up")), "{l:?}");
}

fn note(thread: &str, method: &str, params: Value) -> Value {
    let mut p = params;
    p["threadId"] = json!(thread);
    json!({"out": {"method": method, "params": p}})
}

/// Item 2, Codex: its turn has ended and it is held for its own sub-agent. Her message starts its next turn on the
/// same thread at once (`turn/start`, never queued for the sub-agent's end), the sub-agent keeps working and hands
/// back well, and the run ends once it has.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn codex_held_for_its_sub_agent_takes_a_message_as_its_next_turn() {
    let (s, h) = setup(&["codex"]).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let run = json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}},
        {"expect": "\"method\":\"initialized\""},
        {"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}},
        {"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}},
        note("thr_1", "turn/started", json!({"turn": {"id": "turn_1"}})),
        note("thr_1", "item/completed", json!({"item": {"type": "collabAgentToolCall", "id": "c1", "tool": "spawnAgent", "receiverThreadIds": ["thr_kid"], "prompt": "Write PagedListTest", "agentsStates": {"thr_kid": {"status": "running"}}}})),
        note("thr_kid", "turn/started", json!({"turn": {"id": "turn_k"}})),
        note("thr_1", "item/agentMessage/delta", json!({"itemId": "m1", "delta": "I started a helper."})),
        note("thr_1", "turn/completed", json!({"turn": {"id": "turn_1", "status": "completed"}})),
        // Held: her words come as a new turn on the lead's thread.
        {"expect": "how is the helper doing", "reply": {"turn": {"id": "turn_2"}}},
        note("thr_1", "turn/started", json!({"turn": {"id": "turn_2"}})),
        note("thr_1", "item/agentMessage/delta", json!({"itemId": "m2", "delta": "It is still writing the test."})),
        note("thr_1", "turn/completed", json!({"turn": {"id": "turn_2", "status": "completed"}})),
        {"sleep": 300},
        note("thr_kid", "item/completed", json!({"item": {"type": "agentMessage", "id": "x2", "text": "The test passes."}})),
        note("thr_kid", "turn/completed", json!({"turn": {"id": "turn_k", "status": "completed"}})),
        {"waitEof": true}
    ]);
    s.script("codex", json!({"version": "codex-cli 0.98.0", "runs": [run]}));
    let tid = c.create_thread(thread("codex", "test it")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.waiting_on.as_ref().is_some_and(|w| w.agents == 1))).await;
    assert!(!c.send(&tid, "how is the helper doing").await.unwrap(), "goes to Codex now");
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    let ins = stdin_lines(&s, "codex");
    assert_eq!(ins.iter().filter(|l| l.contains("\"method\":\"turn/start\"")).count(), 2, "{ins:?}");
    assert!(!ins.iter().any(|l| l.contains("turn/interrupt")), "{ins:?}");
    let l = told(&c, &tid).await;
    let b = l.iter().position(|x| x == "you(steered): how is the helper doing").unwrap_or_else(|| panic!("{l:?}"));
    assert!(l[b + 1..].iter().any(|x| x.contains("It is still writing the test.")), "{l:?}");
    let es = c.open_thread(&tid).await.unwrap().entries;
    let kid = es
        .iter()
        .filter_map(|e| if let Entry::Agent(a) = e { Some(a.steps.clone()) } else { None })
        .flatten()
        .find(|s| s.kind == StepKind::Agent)
        .expect("the sub-agent's card");
    assert_eq!((kid.state, kid.answer.as_deref()), (StepState::Ok, Some("The test passes.")), "it kept working");
}
