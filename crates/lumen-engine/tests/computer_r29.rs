//! r29-computer (items 126 to 128, from her Windows PC): the bridge sends each driver only what its tools take, a call
//! on a window names it, the live card ends with its turn on every device and settles into its done state, and the ring
//! follows the window. The driver is `lumen-cua-standin`, made the Windows driver (0.73.4's Windows tools: no
//! `screenshot_format`, no `target`; `explorer.exe` with two windows) by `cua-standin.json` in the engine's folder, and
//! refusing what the real one refuses. Nothing leaves 127.0.0.1, and neither Cua Driver nor any real agent is started.

mod common;

use common::*;
use lumen_client::Client;
use lumen_proto::*;
use serde_json::{Value, json};

fn standin(h: &Harness, config: Value) -> std::path::PathBuf {
    // SAFETY: every test here sets the same value before its engine starts the driver.
    unsafe {
        std::env::set_var("LUMEN_CUA_DRIVER", env!("CARGO_BIN_EXE_lumen-cua-standin"));
    }
    std::fs::write(h.home().join("cua-standin.json"), config.to_string()).unwrap();
    h.home().join("cua-calls.jsonl")
}

fn calls(log: &std::path::Path) -> Vec<Value> {
    std::fs::read_to_string(log).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

fn last(log: &std::path::Path, tool: &str) -> Value {
    calls(log).into_iter().rev().find(|c| c["name"] == tool).unwrap_or_else(|| panic!("no {tool} call"))["arguments"].clone()
}

async fn caller(c: &Client, ev: &mut Events, access: Access) -> (String, String) {
    let tid = c.create_thread(create(None, access, "tools-address")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid && t.append.contains("/mcp/"))).await;
    let Some(Event::EntryText(t)) = evs.last() else { unreachable!() };
    let url = t.append.split('<').nth(1).and_then(|r| r.split('>').next()).unwrap().to_string();
    (tid, url)
}

async fn tool(url: &str, name: &str, args: Value) -> (String, bool) {
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
    let r = lumen_engine::tools::mcp_post(url, &call).await.unwrap();
    let texts: Vec<&str> =
        r["result"]["content"].as_array().into_iter().flatten().filter_map(|c| c["text"].as_str()).collect();
    (texts.join("\n"), r["result"]["isError"] == true)
}

async fn turn_on(c: &Client) {
    c.call::<ComputerSet>(ComputerSetParams { on: Some(true), ..Default::default() }).await.unwrap();
}

/// The next `computer` event that passes `f` (only the engine's own watch, or a step, sends one here: no `computer.get`
/// is called while waiting, which would settle ended uses itself).
async fn computer_until(ev: &mut Events, mut f: impl FnMut(&ComputerState) -> bool) -> ComputerState {
    let evs = ev.until(|e| matches!(e, Event::Computer(x) if f(&x.computer))).await;
    let Some(Event::Computer(x)) = evs.last() else { unreachable!() };
    x.computer.clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r29_the_windows_driver_takes_every_call_and_each_names_its_window() {
    // Its own tool list, and a driver that lists none (the engine falls back to its pinned list): the same shapes.
    for no_list in [false, true] {
        let h = Harness::new().await;
        let log = standin(&h, json!({"os": "windows", "noList": no_list}));
        let (c, _snap, mut ev) = h.client().await;
        turn_on(&c).await;
        let (tid, url) = caller(&c, &mut ev, Access::FullAccess).await;
        let (text, failed) = tool(&url, "screen_windows", json!({})).await;
        assert!(!failed && text.contains("\"windowId\":21") && text.contains("\"windowId\":22"), "{text}");
        for (name, args) in [
            ("screen_look", json!({"windowId": 21})),
            // Her two: scrolling File Explorer by lines, with no point and no element, and a look.
            ("screen_scroll", json!({"windowId": 21, "direction": "down", "amount": 5})),
            ("screen_scroll", json!({"windowId": 22, "direction": "up", "x": 300, "y": 200})),
            ("screen_click", json!({"windowId": 22, "x": 40, "y": 60})),
            ("screen_click", json!({"windowId": 21, "element": "s0000beef:3"})),
            ("screen_keys", json!({"windowId": 21, "keys": ["ctrl", "f"]})),
            ("screen_keys", json!({"windowId": 31, "keys": ["h"]})),
            ("screen_type", json!({"windowId": 21, "element": "s0000beef:1", "text": "hi"})),
        ] {
            let (text, failed) = tool(&url, name, args.clone()).await;
            assert!(!failed, "no_list {no_list}: {name} {args}: {text}");
        }
        let refused: Vec<Value> = calls(&log).into_iter().filter(|c| !c["refused"].is_null()).collect();
        assert!(refused.is_empty(), "no_list {no_list}: the Windows driver would refuse: {refused:?}");
        let look = last(&log, "get_window_state");
        assert_eq!((look.get("screenshot_format"), look["pid"].as_u64(), look["window_id"].as_u64()), (None, Some(15232), Some(21)));
        let scrolls: Vec<Value> = calls(&log).into_iter().filter(|c| c["name"] == "scroll").map(|c| c["arguments"].clone()).collect();
        assert_eq!(scrolls[0], json!({"pid": 15232, "window_id": 21, "by": "line", "direction": "down", "delivery_mode": "background", "amount": 5}));
        assert_eq!((scrolls[1]["window_id"].as_u64(), scrolls[1].get("target")), (Some(22), None));
        let keys = last(&log, "hotkey");
        assert_eq!((keys["pid"].as_u64(), keys["window_id"].as_u64()), (Some(15232), Some(21)));
        c.call::<ThreadStop>(IdParams { id: tid }).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r29_the_stand_in_refuses_as_the_windows_driver_does() {
    // The checks the tests above rely on: what round 28 sent is refused by the Windows driver.
    let h = Harness::new().await;
    standin(&h, json!({"os": "windows"}));
    // Straight to the stand-in, the way round 28 sent them.
    let mut driver = tokio::process::Command::new(env!("CARGO_BIN_EXE_lumen-cua-standin"))
        .arg("mcp")
        .current_dir(h.home())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let mut input = driver.stdin.take().unwrap();
    let mut out = tokio::io::BufReader::new(driver.stdout.take().unwrap()).lines();
    for (i, (name, args)) in [
        ("get_window_state", json!({"pid": 15232, "window_id": 21, "screenshot_format": "png"})),
        ("scroll", json!({"pid": 15232, "by": "line", "direction": "down"})),
        ("click", json!({"target": {"kind": "window", "pid": 15232, "window_id": 21}, "x": 1.0, "y": 2.0})),
    ]
    .into_iter()
    .enumerate()
    {
        let m = json!({"jsonrpc": "2.0", "id": i, "method": "tools/call", "params": {"name": name, "arguments": args}});
        input.write_all(format!("{m}\n").as_bytes()).await.unwrap();
        let r: Value = serde_json::from_str(&out.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(r["result"]["isError"], true, "{name}: {r}");
        let said = r["result"]["content"][0]["text"].as_str().unwrap_or("");
        let want = ["unknown field screenshot_format", "owns more than one eligible top-level window", "unknown field target"][i];
        assert!(said.contains(want), "{name}: {said}");
    }
    drop(input);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r29_the_ring_follows_the_window_and_the_card_ends_with_a_stopped_turn() {
    let h = Harness::new().await;
    standin(&h, json!({"os": "windows"}));
    let (c, _snap, mut ev) = h.client().await;
    turn_on(&c).await;
    let (tid, url) = caller(&c, &mut ev, Access::FullAccess).await;
    let (text, failed) = tool(&url, "screen_look", json!({"windowId": 21})).await;
    assert!(!failed, "{text}");
    let at = |s: &ComputerState| s.live.iter().find(|l| l.thread_id == tid).and_then(|l| l.bounds);
    let s = computer_until(&mut ev, |s| at(s).is_some()).await;
    assert_eq!(at(&s), Some(ComputerBounds { x: 300.0, y: 180.0, width: 1500.0, height: 1050.0 }));

    // She moves the window: the ring follows, with no call of the agent's.
    let moved = ComputerBounds { x: 420.0, y: 210.0, width: 1400.0, height: 990.0 };
    std::fs::write(h.home().join("cua-standin.json"), json!({"os": "windows", "moved": {"21": moved}}).to_string()).unwrap();
    computer_until(&mut ev, |s| at(s) == Some(moved)).await;
    // Closed (or minimized): no ring, the card stays live.
    std::fs::write(h.home().join("cua-standin.json"), json!({"os": "windows", "gone": [21]}).to_string()).unwrap();
    let s = computer_until(&mut ev, |s| s.live.iter().any(|l| l.thread_id == tid && l.bounds.is_none())).await;
    assert!(s.done.is_empty());

    // The turn is stopped: the use ends on every device (an event, with no one asking), and its card is done.
    c.call::<ThreadStop>(IdParams { id: tid.clone() }).await.unwrap();
    let s = computer_until(&mut ev, |s| s.live.is_empty() && s.done.iter().any(|d| d.thread_id == tid)).await;
    let d = s.done.iter().find(|d| d.thread_id == tid).unwrap();
    assert!(d.ended_at.is_some_and(|e| e >= d.started_at), "{d:?}");
    assert!(d.entry_id.is_some(), "the reply its card stands in");
    assert!(d.steps.iter().all(|s| s.state != ComputerStepState::Now), "{:?}", d.steps);
    assert_eq!(d.steps.last().map(|s| s.text.as_str()), Some("Looked at explorer.exe"));

    // A new use in the thread replaces the done one.
    let (tid2, url2) = caller(&c, &mut ev, Access::FullAccess).await;
    std::fs::write(h.home().join("cua-standin.json"), json!({"os": "windows"}).to_string()).unwrap();
    tool(&url2, "screen_look", json!({"windowId": 22})).await;
    let s = c.call::<ComputerGet>(Empty {}).await.unwrap();
    assert!(s.live.iter().any(|l| l.thread_id == tid2) && s.done.iter().any(|d| d.thread_id == tid));
    c.call::<ThreadStop>(IdParams { id: tid2 }).await.unwrap();
}

async fn put_bot(c: &Client) -> Bot {
    let id = c.call::<BotsGet>(BotsGetParams::default()).await.unwrap().bots[0].id.clone();
    c.call::<BotsPut>(BotPutParams {
        id: Some(id),
        name: None,
        face: None,
        agent_id: Some("fake".into()),
        model: None,
        effort: None,
        brief: None,
        access: Some(Access::FullAccess),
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn r29_the_card_ends_with_a_finished_turn() {
    // Her 128: the agent pressed h and i in Lumen Next and its reply ended; the card stayed live. A bot's turn here.
    let h = Harness::new().await;
    let log = standin(&h, json!({"os": "windows"}));
    let (c, _snap, mut ev) = h.client().await;
    turn_on(&c).await;
    let bot = put_bot(&c).await;
    let r = c
        .call::<BotSend>(BotSendParams {
            id: bot.id.clone(),
            text: "tool: screen_keys {\"windowId\": 31, \"keys\": [\"h\"]}\ntool: screen_keys {\"windowId\": 31, \"keys\": [\"i\"]}".into(),
            attachments: vec![],
        })
        .await
        .unwrap();
    assert!(r.started, "{r:?}");
    let s = computer_until(&mut ev, |s| s.live.is_empty() && s.done.iter().any(|d| d.thread_id == bot.thread_id)).await;
    let d = s.done.iter().find(|d| d.thread_id == bot.thread_id).unwrap();
    let steps: Vec<&str> = d.steps.iter().map(|s| s.text.as_str()).collect();
    assert_eq!(steps, ["Pressed h", "Pressed i"]);
    assert!(d.ended_at.is_some());
    assert_eq!(last(&log, "press_key")["window_id"].as_u64(), Some(31));
}
