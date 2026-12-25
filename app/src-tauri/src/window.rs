//! The one window on a computer, and quitting (docs/NOTIFY.md, "The tray and the window").
//!
//! - **Closing it** leaves the engine and its agents running; the app stays in the tray (the menu bar on a Mac,
//!   where the Dock icon goes too until a window opens again). The window itself is destroyed, so its web view's
//!   memory is given back; opening it again builds it anew and the page syncs as after a reload. The first time, a
//!   message says so once. With `closeQuits` set, closing it quits instead.
//! - **Quit** (the tray's menu, the app menu's ⌘Q on a Mac) stops the engine cleanly, and asks first when an agent
//!   is working.
//! - **The count that needs you** is on the window's title, and on a Mac on the Dock icon's badge.
//! - **The theme** (polish 26) is the shell's kept choice: before the window shows, its background is the theme's
//!   ground and its appearance the theme's (a Mac's title bar and window keys, Windows' frame, GTK's dark variant), so
//!   no light frame shows before a dark page draws. Match the system leaves the appearance to the system and follows
//!   its changes (`WindowEvent::ThemeChanged`).
//! - **A thread or a side chat in a window of its own** (round 9: THREAD-47, SHELL-10, PANELS-51, PLATFORM-09):
//!   `window_open` makes (or brings to the front) a window labelled `thread-<id>` or `side-<id>` that loads the same
//!   page with `?window=thread&id=…` or `?window=side&id=…`. Each such window has a connection of its own to the
//!   engine (`window_engine_listen`, `window_engine_request`: the same frames on its own channel), so what it opens
//!   and closes never touches the main window's; it closes for good (no tray), and its connection with it. It has
//!   the main window's frame on each platform (a Mac's overlaid title bar; the app's own bar and window keys on
//!   Windows and Linux). Notices, the tray's counts and updates stay the main window's.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use tauri::{AppHandle, Manager, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::{log::log, material, notices, prefs, words};

pub const MAIN: &str = "main";

/// Set once Quit has been chosen: the next exit request is let through.
static QUITTING: AtomicBool = AtomicBool::new(false);
/// The count on the title and the badge, for a window made later.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// A quit question is on screen.
static ASKING: AtomicBool = AtomicBool::new(false);

/// The grounds the window shows before the page draws: the list's ground in each theme (app.css, dark.css).
/// Round 14's Warm paper: the warm off-white and the browner black.
const LIGHT_GROUND: tauri::window::Color = tauri::window::Color(0xf0, 0xee, 0xe9, 255);
const DARK_GROUND: tauri::window::Color = tauri::window::Color(0x18, 0x16, 0x15, 255);

/// Puts the kept theme on the window: its appearance, and its background in the theme's ground.
pub fn put_theme(w: &WebviewWindow) {
    let wanted = kept_theme();
    let _ = w.set_theme(wanted);
    put_ground(w, wanted);
}

fn kept_theme() -> Option<tauri::Theme> {
    match prefs::get().theme.as_deref() {
        Some("dark") => Some(tauri::Theme::Dark),
        Some("system") => None,
        _ => Some(tauri::Theme::Light),
    }
}

/// The window's background for a theme; with none (Match the system), the system's. Where the window's material is on
/// (material.rs), the material in that theme and a clear ground instead.
fn put_ground(w: &WebviewWindow, wanted: Option<tauri::Theme>) {
    let dark = match wanted {
        Some(t) => t == tauri::Theme::Dark,
        None => w.theme().map(|t| t == tauri::Theme::Dark).unwrap_or(false),
    };
    if material::put(w, dark) {
        return;
    }
    // Round 23 (lane nightstart, ground.rs): the ground of the look the page last showed, where one is kept.
    let kept = crate::ground::for_mode(dark).map(|(r, g, b)| tauri::window::Color(r, g, b, 255));
    let _ = w.set_background_color(Some(kept.unwrap_or(if dark { DARK_GROUND } else { LIGHT_GROUND })));
}

/// The window's material again, when the window comes to the front or its setting changes: the system's
/// transparency, battery saver or Reduce transparency may have changed meanwhile.
pub fn put_material(app: &AppHandle) {
    if !material::clear() {
        return;
    }
    if let Some(w) = app.get_webview_window(MAIN) {
        put_ground(&w, kept_theme());
    }
}

/// What the person can see of the window.
#[derive(Debug, Clone, Copy, Default)]
pub struct Seen {
    pub focused: bool,
    pub visible: bool,
}

pub fn seen(app: &AppHandle) -> Seen {
    let Some(w) = app.get_webview_window(MAIN) else { return Seen::default() };
    let visible = w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false);
    Seen { focused: visible && w.is_focused().unwrap_or(false), visible }
}

/// What of the window is kept from one run to the next: its size, place, maximized and the rest, never whether it
/// is shown (the shell decides, for a start at login) nor its decorations, which the platform's config decides: on
/// Windows and Linux the app draws its own top bar. A state saved by an older build, with the system's title bar,
/// would otherwise bring that bar back over the app's own, with a second set of window keys.
pub fn kept_state() -> tauri_plugin_window_state::StateFlags {
    use tauri_plugin_window_state::StateFlags;
    StateFlags::all() - StateFlags::VISIBLE - StateFlags::DECORATIONS
}

pub fn quitting() -> bool {
    QUITTING.load(Ordering::SeqCst)
}

/// At start: shows the window the config made hidden, or, when the app was started at login, closes it and waits in
/// the tray.
pub fn start(app: &AppHandle, at_login: bool) {
    if at_login {
        log("started at login: in the tray, with no window");
        if let Some(w) = app.get_webview_window(MAIN) {
            destroy_main(&w);
        }
        #[cfg(target_os = "macos")]
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
        return;
    }
    // Setup is already on the event loop and can safely create the first window.
    open_window(app);
}

/// Shows the window, making it first when it was closed.
pub fn open(app: &AppHandle) {
    let handle = app.clone();
    #[cfg(not(windows))]
    let _ = app.run_on_main_thread(move || { open_window(&handle); });
    // Windows can call us synchronously from WM_COPYDATA or a tray event. Building
    // WebView2 inside either handler can deadlock its message pump. run_on_main_thread
    // can also execute inline. Only pool workers ever take this lock.
    #[cfg(windows)]
    tauri::async_runtime::spawn_blocking(move || {
        static OPEN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = OPEN.lock().unwrap_or_else(|e| e.into_inner());
        // A second launch may arrive after destroy was requested but before
        // Tauri released the old "main" label. Never show that dying window.
        for _ in 0..30 {
            if !CLOSING.load(Ordering::SeqCst) || quitting() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        for delay in [0, 100, 300] {
            if quitting() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(delay));
            if !CLOSING.load(Ordering::SeqCst) && open_window(&handle) {
                return;
            }
        }
        log("could not restore the main window after close");
    });
}

#[cfg(windows)]
static CLOSING: AtomicBool = AtomicBool::new(false);

fn destroy_main(w: &WebviewWindow) {
    #[cfg(windows)]
    CLOSING.store(true, Ordering::SeqCst);
    if let Err(e) = w.destroy() {
        #[cfg(windows)]
        CLOSING.store(false, Ordering::SeqCst);
        log(&format!("could not close the window: {e}"));
    }
}

fn present(w: &WebviewWindow) -> bool {
    if w.is_minimized().unwrap_or(false) {
        let _ = w.unminimize();
    }
    if let Err(e) = w.show() {
        log(&format!("could not show the window: {e}"));
        return false;
    }
    if let Err(e) = w.set_focus() {
        log(&format!("could not focus the window: {e}"));
    }
    true
}

fn open_window(app: &AppHandle) -> bool {
    if quitting() { return false; }
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    if let Some(w) = app.get_webview_window(MAIN) {
        put_theme(&w);
        // Linux: a window manager may refuse to bring back a minimized window for a request it takes as focus
        // stealing (mutter, on X11, marks it as wanting attention and leaves it minimized: seen 2026-11-25 with
        // a second launch). Unmapped and mapped again, it is shown whatever the window manager thinks of focus.
        // On Wayland the app cannot even know it is minimized (the protocol does not say), so there any window
        // not in front is shown again that way.
        #[cfg(target_os = "linux")]
        if w.is_minimized().unwrap_or(false)
            || !w.is_visible().unwrap_or(false)
            || (crate::linux::wayland() && !w.is_focused().unwrap_or(false))
        {
            let _ = w.hide();
        }
        return present(&w);
    }
    let Some(conf) = app.config().app.windows.iter().find(|w| w.label == MAIN).cloned() else {
        log("the window's settings are missing");
        return false;
    };
    // Round 12 (material.rs): transparent where the window's material can be (Windows 11, a Mac), so it can be
    // turned on and off while the window is open; everywhere else made exactly as before.
    let clear = material::capable();
    match tauri::WebviewWindowBuilder::from_config(app, &conf)
        .and_then(|b| b.visible(false).transparent(clear).build())
    {
        Ok(w) => {
            material::made(clear);
            put_theme(&w);
            put_count(&w, COUNT.load(Ordering::SeqCst));
            let shown = present(&w);
            if shown {
                log("opened the window");
            }
            shown
        }
        Err(e) => {
            log(&format!("the window could not be made: {e}"));
            false
        }
    }
}

/// The window's own events: closing it, and focus for the notices.
pub fn on_event(w: &tauri::Window, e: &WindowEvent) {
    if w.label() != MAIN {
        #[cfg(desktop)]
        if matches!(e, WindowEvent::Destroyed) {
            own::gone(w.label());
        }
        return;
    }
    if matches!(e, WindowEvent::Destroyed) {
        w.state::<crate::Bridge>().detach();
        #[cfg(windows)]
        CLOSING.store(false, Ordering::SeqCst);
        return;
    }
    // The system's theme changed: under Match the system the window's ground follows it (the page follows by itself).
    if let WindowEvent::ThemeChanged(t) = e {
        crate::tray::recolour(w.app_handle());
        if prefs::get().theme.as_deref() == Some("system")
            && let Some(ww) = w.app_handle().get_webview_window(MAIN)
        {
            put_ground(&ww, Some(*t));
        }
        return;
    }
    // Round 12: back in front, the window's material follows what the system allows now (material.rs).
    if let WindowEvent::Focused(true) = e {
        put_material(w.app_handle());
        crate::tray::recolour(w.app_handle());
        return;
    }
    if let WindowEvent::CloseRequested { api, .. } = e {
        if quitting() {
            return;
        }
        api.prevent_close();
        let app = w.app_handle().clone();
        if prefs::get().close_quits {
            log("the window was closed, and closing quits (a setting)");
            quit(&app);
        } else {
            close(&app);
        }
    }
}

/// Closes the window and keeps running in the tray.
pub fn close(app: &AppHandle) {
    let Some(w) = app.get_webview_window(MAIN) else { return };
    use tauri_plugin_window_state::AppHandleExt;
    let _ = app.save_window_state(kept_state());
    let s = notices::summary();
    log(&format!(
        "the window was closed; Lumen Next keeps running in the tray ({}, {} need you)",
        words::working(s.working).to_lowercase(),
        s.needs.len()
    ));
    let first = !prefs::get().told_tray;
    // On the next turn of the main loop, not inside the window's own close event; then, unless the message below
    // is up, into the tray only.
    let app3 = app.clone();
    let _ = app.run_on_main_thread(move || {
        destroy_main(&w);
        if !first {
            to_tray(&app3);
        }
    });
    if first {
        prefs::change(|p| p.told_tray = true);
        log("telling the person once that Lumen Next is still running");
        let app2 = app.clone();
        app.dialog()
            .message(still_running_words())
            .title(words::still_running_title())
            .kind(MessageDialogKind::Info)
            .buttons(MessageDialogButtons::OkCustom(words::GOT_IT.into()))
            .show(move |_| {
                log("the person read that Lumen Next is still running");
                to_tray(&app2);
            });
    }
}

/// Where Lumen Next is once its window closes: the menu bar on a Mac, the tray on Windows, and on Linux the panel
/// when the desktop shows tray icons, nowhere to be seen when it does not (src/linux.rs).
fn still_running_words() -> String {
    #[cfg(target_os = "linux")]
    return words::still_running_linux(crate::linux::desktop().tray);
    #[cfg(not(target_os = "linux"))]
    words::still_running(cfg!(target_os = "macos"))
}

/// With no window, a Mac keeps Lumen Next in the menu bar only, out of the Dock.
fn to_tray(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    if app.get_webview_window(MAIN).is_none() {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

/// Quits: stops the engine this app started (`RunEvent::Exit`), after asking when an agent is working.
pub fn quit(app: &AppHandle) {
    let working = notices::summary().working;
    if working == 0 {
        log("quitting (no agent is working)");
        QUITTING.store(true, Ordering::SeqCst);
        app.exit(0);
        return;
    }
    if ASKING.swap(true, Ordering::SeqCst) {
        return;
    }
    log(&format!("asking before quitting: {}", words::working(working).to_lowercase()));
    let app2 = app.clone();
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    let mut d = app
        .dialog()
        .message(words::quit_body(working))
        .title(words::quit_title(working))
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(words::QUIT_ANYWAY.into(), words::CANCEL.into()));
    if let Some(w) = app.get_webview_window(MAIN) {
        d = d.parent(&w);
    }
    d.show(move |yes| {
        ASKING.store(false, Ordering::SeqCst);
        if yes {
            log("the person chose to quit while agents work");
            QUITTING.store(true, Ordering::SeqCst);
            app2.exit(0);
        } else {
            log("the person chose not to quit");
            to_tray(&app2);
        }
    });
}

/// The test hooks' Quit: as the menu's, the answer "Quit" given at once.
pub fn quit_now(app: &AppHandle) {
    log(&format!("quitting at once ({})", words::working(notices::summary().working).to_lowercase()));
    QUITTING.store(true, Ordering::SeqCst);
    app.exit(0);
}

/// UPDATES.md: Restart to update quits as the menu's Quit does once the person has answered.
pub fn quit_for_update() {
    QUITTING.store(true, Ordering::SeqCst);
}

/// The count that needs you, on the title and the badge.
pub fn show_count(app: &AppHandle, n: usize) {
    if COUNT.swap(n, Ordering::SeqCst) == n {
        return;
    }
    log(&format!(
        "the window's title{} now show {n} that need you",
        if cfg!(target_os = "macos") { " and the Dock's badge" } else { "" }
    ));
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = app2.get_webview_window(MAIN) {
            put_count(&w, COUNT.load(Ordering::SeqCst));
        }
    });
}

fn put_count(w: &WebviewWindow, n: usize) {
    let _ = w.set_title(&words::window_title(n));
    #[cfg(target_os = "macos")]
    let _ = w.set_badge_count((n > 0).then_some(n as i64));
}

/// A thread or a side chat in a window of its own, with its own connection to the engine.
#[cfg(desktop)]
pub mod own {
    use std::{
        collections::HashMap,
        sync::{Arc, Mutex},
    };

    use lumen_client::{Client, ClientEvent, Error, Options};
    use lumen_proto::{ErrorBody, ErrorCode, ReplyFrame};
    use serde_json::Value;
    use tauri::{
        AppHandle, Manager, WebviewUrl, WebviewWindowBuilder,
        ipc::{Channel, InvokeResponseBody},
    };

    use crate::log::log;

    /// One window's connection: its channel, once its page asked for one, and its client, once connected.
    #[derive(Default)]
    struct Conn {
        threads: lumen_client::threads::Requests,
        channel: Mutex<Option<Channel<InvokeResponseBody>>>,
        client: Mutex<Option<Client>>,
        status: Mutex<&'static str>,
        /// Requests that came before the connection was made, in order.
        early: Mutex<Vec<(u64, String, Value)>>,
        closed: std::sync::atomic::AtomicBool,
    }

    static CONNS: Mutex<Option<HashMap<String, Arc<Conn>>>> = Mutex::new(None);

    fn conns() -> std::sync::MutexGuard<'static, Option<HashMap<String, Arc<Conn>>>> {
        CONNS.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// A window's label from what it shows: `thread-…` or `side-…`, the id kept to the characters a label allows.
    /// Round 16 (ghlinks): `gh-…` for a GitHub link's page, whose id (the link as hex) can be long: its label is a
    /// hash of it, so one link has one window.
    pub fn label(kind: &str, id: &str) -> Option<String> {
        if kind == "gh" {
            let ok = !id.is_empty() && id.len() <= 4096 && id.len() % 2 == 0 && id.bytes().all(|b| b.is_ascii_hexdigit());
            // FNV-1a, 64 bits: stable across runs and platforms.
            let h = id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
            return ok.then(|| format!("gh-{h:016x}"));
        }
        if kind != "thread" && kind != "side" {
            return None;
        }
        let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(64).collect();
        (!id.is_empty()).then(|| format!("{kind}-{id}"))
    }

    /// The address a window of its own loads, inside the app: the app's one page at `/`, with what it shows as the
    /// query (`?window=thread&id=…`). Round 15 (lane desk, item 9): it was `index.html?window=…`, and Tauri joins any
    /// App path but a bare `index.html` onto the app's address, so the window loaded `/index.html?window=…`. The asset
    /// was found (Tauri falls back to index.html), but the page's router had no page at `/index.html` and drew its
    /// 404. From `/` the query stays a query on every platform: `tauri://localhost/?…` on a Mac and Linux,
    /// `http://tauri.localhost/?…` on Windows, the dev server's `/?…` in development.
    pub fn address(kind: &str, id: &str) -> String {
        let id_q: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
        format!("/?window={kind}&id={id_q}")
    }

    fn say(c: &Conn, json: String) {
        if let Some(ch) = c.channel.lock().unwrap().as_ref() {
            let _ = ch.send(InvokeResponseBody::Json(json));
        }
    }

    fn set_status(c: &Conn, status: &'static str) {
        {
            let mut s = c.status.lock().unwrap();
            if *s == status {
                return;
            }
            *s = status;
        }
        say(c, format!(r#"{{"status":"{status}"}}"#));
    }

    /// Makes the window, or brings the one there is to the front.
    pub fn open(app: &AppHandle, kind: &str, id: &str, title: &str) -> Result<(), String> {
        let Some(label) = label(kind, id) else { return Err("bad-window".into()) };
        if let Some(w) = app.get_webview_window(&label) {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
            return Ok(());
        }
        let url = address(kind, id);
        let (w, h, mw, mh) = if kind == "side" { (440.0, 680.0, 360.0, 420.0) } else { (780.0, 820.0, 520.0, 480.0) };
        let title: String = title.chars().filter(|c| !c.is_control()).take(120).collect();
        let b = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(url.into()))
            .title(if title.trim().is_empty() { "Lumen Next".to_string() } else { title })
            .inner_size(w, h)
            .min_inner_size(mw, mh)
            .visible(false);
        // The main window's frame on each platform (tauri.*.conf.json): a Mac's title bar overlaid with its traffic
        // lights; on Windows and Linux none of the system's, the page drawing its bar and the window's keys.
        #[cfg(target_os = "macos")]
        let b = b.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
        #[cfg(not(target_os = "macos"))]
        let b = b.decorations(false);
        #[cfg(windows)]
        let b = b.shadow(true);
        match b.build() {
            Ok(win) => {
                super::put_theme(&win);
                let _ = win.show();
                let _ = win.set_focus();
                log(&format!("opened a window of its own: {label}"));
                Ok(())
            }
            Err(e) => {
                log(&format!("a window of its own could not be made: {e}"));
                Err("no-window".into())
            }
        }
    }

    /// The window's channel. The first time, its connection to the engine is made.
    pub fn listen(label: &str, channel: Channel<InvokeResponseBody>) {
        let (c, fresh) = {
            let mut g = conns();
            let map = g.get_or_insert_with(HashMap::new);
            match map.get(label) {
                Some(c) => (c.clone(), false),
                None => {
                    let c = Arc::new(Conn { status: Mutex::new("connecting"), ..Default::default() });
                    map.insert(label.to_string(), c.clone());
                    (c, true)
                }
            }
        };
        let status = *c.status.lock().unwrap();
        if status != "connecting" {
            let _ = channel.send(InvokeResponseBody::Json(format!(r#"{{"status":"{status}"}}"#)));
        }
        *c.channel.lock().unwrap() = Some(channel);
        if fresh {
            tauri::async_runtime::spawn(connect(c));
        }
    }

    /// One request from the window's page; its reply comes on its channel.
    pub fn request(label: &str, id: u64, method: &str, params: Value) -> Result<(), String> {
        let c = conns().as_ref().and_then(|m| m.get(label).cloned()).ok_or("not listening")?;
        let client = c.client.lock().unwrap().clone();
        c.threads.track(id, method, &params);
        match client {
            Some(cl) => cl.call_in_order(id, method, params).map_err(|e| {
                c.threads.cancel(id);
                e.to_string()
            }),
            None => {
                c.early.lock().unwrap().push((id, method.to_string(), params));
                Ok(())
            }
        }
    }

    /// The window went: its connection closes.
    pub fn gone(label: &str) {
        let c = conns().as_mut().and_then(|m| m.remove(label));
        if let Some(c) = c {
            c.closed.store(true, std::sync::atomic::Ordering::SeqCst);
            if let Some(cl) = c.client.lock().unwrap().take() {
                cl.close();
            }
            log(&format!("a window of its own closed: {label}"));
        }
    }

    async fn connect(c: Arc<Conn>) {
        let opts = Options {
            home: None,
            client_name: "lumen-next-window".into(),
            client_version: env!("CARGO_PKG_VERSION").into(),
            reconnect: true,
            ..Options::default()
        };
        let mut pause = std::time::Duration::from_millis(100);
        let (client, _snap, mut rx) = loop {
            if c.closed.load(std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            match Client::connect(opts.clone()).await {
                Ok(x) => break x,
                Err(e) => {
                    log(&format!("a window of its own could not reach the engine ({e}); trying again"));
                    tokio::time::sleep(pause).await;
                    pause = (pause * 2).min(std::time::Duration::from_secs(2));
                }
            }
        };
        if c.closed.load(std::sync::atomic::Ordering::SeqCst) {
            client.close();
            return;
        }
        *c.client.lock().unwrap() = Some(client.clone());
        for (id, m, p) in std::mem::take(&mut *c.early.lock().unwrap()) {
            let _ = client.call_in_order(id, &m, p);
        }
        set_status(&c, "open");
        let mut threads = lumen_client::threads::Threads::default();
        while let Some(ev) = rx.recv().await {
            if c.closed.load(std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            match ev {
                ClientEvent::Event { seq, event } => say(&c, threads.event(seq, event)),
                ClientEvent::Reply { tag, reply } => {
                    let mut frame = match reply {
                        Ok(v) => ReplyFrame { id: tag, ok: Some(v), err: None },
                        Err(Error::Api { code, message }) => ReplyFrame { id: tag, ok: None, err: Some(ErrorBody { code, message }) },
                        Err(e) => ReplyFrame { id: tag, ok: None, err: Some(ErrorBody { code: ErrorCode::Internal, message: e.to_string() }) },
                    };
                    threads.reply(&c.threads, &mut frame);
                    say(&c, serde_json::to_string(&frame).unwrap_or_default());
                }
                ClientEvent::Disconnected => {
                    c.threads.clear();
                    threads.disconnected();
                    set_status(&c, "closed");
                }
                ClientEvent::Reconnected(_) => set_status(&c, "open"),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use tauri_plugin_window_state::StateFlags;

    #[cfg(desktop)]
    #[test]
    fn a_window_of_its_own_is_labelled_by_what_it_shows() {
        assert_eq!(super::own::label("thread", "t-Zp4mQ1").as_deref(), Some("thread-t-Zp4mQ1"));
        assert_eq!(super::own::label("side", "t-1/../x").as_deref(), Some("side-t-1x"));
        assert_eq!(super::own::label("settings", "t-1"), None);
        let gh = super::own::label("gh", "68747470733a2f2f6769746875622e636f6d2f612f622f6973737565732f31").unwrap();
        assert!(gh.starts_with("gh-") && gh.len() == 19, "{gh}");
        assert_eq!(super::own::label("gh", "68747470733a2f2f6769746875622e636f6d2f612f622f6973737565732f31").as_deref(), Some(gh.as_str()));
        assert_eq!(super::own::label("gh", "zz"), None);
        assert_eq!(super::own::label("gh", "abc"), None);
        assert_eq!(super::own::address("gh", "6869"), "/?window=gh&id=6869");
        assert_eq!(super::own::label("thread", "../"), None);
    }

    /// Round 15 (item 9): the address a window of its own loads keeps its query a query at `/` on each platform's
    /// app address, as Tauri joins it (manager/webview.rs: any App path but a bare `index.html` is joined).
    #[cfg(desktop)]
    #[test]
    fn a_window_of_its_own_loads_the_app_at_its_root_with_what_it_shows_as_the_query() {
        let a = super::own::address("thread", "t-Zp4mQ1");
        assert_eq!(a, "/?window=thread&id=t-Zp4mQ1");
        assert_eq!(super::own::address("side", "t-1/../x?y=1&w=2#z"), "/?window=side&id=t-1xy1w2z");
        for base in ["tauri://localhost", "http://tauri.localhost", "https://tauri.localhost", "http://127.0.0.1:47723"] {
            let u = tauri::Url::parse(base).unwrap().join(&std::path::PathBuf::from(&a).to_string_lossy()).unwrap();
            assert_eq!(u.path(), "/", "{base}: {u}");
            assert_eq!(u.query(), Some("window=thread&id=t-Zp4mQ1"), "{base}: {u}");
            assert_eq!(u.fragment(), None);
            let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
            assert_eq!(q.get("window").map(String::as_str), Some("thread"));
            assert_eq!(q.get("id").map(String::as_str), Some("t-Zp4mQ1"));
        }
        // What it was: the page's path became /index.html, which the app's router had no page for.
        let old = tauri::Url::parse("tauri://localhost").unwrap().join("index.html?window=thread&id=t-1").unwrap();
        assert_eq!(old.path(), "/index.html");
    }

    #[test]
    fn a_saved_state_keeps_size_and_place_but_never_decorations_or_visibility() {
        let k = super::kept_state();
        assert!(k.contains(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED));
        assert!(!k.intersects(StateFlags::DECORATIONS | StateFlags::VISIBLE));
    }
}
