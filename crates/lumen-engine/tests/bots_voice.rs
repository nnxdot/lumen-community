//! Round 9, lane voice (docs/BOTS.md, "Talking with a bot out loud"), with the Demo agent as the bot's agent: what she
//! says in a call goes in as her message and its job is told it is read aloud; a typed message is not; hanging up
//! writes one `call` line with when the call began and how long it was, and the bot's last thing said; a call that
//! began in the future or over a day ago is refused. No real agent is ever started, nothing is heard or spoken.

mod common;

use std::time::Duration;

use common::*;
use lumen_client::Client;
use lumen_proto::*;

async fn lumi(c: &Client) -> Bot {
    let id = c.call::<BotsGet>(BotsGetParams::default()).await.unwrap().bots[0].id.clone();
    let p = BotPutParams {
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
        // A quick answer (no Lumen tools), so the Demo agent's `given` shows the block its job was given.
        talk: Some(BotTalk { quick: true, ..BotTalk::default() }),
    };
    c.call::<BotsPut>(p).await.unwrap().bot
}

async fn entries(c: &Client, tid: &str) -> Vec<Entry> {
    let d = c.open_thread(tid).await.unwrap();
    c.call::<ThreadClose>(IdParams { id: tid.into() }).await.unwrap();
    d.entries
}

fn replies(e: &[Entry]) -> Vec<&AgentEntry> {
    e.iter().filter_map(|x| if let Entry::Agent(a) = x { Some(a) } else { None }).collect()
}

async fn answered(c: &Client, tid: &str, n: usize) -> Vec<Entry> {
    for _ in 0..600 {
        let e = entries(c, tid).await;
        let r = replies(&e);
        if r.len() == n && r.iter().all(|a| a.state != AgentEntryState::Working) {
            return e;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("never answered: {:#?}", entries(c, tid).await);
}

const SPOKEN: &str = "The person is talking with you out loud, in a call";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_is_said_out_loud_is_her_message_and_its_job_answers_for_the_ear() {
    let h = Harness::new().await;
    let (c, _, _ev) = h.client().await;
    let l = lumi(&c).await;
    // Said out loud: her words are her message, and the job's brief says it is read aloud.
    let r = c.call::<BotSay>(BotSayParams { id: l.id.clone(), text: "given".into() }).await.unwrap();
    assert!(r.started, "{r:?}");
    let e = answered(&c, &l.thread_id, 1).await;
    assert!(e.iter().any(|x| matches!(x, Entry::User(u) if u.text == "given")), "{e:#?}");
    let first = replies(&e)[0].text.clone();
    assert!(first.contains(SPOKEN), "{first}");
    // Typed: the same words, no spoken brief.
    c.call::<BotSend>(BotSendParams { id: l.id.clone(), text: "given".into(), attachments: vec![] }).await.unwrap();
    let e = answered(&c, &l.thread_id, 2).await;
    assert!(!replies(&e)[1].text.contains(SPOKEN), "{}", replies(&e)[1].text);
    // Nothing said is refused as a typed message is.
    assert!(c.call::<BotSay>(BotSayParams { id: l.id.clone(), text: "  ".into() }).await.is_err());
    assert!(c.call::<BotSay>(BotSayParams { id: l.id.clone(), text: "a".repeat(4_001) }).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hanging_up_writes_one_call_line_with_how_long_it_was() {
    let h = Harness::new().await;
    let (c, _, _ev) = h.client().await;
    let l = lumi(&c).await;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let since = now - 72_000;
    c.call::<BotCall>(BotCallParams { id: l.id.clone(), since }).await.unwrap();
    let e = entries(&c, &l.thread_id).await;
    let calls: Vec<&BotNote> = e
        .iter()
        .filter_map(|x| if let Entry::Notice(n) = x { n.bot.as_ref().filter(|b| b.kind == BotNoteKind::Call) } else { None })
        .collect();
    assert_eq!(calls.len(), 1, "{e:#?}");
    assert_eq!(calls[0].since, Some(since));
    let s = calls[0].seconds.unwrap();
    assert!((72..=75).contains(&s), "{s}");
    let b = c.call::<BotsGet>(BotsGetParams::default()).await.unwrap().bots.into_iter().find(|b| b.id == l.id).unwrap();
    let last = b.last.unwrap();
    assert_eq!(last.by, BotLastBy::Line);
    assert!(last.text.starts_with("Call, 1:1"), "{}", last.text);
    // A call from the future, or older than a day, or with a bot that is not there.
    assert!(c.call::<BotCall>(BotCallParams { id: l.id.clone(), since: now + 10 * 60_000 }).await.is_err());
    assert!(c.call::<BotCall>(BotCallParams { id: l.id.clone(), since: now - 25 * 3_600_000 }).await.is_err());
    assert!(c.call::<BotCall>(BotCallParams { id: "b-none".into(), since }).await.is_err());
}
