//! r17-steer: a message sent into a working Claude Code reply changes its course. Claude Code reads a message sent
//! while it writes only once its reply ends, so the driver interrupts it first (its own `interrupt` control request)
//! and the message is its next turn in the same run; in a tool call of its own it reads it at the call's end, and
//! nothing is interrupted. Against the stand-in only; no real Claude Code is ever started.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const S: &str = "sess-steer";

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

async fn setup() -> (StandIn, Harness) {
    let tmp = TempDir::new("steer17");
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

/// Sam's case (picture 31): "hi can you write something long", then "hey nvm don't" while it writes. The story stops,
/// her words show marked as steered in, and what it says to them goes on below them.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_steer_while_it_writes_interrupts_it_and_it_changes_course() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    s.script(
        "claude",
        json!({"version": "2.1.40", "runs": [[
            init(), expect("\"subtype\":\"initialize\""), expect("write something long"),
            text_start(), delta("Once upon a time, a long story began."),
            // It writes on until it is interrupted: a driver that only wrote her words would hang here.
            expect("\"subtype\":\"interrupt\""), interrupted(),
            expect("hey nvm don't"), {"sleep": 200},
            text_start(), delta("OK, I stopped the story."), result_ok(), {"waitEof": true}
        ]]}),
    );
    let tid = c.create_thread(claude("hi can you write something long")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("long story began"))).await;
    let r = c.call::<ThreadSteer>(ThreadSteerParams { id: tid.clone(), text: "hey nvm don't".into() }).await.unwrap();
    assert!(!r.queued, "it took it");
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done, "the steered turn's own result ends it well");
    let es = c.open_thread(&tid).await.unwrap().entries;
    let you = es.iter().position(|e| matches!(e, Entry::User(u) if u.text == "hey nvm don't")).expect("her words");
    let Entry::User(u) = &es[you] else { unreachable!() };
    assert!(u.steered.is_some(), "marked as steered in");
    let Entry::Agent(before) = &es[you - 1] else { panic!("{es:?}") };
    assert!(before.text.contains("long story began") && !before.text.contains("stopped"), "{:?}", before.text);
    let Entry::Agent(after) = &es[you + 1] else { panic!("{es:?}") };
    assert!(after.text.contains("OK, I stopped the story."), "{:?}", after.text);
    // The first message started the turn of its own: no mark.
    assert!(es.iter().any(|e| matches!(e, Entry::User(u) if u.text.contains("write something long") && u.steered.is_none())));
    // Into its input: the interrupt first, then her words.
    let ins = stdin(&s);
    let i = ins.iter().position(|l| l.contains("\"interrupt\"")).expect("interrupt sent");
    let w = ins.iter().position(|l| l.contains("hey nvm don't")).expect("words sent");
    assert!(i < w, "{ins:?}");
}

/// In a tool call of its own it reads a message at the call's end: no interrupt, the command is not cut.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_steer_during_its_tool_call_goes_in_without_an_interrupt() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let tool = json!({"out": {"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_1","name":"Bash","input":{"command":"npm test","description":"Run the tests"}}]}}});
    let done = json!({"out": {"type":"user","session_id":S,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_1","content":"ok","is_error":false}]}}});
    s.script(
        "claude",
        json!({"version": "2.1.40", "runs": [[
            init(), expect("\"subtype\":\"initialize\""), expect("run the tests"),
            tool, expect("also lint"), done,
            text_start(), delta("Tests pass; linting too."), result_ok(), {"waitEof": true}
        ]]}),
    );
    let tid = c.create_thread(claude("run the tests")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Step(st) if st.thread_id == tid && st.step.state == StepState::Running)).await;
    let r = c.call::<ThreadSteer>(ThreadSteerParams { id: tid.clone(), text: "also lint".into() }).await.unwrap();
    assert!(!r.queued);
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    assert!(!stdin(&s).iter().any(|l| l.contains("\"interrupt\"")), "{:?}", stdin(&s));
    // It had her words in its input until the call ended: marked unread, then read.
    let marks: Vec<Option<bool>> = evs
        .iter()
        .filter_map(|e| match e {
            Event::Entry(x) => match &x.entry {
                Entry::User(u) if u.text == "also lint" => Some(u.unread),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(marks.first(), Some(&Some(true)), "{marks:?}");
    assert_eq!(marks.last(), Some(&None), "{marks:?}");
}

/// Sent with plain Send while it works, a message waits in the queue (the queued bubble with Send now, Edit, Remove)
/// and goes as the next turn when this one ends; nothing goes into the running program.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_plain_send_while_it_works_is_queued_and_goes_next() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    s.script(
        "claude",
        json!({"version": "2.1.40", "runs": [
            [init(), expect("\"subtype\":\"initialize\""), expect("first job"), text_start(), delta("Working on it."), {"sleep": 800}, result_ok(), {"waitEof": true}],
            [init(), expect("\"subtype\":\"initialize\""), expect("second job"), text_start(), delta("Second done."), result_ok(), {"waitEof": true}]
        ]}),
    );
    let tid = c.create_thread(claude("first job")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("Working on it"))).await;
    assert!(c.send(&tid, "second job").await.unwrap(), "queued while it works");
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("Second done"))).await;
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    let es = c.open_thread(&tid).await.unwrap().entries;
    assert!(es.iter().any(|e| matches!(e, Entry::User(u) if u.text == "second job" && u.steered.is_none())));
    assert!(!stdin(&s).iter().any(|l| l.contains("\"interrupt\"")));
}

fn message_start() -> Value {
    json!({"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"message_start","message":{"id":"msg_2","role":"assistant","content":[]}}}})
}
fn task_open() -> Value {
    json!({"out": {"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_task","name":"Task","input":{"subagent_type":"general-purpose","description":"Create an ugly Lumen test theme","prompt":"Make a theme."}}]}}})
}
/// The sub-agent's own tool call `n` and its result: Claude Code's events with `parent_tool_use_id` set to the Task.
fn sub_call(n: u32) -> [Value; 2] {
    let id = format!("toolu_sub{n}");
    [
        json!({"out": {"type":"assistant","session_id":S,"parent_tool_use_id":"toolu_task","message":{"role":"assistant","model":"claude-opus-5-5","content":[{"type":"tool_use","id":id,"name":"Grep","input":{"pattern":"lumen-theme/1"}}]}}}),
        json!({"out": {"type":"user","session_id":S,"parent_tool_use_id":"toolu_task","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":"found","is_error":false}]}}}),
    ]
}
fn task_done() -> Value {
    json!({"out": {"type":"user","session_id":S,"parent_tool_use_id":null,"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_task","content":[{"type":"text","text":"The theme is made."}],"is_error":false}]}}})
}

/// The entries in order as short lines, and her message's marks as they came.
async fn told(c: &lumen_client::Client, tid: &str) -> Vec<String> {
    c.open_thread(tid)
        .await
        .unwrap()
        .entries
        .iter()
        .filter_map(|e| match e {
            Entry::User(u) => Some(format!("you{}: {}", if u.steered.is_some() { "(steered)" } else { "" }, u.text)),
            Entry::Agent(a) => Some(format!(
                "agent[{}]: {}",
                a.steps.iter().filter(|s| s.parent.is_none()).map(|s| format!("{:?}", s.kind)).collect::<Vec<_>>().join(","),
                a.text.trim()
            )),
            _ => None,
        })
        .collect()
}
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

/// Sam (picture 37): "i cant talk to agents while theres a subagent running". Her plain Send while Claude Code waits on
/// its sub-agent goes into its input at once (never queued for the turn's end) while the sub-agent's own events go on.
/// Shape of picture 39, her real Claude Code: it reads her message only with the Task's result (its next model call);
/// until then her message says it waits to be read; what it answers goes below her words, never into the part above.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_message_while_its_sub_agent_works_goes_in_at_once_and_is_read_at_the_task_end() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let [a1, r1] = sub_call(1);
    let [a2, r2] = sub_call(2);
    s.script(
        "claude",
        json!({"version": "2.1.40", "runs": [[
            init(), expect("\"subtype\":\"initialize\""), expect("make an ugly theme"),
            text_start(), delta("I'll have a helper make it."), task_open(), a1, r1,
            // Her message reaches its input while the sub-agent works; the sub-agent goes on.
            expect("hi how are you"), a2, {"sleep": 300}, r2,
            task_done(), message_start(), text_start(), delta("I'm good, thanks! The helper made your theme."), result_ok(), {"waitEof": true}
        ]]}),
    );
    let tid = c.create_thread(claude("make an ugly theme")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    // Only waiting on its sub-agent now: her plain Send is not held for the turn's end.
    ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.waiting_on.as_ref().is_some_and(|w| w.agents == 1))).await;
    assert!(!c.send(&tid, "hi how are you? what is the agent today").await.unwrap(), "not queued");
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    let marks = unread_marks(&evs, "hi how are you? what is the agent today");
    assert_eq!((marks.first(), marks.last()), (Some(&Some(true)), Some(&None)), "unread until its next model call: {marks:?}");
    let l = told(&c, &tid).await;
    let you = l.iter().position(|x| x.starts_with("you(steered): hi how are you")).unwrap_or_else(|| panic!("{l:?}"));
    assert!(l[you - 1].contains("I'll have a helper") && !l[you - 1].contains("I'm good"), "{l:?}");
    // R17-FIX: since r17-subagents the agent's words after its sub-agent hands back go on in a part of their own
    // (R17-SUBAGENTS.md), right below the sub-agent's card, which is right below her words.
    assert!(l[you + 1].starts_with("agent[Agent]") && l[you + 2].contains("I'm good, thanks!"), "the sub-agent goes on below her words with the answer: {l:?}");
    assert!(!stdin(&s).iter().any(|x| x.contains("\"interrupt\"")), "the sub-agent is never cut");
}

/// The other shape (Claude Code answering in the running turn while its Task is still open, as a background agent
/// lets it): her words are read at its next model call, the answer comes below them while the sub-agent is still
/// running, and the sub-agent then ends well in the part below.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_answer_while_the_task_is_still_open_goes_below_her_words() {
    let (s, h) = setup().await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let [a1, r1] = sub_call(1);
    let [a2, r2] = sub_call(2);
    s.script(
        "claude",
        json!({"version": "2.1.40", "runs": [[
            init(), expect("\"subtype\":\"initialize\""), expect("make an ugly theme"),
            text_start(), delta("A helper makes it."), task_open(), a1, r1,
            expect("hi how are you"),
            message_start(), text_start(), delta("Hi! A helper is on it."),
            a2, r2, {"sleep": 200},
            task_done(), message_start(), text_start(), delta(" It is done."), result_ok(), {"waitEof": true}
        ]]}),
    );
    let tid = c.create_thread(claude("make an ugly theme")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Step(st) if st.step.parent.is_some())).await;
    let r = c.call::<ThreadSteer>(ThreadSteerParams { id: tid.clone(), text: "hi how are you".into() }).await.unwrap();
    assert!(!r.queued);
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    let l = told(&c, &tid).await;
    let you = l.iter().position(|x| x.starts_with("you(steered): hi how are you")).unwrap_or_else(|| panic!("{l:?}"));
    assert!(!l[you - 1].contains("Hi!"), "{l:?}");
    // R17-FIX: the words after the sub-agent hands back are a part of their own since r17-subagents.
    assert!(l[you + 1].starts_with("agent[Agent]") && l[you + 1].contains("Hi! A helper is on it.") && l[you + 2].contains("It is done."), "{l:?}");
    let es = c.open_thread(&tid).await.unwrap().entries;
    let at = es.iter().position(|e| matches!(e, Entry::User(u) if u.steered.is_some())).unwrap();
    let Some(Entry::Agent(below)) = es.get(at + 1) else { panic!("an agent part below her words") };
    assert!(below.steps.iter().any(|s| s.kind == StepKind::Agent && s.state == StepState::Ok), "{:?}", below.steps);
}
