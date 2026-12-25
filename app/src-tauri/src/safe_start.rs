//! THEMES.md, "Safe start": holding Shift while Lumen opens on a computer starts it with Next's look (the person's
//! theme is kept). The shell reads the key once, as it starts, before any window shows, and tells the page in
//! `shell_prefs` (`safeStart`). A Mac asks AppKit for the modifier keys held now; Windows asks for Shift's state.
//! Linux has no way that works on both X11 and Wayland without a window of its own, so there it is never set: the
//! page's own ways remain (a look refused twice in a row, and the reset key that always shows).

use std::sync::OnceLock;

static HELD: OnceLock<bool> = OnceLock::new();

/// Reads Shift once, at launch.
pub fn read_at_launch() {
    let held = shift_held();
    let _ = HELD.set(held);
    if held {
        crate::log::log("safe start: Shift was held as Lumen opened, so it opens with Next's look");
    }
}

/// Whether Shift was held as this launch began.
pub fn held() -> bool {
    HELD.get().copied().unwrap_or(false)
}

#[cfg(target_os = "macos")]
fn shift_held() -> bool {
    use objc2::{class, msg_send};
    // SAFETY: a class method of NSEvent that returns the modifier keys held now (NSUInteger); AppKit is loaded in every
    // Tauri app. Shift is NSEventModifierFlagShift, 1 << 17.
    let flags: usize = unsafe { msg_send![class!(NSEvent), modifierFlags] };
    flags & (1 << 17) != 0
}

#[cfg(target_os = "windows")]
fn shift_held() -> bool {
    // SAFETY: GetAsyncKeyState takes a virtual-key code and reads the key's state now; VK_SHIFT is 0x10.
    let s = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x10) };
    (s as u16) & 0x8000 != 0
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn shift_held() -> bool {
    false
}
