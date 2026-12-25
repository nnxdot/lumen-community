//! Round 18, lane agyuse: Antigravity's limits from `agy usage --json` (never `agy -p "/usage"`, a turn), where its
//! version has the command, at the pace Codex's are read in its probe (at start, `agents.refresh`, `usage.refresh`).
//! Against `lumen-standin-lines` printing her own answer (agy 1.5.22, 2026-12-02); no real `agy` is started.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const HER_USAGE: &str = include_str!("data/agy-usage-1.5.22.json");

fn user_home() -> PathBuf {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let h = std::env::temp_dir().join(format!("lumen-next-agyuse-home-{}", std::process::id()));
        std::fs::create_dir_all(h.join(".gemini").join("antigravity-cli")).unwrap();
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

const MODELS: &str = "Available models:\n  * Gemini 4 Neon  (current)\n  - claude-opus-5-5-high\n";

fn script(version: &str, usage: Option<Value>) -> Value {
    let mut probes = json!({"models": [{"out": MODELS}]});
    if let Some(u) = usage {
        probes["usage"] = u;
    }
    json!({"version": version, "runs": [], "probes": probes})
}

fn asked_usage(s: &StandIn) -> Vec<Value> {
    s.log("agy").into_iter().filter(|l| l["probe"] == "usage").collect()
}

async fn agy_usage(ev: &mut Events, snap: Option<&Snapshot>, want: impl Fn(&Usage) -> bool) -> Usage {
    if let Some(u) = snap.and_then(|s| s.usage.iter().find(|u| u.agent_id == "antigravity" && want(u))) {
        return u.clone();
    }
    let got = ev
        .until(|e| matches!(e, Event::Usage(x) if x.usage.iter().any(|u| u.agent_id == "antigravity" && want(u))))
        .await;
    let Some(Event::Usage(x)) = got.last() else { unreachable!() };
    x.usage.iter().find(|u| u.agent_id == "antigravity").unwrap().clone()
}

/// Until its models are listed (the probe that reads its limits next has begun).
async fn listed(snap: &Snapshot, ev: &mut Events) {
    let has = |a: &[Agent]| a.iter().any(|x| x.id == "antigravity" && !x.models.is_empty());
    if !has(&snap.agents) {
        ev.until(|e| matches!(e, Event::Agents(a) if has(&a.agents))).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn her_limits_are_read_by_group_and_read_again_on_refresh() {
    user_home();
    let tmp = TempDir::new("agyuse");
    let s = install(tmp.path());
    s.script("agy", script("agy 1.5.22", Some(json!([{"out": HER_USAGE}]))));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, snap, mut ev) = h.client_for("antigravity").await;
    let u = agy_usage(&mut ev, Some(&snap), |u| u.readable).await;
    assert!(u.read_at.is_some());
    let rows: Vec<_> = u.windows.iter().map(|w| (w.group.as_deref().unwrap(), w.name, w.used_pct)).collect();
    assert_eq!(
        rows,
        vec![
            ("Gemini Models", UsageWindowName::FiveHours, 9.91),
            ("Gemini Models", UsageWindowName::Week, 10.74),
            ("Claude and GPT models", UsageWindowName::FiveHours, 0.0),
            ("Claude and GPT models", UsageWindowName::Week, 50.0),
        ]
    );
    assert_eq!(u.windows[2].resets_at, None, "1970 is no reset");
    assert_eq!(u.windows[3].group_models, vec!["Claude Opus 5.5", "Claude Sonnet 5.5"]);
    // Asked as `agy usage --json`, as a probe; never as a turn.
    let asked = asked_usage(&s);
    assert_eq!(asked[0]["argv"], json!(["usage", "--json"]));
    assert!(s.log("agy").iter().all(|l| l.get("start").is_none()), "no turn was started");

    // Read again: a new figure arrives.
    let mut v: Value = serde_json::from_str(HER_USAGE).unwrap();
    v["command"]["data"]["groups"][1]["buckets"][0]["remaining_fraction"] = json!(0.25);
    s.script("agy", script("agy 1.5.22", Some(json!([{"out": v}]))));
    c.call::<UsageRefresh>(Empty {}).await.unwrap();
    let u = agy_usage(&mut ev, None, |u| u.windows.iter().any(|w| w.used_pct == 75.0)).await;
    assert_eq!(u.windows.len(), 4);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_older_agy_is_never_asked_and_a_failed_answer_leaves_usage_as_it_was() {
    user_home();
    // 1.5.3 has `agy acp` but no `agy usage` that Lumen knows of: it is never asked (it could take `usage` for a prompt).
    let tmp = TempDir::new("agyuse-old");
    let s = install(tmp.path());
    s.script("agy", script("agy 1.5.3", Some(json!([{"out": HER_USAGE}]))));
    let h = Harness::with_agents(&s, tmp).await;
    let (_c, snap, mut ev) = h.client_for("antigravity").await;
    listed(&snap, &mut ev).await;
    assert!(asked_usage(&s).is_empty());

    // A version that has it, answering with an error: asked, and nothing changes.
    let tmp = TempDir::new("agyuse-fail");
    let s = install(tmp.path());
    s.script("agy", script("agy 1.5.30", Some(json!([{"err": "quota service unavailable"}, {"exit": 2}]))));
    let h = Harness::with_agents(&s, tmp).await;
    let (_c, snap, mut ev) = h.client_for("antigravity").await;
    listed(&snap, &mut ev).await;
    for _ in 0..50 {
        if !asked_usage(&s).is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(asked_usage(&s).len(), 1);
    let snap = h.client_for("antigravity").await.1;
    let u = snap.usage.iter().find(|u| u.agent_id == "antigravity").unwrap();
    assert!(!u.readable && u.windows.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn picker_updates_before_slow_usage_and_usage_refresh_skips_discovery() {
    user_home();
    let tmp = TempDir::new("agy-slow-usage");
    let s = install(tmp.path());
    let mut fixture = script("agy 1.5.30", Some(json!([{"sleep": 750}, {"out": HER_USAGE}])));
    fixture["probes"]["acp"] = json!([
        {"out":{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}},
        {"out":{"jsonrpc":"2.0","id":2,"result":{"sessionId":"one","models":{
            "currentModelId":"first","availableModels":[{"modelId":"first","name":"First"}]
        }}}},
        {"sleep": 50}
    ]);
    s.script("agy", fixture.clone());
    let h = Harness::with_agents(&s, tmp).await;
    let (c, snap, mut ev) = h.client_for("antigravity").await;
    listed(&snap, &mut ev).await;
    agy_usage(&mut ev, Some(&snap), |u| u.readable).await;

    fixture["probes"]["acp"][1]["out"]["result"]["models"]["availableModels"][0]["name"] = json!("Second");
    s.script("agy", fixture);
    c.call::<AgentsRefresh>(Empty {}).await.unwrap();
    let mut updated = false;
    ev.until(|e| {
        if let Event::Agents(a) = e {
            let agy = a.agents.iter().find(|a| a.id == "antigravity").unwrap();
            assert!(!agy.models.is_empty());
            updated |= agy.models[0].name == "Second";
        }
        matches!(e, Event::Usage(_))
    })
    .await;
    assert!(updated);
    let mut v: Value = serde_json::from_str(HER_USAGE).unwrap();
    v["command"]["data"]["groups"][1]["buckets"][0]["remaining_fraction"] = json!(0.25);
    s.script("agy", script("agy 1.5.30", Some(json!([{"out": v}]))));
    c.call::<UsageRefresh>(Empty {}).await.unwrap();
    agy_usage(&mut ev, None, |u| u.windows.iter().any(|w| w.used_pct == 75.0)).await;
    assert_eq!(s.log("agy").len(), 1);
    assert_eq!(asked_usage(&s).len(), 1);
}
