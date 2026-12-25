//! Lumen's tools for a bot on each of the four agents built beside bots (docs/BOTS.md, round 7): Cursor, OpenCode and
//! Muse are given them for the job alone (Cursor in its bot folder's `.cursor/mcp.json` with `--approve-mcps`, OpenCode
//! in its run's `OPENCODE_CONFIG_CONTENT`, Muse with `-c mcpServers.lumen=…`); each call a job makes arrives, is held
//! to the bot's level and is listed in the bot's Activity. Antigravity can't be given them for one run (only its own
//! config file holds MCP servers, which Lumen never writes): its `can` has no `tools` and its jobs make no call.
//! Against `lumen-standin-cli` and `lumen-standin-lines` only; no real agent is ever started.

mod common;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use common::*;
use lumen_client::Client;
use lumen_proto::*;
use serde_json::{Value, json};

/// The home folder the drivers read for the agents' own setup and sign-in (as `agents_b.rs` sets it up): `agy` run
/// once, Muse signed in.
fn user_home() -> PathBuf {
    static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let h = std::env::temp_dir().join(format!("lumen-next-bots-agents-home-{}", std::process::id()));
        std::fs::create_dir_all(h.join(".gemini").join("antigravity-cli")).unwrap();
        std::fs::create_dir_all(h.join(".config").join("muse")).unwrap();
        std::fs::write(
            h.join(".config").join("muse").join("auth.json"),
            json!({"providers": {"meta": {"mechanism": "oauth", "access_token": "test-token-made-here"}}}).to_string(),
        )
        .unwrap();
        lumen_engine::agents::line_turn::set_user_home_for_tests(h.clone());
        h
    })
    .clone()
}

fn link(dir: &Path, exe: &str, names: &[&str]) {
    for n in names {
        #[cfg(unix)]
        std::os::unix::fs::symlink(exe, dir.join(n)).unwrap();
        #[cfg(windows)]
        std::fs::copy(exe, dir.join(format!("{n}.exe"))).unwrap();
    }
}

async fn setup(muse: Value, agy: Value) -> (StandIn, Harness) {
    // r16-opencode: these play `opencode run` (the fallback); `opencode_serve.rs` plays OpenCode's own server.
    unsafe { std::env::set_var("LUMEN_NEXT_OPENCODE_SERVE", "0") };
    user_home();
    let tmp = TempDir::new("bots-agents");
    let dir = tmp.path().join("agents bin");
    std::fs::create_dir_all(&dir).unwrap();
    link(&dir, env!("CARGO_BIN_EXE_lumen-standin-cli"), &["cursor-agent", "opencode"]);
    link(&dir, env!("CARGO_BIN_EXE_lumen-standin-lines"), &["agy", "muse"]);
    let s = StandIn { dir };
    s.script("muse", muse);
    s.script("agy", agy);
    let h = Harness::with_agents(&s, tmp).await;
    (s, h)
}

/// The agents once all of `ids` are found.
async fn agents_ready(c: &Client, ids: &[&str]) -> Vec<Agent> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        let a = c.call::<Sync>(Empty {}).await.unwrap().agents;
        if ids.iter().all(|id| a.iter().any(|x| x.id == *id && x.installed && x.problem.is_none())) {
            return a;
        }
        assert!(tokio::time::Instant::now() < deadline, "agents found: {a:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

fn new_bot(name: &str, agent: &str) -> BotPutParams {
    BotPutParams {
        id: None,
        name: Some(name.into()),
        face: None,
        agent_id: Some(agent.into()),
        model: None,
        effort: None,
        brief: Some("Short and plain.".into()),
        access: None,
        caps: None,
        on: None,
        watch: None,
        order: None,
        talk: None,
    }
}

/// Sends to a bot and waits for its job's reply to end.
async fn job(c: &Client, ev: &mut Events, bot: &Bot, text: &str) -> AgentEntry {
    let r =
        c.call::<BotSend>(BotSendParams { id: bot.id.clone(), text: text.into(), attachments: vec![] }).await.unwrap();
    assert!(r.started, "{r:?}");
    loop {
        ev.until(|e| matches!(e, Event::Bot(b) if b.bot.id == bot.id && b.bot.run != RunState::Working)).await;
        let d = c.open_thread(&bot.thread_id).await.unwrap();
        c.call::<ThreadClose>(IdParams { id: bot.thread_id.clone() }).await.unwrap();
        let last = d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.clone()) } else { None });
        if let Some(a) = last.filter(|a| a.state != AgentEntryState::Working) {
            return a;
        }
    }
}

/// Each call in a bot's Activity, oldest first: `tool:ok`, or `tool:<refusal>`.
async fn outcomes(c: &Client, bot: &Bot) -> Vec<String> {
    let mut a = c
        .call::<BotActivityGet>(BotActivityParams { id: bot.id.clone(), before: None, limit: 100 })
        .await
        .unwrap()
        .activity;
    a.reverse();
    a.retain(|x| x.what.is_none());
    for x in &a {
        assert_eq!(x.job_thread_id, bot.thread_id, "listed under the bot's own job");
    }
    a.iter()
        .map(|x| match x.refused {
            Some(r) => format!("{}:{}", x.tool, r.as_str()),
            None => format!("{}:{}", x.tool, x.outcome.as_str()),
        })
        .collect()
}

fn titles(a: &AgentEntry) -> Vec<String> {
    a.steps.iter().filter_map(|s| s.title.clone()).collect()
}

fn muse_rec(kind: &str, payload: Value) -> Value {
    json!({"out": {"payload_type": kind, "payload": payload, "stream": {"kind": "run", "id": "run-1"}}})
}

const CALLS: &str = "tool: list_threads {}\ntool: spawn_agent {\"text\":\"from a bot\"}";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bot_on_cursor_opencode_or_muse_has_lumens_tools_held_to_its_level_and_antigravity_says_it_has_none() {
    let muse = json!({"version": "muse 0.9.1", "runs": [[
        {"mcp": {"tool": "list_threads", "args": {}, "id": "c1"}},
        {"mcp": {"tool": "spawn_agent", "args": {"text": "from a bot"}, "id": "c2"}},
        muse_rec("run.output.delta", json!({"text": "Done with Lumen's tools"})),
        muse_rec("run.terminal.completed", json!({}))
    ]]});
    let agy = json!({"version": "agy 1.4.2", "runs": [[
        {"out": {"event": "result", "result": {"conversation_id": "conv-1", "status": "SUCCESS", "response": "I can talk, not look."}}}
    ]]});
    let (s, h) = setup(muse, agy).await;
    let (c, _snap, mut ev) = h.client().await;
    let agents = agents_ready(&c, &["cursor", "opencode", "antigravity", "muse"]).await;
    let can = |id: &str| agents.iter().find(|a| a.id == id).unwrap().can.contains(&AgentAbility::Tools);
    assert!(can("cursor") && can("opencode") && can("muse") && can("fake"), "they take Lumen's tools");
    assert!(!can("antigravity"), "Antigravity says it has none");
    // With no Claude Code or Codex here, Lumi is made on the first agent that takes the tools, never on Antigravity.
    let lumi = c.call::<BotsGet>(BotsGetParams::default()).await.unwrap().bots.remove(0);
    assert_eq!(lumi.agent_id, "cursor");

    // A thread on Cursor in a project: no Lumen tools, and nothing is written in the person's folder.
    let dir = h.repo("proj");
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    let mut t = create(Some(&p.id), Access::Plan, "hello");
    t.agent_id = "cursor".into();
    let tid = c.create_thread(t).await.unwrap();
    ev.until_idle(&tid).await;
    assert!(!s.argv("cursor-agent", 0).contains(&"--approve-mcps".to_string()));
    assert!(!dir.join(".cursor").exists(), "never a file in a project");

    // Cursor: its bot folder's mcp.json for the job alone, approved on its command line.
    let cu = c.call::<BotsPut>(new_bot("Scout", "cursor")).await.unwrap().bot;
    let a = job(&c, &mut ev, &cu, CALLS).await;
    assert_eq!(a.state, AgentEntryState::Done, "{:?}", a.failure);
    assert_eq!(outcomes(&c, &cu).await, vec!["list_threads:ok", "spawn_agent:level"]);
    assert_eq!(titles(&a), vec!["mcp__lumen__list_threads", "mcp__lumen__spawn_agent"]);
    assert_eq!(a.steps[0].state, StepState::Ok);
    let argv = s.argv("cursor-agent", 1);
    assert!(argv.contains(&"--approve-mcps".to_string()), "{argv:?}");
    // Round 15, lane visuals: a bot's job is told what Lumen draws, as a thread is.
    assert!(s.log("cursor-agent").iter().filter(|e| e.get("start").is_some()).all(|e| e["visuals"] == true));
    let url =
        s.log("cursor-agent").iter().find_map(|e| e["mcp"].as_str().map(str::to_string)).expect("it found the server");
    assert!(url.starts_with("http://127.0.0.1:") && url.contains("/mcp/"), "{url}");
    let folder = h.home().join("bots").join(&cu.id);
    assert!(!folder.join(".cursor").join("mcp.json").exists(), "the job's file is gone with the job");
    // The job's address died with it.
    let late = lumen_engine::bots::mcp_post(&url, &json!({"jsonrpc": "2.0", "id": 9, "method": "tools/list"})).await;
    assert!(late.is_err() || late.unwrap().get("error").is_some(), "a dead job's token opens nothing");

    // OpenCode: Lumen's server in the run's own config, out of Code Mode.
    let oc = c.call::<BotsPut>(new_bot("Patch", "opencode")).await.unwrap().bot;
    let a = job(&c, &mut ev, &oc, CALLS).await;
    assert_eq!(a.state, AgentEntryState::Done, "{:?}", a.failure);
    assert_eq!(outcomes(&c, &oc).await, vec!["list_threads:ok", "spawn_agent:level"]);
    assert_eq!(titles(&a), vec!["mcp__lumen__list_threads", "mcp__lumen__spawn_agent"]);
    let log = s.log("opencode");
    let m = log.iter().find(|e| e["mcp"].is_string()).expect("it found the server");
    assert_eq!(m["codemode"], false);

    // Muse: the server on its command line.
    let mu = c.call::<BotsPut>(new_bot("Muse bot", "muse")).await.unwrap().bot;
    let a = job(&c, &mut ev, &mu, "Look at my threads").await;
    assert_eq!(a.state, AgentEntryState::Done, "{:?}", a.failure);
    assert_eq!(outcomes(&c, &mu).await, vec!["list_threads:ok", "spawn_agent:level"]);
    let argv = s.argv("muse", 0);
    assert!(argv.windows(2).any(|w| w[0] == "-c" && w[1].starts_with("mcpServers.lumen=")), "{argv:?}");
    assert!(s.log("muse").iter().any(|e| e["tool"] == "list_threads" && e["failed"] == false));

    // A bot at Auto may start a thread: the same call now goes through, on each.
    for b in [&cu, &oc] {
        let mut up = new_bot("", "");
        up.id = Some(b.id.clone());
        up.name = None;
        up.agent_id = None;
        up.brief = None;
        up.access = Some(Access::Auto);
        c.call::<BotsPut>(up).await.unwrap();
        job(&c, &mut ev, b, "tool: spawn_agent {\"text\":\"from a bot\",\"agentId\":\"fake\"}").await;
        assert_eq!(outcomes(&c, b).await.last().map(String::as_str), Some("spawn_agent:ok"));
    }

    // Antigravity: the job runs and talks, with no server on its command line and no call.
    let ag = c.call::<BotsPut>(new_bot("Talker", "antigravity")).await.unwrap().bot;
    let a = job(&c, &mut ev, &ag, CALLS).await;
    assert_eq!(a.state, AgentEntryState::Done, "{:?}", a.failure);
    assert!(a.text.contains("I can talk"));
    assert!(outcomes(&c, &ag).await.is_empty());
    assert!(!s.argv("agy", 0).iter().any(|x| x.contains("mcp")));
}
