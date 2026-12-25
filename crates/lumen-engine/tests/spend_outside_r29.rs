//! r29-spending (Sam's 132): the agents' use outside Lumen through the client. A fixture home (never the person's)
//! holds a Claude Code session; `spend.get` starts its reading and answers at once, a `spend` event says when the
//! reading found it, and the next report has it, worked out from list prices. Settings' switch leaves it out and is
//! kept. An engine of stand-ins with no home of its own to read reads none. Only the fake agent is started.

mod common;

use common::*;
use lumen_proto::*;

async fn report(c: &lumen_client::Client) -> SpendReport {
    c.call::<SpendGet>(Empty {}).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn use_outside_lumen_is_read_on_ask_and_can_be_left_out() {
    let fx = TempDir::new("outside-home");
    let dir = fx.path().join(".claude/projects/-Users-you-work");
    std::fs::create_dir_all(&dir).unwrap();
    let at = lumen_engine::util::now_ms() - 60_000;
    let line = serde_json::json!({
        "type": "assistant", "sessionId": "elsewhere", "requestId": "r1", "timestamp": at,
        "message": {"id": "m1", "role": "assistant", "model": "claude-sonnet-4-5", "content": [],
            "usage": {"input_tokens": 1000, "output_tokens": 100, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0}}
    });
    std::fs::write(dir.join("elsewhere.jsonl"), format!("{line}\n")).unwrap();
    let home = fx.path().to_path_buf();
    let h = Harness::with(move |c| c.import_home = Some(home)).await;
    let (c, _snap, mut ev) = h.client().await;

    let first = report(&c).await.outside.expect("an engine that reads the histories says so");
    assert!(first.on);
    if first.read_at.is_none() {
        assert!(first.reading, "the first ask starts the reading");
        ev.until(|e| matches!(e, Event::Spend(s) if s.thread_id.is_none())).await;
    }
    let o = report(&c).await.outside.unwrap();
    assert!(!o.reading && o.read_at.is_some());
    assert_eq!(o.sources, vec![OutsideSource { agent: "claude".into(), files: 1, money: false }]);
    for range in [&o.day, &o.days30, &o.days90] {
        assert_eq!((range.sum.sum.replies, range.sum.sum.input, range.sum.sum.output), (1, 1000, 100));
        assert_eq!(range.sum.worked, 0.0);
        assert_eq!(range.sum.unpriced, 1);
        assert_eq!(range.agents[0].key, "claude");
        assert_eq!(range.models[0].key, "claude-sonnet-4-5");
    }
    assert_eq!(o.daily.replies.iter().sum::<u32>(), 1);
    assert_eq!(o.hourly.replies.iter().sum::<u32>(), 1);
    // Lumen's own figures are as they were: nothing of it is in the ledger.
    let r = report(&c).await;
    assert_eq!(r.month.replies, 0);

    // Settings' switch: off leaves it out (and says so), kept across a restart of the engine; on again reads.
    let off = c.call::<SpendOutsideSet>(SpendOutsideParams { on: false }).await.unwrap();
    assert!(!off.on);
    let o = report(&c).await.outside.unwrap();
    assert!(!o.on && o.month.agents.is_empty() && o.sources.is_empty());
    drop(c);
    let mut h = h;
    let fx_home = fx.path().to_path_buf();
    h.shutdown().await;
    let mut cfg = config(&h.home(), None);
    cfg.import_home = Some(fx_home);
    h.running = Some(lumen_engine::start(cfg, Some(0)).await.expect("engine starts again"));
    let (c, _snap, _ev) = h.client().await;
    assert!(!report(&c).await.outside.unwrap().on, "kept off");
    c.call::<SpendOutsideSet>(SpendOutsideParams { on: true }).await.unwrap();
    assert!(report(&c).await.outside.unwrap().on);

    // An engine of stand-ins (the tests', the checks') with no home set reads nothing of the person's.
    let plain = Harness::new().await;
    let (c2, _s, _e) = plain.client().await;
    assert!(report(&c2).await.outside.is_none());
}
