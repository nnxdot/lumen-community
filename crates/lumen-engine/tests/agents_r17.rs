//! Round 17, lane agents: Devin as its own ACP surface lists it (Devin 3000.15: its modes and thinking levels as
//! session config options, its models read once `initialize` is answered, its version number alone); OpenCode's
//! models with their levels read through a server of Lumen's own, and the agent's list of levels; pictures sent to
//! OpenCode (as file parts of its prompt, and `-f` for `opencode run`) and to Pi (its `prompt` command's images).
//! Stand-ins only (`lumen-standin` playing `devin acp` and `pi --mode rpc`, `lumen-standin-cli` playing `opencode` and
//! its server); nothing leaves 127.0.0.1.
#![cfg(unix)]

mod common;

use std::path::Path;

use common::*;
use lumen_proto::*;
use serde_json::{Value, json};

fn thread(agent: &str, access: Access, text: &str) -> ThreadCreateParams {
    let mut p = create(None, access, text);
    p.agent_id = agent.into();
    p
}

const PNG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

/// A picture attached through the engine, as the app attaches one.
async fn picture(c: &lumen_client::Client, dir: &Path) -> Attachment {
    let png = dir.join("shot.png");
    std::fs::write(&png, PNG).unwrap();
    c.call::<AttachmentFromPath>(AttachmentFromPathParams { path: png.to_string_lossy().into_owned() })
        .await
        .unwrap()
        .attachment
}

async fn send_with(c: &lumen_client::Client, tid: &str, text: &str, ids: Vec<String>) {
    c.call::<ThreadSend>(ThreadSendParams { id: tid.into(), text: text.into(), attachments: Some(ids), at: None, mentions: None })
        .await
        .unwrap();
}

// ---------- Devin ----------

/// Devin 3000.15's session: its models, modes and thinking levels as config options, no `modes`.
fn devin_session() -> Value {
    json!({"sessionId": "dv", "configOptions": [
        {"id": "model", "category": "model", "currentValue": "swe-2-high", "options": [{"value": "adaptive", "name": "Adaptive"}, {"value": "swe-2-high", "name": "SWE-2"}]},
        {"id": "mode", "category": "mode", "currentValue": "accept-edits", "options": [{"value": "accept-edits", "name": "Code"}, {"value": "smart", "name": "Smart"}, {"value": "ask", "name": "Ask"}, {"value": "plan", "name": "Plan"}, {"value": "bypass", "name": "Bypass Permissions"}]},
        {"id": "thought_level", "category": "thought_level", "currentValue": "medium", "options": [{"value": "low", "name": "Low"}, {"value": "medium", "name": "Medium"}, {"value": "high", "name": "High"}, {"value": "xhigh", "name": "XHigh"}, {"value": "max", "name": "Max"}]}
    ]})
}

fn devin_turn(sets: usize) -> Vec<Value> {
    let mut t = vec![
        json!({"expect": "\"method\":\"initialize\"", "reply": {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": []}}),
        json!({"expect": "\"method\":\"session/new\"", "reply": devin_session()}),
    ];
    for _ in 0..sets {
        t.push(json!({"expect": "session/set_config_option", "reply": {}}));
    }
    t.extend([
        json!({"out": {"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": "dv", "update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "ok"}}}}}),
        json!({"expect": "\"method\":\"session/prompt\"", "reply": {"stopReason": "end_turn"}}),
        json!({"waitEof": true}),
    ]);
    t
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn devin_reads_its_models_and_levels_and_sets_its_mode_and_effort_as_config_options() {
    let tmp = TempDir::new("r17-devin");
    let s = StandIn::new(tmp.path(), &["devin"]);
    let probe = vec![
        json!({"expect": "\"method\":\"initialize\"", "reply": {"protocolVersion": 1, "agentCapabilities": {}}}),
        json!({"expect": "\"method\":\"session/new\"", "reply": devin_session()}),
        json!({"waitEof": true}),
    ];
    s.script(
        "devin",
        json!({"version": "devin 3000.15.14 (cfa79668e1a5 2026-11-25)", "probes": {"auth status": [{"out": "Logged in as someone@example.com"}], "acp": probe}, "runs": [devin_turn(2), devin_turn(1)]}),
    );
    let h = Harness::with_agents(&s, tmp).await;
    let (c, snap, mut ev) = h.client_for("devin").await;
    let a = snap.agents.iter().find(|a| a.id == "devin").unwrap();
    assert_eq!(a.version.as_deref(), Some("3000.15.14"), "its number alone, not its build's words");
    assert!(a.can.contains(&AgentAbility::Effort));
    // Its models and its levels, from its session's config options.
    let ready = |a: &[Agent]| a.iter().any(|x| x.id == "devin" && x.models.len() == 2);
    let agents = if ready(&snap.agents) {
        snap.agents.clone()
    } else {
        let evs = ev.until(|e| matches!(e, Event::Agents(x) if ready(&x.agents))).await;
        let Some(Event::Agents(x)) = evs.last() else { unreachable!() };
        x.agents.clone()
    };
    let d = agents.iter().find(|a| a.id == "devin").unwrap();
    assert_eq!(d.default_model.as_deref(), Some("swe-2-high"));
    assert_eq!(d.efforts.as_deref(), Some(&["low", "medium", "high", "xhigh", "max"].map(String::from)[..]));
    let swe = d.models.iter().find(|m| m.id == "swe-2-high").unwrap();
    assert_eq!(swe.efforts.as_ref().map(Vec::len), Some(5));
    // The probe asked `session/new` only after `initialize` was answered (its lines in order, one each).
    let probed: Vec<Value> = s.stdin("devin").into_iter().filter(|m| m.get("method").is_some()).take(2).collect();
    assert_eq!(probed.iter().map(|m| m["method"].as_str().unwrap()).collect::<Vec<_>>(), ["initialize", "session/new"]);

    // A turn at Auto with High: its mode and its thinking level, each as `session/set_config_option`.
    let mut p = thread("devin", Access::Auto, "hi");
    p.effort = Some("high".into());
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let e = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!((e.state, e.text.as_str()), (AgentEntryState::Done, "ok"), "{:?}", e.failure);
    let sets: Vec<Value> = s.stdin("devin").into_iter().filter(|m| m["method"] == "session/set_config_option").collect();
    assert_eq!(sets.len(), 2, "{sets:?}");
    assert_eq!((sets[0]["params"]["configId"].as_str(), sets[0]["params"]["value"].as_str()), (Some("mode"), Some("smart")));
    assert_eq!((sets[1]["params"]["configId"].as_str(), sets[1]["params"]["value"].as_str()), (Some("thought_level"), Some("high")));
    assert!(!s.stdin("devin").iter().any(|m| m["method"] == "session/set_mode"), "no `modes`, no set_mode");

    // Full access with no effort: bypass, and no thinking level set.
    let tid = c.create_thread(thread("devin", Access::FullAccess, "go")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let e = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!(e.state, AgentEntryState::Done, "{:?}", e.failure);
    let sets: Vec<Value> = s.stdin("devin").into_iter().filter(|m| m["method"] == "session/set_config_option").collect();
    assert_eq!(sets.len(), 3);
    assert_eq!(sets[2]["params"]["value"], "bypass");
}

// ---------- OpenCode ----------

fn opencode_install(parent: &Path) -> StandIn {
    let dir = parent.join("agents bin");
    std::fs::create_dir_all(&dir).unwrap();
    let cli = std::path::PathBuf::from(env!("CARGO_BIN_EXE_lumen-standin-cli"));
    std::os::unix::fs::symlink(&cli, dir.join("opencode")).unwrap();
    StandIn { dir }
}

async fn opencode_with(tag: &str, state: Value) -> (StandIn, Harness) {
    let tmp = TempDir::new(tag);
    let s = opencode_install(tmp.path());
    std::fs::write(s.dir.join("opencode.state.json"), state.to_string()).unwrap();
    let h = Harness::with_agents(&s, tmp).await;
    (s, h)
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
async fn opencodes_models_have_their_levels_from_a_server_of_lumens_own_and_the_agent_lists_them_all() {
    let (s, h) = opencode_with("r17-oc-levels", json!({})).await;
    let (_c, snap, mut ev) = h.client_for("opencode").await;
    let a = opencode_models(&mut ev, &snap, "zai-coding-plan/glm-5.3-flash").await;
    let glm = a.models.iter().find(|m| m.id == "zai-coding-plan/glm-5.3-flash").unwrap();
    assert_eq!((glm.name.as_str(), glm.provider.as_deref()), ("GLM-5.3-Flash", Some("Z.AI Coding Plan")));
    assert_eq!(glm.efforts.as_deref(), Some(&["low".to_string(), "high".into()][..]));
    let haiku = a.models.iter().find(|m| m.name == "Claude Haiku 5.5").unwrap();
    assert_eq!(haiku.efforts.as_deref(), Some(&["high".to_string(), "max".into()][..]));
    assert_eq!(a.models.iter().find(|m| m.name == "Plain").unwrap().efforts, Some(vec![]), "a model with none says so");
    assert_eq!(a.efforts.as_deref(), Some(&["low", "high", "max"].map(String::from)[..]), "the agent's list, in order");
    assert!(a.can.contains(&AgentAbility::Images));
    // Read from the server: `opencode api` (which needs a server already running) was not asked for the models.
    let api_models = s.log("opencode").iter().filter(|e| e["probe"] == "api" && e["argv"][2] == "/api/model").count();
    assert_eq!(api_models, 0);
    assert!(s.log("opencode").iter().any(|e| e["http"] == "GET" && e["path"] == "/api/model"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_its_servers_catalogue_opencode_api_is_asked_as_before() {
    let (_s, h) = opencode_with("r17-oc-api", json!({"noServedModels": true})).await;
    let (_c, snap, mut ev) = h.client_for("opencode").await;
    let a = opencode_models(&mut ev, &snap, "opencode-go/spark").await;
    let spark = a.models.iter().find(|m| m.id == "opencode-go/spark").unwrap();
    assert_eq!(spark.efforts.as_ref().map(Vec::len), Some(3));
    assert_eq!(a.efforts.as_deref(), Some(&["low", "medium", "high", "max"].map(String::from)[..]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_picture_goes_to_opencode_as_a_file_of_its_prompt_and_as_f_to_opencode_run() {
    let (s, h) = opencode_with("r17-oc-pic", json!({})).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    let tid = c.create_thread(thread("opencode", Access::FullAccess, "hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    let pic = picture(&c, h.tmp.path()).await;
    send_with(&c, &tid, "what is this", vec![pic.id]).await;
    ev.until_idle(&tid).await;
    let prompts: Vec<Value> = s
        .log("opencode")
        .into_iter()
        .filter(|e| e["http"] == "POST" && e["path"].as_str().is_some_and(|p| p.ends_with("/prompt")))
        .map(|e| e["body"].clone())
        .collect();
    let last = prompts.last().expect("a prompt");
    assert_eq!(last["files"][0]["mime"], "image/png", "{last}");
    // r17-realagents (O1): OpenCode 2.4.2 takes a file by its `uri` (here a `data:` URL), and said "Missing key" without.
    assert_eq!(last["files"][0]["uri"], format!("data:image/png;base64,{}", lumen_engine::util::b64_encode(&PNG)));
    assert!(!last["text"].as_str().unwrap().contains("shot.png"), "not named in its words: {last}");
    assert!(prompts[0].get("files").is_none(), "a message with none has none");

    // `opencode run` (no server): the picture as `-f`.
    drop(h);
    let (s, h) = opencode_with("r17-oc-pic-run", json!({"noServe": true})).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    let mut p = thread("opencode", Access::FullAccess, "look");
    let pic = picture(&c, h.tmp.path()).await;
    p.attachments = Some(vec![pic.id]);
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    let start = s.log("opencode").into_iter().find(|e| e.get("start").is_some()).expect("opencode run");
    let argv: Vec<String> = start["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect();
    let f = argv.iter().position(|a| a == "-f").expect("-f");
    assert!(argv[f + 1].ends_with(".png"), "{argv:?}");
}

// ---------- Pi ----------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_picture_goes_to_pi_as_an_image_of_its_prompt() {
    let tmp = TempDir::new("r17-pi");
    let s = StandIn::new(tmp.path(), &["pi"]);
    let turn = vec![
        json!({"expect": "\"type\":\"prompt\""}),
        json!({"out": {"id": "lumen-prompt", "type": "response", "command": "prompt", "success": true, "data": {"disposition": "started"}}}),
        json!({"out": {"type": "message_update", "assistantMessageEvent": {"type": "text_delta", "contentIndex": 0, "delta": "A picture."}}}),
        json!({"out": {"type": "agent_settled", "aborted": false}}),
        json!({"waitEof": true}),
    ];
    s.script("pi", json!({"version": "1.1.0", "runs": [turn]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, snap, mut ev) = h.client_for("pi").await;
    assert!(snap.agents.iter().find(|a| a.id == "pi").unwrap().can.contains(&AgentAbility::Images));
    let mut p = thread("pi", Access::Auto, "what is this");
    let pic = picture(&c, h.tmp.path()).await;
    p.attachments = Some(vec![pic.id]);
    let tid = c.create_thread(p).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let e = last_agent_entry(&ev.until_idle(&tid).await).unwrap();
    assert_eq!(e.text, "A picture.", "{:?}", e.failure);
    let prompt = s.stdin("pi").into_iter().find(|m| m["type"] == "prompt").unwrap();
    assert_eq!(prompt["images"][0]["type"], "image");
    assert_eq!(prompt["images"][0]["mimeType"], "image/png");
    assert_eq!(prompt["images"][0]["data"], lumen_engine::util::b64_encode(&PNG));
    assert!(!prompt["message"].as_str().unwrap().contains("shot.png"), "{prompt}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pi_compacts_via_rpc_and_refreshes_context_without_another_prompt() {
    let tmp = TempDir::new("pi-compact");
    let s = StandIn::new(tmp.path(), &["pi"]);
    let stats = |n| json!({"out":{"id":"lumen-stats","type":"response","command":"get_session_stats","success":true,
        "data":{"contextUsage":{"tokens":n,"contextWindow":100000}}}});
    s.script("pi", json!({"version":"1.1.0","runs":[[
        {"expect":"\"type\":\"prompt\""},{"out":{"type":"agent_settled","aborted":false}},
        {"expect":"get_session_stats"},stats(90000),{"waitEof":true}
    ],[
        {"expect":"\"type\":\"compact\""},
        {"out":{"id":"lumen-compact","type":"response","command":"compact","success":true,"data":{"tokensBefore":90000}}},
        {"expect":"get_session_stats"},stats(15000),{"waitEof":true}
    ]]}));
    let h = Harness::with_agents(&s,tmp).await;
    let (c,_,mut ev) = h.client_for("pi").await;
    let tid = c.create_thread(thread("pi",Access::Auto,"first")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    assert!(c.open_thread(&tid).await.unwrap().shell.can_compact);
    c.call::<ThreadContext>(ContextParams{id:tid.clone(),action:"compact".into(),window:None,objective:None}).await.unwrap();
    ev.until_run_ends(&tid).await;
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(d.shell.run,RunState::Idle);
    assert_eq!(d.shell.context.unwrap().used,15000);
    assert_eq!(s.stdin("pi").iter().filter(|v|v["type"]=="prompt").count(),1);
}
