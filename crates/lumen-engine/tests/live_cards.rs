// Full engine and client, including the event stream and reconnect snapshot.
// Uses only the harness agent and a temporary home.
mod common;

use common::*;
use lumen_proto::*;

#[tokio::test]
async fn live_cards_follow_completion_deletion_and_reconnect() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_LIVE_CARDS));
    let tid = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
    ev.until(|e| matches!(e, Event::Live(l) if l.live.threads.iter().any(|t| t.thread_id == tid && t.state == LiveState::Working))).await;
    ev.until(|e| matches!(e, Event::Live(l) if l.live.threads.iter().any(|t| t.thread_id == tid && t.state == LiveState::Done))).await;
    let ask = c.create_thread(create(None, Access::FullAccess, "a question")).await.unwrap();
    ev.until(|e| matches!(e, Event::Live(l) if l.live.threads.iter().any(|t| t.thread_id == ask && t.state == LiveState::Asks))).await;
    c.call::<ThreadDelete>(IdParams { id: tid.clone() }).await.unwrap();
    ev.until(|e| matches!(e, Event::Live(l) if l.live.threads.len() == 1 && l.live.threads[0].thread_id == ask)).await;
    let (second, _, _) = h.client().await;
    let now = second.call::<LiveGet>(Empty {}).await.unwrap();
    assert_eq!(now.threads.len(), 1);
    assert_eq!(now.threads[0].state, LiveState::Asks);
    c.stop(&ask).await.unwrap();
    ev.until_idle(&ask).await;
    c.call::<ThreadDelete>(IdParams { id: ask }).await.unwrap();
    ev.until(|e| matches!(e, Event::Live(l) if l.live.threads.is_empty())).await;
    let (third, _, _) = h.client().await;
    assert!(third.call::<LiveGet>(Empty {}).await.unwrap().threads.is_empty());
}
