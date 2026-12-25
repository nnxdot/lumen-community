//! Round 13, lane agents: Pi's driver (its RPC mode), Devin as a built-in ACP agent, and an agent's own environment
//! values with sign-in by API key, each against `lumen-standin` playing the agent. No real agent is ever started.

mod common;

use std::path::PathBuf;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

/// The home folder the drivers read for the agents' own setup (Pi's `~/.pi/agent`): an empty one, per process.
fn user_home() -> PathBuf {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let h = std::env::temp_dir().join(format!("lumen-next-r13-agents-home-{}", std::process::id()));
        std::fs::create_dir_all(&h).unwrap();
        lumen_engine::agents::line_turn::set_user_home_for_tests(h.clone());
        // A secret is kept in this process's memory alone, never in the machine's own keystore.
        unsafe { std::env::set_var("LUMEN_KEYSTORE_STANDIN", "memory") };
        h
    })
    .clone()
}

async fn setup(names: &[&str], scripts: &[(&str, Value)]) -> (StandIn, Harness) {
    user_home();
    let tmp = TempDir::new("r13-agents");
    let s = StandIn::new(tmp.path(), names);
    for (name, script) in scripts {
        s.script(name, script.clone());
    }
    let h = Harness::with_agents(&s, tmp).await;
    (s, h)
}

fn thread(agent: &str, access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(None, access, text);
    p.agent_id = agent.into();
    p
}

fn arg_after(argv: &[String], flag: &str) -> Option<String> {
    argv.iter().position(|a| a == flag).and_then(|i| argv.get(i + 1)).cloned()
}

// ---------- Pi ----------

fn pi_out(v: Value) -> Value {
    json!({"out": v})
}

fn pi_turn(text: &str) -> Vec<Value> {
    vec![
        json!({"expect": "\"type\":\"prompt\""}),
        pi_out(
            json!({"id": "lumen-prompt", "type": "response", "command": "prompt", "success": true, "data": {"disposition": "started"}}),
        ),
        pi_out(json!({"type": "agent_start"})),
        pi_out(json!({"type": "turn_start"})),
        pi_out(
            json!({"type": "message_start", "message": {"role": "assistant", "content": [], "stopReason": "pending"}}),
        ),
        pi_out(
            json!({"type": "message_update", "assistantMessageEvent": {"type": "thinking_delta", "contentIndex": 0, "delta": "Looking at it"}}),
        ),
        pi_out(
            json!({"type": "message_update", "assistantMessageEvent": {"type": "toolcall_start", "contentIndex": 1, "id": "c1", "toolName": "read"}}),
        ),
        pi_out(
            json!({"type": "message_end", "message": {"role": "assistant", "provider": "anthropic", "model": "claude-sonnet-4-5", "stopReason": "toolUse", "usage": {"input": 100, "output": 10, "cacheRead": 50, "cacheWrite": 0, "totalTokens": 160, "cost": {"total": 0.01}}}}),
        ),
        pi_out(
            json!({"type": "tool_execution_start", "toolCallId": "c1", "toolName": "read", "args": {"path": "README.md"}}),
        ),
        pi_out(
            json!({"type": "tool_execution_end", "toolCallId": "c1", "toolName": "read", "result": {"content": [{"type": "text", "text": "# Hello"}]}, "isError": false}),
        ),
        pi_out(
            json!({"type": "tool_execution_start", "toolCallId": "c2", "toolName": "bash", "args": {"command": "ls"}}),
        ),
        pi_out(
            json!({"type": "tool_execution_end", "toolCallId": "c2", "toolName": "bash", "result": {"content": [{"type": "text", "text": "a\nb"}]}, "isError": false}),
        ),
        pi_out(
            json!({"type": "message_start", "message": {"role": "assistant", "content": [], "stopReason": "pending"}}),
        ),
        pi_out(
            json!({"type": "message_update", "assistantMessageEvent": {"type": "text_delta", "contentIndex": 0, "delta": text}}),
        ),
        pi_out(
            json!({"type": "message_end", "message": {"role": "assistant", "provider": "anthropic", "model": "claude-sonnet-4-5", "stopReason": "stop", "usage": {"input": 200, "output": 20, "cacheRead": 0, "cacheWrite": 5, "totalTokens": 225, "cost": {"total": 0.02}}}}),
        ),
        pi_out(json!({"type": "turn_end"})),
        pi_out(json!({"type": "agent_end", "messages": [], "willRetry": false})),
        pi_out(json!({"type": "agent_settled", "aborted": false})),
        json!({"expect": "get_session_stats"}),
        pi_out(
            json!({"id": "lumen-stats", "type": "response", "command": "get_session_stats", "success": true, "data": {"contextUsage": {"tokens": 6000, "contextWindow": 200000, "percent": 3}}}),
        ),
        json!({"waitEof": true}),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pi_is_found_with_its_models_and_runs_a_turn_through_its_rpc_mode() {
    let models = json!({"id": "lumen-models", "type": "response", "command": "get_available_models", "success": true, "data": {"models": [
        {"id": "claude-sonnet-4-5", "name": "Claude Sonnet 4.5", "provider": "anthropic", "reasoning": true},
        {"id": "llama3", "provider": "ollama", "reasoning": false}
    ]}});
    let mut first = pi_turn("All good.");
    first.extend([json!({"sleep":350}), json!({"mark":"released"})]);
    let (s, h) = setup(
        &["pi"],
        &[(
            "pi",
            json!({"version": "0.71.0", "probes": {"--mode rpc": [{"expect": "get_available_models"}, {"out": models}, {"waitEof": true}]}, "runs": [first, pi_turn("Again.")]}),
        )],
    )
    .await;
    let (c, snap, mut ev) = h.client_for("pi").await;
    let a = snap.agents.iter().find(|a| a.id == "pi").unwrap();
    assert_eq!((a.name.as_str(), a.mark.as_str(), a.version.as_deref()), ("Pi", "PI", Some("0.71.0")));
    assert_eq!(a.access.auto, AccessKind::Unasked, "Pi never asks: Auto runs commands unasked, and says so");
    assert!(a.access_notes.as_ref().and_then(|n| n.auto.as_deref()).is_some_and(|n| n.contains("without asking")));
    assert!(a.can.contains(&AgentAbility::Steer) && a.can.contains(&AgentAbility::Fork));
    let ready = |a: &[Agent]| a.iter().any(|x| x.id == "pi" && x.models.len() == 2);
    if !ready(&snap.agents) {
        ev.until(|e| matches!(e, Event::Agents(x) if ready(&x.agents))).await;
    }
    let (_c2, snap, _e2) = h.client().await;
    let a = snap.agents.iter().find(|a| a.id == "pi").unwrap();
    assert_eq!(a.models[0].id, "anthropic/claude-sonnet-4-5");
    assert_eq!(a.models[0].provider.as_deref(), Some("Anthropic"));
    assert_eq!(a.models[1].efforts, Some(vec![]));
    assert_eq!(a.problem, None, "a model it can use: signed in");
    let probe = s.log("pi").into_iter().find(|e| e["probe"].is_string()).unwrap();
    assert_eq!(probe["argv"], json!(["--mode", "rpc", "--no-session", "--offline"]));

    let mut p = thread("pi", Access::Plan, "look");
    p.model = Some("anthropic/claude-sonnet-4-5".into());
    p.effort = Some("high".into());
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let e = last_agent_entry(&evs).unwrap();
    assert_eq!(e.state, AgentEntryState::Done, "{:?}", e.failure);
    assert_eq!(e.text, "All good.");
    let kinds: Vec<StepKind> = e.steps.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, vec![StepKind::Think, StepKind::Read, StepKind::Run]);
    assert_eq!(e.steps[2].output.clone().unwrap(), vec!["a", "b"]);
    let spent = e.spent.unwrap();
    assert_eq!(
        (spent.input, spent.output, spent.cache_read, spent.cache_write),
        (Some(300), Some(30), Some(50), Some(5))
    );
    assert!((spent.cost_usd.unwrap() - 0.03).abs() < 1e-9);

    let argv = s.argv("pi", 0);
    assert_eq!(&argv[..2], ["--mode", "rpc"]);
    // Round 16, lane mcp: Plan reads, with every MCP tool listed and held to the read-only ones by Lumen's extension
    // for the run (never `--exclude-tools`, which an older Pi does not know and stops on).
    assert_eq!(
        arg_after(&argv, "--tools").as_deref(),
        Some("read,grep,find,ls,tool_search,mcp__*"),
        "Plan: only the tools that read"
    );
    assert!(!argv.iter().any(|a| a == "--exclude-tools"), "{argv:?}");
    let ext = arg_after(&argv, "-e").expect("Lumen's extension for the run");
    assert!(ext.ends_with(&format!("{tid}-pi-lumen.ts")), "{ext}");
    assert!(!std::path::Path::new(&ext).exists(), "removed when the run ends");
    assert_eq!(arg_after(&argv, "--model").as_deref(), Some("anthropic/claude-sonnet-4-5"));
    assert_eq!(arg_after(&argv, "--thinking").as_deref(), Some("high"));
    let session = arg_after(&argv, "--session-id").unwrap();
    assert_eq!(session.len(), 36, "a session of Lumen's choosing");
    let sent = s.stdin("pi");
    // Round 15, lane visuals: a new session begins with what Lumen draws.
    assert_eq!(sent.iter().find(|m| m["type"] == "prompt").unwrap()["message"], format!("{}\n\nlook", lumen_engine::visuals::VISUALS));

    // The next message continues the same session, at Full access with its own tools.
    c.call::<ThreadUpdate>(ThreadUpdateParams {
        id: tid.clone(),
        access: Some(Access::FullAccess),
        ..Default::default()
    })
    .await
    .unwrap();
    ev.until(|e| matches!(e, Event::Shell(x) if x.thread.id == tid && x.thread.access == Access::FullAccess)).await;
    c.send(&tid, "go on").await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().text, "Again.");
    let log = s.log("pi");
    let released = log.iter().position(|e| e["mark"] == "released").unwrap();
    assert!(released < log.iter().position(|e| e["start"] == 1).unwrap());
    let argv = s.argv("pi", 1);
    assert_eq!(arg_after(&argv, "--session-id"), Some(session));
    assert!(!argv.iter().any(|a| a == "--tools"), "Full access: its own default tools");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pi_says_a_models_error_and_stops_with_abort() {
    let error = vec![
        json!({"expect": "\"type\":\"prompt\""}),
        pi_out(json!({"type": "message_start", "message": {"role": "assistant"}})),
        pi_out(
            json!({"type": "message_end", "message": {"role": "assistant", "stopReason": "error", "errorMessage": "No API key found for anthropic. Use /login"}}),
        ),
        pi_out(json!({"type": "agent_settled", "aborted": false})),
        json!({"expect": "get_session_stats"}),
        pi_out(json!({"id": "lumen-stats", "type": "response", "command": "get_session_stats", "success": false})),
        json!({"waitEof": true}),
    ];
    let slow = vec![
        json!({"expect": "\"type\":\"prompt\""}),
        pi_out(json!({"type": "message_update", "assistantMessageEvent": {"type": "text_delta", "delta": "Working"}})),
        json!({"expect": "\"type\":\"abort\""}),
        json!({"waitEof": true}),
    ];
    let (s, h) = setup(&["pi"], &[("pi", json!({"runs": [error, slow]}))]).await;
    let (c, _snap, mut ev) = h.client_for("pi").await;
    let tid = c.create_thread(thread("pi", Access::Auto, "hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let e = last_agent_entry(&evs).unwrap();
    assert_eq!(e.failure.unwrap().message, "No API key found for anthropic. Use /login");
    let (_c2, snap, _e2) = h.client().await;
    assert_eq!(snap.agents.iter().find(|a| a.id == "pi").unwrap().problem, Some(AgentProblem::NotSignedIn));
    assert!(!s.argv("pi", 0).iter().any(|a| a == "--tools"), "Auto: its own tools");

    c.send(&tid, "slow").await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("Working"))).await;
    c.stop(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    assert_eq!(last_agent_entry(&evs).unwrap().state, AgentEntryState::Stopped);
}

// ---------- Devin, through ACP ----------

fn devin_turn(modes: &[&str]) -> Vec<Value> {
    let modes: Vec<Value> = modes.iter().map(|m| json!({"id": m, "name": m})).collect();
    vec![
        json!({"expect": "\"method\":\"initialize\"", "reply": {"protocolVersion": 1, "agentCapabilities": {"loadSession": true}, "authMethods": []}}),
        json!({"expect": "\"method\":\"session/", "reply": {"sessionId": "dv_1", "modes": {"currentModeId": "normal", "availableModes": modes}}}),
        json!({"expect": "session/set_mode", "reply": {}}),
        json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "dv_1", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "Done by Devin."}}}}}),
        json!({"expect": "\"method\":\"session/prompt\"", "reply": {"stopReason": "end_turn"}}),
        json!({"waitEof": true}),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn devin_is_a_built_in_acp_agent_with_its_models_mode_and_model() {
    // r17-agents: the probe asks `session/new` once `initialize` is answered, so the stand-in answers it first.
    let new = json!({"jsonrpc": "2.0", "id": 2, "result": {"sessionId": "probe", "models": {"availableModels": [{"modelId": "adaptive", "name": "Adaptive"}, {"modelId": "opus", "name": "Claude Opus"}], "currentModelId": "adaptive"}}});
    let (s, h) = setup(
        &["devin"],
        &[(
            "devin",
            json!({"version": "devin 3000.15.14", "probes": {"auth status": [{"out": "Logged in as sam@example.com"}], "acp": [{"expect": "\"method\":\"initialize\"", "reply": {"protocolVersion": 1, "agentCapabilities": {}}}, {"expect": "session/new"}, {"out": new}, {"waitEof": true}]}, "runs": [devin_turn(&["normal", "plan", "accept-edits", "smart", "bypass"])]}),
        )],
    )
    .await;
    let (c, snap, mut ev) = h.client_for("devin").await;
    let a = snap.agents.iter().find(|a| a.id == "devin").unwrap();
    assert_eq!((a.name.as_str(), a.mark.as_str(), a.version.as_deref()), ("Devin", "DV", Some("3000.15.14")));
    assert_eq!(a.access.auto, AccessKind::Reviewed);
    let ready = |a: &[Agent]| a.iter().any(|x| x.id == "devin" && x.models.len() == 2);
    if !ready(&snap.agents) {
        ev.until(|e| matches!(e, Event::Agents(x) if ready(&x.agents))).await;
    }
    let (_c2, snap, _e2) = h.client().await;
    let a = snap.agents.iter().find(|a| a.id == "devin").unwrap();
    assert_eq!((a.models[1].name.as_str(), a.default_model.as_deref()), ("Claude Opus", Some("adaptive")));
    assert_eq!(a.problem, None);

    let mut p = thread("devin", Access::Auto, "fix it");
    p.model = Some("opus".into());
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let e = last_agent_entry(&evs).unwrap();
    assert_eq!((e.state, e.text.as_str()), (AgentEntryState::Done, "Done by Devin."), "{:?}", e.failure);
    let start = s.log("devin").into_iter().find(|e| e["start"] == 0).unwrap();
    // r16-devin: Auto is Devin's `smart` (its docs), on its command line and in its variable.
    assert_eq!(start["argv"], json!(["--permission-mode", "smart", "acp", "--model", "opus"]));
    assert_eq!(start["env"]["DEVIN_PERMISSION_MODE"], "smart");
    let mode = s.stdin("devin").into_iter().find(|m| m["method"] == "session/set_mode").unwrap();
    assert_eq!(mode["params"]["modeId"], "smart", "Auto is Devin's Smart mode");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn devin_signed_out_says_how_to_sign_in() {
    let (_s, h) = setup(
        &["devin"],
        &[("devin", json!({"probes": {"auth status": [{"out": "Not logged in"}, {"exit": 1}]}, "runs": []}))],
    )
    .await;
    let (_c, snap, mut ev) = h.client_for("devin").await;
    let out = |a: &[Agent]| a.iter().any(|x| x.id == "devin" && x.problem == Some(AgentProblem::NotSignedIn));
    if !out(&snap.agents) {
        ev.until(|e| matches!(e, Event::Agents(x) if out(&x.agents))).await;
    }
    let (_c2, snap, _e2) = h.client().await;
    assert_eq!(snap.agents.iter().find(|a| a.id == "devin").unwrap().sign_in.as_deref(), Some("devin auth login"));
}

// ---------- An agent's own environment values ----------

fn value(key: &str, v: Option<&str>, secret: bool) -> McpValue {
    McpValue { key: key.into(), value: v.map(str::to_string), secret, set: false }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn its_own_values_reach_only_its_process_a_secret_stays_hidden_and_a_key_signs_it_in() {
    let mut run = devin_turn(&[]);
    // Remove the set_mode step: no mode is listed, so none is set.
    run.remove(2);
    run[2] = json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "dv_1", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "the key is wsk-secret-value-123 ok"}}}}});
    let (s, h) = setup(
        &["devin", "pi"],
        &[
            ("devin", json!({"probes": {"auth status": [{"out": "Not logged in"}, {"exit": 1}]}, "runs": [run]})),
            ("pi", json!({"runs": []})),
        ],
    )
    .await;
    let (c, snap, mut ev) = h.client_for("devin").await;
    let out = |a: &[Agent]| a.iter().any(|x| x.id == "devin" && x.problem == Some(AgentProblem::NotSignedIn));
    if !out(&snap.agents) {
        ev.until(|e| matches!(e, Event::Agents(x) if out(&x.agents))).await;
    }

    // Names are checked; Lumen's own are not hers to set.
    let bad = c
        .call::<AgentEnvSet>(AgentEnvSetParams {
            agent_id: "devin".into(),
            values: vec![value("LUMEN_NEXT_THREAD", Some("x"), false)],
        })
        .await;
    assert!(bad.is_err());
    let bad = c
        .call::<AgentEnvSet>(AgentEnvSetParams {
            agent_id: "devin".into(),
            values: vec![value("WINDSURF_API_KEY", None, true)],
        })
        .await;
    assert!(bad.is_err(), "a new secret needs its value");

    let r = c
        .call::<AgentEnvSet>(AgentEnvSetParams {
            agent_id: "devin".into(),
            values: vec![
                value("AGENT_TEST_PLAIN", Some("one"), false),
                value("WINDSURF_API_KEY", Some("wsk-secret-value-123"), true),
            ],
        })
        .await
        .unwrap();
    assert_eq!(
        r.values[1],
        McpValue { key: "WINDSURF_API_KEY".into(), value: None, secret: true, set: true },
        "never sent back"
    );
    let text = std::fs::read_to_string(h.home().join("agent-env.json")).unwrap();
    assert!(text.contains("AGENT_TEST_PLAIN") && !text.contains("wsk-secret-value-123"), "{text}");
    assert_private(&h.home().join("agent-env.json"));

    // Its key signs it in.
    let signed = |a: &[Agent]| a.iter().any(|x| x.id == "devin" && x.problem.is_none() && x.api_key.is_some());
    ev.until(|e| matches!(e, Event::Agents(x) if signed(&x.agents))).await;
    let (_c2, snap, _e2) = h.client().await;
    let a = snap.agents.iter().find(|a| a.id == "devin").unwrap();
    assert_eq!(a.api_key, Some(AgentKey { name: "WINDSURF_API_KEY".into(), own: true }));
    assert_eq!(snap.agents.iter().find(|a| a.id == "pi").unwrap().api_key, None, "another agent's are not its");
    let got = c.call::<AgentEnv>(AgentEnvParams { agent_id: "devin".into() }).await.unwrap();
    assert_eq!(got.values.len(), 2);
    assert_eq!(got.store, SecretStore::Keystore, "the stand-in keystore");

    // A run gets them, and the secret never reaches the reply.
    let tid = c.create_thread(thread("devin", Access::Plan, "hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until_idle(&tid).await;
    let e = last_agent_entry(&evs).unwrap();
    assert_eq!(e.text, "the key is [hidden] ok");
    let start = s.log("devin").into_iter().find(|e| e["start"] == 0).unwrap();
    assert_eq!(start["env"]["AGENT_TEST_PLAIN"], "one");
    assert_eq!(start["env"]["WINDSURF_API_KEY"], "wsk-secret-value-123");
    assert_eq!(start["env"]["DEVIN_PERMISSION_MODE"], "normal");
    // And its look had them too.
    assert!(s.log("devin").iter().any(|e| e["probe"] == "auth status" && e["env"]["AGENT_TEST_PLAIN"] == "one"));

    // Taken out: the key with it, and it is signed out again by its own look.
    c.call::<AgentEnvSet>(AgentEnvSetParams { agent_id: "devin".into(), values: vec![] }).await.unwrap();
    let out_again = |a: &[Agent]| {
        a.iter().any(|x| x.id == "devin" && x.api_key.is_none() && x.problem == Some(AgentProblem::NotSignedIn))
    };
    ev.until(|e| matches!(e, Event::Agents(x) if out_again(&x.agents))).await;
    assert!(
        !h.home().join("agent-env.json").exists()
            || !std::fs::read_to_string(h.home().join("agent-env.json")).unwrap().contains("devin")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_instance_keeps_its_own_values_with_its_folder() {
    let (s, h) = setup(&["pi"], &[("pi", json!({"runs": [pi_turn("From the second Pi.")]}))]).await;
    let (c, _snap, mut ev) = h.client_for("pi").await;
    let r = c
        .call::<InstancePut>(InstancePutParams {
            base: Some("pi".into()),
            name: "Pi (work)".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    let id = r.agent.id.clone();
    assert_eq!(id, "pi~work");
    c.call::<AgentEnvSet>(AgentEnvSetParams {
        agent_id: id.clone(),
        values: vec![value("OPENAI_API_KEY", Some("sk-work-key-456"), true)],
    })
    .await
    .unwrap();
    let keyed = |a: &[Agent]| a.iter().any(|x| x.id == "pi~work" && x.api_key.as_ref().is_some_and(|k| k.own));
    ev.until(|e| matches!(e, Event::Agents(x) if keyed(&x.agents))).await;
    let tid = c.create_thread(thread(&id, Access::AcceptEdits, "hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    let start = s.log("pi").into_iter().find(|e| e["start"] == 0).unwrap();
    assert_eq!(start["env"]["OPENAI_API_KEY"], "sk-work-key-456");
    assert!(start["env"]["PI_CODING_AGENT_DIR"].as_str().is_some_and(|d| d.contains("pi-work")), "{start}");
    assert_eq!(arg_after(&s.argv("pi", 0), "--tools").as_deref(), Some("read,grep,find,ls,edit,write,tool_search,mcp__*"));
    // Removed: its values go with it.
    c.call::<InstanceRemove>(IdParams { id: id.clone() }).await.unwrap();
    let text = std::fs::read_to_string(h.home().join("agent-env.json")).unwrap_or_default();
    assert!(!text.contains("pi~work"), "{text}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pi_helper_followup_is_last() {
    let script = json!({"version": "0.71.0", "runs": [pi_turn("Started."), pi_turn("Done.")]});
    let (_s, h) = setup(&["pi"], &[("pi", script)]).await;
    assert_helper_followup(&h, "pi").await;
}
