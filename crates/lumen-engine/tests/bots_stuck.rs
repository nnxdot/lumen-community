//! Round 9 (docs/BOTS.md, "How a bot answers"): a job that shows no progress says so once its `stuckAfter` has passed,
//! the bot carries when it got stuck, and at three times that the job is stopped with a line that says why. The
//! minute is shortened to one second for this test binary alone (`LUMEN_NEXT_BOT_MINUTE_MS`). The Demo agent only.

mod common;

use std::time::Duration;

use common::*;
use lumen_client::Client;
use lumen_proto::*;

fn change(id: Option<&str>) -> BotPutParams {
    BotPutParams {
        id: id.map(str::to_string),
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
    }
}

async fn entries(c: &Client, tid: &str) -> Vec<Entry> {
    let d = c.open_thread(tid).await.unwrap();
    c.call::<ThreadClose>(IdParams { id: tid.into() }).await.unwrap();
    d.entries
}

fn kinds(e: &[Entry]) -> Vec<BotNoteKind> {
    e.iter().filter_map(|x| if let Entry::Notice(n) = x { n.bot.as_ref().map(|b| b.kind) } else { None }).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_job_with_no_progress_says_it_is_stuck_then_is_stopped() {
    // SAFETY: set before the engine starts, in a test binary of its own with this one test.
    unsafe { std::env::set_var("LUMEN_NEXT_BOT_MINUTE_MS", "1000") };
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let id = c.call::<BotsGet>(BotsGetParams::default()).await.unwrap().bots[0].id.clone();
    let talk = BotTalk { say_working: false, stuck_after: 1, ..BotTalk::default() };
    let l = c.call::<BotsPut>(BotPutParams { talk: Some(talk), ..change(Some(&id)) }).await.unwrap().bot;
    let scout = c.call::<BotsPut>(BotPutParams { name: Some("Scout".into()), ..change(None) }).await.unwrap().bot;
    // Lumi waits on Scout's slow answer with her own call open: her job shows nothing new.
    let r = c
        .call::<BotSend>(BotSendParams { id: l.id.clone(), text: "Ask Scout.\ntool: ask_bot {\"bot\":\"Scout\",\"text\":\"slow\"}".into(), attachments: vec![] })
        .await
        .unwrap();
    assert!(r.started);
    ev.until(|e| matches!(e, Event::Bot(b) if b.bot.id == l.id && b.bot.stuck_since.is_some())).await;
    let e = entries(&c, &l.thread_id).await;
    let stuck = e
        .iter()
        .find_map(|x| if let Entry::Notice(n) = x { n.bot.as_ref().filter(|b| b.kind == BotNoteKind::Stuck) } else { None })
        .expect("a stuck line");
    assert_eq!(stuck.text.as_deref(), Some("mcp__lumen__ask_bot"));
    assert!(stuck.minutes.is_some_and(|m| m >= 1));
    assert!(!kinds(&e).contains(&BotNoteKind::Working), "say_working is off");
    // Three times that and it is stopped, with its line, and it is no longer stuck.
    ev.until(|e| matches!(e, Event::Bot(b) if b.bot.id == l.id && b.bot.run != RunState::Working)).await;
    for _ in 0..50 {
        if kinds(&entries(&c, &l.thread_id).await).contains(&BotNoteKind::Stopped) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let e = entries(&c, &l.thread_id).await;
    assert!(kinds(&e).contains(&BotNoteKind::Stopped), "{:?}", kinds(&e));
    let a = e.iter().rev().find_map(|x| if let Entry::Agent(a) = x { Some(a) } else { None }).unwrap();
    assert_eq!(a.state, AgentEntryState::Stopped);
    let now = c.call::<BotsGet>(BotsGetParams::default()).await.unwrap().bots.into_iter().find(|b| b.id == l.id).unwrap();
    assert!(now.stuck_since.is_none());
    let _ = c.call::<ThreadStop>(IdParams { id: scout.thread_id }).await;
}
