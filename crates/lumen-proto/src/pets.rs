//! Round 24, lane pets (`docs/reports/R24-PETS.md`): a composer pet of her own, kept by the engine and shared with
//! every device that talks to it, and "Draw me a pet". The app's mirror is `app/src/lib/pets/format.ts` (the file and
//! its check) and `app/src/lib/protocol/types-pets.ts` (the methods and events); the two hold the same limits.
//!
//! A pet is data, never code: a drawn one is a palette of three `#rrggbb` and a 12 x 10 grid of the letters
//! `.asdkwc` for each of six moods; an imported one is a small PNG (a `data:` URL) with one row of frames per mood.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Id, Time};

/// `EngineInfo.features`: `pet.list`, `pet.save`, `pet.delete`, `pet.draw` and the `pet`, `pet.gone` and `pet.drawn`
/// events.
pub const PETS_FEATURE: &str = "pets";
pub const PET_FORMAT: &str = "lumen-pet/1";
pub const PET_MOODS: [&str; 6] = ["sleep", "watch", "work", "ask", "done", "fail"];
pub const PET_COLS: usize = 12;
pub const PET_ROWS: usize = 10;
pub const PET_CELLS: &str = ".asdkwc";
/// The most a kept sheet's data URL may hold.
pub const PET_SHEET_MAX: usize = 600_000;
pub const PET_FRAMES_MAX: u32 = 8;
/// The most of an agent's answer `pet.drawn` carries.
pub const PET_ANSWER_MAX: usize = 16_000;
/// The most of her words `pet.draw` takes.
pub const PET_WORDS_MAX: usize = 400;
/// The built-in pets' names, never an id of hers.
pub const PET_BUILT_IN: [&str; 5] = ["none", "mochi", "byte", "pip", "tuft"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PetPalette {
    pub a: String,
    pub s: String,
    pub c: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PetSheet {
    pub png: String,
    pub frame_w: u32,
    pub frame_h: u32,
    pub frames: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PetFile {
    pub format: String,
    pub id: String,
    pub name: String,
    /// `person` or `agent`.
    pub by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palette: Option<PetPalette>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moods: Option<BTreeMap<String, Vec<String>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<PetSheet>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PetKept {
    pub pet: PetFile,
    pub saved_at: Time,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PetListReply {
    pub pets: Vec<PetKept>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PetSaveParams {
    pub pet: PetFile,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PetReply {
    pub pet: PetKept,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PetIdParams {
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PetDrawParams {
    pub thread_id: Id,
    pub agent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub words: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PetDrawReply {
    pub id: Id,
}

/// `pet`: a pet was kept (here or by another device of hers).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PetEvent {
    pub pet: PetKept,
}

/// `pet.gone`: a pet was removed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PetGoneEvent {
    pub id: String,
}

/// `pet.drawn`: the answer to `pet.draw` (the agent's words, checked by the device), or why there is none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PetDrawnEvent {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

fn hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

fn id_ok(s: &str) -> bool {
    (1..=40).contains(&s.len()) && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn name_ok(s: &str) -> bool {
    let n = s.chars().count();
    !s.trim().is_empty() && n <= 40 && !s.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | '{' | '}' | '\\'))
}

/// Every reason a grid is refused.
pub fn check_grid(g: Option<&Vec<String>>, at: &str) -> Vec<String> {
    let Some(g) = g else { return vec![format!("{at}: must be a list of {PET_ROWS} rows")] };
    if g.len() != PET_ROWS {
        return vec![format!("{at}: must have {PET_ROWS} rows, has {}", g.len())];
    }
    let mut bad = vec![];
    for (y, r) in g.iter().enumerate() {
        if r.chars().count() != PET_COLS {
            bad.push(format!("{at} row {}: must be {PET_COLS} cells", y + 1));
        }
        if r.chars().any(|c| !PET_CELLS.contains(c)) {
            bad.push(format!("{at} row {}: only the letters {PET_CELLS} may be used", y + 1));
        }
    }
    if bad.is_empty() && !g.iter().any(|r| r.chars().any(|c| matches!(c, 'a' | 's' | 'c'))) {
        bad.push(format!("{at}: draws no body"));
    }
    bad
}

/// Every reason a pet is refused; none when it may be kept. The same limits as the app's `checkPet`.
pub fn check_pet(p: &PetFile) -> Vec<String> {
    let mut bad = vec![];
    if p.format != PET_FORMAT {
        bad.push(format!("format: must be {PET_FORMAT}"));
    }
    if !id_ok(&p.id) {
        bad.push("id: 1 to 40 of a-z 0-9 -".into());
    }
    if !name_ok(&p.name) {
        bad.push("name: 1 to 40 plain characters".into());
    }
    if p.by != "person" && p.by != "agent" {
        bad.push("by: person or agent".into());
    }
    let drawn = p.palette.is_some() || p.moods.is_some();
    if drawn == p.sheet.is_some() {
        bad.push("a pet is either drawn (palette and moods) or a picture (sheet), one of the two".into());
    }
    if drawn {
        match &p.palette {
            Some(c) => {
                for (k, v) in [("a", &c.a), ("s", &c.s), ("c", &c.c)] {
                    if !hex(v) {
                        bad.push(format!("palette.{k}: must be a colour written #rrggbb"));
                    }
                }
            }
            None => bad.push("palette: must give a, s and c".into()),
        }
        match &p.moods {
            Some(m) => {
                for k in PET_MOODS {
                    bad.extend(check_grid(m.get(k), &format!("moods.{k}")));
                }
                let odd: Vec<&str> = m.keys().map(String::as_str).filter(|k| !PET_MOODS.contains(k)).collect();
                if !odd.is_empty() {
                    bad.push(format!("moods: only {}, not {}", PET_MOODS.join(", "), odd.join(", ")));
                }
            }
            None => bad.push(format!("moods: must give {}", PET_MOODS.join(", "))),
        }
    }
    if let Some(s) = &p.sheet {
        let b64 = s.png.strip_prefix("data:image/png;base64,");
        let png_ok = b64.is_some_and(|b| !b.is_empty() && b.trim_end_matches('=').chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/') && b.len() - b.trim_end_matches('=').len() <= 2);
        if !png_ok {
            bad.push("sheet.png: must be a PNG as a data: URL".into());
        } else if s.png.len() > PET_SHEET_MAX {
            bad.push(format!("sheet.png: at most {PET_SHEET_MAX} characters"));
        }
        for (k, v) in [("frameW", s.frame_w), ("frameH", s.frame_h)] {
            if !(8..=256).contains(&v) {
                bad.push(format!("sheet.{k}: a whole number from 8 to 256"));
            }
        }
        if s.frames.len() != PET_MOODS.len() || s.frames.iter().any(|n| !(1..=PET_FRAMES_MAX).contains(n)) {
            bad.push(format!("sheet.frames: {} counts from 1 to {PET_FRAMES_MAX}", PET_MOODS.len()));
        }
    }
    if PET_BUILT_IN.contains(&p.id.as_str()) {
        bad.push(format!("id: {} is a built-in pet's", p.id));
    }
    bad
}
