//! Notifications, on a computer and on a phone (docs/NOTIFY.md, "The shell's part").
//!
//! The engine decides what is worth a notice and sends it once as an `alert`. This decides whether to show it here
//! and now, and shows it with the system's own notifications:
//! - not while the app is in front, and never for the thread on screen;
//! - only while it still stands: the thread's attention is still that kind (for a request or a question, the same
//!   pending), and the thread is not done or snoozed. A `shell` that ends it takes the shown notice back where the
//!   system lets an app (a Mac, Android);
//! - several within [`GATHER`] are one notice;
//! - a request's notice offers Allow once and Deny, answered through the shell's own connection, so the window need
//!   not open. Tapping a notice opens its thread.
//!
//! It also keeps what the tray, the window's title and the badge show: what needs you and how many agents work. All
//! of it runs on events only: the one timer is [`GATHER`]'s, and only after an alert.

use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::Duration,
};

use lumen_proto::*;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::{bridge::Bridge, log::log, words};

/// How long the shell waits after an alert for others, so that several at once are one notice.
const GATHER: Duration = Duration::from_millis(1200);
/// Notices kept to be answered or taken back; the oldest go first.
const SHOWN_MOST: usize = 64;
/// Threads the tray lists by name.
pub const LISTED: usize = 9;

/// A thread as the notices need it.
#[derive(Debug, Clone)]
pub(crate) struct Lite {
    title: String,
    kind: AttentionKind,
    pending: Option<Id>,
    at: Time,
    done: bool,
    snoozed: bool,
    working: bool,
}

impl Lite {
    pub(crate) fn of(s: &ThreadShell) -> Lite {
        Lite {
            title: s.title.clone(),
            kind: s.attention.kind,
            pending: s.attention.pending_id.clone(),
            at: s.attention.at,
            done: s.done,
            snoozed: s.snoozed_until.is_some(),
            working: s.run == RunState::Working,
        }
    }
    fn needs_you(&self) -> bool {
        !self.done && !self.snoozed && matches!(self.kind, AttentionKind::Request | AttentionKind::Question)
    }
}

/// What the tray, the title and the badge show. Compared before anything is redrawn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Summary {
    /// What needs you, newest first: (thread, its title).
    pub needs: Vec<(Id, String)>,
    pub working: usize,
    pub paused: bool,
}

/// A notice on screen: its key with the system, and the alerts it shows.
#[derive(Debug, Clone)]
struct Shown {
    key: String,
    alerts: Vec<Alert>,
    /// One alert's notice: what its keys act on (answer.rs).
    asked: Option<crate::answer::Asked>,
}

#[derive(Default)]
struct St {
    threads: HashMap<Id, Lite>,
    agents: HashMap<String, String>,
    settings: AlertSettings,
    /// The thread on screen, as the UI last said.
    viewing: Option<Id>,
    /// On a phone: the app is in front.
    front_phone: bool,
    gathering: Vec<Alert>,
    gather_timer: bool,
    shown: Vec<Shown>,
    next_key: u32,
    summary: Option<Summary>,
    /// A notice was tapped and the UI has not taken the thread yet: `Some(None)` is the Inbox.
    open: Option<Option<Id>>,
    /// A notice that is not an alert was tapped: the place it opens (`stay::PLACE_JOIN`, `settings:agents:<id>`).
    place: Option<String>,
    /// NOTIFY.md, round 9: a phone asking to join, an agent's sign-in that stopped (heard.rs).
    heard: crate::heard::Heard,
    /// Those notices on screen: their key and the place each opens.
    extras: Vec<(String, String, String)>,
    /// Round 19 (addons-phone): this connection is a guest's (no add-on shows).
    guest: bool,
}

static APP: OnceLock<AppHandle> = OnceLock::new();
static ST: OnceLock<Mutex<St>> = OnceLock::new();

fn st() -> std::sync::MutexGuard<'static, St> {
    ST.get_or_init(Default::default).lock().unwrap_or_else(|p| p.into_inner())
}

/// At setup: the app, and the system's notifications made ready.
pub fn init(app: &AppHandle) {
    let _ = APP.set(app.clone());
    st().front_phone = true;
    crate::sys_notify::init(app);
}

pub(crate) fn app() -> Option<&'static AppHandle> {
    APP.get()
}

/// The engine's snapshot, at every connection: what the notices know starts again from it.
pub fn reset(snap: &Snapshot) {
    {
        let mut s = st();
        s.threads = snap.threads.iter().map(|t| (t.id.clone(), Lite::of(t))).collect();
        s.agents = snap.agents.iter().map(|a| (a.id.clone(), a.name.clone())).collect();
        s.guest = snap.guest.is_some();
        s.heard.agents(&snap.agents);
    }
    refresh();
    refresh_addons();
    // On a phone: Android 13 and newer ask the person once whether Lumen Next may show notices; asked the first time
    // the phone reaches its computer in front, so the question comes with a reason in view.
    #[cfg(mobile)]
    {
        static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if st().front_phone && !ASKED.swap(true, std::sync::atomic::Ordering::SeqCst) {
            if let Some(app) = app().cloned() {
                std::thread::spawn(move || crate::sys_notify::ask(&app));
            }
        }
    }
    // PUSH.md: registers this phone's push token with the computer, when it has one and the person wants it.
    #[cfg(mobile)]
    if snap.engine.features.iter().any(|f| f == FEATURE_PUSH) {
        crate::push::connected();
    }
    // The person's choices, for the tray's Pause. An engine without alerts has none: the defaults stand.
    if snap.engine.features.iter().any(|f| f == FEATURE_ALERTS) {
        tauri::async_runtime::spawn(async {
            match call("alerts.get", json!({})).await {
                Ok(v) => {
                    if let Ok(r) = serde_json::from_value::<AlertsReply>(v) {
                        st().settings = r.settings;
                        refresh();
                    }
                }
                Err(e) => log(&format!("the notification settings could not be read: {e}")),
            }
        });
    }
}

/// Every event the shell's own connection hears.
pub fn event(ev: &Event) {
    match ev {
        Event::Shell(s) => {
            let t = &s.thread;
            let gone = {
                let mut st = st();
                st.threads.insert(t.id.clone(), Lite::of(t));
                take_back(&mut st, |a| !stands(a, Some(&Lite::of(t))) && a.thread_id == t.id)
            };
            remove(gone);
            refresh();
        }
        Event::ShellGone(g) => {
            let gone = {
                let mut st = st();
                st.threads.remove(&g.id);
                take_back(&mut st, |a| a.thread_id == g.id)
            };
            remove(gone);
            refresh();
        }
        Event::Agents(a) => {
            st().agents = a.agents.iter().map(|a| (a.id.clone(), a.name.clone())).collect();
            extras(ev);
        }
        Event::Account(_) => extras(ev),
        Event::Alerts(a) => {
            st().settings = a.settings.clone();
            refresh();
        }
        Event::Alert(a) => consider(a.alert.clone()),
        // Round 19 (addons-phone): add-ons' notices, and their list changed.
        // Joined at merge: core's typed events.
        Event::Addons(_) => addon_heard("addons", &serde_json::Value::Null),
        Event::AddonNotify(n) => addon_heard("addon.notify", &serde_json::to_value(n).unwrap_or_default()),
        _ => {}
    }
}

fn addon_heard(event: &str, data: &serde_json::Value) {
    match crate::addon_phone::heard(event, data, &machine_name()) {
        crate::addon_phone::Heard::Show(v) => {
            if held_back_now() {
                return;
            }
            #[cfg(target_os = "android")]
            crate::stay::post(v);
            // A computer: the add-on's words, no keys (round 19 builds the phone's).
            #[cfg(not(target_os = "android"))]
            if let Some(app) = app() {
                let s = &v["show"];
                let (t, b) = (s["title"].as_str().unwrap_or(""), s["body"].as_str().unwrap_or(""));
                let thread = s["thread"].as_str().filter(|t| !t.is_empty());
                let k = next_key();
                crate::sys_notify::show(app, &k, (t, b), (words::APP, crate::words_addons::LOCKED), &[], thread);
            }
        }
        crate::addon_phone::Heard::Reread => refresh_addons(),
        crate::addon_phone::Heard::Nothing => {}
    }
}

/// Paused notices and the quiet hours hold an add-on's notice as they hold an alert's.
fn held_back_now() -> bool {
    let st = st();
    st.settings.paused
}

/// Reads the add-ons' list through the shell's connection (a connection's first look, the `addons` event).
fn refresh_addons() {
    let Some(c) = client() else { return };
    let guest = st().guest;
    tauri::async_runtime::spawn(async move { crate::addon_phone::refresh(&c, guest).await });
}

/// Whether an alert still stands against its thread as it is now.
pub(crate) fn stands(a: &Alert, t: Option<&Lite>) -> bool {
    // BOTS.md: an agent's limit is about no thread.
    if a.kind == AlertKind::Limit {
        return true;
    }
    let Some(t) = t else { return false };
    if t.done || t.snoozed {
        return false;
    }
    let kind = match a.kind {
        AlertKind::Request => AttentionKind::Request,
        AlertKind::Question => AttentionKind::Question,
        AlertKind::Failure => AttentionKind::Failure,
        AlertKind::Review => AttentionKind::Review,
        // BOTS.md: a bot tells of a run that finished with nothing to review, and of an agent's limit (no thread).
        AlertKind::Finished => AttentionKind::Finished,
        AlertKind::Limit => return true,
        // TOOLS.md: an agent's note stands whatever the thread does next.
        AlertKind::Note => return true,
        AlertKind::Unknown => return false,
    };
    if t.kind != kind {
        return false;
    }
    match a.kind {
        AlertKind::Request | AlertKind::Question => t.pending == a.pending_id,
        _ => t.at == a.at,
    }
}

/// Takes the shown notices whose every alert `gone` says is gone out of the list, and gives their keys.
fn take_back(st: &mut St, gone: impl Fn(&Alert) -> bool) -> Vec<String> {
    let mut keys = Vec::new();
    st.shown.retain(|s| {
        let all = s.alerts.iter().all(&gone);
        if all {
            keys.push(s.key.clone());
        }
        !all
    });
    st.gathering.retain(|a| !gone(a));
    keys
}

fn remove(keys: Vec<String>) {
    if keys.is_empty() {
        return;
    }
    log(&format!("taking back {} notice(s) that no longer stand", keys.len()));
    // Android: an alert's own notice was posted by PushNotices.kt (stay.rs), and is taken down there.
    #[cfg(target_os = "android")]
    for k in &keys {
        if let Some(a) = k.strip_prefix("lumen-alert:").and_then(|r| r.split_once('/')) {
            crate::stay::post(crate::stay::cancel_json(a.1, a.0));
        }
    }
    #[cfg(target_os = "android")]
    let keys: Vec<String> = keys.into_iter().filter(|k| !k.starts_with("lumen-alert:")).collect();
    if let Some(app) = app()
        && !keys.is_empty()
    {
        crate::sys_notify::remove(app, &keys);
    }
}

/// NOTIFY.md, round 9: a phone asking to join, an agent's sign-in that stopped. Not while the app is in front (its
/// own Account card and toast say it there).
fn extras(ev: &Event) {
    let machine = machine_name();
    let (show, gone) = {
        let mut s = st();
        crate::stay::extras(&mut s.heard, ev, &machine)
    };
    for id in gone {
        let key = format!("lumen-extra-{}", crate::stay::notice_number(&id));
        let had = {
            let mut s = st();
            let n = s.extras.len();
            s.extras.retain(|e| e.0 != key);
            n != s.extras.len()
        };
        if had {
            #[cfg(target_os = "android")]
            crate::stay::post(crate::stay::cancel_extra_json(&id));
            #[cfg(not(target_os = "android"))]
            if let Some(app) = app() {
                crate::sys_notify::remove(app, &[key]);
            }
        }
    }
    for v in show {
        let sh = &v["show"];
        let front = {
            #[cfg(desktop)]
            {
                app().map(crate::window::seen).unwrap_or_default().focused
            }
            #[cfg(mobile)]
            {
                st().front_phone
            }
        };
        let num = sh["id"].as_i64().unwrap_or_default();
        if front {
            log(&format!("notice {num} not shown: the app is in front"));
            continue;
        }
        let key = format!("lumen-extra-{num}");
        let place = sh["place"].as_str().unwrap_or_default().to_string();
        log(&format!("showing notice {key} (opens {})", place.split(':').take(2).collect::<Vec<_>>().join(" ")));
        st().extras.push((key.clone(), place, sh["title"].as_str().unwrap_or_default().to_string()));
        #[cfg(target_os = "android")]
        crate::stay::post(v.clone());
        #[cfg(not(target_os = "android"))]
        if let Some(app) = app() {
            let t = sh["title"].as_str().unwrap_or_default();
            let b = sh["body"].as_str().unwrap_or_default();
            let l = sh["publicBody"].as_str().unwrap_or_default();
            crate::sys_notify::show(app, &key, (t, b), (words::APP, l), &[], None);
        }
    }
}

/// The computer's name for a notice's subtext: the paired one on a phone, this one on a computer.
fn machine_name() -> String {
    #[cfg(mobile)]
    {
        crate::client::machine_name().unwrap_or_default()
    }
    #[cfg(desktop)]
    {
        gethostname::gethostname().to_string_lossy().split('.').next().unwrap_or_default().to_string()
    }
}

/// Why an alert is not shown now, if it is not.
fn held_back(a: &Alert) -> Option<&'static str> {
    let viewing = st().viewing.clone();
    let looking = viewing.as_deref() == Some(a.thread_id.as_str());
    #[cfg(desktop)]
    {
        let w = app().map(crate::window::seen).unwrap_or_default();
        if w.focused {
            return Some("the app is in front");
        }
        if looking && w.visible {
            return Some("its thread is on screen");
        }
    }
    #[cfg(mobile)]
    {
        let _ = looking;
        if st().front_phone {
            return Some("the app is in front");
        }
    }
    None
}

fn consider(a: Alert) {
    let standing = {
        let st = st();
        stands(&a, st.threads.get(&a.thread_id))
    };
    if !standing {
        log(&format!("alert {} ({}) no longer stands; not shown", a.id, a.kind.as_str()));
        return;
    }
    if let Some(why) = held_back(&a) {
        log(&format!("alert {} ({}) not shown: {why}", a.id, a.kind.as_str()));
        return;
    }
    // PUSH.md: a push showed it already, while the app was not connected.
    #[cfg(mobile)]
    if !crate::push::first_showing_alert(&a) {
        log(&format!("alert {} ({}) not shown: a push showed it already", a.id, a.kind.as_str()));
        return;
    }
    log(&format!("alert {} ({}) for thread {}: gathering", a.id, a.kind.as_str(), a.thread_id));
    let start = {
        let mut st = st();
        st.gathering.retain(|x| x.thread_id != a.thread_id);
        st.gathering.push(a);
        !std::mem::replace(&mut st.gather_timer, true)
    };
    if start {
        tauri::async_runtime::spawn(async {
            tokio::time::sleep(GATHER).await;
            flush().await;
        });
    }
}

/// Shows what was gathered: one notice for one, one for several.
async fn flush() {
    let (alerts, agents) = {
        let mut st = st();
        st.gather_timer = false;
        let all = std::mem::take(&mut st.gathering);
        let alerts: Vec<Alert> = all.into_iter().filter(|a| stands(a, st.threads.get(&a.thread_id))).collect();
        (alerts, st.agents.clone())
    };
    if alerts.is_empty() {
        return;
    }
    let Some(app) = app() else { return };
    let name = |id: &str| agents.get(id).cloned().unwrap_or_else(|| id.to_string());
    if let [a] = alerts.as_slice() {
        // A question's choices, read without opening its thread (pending.get), so they can be keys.
        let q = match (a.kind, a.pending_id.as_deref(), client()) {
            (AlertKind::Question, Some(p), Some(c)) => crate::answer::question(&c, p).await,
            _ => None,
        };
        let surface = if cfg!(target_os = "android") { crate::answer::Surface::Android } else { crate::answer::Surface::Desktop };
        let (keys, asked) = crate::answer::keys(a, q.as_ref(), surface, true);
        // Android: the alert's notice is PushNotices.kt's (stay.rs), with its keys; one key per alert.
        #[cfg(target_os = "android")]
        let key = format!("lumen-alert:{}/{}", a.thread_id, a.id);
        #[cfg(not(target_os = "android"))]
        let key = next_key();
        {
            let mut st = st();
            st.shown.push(Shown { key: key.clone(), alerts: vec![a.clone()], asked: Some(asked.clone()) });
            if st.shown.len() > SHOWN_MOST {
                st.shown.remove(0);
            }
        }
        log(&format!(
            "showing notice {key} for alert {} ({}, thread {}) with keys {}",
            a.id,
            a.kind.as_str(),
            a.thread_id,
            keys.iter().map(|k| k.id()).collect::<Vec<_>>().join(", ")
        ));
        #[cfg(target_os = "android")]
        {
            let _ = (app, keys);
            crate::stay::post(crate::stay::notice_json(a, &name(&a.agent_id), &machine_name(), q.as_ref()));
        }
        #[cfg(not(target_os = "android"))]
        {
            let (title, mut body) = words::notice(a, &name(&a.agent_id));
            if keys.contains(&crate::answer::Key::Allow)
                && let Some(what) = asked.shown.as_ref().and_then(|s| s.what())
            {
                body = crate::words_push::allow_body(a, what);
            }
            let locked = words::notice_locked(a);
            crate::sys_notify::show(app, &key, (&title, &body), (&locked.0, &locked.1), &keys, Some(&a.thread_id));
        }
    } else {
        let key = next_key();
        st().shown.push(Shown { key: key.clone(), alerts: alerts.clone(), asked: None });
        let titles: Vec<String> = alerts.iter().map(|a| a.title.clone()).collect();
        let (title, body) = words::grouped(&titles);
        let locked = words::grouped_locked(titles.len());
        log(&format!("showing notice {key} for {} alerts at once", alerts.len()));
        crate::sys_notify::show(app, &key, (&title, &body), (&locked.0, &locked.1), &[], None);
    }
}

fn next_key() -> String {
    let mut st = st();
    st.next_key += 1;
    format!("lumen-{}-{}", std::process::id(), st.next_key)
}

/// What the person did with a notice: `tap` (the notice itself), or one of its keys (`answer.rs`: `allow`, `deny`,
/// `reply` with `text`, `stop`, `done`, `open`, `c:<choice>`). From the system's own callback, on any thread.
pub fn acted(key: &str, action: &str) {
    acted_with(key, action, None)
}

pub fn acted_with(key: &str, action: &str, text: Option<String>) {
    let extra = { st().extras.iter().find(|e| e.0 == key).cloned() };
    if let Some((k, place, _)) = extra {
        log(&format!("notice {k} tapped; opening {}", place.split(':').take(2).collect::<Vec<_>>().join(" ")));
        st().extras.retain(|e| e.0 != k);
        open_place(&place);
        return;
    }
    let shown = { st().shown.iter().find(|s| s.key == key).cloned() };
    let Some(shown) = shown else {
        log(&format!("a notice this run did not show was pressed ({}): {key}; opening the app", action_word(action)));
        open(None);
        return;
    };
    let one = (shown.alerts.len() == 1).then(|| shown.alerts[0].clone());
    let thread = one.as_ref().map(|a| a.thread_id.clone());
    // A key that answers: Reply with no words (a Windows toast has no box for them) opens the thread instead.
    let answers = action != "tap" && action != "open" && !(action == "reply" && text.as_deref().is_none_or(|t| t.trim().is_empty()));
    match (answers, shown.asked.clone(), client()) {
        (true, Some(asked), Some(c)) => {
            let action = action.to_string();
            log(&format!("notice {key}: {} pressed for thread {}", action_word(&action), asked.thread));
            // Its notice goes at once; the engine's next shell for the thread says the rest.
            let alert = asked.alert.clone();
            let gone = take_back(&mut st(), |x| x.id == alert);
            remove(gone);
            tauri::async_runtime::spawn(async move {
                let out = crate::answer::act(&c, &asked, &action, text.as_deref()).await;
                log(&format!("the key {} for thread {}: {out:?}", action_word(&action), asked.thread));
                let says = match out {
                    crate::answer::Outcome::Done => return,
                    crate::answer::Outcome::Open => return open(Some(asked.thread.clone())),
                    crate::answer::Outcome::Changed => crate::words_push::CHANGED.to_string(),
                    crate::answer::Outcome::Refused(m) => crate::words_push::refused(&m),
                    crate::answer::Outcome::Unreachable => crate::words_push::UNREACHABLE.to_string(),
                };
                if let Some(app) = app() {
                    let k = next_key();
                    st().shown.push(Shown { key: k.clone(), alerts: shown.alerts.clone(), asked: None });
                    crate::sys_notify::show(app, &k, (words::APP, &says), (words::APP, &says), &[], Some(&asked.thread));
                }
            });
        }
        _ => {
            log(&format!("notice {key} tapped; opening {}", thread.as_deref().unwrap_or("the Inbox")));
            if action == "reply" {
                st().place = Some("reply".into());
            }
            open(thread);
        }
    }
}

/// A key's name for the log (a choice's id is the agent's, so only "a choice").
fn action_word(a: &str) -> &str {
    if a.starts_with("c:") { "a choice" } else { a }
}

/// The shell's own connection to the engine (the computer's own, or the phone's to its computer).
fn client() -> Option<lumen_client::Client> {
    app().and_then(|a| a.state::<Bridge>().client())
}

/// A tap reported by the notice's number (Android, from the activity's intent). A notice this run did not show (the
/// app was stopped and opened again by its notice) opens the Inbox.
#[allow(dead_code)]
pub fn tapped(key: Option<String>, action: &str) {
    match key {
        Some(k) => acted(&k, if action.is_empty() { "tap" } else { action }),
        None => {
            log("a notice from before this run was tapped; opening the Inbox");
            open(None);
        }
    }
}

/// Opens the window on a thread (`None`: the Inbox). The UI takes it with `shell_take_open`.
pub fn open(thread: Option<Id>) {
    st().open = Some(thread);
    raise();
}

/// A notice of an alert posted on Android was tapped: its thread, at its message box when its Reply had no words.
#[allow(dead_code)]
pub fn open_thread(thread: Option<Id>, reply: bool) {
    if reply {
        st().place = Some("reply".into());
    }
    open(thread);
}

/// A notice that is not about one thread opens its place (`settings:account`, `settings:agents:<id>`).
pub fn open_place(place: &str) {
    let ok = match place.split(':').collect::<Vec<_>>().as_slice() {
        ["settings", "account"] => true,
        ["settings", "agents", id] => crate::links::id_ok(id),
        _ => false,
    };
    if !ok {
        return open(None);
    }
    st().place = Some(place.to_string());
    raise();
}

/// A link arrived (links.rs keeps its place): the window comes to the front and the UI is told.
pub fn open_for_link() {
    raise();
}

fn raise() {
    let Some(app) = app() else { return };
    #[cfg(desktop)]
    crate::window::open(app);
    let _ = app.emit("lumen://open", ());
}

/// What a tapped notice or a link asked for, once, as `shell_take_open` gives it: `{"open": true, "thread": id |
/// null}` for a notice of an alert (with `"reply": true` when its Reply key was pressed with no words), `{"open":
/// true, "place": …}` for a link or another notice, `{"open": false}` for nothing.
pub fn take_open() -> serde_json::Value {
    // Round 19 (addons-phone): something shared to Lumen from another app opens the share sheet (share.rs).
    #[cfg(desktop)]
    if crate::desktop_share::waiting() {
        return json!({ "open": true, "place": "share" });
    }
    if crate::share::waiting() {
        return json!({ "open": true, "place": "share" });
    }
    if let Some(p) = crate::links::take() {
        let mut v = p.to_json();
        v["open"] = json!(true);
        return v;
    }
    let mut st = st();
    let place = st.place.take();
    match (st.open.take(), place) {
        (Some(t), p) => json!({ "open": true, "thread": t, "reply": p.as_deref() == Some("reply") }),
        (None, Some(p)) => match p.split(':').collect::<Vec<_>>().as_slice() {
            ["settings", "account"] => json!({ "open": true, "place": "settings", "tab": "account" }),
            ["settings", "agents", id] => json!({ "open": true, "place": "settings", "tab": "agents", "agent": id }),
            _ => json!({ "open": false }),
        },
        (None, None) => json!({ "open": false }),
    }
}

/// The UI says which thread is on screen. Its notices are taken back.
pub fn viewing(thread: Option<Id>) {
    let gone = {
        let mut st = st();
        st.viewing = thread.clone();
        match &thread {
            Some(t) => take_back(&mut st, |a| &a.thread_id == t),
            None => vec![],
        }
    };
    remove(gone);
}

/// On a phone: the app came to the front or went to the background.
#[allow(dead_code)]
pub fn front(on: bool) {
    st().front_phone = on;
}

/// The tray, the title and the badge, when what they show changed.
fn refresh() {
    let summary = {
        let mut st = st();
        let mut needs: Vec<(&Id, &Lite)> = st.threads.iter().filter(|(_, t)| t.needs_you()).collect();
        needs.sort_by(|a, b| b.1.at.cmp(&a.1.at).then_with(|| a.0.cmp(b.0)));
        let s = Summary {
            needs: needs.into_iter().map(|(id, t)| (id.clone(), t.title.clone())).collect(),
            working: st.threads.values().filter(|t| t.working).count(),
            paused: st.settings.paused,
        };
        if st.summary.as_ref() == Some(&s) {
            return;
        }
        st.summary = Some(s.clone());
        s
    };
    #[cfg(desktop)]
    if let Some(app) = app() {
        crate::tray::update(app, &summary);
        crate::window::show_count(app, summary.needs.len());
    }
    #[cfg(mobile)]
    let _ = summary;
}

/// What the tray shows now.
#[allow(dead_code)]
pub fn summary() -> Summary {
    st().summary.clone().unwrap_or_default()
}

/// Pause notifications, through the engine, so every device agrees.
#[allow(dead_code)]
pub fn set_paused(on: bool) {
    tauri::async_runtime::spawn(async move {
        match call("alerts.set", json!({ "paused": on })).await {
            Ok(_) => log(&format!("notifications {}", if on { "paused" } else { "on again" })),
            Err(e) => log(&format!("notifications could not be {}: {e}", if on { "paused" } else { "turned on" })),
        }
    });
}

/// A method on the engine through the shell's own connection.
async fn call(method: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    let client = app().and_then(|a| a.state::<Bridge>().client()).ok_or("not connected")?;
    client.call_value(method, params).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lite(kind: AttentionKind, pending: Option<&str>, at: Time) -> Lite {
        Lite {
            title: "T".into(),
            kind,
            pending: pending.map(str::to_string),
            at,
            done: false,
            snoozed: false,
            working: false,
        }
    }

    fn alert(kind: AlertKind, pending: Option<&str>, at: Time) -> Alert {
        Alert {
            id: "al-1".into(),
            thread_id: "t-1".into(),
            kind,
            at,
            title: "T".into(),
            agent_id: "fake".into(),
            project_id: None,
            pending_id: pending.map(str::to_string),
            tool: None,
            command: None,
            cwd: None,
            path: None,
            url: None,
            detail: None,
            exit_code: None,
            files: None,
            bot_id: None,
            bot_name: None,
            pct: None,
            addon: None,
        }
    }

    #[test]
    fn an_alert_stands_while_its_thread_still_needs_it() {
        let req = alert(AlertKind::Request, Some("q-1"), 5);
        assert!(stands(&req, Some(&lite(AttentionKind::Request, Some("q-1"), 5))));
        // Answered: the next request is another pending; working again; done; snoozed; deleted.
        assert!(!stands(&req, Some(&lite(AttentionKind::Request, Some("q-2"), 9))));
        assert!(!stands(&req, Some(&lite(AttentionKind::Working, None, 9))));
        assert!(!stands(&req, Some(&Lite { done: true, ..lite(AttentionKind::Request, Some("q-1"), 5) })));
        assert!(!stands(&req, Some(&Lite { snoozed: true, ..lite(AttentionKind::Request, Some("q-1"), 5) })));
        assert!(!stands(&req, None));
        let fail = alert(AlertKind::Failure, None, 7);
        assert!(stands(&fail, Some(&lite(AttentionKind::Failure, None, 7))));
        // Failed again later: that is a new alert of its own.
        assert!(!stands(&fail, Some(&lite(AttentionKind::Failure, None, 8))));
    }

    #[test]
    fn needs_you_is_the_inbox_tab() {
        assert!(lite(AttentionKind::Request, Some("q"), 1).needs_you());
        assert!(lite(AttentionKind::Question, Some("q"), 1).needs_you());
        assert!(!lite(AttentionKind::Review, None, 1).needs_you());
        assert!(!Lite { done: true, ..lite(AttentionKind::Request, Some("q"), 1) }.needs_you());
    }
}
