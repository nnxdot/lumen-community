//! What the drivers for Antigravity and Muse add (`docs/AGENTS-B.md`): words beside an access level where an agent
//! is not held to what that level means, and what one reply spent where the agent says.

use serde::{Deserialize, Serialize};

use crate::*;

/// The `features` name of an engine whose agents carry [`AccessNotes`].
pub const FEATURE_ACCESS_NOTES: &str = "access-notes";
/// The `features` name of an engine whose replies carry [`Spent`] where the agent reports it.
pub const FEATURE_SPENT: &str = "spent";

/// `Agent.accessNotes`: for each level where the agent cannot be held to what the level means, what it really does,
/// in words to show beside the level ("Muse runs commands without asking at this level, inside its own sandbox.").
/// A level the agent is held to has none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccessNotes {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accept_edits: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_access: Option<String>,
}

impl AccessNotes {
    pub fn get(&self, level: Access) -> Option<&str> {
        match level {
            Access::Plan => self.plan.as_deref(),
            Access::AcceptEdits => self.accept_edits.as_deref(),
            Access::Auto => self.auto.as_deref(),
            Access::FullAccess => self.full_access.as_deref(),
            Access::Unknown => None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.plan.is_none() && self.accept_edits.is_none() && self.auto.is_none() && self.full_access.is_none()
    }
}

/// `AgentEntry.spent`: what one reply used, as its agent reported it. Tokens are summed over the reply; a field the
/// agent did not report is left out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Spent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<u64>,
    /// Input tokens read from the model's cache (counted in `input` or not, as the agent counts them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_read: Option<u64>,
    /// Input tokens written to the model's cache (round 9, lane spend: Claude Code reports them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
}
