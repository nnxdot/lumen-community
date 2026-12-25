//! Lumen's tools for agents and her own MCP servers (`docs/TOOLS.md`): the servers she sets up in Settings → Tools,
//! and the questions the engine asks a Preview pane on her behalf (PANELS-34). Objects, event data and method
//! params and replies; the methods are listed with the others in [`crate::methods`].

use serde::{Deserialize, Serialize};

use crate::*;

/// The `features` name of an engine that keeps her MCP servers (`mcp.*`).
pub const FEATURE_MCP_SERVERS: &str = "mcp-servers";
/// The `features` name of an engine whose threads get Lumen's tools, with the switch (`ThreadShell.lumenTools`).
pub const FEATURE_LUMEN_TOOLS: &str = "thread-tools";
/// The `features` name of an engine that says whether each of her servers started, and how many tools it gives
/// (`McpListReply.states`, the `mcp` event's `states`, `mcp.check`; round 23 settings, polish 17).
pub const FEATURE_MCP_STATE: &str = "mcp-state";
/// The most servers she may keep.
pub const MCP_SERVERS_MAX: usize = 40;
/// The most environment values or headers one server may have.
pub const MCP_VALUES_MAX: usize = 32;

string_enum!(
    /// How Lumen reaches an MCP server: a program it starts (`stdio`) or an address (`http`, streamable HTTP).
    McpTransport { Stdio = "stdio", Http = "http" }
);

/// One environment value (stdio) or header (http) of a server. A secret's value is kept by the system's keystore and
/// never sent back: `value` is then absent and `set` says whether one is kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpValue {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    /// A secret: one is kept.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub set: bool,
}

/// One of her own MCP servers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpServer {
    /// Gateway servers need an explicit attachment. Native servers inherit the project default.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gateway: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exceptions: Vec<Id>,
    pub id: Id,
    /// A short word (letters, digits, `-` and `_`): how the agents name its tools (`mcp__<name>__<tool>`).
    pub name: String,
    pub on: bool,
    /// The projects it is given in; empty: every project (and threads with none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<Id>,
    pub transport: McpTransport,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub env: Vec<McpValue>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<McpValue>,
    pub created_at: Time,
}

/// `mcp.put`: a new server (no `id`) or a change to one. A secret sent without `value` keeps the one that is kept.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpServerPut {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gateway: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    pub name: String,
    #[serde(default = "yes")]
    pub on: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<Id>,
    pub transport: Option<McpTransport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub env: Vec<McpValue>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<McpValue>,
}

pub(crate) fn yes() -> bool {
    true
}

pub(crate) fn is_yes(b: &bool) -> bool {
    *b
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpListReply {
    pub servers: Vec<McpServer>,
    /// The system has a keystore Lumen can keep a server's secrets in.
    pub keystore: bool,
    /// Round 16, lane mcp: the icons her servers gave, as far as the engine has read them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub icons: Vec<McpServerIcons>,
    /// Round 23 settings (polish 17): whether each of her servers that is on started when the engine last asked it,
    /// as far as it has asked. A server not asked yet has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<McpServerState>,
}

string_enum!(
    /// Why one of her servers did not start when the engine asked it: its sign-in was refused (an HTTP 401 or 403:
    /// her token or header), its program did not start (not found, not allowed), it gave no answer in time, or it
    /// answered with nothing MCP can read.
    McpFail { SignIn = "sign-in", NoStart = "no-start", Timeout = "timeout", NoAnswer = "no-answer" }
);

/// One of her servers as the engine found it the last time it asked it `initialize` and `tools/list` (the same
/// connection that reads its icons; never a tool called): started, with how many tools it lists, or why not.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpServerState {
    /// The server's id.
    pub server: Id,
    pub started: bool,
    /// The tools it listed (started only; absent when it answered `initialize` and not `tools/list`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<McpFail>,
    /// The engine's own words for what went wrong, short, never a secret (`it answered 401`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// When it was asked.
    pub at: Time,
}

/// An MCP server's or tool's own picture (MCP's `icons`), read and checked by the engine (TOOLS.md, "Which server a
/// step used"): a `data:` URI of a PNG (made again by the engine, at most 96 px) or a checked SVG. `dark` only where
/// the server gave one of its own for a dark look; otherwise `light` serves both.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpIcon {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark: Option<String>,
}

/// One tool's own picture, by the tool's name as its server lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpToolIcon {
    pub tool: String,
    pub icon: McpIcon,
}

/// A server's pictures, by its name (as agents name its tools): its own, and its tools' where they have one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpServerIcons {
    pub server: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<McpIcon>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<McpToolIcon>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpServerReply {
    pub server: McpServer,
}

/// `mcp`: her servers, all of them, when the list changes. To her own devices only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpEvent {
    pub servers: Vec<McpServer>,
    /// Round 16: the icons her servers gave (`McpListReply.icons`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub icons: Vec<McpServerIcons>,
    /// Round 23 settings: whether each started (`McpListReply.states`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<McpServerState>,
}

string_enum!(
    /// What an agent's Preview tool asks of a pane (PANELS-34).
    PreviewAskWhat { Console = "console", Screenshot = "screenshot", Look = "look" }
);

/// `preview.ask`: an agent's tool asks a pane that shows this thread's Preview for its console, a picture or what it
/// shows. Sent only to her own devices with the thread open; the first `preview.answer` wins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewAskEvent {
    pub thread_id: Id,
    pub ask_id: Id,
    pub what: PreviewAskWhat,
}

/// `preview.answer`: a pane's answer to `preview.ask`. `cannot` says it has no page to give.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PreviewAnswerParams {
    pub ask_id: Id,
    /// The page's address as the pane shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// console: the lines since the page last loaded, oldest first, each `[level] text`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub console: Option<Vec<String>>,
    /// screenshot: the picture, a PNG in base64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub png: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cannot: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpAttachParams {
    pub id: Id,
    pub thread_id: Id,
    pub attached: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpDiscoverParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<Id>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct InstalledSkill {
    pub id: Id,
    pub name: String,
    pub description: String,
    pub source: String,
    pub path: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpCandidate {
    pub source: String,
    pub server: McpServerPut,
    pub omitted: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpDiscoverReply {
    pub skills: Vec<InstalledSkill>,
    pub candidates: Vec<McpCandidate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpAppsParams {
    pub thread_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpAppCard {
    pub id: Id,
    pub entry_id: Id,
    pub server: String,
    pub tool: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct McpAppsReply {
    pub cards: Vec<McpAppCard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
}
