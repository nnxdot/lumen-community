//! Several of one agent (r11-more; `docs/AGENTSETUP.md`, "Several of one agent"): Claude Code, Codex, Cursor,
//! OpenCode, Antigravity or Muse added again as another instance with its own name, its own config folder (so it
//! signs in on its own), its own program and its own default model. The first instance of each is the agent as it
//! always was (`claude`), so threads, settings and bots made before keep their agent; another's id is
//! `<base>~<name>` (`claude~work`). An ACP agent is added again as another entry of `acp-agents.json`.

use serde::{Deserialize, Serialize};

/// The `features` name of an engine that keeps instances (`instance.put`, `instance.remove`).
pub const FEATURE_AGENT_INSTANCES: &str = "agent-instances";
/// r12-activity: how many tints the app has for telling instances apart; an instance's `tint` is below this.
pub const INSTANCE_TINTS: u8 = 4;
/// Between an instance's agent and its own name in its id.
pub const INSTANCE_SEP: char = '~';
/// The agents that may have more than one instance (an ACP agent is added again as another entry).
pub const INSTANCE_BASES: &[&str] = &["claude", "codex", "cursor", "opencode", "antigravity", "muse", "pi"];

/// The agent an id is an instance of: `claude~work` is `claude`'s; any other id is its own.
pub fn base_of(id: &str) -> &str {
    id.split(INSTANCE_SEP).next().unwrap_or(id)
}

/// One more instance of an agent, as `agent-instances.json` keeps it. Local connections only (it holds paths).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentInstance {
    /// `<base>~<name>`.
    pub id: String,
    /// The agent it is another instance of (`claude`).
    pub base: String,
    /// As it is listed: "Claude Code (work)".
    pub name: String,
    /// Its own config folder (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, …): where it keeps its sign-in and settings. Lumen
    /// makes one in its data folder when none is given.
    pub home: String,
    /// The variables that folder is given in (`CLAUDE_CONFIG_DIR`), for Settings to say.
    #[serde(default)]
    pub env: Vec<String>,
    /// Its own program, where it is not the agent's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
}

/// `instance.put`: adds an instance of an agent, or changes one. `id` absent: a new one, its id made from `name`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct InstancePutParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// For a new one: the agent it is another instance of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    pub name: String,
    /// Its config folder; absent or `""`: one of Lumen's own (`instances/<id>` in the data folder).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<String>,
    /// Its own program; `""` takes it back to the agent's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct InstancePutReply {
    pub instance: AgentInstance,
    /// The agent as just looked for.
    pub agent: crate::Agent,
}

/// `programs.find`: which of these program names this computer has (Settings' picker of ACP agents says which are
/// found before one is added). Local connections only; at most 64 names.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProgramsFindParams {
    pub names: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProgramsFindReply {
    /// The names found, in the order asked.
    pub found: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_instance_is_its_agents() {
        assert_eq!(base_of("claude~work"), "claude");
        assert_eq!(base_of("claude"), "claude");
        assert_eq!(base_of("acp:goose"), "acp:goose");
    }
}
