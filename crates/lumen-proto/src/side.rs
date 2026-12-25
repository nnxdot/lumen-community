//! Side chats, second opinions and sharing a thread out as a gist (`docs/PROTOCOL-2.md`, "Side chats and second
//! opinions" and "Sharing a thread"; THREAD-28, THREAD-29, THREAD-31). Objects, event data and method params and
//! replies; the methods are listed with the others in [`crate::methods`].
//!
//! A side thread is a thread of the engine's own beside another one: a **side chat** (questions about the thread
//! that never enter its conversation or its agent's session) or a **second opinion** (another agent reading one
//! turn). It is never in the lists: its `shell` goes out as `side`, to connections that have the thread it is beside
//! open; its entries come as any thread's, to a connection that opened it with `thread.open`. It always runs at Plan.

use serde::{Deserialize, Serialize};

use crate::*;

/// The `features` name of an engine with side chats (`side.open`, `side.list`, `side.remove`).
pub const FEATURE_SIDE_CHATS: &str = "side-chats";
/// The `features` name of an engine with second opinions (`side.opinion`).
pub const FEATURE_OPINIONS: &str = "second-opinion";
/// The `features` name of an engine that shares a thread as a gist through `gh` (`thread.gist`).
pub const FEATURE_GIST: &str = "gist";
/// r19-spawn: the `features` name of an engine whose `spawn_agent` from a thread starts a helper beside it (a side
/// thread of kind `helper`, shown as a card in the reply), not a thread of its own.
pub const FEATURE_HELPERS: &str = "spawn-helpers";
/// R25-WAKE.md: the `features` name of an engine whose helpers tell their thread's agent by themselves when they
/// end or need the person (a `helpers-told` notice and a turn of its own), and whose Lumen calls that wait end when the
/// person writes to the thread.
pub const FEATURE_HELPERS_WAKE: &str = "helpers-wake";
/// The most second opinions one thread keeps; the oldest goes when another comes.
pub const OPINIONS_MOST: usize = 12;
/// Ordinary side chats start at Plan and allow a manual level change through thread.update.
pub const FEATURE_SIDE_ACCESS: &str = "side-access";
/// R29 (137, 138): the `features` name of an engine whose side chats are kept, the newest [`SIDE_CHATS_MOST`] of a
/// thread (`side.open` with `fresh` keeps the one there was), each titled with the first words asked in it, and whose
/// side chat may change its agent with `thread.update` as a thread does (a new agent is briefed with the thread's
/// conversation and the side chat's own).
pub const FEATURE_SIDE_CHATS_KEPT: &str = "side-chats-kept";
/// R29 (138): the most side chats one thread keeps; the oldest that is not working goes when another comes.
pub const SIDE_CHATS_MOST: usize = 5;

string_enum!(
    /// What a side thread is.
    SideKind {
        Chat = "chat", Opinion = "opinion", Helper = "helper",
        /// r22-reach: an agent another computer of hers started here for one of its threads (`docs/REACH.md`). It
        /// is beside a thread on that computer (`machineId`), shown there as a card and in no list here.
        Reached = "reached",
        /// r23-inbox: the one small request that names a new thread after its first reply. Never sent to an app (no
        /// `side` event, not in `side.list`); removed once it has answered.
        Name = "name",
        /// R24-PETS.md: "Draw me a pet", one small request to the agent she picked. Never sent to an app, as `name`;
        /// its answer goes out as `pet.drawn` and it is removed.
        Pet = "pet",
    }
);

/// What a side thread is beside: its thread, what kind it is, and for an opinion the reply it reads. r19-spawn: for a
/// helper (an agent the thread's agent started with `spawn_agent`), the reply whose card shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SideOf {
    pub thread_id: Id,
    pub kind: SideKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<Id>,
    /// r22-reach: for `reached`, the computer (its machine id) whose thread it is beside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_id: Option<Id>,
}

/// `side.open`: the thread's newest side chat, made when it has none. `fresh`: a new one. R29 (138): with
/// [`FEATURE_SIDE_CHATS_KEPT`] the ones it had stay (the newest [`SIDE_CHATS_MOST`] with something said in them);
/// before, `fresh` removed the one there was.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SideOpenParams {
    pub thread_id: Id,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fresh: bool,
}

/// One side thread's shell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SideReply {
    pub side: ThreadShell,
}

/// `side.list`: a thread's side chat and second opinions, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SideListParams {
    pub thread_id: Id,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SideListReply {
    pub sides: Vec<ThreadShell>,
}

/// `side.opinion`: another agent reads one reply (the newest finished one by default) and the changes in the
/// thread's folder, and says what it thinks. `agentId` (and `model`) by default the first of the others installed,
/// in the existing Lumen's order; the thread's own agent, in a session of its own, when no other is.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SideOpinionParams {
    pub thread_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// `side`: a side thread's shell changed. To connections that have the thread it is beside open.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SideEvent {
    /// The thread it is beside.
    pub thread_id: Id,
    pub side: ThreadShell,
}

/// `side.gone`: a side thread was removed (or its thread was deleted).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SideGoneEvent {
    pub thread_id: Id,
    pub id: Id,
}

/// `thread.gist`: the thread as Markdown (`thread.export`'s, secrets already `[hidden]`) put on the person's GitHub
/// through `gh` on the computer. `public` false (the default) makes a secret gist: anyone with its link can read it,
/// and it is not listed or searchable. Sharing the same thread again updates the gist it made.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadGistParams {
    pub id: Id,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub public: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadGistReply {
    pub url: String,
    /// The gist is public (listed on her profile); otherwise secret, readable by anyone with the link.
    pub public: bool,
    /// An existing gist of this thread was updated rather than a new one made.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub updated: bool,
}
