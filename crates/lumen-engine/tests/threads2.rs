//! Forks, Edit and Resend, Retry With (PROTOCOL-2.md, step 5); steer, Send Later, requeue and Send Now (step 6);
//! attachments (step 7). Through `lumen-client`, against an engine with the fake agent.

mod common;

use std::time::{Duration, Instant};

use common::*;
use lumen_client::Error;
use lumen_proto::*;

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

fn texts(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .filter_map(|e| match e {
            Entry::User(u) => Some(format!("u:{}", u.text)),
            Entry::Agent(a) => Some(format!("a:{}", a.text.lines().next().unwrap_or(""))),
            _ => None,
        })
        .collect()
}

async fn detail(c: &lumen_client::Client, tid: &str) -> ThreadDetail {
    c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn forks_copy_the_history_and_brief_a_new_session() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == feature::FORKS));
    let tid = c.create_thread(create(None, Access::FullAccess, "first words")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    c.send(&tid, "second words").await.unwrap();
    ev.until_run_ends(&tid).await;
    let src = detail(&c, &tid).await;
    assert_eq!(src.entries.len(), 4);

    // The whole history.
    let f = c.call::<ThreadFork>(ThreadForkParams { id: tid.clone(), entry_id: None }).await.unwrap().thread_id;
    let d = detail(&c, &f).await;
    assert_eq!(texts(&d.entries), texts(&src.entries));
    assert_eq!(d.shell.forked_from, Some(ForkedFrom { thread_id: tid.clone(), entry_id: None }));
    assert_eq!(d.shell.title, src.shell.title);
    assert_eq!(d.shell.run, RunState::Idle);
    // Up to and including the first reply.
    let upto = src.entries[1].id().unwrap().to_string();
    let f2 = c
        .call::<ThreadFork>(ThreadForkParams { id: tid.clone(), entry_id: Some(upto.clone()) })
        .await
        .unwrap()
        .thread_id;
    let d2 = detail(&c, &f2).await;
    assert_eq!(texts(&d2.entries), texts(&src.entries[..2]));
    // Its first run starts a session of its own, briefed with what was said (the demo agent echoes what it got).
    c.open_thread(&f2).await.unwrap();
    c.send(&f2, "third words").await.unwrap();
    let evs = ev.until_run_ends(&f2).await;
    let reply = last_agent_entry(&evs).unwrap();
    assert!(reply.text.contains("This conversation began before this session"), "{}", reply.text);
    assert!(reply.text.contains("first words"));
    // The source is untouched.
    assert_eq!(detail(&c, &tid).await.entries.len(), 4);
    let none = c.call::<ThreadFork>(ThreadForkParams { id: tid.clone(), entry_id: Some("e-nope".into()) }).await;
    assert!(matches!(none, Err(Error::Api { code: ErrorCode::NotFound, .. })));

    // Edit and Resend: a branch from just before the message, with the new words sent in its place.
    let second = src.entries[2].id().unwrap().to_string();
    let e = c
        .call::<ThreadEditResend>(ThreadEditResendParams {
            id: tid.clone(),
            entry_id: second,
            text: "second words, again".into(),
            attachments: None,
        })
        .await
        .unwrap()
        .thread_id;
    c.open_thread(&e).await.unwrap();
    ev.until_run_ends(&e).await;
    let de = detail(&c, &e).await;
    assert_eq!(de.shell.title, format!("{} (edited)", src.shell.title));
    assert_eq!(
        texts(&de.entries)[..3],
        [texts(&src.entries)[0].clone(), texts(&src.entries)[1].clone(), "u:second words, again".into()]
    );
    let not_user = c
        .call::<ThreadEditResend>(ThreadEditResendParams {
            id: tid.clone(),
            entry_id: upto,
            text: "x".into(),
            attachments: None,
        })
        .await;
    assert!(matches!(not_user, Err(Error::Api { code: ErrorCode::BadRequest, .. })));

    // Retry With: the last message again, answered by that agent and model.
    let r = c
        .call::<ThreadRetryWith>(ThreadRetryWithParams {
            id: tid.clone(),
            agent_id: "fake".into(),
            model: Some("thorough".into()),
            effort: None,
        })
        .await
        .unwrap()
        .thread_id;
    c.open_thread(&r).await.unwrap();
    ev.until_run_ends(&r).await;
    let dr = detail(&c, &r).await;
    assert_eq!(dr.shell.title, format!("{} · thorough", src.shell.title));
    assert_eq!(dr.shell.model.as_deref(), Some("thorough"));
    let t = texts(&dr.entries);
    assert_eq!(t[..3], texts(&src.entries)[..3]);
    let bad = c
        .call::<ThreadRetryWith>(ThreadRetryWithParams {
            id: tid,
            agent_id: "claude".into(),
            model: None,
            effort: None,
        })
        .await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::Unavailable, .. })), "{bad:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_fork_while_working_leaves_out_the_turn_at_work() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    c.send(&tid, "slow").await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid)).await;
    let f = c.call::<ThreadFork>(ThreadForkParams { id: tid.clone(), entry_id: None }).await.unwrap().thread_id;
    assert_eq!(texts(&detail(&c, &f).await.entries).len(), 2);
    c.stop(&tid).await.unwrap();
}

/// The agent's words `w` reached every device: as more text of its reply, or in a part of it whole.
fn noted(e: &Event, w: &str) -> bool {
    match e {
        Event::EntryText(t) => t.append.contains(w),
        Event::Entry(EntryEvent { entry: Entry::Agent(a), .. }) => a.text.contains(w),
        _ => false,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn steer_tells_a_working_agent_and_sends_to_an_idle_one() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == feature::STEER));
    let tid = c.create_thread(create(None, Access::FullAccess, "slow")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid)).await;
    let r =
        c.call::<ThreadSteer>(ThreadSteerParams { id: tid.clone(), text: "use the fake timers".into() }).await.unwrap();
    assert!(!r.queued);
    // r16-answer: her words go in, and what the agent does with them comes after them: as more text, or in the part
    // of the reply that goes on below her words (docs/TURNS.md, "An answer carries the work on").
    ev.until(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::User(u), .. }) if u.text == "use the fake timers"))
        .await;
    ev.until(|e| noted(e, "Noted while working: use the fake timers")).await;
    // A queued message sent now goes in the same way and leaves the queue.
    assert!(c.send(&tid, "and the lint").await.unwrap());
    let q = detail(&c, &tid).await.queue;
    let r = c.call::<ThreadSendNow>(ThreadSendNowParams { id: tid.clone(), queued_id: q[0].id.clone(), ..Default::default() }).await.unwrap();
    assert!(!r.queued);
    assert!(detail(&c, &tid).await.queue.is_empty());
    ev.until(|e| noted(e, "Noted while working: and the lint")).await;
    c.stop(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    // Idle: a steer is a send.
    let r = c.call::<ThreadSteer>(ThreadSteerParams { id: tid.clone(), text: "hello again".into() }).await.unwrap();
    assert!(!r.queued);
    let evs = ev.until_run_ends(&tid).await;
    assert!(last_agent_entry(&evs).unwrap().text.contains("You said: hello again"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn send_later_waits_for_its_time_with_one_timer() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == feature::SEND_LATER));
    let tid = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    let at = now() + 900;
    let r = c
        .call::<ThreadSend>(ThreadSendParams {
            id: tid.clone(),
            text: "later words".into(),
            attachments: None,
            at: Some(at),
            mentions: None,
        })
        .await
        .unwrap();
    assert!(r.queued, "an idle thread still waits for the time");
    let q = detail(&c, &tid).await.queue;
    assert_eq!((q.len(), q[0].send_at), (1, Some(at)));
    let t0 = Instant::now();
    let evs = ev
        .until(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::User(u), .. }) if u.text == "later words"))
        .await;
    assert!(!evs.is_empty());
    assert!(t0.elapsed() >= Duration::from_millis(500), "sent early: {:?}", t0.elapsed());
    ev.until_run_ends(&tid).await;

    // Moved later, then sent now by taking its time away.
    let r = c
        .call::<ThreadSend>(ThreadSendParams {
            id: tid.clone(),
            text: "much later".into(),
            attachments: None,
            at: Some(now() + 3_600_000),
            mentions: None,
        })
        .await
        .unwrap();
    assert!(r.queued);
    let q = detail(&c, &tid).await.queue;
    c.call::<ThreadRequeue>(ThreadRequeueParams {
        id: tid.clone(),
        queued_id: q[0].id.clone(),
        text: Some("now, reworded".into()),
        at: Some(0),
        to: None,
    })
    .await
    .unwrap();
    let evs = ev.until_run_ends(&tid).await;
    let said = last_agent_entry(&evs).map(|a| a.text).unwrap_or_default();
    assert!(said.contains("You said: now, reworded"), "{said:?} {:?}", evs.iter().map(Event::name).collect::<Vec<_>>());
    let far = c
        .call::<ThreadSend>(ThreadSendParams {
            id: tid.clone(),
            text: "x".into(),
            attachments: None,
            at: Some(now() + 400 * 86_400_000),
            mentions: None,
        })
        .await;
    assert!(matches!(far, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_test_clock_moves_send_later_on_without_waiting() {
    let h = Harness::with(|c| c.test_clock = true).await;
    let (c, _, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    let r = c
        .call::<ThreadSend>(ThreadSendParams {
            id: tid.clone(),
            text: "in an hour".into(),
            attachments: None,
            at: Some(now() + 3_600_000),
            mentions: None,
        })
        .await
        .unwrap();
    assert!(r.queued);
    // Nothing is due in the next half second.
    let quiet = tokio::time::timeout(
        Duration::from_millis(500),
        ev.until(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::User(u), .. }) if u.text == "in an hour")),
    )
    .await;
    assert!(quiet.is_err(), "sent before its time");
    let t0 = Instant::now();
    let moved = c.call_value("test.clock", serde_json::json!({ "advance": 3_600_000 })).await.unwrap();
    assert!(moved["now"].as_i64().unwrap() >= now() + 3_590_000);
    ev.until(|e| matches!(e, Event::Entry(EntryEvent { entry: Entry::User(u), .. }) if u.text == "in an hour")).await;
    assert!(t0.elapsed() < Duration::from_secs(5), "the timer did not read the moved clock: {:?}", t0.elapsed());
    ev.until_run_ends(&tid).await;

    // An engine without --test-clock has no such method.
    let plain = Harness::new().await;
    let (c2, _, _) = plain.client().await;
    let no = c2.call_value("test.clock", serde_json::json!({ "advance": 1 })).await;
    assert!(matches!(no, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{no:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn after_stop_the_queue_waits_until_it_is_edited() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "slow")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid)).await;
    assert!(c.send(&tid, "next one").await.unwrap());
    c.stop(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let d = detail(&c, &tid).await;
    assert_eq!(d.queue.len(), 1, "a stop holds the queue");
    assert_eq!(d.shell.run, RunState::Idle);
    c.call::<ThreadRequeue>(ThreadRequeueParams {
        id: tid.clone(),
        queued_id: d.queue[0].id.clone(),
        text: None,
        at: None,
        to: None,
    })
    .await
    .unwrap();
    let evs = ev.until_run_ends(&tid).await;
    assert!(last_agent_entry(&evs).unwrap().text.contains("You said: next one"));
}

async fn upload(c: &lumen_client::Client, name: &str, mime: &str, data: &[u8]) -> Attachment {
    let id = c
        .call::<AttachmentBegin>(AttachmentBeginParams {
            name: name.into(),
            mime: mime.into(),
            size: data.len() as u64,
        })
        .await
        .unwrap()
        .id;
    for (i, chunk) in data.chunks(100_000).enumerate() {
        c.call::<AttachmentChunk>(AttachmentChunkParams {
            id: id.clone(),
            seq: i as u32,
            data: lumen_engine::util::b64_encode(chunk),
        })
        .await
        .unwrap();
    }
    c.call::<AttachmentEnd>(AttachmentEndParams { id }).await.unwrap().attachment
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn attachments_upload_read_back_and_go_with_a_message() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == feature::ATTACHMENTS));
    let picture: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
    let a = upload(&c, "../shot.png", "image/png", &picture).await;
    assert_eq!((a.name.as_str(), a.kind, a.size), ("shot.png", AttachmentKind::Image, 300_000));
    let r =
        c.call::<AttachmentRead>(AttachmentReadParams { id: a.id.clone(), from: 1000, limit: 50_000 }).await.unwrap();
    assert_eq!(r.total, 300_000);
    assert_eq!(lumen_engine::util::b64_decode(&r.data).unwrap(), picture[1000..51_000]);
    let on_disk = h.tmp.path().join("notes.txt");
    std::fs::write(&on_disk, "some notes\n").unwrap();
    let b = c
        .call::<AttachmentFromPath>(AttachmentFromPathParams { path: on_disk.to_string_lossy().into_owned() })
        .await
        .unwrap()
        .attachment;
    assert_eq!(
        (b.name.as_str(), b.mime.as_str(), b.kind, b.size),
        ("notes.txt", "text/plain", AttachmentKind::File, 11)
    );

    let mut p = create(None, Access::FullAccess, "look at these");
    p.attachments = Some(vec![a.id.clone(), b.id.clone()]);
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_run_ends(&tid).await;
    assert!(last_agent_entry(&evs).unwrap().text.contains("Attached: shot.png, notes.txt."));
    let d = detail(&c, &tid).await;
    let Entry::User(u) = &d.entries[0] else { panic!() };
    assert_eq!(
        u.attachments.as_ref().unwrap().iter().map(|x| x.id.clone()).collect::<Vec<_>>(),
        [a.id.clone(), b.id.clone()]
    );
    // Queued with its attachments while the agent works.
    c.send(&tid, "slow").await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid)).await;
    let r = c
        .call::<ThreadSend>(ThreadSendParams {
            id: tid.clone(),
            text: "and this".into(),
            attachments: Some(vec![b.id.clone()]),
            at: None,
            mentions: None,
        })
        .await
        .unwrap();
    assert!(r.queued);
    assert_eq!(detail(&c, &tid).await.queue[0].attachments.as_ref().unwrap()[0].id, b.id);
    c.stop(&tid).await.unwrap();

    // The limits.
    let big = c
        .call::<AttachmentBegin>(AttachmentBeginParams {
            name: "big".into(),
            mime: "image/png".into(),
            size: 20 * 1024 * 1024 + 1,
        })
        .await;
    assert!(matches!(big, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    let id = c
        .call::<AttachmentBegin>(AttachmentBeginParams {
            name: "x.bin".into(),
            mime: "application/octet-stream".into(),
            size: 10,
        })
        .await
        .unwrap()
        .id;
    let wrong = c.call::<AttachmentChunk>(AttachmentChunkParams { id: id.clone(), seq: 3, data: "AAAA".into() }).await;
    assert!(matches!(wrong, Err(Error::Api { code: ErrorCode::Conflict, .. })));
    c.call::<AttachmentChunk>(AttachmentChunkParams { id: id.clone(), seq: 0, data: "AAAA".into() }).await.unwrap();
    let short = c.call::<AttachmentEnd>(AttachmentEndParams { id: id.clone() }).await;
    assert!(matches!(short, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    let notb64 = c.call::<AttachmentChunk>(AttachmentChunkParams { id, seq: 1, data: "**".into() }).await;
    assert!(matches!(notb64, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    let mut many = create(None, Access::FullAccess, "too many");
    many.attachments = Some(vec![a.id.clone(); 11]);
    let r = c.create_thread(many).await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    let mut gone = create(None, Access::FullAccess, "gone");
    gone.attachments = Some(vec!["a-nope".into()]);
    assert!(matches!(c.create_thread(gone).await, Err(Error::Api { code: ErrorCode::NotFound, .. })));
}
