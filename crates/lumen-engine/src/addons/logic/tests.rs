//! Lane logic's unit tests: the sandbox's caps and seal (§1.3). The engine-backed ones (commands, hooks, tools,
//! `addon.call`, guests) are in `tests/addons_logic.rs`.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use super::sandbox::{self, Call, Fail, Host, HostFuture};

/// A host that answers from a table and writes down every call.
#[derive(Default)]
struct Table {
    seen: Mutex<Vec<(String, Value)>>,
}

impl Host for Table {
    fn call(&self, _call: usize, name: String, args: Value) -> HostFuture {
        self.seen.lock().unwrap().push((name.clone(), args.clone()));
        Box::pin(async move {
            match name.as_str() {
                "storage.get" => Ok(json!("kept")),
                "fetch" => {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    Ok(json!({"status": 200}))
                }
                _ => Err(format!("{name} is refused here")),
            }
        })
    }
}

fn call(h: &str) -> Call {
    Call { handler: h.into(), event: json!({"when": "test"}), args: json!({"n": 2}) }
}

async fn one(src: &str, h: &str) -> Result<Value, Fail> {
    let host = Arc::new(Table::default());
    sandbox::run(src.into(), vec![call(h)], host, Duration::from_secs(10)).await.remove(0)
}

#[tokio::test]
async fn a_handler_answers_and_awaits_the_host() {
    let src = r#"
        function plain(ev, args) { return {when: ev.when, twice: args.n * 2}; }
        const arrow = async () => { const v = await lumen.storage.get("k"); const f = await lumen.fetch("https://x"); return [v, f.status]; };
        async function refused() { try { await lumen.files.read("p", "a"); } catch (e) { return "caught: " + e.message; } }
    "#;
    assert_eq!(one(src, "plain").await, Ok(json!({"when": "test", "twice": 4})));
    assert_eq!(one(src, "arrow").await, Ok(json!(["kept", 200])));
    assert_eq!(one(src, "refused").await, Ok(json!("caught: files.read is refused here")));
    assert_eq!(one(src, "missing").await, Err(Fail::NoHandler("missing".into())));
    // A builtin is never a handler, nor the sandbox's own.
    assert_eq!(one(src, "eval").await, Err(Fail::NoHandler("eval".into())));
    assert!(matches!(one(src, "__lumen_call").await, Err(Fail::BadName(_))));
    assert!(matches!(one(src, "a.b").await, Err(Fail::BadName(_))));
}

#[tokio::test]
async fn safety_3_cpu_cap_stops_a_loop_it_cannot_catch() {
    // A loop that tries to swallow the interrupt: the cap still ends it, within a little over its 2 s.
    let src = r#"function spin() { for (;;) { try { for (;;) {} } catch (e) {} } }"#;
    let t = Instant::now();
    assert_eq!(one(src, "spin").await, Err(Fail::Cpu));
    let took = t.elapsed();
    assert!(took >= Duration::from_millis(1900) && took < Duration::from_secs(5), "{took:?}");
    // In a promise's job too.
    let src = r#"async function spin() { await null; for (;;) {} }"#;
    assert_eq!(one(src, "spin").await, Err(Fail::Cpu));
    // And loading logic.js itself is under the cap.
    let src = r#"for (;;) {} function never() {}"#;
    assert_eq!(one(src, "never").await, Err(Fail::Cpu));
}

#[tokio::test]
async fn safety_3_cpu_cap_counts_running_not_waiting() {
    // Ten host waits of 50 ms each and a little work: well under the cap, though a wall clock would pass 0.5 s.
    let src = r#"async function wait() { for (let i = 0; i < 10; i++) await lumen.fetch("https://x"); return "ok"; }"#;
    assert_eq!(one(src, "wait").await, Ok(json!("ok")));
}

#[tokio::test]
async fn safety_3_memory_cap_stops_it_at_64_mib() {
    let src = r#"function grow() { const a = []; for (;;) a.push(new Array(1 << 16).fill(1.5)); }
                 function str() { const p = []; for (let i = 0; ; i++) p.push("x".repeat(1 << 20) + i); }
                 function long() { let s = "x"; for (;;) s = s + s; }"#;
    assert_eq!(one(src, "grow").await, Err(Fail::Memory));
    assert_eq!(one(src, "str").await, Err(Fail::Memory));
    // QuickJS's own uncatchable errors end the call with their words.
    assert!(matches!(one(src, "long").await, Err(Fail::Threw(w)) if w.contains("string too long")));
    // 32 MiB is within it.
    let src = r#"function fits() { const b = new Uint8Array(32 * 1024 * 1024); b[5] = 7; return b[5]; }"#;
    assert_eq!(one(src, "fits").await, Ok(json!(7)));
}

#[tokio::test]
async fn safety_3_sealed_no_files_process_network_or_modules() {
    let src = r#"
        function look() {
            const names = ["require", "process", "fetch", "XMLHttpRequest", "WebSocket", "std", "os", "Deno", "Bun",
                           "setTimeout", "setInterval", "importScripts", "__lumen_host", "__lumen_done", "__lumen_now"];
            return names.filter((n) => typeof globalThis[n] !== "undefined");
        }
        async function imp() { try { await import("os"); return "imported"; } catch (e) { return "no"; } }
        function retarget() { try { lumen.fetch = () => 1; } catch (e) {} try { globalThis.lumen = {}; } catch (e) {} return typeof lumen.fetch("https://x").then; }
    "#;
    assert_eq!(one(src, "look").await, Ok(json!([])));
    assert_eq!(one(src, "imp").await, Ok(json!("no")));
    // `lumen` can't be swapped for something else: it stays the host's.
    assert_eq!(one(src, "retarget").await, Ok(json!("function")));
}

#[tokio::test]
async fn a_stopped_call_stops_its_session_and_the_next_session_starts_clean() {
    let host = Arc::new(Table::default());
    let src = r#"var n = 0; function count() { n += 1; return n; } function spin() { for (;;) {} }"#;
    let r = sandbox::run(
        src.into(),
        vec![call("count"), call("spin"), call("count")],
        host.clone(),
        Duration::from_secs(10),
    )
    .await;
    assert_eq!(r, vec![Ok(json!(1)), Err(Fail::Cpu), Err(Fail::Stopped)]);
    let r = sandbox::run(src.into(), vec![call("count"), call("count")], host, Duration::from_secs(10)).await;
    assert_eq!(r, vec![Ok(json!(1)), Ok(json!(2))], "a fresh session keeps nothing from the last");
}

#[tokio::test]
async fn a_promise_that_waits_on_nothing_ends_and_a_slow_host_times_out() {
    let src = r#"function never() { return new Promise(() => {}); } async function slow() { await lumen.fetch("https://x"); }
                 function bad() { throw new TypeError("nope"); } function syntax( {"#;
    let host = Arc::new(Table::default());
    let r = sandbox::run(src.into(), vec![call("never")], host.clone(), Duration::from_secs(10)).await;
    assert!(matches!(&r[0], Err(Fail::Load(_))), "a syntax error is a load failure: {r:?}");
    let src = r#"function never() { return new Promise(() => {}); } async function slow() { await lumen.fetch("https://x"); }
                 function bad() { throw new TypeError("nope"); }"#;
    assert_eq!(one(src, "never").await, Err(Fail::Never));
    assert_eq!(one(src, "bad").await, Err(Fail::Threw("TypeError: nope".into())));
    let r = sandbox::run(src.into(), vec![call("slow")], host, Duration::from_millis(20)).await;
    assert_eq!(r, vec![Err(Fail::Timeout)]);
}

#[test]
fn safety_6_a_guest_is_refused_every_addon_method() {
    // SET.md: a guest may only what `set/door.rs` lists; no add-on method is there.
    for m in ["addon.call", "addon.files", "addon.fetch", "addon.storage", "addon.post", "addon.allow"] {
        assert!(crate::set::door::guest_refusal(m, &json!({}), "m").is_some(), "{m}");
    }
}
