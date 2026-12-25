//! r27-computer (item 76, `docs/COMPUTER.md`): using the computer. Lumen's own tools see an app on this computer and
//! click and type in it, through Cua Driver beside the engine, for every agent and bot at the level of whoever calls
//! (its thread's or bot's own), lowered only where she says so. Off on each computer until she turns it on there.

use serde::{Deserialize, Serialize};

use crate::*;

/// The `features` name of an engine with these tools, `computer.*` and the `computer` event.
pub const FEATURE_COMPUTER_USE: &str = "computer-use";

/// An app no agent may use, whatever its level: by its name as the computer shows it, or its bundle id (macOS) or
/// program name (Windows, Linux).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct NeverApp {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_id: Option<String>,
}

/// Settings → Tools, "Use this computer", as this computer keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ComputerUse {
    /// The switch: off on every computer until she turns it on there.
    pub on: bool,
    /// A lower level for computer use only, on every thread and bot of this computer. Absent: each caller's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<Access>,
    /// Always ask, at every level (Full access too), for every app.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub always_ask: bool,
    /// Never in these apps. Passwords, Keychain Access and 1Password at first; she may take one out or add one.
    pub never: Vec<NeverApp>,
    /// The apps she allowed "Always" from a request (every thread and bot here, each at its own level).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub always_apps: Vec<String>,
}

/// What she set for one thread or one bot (its menu), over the computer's own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ComputerOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_id: Option<Id>,
    /// A lower level for computer use only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<Access>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub always_ask: bool,
}

string_enum!(
    /// One of the computer's own permissions: given, not yet, or not one this computer asks for (Windows, Linux).
    PermState { Allowed = "allowed", NotYet = "notYet", NotNeeded = "notNeeded" }
);

/// The Mac's two permissions, as Lumen holds them (Accessibility: control apps; Screen Recording: see the screen).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ComputerPerms {
    pub accessibility: PermState,
    pub screen: PermState,
    /// r28-computer (item 117): the app the computer asks for both, as its settings list it (macOS: the app at the top
    /// of the engine's launch chain, which Cua Driver shares: "Lumen", or "Terminal" when the engine was started there).
    /// Absent where nothing is asked for, or it could not be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks_as: Option<String>,
}

string_enum!(
    /// One step of the live card: done, the one it is on, or one that failed or was refused.
    ComputerStepState { Done = "done", Now = "now", Failed = "failed" }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ComputerStep {
    pub text: String,
    pub state: ComputerStepState,
    pub at: Time,
}

/// A window's place on the screen, in the computer's own points (for the ring round it).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ComputerBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// An agent or bot using an app now: the live card in its thread, the ring round the app and the Stop pill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ComputerLive {
    pub thread_id: Id,
    /// The reply its card stands in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<Id>,
    pub agent_id: String,
    /// Who uses it: the agent's name, or the bot's.
    pub who: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_id: Option<Id>,
    pub app: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<ComputerBounds>,
    pub level: Access,
    pub started_at: Time,
    /// The newest steps, oldest first (at most [`COMPUTER_STEPS`]).
    pub steps: Vec<ComputerStep>,
    /// The app's window as last seen: a small PNG as a data URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    /// r29-computer (item 128): when the use ended (its turn ended, or it was stopped). Only in
    /// [`ComputerState::done`]: a live use has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Time>,
}

/// The most steps a live card keeps.
pub const COMPUTER_STEPS: usize = 8;

/// Cua Driver on this computer: whether Lumen carries it, its version, whether it runs now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ComputerDriver {
    pub present: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub running: bool,
    /// r28-computer (item 117): where it can't work fully on this computer, and why (Linux's desktop sessions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<ComputerLimit>,
}

string_enum!(
    /// r28-computer: why Cua Driver can't work fully here. `noDisplay`: the engine runs with no desktop session (no
    /// screen to see). `waylandGnome`: GNOME under Wayland, where seeing a window needs Cua's own GNOME helper, which
    /// Lumen doesn't install ("GNOME on Xorg" works). `waylandKde`: KDE Plasma under Wayland, where clicks and keys reach a
    /// window only in front, and seeing one needs KWin's own setting. `wayland`: another Wayland desktop (Sway and the
    /// like), where clicks and keys reach a window only in front.
    ComputerLimit { NoDisplay = "noDisplay", WaylandGnome = "waylandGnome", WaylandKde = "waylandKde", Wayland = "wayland" }
);

/// Everything a device shows of computer use on this computer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ComputerState {
    #[serde(rename = "use")]
    pub use_: ComputerUse,
    pub perms: ComputerPerms,
    pub driver: ComputerDriver,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<ComputerOverride>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub live: Vec<ComputerLive>,
    /// r29-computer (item 128): the last use in each thread that has ended (at most [`COMPUTER_DONE`], newest last),
    /// for its card's done state: no timer, no Stop. Never shown on the screen (the ring and the pill are `live`'s).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub done: Vec<ComputerLive>,
}

/// The most ended uses kept for their cards.
pub const COMPUTER_DONE: usize = 24;

/// A request to use an app (`RequestPending.computer`, `tool: computer`): which app, on which computer, at which
/// level, and what for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ComputerAsk {
    pub app: String,
    pub computer: String,
    /// The level it is asked under: the caller's own, or what she set for computer use.
    pub level: Access,
    /// The agent asks for more than its level gives (its level never uses the computer, or she lowered it).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub more: bool,
    /// She set "Always ask" (Settings, or this thread's or bot's menu).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub always_ask: bool,
    /// What the agent says it will do there, in its words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// A bot's name, when a bot asks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<String>,
}

/// `computer.set`: each field changes one thing; absent leaves it. With `threadId` or `botId`, `level` and
/// `alwaysAsk` are that thread's or bot's own (`level: ""` takes it back to the computer's).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ComputerSetParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    /// `plan`, `acceptEdits`, `auto`, `fullAccess`, or `""` for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub always_ask: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub never: Option<Vec<NeverApp>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub always_apps: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_id: Option<Id>,
}

/// `computer.stop`: one thread's use (`threadId`), or everything at once.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ComputerStopParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
}

string_enum!(
    /// Which of the computer's own permission panes to open.
    ComputerPerm { Accessibility = "accessibility", Screen = "screen" }
);

/// `computer.perm`: opens the computer's own settings at that permission (macOS: System Settings, Privacy & Security).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ComputerPermParams {
    pub which: ComputerPerm,
}

/// `computer`: sent to every connection that has called `sync` when anything of it changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ComputerEvent {
    pub computer: ComputerState,
}

impl ComputerUse {
    /// The apps never used at first (her word, 2026-12-07): Passwords, Keychain Access, 1Password.
    pub fn first_never() -> Vec<NeverApp> {
        vec![
            NeverApp { name: "Passwords".into(), bundle_id: Some("com.apple.Passwords".into()) },
            NeverApp { name: "Keychain Access".into(), bundle_id: Some("com.apple.keychainaccess".into()) },
            NeverApp { name: "1Password".into(), bundle_id: Some("com.1password.1password".into()) },
        ]
    }
}

impl Default for ComputerUse {
    fn default() -> Self {
        ComputerUse { on: false, level: None, always_ask: false, never: ComputerUse::first_never(), always_apps: vec![] }
    }
}

/// r29-computer (item 126): where the shell puts the ring round the app's window and the Stop pill, worked out here so
/// it can be tested without a screen.
///
/// The driver gives a window's place in the system's own units: **a Mac's points** (Core Graphics, the top left of the
/// main screen at 0,0), which are the shell's logical units there; **Windows' physical pixels** (Cua Driver runs
/// Per-Monitor V2 aware, and takes the window's visible frame from DWM, without the invisible resize borders), and
/// **Linux's (X11) pixels**. Round 27 placed the ring in logical units everywhere, so on her PC at a display scale
/// above 100% it stood off the window (at 150%, half as far again from the screen's corner, and half as large again). Off a Mac the
/// ring is now placed in physical pixels, its edge scaled by the screen's scale, and it is kept on the screen.
pub mod place {
    use super::ComputerBounds;

    /// A screen as the shell lists it: its place and size in physical pixels, and its scale (1.5 at 150%).
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Screen {
        pub x: f64,
        pub y: f64,
        pub width: f64,
        pub height: f64,
        pub scale: f64,
    }

    /// A rectangle in the units the shell places its windows in: logical points on a Mac (`points`), physical pixels
    /// elsewhere.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Rect {
        pub x: f64,
        pub y: f64,
        pub width: f64,
        pub height: f64,
    }

    /// How far the ring stands out from the app's window, on each side, in points.
    pub const EDGE: f64 = 6.0;
    pub const PILL_W: f64 = 320.0;
    pub const PILL_H: f64 = 48.0;

    fn scale(s: Option<&Screen>) -> f64 {
        s.map(|s| s.scale).filter(|k| k.is_finite() && *k > 0.0).unwrap_or(1.0)
    }

    /// A screen in the shell's units.
    fn area(s: &Screen, points: bool) -> Rect {
        let k = if points { scale(Some(s)) } else { 1.0 };
        Rect { x: s.x / k, y: s.y / k, width: s.width / k, height: s.height / k }
    }

    /// The screen a window is on: the one its centre is on, else the one it covers most.
    pub fn screen_of(b: &ComputerBounds, screens: &[Screen], points: bool) -> Option<usize> {
        let (cx, cy) = (b.x + b.width / 2.0, b.y + b.height / 2.0);
        let within = |r: &Rect| cx >= r.x && cx < r.x + r.width && cy >= r.y && cy < r.y + r.height;
        if let Some(i) = screens.iter().position(|s| within(&area(s, points))) {
            return Some(i);
        }
        let cover = |r: &Rect| {
            let w = (b.x + b.width).min(r.x + r.width) - b.x.max(r.x);
            let h = (b.y + b.height).min(r.y + r.height) - b.y.max(r.y);
            if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
        };
        screens
            .iter()
            .enumerate()
            .map(|(i, s)| (i, cover(&area(s, points))))
            .filter(|(_, c)| *c > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// The ring's window: the app's window and [`EDGE`] round it, in the shell's units, kept on its screen (a window
    /// filling the screen gets its ring just inside the screen's edge, where it can be seen).
    pub fn ring(b: &ComputerBounds, screen: Option<&Screen>, points: bool) -> Rect {
        let e = if points { EDGE } else { (EDGE * scale(screen)).round() };
        let r = Rect { x: b.x - e, y: b.y - e, width: b.width + 2.0 * e, height: b.height + 2.0 * e };
        let Some(s) = screen.map(|s| area(s, points)) else { return r };
        let (x0, y0) = (r.x.max(s.x), r.y.max(s.y));
        let (x1, y1) = ((r.x + r.width).min(s.x + s.width), (r.y + r.height).min(s.y + s.height));
        if x1 - x0 < 2.0 * e || y1 - y0 < 2.0 * e {
            return r;
        }
        Rect { x: x0, y: y0, width: x1 - x0, height: y1 - y0 }
    }

    /// The pill's window: at the top centre of the screen (below a Mac's menu bar), in the shell's units.
    pub fn pill(screen: Option<&Screen>, points: bool) -> Rect {
        let k = if points { 1.0 } else { scale(screen) };
        let top = if points { 34.0 } else { 10.0 };
        let s = screen.map(|s| area(s, points)).unwrap_or(Rect { x: 0.0, y: 0.0, width: 1280.0 * k, height: 800.0 * k });
        let (w, h) = ((PILL_W * k).round(), (PILL_H * k).round());
        Rect { x: (s.x + (s.width - w) / 2.0).round(), y: s.y + (top * k).round(), width: w, height: h }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn b(x: f64, y: f64, width: f64, height: f64) -> ComputerBounds {
            ComputerBounds { x, y, width, height }
        }

        #[test]
        fn r29_on_windows_at_150_percent_the_ring_sits_on_the_window_in_pixels() {
            // Her PC: one screen of 2560 by 1440 pixels at 150%. File Explorer's visible frame, as the driver gives it.
            let screens = [Screen { x: 0.0, y: 0.0, width: 2560.0, height: 1440.0, scale: 1.5 }];
            let w = b(300.0, 180.0, 1500.0, 1050.0);
            let i = screen_of(&w, &screens, false);
            assert_eq!(i, Some(0));
            // Six points of edge are nine pixels: exactly round the window, in pixels (round 27 asked for 294, 174,
            // 1512 by 1062 as logical points, which at 150% landed at 441, 261, 2268 by 1593 pixels: off and too big).
            assert_eq!(ring(&w, Some(&screens[0]), false), Rect { x: 291.0, y: 171.0, width: 1518.0, height: 1068.0 });
            // The pill: 320 by 48 points at 150%, centred, ten points down.
            assert_eq!(pill(Some(&screens[0]), false), Rect { x: 1040.0, y: 15.0, width: 480.0, height: 72.0 });
        }

        #[test]
        fn r29_a_maximized_window_keeps_its_ring_on_the_screen() {
            // Windows' maximized frame is the work area: the ring is drawn just inside the screen's edges.
            let s = Screen { x: 0.0, y: 0.0, width: 1920.0, height: 1080.0, scale: 1.25 };
            let r = ring(&b(0.0, 0.0, 1920.0, 1032.0), Some(&s), false);
            assert_eq!(r, Rect { x: 0.0, y: 0.0, width: 1920.0, height: 1040.0 });
        }

        #[test]
        fn r29_a_second_screen_at_another_scale_is_found_in_pixels() {
            // A 4K screen at 150% on the left, a 1080p one at 100% to its right: a window on the right one.
            let screens = [
                Screen { x: 0.0, y: 0.0, width: 3840.0, height: 2160.0, scale: 1.5 },
                Screen { x: 3840.0, y: 0.0, width: 1920.0, height: 1080.0, scale: 1.0 },
            ];
            let w = b(4000.0, 100.0, 800.0, 600.0);
            assert_eq!(screen_of(&w, &screens, false), Some(1));
            assert_eq!(ring(&w, Some(&screens[1]), false), Rect { x: 3994.0, y: 94.0, width: 812.0, height: 612.0 });
            // Mostly off every screen's centre test, but over the first: the one it covers most.
            assert_eq!(screen_of(&b(-500.0, 10.0, 700.0, 300.0), &screens, false), Some(0));
            assert_eq!(screen_of(&b(-900.0, -900.0, 100.0, 100.0), &screens, false), None);
        }

        #[test]
        fn r29_a_mac_stays_in_points() {
            // A Retina Mac: 2880 by 1800 pixels at 2x, the driver's bounds in points.
            let screens = [Screen { x: 0.0, y: 0.0, width: 2880.0, height: 1800.0, scale: 2.0 }];
            let w = b(100.0, 80.0, 900.0, 600.0);
            assert_eq!(screen_of(&w, &screens, true), Some(0));
            assert_eq!(ring(&w, Some(&screens[0]), true), Rect { x: 94.0, y: 74.0, width: 912.0, height: 612.0 });
            assert_eq!(pill(Some(&screens[0]), true), Rect { x: 560.0, y: 34.0, width: 320.0, height: 48.0 });
            // No screen known: as given.
            assert_eq!(ring(&w, None, true), Rect { x: 94.0, y: 74.0, width: 912.0, height: 612.0 });
        }
    }
}
