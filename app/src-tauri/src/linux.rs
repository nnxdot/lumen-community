//! What a Linux desktop has and lacks, asked of the session's bus each time it matters (docs/BUILD.md, "Linux"):
//!
//! - **A tray.** The tray's icon is a StatusNotifierItem (libayatana-appindicator); it shows only where a host draws
//!   such icons: KDE, Cinnamon, MATE, XFCE and Budgie do, Ubuntu's GNOME does through its AppIndicator extension, a
//!   plain GNOME (Fedora's, Debian's) does not. Without one, closing the window leaves Lumen Next running with no icon,
//!   and the words say so: open it again from the apps.
//! - **Notifications, and their keys.** A notification server (`org.freedesktop.Notifications`) may be missing
//!   (a bare window manager), and one that is there may show no keys on a notice (its capabilities lack `actions`):
//!   then a request's Allow once and Deny wait in the app.
//! - **Wayland or X11**, for the log.
//!
//! Each question is a local D-Bus call with a short timeout, on GLib's own session connection (the one GTK holds).

use gio::prelude::*;
use serde_json::{Value, json};

use crate::log::log;

/// What the desktop offers now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Desktop {
    /// A host that draws tray icons is registered.
    pub tray: bool,
    /// A notification server is running or can be started.
    pub notices: bool,
    /// Its notices carry keys (Allow once, Deny).
    pub actions: bool,
    pub wayland: bool,
}

impl Desktop {
    pub fn to_json(self) -> Value {
        json!({ "tray": self.tray, "notices": self.notices, "actions": self.actions, "session": if self.wayland { "wayland" } else { "x11" } })
    }
}

/// A call's timeout: the session's bus answers in a few milliseconds when it is there at all.
const TIMEOUT_MS: i32 = 400;

fn bus() -> Option<gio::DBusConnection> {
    gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()
}

fn call(c: &gio::DBusConnection, dest: &str, path: &str, iface: &str, method: &str, args: Option<&glib::Variant>) -> Option<glib::Variant> {
    c.call_sync(Some(dest), path, iface, method, args, None, gio::DBusCallFlags::NONE, TIMEOUT_MS, gio::Cancellable::NONE).ok()
}

fn has_owner(c: &gio::DBusConnection, name: &str) -> bool {
    let args = (name,).to_variant();
    call(c, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner", Some(&args))
        .and_then(|v| v.get::<(bool,)>())
        .is_some_and(|(b,)| b)
}

fn activatable(c: &gio::DBusConnection, name: &str) -> bool {
    call(c, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ListActivatableNames", None)
        .and_then(|v| v.get::<(Vec<String>,)>())
        .is_some_and(|(names,)| names.iter().any(|n| n == name))
}

/// A host draws tray icons: the watcher is there and says a host registered with it.
fn tray(c: &gio::DBusConnection) -> bool {
    const WATCHER: &str = "org.kde.StatusNotifierWatcher";
    if !has_owner(c, WATCHER) {
        return false;
    }
    let args = (WATCHER, "IsStatusNotifierHostRegistered").to_variant();
    call(c, WATCHER, "/StatusNotifierWatcher", "org.freedesktop.DBus.Properties", "Get", Some(&args))
        .and_then(|v| v.child_value(0).as_variant())
        .and_then(|v| v.get::<bool>())
        // A watcher that does not say: take it at its word that it is there.
        .unwrap_or(true)
}

fn notices(c: &gio::DBusConnection) -> (bool, bool) {
    const SERVER: &str = "org.freedesktop.Notifications";
    if !has_owner(c, SERVER) && !activatable(c, SERVER) {
        return (false, false);
    }
    let caps = call(c, SERVER, "/org/freedesktop/Notifications", SERVER, "GetCapabilities", None)
        .and_then(|v| v.get::<(Vec<String>,)>())
        .map(|(c,)| c);
    match caps {
        Some(caps) => (true, caps.iter().any(|c| c == "actions")),
        None => (false, false),
    }
}

/// Whether the panel the tray sits on is dark (the tray's mark is then drawn in paper, else in ink). GNOME's top bar
/// (and Unity's, Pantheon's) is dark whatever the theme; elsewhere the desktop's portal says what the person chose
/// (`org.freedesktop.appearance` `color-scheme`: 1 dark, 2 light); with no answer, dark, as most panels are.
pub fn panel_is_dark() -> bool {
    let desk = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_ascii_lowercase();
    if ["gnome", "unity", "pantheon"].iter().any(|d| desk.split(':').any(|x| x == *d)) {
        return true;
    }
    let Some(c) = bus() else { return true };
    let args = ("org.freedesktop.appearance", "color-scheme").to_variant();
    let scheme = call(&c, "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings", "ReadOne", Some(&args))
        .and_then(|v| v.child_value(0).as_variant())
        .and_then(|v| v.get::<u32>().or_else(|| v.as_variant().and_then(|w| w.get::<u32>())));
    scheme != Some(2)
}

/// Whether this app's window is a Wayland one (GTK picks Wayland where the session has it, unless told x11).
pub fn wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
        && std::env::var("GDK_BACKEND").map_or(true, |b| !b.starts_with("x11"))
}

/// The desktop as it is now.
pub fn desktop() -> Desktop {
    let wayland = wayland();
    let Some(c) = bus() else {
        return Desktop { tray: false, notices: false, actions: false, wayland };
    };
    let (notices, actions) = notices(&c);
    Desktop { tray: tray(&c), notices, actions, wayland }
}

/// Once at start: what this desktop has, for the log.
pub fn note_at_start() {
    std::thread::spawn(|| {
        let d = desktop();
        log(&format!(
            "this Linux desktop: {}, {}, {}",
            if d.wayland { "Wayland" } else { "X11" },
            if d.tray { "a tray that shows icons" } else { "no tray that shows icons (the tray's icon will not be seen)" },
            match (d.notices, d.actions) {
                (false, _) => "no notification server",
                (true, false) => "notifications without keys",
                (true, true) => "notifications with keys",
            }
        ));
    });
}

/// Start at login writes `~/.config/autostart/<app>.desktop` (the autostart plugin, through auto-launch) with the
/// program's path as it is in `Exec=`, unquoted: an AppImage under its own name (`Lumen Next_0.1.0_amd64.AppImage`)
/// or in a folder with a space would start `…/Lumen` at login, which is not there (seen 2026-11-25). The line is
/// written again with the path quoted as the Desktop Entry spec says. Nothing when the file is not there.
pub fn quote_autostart(app_name: &str, args: &[&str]) {
    let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) else { return };
    let file = std::path::Path::new(&home).join(".config").join("autostart").join(format!("{app_name}.desktop"));
    let Ok(text) = std::fs::read_to_string(&file) else { return };
    let tail = args.iter().map(|a| format!(" {a}")).collect::<String>();
    let mut changed = false;
    let out: Vec<String> = text
        .lines()
        .map(|l| match l.strip_prefix("Exec=") {
            Some(v) if v.ends_with(&tail) && !v.starts_with('"') => {
                let program = &v[..v.len() - tail.len()];
                let line = format!("Exec={}{tail}", exec_arg(program));
                changed |= line != l;
                line
            }
            _ => l.to_string(),
        })
        .collect();
    if changed {
        match std::fs::write(&file, out.join("\n") + "\n") {
            Ok(()) => log(&format!("start at login: the program's path quoted in {}", file.display())),
            Err(e) => log(&format!("start at login: {} could not be written again: {e}", file.display())),
        }
    }
}

/// One argument of a desktop entry's `Exec=`, quoted where it must be (the Desktop Entry spec, "The Exec key"), then
/// escaped as a string value: `\` doubled, `%` doubled.
fn exec_arg(a: &str) -> String {
    const RESERVED: &[char] = &[' ', '\t', '\n', '"', '\'', '\\', '>', '<', '~', '|', '&', ';', '$', '*', '?', '#', '(', ')', '`'];
    let quoted = if a.contains(RESERVED) {
        let mut q = String::from("\"");
        for c in a.chars() {
            if matches!(c, '"' | '`' | '$' | '\\') {
                q.push('\\');
            }
            q.push(c);
        }
        q.push('"');
        q
    } else {
        a.to_string()
    };
    quoted.replace('\\', "\\\\").replace('%', "%%")
}

#[cfg(test)]
mod tests {
    use super::exec_arg;

    #[test]
    fn an_autostart_path_is_quoted_only_where_it_must_be() {
        assert_eq!(exec_arg("/usr/bin/lumen-next"), "/usr/bin/lumen-next");
        assert_eq!(
            exec_arg("/home/m/Downloads/Lumen Next_0.1.0_amd64.AppImage"),
            "\"/home/m/Downloads/Lumen Next_0.1.0_amd64.AppImage\""
        );
        // `$` and `"` escaped inside the quotes, then every backslash doubled for the string value; `%` doubled.
        assert_eq!(exec_arg("/a b/$x\"y"), "\"/a b/\\\\$x\\\\\"y\"");
        assert_eq!(exec_arg("/a/100%"), "/a/100%%");
    }
}
