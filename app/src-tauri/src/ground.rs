//! Round 23 (lane nightstart): the ground of the look the page last showed, in each mode, kept in the app's own folder
//! (`window-ground.json`), so the window opens in it before the page runs (src/lib/theme/ground.ts sends it with
//! `shell_set_prefs`). A computer's window takes it in place of Next's own light or dark ground (window.rs); an
//! iPhone's or iPad's web view at start (lib.rs), where the system's own background (white in light) showed before.
//! Android keeps its own copy in its preferences (MainActivity.kt), since its window is painted before Rust runs.

use std::{
    path::PathBuf,
    sync::{Mutex, OnceLock},
};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ground {
    /// `#rrggbb` in light and in dark.
    pub light: String,
    pub dark: String,
    /// The page's theme setting (`light`, `dark`, `system`) when it sent them: on a phone, where the shell keeps no
    /// theme of its own, which of the two to start in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
}

static DIR: OnceLock<PathBuf> = OnceLock::new();
static KEPT: OnceLock<Mutex<Option<Ground>>> = OnceLock::new();

/// The app's own folder, at start.
pub fn set_dir(dir: &std::path::Path) {
    let _ = DIR.set(dir.to_path_buf());
}

fn file() -> Option<PathBuf> {
    DIR.get().map(|d| d.join("window-ground.json"))
}

fn cell() -> &'static Mutex<Option<Ground>> {
    KEPT.get_or_init(|| Mutex::new(file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|s| parse(&s))))
}

/// A kept file read back: only two `#rrggbb` and a known theme count.
pub fn parse(s: &str) -> Option<Ground> {
    let g: Ground = serde_json::from_str(s).ok()?;
    let theme = g.theme.filter(|t| ["light", "dark", "system"].contains(&t.as_str()));
    Some(Ground { light: hex(&g.light)?, dark: hex(&g.dark)?, theme })
}

fn hex(s: &str) -> Option<String> {
    (s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())).then(|| s.to_ascii_lowercase())
}

/// The colour of `#rrggbb`.
pub fn colour(s: &str) -> Option<(u8, u8, u8)> {
    let s = hex(s)?;
    let n = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    Some((n(1)?, n(3)?, n(5)?))
}

pub fn get() -> Option<Ground> {
    cell().lock().unwrap_or_else(|p| p.into_inner()).clone()
}

/// Keeps what the page sent (checked), and answers whether it changed.
pub fn keep(light: &str, dark: &str, theme: Option<&str>) -> bool {
    let Some(g) = parse(&serde_json::json!({ "light": light, "dark": dark, "theme": theme }).to_string()) else { return false };
    let mut kept = cell().lock().unwrap_or_else(|p| p.into_inner());
    if kept.as_ref() == Some(&g) {
        return false;
    }
    if let Some(path) = file() {
        let tmp = path.with_extension("json.tmp");
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(&path))
            .and_then(|_| std::fs::write(&tmp, serde_json::to_vec(&g).expect("ground serialize")))
            .and_then(|_| std::fs::rename(&tmp, &path));
    }
    *kept = Some(g);
    true
}

/// The page's theme setting changed (a phone's shell keeps no theme of its own): kept with the grounds.
pub fn set_theme(theme: &str) {
    if let Some(g) = get() {
        keep(&g.light, &g.dark, Some(theme));
    }
}

/// The ground for a window in one mode, if one is kept.
pub fn for_mode(dark: bool) -> Option<(u8, u8, u8)> {
    let g = get()?;
    colour(if dark { &g.dark } else { &g.light })
}

/// On a phone at start: the ground to open in, from the kept theme setting. Under Match the system, only when both
/// grounds are on the same side (both dark or both light); otherwise None, and the system's own background (which
/// follows its light or dark) stays.
pub fn at_start_phone(g: &Ground) -> Option<(u8, u8, u8)> {
    match g.theme.as_deref() {
        Some("dark") => colour(&g.dark),
        Some("system") => {
            let (l, d) = (colour(&g.light)?, colour(&g.dark)?);
            (dark(l) == dark(d)).then_some(d)
        }
        _ => colour(&g.light),
    }
}

/// Whether a ground is dark (relative luminance under 0.2, as ground.ts says).
pub fn dark((r, g, b): (u8, u8, u8)) -> bool {
    let f = |x: u8| {
        let x = x as f64 / 255.0;
        if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b) < 0.2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_back_only_what_is_sound() {
        let g = parse(r##"{"light":"#F6F1E7","dark":"#101418","theme":"dark"}"##).unwrap();
        assert_eq!(g.light, "#f6f1e7");
        assert_eq!(g.theme.as_deref(), Some("dark"));
        assert!(parse(r##"{"light":"white","dark":"#101418"}"##).is_none());
        assert!(parse(r##"{"light":"#fff","dark":"#101418"}"##).is_none());
        assert_eq!(parse(r##"{"light":"#ffffff","dark":"#101418","theme":"sepia"}"##).unwrap().theme, None);
        assert!(parse("not json").is_none());
    }

    #[test]
    fn a_phone_starts_in_the_kept_mode() {
        let g = |theme: &str, light: &str| Ground { light: light.into(), dark: "#101418".into(), theme: Some(theme.into()) };
        assert_eq!(at_start_phone(&g("dark", "#f6f1e7")), Some((0x10, 0x14, 0x18)));
        assert_eq!(at_start_phone(&g("light", "#f6f1e7")), Some((0xf6, 0xf1, 0xe7)));
        // Match the system with a light and a dark ground: the system's own background, which follows it.
        assert_eq!(at_start_phone(&g("system", "#f6f1e7")), None);
        // A dark custom look in both modes: dark whatever the system.
        assert_eq!(at_start_phone(&g("system", "#202020")), Some((0x10, 0x14, 0x18)));
        assert!(dark((0x1d, 0x1a, 0x15)));
        assert!(!dark((0xf6, 0xf1, 0xe7)));
    }
}
