//! Round 16 (recover): the engine never refuses to start, and never writes over, one of its own files that it cannot
//! read. Such a file is set aside (kept, beside where it was, as `<name>.damaged-<yyyy-mm-dd-hhmm>`), the part it was
//! for starts with nothing, and Health says so once, with when (`docs/HEALTH.md`, "Recovered by itself").
//!
//! Before this, a file of these read as empty when it could not be read, and the next change wrote a new one over it:
//! a half-written `agent-env.json` lost every agent's environment values at her next change, with secrets left behind
//! in the keystore. And a damaged database kept the engine from starting at all.
//!
//! The files the engine "holds" instead (`set.json` and the keys and certificate, PROTOCOL.md "A held engine") are
//! never set aside: a new one would turn away every device that trusts the old.
//!
//! What was recovered is written to `recovered-notes.json` in the data folder the moment it happens (from any thread,
//! with or without an engine running), and the engine moves those notes into Health's own list (`DidEntry`, check
//! `recovered`), and tells her devices, when it starts and whenever Health is read.

use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Mutex,
};

use lumen_proto::*;
use serde_json::Value;

use crate::{
    engine::Engine,
    util::{new_id, now_ms},
};

/// The notes not yet in Health's list.
pub const NOTES: &str = "recovered-notes.json";
/// The check a recovery is listed under in Health.
pub const CHECK: &str = "recovered";
/// A file of the engine's own bigger than this is not one it wrote: set aside rather than read whole.
pub const MOST_BYTES: u64 = 16 << 20;
/// The watchdog's word from the run before: it stopped an engine that no longer answered (watchdog.rs).
pub const STALLED: &str = "engine-stalled.json";

/// What each file at the top must be, to be read as the engine's own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Object,
    List,
}

/// The engine's own JSON files that read as nothing when they cannot be read, with what each must be. A damaged one is
/// set aside at start, before anything reads it. (`set.json` is held, not set aside: see the module's words. `cloud.json`
/// holds Cloud's list, which is held: Cloud says so itself.)
pub const FILES: &[(&str, Shape, &str)] = &[
    ("agent-env.json", Shape::Object, "the agents' environment values"),
    ("agent-env-secrets.json", Shape::Object, "the agents' secret environment values"),
    ("agent-instances.json", Shape::List, "the agents' extra sign-ins"),
    ("agent-paths.json", Shape::Object, "the programs chosen for agents"),
    ("acp-agents.json", Shape::List, "the ACP agents' list"),
    ("set-cache.json", Shape::Object, "a cache Lumen makes again"),
    ("account.json", Shape::Object, "the Lumen account's sign-in"),
    ("github.json", Shape::Object, "the GitHub sign-in"),
    ("health.json", Shape::Object, "Health's own settings and list"),
    ("path.json", Shape::Object, "what Add to PATH added"),
];

static WRITING: Mutex<()> = Mutex::new(());

/// `2026-12-01-1432`, UTC.
fn stamp() -> String {
    crate::setup::health::stamp(now_ms())
}

/// Whether the text reads as a file of this shape.
pub fn reads_as(bytes: &[u8], shape: Shape) -> bool {
    match serde_json::from_slice::<Value>(bytes) {
        Ok(Value::Object(_)) => shape == Shape::Object,
        Ok(Value::Array(_)) => shape == Shape::List,
        _ => false,
    }
}

/// Moves `home/name` aside as `name.damaged-<when>` (a second one in the same minute gets `-2`, `-3`...). The new
/// name, or `None` when it could not be moved (then it is left where it is, and nothing writes over it either: the
/// caller treats it as held).
pub fn set_aside(home: &Path, name: &str) -> Option<String> {
    let from = home.join(name);
    let base = format!("{name}.damaged-{}", stamp());
    let mut to_name = base.clone();
    let mut n = 1;
    while home.join(&to_name).exists() {
        n += 1;
        to_name = format!("{base}-{n}");
    }
    match std::fs::rename(&from, home.join(&to_name)) {
        Ok(()) => Some(to_name),
        Err(e) => {
            eprintln!("lumen-engine: {name} can't be read and couldn't be set aside: {e}");
            None
        }
    }
}

/// Reads one of the engine's own JSON files whole: `Ok(None)` when it is not there; `Err(why)` when it is there and
/// can't be read as one of this shape (unreadable, too big, half-written, not this shape).
pub fn read_checked(path: &Path, shape: Shape) -> Result<Option<Vec<u8>>, String> {
    match std::fs::metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("it can't be read ({e})")),
        Ok(m) if m.len() > MOST_BYTES => return Err(format!("it is {} MB, far bigger than Lumen writes it", m.len() >> 20)),
        Ok(_) => {}
    }
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("it can't be read ({e})")),
    };
    if bytes.iter().all(|b| b.is_ascii_whitespace()) {
        return Err("it is empty (half-written)".into());
    }
    if !reads_as(&bytes, shape) {
        return Err("it doesn't read as Lumen's (damaged or half-written)".into());
    }
    Ok(Some(bytes))
}

/// One of the engine's own files read for its part: what it holds, or, when it is there and can't be read, the file
/// set aside, a note for Health, and `None` (the part starts with nothing). `what` says the part in her words.
pub fn read_or_set_aside(home: &Path, name: &str, shape: Shape, what: &str) -> Option<Vec<u8>> {
    match read_checked(&home.join(name), shape) {
        Ok(b) => b,
        Err(why) => {
            match set_aside(home, name) {
                Some(kept) => note(
                    home,
                    format!("{name} ({what}) couldn't be read: {why}. It is kept as {kept}, and that part started empty."),
                ),
                None => note(home, format!("{name} ({what}) couldn't be read: {why}, nor set aside; it is left as it is.")),
            }
            None
        }
    }
}

/// A note for Health's list, kept in the data folder until the engine moves it there.
pub fn note(home: &Path, words: String) {
    eprintln!("lumen-engine: recovered: {words}");
    let _g = WRITING.lock().unwrap_or_else(|p| p.into_inner());
    let path = home.join(NOTES);
    let mut all: Vec<DidEntry> =
        std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    all.push(DidEntry { id: new_id("did"), at: now_ms(), check: CHECK.into(), outcome: DidOutcome::Done, words });
    // A note file that is itself damaged is simply begun again: it holds nothing that is not in the log too.
    all.truncate(50);
    let _ = crate::setup::health::write_atomic(&path, &serde_json::to_vec(&all).unwrap_or_default());
}

/// The notes not yet in Health's list, taken out of the folder.
pub fn take(home: &Path) -> Vec<DidEntry> {
    let _g = WRITING.lock().unwrap_or_else(|p| p.into_inner());
    let path = home.join(NOTES);
    let Ok(b) = std::fs::read(&path) else { return vec![] };
    let _ = std::fs::remove_file(&path);
    serde_json::from_slice(&b).unwrap_or_default()
}

/// At start, before anything reads them: each of [`FILES`] that is there and can't be read is set aside; and the
/// watchdog's word from the run before, if it stopped a stalled engine, becomes a note.
pub fn at_start(home: &Path) {
    for (name, shape, what) in FILES {
        let _ = read_or_set_aside(home, name, *shape, what);
    }
    let stalled = home.join(STALLED);
    if let Ok(b) = std::fs::read(&stalled) {
        let _ = std::fs::remove_file(&stalled);
        let words = serde_json::from_slice::<Value>(&b)
            .ok()
            .and_then(|v| v.get("words").and_then(Value::as_str).map(str::to_string))
            .unwrap_or_else(|| "Lumen's engine stopped answering, so it was started again.".into());
        note(home, words);
    }
}

// ---------- the database ----------

const DB: &str = "lumen-next.db";

/// Whether the database failed to open because it is damaged (not because it is busy, or a disk is full): only then is
/// it set aside.
pub fn damaged_db(e: &rusqlite::Error) -> bool {
    matches!(
        e,
        rusqlite::Error::SqliteFailure(f, _)
            if matches!(f.code, rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase)
    )
}

/// A damaged database set aside with its journal, and the newest backup put in its place when there is one (else
/// Lumen starts with an empty workspace). Says what was done, for Health. `false` when it couldn't be moved.
pub fn db_set_aside(home: &Path, why: &str) -> bool {
    let Some(kept) = set_aside(home, DB) else { return false };
    for side in ["-wal", "-journal"] {
        if home.join(format!("{DB}{side}")).exists() {
            let _ = std::fs::rename(home.join(format!("{DB}{side}")), home.join(format!("{kept}{side}")));
        }
    }
    let _ = std::fs::remove_file(home.join(format!("{DB}-shm")));
    let newest = crate::setup::backup::list(home).into_iter().next();
    let from = newest.as_ref().map(|b| (b, home.join(crate::setup::backup::DIR).join(&b.id)));
    let words = match from {
        Some((b, path)) if std::fs::copy(&path, home.join(DB)).is_ok() => {
            let (y, m, d, hh, mm) = crate::setup::health::ymd_hm(b.at);
            format!(
                "Lumen's database couldn't be read ({why}). It is kept as {kept}, and Lumen started from the backup of \
                 {y:04}-{m:02}-{d:02} {hh:02}:{mm:02} UTC ({} threads): what changed after it isn't there, and devices pair again.",
                b.counts.threads
            )
        }
        _ => {
            let _ = std::fs::remove_file(home.join(DB));
            format!(
                "Lumen's database couldn't be read ({why}). It is kept as {kept}, and with no backup to start from, \
                 Lumen started with an empty workspace."
            )
        }
    };
    note(home, words);
    true
}

/// A database that was put in place from a backup and still can't be opened: set aside too, and an empty one begun.
pub fn db_begin_empty(home: &Path) {
    if let Some(kept) = set_aside(home, DB) {
        note(home, format!("The backup Lumen started from couldn't be read either. It is kept as {kept}; Lumen began an empty workspace."));
    }
}

impl Engine {
    /// The notes of what was recovered moved into Health's list, newest first, and sent to her devices
    /// (`health.did`). Cheap when there are none: one look for a file.
    pub(crate) fn recovered_take(&self) {
        if !self.home.join(NOTES).exists() {
            return;
        }
        let fresh = take(&self.home);
        if fresh.is_empty() {
            return;
        }
        self.health_add_did(fresh);
    }
}

/// For tests: the path of a data folder's notes file.
pub fn notes_path(home: &Path) -> PathBuf {
    home.join(NOTES)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("lumen-recover-{tag}-{}-{}", std::process::id(), crate::util::random_chars(6)));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn a_file_reads_only_as_its_own_shape() {
        assert!(reads_as(b"{}", Shape::Object));
        assert!(reads_as(b"[1]", Shape::List));
        assert!(!reads_as(b"[1]", Shape::Object));
        assert!(!reads_as(b"null", Shape::Object));
        assert!(!reads_as(b"{\"a\": ", Shape::Object));
        let h = home("read");
        assert_eq!(read_checked(&h.join("none.json"), Shape::Object), Ok(None));
        std::fs::write(h.join("e.json"), b"  \n").unwrap();
        assert!(read_checked(&h.join("e.json"), Shape::Object).unwrap_err().contains("empty"));
        std::fs::write(h.join("g.json"), b"{\"x\": 1}").unwrap();
        assert_eq!(read_checked(&h.join("g.json"), Shape::Object).unwrap().as_deref(), Some(&b"{\"x\": 1}"[..]));
        let _ = std::fs::remove_dir_all(h);
    }

    #[test]
    fn set_aside_never_writes_over_one_set_aside_before() {
        let h = home("aside");
        std::fs::write(h.join("a.json"), b"one").unwrap();
        let first = set_aside(&h, "a.json").unwrap();
        std::fs::write(h.join("a.json"), b"two").unwrap();
        let second = set_aside(&h, "a.json").unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read(h.join(&first)).unwrap(), b"one");
        assert_eq!(std::fs::read(h.join(&second)).unwrap(), b"two");
        assert!(first.starts_with("a.json.damaged-20"));
        let _ = std::fs::remove_dir_all(h);
    }

    #[test]
    fn notes_wait_in_the_folder_until_taken() {
        let h = home("notes");
        note(&h, "one".into());
        note(&h, "two".into());
        let got = take(&h);
        assert_eq!(got.iter().map(|d| d.words.as_str()).collect::<Vec<_>>(), ["one", "two"]);
        assert!(got.iter().all(|d| d.check == CHECK && d.outcome == DidOutcome::Done));
        assert!(take(&h).is_empty());
        // A notes file that is itself damaged is begun again.
        std::fs::write(h.join(NOTES), b"{{{").unwrap();
        note(&h, "three".into());
        assert_eq!(take(&h).len(), 1);
        let _ = std::fs::remove_dir_all(h);
    }

    #[test]
    fn only_a_damaged_database_counts_as_one() {
        let corrupt = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_NOTADB), None);
        assert!(damaged_db(&corrupt));
        let busy = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY), None);
        assert!(!damaged_db(&busy), "a busy database is never set aside");
        let full = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL), None);
        assert!(!damaged_db(&full));
    }
}
