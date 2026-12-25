//! The tray (the menu bar on a Mac): an icon that shows at a glance whether something needs you, and a menu of
//! what needs you, how many agents work, Open, Pause notifications and Quit. Plain and native: the system draws the
//! menu. It is redrawn only when what it shows changes (`notices::Summary`), never on a timer.
//!
//! The icon is Lumen's mark in one flat ink (Echo; `tools/mark.mjs` makes it as raw RGBA into `icons/`),
//! with a dot at its top right when something needs you. On a Mac it is a template image (black on clear), which the
//! system draws in the menu bar's own colour; the dot is black too, with a clear gap round it. Elsewhere the mark is
//! ink on a light taskbar or panel and paper on a dark one (`bar_is_dark`, asked again when the system's theme
//! changes or the window comes to the front, never on a timer), and the dot is amber with a white ring.

use std::sync::Mutex;

use tauri::{
    AppHandle,
    image::Image,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    tray::{TrayIcon, TrayIconBuilder},
};

use crate::{
    log::log,
    notices::{self, LISTED, Summary},
    window, words,
};

const ID: &str = "lumen-next";
/// The last state drawn: whether the icon has its dot.
static DOT: Mutex<Option<bool>> = Mutex::new(None);
/// The last taskbar drawn for: whether it is dark (not used on a Mac, whose template the system colours).
static DARK: Mutex<bool> = Mutex::new(true);

pub fn create(app: &AppHandle) {
    let s = notices::summary();
    let menu = match menu(app, &s) {
        Ok(m) => m,
        Err(e) => return log(&format!("the tray's menu could not be made: {e}")),
    };
    let b = TrayIconBuilder::with_id(ID)
        .icon(icon(app, false, *DARK.lock().unwrap()))
        .icon_as_template(cfg!(target_os = "macos"))
        .tooltip(words::tooltip(0, 0))
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(on_menu);
    match b.build(app) {
        Ok(_) => log("the tray's icon is up"),
        Err(e) => log(&format!("the tray's icon could not be made: {e}")),
    }
    *DOT.lock().unwrap() = Some(false);
    recolour(app);
}

/// Asks again whether the taskbar or panel is dark, off the main thread (a Linux desktop is asked over its bus), and
/// draws the icon again only when that changed. Called at start, when the system's theme changes and when the window
/// comes to the front.
pub fn recolour(app: &AppHandle) {
    if cfg!(target_os = "macos") {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let dark = bar_is_dark();
        {
            let mut last = DARK.lock().unwrap();
            if *last == dark {
                return;
            }
            *last = dark;
        }
        let app2 = app.clone();
        let _ = app.run_on_main_thread(move || {
            let Some(tray) = app2.tray_by_id(ID) else { return };
            let dot = DOT.lock().unwrap().unwrap_or(false);
            let _ = tray.set_icon(Some(icon(&app2, dot, dark)));
            log(&format!("the tray's icon now in {} for a {} taskbar", if dark { "paper" } else { "ink" }, if dark { "dark" } else { "light" }));
        });
    });
}

/// Whether the taskbar or panel the tray sits on is dark, as far as the system says. Windows: Settings →
/// Personalization → Colors → "Choose your default Windows mode" (absent is dark, Windows 10's own default). Linux:
/// see `linux::panel_is_dark`. Anything else: dark.
fn bar_is_dark() -> bool {
    #[cfg(windows)]
    {
        windows_registry::CURRENT_USER
            .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|k| k.get_u32("SystemUsesLightTheme"))
            .map(|v| v == 0)
            .unwrap_or(true)
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::panel_is_dark()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        true
    }
}

/// Draws the tray again for what it shows now. Called only when that changed.
pub fn update(app: &AppHandle, s: &Summary) {
    let app2 = app.clone();
    let s = s.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(tray) = app2.tray_by_id(ID) else { return };
        redraw(&app2, &tray, &s);
    });
}

fn redraw(app: &AppHandle, tray: &TrayIcon, s: &Summary) {
    log(&format!(
        "the tray's menu: {} need you{}, {}, notifications {}",
        s.needs.len(),
        if s.needs.is_empty() {
            String::new()
        } else {
            format!(" ({})", s.needs.iter().take(LISTED).map(|(_, t)| words::title(t)).collect::<Vec<_>>().join(", "))
        },
        words::working(s.working).to_lowercase(),
        if s.paused { "paused" } else { "on" }
    ));
    match menu(app, s) {
        Ok(m) => {
            let _ = tray.set_menu(Some(m));
        }
        Err(e) => log(&format!("the tray's menu could not be made: {e}")),
    }
    let dot = !s.needs.is_empty();
    let mut last = DOT.lock().unwrap();
    if *last != Some(dot) {
        let _ = tray.set_icon(Some(icon(app, dot, *DARK.lock().unwrap())));
        let _ = tray.set_icon_as_template(cfg!(target_os = "macos"));
        *last = Some(dot);
        log(&format!("the tray's icon now shows {}", if dot { "that something needs you" } else { "nothing" }));
    }
    let _ = tray.set_tooltip(Some(words::tooltip(s.needs.len(), s.working)));
}

fn menu(app: &AppHandle, s: &Summary) -> tauri::Result<Menu<tauri::Wry>> {
    let m = Menu::new(app)?;
    if s.needs.is_empty() {
        m.append(&MenuItem::with_id(app, "none", words::NOTHING_NEEDS_YOU, false, None::<&str>)?)?;
    } else {
        m.append(&MenuItem::with_id(app, "head", words::NEEDS_YOU, false, None::<&str>)?)?;
        for (id, title) in s.needs.iter().take(LISTED) {
            m.append(&MenuItem::with_id(
                app,
                format!("thread:{id}"),
                short(&words::title(title)),
                true,
                None::<&str>,
            )?)?;
        }
        if s.needs.len() > LISTED {
            m.append(&MenuItem::with_id(app, "inbox", words::and_more(s.needs.len() - LISTED), true, None::<&str>)?)?;
        }
    }
    m.append(&PredefinedMenuItem::separator(app)?)?;
    m.append(&MenuItem::with_id(app, "working", words::working(s.working), false, None::<&str>)?)?;
    m.append(&PredefinedMenuItem::separator(app)?)?;
    m.append(&MenuItem::with_id(app, "open", words::OPEN, true, None::<&str>)?)?;
    m.append(&CheckMenuItem::with_id(app, "pause", words::PAUSE, true, s.paused, None::<&str>)?)?;
    m.append(&PredefinedMenuItem::separator(app)?)?;
    m.append(&MenuItem::with_id(app, "quit", words::QUIT, true, None::<&str>)?)?;
    Ok(m)
}

/// A title for a menu row: one line, at most 48 characters, cut with an ellipsis.
fn short(t: &str) -> String {
    let line = t.lines().next().unwrap_or("");
    let mut out: String = line.chars().take(48).collect();
    if line.chars().count() > 48 {
        out.pop();
        out.push('…');
    }
    out
}

fn on_menu(app: &AppHandle, e: MenuEvent) {
    handle(app, e.id().as_ref());
}

/// What a menu item does; also the test hooks' way in.
pub fn handle(app: &AppHandle, id: &str) {
    match id {
        "open" => {
            log("tray: Open Lumen Next");
            window::open(app);
        }
        "inbox" => notices::open(None),
        "pause" => {
            let on = !notices::summary().paused;
            log(&format!("tray: Pause notifications {}", if on { "on" } else { "off" }));
            notices::set_paused(on);
        }
        "quit" => {
            log("tray: Quit Lumen Next");
            window::quit(app);
        }
        t if t.starts_with("thread:") => {
            let tid = t["thread:".len()..].to_string();
            log(&format!("tray: opening thread {tid}"));
            notices::open(Some(tid));
        }
        _ => {}
    }
}

/// The mark in one ink, black on clear, 36 by 36 (18 points at 2x).
const MARK_TEMPLATE: &[u8] = include_bytes!("../icons/tray-mac-36.rgba");
/// The mark in ink (`#1f1e1c`) on clear, 32 by 32, for a light taskbar or panel.
const MARK_INK: &[u8] = include_bytes!("../icons/tray-32-ink.rgba");
/// The mark in paper (`#ece8e1`) on clear, 32 by 32, for a dark taskbar or panel.
const MARK_LIGHT: &[u8] = include_bytes!("../icons/tray-32-light.rgba");

/// The icon: 36 px on a Mac (18 points at 2x), 32 px elsewhere in the ink that reads on the taskbar.
fn icon(_app: &AppHandle, dot: bool, dark_bar: bool) -> Image<'static> {
    if cfg!(target_os = "macos") {
        let n = 36;
        Image::new_owned(template(n, dot), n as u32, n as u32)
    } else {
        coloured(dot, dark_bar)
    }
}

/// Black on clear, for the system to colour: the mark, and when `dot`, a dot at its top right with a clear gap.
fn template(n: usize, dot: bool) -> Vec<u8> {
    let mut px = MARK_TEMPLATE.to_vec();
    debug_assert_eq!(px.len(), n * n * 4);
    if !dot {
        return px;
    }
    let (dx, dy, dr, gap) = (n as f32 * 0.75, n as f32 * 0.24, n as f32 * 0.18, n as f32 * 0.07);
    let ring = |r: f32| cover(n, |x, y| (((x - dx).powi(2) + (y - dy).powi(2)).sqrt() <= r).then_some([0, 0, 0]));
    let (spot, cut) = (ring(dr), ring(dr + gap));
    for i in 0..n * n {
        let a = px[i * 4 + 3] as f32 * (1.0 - cut[i * 4 + 3] as f32 / 255.0);
        px[i * 4 + 3] = a.max(spot[i * 4 + 3] as f32).round() as u8;
        px[i * 4..i * 4 + 3].copy_from_slice(&[0, 0, 0]);
    }
    px
}

/// The mark in ink or paper for the taskbar, with an amber dot (`--amber`, with a white ring so it reads on any
/// taskbar) when `dot`.
fn coloured(dot: bool, dark_bar: bool) -> Image<'static> {
    let (w, h) = (32usize, 32usize);
    let mut px = if dark_bar { MARK_LIGHT } else { MARK_INK }.to_vec();
    if !dot {
        return Image::new_owned(px, w as u32, h as u32);
    }
    let (cx, cy, r) = (w as f32 * 0.76, h as f32 * 0.24, w as f32 * 0.22);
    let ring = cover(w, |x, y| {
        let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        if d <= r - 1.6 {
            Some([0xa3, 0x5c, 0x00])
        } else if d <= r {
            Some([0xff, 0xff, 0xff])
        } else {
            None
        }
    });
    for i in 0..(w * h).min(ring.len() / 4) {
        let a = ring[i * 4 + 3] as f32 / 255.0;
        if a == 0.0 {
            continue;
        }
        // The dot over the mark, both with straight alpha (the mark is clear around the strokes).
        let pa = px[i * 4 + 3] as f32 / 255.0;
        let oa = a + pa * (1.0 - a);
        for k in 0..3 {
            px[i * 4 + k] = ((ring[i * 4 + k] as f32 * a + px[i * 4 + k] as f32 * pa * (1.0 - a)) / oa).round() as u8;
        }
        px[i * 4 + 3] = (255.0 * oa).round() as u8;
    }
    Image::new_owned(px, w as u32, h as u32)
}

/// An n by n RGBA picture of a shape, smoothed by sampling each pixel 4 by 4 times.
fn cover(n: usize, at: impl Fn(f32, f32) -> Option<[u8; 3]>) -> Vec<u8> {
    let mut out = vec![0u8; n * n * 4];
    for py in 0..n {
        for px in 0..n {
            let mut hits = 0u32;
            let mut col = [0u8; 3];
            for sy in 0..4 {
                for sx in 0..4 {
                    let (x, y) = (px as f32 + (sx as f32 + 0.5) / 4.0, py as f32 + (sy as f32 + 0.5) / 4.0);
                    if let Some(c) = at(x, y) {
                        hits += 1;
                        col = c;
                    }
                }
            }
            let i = (py * n + px) * 4;
            out[i..i + 3].copy_from_slice(&col);
            out[i + 3] = (hits * 255 / 16) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_differs_when_something_needs_you() {
        let a = template(36, false);
        let b = template(36, true);
        assert_eq!(a.len(), 36 * 36 * 4);
        assert_ne!(a, b);
        // Only black, so the system can colour it.
        assert!(a.chunks(4).all(|p| p[0] == 0 && p[1] == 0 && p[2] == 0));
        assert!(b.chunks(4).all(|p| p[0] == 0 && p[1] == 0 && p[2] == 0));
        assert!(a.chunks(4).any(|p| p[3] == 255));
        // Echo has two separated vertical strokes and two horizontal strokes.
        let alpha = |x: usize, y: usize| a[(y * 36 + x) * 4 + 3];
        assert_eq!([alpha(5, 9), alpha(9, 9), alpha(13, 9)], [255, 0, 255]);
        assert_eq!([alpha(24, 21), alpha(24, 25), alpha(24, 30)], [255, 0, 255]);
        // An alert enlarges the existing brand dot in place.
        assert_eq!(alpha(21, 8), 0);
        assert_eq!(b[(8 * 36 + 21) * 4 + 3], 255);
        // Elsewhere one ink for each taskbar, the dot changes it, and nothing else is in it: every drawn pixel is the
        // ink (ink on a light taskbar, paper on a dark one), or the dot's amber and white.
        for (dark, ink) in [(false, [0x1f, 0x1e, 0x1c]), (true, [0xec, 0xe8, 0xe1])] {
            let c = coloured(false, dark);
            assert_eq!(c.rgba().len(), 32 * 32 * 4);
            assert_ne!(c.rgba(), coloured(true, dark).rgba());
            let solid: std::collections::HashSet<_> =
                c.rgba().chunks(4).filter(|p| p[3] == 255).map(|p| [p[0], p[1], p[2]]).collect();
            assert_eq!(solid.into_iter().collect::<Vec<_>>(), vec![ink]);
            // Its soft edges are the same ink, only less covering (a pixel under half covered is left out: its colour
            // is rounded through the low cover and hardly shows).
            assert!(c.rgba().chunks(4).filter(|p| p[3] >= 128).all(|p| (0..3).all(|k| p[k].abs_diff(ink[k]) <= 4)));
        }
    }

    #[test]
    fn a_long_title_is_cut() {
        assert_eq!(short("short"), "short");
        let long = "x".repeat(60);
        let s = short(&long);
        assert_eq!(s.chars().count(), 48);
        assert!(s.ends_with('…'));
        assert_eq!(short("first\nsecond"), "first");
    }
}
