//! Which release a computer takes (docs/UPDATES.md, "Staged releases").
//!
//! - Never a build that is not newer than its own: no downgrade, by any list.
//! - Never a build pulled back: one the list names in `pulled`, one staged at a share of 0, or one this computer has
//!   seen pulled before (remembered in its state), whatever a later list says.
//! - Never a build this computer went back from (the guard), unless a newer build comes.
//! - The staged release when this computer's own place in the line (0 to 99, drawn once at random and kept) is under
//!   its share, or when "Get updates first" is on (any share above 0), and only until the stage's `validUntil`.
//! - Otherwise the release for everyone, when it is newer.
//! - A list older than the newest this computer has seen changes nothing.

use std::collections::BTreeSet;

use crate::release::{Manifest, Release};

/// This computer, as the choice needs it.
#[derive(Debug, Clone, Copy)]
pub struct Me {
    pub build: u64,
    /// 0 to 99.
    pub place: u8,
    pub first: bool,
}

/// What a computer remembers between lists.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seen {
    /// The newest list's `issued`.
    pub issued: i64,
    pub pulled: BTreeSet<u64>,
    /// Builds this computer went back from.
    pub refused: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pick<'a> {
    Take {
        release: &'a Release,
        staged: bool,
    },
    /// Up to date.
    Nothing,
    /// A newer build is staged, but not yet for this computer.
    NotYet {
        build: u64,
        share: u8,
    },
    /// The list is older than one already seen: it changes nothing.
    Stale,
}

impl Seen {
    /// What a list adds to what is remembered: its date and what it pulled back. Called only for a list that was
    /// signed and not stale.
    pub fn learn(&mut self, m: &Manifest) {
        self.issued = self.issued.max(m.issued);
        self.pulled.extend(m.pulled.iter().copied());
        if let Some(s) = &m.staged
            && s.share == 0
        {
            self.pulled.insert(s.release.build);
        }
    }
}

pub fn choose<'a>(m: &'a Manifest, me: &Me, seen: &Seen, now: i64) -> Pick<'a> {
    if m.issued < seen.issued {
        return Pick::Stale;
    }
    let out = |b: u64| {
        m.pulled.contains(&b)
            || seen.pulled.contains(&b)
            || seen.refused.contains(&b)
            || m.staged.as_ref().is_some_and(|s| s.share == 0 && s.release.build == b)
    };
    let mut best: Option<(&Release, bool)> = None;
    let mut not_yet = None;
    if let Some(s) = &m.staged
        && s.share > 0
        && now < s.valid_until
        && s.release.build > me.build
        && !out(s.release.build)
    {
        if me.first || me.place < s.share {
            best = Some((&s.release, true));
        } else {
            not_yet = Some((s.release.build, s.share));
        }
    }
    if let Some(r) = &m.stable
        && r.build > me.build
        && !out(r.build)
        && best.is_none_or(|(b, _)| r.build > b.build)
    {
        best = Some((r, false));
    }
    match (best, not_yet) {
        (Some((release, staged)), _) => Pick::Take { release, staged },
        (None, Some((build, share))) => Pick::NotYet { build, share },
        (None, None) => Pick::Nothing,
    }
}

/// A place in the line, 0 to 99, from the system's random source. Drawn once per computer and kept; never sent.
pub fn draw_place() -> u8 {
    loop {
        let mut b = [0u8; 1];
        getrandom::fill(&mut b).expect("the system's random source");
        if b[0] < 200 {
            return b[0] % 100;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::release::{KIND, Staged, tests::sample};

    fn list(stable: u64, staged: Option<(u64, u8)>, pulled: Vec<u64>) -> Manifest {
        Manifest {
            kind: KIND.into(),
            v: 1,
            issued: 100,
            stable: Some(sample(stable)),
            staged: staged.map(|(b, share)| Staged { release: sample(b), share, valid_until: 1_000 }),
            pulled,
        }
    }
    fn me(build: u64, place: u8, first: bool) -> Me {
        Me { build, place, first }
    }
    fn took(p: Pick) -> Option<(u64, bool)> {
        match p {
            Pick::Take { release, staged } => Some((release.build, staged)),
            _ => None,
        }
    }

    #[test]
    fn the_release_for_everyone_is_taken_when_newer() {
        let m = list(5, None, vec![]);
        assert_eq!(took(choose(&m, &me(4, 50, false), &Seen::default(), 0)), Some((5, false)));
        assert_eq!(choose(&m, &me(5, 50, false), &Seen::default(), 0), Pick::Nothing);
    }

    #[test]
    fn a_downgrade_is_never_taken() {
        let m = list(3, Some((4, 100)), vec![]);
        assert_eq!(choose(&m, &me(6, 0, true), &Seen::default(), 0), Pick::Nothing);
    }

    #[test]
    fn the_staged_share_is_the_same_for_a_computer_every_time() {
        let m = list(5, Some((6, 30)), vec![]);
        for place in 0..100u8 {
            let a = choose(&m, &me(5, place, false), &Seen::default(), 0);
            let b = choose(&m, &me(5, place, false), &Seen::default(), 0);
            assert_eq!(a, b);
            if place < 30 {
                assert_eq!(took(a), Some((6, true)), "place {place}");
            } else {
                assert_eq!(a, Pick::NotYet { build: 6, share: 30 }, "place {place}");
            }
        }
        // Widened to 100: everyone.
        let m = list(5, Some((6, 100)), vec![]);
        assert!((0..100).all(|p| took(choose(&m, &me(5, p, false), &Seen::default(), 0)) == Some((6, true))));
        // An older computer behind the share still takes the release for everyone.
        let m = list(5, Some((6, 10)), vec![]);
        assert_eq!(took(choose(&m, &me(4, 90, false), &Seen::default(), 0)), Some((5, false)));
    }

    #[test]
    fn updates_first_takes_any_share_above_zero() {
        let m = list(5, Some((6, 1)), vec![]);
        assert_eq!(took(choose(&m, &me(5, 99, true), &Seen::default(), 0)), Some((6, true)));
        let m = list(5, Some((6, 0)), vec![]);
        assert_eq!(choose(&m, &me(5, 99, true), &Seen::default(), 0), Pick::Nothing);
    }

    #[test]
    fn a_stage_left_past_its_date_moves_nobody() {
        let m = list(5, Some((6, 100)), vec![]);
        assert_eq!(choose(&m, &me(5, 0, true), &Seen::default(), 1_000), Pick::Nothing);
    }

    #[test]
    fn a_build_pulled_back_is_never_taken_again() {
        // Pulled to 0: nobody takes it, and a computer that saw that remembers.
        let m0 = list(5, Some((6, 0)), vec![]);
        let mut seen = Seen::default();
        assert_eq!(choose(&m0, &me(5, 0, true), &seen, 0), Pick::Nothing);
        seen.learn(&m0);
        assert!(seen.pulled.contains(&6));
        // A later list (or a replayed older one) that stages 6 again: still not taken here.
        let again = Manifest { issued: 200, ..list(5, Some((6, 100)), vec![]) };
        assert_eq!(choose(&again, &me(5, 0, true), &seen, 0), Pick::Nothing);
        // Named in `pulled`: not even as the release for everyone.
        let m = list(6, None, vec![6]);
        assert_eq!(choose(&m, &me(5, 0, false), &Seen::default(), 0), Pick::Nothing);
        // A newer build after it is taken.
        let m = list(7, None, vec![6]);
        assert_eq!(took(choose(&m, &me(5, 0, false), &seen, 0)), Some((7, false)));
    }

    #[test]
    fn an_older_list_changes_nothing() {
        let seen = Seen { issued: 500, ..Default::default() };
        assert_eq!(choose(&list(9, None, vec![]), &me(5, 0, false), &seen, 0), Pick::Stale);
    }

    #[test]
    fn a_build_gone_back_from_is_not_taken_again() {
        let seen = Seen { refused: [6].into(), ..Default::default() };
        assert_eq!(choose(&list(6, None, vec![]), &me(5, 0, false), &seen, 0), Pick::Nothing);
    }

    #[test]
    fn places_are_spread() {
        let mut hit = [false; 100];
        for _ in 0..5000 {
            hit[draw_place() as usize] = true;
        }
        assert!(hit.iter().filter(|h| **h).count() > 90);
    }
}
