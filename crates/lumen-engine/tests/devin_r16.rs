//! Round 16, lane devin: Devin found or not and where Lumen looked, its own installer putting it where Lumen finds it,
//! each level's permission mode on its command line and in its variable, signed out, and ACP `authenticate` when its
//! session asks for a sign-in. Against stand-ins only (`lumen-standin` playing `devin acp`, shell scripts playing
//! `curl` and Devin's installer); the engine's search path is the test's own folders, so no real program is found.
#![cfg(unix)]

mod common;

use std::{os::unix::fs::PermissionsExt, path::Path};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn thread(agent: &str, access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(None, access, text);
    p.agent_id = agent.into();
    p
}

async fn setup(script: Value) -> (StandIn, Harness) {
    let tmp = TempDir::new("r16-devin");
    let s = StandIn::new(tmp.path(), &["devin"]);
    s.script("devin", script);
    let h = Harness::with_agents(&s, tmp).await;
    (s, h)
}

/// One turn of `devin acp`: its session lists `modes`; a mode is set where one is chosen.
fn turn(modes: &[&str], sets_mode: bool) -> Vec<Value> {
    let modes: Vec<Value> = modes.iter().map(|m| json!({"id": m, "name": m})).collect();
    let mut t = vec![
        json!({"expect": "\"method\":\"initialize\"", "reply": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": []}}),
        json!({"expect": "\"method\":\"session/new\"", "reply": {"sessionId": "dv", "modes": {"currentModeId": "normal", "availableModes": modes}}}),
    ];
    if sets_mode {
        t.push(json!({"expect": "session/set_mode", "reply": {}}));
    }
    t.extend([
        json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "dv", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "ok"}}}}}),
        json!({"expect": "\"method\":\"session/prompt\"", "reply": {"stopReason": "end_turn"}}),
        json!({"waitEof": true}),
    ]);
    t
}

const SIGNED_IN: &str = "Logged in as sam@example.com";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_level_is_its_permission_mode_on_its_command_line_and_in_its_variable() {
    // Its session lists no plan mode, so Plan is `normal`, where every write is asked; then one that lists Devin's
    // modes, where Plan is its plan mode.
    let modes = ["normal", "plan", "accept-edits", "smart", "dangerous"];
    let runs = vec![turn(&[], false), turn(&[], false), turn(&[], false), turn(&[], false), turn(&modes, true)];
    let (s, h) = setup(json!({"version": "devin 2026.11.30", "probes": {"auth status": [{"out": SIGNED_IN}]}, "runs": runs})).await;
    let (c, _snap, mut ev) = h.client_for("devin").await;
    let want = [
        (Access::Plan, "normal"),
        (Access::AcceptEdits, "accept-edits"),
        (Access::Auto, "smart"),
        (Access::FullAccess, "dangerous"),
    ];
    for (i, (level, mode)) in want.iter().enumerate() {
        let tid = c.create_thread(thread("devin", *level, "hi")).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        let evs = ev.until_idle(&tid).await;
        let e = last_agent_entry(&evs).unwrap();
        assert_eq!((e.state, e.text.as_str()), (AgentEntryState::Done, "ok"), "{level:?}: {:?}", e.failure);
        let start = s.log("devin").into_iter().find(|e| e["start"] == i).unwrap();
        assert_eq!(start["argv"], json!(["--permission-mode", mode, "acp"]), "{level:?}");
        assert_eq!(start["env"]["DEVIN_PERMISSION_MODE"], *mode, "{level:?}");
    }
    // With its modes listed, Plan is its own plan mode, told through ACP.
    let tid = c.create_thread(thread("devin", Access::Plan, "plan it")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    let set = s.stdin("devin").into_iter().find(|m| m["method"] == "session/set_mode").unwrap();
    assert_eq!(set["params"]["modeId"], "plan");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn signed_out_its_session_asks_devin_to_sign_itself_in_once_and_asks_again() {
    let new_ok = json!({"sessionId": "dv", "modes": {"currentModeId": "normal", "availableModes": []}});
    let needs = |id: u64| json!({"out": {"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "Authentication required"}}});
    let init = json!({"expect": "\"method\":\"initialize\"", "reply": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": [{"id": "windsurf-api-key", "name": "API key", "type": "env_var"}, {"id": "devin-login", "name": "Sign in with Devin"}]}});
    // 1: refused, `authenticate` with its own way (not the key, which is Lumen's environment values' to give), then the
    // session asked again. 2: refused again after `authenticate`: signed out, said so.
    let ok_run = vec![
        init.clone(),
        json!({"expect": "\"method\":\"session/new\""}),
        needs(2),
        json!({"expect": "\"method\":\"authenticate\"", "reply": {}}),
        json!({"expect": "\"method\":\"session/new\"", "reply": new_ok}),
        json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "dv", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "in"}}}}}),
        json!({"expect": "\"method\":\"session/prompt\"", "reply": {"stopReason": "end_turn"}}),
        json!({"waitEof": true}),
    ];
    let refused = vec![
        init,
        json!({"expect": "\"method\":\"session/new\""}),
        needs(2),
        json!({"expect": "\"method\":\"authenticate\"", "reply": {}}),
        json!({"expect": "\"method\":\"session/new\""}),
        needs(4),
        json!({"waitEof": true}),
    ];
    let (s, h) = setup(json!({"probes": {"auth status": [{"out": SIGNED_IN}]}, "runs": [ok_run, refused]})).await;
    let (c, _snap, mut ev) = h.client_for("devin").await;
    let tid = c.create_thread(thread("devin", Access::Auto, "hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let e = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!((e.state, e.text.as_str()), (AgentEntryState::Done, "in"), "{:?}", e.failure);
    let auth: Vec<Value> = s.stdin("devin").into_iter().filter(|m| m["method"] == "authenticate").collect();
    assert_eq!(auth.len(), 1);
    assert_eq!(auth[0]["params"]["methodId"], "devin-login");

    let tid = c.create_thread(thread("devin", Access::Auto, "again")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let e = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!(e.state, AgentEntryState::Failed);
    assert!(e.failure.as_ref().is_some_and(|f| f.message.contains("needs you to sign in")), "{:?}", e.failure);
    let auth = s.stdin("devin").into_iter().filter(|m| m["method"] == "authenticate").count();
    assert_eq!(auth, 2, "once a run, never in a loop");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn signed_out_by_its_own_status_says_so_with_its_sign_in() {
    let (_s, h) = setup(json!({"probes": {"auth status": [{"out": "Not logged in. Run devin auth login."}, {"exit": 1}]}, "runs": []})).await;
    let (_c, snap, mut ev) = h.client_for("devin").await;
    let out = |a: &[Agent]| a.iter().any(|x| x.id == "devin" && x.problem == Some(AgentProblem::NotSignedIn));
    if !out(&snap.agents) {
        ev.until(|e| matches!(e, Event::Agents(x) if out(&x.agents))).await;
    }
    let (_c2, snap, _e2) = h.client().await;
    let a = snap.agents.iter().find(|a| a.id == "devin").unwrap();
    assert_eq!(a.sign_in.as_deref(), Some("devin auth login"));
}

/// A stand-in `curl` giving the stand-in of Devin's installer, which does what `cli.devin.ai/install.sh` does: the
/// program in `$XDG_DATA_HOME/devin/cli/_versions/<v>/bin`, `current` linked to it, and `~/.local/bin/devin` linked to
/// `current`'s. `install.fail` beside it: it fails after putting them in.
fn rig(bin: &Path, standin: &Path) {
    write(&bin.join("bash"), "#!/bin/sh\nexec /bin/bash \"$@\"\n");
    write(
        &bin.join("curl"),
        "#!/bin/sh\nexport PATH=/usr/bin:/bin\nd=$(cd \"$(dirname \"$0\")\" && pwd)\nfor a in \"$@\"; do case \"$a\" in https://*) url=\"$a\" ;; esac; done\n\
         case \"$url\" in https://cli.devin.ai/install.sh) cat \"$d/install-devin.sh\" ;; *) echo 'curl: (6) Could not resolve host' >&2; exit 6 ;; esac\n",
    );
    let installer = format!(
        "export PATH=/usr/bin:/bin\nd='{bin}'\nv=2026.11.30\nvd=\"$HOME/.local/share/devin/cli/_versions\"\nmkdir -p \"$vd/$v/bin\" \"$HOME/.local/bin\"\n\
         echo \"Downloading devin v$v...\"\nln -s '{standin}' \"$vd/$v/bin/devin\"\nln -sfn \"$v\" \"$vd/current\"\nln -s \"$vd/current/bin/devin\" \"$HOME/.local/bin/devin\"\n\
         if [ -f \"$d/install.fail\" ]; then echo 'Checksum mismatch' >&2; exit 1; fi\necho \"Installed devin v$v to ~/.local/bin/devin.\"\n",
        bin = bin.display(),
        standin = standin.display()
    );
    write(&bin.join("install-devin.sh"), &installer);
}

#[tokio::test]
async fn not_found_its_plan_says_where_lumen_looked_and_its_own_installer_puts_it_where_lumen_finds_it() {
    let tmp = TempDir::new("r16-devin-install");
    let bin = tmp.path().join("stand-ins");
    let person = tmp.path().join("person");
    std::fs::create_dir_all(&person).unwrap();
    // The stand-in Devin the installer links, with its own script beside it.
    let agents = StandIn::new(tmp.path(), &["devin"]);
    agents.script("devin", json!({"version": "devin 2026.11.30", "probes": {"auth status": [{"out": SIGNED_IN}]}, "runs": []}));
    rig(&bin, &agents.dir.join("devin"));
    // Its search path: the stand-ins, then where its installer links it (as `known_dirs` adds on a real computer).
    let dirs = [bin.clone(), person.join(".local/bin")];
    let search = lumen_engine::proc::Search { path: Some(std::env::join_paths(&dirs).unwrap()), instance: None };
    let p2 = person.clone();
    let h = Harness::with(move |c| {
        c.search = search;
        c.setup_home = Some(p2);
    })
    .await;
    let (c, snap, mut ev) = h.client().await;
    assert!(!snap.agents.iter().find(|a| a.id == "devin").unwrap().installed);
    let plan = c.call::<AgentPlanGet>(AgentIdParams { agent_id: "devin".into() }).await.unwrap();
    assert_eq!(plan.looked_for, ["devin"]);
    assert_eq!(plan.looked_in, [bin.display().to_string(), "~/.local/bin".to_string()], "the person's home as ~");
    assert_eq!(plan.install.as_ref().unwrap().commands, ["curl -fsSL https://cli.devin.ai/install.sh | bash"]);
    assert!(plan.install_ways.is_empty(), "Homebrew is a Mac's second way, not Linux's");
    assert_eq!(plan.site, "https://docs.devin.ai/cli");
    // A way it doesn't have here is refused in words, nothing started.
    let e = c.call::<AgentInstall>(AgentInstallParams { agent_id: "devin".into(), way: Some("brew".into()) }).await;
    assert!(e.is_err());

    let job = c.call::<AgentInstall>(AgentInstallParams { agent_id: "devin".into(), way: None }).await.unwrap().job;
    let evs = ev.until(|e| matches!(e, Event::AgentJob(j) if j.job.id == job.id && j.job.state != AgentJobState::Working)).await;
    let Some(Event::AgentJob(done)) = evs.into_iter().last() else { unreachable!() };
    assert_eq!(done.job.state, AgentJobState::Done, "{:?}", done.job.words);
    // Found again by its driver through the link (the stand-in, run from the link, says its own default version).
    assert!(done.job.after.is_some(), "{:?}", done.job);
    let plan = c.call::<AgentPlanGet>(AgentIdParams { agent_id: "devin".into() }).await.unwrap();
    assert_eq!(plan.found_at.as_deref(), Some("~/.local/bin/devin"));
    assert!(plan.looked_in.is_empty() && plan.looked_for.is_empty(), "found: nothing to say about where it looked");
}

#[tokio::test]
async fn an_install_of_devin_that_fails_takes_out_its_link_and_its_versions() {
    let tmp = TempDir::new("r16-devin-fail");
    let bin = tmp.path().join("stand-ins");
    let person = tmp.path().join("person");
    std::fs::create_dir_all(&person).unwrap();
    let agents = StandIn::new(tmp.path(), &["devin"]);
    rig(&bin, &agents.dir.join("devin"));
    std::fs::write(bin.join("install.fail"), "").unwrap();
    let search =
        lumen_engine::proc::Search { path: Some(std::env::join_paths([bin.clone(), person.join(".local/bin")]).unwrap()), instance: None };
    let p2 = person.clone();
    let h = Harness::with(move |c| {
        c.search = search;
        c.setup_home = Some(p2);
    })
    .await;
    let (c, _snap, mut ev) = h.client().await;
    let job = c.call::<AgentInstall>(AgentInstallParams { agent_id: "devin".into(), way: None }).await.unwrap().job;
    let evs = ev.until(|e| matches!(e, Event::AgentJob(j) if j.job.id == job.id && j.job.state != AgentJobState::Working)).await;
    let Some(Event::AgentJob(done)) = evs.into_iter().last() else { unreachable!() };
    assert_eq!(done.job.state, AgentJobState::Failed);
    assert!(!person.join(".local/bin/devin").exists() && std::fs::symlink_metadata(person.join(".local/bin/devin")).is_err());
    assert!(!person.join(".local/share/devin").exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn devin_helper_followup_is_last() {
    let runs = vec![turn(&[], false), turn(&[], false)];
    let (_s, h) = setup(json!({"version":"devin 2026.11.30","probes":{"auth status":[{"out":SIGNED_IN}]},"runs":runs})).await;
    assert_helper_followup(&h, "devin").await;
}
