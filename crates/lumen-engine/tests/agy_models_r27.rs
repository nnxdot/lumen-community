//! r27-steer (Sam's 91: "antigravity models dont even show"): an `agy` with `agy acp` is asked what its own ACP session
//! offers (`initialize`, then `session/new`; no prompt), and its models and thinking levels are listed for the picker,
//! as Devin's are. The answer is shaped as `agy acp` answers (a `model` config option with base ids, a `thought_level`
//! option, and ACP's `models.availableModels` listing each level as a model of its own), as the reports on its ACP
//! server quote it; against `lumen-standin-lines` only, no real `agy` is ever started.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn user_home() -> PathBuf {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        // Not set up where `agy models` would be asked: the session is asked all the same.
        let h = std::env::temp_dir().join(format!("lumen-next-agymodels-home-{}", std::process::id()));
        std::fs::create_dir_all(&h).unwrap();
        lumen_engine::agents::line_turn::set_user_home_for_tests(h.clone());
        h
    })
    .clone()
}

fn install(parent: &Path) -> StandIn {
    let dir = parent.join("agents bin");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_lumen-standin-lines"));
    #[cfg(unix)]
    std::os::unix::fs::symlink(&exe, dir.join("agy")).unwrap();
    #[cfg(windows)]
    std::fs::copy(&exe, dir.join("agy.exe")).unwrap();
    StandIn { dir }
}

fn session() -> Value {
    let level = |v: &str| json!({"value": v, "name": v});
    json!({
        "sessionId": "agy-s1",
        "modes": {"currentModeId": "default", "availableModes": [{"id": "default", "name": "Default"}, {"id": "accept-edits", "name": "Accept edits"}, {"id": "auto", "name": "Auto"}, {"id": "plan", "name": "Plan"}]},
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "gemini-4-neon", "options": [
                {"value": "gemini-4-neon", "name": "Gemini 4 Neon"},
                {"value": "gemini-4-carbon", "name": "Gemini 4 Carbon"},
                {"value": "claude-opus-5-5", "name": "Claude Opus 5.5"}
            ]},
            {"id": "thought_level", "name": "Thinking", "category": "thought_level", "type": "select", "currentValue": "high", "options": [level("low"), level("medium"), level("high"), level("xhigh")]},
            {"id": "mode", "name": "Mode", "category": "mode", "type": "select", "currentValue": "default", "options": [level("default"), level("accept-edits"), level("auto"), level("plan")]}
        ],
        "models": {"currentModelId": "gemini-4-neon-high", "availableModels": [
            {"modelId": "gemini-4-neon-low", "name": "Gemini 4 Neon (Low)"},
            {"modelId": "gemini-4-neon-high", "name": "Gemini 4 Neon (High)"},
            {"modelId": "gemini-4-carbon-low", "name": "Gemini 4 Carbon (Low)"},
            {"modelId": "gemini-4-carbon-medium", "name": "Gemini 4 Carbon (Medium)"},
            {"modelId": "gemini-4-carbon-high", "name": "Gemini 4 Carbon (High)"}
        ]}
    })
}

fn script() -> Value {
    json!({"version": "agy 1.5.30", "runs": [], "probes": {"acp": [
        {"out": {"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1, "agentCapabilities": {"loadSession": true, "promptCapabilities": {"image": true}}}}},
        {"out": {"jsonrpc": "2.0", "id": 2, "result": session()}},
        {"sleep": 200}
    ]}})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn its_session_s_models_and_levels_are_listed() {
    user_home();
    let tmp = TempDir::new("agymodels");
    let s = install(tmp.path());
    s.script("agy", script());
    let h = Harness::with_agents(&s, tmp).await;
    let (_c, snap, mut ev) = h.client_for("antigravity").await;
    let has = |a: &[Agent]| a.iter().any(|x| x.id == "antigravity" && !x.models.is_empty());
    let agents = if has(&snap.agents) {
        snap.agents.clone()
    } else {
        match ev.until(|e| matches!(e, Event::Agents(a) if has(&a.agents))).await.pop() {
            Some(Event::Agents(a)) => a.agents,
            _ => unreachable!(),
        }
    };
    let a = agents.iter().find(|x| x.id == "antigravity").unwrap();
    let got: Vec<(&str, &str, Option<Vec<String>>)> =
        a.models.iter().map(|m| (m.id.as_str(), m.name.as_str(), m.efforts.clone())).collect();
    let l = |v: &[&str]| Some(v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
    assert_eq!(
        got,
        vec![
            // Neon: the levels its variants list (low, high), not the session's option.
            ("gemini-4-neon", "Gemini 4 Neon", l(&["low", "high"])),
            ("gemini-4-carbon", "Gemini 4 Carbon", l(&["low", "medium", "high"])),
            // Listed alone: the agent's own list.
            ("claude-opus-5-5", "Claude Opus 5.5", None),
        ]
    );
    assert_eq!(a.default_model.as_deref(), Some("gemini-4-neon"));
    // Asked as a probe (`agy acp`), never as a turn; `agy models` not asked once the session answered.
    let log = s.log("agy");
    assert!(log.iter().any(|l| l["probe"] == "acp"), "{log:?}");
    assert!(!log.iter().any(|l| l["probe"] == "models"), "{log:?}");
    assert!(log.iter().all(|l| l.get("start").is_none()), "no turn was started");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn refresh_keeps_models_and_retries_failed_listings() {
    user_home();
    let tmp = TempDir::new("agy-refresh");
    let s = install(tmp.path());
    let mut data = script();
    s.script("agy", data.clone());
    let h = Harness::with_agents(&s, tmp).await;
    let (c, snap, mut ev) = h.client_for("antigravity").await;
    let ready = |agents: &[Agent]| agents.iter().any(|a| a.id == "antigravity" && a.models.len() == 3);
    if !ready(&snap.agents) {
        ev.until(|e| matches!(e, Event::Agents(a) if ready(&a.agents))).await;
    }
    let check = |e: &Event| {
        if let Event::Agents(a) = e {
            let agy = a.agents.iter().find(|a| a.id == "antigravity").unwrap();
            assert_eq!(agy.models.len(), 3);
            assert_eq!(agy.default_model.as_deref(), Some("gemini-4-neon"));
            assert_eq!(agy.models[0].efforts.as_deref().unwrap(), ["low", "high"]);
        }
    };
    // A bad response must leave the picker intact. Await the full pass, not just its acknowledgement.
    s.script("agy", json!({"version":"agy 1.5.30","probes":{"acp":[{"exit":1}],"models":[{"exit":1}]}}));
    h.engine().engine.detect_agents().await;
    assert!(s.log("agy").iter().any(|e| e["probe"] == "acp"));
    let (_reader, state, _events) = h.client_for("antigravity").await;
    assert!(ready(&state.agents));
    data["probes"]["acp"][1]["out"]["result"]["configOptions"][0]["options"][0]["name"] = json!("Recovered");
    s.script("agy", data);
    c.call::<AgentsRefresh>(Empty {}).await.unwrap();
    ev.until(|e| {
        check(e);
        matches!(e, Event::Agents(a) if a.agents.iter().any(|x| x.id=="antigravity" && x.models[0].name=="Recovered"))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn saved_catalogue_survives_restart_but_never_crosses_accounts() {
    user_home();
    let tmp = TempDir::new("agy-cached");
    let s = install(tmp.path());
    s.script("agy", script());
    let mut h = Harness::with_agents(&s, tmp).await;
    let (_c, snap, mut ev) = h.client_for("antigravity").await;
    let ready = |agents: &[Agent]| agents.iter().any(|a| a.id == "antigravity" && a.models.len() == 3);
    if !ready(&snap.agents) {
        ev.until(|e| matches!(e, Event::Agents(a) if ready(&a.agents))).await;
    }
    h.shutdown().await;
    s.script("agy", json!({"version":"agy 1.5.30","probes":{"acp":[{"exit":1}]}}));
    let mut h = Harness::with_agents(&s, h.tmp).await;
    let (c, state, _) = h.client_for("antigravity").await;
    assert!(ready(&state.agents));
    let q = c.call_value("instance.put", json!({"base":"antigravity","name":"Second"})).await.unwrap();
    assert_eq!(q["agent"]["models"], json!([]));
    assert!(ready(&h.client_for("antigravity").await.1.agents));
    h.shutdown().await;
}
