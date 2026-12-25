//! Several of one agent (r11-more; AGENTSETUP.md, "Several of one agent"): the demo agent as a second instance with
//! its own name, listed after its agent, run under its own id and counted apart; changed, kept across a restart and
//! taken away while its threads stay; what is refused. A stand-in of Claude Code as two instances: the second starts
//! with its own config folder in `CLAUDE_CONFIG_DIR`, the first with none. Only the fake agent and the stand-in are
//! started; no real agent's config folder is touched (each instance's folder is under the test's own data folder).

mod common;

use common::*;
use lumen_client::Error;
use lumen_proto::*;
use serde_json::json;

async fn put(c: &lumen_client::Client, p: InstancePutParams) -> Result<InstancePutReply, Error> {
    c.call::<InstancePut>(p).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_demo_agent_runs_as_two_instances_each_counted_apart() {
    let mut h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_AGENT_INSTANCES), "the engine names agent-instances");

    // Refused: an ACP agent (added again as another entry), no name, a home that is not a whole path, the first
    // instance taken away.
    let bad = |p: InstancePutParams| p;
    for p in [
        bad(InstancePutParams { base: Some("acp:goose".into()), name: "Goose 2".into(), ..Default::default() }),
        bad(InstancePutParams { base: Some("fake".into()), name: "  ".into(), ..Default::default() }),
        bad(InstancePutParams { base: Some("fake".into()), name: "x".into(), home: Some("relative/dir".into()), ..Default::default() }),
    ] {
        assert!(matches!(put(&c, p).await, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    }
    assert!(matches!(
        c.call::<InstanceRemove>(IdParams { id: "fake".into() }).await,
        Err(Error::Api { code: ErrorCode::BadRequest, .. })
    ));

    // A second demo agent: its id from its name, listed right after its agent with its own name and its agent named.
    let r = put(&c, InstancePutParams { base: Some("fake".into()), name: "Demo agent (two)".into(), ..Default::default() })
        .await
        .unwrap();
    assert_eq!(r.instance.id, "fake~two");
    assert_eq!((r.agent.id.as_str(), r.agent.name.as_str(), r.agent.base.as_deref()), ("fake~two", "Demo agent (two)", Some("fake")));
    assert!(r.agent.installed);
    let home = std::path::PathBuf::from(&r.instance.home);
    assert!(home.starts_with(h.home()) && home.is_dir(), "its own folder, in the data folder: {home:?}");
    assert_eq!(r.instance.env, vec!["LUMEN_NEXT_INSTANCE_HOME".to_string()]);
    let evs = ev.until(|e| matches!(e, Event::Agents(a) if a.agents.iter().any(|x| x.id == "fake~two"))).await;
    let Some(Event::Agents(a)) = evs.last() else { unreachable!() };
    let ids: Vec<&str> = a.agents.iter().map(|x| x.id.as_str()).collect();
    let at = ids.iter().position(|x| *x == "fake").unwrap();
    assert_eq!(ids.get(at + 1), Some(&"fake~two"), "{ids:?}");
    // A second one of the same name gets an id of its own.
    let r3 = put(&c, InstancePutParams { base: Some("fake".into()), name: "Two".into(), ..Default::default() }).await.unwrap();
    assert_eq!(r3.instance.id, "fake~two-2");

    // Settings lists them (a local connection).
    let s = c.call::<SettingsGet>(Empty {}).await.unwrap();
    let listed: Vec<String> = s.instances.unwrap_or_default().into_iter().map(|i| i.id).collect();
    assert_eq!(listed, vec!["fake~two".to_string(), "fake~two-2".to_string()]);

    // Each runs under its own id, and is counted apart.
    let mut p = create(None, Access::FullAccess, "spend $0.10");
    p.agent_id = "fake~two".into();
    let t2 = c.create_thread(p).await.unwrap();
    c.open_thread(&t2).await.unwrap();
    let evs = ev.until_idle(&t2).await;
    let entry = last_agent_entry(&evs).unwrap();
    assert_eq!(entry.agent_id, "fake~two");
    let t1 = c.create_thread(create(None, Access::FullAccess, "spend $0.30")).await.unwrap();
    c.open_thread(&t1).await.unwrap();
    ev.until_idle(&t1).await;
    let report = c.call::<SpendGet>(Empty {}).await.unwrap();
    let by: Vec<(String, i64)> = report.agents.iter().map(|r| (r.key.clone(), (r.sum.usd * 100.0).round() as i64)).collect();
    assert_eq!(by, vec![("fake".to_string(), 30), ("fake~two".to_string(), 10)]);

    // Its own default model, as every agent's (`defaultModels` by id).
    let mut m = std::collections::BTreeMap::new();
    m.insert("fake~two".to_string(), "fast".to_string());
    let set = c.call::<SettingsSet>(SettingsSetParams { default_models: Some(m), ..Default::default() }).await.unwrap();
    assert_eq!(set.settings.default_models.get("fake~two").map(String::as_str), Some("fast"));

    // Renamed; kept across a restart.
    let r = put(&c, InstancePutParams { id: Some("fake~two".into()), name: "Second demo".into(), ..Default::default() }).await.unwrap();
    assert_eq!((r.instance.id.as_str(), r.agent.name.as_str()), ("fake~two", "Second demo"));
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, snap, _ev) = h.client().await;
    let again = c.call::<SettingsGet>(Empty {}).await.unwrap().instances.unwrap_or_default();
    assert_eq!(again.iter().map(|i| (i.id.as_str(), i.name.as_str())).collect::<Vec<_>>(), vec![("fake~two", "Second demo"), ("fake~two-2", "Two")]);
    let _ = snap;

    // Taken away: gone from the list and the settings that named it; its thread stays, and its folder (its sign-in).
    c.call::<InstanceRemove>(IdParams { id: "fake~two".into() }).await.unwrap();
    let s = c.call::<SettingsGet>(Empty {}).await.unwrap();
    assert!(!s.instances.unwrap_or_default().iter().any(|i| i.id == "fake~two"));
    assert!(!s.settings.default_models.contains_key("fake~two"));
    assert!(c.open_thread(&t2).await.is_ok(), "its thread stays");
    assert!(home.is_dir(), "its folder stays");
    assert!(matches!(
        c.call::<InstanceRemove>(IdParams { id: "fake~two".into() }).await,
        Err(Error::Api { code: ErrorCode::NotFound, .. })
    ));
}

fn claude_run() -> serde_json::Value {
    json!([
        {"out": {"type":"system","subtype":"init","session_id":"s-1","model":"claude-opus-5-5","tools":[]}},
        {"expect": "\"subtype\":\"initialize\""},
        {"expect": "\"type\":\"user\""},
        {"out": {"type":"assistant","session_id":"s-1","parent_tool_use_id":null,"message":{"role":"assistant","model":"claude-opus-5-5",
            "content":[{"type":"text","text":"Done."}],"usage":{"input_tokens":10,"output_tokens":5}}}},
        {"out": {"type":"result","subtype":"success","is_error":false,"session_id":"s-1","result":"Done.","total_cost_usd":0.01,
            "usage":{"input_tokens":10,"output_tokens":5}}},
        {"waitEof": true}
    ])
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_claude_code_starts_with_its_own_config_folder() {
    let tmp = TempDir::new("instances-claude");
    let s = StandIn::new(tmp.path(), &["claude"]);
    s.script("claude", json!({"version": "2.1.40", "runs": [claude_run(), claude_run()]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    // Settings' picker asks which programs are here (only the test's own folder is looked in).
    let f = c.call::<ProgramsFind>(ProgramsFindParams { names: vec!["gemini".into(), "claude".into()] }).await.unwrap();
    assert_eq!(f.found, vec!["claude".to_string()]);
    assert!(matches!(
        c.call::<ProgramsFind>(ProgramsFindParams { names: vec!["../claude".into()] }).await,
        Err(Error::Api { code: ErrorCode::BadRequest, .. })
    ));
    let r = put(&c, InstancePutParams { base: Some("claude".into()), name: "Claude Code (work)".into(), ..Default::default() })
        .await
        .unwrap();
    assert_eq!(r.instance.id, "claude~work");
    assert_eq!(r.instance.env, vec!["CLAUDE_CONFIG_DIR".to_string()]);
    assert!(r.agent.installed, "found as its agent is");
    let folder = r.instance.home.clone();
    assert!(std::path::Path::new(&folder).starts_with(h.home()), "never a real config folder: {folder}");

    for (agent, text) in [("claude~work", "first"), ("claude", "second")] {
        let mut p = create(None, Access::FullAccess, text);
        p.agent_id = agent.into();
        let tid = c.create_thread(p).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        let evs = ev.until_idle(&tid).await;
        assert_eq!(last_agent_entry(&evs).unwrap().agent_id, agent);
    }
    let starts: Vec<serde_json::Value> = s.log("claude").into_iter().filter(|e| e.get("start").is_some()).collect();
    assert_eq!(starts.len(), 2, "{starts:?}");
    assert_eq!(starts[0]["env"]["CLAUDE_CONFIG_DIR"], folder.as_str(), "the second instance's own folder");
    assert!(starts[1]["env"].get("CLAUDE_CONFIG_DIR").is_none(), "the first instance as it always was");
    // The usage a run of the second reports is the second's (an agent's limits are its account's).
    let report = c.call::<SpendGet>(Empty {}).await.unwrap();
    let keys: Vec<&str> = report.agents.iter().map(|r| r.key.as_str()).collect();
    assert!(keys.contains(&"claude~work") && keys.contains(&"claude"), "{keys:?}");
}

/// r12-settings (AGENTSETUP.md, "Each agent's plan"): a new instance is "checking" until its own look has read its own
/// sign-in, never signed in by default; then it shows what that look said, with its plan as its program reports it.
/// One whose look says it is signed out is not signed in. The stand-in's probe answers stand in for Claude Code's.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_instance_is_checking_until_its_own_look_and_shows_its_plan() {
    for (signed, plan) in [(true, Some("Claude Max")), (false, None)] {
        let tmp = TempDir::new("instances-plan");
        let s = StandIn::new(tmp.path(), &["claude"]);
        s.script(
            "claude",
            json!({"version": "2.1.40", "probes": {"auth status": [{"out": {"loggedIn": signed, "authMethod": "claude.ai", "subscriptionType": "max"}}]}}),
        );
        let h = Harness::with_agents(&s, tmp).await;
        let (c, _snap, mut ev) = h.client_for("claude").await;
        let r = put(&c, InstancePutParams { base: Some("claude".into()), name: "Claude Code 2".into(), ..Default::default() })
            .await
            .unwrap();
        assert!(r.agent.checking, "a new instance starts as checking");
        assert_eq!((r.agent.problem, r.agent.plan.clone()), (None, None), "nothing borrowed before its look");
        let evs = ev
            .until(|e| matches!(e, Event::Agents(a) if a.agents.iter().any(|x| x.id == "claude~2" && !x.checking)))
            .await;
        let Some(Event::Agents(a)) = evs.last() else { unreachable!() };
        let x = a.agents.iter().find(|x| x.id == "claude~2").unwrap();
        assert_eq!(x.plan.as_deref(), plan);
        assert_eq!(x.problem, (!signed).then_some(AgentProblem::NotSignedIn), "what its own look said");
    }
}
