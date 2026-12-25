//! One selectable model ID per authorized Codex program. The ID travels atomically through
//! existing thread, entry, helper, schedule, bot and linked-machine model fields. Only
//! the bare model and native program go to Codex. Never infer a grant from a model name.
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Program {
    Blue,
    Red,
}

impl Program {
    pub fn wire(self) -> &'static str {
        match self {
            Self::Blue => "daybreakBlue",
            Self::Red => "daybreakRed",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Blue => "Blue",
            Self::Red => "Red",
        }
    }

    pub fn key(self, model: &str) -> String {
        format!("{}:{model}", self.wire())
    }

    pub fn offered(self, row: &Value) -> bool {
        let programs = &row["availableAccessPrograms"];
        row["hidden"] != true
            && programs["daybreakAvailability"] == "available"
            && programs["cyber"].as_array().is_some_and(|a| a.iter().any(|p| p == self.wire()))
    }
}

pub(crate) fn split(id: &str) -> (Option<Program>, &str) {
    match id.split_once(':') {
        Some(("daybreakBlue", m)) => (Some(Program::Blue), m),
        Some(("daybreakRed", m)) => (Some(Program::Red), m),
        _ => (None, id),
    }
}

pub(crate) fn program(id: Option<&str>) -> Option<Program> {
    split(id?).0
}

pub(crate) fn state(id: Option<&str>) -> &'static str {
    program(id).map_or("off", Program::label)
}

pub(crate) fn retired(model: &str) -> bool {
    matches!(model, "gpt-daybreak-blue-latest" | "gpt-daybreak-red-latest")
}

pub(crate) fn standard(row: &Value) -> bool {
    row["availableAccessPrograms"]["cyber"]
        .as_array()
        .is_none_or(|a| a.is_empty() || a.iter().any(|p| p == "standard"))
}

pub(crate) fn next_page(result: &Value, seen: &mut std::collections::HashSet<String>) -> Option<String> {
    let cursor = result["nextCursor"].as_str()?;
    (!cursor.is_empty() && seen.len() < 100 && seen.insert(cursor.to_owned())).then(|| cursor.to_owned())
}
