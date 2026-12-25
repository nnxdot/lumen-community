//! r13-agents (`docs/AGENTSETUP.md`, "An agent's own environment values"): `key = value` pairs given to one agent's
//! own process only (its runs, its looks and its sign-in), set when the agent or another instance of it is added and
//! changed later in its settings. A value that is a secret is kept by the system's keystore (a Mac's Keychain,
//! Windows' Credential Manager, the Secret Service on Linux), or where a computer has none in a file of the engine's
//! own readable by this user alone, and is never sent back: `McpValue.value` is then absent and `set` says one is
//! kept. And an agent whose API key is found, in its own values or in this computer's environment, is signed in with
//! it (`Agent.apiKey`).

use serde::{Deserialize, Serialize};

use crate::*;

/// The `features` name of an engine that keeps agents' own environment values (`agent.env`, `agent.envSet`) and says
/// when an agent is signed in with an API key (`Agent.apiKey`).
pub const FEATURE_AGENT_ENV: &str = "agent-env";
/// The most values one agent may have.
pub const AGENT_ENV_MAX: usize = 32;

/// `Agent.apiKey`: the variable an agent's API key is in, and whether it is one of its own values (`own`) or this
/// computer's environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentKey {
    pub name: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own: bool,
}

string_enum!(
    /// Where an agent's secret values are kept: the system's keystore, or (a computer with none) a file of the
    /// engine's own that only this user can read.
    SecretStore { Keystore = "keystore", File = "file" }
);

/// `agent.env`: an agent's own values.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentEnvParams {
    pub agent_id: String,
}

/// `agent.envSet`: the whole list, in her order. A secret sent without `value` keeps the one kept; a key left out is
/// taken out (and its secret with it).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentEnvSetParams {
    pub agent_id: String,
    #[serde(default)]
    pub values: Vec<McpValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentEnvReply {
    pub agent_id: String,
    pub values: Vec<McpValue>,
    /// Where a secret given now is kept.
    pub store: SecretStore,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_says_where_it_is() {
        let k = AgentKey { name: "ANTHROPIC_API_KEY".into(), own: true };
        assert_eq!(serde_json::to_value(&k).unwrap(), serde_json::json!({"name": "ANTHROPIC_API_KEY", "own": true}));
        let k: AgentKey = serde_json::from_value(serde_json::json!({"name": "OPENAI_API_KEY"})).unwrap();
        assert!(!k.own);
        assert_eq!(serde_json::to_value(SecretStore::File).unwrap(), "file");
    }
}
