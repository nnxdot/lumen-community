//! What `docs/PROTOCOL-2.md` adds: the rest of a thread's work. Objects, event data and method params and
//! replies; the methods themselves are listed with the others in [`crate::methods`].

use serde::{Deserialize, Serialize};

use crate::*;

string_enum!(
    /// What an agent can do through Lumen. `tools`: a bot's job on it gets Lumen's tools (BOTS.md); without it a bot
    /// on that agent can talk, not look.
    AgentAbility {
        Steer = "steer", Images = "images", Files = "files", Fork = "fork", Effort = "effort", Plan = "plan",
        Commands = "commands", Tools = "tools",
    }
);
string_enum!(PrState { Open = "open", Draft = "draft", Merged = "merged", Closed = "closed" });
string_enum!(PrChecks { None = "none", Pending = "pending", Passing = "passing", Failing = "failing" });
string_enum!(AttachmentKind { Image = "image", File = "file" });
string_enum!(CommandSource { Agent = "agent", Lumen = "lumen" });
string_enum!(GitHost { Github = "github", Other = "other" });
string_enum!(
    /// The GitHub CLI on this computer, used for pull requests.
    GhState { Ready = "ready", Missing = "missing", SignedOut = "signed-out" }
);

/// A thread's own worktree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Worktree {
    pub path: String,
    pub branch: String,
    /// The branch or commit it was made from.
    pub base: String,
    /// PROJECTS.md: the port its scripts and terminals are given (`PORT`, `LUMEN_PORT`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ForkedFrom {
    pub thread_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<Id>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    pub number: u64,
    pub url: String,
    pub state: PrState,
    pub checks: PrChecks,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: Id,
    pub name: String,
    pub mime: String,
    pub size: u64,
    pub kind: AttachmentKind,
}

/// The most bytes one attachment may have, and the most a message may carry.
pub const ATTACHMENT_BYTES: u64 = 20 * 1024 * 1024;
pub const ATTACHMENTS_PER_MESSAGE: usize = 10;
/// The most bytes one `attachment.chunk` carries, decoded.
pub const ATTACHMENT_CHUNK: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Restore {
    pub id: Id,
    pub at: Time,
    /// The files as they were just before this restore.
    pub checkpoint: Id,
    /// The message whose checkpoint was put back.
    pub entry_id: Id,
    pub undone: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SlashCommand {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub source: CommandSource,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GitState {
    pub is_git: bool,
    /// Absent: detached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub dirty: bool,
    /// The push remote's URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<GitHost>,
    pub gh: GhState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Branch {
    pub name: String,
    pub current: bool,
    pub remote: bool,
    pub at: Time,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Commit {
    pub id: String,
    pub short: String,
    pub subject: String,
    pub at: Time,
    pub author: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SavedPrompt {
    pub id: Id,
    pub name: String,
    pub text: String,
    pub order: i64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub thread_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<Id>,
    pub title: String,
    pub snippet: String,
    pub at: Time,
    /// Who said what was found (an entry hit only): the person or the agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_by: Option<SaidBy>,
    /// The agent that said it, when `said_by` is the agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
}

/// Who said the words a search found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum SaidBy {
    User,
    Agent,
}

// ---------------------------------------------------------------------------------------------
// Event data

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct EntriesResetEvent {
    pub thread_id: Id,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PromptsEvent {
    pub prompts: Vec<SavedPrompt>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CommandsEvent {
    pub thread_id: Id,
    pub commands: Vec<SlashCommand>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GitEvent {
    pub project_id: Id,
    pub git: GitState,
}

// ---------------------------------------------------------------------------------------------
// Method params and replies

/// Optional fields with `Option`, left out when absent.
macro_rules! object {
    ($(#[$m:meta])* $name:ident { $($(#[$fm:meta])* $field:ident: $ty:ty),* $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
        #[cfg_attr(feature = "specta", derive(specta::Type))]
        #[serde(rename_all = "camelCase")]
        pub struct $name { $($(#[$fm])* pub $field: $ty,)* }
    };
}

object!(ThreadOpenParams {
    id: Id,
    /// Default 200, the newest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    limit: Option<u32>,
});
/// The most entries `thread.open` and `thread.entries` send at once.
pub const ENTRIES_LIMIT: u32 = 500;
/// What `thread.open` sends when no `limit` is given.
pub const OPEN_LIMIT: u32 = 200;

object!(ThreadStepParams { id: Id, entry_id: Id, step_id: Id });
object!(ThreadEntriesParams { id: Id, before: Id, limit: u32 });
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadEntriesReply {
    pub entries: Vec<Entry>,
    pub more: bool,
}

object!(ThreadSteerParams { id: Id, text: String });
// r17-terms: `thread.comment`: at most 4,000 characters; empty is refused.
object!(ThreadCommentParams { id: Id, text: String });
object!(ThreadRequeueParams {
    id: Id,
    queued_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    /// `0`: wait only for the agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<Time>,
    /// Its place in the queue, from 0 (the next to go); past the end is the end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    to: Option<u32>,
});
object!(ThreadSendNowParams {
    id: Id,
    queued_id: Id,
    /// r16-opencode (feature `stop-and-send`): where the thread's agent cannot take a message while it works, stop
    /// the reply and send this one at once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    stop: bool,
});
object!(ThreadForkParams {
    id: Id,
    /// Up to and including it; default all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    entry_id: Option<Id>,
});
object!(ThreadIdReply { thread_id: Id });
object!(ThreadEditResendParams {
    id: Id,
    entry_id: Id,
    text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    attachments: Option<Vec<Id>>,
});
object!(ThreadRetryWithParams {
    id: Id,
    agent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    effort: Option<String>,
});
object!(ThreadExportReply { markdown: String, filename: String });

object!(AttachmentBeginParams { name: String, mime: String, size: u64 });
object!(AttachmentIdReply { id: Id });
object!(AttachmentChunkParams {
    id: Id,
    seq: u32,
    /// Base64, at most 256 KB decoded.
    data: String,
});
object!(AttachmentEndParams { id: Id });
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AttachmentReply {
    pub attachment: Attachment,
}
object!(AttachmentFromPathParams { path: String });
object!(AttachmentReadParams { id: Id, from: u64, limit: u64 });
object!(AttachmentReadReply {
    /// Base64.
    data: String,
    total: u64,
});
object!(
    /// PROTOCOL-2.md, "A file a reply points to": a picture (PNG, JPEG, GIF, WebP, SVG) or a 3D model (STL, OBJ, PLY,
    /// glTF) an agent's reply names, read in pieces from inside the thread's project or its own folders and nowhere else.
    ThreadFileParams {
    thread_id: Id,
    /// As the reply wrote it: relative to the thread's folder, or absolute; `file://` is taken off.
    path: String,
    from: u64,
    limit: u64,
});
object!(ThreadFileReply {
    /// Base64.
    data: String,
    total: u64,
    /// What the file's first bytes say it is (never its name alone).
    mime: String,
    /// The file's own name.
    name: String,
    /// Where it is on its computer, every link followed: for "Open in its app" on that computer.
    path: String,
});
/// The most bytes `thread.file` reads of one file.
pub const THREAD_FILE_BYTES: u64 = 20 * 1024 * 1024;

object!(FilesSearchParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thread_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    project_id: Option<Id>,
    query: String,
    limit: u32,
});
object!(FilesSearchReply { paths: Vec<String> });
/// The most `files.search` and `search` give.
pub const SEARCH_LIMIT: u32 = 50;

object!(PromptsReply { prompts: Vec<SavedPrompt> });
object!(PromptsPutParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<Id>,
    name: String,
    text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    order: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    favorite: Option<bool>,
});
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PromptReply {
    pub prompt: SavedPrompt,
}
object!(SearchParams { query: String, limit: u32 });
object!(SearchReply {
    hits: Vec<SearchHit>,
    /// REMOTE.md (round 9, CONNECT-14): the other computers of the set that could not be asked, by name; their threads
    /// were searched by title from this computer's copy. Left out when there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    away: Vec<String>,
});

object!(ThreadUndoParams {
    id: Id,
    /// One of the person's messages with a `checkpoint`; default the last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    entry_id: Option<Id>,
});
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadUndoReply {
    pub restore: Restore,
}
object!(ThreadRestoreUndoParams { id: Id, restore_id: Id });

// PROTOCOL-2.md, "Undo This Turn": `thread.undoTurn`.
object!(ThreadUndoTurnParams {
    id: Id,
    /// One of the person's messages; default the last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    entry_id: Option<Id>,
});
string_enum!(
    /// What Undo This Turn did with the files: put back, none to put back, or left as they are because the message's
    /// checkpoint was taken in another checkout.
    UndoFiles { Restored = "restored", NoCheckpoint = "none", Elsewhere = "elsewhere" }
);
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadUndoTurnReply {
    /// The branch that keeps every message.
    pub branch_id: Id,
    /// The person's messages that left the thread.
    pub turns: u32,
    pub files: UndoFiles,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore: Option<Restore>,
    /// The message's words, when they went back into the message box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<String>,
}

object!(ThreadIsolateParams {
    id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    base: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    carry: Option<bool>,
});
object!(SummaryReply { summary: String });
object!(GitStateParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thread_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    project_id: Option<Id>,
});
object!(ProjectIdParams { project_id: Id });
object!(GitBranchesReply { branches: Vec<Branch> });
object!(GitLogParams { thread_id: Id, limit: u32 });
object!(GitLogReply { commits: Vec<Commit> });
object!(GitCommitParams {
    thread_id: Id,
    message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    paths: Option<Vec<String>>,
    /// Commit Staged (`review-stage`): what is in the index as it is, nothing added; not with `paths`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    staged: bool,
});
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GitCommitReply {
    pub commit: Commit,
}
object!(ThreadIdParams { thread_id: Id });
object!(GitMessageReply { message: String });
object!(PrCreateParams {
    thread_id: Id,
    title: String,
    body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    base: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    draft: Option<bool>,
});
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PrCreateReply {
    pub pr: PullRequest,
}

/// The `features` names of PROTOCOL-2.md, one per part.
pub mod feature {
    pub const WORKTREES: &str = "worktrees";
    pub const GIT: &str = "git";
    pub const PULL_REQUESTS: &str = "pull-requests";
    pub const CHECKPOINTS: &str = "checkpoints";
    pub const FORKS: &str = "forks";
    pub const STEER: &str = "steer";
    pub const ATTACHMENTS: &str = "attachments";
    pub const SEND_LATER: &str = "send-later";
    /// Round 9: `thread.requeue` takes `to`, a queued message's new place.
    pub const QUEUE_ORDER: &str = "queue-order";
    /// r16-opencode: `thread.sendNow` takes `stop`, for an agent that cannot be told while it works.
    pub const STOP_AND_SEND: &str = "stop-and-send";
    /// r16-opencode: a working thread's shell may carry `agentWait`.
    pub const AGENT_WAIT: &str = "agent-wait";
    pub const PROMPTS: &str = "prompts";
    pub const SEARCH: &str = "search";
    /// `files.search`, for `@` mentions.
    pub const MENTIONS: &str = "mentions";
    /// `thread.update` with `pinned`.
    pub const PIN: &str = "pin";
    pub const PAGING: &str = "paging";
    pub const EXPORT: &str = "export";
    /// SETTINGS.md: `settings.get`, `settings.set`, `acp.put`, `acp.remove`, the `settings` event.
    pub const SETTINGS: &str = "settings";
    /// `thread.file`: pictures and models a reply points to.
    pub const REPLY_FILES: &str = "reply-files";
    /// Round 9 (lane undo): `thread.undoTurn`, Undo This Turn with the conversation.
    pub const UNDO_TURN: &str = "undo-turn";
    /// Round 9 (lane undo): a working agent carries on through an engine restart where its computer can keep it.
    pub const KEPT_RUNS: &str = "kept-runs";
    /// Round 9 (lane undo): `keepAwake` in the settings.
    pub const KEEP_AWAKE: &str = "keep-awake";
    /// r23-dictionary: `dictionary` in the settings (her own words for dictation).
    pub const DICTIONARY: &str = "dictionary";
}
