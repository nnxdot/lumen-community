//! Round 16 (lane android): a Rust panic leaves a note for the next start (CrashNote.kt on Android, which shows it in
//! Settings → Health and "Copy details for a report"). The note holds where it happened (the source file's name and
//! line), the thread's name and the panic's first words up to its first colon (`called `Option::unwrap()` on a `None`
//! value`), never what a value held: what follows the colon is dropped, so an error's own text is not kept.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static DIR: OnceLock<PathBuf> = OnceLock::new();

/// At most this many notes wait in the file; the oldest are dropped.
const MOST: usize = 10;

/// The panic's first words, without what a value held.
pub fn what(payload: &str) -> String {
    let first = payload.lines().next().unwrap_or("");
    let cut = first.split(": ").next().unwrap_or("");
    cut.chars().take(120).collect()
}

/// One note, as a JSON line.
pub fn line(at: u128, file: &str, line: u32, thread: Option<&str>, payload: &str) -> String {
    let name = Path::new(file).file_name().and_then(|n| n.to_str()).unwrap_or("");
    serde_json::json!({
        "at": at as u64,
        "place": format!("{name}:{line}"),
        "thread": thread.unwrap_or(""),
        "what": what(payload),
    })
    .to_string()
}

/// Appends a note to `crash-panic.json` in `dir`, keeping the last [`MOST`].
pub fn write(dir: &Path, note: &str) {
    let f = dir.join("crash-panic.json");
    let mut kept: Vec<String> = std::fs::read_to_string(&f)
        .map(|s| s.lines().map(str::to_string).collect())
        .unwrap_or_default();
    kept.push(note.to_string());
    let from = kept.len().saturating_sub(MOST);
    let _ = std::fs::write(&f, kept[from..].join("\n") + "\n");
}

/// The hook: the note first, then whatever hook was there (the log's own line).
pub fn install(dir: PathBuf) {
    if DIR.set(dir).is_err() {
        return;
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(dir) = DIR.get() {
            let payload = info
                .payload()
                .downcast_ref::<&str>()
                .map(|s| s.to_string())
                .or_else(|| info.payload().downcast_ref::<String>().cloned())
                .unwrap_or_default();
            let (file, l) = info.location().map(|l| (l.file(), l.line())).unwrap_or(("", 0));
            let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            write(dir, &line(at, file, l, std::thread::current().name(), &payload));
        }
        before(info);
    }));
}

#[cfg(target_os = "android")]
mod android {
    //! Called by `CrashNote.kt` (`CrashNative.setDir`) with the app's files folder.
    use jni::{
        JNIEnv,
        objects::{JObject, JString},
    };

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_CrashNative_setDir(mut env: JNIEnv, _this: JObject, dir: JString) {
        if let Ok(s) = env.get_string(&dir) {
            let s: String = s.into();
            super::install(s.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_keeps_where_and_the_first_words_never_a_value() {
        let l = line(5, "/home/x/src/stay_held.rs", 72, Some("lumen-notices"), "called `Result::unwrap()` on an `Err` value: Os { path: \"/data/user/0/secret\" }");
        let v: serde_json::Value = serde_json::from_str(&l).unwrap();
        assert_eq!(v["place"], "stay_held.rs:72");
        assert_eq!(v["thread"], "lumen-notices");
        assert_eq!(v["what"], "called `Result::unwrap()` on an `Err` value");
        assert!(!l.contains("secret") && !l.contains("/home"), "{l}");
    }

    #[test]
    fn the_file_keeps_the_last_ten() {
        let d = std::env::temp_dir().join(format!("lumen-crash-note-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for i in 0..14 {
            write(&d, &line(i, "a.rs", i as u32, None, "boom"));
        }
        let s = std::fs::read_to_string(d.join("crash-panic.json")).unwrap();
        let lines: Vec<&str> = s.lines().collect();
        assert_eq!(lines.len(), MOST);
        assert!(lines[0].contains("a.rs:4") && lines[9].contains("a.rs:13"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
