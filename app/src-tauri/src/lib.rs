//! Lumen Next: the Tauri shell.
//!
//! - **On a computer (a host)** it finds or starts lumen-engine (`bridge`), carries the UI's frames to it, and holds
//!   the window.
//! - **On a phone (a client)** there is no engine and no second program: it keeps its pairing with a computer in the
//!   app's private folder and reaches that computer's engine through `lumen-client` (`client`), trying again when
//!   the app comes to the front, when the network changes, and while in front with a pause growing from 1 s to 30,
//!   never in the background (docs/REMOTE.md).
//!
//! The UI sees the same thing either way: one command for frames, one Channel for replies, events and the
//! connection's status, and the `Shell` commands (`shell_info`, `shell_pair`, `shell_forget`).

/// Answering from a notification (docs/NOTIFY.md, round 9).
mod answer;
mod analytics;
mod live;
mod bridge;
#[cfg(desktop)]
mod connectors;
// Reuse the engine's bounded OS key store without routing personal reads through the engine.
#[cfg(desktop)]
#[allow(dead_code)]
#[path = "../../../crates/lumen-engine/src/tools/keystore.rs"]
mod connector_store;
#[cfg(mobile)]
mod client;
/// A phone asking to join, a sign-in that stopped: two notices that are not alerts.
mod heard;
/// The offline copy and the outbox (docs/REMOTE.md, round 9).
mod keep;
/// lumen-community:// links (docs/NOTIFY.md, "Links").
mod links;
/// What a Linux desktop has and lacks: a tray, notifications and their keys (docs/BUILD.md, "Linux").
#[cfg(target_os = "linux")]
mod linux;
mod log;
mod notices;
/// JOIN.md: a phone's own account and its joining by one approval.
mod phone_account;
/// The window's material behind the thread list (round 12): Mica on Windows 11, the sidebar's vibrancy on a Mac.
#[cfg(desktop)]
mod material;
#[cfg(desktop)]
mod prefs;
/// Round 23 (lane nightstart): the ground of the look last shown, for the window before the page runs.
mod ground;
// THEMES.md, "Safe start": Shift held as Lumen opens.
#[cfg(desktop)]
mod safe_start;
/// The Preview pane's forward (docs/PREVIEW.md).
mod preview;
mod card;
// Round 16 (lane android): a Rust panic leaves a note for Settings → Health (CrashNote.kt).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod crash_note;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod main_idle;
// Round 9, lane voice: hearing on the device for dictation and calls (speech.rs).
mod speech;
#[cfg(not(target_os = "ios"))]
mod dictation;
/// Push with the app closed (docs/PUSH.md), on a phone.
#[cfg(mobile)]
mod push;
/// Android hearing from the computer with the app closed (docs/NOTIFY.md, round 9).
mod stay;
#[cfg(mobile)]
mod stay_held;
mod sys_notify;
// Round 19 (addons-phone): add-ons' keys and notices, the share sheet's target, and their words.
mod addon_phone;
mod share;
#[cfg(desktop)]
mod desktop_share;
mod words_addons;
#[cfg(desktop)]
mod tray;
#[cfg(desktop)]
mod updater;
#[cfg(desktop)]
mod window;
mod words;
mod words_push;
// r27-computer (docs/COMPUTER.md): the ring round the app an agent uses, and the Stop pill.
mod computer_ring;
// Round 23: live cards on Android (docs/LIVE.md) and their words.
mod live_card;
mod words_live;

use bridge::Bridge;
use serde_json::Value;
use tauri::{
    Manager, RunEvent,
    ipc::{Channel, InvokeResponseBody},
};

use crate::log::log;

/// The UI's channel for replies, events and the connection's status.
#[tauri::command]
fn engine_listen(
    channel: Channel<InvokeResponseBody>,
    bridge: tauri::State<'_, Bridge>,
    recover: Option<bool>,
    receipts: Option<bool>,
) {
    log("the UI asked for its channel");
    bridge.listen(channel, recover.unwrap_or(false), cfg!(windows) && receipts.unwrap_or(false));
}

#[tauri::command]
fn engine_ack(bridge: tauri::State<'_, Bridge>, token: u64) {
    bridge.acknowledge(token);
}

/// Round 9 (THREAD-47, PLATFORM-09): a thread or a side chat in a window of its own (window.rs, `own`).
/// Round 13: async, so it runs off the main thread. A synchronous command runs on it, and on Windows making a web view
/// there waits for that same thread: the main window froze for good (Sam's 17 and 20, build 2).
#[tauri::command]
async fn window_open(app: tauri::AppHandle, kind: String, id: String, title: String) -> Result<(), String> {
    #[cfg(desktop)]
    return window::own::open(&app, &kind, &id, &title);
    #[cfg(mobile)]
    {
        let _ = (app, kind, id, title);
        Err("no-window".into())
    }
}

/// The channel of a window of its own: its own connection to the engine.
#[tauri::command]
fn window_engine_listen(window: tauri::Window, channel: Channel<InvokeResponseBody>) {
    #[cfg(desktop)]
    window::own::listen(window.label(), channel);
    #[cfg(mobile)]
    let _ = (window, channel);
}

/// One request from a window of its own; the reply comes on its channel.
#[tauri::command]
fn window_engine_request(window: tauri::Window, id: u64, method: String, params: Value) -> Result<(), String> {
    #[cfg(desktop)]
    return window::own::request(window.label(), id, &method, params);
    #[cfg(mobile)]
    {
        let _ = (window, id, method, params);
        Err("no-window".into())
    }
}

/// An error on the page, for the log (the web view has no console to read in a built app).
#[tauri::command]
fn ui_log(line: String) {
    let line: String = line.chars().take(2000).collect();
    log(&format!("ui: {line}"));
}

/// One request frame from the UI: its id, method and params. The reply comes on the channel.
#[tauri::command]
fn engine_request(id: u64, method: String, params: Value, bridge: tauri::State<'_, Bridge>) -> Result<(), String> {
    static FIRST: std::sync::Once = std::sync::Once::new();
    FIRST.call_once(|| log(&format!("the UI's first request: {method}")));
    let r = bridge.request(id, &method, params);
    if let Err(e) = &r {
        log(&format!("a request from the UI could not be sent ({method}): {e}"));
    }
    r
}

/// The UI says when it first drew the engine's content, for the log (start to first paint).
#[tauri::command]
fn ui_ready(first_paint_ms: f64, content_ms: f64) {
    log(&format!(
        "the UI has the engine's content {content_ms:.0} ms after the page started ({} ms after the shell started); first paint so far: {first_paint_ms:.0} ms",
        log::since_start()
    ));
}

// JOIN.md: a phone's own account, its joining by one approval, and its signature on an approval it makes.

#[tauri::command]
fn phone_account_get() -> Value {
    phone_account::state()
}

#[tauri::command]
async fn phone_account_signin() -> Result<Value, String> {
    phone_account::signin().await
}

#[tauri::command]
fn phone_account_cancel() -> Value {
    phone_account::cancel()
}

#[tauri::command]
async fn phone_account_signout() -> Value {
    phone_account::signout().await
}

#[tauri::command]
async fn phone_join(bridge: tauri::State<'_, Bridge>) -> Result<Value, String> {
    let info = bridge.info();
    let name = info["deviceName"].as_str().unwrap_or_default().to_string();
    let os = if info["os"] == "ios" { "ios" } else { "android" };
    phone_account::join(name, os).await
}

#[tauri::command]
async fn phone_join_confirm(digits: String, bridge: tauri::State<'_, Bridge>) -> Result<Value, String> {
    #[cfg(mobile)]
    {
        bridge.joined(digits).await
    }
    #[cfg(desktop)]
    {
        let _ = (digits, bridge);
        Err("not-a-phone".into())
    }
}

#[tauri::command]
async fn phone_join_cancel() -> Value {
    phone_account::join_cancel().await
}

#[tauri::command]
fn phone_sign_approval(statement: Value) -> Result<String, String> {
    phone_account::sign_approval(statement)
}

/// R20-PQ-IDS: the phone's ML-DSA-65 signature of the same approval (`null` with no such key).
#[tauri::command]
fn phone_sign_approval_pq(statement: Value) -> Result<Option<String>, String> {
    phone_account::sign_approval_pq(statement)
}

/// What this app is: `Shell.info()` in REMOTE.md.
#[tauri::command]
fn shell_info(bridge: tauri::State<'_, Bridge>) -> Value {
    bridge.info()
}

/// A client pairs with a link: `Shell.pair()`. Rejects with a ShellError's name.
#[tauri::command]
async fn shell_pair(link: String, bridge: tauri::State<'_, Bridge>) -> Result<Value, String> {
    bridge.pair(link).await
}

/// A client forgets its computer: `Shell.forget()`.
#[tauri::command]
async fn shell_forget(bridge: tauri::State<'_, Bridge>) -> Result<(), String> {
    bridge.forget().await;
    Ok(())
}

/// Saves text as a file (Save as Markdown): the system's save dialog, then the file written where the person chose.
/// The page gives only a name and the text; it never names a path, and has no permission to write one. Resolves
/// false when the dialog was closed. A computer only: Android saves through its own document picker
/// (MainActivity.kt), and an iPhone build has neither yet.
#[tauri::command]
async fn shell_save_text(app: tauri::AppHandle, name: String, text: String) -> Result<bool, String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_dialog::DialogExt;
        const MOST: usize = 64 << 20;
        if text.len() > MOST {
            return Err("too big".into());
        }
        // A name, not a path.
        let name: String = name.chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '\0')).take(120).collect();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let mut d = app.dialog().file().set_file_name(&name);
        if name.to_ascii_lowercase().ends_with(".md") {
            d = d.add_filter("Markdown", &["md"]);
        }
        d.save_file(move |p| {
            let _ = tx.send(p);
        });
        let Some(p) = rx.await.map_err(|e| e.to_string())? else { return Ok(false) };
        let path = p.into_path().map_err(|e| e.to_string())?;
        tokio::task::spawn_blocking(move || std::fs::write(&path, text.as_bytes()).map(|_| path))
            .await
            .map_err(|e| e.to_string())?
            .map(|path| {
                log(&format!(
                    "saved a file the person chose ({} bytes): {}",
                    std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
                    path.display()
                ))
            })
            .map_err(|e| e.to_string())?;
        Ok(true)
    }
    #[cfg(mobile)]
    {
        let _ = (app, name, text);
        Err("unavailable".into())
    }
}

/// Saves a picture or a file (a reply's picture, an attachment, a marked-up picture; round 9, lane reply) as the person
/// names it in the system's save dialog: shell_save_text's way, for bytes. The bytes come as the request's own body
/// (never JSON), the name in the `x-name` header, percent-encoded. A computer only.
#[tauri::command]
async fn shell_save_bytes(app: tauri::AppHandle, request: tauri::ipc::Request<'_>) -> Result<bool, String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_dialog::DialogExt;
        const MOST: usize = 64 << 20;
        let tauri::ipc::InvokeBody::Raw(data) = request.body() else { return Err("bytes only".into()) };
        if data.len() > MOST {
            return Err("too big".into());
        }
        let data = data.clone();
        let raw = request.headers().get("x-name").and_then(|v| v.to_str().ok()).unwrap_or("picture");
        let name = percent_decoded(raw);
        let name: String = name.chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '\0')).take(120).collect();
        let (tx, rx) = tokio::sync::oneshot::channel();
        app.dialog().file().set_file_name(&name).save_file(move |p| {
            let _ = tx.send(p);
        });
        let Some(p) = rx.await.map_err(|e| e.to_string())? else { return Ok(false) };
        let path = p.into_path().map_err(|e| e.to_string())?;
        let n = data.len();
        tokio::task::spawn_blocking(move || std::fs::write(&path, &data).map(|_| path))
            .await
            .map_err(|e| e.to_string())?
            .map(|path| log(&format!("saved a picture the person chose ({n} bytes): {}", path.display())))
            .map_err(|e| e.to_string())?;
        Ok(true)
    }
    #[cfg(mobile)]
    {
        let _ = (app, request);
        Err("unavailable".into())
    }
}

#[cfg(desktop)]
fn percent_decoded(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Opens a reply's picture or model in its own app (round 9, lane reply; THREAD-13): only a file that is there, by an
/// absolute path, named as a raster picture or a model. Never an SVG or anything else: the system's app for an SVG is
/// often a browser, where its scripts would run. The path is the one the engine gave for a file it read from inside
/// the thread's folders, on this same computer. False when it is not such a file, and on a phone.
#[tauri::command]
fn shell_open_picture(app: tauri::AppHandle, path: String) -> Result<bool, String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_opener::OpenerExt;
        const KINDS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "stl", "obj", "ply", "glb", "gltf"];
        let p = std::path::PathBuf::from(&path);
        let kind = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if !p.is_absolute() || !p.is_file() || !KINDS.contains(&kind.as_str()) {
            return Ok(false);
        }
        app.opener().open_path(p.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())?;
        Ok(true)
    }
    #[cfg(mobile)]
    {
        let _ = (app, path);
        Ok(false)
    }
}

/// A hidden WebView2 may release memory while the connection and agents continue.
/// The runtime does not restore this setting on its own when the view returns.
#[tauri::command]
fn shell_memory_target(webview: tauri::Webview, hidden: bool) {
    #[cfg(windows)]
    {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, ICoreWebView2_19,
        };
        use windows::core::Interface;
        let _ = webview.with_webview(move |view| {
            // SAFETY: Tauri runs this closure on the UI thread that owns the controller.
            // Older runtimes without interface 19 simply keep their default.
            unsafe {
                let Ok(core) = view.controller().CoreWebView2() else { return };
                let Ok(core) = core.cast::<ICoreWebView2_19>() else { return };
                let level = if hidden { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
                let _ = core.SetMemoryUsageTargetLevel(level);
            }
        });
    }
    #[cfg(not(windows))]
    let _ = (webview, hidden);
}

/// The thread on screen (`None`: none). No notice is shown for it, and its shown ones are taken back.
#[tauri::command]
fn shell_viewing(thread: Option<String>) {
    notices::viewing(thread);
}

/// What a tapped notice or a link asked for, once (`notices::take_open`): `{"open": true, "thread": id | null}`, or
/// `{"open": true, "place": …}`, or `{"open": false}`.
#[tauri::command]
fn shell_take_open() -> Value {
    notices::take_open()
}

/// Round 19 (addons-phone): what was shared to Lumen from another app, once (`share::take`): `{"text", "subject"}`
/// or `null`.
#[tauri::command]
fn shell_take_share() -> Value {
    #[cfg(desktop)]
    if let Some(offer) = desktop_share::take() {
        return offer;
    }
    share::take()
}

/// The shell's own settings on a computer (`closeQuits`, `startAtLogin`); `null` on a phone. To the main window, where
/// the window's material can be (material.rs), also `translucent` (the setting) and `material` (on or off now).
#[tauri::command]
fn shell_prefs(app: tauri::AppHandle, win: tauri::Window) -> Value {
    #[cfg(desktop)]
    {
        use tauri_plugin_autostart::ManagerExt;
        let at_login = app.autolaunch().is_enabled().unwrap_or(false);
        let p = prefs::get();
        #[allow(unused_mut)]
        let mut v = serde_json::json!({ "closeQuits": p.close_quits, "startAtLogin": at_login, "accent": p.accent, "effects": p.effects, "theme": p.theme });
        // THEMES.md, "Safe start": Shift was held as Lumen opened.
        if safe_start::held() {
            v["safeStart"] = serde_json::json!(true);
        }
        material::to_json(&mut v, win.label() == window::MAIN);
        // What this Linux desktop lacks, for Settings to say (a tray, notifications, their keys).
        #[cfg(target_os = "linux")]
        {
            v["linux"] = linux::desktop().to_json();
        }
        v
    }
    #[cfg(mobile)]
    {
        let _ = (app, win);
        Value::Null
    }
}

/// Changes the shell's own settings; each only when given. Answers with them as they are now.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn shell_set_prefs(
    app: tauri::AppHandle,
    win: tauri::Window,
    close_quits: Option<bool>,
    start_at_login: Option<bool>,
    accent: Option<String>,
    effects: Option<String>,
    theme: Option<String>,
    translucent: Option<bool>,
    frosted: Option<bool>,
    ground: Option<ground::Ground>,
) -> Value {
    // Round 23 (lane nightstart): every platform keeps it; a computer's window takes it at once.
    if let Some(g) = ground {
        #[allow(unused_variables)]
        let changed = ground::keep(&g.light, &g.dark, g.theme.as_deref());
        #[cfg(desktop)]
        if changed {
            if let Some(w) = app.get_webview_window(window::MAIN) {
                window::put_theme(&w);
            }
        }
    }
    #[cfg(desktop)]
    {
        if let Some(a) = accent.filter(|a| prefs::ACCENTS.contains(&a.as_str())) {
            prefs::change(|p| p.accent = Some(a));
        }
        if let Some(e) = effects.filter(|e| prefs::EFFECTS.contains(&e.as_str())) {
            prefs::change(|p| p.effects = Some(e));
        }
        if let Some(t) = theme.filter(|t| prefs::THEMES.contains(&t.as_str())) {
            prefs::change(|p| p.theme = Some(t));
            if let Some(w) = app.get_webview_window(window::MAIN) {
                window::put_theme(&w);
            }
        }
        if let Some(q) = close_quits {
            prefs::change(|p| p.close_quits = q);
            log(&format!("setting: closing the window {}", if q { "quits" } else { "keeps Lumen Next running" }));
        }
        if let Some(on) = start_at_login {
            set_start_at_login(&app, on);
        }
        if let Some(on) = translucent {
            prefs::change(|p| {
                p.translucent = Some(on);
                if let Some(glass) = frosted {
                    p.frosted = Some(glass);
                }
            });
            log(&format!("setting: translucent sidebar {}", if on { "on" } else { "off" }));
            window::put_material(&app);
        }
    }
    #[cfg(mobile)]
    if let Some(t) = theme.as_deref() {
        ground::set_theme(t);
    }
    #[cfg(mobile)]
    let _ = (close_quits, start_at_login, accent, effects, theme, translucent, frosted);
    shell_prefs(app, win)
}

/// Whether the system lets this app show notifications: `granted`, `denied` or `unknown`.
#[tauri::command]
async fn shell_notify_state(app: tauri::AppHandle) -> Result<String, String> {
    Ok(sys_notify::state(&app).await.to_string())
}

/// Settings' "Open the logs' folder" (docs/SETTINGS.md): the data folder, which holds `engine.log` and `shell.log`,
/// opened in the system's file manager. The shell knows the folder; the page never names it. With `file`, About's Logs
/// (round 5): `engine.log` itself, opened by the system's own app for it, or the folder while there is no such file.
/// False on a phone.
#[tauri::command]
fn shell_open_logs(app: tauri::AppHandle, file: Option<bool>) -> Result<bool, String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_opener::OpenerExt;
        let Some(dir) = lumen_proto::data_dir() else { return Ok(false) };
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let log_file = dir.join("engine.log");
        let what = if file == Some(true) && log_file.is_file() { log_file } else { dir };
        log(&format!("opening {}", what.display()));
        app.opener().open_path(what.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())?;
        Ok(true)
    }
    #[cfg(mobile)]
    {
        let _ = (app, file);
        Ok(false)
    }
}

/// Settings, Projects, "Open its folder" (round 5): a project's folder in the system's file manager. Only a folder
/// that is there is opened, never a file, so the page cannot start a program by it; a Mac's app bundle (a folder that
/// opening would start) is shown in its own folder instead. False when it is not a folder, and on a phone.
#[tauri::command]
fn shell_open_folder(app: tauri::AppHandle, path: String) -> Result<bool, String> {
    #[cfg(desktop)]
    {
        use tauri_plugin_opener::OpenerExt;
        let p = std::path::PathBuf::from(&path);
        if !p.is_absolute() || !p.is_dir() {
            return Ok(false);
        }
        let bundle = cfg!(target_os = "macos") && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"));
        if bundle {
            app.opener().reveal_item_in_dir(&p).map_err(|e| e.to_string())?;
        } else {
            app.opener().open_path(p.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())?;
        }
        Ok(true)
    }
    #[cfg(mobile)]
    {
        let _ = (app, path);
        Ok(false)
    }
}

/// "Notify me when Lumen is closed" (docs/PUSH.md), on a phone: `on`, `off` or `not-built`; `none` on a computer.
#[tauri::command]
fn shell_push_state() -> &'static str {
    #[cfg(mobile)]
    {
        push::state()
    }
    #[cfg(desktop)]
    {
        "none"
    }
}

/// Round 23 (docs/LIVE.md): live cards on a phone, `{on, lock}`; `null` on a computer.
#[tauri::command]
fn shell_live_cards() -> serde_json::Value {
    #[cfg(mobile)]
    {
        serde_json::to_value(live_card::settings()).unwrap_or_default()
    }
    #[cfg(desktop)]
    {
        serde_json::Value::Null
    }
}

/// Changes them; answers as `shell_live_cards`.
#[tauri::command]
fn shell_set_live_cards(on: bool, lock: Option<String>) -> serde_json::Value {
    #[cfg(mobile)]
    {
        let mut s = live_card::settings();
        s.on = on;
        if let Some(l) = lock.and_then(|l| serde_json::from_value(serde_json::Value::String(l)).ok()) {
            s.lock = l;
        }
        serde_json::to_value(live_card::set(s)).unwrap_or_default()
    }
    #[cfg(desktop)]
    {
        let _ = (on, lock);
        serde_json::Value::Null
    }
}

/// Turns it on or off; answers as `shell_push_state`.
#[tauri::command]
fn shell_set_push(on: bool) -> &'static str {
    #[cfg(mobile)]
    {
        push::set_on(on)
    }
    #[cfg(desktop)]
    {
        let _ = on;
        "none"
    }
}

/// About's live line (round 5): this app's own process id, which the page gives the engine's `engine.cost` so it can
/// say what the app costs right now. Nothing is read here.
#[tauri::command]
fn shell_pid() -> u32 {
    std::process::id()
}

/// UPDATES.md: whether this copy can update itself, how it was installed, and whether it downloads or waits now.
/// `null` on a phone, whose app updates through its store.
#[tauri::command]
fn shell_update_info() -> Value {
    #[cfg(desktop)]
    return updater::info();
    #[cfg(mobile)]
    Value::Null
}

/// UPDATES.md: download the build the engine chose (when "Update Lumen by itself" is off, or to try again).
#[tauri::command]
fn shell_update_download(build: u64) {
    #[cfg(desktop)]
    updater::start_download(build);
    #[cfg(mobile)]
    let _ = build;
}

/// UPDATES.md: Restart to update. `now`: at once (the page asked the person first when an agent is working);
/// otherwise when every turn has ended. Resolves `restarting` or `waiting`.
#[tauri::command]
async fn shell_update_restart(now: bool) -> Result<String, String> {
    #[cfg(desktop)]
    return updater::restart(now).await.map(str::to_string);
    #[cfg(mobile)]
    {
        let _ = now;
        Err("unavailable".into())
    }
}

/// UPDATES.md: no longer restart when the turns end.
#[tauri::command]
fn shell_update_cancel() {
    #[cfg(desktop)]
    updater::cancel_wait();
}

/// A client tries its computer again now: the Try again key on the page that says it cannot be reached.
#[tauri::command]
fn shell_retry(bridge: tauri::State<'_, Bridge>) {
    bridge.retry();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    log::start();
    // UPDATES.md, "The guard": first of all, before anything of a new build can fail.
    #[cfg(desktop)]
    if updater::early() {
        return;
    }
    #[cfg(desktop)]
    safe_start::read_at_launch();
    log(&format!(
        "Lumen Next {} build {} starting ({} {})",
        env!("CARGO_PKG_VERSION"),
        lumen_update::BUILD,
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    // Round 16 (lane android): build once Android's main thread is free to answer Tauri's start-up question
    // (main_idle.rs), which otherwise can time out and end the app later.
    #[cfg(target_os = "android")]
    {
        let at = std::time::Instant::now();
        let idle = main_idle::wait(std::time::Duration::from_secs(60));
        log(&format!("the main thread {} after {} ms", if idle { "was free" } else { "was still busy" }, at.elapsed().as_millis()));
    }
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder
        // First: a second launch hands over to this one, which comes to the front (its window made again if it
        // was closed). With LUMEN_NEXT_TEST_HOOKS=1 on this one, a second launch may instead act as the person would
        // (`--test-hook …`, for the checks that drive the app with the screen locked).
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if test_hook(app, &args) {
                return;
            }
            if desktop_share::launch(&args) {
                return;
            }
            // Windows hands a clicked lumen-community:// link to a second launch: it comes here (links.rs).
            if let Some(l) = links::in_args(&args).first() {
                links::arrive(l);
                return;
            }
            log("a second launch: showing this window instead");
            window::open(app);
        }))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![AT_LOGIN])))
        .plugin(tauri_plugin_window_state::Builder::new().with_state_flags(window::kept_state()).build())
        .plugin(tauri_plugin_dialog::init());
    #[cfg(target_os = "android")]
    let builder = builder.plugin(tauri_plugin_fs::init()).plugin(tauri_plugin_dialog::init());
    #[cfg(any(target_os = "linux", windows))]
    let builder = builder.plugin(dictation::microphone());
    #[cfg(desktop)]
    let builder = updater::register(builder);
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_barcode_scanner::init());
    // The system's notifications: the official plugin, except on a Mac (sys_notify.rs says why).
    #[cfg(not(target_os = "macos"))]
    let builder = builder.plugin(tauri_plugin_notification::init());
    #[cfg(desktop)]
    let builder = builder.on_window_event(window::on_event);
    // A menu on a Mac only. On Windows and Linux a window's menu is a bar inside it, under the app's own top bar.
    #[cfg(target_os = "macos")]
    let builder = builder.menu(app_menu);
    let app = builder
        // Round 15, lane visuals: the origin a reply's HTML card runs at (card.rs).
        .register_uri_scheme_protocol(card::SCHEME, |_ctx, req| card::answer(&req))
        .plugin(tauri_plugin_opener::init())
        .manage(Bridge::default())
        .manage(preview::PreviewState::default())
        .invoke_handler(tauri::generate_handler![
            analytics::analytics_consent,
            analytics::analytics_send,
            engine_listen,
            engine_ack,
            engine_request,
            window_open,
            window_engine_listen,
            window_engine_request,
            computer_ring::computer_stop_all,
            ui_ready,
            ui_log,
            shell_info,
            #[cfg(desktop)]
            connectors::review_connector,
            shell_pair,
            shell_forget,
            shell_retry,
            shell_save_text,
            shell_save_bytes,
            shell_open_picture,
            shell_open_logs,
            shell_open_folder,
            shell_pid,
            shell_viewing,
            shell_memory_target,
            shell_take_open,
            shell_take_share,
            #[cfg(desktop)]
            desktop_share::desktop_share_files,
            shell_prefs,
            shell_set_prefs,
            shell_notify_state,
            shell_push_state,
            shell_set_push,
            shell_live_cards,
            shell_set_live_cards,
            preview::preview_open,
            preview::preview_close,
            live::shell_live,
            live::shell_beta_feedback,
            shell_update_info,
            shell_update_download,
            shell_update_restart,
            shell_update_cancel,
            keep::shell_keep_read,
            keep::shell_keep_write,
            keep::shell_keep_clear,
            phone_account_get,
            phone_account_signin,
            phone_account_cancel,
            phone_account_signout,
            phone_join,
            phone_join_confirm,
            phone_join_cancel,
            phone_sign_approval,
            phone_sign_approval_pq,
            #[cfg(not(target_os = "ios"))]
            dictation::dictation_models,
            #[cfg(not(target_os = "ios"))]
            dictation::dictation_manage,
            #[cfg(not(target_os = "ios"))]
            dictation::dictation_decode,
            #[cfg(any(target_os = "windows", target_os = "macos"))]
            dictation::dictation_shortcut,
            speech::speech_caps,
            speech::speech_listen,
            speech::speech_stop,
            speech::speech_cancel
        ])
        .setup(|app| {
            // Hotkey manager creation needs the main thread. No shortcuts are
            // registered unless selected, and failure must not prevent launch.
            #[cfg(any(target_os = "windows", target_os = "macos"))]
            let _ = app.handle().plugin(tauri_plugin_global_shortcut::Builder::new().build());
            // Round 23 (lane nightstart): the kept ground, read before any window is shown.
            if let Ok(dir) = app.path().app_data_dir() {
                ground::set_dir(&dir);
                #[cfg(desktop)]
                analytics::watch_panics(dir);
            }
            // An iPhone's or iPad's web view starts in the system's background (white in light) until the page draws:
            // the look last shown's ground instead.
            #[cfg(target_os = "ios")]
            if let (Some(w), Some((r, g, b))) = (app.get_webview_window("main"), ground::get().as_ref().and_then(ground::at_start_phone)) {
                let _ = w.set_background_color(Some(tauri::window::Color(r, g, b, 255)));
            }
            notices::init(app.handle());
            // REMOTE.md (round 9): the offline copy and the outbox, in the app's own folder.
            if let Ok(dir) = app.path().app_data_dir() {
                keep::set_dir(&dir);
            }
            #[cfg(mobile)]
            {
                let dir = app.path().app_data_dir()?;
                log::set_dir(&dir);
                push::set_dir(&dir);
                live_card::set_dir(&dir);
                let handle = app.handle().clone();
                phone_account::init(dir.clone(), move |v| {
                    use tauri::Emitter;
                    let _ = handle.emit("phone-account", v);
                });
                app.state::<Bridge>().start_client(dir);
            }
            #[cfg(desktop)]
            {
                updater::init(app.handle());
                app.state::<Bridge>().start();
                tray::create(app.handle());
                #[cfg(target_os = "linux")]
                linux::note_at_start();
                window::start(app.handle(), std::env::args().any(|a| a == AT_LOGIN));
                // A link the program was started with (Windows); the scheme is this copy's (links.rs).
                #[cfg(windows)]
                links::register();
                let args: Vec<String> = std::env::args().collect();
                if !desktop_share::launch(&args) && let Some(l) = links::in_args(&args).first() {
                    links::arrive(l);
                }
            }
            // SIGTERM or SIGINT (a log-out, `kill`, Ctrl-C in a terminal) quits like the menu's Quit, so the
            // engine this app started is stopped cleanly. Without this the process would just end; the engine
            // would still stop, when its input closes, but the app's own goodbye would be skipped.
            #[cfg(all(unix, desktop))]
            {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    use tokio::signal::unix::{SignalKind, signal};
                    let (Ok(mut term), Ok(mut int)) =
                        (signal(SignalKind::terminate()), signal(SignalKind::interrupt()))
                    else {
                        return;
                    };
                    tokio::select! {
                        _ = term.recv() => log("SIGTERM: quitting"),
                        _ = int.recv() => log("SIGINT: quitting"),
                    }
                    handle.exit(0);
                });
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the app builds");
    app.run(|app, event| match event {
        // The last window closed: Lumen Next keeps running in the tray, unless Quit was chosen.
        #[cfg(desktop)]
        RunEvent::ExitRequested { code: None, api, .. } if !window::quitting() => {
            api.prevent_exit();
        }
        // A Mac's Dock icon clicked with no window open.
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { has_visible_windows: false, .. } => window::open(app),
        // A lumen-community:// link opened on a Mac (the scheme is in Info.plist; links.rs).
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            if !desktop_share::opened(&urls) && let Some(u) = urls.first() {
                links::arrive(u.as_str());
            }
        }
        RunEvent::Exit => {
            log("the app is quitting");
            #[cfg(desktop)]
            updater::ended_by_choice();
            app.state::<Bridge>().stop();
            log("bye");
            // Round 16 (lane android): on Android the activity was closed for good (Back at the root used to do it,
            // and swiping the app away still does), and tao then calls exit(), which runs the process's static
            // destructors while Android's own threads (the WebView's, the renderer's, ART's) still use them:
            // "FORTIFY: pthread_mutex_lock called on a destroyed mutex", and the process hung for seconds before it
            // went, so opening the app again in that time reached a dying process. Leave at once instead, as Android
            // ends any app's process: nothing of the shell's is left unwritten (its files are written whole as they
            // change), and Stay connected's service is started again by Android (START_STICKY).
            #[cfg(target_os = "android")]
            {
                unsafe extern "C" {
                    fn _exit(code: std::ffi::c_int) -> !;
                }
                unsafe { _exit(0) }
            }
        }
        // A phone's app went to the background or came to the front (Android's onPause and onResume).
        #[cfg(mobile)]
        RunEvent::WindowEvent { event: tauri::WindowEvent::Suspended, .. } => {
            notices::front(false);
            app.state::<Bridge>().foreground(false);
        }
        #[cfg(mobile)]
        RunEvent::WindowEvent { event: tauri::WindowEvent::Resumed, .. } => {
            notices::front(true);
            app.state::<Bridge>().foreground(true);
        }
        _ => {}
    });
}

/// Start at login, through the autostart plugin (a LaunchAgent on a Mac, the Run key on Windows).
#[cfg(desktop)]
fn set_start_at_login(app: &tauri::AppHandle, on: bool) {
    use tauri_plugin_autostart::ManagerExt;
    let a = app.autolaunch();
    let r = if on { a.enable() } else { a.disable() };
    // Linux: the autostart file's program path quoted (an AppImage's own name has a space).
    #[cfg(target_os = "linux")]
    if on && r.is_ok() {
        linux::quote_autostart(&app.package_info().name, &[AT_LOGIN]);
    }
    match r {
        Ok(()) => log(&format!(
            "setting: start at login {} (the system now says {})",
            if on { "on" } else { "off" },
            if a.is_enabled().unwrap_or(false) { "on" } else { "off" }
        )),
        Err(e) => log(&format!("start at login could not be turned {}: {e}", if on { "on" } else { "off" })),
    }
}

/// The argument a start at login gives: the app starts in the tray, with no window.
#[cfg(desktop)]
const AT_LOGIN: &str = "--at-login";

/// The app's menu on a Mac: the system's own, with Quit (⌘Q) going through Lumen Next's quit, which asks first when
/// an agent is working. Windows and Linux have none.
#[cfg(target_os = "macos")]
fn app_menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    let menu = tauri::menu::Menu::default(app)?;
    #[cfg(target_os = "macos")]
    {
        use tauri::menu::{AboutMetadata, MenuItem, PredefinedMenuItem, Submenu};
        let first = Submenu::with_items(
            app,
            words::APP,
            true,
            &[
                &PredefinedMenuItem::about(app, None, Some(AboutMetadata::default()))?,
                &PredefinedMenuItem::separator(app)?,
                &PredefinedMenuItem::services(app, None)?,
                &PredefinedMenuItem::separator(app)?,
                &PredefinedMenuItem::hide(app, None)?,
                &PredefinedMenuItem::hide_others(app, None)?,
                &PredefinedMenuItem::show_all(app, None)?,
                &PredefinedMenuItem::separator(app)?,
                &MenuItem::with_id(app, "app-quit", words::QUIT, true, Some("CmdOrCtrl+Q"))?,
            ],
        )?;
        menu.remove_at(0)?;
        menu.prepend(&first)?;
        app.on_menu_event(|app, e| {
            if e.id().as_ref() == "app-quit" {
                tray::handle(app, "quit");
            }
        });
    }
    Ok(menu)
}

/// The checks' way to act as the person would with the screen locked: only when this instance was started with
/// LUMEN_NEXT_TEST_HOOKS=1. `--test-hook close` closes the window as its close button does; `quit` is the tray's
/// Quit answered "Quit"; `tray <item>` presses a tray item; `act <key> <tap|allow|deny>` is what the system reports
/// when a notice or its action is pressed; `open` is a second launch.
#[cfg(desktop)]
fn test_hook(app: &tauri::AppHandle, args: &[String]) -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var("LUMEN_NEXT_TEST_HOOKS").as_deref() == Ok("1")) {
        return false;
    }
    let Some(i) = args.iter().position(|a| a == "--test-hook") else { return false };
    let rest: Vec<&str> = args[i + 1..].iter().map(String::as_str).collect();
    log(&format!("test hook: {}", rest.join(" ")));
    match rest.as_slice() {
        ["close"] => {
            if let Some(w) = app.get_webview_window(window::MAIN) {
                let _ = w.close();
            }
        }
        ["quit"] => window::quit_now(app),
        ["tray", item] => tray::handle(app, item),
        ["act", key, action] => notices::acted(key, action),
        ["open"] => window::open(app),
        ["login", on] => set_start_at_login(app, *on == "on"),
        // UPDATES.md: Restart to update, as the person would press it after answering "Restart now".
        ["update-restart"] => {
            tauri::async_runtime::spawn(async {
                if let Err(e) = updater::restart(true).await {
                    log(&format!("test hook: Restart to update failed: {e}"));
                }
            });
        }
        ["close-quits", on] => {
            prefs::change(|p| p.close_quits = *on == "on");
        }
        _ => log("test hook: not one this app knows"),
    }
    true
}
