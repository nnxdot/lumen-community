//! r20-mentions (PROTOCOL-2.md, "Mentioning a model or a project"): what a message names with "@" beside threads and
//! bots, carried as data with the message (never read back from its words).
//!
//! - `{kind: "model", agentId, model}`: that agent and model answers the message as a **helper**, a side thread of
//!   kind `helper` beside the thread (as `spawn_agent` makes one).
//! - `{kind: "project", projectId}`: the thread's agent is told that project's name, computer and folder, and may
//!   **read** its files (never write) at the thread's level.
//!
//! `label` is the words the mention shows in the message (`Opus 5.5`, `DEMOServer`, without the "@"): the apps draw
//! `@<label>` in the message as a chip, and the engine takes the mention's words out of what a helper is sent. An
//! engine without [`FEATURE_MENTIONS`] reads the message as plain words.

use serde::{Deserialize, Serialize};

use crate::Id;

/// The engine starts helpers and gives project reads for mentions sent as data.
pub const FEATURE_MENTIONS: &str = "mentions-typed";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum MentionKind {
    Model,
    Project,
}

/// What a project mention gave the agent, as the engine found it when the message ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum MentionReach {
    /// Its folder is on this computer: the agent may read it.
    Read,
    /// It is on another computer of the set: the agent is told its name only.
    Away,
    /// No such project now.
    Gone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Mention {
    pub kind: MentionKind,
    /// kind `model`: the agent that answers as a helper.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// kind `model`: its model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// kind `project`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    /// The words shown for it in the message, without the "@".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Set by the engine on the stored message, kind `project`: what the agent was given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<MentionReach>,
}

impl Mention {
    pub fn model(agent_id: impl Into<String>, model: impl Into<String>, label: impl Into<String>) -> Self {
        Mention {
            kind: MentionKind::Model,
            agent_id: Some(agent_id.into()),
            model: Some(model.into()),
            project_id: None,
            label: Some(label.into()),
            reach: None,
        }
    }
    pub fn project(project_id: impl Into<Id>, label: impl Into<String>) -> Self {
        Mention {
            kind: MentionKind::Project,
            agent_id: None,
            model: None,
            project_id: Some(project_id.into()),
            label: Some(label.into()),
            reach: None,
        }
    }
}
