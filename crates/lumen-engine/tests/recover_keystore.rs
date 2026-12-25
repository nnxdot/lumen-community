//! Round 16 (recover): a keystore that never answers (a Keychain waiting on a person, a busy Credential Manager, a
//! Secret Service that hangs) never stalls the engine: the call gives up after its limit with the reason, the next
//! ones are refused at once while it hasn't come back, and every other request is answered meanwhile. The stand-in
//! `hang` (its own test binary: the stand-in is chosen per process).
#![allow(dead_code)]

mod common;

use std::time::{Duration, Instant};

use common::*;
use lumen_proto::*;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_keystore_that_never_answers_gives_a_reason_and_the_engine_goes_on() {
    // SAFETY: before the engine starts; this binary has this one test.
    unsafe {
        std::env::set_var("LUMEN_KEYSTORE_STANDIN", "hang");
        std::env::set_var("LUMEN_KEYSTORE_WAIT_MS", "600");
    }
    let mut h = Harness::new().await;
    let (c, _, _ev) = h.client().await;
    let secret = McpValue { key: "SOME_TOKEN".into(), value: Some("s3cret-value".into()), secret: true, set: false };
    let t = Instant::now();
    let set = c.call::<AgentEnvSet>(AgentEnvSetParams { agent_id: "fake".into(), values: vec![secret.clone()] });
    // Meanwhile the engine answers others: a ping at once.
    let (r, _) = tokio::join!(set, async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let t = Instant::now();
        c.call_value("engine.ping", json!({})).await.unwrap();
        assert!(t.elapsed() < Duration::from_millis(300));
    });
    let e = r.expect_err("the keystore didn't answer");
    assert!(e.to_string().contains("didn't answer"), "{e}");
    assert!(t.elapsed() < Duration::from_secs(5), "given up after its limit: {:?}", t.elapsed());
    // While it hasn't come back, the next is refused at once.
    let t = Instant::now();
    let e = c.call::<AgentEnvSet>(AgentEnvSetParams { agent_id: "fake".into(), values: vec![secret] }).await.expect_err("refused");
    assert!(e.to_string().contains("isn't answering"), "{e}");
    assert!(t.elapsed() < Duration::from_millis(500));
    // Plain values need no keystore and are kept.
    c.call::<AgentEnvSet>(AgentEnvSetParams {
        agent_id: "fake".into(),
        values: vec![McpValue { key: "PLAIN".into(), value: Some("1".into()), secret: false, set: false }],
    })
    .await
    .unwrap();
    // Everything else works.
    c.call_value("health.get", json!({})).await.unwrap();
    h.shutdown().await;
}
