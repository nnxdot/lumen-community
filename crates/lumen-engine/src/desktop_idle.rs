//! Read only system idle duration and session availability. Unknown => keep notifying.
use std::time::Duration;
#[cfg(target_os = "macos")]
pub fn sample() -> Option<Duration> {
    use std::ffi::{c_char, c_void};
    type Ref = *const c_void;
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state: i32, event: u32) -> f64;
        fn CGSessionCopyCurrentDictionary() -> Ref;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFStringCreateWithCString(allocator: Ref, s: *const c_char, encoding: u32) -> Ref;
        fn CFDictionaryGetValue(dict: Ref, key: Ref) -> Ref;
        fn CFRelease(obj: Ref);
        static kCFBooleanTrue: Ref;
        static kCFBooleanFalse: Ref;
    }
    // SAFETY: dictionary owns its borrowed values. Release only the copied dictionary
    // and our temporary keys. No keyboard taps or input permissions are involved.
    unsafe {
        let session = CGSessionCopyCurrentDictionary();
        if session.is_null() {
            return None;
        }
        let value = |s: &std::ffi::CStr| {
            let k = CFStringCreateWithCString(std::ptr::null(), s.as_ptr(), 0x08000100);
            if k.is_null() {
                return std::ptr::null();
            }
            let v = CFDictionaryGetValue(session, k);
            CFRelease(k);
            v
        };
        let locked = value(c"CGSSessionScreenIsLocked") == kCFBooleanTrue
            || value(c"kCGSSessionOnConsoleKey") == kCFBooleanFalse;
        CFRelease(session);
        if locked {
            None
        } else {
            Duration::try_from_secs_f64(CGEventSourceSecondsSinceLastEventType(0, u32::MAX)).ok()
        }
    }
}
#[cfg(target_os = "windows")]
pub fn sample() -> Option<Duration> {
    #[repr(C)]
    struct Input {
        size: u32,
        time: u32,
    }
    type Handle = *mut std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetLastInputInfo(p: *mut Input) -> i32;
        fn OpenInputDesktop(flags: u32, inherit: i32, access: u32) -> Handle;
        fn GetUserObjectInformationW(h: Handle, index: i32, buffer: *mut u16, size: u32, needed: *mut u32) -> i32;
        fn CloseDesktop(h: Handle) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetTickCount() -> u32;
    }
    // SAFETY: read-only desktop handle, bounded UTF-16 name and correctly sized LASTINPUTINFO.
    unsafe {
        let h = OpenInputDesktop(0, 0, 1);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 128];
        let mut needed = 0;
        let ok = GetUserObjectInformationW(h, 2, buf.as_mut_ptr(), 256, &mut needed);
        CloseDesktop(h);
        let mut input = Input { size: std::mem::size_of::<Input>() as u32, time: 0 };
        if ok == 0
            || !String::from_utf16_lossy(&buf[..buf.iter().position(|x| *x == 0)?]).eq_ignore_ascii_case("default")
            || GetLastInputInfo(&mut input) == 0
        {
            return None;
        }
        Some(Duration::from_millis(GetTickCount().wrapping_sub(input.time) as u64))
    }
}
#[cfg(target_os = "linux")]
pub fn sample() -> Option<Duration> {
    fn read(cmd: &str, args: &[&str]) -> Option<String> {
        let out =
            std::process::Command::new("/usr/bin/timeout").args(["-k", "0.1", "0.6", cmd]).args(args).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    }
    let dbus = |bus: &str, path: &str, method: &str| {
        read("/usr/bin/gdbus", &["call", "--session", "--dest", bus, "--object-path", path, "--method", method])
    };
    let unlocked = read("/usr/bin/loginctl", &["show-session", "self", "-p", "LockedHint", "-p", "Active"])
        .map(|s| s.contains("LockedHint=no") && s.contains("Active=yes"))
        .or_else(|| {
            dbus("org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver", "org.freedesktop.ScreenSaver.GetActive")
                .map(|s| s == "(false,)")
        })?;
    if !unlocked {
        return None;
    }
    let ms = dbus(
        "org.gnome.Mutter.IdleMonitor",
        "/org/gnome/Mutter/IdleMonitor/Core",
        "org.gnome.Mutter.IdleMonitor.GetIdletime",
    )
    .and_then(|s| s.strip_prefix("(uint64 ")?.strip_suffix(",)")?.parse().ok())
    .or_else(|| read("/usr/bin/xprintidle", &[])?.parse().ok())?;
    Some(Duration::from_millis(ms))
}
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub fn sample() -> Option<Duration> {
    None
}
