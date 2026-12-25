//! Push on a phone (docs/PUSH.md, "On the phone"): notices from the computer with the app closed.
//!
//! - **The token.** The system's push service gives the app a token (Android: Firebase Cloud Messaging, only in a
//!   build made with it, `lumenPush=fcm`; see `gen/android/app/build.gradle.kts`). The shell makes a key for each
//!   token and keeps both in `push.json` beside `pairing.json`, owner-only. Whenever the phone reaches its computer,
//!   and the person has "Notify me when Lumen is closed" on, it registers them (`push.register`); turning it off
//!   unregisters.
//! - **A push.** The system starts the app's push receiver with the sealed bytes, often in a process where no page and
//!   no connection exist. [`receive`] opens them with the key and gives the receiver what to show: the same title and
//!   body as the in-app notice (`words::notice`), the thread to open, and for a request Allow once and Deny. A
//!   take-down push gives the notice to take down. A push is not shown while this process is connected to the computer
//!   (the in-app notices have it then), nor twice.
//! - **Its keys** (round 9, `answer.rs`): Allow once where the whole command is shown, Deny, Reply, Mark done, Open;
//!   a press goes through `stay::act_now`, which uses a connection that is up or makes one, within eight seconds;
//!   when it cannot, the notice says to open Lumen Next.
//!
//! The parts that need Android (the receiver, posting the notice, the JNI calls) are in `MainActivity.kt`'s folder;
//! this file has none of Android's own code except the JNI entry points at its end.

#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::log::log;

/// The push token, its key and the person's switch, kept in `push.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    service: PushService,
    token: String,
    key: String,
    /// "Notify me when Lumen is closed": on until the person turns it off.
    #[serde(default = "yes")]
    on: bool,
    /// CRYPTO.md "Links": the key has crossed a classic (not post-quantum) link, or may have (a key from before round
    /// 20). The first registration over a post-quantum connection makes a new key; the computer drops the old one
    /// when the new registration replaces it.
    #[serde(default = "yes")]
    classic: bool,
}

fn yes() -> bool {
    true
}

/// A push receiver is in this build (the build was made with Firebase): told by `PushBackend.start`.
static BUILT: AtomicBool = AtomicBool::new(false);
/// The folder `pairing.json` is in, once the shell or a receiver has found it.
static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
/// Alerts shown here already, by push or by the in-app notices: never twice.
static SHOWN: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
const SHOWN_MOST: usize = 200;

fn file(dir: &Path) -> PathBuf {
    dir.join("push.json")
}

fn load(dir: &Path) -> Option<Saved> {
    serde_json::from_str(&std::fs::read_to_string(file(dir)).ok()?).ok()
}

fn save(dir: &Path, s: &Saved) {
    let tmp = dir.join("push.json.tmp");
    let write = || -> std::io::Result<()> {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        std::io::Write::write_all(&mut f, serde_json::to_string(s).expect("serializes").as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, file(dir))
    };
    if let Err(e) = write() {
        log(&format!("the push token could not be saved: {e}"));
    }
}

/// The first of the folders Android names that holds a pairing (Tauri's own data folder and `getFilesDir()`, in
/// case they differ), else the first.
fn pick_dir(dirs: &[String]) -> Option<PathBuf> {
    if let Some(d) = DIR.lock().unwrap().clone() {
        return Some(d);
    }
    let found = dirs.iter().map(PathBuf::from).find(|d| d.join("pairing.json").exists());
    let d = found.or_else(|| dirs.first().map(PathBuf::from))?;
    *DIR.lock().unwrap() = Some(d.clone());
    Some(d)
}

/// The shell's own folder, when it starts.
pub fn set_dir(dir: &Path) {
    *DIR.lock().unwrap() = Some(dir.to_path_buf());
}

fn remember(alert_id: &str) -> bool {
    let mut s = SHOWN.lock().unwrap();
    if s.iter().any(|x| x == alert_id) {
        return false;
    }
    s.push_back(alert_id.to_string());
    if s.len() > SHOWN_MOST {
        s.pop_front();
    }
    true
}

/// The same for a whole alert: also by its request or question, so Stay connected's check (whose alerts are its own)
/// and a push or the app's notice never show the same request twice.
pub fn first_showing_alert(a: &lumen_proto::Alert) -> bool {
    if let Some(p) = &a.pending_id
        && SHOWN.lock().unwrap().iter().any(|x| x == &format!("p:{p}"))
    {
        return false;
    }
    if !remember(&a.id) {
        return false;
    }
    if let Some(p) = &a.pending_id {
        remember(&format!("p:{p}"));
    }
    true
}

/// A system notice's number for an alert, the same every time (the take-down finds it by it).
fn notice_number(alert_id: &str) -> i32 {
    crate::stay::notice_number(alert_id)
}

/// The person's switch and what the build and the system allow, in a word: `on`, `off`, `not-built`.
pub fn state() -> &'static str {
    if !BUILT.load(Ordering::SeqCst) {
        return "not-built";
    }
    let dir = DIR.lock().unwrap().clone();
    match dir.and_then(|d| load(&d)) {
        Some(s) if !s.on => "off",
        _ => "on",
    }
}

/// The person turned the switch: kept, and the computer told when it is connected.
pub fn set_on(on: bool) -> &'static str {
    let Some(dir) = DIR.lock().unwrap().clone() else { return state() };
    if let Some(mut s) = load(&dir) {
        s.on = on;
        save(&dir, &s);
    } else if !on {
        // No token yet: kept as off for when one comes.
        save(&dir, &Saved { service: PushService::Fcm, token: String::new(), key: String::new(), on: false, classic: false });
    }
    log(&format!("Notify me when Lumen is closed: {}", if on { "on" } else { "off" }));
    connected();
    state()
}

/// The system gave a token (the first, or a new one in place of the old). A new token gets a new key.
pub fn token(dirs: &[String], token: String) {
    let Some(dir) = pick_dir(dirs) else { return };
    let old = load(&dir);
    if old.as_ref().is_some_and(|s| s.token == token) {
        return;
    }
    let on = old.as_ref().is_none_or(|s| s.on);
    save(&dir, &Saved { service: PushService::Fcm, token, key: lumen_client::push::new_key(), on, classic: false });
    log("the system gave a new push token");
    connected();
}

/// Connected to the computer (and at each change of the switch or the token): registers, or unregisters when the
/// person turned it off. Does nothing on an engine without push, in a build without a receiver, or before a token.
pub fn connected() {
    if !BUILT.load(Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async {
        // At pairing the client is handed over just after the snapshot is read.
        let mut client = None;
        for _ in 0..40 {
            client = crate::client::live_client().filter(|c| c.is_connected());
            if client.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let Some(c) = client else { return };
        let Some(dir) = DIR.lock().unwrap().clone() else { return };
        let Some(mut s) = load(&dir) else { return };
        let r = if s.on && !s.token.is_empty() {
            rekey(&dir, &mut s, c.pq() == Some(true));
            c.call::<PushRegister>(PushRegisterParams { service: s.service, token: s.token, key: s.key, live: crate::live_card::wants_push() }).await
        } else {
            c.call::<PushUnregister>(Empty {}).await
        };
        match r {
            Ok(m) => log(&format!(
                "push: {} with the computer{}",
                if m.registered { "registered" } else { "not registered" },
                if m.relay { "" } else { " (it has no relay set, so nothing can reach this phone yet)" }
            )),
            Err(e) => log(&format!("push: the computer did not take the registration: {e}")),
        }
    });
}

/// CRYPTO.md "Links": before a registration, a key that crossed a classic link is replaced when this connection is
/// post-quantum, so a recording of an older session opens no push from now on; a registration over a classic
/// connection (an older computer) marks the key as having crossed one.
fn rekey(dir: &Path, s: &mut Saved, pq: bool) {
    if pq && s.classic {
        s.key = lumen_client::push::new_key();
        s.classic = false;
        save(dir, s);
        log("push: a new key, sent over a post-quantum connection (the old one had crossed a classic one)");
    } else if !pq && !s.classic {
        s.classic = true;
        save(dir, s);
    }
}

/// What a push says to do, for the receiver: a notice to show, one to take down, or nothing (`None`).
pub fn receive(dirs: &[String], data: &str) -> Option<Value> {
    let dir = pick_dir(dirs)?;
    crate::log::set_dir(&dir);
    let s = load(&dir)?;
    let device_id = crate::client::saved_device(&dir)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
    let Some(msg) = lumen_client::push::open(&s.key, &device_id, data, now) else {
        log("a push came that this phone cannot open (another key, or more than a day old)");
        return None;
    };
    match msg {
        PushMessage::Alert { alert, agent, machine, .. } => {
            if crate::client::live_client().is_some_and(|c| c.is_connected()) {
                log(&format!("push for alert {}: the app is connected, its own notice has it", alert.id));
                return None;
            }
            if !first_showing_alert(&alert) {
                return None;
            }
            log(&format!("push for alert {} ({}): showing it", alert.id, alert.kind.as_str()));
            Some(show(&alert, &agent, &machine))
        }
        // LIVE.md (round 23): a computer's live set, whole.
        PushMessage::Live { live, .. } => crate::live_card::from_push(&dir, live),
        PushMessage::Gone { alert_id, thread_id, .. } => {
            log(&format!("push: alert {alert_id} no longer stands; taking its notice down"));
            Some(json!({ "cancel": { "id": notice_number(&alert_id), "tag": thread_id } }))
        }
    }
}

/// The notice a push shows, for `PushNotices.kt` (`stay::notice_json`: the in-app notice's words, what a locked screen
/// shows instead, its keys). A push carries no question's choices (the phone has no connection to read them): Reply
/// and Open.
pub fn show(alert: &lumen_proto::Alert, agent: &str, machine: &str) -> Value {
    crate::stay::notice_json(alert, agent, machine, None)
}

#[cfg(target_os = "android")]
mod android {
    //! Called by `PushNative.kt` and `MainActivity.kt`.
    use jni::{
        JNIEnv,
        objects::{JObject, JObjectArray, JString},
        sys::jstring,
    };

    fn dirs(env: &mut JNIEnv, arr: &JObjectArray) -> Vec<String> {
        let n = env.get_array_length(arr).unwrap_or(0);
        (0..n)
            .filter_map(|i| {
                let o = env.get_object_array_element(arr, i).ok()?;
                env.get_string(&JString::from(o)).ok().map(String::from)
            })
            .collect()
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_PushNative_setBuilt(_env: JNIEnv, _this: JObject) {
        super::BUILT.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_PushNative_token(
        mut env: JNIEnv,
        _this: JObject,
        arr: JObjectArray,
        token: JString,
    ) {
        let d = dirs(&mut env, &arr);
        if let Ok(t) = env.get_string(&token) {
            let t: String = t.into();
            if lumen_relay_link_token_ok(&t) {
                super::token(&d, t);
            }
        }
    }

    fn lumen_relay_link_token_ok(t: &str) -> bool {
        !t.is_empty() && t.len() <= 4096 && t.bytes().all(|b| b.is_ascii_graphic())
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_PushNative_receive(
        mut env: JNIEnv,
        _this: JObject,
        arr: JObjectArray,
        data: JString,
    ) -> jstring {
        let d = dirs(&mut env, &arr);
        let data: String = env.get_string(&data).map(String::from).unwrap_or_default();
        match super::receive(&d, &data) {
            Some(v) => env.new_string(v.to_string()).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut()),
            None => std::ptr::null_mut(),
        }
    }

    /// A notice posted from Rust was tapped (PushNotices.kt): open its thread, at its message box when its Reply
    /// had no words.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_MainActivity_nativePushTapped(
        mut env: JNIEnv,
        _this: JObject,
        thread: JString,
        reply: jni::sys::jboolean,
    ) {
        let t: String = env.get_string(&thread).map(String::from).unwrap_or_default();
        let t = (!t.is_empty() && crate::links::id_ok(&t)).then_some(t);
        let reply = reply != 0;
        std::thread::spawn(move || crate::notices::open_thread(t, reply));
    }

    /// A notice that is not about one thread was tapped: its place (`notices::open_place` checks it).
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_MainActivity_nativePlaceTapped(
        mut env: JNIEnv,
        _this: JObject,
        place: JString,
    ) {
        let p: String = env.get_string(&place).map(String::from).unwrap_or_default();
        if p.len() <= 200 {
            std::thread::spawn(move || crate::notices::open_place(&p));
        }
    }
}
