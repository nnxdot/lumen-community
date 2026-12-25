//! r28-computer (item 117, COMPUTER.md): computer use made usable, against the real Cua Driver's interface. The driver
//! is `lumen-cua-standin`, which now checks every call's arguments against the real driver's own input schemas
//! (0.73.4, `src/computer/cua-driver-tools.json`) and refuses a shape the real one would refuse, and records how it was
//! started. Nothing leaves 127.0.0.1, and neither Cua Driver nor any real agent is started.

mod common;

use common::*;
use lumen_client::Client;
use lumen_proto::*;
use serde_json::{Value, json};

fn standin(h: &Harness) -> std::path::PathBuf {
    // SAFETY: every test here sets the same value before its engine starts the driver.
    unsafe {
        std::env::set_var("LUMEN_CUA_DRIVER", env!("CARGO_BIN_EXE_lumen-cua-standin"));
    }
    h.home().join("cua-calls.jsonl")
}

fn calls(log: &std::path::Path) -> Vec<Value> {
    std::fs::read_to_string(log).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// The last call of one tool the driver was given.
fn last(log: &std::path::Path, tool: &str) -> Value {
    calls(log).into_iter().rev().find(|c| c["name"] == tool).unwrap_or_else(|| panic!("no {tool} call"))
}

async fn caller(c: &Client, ev: &mut Events, access: Access) -> (String, String) {
    let tid = c.create_thread(create(None, access, "tools-address")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid && t.append.contains("/mcp/"))).await;
    let Some(Event::EntryText(t)) = evs.last() else { unreachable!() };
    let url = t.append.split('<').nth(1).and_then(|r| r.split('>').next()).unwrap().to_string();
    (tid, url)
}

async fn tool(url: &str, name: &str, args: Value) -> (String, bool, Option<String>) {
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
    let r = lumen_engine::tools::mcp_post(url, &call).await.unwrap();
    let texts: Vec<&str> =
        r["result"]["content"].as_array().into_iter().flatten().filter_map(|c| c["text"].as_str()).collect();
    (texts.join("\n"), r["result"]["isError"] == true, r["result"]["_meta"]["lumen"]["refused"].as_str().map(str::to_string))
}

async fn turn_on(c: &Client) -> ComputerState {
    c.call::<ComputerSet>(ComputerSetParams { on: Some(true), ..Default::default() }).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_call_has_the_real_drivers_shape_and_it_starts_quiet_in_lumens_name() {
    let h = Harness::new().await;
    let log = standin(&h);
    let (c, _snap, mut ev) = h.client().await;
    let s = turn_on(&c).await;
    assert_eq!(s.perms.asks_as.as_deref(), Some("Lumen"), "the stand-in's permissions are Lumen's");
    let (tid, url) = caller(&c, &mut ev, Access::FullAccess).await;

    for (name, args) in [
        ("screen_apps", json!({})),
        ("screen_windows", json!({})),
        ("screen_look", json!({"windowId": 11})),
        ("screen_click", json!({"windowId": 11, "element": "s0000beef:3"})),
        ("screen_click", json!({"windowId": 11, "x": 120.5, "y": 44, "button": "right", "count": 2})),
        ("screen_type", json!({"windowId": 11, "element": "s0000beef:1", "text": "test@example.com"})),
        ("screen_keys", json!({"windowId": 11, "keys": ["Return"]})),
        ("screen_keys", json!({"windowId": 11, "keys": ["cmd", "shift", "t"]})),
        ("screen_keys", json!({"windowId": 11, "keys": ["tab"], "element": "s0000beef:1"})),
        ("screen_scroll", json!({"windowId": 11, "direction": "down"})),
        ("screen_scroll", json!({"windowId": 11, "direction": "up", "x": 300, "y": 200, "amount": 4})),
        ("screen_scroll", json!({"windowId": 11, "direction": "down", "element": "s0000beef:3"})),
    ] {
        let (text, failed, _) = tool(&url, name, args.clone()).await;
        assert!(!failed, "{name} {args}: {text}");
    }
    // The real driver took every one of them (its schemas: no unknown field, the right types, the token's shape).
    let all = calls(&log);
    let refused: Vec<&Value> = all.iter().filter(|c| !c["refused"].is_null()).collect();
    assert!(refused.is_empty(), "the real driver would refuse: {refused:?}");

    // A look asks for the tree as elements (r29-computer, item 127: and no `screenshot_format`, which Windows' driver
    // doesn't take; PNG is every driver's own default).
    let look = last(&log, "get_window_state")["arguments"].clone();
    assert_eq!((look["screenshot_format"].as_str(), look["tree_format"].as_str()), (None, Some("elements")));
    // Typing: into the element its token names, with no click first.
    let typed = last(&log, "type_text")["arguments"].clone();
    assert_eq!(typed, json!({"element_token": "s0000beef:1", "text": "test@example.com", "delivery_mode": "background"}));
    // A click on an element names only its token; one at a point names the window. Only the two clicks asked for: no
    // click before typing.
    let clicks: Vec<Value> = all.iter().filter(|c| c["name"] == "click").map(|c| c["arguments"].clone()).collect();
    assert_eq!(clicks.len(), 2, "{clicks:?}");
    assert_eq!(clicks[0], json!({"element_token": "s0000beef:3", "delivery_mode": "background"}));
    // r29-computer (item 127): named flat, as every system's driver takes it (Windows' takes no `target`).
    assert_eq!((clicks[1]["pid"].as_u64(), clicks[1]["window_id"].as_u64(), clicks[1].get("target")), (Some(501), Some(11), None));
    assert_eq!((clicks[1]["x"].as_f64(), clicks[1]["button"].as_str(), clicks[1]["count"].as_u64()), (Some(120.5), Some("right"), Some(2)));
    // Keys: one key is press_key, a chord is hotkey, lower case, modifiers first.
    let keys: Vec<Value> = all.iter().filter(|c| c["name"] == "press_key" || c["name"] == "hotkey").map(|c| c["arguments"].clone()).collect();
    assert_eq!(keys[0]["key"], "return");
    assert_eq!(keys[1]["keys"], json!(["cmd", "shift", "t"]));
    assert_eq!(keys[2]["element_token"], "s0000beef:1");
    // Scrolling: by keys where no point is named (never the screen's points as the picture's), at a point, at an element.
    let scrolls: Vec<Value> = all.iter().filter(|c| c["name"] == "scroll").map(|c| c["arguments"].clone()).collect();
    // r29-computer (item 127): in the window named, so a process with several windows is never refused.
    assert_eq!(scrolls[0], json!({"pid": 501, "window_id": 11, "by": "line", "direction": "down", "delivery_mode": "background"}));
    assert_eq!((scrolls[1]["x"].as_f64(), scrolls[1]["amount"].as_u64()), (Some(300.0), Some(4)));
    assert_eq!(scrolls[2]["element_token"], "s0000beef:3");

    // How it was started: as the real driver must be, quiet, and its state in the engine's own folder.
    let start: Value = serde_json::from_str(&std::fs::read_to_string(h.home().join("cua-start.json")).unwrap()).unwrap();
    let env = &start["env"];
    assert_eq!(env["CUA_DRIVER_PERMISSION_MODE"], "standard");
    assert_eq!(env["CUA_DRIVER_RS_UPDATE_CHECK"], "false", "it never checks GitHub for updates");
    assert_eq!(env["CUA_DRIVER_RS_TELEMETRY_ENABLED"], "0");
    assert_eq!(env["CUA_TELEMETRY_ENABLED"], "false");
    assert_eq!(env["CUA_DRIVER_DISABLE_RUN_SCRIPT"], "1");
    assert_eq!(env["CUA_DRIVER_RS_HOME"].as_str().map(std::path::PathBuf::from), Some(h.home().join("cua-driver")));
    if cfg!(target_os = "macos") {
        assert_eq!(start["args"], json!(["mcp", "--direct", "--embedded"]), "in Lumen's name, never CuaDriver.app's");
        assert_eq!(env["CUA_DRIVER_EMBEDDED"], "1");
    } else {
        assert_eq!(start["args"], json!(["mcp"]));
    }
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_never_app_is_known_by_its_bundle_id_and_no_token_reaches_an_app_unjudged() {
    let h = Harness::new().await;
    let log = standin(&h);
    let (c, _snap, mut ev) = h.client().await;
    turn_on(&c).await;
    let (tid, url) = caller(&c, &mut ev, Access::FullAccess).await;
    // Keychain Access shown in German ("Schlüsselbundverwaltung", window id given as a string): its windows carry no
    // bundle id, so it is matched by its process to list_apps' com.apple.keychainaccess, and left out and refused.
    let (text, failed, _) = tool(&url, "screen_windows", json!({})).await;
    assert!(!failed && text.contains("\"windowId\":11") && !text.contains("Schlüsselbund") && !text.contains("\"windowId\":13"), "{text}");
    let (text, failed, _) = tool(&url, "screen_apps", json!({})).await;
    assert!(!failed && !text.contains("Schlüsselbund"), "{text}");
    let (text, failed, refused) = tool(&url, "screen_look", json!({"windowId": 13})).await;
    assert!(failed && refused.as_deref() == Some("never"), "Full access too: {text}");
    // A token Lumen never read off this window (made up, or another window's) is refused before the driver sees it.
    let (text, failed, _) = tool(&url, "screen_click", json!({"windowId": 11, "element": "s0000dead:7"})).await;
    assert!(failed && text.contains("look at it again"), "{text}");
    tool(&url, "screen_look", json!({"windowId": 11})).await;
    let (text, failed, _) = tool(&url, "screen_click", json!({"windowId": 12, "element": "s0000beef:3"})).await;
    assert!(failed, "another window's token: {text}");
    // Keys pressed in a password field are typing too: refused, and nothing is sent.
    let (text, failed, refused) = tool(&url, "screen_keys", json!({"windowId": 11, "element": "s0000beef:2", "keys": ["a"]})).await;
    assert!(failed && refused.as_deref() == Some("never"), "{text}");
    assert!(!calls(&log).iter().any(|c| c["arguments"]["element_token"] == "s0000beef:2" || c["arguments"]["element_token"] == "s0000dead:7"));
    assert!(!calls(&log).iter().any(|c| c["arguments"]["pid"] == 503 || c["arguments"]["window_id"] == 13), "nothing in Keychain Access");
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auto_edit_asks_each_turn_full_access_never_and_always_ask_always() {
    let h = Harness::new().await;
    standin(&h);
    let (c, _snap, mut ev) = h.client().await;
    turn_on(&c).await;

    // Auto-edit asks each time, as round 27 drew it: for each app, each turn ("Allow once" is this turn). A new turn
    // (here a new thread at Auto-edit) asks again; nothing is kept for the thread or the app.
    for _ in 0..2 {
        let (tid, url) = caller(&c, &mut ev, Access::AcceptEdits).await;
        let u = url.clone();
        let asking = tokio::spawn(async move { tool(&u, "screen_look", json!({"windowId": 11, "why": "Read the page."})).await });
        let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
        assert_eq!(r.computer.as_ref().map(|a| (a.app.as_str(), a.level)), Some(("Safari", Access::AcceptEdits)));
        c.call::<PendingAnswer>(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), scope: Some(Scope::Once), ..Default::default() }).await.unwrap();
        let (text, failed, _) = asking.await.unwrap();
        assert!(!failed, "{text}");
        // The same app, the same turn: allowed once covers it.
        let (text, failed, _) = tool(&url, "screen_click", json!({"windowId": 11, "element": "s0000beef:3"})).await;
        assert!(!failed, "{text}");
        c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();
    }
    assert!(c.call::<ComputerGet>(Empty {}).await.unwrap().use_.always_apps.is_empty());

    // Full access: no card at all.
    let (tid, url) = caller(&c, &mut ev, Access::FullAccess).await;
    let (text, failed, _) = tool(&url, "screen_look", json!({"windowId": 11})).await;
    assert!(!failed, "{text}");
    let pending = c.open_thread(&tid).await.unwrap().pending;
    assert!(pending.is_empty(), "Full access never asks: {pending:?}");
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();

    // Always ask, which she sets: a card even at Full access.
    c.call::<ComputerSet>(ComputerSetParams { always_ask: Some(true), ..Default::default() }).await.unwrap();
    let (tid, url) = caller(&c, &mut ev, Access::FullAccess).await;
    let u = url.clone();
    let asking = tokio::spawn(async move { tool(&u, "screen_look", json!({"windowId": 11})).await });
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    assert!(r.computer.as_ref().is_some_and(|a| a.always_ask));
    c.call::<PendingAnswer>(PendingAnswerParams { id: r.id, decision: Some(Decision::Deny), ..Default::default() }).await.unwrap();
    let (_, failed, refused) = asking.await.unwrap();
    assert!(failed && refused.as_deref() == Some("denied"));
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();
}

async fn put_bot(c: &Client, access: Access) -> Bot {
    let id = c.call::<BotsGet>(BotsGetParams::default()).await.unwrap().bots[0].id.clone();
    c.call::<BotsPut>(BotPutParams {
        id: Some(id),
        name: None,
        face: None,
        agent_id: Some("fake".into()),
        model: None,
        effort: None,
        brief: None,
        access: Some(access),
        caps: None,
        on: Some(true),
        watch: None,
        order: None,
        talk: None,
    })
    .await
    .unwrap()
    .bot
}

/// A bot's job: its message, then each call's outcome in its Activity (`tool:ok`, or `tool:<refusal>`).
async fn last_reply(c: &Client, tid: &str) -> Option<AgentEntry> {
    let d = c.open_thread(tid).await.ok()?;
    c.call::<ThreadClose>(IdParams { id: tid.into() }).await.unwrap();
    d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.clone()) } else { None })
}

async fn bot_job(c: &Client, ev: &mut Events, bot: &Bot, text: &str) -> Vec<String> {
    let before = c.call::<BotActivityGet>(BotActivityParams { id: bot.id.clone(), before: None, limit: 100 }).await.unwrap().activity.len();
    let had = last_reply(c, &bot.thread_id).await.map(|a| a.id);
    let r = c.call::<BotSend>(BotSendParams { id: bot.id.clone(), text: text.into(), attachments: vec![] }).await.unwrap();
    assert!(r.started, "{r:?}");
    loop {
        if let Some(a) = last_reply(c, &bot.thread_id).await
            && Some(&a.id) != had.as_ref()
            && a.state != AgentEntryState::Working
        {
            break;
        }
        ev.until(|e| matches!(e, Event::Bot(b) if b.bot.id == bot.id && b.bot.run != RunState::Working)).await;
    }
    let mut a = c.call::<BotActivityGet>(BotActivityParams { id: bot.id.clone(), before: None, limit: 100 }).await.unwrap().activity;
    a.reverse();
    a.into_iter()
        .skip(before)
        .filter(|x| x.what.is_none())
        .map(|x| match x.refused {
            Some(r) => format!("{}:{}", x.tool, r.as_str()),
            None => format!("{}:{}", x.tool, x.outcome.as_str()),
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bot_uses_the_computer_at_its_own_level() {
    let h = Harness::new().await;
    let log = standin(&h);
    let (c, _snap, mut ev) = h.client().await;
    turn_on(&c).await;
    let lumi = put_bot(&c, Access::FullAccess).await;
    let got = bot_job(&c, &mut ev, &lumi, "tool: screen_windows {}\ntool: screen_look {\"windowId\": 11}\ntool: screen_look {\"windowId\": 12}").await;
    assert_eq!(got, ["screen_windows:ok", "screen_look:ok", "screen_look:never"]);
    assert!(calls(&log).iter().any(|c| c["name"] == "get_window_state"), "the bot really looked");
    // The same bot at Plan: never, at its own level.
    let lumi = put_bot(&c, Access::Plan).await;
    let got = bot_job(&c, &mut ev, &lumi, "tool: screen_look {\"windowId\": 11}").await;
    assert_eq!(got, ["screen_look:level"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn private_bot_controls_a_window_and_respects_a_lowered_computer_level() {
    let h = Harness::new().await;
    let log = standin(&h);
    let (c, _, mut ev) = h.client().await;
    let bot = put_bot(&c, Access::FullAccess).await;
    let list = "tool: screen_windows {}";
    assert_eq!(bot_job(&c, &mut ev, &bot, list).await, ["screen_windows:off"]);
    assert!(calls(&log).is_empty());
    turn_on(&c).await;
    let got = bot_job(&c, &mut ev, &bot, concat!(
        "tool: screen_look {\"windowId\":11}\n",
        "tool: screen_type {\"windowId\":11,\"element\":\"s0000beef:1\",\"text\":\"private input\"}\n",
        "tool: screen_keys {\"windowId\":11,\"keys\":[\"return\"]}\n",
        "tool: screen_click {\"windowId\":11,\"element\":\"s0000beef:3\"}"
    )).await;
    assert_eq!(got, ["screen_look:ok", "screen_type:ok", "screen_keys:ok", "screen_click:ok"]);
    assert_eq!(last(&log, "type_text")["arguments"]["text"], "private input");
    let rows = c.call::<BotActivityGet>(BotActivityParams { id: bot.id.clone(), before: None, limit: 100 }).await.unwrap();
    for row in rows.activity.iter().filter(|r| matches!(r.tool.as_str(), "screen_type" | "screen_keys")) {
        assert_eq!(row.args.as_deref(), Some(r#"{"windowId":11}"#));
    }
    c.call::<ComputerSet>(ComputerSetParams {
        bot_id: Some(bot.id.clone()), level: Some("plan".into()), ..Default::default()
    }).await.unwrap();
    assert_eq!(bot_job(&c, &mut ev, &bot, list).await, ["screen_windows:level"]);
}
