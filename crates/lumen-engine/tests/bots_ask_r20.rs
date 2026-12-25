//! R20-LUMIASK: a bot's agent asks the person with its own question tool (as Claude Code's `AskUserQuestion` does in
//! a bot's job), and the person answers it in the bot's chat. Redfox pressed a choice on Lumi's card four times and
//! was told "That did not go through." each time: the card asked two questions, the chat drew only the first, and its
//! key sent one `choiceId`, which the engine refuses on a card of several questions (`bad-request`). The Demo agent
//! only; no real agent is ever started.

mod common;

use std::time::Duration;

use common::*;
use lumen_client::{Client, Error};
use lumen_proto::*;

async fn lumi(c: &Client) -> Bot {
    let id = c.call::<BotsGet>(BotsGetParams::default()).await.unwrap().bots[0].id.clone();
    c.call::<BotsPut>(BotPutParams {
        id: Some(id),
        name: None,
        face: None,
        agent_id: Some("fake".into()),
        model: None,
        effort: None,
        brief: None,
        access: None,
        caps: None,
        on: Some(true),
        watch: None,
        order: None,
        talk: None,
    })
    .await
    .unwrap()
    .bot
}

async fn send(c: &Client, b: &Bot, text: &str) {
    let r =
        c.call::<BotSend>(BotSendParams { id: b.id.clone(), text: text.into(), attachments: vec![] }).await.unwrap();
    assert!(r.started, "{r:?}");
}

/// The bot's chat as the app opens it, until `f` holds (a minute at most).
async fn until(c: &Client, tid: &str, f: impl Fn(&ThreadDetail) -> bool) -> ThreadDetail {
    for _ in 0..600 {
        let d = c.open_thread(tid).await.unwrap();
        if f(&d) {
            return d;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("never: {:#?}", c.open_thread(tid).await.unwrap());
}

fn question(d: &ThreadDetail) -> Option<QuestionPending> {
    d.pending.iter().find_map(|p| if let Pending::Question(q) = p { Some(q.clone()) } else { None })
}

fn last_reply(d: &ThreadDetail) -> Option<&AgentEntry> {
    d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a) } else { None })
}

fn said(d: &ThreadDetail) -> Vec<String> {
    d.entries.iter().filter_map(|e| if let Entry::User(u) = e { Some(u.text.clone()) } else { None }).collect()
}

fn done_with(d: &ThreadDetail, words: &str) -> bool {
    last_reply(d).is_some_and(|a| a.state == AgentEntryState::Done && a.text.contains(words))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bots_card_of_two_questions_is_answered_whole() {
    let h = Harness::new().await;
    let (c, _, _ev) = h.client().await;
    let l = lumi(&c).await;
    send(&c, &l, "ask-questions").await;
    let d = until(&c, &l.thread_id, |d| question(d).is_some()).await;
    let q = question(&d).unwrap();
    // The card holds two questions: the second is in `more`.
    assert_eq!(q.more.as_ref().map(Vec::len), Some(1), "{q:#?}");
    // The bug as Redfox met it: the chat's key sent one choice for the first question alone. Refused, every time.
    for _ in 0..4 {
        let r = c
            .answer(PendingAnswerParams { id: q.id.clone(), choice_id: Some("unit".into()), ..Default::default() })
            .await;
        assert!(matches!(r, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{r:?}");
    }
    // The fix: every question answered at once, as a thread's card does.
    let a = |ids: &[&str]| QuestionAnswer { choice_ids: ids.iter().map(|x| x.to_string()).collect(), text: None };
    c.answer(PendingAnswerParams {
        id: q.id.clone(),
        answers: Some(vec![a(&["unit", "lint"]), a(&["dist"])]),
        ..Default::default()
    })
    .await
    .unwrap();
    let d = until(&c, &l.thread_id, |d| done_with(d, "Running")).await;
    assert!(d.pending.is_empty(), "{:#?}", d.pending);
    assert_eq!(
        last_reply(&d).unwrap().text.contains("Running Unit tests, Lint, and building into dist. Done."),
        true,
        "{:?}",
        last_reply(&d)
    );
    // What she answered is in the chat as her words.
    assert!(said(&d).iter().any(|w| w == "Checks: Unit tests, Lint\nBuild: dist"), "{:?}", said(&d));
    // Answered again: it no longer waits, said as a conflict (the app says so in words).
    let again = c
        .answer(PendingAnswerParams { id: q.id, answers: Some(vec![a(&["unit"]), a(&["dist"])]), ..Default::default() })
        .await;
    assert!(matches!(again, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{again:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bots_single_question_takes_a_choice_or_words() {
    let h = Harness::new().await;
    let (c, _, _ev) = h.client().await;
    let l = lumi(&c).await;
    // A choice key.
    send(&c, &l, "ask-one-question").await;
    let q = question(&until(&c, &l.thread_id, |d| question(d).is_some()).await).unwrap();
    assert_eq!(q.text, "What should I merge into main?");
    c.answer(PendingAnswerParams { id: q.id.clone(), choice_id: Some("c1".into()), ..Default::default() })
        .await
        .unwrap();
    let d = until(&c, &l.thread_id, |d| done_with(d, "Merging: Merge committed only. Done.")).await;
    assert!(said(&d).iter().any(|w| w == "Merge committed only"), "{:?}", said(&d));
    // Words typed in the bot's box while the question waits answer it.
    send(&c, &l, "ask-one-question").await;
    let q2 = question(&until(&c, &l.thread_id, |d| question(d).is_some_and(|x| x.id != q.id)).await).unwrap();
    c.answer(PendingAnswerParams {
        id: q2.id.clone(),
        text: Some("only the animate branch".into()),
        ..Default::default()
    })
    .await
    .unwrap();
    let d = until(&c, &l.thread_id, |d| done_with(d, "Merging: only the animate branch. Done.")).await;
    assert!(d.pending.is_empty());
    // A bot's message while its question waits is refused (the app answers the question with it instead).
    send(&c, &l, "ask-one-question").await;
    until(&c, &l.thread_id, |d| question(d).is_some()).await;
    let busy = c
        .call::<BotSend>(BotSendParams { id: l.id.clone(), text: "merge it".into(), attachments: vec![] })
        .await
        .unwrap();
    assert!(!busy.started, "{busy:?}");
}
