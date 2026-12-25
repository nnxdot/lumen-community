//! Round 18, lane effort (Sam's 06: "it shows 'no effort levels' almost all the time"): on her PC a look at OpenCode
//! sometimes could not read its catalogue from a server of Lumen's own and fell back to `opencode models`, which says
//! no levels, and that list replaced the whole of the last one, so every model lost its levels. Now a model keeps the
//! levels last read for it (this run's, else the data folder's), and a read of the catalogue is kept for the next start.
//! Stand-ins only (`lumen-standin-cli` playing `opencode` and its server); nothing leaves 127.0.0.1.
#![cfg(unix)]

mod common;

use std::path::Path;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn opencode_install(parent: &Path) -> StandIn {
    let dir = parent.join("agents bin");
    std::fs::create_dir_all(&dir).unwrap();
    let cli = std::path::PathBuf::from(env!("CARGO_BIN_EXE_lumen-standin-cli"));
    std::os::unix::fs::symlink(&cli, dir.join("opencode")).unwrap();
    StandIn { dir }
}

async fn opencode_models(ev: &mut Events, snap: &Snapshot, want: &str) -> Agent {
    let ready = |a: &[Agent]| a.iter().any(|x| x.id == "opencode" && x.models.iter().any(|m| m.id == want));
    if let Some(a) = snap.agents.iter().find(|a| a.id == "opencode").filter(|_| ready(&snap.agents)) {
        return a.clone();
    }
    let evs = ev.until(|e| matches!(e, Event::Agents(x) if ready(&x.agents))).await;
    let Some(Event::Agents(x)) = evs.last() else { unreachable!() };
    x.agents.iter().find(|a| a.id == "opencode").unwrap().clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_look_that_can_only_list_opencodes_models_keeps_the_levels_its_catalogue_gave_before() {
    let tmp = TempDir::new("r18-effort-kept");
    let s = opencode_install(tmp.path());
    // Neither its server nor `opencode api` answers: only `opencode models` (no variants), as on her PC at times.
    std::fs::write(s.dir.join("opencode.state.json"), json!({"noServe": true, "noApi": true}).to_string()).unwrap();
    // What an earlier read of its catalogue kept in the data folder.
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(
        home.join("opencode-levels.json"),
        json!({"opencode-go/spark": ["low", "high"], "anthropic/claude-opus-5-5": []}).to_string(),
    )
    .unwrap();
    let h = Harness::with_agents(&s, tmp).await;
    let (_c, snap, mut ev) = h.client_for("opencode").await;
    let a = opencode_models(&mut ev, &snap, "opencode-go/spark").await;
    assert!(s.log("opencode").iter().any(|e| e["probe"] == "models"), "listed by `opencode models`");
    let spark = a.models.iter().find(|m| m.id == "opencode-go/spark").unwrap();
    assert_eq!(spark.efforts.as_deref(), Some(&["low".to_string(), "high".into()][..]), "its kept levels");
    let opus = a.models.iter().find(|m| m.id == "anthropic/claude-opus-5-5").unwrap();
    assert_eq!(opus.efforts, Some(vec![]), "a model the catalogue gave none keeps none");
    assert_eq!(a.efforts.as_deref(), Some(&["low", "high"].map(String::from)[..]), "the agent's list from them");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_read_of_opencodes_catalogue_is_kept_for_the_next_start() {
    let tmp = TempDir::new("r18-effort-keep");
    let s = opencode_install(tmp.path());
    std::fs::write(s.dir.join("opencode.state.json"), json!({}).to_string()).unwrap();
    let home = tmp.path().join("home");
    let h = Harness::with_agents(&s, tmp).await;
    let (_c, snap, mut ev) = h.client_for("opencode").await;
    let a = opencode_models(&mut ev, &snap, "zai-coding-plan/glm-5.3-flash").await;
    assert!(a.models.iter().any(|m| m.efforts.as_ref().is_some_and(|e| !e.is_empty())));
    let kept: Value = serde_json::from_slice(&std::fs::read(home.join("opencode-levels.json")).unwrap()).unwrap();
    assert_eq!(kept["zai-coding-plan/glm-5.3-flash"], json!(["low", "high"]));
    assert_eq!(kept["openrouter/plain"], json!([]), "a model with none is kept as none");
}

/// Round 19 (addfix, the real run on 41c4455eb): at a fresh engine's start OpenCode's look fell back to `opencode
/// models` with nothing kept from before, so all its models had no levels until she pressed refresh. Now the engine
/// reads it again by itself (20 s, then minutes apart; here half a second) and sends the agents event with the levels.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_fresh_start_that_fell_back_reads_opencodes_levels_again_by_itself() {
    let tmp = TempDir::new("r19-levels-again");
    let s = opencode_install(tmp.path());
    std::fs::write(s.dir.join("opencode.state.json"), json!({"noServe": true, "noApi": true}).to_string()).unwrap();
    let mut cfg = config(&tmp.path().join("home"), Some(s.dir.clone().into_os_string()));
    cfg.levels_again = vec![std::time::Duration::from_millis(500); 4];
    let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
    let h = Harness { tmp, running: Some(running) };
    let (_c, snap, mut ev) = h.client_for("opencode").await;
    let a = opencode_models(&mut ev, &snap, "opencode-go/spark").await;
    assert!(a.models.iter().all(|m| m.efforts.is_none()), "the first look has no levels: {:?}", a.models);
    // Its server answers now, as it did on her PC a little later.
    std::fs::write(s.dir.join("opencode.state.json"), json!({}).to_string()).unwrap();
    let has_levels =
        |x: &[Agent]| x.iter().any(|a| a.id == "opencode" && a.models.iter().any(|m| m.efforts.as_ref().is_some_and(|e| !e.is_empty())));
    let evs = ev.until(|e| matches!(e, Event::Agents(x) if has_levels(&x.agents))).await;
    assert!(matches!(evs.last(), Some(Event::Agents(_))));
    assert!(h.tmp.path().join("home").join("opencode-levels.json").exists(), "and kept for the next start");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn picker_refresh_reads_an_updated_catalogue_without_restart() {
    let tmp = TempDir::new("picker-refresh");
    let s = opencode_install(tmp.path());
    let state = s.dir.join("opencode.state.json");
    std::fs::write(&state, json!({"noServe": true, "noApi": true}).to_string()).unwrap();
    let h = Harness::with_agents(&s, tmp).await;
    let (client, snap, mut ev) = h.client_for("opencode").await;
    let before = opencode_models(&mut ev, &snap, "opencode-go/spark").await;
    let added = "zai-coding-plan/glm-5.3-flash";
    assert!(!before.models.iter().any(|m| m.id == added));
    std::fs::write(&state, "{}").unwrap();
    let machine_id = snap.machines.iter().find(|m| m.is_self).unwrap().id.clone();
    let req = MachineIdParams { machine_id, refresh_agent: Some("opencode".into()) };
    let updated = client.call::<SetMachine>(req).await.unwrap();
    assert!(updated.agents.iter().any(|a| a.id == "opencode" && a.models.iter().any(|m| m.id == added)));
}
