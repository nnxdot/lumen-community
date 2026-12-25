//! Crash records (`docs/HEALTH.md`, SHELL-41): when the engine dies of an error (a panic), a small record is kept in
//! its data folder's `crashes`: when, the error's own words scrubbed, where in Lumen's code, the version. Never a
//! thread's words, a path outside Lumen's code, or anything the scrub would hide. Kept: the last 20.

use std::path::Path;

use lumen_proto::*;

use crate::util::{new_id, now_ms};

pub const DIR: &str = "crashes";

/// Keeps a record of every panic from now on, in `home` (the hook before it still runs).
pub fn hook(home: &Path) {
    let dir = home.join(DIR);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let words = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "an error with no words".to_string()
        };
        let place = info.location().map(|l| format!("{}:{}", inside(l.file()), l.line()));
        let _ = write(&dir, &words, place);
        before(info);
    }));
}

/// A source path as from the crate's own `src` (`src/run.rs`); a path in another crate keeps only its last two parts.
fn inside(file: &str) -> String {
    let f = file.replace('\\', "/");
    if let Some(i) = f.rfind("/src/") {
        return f[i + 1..].to_string();
    }
    let parts: Vec<&str> = f.rsplit('/').take(2).collect();
    parts.into_iter().rev().collect::<Vec<_>>().join("/")
}

/// Writes one record (and takes out the oldest past the most kept).
pub fn write(dir: &Path, words: &str, place: Option<String>) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let words = super::report::scrub_alone(words);
    let rec = CrashRecord {
        id: new_id("crash"),
        at: now_ms(),
        words: crate::util::cap_chars(&words, 300),
        place,
        version: lumen_update::version_words(env!("CARGO_PKG_VERSION"), lumen_update::BUILD),
    };
    let name = format!("{}-{}.json", rec.at, rec.id);
    std::fs::write(dir.join(name), serde_json::to_vec_pretty(&rec).unwrap_or_default())?;
    let mut all = names(dir);
    while all.len() > HEALTH_CRASHES_MOST {
        let _ = std::fs::remove_file(dir.join(all.remove(0)));
    }
    Ok(())
}

/// The records' file names, oldest first.
fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".json"))
        .collect();
    v.sort();
    v
}

/// Every record, newest first.
pub fn list(home: &Path) -> Vec<CrashRecord> {
    let dir = home.join(DIR);
    let mut v: Vec<CrashRecord> = names(&dir)
        .into_iter()
        .filter_map(|n| std::fs::read(dir.join(n)).ok())
        .filter_map(|b| serde_json::from_slice(&b).ok())
        .collect();
    v.sort_by_key(|c| std::cmp::Reverse(c.at));
    v
}

pub fn clear(home: &Path) {
    let dir = home.join(DIR);
    for n in names(&dir) {
        let _ = std::fs::remove_file(dir.join(n));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_said_from_the_crates_own_source() {
        assert_eq!(inside("/home/user/next/Next/crates/lumen-engine/src/run.rs"), "src/run.rs");
        assert_eq!(inside(r"C:\Users\dev\.cargo\registry\tokio-1.47\lib.rs"), "tokio-1.47/lib.rs");
    }

    #[test]
    fn a_record_keeps_no_token_or_path_and_only_the_last_twenty() {
        let d = std::env::temp_dir().join(format!("lumen-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let home = d.clone();
        for i in 0..25 {
            write(&home.join(DIR), &format!("called unwrap on /Users/dev/work/secret-project/x.rs token=ghp_abcdefghijklmnop1234 {i}"), None)
                .unwrap();
        }
        let all = list(&home);
        assert_eq!(all.len(), HEALTH_CRASHES_MOST);
        let w = &all[0].words;
        assert!(!w.contains("ghp_") && !w.contains("/Users/dev") && !w.contains("secret-project"), "{w}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
