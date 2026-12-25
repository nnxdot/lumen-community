//! An update is tried before it is trusted (docs/UPDATES.md, "The guard").
//!
//! Before the new build is put in place, `update-guard.json` is written in the data folder: the build it came from
//! and the build it goes to. Each start of the new build counts itself ([`at_start`]); one that stays up and
//! answers for [`SETTLE`] is settled ([`settled`]) and the record goes. A start that ends by the person's choice
//! before that takes its count back ([`ended_by_choice`]). When the new build starts a third time with two starts
//! that never settled, it puts the build before back: it died twice in its first minutes.
//!
//! The guard runs inside the new build, as early as its program can: a build that cannot start its program at all
//! (a missing library, a file the system will not run) never reaches it. A lone engine's `--self-check` before the
//! swap is what covers that case for the engine; for the app, see UPDATES.md, "What the guard cannot do".

use std::{io, path::Path, time::Duration};

use serde::{Deserialize, Serialize};

use crate::state::write_whole;

pub const FILE: &str = "update-guard.json";

/// How long a start must stay up, answering, before it counts as one that starts.
pub const SETTLE: Duration = Duration::from_secs(120);
/// How many starts that never settled send it back, on the start after them.
pub const DEATHS: u32 = 2;

/// [`SETTLE`], or `LUMEN_UPDATE_SETTLE` seconds (1 to 600) where a test sets it.
pub fn settle() -> Duration {
    std::env::var("LUMEN_UPDATE_SETTLE")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|s| (1..=600).contains(s))
        .map(Duration::from_secs)
        .unwrap_or(SETTLE)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub from: u64,
    pub to: u64,
    /// Starts of `to` counted so far.
    pub starts: u32,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AtStart {
    /// No update is being tried.
    Nothing,
    /// This start is being tried: the count is now `starts`.
    Trying { starts: u32 },
    /// Died twice in its first minutes: put `to` back (and do not count this start).
    GoBack { bad: u64, good: u64 },
}

fn read(dir: &Path) -> Option<Record> {
    serde_json::from_slice(&std::fs::read(dir.join(FILE)).ok()?).ok()
}

/// Written just before the new build is put in place.
pub fn begin(dir: &Path, from: u64, to: u64) -> io::Result<()> {
    let r = Record { from, to, starts: 0, at: crate::now_ms() };
    write_whole(&dir.join(FILE), &serde_json::to_vec(&r).expect("serializes"))
}

/// Taken away when an update was not put in place after all.
pub fn cancel(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(FILE));
}

/// At the very start of a build: counts this start, or says to go back.
pub fn at_start(dir: &Path, build: u64) -> AtStart {
    let Some(mut r) = read(dir) else { return AtStart::Nothing };
    if r.to != build {
        // From another build: an update that never went in, or the old build back by other means.
        cancel(dir);
        return AtStart::Nothing;
    }
    if r.starts >= DEATHS {
        cancel(dir);
        return AtStart::GoBack { bad: r.to, good: r.from };
    }
    r.starts += 1;
    let _ = write_whole(&dir.join(FILE), &serde_json::to_vec(&r).expect("serializes"));
    AtStart::Trying { starts: r.starts }
}

/// This start stayed up and answered for [`settle`]: the build is trusted.
pub fn settled(dir: &Path, build: u64) -> bool {
    match read(dir) {
        Some(r) if r.to == build => {
            cancel(dir);
            true
        }
        _ => false,
    }
}

/// The person quit before it settled: this start does not count.
pub fn ended_by_choice(dir: &Path, build: u64) {
    if let Some(mut r) = read(dir)
        && r.to == build
        && r.starts > 0
    {
        r.starts -= 1;
        let _ = write_whole(&dir.join(FILE), &serde_json::to_vec(&r).expect("serializes"));
    }
}

pub fn trying(dir: &Path, build: u64) -> bool {
    read(dir).is_some_and(|r| r.to == build)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("lumen-guard-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn two_deaths_send_it_back_on_the_third_start() {
        let d = dir("deaths");
        begin(&d, 4, 5).unwrap();
        assert_eq!(at_start(&d, 5), AtStart::Trying { starts: 1 });
        assert_eq!(at_start(&d, 5), AtStart::Trying { starts: 2 });
        assert_eq!(at_start(&d, 5), AtStart::GoBack { bad: 5, good: 4 });
        // The old build starts with nothing to try.
        assert_eq!(at_start(&d, 4), AtStart::Nothing);
    }

    #[test]
    fn one_that_settles_is_trusted() {
        let d = dir("settles");
        begin(&d, 4, 5).unwrap();
        assert_eq!(at_start(&d, 5), AtStart::Trying { starts: 1 });
        assert!(settled(&d, 5));
        assert_eq!(at_start(&d, 5), AtStart::Nothing);
    }

    #[test]
    fn a_quit_by_choice_is_not_a_death() {
        let d = dir("quit");
        begin(&d, 4, 5).unwrap();
        at_start(&d, 5);
        ended_by_choice(&d, 5);
        at_start(&d, 5);
        ended_by_choice(&d, 5);
        assert_eq!(at_start(&d, 5), AtStart::Trying { starts: 1 });
    }

    #[test]
    fn a_record_for_another_build_is_dropped() {
        let d = dir("other");
        begin(&d, 4, 5).unwrap();
        assert_eq!(at_start(&d, 4), AtStart::Nothing);
        assert_eq!(at_start(&d, 5), AtStart::Nothing);
    }
}
