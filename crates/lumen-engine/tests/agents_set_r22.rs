//! R22, Agents per computer (docs/SET.md "One door", docs/reports/R22-AGENTSVIEW.md): one computer of the set reads and
//! changes another computer's agents through the engine it talks to. Two real engines, each with its own data folder,
//! on loopback; Bravo has a stand-in Claude Code (a small shell script, never the real program) in a search path of the
//! test's own; nothing reaches a network. Unix only: the stand-in is a shell script.
#![cfg(unix)]

mod common;

use std::{os::unix::fs::PermissionsExt, path::Path, path::PathBuf, time::Duration};

use common::*;
use lumen_client::{Client, Options};
use lumen_engine::{Running, set::LinkState};
use lumen_proto::*;

/// A stand-in Claude Code: its version, a signed-in status and its own updater (2.1.40 → 2.1.41), its state in a file
/// beside it.
const CLAUDE: &str = r#"#!/bin/sh
export PATH=/usr/bin:/bin
d=$(cd "$(dirname "$0")" && pwd)
v=$(cat "$d/claude.version" 2>/dev/null || echo 2.1.40)
case "$1" in
  --version) echo "$v (Claude Code)" ;;
  auth) echo '{"loggedIn":true,"authMethod":"claude.ai"}' ;;
  update) echo "Current version: $v"; echo "Checking for updates..."; sleep 0.2; echo 2.1.41 > "$d/claude.version"; echo "Successfully updated from $v to version 2.1.41" ;;
  -p) read line; echo '{"type":"control_response","response":{"response":{"commands":[],"models":[]}}}' ;;
esac
"#;

struct Computer {
    running: Option<Running>,
    local: Client,
    ev: Events,
}

async fn computer(tmp: &TempDir, name: &str, bin: Option<&Path>) -> Computer {
    let home = tmp.path().join(name);
    let mut cfg = config(&home, bin.map(|b| b.as_os_str().to_owned()));
    cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    cfg.remote_port = Some(0);
    cfg.setup_home = Some(tmp.path().join(format!("{name}-person")));
    let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
    let opts = Options { home: Some(home.clone()), client_name: "test".into(), ..Options::default() };
    let (local, _snap, rx) = Client::connect(opts).await.expect("client connects");
    let _: SettingsReply = local
        .call::<SettingsSet>(serde_json::from_value(serde_json::json!({ "machineName": name })).unwrap())
        .await
        .unwrap();
    Computer { running: Some(running), local, ev: Events(rx) }
}

impl Computer {
    fn engine(&self) -> &std::sync::Arc<lumen_engine::Engine> {
        &self.running.as_ref().unwrap().engine
    }
    fn me(&self) -> String {
        self.engine().set_me().unwrap().member_id
    }
    async fn stop(&mut self) {
        self.local.close();
        if let Some(r) = self.running.take() {
            r.shutdown().await;
        }
    }
}

async fn until(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timed out waiting for: {what}");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

fn linked(a: &Computer, b: &Computer) -> bool {
    matches!(a.engine().set_linked(&b.me()), Some(LinkState::Direct | LinkState::Relay))
}

async fn machine(a: &Computer, id: &str) -> SetMachineReply {
    a.local.call::<SetMachine>(MachineIdParams { machine_id: id.into(), refresh_agent: None }).await.unwrap()
}

fn version_of(m: &SetMachineReply, agent: &str) -> Option<String> {
    m.agents.iter().find(|a| a.id == agent && a.installed).and_then(|a| a.version.clone())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn another_computers_agents_are_read_updated_and_checked_from_here_and_its_list_kept_when_it_is_off() {
    lumen_engine::set::link::set_test_timing(2_000, 100, 1_000);
    let tmp = TempDir::new("agentsset");
    let bin: PathBuf = tmp.path().join("bravo-bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("claude"), CLAUDE).unwrap();
    std::fs::set_permissions(bin.join("claude"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut a = computer(&tmp, "Alpha", None).await;
    let mut b = computer(&tmp, "Bravo", Some(&bin)).await;
    // Bravo joins Alpha's set.
    let st: RemoteState = a.local.call::<RemotePairStart>(Empty {}).await.unwrap();
    let mut link = lumen_client::PairLink::parse(&st.pairing.as_ref().unwrap().link).unwrap();
    link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
    b.local.call::<SetJoin>(SetJoinParams { link: link.to_link() }).await.expect("Bravo joins");
    until("linked both ways", || linked(&a, &b) && linked(&b, &a)).await;
    let bravo = b.engine().set_computers()[0].member.machine.clone().unwrap();

    // Bravo's agents, read from Alpha: its Claude Code at 2.1.40 (Alpha has none).
    let mut m = machine(&a, &bravo).await;
    for _ in 0..200 {
        if version_of(&m, "claude").is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        m = machine(&a, &bravo).await;
    }
    assert_eq!(version_of(&m, "claude").as_deref(), Some("2.1.40"), "{:?}", m.agents);
    assert!(!m.cached && m.seen_at.is_none());
    let mine: Snapshot = a.local.call::<Sync>(Empty {}).await.unwrap();
    assert!(!mine.agents.iter().any(|x| x.id == "claude" && x.installed), "Alpha has no Claude Code of its own");

    // Its environment and settings, read and set from Alpha (they were already passed on by `machineId`).
    let env = a.local.call_value(AgentEnv::NAME, serde_json::json!({ "agentId": "claude", "machineId": bravo })).await;
    assert!(env.is_ok(), "{env:?}");
    a.local
        .call_value(
            SettingsSet::NAME,
            serde_json::json!({ "machineId": bravo, "defaultEfforts": { "claude": "high" } }),
        )
        .await
        .unwrap();
    let theirs = b.local.call::<SettingsGet>(Empty {}).await.unwrap();
    assert_eq!(theirs.settings.default_efforts.get("claude").map(String::as_str), Some("high"));
    let ours = a.local.call::<SettingsGet>(Empty {}).await.unwrap();
    assert!(!ours.settings.default_efforts.contains_key("claude"), "Bravo's setting, not Alpha's");

    // Update from Alpha: the job runs on Bravo; its reply and its events here name Bravo's machine id.
    let (phone, mut phone_events) = paired_android(&a.local).await;
    // Machines on a paired device must inspect Bravo rather than the local engine.
    let inspection = phone.call::<MachineInspect>(serde_json::json!({"machineId":bravo})).await.unwrap();
    let agents = inspection["agents"].as_array().unwrap();
    assert!(agents.iter().any(|a| a["id"]=="claude" && a["version"]=="2.1.40"),"{agents:?}");
    assert!(inspection["metrics"]["total"].as_u64().unwrap() > 0);
    assert_eq!(inspection["queue"]["jobs"],serde_json::json!([]));
    let r = phone.call_value(AgentUpdate::NAME, serde_json::json!({ "agentId": "claude", "machineId": bravo })).await.unwrap();
    let job: AgentJob = serde_json::from_value(r["job"].clone()).unwrap();
    assert_eq!(job.machine_id.as_deref(), Some(bravo.as_str()));
    assert_eq!(job.before.as_deref(), Some("2.1.40"));
    let evs = phone_events
        .until(|e| matches!(e, Event::AgentJob(j) if j.job.id == job.id && j.job.state != AgentJobState::Working))
        .await;
    a.ev.until(|e| matches!(e, Event::AgentJob(j) if j.job.id == job.id && j.job.state == AgentJobState::Done)).await;
    let Some(Event::AgentJob(done)) = evs.last() else { unreachable!() };
    assert_eq!(done.job.state, AgentJobState::Done, "{:#?}", done.job);
    assert_eq!(done.job.machine_id.as_deref(), Some(bravo.as_str()));
    assert_eq!(done.job.words.as_deref(), Some("Updated Claude Code from 2.1.40 to 2.1.41."));
    // Its jobs, asked from Alpha, are named the same way.
    let js = phone.call_value(AgentJobs::NAME, serde_json::json!({ "machineId": bravo })).await.unwrap();
    assert!(js["jobs"].as_array().unwrap().iter().any(|j| j["id"] == job.id.as_str() && j["machineId"] == bravo.as_str()));

    // Check again on Bravo from Alpha (`agents.refresh` with a machine id is passed on now).
    a.local.call_value(AgentsRefresh::NAME, serde_json::json!({ "machineId": bravo })).await.unwrap();
    let mut v = None;
    for _ in 0..200 {
        v = version_of(&machine(&a, &bravo).await, "claude");
        if v.as_deref() == Some("2.1.41") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(v.as_deref(), Some("2.1.41"));

    // Lumen's own update state there; a lone engine is not asked to restart an app it hasn't got.
    let u = a.local.call_value(UpdateGet::NAME, serde_json::json!({ "machineId": bravo })).await.unwrap();
    assert_eq!(u["carrier"], "engine");
    let changed = a.local.call_value(UpdateSet::NAME, serde_json::json!({ "machineId": bravo, "auto": false })).await.unwrap();
    assert_eq!(changed["auto"], false);
    assert!(!b.local.call::<UpdateGet>(Empty {}).await.unwrap().auto);
    assert!(a.local.call::<UpdateGet>(Empty {}).await.unwrap().auto);
    let no = a.local.call_value(UpdateSet::NAME, serde_json::json!({ "machineId": bravo, "restart": true })).await;
    assert!(no.is_err(), "{no:?}");

    // Bravo goes off: its list as it last said it, marked, with when it was last heard from.
    let b_id = b.me();
    b.stop().await;
    until("Bravo unreachable", || !linked_id(&a, &b_id)).await;
    let kept = machine(&a, &bravo).await;
    assert!(kept.cached, "{kept:?}");
    assert!(kept.seen_at.is_some());
    assert_eq!(version_of(&kept, "claude").as_deref(), Some("2.1.41"));
    a.stop().await;
}

fn linked_id(a: &Computer, id: &str) -> bool {
    matches!(a.engine().set_linked(id), Some(LinkState::Direct | LinkState::Relay))
}
