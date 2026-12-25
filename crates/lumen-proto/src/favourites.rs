//! Round 26 (lane newthread, Sam's 6: "favoriting models/providers"): the models and agents she starred in the agent
//! picker, kept with her settings (`Settings.favourites`), so every device connected to the computer has the same
//! stars, as it has the rest of her settings. `settings.set` with `favourites` replaces the whole list.
//!
//! ```text
//! favourites?: { models?: [{ agent: "<agent id>", model: "<model id>" }], agents?: ["<agent id>"] }
//! ```
//!
//! In her order, the newest star last. An agent another computer of hers has may be starred too, so the ids are not
//! checked against this computer's agents; they are trimmed, a pair given twice is kept once, and an empty or
//! too long id, or more than [`FAVOURITES_MAX`] of either, is refused.

use serde::{Deserialize, Serialize};

/// At most this many starred models, and as many starred agents.
pub const FAVOURITES_MAX: usize = 100;
/// The length of an agent's or a model's id, in characters.
pub const FAVOURITE_ID_MAX: usize = 200;
/// The `features` name of an engine that keeps `favourites` in the settings.
pub const FEATURE_FAVOURITES: &str = "favourites";

/// A starred model, with the agent it is that agent's model of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FavouriteModel {
    pub agent: String,
    pub model: String,
}

/// Her stars: models (each with its agent) and agents.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Favourites {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<FavouriteModel>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<String>,
}

fn clean(id: &str, what: &str) -> Result<String, String> {
    let t = id.trim();
    if t.is_empty() || t.chars().count() > FAVOURITE_ID_MAX || t.chars().any(char::is_control) {
        return Err(format!("favourites: {what} ids are 1 to {FAVOURITE_ID_MAX} characters on one line"));
    }
    Ok(t.to_string())
}

impl Favourites {
    pub fn is_empty(&self) -> bool {
        self.models.is_empty() && self.agents.is_empty()
    }

    /// As given, trimmed, each once (the first place it was given); an id that can't be one, or too many, is refused.
    pub fn tidy(self) -> Result<Favourites, String> {
        let mut out = Favourites::default();
        for m in self.models {
            let f = FavouriteModel { agent: clean(&m.agent, "agent")?, model: clean(&m.model, "model")? };
            if !out.models.contains(&f) {
                out.models.push(f);
            }
        }
        for a in self.agents {
            let a = clean(&a, "agent")?;
            if !out.agents.contains(&a) {
                out.agents.push(a);
            }
        }
        if out.models.len() > FAVOURITES_MAX || out.agents.len() > FAVOURITES_MAX {
            return Err(format!("favourites: at most {FAVOURITES_MAX} models and {FAVOURITES_MAX} agents"));
        }
        Ok(out)
    }

    /// An agent taken out of the list (an ACP agent or an instance removed): its stars go with it.
    pub fn forget(&mut self, agent: &str) {
        self.models.retain(|m| m.agent != agent);
        self.agents.retain(|a| a != agent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fm(agent: &str, model: &str) -> FavouriteModel {
        FavouriteModel { agent: agent.into(), model: model.into() }
    }

    #[test]
    fn stars_are_trimmed_kept_once_in_her_order_and_checked() {
        let f = Favourites {
            models: vec![fm(" claude ", "opus"), fm("codex", "gpt-5.6-sol"), fm("claude", " opus ")],
            agents: vec!["devin".into(), " devin".into(), "codex".into()],
        };
        let t = f.tidy().unwrap();
        assert_eq!(t.models, vec![fm("claude", "opus"), fm("codex", "gpt-5.6-sol")]);
        assert_eq!(t.agents, vec!["devin".to_string(), "codex".to_string()]);
        assert!(Favourites { models: vec![fm("", "x")], agents: vec![] }.tidy().is_err());
        assert!(Favourites { models: vec![], agents: vec!["a\nb".into()] }.tidy().is_err());
        let many = (0..=FAVOURITES_MAX).map(|i| format!("a{i}")).collect();
        assert!(Favourites { models: vec![], agents: many }.tidy().is_err());
    }

    #[test]
    fn an_agent_forgotten_takes_its_stars() {
        let mut f = Favourites { models: vec![fm("claude", "opus"), fm("acp:x", "m")], agents: vec!["acp:x".into(), "codex".into()] };
        f.forget("acp:x");
        assert_eq!(f, Favourites { models: vec![fm("claude", "opus")], agents: vec!["codex".into()] });
    }

    #[test]
    fn empty_stars_are_left_out_and_read_back() {
        assert_eq!(serde_json::to_string(&Favourites::default()).unwrap(), "{}");
        let f: Favourites = serde_json::from_str(r#"{"models":[{"agent":"claude","model":"opus"}]}"#).unwrap();
        assert_eq!(f.models, vec![fm("claude", "opus")]);
        assert!(f.agents.is_empty());
    }
}
