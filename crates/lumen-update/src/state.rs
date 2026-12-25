//! What a computer keeps about updates, in `updates.json` in its data folder: its place in the line, the newest
//! list it has seen, the builds pulled back and gone back from, and the person's two settings. Written whole, to a
//! file beside it then renamed, so a cut write leaves the old one.

use std::{
    collections::BTreeSet,
    io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::choose::{Seen, draw_place};

pub const FILE: &str = "updates.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    /// 0 to 99, drawn once.
    pub place: u8,
    /// "Update Lumen by itself": on unless the person turns it off.
    #[serde(default = "yes")]
    pub auto: bool,
    /// "Get updates first": off unless the person turns it on.
    #[serde(default)]
    pub first: bool,
    /// Explicit enrollment, independent of the staged release preference.
    #[serde(default)]
    pub beta: bool,
    #[serde(default)]
    pub issued: i64,
    #[serde(default)]
    pub pulled: BTreeSet<u64>,
    #[serde(default)]
    pub refused: BTreeSet<u64>,
    /// When it last looked (Unix ms), and what came of it.
    #[serde(default)]
    pub last_check: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    /// The build this computer updated to, with its notes, until the person has seen them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<Changed>,
    /// The guard put an older build back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub went_back: Option<WentBack>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    pub from: u64,
    pub build: u64,
    pub version: String,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WentBack {
    /// The build that failed.
    pub from: u64,
    /// The build that came back.
    pub to: u64,
    pub at: i64,
}

impl Default for Kept {
    fn default() -> Self {
        Kept {
            place: draw_place(),
            auto: true,
            first: false,
            beta: false,
            issued: 0,
            pulled: BTreeSet::new(),
            refused: BTreeSet::new(),
            last_check: None,
            last_error: None,
            changed: None,
            went_back: None,
        }
    }
}

impl Kept {
    pub fn path(dir: &Path) -> PathBuf {
        dir.join(FILE)
    }

    /// The file as it is, or a new one (with a new place) when there is none or it cannot be read.
    pub fn load(dir: &Path) -> Kept {
        std::fs::read(Self::path(dir))
            .ok()
            .and_then(|b| serde_json::from_slice::<Kept>(&b).ok())
            .map(|mut k| {
                k.place = k.place.min(99);
                k
            })
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        write_whole(&Self::path(dir), &serde_json::to_vec_pretty(self).expect("serializes"))
    }

    pub fn seen(&self) -> Seen {
        Seen { issued: self.issued, pulled: self.pulled.clone(), refused: self.refused.clone() }
    }

    pub fn learn(&mut self, seen: Seen) {
        self.issued = seen.issued;
        self.pulled = seen.pulled;
        self.refused = seen.refused;
    }
}

/// Writes a file whole: to `<name>.tmp` beside it, then renamed over it.
pub fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", path.extension().and_then(|e| e.to_str()).unwrap_or("")));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_reads_back_and_keeps_its_place() {
        let dir = std::env::temp_dir().join(format!("lumen-update-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = Kept::load(&dir);
        a.save(&dir).unwrap();
        let b = Kept::load(&dir);
        assert_eq!(a, b);
        assert!(b.auto && !b.first);
        std::fs::write(Kept::path(&dir), b"not json").unwrap();
        let c = Kept::load(&dir);
        assert!(c.place < 100);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
