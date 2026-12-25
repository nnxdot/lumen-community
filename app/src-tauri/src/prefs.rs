//! The shell's own settings on a computer, in `shell-prefs.json` in the data folder: whether closing the window
//! quits, and whether the person has been told once that it keeps running. Start at login is the system's own state
//! (the autostart plugin), read and set there, so nothing here can disagree with it. The accent colour and the theme
//! are kept here too, so the person's choice outlives the web view's own storage, and the window opens in the theme
//! before the page runs (window.rs).

use std::{
    path::PathBuf,
    sync::{Mutex, OnceLock},
};

use serde::{Deserialize, Serialize};

use crate::log::log;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    /// Closing the window quits Lumen Next, as before this round. Off: it keeps running in the tray.
    pub close_quits: bool,
    /// The person was told, once, that closing the window leaves it running.
    pub told_tray: bool,
    /// The person's accent colour (polish 12): `teal`, `blue`, `plum`, `orange` or `ink`; none until chosen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    /// The working effects (polish 79): `off`, `calm` or `full`; none until chosen (the app reads none as Calm).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effects: Option<String>,
    /// The theme (polish 26): `light`, `dark` or `system`; none until chosen (read as Light).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// Translucent sidebar (round 12, material.rs): the window's material behind the thread list where the system
    /// has one; none until chosen (read as on).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translucent: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frosted: Option<bool>,
}

/// The accents the app knows; anything else is not kept.
pub const ACCENTS: [&str; 5] = ["teal", "blue", "plum", "orange", "ink"];

/// The working effects the app knows; anything else is not kept.
pub const EFFECTS: [&str; 3] = ["off", "calm", "full"];

/// The themes the app knows; anything else is not kept.
pub const THEMES: [&str; 3] = ["light", "dark", "system"];

static PREFS: OnceLock<Mutex<Prefs>> = OnceLock::new();

fn file() -> Option<PathBuf> {
    lumen_proto::data_dir().map(|d| d.join("shell-prefs.json"))
}

fn cell() -> &'static Mutex<Prefs> {
    PREFS.get_or_init(|| {
        let p = file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Mutex::new(p)
    })
}

pub fn get() -> Prefs {
    cell().lock().unwrap_or_else(|p| p.into_inner()).clone()
}

/// Changes the settings and writes them (through a temporary file, so a crash leaves the old or the new).
pub fn change(f: impl FnOnce(&mut Prefs)) -> Prefs {
    let p = {
        let mut p = cell().lock().unwrap_or_else(|p| p.into_inner());
        f(&mut p);
        p.clone()
    };
    if let Some(path) = file() {
        let tmp = path.with_extension("json.tmp");
        let r = std::fs::create_dir_all(path.parent().unwrap_or(&path))
            .and_then(|_| std::fs::write(&tmp, serde_json::to_vec_pretty(&p).expect("prefs serialize")))
            .and_then(|_| std::fs::rename(&tmp, &path));
        if let Err(e) = r {
            log(&format!("the shell's settings could not be saved: {e}"));
        }
    }
    p
}
