//! CRYPTO.md "Links": the downgrade guard. Once a device or another computer of the set has connected with the
//! post-quantum hybrid (`lumen_tls::is_pq`), a later classic connection from it is refused, like HSTS: a device or
//! computer that has never connected post-quantum (an older build) still gets in classic, and says so in Settings →
//! Devices until it updates.
//!
//! Kept in the store's `meta` under `pqLinks`, as `{id: {seenAt?, refusedAt?}}`, by member or device id. Nothing runs
//! for it: it is read at start and written when a mark changes.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::store::Store;

/// What a device's card says when a classic connection from it was refused.
pub const REFUSED: &str = "This device connected without post-quantum protection and was refused: update it";
/// The same for another computer of the set.
pub const REFUSED_COMPUTER: &str =
    "This computer connected without post-quantum protection and was refused: update Lumen Next there";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PqMark {
    /// The first time it connected post-quantum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen_at: Option<i64>,
    /// The last classic connection refused since then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused_at: Option<i64>,
}

#[derive(Debug, Default)]
pub struct PqMemory {
    marks: HashMap<String, PqMark>,
}

/// What the guard says about one connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Let it in; `changed` when the mark is new (the cards should be told).
    Go { changed: bool },
    /// A classic connection from one that has connected post-quantum before.
    Refuse,
}

impl PqMemory {
    pub fn load(json: Option<&str>) -> PqMemory {
        let marks = json.and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default();
        PqMemory { marks }
    }

    fn save(&self, store: &Store) {
        store.put_meta("pqLinks", serde_json::to_string(&self.marks).expect("marks serialize"));
    }

    /// The guard, for a connection from `id` whose TLS was post-quantum (`pq`) or classic.
    pub fn check(&mut self, store: &Store, id: &str, pq: bool, now: i64) -> Verdict {
        let mark = self.marks.entry(id.to_string()).or_default();
        if pq {
            let changed = mark.seen_at.is_none() || mark.refused_at.is_some();
            mark.seen_at.get_or_insert(now);
            // A refusal is shown until it connects post-quantum again.
            mark.refused_at = None;
            if changed {
                self.save(store);
            }
            Verdict::Go { changed }
        } else if mark.seen_at.is_some() {
            mark.refused_at = Some(now);
            self.save(store);
            Verdict::Refuse
        } else {
            Verdict::Go { changed: false }
        }
    }

    pub fn seen(&self, id: &str) -> bool {
        self.marks.get(id).is_some_and(|m| m.seen_at.is_some())
    }

    pub fn refused_at(&self, id: &str) -> Option<i64> {
        self.marks.get(id).and_then(|m| m.refused_at)
    }

    /// A device or computer removed: its mark goes (one paired again is new).
    pub fn forget(&mut self, store: &Store, id: &str) {
        if self.marks.remove(id).is_some() {
            self.save(store);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_is_refused_only_after_post_quantum() {
        let dir = std::env::temp_dir().join(format!("lumen-pq-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store::open(&dir.join("t.db")).unwrap().0;
        let mut m = PqMemory::default();
        // An older build: classic, let in, nothing kept.
        assert_eq!(m.check(&store, "d1", false, 1), Verdict::Go { changed: false });
        assert!(!m.seen("d1"));
        // It updates: post-quantum, kept.
        assert_eq!(m.check(&store, "d1", true, 2), Verdict::Go { changed: true });
        assert_eq!(m.check(&store, "d1", true, 3), Verdict::Go { changed: false });
        // Then classic again: refused, and said.
        assert_eq!(m.check(&store, "d1", false, 4), Verdict::Refuse);
        assert_eq!(m.refused_at("d1"), Some(4));
        // Post-quantum again clears the note.
        assert_eq!(m.check(&store, "d1", true, 5), Verdict::Go { changed: true });
        assert_eq!(m.refused_at("d1"), None);
        // Another device is its own.
        assert_eq!(m.check(&store, "d2", false, 6), Verdict::Go { changed: false });
        // Read back as written.
        m.check(&store, "d1", false, 7);
        let json = serde_json::to_string(&m.marks).unwrap();
        let back = PqMemory::load(Some(&json));
        assert!(back.seen("d1") && back.refused_at("d1") == Some(7) && !back.seen("d2"));
        drop(store);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
