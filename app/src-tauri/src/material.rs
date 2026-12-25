//! The window's material behind the thread list and the thread (round 12, lane mica; UI-RULES.md rule 5's exception;
//! docs/reports/R12-MICA.md): Mica on Windows 11, the sidebar's vibrancy on a Mac. The system draws it; the page does
//! no blur of its own, so it costs nothing at rest.
//!
//! - **Where it can be.** The main window only, made transparent at its making (window.rs `open`) on Windows 11 (build
//!   22000 and later) and on a Mac. Windows 10 and Linux never make the window transparent, so there the window is
//!   exactly as before. A thread or a side chat in a window of its own is never transparent.
//! - **When it is on.** The person's setting (Settings → General → Appearance, "Translucent sidebar", on unless turned
//!   off), and the system allowing it: on Windows "Transparency effects" (`EnableTransparency` under
//!   `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`) on and battery saver off; on a Mac, Reduce
//!   transparency off. Each is read again whenever the window comes to the front (no timer, no watcher), so turning one
//!   of them in the system's settings is followed when the person comes back. No Acrylic fallback anywhere.
//! - **On**, the window's background is clear and the material is put on it in Lumen's own theme (`MicaLight` or
//!   `MicaDark`; on a Mac the sidebar's material, following the window's active state, in the window's appearance,
//!   which put_theme sets). **Off**, the material is taken away and the window's ground is the theme's ground, as
//!   before this round.
//! - **The page** is told through `shell_prefs` (`translucent`, `material`) and the event `lumen://material` ("on" or
//!   "off") when it changes; only then are its grounds translucent (src/lib/window/material.svelte.ts, material.css).

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{Emitter, WebviewWindow};

use crate::{log::log, prefs, window::MAIN};

/// The main window was made transparent, so the material can show through it.
static CLEAR: AtomicBool = AtomicBool::new(false);
/// The material is on the main window now.
static ON: AtomicBool = AtomicBool::new(false);
/// What the system allowed when last read (for the log, and to know when to put it again).
static ALLOWED: AtomicBool = AtomicBool::new(true);
/// The theme the material was put in.
static FROSTED: AtomicBool = AtomicBool::new(false);
static DARK: AtomicBool = AtomicBool::new(false);

/// Windows 11's first build: Mica is Windows 11's (window-vibrancy's own test, `is_undocumented_mica_supported`).
#[cfg(any(windows, test))]
const WIN11: u32 = 22000;

/// Whether a Windows build has Mica.
#[cfg(any(windows, test))]
fn has_mica(build: u32) -> bool {
    build >= WIN11
}

/// Whether this computer can show the material: Windows 11 and a Mac. Not Windows 10, not Linux.
pub fn capable() -> bool {
    #[cfg(windows)]
    {
        has_mica(windows_version::OsVersion::current().build)
    }
    #[cfg(target_os = "macos")]
    {
        true
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        false
    }
}

/// Whether the system lets the material show now (read fresh each time: a registry value and the power state on
/// Windows, one property on a Mac).
pub fn system_allows() -> bool {
    #[cfg(windows)]
    {
        transparency_effects() && !battery_saver()
    }
    #[cfg(target_os = "macos")]
    {
        !reduce_transparency()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        false
    }
}

/// Windows: Settings → Personalization → Colors → Transparency effects. Absent is on (Windows' own default).
#[cfg(windows)]
fn transparency_effects() -> bool {
    windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_u32("EnableTransparency"))
        .map(|v| v != 0)
        .unwrap_or(true)
}

/// Windows: battery saver (energy saver) is on; Windows then draws Mica flat, so the list goes opaque instead.
#[cfg(windows)]
fn battery_saver() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s = SYSTEM_POWER_STATUS::default();
    // SAFETY: a plain out-parameter the call fills.
    unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.SystemStatusFlag == 1
}

/// A Mac: System Settings → Accessibility → Display → Reduce transparency.
#[cfg(target_os = "macos")]
fn reduce_transparency() -> bool {
    use objc2::{class, msg_send, runtime::AnyObject};
    // SAFETY: NSWorkspace's shared instance and one BOOL property of it; AppKit is loaded in every Tauri app.
    unsafe {
        let ws: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        if ws.is_null() {
            return false;
        }
        let reduce: bool = msg_send![ws, accessibilityDisplayShouldReduceTransparency];
        reduce
    }
}

/// The person's setting: on unless turned off.
pub fn wanted() -> bool {
    prefs::get().translucent != Some(false)
}

/// Whether the material is on for a window: the main one, made clear, the system allowing it, the person wanting it.
pub fn decide(main: bool, clear: bool, allows: bool, wanted: bool) -> bool {
    main && clear && allows && wanted
}

/// window.rs `open`: the main window was made (again, after it was closed to the tray), transparent or not; it has no
/// material yet.
pub fn made(clear: bool) {
    CLEAR.store(clear, Ordering::SeqCst);
    ON.store(false, Ordering::SeqCst);
}

/// Whether the main window was made transparent.
pub fn clear() -> bool {
    CLEAR.load(Ordering::SeqCst)
}

/// Whether the material is on the main window now.
pub fn on() -> bool {
    ON.load(Ordering::SeqCst)
}

/// Puts the material on a window or takes it away, in the theme given; answers whether it is on. Off, nothing is put on
/// the window (the caller puts the theme's ground), except taking away a material that was on.
pub fn put(w: &WebviewWindow, dark: bool) -> bool {
    let main = w.label() == MAIN;
    if !main || !clear() {
        return false;
    }
    let allows = system_allows();
    if ALLOWED.swap(allows, Ordering::SeqCst) != allows {
        log(&format!("the system {} the window's material now", if allows { "allows" } else { "does not allow" }));
    }
    let mut on = decide(main, true, allows, wanted());
    let was = ON.load(Ordering::SeqCst);
    // Put again only when something changed: a Mac's material is a view put under the page, made anew each time.
    let glass = cfg!(windows) && prefs::get().frosted == Some(true);
    let replacing = was && FROSTED.load(Ordering::SeqCst) != glass;
    if on && (!was || replacing || DARK.load(Ordering::SeqCst) != dark) {
        if replacing {
            let _ = w.set_effects(None);
        }
        match w.set_effects(effects(dark, glass)) {
            Ok(()) => {
                FROSTED.store(glass, Ordering::SeqCst);
                DARK.store(dark, Ordering::SeqCst);
                clear_ground(w);
            }
            Err(error) => {
                // Keep the web surface opaque and retry on the next focus or theme change.
                log(&format!("could not apply the window material: {error}"));
                on = false;
            }
        }
    }
    if !on && was {
        let _ = w.set_effects(None);
    }
    if ON.swap(on, Ordering::SeqCst) != on {
        log(&format!("the window's material is {}", if on { "on" } else { "off" }));
        let _ = w.emit_to(MAIN, "lumen://material", if on { "on" } else { "off" });
    }
    on
}

/// A clear ground for the material to show through. On Windows the window's own layer gets no colour at all (tao
/// fills a colour's red, green and blue on erase, whatever its alpha) and the web view a clear one; on a Mac the
/// window's background is made clear (the web view draws none of its own in a transparent window).
fn clear_ground(w: &WebviewWindow) {
    let none = tauri::window::Color(0, 0, 0, 0);
    #[cfg(windows)]
    {
        let wv: &tauri::Webview = w.as_ref();
        let _ = wv.window().set_background_color(None);
        let _ = wv.set_background_color(Some(none));
    }
    #[cfg(not(windows))]
    let _ = w.set_background_color(Some(none));
}

/// The material for each system: Mica in Lumen's own theme on Windows; the sidebar's on a Mac, following whether the
/// window is active (as a Mac's own sidebars do), in the window's appearance.
fn effects(dark: bool, glass: bool) -> tauri::utils::config::WindowEffectsConfig {
    use tauri::window::{Effect, EffectsBuilder};
    #[cfg(target_os = "macos")]
    {
        let _ = (dark, glass);
        EffectsBuilder::new()
            .effect(Effect::Sidebar)
            .state(tauri::window::EffectState::FollowsWindowActiveState)
            .build()
    }
    #[cfg(not(target_os = "macos"))]
    {
        if glass {
            return EffectsBuilder::new().effect(Effect::Acrylic).build();
        }
        EffectsBuilder::new().effect(if dark { Effect::MicaDark } else { Effect::MicaLight }).build()
    }
}

/// What `shell_prefs` says of it: `translucent` (the setting) and `material` ("on" or "off": what the window does
/// now), only for the main window where it can be at all; nothing elsewhere, so the setting is absent there.
pub fn to_json(v: &mut serde_json::Value, main: bool) {
    if main && clear() {
        #[cfg(windows)]
        {
            v["frosted"] = serde_json::json!(prefs::get().frosted.unwrap_or(false));
        }
        v["translucent"] = serde_json::json!(wanted());
        v["material"] = serde_json::json!(if on() { "on" } else { "off" });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mica_is_windows_11s() {
        assert!(!has_mica(19045), "Windows 10 22H2");
        assert!(has_mica(22000), "Windows 11 21H2");
        assert!(has_mica(26100), "Windows 11 24H2");
    }

    #[test]
    fn on_only_with_all_four() {
        assert!(decide(true, true, true, true));
        assert!(!decide(false, true, true, true), "a window of its own");
        assert!(!decide(true, false, true, true), "a window not made clear: Windows 10, Linux");
        assert!(!decide(true, true, false, true), "transparency off, battery saver, Reduce transparency");
        assert!(!decide(true, true, true, false), "the setting off");
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    #[test]
    fn linux_never() {
        assert!(!capable());
        assert!(!system_allows());
    }

    #[cfg(windows)]
    #[test]
    fn windows_reads_its_build_the_registry_and_the_power_state() {
        let build = windows_version::OsVersion::current().build;
        assert!(build >= 10240, "a real Windows build, not zero: {build}");
        assert_eq!(capable(), build >= WIN11);
        assert_eq!(system_allows(), transparency_effects() && !battery_saver());
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut s = SYSTEM_POWER_STATUS::default();
        // SAFETY: a plain out-parameter the call fills.
        assert!(unsafe { GetSystemPowerStatus(&mut s) }.is_ok(), "the power state is read");
    }

    #[test]
    fn the_setting_reads_none_as_on() {
        let p: prefs::Prefs = serde_json::from_str("{}").unwrap();
        assert_eq!(p.translucent, None);
        let p: prefs::Prefs = serde_json::from_str(r#"{"translucent":false}"#).unwrap();
        assert_eq!(p.translucent, Some(false));
        assert!(!serde_json::to_string(&prefs::Prefs::default()).unwrap().contains("translucent"));
    }
}
