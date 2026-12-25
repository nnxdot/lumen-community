//! r16-opencode: OpenCode driven through its own server (`opencode serve`), against a stand-in server that speaks
//! the shapes of OpenCode 2.4.3's API (`src/standin_opencode_serve.rs`, run as `opencode serve` by the stand-in
//! CLI). Never the real `opencode`: every path is the stand-in's, and nothing leaves 127.0.0.1.
//!
//! Every path: a message sent while it works goes into the running reply; a command that asks at Auto-edit is a real
//! request OpenCode waits on, allowed and denied; Stop interrupts it; the server dying mid-reply; the fallback to
//! `opencode run`; OpenCode's own retry status and a long silence shown in the thread (both ways); a reply an
//! earlier turn left running in the session; OpenCode's own question; a thread switched to OpenCode from
//! Antigravity after Lumen stopped Antigravity at a level; and Stop and send for an agent that cannot be told. The
//! `opencode run` path is reached as on a computer whose OpenCode has no server (the stand-in's `noServe`).

mod common;

use std::{path::Path, time::Duration};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn install(parent: &Path) -> StandIn {
    // Quick: a silence of 1.2 s is said in the thread.
    unsafe { std::env::set_var("LUMEN_NEXT_OPENCODE_QUIET_MS", "1200") };
    let dir = parent.join("agents bin");
    std::fs::create_dir_all(&dir).unwrap();
    let cli = std::path::PathBuf::from(env!("CARGO_BIN_EXE_lumen-standin-cli"));
    let lines = std::path::PathBuf::from(env!("CARGO_BIN_EXE_lumen-standin-lines"));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&cli, dir.join("opencode")).unwrap();
        std::os::unix::fs::symlink(&lines, dir.join("agy")).unwrap();
    }
    #[cfg(windows)]
    {
        std::fs::copy(&cli, dir.join("opencode.exe")).unwrap();
        std::fs::copy(&lines, dir.join("agy.exe")).unwrap();
    }
    StandIn { dir }
}

fn state(s: &StandIn, v: Value) {
    std::fs::write(s.dir.join("opencode.state.json"), v.to_string()).unwrap();
}

async fn setup(tag: &str, st: Value) -> (StandIn, Harness) {
    let tmp = TempDir::new(tag);
    let s = install(tmp.path());
    state(&s, st);
    s.script("agy", json!({"version": "1.4.2", "runs": []}));
    let h = Harness::with_agents(&s, tmp).await;
    (s, h)
}

fn thread(agent: &str, access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(None, access, text);
    p.agent_id = agent.into();
    p
}

/// What the stand-in server was asked, in order: (method, path, body).
fn http(s: &StandIn) -> Vec<(String, String, Value)> {
    s.log("opencode")
        .into_iter()
        .filter(|e| e.get("http").is_some())
        .map(|e| (e["http"].as_str().unwrap().to_string(), e["path"].as_str().unwrap().to_string(), e["body"].clone()))
        .collect()
}

fn prompts(s: &StandIn) -> Vec<Value> {
    http(s).into_iter().filter(|(m, p, _)| m == "POST" && p.ends_with("/prompt")).map(|(_, _, b)| b).collect()
}

/// r17-agents: a turn's servers, which carry Lumen's settings; the probe's server (for the catalogue, with none) is not
/// one of them.
fn turn_serve(e: &Value) -> bool {
    e.get("serve").is_some() && e["env"]["config"].as_str().is_some()
}

fn serves(s: &StandIn) -> usize {
    s.log("opencode").iter().filter(|e| turn_serve(e)).count()
}

fn runs(s: &StandIn) -> usize {
    s.log("opencode").iter().filter(|e| e.get("start").is_some()).count()
}

fn waits(evs: &[Event], tid: &str) -> Vec<AgentWait> {
    shells(evs, tid).into_iter().filter_map(|s| s.agent_wait.clone()).collect()
}

async fn steerable(c: &lumen_client::Client, want: bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        let a = c.call::<Sync>(Empty {}).await.unwrap().agents;
        if a.iter().any(|x| x.id == "opencode" && x.installed && x.can.contains(&AgentAbility::Steer) == want) {
            return;
        }
        assert!(tokio::time::Instant::now() < deadline, "OpenCode's abilities: {a:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// A whole turn through the server: its session made at the thread's level, the reply streamed, a cost, the end;
/// the next message continues the session; the server is started once, on 127.0.0.1 with a password, no config file.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_turn_through_opencodes_own_server() {
    let (s, h) = setup("oc-serve-turn", json!({})).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    steerable(&c, true).await;
    let mut p = thread("opencode", Access::AcceptEdits, "hello");
    p.model = Some("opencode-go/spark".into());
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "Hello from OpenCode's server"));
    assert_eq!(a.spent.as_ref().and_then(|x| x.cost_usd), Some(0.02));
    let calls = http(&s);
    let create = calls.iter().find(|(m, p, _)| m == "POST" && p == "/api/session").expect("a session made");
    assert_eq!(create.2["permissions"][1], json!({"action": "shell", "resource": "*", "effect": "ask"}));
    assert!(calls.iter().any(|(m, p, b)| m == "POST" && p.ends_with("/model") && b["model"] == json!({"providerID": "opencode-go", "id": "spark"})));
    let first = &prompts(&s)[0];
    assert!(first["text"].as_str().unwrap().ends_with("hello"), "{first}");
    assert!(first.get("delivery").is_none(), "a new message is OpenCode's default delivery");
    // Its start: loopback, a port the system picks, a password of its own, Lumen's settings in its environment.
    let serve = s.log("opencode").into_iter().find(turn_serve).unwrap();
    let argv: Vec<&str> = serve["serve"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
    assert_eq!(argv, ["serve", "--hostname", "127.0.0.1", "--port", "0", "--stdio"]);
    assert_eq!(serve["env"]["password"], true);
    assert!(serve["env"]["config"].as_str().unwrap().contains(r#""question":"allow""#));
    assert!(!s.log("opencode").iter().any(|e| e["unauthorized"] == true));
    // The next message: the same session, its rules set again, no second server.
    c.send(&tid, "hello again").await.unwrap();
    ev.until_run_ends(&tid).await;
    let sid = create_id(&s);
    let again: Vec<_> = http(&s).into_iter().filter(|(m, p, _)| m == "PATCH" && p == &format!("/api/session/{sid}")).collect();
    assert_eq!(again.len(), 2, "its level set at each turn");
    assert_eq!(prompts(&s).len(), 2);
    // Each turn hands OpenCode Lumen's tools at an address of its own (TOOLS.md): a server for each turn, the first
    // stopped when its turn ended.
    assert_eq!(serves(&s), 2);
    let first = s.log("opencode").into_iter().find(turn_serve).unwrap()["pid"].as_u64().unwrap();
    until_gone(&[first]).await;
    assert_eq!(runs(&s), 0, "no `opencode run`");
}

fn create_id(s: &StandIn) -> String {
    // The stand-in's first session.
    let _ = s;
    "ses_srv_000001".into()
}

/// Send now: a message sent while OpenCode works goes into the running reply (`delivery: "steer"`), and OpenCode
/// reads it at its next step; the reply goes on to its end.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_message_sent_while_it_works_goes_into_the_running_reply() {
    let (s, h) = setup("oc-serve-steer", json!({})).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    steerable(&c, true).await;
    let tid = c.create_thread(thread("opencode", Access::Auto, "slow")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid)).await;
    let r = c.call::<ThreadSteer>(ThreadSteerParams { id: tid.clone(), text: "also check the docs".into() }).await.unwrap();
    assert!(!r.queued, "told now, not queued");
    let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert!(a.text.contains("Heard: also check the docs"), "{}", a.text);
    let steered: Vec<Value> = prompts(&s).into_iter().filter(|b| b["delivery"] == "steer").collect();
    assert_eq!(steered.len(), 1);
    assert_eq!(steered[0]["text"], "also check the docs");
    // A queued message's Send now does the same.
    c.send(&tid, "slow again").await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid)).await;
    c.send(&tid, "and this").await.unwrap();
    let q = c.open_thread(&tid).await.unwrap().queue;
    assert_eq!(q.len(), 1);
    let r = c.call::<ThreadSendNow>(ThreadSendNowParams { id: tid.clone(), queued_id: q[0].id.clone(), ..Default::default() }).await.unwrap();
    assert!(!r.queued);
    let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert!(a.text.contains("Heard: and this"), "{}", a.text);
}

/// At Auto-edit a command asks: a real request that OpenCode waits on. Allowed, it runs in the same reply; denied,
/// OpenCode hears the person's words and the step is denied. No second run, no settings widened.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_command_that_asks_is_a_real_request_allowed_or_denied() {
    let (s, h) = setup("oc-serve-ask", json!({})).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    let tid = c.create_thread(thread("opencode", Access::AcceptEdits, "edit command")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    assert_eq!((r.tool, r.command.as_deref()), (RequestTool::Run, Some("npm test")));
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    let k: Vec<(StepKind, StepState)> = a.steps.iter().map(|s| (s.kind, s.state)).collect();
    assert_eq!(k, vec![(StepKind::Run, StepState::Ok), (StepKind::Edit, StepState::Ok)]);
    assert_eq!(a.steps[0].output.clone().unwrap(), vec!["ok 1".to_string(), "ok 2".into()]);
    c.send(&tid, "command").await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Deny), note: Some("Not now".into()), ..Default::default() })
        .await
        .unwrap();
    // The person's note goes to OpenCode with the refusal, and (as for every agent) as their next message.
    let evs = ev
        .until(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::Agent(a), .. }) if a.state == AgentEntryState::Done && !a.steps.is_empty()))
        .await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.steps[0].state, StepState::Denied);
    ev.until_idle(&tid).await;
    let replied: Vec<Value> = s.log("opencode").into_iter().filter(|e| e.get("replied").is_some()).collect();
    assert_eq!(replied.iter().map(|e| e["replied"].as_str().unwrap()).collect::<Vec<_>>(), ["once", "reject"]);
    assert_eq!(replied[1]["message"], "Not now");
    assert_eq!(runs(&s), 0);
    // Plan: denied by its rules, nothing asked.
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), access: Some(Access::Plan), ..Default::default() }).await.unwrap();
    c.send(&tid, "command").await.unwrap();
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!(a.steps[0].state, StepState::Denied);
    // A sub-agent's own session asks too, and is answered as this reply's.
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), access: Some(Access::AcceptEdits), ..Default::default() })
        .await
        .unwrap();
    c.send(&tid, "subagent").await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    assert_eq!(r.command.as_deref(), Some("ls"));
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    assert_eq!(last_agent_entry(&ev.until_idle(&tid).await).unwrap().state, AgentEntryState::Done);
}

/// Stop interrupts the reply in place, at once; the server stays for the next turn. OpenCode's own question is
/// cancelled, never left waiting.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stop_interrupts_it_and_its_own_question_never_waits() {
    let (s, h) = setup("oc-serve-stop", json!({})).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    let tid = c.create_thread(thread("opencode", Access::Auto, "hang")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.run == RunState::Working)).await;
    // Its session is made before it can be stopped mid-reply.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while prompts(&s).is_empty() {
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let t0 = std::time::Instant::now();
    c.stop(&tid).await.unwrap();
    let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!(a.state, AgentEntryState::Stopped);
    assert!(t0.elapsed() < Duration::from_secs(2), "at once: {:?}", t0.elapsed());
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while !http(&s).iter().any(|(m, p, _)| m == "POST" && p.ends_with("/interrupt")) {
        assert!(tokio::time::Instant::now() < deadline, "interrupted");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    c.send(&tid, "question").await.unwrap();
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert!(s.log("opencode").iter().any(|e| e.get("formCancelled").is_some()));
}

/// The server dying mid-reply ends the turn with what it said; the next message starts another server and goes on
/// in the same session.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_server_dying_mid_reply_ends_the_turn_and_the_next_starts_another() {
    let (s, h) = setup("oc-serve-die", json!({})).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    let tid = c.create_thread(thread("opencode", Access::Auto, "die")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!(a.state, AgentEntryState::Failed);
    let f = a.failure.unwrap();
    assert!(f.message.contains("OpenCode's server stopped while it worked"), "{}", f.message);
    assert!(f.message.contains("the stand-in server died"), "{}", f.message);
    c.send(&tid, "hello").await.unwrap();
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "Hello from OpenCode's server"));
    assert_eq!(serves(&s), 2);
    let gets: Vec<String> = http(&s).into_iter().filter(|(m, p, _)| m == "GET" && p == "/api/session/ses_srv_000001").map(|x| x.1).collect();
    assert_eq!(gets.len(), 1, "the session carried on in the new server");
}

/// (a) OpenCode trying its provider again shows in the thread with its own words, which try and when the next is;
/// the next word clears it. A long silence says the reply waits on OpenCode. Both through the server and through
/// `opencode run`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_retry_and_a_silence_show_in_the_thread_both_ways() {
    let (s, h) = setup("oc-serve-retry", json!({"retryMs": 1500, "silentMs": 2500})).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    let mut p = thread("opencode", Access::Auto, "retry");
    p.model = Some("zai/glm-5.3-flash".into());
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let w = waits(&evs, &tid);
    let r = w.iter().find(|w| w.attempt.is_some()).expect("the retry shown");
    assert_eq!((r.attempt, r.message.as_deref(), r.model.as_deref()), (Some(3), Some("GLM-5.3-Flash is busy"), Some("zai/glm-5.3-flash")));
    assert!(r.next_at.unwrap() > r.since);
    assert!(shells(&evs, &tid).last().unwrap().agent_wait.is_none(), "cleared at its next word and the end");
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done);
    c.send(&tid, "silent").await.unwrap();
    let evs = ev.until_run_ends(&tid).await;
    let w = waits(&evs, &tid);
    assert!(w.iter().any(|w| w.attempt.is_none() && w.message.is_none()), "the silence said: {w:?}");
    assert_eq!(runs(&s), 0);
    // The same through `opencode run` (a computer whose OpenCode has no server).
    let (s, h) = setup("oc-run-retry", json!({"noServe": true, "retryMs": 1500, "silentMs": 2500})).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    let mut p = thread("opencode", Access::Auto, "retry");
    p.model = Some("zai/glm-5.3-flash".into());
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(runs(&s), 1);
    let w = waits(&evs, &tid);
    assert!(w.iter().any(|w| w.attempt == Some(3) && w.message.as_deref() == Some("GLM-5.3-Flash is busy")), "{w:?}");
    assert!(shells(&evs, &tid).last().unwrap().agent_wait.is_none());
    c.send(&tid, "silent").await.unwrap();
    let w = waits(&ev.until_run_ends(&tid).await, &tid);
    assert!(w.iter().any(|w| w.attempt.is_none() && w.message.is_none()), "the silence said: {w:?}");
}

/// Where the server will not start (an OpenCode without it, or with OpenCode 1's API), the turn runs `opencode run`
/// and says so once; OpenCode then can't be told mid-reply, and Send now steers it by carrying its session on (r27).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn where_the_server_will_not_start_it_falls_back_to_opencode_run() {
    for (tag, st) in [("oc-serve-none", json!({"noServe": true})), ("oc-serve-v1", json!({"noApi2": true}))] {
        let (s, h) = setup(tag, st).await;
        let (c, _snap, mut ev) = h.client_for("opencode").await;
        steerable(&c, true).await;
        let tid = c.create_thread(thread("opencode", Access::Auto, "hello")).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
        assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "Hello from OpenCode"), "{tag}");
        assert_eq!(a.steps[0].title.as_deref(), Some("OpenCode's own server"));
        assert!(a.steps[0].detail.as_deref().unwrap().contains("opencode run"));
        assert_eq!(runs(&s), 1);
        steerable(&c, false).await;
        // Said once: the next turn goes straight to `opencode run`.
        c.send(&tid, "slow").await.unwrap();
        ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid)).await;
        assert_eq!(serves(&s), 1, "{tag}");
        // r27-steer (Sam's 97: "do it like how t3c adds steering for all agents"): Send now steers it all the same:
        // its reply ends quietly where it stands and `opencode run` carries its session on with the message. No Stop
        // and send, no Stop notice; the message is marked steered in.
        c.send(&tid, "hello").await.unwrap();
        let q = c.open_thread(&tid).await.unwrap().queue;
        assert_eq!(q.len(), 1);
        let r = c.call::<ThreadSendNow>(ThreadSendNowParams { id: tid.clone(), queued_id: q[0].id.clone(), ..Default::default() }).await.unwrap();
        assert!(!r.queued, "steered, never queued");
        let evs = ev
            .until(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::Agent(a), .. }) if a.state == AgentEntryState::Done && a.text == "Hello from OpenCode"))
            .await;
        assert!(!evs.iter().any(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::Notice(n), .. }) if n.notice == Notice::Stopped)));
        assert!(evs.iter().any(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::User(u), .. }) if u.text == "hello" && u.steered.is_some())));
        let a = last_agent_entry(&evs).unwrap();
        assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "Hello from OpenCode"));
        assert!(c.open_thread(&tid).await.unwrap().queue.is_empty());
        assert_eq!(runs(&s), 3);
    }
}

/// (b) A reply an earlier turn left running in the session (its program ended without ending it) would hold every
/// later message in OpenCode's inbox: the next turn interrupts it first, and is answered.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_reply_left_running_in_the_session_is_interrupted_before_the_next_message() {
    let (s, h) = setup("oc-serve-left", json!({})).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    let tid = c.create_thread(thread("opencode", Access::Auto, "leftover")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    assert_eq!(last_agent_entry(&ev.until_idle(&tid).await).unwrap().state, AgentEntryState::Done);
    c.send(&tid, "hello").await.unwrap();
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "Hello from OpenCode's server"));
    let calls = http(&s);
    let at = |want: &dyn Fn(&(String, String, Value)) -> bool| calls.iter().rposition(want).unwrap();
    assert!(
        at(&|(m, p, _)| m == "POST" && p.ends_with("/interrupt")) < at(&|(m, p, _)| m == "POST" && p.ends_with("/prompt")),
        "interrupted before the message"
    );
}

/// The report of 2026-12-01: an Antigravity thread that Lumen stopped at a level ("Lumen stopped Antigravity at …:
/// Auto-edit doesn't allow it"), its level then changed (Full access, Plan, Auto-edit) and switched to OpenCode. Its
/// first message starts OpenCode's own session, briefed, at the thread's level, and is answered; the next goes on
/// in that session. Neither is handed Antigravity's conversation id. Through the server and through `opencode run`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_thread_switched_to_opencode_after_antigravity_was_stopped_is_answered() {
    for serve in [true, false] {
        let (s, h) = setup(if serve { "oc-switch-serve" } else { "oc-switch-run" }, json!({"noServe": !serve})).await;
        let text = |d: &str| json!({"out": {"event": "step_update", "step_update": {"conversation_id": "conv-agy", "step_index": 0, "step_type": "agent_response", "state": "RUNNING", "text_delta": d}}});
        let tool = json!({"out": {"event": "step_update", "step_update": {"conversation_id": "conv-agy", "step_index": 1, "step_type": "tool", "tool_name": "run_command", "state": "RUNNING", "tool_info": {"name": "run_command", "parameters": {"command": "aside guide"}}}}});
        s.script("agy", json!({"version": "1.4.2", "runs": [[text("Working on the guide."), {"sleep": 1500}, tool, {"sleep": 60000}]]}));
        let (c, _snap, mut ev) = h.client_for("antigravity").await;
        let tid = c.create_thread(thread("antigravity", Access::FullAccess, "write the guide")).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid)).await;
        c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), access: Some(Access::AcceptEdits), ..Default::default() })
            .await
            .unwrap();
        let evs = ev.until_idle(&tid).await;
        let held = evs.iter().any(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::Notice(n), .. }) if n.notice == Notice::AccessHeld));
        assert!(held, "Lumen stopped Antigravity at the level");
        for level in [Access::FullAccess, Access::Plan, Access::AcceptEdits] {
            c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), access: Some(level), ..Default::default() }).await.unwrap();
        }
        c.call::<ThreadUpdate>(ThreadUpdateParams {
            id: tid.clone(),
            agent_id: Some("opencode".into()),
            model: Some("zai/glm-5.3-flash".into()),
            ..Default::default()
        })
        .await
        .unwrap();
        c.send(&tid, "hi").await.unwrap();
        let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
        assert_eq!(a.agent_id, "opencode");
        assert_eq!(a.state, AgentEntryState::Done, "{serve}: {a:?}");
        assert!(a.text.starts_with("Hello from OpenCode"), "{serve}: {}", a.text);
        c.send(&tid, "hi again").await.unwrap();
        let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
        assert_eq!(a.state, AgentEntryState::Done);
        let log = s.log("opencode");
        assert!(!log.iter().any(|e| e.to_string().contains("conv-agy")), "never handed Antigravity's conversation");
        if serve {
            let p = prompts(&s);
            assert_eq!(p.len(), 2);
            let first = p[0]["text"].as_str().unwrap();
            assert!(first.contains("This conversation began before this session") && first.ends_with("hi"), "{first}");
            assert_eq!(p[1]["text"], "hi again");
            let made: Vec<_> = http(&s).into_iter().filter(|(m, p, _)| m == "POST" && p == "/api/session").collect();
            assert_eq!(made.len(), 1, "one session, continued");
            assert_eq!(made[0].2["permissions"][1]["effect"], "ask", "made at Auto-edit");
        } else {
            let starts: Vec<Value> = log.into_iter().filter(|e| e.get("start").is_some()).collect();
            let argv = |e: &Value| e["argv"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect::<Vec<_>>();
            assert!(!argv(&starts[0]).contains(&"-s".to_string()), "a session of its own");
            assert!(argv(&starts[1]).windows(2).any(|w| w == ["-s", "ses_0"]));
        }
    }
}

/// r17-ask: OpenCode's own question through its server (a form, `@opencode/schema` 2.4.3's `Form.Info`) reaches her
/// as a card, one question for each field, and her answers go back on the form by each field's type; OpenCode then
/// carries on with them.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn its_own_question_form_is_her_card_and_her_answer_goes_back_on_it() {
    let (s, h) = setup("oc-serve-form", json!({})).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    let tid = c.create_thread(thread("opencode", Access::Auto, "own-form")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("a question") };
    assert_eq!(q.text, "Which colour?");
    let titles: Vec<&str> = q.choices.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles, ["Red", "Blue"]);
    assert_eq!(q.choices[1].detail.as_deref(), Some("the calm one"));
    assert!(q.allow_text, "the field takes words of her own");
    let more = q.more.clone().unwrap();
    assert_eq!((more[0].text.as_str(), more[0].choices.len(), more[0].allow_text), ("Run the tests after?", 2, false));
    let answers = vec![
        QuestionAnswer { choice_ids: vec!["c2".into()], text: None },
        QuestionAnswer { choice_ids: vec!["c1".into()], text: None },
    ];
    c.answer(PendingAnswerParams { id: q.id, answers: Some(answers), ..Default::default() }).await.unwrap();
    let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    let got = s.log("opencode").into_iter().find(|e| e.get("formAnswered").is_some()).unwrap();
    assert_eq!(got["answer"], json!({"colour": "blue", "tests": true}));
}

/// r17-realagents (O2): on her PC "hey nvm, stop" sent while OpenCode wrote a story waited for the story's end (46 s):
/// OpenCode reads a steer at its next model call. While it writes, Send now stops the reply and her words are the
/// next one, in the same turn.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_steer_while_it_writes_stops_the_reply_and_goes_next() {
    let (s, h) = setup("oc-serve-story", json!({})).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    steerable(&c, true).await;
    let tid = c.create_thread(thread("opencode", Access::AcceptEdits, "story")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid)).await;
    let sent = std::time::Instant::now();
    let r = c.call::<ThreadSteer>(ThreadSteerParams { id: tid.clone(), text: "hey nvm, stop".into() }).await.unwrap();
    assert!(!r.queued, "told now");
    let evs = ev.until_idle(&tid).await;
    assert!(sent.elapsed() < Duration::from_secs(3), "the story did not run on: {:?}", sent.elapsed());
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert!(a.text.contains("Hello from OpenCode"), "her words were answered: {}", a.text);
    assert!(!a.text.contains("word79"), "the story stopped: {}", a.text);
    let ps = prompts(&s);
    assert_eq!(ps.last().unwrap()["text"], "hey nvm, stop");
    assert!(ps.last().unwrap().get("delivery").is_none(), "a reply of its own, not a steer: {ps:?}");
    assert!(http(&s).iter().any(|(m, p, _)| m == "POST" && p.ends_with("/interrupt")));
}

/// r18-live (Sam, build 7: "it just showed Starting OpenCode and just showed the end of the response"): a model that
/// thinks first (DeepSeek V4.1 Flash, about 20 s) shows "Thinking" from the thought's start, its words growing while
/// it thinks; the thought closes when the reply's words begin, with its time, and its late `.ended` (her GLM run's
/// came after every word) fills it in rather than adding a second thought.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_thought_shows_from_its_start_and_grows_before_the_words() {
    let (_s, h) = setup("oc-serve-think", json!({})).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    let tid = c.create_thread(thread("opencode", Access::AcceptEdits, "think first")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let mut think: Vec<(usize, Step)> = vec![];
    let mut first_text = None;
    for (i, e) in evs.iter().enumerate() {
        match e {
            Event::Step(s) if s.thread_id == tid && s.step.kind == StepKind::Think => think.push((i, s.step.clone())),
            Event::EntryText(t) if t.thread_id == tid && first_text.is_none() && !t.append.trim().is_empty() => first_text = Some(i),
            _ => {}
        }
    }
    let first_text = first_text.expect("words");
    let (at, first) = think.first().expect("a thought");
    assert!(*at < first_text, "the thought shows before the words");
    assert_eq!(first.state, StepState::Running, "from its start, running");
    let ids: std::collections::HashSet<_> = think.iter().map(|(_, s)| s.id.clone()).collect();
    assert_eq!(ids.len(), 1, "one thought, its late end filling it in: {think:?}");
    assert!(
        think.iter().any(|(i, s)| *i < first_text && s.state == StepState::Running && s.detail.as_deref().is_some_and(|d| d.contains("thought2"))),
        "its words grow while it thinks: {think:?}"
    );
    let a = last_agent_entry(&evs).unwrap();
    let st = a.steps.iter().find(|s| s.kind == StepKind::Think).unwrap();
    assert_eq!(st.state, StepState::Ok);
    assert!(st.ms.unwrap_or(0) >= 500, "its time is how long it thought: {:?}", st.ms);
    assert!(st.answer.as_deref().unwrap_or("").contains("thought7"), "{st:?}");
    assert!(a.text.contains("Thought, then said"), "{}", a.text);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn background_crew_reports_once_per_child_after_the_parent_goes_idle() {
    let (_s, h) = setup("oc-crew", json!({})).await;
    let (c, _, mut ev) = h.client_for("opencode").await;
    let tid = c.create_thread(thread("opencode", Access::Auto, "backgroundcrew")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let events = ev.until_idle(&tid).await;
    let mut working = std::collections::HashSet::new();
    let mut reports = vec![];
    for e in &events {
        let Event::Step(s) = e else { continue };
        let step = &s.step;
        if s.thread_id != tid || step.kind != StepKind::Agent { continue }
        if step.state == StepState::Running {
            assert!(step.answer.is_none() && step.output.is_none() && step.ms.is_none());
            if step.background {
                working.insert(step.id.clone());
            }
        } else {
            assert_eq!(working.len(), 3, "all three launches must remain live");
            assert!(working.contains(&step.id));
            reports.push((step.detail.as_deref(), step.state, step.answer.as_deref()));
        }
    }
    assert_eq!(reports, vec![
        (Some("ses_gaps"), StepState::Failed, Some("Missing artifacts")),
        (Some("ses_harness"), StepState::Stopped, Some("Cancelled harness")),
        (Some("ses_inventory"), StepState::Ok, Some("Six endpoints")),
    ]);
    assert!(last_agent_entry(&events).unwrap().text.contains("Hello from OpenCode's server"));
    let saved = whole_reply_in(&c.open_thread(&tid).await.unwrap().entries).unwrap();
    let agents: Vec<_> = saved.steps.iter().filter(|s| s.kind == StepKind::Agent).collect();
    assert_eq!(agents.len(), 3);
    assert!(agents.iter().all(|s| s.state != StepState::Running && s.result_at.is_some()));
    assert_eq!(agents[0].answer.as_deref(), Some("Six endpoints"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn background_crew_cli_waits_for_exit_and_keeps_foreground_answers() {
    let (_s, h) = setup("oc-crew-cli", json!({"noServe":true})).await;
    let (c, _, mut ev) = h.client_for("opencode").await;
    let tid = c.create_thread(thread("opencode", Access::Auto, "backgroundcrew agent")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let events = ev.until_idle(&tid).await;
    let mut states = vec![];
    let mut answer = false;
    for e in &events {
        let Event::Step(s) = e else { continue };
        if s.step.kind != StepKind::Agent { continue }
        if s.step.background {
            assert!(s.step.answer.is_none() && s.step.output.is_none());
            states.push(s.step.state);
        } else if s.step.answer.as_deref() == Some("Six routes.") {
            answer = true;
        }
    }
    assert!(answer);
    assert_eq!(states, [StepState::Running, StepState::Ok]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stopping_a_background_crew_interrupts_its_children() {
    let (s, h) = setup("oc-crew-stop", json!({})).await;
    let (c, _, mut ev) = h.client_for("opencode").await;
    let tid = c.create_thread(thread("opencode", Access::Auto, "backgroundcrew hang")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Step(x) if x.thread_id == tid && x.step.background && x.step.detail.as_deref() == Some("ses_gaps"))).await;
    c.stop(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    let saved = whole_reply_in(&c.open_thread(&tid).await.unwrap().entries).unwrap();
    assert_eq!(saved.state, AgentEntryState::Stopped);
    assert_eq!(saved.steps.iter().filter(|s| s.kind == StepKind::Agent && s.state == StepState::Stopped).count(), 3);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let calls = http(&s);
        if ["ses_inventory", "ses_harness", "ses_gaps"].iter().all(|id| {
            calls.iter().any(|(m, p, _)| m == "POST" && p == &format!("/api/session/{id}/interrupt"))
        }) {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "children weren't interrupted");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn compact_uses_the_advertised_server_operation_on_the_original_session_only() {
    for supported in [false,true] {
        let (s,h) = setup("compact-opencode", json!({"compact":supported})).await;
        let (c,_,mut ev) = h.client_for("opencode").await;
        let tid = c.create_thread(thread("opencode",Access::Auto,"first")).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        ev.until_idle(&tid).await;
        assert_eq!(c.open_thread(&tid).await.unwrap().shell.can_compact,supported);
        let result = c.call::<ThreadContext>(ContextParams{id:tid.clone(),action:"compact".into(),window:None,objective:None}).await;
        assert_eq!(result.is_ok(),supported);
        if supported {
            ev.until_run_ends(&tid).await;
            let d = c.open_thread(&tid).await.unwrap();
            assert_eq!(d.shell.run,RunState::Idle);
            assert!(d.entries.iter().any(|e|matches!(e, Entry::Notice(n) if n.detail.as_deref()==Some("Context compacted"))));
        }
        let calls = http(&s);
        let prompts:Vec<_> = calls.iter().filter(|(_,p,_)|p.ends_with("/prompt")).collect();
        assert_eq!(prompts.len(),1);
        let path = prompts[0].1.replace("/prompt","/compact");
        assert_eq!(calls.iter().filter(|(m,p,_)| m=="POST" && p==&path).count(),usize::from(supported));
    }
}
