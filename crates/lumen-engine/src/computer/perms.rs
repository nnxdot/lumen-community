//! r27-computer: the computer's own permissions, as Lumen holds them. On a Mac, Accessibility (control apps) and Screen
//! Recording (see the screen) are asked as Lumen: Cua Driver runs as the engine's child, and the engine as Lumen's,
//! so the Mac counts both as Lumen. Windows and Linux ask for neither.
//!
//! r28-computer (item 117), checked against the real driver's EMBEDDING.md: macOS gives these to the *responsible*
//! app, the one at the top of a program's launch chain. Lumen.app starts the engine and the engine starts Cua Driver
//! directly and embedded (`driver::launch`), so all three are Lumen: the engine's own check below is the driver's, and
//! the Settings rows, the system's own prompt and "Open System Settings" all point at Lumen. (A standalone driver would
//! have been "CuaDriver", a second switch; that is why it is never started so.) The engine reads which app that is
//! ([`asks_as`]), so the rows name the right one even when the engine was started some other way (a terminal).
//! The tests' stand-in driver says "Allowed" without asking the Mac, and only the stand-in: a real Cua Driver named
//! by `LUMEN_CUA_DRIVER` gets the real check.

use lumen_proto::{ComputerLimit, ComputerPerm, ComputerPerms, PermState};

/// The tests' stand-in driver is the one `LUMEN_CUA_DRIVER` names (`src/bin/lumen-cua-standin.rs`).
pub fn standin() -> bool {
    is_standin(std::env::var_os("LUMEN_CUA_DRIVER").as_deref())
}

fn is_standin(p: Option<&std::ffi::OsStr>) -> bool {
    p.is_some_and(|p| std::path::Path::new(p).file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("lumen-cua-standin")))
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        pub fn AXIsProcessTrusted() -> bool;
        pub fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
        pub static kAXTrustedCheckOptionPrompt: *const c_void;
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        pub fn CGPreflightScreenCaptureAccess() -> bool;
        pub fn CGRequestScreenCaptureAccess() -> bool;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        pub static kCFBooleanTrue: *const c_void;
        pub static kCFTypeDictionaryKeyCallBacks: c_void;
        pub static kCFTypeDictionaryValueCallBacks: c_void;
        pub fn CFDictionaryCreate(
            allocator: *const c_void,
            keys: *const *const c_void,
            values: *const *const c_void,
            count: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> *const c_void;
        pub fn CFRelease(cf: *const c_void);
    }

    /// Asks the Mac to list Lumen under Accessibility (its own prompt, once), so she finds it there.
    pub fn ask_accessibility() {
        // SAFETY: Apple's documented call with a one-entry CFDictionary made and released here.
        unsafe {
            let keys = [kAXTrustedCheckOptionPrompt];
            let values = [kCFBooleanTrue];
            let d = CFDictionaryCreate(
                std::ptr::null(),
                keys.as_ptr(),
                values.as_ptr(),
                1,
                &raw const kCFTypeDictionaryKeyCallBacks,
                &raw const kCFTypeDictionaryValueCallBacks,
            );
            if !d.is_null() {
                AXIsProcessTrustedWithOptions(d);
                CFRelease(d);
            }
        }
    }
}

/// The permissions as they stand now. Under the tests' stand-in driver, never read from the Mac.
pub fn read() -> ComputerPerms {
    if standin() {
        return ComputerPerms { accessibility: PermState::Allowed, screen: PermState::Allowed, asks_as: Some("Lumen".into()) };
    }
    #[cfg(target_os = "macos")]
    {
        // SAFETY: plain reads with no arguments.
        let (ax, sc) = unsafe { (mac::AXIsProcessTrusted(), mac::CGPreflightScreenCaptureAccess()) };
        let st = |b: bool| if b { PermState::Allowed } else { PermState::NotYet };
        ComputerPerms { accessibility: st(ax), screen: st(sc), asks_as: asks_as() }
    }
    #[cfg(not(target_os = "macos"))]
    {
        ComputerPerms { accessibility: PermState::NotNeeded, screen: PermState::NotNeeded, asks_as: None }
    }
}

/// macOS: the app the system asks these for, by the name its settings list: the engine's responsible process (the
/// private `responsibility_get_pid_responsible_for_pid`, looked up at run time so a Mac without it still starts), its
/// program's path, and the `.app` it sits in. Lumen.app's engine says "Lumen" (or "Lumen Next" for a test build).
#[cfg(target_os = "macos")]
pub fn asks_as() -> Option<String> {
    type Responsible = unsafe extern "C" fn(libc::pid_t) -> libc::pid_t;
    // SAFETY: dlsym with a NUL-ended name; the symbol, when there, has this signature (Apple's own use since 10.14).
    let f = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"responsibility_get_pid_responsible_for_pid".as_ptr()) };
    let me = std::process::id() as libc::pid_t;
    let pid = if f.is_null() {
        me
    } else {
        // SAFETY: the function found above, called with our own pid.
        let r = unsafe { std::mem::transmute::<*mut libc::c_void, Responsible>(f)(me) };
        if r > 0 { r } else { me }
    };
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the buffer is as long as we say.
    let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    if n <= 0 {
        return None;
    }
    app_name(&String::from_utf8_lossy(&buf[..n as usize]))
}

/// The name an app is listed by, from its program's path: the outermost `.app` it sits in, else the program itself.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn app_name(path: &str) -> Option<String> {
    let p = std::path::Path::new(path);
    let app = p.ancestors().filter_map(|a| a.file_name()?.to_str()).filter(|n| n.ends_with(".app")).last();
    match app {
        Some(a) => Some(a.trim_end_matches(".app").to_string()),
        None => p.file_name()?.to_str().map(str::to_string),
    }
}

/// r28-computer: where Cua Driver can't work fully on this computer (Linux's sessions; see `ComputerLimit`). Read from
/// the engine's own environment, which is the desktop session's when Lumen started it.
pub fn limit() -> Option<ComputerLimit> {
    if !cfg!(target_os = "linux") || standin() {
        return None;
    }
    let v = |k: &str| std::env::var(k).ok().filter(|s| !s.is_empty());
    limit_for(v("XDG_SESSION_TYPE").as_deref(), v("XDG_CURRENT_DESKTOP").as_deref(), v("DISPLAY").is_some(), v("WAYLAND_DISPLAY").is_some())
}

/// [`limit`], from what it reads: a Linux session's type, its desktop, and whether it has an X or a Wayland display.
pub fn limit_for(session: Option<&str>, desktop: Option<&str>, x: bool, wayland: bool) -> Option<ComputerLimit> {
    if !x && !wayland {
        return Some(ComputerLimit::NoDisplay);
    }
    let on_wayland = session.map_or(wayland && !x, |s| s.eq_ignore_ascii_case("wayland"));
    if !on_wayland {
        return None;
    }
    let d = desktop.unwrap_or("").to_ascii_lowercase();
    Some(if d.contains("gnome") || d.contains("unity") {
        ComputerLimit::WaylandGnome
    } else if d.contains("kde") || d.contains("plasma") {
        ComputerLimit::WaylandKde
    } else {
        ComputerLimit::Wayland
    })
}

/// Opens the computer's own settings at one permission (and asks the Mac to list Lumen there first).
pub fn open(which: ComputerPerm) -> Result<(), String> {
    if standin() {
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        let pane = match which {
            ComputerPerm::Accessibility => {
                mac::ask_accessibility();
                "Privacy_Accessibility"
            }
            ComputerPerm::Screen => {
                // SAFETY: no arguments; it lists Lumen under Screen Recording.
                unsafe { mac::CGRequestScreenCaptureAccess() };
                "Privacy_ScreenCapture"
            }
            ComputerPerm::Unknown => return Err("no such permission".into()),
        };
        std::process::Command::new("/usr/bin/open")
            .arg(format!("x-apple.systempreferences:com.apple.preference.security?{pane}"))
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = which;
        Err("this computer asks for no such permission".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_asked_for_is_the_outermost_app() {
        assert_eq!(app_name("/Applications/Lumen.app/Contents/MacOS/lumen-next").as_deref(), Some("Lumen"));
        assert_eq!(app_name("/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal").as_deref(), Some("Terminal"));
        assert_eq!(
            app_name("/Applications/Lumen Next.app/Contents/Frameworks/Helper.app/Contents/MacOS/helper").as_deref(),
            Some("Lumen Next")
        );
        assert_eq!(app_name("/usr/local/bin/lumen-engine").as_deref(), Some("lumen-engine"));
    }

    /// The real lookup on this Mac: the test's own responsible app (the terminal or editor that ran it), never empty.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_mac_names_the_app_it_asks_for() {
        let a = asks_as();
        assert!(a.as_deref().is_some_and(|a| !a.is_empty()), "{a:?}");
        eprintln!("asks as {a:?}");
    }

    #[test]
    fn linux_says_plainly_where_it_cant_work() {
        assert_eq!(limit_for(Some("x11"), Some("GNOME"), true, false), None);
        assert_eq!(limit_for(Some("wayland"), Some("ubuntu:GNOME"), true, true), Some(ComputerLimit::WaylandGnome));
        assert_eq!(limit_for(Some("wayland"), Some("KDE"), true, true), Some(ComputerLimit::WaylandKde));
        assert_eq!(limit_for(Some("wayland"), Some("sway"), false, true), Some(ComputerLimit::Wayland));
        assert_eq!(limit_for(None, None, false, false), Some(ComputerLimit::NoDisplay));
        assert_eq!(limit_for(None, None, true, false), None);
    }

    #[test]
    fn only_the_tests_standin_skips_the_real_check() {
        let p = |s: &str| is_standin(Some(std::ffi::OsStr::new(s)));
        assert!(!p("/Applications/Cua/cua-driver"), "a real driver named by LUMEN_CUA_DRIVER gets the real check");
        assert!(!p("C:\\Tools\\cua-driver.exe"));
        assert!(p("/target/debug/lumen-cua-standin"));
        assert!(!is_standin(None));
    }
}
