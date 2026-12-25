//! The system's notifications: show one, take shown ones back, hear what the person did with one.
//!
//! - **A Mac:** the system's own User Notifications framework (UNUserNotificationCenter), through the objc2 bindings
//!   Tauri's crates already bring. The official notification plugin uses the older NSUserNotification there, which
//!   asks the system twice a second whether a shown notice is still there until it goes: a timer that never sleeps
//!   while a notice waits, which 0% CPU idle does not allow. This one is told by the system, and keeps no timer. It
//!   needs the app's bundle (a program started outside `Lumen Next.app` shows none, and says so in the log).
//! - **Windows, Linux, Android:** Tauri's official notification plugin.
//!
//! Every notice has a key the shell made; what the person did comes back to `notices::acted(key, action)` with
//! `tap` or one of its keys (`answer.rs`: `allow`, `deny`, `reply`, `stop`, `done`, `open`, `c:<choice>`; a Mac's
//! Reply carries the typed words, `notices::acted_with`). Each set of keys is a category (a Mac) or an action type
//! (the plugin) of its own, made when first needed.

#[cfg(target_os = "macos")]
pub use mac::*;
#[cfg(not(target_os = "macos"))]
pub use plugin::*;

/// A notice's keys as a category or action type: one per set of keys, named by them.
fn category(keys: &[crate::answer::Key]) -> String {
    let ids: Vec<String> = keys.iter().map(|k| k.id()).collect();
    format!("lumen.keys.{}", ids.join("."))
}

/// A locked phone's screen shows no thread's title and no command (`words::notice_locked`): an Android phone's notices
/// carry the generic words while it is locked and their detail once it is unlocked, swapped in place as it locks and
/// unlocks (`MainActivity.kt` says which, `nativeLocked`). A computer's notices are as they were.
// A Mac's notices take none of it, and a computer never locks here.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) mod lock {
    #[cfg(target_os = "android")]
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};

    static LOCKED: AtomicBool = AtomicBool::new(false);

    /// The words to show now: the generic ones while locked.
    pub fn words<'a>(locked: bool, full: (&'a str, &'a str), generic: (&'a str, &'a str)) -> (&'a str, &'a str) {
        if locked { generic } else { full }
    }

    /// Whether this phone's screen is locked now, as Android last said; always false on a computer.
    pub fn is_locked() -> bool {
        cfg!(target_os = "android") && LOCKED.load(Ordering::SeqCst)
    }

    /// Notes the lock's state; true when it changed.
    pub fn set(locked: bool) -> bool {
        LOCKED.swap(locked, Ordering::SeqCst) != locked
    }

    #[cfg(target_os = "android")]
    struct Kept {
        key: String,
        full: (String, String),
        locked: (String, String),
        kind: Option<String>,
        thread: Option<String>,
    }

    #[cfg(target_os = "android")]
    static KEPT: std::sync::Mutex<Option<HashMap<i32, Kept>>> = std::sync::Mutex::new(None);

    #[cfg(target_os = "android")]
    fn kept() -> std::sync::MutexGuard<'static, Option<HashMap<i32, Kept>>> {
        KEPT.lock().unwrap_or_else(|p| p.into_inner())
    }

    #[cfg(target_os = "android")]
    pub fn keep(id: i32, key: &str, full: (&str, &str), locked: (&str, &str), kind: Option<String>, thread: Option<&str>) {
        let k = Kept {
            key: key.into(),
            full: (full.0.into(), full.1.into()),
            locked: (locked.0.into(), locked.1.into()),
            kind,
            thread: thread.map(str::to_string),
        };
        let mut g = kept();
        let m = g.get_or_insert_with(HashMap::new);
        // At most the newest 50: older ones are long read or gone.
        if m.len() >= 50
            && let Some(old) = m.keys().min().copied()
        {
            m.remove(&old);
        }
        m.insert(id, k);
    }

    #[cfg(target_os = "android")]
    pub fn forget(ids: &[i32]) {
        if let Some(m) = kept().as_mut() {
            for i in ids {
                m.remove(i);
            }
        }
    }

    /// The phone locked or unlocked: every notice of this run still shown is shown again, in place, with the words
    /// for now. One the person cleared is not brought back.
    #[cfg(target_os = "android")]
    pub fn changed(app: &tauri::AppHandle, locked: bool) {
        use tauri_plugin_notification::NotificationExt;
        if !set(locked) {
            return;
        }
        let shown: Vec<i32> = match app.notification().active() {
            Ok(a) => a.iter().map(|n| n.id()).collect(),
            Err(_) => return,
        };
        let g = kept();
        let Some(m) = g.as_ref() else { return };
        for id in shown {
            if let Some(k) = m.get(&id) {
                let (t, b) =
                    words(locked, (k.full.0.as_str(), k.full.1.as_str()), (k.locked.0.as_str(), k.locked.1.as_str()));
                super::plugin::post(app, id, &k.key, t, b, k.kind.as_deref(), k.thread.as_deref());
            }
        }
    }

    /// From `MainActivity.kt`: the screen locked (`true`, screen off) or was unlocked (`false`).
    #[cfg(target_os = "android")]
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_MainActivity_nativeLocked(
        _env: jni::JNIEnv,
        _this: jni::objects::JObject,
        locked: jni::sys::jboolean,
    ) {
        let locked = locked != 0;
        std::thread::spawn(move || match crate::notices::app() {
            Some(app) => changed(app, locked),
            None => {
                set(locked);
            }
        });
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_locked_phone_gets_the_generic_words_and_the_detail_once_unlocked() {
            let full = ("Claude Code wants to run a command", "Fix the upload\nrm -rf build");
            let generic = ("Lumen Next", "An agent is waiting for you to allow something. Unlock to see it.");
            assert_eq!(words(true, full, generic), generic);
            assert_eq!(words(false, full, generic), full);
            assert!(set(true) && !set(true) && set(false));
            // A computer is never locked here: its notices are as they were.
            assert!(!is_locked() || cfg!(target_os = "android"));
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::sync::OnceLock;

    use block2::RcBlock;
    use objc2::{
        AllocAnyThread, define_class, msg_send,
        rc::Retained,
        runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject},
    };
    use objc2_foundation::{NSArray, NSBundle, NSError, NSSet, NSString};
    use objc2_user_notifications::*;
    use tauri::AppHandle;

    use crate::log::log;

    define_class!(
        // SAFETY: NSObject has no subclassing requirements, and this class has no Drop of its own.
        #[unsafe(super(NSObject))]
        #[name = "LumenNextNoticeDelegate"]
        struct Delegate;

        unsafe impl NSObjectProtocol for Delegate {}

        unsafe impl UNUserNotificationCenterDelegate for Delegate {
            /// The person pressed a notice or one of its actions. On the main thread.
            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn did_receive(
                &self,
                _center: &UNUserNotificationCenter,
                response: &UNNotificationResponse,
                done: &block2::DynBlock<dyn Fn()>,
            ) {
                let action = response.actionIdentifier();
                let key = response.notification().request().identifier().to_string();
                // SAFETY: the framework's own constants, read only.
                let (tap, dismiss) =
                    unsafe { (UNNotificationDefaultActionIdentifier, UNNotificationDismissActionIdentifier) };
                let action = if &*action == tap {
                    Some("tap".to_string())
                } else if &*action == dismiss {
                    None
                } else {
                    Some(action.to_string())
                };
                // Reply's typed words (a text input action's response).
                let text = response
                    .downcast_ref::<UNTextInputNotificationResponse>()
                    .map(|r| r.userText().to_string());
                done.call(());
                if let Some(a) = action {
                    // Off the main thread: it may answer the engine and open the window.
                    std::thread::spawn(move || crate::notices::acted_with(&key, &a, text));
                }
            }

            /// A notice raised while the app is in front: shown all the same (the shell raises none then, except
            /// the first-close one).
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn will_present(
                &self,
                _center: &UNUserNotificationCenter,
                _notification: &UNNotification,
                done: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                done.call((UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List
                    | UNNotificationPresentationOptions::Sound,));
            }
        }
    );

    impl Delegate {
        fn new() -> Retained<Self> {
            let this = Self::alloc().set_ivars(());
            // SAFETY: NSObject's init on a freshly allocated object.
            unsafe { msg_send![super(this), init] }
        }
    }

    /// Whether this program is a Mac app bundle with an identifier: the framework refuses (and throws) otherwise.
    fn in_bundle() -> bool {
        let b = NSBundle::mainBundle();
        b.bundleIdentifier().is_some() && b.bundlePath().to_string().ends_with(".app")
    }

    static READY: OnceLock<bool> = OnceLock::new();

    fn center() -> Option<Retained<UNUserNotificationCenter>> {
        READY.get().copied().unwrap_or(false).then(UNUserNotificationCenter::currentNotificationCenter)
    }

    pub fn init(_app: &AppHandle) {
        if !in_bundle() {
            log("notifications: this program is not inside Lumen Next.app, so the Mac shows none from it");
            let _ = READY.set(false);
            return;
        }
        let c = UNUserNotificationCenter::currentNotificationCenter();
        // The delegate is a weak property: it is kept for the life of the app.
        let d = Delegate::new();
        c.setDelegate(Some(ProtocolObject::from_ref(&*d)));
        std::mem::forget(d);
        let _ = READY.set(true);
        let asked = RcBlock::new(|granted: Bool, err: *mut NSError| {
            // SAFETY: the framework passes a valid NSError or null.
            let err = unsafe { err.as_ref() }.map(|e| e.localizedDescription().to_string());
            log(&format!(
                "notifications: the Mac {} them{}",
                if granted.as_bool() { "allows" } else { "does not allow" },
                err.map(|e| format!(" ({e})")).unwrap_or_default()
            ));
        });
        c.requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound | UNAuthorizationOptions::Badge,
            &asked,
        );
    }

    /// The sets of keys in use, newest last, each a category of its own: at most this many are kept (a question's
    /// choices make one each).
    static CATEGORIES: std::sync::Mutex<Vec<(String, Vec<crate::answer::Key>)>> = std::sync::Mutex::new(Vec::new());
    const CATEGORIES_MOST: usize = 24;

    /// The category for these keys, told to the Mac when it is new.
    fn category_for(c: &UNUserNotificationCenter, keys: &[crate::answer::Key]) -> String {
        use crate::answer::Key;
        let id = super::category(keys);
        let mut all = CATEGORIES.lock().unwrap_or_else(|p| p.into_inner());
        if all.iter().any(|(i, _)| i == &id) {
            return id;
        }
        all.push((id.clone(), keys.to_vec()));
        if all.len() > CATEGORIES_MOST {
            all.remove(0);
        }
        let cats: Vec<Retained<UNNotificationCategory>> = all
            .iter()
            .map(|(cid, ks)| {
                let actions: Vec<Retained<UNNotificationAction>> = ks
                    .iter()
                    .map(|k| {
                        let kid = NSString::from_str(&k.id());
                        let title = NSString::from_str(&k.title());
                        // Answering acts on the computer: the Mac asks to unlock first. Open brings the window.
                        let options = match k {
                            Key::Open => UNNotificationActionOptions::Foreground,
                            Key::Deny | Key::Stop => {
                                UNNotificationActionOptions::Destructive | UNNotificationActionOptions::AuthenticationRequired
                            }
                            _ => UNNotificationActionOptions::AuthenticationRequired,
                        };
                        if *k == Key::Reply {
                            Retained::into_super(
                                UNTextInputNotificationAction::actionWithIdentifier_title_options_textInputButtonTitle_textInputPlaceholder(
                                    &kid,
                                    &title,
                                    options,
                                    &NSString::from_str(crate::words_push::SEND),
                                    &NSString::from_str(crate::words_push::REPLY_HINT),
                                ),
                            )
                        } else {
                            UNNotificationAction::actionWithIdentifier_title_options(&kid, &title, options)
                        }
                    })
                    .collect();
                UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
                    &NSString::from_str(cid),
                    &NSArray::from_retained_slice(&actions),
                    &NSArray::new(),
                    UNNotificationCategoryOptions::empty(),
                )
            })
            .collect();
        c.setNotificationCategories(&NSSet::from_retained_slice(&cats));
        id
    }

    /// `_locked`: the words a locked phone shows; a Mac shows its own (its lock screen follows the person's setting).
    pub fn show(
        _app: &AppHandle,
        key: &str,
        (title, body): (&str, &str),
        _locked: (&str, &str),
        keys: &[crate::answer::Key],
        _thread: Option<&str>,
    ) {
        let Some(c) = center() else {
            log(&format!("notice {key} not shown: no notifications outside the app's bundle"));
            return;
        };
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        // One group: the Mac stacks Lumen Next's notices together.
        content.setThreadIdentifier(&NSString::from_str("lumen-next"));
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        if !keys.is_empty() {
            content.setCategoryIdentifier(&NSString::from_str(&category_for(&c, keys)));
        }
        let req =
            UNNotificationRequest::requestWithIdentifier_content_trigger(&NSString::from_str(key), &content, None);
        let key = key.to_string();
        let added = RcBlock::new(move |err: *mut NSError| {
            // SAFETY: the framework passes a valid NSError or null.
            match unsafe { err.as_ref() } {
                None => log(&format!("the Mac took notice {key}")),
                Some(e) => log(&format!("the Mac refused notice {key}: {}", e.localizedDescription())),
            }
        });
        c.addNotificationRequest_withCompletionHandler(&req, Some(&added));
    }

    pub fn remove(_app: &AppHandle, keys: &[String]) {
        let Some(c) = center() else { return };
        let ids: Vec<Retained<NSString>> = keys.iter().map(|k| NSString::from_str(k)).collect();
        c.removeDeliveredNotificationsWithIdentifiers(&NSArray::from_retained_slice(&ids));
    }

    /// Whether the Mac lets Lumen Next show notices.
    pub async fn state(_app: &AppHandle) -> &'static str {
        let Some(rx) = ask_state() else { return "unknown" };
        tokio::time::timeout(std::time::Duration::from_secs(3), rx).await.ok().and_then(Result::ok).unwrap_or("unknown")
    }

    /// Asks the Mac; the answer comes on the receiver. Nothing of the framework's is kept across an await.
    fn ask_state() -> Option<tokio::sync::oneshot::Receiver<&'static str>> {
        let c = center()?;
        let (tx, rx) = tokio::sync::oneshot::channel();
        let tx = std::sync::Mutex::new(Some(tx));
        let got = RcBlock::new(move |s: std::ptr::NonNull<UNNotificationSettings>| {
            // SAFETY: the framework passes valid settings.
            let status = unsafe { s.as_ref() }.authorizationStatus();
            let word = if status == UNAuthorizationStatus::Authorized || status == UNAuthorizationStatus::Provisional {
                "granted"
            } else if status == UNAuthorizationStatus::Denied {
                "denied"
            } else {
                "unknown"
            };
            if let Some(tx) = tx.lock().ok().and_then(|mut t| t.take()) {
                let _ = tx.send(word);
            }
        });
        c.getNotificationSettingsWithCompletionHandler(&got);
        Some(rx)
    }
}

#[cfg(not(target_os = "macos"))]
mod plugin {
    use std::{
        collections::HashMap,
        sync::{Mutex, OnceLock},
    };

    use tauri::AppHandle;
    use tauri_plugin_notification::{Action, ActionType, NotificationExt, PermissionState};

    use crate::log::log;

    /// The plugin numbers notices; the shell's keys by those numbers, to hear and take back.
    static KEYS: OnceLock<Mutex<HashMap<i32, String>>> = OnceLock::new();

    fn keys() -> std::sync::MutexGuard<'static, HashMap<i32, String>> {
        KEYS.get_or_init(Default::default).lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The shell's key of a notice it showed this run, by the plugin's number.
    #[allow(dead_code)]
    pub fn key_of(id: i32) -> Option<String> {
        keys().get(&id).cloned()
    }

    fn number(key: &str) -> i32 {
        // "lumen-<pid>-<n>": n, which is unique for this run.
        key.rsplit('-').next().and_then(|n| n.parse().ok()).unwrap_or(1)
    }

    pub fn init(app: &AppHandle) {
        let n = app.notification();
        #[cfg(mobile)]
        let _ = &n;
        // A notice's keys are an action type of their own, made when first shown (`post`). On Android an alert's
        // notice is PushNotices.kt's, with its keys (stay.rs); a tap of the plugin's own comes from the activity's
        // intent (client.rs, nativeNoticeTapped): the plugin hands Rust no notice there.
        #[cfg(desktop)]
        let r = n.on_action(|p| {
            let note = p.notification();
            let extra = |k: &str| note.and_then(|n| n.extra().get(k)).and_then(|v| v.as_str()).map(str::to_string);
            // The shell's own key, carried in the notice; else by the number the plugin gave it.
            let key = extra("key").or_else(|| note.and_then(|n| keys().get(&n.id()).cloned()));
            let action = p.action_id().to_string();
            match key {
                Some(k) => {
                    std::thread::spawn(move || crate::notices::acted(&k, &action));
                }
                None => {
                    // A notice from before this run (the app was stopped and opened again by it): its thread, if
                    // it says one.
                    let thread = extra("thread");
                    log(&format!(
                        "a notice this run did not show was {action} (number {:?}); opening {}",
                        note.map(|n| n.id()),
                        thread.as_deref().unwrap_or("the Inbox")
                    ));
                    std::thread::spawn(move || crate::notices::open(thread));
                }
            }
        });
        #[cfg(desktop)]
        if let Err(e) = r {
            log(&format!("notifications: what is done with them cannot be heard: {e}"));
        }
    }

    /// On a phone, asks once for leave to show notices (Android 13 and newer ask the person).
    #[allow(dead_code)]
    pub fn ask(app: &AppHandle) {
        let n = app.notification();
        match n.permission_state() {
            Ok(PermissionState::Granted) => {}
            Ok(_) => match n.request_permission() {
                Ok(s) => log(&format!("notifications: asked; the answer is {s:?}")),
                Err(e) => log(&format!("notifications: could not ask: {e}")),
            },
            Err(e) => log(&format!("notifications: could not read whether they are allowed: {e}")),
        }
    }

    /// `full`: the notice's title and body; `locked`: what a locked phone's screen shows instead (Android: chosen by
    /// whether it is locked now, and swapped when it locks or unlocks; a computer shows `full`). `keys`: its keys, on
    /// a computer (Windows' toast has no box for words: its Reply opens the thread's message box).
    pub fn show(
        app: &AppHandle,
        key: &str,
        full: (&str, &str),
        locked: (&str, &str),
        keys_shown: &[crate::answer::Key],
        thread: Option<&str>,
    ) {
        let id = number(key);
        keys().insert(id, key.to_string());
        let kind = if keys_shown.is_empty() || cfg!(mobile) { None } else { Some(action_type(app, keys_shown)) };
        #[cfg(target_os = "android")]
        super::lock::keep(id, key, full, locked, kind.clone(), thread);
        let (title, body) = super::lock::words(super::lock::is_locked(), full, locked);
        post(app, id, key, title, body, kind.as_deref(), thread);
    }

    /// The action type for these keys, registered when new (a type registered again replaces itself).
    fn action_type(app: &AppHandle, ks: &[crate::answer::Key]) -> String {
        static MADE: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let id = super::category(ks);
        let mut made = MADE.lock().unwrap_or_else(|p| p.into_inner());
        if !made.contains(&id) {
            let t = ActionType::builder(&id)
                .actions(
                    ks.iter()
                        .map(|k| {
                            let destructive = matches!(k, crate::answer::Key::Deny | crate::answer::Key::Stop);
                            Action::builder(k.id(), k.title()).destructive(destructive).build()
                        })
                        .collect(),
                )
                .build();
            match app.notification().register_action_types(vec![t]) {
                Ok(()) => made.push(id.clone()),
                Err(e) => log(&format!("notifications: the keys could not be set: {e}")),
            }
        }
        id
    }

    /// Shows (or shows again, in place and without a sound: the plugin alerts once a notice) notice `id`.
    pub(super) fn post(
        app: &AppHandle,
        id: i32,
        key: &str,
        title: &str,
        body: &str,
        kind: Option<&str>,
        thread: Option<&str>,
    ) {
        let mut b = app.notification().builder().id(id).title(title).body(body).group("lumen-next");
        // A phone shows the whole body when the notice is opened out.
        b = b.large_body(body);
        // Android: the notice's small icon and its colour are named on each notice. They must NOT be set as
        // `plugins.notification` in tauri.android.conf.json: the plugin's own start refuses any setting there
        // ("invalid type: map, expected unit") and the app dies before its window opens (seen 2026-11-25).
        #[cfg(target_os = "android")]
        {
            b = b.icon("ic_stat_lumen").icon_color("#1F8270");
        }
        b = b.extra("key", key);
        if let Some(t) = thread {
            b = b.extra("thread", t);
        }
        if let Some(k) = kind {
            b = b.action_type_id(k);
        }
        match b.show() {
            Ok(()) => log(&format!("the system took notice {key}")),
            Err(e) => log(&format!("the system refused notice {key}: {e}")),
        }
    }

    pub fn remove(app: &AppHandle, keys_gone: &[String]) {
        let ids: Vec<i32> = keys_gone.iter().map(|k| number(k)).collect();
        {
            let mut k = keys();
            for i in &ids {
                k.remove(i);
            }
        }
        #[cfg(target_os = "android")]
        super::lock::forget(&ids);
        // Android and Linux take them back; Windows cannot through the plugin, and leaves them.
        let _ = app.notification().remove_active(ids);
    }

    pub async fn state(app: &AppHandle) -> &'static str {
        match app.notification().permission_state() {
            Ok(PermissionState::Granted) => "granted",
            Ok(PermissionState::Denied) => "denied",
            _ => "unknown",
        }
    }
}
