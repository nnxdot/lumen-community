//! Add-ons on a phone's notices (docs/ADDONS.md §3.1 `notify-action`, §4 `addon.notify`; round 19, lane
//! addons-phone).
//!
//! - **An add-on's own notice** (`addon.notify` from the engine): shown on Android through the same queue as every
//!   notice (`stay::post`), on a channel of its own ("From add-ons", so she can turn them all off in Android's
//!   settings), its subtext the add-on's name, and on a locked screen only "An add-on has something for you" (§1.5:
//!   nothing of what it says shows on a lock screen). Its keys are its own `notify-action` parts named in `actions`.
//! - **Keys on Lumen's own notices**: an active `notify-action` part whose `when` is `turn.failed` or `turn.finished`
//!   puts one key on a failure's or a finished run's notice, in the place of Open (a tap opens the thread anyway).
//!   Never on a request's or a question's notice: there the keys answer the agent, and nothing of an add-on sits
//!   beside Allow (§1.4). A key's title that reads as an answer ("Allow…", "Approve…", "Deny…") is not shown at all.
//! - **A press** runs the part's handler in the engine with `addon.call {id, handler, args}` and nothing else (§1.4:
//!   it can't answer a request). Its args carry the part, the `when` and, only when the add-on was granted
//!   `threads`, the thread's id (§1.5). Like every key it asks to unlock first (`PushNotices.kt`).
//! - **Who**: the parts come from `addons.list` (a guest's list is empty, and a guest's device shows none, §1.6),
//!   only parts that are active, enabled, on for this device and drawn for a phone or a Fold (§3.1 `on`). They are
//!   kept in `addon-keys.json` beside the pairing, so a notice shown by a push or the check, in a process with no
//!   connection yet, has them too.

#![cfg_attr(not(mobile), allow(dead_code))]

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

use lumen_proto::{Alert, AlertKind};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The device kinds this shell draws for (§3.1 `on`).
#[cfg(target_os = "android")]
const ON: &[&str] = &["phone", "fold", "all"];
#[cfg(not(target_os = "android"))]
const ON: &[&str] = &["computer", "all"];

/// A key's title, at most (Android cuts longer ones anyway).
pub const KEY_TITLE_MOST: usize = 24;
/// An add-on notice's title and body, at most.
pub const TITLE_MOST: usize = 80;
pub const BODY_MOST: usize = 600;
/// Keys on an add-on's own notice (Android shows three).
pub const KEYS_MOST: usize = 3;
/// How long a press may take (under the 10 s Android gives a receiver; `answer::ACT_TIME`).
pub const ACT_TIME: Duration = Duration::from_secs(8);
/// The file beside the pairing.
const FILE: &str = "addon-keys.json";
/// The notice channel of add-ons' own notices.
pub const CHANNEL: &str = "lumen-addons";

/// One `notify-action` part as a notice needs it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    pub addon: String,
    pub addon_name: String,
    pub part: String,
    pub title: String,
    pub when: String,
    pub handler: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The add-on may read threads: a press may carry the thread's id.
    #[serde(default)]
    pub threads: bool,
}

/// What an add-on's key acts on, carried in the key's own intent (`asked` in `PushNotices.kt`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pressed {
    pub addon: String,
    pub part: String,
    pub handler: String,
    pub when: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
}

#[derive(Default)]
struct St {
    parts: Vec<Part>,
    /// Add-ons this device shows notices for, by id: (name, may notify).
    addons: Vec<(String, String, bool)>,
    guest: bool,
    loaded: bool,
}

static ST: Mutex<St> = Mutex::new(St { parts: Vec::new(), addons: Vec::new(), guest: false, loaded: false });

fn st() -> std::sync::MutexGuard<'static, St> {
    ST.lock().unwrap_or_else(|p| p.into_inner())
}

// ------------------------------------------------------------------------------------------------------------------
// Reading the list

/// An id as ADDONS.md §3 has it: `[a-z0-9-]{1,40}`.
pub fn id_ok(s: &str) -> bool {
    (1..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Text from an add-on, made safe to show: no control characters but a line break, single spaces, at most `most`
/// characters (with "…").
pub fn clean(s: &str, most: usize, lines: bool) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in s.trim().chars() {
        let c = if c == '\n' && lines { '\n' } else if c.is_control() || c.is_whitespace() { ' ' } else { c };
        if c == ' ' {
            if space {
                continue;
            }
            space = true;
        } else {
            space = false;
        }
        out.push(c);
    }
    let out = out.trim().to_string();
    if out.chars().count() > most {
        let mut t: String = out.chars().take(most.saturating_sub(1)).collect();
        t.push('…');
        t
    } else {
        out
    }
}

/// A key's title as shown, or `None` when it would read as Lumen's own answer to an agent (§1.4: an add-on's key is
/// never mistaken for Allow or Deny).
pub fn key_title(title: &str) -> Option<String> {
    let t = clean(title, KEY_TITLE_MOST, false);
    let first: String = t.split(' ').next().unwrap_or("").chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    const ANSWERS: &[&str] = &["allow", "allowed", "approve", "approved", "accept", "deny", "denied", "reject", "always", "trust", "grant"];
    if t.is_empty() || ANSWERS.contains(&first.as_str()) {
        return None;
    }
    Some(t)
}

fn obj_str<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

/// Whether a part is drawn here: its `on` names this kind of device (absent: all).
fn on_here(part: &Value) -> bool {
    match part.get("on").and_then(Value::as_array) {
        None => true,
        Some(a) => a.iter().filter_map(Value::as_str).any(|d| ON.contains(&d)),
    }
}

/// Whether an add-on is on for this device: enabled, and not turned off for this device by id.
fn enabled_here(a: &Value, device: Option<&str>) -> bool {
    if a.get("enabled").and_then(Value::as_bool) != Some(true) {
        return false;
    }
    match (device, a.get("devices")) {
        // The engine gives each device as `{name, on}` (ADDONS.md §11); a bare bool is read too.
        (Some(d), Some(m)) => m.get(d).and_then(|x| x.get("on").and_then(Value::as_bool).or_else(|| x.as_bool())) != Some(false),
        _ => true,
    }
}

/// A permission is granted when it is there and not false/empty.
fn granted(a: &Value, k: &str) -> bool {
    match a.get("granted").and_then(|g| g.get(k)) {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::Array(x)) => !x.is_empty(),
        Some(_) => true,
    }
}

/// The `notify-action` parts and the add-ons that may notify, from `addons.list`'s reply. `manifest`: the add-on's
/// `addon.json` for a part whose info lacks `when` or `handler` (ADDONS.md §4's `AddonInfo` names neither).
pub fn read_list(list: &Value, device: Option<&str>, manifest: impl Fn(&str, &str) -> Option<Value>) -> (Vec<Part>, Vec<(String, String, bool)>) {
    let mut parts = vec![];
    let mut addons = vec![];
    let empty = vec![];
    for a in list.get("addons").and_then(Value::as_array).unwrap_or(&empty) {
        let (Some(id), Some(name)) = (obj_str(a, "id"), obj_str(a, "name")) else { continue };
        if !id_ok(id) || !enabled_here(a, device) {
            continue;
        }
        let name = clean(name, 40, false);
        addons.push((id.to_string(), name.clone(), granted(a, "notify")));
        let man = std::cell::OnceCell::new();
        for p in a.get("parts").and_then(Value::as_array).unwrap_or(&empty) {
            if obj_str(p, "kind") != Some("notify-action") || p.get("active").and_then(Value::as_bool) != Some(true) || !on_here(p) {
                continue;
            }
            let Some(pid) = obj_str(p, "id").filter(|p| id_ok(p)) else { continue };
            // From the manifest when the list doesn't say (one read per add-on).
            let from_man = || {
                man.get_or_init(|| manifest(id, obj_str(a, "hash").unwrap_or("")))
                    .as_ref()
                    .and_then(|m| m.get("parts")?.as_array()?.iter().find(|q| obj_str(q, "id") == Some(pid)).cloned())
            };
            let field = |k: &str| obj_str(p, k).map(str::to_string).or_else(|| from_man().and_then(|q| obj_str(&q, k).map(str::to_string)));
            let (Some(title), Some(when), Some(handler)) = (field("title"), field("when"), field("handler")) else { continue };
            let Some(title) = key_title(&title) else { continue };
            if !handler.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$') || handler.is_empty() || handler.len() > 64 {
                continue;
            }
            let m = p.get("match").cloned().or_else(|| from_man().and_then(|q| q.get("match").cloned()));
            parts.push(Part {
                addon: id.to_string(),
                addon_name: name.clone(),
                part: pid.to_string(),
                title,
                when,
                handler,
                project: m.as_ref().and_then(|m| obj_str(m, "project")).map(str::to_string),
                agent: m.as_ref().and_then(|m| obj_str(m, "agent")).map(str::to_string),
                threads: granted(a, "threads"),
            });
        }
    }
    (parts, addons)
}

/// Takes a new list (a connection's first look, or the `addons` event): kept in memory and beside the pairing.
pub fn take(parts: Vec<Part>, addons: Vec<(String, String, bool)>, guest: bool) {
    let mut s = st();
    // A guest's device shows no add-on (§1.6), whatever a list says.
    s.parts = if guest { vec![] } else { parts };
    s.addons = if guest { vec![] } else { addons };
    s.guest = guest;
    s.loaded = true;
    if let Some(dir) = crate::log::dir() {
        save(&dir, &s.parts, &s.addons);
    }
}

fn save(dir: &Path, parts: &[Part], addons: &[(String, String, bool)]) {
    let v = json!({ "parts": parts, "addons": addons });
    let _ = std::fs::write(dir.join(FILE), v.to_string());
}

/// In a process that hasn't heard a list yet (a push, the check): the one kept beside the pairing.
fn load_if_cold() {
    let mut s = st();
    if s.loaded {
        return;
    }
    let Some(dir) = crate::log::dir() else { return };
    s.loaded = true;
    let Ok(t) = std::fs::read_to_string(dir.join(FILE)) else { return };
    let Ok(v) = serde_json::from_str::<Value>(&t) else { return };
    s.parts = v.get("parts").cloned().and_then(|p| serde_json::from_value(p).ok()).unwrap_or_default();
    s.addons = v.get("addons").cloned().and_then(|p| serde_json::from_value(p).ok()).unwrap_or_default();
}

pub fn file(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// Reads the list through a connection and takes it. `guest`: this connection is a guest's.
pub async fn refresh(c: &lumen_client::Client, guest: bool) {
    if guest {
        return take(vec![], vec![], true);
    }
    let Ok(Ok(list)) = tokio::time::timeout(Duration::from_secs(5), c.call_value("addons.list", json!({}))).await else {
        // An engine before add-ons answers "unknown method": no add-ons.
        return;
    };
    // A phone's own device id (the add-on's per-device switch); a computer's list needs none.
    #[cfg(mobile)]
    let device = crate::log::dir().and_then(|d| crate::client::saved_device(&d));
    #[cfg(not(mobile))]
    let device: Option<String> = None;
    // Manifests are read only for parts whose info lacks a field; each read is bounded.
    let mut man: std::collections::HashMap<String, Value> = Default::default();
    for a in list.get("addons").and_then(Value::as_array).cloned().unwrap_or_default() {
        let needs = a.get("parts").and_then(Value::as_array).is_some_and(|ps| {
            ps.iter().any(|p| obj_str(p, "kind") == Some("notify-action") && (p.get("when").is_none() || p.get("handler").is_none()))
        });
        let (Some(id), Some(hash)) = (obj_str(&a, "id"), obj_str(&a, "hash")) else { continue };
        if !needs {
            continue;
        }
        let got = tokio::time::timeout(Duration::from_secs(5), c.call_value("addon.files", json!({ "id": id, "hash": hash }))).await;
        if let Ok(Ok(f)) = got
            && let Some(b64) = f.get("files").and_then(|f| f.get("addon.json")).and_then(Value::as_str)
            && let Some(bytes) = b64_decode(b64)
            && let Ok(m) = serde_json::from_slice::<Value>(&bytes)
        {
            man.insert(id.to_string(), m);
        }
    }
    let (parts, addons) = read_list(&list, device.as_deref(), |id, _| man.get(id).cloned());
    take(parts, addons, false);
}

/// `addon.files` gives standard base64; the tree's one reader is base64url's.
fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let u: String = s.trim().trim_end_matches('=').chars().map(|c| match c { '+' => '-', '/' => '_', c => c }).collect();
    lumen_proto::link::b64url_decode(&u)
}

// ------------------------------------------------------------------------------------------------------------------
// Keys on Lumen's own notices

/// The `when` an alert stands for, for an add-on's key: only what has ended (§1.4: never a request or a question).
pub fn when_of(kind: AlertKind) -> Option<&'static str> {
    match kind {
        AlertKind::Failure => Some("turn.failed"),
        AlertKind::Review | AlertKind::Finished => Some("turn.finished"),
        _ => None,
    }
}

/// The add-on key a notice of `a` carries, if any: the first part that matches it.
pub fn key_for(a: &Alert, parts: &[Part]) -> Option<(Value, Pressed)> {
    let when = when_of(a.kind)?;
    let p = parts.iter().find(|p| {
        p.when == when
            && p.agent.as_deref().is_none_or(|g| g == a.agent_id)
            && p.project.as_deref().is_none_or(|g| a.project_id.as_deref() == Some(g))
    })?;
    let pressed = Pressed {
        addon: p.addon.clone(),
        part: p.part.clone(),
        handler: p.handler.clone(),
        when: when.to_string(),
        thread: p.threads.then(|| a.thread_id.clone()),
    };
    let key = json!({
        "id": "x:0",
        "title": p.title,
        "reply": false,
        "asked": serde_json::to_string(&pressed).expect("serializes"),
    });
    Some((key, pressed))
}

/// Puts an add-on's key on an alert's notice (`stay::notice_json`), in Open's place. Nothing for a request or a
/// question.
pub fn add_alert_keys(v: &mut Value, a: &Alert) {
    load_if_cold();
    let parts = st().parts.clone();
    let Some((key, _)) = key_for(a, &parts) else { return };
    for k in ["keys", "keysNoAllow"] {
        if let Some(arr) = v["show"].get_mut(k).and_then(Value::as_array_mut) {
            arr.retain(|x| x.get("id").and_then(Value::as_str) != Some("open"));
            if arr.len() < KEYS_MOST {
                arr.push(key.clone());
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------------------------
// An add-on's own notice

/// A notice's number for an add-on's notice: the same for the same words, so a second connection that heard it
/// replaces it rather than adding one.
fn number(parts: &[&str]) -> i32 {
    let d = parts.iter().flat_map(|p| p.bytes().chain([0u8])).fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    (d & 0x3fff_ffff) as i32
}

/// The notice for an `addon.notify` event, for `PushNotices.kt`, or `None` when this device shows none: the add-on
/// isn't known here, isn't on for this device, wasn't granted `notify`, or this is a guest's device.
pub fn notice_json(data: &Value, machine: &str) -> Option<Value> {
    load_if_cold();
    let s = st();
    if s.guest {
        return None;
    }
    let id = obj_str(data, "addonId").filter(|i| id_ok(i))?;
    let (_, name, may) = s.addons.iter().find(|a| a.0 == id)?;
    if !may {
        return None;
    }
    let title = clean(obj_str(data, "title").unwrap_or(""), TITLE_MOST, false);
    let body = clean(obj_str(data, "body").unwrap_or(""), BODY_MOST, true);
    if title.is_empty() && body.is_empty() {
        return None;
    }
    let thread = obj_str(data, "threadId").filter(|t| crate::links::id_ok(t)).map(str::to_string);
    let mut keys = vec![];
    let empty = vec![];
    for (i, act) in data.get("actions").and_then(Value::as_array).unwrap_or(&empty).iter().enumerate() {
        if keys.len() >= KEYS_MOST {
            break;
        }
        let Some(pid) = obj_str(act, "partId") else { continue };
        // Only its own parts, active here; the title the event gives is taken only as a key's title would be.
        let Some(p) = s.parts.iter().find(|p| p.addon == id && p.part == pid) else { continue };
        let Some(t) = obj_str(act, "title").and_then(key_title).or_else(|| Some(p.title.clone())) else { continue };
        let pressed = Pressed {
            addon: p.addon.clone(),
            part: p.part.clone(),
            handler: p.handler.clone(),
            when: "notify".into(),
            thread: if p.threads { thread.clone() } else { None },
        };
        keys.push(json!({ "id": format!("x:{i}"), "title": t, "reply": false, "asked": serde_json::to_string(&pressed).expect("serializes") }));
    }
    let n = number(&[id, &title, &body, thread.as_deref().unwrap_or("")]);
    let w = crate::words_addons::notice(name, machine);
    Some(json!({
        "show": {
            "id": n,
            "tag": format!("lumen-addon:{id}"),
            "title": if title.is_empty() { name.clone() } else { title },
            "body": body,
            "publicTitle": crate::words::APP,
            "publicBody": crate::words_addons::LOCKED,
            "machine": w,
            "thread": thread.clone().unwrap_or_default(),
            "keys": keys.clone(),
            "keysNoAllow": keys,
            "asked": "",
            "openToAnswer": crate::words_addons::UNREACHABLE,
            "channel": crate::words_addons::CHANNEL_NAME,
            "channelText": crate::words_addons::CHANNEL_TEXT,
            "channelId": CHANNEL,
        }
    }))
}

// ------------------------------------------------------------------------------------------------------------------
// A press

/// What a pressed add-on key carries, read back from its intent; `None` for anything that is not one (a forged or
/// broken intent opens the app instead).
pub fn read_pressed(s: &str) -> Option<Pressed> {
    if s.len() > 2048 {
        return None;
    }
    let p: Pressed = serde_json::from_str(s).ok()?;
    let ok = id_ok(&p.addon)
        && id_ok(&p.part)
        && !p.handler.is_empty()
        && p.handler.len() <= 64
        && p.handler.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        && ["turn.failed", "turn.finished", "notify"].contains(&p.when.as_str())
        && p.thread.as_deref().is_none_or(crate::links::id_ok);
    ok.then_some(p)
}

/// The one engine call a press makes. Never `pending.answer`, `thread.send` or anything that answers or changes
/// access (§1.4): the add-on's own logic decides what happens, under its grants.
pub fn call_for(p: &Pressed) -> (&'static str, Value) {
    let mut args = json!({ "part": p.part, "when": p.when, "from": "notice" });
    if let Some(t) = &p.thread {
        args["threadId"] = json!(t);
    }
    ("addon.call", json!({ "id": p.addon, "handler": p.handler, "args": args }))
}

/// Runs a press through `c`: `done`, or what went wrong in words.
pub async fn act(c: &lumen_client::Client, p: &Pressed) -> Value {
    let (m, params) = call_for(p);
    match tokio::time::timeout(ACT_TIME, c.call_value(m, params)).await {
        Ok(Ok(_)) => json!({ "outcome": "done" }),
        Ok(Err(lumen_client::Error::Api { message, .. })) => json!({ "outcome": "refused", "words": crate::words_addons::refused(&message) }),
        _ => json!({ "outcome": "unreachable", "words": crate::words_addons::UNREACHABLE }),
    }
}

// ------------------------------------------------------------------------------------------------------------------
// What the connections hear

/// An event a connection heard that is not one `lumen-proto` names yet (core's `addons` and `addon.notify`; at the
/// merge, the typed events take their place here). Returns a notice to post, if any.
pub fn heard(event: &str, data: &Value, machine: &str) -> Heard {
    match event {
        "addons" => Heard::Reread,
        "addon.notify" => notice_json(data, machine).map(Heard::Show).unwrap_or(Heard::Nothing),
        _ => Heard::Nothing,
    }
}

pub enum Heard {
    Nothing,
    Reread,
    Show(Value),
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_proto::AlertKind;

    /// The tests that take a list share the one kept in memory.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    fn one() -> std::sync::MutexGuard<'static, ()> {
        ONE.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn list() -> Value {
        json!({ "addons": [
            {
                "id": "ci", "name": "CI", "version": "1.0.0", "origin": "mine", "hash": "h1", "enabled": true,
                "devices": {}, "granted": { "notify": true, "threads": "read" }, "asked": {},
                "parts": [
                    { "kind": "notify-action", "id": "rerun", "on": ["all"], "title": "Run tests", "active": true, "when": "turn.failed", "handler": "rerun" },
                    { "kind": "notify-action", "id": "ok", "on": ["phone"], "title": "Allow deploy", "active": true, "when": "turn.finished", "handler": "ok" },
                    { "kind": "notify-action", "id": "off", "on": ["all"], "title": "Later", "active": false, "why": "needs commands", "when": "turn.finished", "handler": "off" },
                    { "kind": "notify-action", "id": "ask", "on": ["all"], "title": "Look", "active": true, "when": "request.waiting", "handler": "look" },
                    { "kind": "pane", "id": "p", "on": ["all"], "title": "Pane", "active": true }
                ]
            },
            {
                "id": "shared", "name": "Shared one", "origin": "imported", "hash": "h2", "enabled": true,
                "granted": {}, "parts": [ { "kind": "notify-action", "id": "go", "title": "Go", "active": false, "why": "screens only" } ]
            },
            {
                "id": "nophone", "name": "Off here", "hash": "h3", "enabled": true, "devices": { "dev-1": false },
                "granted": { "notify": true }, "parts": [ { "kind": "notify-action", "id": "x", "title": "X", "active": true, "when": "turn.failed", "handler": "x" } ]
            },
            {
                "id": "terse", "name": "Terse", "hash": "h4", "enabled": true, "granted": { "notify": true },
                "parts": [ { "kind": "notify-action", "id": "t", "on": ["phone"], "title": "Tell me", "active": true } ]
            }
        ]})
    }

    fn manifest(id: &str, _hash: &str) -> Option<Value> {
        (id == "terse").then(|| json!({ "parts": [ { "kind": "notify-action", "id": "t", "title": "Tell me", "when": "turn.failed", "handler": "tell", "match": { "agent": "codex" } } ] }))
    }

    fn alert(kind: AlertKind) -> Alert {
        Alert {
            id: "al-1".into(),
            thread_id: "t-1".into(),
            kind,
            at: 5,
            title: "Fix the build".into(),
            agent_id: "claude".into(),
            project_id: Some("p-1".into()),
            pending_id: matches!(kind, AlertKind::Request | AlertKind::Question).then(|| "q-1".to_string()),
            tool: None,
            command: Some("npm test".into()),
            cwd: None,
            path: None,
            url: None,
            detail: Some("secret detail".into()),
            exit_code: None,
            files: None,
            bot_id: None,
            bot_name: None,
            pct: None,
            addon: None,
        }
    }

    #[test]
    fn the_parts_a_phone_offers_are_active_on_for_it_and_never_read_as_an_answer() {
        let (parts, addons) = read_list(&list(), Some("dev-1"), manifest);
        let ids: Vec<&str> = parts.iter().map(|p| p.part.as_str()).collect();
        // "ok" reads as an answer ("Allow deploy"): never shown. "off" is inactive, "go" too (screens only).
        assert!(!ids.contains(&"ok") && !ids.contains(&"off") && !ids.contains(&"go"), "{ids:?}");
        // An add-on turned off for this device by id shows nothing.
        assert!(!parts.iter().any(|p| p.addon == "nophone") && !addons.iter().any(|a| a.0 == "nophone"));
        assert!(ids.contains(&"rerun"));
        // A field the list lacks comes from the manifest (on a phone, where "t" is drawn).
        if cfg!(target_os = "android") {
            let t = parts.iter().find(|p| p.part == "t").unwrap();
            assert_eq!((t.when.as_str(), t.handler.as_str(), t.agent.as_deref()), ("turn.failed", "tell", Some("codex")));
        }
    }

    #[test]
    fn safety_4_an_addon_key_never_sits_on_a_request_or_a_question() {
        let (parts, _) = read_list(&list(), None, manifest);
        for k in [AlertKind::Request, AlertKind::Question] {
            assert!(key_for(&alert(k), &parts).is_none(), "{k:?}");
        }
        // A part asking for request.waiting is kept, but no alert ever carries it.
        assert!(parts.iter().any(|p| p.when == "request.waiting"));
        let (k, p) = key_for(&alert(AlertKind::Failure), &parts).unwrap();
        assert_eq!((k["title"].as_str(), p.handler.as_str()), (Some("Run tests"), "rerun"));
        assert!(key_for(&alert(AlertKind::Review), &parts).is_none(), "no turn.finished part is active here");
    }

    #[test]
    fn safety_4_a_press_only_calls_the_addon_s_own_logic() {
        let p = Pressed { addon: "ci".into(), part: "rerun".into(), handler: "rerun".into(), when: "turn.failed".into(), thread: Some("t-1".into()) };
        let (m, v) = call_for(&p);
        assert_eq!(m, "addon.call");
        assert_eq!(v["id"], "ci");
        assert_eq!(v["handler"], "rerun");
        let s = v.to_string();
        for never in ["pending", "decision", "allow", "scope", "access", "sendId"] {
            assert!(!s.contains(never), "{never} in {s}");
        }
        // A forged or broken intent is not a press at all.
        assert!(read_pressed(r#"{"addon":"ci","part":"rerun","handler":"rerun();x","when":"turn.failed"}"#).is_none());
        assert!(read_pressed(r#"{"addon":"../ci","part":"rerun","handler":"rerun","when":"turn.failed"}"#).is_none());
        assert!(read_pressed(r#"{"addon":"ci","part":"rerun","handler":"rerun","when":"request.waiting"}"#).is_none());
        assert!(read_pressed(&serde_json::to_string(&p).unwrap()).is_some());
    }

    #[test]
    fn safety_4_an_answer_s_words_are_never_a_key() {
        for t in ["Allow", "allow once", "Approve all", "DENY", "Always allow", "Trust this", "  Accept "] {
            assert!(key_title(t).is_none(), "{t}");
        }
        assert_eq!(key_title("Run tests").as_deref(), Some("Run tests"));
        assert_eq!(key_title("Open the deploy log in full please").map(|t| t.chars().count()), Some(KEY_TITLE_MOST));
    }

    #[test]
    fn safety_5_a_press_carries_the_thread_only_when_threads_are_granted_and_never_what_the_alert_said() {
        let (mut parts, _) = read_list(&list(), None, manifest);
        let (k, p) = key_for(&alert(AlertKind::Failure), &parts).unwrap();
        assert_eq!(p.thread.as_deref(), Some("t-1"));
        let s = k.to_string();
        for never in ["npm test", "secret detail", "Fix the build"] {
            assert!(!s.contains(never), "{never} reached the add-on's key");
        }
        parts.iter_mut().for_each(|p| p.threads = false);
        let (_, p) = key_for(&alert(AlertKind::Failure), &parts).unwrap();
        assert_eq!(p.thread, None);
    }

    #[test]
    fn safety_5_an_addon_s_notice_shows_nothing_on_a_locked_screen() {
        let _one = one();
        let (parts, addons) = read_list(&list(), None, manifest);
        take(parts, addons, false);
        let v = notice_json(&json!({ "addonId": "ci", "title": "Deploy failed", "body": "token abc123 in the log", "threadId": "t-1", "actions": [{ "partId": "rerun", "title": "Run tests" }] }), "Mac mini").unwrap();
        let s = &v["show"];
        assert_eq!(s["publicTitle"], crate::words::APP);
        let public = format!("{} {}", s["publicTitle"], s["publicBody"]);
        for never in ["Deploy", "abc123", "CI"] {
            assert!(!public.contains(never), "{never} on a lock screen");
        }
        assert_eq!(s["channelId"], CHANNEL);
        assert_eq!(s["keys"][0]["title"], "Run tests");
        assert!(s["machine"].as_str().unwrap().contains("CI"), "the add-on is named as its sender");
    }

    #[test]
    fn safety_6_a_guest_s_device_shows_no_addon() {
        let _one = one();
        let (parts, addons) = read_list(&list(), None, manifest);
        take(parts, addons, true);
        assert!(notice_json(&json!({ "addonId": "ci", "title": "Hi", "body": "x" }), "Mac").is_none());
        let mut v = json!({ "show": { "keys": [{ "id": "reply" }, { "id": "done" }, { "id": "open" }], "keysNoAllow": [] } });
        add_alert_keys(&mut v, &alert(AlertKind::Failure));
        assert_eq!(v["show"]["keys"][2]["id"], "open", "no add-on key for a guest");
        let (parts, addons) = read_list(&list(), None, manifest);
        take(parts, addons, false);
    }

    #[test]
    fn safety_7_an_addon_without_notify_or_a_part_not_granted_shows_nothing() {
        let _one = one();
        let (parts, mut addons) = read_list(&list(), None, manifest);
        addons.iter_mut().for_each(|a| a.2 = false);
        take(parts, addons, false);
        assert!(notice_json(&json!({ "addonId": "ci", "title": "Hi" }), "Mac").is_none());
        // An imported add-on's inactive part is never a key, even when an event names it.
        let (parts, addons) = read_list(&list(), None, manifest);
        take(parts, addons, false);
        let v = notice_json(&json!({ "addonId": "ci", "title": "Hi", "actions": [{ "partId": "off" }, { "partId": "nope" }] }), "Mac").unwrap();
        assert_eq!(v["show"]["keys"].as_array().unwrap().len(), 0);
        assert!(notice_json(&json!({ "addonId": "shared", "title": "Hi" }), "Mac").is_none(), "no notify granted");
    }

    #[test]
    fn an_alert_s_notice_takes_the_key_in_open_s_place() {
        let _one = one();
        let (parts, addons) = read_list(&list(), None, manifest);
        take(parts, addons, false);
        let mut v = json!({ "show": { "keys": [{ "id": "reply" }, { "id": "done" }, { "id": "open" }], "keysNoAllow": [{ "id": "reply" }, { "id": "done" }, { "id": "open" }] } });
        add_alert_keys(&mut v, &alert(AlertKind::Failure));
        let ids: Vec<&str> = v["show"]["keys"].as_array().unwrap().iter().map(|k| k["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["reply", "done", "x:0"]);
        assert!(read_pressed(v["show"]["keys"][2]["asked"].as_str().unwrap()).is_some());
    }

    #[test]
    fn an_addon_s_words_are_cleaned_and_cut() {
        assert_eq!(clean("a\u{7}  b\n\nc", 40, false), "a b c");
        assert_eq!(clean("a\nb", 40, true), "a\nb");
        assert_eq!(clean(&"x".repeat(100), 10, false).chars().count(), 10);
    }
}
