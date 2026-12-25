//! The shell's own log: one line per thing that happened, to standard error (logcat on Android, tag `LumenNext`)
//! and to `shell.log` in the data folder (cut when it passes 1 MB at start). On a phone the folder is the app's own,
//! set once it is known. Times are milliseconds since the shell started.

use std::{
    io::Write,
    path::Path,
    sync::{Mutex, OnceLock},
    time::Instant,
};

static START: OnceLock<Instant> = OnceLock::new();
static FILE: OnceLock<Mutex<Option<std::fs::File>>> = OnceLock::new();

fn open_in(dir: &Path) -> Option<std::fs::File> {
    std::fs::create_dir_all(dir).ok()?;
    let path = dir.join("shell.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 1 << 20) {
        let _ = std::fs::remove_file(&path);
    }
    std::fs::OpenOptions::new().create(true).append(true).open(path).ok()
}

/// Marks the start; call first thing.
pub fn start() {
    START.get_or_init(Instant::now);
    FILE.get_or_init(|| {
        // A computer's data folder; a phone has none until the app's own folder is known (set_dir).
        let file = if cfg!(mobile) { None } else { lumen_proto::data_dir().and_then(|d| open_in(&d)) };
        Mutex::new(file)
    });
}

/// The phone's own folder, once it is known (round 19, addons-phone: what add-ons' keys keep beside the pairing).
static DIR: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

/// That folder, on a phone; `None` before it is known and on a computer.
#[allow(dead_code)]
pub fn dir() -> Option<std::path::PathBuf> {
    DIR.lock().ok().and_then(|d| d.clone())
}

/// The folder for `shell.log`, on a phone.
#[allow(dead_code)]
pub fn set_dir(dir: &Path) {
    if let Ok(mut d) = DIR.lock() {
        *d = Some(dir.to_path_buf());
    }
    if let Some(f) = FILE.get()
        && let Ok(mut f) = f.lock()
    {
        *f = open_in(dir);
    }
}

/// Milliseconds since the shell started.
pub fn since_start() -> u128 {
    START.get_or_init(Instant::now).elapsed().as_millis()
}

#[cfg(target_os = "android")]
fn to_system(text: &str) {
    use std::ffi::{CString, c_char, c_int};
    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    }
    if let Ok(line) = CString::new(text.trim_end().replace('\0', " ")) {
        // 4 is ANDROID_LOG_INFO.
        unsafe { __android_log_write(4, c"LumenNext".as_ptr(), line.as_ptr()) };
    }
}

#[cfg(not(target_os = "android"))]
fn to_system(text: &str) {
    eprint!("{text}");
}

pub fn log(line: &str) {
    let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let text = format!("[{wall}] +{}ms {line}\n", since_start());
    to_system(&text);
    if let Some(f) = FILE.get()
        && let Ok(mut f) = f.lock()
        && let Some(f) = f.as_mut()
    {
        let _ = f.write_all(text.as_bytes());
    }
}
