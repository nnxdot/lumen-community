//! On the computer itself while an agent uses an app (`docs/COMPUTER.md`, round 27, item 76): a ring round that
//! app's window and a Stop pill at the top of the screen, so she sees at a glance that an agent works her computer and
//! can end it with one click.
//!
//! - **In.** The engine's `computer` event (`ComputerState.live`), as the bridge forwards it (`on_event`). The first
//!   live use is the one shown: its app's window bounds, in the screen's points with the origin at the top left, as
//!   Cua Driver gives them (`list_windows`). Nothing live: both windows close.
//! - **The ring** (`computer-ring`): a window of its own laid over the app's window, a little larger, transparent,
//!   always on top, never focused, and clicks pass through it to the app below. The page draws only the ring
//!   (`?window=computer-ring`, ComputerOverlay.svelte).
//! - **The pill** (`computer-pill`): a small window at the top centre of the screen the app is on, always on top and
//!   never focused, with who uses which app and Stop (`?window=computer-pill`). Stop calls `computer.stop` for every
//!   thread through the shell's own connection (`computer_stop_all`), the same as Settings' Stop.
//! - **r29-computer (item 126): in the screen's own units.** The driver's bounds are a Mac's points but Windows' (and
//!   Linux's) physical pixels; round 27 placed both windows in logical units, so at a display scale above 100% the ring
//!   stood off the window and too big. The places are worked out in `lumen_proto::computer::place` (tested there) and
//!   set in logical units on a Mac, physical pixels elsewhere. The engine follows the window while the use goes on
//!   (its `computer_watch`), so the ring moves with it, hides while it is minimized, and closes with the turn.
//! - **The agent's own pointer**: not drawn here. Cua Driver can draw a named pointer of its own in a session
//!   (`start_session` with a cursor badge); the engine does not ask for it yet.

//! - **On a phone** none of this exists: the module is only the command, which does nothing there.

use lumen_proto::{ComputerStop, ComputerStopParams};

use crate::log::log;
#[cfg(desktop)]
pub use screen::on_event;

#[cfg(desktop)]
mod screen {
    use std::sync::Mutex;

    use lumen_proto::{
        ComputerBounds, ComputerLive, Event,
        computer::place::{self, Rect},
    };
    use tauri::{
        AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
        WebviewWindowBuilder,
    };

    use crate::log::log;

    pub const RING: &str = "computer-ring";
    pub const PILL: &str = "computer-pill";
    /// r29-computer: the driver's bounds, and so the places, are points on a Mac and pixels elsewhere.
    const POINTS: bool = cfg!(target_os = "macos");

    /// What is on screen now: the thread, the app and its bounds, so the same event twice does nothing.
    static SHOWN: Mutex<Option<(String, String, Option<(i64, i64, i64, i64)>)>> = Mutex::new(None);

    /// The bridge's hook: every engine event passes here; only `computer` is read.
    pub fn on_event(ev: &Event) {
        let Event::Computer(e) = ev else { return };
        let Some(app) = crate::notices::app().cloned() else { return };
        let first = e.computer.live.first().cloned();
        let key = first.as_ref().map(|l| (l.thread_id.clone(), l.app.clone(), l.bounds.as_ref().map(round)));
        {
            let mut shown = SHOWN.lock().unwrap_or_else(|p| p.into_inner());
            if *shown == key {
                return;
            }
            *shown = key;
        }
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || match first {
            Some(l) => show(&handle, &l),
            None => hide(&handle),
        });
    }

    fn round(b: &ComputerBounds) -> (i64, i64, i64, i64) {
        (b.x.round() as i64, b.y.round() as i64, b.width.round() as i64, b.height.round() as i64)
    }

    /// The page's address: the window kind, the thread, and the words the pill shows.
    fn address(kind: &str, l: &ComputerLive) -> String {
        fn q(s: &str) -> String {
            s.bytes()
                .map(|b| match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
                    _ => format!("%{b:02X}"),
                })
                .collect()
        }
        let id: String = l.thread_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
        format!("/?window={kind}&id={id}&who={}&app={}", q(&l.who), q(&l.app))
    }

    /// r29-computer: a window put at a place in the screen's own units (the place first, so a move to a screen of
    /// another scale is done before the size is set).
    fn put(w: &WebviewWindow, r: Rect) {
        if POINTS {
            let _ = w.set_position(LogicalPosition::new(r.x, r.y));
            let _ = w.set_size(LogicalSize::new(r.width, r.height));
        } else {
            let _ = w.set_position(PhysicalPosition::new(r.x.round() as i32, r.y.round() as i32));
            let _ = w.set_size(PhysicalSize::new(r.width.round().max(1.0) as u32, r.height.round().max(1.0) as u32));
        }
    }

    /// A window that floats over everything and never takes the focus from the app the agent uses.
    fn overlay(app: &AppHandle, label: &str, url: String, r: Rect) -> Option<WebviewWindow> {
        if let Some(w) = app.get_webview_window(label) {
            put(&w, r);
            let _ = w.eval(format!(
                "history.replaceState(null, '', {:?}); dispatchEvent(new PopStateEvent('popstate'))",
                url
            ));
            return Some(w);
        }
        let b = WebviewWindowBuilder::new(app, label, WebviewUrl::App(url.into()))
            .title("Lumen Next")
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .always_on_top(true)
            .visible_on_all_workspaces(true)
            .skip_taskbar(true)
            .focused(false)
            .focusable(false)
            .visible(false);
        match b.build() {
            Ok(w) => {
                put(&w, r);
                Some(w)
            }
            Err(e) => {
                log(&format!("the computer use window {label} could not be made: {e}"));
                None
            }
        }
    }

    fn show(app: &AppHandle, l: &ComputerLive) {
        // The screens, each in physical pixels with its scale; the one the app's window is on, or the main one.
        let monitors = app.available_monitors().unwrap_or_default();
        let screens: Vec<place::Screen> = monitors
            .iter()
            .map(|m| place::Screen {
                x: m.position().x as f64,
                y: m.position().y as f64,
                width: m.size().width as f64,
                height: m.size().height as f64,
                scale: m.scale_factor(),
            })
            .collect();
        let main = app.primary_monitor().ok().flatten().and_then(|p| monitors.iter().position(|m| m.position() == p.position()));
        let on = l.bounds.as_ref().and_then(|b| place::screen_of(b, &screens, POINTS)).or(main);
        let screen = on.and_then(|i| screens.get(i));

        match &l.bounds {
            Some(b) => {
                if let Some(w) = overlay(app, RING, address("computer-ring", l), place::ring(b, screen, POINTS)) {
                    // Clicks go through the ring to the app below it.
                    let _ = w.set_ignore_cursor_events(true);
                    let _ = w.show();
                }
            }
            // Minimized, closed or not known: no ring (the pill stays while the use goes on).
            None => {
                if let Some(w) = app.get_webview_window(RING) {
                    let _ = w.close();
                }
            }
        }

        if let Some(w) = overlay(app, PILL, address("computer-pill", l), place::pill(screen, POINTS)) {
            let _ = w.show();
        }
        log(&format!("computer use shown on screen ({} windows)", if l.bounds.is_some() { 2 } else { 1 }));
    }

    fn hide(app: &AppHandle) {
        for label in [RING, PILL] {
            if let Some(w) = app.get_webview_window(label) {
                let _ = w.close();
            }
        }
    }
}

/// The pill's Stop: every use on this computer ends at once, through the shell's own connection.
#[tauri::command]
pub fn computer_stop_all(bridge: tauri::State<'_, crate::bridge::Bridge>) {
    let Some(client) = bridge.client() else {
        log("Stop on the computer use pill: no connection to the engine");
        return;
    };
    tauri::async_runtime::spawn(async move {
        if let Err(e) = client.call::<ComputerStop>(ComputerStopParams::default()).await {
            log(&format!("Stop on the computer use pill: {e}"));
        }
    });
}
