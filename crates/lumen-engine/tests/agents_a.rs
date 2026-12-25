//! Cursor and OpenCode (AGENTS-A.md) on the real engine, through the client, against `lumen-standin-cli`, which acts
//! as `cursor-agent` and `opencode` do as far as the engine can tell. No real Cursor or OpenCode is ever started.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

/// The home folder the drivers read instead of the person's: one empty folder per test process. Without it a computer
/// with OpenCode on it gives the probe OpenCode's own catalogue (`~/.cache/opencode/models.json`, the same folder on a
/// PC), whose provider names take the place of the ids these tests expect.
fn user_home() -> PathBuf {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let h = std::env::temp_dir().join(format!("lumen-next-agents-a-home-{}", std::process::id()));
        std::fs::create_dir_all(&h).unwrap();
        lumen_engine::agents::line_turn::set_user_home_for_tests(h.clone());
        h
    })
    .clone()
}

fn install(parent: &Path, names: &[&str]) -> StandIn {
    // r16-opencode: these play `opencode run` (the fallback); `opencode_serve.rs` plays OpenCode's own server.
    unsafe { std::env::set_var("LUMEN_NEXT_OPENCODE_SERVE", "0") };
    let home = user_home();
    assert!(
        lumen_engine::agents::opencode::catalogue_path().is_some_and(|p| p.starts_with(&home)),
        "OpenCode's catalogue is read from the test's own home, never the person's"
    );
    let dir = parent.join("agents bin");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = std::path::PathBuf::from(env!("CARGO_BIN_EXE_lumen-standin-cli"));
    for n in names {
        #[cfg(unix)]
        std::os::unix::fs::symlink(&exe, dir.join(n)).unwrap();
        #[cfg(windows)]
        std::fs::copy(&exe, dir.join(format!("{n}.exe"))).unwrap();
    }
    StandIn { dir }
}

fn state(s: &StandIn, name: &str, v: Value) {
    std::fs::write(s.dir.join(format!("{name}.state.json")), v.to_string()).unwrap();
}

/// Each start of a run, as the stand-in logged it.
fn starts(s: &StandIn, name: &str) -> Vec<Value> {
    s.log(name).into_iter().filter(|e| e.get("start").is_some()).collect()
}

async fn setup(tag: &str) -> (StandIn, Harness) {
    let tmp = TempDir::new(tag);
    let s = install(tmp.path(), &["cursor-agent", "opencode"]);
    let h = Harness::with_agents(&s, tmp).await;
    (s, h)
}

/// A client that has seen `agent` detected and its probe's models.
async fn ready(h: &Harness, agent: &str) -> (lumen_client::Client, Agent, Events) {
    let (c, snap, mut ev) = h.client_for(agent).await;
    let has = |a: &[Agent]| a.iter().find(|x| x.id == agent && !x.models.is_empty()).cloned();
    let a = match has(&snap.agents) {
        Some(a) => a,
        None => {
            let evs = ev.until(|e| matches!(e, Event::Agents(a) if has(&a.agents).is_some())).await;
            let Some(Event::Agents(a)) = evs.last() else { unreachable!() };
            has(&a.agents).unwrap()
        }
    };
    (c, a, ev)
}

fn thread(agent: &str, project: Option<&str>, access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(project, access, text);
    p.agent_id = agent.into();
    p
}

async fn project(c: &lumen_client::Client, h: &Harness, name: &str) -> Project {
    let repo = h.repo(name);
    c.call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None }).await.unwrap().project
}

fn argv_of(e: &Value) -> Vec<String> {
    e["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect()
}

fn kinds(a: &AgentEntry) -> Vec<(StepKind, StepState)> {
    a.steps.iter().map(|s| (s.kind, s.state)).collect()
}

// ---------------------------------------------------------------- both ----

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn both_are_found_with_versions_models_variants_and_limits() {
    let (s, h) = setup("aa-found").await;
    let (_c, cursor, _e) = ready(&h, "cursor").await;
    assert_eq!((cursor.name.as_str(), cursor.mark.as_str()), ("Cursor", "CU"));
    assert_eq!(cursor.version.as_deref(), Some("2026.11.05-standin"));
    assert_eq!(cursor.problem, None);
    assert_eq!(
        cursor.access,
        AccessTable {
            plan: AccessKind::Asks,
            accept_edits: AccessKind::Unasked,
            auto: AccessKind::Reviewed,
            full_access: AccessKind::Unasked
        }
    );
    let ids: Vec<&str> = cursor.models.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["auto", "composer-2", "gpt-6-sol"]);
    assert!(!cursor.can.contains(&AgentAbility::Steer) && !cursor.can.contains(&AgentAbility::Fork));

    let (c, oc, _e) = ready(&h, "opencode").await;
    assert_eq!((oc.name.as_str(), oc.mark.as_str(), oc.version.as_deref()), ("OpenCode", "OC", Some("2.2.6")));
    assert_eq!(oc.access.auto, AccessKind::Unasked, "OpenCode at Auto runs commands without asking");
    assert_eq!(oc.access.accept_edits, AccessKind::Asks);
    type Row<'a> = (&'a str, Option<&'a str>, Option<Vec<String>>);
    let m: Vec<Row> = oc.models.iter().map(|m| (m.id.as_str(), m.provider.as_deref(), m.efforts.clone())).collect();
    assert_eq!(
        m,
        vec![
            ("opencode-go/spark", Some("OpenCode Go"), Some(vec!["low".into(), "medium".into(), "high".into()])),
            ("anthropic/claude-opus-5-5", Some("Anthropic"), Some(vec!["high".into(), "max".into()])),
            ("openai/gpt-6-sol", Some("OpenAI"), Some(vec![])),
        ]
    );
    assert!(oc.can.contains(&AgentAbility::Effort) && oc.can.contains(&AgentAbility::Fork));
    // Its service was asked about an empty folder of the engine's own, never the person's.
    let api: Vec<Value> = s.log("opencode").into_iter().filter(|e| e["probe"] == "api").collect();
    assert!(api.iter().all(|e| e["argv"][4].as_str().unwrap().contains("opencode-quiet")), "{api:?}");
    // No probe started a session.
    assert!(starts(&s, "opencode").is_empty() && starts(&s, "cursor-agent").is_empty());
    drop(c);
    let (_c2, snap, _e2) = h.client().await;
    let u = snap.usage.iter().find(|u| u.agent_id == "opencode").expect("OpenCode's limits");
    assert_eq!(
        u.windows,
        vec![
            UsageWindow {
                name: UsageWindowName::FiveHours,
                used_pct: 25.0,
                resets_at: Some(1_900_000_000_000),
                model: None,
                group: None,
                group_models: vec![],
            },
            UsageWindow { name: UsageWindowName::Week, used_pct: 10.0, resets_at: None, model: None, group: None, group_models: vec![] }
        ]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn signed_out_too_old_and_no_service() {
    let tmp = TempDir::new("aa-out");
    let s = install(tmp.path(), &["agent", "opencode"]);
    state(&s, "agent", json!({"signedIn": false}));
    state(&s, "opencode", json!({"signedIn": false, "noApi": true}));
    let h = Harness::with_agents(&s, tmp).await;
    let (_c, snap, mut ev) = h.client_for("cursor").await;
    let want = |a: &[Agent]| {
        a.iter().any(|x| x.id == "cursor" && x.problem == Some(AgentProblem::NotSignedIn))
            && a.iter()
                .any(|x| x.id == "opencode" && x.problem == Some(AgentProblem::NotSignedIn) && !x.models.is_empty())
    };
    let agents = if want(&snap.agents) {
        snap.agents
    } else {
        let evs = ev.until(|e| matches!(e, Event::Agents(a) if want(&a.agents))).await;
        let Some(Event::Agents(a)) = evs.last() else { unreachable!() };
        a.agents.clone()
    };
    let cur = agents.iter().find(|a| a.id == "cursor").unwrap();
    assert_eq!(cur.sign_in.as_deref(), Some("cursor-agent login"), "found as `agent`, it is still Cursor");
    let oc = agents.iter().find(|a| a.id == "opencode").unwrap();
    assert_eq!(oc.sign_in.as_deref(), Some("opencode auth login"));
    let ids: Vec<&str> = oc.models.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(
        ids,
        ["opencode-go/spark", "anthropic/claude-opus-5-5"],
        "from `opencode models` when its service gives nothing"
    );
    assert_eq!(oc.models[0].provider.as_deref(), Some("opencode-go"));

    // OpenCode 1 is too old: it reads its settings without --standalone and refuses that option.
    let tmp = TempDir::new("aa-old");
    let s = install(tmp.path(), &["opencode"]);
    state(&s, "opencode", json!({"version": "1.4.0"}));
    let h = Harness::with_agents(&s, tmp).await;
    let (_c, snap, _e) = h.client_for("opencode").await;
    assert_eq!(snap.agents.iter().find(|a| a.id == "opencode").unwrap().problem, Some(AgentProblem::TooOld));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_200_kb_message_goes_in_on_standard_input() {
    let (s, h) = setup("aa-long").await;
    let (c, _a, mut ev) = ready(&h, "opencode").await;
    let long = format!("{}END", "word ".repeat(40_000));
    for agent in ["cursor", "opencode"] {
        let tid = c.create_thread(thread(agent, None, Access::FullAccess, &long)).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        let evs = ev.until_run_ends(&tid).await;
        assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Done, "{agent}");
        let name = if agent == "cursor" { "cursor-agent" } else { "opencode" };
        let st = starts(&s, name).pop().unwrap();
        assert!(st["inputLen"].as_u64().unwrap() >= 200_000, "{agent}");
        assert!(st["inputTail"].as_str().unwrap().trim_end().ends_with("END"));
        assert!(argv_of(&st).iter().all(|a| a.len() < 300), "{agent}: nothing long on its command line");
    }
}

// -------------------------------------------------------------- cursor ----

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cursor_every_level_starts_it_as_the_table_says() {
    let (s, h) = setup("aa-cur-levels").await;
    let (c, _a, mut ev) = ready(&h, "cursor").await;
    let mut p = thread("cursor", None, Access::Plan, "hi");
    p.model = Some("composer-2".into());
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    for (i, level) in Access::ALL.iter().enumerate() {
        if i > 0 {
            c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), access: Some(*level), ..Default::default() })
                .await
                .unwrap();
            ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.access == *level)).await;
            c.send(&tid, "hi").await.unwrap();
        }
        let evs = ev.until_run_ends(&tid).await;
        let a = last_agent_entry(&evs).unwrap();
        assert_eq!((a.state, a.text.as_str()), (AgentEntryState::Done, "Hello from Cursor"), "{level:?}");
        let st = starts(&s, "cursor-agent").pop().unwrap();
        let argv = argv_of(&st);
        let mut want: Vec<String> = ["-p", "--output-format", "stream-json", "--stream-partial-output", "--trust"]
            .iter()
            .map(|x| x.to_string())
            .collect();
        want.extend(match level {
            Access::Plan => vec![],
            Access::Auto => vec!["--auto-review".to_string()],
            _ => vec!["--force".to_string()],
        });
        want.extend(["--model".into(), "composer-2".into()]);
        if i > 0 {
            want.extend(["--resume".into(), "cur_0".into()]);
        }
        want.push("--workspace".into());
        assert_eq!(&argv[..argv.len() - 1], &want[..], "{level:?}");
        assert_eq!(st["inputHead"].as_str().unwrap().trim(), "hi", "the message on its input, not its command line");
        // Round 15, lane visuals: a new session begins with what Lumen draws; a continued one doesn't again.
        assert_eq!(st["visuals"], i == 0, "{level:?}");
        assert_eq!(st["env"]["NO_COLOR"], "1");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cursor_a_whole_turn_and_what_each_level_refuses() {
    let (s, h) = setup("aa-cur-turn").await;
    let (c, _a, mut ev) = ready(&h, "cursor").await;
    let p = project(&c, &h, "work").await;
    let tid = c
        .create_thread(thread(
            "cursor",
            Some(&p.id),
            Access::AcceptEdits,
            "think read edit command todo agent question",
        ))
        .await
        .unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_run_ends(&tid).await;
    let a = whole_reply(&evs).unwrap(); // r17-subagents: across the parts after its task handed back
    assert_eq!(a.state, AgentEntryState::Done);
    assert_eq!(a.text, "Hello from Cursor", "the whole message that repeats what streamed adds nothing");
    assert_eq!(
        kinds(&a),
        vec![
            (StepKind::Think, StepState::Ok),
            (StepKind::Read, StepState::Ok),
            (StepKind::Edit, StepState::Ok),
            (StepKind::Run, StepState::Ok),
            (StepKind::Agent, StepState::Ok),
            (StepKind::Tool, StepState::Denied),
        ]
    );
    assert_eq!(a.steps[0].detail.as_deref(), Some("Looking at the tests"));
    assert_eq!(a.steps[1].path.as_deref(), Some("README.md"));
    assert_eq!(
        (a.steps[2].path.as_deref(), a.steps[2].add, a.steps[2].del),
        (Some("lumen-standin.md"), Some(2), Some(0))
    );
    let run = &a.steps[3];
    assert_eq!((run.command.as_deref(), run.exit_code), (Some("npm test"), Some(0)));
    assert_eq!(run.output.clone().unwrap(), vec!["ok 1".to_string(), "ok 2".to_string()]);
    assert_eq!(
        (a.steps[4].title.as_deref(), a.steps[4].detail.as_deref()),
        (Some("explore"), Some("Find flaky tests"))
    );
    assert!(a.steps[5].detail.as_deref().unwrap().contains("Which colour? (Red / Blue)"), "its own question, said");
    assert_eq!(
        a.plan.clone().unwrap(),
        vec![
            PlanRow { text: "Look".into(), state: PlanState::Done },
            PlanRow { text: "Fix".into(), state: PlanState::Doing }
        ]
    );
    assert_eq!(a.spent.as_deref(), Some(&Spent { input: Some(100), output: Some(10), ..Default::default() }));
    assert_eq!(a.model.as_deref(), Some("Composer 2"));
    let cwd = starts(&s, "cursor-agent")[0]["cwd"].as_str().unwrap().to_string();
    assert!(Path::new(&cwd).join("lumen-standin.md").is_file());

    // Plan: print mode without --force proposes edits and refuses commands. No request: nobody can be asked.
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), access: Some(Access::Plan), ..Default::default() })
        .await
        .unwrap();
    c.send(&tid, "edit command").await.unwrap();
    let evs = ev.until_run_ends(&tid).await;
    assert!(!evs.iter().any(|e| matches!(e, Event::Pending(_))), "Cursor raises no request");
    let a = last_agent_entry(&evs).unwrap();
    assert_eq!(kinds(&a), vec![(StepKind::Edit, StepState::Denied), (StepKind::Run, StepState::Denied)]);
    assert!(a.steps[1].detail.as_deref().unwrap().contains("print mode cannot ask"));

    // Auto: Cursor's own classifier runs `npm test` and refuses `rm -rf build`.
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), access: Some(Access::Auto), ..Default::default() })
        .await
        .unwrap();
    c.send(&tid, "command danger").await.unwrap();
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!(kinds(&a), vec![(StepKind::Run, StepState::Ok), (StepKind::Run, StepState::Denied)]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cursor_awkward_output_and_failures() {
    let (_s, h) = setup("aa-cur-odd").await;
    let (c, _a, mut ev) = ready(&h, "cursor").await;
    let tid = c.create_thread(thread("cursor", None, Access::FullAccess, "garbage huge dangling after")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!(a.state, AgentEntryState::Done, "a line that is not JSON and a 3 MB line are read past");
    assert!(
        a.text.len() > 3 * 1024 * 1024 && a.text.ends_with("Hello from Cursor (and after)"),
        "what came after its result is kept"
    );
    assert_eq!(kinds(&a), vec![(StepKind::Search, StepState::Stopped)], "a tool call that never ended");

    for (text, want, code) in [
        ("crash", "TypeError: Cannot read properties of undefined", Some(3)),
        ("noresult", "Cursor ended without a result", Some(0)),
        ("fail", "The model refused", Some(0)),
    ] {
        c.send(&tid, text).await.unwrap();
        let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
        let f = a.failure.expect(text);
        assert_eq!((f.message.as_str(), f.exit_code), (want, code), "{text}");
    }
    c.send(&tid, "signedout").await.unwrap();
    ev.until_run_ends(&tid).await;
    let (_c2, snap, _e2) = h.client().await;
    let cur = snap.agents.iter().find(|a| a.id == "cursor").unwrap();
    assert_eq!((cur.problem, cur.sign_in.as_deref()), (Some(AgentProblem::NotSignedIn), Some("cursor-agent login")));
}

// ------------------------------------------------------------ opencode ----

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opencode_every_level_is_held_by_its_runs_own_settings() {
    let (s, h) = setup("aa-oc-levels").await;
    let (c, _a, mut ev) = ready(&h, "opencode").await;
    let mut p = thread("opencode", None, Access::Plan, "edit command");
    p.model = Some("opencode-go/spark".into());
    p.effort = Some("max".into());
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let mut got = vec![];
    for (i, level) in Access::ALL.iter().enumerate() {
        if i > 0 {
            c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), access: Some(*level), ..Default::default() })
                .await
                .unwrap();
            ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.access == *level)).await;
            c.send(&tid, "edit command").await.unwrap();
        }
        let evs = if *level == Access::AcceptEdits {
            // Its refused command is asked of the person: denied here (allowing is the next test's).
            let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request at Auto-edit") };
            assert_eq!(r.command.as_deref(), Some("npm test"));
            c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Deny), ..Default::default() })
                .await
                .unwrap();
            ev.until_idle(&tid).await
        } else {
            ev.until_run_ends(&tid).await
        };
        let a = last_agent_entry(&evs).unwrap();
        got.push(kinds(&a));
        let st = starts(&s, "opencode").pop().unwrap();
        let argv = argv_of(&st);
        let mut want: Vec<String> = ["run", "--format", "json", "--thinking"].iter().map(|x| x.to_string()).collect();
        if *level == Access::FullAccess {
            want.push("--auto".into());
        }
        want.extend(["--standalone".into(), "-m".into(), "opencode-go/spark#high".into()]);
        if i > 0 {
            want.extend(["-s".into(), "ses_0".into()]);
        }
        assert_eq!(argv, want, "{level:?}: the nearest variant the model has");
        let config: Value = serde_json::from_str(st["env"]["OPENCODE_CONFIG_CONTENT"].as_str().unwrap()).unwrap();
        let want_perm = match level {
            Access::Plan => json!({"edit": "deny", "bash": "deny", "question": "deny"}),
            Access::AcceptEdits => json!({"edit": "allow", "bash": "ask", "question": "deny"}),
            Access::Auto => json!({"edit": "allow", "bash": "allow", "question": "deny"}),
            _ => json!({"question": "deny"}),
        };
        assert_eq!(config["permission"], want_perm, "{level:?}");
        assert_eq!(config["agent"]["build"]["permission"], want_perm, "{level:?}");
        assert_eq!(st["inputHead"].as_str().unwrap().trim(), "edit command");
        if i == 0 {
            assert_eq!(st["visuals"], true, "Round 15: a new session begins with what Lumen draws");
        }
    }
    use StepKind::{Edit, Run};
    use StepState::{Denied, Ok};
    assert_eq!(got[0], vec![(Edit, Denied), (Run, Denied)], "Plan");
    assert_eq!(got[1], vec![(Edit, Ok), (Run, Denied)], "Auto-edit");
    assert_eq!(got[2], vec![(Edit, Ok), (Run, Ok)], "Auto");
    assert_eq!(got[3], vec![(Edit, Ok), (Run, Ok)], "Full access");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opencode_a_whole_turn_with_a_request_allowed_and_one_denied() {
    let (s, h) = setup("aa-oc-turn").await;
    let (c, _a, mut ev) = ready(&h, "opencode").await;
    let p = project(&c, &h, "work").await;
    let tid = c
        .create_thread(thread("opencode", Some(&p.id), Access::AcceptEdits, "think read edit command todo agent"))
        .await
        .unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    assert_eq!((r.tool, r.command.as_deref()), (RequestTool::Run, Some("npm test")));
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), ..Default::default() }).await.unwrap();
    ev.until_idle(&tid).await;
    // r17-subagents: across the parts after its task handed back (the first may have gone on before her answer).
    let a = whole_reply_in(&c.open_thread(&tid).await.unwrap().entries).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert_eq!(
        kinds(&a),
        vec![
            (StepKind::Think, StepState::Ok),
            (StepKind::Read, StepState::Ok),
            (StepKind::Edit, StepState::Ok),
            (StepKind::Run, StepState::Denied),
            (StepKind::Agent, StepState::Ok),
            (StepKind::Run, StepState::Ok),
        ]
    );
    assert_eq!(a.steps[1].path.as_deref(), Some("README.md"));
    assert_eq!((a.steps[2].add, a.steps[2].del), (Some(2), Some(0)));
    assert_eq!(a.steps[5].output.clone().unwrap(), vec!["ok 1".to_string(), "ok 2".to_string()]);
    assert_eq!(a.text, "Hello from OpenCode\n\nHello from OpenCode");
    assert_eq!(
        a.plan.clone().unwrap(),
        vec![
            PlanRow { text: "Look".into(), state: PlanState::Done },
            PlanRow { text: "Fix".into(), state: PlanState::Doing }
        ]
    );
    assert_eq!(
        a.spent.as_deref(),
        Some(&Spent { input: Some(200), output: Some(20), cache_read: Some(10), cache_write: Some(0), cost_usd: Some(0.04) })
    );
    // The reply went on in the same session with exactly that command allowed, and OpenCode was told so.
    let runs = starts(&s, "opencode");
    assert_eq!(runs.len(), 2);
    let second = argv_of(&runs[1]);
    assert!(second.windows(2).any(|w| w == ["-s", "ses_0"]) && !second.contains(&"--fork".to_string()));
    let config = runs[1]["env"]["OPENCODE_CONFIG_CONTENT"].as_str().unwrap();
    assert!(config.contains(r#""bash":{"*":"ask","npm test":"allow"}"#), "{config}");
    assert!(runs[1]["inputHead"].as_str().unwrap().contains("- `npm test`"));

    // Denied: nothing goes on.
    c.send(&tid, "danger").await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    assert_eq!(r.command.as_deref(), Some("rm -rf build"));
    c.answer(PendingAnswerParams { id: r.id, decision: Some(Decision::Deny), ..Default::default() }).await.unwrap();
    let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!((a.state, kinds(&a)), (AgentEntryState::Done, vec![(StepKind::Run, StepState::Denied)]));
    assert_eq!(starts(&s, "opencode").len(), 3, "no run after a denial");
    let decided: Vec<Value> = s.log("opencode").into_iter().filter(|e| e.get("bash").is_some()).collect();
    assert_eq!(
        decided.iter().map(|e| (e["bash"].as_str().unwrap(), e["decided"].as_str().unwrap())).collect::<Vec<_>>(),
        vec![("npm test", "ask"), ("npm test", "allow"), ("rm -rf build", "ask")]
    );

    // A fork of the whole history forks OpenCode's own session.
    let f = c.call::<ThreadFork>(ThreadForkParams { id: tid.clone(), entry_id: None }).await.unwrap().thread_id;
    c.open_thread(&f).await.unwrap();
    c.send(&f, "next").await.unwrap();
    ev.until_run_ends(&f).await;
    let argv = argv_of(&starts(&s, "opencode").pop().unwrap());
    assert!(argv.windows(3).any(|w| w == ["-s", "ses_0", "--fork"]), "{argv:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opencode_awkward_output_and_failures() {
    let (_s, h) = setup("aa-oc-odd").await;
    let (c, _a, mut ev) = ready(&h, "opencode").await;
    let tid = c
        .create_thread(thread("opencode", None, Access::FullAccess, "garbage huge dangling after question"))
        .await
        .unwrap();
    c.open_thread(&tid).await.unwrap();
    let a = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap();
    assert_eq!(a.state, AgentEntryState::Done);
    assert!(a.text.len() > 3 * 1024 * 1024 && a.text.ends_with("Hello from OpenCode\n\nAnd one more thing."));
    assert_eq!(
        kinds(&a),
        vec![(StepKind::Tool, StepState::Denied), (StepKind::Search, StepState::Stopped)],
        "its own question tool denied at every level; a tool call that never ended"
    );
    assert_eq!(a.spent.as_ref().unwrap().cost_usd, Some(0.03));
    for (text, want, code) in
        [("crash", "TypeError: undefined is not a function", Some(1)), ("fail", "The model refused", Some(1))]
    {
        c.send(&tid, text).await.unwrap();
        let f = last_agent_entry(&ev.until_run_ends(&tid).await).unwrap().failure.expect(text);
        assert_eq!((f.message.as_str(), f.exit_code), (want, code), "{text}");
    }
    c.send(&tid, "signedout").await.unwrap();
    ev.until_run_ends(&tid).await;
    let (_c2, snap, _e2) = h.client().await;
    assert_eq!(snap.agents.iter().find(|a| a.id == "opencode").unwrap().problem, Some(AgentProblem::NotSignedIn));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_ends_each_and_everything_it_started() {
    let (s, h) = setup("aa-stop").await;
    let (c, _a, mut ev) = ready(&h, "opencode").await;
    for (agent, name) in [("cursor", "cursor-agent"), ("opencode", "opencode")] {
        let tid = c.create_thread(thread(agent, None, Access::FullAccess, "slow")).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid && t.append.contains("line 2"))).await;
        let pid = starts(&s, name).pop().unwrap()["pid"].as_u64().unwrap();
        let spawned = s.spawned(name);
        assert!(!spawned.is_empty());
        c.stop(&tid).await.unwrap();
        let a = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
        assert_eq!(a.state, AgentEntryState::Stopped, "{agent}");
        let mut all = spawned.clone();
        all.push(pid);
        until_gone(&all).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cursor_finishes_before_reopening_the_same_session() {
    let (s, h) = setup("cursor-release").await;
    let (c, _, mut ev) = ready(&h, "cursor").await;
    let tid = c.create_thread(thread("cursor", None, Access::Plan, "linger-after-result")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    c.send(&tid, "next").await.unwrap();
    assert_eq!(last_agent_entry(&ev.until_run_ends(&tid).await).unwrap().state, AgentEntryState::Done);
    let log = s.log("cursor-agent");
    let released = log.iter().position(|e| e["released"] == "cur_0").unwrap();
    assert!(released < log.iter().position(|e| e["start"] == 1).unwrap());
    assert!(argv_of(&starts(&s, "cursor-agent")[1]).windows(2).any(|w| w == ["--resume", "cur_0"]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cursor_helper_followup_is_last() {
    let (_s, h) = setup("cursor-wake").await;
    assert_helper_followup(&h, "cursor").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opencode_helper_followup_is_last() {
    let (_s, h) = setup("opencode-wake").await;
    assert_helper_followup(&h, "opencode").await;
}
