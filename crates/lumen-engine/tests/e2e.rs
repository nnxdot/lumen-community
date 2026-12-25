//! End to end through `lumen-client`: every method and event of PROTOCOL.md against an engine
//! with the fake agent.

mod common;

use std::time::{Duration, Instant};

use common::*;
use futures_util::{SinkExt, StreamExt};
use lumen_client::{ClientEvent, Error};
use lumen_proto::*;
use tokio_tungstenite::tungstenite::Message;

fn text_of(evs: &[Event], entry: &str) -> String {
    evs.iter()
        .filter_map(|e| match e {
            Event::EntryText(t) if t.entry_id == entry => Some(t.append.as_str()),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn engine_file_and_snapshot() {
    let h = Harness::new().await;
    let file = lumen_client::engine_file(Some(&h.home())).unwrap();
    assert_eq!(file.port, h.engine().port);
    assert_eq!(file.protocol, 1);
    assert_eq!(file.pid, std::process::id());
    assert_eq!(file.token.len(), 32);
    assert_private(&h.home().join("engine.json"));
    let (_c, snap, _ev) = h.client().await;
    assert_eq!(snap.engine.protocol, 1);
    assert_eq!(snap.machines.len(), 1);
    assert!(snap.machines[0].is_self && snap.machines[0].online);
    assert_eq!(snap.machines[0].id, snap.engine.machine_id);
    assert!(snap.engine.features.contains(&"fake-agent".to_string()));
    let ids: Vec<&str> = snap.agents.iter().map(|a| a.id.as_str()).collect();
    assert!(ids.contains(&"claude") && ids.contains(&"codex"));
    // The search path is empty: no real agent is found.
    let claude = snap.agents.iter().find(|a| a.id == "claude").unwrap();
    assert!(!claude.installed);
    assert_eq!(claude.access.auto, AccessKind::Reviewed);
    let u = snap.usage.iter().find(|u| u.agent_id == "claude").unwrap();
    assert!(!u.readable && u.windows.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hello_first_and_the_token() {
    let h = Harness::new().await;
    let url = format!("ws://127.0.0.1:{}/v1", h.engine().port);
    // Anything before hello: unauthorized, and the socket closes.
    let (mut ws, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
    ws.send(Message::Text(r#"{"id":1,"method":"sync","params":{}}"#.into())).await.unwrap();
    let reply = ws.next().await.unwrap().unwrap().into_text().unwrap();
    assert!(reply.contains(r#""code":"unauthorized""#), "{reply}");
    assert!(matches!(ws.next().await, Some(Ok(Message::Close(_))) | None | Some(Err(_))));
    // A wrong token: the same.
    let (mut ws, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
    ws.send(Message::Text(
        r#"{"id":1,"method":"hello","params":{"token":"nope","client":{"name":"x","version":"1"}}}"#.into(),
    ))
    .await
    .unwrap();
    let reply = ws.next().await.unwrap().unwrap().into_text().unwrap();
    assert!(reply.contains("unauthorized"), "{reply}");
    // Another path: refused.
    assert!(tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{}/v2", h.engine().port)).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reply_comes_before_the_events_it_caused() {
    let h = Harness::new().await;
    let (_c, _s, _e) = h.client().await; // the fake agent is detected
    let file = lumen_client::engine_file(Some(&h.home())).unwrap();
    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{}/v1", file.port)).await.unwrap();
    let hello = format!(
        r#"{{"id":1,"method":"hello","params":{{"token":"{}","client":{{"name":"raw","version":"1"}}}}}}"#,
        file.token
    );
    ws.send(Message::Text(hello.into())).await.unwrap();
    ws.next().await.unwrap().unwrap();
    ws.send(Message::Text(r#"{"id":2,"method":"sync","params":{}}"#.into())).await.unwrap();
    let r = ws.next().await.unwrap().unwrap().into_text().unwrap();
    assert!(r.starts_with(r#"{"id":2,"ok":"#), "{r}");
    ws.send(Message::Text(
        r#"{"id":3,"method":"thread.create","params":{"agentId":"fake","access":"plan","text":"hello"}}"#.into(),
    ))
    .await
    .unwrap();
    let first = ws.next().await.unwrap().unwrap().into_text().unwrap();
    assert!(first.starts_with(r#"{"id":3,"ok":"#), "the reply must come first: {first}");
    let next = ws.next().await.unwrap().unwrap().into_text().unwrap();
    assert!(next.contains(r#""event":"shell""#), "{next}");
    // Unknown methods and bad params.
    ws.send(Message::Text(r#"{"id":4,"method":"thread.fly","params":{}}"#.into())).await.unwrap();
    ws.send(Message::Text(r#"{"id":5,"method":"thread.send","params":{"id":3}}"#.into())).await.unwrap();
    let mut codes = vec![];
    while codes.len() < 2 {
        let t = ws.next().await.unwrap().unwrap().into_text().unwrap();
        if let Ok(ServerFrame::Reply(r)) = ServerFrame::parse(&t) {
            codes.push((r.id, r.err.unwrap().code));
        }
    }
    assert_eq!(codes, vec![(4, ErrorCode::BadRequest), (5, ErrorCode::BadRequest)]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn projects() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let repo = h.repo("my project");
    let plain = h.tmp.path().join("plain folder");
    std::fs::create_dir_all(&plain).unwrap();

    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    assert_eq!(p.name, "my project");
    assert!(p.is_git);
    assert_eq!(p.branch.as_deref(), Some("main"));
    assert_eq!(p.working, 0);
    assert!(p.color.starts_with('#'));
    ev.until(|e| matches!(e, Event::Project(x) if x.project.id == p.id)).await;

    let q = c
        .call::<ProjectAdd>(ProjectAddParams { path: plain.to_string_lossy().into(), name: Some("Plain".into()) })
        .await
        .unwrap()
        .project;
    assert!(!q.is_git && q.branch.is_none());
    assert_eq!(q.order, p.order + 1);

    let again = c.call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None }).await;
    assert!(matches!(again, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{again:?}");
    let rel = c.call::<ProjectAdd>(ProjectAddParams { path: "relative/path".into(), name: None }).await;
    assert!(matches!(rel, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    let missing = c
        .call::<ProjectAdd>(ProjectAddParams { path: h.tmp.path().join("nope").to_string_lossy().into(), name: None })
        .await;
    assert!(matches!(missing, Err(Error::Api { code: ErrorCode::NotFound, .. })));

    c.call::<ProjectUpdate>(ProjectUpdateParams {
        id: p.id.clone(),
        name: Some("Renamed".into()),
        color: Some("#123456".into()),
        order: Some(9),
        repo: None,
    })
    .await
    .unwrap();
    let evs = ev.until(|e| matches!(e, Event::Project(x) if x.project.name == "Renamed")).await;
    let Some(Event::Project(x)) = evs.last() else { unreachable!() };
    assert_eq!((x.project.color.as_str(), x.project.order), ("#123456", 9));
    let bad = c
        .call::<ProjectUpdate>(ProjectUpdateParams {
            id: p.id.clone(),
            name: None,
            color: Some("red".into()),
            order: None,
            repo: None,
        })
        .await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })));

    // A thread in the project keeps going without it when the project is removed.
    let tid = c.create_thread(create(Some(&p.id), Access::Plan, "hello")).await.unwrap();
    ev.until_idle(&tid).await;
    c.call::<ProjectRemove>(IdParams { id: p.id.clone() }).await.unwrap();
    let evs = ev.until(|e| matches!(e, Event::ProjectGone(g) if g.id == p.id)).await;
    assert!(shells(&evs, &tid).iter().any(|s| s.project_id.is_none()));
    assert!(repo.join("README.md").exists(), "no file is touched");
    let gone = c.call::<ProjectRemove>(IdParams { id: p.id }).await;
    assert!(matches!(gone, Err(Error::Api { code: ErrorCode::NotFound, .. })));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_thread_streams_its_reply() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::AcceptEdits, "Say hello to the tests")).await.unwrap();
    let detail = c.open_thread(&tid).await.unwrap();
    assert_eq!(detail.shell.title, "Say hello to the tests");
    let evs = ev.until_idle(&tid).await;
    let done = last_agent_entry(&evs).expect("the reply ends");
    assert_eq!(done.state, AgentEntryState::Done);
    assert!(done.worked_ms.is_some());
    // What streamed adds up to the reply (the detail had whatever was there when it opened).
    let start = detail
        .entries
        .iter()
        .find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None })
        .unwrap_or_default();
    assert_eq!(format!("{start}{}", text_of(&evs, &done.id)), done.text);
    assert!(done.text.starts_with("You said: Say hello to the tests"));
    let last = *shells(&evs, &tid).last().unwrap();
    assert_eq!(last.run, RunState::Idle);
    assert_eq!(last.attention.kind, AttentionKind::Finished);
    assert_eq!(last.attention.detail.as_deref(), Some("You said: Say hello to the tests"));
    assert!(!last.unread, "it was open");

    // Reopened: user entry and the finished reply, in order.
    let d = c.open_thread(&tid).await.unwrap();
    assert!(matches!(&d.entries[0], Entry::User(u) if u.text == "Say hello to the tests"));
    assert!(matches!(&d.entries[1], Entry::Agent(a) if a.state == AgentEntryState::Done && a.text == done.text));
    assert!(d.pending.is_empty() && d.queue.is_empty());

    // Closed: its events stop; the shell still comes.
    c.close_thread(&tid).await.unwrap();
    c.send(&tid, "again").await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert!(evs.iter().all(|e| e.thread_id().is_none()), "no thread events after close");
    assert!(shells(&evs, &tid).last().unwrap().unread, "finished while nobody had it open");
    let d = c.open_thread(&tid).await.unwrap();
    assert!(!d.shell.unread, "opening marks it read");
    assert_eq!(d.entries.len(), 4);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn queue_stop_retry_and_unqueue() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "a slow one")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    assert!(c.send(&tid, "first queued").await.unwrap());
    assert!(c.send(&tid, "second queued").await.unwrap());
    let evs = ev.until(|e| matches!(e, Event::Queue(q) if q.queue.len() == 2)).await;
    let Some(Event::Queue(q)) = evs.last() else { unreachable!() };
    let second = q.queue[1].id.clone();
    c.call::<ThreadUnqueue>(ThreadUnqueueParams { id: tid.clone(), queued_id: second.clone() }).await.unwrap();
    ev.until(|e| matches!(e, Event::Queue(q) if q.queue.len() == 1)).await;
    let again = c.call::<ThreadUnqueue>(ThreadUnqueueParams { id: tid.clone(), queued_id: second }).await;
    assert!(matches!(again, Err(Error::Api { code: ErrorCode::NotFound, .. })));
    // Retry is refused while it works.
    let r = c.call::<ThreadRetry>(IdParams { id: tid.clone() }).await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::Conflict, .. })));

    tokio::time::sleep(Duration::from_millis(250)).await;
    let t0 = Instant::now();
    c.stop(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert!(t0.elapsed() < Duration::from_millis(500), "stop is immediate");
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Stopped);
    assert!(
        evs.iter().any(
            |e| matches!(e, Event::Entry(EntryEvent { entry: Entry::Notice(n), .. }) if n.notice == Notice::Stopped)
        )
    );
    // The queue is kept and not sent.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(d.queue.len(), 1);
    assert_eq!(d.shell.queued, 1);
    assert_eq!(d.shell.run, RunState::Idle);
    // A stopped thread says so: it is in the Threads list only, and no step is left running.
    assert_eq!(d.shell.attention.kind, AttentionKind::Stopped);
    assert!(a.steps.iter().all(|s| s.state != StepState::Running));
    assert!(!d.entries.iter().any(|e| matches!(e, Entry::User(u) if u.text == "first queued")));

    // Retry runs the last message again, with a notice and no new user entry.
    c.call::<ThreadRetry>(IdParams { id: tid.clone() }).await.unwrap();
    let evs = ev.until(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::Agent(a), .. }) if a.state == AgentEntryState::Working)).await;
    assert!(
        evs.iter().any(
            |e| matches!(e, Event::Entry(EntryEvent { entry: Entry::Notice(n), .. }) if n.notice == Notice::Retried)
        )
    );
    c.stop(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    // Stopping an idle thread is fine.
    c.stop(&tid).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_queued_message_runs_when_the_reply_ends() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "run a command")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    assert!(c.send(&tid, "then hello").await.unwrap());
    let evs = ev
        .until(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::User(u), .. }) if u.text == "then hello"))
        .await;
    assert!(evs.iter().any(|e| matches!(e, Event::Queue(q) if q.queue.is_empty())));
    let evs = ev.until_idle(&tid).await;
    assert!(last_agent_entry(&evs).unwrap().text.starts_with("You said: then hello"));
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(d.shell.queued, 0);
    assert_eq!(d.entries.iter().filter(|e| matches!(e, Entry::User(_))).count(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn commands_plans_and_steps() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "run a command")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let run = last_agent_entry(&evs).unwrap().steps.into_iter().find(|s| s.kind == StepKind::Run).unwrap();
    assert_eq!(run.command.as_deref(), Some("npm test"));
    assert_eq!((run.state, run.exit_code), (StepState::Ok, Some(0)));
    assert_eq!(run.output.as_ref().unwrap().len(), 30);
    let streamed: usize = evs.iter().map(|e| if let Event::StepOutput(o) = e { o.lines.len() } else { 0 }).sum();
    assert_eq!(streamed, 30);
    assert!(
        shells(&evs, &tid)
            .iter()
            .any(|s| s.attention.kind == AttentionKind::Working && s.attention.detail.as_deref() == Some("npm test"))
    );

    c.send(&tid, "make a plan").await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let plans: Vec<&Vec<PlanRow>> =
        evs.iter().filter_map(|e| if let Event::Plan(p) = e { Some(&p.plan) } else { None }).collect();
    assert!(plans.len() >= 9);
    assert!(plans.last().unwrap().iter().all(|r| r.state == PlanState::Done));
    assert_eq!(last_agent_entry(&evs).unwrap().plan.unwrap().len(), 4);

    c.send(&tid, "show the steps").await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let kinds: Vec<StepKind> = last_agent_entry(&evs).unwrap().steps.iter().map(|s| s.kind).collect();
    for k in [
        StepKind::Read,
        StepKind::Search,
        StepKind::Think,
        StepKind::Fetch,
        StepKind::Tool,
        StepKind::Write,
        StepKind::Edit,
        StepKind::Run,
    ] {
        assert!(kinds.contains(&k), "{k:?} missing from {kinds:?}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn requests_with_remembered_scopes() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let repo = h.repo("proj");
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c.create_thread(create(Some(&p.id), Access::AcceptEdits, "needs a request")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    assert_eq!(r.tool, RequestTool::Run);
    assert_eq!(r.command.as_deref(), Some("rm -rf build && npm run build"));
    assert_eq!(r.scopes, vec![Scope::Once, Scope::Thread, Scope::Project]);
    assert!(r.reason.is_some());
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(d.shell.run, RunState::Waiting);
    assert_eq!(d.shell.attention.kind, AttentionKind::Request);
    assert_eq!(d.shell.attention.pending_id.as_deref(), Some(r.id.as_str()));
    assert_eq!(d.shell.attention.tool, Some(RequestTool::Run));
    assert_eq!(d.pending.len(), 1);

    // A question's answer for a request is refused.
    let bad =
        c.answer(PendingAnswerParams { id: r.id.clone(), choice_id: Some("x".into()), ..Default::default() }).await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    c.answer(PendingAnswerParams {
        id: r.id.clone(),
        decision: Some(Decision::Allow),
        scope: Some(Scope::Project),
        ..Default::default()
    })
    .await
    .unwrap();
    let twice =
        c.answer(PendingAnswerParams { id: r.id.clone(), decision: Some(Decision::Allow), ..Default::default() }).await;
    assert!(matches!(twice, Err(Error::Api { code: ErrorCode::Conflict, .. })));
    let evs = ev.until_idle(&tid).await;
    assert!(
        evs.iter().any(|e| matches!(e, Event::PendingGone(g) if g.id == r.id && g.outcome == PendingOutcome::Allowed))
    );
    assert!(shells(&evs, &tid).iter().any(|s| s.run == RunState::Working));
    assert!(last_agent_entry(&evs).unwrap().text.contains("The clean build works."));

    // Remembered for the project: another thread there is not asked.
    let t2 = c.create_thread(create(Some(&p.id), Access::AcceptEdits, "request again")).await.unwrap();
    c.open_thread(&t2).await.unwrap();
    let evs = ev.until_idle(&t2).await;
    assert!(!evs.iter().any(|e| matches!(e, Event::Pending(_))));

    // A thread without the project is asked; deny it.
    let t3 = c.create_thread(create(None, Access::Auto, "request without a project")).await.unwrap();
    c.open_thread(&t3).await.unwrap();
    let Pending::Request(r3) = ev.until_pending(&t3).await else { panic!() };
    assert_eq!(r3.scopes, vec![Scope::Once, Scope::Thread]);
    c.answer(PendingAnswerParams {
        id: r3.id.clone(),
        decision: Some(Decision::Deny),
        note: Some("not now".into()),
        ..Default::default()
    })
    .await
    .unwrap();
    let evs = ev.until_idle(&t3).await;
    assert!(evs.iter().any(|e| matches!(e, Event::PendingGone(g) if g.outcome == PendingOutcome::Denied)));
    let a = last_agent_entry(&evs).unwrap();
    assert!(a.steps.iter().any(|s| s.state == StepState::Denied));
    assert!(a.text.contains("I did not run it"));

    // Allowed for this thread: the next run in it is not asked.
    c.send(&t3, "request once more").await.unwrap();
    let Pending::Request(r4) = ev.until_pending(&t3).await else { panic!() };
    c.answer(PendingAnswerParams {
        id: r4.id,
        decision: Some(Decision::Allow),
        scope: Some(Scope::Thread),
        ..Default::default()
    })
    .await
    .unwrap();
    ev.until_idle(&t3).await;
    c.send(&t3, "request a third time").await.unwrap();
    let evs = ev.until_idle(&t3).await;
    assert!(!evs.iter().any(|e| matches!(e, Event::Pending(_))));

    // Full access asks nothing; stop withdraws what is pending.
    let t5 = c.create_thread(create(None, Access::FullAccess, "request")).await.unwrap();
    c.open_thread(&t5).await.unwrap();
    let evs = ev.until_idle(&t5).await;
    assert!(!evs.iter().any(|e| matches!(e, Event::Pending(_))));
    let t6 = c.create_thread(create(None, Access::Plan, "request")).await.unwrap();
    c.open_thread(&t6).await.unwrap();
    let pending = ev.until_pending(&t6).await;
    c.stop(&t6).await.unwrap();
    let evs = ev.until_idle(&t6).await;
    assert!(evs.iter().any(|e| matches!(e, Event::PendingGone(g) if Some(g.id.as_str()) == pending.id() && g.outcome == PendingOutcome::Withdrawn)));
    let late = c
        .answer(PendingAnswerParams {
            id: pending.id().unwrap().into(),
            decision: Some(Decision::Allow),
            ..Default::default()
        })
        .await;
    assert!(matches!(late, Err(Error::Api { code: ErrorCode::Conflict, .. })));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn questions() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "ask me a question")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!("a question") };
    assert_eq!(q.text, "Which test runner should I use?");
    assert_eq!(q.choices.len(), 3);
    assert!(q.allow_text);
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(d.shell.attention.kind, AttentionKind::Question);
    assert_eq!(d.shell.attention.detail.as_deref(), Some("Which test runner should I use?"));
    let bad =
        c.answer(PendingAnswerParams { id: q.id.clone(), choice_id: Some("mocha".into()), ..Default::default() }).await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    let empty = c.answer(PendingAnswerParams { id: q.id.clone(), ..Default::default() }).await;
    assert!(matches!(empty, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    c.answer(PendingAnswerParams { id: q.id.clone(), choice_id: Some("vitest".into()), ..Default::default() })
        .await
        .unwrap();
    let evs = ev.until_idle(&tid).await;
    assert!(evs.iter().any(|e| matches!(e, Event::PendingGone(g) if g.outcome == PendingOutcome::Answered)));
    assert!(last_agent_entry(&evs).unwrap().text.contains("Using Vitest."));
    // The answer is in the conversation in the person's words: the choice's title.
    let said: Vec<&str> = evs
        .iter()
        .filter_map(|e| match e {
            Event::Entry(EntryEvent { entry: Entry::User(u), .. }) => Some(u.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(said, vec!["Vitest"]);
    let d = c.open_thread(&tid).await.unwrap();
    assert!(d.entries.iter().any(|e| matches!(e, Entry::User(u) if u.text == "Vitest")));

    c.send(&tid, "another question").await.unwrap();
    let Pending::Question(q) = ev.until_pending(&tid).await else { panic!() };
    c.answer(PendingAnswerParams { id: q.id, text: Some("tap, please".into()), ..Default::default() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert!(last_agent_entry(&evs).unwrap().text.contains("Using tap, please."));
    assert!(
        evs.iter()
            .any(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::User(u), .. }) if u.text == "tap, please"))
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failure_with_its_log() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "this will fail")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(a.state, AgentEntryState::Failed);
    let f = a.failure.unwrap();
    assert_eq!(f.exit_code, Some(1));
    assert_eq!(f.log.unwrap().len(), 4);
    assert!(a.steps.iter().any(|s| s.state == StepState::Failed && s.exit_code == Some(1)));
    let s = *shells(&evs, &tid).last().unwrap();
    assert_eq!(s.run, RunState::Failed);
    assert_eq!(s.attention.kind, AttentionKind::Failure);
    assert_eq!(s.attention.exit_code, Some(1));
    assert_eq!(s.attention.detail.as_deref(), Some("Error: Cannot find module 'vite'"));
    // Retry is allowed after a failure.
    c.call::<ThreadRetry>(IdParams { id: tid.clone() }).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Failed);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn updates_and_delete() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "slow")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    // The agent cannot change while it works; the rest can.
    let r = c
        .call::<ThreadUpdate>(ThreadUpdateParams {
            id: tid.clone(),
            agent_id: Some("claude".into()),
            ..Default::default()
        })
        .await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::Unavailable, .. })), "claude is not installed: {r:?}");
    c.call::<ThreadUpdate>(ThreadUpdateParams {
        id: tid.clone(),
        title: Some("Renamed".into()),
        access: Some(Access::Auto),
        model: Some("thorough".into()),
        effort: Some("high".into()),
        done: Some(true),
        unread: Some(true),
        snoozed_until: Some(4_102_444_800_000),
        draft: Some("half a thought".into()),
        ..Default::default()
    })
    .await
    .unwrap();
    let evs = ev.until(|e| matches!(e, Event::Shell(s) if s.thread.title == "Renamed")).await;
    let s = shells(&evs, &tid).last().unwrap().to_owned().clone();
    assert_eq!(
        (s.access, s.model.as_deref(), s.effort.as_deref(), s.done, s.unread),
        (Access::Auto, Some("thorough"), Some("high"), true, true)
    );
    assert_eq!(s.snoozed_until, Some(4_102_444_800_000));
    assert!(evs.iter().any(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::Notice(n), .. }) if n.notice == Notice::AccessChanged && n.access == Some(Access::Auto))));
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(d.draft.as_deref(), Some("half a thought"));
    c.call::<ThreadUpdate>(ThreadUpdateParams {
        id: tid.clone(),
        snoozed_until: Some(0),
        draft: Some(String::new()),
        ..Default::default()
    })
    .await
    .unwrap();
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(d.shell.snoozed_until, None);
    assert_eq!(d.draft, None);
    let bad = c
        .call::<ThreadUpdate>(ThreadUpdateParams { id: "t-nope".into(), title: Some("x".into()), ..Default::default() })
        .await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::NotFound, .. })));

    // Delete stops it first.
    c.call::<ThreadDelete>(IdParams { id: tid.clone() }).await.unwrap();
    ev.until(|e| matches!(e, Event::ShellGone(g) if g.id == tid)).await;
    let r = c.open_thread(&tid).await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::NotFound, .. })));
    let (_c2, snap, _e2) = h.client().await;
    assert!(snap.threads.iter().all(|t| t.id != tid));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unavailable_agents_and_bad_creates() {
    let h = Harness::new().await;
    let (c, _s, _ev) = h.client().await;
    let mut p = create(None, Access::Plan, "hi");
    p.agent_id = "codex".into();
    assert!(matches!(c.create_thread(p).await, Err(Error::Api { code: ErrorCode::Unavailable, .. })));
    let mut p = create(None, Access::Plan, "hi");
    p.agent_id = "nobody".into();
    assert!(matches!(c.create_thread(p).await, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    let p = create(Some("p-nope"), Access::Plan, "hi");
    assert!(matches!(c.create_thread(p).await, Err(Error::Api { code: ErrorCode::NotFound, .. })));
    let p = create(None, Access::Plan, "  ");
    assert!(matches!(c.create_thread(p).await, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn usage_and_agents_refresh() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    c.call::<UsageRefresh>(Empty {}).await.unwrap();
    ev.until(|e| matches!(e, Event::Usage(_))).await;
    c.call::<AgentsRefresh>(Empty {}).await.unwrap();
    ev.until(|e| matches!(e, Event::Agents(_))).await;
    let tid = c.create_thread(create(None, Access::Plan, "usage please")).await.unwrap();
    let evs =
        ev.until(|e| matches!(e, Event::Usage(u) if u.usage.iter().any(|u| u.agent_id == "fake" && u.readable))).await;
    assert!(!evs.is_empty());
    // Every window the agent reported crosses, a model's own week with its model, and when they were read.
    let Some(Event::Usage(last)) = evs.last() else { unreachable!() };
    let u = last.usage.iter().find(|u| u.agent_id == "fake").unwrap();
    let got: Vec<_> = u.windows.iter().map(|w| (w.name, w.used_pct, w.model.as_deref())).collect();
    assert_eq!(
        got,
        vec![
            (UsageWindowName::FiveHours, 25.0, None),
            (UsageWindowName::Week, 10.0, None),
            (UsageWindowName::Week, 70.0, Some("opus"))
        ]
    );
    assert!(u.read_at.is_some() && !u.no_limits);
    ev.until_idle(&tid).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_flood_is_batched_and_capped() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "flood")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let t0 = Instant::now();
    let evs = ev.until_idle(&tid).await;
    let secs = t0.elapsed().as_secs_f64().max(0.1);
    let texts = evs.iter().filter(|e| matches!(e, Event::EntryText(_))).count();
    let outs = evs.iter().filter(|e| matches!(e, Event::StepOutput(_))).count();
    // About 30 a second each, with room for the first one and a slow machine.
    assert!((texts as f64) <= secs * 34.0 + 3.0, "{texts} text events in {secs:.2}s");
    assert!((outs as f64) <= secs * 34.0 + 3.0, "{outs} output events in {secs:.2}s");
    let a = last_agent_entry(&evs).unwrap();
    assert!(a.text.ends_with("The flood is over."));
    assert_eq!(a.text.matches("Flood piece").count(), 2_000);
    let run = a.steps.iter().find(|s| s.kind == StepKind::Run).unwrap();
    let out = run.output.as_ref().unwrap();
    assert_eq!(out.len(), OUTPUT_LINES);
    assert_eq!(out.last().unwrap(), "output line 19999: ok");
    for e in &evs {
        if let Event::StepOutput(o) = e {
            assert!(o.lines.len() <= OUTPUT_LINES);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_long_reply() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "a long one")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert!(a.text.lines().count() >= 2_500, "{}", a.text.lines().count());
    assert_eq!(text_of(&evs, &a.id), a.text);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_clients_at_once() {
    let h = Harness::new().await;
    let (a, _s, mut ea) = h.client().await;
    let (b, _s, mut eb) = h.client().await;
    let tid = a.create_thread(create(None, Access::FullAccess, "hello both")).await.unwrap();
    b.open_thread(&tid).await.unwrap();
    let eva = ea.until_idle(&tid).await;
    let evb = eb.until_idle(&tid).await;
    assert!(eva.iter().all(|e| e.thread_id().is_none()), "a did not open it");
    assert!(evb.iter().any(|e| matches!(e, Event::EntryText(_)) || matches!(e, Event::Entry(_))));
    assert_eq!(shells(&eva, &tid).last().unwrap().run, RunState::Idle);
    drop(b);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_slow_client_is_dropped_and_nobody_waits() {
    // A short queue, so that the test does not have to fill the system's socket buffers.
    let tmp = TempDir::new("slow");
    let mut cfg = config(&tmp.path().join("home"), None);
    cfg.conn_queue = 256;
    let h = Harness { running: Some(lumen_engine::start(cfg, Some(0)).await.unwrap()), tmp };
    let (c, _s, mut ev) = h.client().await;
    let file = lumen_client::engine_file(Some(&h.home())).unwrap();
    // A raw client that says hello, syncs, opens and then never reads again.
    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{}/v1", file.port)).await.unwrap();
    let hello = format!(
        r#"{{"id":1,"method":"hello","params":{{"token":"{}","client":{{"name":"slow","version":"1"}}}}}}"#,
        file.token
    );
    ws.send(Message::Text(hello.into())).await.unwrap();
    ws.send(Message::Text(r#"{"id":2,"method":"sync","params":{}}"#.into())).await.unwrap();
    ws.next().await.unwrap().unwrap();
    ws.next().await.unwrap().unwrap();
    assert_eq!(h.engine().engine.connections(), 2);
    // Floods the slow client has open, until the engine drops it (the system's socket buffers
    // take a few megabytes first).
    let t0 = Instant::now();
    let mut made = Vec::new();
    while h.engine().engine.connections() > 1 {
        assert!(t0.elapsed() < Duration::from_secs(60) && made.len() < 400, "the slow client was not dropped");
        let tid = c.create_thread(create(None, Access::FullAccess, &format!("flood {}", made.len()))).await.unwrap();
        let open = format!(r#"{{"id":{},"method":"thread.open","params":{{"id":"{tid}"}}}}"#, 10 + made.len());
        ws.send(Message::Text(open.into())).await.unwrap();
        made.push(tid);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // The good client (which has only the lists) still gets everything to the end.
    let mut idle = std::collections::HashSet::new();
    ev.until(|e| {
        if let Event::Shell(s) = e
            && s.thread.run == RunState::Idle
            && s.thread.attention.kind == AttentionKind::Finished
        {
            idle.insert(s.thread.id.clone());
        }
        made.iter().all(|t| idle.contains(t))
    })
    .await;
    drop(ws);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn restart_keeps_state_and_the_client_reconnects() {
    let mut h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let repo = h.repo("kept");
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c.create_thread(create(Some(&p.id), Access::Auto, "hello there")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), draft: Some("unsent".into()), ..Default::default() })
        .await
        .unwrap();
    let old_port = h.engine().port;
    h.shutdown().await;
    ev.until_any(|e| matches!(e, ClientEvent::Disconnected)).await;
    assert!(matches!(c.send(&tid, "x").await, Err(Error::Disconnected)));

    // A new engine on the same folder (another port): the client finds it through engine.json.
    h.running = Some(engine_at(&h.home()).await);
    assert_ne!(h.engine().port, old_port);
    let evs = ev.until_any(|e| matches!(e, ClientEvent::Reopened(_))).await;
    let snap = evs
        .iter()
        .find_map(|e| if let ClientEvent::Reconnected(s) = e { Some(s.clone()) } else { None })
        .expect("reconnected");
    assert_eq!(snap.projects.len(), 1);
    assert_eq!(snap.projects[0].id, p.id);
    let t = snap.threads.iter().find(|t| t.id == tid).unwrap();
    // r23-inbox: named "Hello there" after its first reply when the namer answered before the restart (naming.rs).
    assert!(t.title.eq_ignore_ascii_case("hello there"), "{}", t.title);
    assert_eq!(t.access, Access::Auto);
    let Some(ClientEvent::Reopened(d)) = evs.last() else { unreachable!() };
    assert_eq!(d.shell.id, tid);
    assert_eq!(d.entries.len(), 2);
    assert_eq!(d.draft.as_deref(), Some("unsent"));
    // The same thread goes on in the new engine, and the client's calls work again.
    c.send(&tid, "after the restart").await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert!(last_agent_entry(&evs).unwrap().text.contains("after the restart"));
}

#[test]
fn a_crash_mid_run_ends_the_reply_as_stopped() {
    let tmp = TempDir::new("crash");
    let home = tmp.path().join("home");
    let tid;
    {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let running = rt.block_on(engine_at(&home));
        tid = rt.block_on(async {
            let opts = lumen_client::Options { home: Some(home.clone()), reconnect: false, ..Default::default() };
            let (c, snap, rx) = lumen_client::Client::connect(opts).await.unwrap();
            let mut ev = Events(rx);
            if !snap.agents.iter().any(|a| a.id == "fake" && a.installed) {
                ev.until(|e| matches!(e, Event::Agents(a) if a.agents.iter().any(|a| a.id == "fake" && a.installed)))
                    .await;
            }
            let tid = c.create_thread(create(None, Access::FullAccess, "slow")).await.unwrap();
            c.open_thread(&tid).await.unwrap();
            ev.until(|e| matches!(e, Event::EntryText(_))).await;
            tokio::time::sleep(Duration::from_millis(1_300)).await;
            running.engine.flush().await;
            tid
        });
        // No shutdown: the runtime goes away under the engine.
        rt.shutdown_background();
        drop(running);
    }
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    rt.block_on(async {
        let running = engine_at(&home).await;
        let opts = lumen_client::Options { home: Some(home.clone()), ..Default::default() };
        let (c, snap, _rx) = lumen_client::Client::connect(opts).await.unwrap();
        let t = snap.threads.iter().find(|t| t.id == tid).unwrap();
        assert_eq!(t.run, RunState::Idle);
        let d = c.open_thread(&tid).await.unwrap();
        let Entry::Agent(a) = &d.entries[1] else { panic!("{:?}", d.entries) };
        assert_eq!(a.state, AgentEntryState::Stopped);
        assert_eq!(t.attention.kind, AttentionKind::Stopped);
        assert!(a.text.contains("slow reply"), "what was written before the crash is kept: {:?}", a.text);
        assert!(matches!(&d.entries[2], Entry::Notice(n) if n.notice == Notice::EngineRestarted));
        running.shutdown().await;
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_engine_per_folder_and_never_port_47300() {
    let h = Harness::new().await;
    let second = lumen_engine::start(config(&h.home(), None), Some(0)).await;
    assert!(matches!(second, Err(e) if e.kind() == std::io::ErrorKind::AddrInUse));
    let other = TempDir::new("port");
    let r = lumen_engine::start(config(other.path(), None), Some(47300)).await;
    assert!(r.is_err());
}

fn wall_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_engine_wakes_a_snoozed_thread_itself() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let a = c.create_thread(create(None, Access::FullAccess, "hello a")).await.unwrap();
    ev.until_idle(&a).await;
    let b = c.create_thread(create(None, Access::FullAccess, "hello b")).await.unwrap();
    ev.until_idle(&b).await;
    // The later snooze is set first; the timer is set again for the earlier one.
    let snooze =
        |id: &str, at: i64| ThreadUpdateParams { id: id.into(), snoozed_until: Some(at), ..Default::default() };
    let t0 = Instant::now();
    c.call::<ThreadUpdate>(snooze(&a, wall_ms() + 1_200)).await.unwrap();
    c.call::<ThreadUpdate>(snooze(&b, wall_ms() + 400)).await.unwrap();
    let woke = |id: String| move |e: &Event| matches!(e, Event::Shell(s) if s.thread.id == id && s.thread.snoozed_until.is_none());
    ev.until(woke(b.clone())).await;
    let at_b = t0.elapsed();
    assert!(at_b >= Duration::from_millis(350) && at_b < Duration::from_millis(1_100), "b woke after {at_b:?}");
    let evs = ev.until(woke(a.clone())).await;
    let at_a = t0.elapsed();
    assert!(at_a >= Duration::from_millis(1_150) && at_a < Duration::from_millis(2_500), "a woke after {at_a:?}");
    assert!(!evs.iter().any(|e| matches!(e, Event::Shell(s) if s.thread.id == b)), "b is woken once");
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert!(snap.threads.iter().all(|t| t.snoozed_until.is_none()));
    // Waking by hand still works, and a snooze taken back before it ends never fires.
    c.call::<ThreadUpdate>(snooze(&a, wall_ms() + 600)).await.unwrap();
    c.call::<ThreadUpdate>(snooze(&a, 0)).await.unwrap();
    ev.until(woke(a.clone())).await;
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert!(!ev.drain().iter().any(|e| matches!(e, Event::Shell(s) if s.thread.id == a)), "nothing more for a");
}

#[test]
fn a_snooze_that_ended_while_the_engine_was_off_wakes_at_start() {
    let tmp = TempDir::new("snooze");
    let home = tmp.path().join("home");
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let tid = rt.block_on(async {
        let running = engine_at(&home).await;
        let opts = lumen_client::Options { home: Some(home.clone()), reconnect: false, ..Default::default() };
        let (c, snap, rx) = lumen_client::Client::connect(opts).await.unwrap();
        let mut ev = Events(rx);
        if !snap.agents.iter().any(|a| a.id == "fake" && a.installed) {
            ev.until(|e| matches!(e, Event::Agents(a) if a.agents.iter().any(|a| a.id == "fake" && a.installed))).await;
        }
        let tid = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
        ev.until_idle(&tid).await;
        let p = ThreadUpdateParams { id: tid.clone(), snoozed_until: Some(wall_ms() + 300), ..Default::default() };
        c.call::<ThreadUpdate>(p).await.unwrap();
        running.shutdown().await;
        tid
    });
    std::thread::sleep(Duration::from_millis(400));
    rt.block_on(async {
        let running = engine_at(&home).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        let opts = lumen_client::Options { home: Some(home.clone()), reconnect: false, ..Default::default() };
        let (_c, snap, _rx) = lumen_client::Client::connect(opts).await.unwrap();
        assert_eq!(snap.threads.iter().find(|t| t.id == tid).unwrap().snoozed_until, None);
        running.shutdown().await;
    });
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_call_in_order_answers_in_the_stream_before_the_events_it_caused() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let params = serde_json::to_value(create(None, Access::FullAccess, "hello in order")).unwrap();
    c.call_in_order(77, "thread.create", params).unwrap();
    // The reply comes first, then the thread's shell.
    let mut seen_reply = false;
    let evs = ev
        .until_any(|e| match e {
            ClientEvent::Reply { tag: 77, reply } => {
                assert!(reply.is_ok(), "{reply:?}");
                seen_reply = true;
                false
            }
            ClientEvent::Event { event: Event::Shell(_), .. } => {
                assert!(seen_reply, "a shell before the reply");
                true
            }
            _ => false,
        })
        .await;
    assert!(evs.iter().any(|e| matches!(e, ClientEvent::Reply { tag: 77, .. })));
    // A second hello on the client's connection is an ordinary call; an error comes back as an error.
    c.call_in_order(78, "hello", serde_json::json!({"token": "", "client": {"name": "ui", "version": "0"}})).unwrap();
    c.call_in_order(79, "thread.open", serde_json::json!({"id": "t-nope"})).unwrap();
    let evs = ev.until_any(|e| matches!(e, ClientEvent::Reply { tag: 79, .. })).await;
    assert!(evs.iter().any(|e| matches!(e, ClientEvent::Reply { tag: 78, reply: Ok(v) } if v.get("engine").is_some())));
    assert!(evs.iter().any(|e| matches!(
        e,
        ClientEvent::Reply { tag: 79, reply: Err(Error::Api { code: ErrorCode::NotFound, .. }) }
    )));
}

#[test]
fn the_engine_stops_cleanly_when_its_parent_closes_its_input() {
    use std::io::Write;
    let tmp = TempDir::new("stdin");
    let home = tmp.path().join("home");
    let empty = tmp.path().join("no-agents");
    std::fs::create_dir_all(&empty).unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_lumen-engine"))
        .args(["--home", home.to_str().unwrap(), "--port", "0", "--fake-agent", "--parent-stdin"])
        .env("LUMEN_NEXT_AGENT_PATH", &empty)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let file = home.join("engine.json");
    let t0 = Instant::now();
    while !file.exists() {
        assert!(t0.elapsed() < Duration::from_secs(20), "engine.json never came");
        std::thread::sleep(Duration::from_millis(20));
    }
    // Input that is written is ignored; only its end stops the engine.
    let mut input = child.stdin.take().unwrap();
    input.write_all(b"anything\n").unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert!(child.try_wait().unwrap().is_none(), "still running");
    drop(input);
    let t1 = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        assert!(t1.elapsed() < Duration::from_secs(10), "it did not stop");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(status.success(), "{status:?}");
    assert!(!file.exists(), "engine.json is removed");
}
