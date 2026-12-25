//! What PROTOCOL-2.md asks of the real agents' drivers, against the stand-in (no real agent is ever started):
//! models, sign-in, limits and commands read without a session (step 8); sub-agent steps (step 8); steering
//! Claude Code and Codex (step 6); Claude Code forking its own session (step 5); pictures and files (step 7); a
//! proposed commit message from a side run (step 3).

mod common;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

const S: &str = "sess-123";

fn init() -> Value {
    json!({"out": {"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":["Bash"]}})
}
fn delta(t: &str) -> Value {
    json!({"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}}}})
}
fn text_start() -> Value {
    json!({"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}})
}
fn result_ok() -> Value {
    json!({"out": {"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done"}})
}
fn simple() -> Value {
    json!([init(), {"expect": "\"subtype\":\"initialize\""}, {"expect": "\"type\":\"user\""}, text_start(), delta("ok"), result_ok(), {"waitEof": true}])
}

fn claude(project: Option<&str>, access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(project, access, text);
    p.agent_id = "claude".into();
    p
}

async fn with(names: &[&str], scripts: &[(&str, Value)]) -> (StandIn, Harness) {
    let tmp = TempDir::new("agents2");
    let standin = StandIn::new(tmp.path(), names);
    for (n, s) in scripts {
        standin.script(n, s.clone());
    }
    let h = Harness::with_agents(&standin, tmp).await;
    (standin, h)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_codes_models_sign_in_and_commands_are_read_without_a_session() {
    let probes = json!({
        "auth status": [{"out": {"loggedIn": false}}, {"exit": 1}],
        "-p --input-format": [
            {"expect": "\"subtype\":\"initialize\""},
            {"out": {"type": "control_response", "response": {"subtype": "success", "request_id": "lumen-probe", "response": {
                "commands": [{"name": "compact", "description": "Clear the conversation, keep a summary"}, {"name": "review"}],
                "models": [{"value": "default", "displayName": "Default"},
                           {"value": "opus", "displayName": "Opus", "supportsEffort": true, "supportedEffortLevels": ["low", "medium", "high", "max"]},
                           {"value": "sonnet", "displayName": "Sonnet", "supportsEffort": true, "supportedEffortLevels": ["low", "high", "xhigh"]},
                           {"value": "fable", "displayName": "Fable", "supportsEffort": false, "supportedEffortLevels": ["low"]},
                           {"value": "haiku", "displayName": "Haiku"}]}}}},
            {"waitEof": true}],
    });
    let (s, h) =
        with(&["claude"], &[("claude", json!({"version": "2.1.40", "probes": probes, "runs": [simple()]}))]).await;
    let (c, snap, mut ev) = h.client().await;
    let ok = |a: &[Agent]| {
        a.iter().any(|x| x.id == "claude" && x.problem == Some(AgentProblem::NotSignedIn) && x.models.len() == 4)
    };
    let agents = if ok(&snap.agents) {
        snap.agents
    } else {
        let evs = ev.until(|e| matches!(e, Event::Agents(a) if ok(&a.agents))).await;
        let Some(Event::Agents(a)) = evs.last() else { unreachable!() };
        a.agents.clone()
    };
    let a = agents.iter().find(|a| a.id == "claude").unwrap();
    assert_eq!(a.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["opus", "sonnet", "fable", "haiku"]);
    // Round 15 (lane keys): the agent's list is every model's merged, for older apps; each model keeps its own, in its
    // order; one that says it has no effort has none; one that says nothing takes the agent's list.
    let merged = ["low", "medium", "high", "max", "xhigh"].map(String::from);
    assert_eq!(a.efforts.as_deref(), Some(&merged[..]));
    let own = |id: &str| a.models.iter().find(|m| m.id == id).unwrap().efforts.clone();
    assert_eq!(own("opus"), Some(vec!["low".to_string(), "medium".into(), "high".into(), "max".into()]));
    assert_eq!(own("sonnet"), Some(vec!["low".to_string(), "high".into(), "xhigh".into()]));
    assert_eq!(own("fable"), Some(vec![]));
    assert_eq!(own("haiku"), None);
    assert_eq!(a.sign_in.as_deref(), Some("claude /login"));
    assert!(a.can.contains(&AgentAbility::Steer) && a.can.contains(&AgentAbility::Fork));
    // No session was started: the probes are not runs.
    assert!(s.log("claude").iter().all(|e| e.get("start").is_none()), "{:?}", s.log("claude"));
    let tid = c.create_thread(claude(None, Access::FullAccess, "hi")).await.unwrap();
    let d = c.open_thread(&tid).await.unwrap();
    let compact = d.commands.iter().find(|x| x.name == "compact").expect("the agent's own command");
    assert_eq!(
        (compact.source, compact.description.as_deref()),
        (CommandSource::Agent, Some("Clear the conversation, keep a summary"))
    );
    ev.until_run_ends(&tid).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn codexs_models_limits_and_sign_in() {
    let probes = json!({
        "login status": [{"out": "Not logged in"}, {"exit": 1}],
        "app-server": [
            {"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}},
            {"expect": "\"method\":\"model/list\"", "reply": {"data": [
                {"id": "gpt-5.5", "displayName": "GPT-5.5", "supportedReasoningEfforts": [{"reasoningEffort": "low"}, {"reasoningEffort": "high"}]},
                {"id": "gpt-5.5-mini", "displayName": "GPT-5.5 Mini", "supportedReasoningEfforts": [{"reasoningEffort": "minimal"}, {"reasoningEffort": "low"}, {"reasoningEffort": "medium"}]},
                {"id": "gpt-5.5-flat", "displayName": "GPT-5.5 Flat", "supportedReasoningEfforts": []},
                {"id": "secret", "hidden": true}]}},
            {"expect": "account/rateLimits/read", "reply": {"rateLimits": {"primary": {"usedPercent": 40, "windowDurationMins": 300, "resetsAt": 1900000000}}}},
            {"waitEof": true}],
    });
    let (_s, h) =
        with(&["codex"], &[("codex", json!({"version": "codex-cli 0.98.0", "probes": probes, "runs": []}))]).await;
    let (_c, snap, mut ev) = h.client().await;
    let ok = |a: &[Agent]| a.iter().any(|x| x.id == "codex" && x.models.len() == 3);
    if !ok(&snap.agents) {
        ev.until(|e| matches!(e, Event::Agents(a) if ok(&a.agents))).await;
    }
    let u = |u: &[Usage]| u.iter().any(|x| x.agent_id == "codex" && x.readable);
    if !u(&snap.usage) {
        let evs = ev.until(|e| matches!(e, Event::Usage(x) if u(&x.usage))).await;
        let Some(Event::Usage(x)) = evs.last() else { unreachable!() };
        let w = &x.usage.iter().find(|x| x.agent_id == "codex").unwrap().windows;
        assert_eq!((w[0].name, w[0].used_pct), (UsageWindowName::FiveHours, 40.0));
    }
    let snap = h.client().await.1;
    let a = snap.agents.iter().find(|a| a.id == "codex").unwrap();
    // Round 15 (lane keys): each model keeps its own reasoning efforts, in its order; the agent's list merged.
    let lv = |l: &[&str]| Some(l.iter().map(|x| x.to_string()).collect::<Vec<_>>());
    assert_eq!(
        a.models,
        vec![
            Model { id: "gpt-5.5".into(), name: "GPT-5.5".into(), efforts: lv(&["low", "high"]), ..Default::default() },
            Model {
                id: "gpt-5.5-mini".into(),
                name: "GPT-5.5 Mini".into(),
                efforts: lv(&["minimal", "low", "medium"]),
                ..Default::default()
            },
            Model {
                id: "gpt-5.5-flat".into(),
                name: "GPT-5.5 Flat".into(),
                efforts: Some(vec![]),
                ..Default::default()
            },
        ]
    );
    assert_eq!(a.efforts.as_deref(), Some(&["low".to_string(), "high".into(), "minimal".into(), "medium".into()][..]));
    assert_eq!((a.problem, a.sign_in.as_deref()), (Some(AgentProblem::NotSignedIn), Some("codex login")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_code_is_steered_forks_its_session_shows_sub_agents_and_gets_pictures() {
    // r17-steer: Claude Code reads a message steered in while it writes only once its reply ends, so the driver
    // interrupts it first (the interrupted reply's result), and her words are its next turn in the same run.
    let steered = json!([init(), {"expect": "\"subtype\":\"initialize\""}, {"expect": "\"type\":\"user\""}, text_start(), delta("Working"),
        {"expect": "\"subtype\":\"interrupt\""}, {"out": {"type":"result","subtype":"error_during_execution","is_error":true,"session_id":S}},
        {"expect": "use the fake timers"}, text_start(), delta(" and noted."), result_ok(), {"waitEof": true}]);
    let sub = json!([init(), {"expect": "\"subtype\":\"initialize\""}, {"expect": "\"type\":\"user\""},
        {"out": {"type":"assistant","session_id":S,"parent_tool_use_id":null,"message":{"role":"assistant","content":[
            {"type":"tool_use","id":"toolu_task","name":"Task","input":{"subagent_type":"Explore","description":"Find every caller","prompt":"…"}}]}}},
        {"out": {"type":"assistant","session_id":S,"parent_tool_use_id":"toolu_task","message":{"role":"assistant","content":[
            {"type":"text","text":"a sub-agent's words are not the reply"},
            {"type":"tool_use","id":"toolu_sub1","name":"Read","input":{"file_path":"src/a.rs"}}]}}},
        {"out": {"type":"user","session_id":S,"parent_tool_use_id":"toolu_task","message":{"role":"user","content":[
            {"type":"tool_result","tool_use_id":"toolu_sub1","content":"fn a() {}"}]}}},
        {"out": {"type":"user","session_id":S,"parent_tool_use_id":null,"message":{"role":"user","content":[
            {"type":"tool_result","tool_use_id":"toolu_task","content":"Two callers."}]}}},
        text_start(), delta("Found them."), result_ok(), {"waitEof": true}]);
    let (s, h) =
        with(&["claude"], &[("claude", json!({"version": "2.1.40", "runs": [steered, sub, simple(), simple()]}))])
            .await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let tid = c.create_thread(claude(None, Access::FullAccess, "work")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("Working"))).await;
    let r =
        c.call::<ThreadSteer>(ThreadSteerParams { id: tid.clone(), text: "use the fake timers".into() }).await.unwrap();
    assert!(!r.queued);
    let evs = ev.until_run_ends(&tid).await;
    assert!(last_agent_entry(&evs).unwrap().text.contains("and noted."));
    let users: Vec<Value> = s.stdin("claude").into_iter().filter(|m| m["type"] == "user").collect();
    assert_eq!(users.last().unwrap()["message"]["content"][0]["text"], "use the fake timers");

    // Sub-agents: the Task call is an `agent` step, its tool calls are steps under it, its words are not the reply.
    c.send(&tid, "find callers").await.unwrap();
    let evs = ev.until_run_ends(&tid).await;
    let mut a = last_agent_entry(&evs).unwrap();
    assert!(a.text.contains("Found them."));
    // r17-subagents: the words after the hand-back are a part of their own below the card: the reply's steps are
    // across its parts.
    a.steps = evs
        .iter()
        .filter_map(|e| match e {
            Event::Entry(EntryEvent { entry: Entry::Agent(x), .. }) => Some(x.steps.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    let task = a.steps.iter().find(|x| x.kind == StepKind::Agent).expect("an agent step");
    assert_eq!(
        (task.title.as_deref(), task.detail.as_deref(), task.state),
        (Some("Explore"), Some("Find every caller"), StepState::Ok)
    );
    let read = a.steps.iter().find(|x| x.kind == StepKind::Read).expect("its read");
    assert_eq!((read.parent.as_deref(), read.state), (Some(task.id.as_str()), StepState::Ok));
    assert!(!a.text.contains("sub-agent's words"));

    // A fork of the whole history forks Claude Code's own session.
    let f = c.call::<ThreadFork>(ThreadForkParams { id: tid.clone(), entry_id: None }).await.unwrap().thread_id;
    c.open_thread(&f).await.unwrap();
    // With a picture and a file.
    let png = h.tmp.path().join("shot.png");
    std::fs::write(&png, [137u8, 80, 78, 71, 13, 10, 26, 10]).unwrap();
    let pic = c
        .call::<AttachmentFromPath>(AttachmentFromPathParams { path: png.to_string_lossy().into_owned() })
        .await
        .unwrap()
        .attachment;
    let txt = h.tmp.path().join("notes.txt");
    std::fs::write(&txt, "notes\n").unwrap();
    let file = c
        .call::<AttachmentFromPath>(AttachmentFromPathParams { path: txt.to_string_lossy().into_owned() })
        .await
        .unwrap()
        .attachment;
    c.call::<ThreadSend>(ThreadSendParams {
        id: f.clone(),
        text: "next".into(),
        attachments: Some(vec![pic.id, file.id]),
        at: None,
        mentions: None,
    })
    .await
    .unwrap();
    ev.until_run_ends(&f).await;
    let argv = s.argv("claude", 2);
    let resume = argv.iter().position(|a| a == "--resume").expect("--resume");
    assert_eq!(argv[resume + 1], S);
    assert!(argv.contains(&"--fork-session".to_string()), "{argv:?}");
    assert!(argv.iter().filter(|a| *a == "--add-dir").count() == 2, "{argv:?}");
    let users: Vec<Value> = s.stdin("claude").into_iter().filter(|m| m["type"] == "user").collect();
    let content = &users.last().unwrap()["message"]["content"];
    assert!(content[0]["text"].as_str().unwrap().contains("notes.txt"));
    assert_eq!(content[1]["type"], "image");
    assert_eq!(content[1]["source"]["data"], lumen_engine::util::b64_encode(&[137u8, 80, 78, 71, 13, 10, 26, 10]));
    // A fork from the middle is briefed instead.
    let first = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap().entries[1]
        .id()
        .unwrap()
        .to_string();
    let g = c.call::<ThreadFork>(ThreadForkParams { id: tid, entry_id: Some(first) }).await.unwrap().thread_id;
    c.send(&g, "again").await.unwrap();
    ev.until_run_ends(&g).await;
    let argv = s.argv("claude", 3);
    assert!(!argv.contains(&"--resume".to_string()) && !argv.contains(&"--fork-session".to_string()), "{argv:?}");
    let users: Vec<Value> = s.stdin("claude").into_iter().filter(|m| m["type"] == "user").collect();
    assert!(
        users.last().unwrap()["message"]["content"][0]["text"].as_str().unwrap().starts_with("This conversation began")
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn codex_is_steered_with_turn_steer() {
    let handshake = vec![
        json!({"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}}),
        json!({"expect": "\"method\":\"initialized\""}),
        json!({"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}}),
        json!({"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}}),
    ];
    let note = |method: &str, params: Value| {
        let mut p = params;
        p["threadId"] = json!("thr_1");
        p["turnId"] = json!("turn_1");
        json!({"out": {"method": method, "params": p}})
    };
    let mut run = handshake.clone();
    run.extend([
        note("item/agentMessage/delta", json!({"itemId": "m1", "delta": "Working"})),
        json!({"expect": "\"method\":\"turn/steer\"", "reply": {"turnId": "turn_1"}}),
        note("item/agentMessage/delta", json!({"itemId": "m1", "delta": " and noted."})),
        note("turn/completed", json!({"turn": {"id": "turn_1", "status": "completed"}})),
        json!({"waitEof": true}),
    ]);
    let (s, h) = with(&["codex"], &[("codex", json!({"version": "codex-cli 0.98.0", "runs": [run]}))]).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let mut p = create(None, Access::FullAccess, "work");
    p.agent_id = "codex".into();
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.append.contains("Working"))).await;
    let r =
        c.call::<ThreadSteer>(ThreadSteerParams { id: tid.clone(), text: "use the fake timers".into() }).await.unwrap();
    assert!(!r.queued);
    ev.until_run_ends(&tid).await;
    let steer = s.stdin("codex").into_iter().find(|m| m["method"] == "turn/steer").unwrap();
    assert_eq!(
        steer["params"],
        json!({"threadId": "thr_1", "expectedTurnId": "turn_1", "input": [{"type": "text", "text": "use the fake timers"}]})
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_commit_message_from_claude_code_in_a_side_run() {
    let probes = json!({"-p --output-format": [{"waitEof": true}, {"out": "```"}, {"out": "Fix the flaky upload test"}, {"out": "```"}]});
    let (s, h) =
        with(&["claude"], &[("claude", json!({"version": "2.1.40", "probes": probes, "runs": [simple()]}))]).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let dir = h.repo("proj");
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c.create_thread(claude(Some(&p.id), Access::FullAccess, "hi")).await.unwrap();
    ev.until_run_ends(&tid).await;
    std::fs::write(dir.join("README.md"), "# Changed\n").unwrap();
    let m = c.call::<GitMessage>(ThreadIdParams { thread_id: tid }).await.unwrap();
    assert_eq!(m.message, "Fix the flaky upload test");
    let asked = s.log("claude").into_iter().find(|e| e["probe"] == "-p --output-format").unwrap();
    assert!(asked["argv"].as_array().unwrap().iter().any(|a| a == "--tools"));
    let prompt: String =
        s.log("claude").iter().filter_map(|e| e["stdin"].as_str().map(str::to_string)).collect::<Vec<_>>().join("\n");
    assert!(prompt.contains("commit message") && prompt.contains("README.md"), "{prompt}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn codex_daybreak_lists_only_caller_available_visible_variants_across_pages() {
    let programs = |cyber: Value| json!({"cyber":cyber,"daybreakAvailability":"available"});
    let probes = json!({
        "login status": [{"out":"Logged in"}, {"exit":0}],
        "app-server":[
            {"expect":"initialize","reply":{"userAgent":"stand-in"}},
            {"expect":"model/list","reply":{"data":[
                {"id":"alpha","availableAccessPrograms":programs(json!(["standard","daybreakBlue"]))},
                {"id":"no","availableAccessPrograms":{"cyber":["standard","daybreakRed"],"daybreakAvailability":"enrollmentRequired"}},
                {"id":"hidden","hidden":true,"availableAccessPrograms":programs(json!(["daybreakBlue"]))},
                {"id":"gpt-daybreak-blue-latest","availableAccessPrograms":programs(json!(["daybreakBlue"]))}
            ],"nextCursor":"two"}},
            {"expect":"account/rateLimits/read","reply":{}},
            {"expect":"two","reply":{"data":[{"id":"beta","availableAccessPrograms":programs(json!(["daybreakRed"]))}]}},
            {"waitEof":true}]
    });
    let (_s,h)=with(&["codex"], &[("codex",json!({"version":"codex-cli 0.177.4","probes":probes,"runs":[]}))]).await;
    let (_,snap,mut ev)=h.client().await;
    let ready=|a:&[Agent]| a.iter().any(|x|x.id=="codex" && !x.models.is_empty());
    if !ready(&snap.agents) { ev.until(|e| matches!(e, Event::Agents(a) if ready(&a.agents))).await; }
    let snap=h.client().await.1;
    let a=snap.agents.iter().find(|a|a.id=="codex").unwrap();
    assert_eq!(a.models.iter().map(|m|m.id.as_str()).collect::<Vec<_>>(),
        ["alpha","daybreakBlue:alpha","no","daybreakRed:beta"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fast_and_tickets_cross_the_real_transport() {
    let probes = json!({"app-server":[
        {"expect":"initialize","reply":{"userAgent":"test"}},
        {"expect":"account/read","reply":{"account":{"type":"chatgpt","email":"example@example.test"}}},
        {"out":{"jsonrpc":"2.0","id":2,"result":{"data":[{"id":"sample","isDefault":true,"serviceTiers":[{"id":"priority","name":"Fast"}]}]}}},
        {"expect":"account/rateLimits/read","reply":{"rateLimits":{"primary":{"usedPercent":100,"windowDurationMins":300}},
            "rateLimitResetCredits":{"availableCount":2,"credits":[{"id":"example-id","status":"available"}]}}},
        {"expect":"account/rateLimitResetCredit/consume","reply":{"outcome":"reset"}},
        {"waitEof":true}
    ]});
    let run = json!([
        {"expect":"initialize","reply":{"userAgent":"stand-in"}},
        {"expect":"thread/","reply":{"thread":{"id":"thr"}}},
        {"expect":"turn/start","reply":{"turn":{"id":"one"}}},
        {"out":{"method":"turn/completed","params":{"threadId":"thr","turnId":"one","turn":{"id":"one","status":"completed"}}}},
        {"waitEof":true}
    ]);
    let (cli, h) = with(&["codex"], &[("codex", json!({"version":"codex-cli 0.179.0","probes":probes,"runs":[run]}))]).await;
    let (c, snap, mut events) = h.client_for("codex").await;
    if !snap.usage.iter().any(|u| u.reset_tickets.is_some()) {
        events.until(|e| matches!(e,Event::Usage(v) if v.usage.iter().any(|u|u.reset_tickets.is_some()))).await;
    }
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    let tickets = snap.usage.iter().find_map(|u|u.reset_tickets.clone()).unwrap();
    assert_eq!(tickets.count,2);
    let created = c.call_value("thread.create",json!({"agentId":"codex","model":"sample","fast":true,"access":"acceptEdits","text":"hello"})).await.unwrap();
    let id = created["threadId"].as_str().unwrap();
    c.open_thread(id).await.unwrap();
    events.until_run_ends(id).await;
    let msgs = cli.stdin("codex");
    assert!(msgs.iter().any(|m| m["method"]=="turn/start" && m["params"]["serviceTierForTurn"]=="priority"),"{msgs:?}");
    let (phone, _events) = paired_android(&c).await;
    phone.call_value("thread.update",json!({"id":id,"fast":false})).await.unwrap();
    assert!(c.open_thread(id).await.unwrap().shell.fast_models.is_empty());
    let mut req = UsageResetParams { agent_id:"codex".into(), revision:"stale".into(), idempotency_key:"12345678-1234-4abc-8899-0123456789ab".into() };
    assert!(phone.call::<UsageReset>(req.clone()).await.is_err());
    req.revision = tickets.revision;
    phone.call::<UsageReset>(req.clone()).await.unwrap();
    let spent: Vec<_> = cli.stdin("codex").into_iter().filter(|m|m["method"]=="account/rateLimitResetCredit/consume").collect();
    assert_eq!(spent.len(),1);
    assert_eq!(spent[0]["params"]["creditId"],"example-id");
    assert_eq!(spent[0]["params"]["idempotencyKey"],req.idempotency_key);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_fast_uses_private_settings_on_supported_models_only() {
    let probes = json!({"-p --input-format":[
        {"expect":"initialize"},
        {"out":{"type":"control_response","response":{"response":{"models":[
            {"value":"opus","supportsFastMode":true},{"value":"other"}
        ]}}}},
        {"waitEof":true}
    ]});
    let mut run = simple();
    run.as_array_mut().unwrap().insert(0, json!({"dumpArg":"--settings"}));
    let (cli, h) = with(&["claude"], &[("claude", json!({"version":"2.1.300","probes":probes,"runs":[run]}))]).await;
    let (c, snap, mut ev) = h.client_for("claude").await;
    let ready = |agents:&[Agent]| agents.iter().any(|a|a.id=="claude" && a.models.iter().any(|m|m.fast_tier.is_some()));
    if !ready(&snap.agents) {
        ev.until(|e| matches!(e,Event::Agents(a) if ready(&a.agents))).await;
    }
    let mut params=json!({"agentId":"claude","model":"other","access":"acceptEdits","fast":true,"text":"first message"});
    assert!(c.call_value("thread.create",params.clone()).await.is_err());
    params["model"]=json!("opus");
    let created=c.call_value("thread.create",params).await.unwrap();
    let id=created["threadId"].as_str().unwrap();
    ev.until_run_ends(id).await;
    let settings=cli.log("claude").iter().find_map(|v|v["dumped"].as_str().and_then(|s|serde_json::from_str::<Value>(s).ok())).unwrap();
    assert_eq!(settings["fastMode"],true);
    c.call_value("thread.update",json!({"id":id,"model":"other"})).await.unwrap();
    assert!(c.call_value("thread.update",json!({"id":id,"fast":true})).await.is_err());
    c.call_value("thread.update",json!({"id":id,"model":"opus"})).await.unwrap();
    assert_eq!(c.open_thread(id).await.unwrap().shell.fast_models,vec!["opus"]);
}
