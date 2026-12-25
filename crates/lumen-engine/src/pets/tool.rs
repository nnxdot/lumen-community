//! A drawing made by the agent in the conversation. No side run or external assets.
use std::sync::Mutex;

use lumen_proto::*;
use serde_json::{Value, json};

use crate::{
    engine::Engine,
    tools::{Caller, Fail, bad, need},
    util::random_chars,
};

pub const ABOUT: &str = "Make a Lumen composer pet only when the person requests one. list returns names. For check (no save) and create (Auto-edit or higher), supply a new name, palette a/s/c as #rrggbb and moods. Draw six 12x10 grids of ten 12-character strings per mood. Use . empty, a body, s shade, c cheeks or detail, k eyes and mouth, w light patch, d ground shadow. Keep the body and vary the face for sleep, watch, work, ask, done and fail. No files, links or code. Only the person can select or remove a pet.";

pub fn props() -> Value {
    let colours = ["a", "s", "c"];
    let palette: Value = colours.iter().map(|k| (k.to_string(), json!({"type":"string"}))).collect();
    let moods: Value =
        PET_MOODS.iter().map(|k| (k.to_string(), json!({"type":"array","items":{"type":"string"}}))).collect();
    json!({
        "action": {"type":"string", "enum":["list","check","create"]},
        "name": {"type":"string", "description":"Unique plain name up to 40 characters."},
        "palette": {"type":"object","properties":palette,"required":colours,"additionalProperties":false},
        "moods": {"type":"object","properties":moods,"required":PET_MOODS,"additionalProperties":false}
    })
}

const MAX_DRAWN: usize = 64;
// Serialize the name and count check with creation across simultaneous bots and threads.
static CREATE: Mutex<()> = Mutex::new(());

impl Engine {
    pub(crate) fn tool_pet(&self, caller: &Caller, args: &Value) -> Result<String, Fail> {
        let fields = args.as_object().ok_or_else(|| bad("pet request"))?;
        let create = match args["action"].as_str() {
            Some("list") if fields.len() == 1 => {
                let names: Vec<_> = self.pet_list().into_iter().map(|x| x.pet.name).collect();
                return Ok(json!({"builtIn": &PET_BUILT_IN[1..], "custom":names}).to_string());
            }
            Some("check") => false,
            Some("create") => {
                need(caller.level, Access::AcceptEdits, "creating a composer pet")?;
                true
            }
            _ => return Err(bad("pet action (list alone, check or create)")),
        };
        if fields.len() != 4
            || args.to_string().len() > PET_ANSWER_MAX
            || args["palette"].as_object().map(|p| p.len()) != Some(3)
        {
            return Err(bad("small pixel drawing with only action, name, palette (a, s, c) and moods"));
        }
        let name = args["name"].as_str().ok_or_else(|| bad("pet name"))?;
        if name.trim() != name || name.chars().any(|c| matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')) {
            return Err(bad("plain pet name"));
        }
        let pet = PetFile {
            format: PET_FORMAT.into(),
            id: format!("pet-{}", random_chars(16).to_ascii_lowercase()),
            name: name.into(),
            by: "agent".into(),
            palette: Some(serde_json::from_value(args["palette"].clone()).map_err(|_| bad("palette with a, s and c"))?),
            moods: Some(serde_json::from_value(args["moods"].clone()).map_err(|_| bad("set of six pixel grids"))?),
            sheet: None,
        };
        let why = check_pet(&pet);
        if !why.is_empty() {
            return Err(Fail::Refused(ToolRefusal::Bad, why.join(". ")));
        }
        let _guard = CREATE.lock().unwrap_or_else(|e| e.into_inner());
        let kept = self.pet_list();
        let lower = name.to_lowercase();
        if PET_BUILT_IN.contains(&lower.as_str()) || kept.iter().any(|k| k.pet.name.to_lowercase() == lower) {
            return Err(bad("new pet name that is not already taken"));
        }
        if kept.iter().filter(|k| k.pet.by == "agent").count() >= MAX_DRAWN {
            return Err(Fail::Refused(
                ToolRefusal::Bad,
                "The collection already has 64 agent pets. Only the person can remove one.".into(),
            ));
        }
        if !create {
            return Ok("Drawing checked. Nothing saved.".into());
        }
        self.write_pet(pet, true).map_err(|e| Fail::Failed(e.message))?;
        Ok("Pet saved. Tell the person they can select it under Composer pet in Settings on each device.".into())
    }
}
