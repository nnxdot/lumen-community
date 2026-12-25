//! Round 24, lane pets (`docs/reports/R24-PETS.md`, item 18): her composer pets, and "Draw me a pet".
//!
//! - **Kept.** `pets/<id>.json` in the engine's home, each a [`PetKept`]; read from the folder on each `pet.list`
//!   (there are a handful), written on `pet.save`, removed on `pet.delete`. Every pet passes `check_pet` before it is
//!   kept or listed (a file changed by hand that fails is left out of the list). Events `pet` and `pet.gone` go to
//!   every device of hers (members only, never a guest), so each device that talks to this computer has the same pets,
//!   as it has the same themes. Linked computers don't share them yet (themes do: listed as left in the report).
//! - **Drawn.** `pet.draw` asks the agent she picked, once, to draw a pet from her words: a side thread of kind `pet`
//!   beside `threadId` that no device is told of (no `side` event, not in `side.list`), at Plan, with no tools of
//!   Lumen's and every request it makes declined ([`DECLINED`]), on the model she named or the agent's own default.
//!   Its first reply's words go out as `pet.drawn` (at most [`PET_ANSWER_MAX`] characters) and the side thread is
//!   removed. The device checks the answer strictly (format.ts `readDrawn`): the engine passes words, never a pet.
//!   Nothing of the thread it is beside is given to the agent: only the request below.

pub(crate) mod tool;

use std::{path::PathBuf, sync::Arc};

use lumen_proto::*;
use serde_json::Value;

use crate::{
    agents::RunOutcome,
    engine::{ApiError, ApiResult, Engine, State},
    util::{cap_chars, now_ms},
};

/// What the drawing agent is told when it asks to do anything: it runs nothing.
pub(crate) const DECLINED: &str =
    "Lumen declined this: drawing a pet runs nothing and reads nothing. Answer with the pet's JSON alone.";
/// The request's first line, which the fake agent knows it by (the app's format.ts `DRAW_ASK`).
pub const DRAW_ASK: &str = "Draw a small pixel pet for a message box.";

fn dir(home: &std::path::Path) -> PathBuf {
    home.join("pets")
}

/// The request: her words, and the exact shape the answer must have.
pub fn prompt(words: &str) -> String {
    format!(
        "{DRAW_ASK} It is {PET_COLS} pixels wide and {PET_ROWS} high and shows six moods: sleep (eyes closed), watch \
         (looking to one side), work (focused), ask (eyes wide open, it needs the person), done (happy), fail (sad).\n\n\
         Answer with one JSON object and nothing else: {{\"palette\": {{\"a\": \"#rrggbb\", \"s\": \"#rrggbb\", \
         \"c\": \"#rrggbb\"}}, \"moods\": {{\"sleep\": [10 strings], \"watch\": [...], \"work\": [...], \"ask\": [...], \
         \"done\": [...], \"fail\": [...]}}}}. Each mood is exactly {PET_ROWS} strings of exactly {PET_COLS} \
         characters. The characters: . empty, a body (palette a), s shade (palette s), c cheeks or a detail (palette \
         c), k eyes and mouth (dark), w a light patch, d the shadow on the ground (use it only in the bottom row). Keep \
         the body the same in every mood and change only the face. Do not run anything or read any file.\n\n\
         What the person wants:\n{}",
        cap_chars(words.trim(), PET_WORDS_MAX)
    )
}

impl Engine {
    pub(crate) fn pets_call(self: &Arc<Self>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        let v = |x: Value| if x.is_null() { Value::Object(Default::default()) } else { x };
        Some(match method {
            PetList::NAME => Ok(serde_json::to_value(PetListReply { pets: self.pet_list() }).expect("reply serializes")),
            PetSave::NAME => serde_json::from_value::<PetSaveParams>(v(p))
                .map_err(|e| ApiError::bad(e.to_string()))
                .and_then(|p| self.pet_save(p.pet))
                .map(|pet| serde_json::to_value(PetReply { pet }).expect("reply serializes")),
            PetDelete::NAME => serde_json::from_value::<PetIdParams>(v(p))
                .map_err(|e| ApiError::bad(e.to_string()))
                .and_then(|p| self.pet_delete(&p.id))
                .map(|_| serde_json::json!({})),
            PetDraw::NAME => serde_json::from_value::<PetDrawParams>(v(p))
                .map_err(|e| ApiError::bad(e.to_string()))
                .and_then(|p| self.pet_draw(p))
                .map(|id| serde_json::to_value(PetDrawReply { id }).expect("reply serializes")),
            _ => return None,
        })
    }

    /// Every pet kept here that passes the checks, by name.
    pub(crate) fn pet_list(&self) -> Vec<PetKept> {
        let mut out: Vec<PetKept> = std::fs::read_dir(dir(&self.home))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .filter_map(|t| serde_json::from_str::<PetKept>(&t).ok())
            .filter(|k| check_pet(&k.pet).is_empty())
            .collect();
        out.sort_by(|a, b| a.pet.name.to_lowercase().cmp(&b.pet.name.to_lowercase()).then(a.pet.id.cmp(&b.pet.id)));
        out
    }

    pub(crate) fn pet_save(&self, pet: PetFile) -> ApiResult<PetKept> {
        self.write_pet(pet, false)
    }

    fn write_pet(&self, pet: PetFile, create_only: bool) -> ApiResult<PetKept> {
        let why = check_pet(&pet);
        if !why.is_empty() {
            return Err(ApiError::bad(format!("This pet can't be kept: {}.", why.join("; "))));
        }
        let kept = PetKept { pet, saved_at: now_ms() };
        let d = dir(&self.home);
        std::fs::create_dir_all(&d).map_err(|e| ApiError::bad(format!("The pets' folder can't be made: {e}")))?;
        let text = serde_json::to_string_pretty(&kept).expect("a pet serializes");
        let file = d.join(format!("{}.json", kept.pet.id));
        let tmp = d.join(format!(".{}.json.tmp", kept.pet.id));
        std::fs::write(&tmp, text)
            .and_then(|_| {
                if create_only {
                    // Publish complete data without replacing any file, even on an id collision.
                    let result = std::fs::hard_link(&tmp, &file);
                    let _ = std::fs::remove_file(&tmp);
                    result
                } else {
                    std::fs::rename(&tmp, &file)
                }
            })
            .map_err(|e| ApiError::bad(format!("The pet can't be written: {e}")))?;
        self.lock().emit(Event::Pet(PetEvent { pet: kept.clone() }));
        Ok(kept)
    }

    pub(crate) fn pet_delete(&self, id: &str) -> ApiResult<()> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
            return Err(ApiError::bad("no such pet"));
        }
        let file = dir(&self.home).join(format!("{id}.json"));
        if !file.exists() {
            return Err(ApiError::not_found(format!("no pet {id}")));
        }
        std::fs::remove_file(&file).map_err(|e| ApiError::bad(format!("The pet can't be removed: {e}")))?;
        self.lock().emit(Event::PetGone(PetGoneEvent { id: id.to_string() }));
        Ok(())
    }

    /// `pet.draw`: the side request goes; its id comes back at once and `pet.drawn` follows.
    pub(crate) fn pet_draw(self: &Arc<Self>, p: PetDrawParams) -> ApiResult<Id> {
        let words = p.words.trim();
        if words.is_empty() {
            return Err(ApiError::bad("Say what the pet looks like."));
        }
        let mut st = self.lock();
        let agent = st.agents.iter().find(|a| a.id == p.agent_id).cloned().ok_or_else(|| ApiError::not_found(format!("no agent {}", p.agent_id)))?;
        if agent.bot || !agent.installed || agent.problem.is_some() {
            return Err(ApiError::bad(format!("{} can't draw now.", agent.name)));
        }
        let model = p.model.filter(|m| agent.models.iter().any(|x| &x.id == m));
        let id = self.make_side(&mut st, &p.thread_id, SideKind::Pet, None, Some((agent.id.clone(), model)), Access::Plan)?;
        if let Some(s) = st.threads.get_mut(&id) {
            // A small request: the agent's own effort, not the thread's.
            s.rec.shell.effort = None;
        }
        self.start_run(&mut st, &id, prompt(words), false);
        Ok(id)
    }

    /// At a turn's end (from `naming_after`, before anything else there): a pet drawing's answer goes out as
    /// `pet.drawn` and its side thread goes. True when `tid` was one.
    pub(crate) fn pet_after(self: &Arc<Self>, st: &mut State, tid: &str, entry: &Entry, outcome: &RunOutcome) -> bool {
        let is_pet = st.threads.get(tid).and_then(|t| t.rec.shell.side_of.as_ref()).is_some_and(|o| o.kind == SideKind::Pet);
        if !is_pet {
            return false;
        }
        let text = match entry {
            Entry::Agent(a) => a.text.clone(),
            _ => String::new(),
        };
        st.emit(Event::PetDrawn(drawn_event(tid, &text, outcome)));
        let (engine, id) = (self.clone(), tid.to_string());
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            let _ = engine.side_remove(&id);
        });
        true
    }
}

/// What `pet.drawn` says for a turn that ended so.
pub fn drawn_event(id: &str, text: &str, outcome: &RunOutcome) -> PetDrawnEvent {
    match outcome {
        RunOutcome::Done if !text.trim().is_empty() => {
            PetDrawnEvent { id: id.to_string(), answer: Some(cap_chars(text, PET_ANSWER_MAX)), error: None }
        }
        RunOutcome::Done => PetDrawnEvent { id: id.to_string(), answer: None, error: Some("empty".into()) },
        RunOutcome::Stopped => PetDrawnEvent { id: id.to_string(), answer: None, error: Some("stopped".into()) },
        RunOutcome::Failed(_) => PetDrawnEvent { id: id.to_string(), answer: None, error: Some("failed".into()) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn drawn() -> PetFile {
        let body: Vec<String> = [
            "............", "...aaaaaa...", ".aaaaaaaaaa.", ".aaaaaaaaaa.", "aaakkaaakkaa", "aaaaaaaaaaaa",
            "aaaaakaaaaaa", "asaaaaaaaasa", ".ssssssssss.", "..dddddddd..",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let moods: BTreeMap<String, Vec<String>> = PET_MOODS.iter().map(|m| (m.to_string(), body.clone())).collect();
        PetFile {
            format: PET_FORMAT.into(),
            id: "fox".into(),
            name: "Fox".into(),
            by: "agent".into(),
            palette: Some(PetPalette { a: "#e8894a".into(), s: "#c96d32".into(), c: "#f7d9c4".into() }),
            moods: Some(moods),
            sheet: None,
        }
    }

    #[test]
    fn a_good_pet_passes_and_a_bad_one_says_why() {
        assert!(check_pet(&drawn()).is_empty());
        let mut p = drawn();
        p.moods.as_mut().unwrap().get_mut("sleep").unwrap().pop();
        assert!(check_pet(&p).iter().any(|w| w.contains("moods.sleep: must have 10 rows")));
        let mut p = drawn();
        p.moods.as_mut().unwrap().get_mut("work").unwrap()[3] = "aaaa<b>aaaaa".into();
        assert!(check_pet(&p).iter().any(|w| w.contains("only the letters")));
        let mut p = drawn();
        p.moods.as_mut().unwrap().remove("fail");
        assert!(check_pet(&p).iter().any(|w| w.contains("moods.fail")));
        let mut p = drawn();
        p.palette.as_mut().unwrap().a = "red".into();
        assert!(check_pet(&p).iter().any(|w| w.contains("palette.a")));
        let mut p = drawn();
        p.id = "mochi".into();
        assert!(check_pet(&p).iter().any(|w| w.contains("built-in")));
        let mut p = drawn();
        p.name = "<img onerror=x>".into();
        assert!(check_pet(&p).iter().any(|w| w.contains("name")));
    }

    #[test]
    fn a_picture_is_a_png_data_url_of_the_known_shape() {
        let sheet = PetSheet { png: "data:image/png;base64,iVBORw0KGgo=".into(), frame_w: 74, frame_h: 80, frames: vec![1, 2, 3, 4, 5, 6] };
        let p = PetFile { format: PET_FORMAT.into(), id: "mine".into(), name: "Mine".into(), by: "person".into(), palette: None, moods: None, sheet: Some(sheet.clone()) };
        assert!(check_pet(&p).is_empty());
        for bad in ["data:image/svg+xml;base64,PHN2Zz4=", "javascript:alert(1)", "data:image/png;base64,a\"b"] {
            let mut q = p.clone();
            q.sheet.as_mut().unwrap().png = bad.into();
            assert!(check_pet(&q).iter().any(|w| w.contains("PNG")), "{bad}");
        }
        let mut q = p.clone();
        q.sheet.as_mut().unwrap().frames = vec![1, 2];
        assert!(check_pet(&q).iter().any(|w| w.contains("frames")));
        let mut q = p.clone();
        q.palette = drawn().palette;
        assert!(check_pet(&q).iter().any(|w| w.contains("one of the two")));
    }

    #[test]
    fn a_pet_with_a_field_it_does_not_know_is_not_read() {
        let mut v = serde_json::to_value(drawn()).unwrap();
        v["script"] = "x".into();
        assert!(serde_json::from_value::<PetFile>(v).is_err());
    }

    #[test]
    fn the_request_carries_her_words_and_the_shape() {
        let p = prompt("a small orange fox");
        assert!(p.starts_with(DRAW_ASK));
        assert!(p.ends_with("a small orange fox"));
        assert!(p.contains("exactly 10 strings of exactly 12"));
        assert!(prompt(&"x".repeat(5000)).len() < 2000);
    }

    #[test]
    fn the_answer_goes_out_capped_or_says_why_there_is_none() {
        let e = drawn_event("t1", &"y".repeat(20_000), &RunOutcome::Done);
        assert_eq!(e.answer.unwrap().chars().count(), PET_ANSWER_MAX);
        assert_eq!(drawn_event("t1", "  ", &RunOutcome::Done).error.as_deref(), Some("empty"));
        assert_eq!(drawn_event("t1", "x", &RunOutcome::Stopped).error.as_deref(), Some("stopped"));
    }
}
