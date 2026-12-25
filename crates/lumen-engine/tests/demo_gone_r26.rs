//! Round 26, lane engine (Sam's 50: "remove demo agents from mobile and pc entirely from the full build"): the app's
//! engine no longer has the scripted agent. Her data folder, kept by a build whose app had the Demo agent (`fake`),
//! holds a thread on it, her default agent naming it, a second Demo agent and a bot on it. Opened by an engine
//! without the scripted agent, nothing of it is deleted, every thread opens and reads as it was, the agent is offered
//! nowhere, and a message to its thread is refused as for any agent that is gone, rather than crash anything.

mod common;

use common::*;
use lumen_client::{Client, Options};
use lumen_proto::*;

fn bot(name: &str, agent: &str) -> BotPutParams {
    BotPutParams {
        id: None,
        name: Some(name.into()),
        face: None,
        agent_id: Some(agent.into()),
        model: None,
        effort: None,
        brief: Some("Short and plain.".into()),
        access: None,
        caps: None,
        on: None,
        watch: None,
        order: None,
        talk: None,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn her_demo_agent_data_opens_without_it() {
    // Kept by the build before: the Demo agent on, as the app had it.
    let mut h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::AcceptEdits, "hello there")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    let before = c.open_thread(&tid).await.unwrap();
    assert!(before.entries.len() >= 2, "her message and its reply: {:?}", before.entries);
    c.call::<SettingsSet>(SettingsSetParams { default_agent: Some("fake".into()), ..Default::default() }).await.unwrap();
    let two = c
        .call::<InstancePut>(InstancePutParams { base: Some("fake".into()), name: "Demo agent (two)".into(), ..Default::default() })
        .await
        .unwrap()
        .instance
        .id;
    assert_eq!(two, "fake~two");
    let b = c.call::<BotsPut>(bot("Demo bot", "fake")).await.unwrap().bot;
    drop(c);
    h.shutdown().await;

    // This build's app: no scripted agent.
    let cfg = lumen_engine::Config { fake_agent: false, ..config(&h.home(), None) };
    h.running = Some(lumen_engine::start(cfg, Some(0)).await.expect("engine starts"));
    let opts = Options { home: Some(h.home()), client_name: "test".into(), ..Options::default() };
    let (c, snap, rx) = Client::connect(opts).await.expect("client connects");
    let mut ev = Events(rx);

    // Offered nowhere: not among the agents, not as a second instance, never the engine's test switch.
    assert!(!snap.agents.iter().any(|a| lumen_proto::base_of(&a.id) == "fake"), "{:?}", snap.agents);
    assert!(!snap.engine.features.iter().any(|f| f == "fake-agent"));
    let s = c.call::<SettingsGet>(Empty {}).await.unwrap();
    assert!(!s.instances.unwrap_or_default().iter().any(|i| i.id == "fake~two"));
    // Her default is kept as she set it (the app falls back from an agent that is gone, as for any agent).
    assert_eq!(s.settings.default_agent.as_deref(), Some("fake"));

    // The thread is listed and reads as it was.
    let shell = snap.threads.iter().find(|t| t.id == tid).expect("her Demo agent thread is listed");
    assert_eq!(shell.agent_id, "fake");
    let after = c.open_thread(&tid).await.unwrap();
    assert_eq!(after.entries, before.entries);
    // Her bot is kept, on the agent it had.
    let bots = c.call::<BotsGet>(BotsGetParams::default()).await.unwrap().bots;
    assert_eq!(bots.iter().find(|x| x.id == b.id).map(|x| x.agent_id.as_str()), Some("fake"));

    // Another instance added now keeps the Demo agent's in the file (never written over).
    c.call::<InstancePut>(InstancePutParams { base: Some("claude".into()), name: "Claude Code (work)".into(), ..Default::default() })
        .await
        .unwrap();
    let file = std::fs::read_to_string(h.home().join("agent-instances.json")).unwrap();
    let kept: Vec<serde_json::Value> = serde_json::from_str(&file).unwrap();
    let ids: Vec<&str> = kept.iter().filter_map(|d| d["id"].as_str()).collect();
    assert!(ids.contains(&"fake~two") && ids.contains(&"claude~work"), "{ids:?}");

    // A message to its thread is refused, as for any agent that is gone; nothing of the thread changes, and the
    // engine goes on (it still answers).
    let r = c.send(&tid, "again").await;
    assert!(matches!(r, Err(lumen_client::Error::Api { code: ErrorCode::BadRequest, .. })), "{r:?}");
    assert_eq!(c.open_thread(&tid).await.unwrap().entries, before.entries);
    assert!(!ev.drain().iter().any(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.run == RunState::Working)));
    c.call::<SettingsGet>(Empty {}).await.unwrap();
    h.shutdown().await;
}
