//! r27-computer (item 76, COMPUTER.md): using the computer through Lumen's own tools, at the caller's own level. The
//! Demo agent holds its tools' address open; the driver is `lumen-cua-standin`, which records every call and touches
//! no app. Nothing leaves 127.0.0.1, and neither Cua Driver nor any real agent is started.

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

/// The calls the stand-in driver was given, by tool name.
fn calls(log: &std::path::Path) -> Vec<Value> {
    std::fs::read_to_string(log).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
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

async fn listed(url: &str) -> Vec<String> {
    let r = lumen_engine::tools::mcp_post(url, &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})).await.unwrap();
    r["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect()
}

async fn turn_on(c: &Client) -> ComputerState {
    c.call::<ComputerSet>(ComputerSetParams { on: Some(true), ..Default::default() }).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn off_until_turned_on_then_listed_to_every_agent() {
    let h = Harness::new().await;
    let log = standin(&h);
    let (c, _snap, mut ev) = h.client().await;
    let s = c.call::<ComputerGet>(Empty {}).await.unwrap();
    assert!(!s.use_.on, "off on every computer until she turns it on there");
    assert_eq!(s.use_.never.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["Passwords", "Keychain Access", "1Password"]);
    let (tid, url) = caller(&c, &mut ev, Access::FullAccess).await;
    assert!(!listed(&url).await.iter().any(|n| n.starts_with("screen_")), "not listed while off");
    let (text, failed, refused) = tool(&url, "screen_windows", json!({})).await;
    assert!(failed && refused.as_deref() == Some("off"), "{text}");
    assert!(calls(&log).is_empty(), "the driver is never started while off");
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();

    let s = turn_on(&c).await;
    assert!(s.use_.on && s.driver.present);
    let (tid, url) = caller(&c, &mut ev, Access::FullAccess).await;
    let names = listed(&url).await;
    for n in ["screen_apps", "screen_windows", "screen_look", "screen_click", "screen_type", "screen_keys", "screen_scroll"] {
        assert!(names.iter().any(|x| x == n), "{n} listed");
    }
    // The never-apps are left out of every list.
    let (text, failed, _) = tool(&url, "screen_apps", json!({})).await;
    assert!(!failed && text.contains("Safari") && !text.contains("Passwords"), "{text}");
    let (text, failed, _) = tool(&url, "screen_windows", json!({})).await;
    assert!(!failed && text.contains("\"windowId\":11") && !text.contains("\"windowId\":12"), "{text}");
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn full_access_goes_on_but_never_the_never_apps_nor_a_password() {
    let h = Harness::new().await;
    let log = standin(&h);
    let (c, _snap, mut ev) = h.client().await;
    turn_on(&c).await;
    let (tid, url) = caller(&c, &mut ev, Access::FullAccess).await;
    let (text, failed, _) = tool(&url, "screen_look", json!({"windowId": 11})).await;
    assert!(!failed, "{text}");
    assert!(text.contains("s0000beef:1") && text.contains("“Email”"), "{text}");
    assert!(!text.contains("hunter2-standin"), "a password is never read off the screen: {text}");
    // Typing into the password field is refused, and nothing is typed.
    let (text, failed, refused) = tool(&url, "screen_type", json!({"windowId": 11, "element": "s0000beef:2", "text": "secret"})).await;
    assert!(failed && refused.as_deref() == Some("never"), "{text}");
    assert!(!calls(&log).iter().any(|c| c["name"] == "type_text"));
    // Typing into Email, in the background. r28-computer: into the element its token names, as the real driver takes it
    // (no click first; computer_r28.rs checks every shape against the real driver's schemas).
    let (text, failed, _) = tool(&url, "screen_type", json!({"windowId": 11, "element": "s0000beef:1", "text": "test@example.com"})).await;
    assert!(!failed, "{text}");
    let log_now = calls(&log);
    let typed = log_now.iter().position(|c| c["name"] == "type_text").expect("typed");
    assert_eq!(log_now[typed]["arguments"]["element_token"], "s0000beef:1");
    assert_eq!(log_now[typed]["arguments"]["delivery_mode"], "background");
    // The never-apps at Full access too.
    let (text, failed, refused) = tool(&url, "screen_look", json!({"windowId": 12})).await;
    assert!(failed && refused.as_deref() == Some("never") && text.contains("Passwords"), "{text}");
    // The live card: who, which app, and its steps.
    let s = c.call::<ComputerGet>(Empty {}).await.unwrap();
    let live = s.live.iter().find(|l| l.thread_id == tid).expect("a live card");
    assert_eq!(live.app, "Safari");
    assert_eq!(live.level, Access::FullAccess);
    assert!(live.steps.iter().any(|s| s.text == "Typed into “Email”"), "{:?}", live.steps);
    assert!(live.picture.as_deref().is_some_and(|p| p.starts_with("data:image/png;base64,")));
    // Stop: everything at once; the card goes and the driver is ended.
    c.call::<ComputerStop>(ComputerStopParams::default()).await.unwrap();
    let s = c.call::<ComputerGet>(Empty {}).await.unwrap();
    assert!(s.live.is_empty() && !s.driver.running);
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_level_is_the_callers_own_and_lowered_only_where_she_says() {
    let h = Harness::new().await;
    standin(&h);
    let (c, _snap, mut ev) = h.client().await;
    turn_on(&c).await;

    // Plan never; the agent may ask for more, on a card that says so.
    let (tid, url) = caller(&c, &mut ev, Access::Plan).await;
    let (text, failed, refused) = tool(&url, "screen_look", json!({"windowId": 11})).await;
    assert!(failed && refused.as_deref() == Some("level") && text.contains("askMore"), "{text}");
    let u = url.clone();
    let asking = tokio::spawn(async move { tool(&u, "screen_look", json!({"windowId": 11, "askMore": true, "why": "Check the page."})).await });
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    assert_eq!(r.tool, RequestTool::Computer);
    let ask = r.computer.clone().expect("what it asks");
    assert_eq!((ask.app.as_str(), ask.level, ask.more), ("Safari", Access::Plan, true));
    assert_eq!(ask.why.as_deref(), Some("Check the page."));
    assert_eq!(r.scopes, [Scope::Once, Scope::Thread, Scope::Computer]);
    c.call::<PendingAnswer>(PendingAnswerParams { id: r.id.clone(), decision: Some(Decision::Deny), ..Default::default() }).await.unwrap();
    let (text, failed, refused) = asking.await.unwrap();
    assert!(failed && refused.as_deref() == Some("denied"), "{text}");
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();

    // Auto asks once for each app in a thread: allowed once, the next call goes on. (r28-computer: a look first, as an
    // element is one Lumen read off this window; a token never read is refused, computer_r28.rs.)
    let (tid, url) = caller(&c, &mut ev, Access::Auto).await;
    let u = url.clone();
    let asking = tokio::spawn(async move { tool(&u, "screen_look", json!({"windowId": 11})).await });
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    assert_eq!(r.computer.as_ref().map(|a| a.level), Some(Access::Auto));
    c.call::<PendingAnswer>(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), scope: Some(Scope::Once), ..Default::default() }).await.unwrap();
    let (text, failed, _) = asking.await.unwrap();
    assert!(!failed, "{text}");
    let (text, failed, _) = tool(&url, "screen_click", json!({"windowId": 11, "element": "s0000beef:3"})).await;
    assert!(!failed, "no second card for the same app in the thread: {text}");
    let (text, failed, _) = tool(&url, "screen_keys", json!({"windowId": 11, "keys": ["cmd", "r"]})).await;
    assert!(!failed, "no second card for the same app in the thread: {text}");

    // She lowers computer use to Plan for this thread only: refused, and the words say she did.
    c.call::<ComputerSet>(ComputerSetParams { thread_id: Some(tid.clone()), level: Some("plan".into()), ..Default::default() }).await.unwrap();
    let (text, failed, refused) = tool(&url, "screen_keys", json!({"windowId": 11, "keys": ["cmd", "r"]})).await;
    assert!(failed && refused.as_deref() == Some("level") && text.contains("The person set"), "{text}");
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();

    // "Always for Safari" from a card at Auto-edit: kept in her settings, and every thread goes on.
    let (tid, url) = caller(&c, &mut ev, Access::AcceptEdits).await;
    let u = url.clone();
    let asking = tokio::spawn(async move { tool(&u, "screen_scroll", json!({"windowId": 11, "direction": "down"})).await });
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    c.call::<PendingAnswer>(PendingAnswerParams { id: r.id, decision: Some(Decision::Allow), scope: Some(Scope::Computer), ..Default::default() }).await.unwrap();
    assert!(!asking.await.unwrap().1);
    let s = c.call::<ComputerGet>(Empty {}).await.unwrap();
    assert_eq!(s.use_.always_apps, ["Safari"]);
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();
    let (tid, url) = caller(&c, &mut ev, Access::AcceptEdits).await;
    let (text, failed, _) = tool(&url, "screen_look", json!({"windowId": 11})).await;
    assert!(!failed, "always for the app: {text}");
    c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();
    // And it is kept across a restart of the engine (its file).
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(h.home().join("computer-use.json")).unwrap()).unwrap();
    assert_eq!(kept["use"]["on"], true);
    assert_eq!(kept["use"]["alwaysApps"], json!(["Safari"]));
}
