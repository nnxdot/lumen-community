//! r19-spawn: `spawn_agent` from a thread starts a helper beside it (a side thread of kind `helper`), shown in the
//! calling reply as a sub-agent's card; never a row of its own. The fake agent is both the caller and the helper; it
//! calls Lumen's tools through the run's own address, as a real agent would.

mod common;

use common::*;
use lumen_proto::*;
use serde_json::json;

fn calls(lines: &[serde_json::Value]) -> String {
    lines
        .iter()
        .map(|v| format!("tool: {} {}", v["name"].as_str().unwrap(), v["args"]))
        .collect::<Vec<_>>()
        .join("\n")
}

fn card(d: &ThreadDetail) -> Option<Step> {
    d.entries.iter().rev().find_map(|e| match e {
        Entry::Agent(a) => a.steps.iter().find(|s| s.thread.is_some()).cloned(),
        _ => None,
    })
}

async fn helpers_of(c: &lumen_client::Client, tid: &str) -> Vec<ThreadShell> {
    c.call::<SideList>(SideListParams { thread_id: tid.into() })
        .await
        .unwrap()
        .sides
        .into_iter()
        .filter(|s| s.side_of.as_ref().is_some_and(|o| o.kind == SideKind::Helper))
        .collect()
}

/// Until `f` holds of the thread's card, read from the engine.
async fn card_until(c: &lumen_client::Client, tid: &str, f: impl Fn(&Step) -> bool) -> Step {
    let mut last = None;
    for _ in 0..200 {
        let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap();
        last = card(&d);
        if let Some(s) = last.clone().filter(|s| f(s)) {
            return s;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the card never came to that: {last:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_helper_is_a_side_thread_its_card_in_the_reply_and_its_answer_handed_back() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_HELPERS));
    let text = calls(&[
        json!({"name": "spawn_agent", "args": {"text": "Say hello from the helper"}}),
        json!({"name": "wait_for_thread", "args": {"threadId": "$helper"}}),
        json!({"name": "read_thread", "args": {"threadId": "$helper"}}),
    ]);
    let tid = c.create_thread(create(None, Access::FullAccess, &text)).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;

    // No row of its own: the lists hold only the calling thread.
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert_eq!(snap.threads.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), [tid.as_str()]);
    let hs = helpers_of(&c, &tid).await;
    assert_eq!(hs.len(), 1, "one helper beside the thread");
    let helper = &hs[0];
    assert_eq!(helper.agent_id, "fake");
    assert_eq!(helper.access, Access::FullAccess, "at the caller's level or below");
    assert_ne!(helper.lumen_tools, Some(false), "a helper has Lumen's tools as its thread has them");

    // The calling reply holds its card: the helper's name and job, done, with its answer.
    let s = card_until(&c, &tid, |s| s.state == StepState::Ok).await;
    assert_eq!((s.kind, s.thread.as_deref(), s.parent.as_deref()), (StepKind::Agent, Some(helper.id.as_str()), None));
    assert_eq!(s.detail.as_deref().map(|d| d.contains("Say hello from the helper")), Some(true), "{s:?}");
    let answer = s.answer.clone().unwrap_or_default();
    assert!(answer.contains("Say hello from the helper"), "the helper's reply is the card's answer: {answer}");

    // The calling agent had it back through wait_for_thread and read_thread.
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
    let pos = s.result_at.as_ref().expect("helper completion position");
    assert_eq!(card(&d).unwrap().result_at.as_ref(), Some(pos), "stable on reopen");
    assert!(d.entries.iter().any(|e| matches!(e, Entry::Agent(a) if Some(&a.id) == pos.entry_id.as_ref()
        && pos.text_at as usize <= a.text.encode_utf16().count()
        && pos.steps >= 1 && pos.steps as usize <= a.steps.len())));
    let said = whole_reply_in(&d.entries).map(|a| a.text).unwrap_or_default();
    assert!(said.contains(&format!("Started helper {}", helper.id)), "{said}");
    assert!(said.contains("**wait_for_thread**:") && !said.contains("**wait_for_thread** (refused)"), "{said}");
    assert!(said.contains("**read_thread**:") && !said.contains("**read_thread** (refused)"), "{said}");
    // The helper's conversation is its own, and the thread's is untouched by it.
    let hd = c.call::<ThreadOpen>(ThreadOpenParams { id: helper.id.clone(), limit: None }).await.unwrap();
    assert!(hd.entries.iter().any(|e| matches!(e, Entry::User(u) if u.text.contains("Say hello from the helper"))));
    assert!(!d.entries.iter().any(|e| matches!(e, Entry::User(u) if u.text.starts_with("From the thread"))));
    // list_threads never names it.
    let t2 = c.create_thread(create(None, Access::FullAccess, &calls(&[json!({"name": "list_threads", "args": {"state": "all"}})]))).await.unwrap();
    ev.until_idle(&t2).await;
    let d2 = c.call::<ThreadOpen>(ThreadOpenParams { id: t2.clone(), limit: None }).await.unwrap();
    let listed = whole_reply_in(&d2.entries).unwrap().text;
    assert!(!listed.contains(&format!("\"threadId\": \"{}\"", helper.id)) && !listed.contains(&helper.title), "{listed}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_turn_ending_leaves_it_working_and_stop_on_its_card_stops_it() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    // The helper's job picks the fake agent's slow script; the caller's own text must not (it is written escaped).
    let text = r#"tool: spawn_agent {"text": "a \u0073low job", "access": "auto"}"#.to_string();
    let tid = c.create_thread(create(None, Access::FullAccess, &text)).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    let helper = helpers_of(&c, &tid).await.remove(0);
    assert_eq!(helper.access, Access::Auto);
    // The calling turn is over; the helper works on, and its card says so.
    let s = card_until(&c, &tid, |_| true).await;
    assert_eq!(s.state, StepState::Running, "the turn's end does not stop a helper Lumen started: {s:?}");
    // Stop on the card: thread.stop on the helper.
    c.call::<ThreadStop>(IdParams { id: helper.id.clone() }).await.unwrap();
    let s = card_until(&c, &tid, |s| s.state != StepState::Running).await;
    assert_eq!(s.state, StepState::Stopped);
    assert!(s.answer.as_deref().is_some_and(|a| a.contains("slow reply")), "what it said so far: {s:?}");
    // Its card's change went out as a step event to the open thread.
    let evs = ev.until(|e| matches!(e, Event::Step(x) if x.thread_id == tid && x.step.state == StepState::Stopped)).await;
    assert!(!evs.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_helpers_request_makes_its_thread_ask_and_is_answered_as_any() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let text = calls(&[json!({"name": "spawn_agent", "args": {"text": "rebuild it, with permission", "access": "auto"}})]);
    let tid = c.create_thread(create(None, Access::Auto, &text)).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    // The thread's own shell carries the helper's request: its row asks, the Inbox has it under Needs you.
    let evs = ev
        .until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.attention.kind == AttentionKind::Request))
        .await;
    let asked = shells(&evs, &tid).into_iter().last().unwrap().attention.clone();
    let helper = helpers_of(&c, &tid).await.remove(0);
    let hd = c.call::<ThreadOpen>(ThreadOpenParams { id: helper.id.clone(), limit: None }).await.unwrap();
    let Some(Pending::Request(r)) = hd.pending.first().cloned() else { panic!("the helper's request waits for her: {:?}", hd.pending) };
    assert_eq!(asked.pending_id.as_deref(), Some(r.id.as_str()));
    assert_eq!(r.command.as_deref(), Some("rm -rf build && npm run build"));
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    let row = snap.threads.iter().find(|t| t.id == tid).unwrap();
    assert_eq!(row.attention.kind, AttentionKind::Request, "the list's row asks");
    assert!(snap.threads.iter().all(|t| t.id != helper.id));
    // Answered as any request (from the card, the Inbox or the notice, by its id).
    c.call::<PendingAnswer>(PendingAnswerParams { id: r.id.clone(), decision: Some(Decision::Allow), ..Default::default() })
        .await
        .unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.attention.kind != AttentionKind::Request)).await;
    let s = card_until(&c, &tid, |s| s.state == StepState::Ok).await;
    assert!(s.answer.as_deref().is_some_and(|a| a.contains("The clean build works")), "{s:?}");
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert_ne!(snap.threads.iter().find(|t| t.id == tid).unwrap().attention.kind, AttentionKind::Request);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn separate_when_she_asks_for_its_own_thread_starts_one() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let text = calls(&[json!({"name": "spawn_agent", "args": {"text": "hello there", "separate": true}})]);
    let tid = c.create_thread(create(None, Access::FullAccess, &text)).await.unwrap();
    ev.until_idle(&tid).await;
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert_eq!(snap.threads.len(), 2, "a thread of its own, in the lists");
    assert!(helpers_of(&c, &tid).await.is_empty());
    // The tool's words say when.
    let t = lumen_engine::tools::TOOLS.iter().find(|t| t.name == "spawn_agent").unwrap();
    assert!(t.about.contains("only when the person asks for its own thread"), "{}", t.about);
    assert!(t.about.contains("beside this thread"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn helper_completion_follows_its_card_when_the_live_parent_is_steered() {
    let h = Harness::new().await;
    let (c, _, _) = h.client().await;
    let text = "slow parent\ntool: spawn_agent {\"text\":\"slow child\",\"access\":\"auto\"}";
    let tid = c.create_thread(create(None, Access::FullAccess, text)).await.unwrap();
    let running = card_until(&c, &tid, |s| s.state == StepState::Running).await;
    let hid = running.thread.unwrap();
    let before = helpers_of(&c, &tid).await.remove(0).side_of.unwrap().entry_id;
    for text in ["one more thing", "and another"] {
        let result = c.call::<ThreadSteer>(ThreadSteerParams { id: tid.clone(), text: text.into() }).await.unwrap();
        assert!(!result.queued);
    }
    let now = helpers_of(&c, &tid).await.remove(0).side_of.unwrap().entry_id;
    assert_ne!(now, before);
    let d = c.open_thread(&tid).await.unwrap();
    assert!(d.entries.iter().any(|e| matches!(e, Entry::Agent(a) if Some(&a.id) == now.as_ref()
        && a.steps.iter().any(|s| s.thread.as_ref() == Some(&hid)))));
    c.stop(&hid).await.unwrap();
    let ended = card_until(&c, &tid, |s| s.state == StepState::Stopped).await;
    let pos = ended.result_at.expect("the stopped helper has a place in the current reply");
    assert_eq!(pos.entry_id, now);
    assert!(pos.steps >= 1);
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(d.shell.run, RunState::Working);
    assert!(!d.shell.waiting_on.is_some_and(|w| w.agents > 0));
    c.stop(&tid).await.unwrap();
}
