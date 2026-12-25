//! The phone's side of Stay connected and the check (`stay.rs` says what they are): the connection the watcher holds,
//! the check's one connection, and a pressed key's, with the JNI entry points `StayNative.kt` calls. A phone only.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::Mutex,
    time::Duration,
};

use lumen_client::{Client, ClientEvent, Options, Target};
use lumen_proto::*;
use serde_json::{Value, json};

use crate::{
    answer::{self, Outcome},
    heard::Heard,
    log::log,
    stay::{Checked, cancel_extra_json, cancel_json, checked_file, extras, notice_json, post, CHECKED_MOST},
    words_push as wp,
};

// ------------------------------------------------------------------------------------------------------------------
// Stay connected: the watcher

/// The phone's folder, as Android names it (the first that holds a pairing).
fn pick(dirs: &[String]) -> Option<PathBuf> {
    let found = dirs.iter().map(PathBuf::from).find(|d| d.join("pairing.json").exists());
    found.or_else(|| dirs.first().map(PathBuf::from))
}

fn options(target: lumen_client::RemoteTarget, reconnect: bool, dir: &std::path::Path) -> Options {
    Options {
        // CRYPTO.md "Links": the token as the app keeps it, read before each try (the app's connection may have been
        // given a new one); never asks for a new one itself.
        keeper: crate::client::keeper(dir, false),
        home: None,
        client_name: "lumen-next-stay".into(),
        client_version: env!("CARGO_PKG_VERSION").into(),
        reconnect,
        target: Target::Remote(target),
        retry_first: Duration::from_secs(2),
        // With the app closed a phone tries less often than in front (up to 30 s there); a change of network tries
        // at once.
        retry_most: Duration::from_secs(300),
        relay_keepalive: Duration::from_secs(240),
        route_order: lumen_proto::RouteOrder::Fastest,
    }
}

/// The watcher's connection, while Stay connected holds one.
static WATCH: Mutex<Option<Client>> = Mutex::new(None);

/// What the watcher knows of each thread, to take a notice back when it no longer stands.
#[derive(Default)]
struct Seen {
    threads: HashMap<Id, crate::notices::Lite>,
    agents: HashMap<String, String>,
    /// Alerts this connection showed, by thread.
    shown: Vec<Alert>,
    heard: Heard,
}

fn say_stay(machine: &str, how: &str) {
    post(json!({ "stay": { "title": wp::STAY_TITLE, "line": wp::stay_line(machine, how), "channel": wp::STAY_CHANNEL, "channelText": wp::STAY_CHANNEL_TEXT } }));
}

/// Starts holding the connection (Stay connected's service started). Once: a second start while one runs does
/// nothing. Not paired: nothing.
pub fn start(dirs: &[String]) {
    let Some(dir) = pick(dirs) else { return };
    crate::log::set_dir(&dir);
    crate::live_card::set_dir(&dir);
    if WATCH.lock().unwrap_or_else(|p| p.into_inner()).is_some() {
        return;
    }
    let Some(target) = crate::client::saved_target(&dir) else {
        log("stay connected: not paired, so nothing to hold");
        return;
    };
    let machine = crate::client::saved_machine(&dir).unwrap_or_default();
    let kept = dir.clone();
    std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
        rt.block_on(async move {
            let (client, mut rx) = Client::start(options(target, true, &kept));
            *WATCH.lock().unwrap_or_else(|p| p.into_inner()) = Some(client.clone());
            log("stay connected: holding the connection to the computer");
            say_stay(&machine, "connecting");
            let mut seen = Seen::default();
            while let Some(ev) = rx.recv().await {
                if !watching(&client) {
                    break;
                }
                on_event(&client, &mut seen, &machine, ev).await;
            }
            client.close();
            log("stay connected: the connection is let go");
        });
    });
}

fn watching(c: &Client) -> bool {
    WATCH.lock().unwrap_or_else(|p| p.into_inner()).as_ref().is_some_and(|w| w.same(c))
}

/// Stops holding it (the service stopped: she turned Stay connected off, or the phone was unpaired).
pub fn stop() {
    if let Some(c) = WATCH.lock().unwrap_or_else(|p| p.into_inner()).take() {
        c.close();
        log("stay connected: stopped");
    }
}

/// The network changed: try now.
pub fn network() {
    if let Some(c) = WATCH.lock().unwrap_or_else(|p| p.into_inner()).as_ref()
        && !c.is_connected()
    {
        c.retry_now();
    }
}

/// The watcher's connection when it is up.
pub fn live() -> Option<Client> {
    WATCH.lock().unwrap_or_else(|p| p.into_inner()).clone().filter(Client::is_connected)
}

async fn on_event(c: &Client, s: &mut Seen, machine: &str, ev: ClientEvent) {
    match ev {
        ClientEvent::Reconnected(snap) => {
            s.threads = snap.threads.iter().map(|t| (t.id.clone(), crate::notices::Lite::of(t))).collect();
            s.agents = snap.agents.iter().map(|a| (a.id.clone(), a.name.clone())).collect();
            s.heard.agents(&snap.agents);
            let how = crate::bridge::route_word(c.route().as_ref()).unwrap_or("network");
            log(&format!("stay connected: connected ({how})"));
            say_stay(machine, how);
            // What it showed may have been answered while the connection was down.
            let gone: Vec<Alert> = s.shown.iter().filter(|a| !crate::notices::stands(a, s.threads.get(&a.thread_id))).cloned().collect();
            for a in gone {
                post(cancel_json(&a.id, &a.thread_id));
            }
            s.shown.retain(|a| crate::notices::stands(a, s.threads.get(&a.thread_id)));
            crate::addon_phone::refresh(c, snap.guest.is_some()).await;
            crate::live_card::refresh(c).await;
        }
        ClientEvent::Disconnected => say_stay(machine, "connecting"),
        ClientEvent::Unreachable(_) => say_stay(machine, "unreachable"),
        ClientEvent::Refused => {
            log("stay connected: the computer no longer knows this phone");
            stop();
        }
        ClientEvent::Event { event, .. } => match &event {
            Event::Alert(a) => {
                let a = a.alert.clone();
                if !crate::notices::stands(&a, s.threads.get(&a.thread_id)) || !crate::push::first_showing_alert(&a) {
                    return;
                }
                let q = match (a.kind, a.pending_id.as_deref()) {
                    (AlertKind::Question, Some(p)) => answer::question(c, p).await,
                    _ => None,
                };
                let agent = s.agents.get(&a.agent_id).cloned().unwrap_or_else(|| a.agent_id.clone());
                log(&format!("stay connected: alert {} ({}) for thread {}", a.id, a.kind.as_str(), a.thread_id));
                post(notice_json(&a, &agent, machine, q.as_ref()));
                s.shown.push(a);
                if s.shown.len() > 64 {
                    s.shown.remove(0);
                }
            }
            Event::Shell(sh) => {
                let lite = crate::notices::Lite::of(&sh.thread);
                let tid = sh.thread.id.clone();
                s.threads.insert(tid.clone(), lite);
                let lite = s.threads.get(&tid);
                let gone: Vec<Alert> =
                    s.shown.iter().filter(|a| a.thread_id == tid && !crate::notices::stands(a, lite)).cloned().collect();
                for a in &gone {
                    post(cancel_json(&a.id, &a.thread_id));
                }
                s.shown.retain(|a| !gone.iter().any(|g| g.id == a.id));
            }
            Event::ShellGone(g) => {
                s.threads.remove(&g.id);
                for a in s.shown.iter().filter(|a| a.thread_id == g.id) {
                    post(cancel_json(&a.id, &a.thread_id));
                }
                s.shown.retain(|a| a.thread_id != g.id);
            }
            Event::Agents(a) => {
                s.agents = a.agents.iter().map(|a| (a.id.clone(), a.name.clone())).collect();
                extras_out(s, &event, machine);
            }
            Event::Account(_) => extras_out(s, &event, machine),
            Event::Live(l) => crate::live_card::heard(l.live.clone()),
            // Round 19 (addons-phone): add-ons' notices, and their list changed.
            // Joined at merge: core's typed events.
            Event::Addons(_) | Event::AddonNotify(_) => match crate::addon_phone::heard(
                if matches!(event, Event::Addons(_)) { "addons" } else { "addon.notify" },
                &match &event {
                    Event::AddonNotify(n) => serde_json::to_value(n).unwrap_or_default(),
                    _ => serde_json::Value::Null,
                },
                machine,
            ) {
                crate::addon_phone::Heard::Show(v) => post(v),
                crate::addon_phone::Heard::Reread => crate::addon_phone::refresh(c, false).await,
                crate::addon_phone::Heard::Nothing => {}
            },
            _ => {}
        },
        _ => {}
    }
}

fn extras_out(s: &mut Seen, ev: &Event, machine: &str) {
    let (show, gone) = extras(&mut s.heard, ev, machine);
    for v in show {
        post(v);
    }
    for id in gone {
        post(cancel_extra_json(&id));
    }
}


/// Runs `work` on `rt` for at most `limit`. The timeout is made INSIDE the runtime: `tokio::time::timeout(..)` builds
/// its timer at once, and built outside a runtime it panics ("there is no reactor running"), which on Android ended
/// the whole app (Sam's crash records, 2026-12-03/04: `stay_held.rs:283`, then SIGABRT).
fn within<F: std::future::Future>(rt: &tokio::runtime::Runtime, limit: Duration, work: F) -> Option<F::Output> {
    rt.block_on(async move { tokio::time::timeout(limit, work).await.ok() })
}

/// One check (the job every 15 minutes, with Stay connected off): connects, posts what needs her since the last
/// check, closes. `minute`: the phone's minute of the day, for the quiet hours. At most 25 s.
pub fn check(dirs: &[String], minute: u32) {
    let Some(dir) = pick(dirs) else { return };
    crate::log::set_dir(&dir);
    if live().is_some() || crate::client::live_client().is_some_and(|c| c.is_connected()) {
        // Held already (Stay connected, or the app): those connections say it as it happens.
        return;
    }
    let Some(target) = crate::client::saved_target(&dir) else { return };
    let machine = crate::client::saved_machine(&dir).unwrap_or_default();
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    let work = async {
        let (c, snap, _rx) = Client::connect(options(target, false, &dir)).await.ok()?;
        if snap.engine.features.iter().any(|f| f == FEATURE_LIVE_CARDS) {
            crate::live_card::set_dir(&dir);
            crate::live_card::refresh(&c).await;
        }
        let settings = if snap.engine.features.iter().any(|f| f == FEATURE_ALERTS) {
            c.call::<AlertsGet>(Empty {}).await.ok().map(|r| r.settings).unwrap_or_default()
        } else {
            AlertSettings::default()
        };
        let mut checked: Checked =
            std::fs::read_to_string(checked_file(&dir)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let raise = checked.collect(&snap.threads, &settings, minute);
        let agents: HashMap<&str, &str> = snap.agents.iter().map(|a| (a.id.as_str(), a.name.as_str())).collect();
        for mut a in raise {
            // A request's command and a question's choices, read without opening the thread.
            let mut q = None;
            if let Some(p) = a.pending_id.clone() {
                if let Ok(v) = c.call_value(PendingGet::NAME, json!({ "id": p })).await {
                    match v.get("pending").cloned().and_then(|p| serde_json::from_value::<Pending>(p).ok()) {
                        Some(Pending::Request(r)) => {
                            a.command = r.command;
                            a.cwd = r.cwd;
                            a.path = r.path;
                            a.url = r.url;
                            a.tool = Some(r.tool);
                        }
                        Some(Pending::Question(x)) => {
                            a.detail = Some(x.text.clone());
                            q = Some(x);
                        }
                        _ => {}
                    }
                }
            }
            let key = a.id.trim_start_matches("chk-").to_string();
            if !crate::push::first_showing_alert(&a) {
                continue;
            }
            let agent = agents.get(a.agent_id.as_str()).copied().unwrap_or(a.agent_id.as_str()).to_string();
            post(notice_json(&a, &agent, &machine, q.as_ref()));
            checked.shown.push(key);
        }
        checked.last_at = snap.threads.iter().map(|t| t.attention.at).max().max(checked.last_at).or(Some(0));
        let n = checked.shown.len();
        if n > CHECKED_MOST {
            checked.shown.drain(..n - CHECKED_MOST);
        }
        let _ = std::fs::write(checked_file(&dir), serde_json::to_string(&checked).expect("serializes"));
        c.close();
        Some(())
    };
    match within(&rt, Duration::from_secs(25), work) {
        Some(Some(())) => log("checked the computer for what needs you"),
        _ => log("could not check the computer (not reachable)"),
    }
}

// ------------------------------------------------------------------------------------------------------------------
// A key pressed on a notice

/// What a press did, for `PushActionReceiver`: `{"outcome": "done" | "open" | "changed" | "refused" | "unreachable",
/// "words"?: …}`. Uses a connection that is up (Stay connected's, the app's), else makes one. Within eight seconds.
pub fn act_now(dirs: &[String], asked: &str, key: &str, text: Option<&str>) -> Value {
    // Round 19 (addons-phone): an add-on's key runs its own logic and nothing else.
    if key.starts_with("x:") {
        return addon_now(dirs, asked);
    }
    let Some(asked) = crate::stay::read_asked(asked) else { return json!({ "outcome": "open" }) };
    let Some(dir) = pick(dirs) else { return json!({ "outcome": "open" }) };
    crate::log::set_dir(&dir);
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
        return json!({ "outcome": "unreachable", "words": wp::UNREACHABLE });
    };
    let held = live().or_else(|| crate::client::live_client().filter(Client::is_connected));
    let work = async {
        let (c, own) = match held {
            Some(c) => (c, false),
            None => {
                let target = crate::client::saved_target(&dir)?;
                let mut o = options(target, false, &dir);
                o.client_name = "lumen-next-notice".into();
                (Client::connect(o).await.ok()?.0, true)
            }
        };
        let r = answer::act(&c, &asked, key, text).await;
        if own {
            c.close();
        }
        Some(r)
    };
    let out = within(&rt, answer::ACT_TIME, work).flatten().unwrap_or(Outcome::Unreachable);
    log(&format!("a notice's key {key:?} for thread {}: {out:?}", asked.thread));
    match out {
        Outcome::Done => json!({ "outcome": "done" }),
        Outcome::Open => json!({ "outcome": "open" }),
        Outcome::Changed => json!({ "outcome": "changed", "words": wp::CHANGED }),
        Outcome::Refused(m) => json!({ "outcome": "refused", "words": wp::refused(&m) }),
        Outcome::Unreachable => json!({ "outcome": "unreachable", "words": wp::UNREACHABLE }),
    }
}

/// An add-on's key pressed on a notice (addon_phone.rs): `addon.call`, through a connection that is up or one made
/// for it, within eight seconds.
fn addon_now(dirs: &[String], pressed: &str) -> Value {
    let Some(p) = crate::addon_phone::read_pressed(pressed) else { return json!({ "outcome": "open" }) };
    let Some(dir) = pick(dirs) else { return json!({ "outcome": "open" }) };
    crate::log::set_dir(&dir);
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else {
        return json!({ "outcome": "unreachable", "words": crate::words_addons::UNREACHABLE });
    };
    let held = live().or_else(|| crate::client::live_client().filter(Client::is_connected));
    let work = async {
        let (c, own) = match held {
            Some(c) => (c, false),
            None => {
                let target = crate::client::saved_target(&dir)?;
                let mut o = options(target, false, &dir);
                o.client_name = "lumen-next-notice".into();
                (Client::connect(o).await.ok()?.0, true)
            }
        };
        let r = crate::addon_phone::act(&c, &p).await;
        if own {
            c.close();
        }
        Some(r)
    };
    let out = within(&rt, crate::addon_phone::ACT_TIME, work)
        .flatten()
        .unwrap_or_else(|| json!({ "outcome": "unreachable", "words": crate::words_addons::UNREACHABLE }));
    log(&format!("an add-on's key ({}/{}): {}", p.addon, p.part, out["outcome"]));
    out
}

#[cfg(target_os = "android")]
mod android {
    //! Called by `StayService.kt`, `StayCheck.kt`, `NoticeLoop` and `PushActionReceiver` (`StayNative.kt`).
    use jni::{
        JNIEnv,
        objects::{JObject, JObjectArray, JString},
        sys::{jint, jstring},
    };

    fn dirs(env: &mut JNIEnv, arr: &JObjectArray) -> Vec<String> {
        let n = env.get_array_length(arr).unwrap_or(0).min(4);
        (0..n)
            .filter_map(|i| {
                let o = env.get_object_array_element(arr, i).ok()?;
                env.get_string(&JString::from(o)).ok().map(String::from)
            })
            .collect()
    }

    fn text(env: &mut JNIEnv, s: &JString) -> Option<String> {
        if s.is_null() {
            return None;
        }
        env.get_string(s).ok().map(String::from)
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_StayNative_start(mut env: JNIEnv, _this: JObject, arr: JObjectArray) {
        let d = dirs(&mut env, &arr);
        super::start(&d);
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_StayNative_stop(_env: JNIEnv, _this: JObject) {
        super::stop();
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_StayNative_network(_env: JNIEnv, _this: JObject) {
        super::network();
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_StayNative_check(
        mut env: JNIEnv,
        _this: JObject,
        arr: JObjectArray,
        minute: jint,
    ) {
        let d = dirs(&mut env, &arr);
        super::check(&d, minute.clamp(0, 1439) as u32);
    }

    /// Blocks until there is something for Android: only ever on `NoticeLoop`'s own thread.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_StayNative_next(env: JNIEnv, _this: JObject) -> jstring {
        let s = crate::stay::next();
        env.new_string(s).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_StayNative_act(
        mut env: JNIEnv,
        _this: JObject,
        arr: JObjectArray,
        asked: JString,
        key: JString,
        reply: JString,
    ) -> jstring {
        let d = dirs(&mut env, &arr);
        let asked = text(&mut env, &asked).unwrap_or_default();
        let key = text(&mut env, &key).unwrap_or_default();
        let reply = text(&mut env, &reply);
        if asked.len() > 8192 || key.len() > 80 || reply.as_ref().is_some_and(|r| r.len() > 64 * 1024) {
            return std::ptr::null_mut();
        }
        let v = super::act_now(&d, &asked, &key, reply.as_deref());
        env.new_string(v.to_string()).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
    }

    /// The app is paired (a pairing in the folder): the check and Stay connected have something to hold.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_StayNative_paired(
        mut env: JNIEnv,
        _this: JObject,
        arr: JObjectArray,
    ) -> jni::sys::jboolean {
        let d = dirs(&mut env, &arr);
        let ok = super::pick(&d).is_some_and(|dir| crate::client::saved_target(&dir).is_some());
        if ok { jni::sys::JNI_TRUE } else { jni::sys::JNI_FALSE }
    }
}


#[cfg(test)]
mod within_tests {
    use super::*;

    // The crash: a timeout made outside the runtime panicked before the work ran. Made inside, it runs and times out.
    #[test]
    fn a_timeout_is_made_inside_the_runtime() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        assert_eq!(within(&rt, Duration::from_secs(5), async { 7 }), Some(7));
        let slow = async { tokio::time::sleep(Duration::from_secs(5)).await };
        assert_eq!(within(&rt, Duration::from_millis(20), slow), None);
    }
}
