//! Settings (`docs/SETTINGS.md`): what new threads start with, the name this computer goes by, what the engine is,
//! and the ACP agents listed in `acp-agents.json`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::*;

/// Optional completion rules, independent of filing a thread away. Zero days disables inactivity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct AutoDone {
    pub days: u16,
    pub merged: bool,
}

/// What the engine keeps for the person. Every field has a value: an absent optional means "the agent's own" or
/// "the computer's own name".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// The agent a new thread starts with; absent: the first agent that is installed and signed in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_agent: Option<String>,
    /// For each agent id, the model a new thread with it starts on; an agent missing here uses its own default.
    #[serde(default)]
    pub default_models: BTreeMap<String, String>,
    /// For each agent id, the effort a new thread with it starts at.
    #[serde(default)]
    pub default_efforts: BTreeMap<String, String>,
    /// The access level a new thread starts at.
    pub default_access: Access,
    /// A new thread in a git project starts in a worktree of its own.
    #[serde(default)]
    pub default_worktree: bool,
    /// PROTOCOL-2.md, "Archive, tags and folders": when finished threads archive themselves. Written only when on.
    #[serde(default, skip_serializing_if = "AutoArchive::is_off")]
    pub auto_archive: AutoArchive,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_done: Option<AutoDone>,
    /// The name this computer is shown by; absent: its host name's first label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_name: Option<String>,
    /// TOOLS.md: "Let threads use Lumen", the default for a thread that has not set its own. Written only when off.
    #[serde(default = "crate::tools::yes", skip_serializing_if = "crate::tools::is_yes")]
    pub threads_use_lumen: bool,
    /// PROTOCOL-2.md, "Keeping the computer awake": hold idle sleep off while an agent works. Absent: on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_awake: Option<bool>,
    /// THEMES.md: the computer's default theme, which every device follows unless the person chose one there. Absent:
    /// Next (`lumen`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_theme: Option<String>,
    /// r22-reach (REACH.md): "Reach your other computers". Absent: asks first; a cloud computer of hers is made with
    /// `allowed` (it reaches all her computers by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threads_reach: Option<ReachMode>,
    /// "Which computers": their machine ids. Absent: every computer of the set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach_computers: Option<Vec<Id>>,
    /// The computers she allowed "Always" from a request (machine ids).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reach_always: Vec<Id>,
    /// r23-inbox: "Name new threads": after its first reply a thread is given a short title in plain words by one small
    /// request to its own agent. Absent: on. Written only when off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_threads: Option<bool>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub utility_models: BTreeMap<String,String>,
    /// r23-dictionary (SETTINGS.md, "Dictionary"): her own words for dictation on this computer, in her order. Every device
    /// connected to the computer gets them with the settings. Written only when there are some.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dictionary: Vec<DictWord>,
    /// r26-helpers (item 3): the level every helper Lumen starts for a thread runs at, whatever its agent asks
    /// (`spawn_agent`, a model mention). Absent: the level the agent asks for, at its thread's level or below; else
    /// Full access when its thread is on Full access; else Auto.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helper_access: Option<Access>,
    /// Round 26 (lane newthread, `favourites.rs`): her starred models and agents. Written only when there are some.
    #[serde(default, skip_serializing_if = "Favourites::is_empty")]
    pub favourites: Favourites,
    /// Round 27 (lane lists, `list_order.rs`): her own order of the Inbox and Threads. Written only when there is one.
    #[serde(default, skip_serializing_if = "ListOrders::is_empty")]
    pub list_orders: ListOrders,
    /// Round 28 (lane folders, `thread_folders.rs`): her folders of threads. Written only when there are some.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub thread_folders: Vec<ThreadFolder>,
}

/// r23-dictionary: one word of her dictionary: how it is written, and how it may sound when said ("co-decks" for
/// Codex). The engine keeps them as given, trimmed, within [`DICT_MAX`] words of [`DICT_TEXT_MAX`] characters with at
/// most [`DICT_SOUNDS_MAX`] sounds each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct DictWord {
    pub word: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<String>,
}

/// r23-dictionary: at most this many words of her own. Apple asks for at most 100 hints to a recogniser, and her
/// words go first among them; the rest still correct what was heard.
pub const DICT_MAX: usize = 300;
/// The length of a word or a sound, in characters.
pub const DICT_TEXT_MAX: usize = 60;
/// How many ways one word may sound.
pub const DICT_SOUNDS_MAX: usize = 5;

impl Default for Settings {
    fn default() -> Self {
        Settings {
            default_agent: None,
            default_models: BTreeMap::new(),
            default_efforts: BTreeMap::new(),
            default_access: Access::AcceptEdits,
            default_worktree: false,
            auto_archive: AutoArchive::Off,
            auto_done: None,
            machine_name: None,
            threads_use_lumen: true,
            keep_awake: None,
            default_theme: None,
            threads_reach: None,
            reach_computers: None,
            reach_always: vec![],
            name_threads: None,
            utility_models:BTreeMap::new(),
            dictionary: vec![],
            helper_access: None,
            favourites: Favourites::default(),
            list_orders: ListOrders::default(),
            thread_folders: vec![],
        }
    }
}

/// When finished threads archive themselves (the current Lumen's Settings → General → Archiving): never, once the
/// agent is done and the person has seen its reply, or after some days with nothing new. Pinned threads, threads whose
/// agent works or waits on the person and threads with messages waiting never do; a thread brought back stays until
/// something new happens in it. `{"when":"off"}`, `{"when":"whenDone"}`, `{"when":"afterDays","days":7}`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase", tag = "when")]
pub enum AutoArchive {
    #[default]
    Off,
    WhenDone,
    AfterDays {
        /// 1 to 365.
        days: u32,
    },
}

impl AutoArchive {
    pub fn is_off(&self) -> bool {
        *self == AutoArchive::Off
    }
}

/// What the engine is, for Settings' About and for a report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct About {
    pub version: String,
    pub protocol: u32,
    pub os: Os,
    /// `aarch64`, `x86_64`.
    pub arch: String,
    /// The host name's first label, whatever the computer is called in Settings.
    pub host_name: String,
    pub started_at: Time,
    pub pid: u32,
    /// The data folder. Local connections only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_dir: Option<String>,
}

/// An ACP agent as `acp-agents.json` lists it. The environment's values are never sent, only their names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AcpAgent {
    /// Without `acp:`; the agent is `acp:<id>`.
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub command: String,
    #[serde(default)]
    pub arguments: Vec<String>,
    /// The names of the environment variables it is started with.
    #[serde(default)]
    pub env: Vec<String>,
    /// ICONS.md: the agent is a bot (a round face and the bot label), as `"bot": true` in `acp-agents.json`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bot: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SettingsGetReply {
    pub settings: Settings,
    pub about: About,
    /// Local connections only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acp: Option<Vec<AcpAgent>>,
    /// r11-more: the other instances of agents. Local connections only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instances: Option<Vec<crate::AgentInstance>>,
}

/// Each field changes one setting; absent leaves it. `""` takes a text setting back to its default, and `""` as a
/// map's value takes that agent's entry out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SettingsSetParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_models: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_efforts: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_access: Option<Access>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_worktree: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_archive: Option<AutoArchive>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_done: Option<AutoDone>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threads_use_lumen: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_awake: Option<bool>,
    /// THEMES.md: a theme's id; `""` takes it back to Next.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_theme: Option<String>,
    /// r22-reach: "Reach your other computers".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threads_reach: Option<ReachMode>,
    /// "Which computers": machine ids; an empty list is every computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach_computers: Option<Vec<Id>>,
    /// The computers allowed "Always", as she leaves them (one taken out stops being allowed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach_always: Option<Vec<Id>>,
    /// r23-inbox: "Name new threads".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_threads: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub utility_models: Option<BTreeMap<String,String>>,
    /// r23-dictionary: her whole dictionary, replacing the one kept; `[]` empties it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dictionary: Option<Vec<DictWord>>,
    /// r26-helpers: the level helpers run at (`plan`, `acceptEdits`, `auto`, `fullAccess`); `""` takes it back to
    /// the rule (the agent's ask, else Full access with the thread on it, else Auto).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helper_access: Option<String>,
    /// Round 26: her whole list of stars, replacing the one kept; `{}` empties it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favourites: Option<Favourites>,
    /// Round 27: her whole order of both places, replacing the one kept; `{}` is the usual order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list_orders: Option<ListOrders>,
    /// Round 28: her whole list of folders, replacing the one kept; `[]` has none (their threads stay).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_folders: Option<Vec<ThreadFolder>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SettingsReply {
    pub settings: Settings,
}

/// `acp.put`: adds an ACP agent, or replaces the one with this id. `env` absent keeps what it had.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AcpPutParams {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<BTreeMap<String, String>>,
    /// ICONS.md: mark the agent a bot, or not; left out keeps what the entry has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AcpPutReply {
    /// The agent as just looked for.
    pub agent: Agent,
}

/// `settings`: sent to every connection that has called `sync` when a setting changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SettingsEvent {
    pub settings: Settings,
}

/// The longest name a computer may be given, in characters.
pub const MACHINE_NAME_MAX: usize = 64;

/// `engine.cost` (round 5; PROTOCOL-2.md "What a process costs"): what a process has spent so far. `cpu_ms` is its
/// user and system time since it started, so two readings give a share; `mem_bytes` what it holds in RAM now.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Cost {
    pub cpu_ms: u64,
    pub mem_bytes: u64,
}

/// `app_pid`: the asking app's own process, read too on a local connection only (a paired device's is ignored).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct EngineCostParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_pid: Option<u32>,
}

/// Each is left out where it could not be read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct EngineCostReply {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<Cost>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<Cost>,
}

/// The feature an engine with `engine.cost` names.
pub const FEATURE_COST: &str = "cost";
