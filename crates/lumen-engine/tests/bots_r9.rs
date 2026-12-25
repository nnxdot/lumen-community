//! Round 9 (docs/BOTS.md, "How a bot answers"), with the Demo agent as each bot's agent: a bot's last thing said for
//! the chat list, a quick answer and its hand-over to a full job, what an answer ends with (thread cards, sources,
//! pictures) taken out of its words, search in a bot's conversations and memory, a secret asked for privately, "Working
//! on it" after ten quiet seconds, and what a bot has been doing told to its next job. No real agent is ever started.

mod common;

use std::time::Duration;

use common::*;
use lumen_client::Client;
use lumen_proto::*;

async fn bots(c: &Client) -> BotsState {
    c.call::<BotsGet>(BotsGetParams::default()).await.unwrap()
}

fn change(id: &str) -> BotPutParams {
    BotPutParams {
        id: Some(id.into()),
        name: None,
        face: None,
        agent_id: None,
        model: None,
        effort: None,
        brief: None,
        access: None,
        caps: None,
        on: None,
        watch: None,
        order: None,
        talk: None,
    }
}

async fn put(c: &Client, p: BotPutParams) -> Bot {
    c.call::<BotsPut>(p).await.unwrap().bot
}

/// Lumi on the Demo agent, on, at Plan, answering as `talk` says.
async fn lumi(c: &Client, talk: BotTalk) -> Bot {
    let id = bots(c).await.bots[0].id.clone();
    put(c, BotPutParams { on: Some(true), agent_id: Some("fake".into()), talk: Some(talk), ..change(&id) }).await
}

async fn bot(c: &Client, id: &str) -> Bot {
    bots(c).await.bots.into_iter().find(|b| b.id == id).unwrap()
}

async fn entries(c: &Client, tid: &str) -> Vec<Entry> {
    let d = c.open_thread(tid).await.unwrap();
    c.call::<ThreadClose>(IdParams { id: tid.into() }).await.unwrap();
    d.entries
}

/// Waits until the bot's conversation holds what `f` wants, a minute at most.
async fn until(c: &Client, tid: &str, f: impl Fn(&[Entry]) -> bool) -> Vec<Entry> {
    for _ in 0..600 {
        let e = entries(c, tid).await;
        if f(&e) {
            return e;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("never: {:#?}", entries(c, tid).await);
}

fn replies(e: &[Entry]) -> Vec<&AgentEntry> {
    e.iter().filter_map(|x| if let Entry::Agent(a) = x { Some(a) } else { None }).collect()
}

fn notes(e: &[Entry], kind: BotNoteKind) -> Vec<&BotNote> {
    e.iter()
        .filter_map(|x| if let Entry::Notice(n) = x { n.bot.as_ref().filter(|b| b.kind == kind) } else { None })
        .collect()
}

fn idle(e: &[Entry]) -> bool {
    !replies(e).is_empty() && replies(e).iter().all(|a| a.state != AgentEntryState::Working)
}

async fn send(c: &Client, b: &Bot, text: &str) {
    let r = c.call::<BotSend>(BotSendParams { id: b.id.clone(), text: text.into(), attachments: vec![] }).await.unwrap();
    assert!(r.started, "{r:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_last_thing_said_follows_the_conversation() {
    let h = Harness::new().await;
    let (c, _, _ev) = h.client().await;
    let l = lumi(&c, BotTalk::default()).await;
    assert!(l.last.is_none());
    send(&c, &l, "What needs me?").await;
    let mine = bot(&c, &l.id).await.last.unwrap();
    assert_eq!((mine.by, mine.text.as_str()), (BotLastBy::You, "What needs me?"));
    until(&c, &l.thread_id, idle).await;
    let b = bot(&c, &l.id).await;
    let last = b.last.unwrap();
    assert_eq!(last.by, BotLastBy::Bot);
    assert!(last.text.contains("list_threads") && !last.text.contains('\n') && !last.text.contains("**"), "{}", last.text);
    // The talk settings are kept and checked.
    assert_eq!(b.talk, BotTalk::default());
    let bad = c.call::<BotsPut>(BotPutParams { talk: Some(BotTalk { stuck_after: 0, ..BotTalk::default() }), ..change(&l.id) }).await;
    assert!(bad.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_quick_answer_runs_without_tools_and_hands_over_when_asked_to() {
    let h = Harness::new().await;
    let (c, _, _ev) = h.client().await;
    let l = lumi(&c, BotTalk { quick: true, ..BotTalk::default() }).await;
    // A question that needs no work: answered by the agent alone, no Lumen tools, no steps.
    send(&c, &l, "What is a monad?").await;
    let e = until(&c, &l.thread_id, idle).await;
    let r = replies(&e);
    assert_eq!(r.len(), 1);
    assert!(r[0].steps.is_empty() && r[0].text.starts_with("You said: What is a monad?"), "{:?}", r[0]);
    assert_eq!(bot(&c, &l.id).await.runs_hour, 1);
    // The quick run says it needs the computer: the same message goes to a full job, which uses the tools, and the
    // quick reply says nothing. It counts once against the guard.
    send(&c, &l, "Tell me something\nLUMEN-JOB").await;
    let e = until(&c, &l.thread_id, |e| replies(e).len() == 3 && idle(e)).await;
    let r = replies(&e);
    assert_eq!(r[1].text, "", "the handed-over quick reply is empty");
    assert_eq!(r[2].steps[0].title.as_deref(), Some("mcp__lumen__list_threads"), "{:?}", r[2]);
    assert!(e.iter().any(|x| matches!(x, Entry::Notice(n) if n.notice == Notice::Retried)));
    assert_eq!(bot(&c, &l.id).await.runs_hour, 2);
    // A message about the person's threads goes to a full job at once.
    send(&c, &l, "What needs me in my threads?").await;
    let e = until(&c, &l.thread_id, |e| replies(e).len() == 4 && idle(e)).await;
    assert!(!replies(&e)[3].steps.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_an_answer_ends_with_goes_under_it() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "hello there")).await.unwrap();
    ev.until_idle(&tid).await;
    let l = lumi(&c, BotTalk { quick: true, ..BotTalk::default() }).await;
    // A picture made during the job in the bot's folder, one outside it, and a source; through a quick answer, whose
    // words the Demo agent echoes.
    let folder = h.home().join("bots").join(&l.id);
    std::fs::write(folder.join("chart.png"), b"\x89PNG\r\n\x1a\nmade-up").unwrap();
    let outside = h.home().join("elsewhere.png");
    std::fs::write(&outside, b"\x89PNG\r\n\x1a\n").unwrap();
    let msg = format!(
        "hi\nLUMEN-THREAD: {tid}\nLUMEN-THREAD: t-nobody\nLUMEN-SOURCE: https://example.com/notes Release notes\nLUMEN-IMAGE: chart.png\nLUMEN-IMAGE: {}",
        outside.display()
    );
    send(&c, &l, &msg).await;
    let e = until(&c, &l.thread_id, |e| idle(e) && notes(e, BotNoteKind::Parts).len() == 2).await;
    let r = replies(&e);
    assert!(!r[0].text.contains("LUMEN-"), "markers come out of the words: {}", r[0].text);
    let parts = notes(&e, BotNoteKind::Parts);
    let p = parts.iter().find(|p| p.text.is_none()).unwrap();
    assert_eq!(p.entry_id.as_deref(), Some(r[0].id.as_str()));
    assert_eq!(p.threads, vec![tid.clone()], "only the person's own threads");
    assert_eq!(p.sources, vec![BotSource { url: "https://example.com/notes".into(), title: "Release notes".into() }]);
    assert_eq!(p.pictures.len(), 1);
    assert_eq!(p.pictures[0].name, "chart.png");
    let missed = parts.iter().find(|p| p.text.is_some()).unwrap();
    assert!(missed.text.as_deref().unwrap().starts_with("1 picture"), "{missed:?}");
    // A full job's answer naming a thread by its id gets its card too.
    put(&c, BotPutParams { talk: Some(BotTalk::default()), ..change(&l.id) }).await;
    send(&c, &l, "What needs me?").await;
    let e = until(&c, &l.thread_id, |e| replies(e).len() == 2 && idle(e) && notes(e, BotNoteKind::Parts).len() == 3).await;
    let last = notes(&e, BotNoteKind::Parts).into_iter().last().unwrap();
    assert_eq!(last.threads, vec![tid]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn search_finds_words_in_its_conversations_and_its_memory() {
    let h = Harness::new().await;
    let (c, _, _ev) = h.client().await;
    let l = lumi(&c, BotTalk::default()).await;
    send(&c, &l, "Watch the relay tests for me").await;
    until(&c, &l.thread_id, idle).await;
    let old = c.call::<BotFresh>(IdParams { id: l.id.clone() }).await.unwrap().bot;
    let mem = h.home().join("bots").join(&l.id).join("memory");
    std::fs::create_dir_all(mem.join("notes")).unwrap();
    std::fs::write(mem.join("notes/relay.md"), "The relay tests take about four minutes on build-box.\n").unwrap();
    std::fs::write(mem.join(".hidden"), "relay tests").unwrap();
    let mut found = vec![];
    for _ in 0..50 {
        found = c.call::<BotSearch>(BotSearchParams { id: Some(l.id.clone()), query: "relay tests".into(), limit: None }).await.unwrap().hits;
        if found.iter().any(|h| h.thread_id.is_some()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let chat = found.iter().find(|h| h.thread_id.is_some()).expect("a message");
    assert_eq!(chat.thread_id.as_deref(), Some(l.thread_id.as_str()), "an earlier conversation is searched");
    assert_ne!(old.thread_id, l.thread_id);
    assert!(chat.snippet.contains("relay"));
    let files: Vec<&str> = found.iter().filter_map(|h| h.file.as_deref()).collect();
    assert_eq!(files, vec!["notes/relay.md"], "hidden files are left out");
    // Every bot's, and the person's own threads never.
    let tid = c.create_thread(create(None, Access::Plan, "relay tests everywhere")).await.unwrap();
    let all = c.call::<BotSearch>(BotSearchParams { id: None, query: "relay".into(), limit: Some(10) }).await.unwrap().hits;
    assert!(all.iter().all(|h| h.thread_id.as_deref() != Some(tid.as_str())));
    assert!(c.call::<BotSearch>(BotSearchParams { id: Some("b-none".into()), query: "x".into(), limit: None }).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_secret_is_asked_privately_and_kept_out_of_the_conversation() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let l = lumi(&c, BotTalk::default()).await;
    send(&c, &l, "tool: request_secret {\"name\":\"STRIPE_SECRET_KEY\",\"purpose\":\"To read last week's refunds.\"}").await;
    ev.until(|e| matches!(e, Event::Bot(b) if b.bot.id == l.id && b.bot.secret.is_some())).await;
    let ask = bot(&c, &l.id).await.secret.unwrap();
    assert_eq!((ask.name.as_str(), ask.purpose.as_str()), ("STRIPE_SECRET_KEY", "To read last week's refunds."));
    // A wrong ask is refused; the right one is taken.
    assert!(c.call::<BotSecret>(BotSecretParams { id: l.id.clone(), ask_id: "sk-x".into(), value: Some("v".into()) }).await.is_err());
    c.call::<BotSecret>(BotSecretParams { id: l.id.clone(), ask_id: ask.id.clone(), value: Some("sk_test_51abc".into()) }).await.unwrap();
    let e = until(&c, &l.thread_id, idle).await;
    let file = h.home().join("bots").join(&l.id).join("secrets").join("STRIPE_SECRET_KEY");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "sk_test_51abc");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    }
    let all = serde_json::to_string(&e).unwrap();
    assert!(!all.contains("sk_test_51abc"), "the value never reaches the conversation");
    assert!(replies(&e)[0].text.contains("saved in the file"), "{}", replies(&e)[0].text);
    assert_eq!(notes(&e, BotNoteKind::Secret).len(), 1);
    assert!(bot(&c, &l.id).await.secret.is_none());
    // Declined: the job is told so.
    send(&c, &l, "tool: request_secret {\"name\":\"API_TOKEN\",\"purpose\":\"x\"}").await;
    ev.until(|e| matches!(e, Event::Bot(b) if b.bot.id == l.id && b.bot.secret.is_some())).await;
    let ask = bot(&c, &l.id).await.secret.unwrap();
    c.call::<BotSecret>(BotSecretParams { id: l.id.clone(), ask_id: ask.id, value: None }).await.unwrap();
    let e = until(&c, &l.thread_id, |e| replies(e).len() == 2 && idle(e)).await;
    assert!(replies(&e)[1].text.contains("did not give API_TOKEN"));
    // A name that is not a variable's is refused before anything is asked.
    send(&c, &l, "tool: request_secret {\"name\":\"rm -rf\",\"purpose\":\"x\"}").await;
    let e = until(&c, &l.thread_id, |e| replies(e).len() == 3 && idle(e)).await;
    assert!(replies(&e)[2].text.contains("(refused)"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn working_on_it_after_ten_quiet_seconds_and_the_week_told_to_the_next_job() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let l = lumi(&c, BotTalk::default()).await;
    let scout = put(
        &c,
        BotPutParams { id: None, name: Some("Scout".into()), agent_id: Some("fake".into()), ..change("") },
    )
    .await;
    // Lumi waits on Scout's slow answer, saying nothing: after ten seconds she says she's on it, once.
    send(&c, &l, "Ask Scout.\ntool: ask_bot {\"bot\":\"Scout\",\"text\":\"slow\"}").await;
    let e = until(&c, &l.thread_id, |e| !notes(e, BotNoteKind::Working).is_empty()).await;
    assert_eq!(notes(&e, BotNoteKind::Working).len(), 1);
    assert_eq!(bot(&c, &l.id).await.last.unwrap().by, BotLastBy::Line);
    c.call::<ThreadStop>(IdParams { id: scout.thread_id.clone() }).await.unwrap();
    until(&c, &l.thread_id, idle).await;
    // Her next job is told what she did, and activity.md holds it.
    send(&c, &l, "given").await;
    until(&c, &l.thread_id, |e| replies(e).len() == 2 && idle(e)).await;
    let md = std::fs::read_to_string(h.home().join("bots").join(&l.id).join("activity.md")).unwrap();
    assert!(md.contains("in its chat, “Ask Scout. tool: ask_bot"), "{md}");
    let _ = ev.drain();
}
