//! Every method's params and reply, and the `Method` trait that ties a name to both.

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RepoTarget {
    pub project_id: Id,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RepoSelection {
    pub path: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReposSendParams {
    pub id: Id,
    pub agent_id: Id,
    pub model: String,
    pub primary: RepoTarget,
    pub linked: Vec<RepoTarget>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReposReviewParams {
    /// Return only paths, rename sources and statuses. Counts and binary flags are not computed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paths_only: bool,
    pub id: Id,
    pub primary: RepoTarget,
    pub target: RepoTarget,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReposReviewReply {
    pub branch: String,
    pub head: String,
    pub files: Vec<ReviewFile>,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReposLinesParams {
    pub id: Id,
    pub primary: RepoTarget,
    pub target: RepoTarget,
    pub branch: String,
    pub head: String,
    pub path: String,
    pub from: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReposLinesReply {
    pub lines: Vec<DiffLine>,
    pub total: u32,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReposCommitParams {
    pub id: Id,
    pub primary: RepoTarget,
    pub target: RepoTarget,
    pub branch: String,
    pub head: String,
    pub files: Vec<RepoSelection>,
    pub message: String,
}

/// A method: its name on the wire, its params and its reply.
pub trait Method {
    const NAME: &'static str;
    type Params: Serialize + DeserializeOwned + Send + 'static;
    type Reply: Serialize + DeserializeOwned + Send + 'static;
}

/// `{}`: the params or reply of a method that has none.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Empty {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ResetTickets {
    pub count: u32,
    /// Opaque binding to the provider account and available credit inventory.
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UsageResetParams {
    pub agent_id: String,
    pub revision: String,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ClientInfo {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HelloParams {
    pub token: String,
    pub client: ClientInfo,
    /// R20-PQ-IDS: a device's ML-DSA-65 proof beside its token (CRYPTO.md, "Identities"). An engine before round 20
    /// ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq: Option<PqProof>,
    /// CRYPTO.md "Links": this device can take a new token in the reply (`HelloReply.newToken`) and confirm it with
    /// `device.tokenSaved`. Left out by an older build, and by a hello that only checks the connection.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rotate: bool,
}

/// R20-PQ-IDS: an ML-DSA-65 public key (base64url) and its signature (base64url) over the 32 bytes the connection's
/// TLS session exports for `lumen-remote-pq-v1`, under the context `lumen-remote-device-pq-v1` (a device) or
/// `lumen-remote-engine-pq-v1` (the engine).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PqProof {
    pub key: String,
    pub sig: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HelloReply {
    pub engine: EngineInfo,
    /// R20-PQ-IDS: on the remote listener, the engine's own proof. An app before round 20 ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq: Option<PqProof>,
    /// CRYPTO.md "Links": a new device token, issued inside a post-quantum session to replace one that crossed a
    /// classic link. The old one keeps working until the device says `device.tokenSaved` (or says hello with the new
    /// one), then dies. Only to a hello with `rotate`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct IdParams {
    pub id: Id,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectAddParams {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectAddReply {
    pub project: Project,
}

/// ICONS.md: `project.icon`'s reply. `mime` is `image/png` (a picture the engine made) or `image/svg+xml` (one it
/// checked); `data` is base64.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectIconReply {
    pub mime: String,
    pub data: String,
    pub v: String,
}

/// PROTOCOL-2.md, "The day's tallies" (POLISH.md 20): `inbox.day`'s reply. Since `start`, the local midnight of the
/// engine's own computer: the threads the person marked done and the threads that failed (and are failed still); and
/// the threads with an agent writing now. Counted on read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct DayTally {
    pub start: Time,
    pub done: u32,
    pub failed: u32,
    pub working: u32,
    /// The threads `done` counts, newest done first: the Inbox's "Done today" lists these, so its rows and its figure
    /// are one count (round 9). An engine before round 9 leaves it out.
    #[serde(default)]
    pub done_ids: Vec<Id>,
}

/// The feature an engine with `inbox.day` names.
pub const FEATURE_INBOX_DAY: &str = "inbox-day";

/// ICONS.md: `project.iconSet`. `path` picks that file; `letter` goes back to the letter; neither looks again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectIconSetParams {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letter: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectUpdateParams {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<i64>,
    /// GITHUB.md (SHELL-49): its GitHub repository, `owner/name`; `""` goes back to the remote's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadCreateParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    pub agent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    pub access: Access,
    pub text: String,
    /// The thread gets a worktree and branch of its own before it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<Id>>,
    /// r20-mentions (`FEATURE_MENTIONS`): the models and projects the first message names with "@".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mentions: Option<Vec<Mention>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadCreateReply {
    pub thread_id: Id,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadSendParams {
    pub id: Id,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<Id>>,
    /// Send Later: queued until then, even when the agent is idle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Time>,
    /// r20-mentions (`FEATURE_MENTIONS`): the models and projects the message names with "@".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mentions: Option<Vec<Mention>>,
}

impl ThreadSendParams {
    pub fn new(id: impl Into<Id>, text: impl Into<String>) -> Self {
        ThreadSendParams { id: id.into(), text: text.into(), attachments: None, at: None, mentions: None }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadSendReply {
    pub queued: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadUpdateParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fast: Option<bool>,
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<Access>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<bool>,
    /// `0` wakes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snoozed_until: Option<Time>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned: Option<bool>,
    /// MEMORY.md: `false` switches the thread off its project's memory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<bool>,
    /// PROTOCOL-2.md, "Archive, tags and folders": archives it or brings it back. `conflict` while its agent works or
    /// waits on the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
    /// Its tags, all of them: each is made lower case, its `#` and spaces taken out; empty ones and repeats are dropped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    /// The folder of its project's list it goes in; `""` takes it out of its folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// TOOLS.md: "Let this thread use Lumen" for this thread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lumen_tools: Option<bool>,
}

/// `folder.rename`: every thread of the project in the folder `name` moves to the folder `to`; `to: ""` takes them out
/// of it (the threads stay). Replies with how many moved.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FolderRenameParams {
    pub project_id: Id,
    pub name: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CountReply {
    pub count: u32,
}

/// The features an engine with round 9's filing names (PROTOCOL-2.md, "Archive, tags and folders").
pub const FEATURE_ARCHIVE: &str = "archive";
pub const FEATURE_TAGS: &str = "tags";
pub const FEATURE_FOLDERS: &str = "folders";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadUnqueueParams {
    pub id: Id,
    pub queued_id: Id,
}

/// `pending.answer`: a request is answered with `decision` (and `scope`, `note`), a question with
/// `choiceId` and/or `text`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PendingAnswerParams {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<Decision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<Scope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// A request allowed: the thread moves to this level first (a plan approved to build, Full access).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<Access>,
    /// A question: one answer for each of its questions (the first, then `more`), each with any choices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<Vec<QuestionAnswer>>,
    /// A question left to the agent's judgment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip: Option<bool>,
    /// A secret: its value. Absent or empty, the person chose not to share it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
}

/// The answer to one question of a question card.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct QuestionAnswer {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choice_ids: Vec<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewGetParams {
    pub thread_id: Id,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewLinesParams {
    pub thread_id: Id,
    pub path: String,
    pub from: u32,
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewLinesReply {
    pub lines: Vec<DiffLine>,
    pub total: u32,
    /// What of each hunk on this page is in the index (`review-stage`); hunks with none are left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub staged: Vec<StagedHunk>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewViewedParams {
    pub thread_id: Id,
    pub path: String,
    pub viewed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewComment {
    pub path: String,
    pub line: u32,
    pub side: Side,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewSendParams {
    pub thread_id: Id,
    pub comments: Vec<ReviewComment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// What a device says about itself when it pairs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct DeviceHello {
    pub name: String,
    pub os: DeviceOs,
}

/// `pair`: a device's first request on the remote listener, in place of `hello`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PairParams {
    pub code: String,
    pub device: DeviceHello,
    pub client: ClientInfo,
    /// R20-PQ-IDS: the device's ML-DSA-65 key and its proof, as in `hello`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq: Option<PqProof>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PairReply {
    /// The device token: 32 random bytes, base64url. The engine keeps only its SHA-256.
    pub token: String,
    pub device_id: Id,
    pub machine_name: String,
    pub engine: EngineInfo,
    /// R20-PQ-IDS: the engine's proof, as in `hello`'s reply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq: Option<PqProof>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RemoteSetParams {
    /// Absent: left as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// A relay's address (RELAY.md), or `""` for none. Absent: left as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
}

/// JOIN.md: the Lumen Relay switch.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct LumenRelayParams {
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct DeviceUpdateParams {
    pub id: Id,
    pub name: String,
}

macro_rules! methods {
    ($($ty:ident = $wire:literal: $params:ty => $reply:ty;)+) => {
        $(
            #[doc = concat!("`", $wire, "`")]
            #[derive(Debug, Clone, Copy)]
            pub struct $ty;
            impl Method for $ty {
                const NAME: &'static str = $wire;
                type Params = $params;
                type Reply = $reply;
            }
        )+
        /// Every method name, in the order PROTOCOL.md lists them.
        pub const METHOD_NAMES: &[&str] = &[$($wire),+];
    };
}

/// NOTIFY.md, "Answering from a notice": a request or a question that waits, exactly as `thread.open` gives it, read
/// without opening its thread or marking it read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PendingGetReply {
    pub pending: Pending,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ContextParams {
    pub id: Id,
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ContextReply {
    pub resumable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<u64>,
}

methods! {
    Hello = "hello": HelloParams => HelloReply;
    Sync = "sync": Empty => Snapshot;
    AgentsRefresh = "agents.refresh": Empty => Empty;
    ProjectAdd = "project.add": ProjectAddParams => ProjectAddReply;
    ProjectUpdate = "project.update": ProjectUpdateParams => Empty;
    ProjectRemove = "project.remove": IdParams => Empty;
    ProjectIconGet = "project.icon": IdParams => ProjectIconReply;
    ProjectIconSet = "project.iconSet": ProjectIconSetParams => ProjectAddReply;
    ThreadCreate = "thread.create": ThreadCreateParams => ThreadCreateReply;
    ThreadOpen = "thread.open": ThreadOpenParams => ThreadDetail;
    ThreadClose = "thread.close": IdParams => Empty;
    ReposSend = "repos.send": ReposSendParams => Empty;
    ReposReview = "repos.review": ReposReviewParams => ReposReviewReply;
    ReposLines = "repos.lines": ReposLinesParams => ReposLinesReply;
    ReposCommit = "repos.commit": ReposCommitParams => GitCommitReply;
    ThreadContext = "thread.context": ContextParams => ContextReply;
    ThreadSend = "thread.send": ThreadSendParams => ThreadSendReply;
    ThreadStop = "thread.stop": IdParams => Empty;
    ThreadRetry = "thread.retry": IdParams => Empty;
    ThreadUpdate = "thread.update": ThreadUpdateParams => Empty;
    ThreadUnqueue = "thread.unqueue": ThreadUnqueueParams => Empty;
    ThreadDelete = "thread.delete": IdParams => Empty;
    PendingAnswer = "pending.answer": PendingAnswerParams => Empty;
    ReviewGet = "review.get": ReviewGetParams => Review;
    ReviewLines = "review.lines": ReviewLinesParams => ReviewLinesReply;
    ReviewViewed = "review.viewed": ReviewViewedParams => Empty;
    ReviewSend = "review.send": ReviewSendParams => Empty;
    UsageReset = "usage.reset": UsageResetParams => Empty;
    UsageRefresh = "usage.refresh": Empty => Empty;
    // NOTIFY.md
    AlertsGet = "alerts.get": Empty => AlertsReply;
    AlertsSet = "alerts.set": AlertsSetParams => AlertsReply;
    Pair = "pair": PairParams => PairReply;
    RemoteGet = "remote.get": Empty => RemoteState;
    RemoteSet = "remote.set": RemoteSetParams => RemoteState;
    RemotePairStart = "remote.pair.start": Empty => RemoteState;
    // r24-tailscale (TAILSCALE.md)
    RemoteTailscale = "remote.tailscale": TailscaleSwitchParams => RemoteState;
    RemotePairCancel = "remote.pair.cancel": Empty => RemoteState;
    DeviceUpdate = "device.update": DeviceUpdateParams => Empty;
    DeviceRemove = "device.remove": IdParams => Empty;
    DeviceLeave = "device.leave": Empty => Empty;
    // CRYPTO.md "Links": the device has kept the token its hello's reply carried; the old one dies.
    DeviceTokenSaved = "device.tokenSaved": Empty => Empty;
    // PROTOCOL-2.md
    ThreadStep = "thread.step": ThreadStepParams => Step;
    ThreadEntries = "thread.entries": ThreadEntriesParams => ThreadEntriesReply;
    ThreadSteer = "thread.steer": ThreadSteerParams => ThreadSendReply;
    ThreadRequeue = "thread.requeue": ThreadRequeueParams => Empty;
    ThreadSendNow = "thread.sendNow": ThreadSendNowParams => ThreadSendReply;
    ThreadFork = "thread.fork": ThreadForkParams => ThreadIdReply;
    ThreadEditResend = "thread.editResend": ThreadEditResendParams => ThreadIdReply;
    ThreadRetryWith = "thread.retryWith": ThreadRetryWithParams => ThreadIdReply;
    ThreadExport = "thread.export": IdParams => ThreadExportReply;
    AttachmentBegin = "attachment.begin": AttachmentBeginParams => AttachmentIdReply;
    AttachmentChunk = "attachment.chunk": AttachmentChunkParams => Empty;
    AttachmentEnd = "attachment.end": AttachmentEndParams => AttachmentReply;
    AttachmentFromPath = "attachment.fromPath": AttachmentFromPathParams => AttachmentReply;
    AttachmentRead = "attachment.read": AttachmentReadParams => AttachmentReadReply;
    ThreadFile = "thread.file": ThreadFileParams => ThreadFileReply;
    FilesSearch = "files.search": FilesSearchParams => FilesSearchReply;
    PromptsList = "prompts.list": Empty => PromptsReply;
    PromptsPut = "prompts.put": PromptsPutParams => PromptReply;
    PromptsRemove = "prompts.remove": IdParams => Empty;
    SearchThreads = "search": SearchParams => SearchReply;
    ThreadUndo = "thread.undo": ThreadUndoParams => ThreadUndoReply;
    ThreadRestoreUndo = "thread.restore.undo": ThreadRestoreUndoParams => Empty;
    ThreadUndoTurn = "thread.undoTurn": ThreadUndoTurnParams => ThreadUndoTurnReply;
    ThreadIsolate = "thread.isolate": ThreadIsolateParams => Empty;
    ThreadMerge = "thread.merge": IdParams => SummaryReply;
    ThreadDiscard = "thread.discard": IdParams => Empty;
    GitStateGet = "git.state": GitStateParams => GitState;
    GitBranches = "git.branches": ProjectIdParams => GitBranchesReply;
    GitLog = "git.log": GitLogParams => GitLogReply;
    GitCommit = "git.commit": GitCommitParams => GitCommitReply;
    GitMessage = "git.message": ThreadIdParams => GitMessageReply;
    GitPush = "git.push": ThreadIdParams => Empty;
    GitPull = "git.pull": ProjectIdParams => Empty;
    PrCreate = "pr.create": PrCreateParams => PrCreateReply;
    PrRefresh = "pr.refresh": ThreadIdParams => Empty;
    // SETTINGS.md
    SettingsGet = "settings.get": Empty => SettingsGetReply;
    SettingsSet = "settings.set": SettingsSetParams => SettingsReply;
    AcpPut = "acp.put": AcpPutParams => AcpPutReply;
    AcpRemove = "acp.remove": IdParams => Empty;
    // r11-more: several of one agent (AGENTSETUP.md, "Several of one agent").
    InstancePut = "instance.put": InstancePutParams => InstancePutReply;
    InstanceRemove = "instance.remove": IdParams => Empty;
    ProgramsFind = "programs.find": ProgramsFindParams => ProgramsFindReply;
    // r13-agents: an agent's own environment values (AGENTSETUP.md).
    AgentEnv = "agent.env": AgentEnvParams => AgentEnvReply;
    AgentEnvSet = "agent.envSet": AgentEnvSetParams => AgentEnvReply;
    EngineCost = "engine.cost": EngineCostParams => EngineCostReply;
    // PROTOCOL-2.md, "A terminal in a thread"
    TerminalOpen = "terminal.open": TerminalOpenParams => TerminalReply;
    TerminalList = "terminal.list": ThreadIdParams => TerminalsReply;
    TerminalAttach = "terminal.attach": IdParams => TerminalAttachReply;
    TerminalDetach = "terminal.detach": IdParams => Empty;
    TerminalWrite = "terminal.write": TerminalWriteParams => Empty;
    TerminalResize = "terminal.resize": TerminalResizeParams => Empty;
    TerminalAck = "terminal.ack": TerminalAckParams => Empty;
    TerminalClear = "terminal.clear": IdParams => Empty;
    TerminalClose = "terminal.close": IdParams => Empty;
    // MEMORY.md
    MemoryGet = "memory.get": MemoryGetParams => MemoryReply;
    MemorySet = "memory.set": MemorySetParams => MemoryReply;
    MemoryPut = "memory.put": MemoryPutParams => MemoryNoteReply;
    MemoryRemove = "memory.remove": MemoryRemoveParams => Empty;
    MemoryOrder = "memory.order": MemoryOrderParams => Empty;
    MemoryOfferAnswer = "memory.offer": MemoryOfferParams => MemoryOfferReply;
    // PROTOCOL-2.md, "The day's tallies"
    InboxDay = "inbox.day": Empty => DayTally;
    FolderRename = "folder.rename": FolderRenameParams => CountReply;
    // PUSH.md
    PushRegister = "push.register": PushRegisterParams => PushMine;
    PushUnregister = "push.unregister": Empty => PushMine;
    PushGet = "push.get": Empty => PushMine;
    PushDevices = "push.devices": Empty => PushState;
    // LIVE.md (round 23)
    LiveGet = "live.get": Empty => LiveSet;
    // ACCOUNT.md
    AccountGet = "account.get": Empty => AccountState;
    AccountSignin = "account.signin": AccountSigninParams => AccountState;
    AccountSigninCancel = "account.signin.cancel": Empty => AccountState;
    AccountSignout = "account.signout": AccountSignoutParams => AccountState;
    AccountDelete = "account.delete": Empty => AccountState;
    AccountListSet = "account.list": AccountListParams => AccountState;
    AccountProfile = "account.profile": ProfileParams => serde_json::Value;
    AccountBusiness = "account.business": BusinessParams => serde_json::Value;
    AccountRefresh = "account.refresh": Empty => AccountState;
    AccountAskFor = "account.ask": AccountAskParams => AccountState;
    AccountAskCancel = "account.ask.cancel": Empty => AccountState;
    AccountAnswer = "account.answer": AccountAnswerParams => AccountState;
    // JOIN.md
    AccountJoinStart = "account.join.start": IdParams => AccountState;
    AccountJoinApprove = "account.join.approve": AccountJoinApproveParams => AccountState;
    AccountJoinSigned = "account.join.signed": AccountJoinSignedParams => AccountState;
    AccountJoinRefuse = "account.join.refuse": IdParams => AccountState;
    AccountJoinDismiss = "account.join.dismiss": IdParams => AccountState;
    SetHistory = "set.history": Empty => SetHistoryReply;
    RemoteRelayNew = "remote.relay.new": Empty => RemoteState;
    RemoteLumenRelay = "remote.lumenRelay": LumenRelayParams => RemoteState;
    // PREVIEW.md
    PreviewSet = "preview.set": PreviewSetParams => PreviewReply;
    PreviewCheckNow = "preview.check": ThreadIdParams => PreviewCheck;
    PreviewOpen = "preview.open": ThreadIdParams => PreviewOpenReply;
    PreviewClose = "preview.close": IdParams => Empty;
    PreviewFetch = "preview.fetch": PreviewFetchParams => PreviewFetchReply;
    PreviewMore = "preview.more": IdParams => PreviewMoreReply;
    PreviewWsOpen = "preview.ws.open": PreviewWsOpenParams => PreviewWsOpenReply;
    PreviewWsSend = "preview.ws.send": PreviewWsSendParams => Empty;
    PreviewWsClose = "preview.ws.close": PreviewSocketParams => Empty;
    PreviewWatch = "preview.watch": PreviewWatchParams => Empty;
    // TOOLS.md
    PreviewAnswer = "preview.answer": PreviewAnswerParams => Empty;
    McpRevoke = "mcp.revoke": IdParams => Empty;
    McpAttach = "mcp.attach": McpAttachParams => Empty;
    McpDiscover = "mcp.discover": McpDiscoverParams => McpDiscoverReply;
    McpApps = "mcp.apps": McpAppsParams => McpAppsReply;
    McpList = "mcp.list": Empty => McpListReply;
    McpPut = "mcp.put": McpServerPut => McpServerReply;
    McpRemove = "mcp.remove": IdParams => Empty;
    // Round 23 settings (polish 17): ask one of her servers again now, as the engine asks it for its icons.
    McpCheck = "mcp.check": IdParams => Empty;
    // BOTS.md
    BotsGet = "bots.get": BotsGetParams => BotsState;
    BotsPut = "bots.put": BotPutParams => BotReply;
    BotsRemove = "bots.remove": IdParams => Empty;
    BotsPause = "bots.pause": BotsPauseParams => BotsState;
    BotSend = "bot.send": BotSendParams => BotSendReply;
    BotMention = "bot.mention": BotMentionParams => BotSendReply;
    BotFresh = "bot.fresh": IdParams => BotReply;
    BotActivityGet = "bot.activity": BotActivityParams => BotActivityReply;
    BotSearch = "bot.search": BotSearchParams => BotSearchReply;
    BotSecret = "bot.secret": BotSecretParams => Empty;
    BotSay = "bot.say": BotSayParams => BotSendReply;
    BotCall = "bot.call": BotCallParams => Empty;
    // SET.md
    SetGet = "set.get": Empty => SetState;
    SetKey = "set.key": SetKeyParams => Empty;
    SetPqKey = "set.pqkey": SetPqKeyParams => SetPqKeyReply;
    SetJoin = "set.join": SetJoinParams => SetState;
    // r24-tailscale: a computer's routes, in her order
    SetRoutes = "set.routes": SetRoutesParams => SetState;
    SetAnswer = "set.answer": SetAnswerParams => Empty;
    SetFolders = "set.folders": SetFoldersParams => SetFoldersReply;
    SetMachine = "set.machine": MachineIdParams => SetMachineReply;
    RemotePairGuest = "remote.pair.guest": RemotePairGuestParams => RemoteState;
    SetAsk = "set.ask": SetAskParams => SetState;
    // UPDATES.md
    UpdateGet = "update.get": Empty => UpdateState;
    UpdateSet = "update.set": UpdateSetParams => UpdateState;
    UpdateCheck = "update.check": Empty => UpdateState;
    UpdateApply = "update.apply": Empty => UpdateState;
    UpdateSeen = "update.seen": Empty => UpdateState;
    UpdateReport = "update.report": UpdateReportParams => UpdateState;
    UpdateDownloadGet = "update.download": UpdateDownloadParams => UpdateDownload;
    // SCHEDULES.md
    ScheduleList = "schedule.list": Empty => ScheduleListReply;
    ScheduleCreate = "schedule.create": ScheduleParams => ScheduleReply;
    ScheduleUpdate = "schedule.update": ScheduleUpdateParams => ScheduleReply;
    SchedulePause = "schedule.pause": SchedulePauseParams => Empty;
    ScheduleRemove = "schedule.remove": IdParams => Empty;
    ScheduleRunNow = "schedule.runNow": IdParams => ScheduleRunReply;
    ScheduleRuns = "schedule.runs": ScheduleRunsParams => ScheduleRunsReply;
    ScheduleNext = "schedule.next": ScheduleNextParams => ScheduleNextReply;
    // AGENTSETUP.md
    AgentPlanGet = "agent.plan": AgentIdParams => AgentPlan;
    AgentInstall = "agent.install": AgentInstallParams => AgentJobReply;
    AgentUpdate = "agent.update": AgentIdParams => AgentJobReply;
    AgentSignIn = "agent.signIn": AgentSignInParams => AgentJobReply;
    AgentInput = "agent.input": AgentInputParams => Empty;
    AgentStop = "agent.stop": IdParams => Empty;
    AgentJobs = "agent.jobs": Empty => AgentJobsReply;
    AgentPath = "agent.path": AgentPathParams => AgentPlan;
    // r22-updates: an agent updating by itself between turns, and a look for the newest versions now.
    AgentAutoUpdate = "agent.autoUpdate": AgentAutoUpdateParams => Empty;
    AgentCheckLatest = "agent.checkLatest": Empty => Empty;
    // Revert and stage from the review (PROTOCOL.md)
    ReviewRevert = "review.revert": ReviewRevertParams => ReviewRevertReply;
    ReviewStage = "review.stage": ReviewStageParams => Empty;
    // The Files panel (PROTOCOL-2.md)
    FilesList = "files.list": FilesListParams => FilesListReply;
    FilesRead = "files.read": FilesReadParams => FilesReadReply;
    FilesWrite = "files.write": FilesWriteParams => FilesWriteReply;
    FilesOpen = "files.open": FilesOpenParams => Empty;
    // Round 16 (lane ghlinks): paths in a reply, made links where they are.
    PathsCheck = "paths.check": PathsCheckParams => PathsCheckReply;
    PathsOpen = "paths.open": PathsOpenParams => Empty;
    // PROTOCOL-2.md, "Spend and budgets"
    SpendGet = "spend.get": Empty => SpendReport;
    SpendThread = "spend.thread": ThreadIdParams => ThreadSpend;
    SpendBudget = "spend.budget": SpendBudgetParams => SpendBudgetsReply;
    SpendOutsideSet = "spend.outside": SpendOutsideParams => SpendOutsideReply;
    // GITHUB.md (round 9, lane github)
    GitBranchList = "git.branchList": GitPlace => BranchListReply;
    GitSwitch = "git.switch": GitSwitchParams => Empty;
    GitStashes = "git.stashes": GitPlace => StashesReply;
    GitStash = "git.stash": GitStashParams => StashesReply;
    GitHistory = "git.history": GitHistoryParams => GitHistoryReply;
    GitShow = "git.show": GitShowParams => GitShowReply;
    GitShowFile = "git.showFile": GitShowFileParams => FileDiffReply;
    GitConflicts = "git.conflicts": GitPlace => ConflictsReply;
    GitResolve = "git.resolve": GitResolveParams => ConflictsReply;
    GitMergeEnd = "git.mergeEnd": GitMergeEndParams => Empty;
    GhPrs = "gh.prs": GhListParams => GhPrsReply;
    GhPr = "gh.pr": GhNumberParams => GhPrReply;
    GhPrFile = "gh.prFile": GhPrFileParams => FileDiffReply;
    GhPrAct = "gh.prAct": GhPrActParams => Empty;
    GhIssues = "gh.issues": GhListParams => GhIssuesReply;
    GhIssue = "gh.issue": GhNumberParams => GhIssueReply;
    GhIssueComment = "gh.issueComment": GhCommentParams => Empty;
    GhRepo = "gh.repo": GitPlace => GhRepoReply;
    GhImage = "gh.image": GhImageParams => GhImageReply;
    GhPeekGet = "gh.peek": GhPeekParams => GhPeekReply;
    GhStatusGet = "gh.status": GhMachineParams => GhStatus;
    GhSignInStart = "gh.signIn": GhMachineParams => GhStatus;
    GhSignInCancel = "gh.signInCancel": GhMachineParams => GhStatus;
    GhSignOut = "gh.signOut": GhMachineParams => GhStatus;
    PrWatchSet = "pr.watch": PrWatchParams => PrWatchReply;
    // Round 28 (lane review): the Review page (review_board.rs)
    ReviewBoardGet = "review.board": ReviewBoardParams => ReviewBoard;
    ReviewLink = "review.link": ReviewLinkParams => Empty;
    // NOTIFY.md, "Answering from a notice"
    PendingGet = "pending.get": IdParams => PendingGetReply;
    // HEALTH.md
    HealthGet = "health.get": Empty => HealthState;
    HealthCheckRun = "health.check": Empty => HealthRun;
    HealthRepair = "health.repair": Empty => HealthRun;
    HealthSet = "health.set": HealthSetParams => HealthState;
    HealthReportGet = "health.report": HealthReportParams => HealthReport;
    HealthClearCrashes = "health.clearCrashes": Empty => HealthState;
    BackupMake = "backup.make": Empty => BackupInfo;
    BackupLookGet = "backup.look": IdParams => BackupLook;
    BackupRestore = "backup.restore": IdParams => Empty;
    BackupReset = "backup.reset": BackupResetParams => Empty;
    BackupSave = "backup.save": BackupSaveParams => BackupSaveReply;
    BackupImport = "backup.import": BackupImportParams => BackupInfo;
    EngineRestart = "engine.restart": Empty => Empty;
    CliPath = "cli.path": CliPathParams => CliState;
    // CHANNELS.md
    ChannelLumi = "channel.lumi": serde_json::Value => serde_json::Value;
    ChannelGet = "channel.get": ChannelGetParams => BotChannels;
    ChannelPut = "channel.put": ChannelPutParams => BotChannels;
    ChannelRemove = "channel.remove": ChannelRemoveParams => BotChannels;
    HookList = "hook.list": Empty => HookListReply;
    HookCreate = "hook.create": HookCreateParams => HookReply;
    HookUpdate = "hook.update": HookUpdateParams => HookReply;
    HookRemove = "hook.remove": IdParams => Empty;
    BotRepos = "bot.repos": BotReposParams => BotReposReply;
    // PROJECTS.md
    ProjectHome = "project.home": Empty => ProjectsHome;
    ProjectHomeSet = "project.homeSet": ProjectHomeSetParams => ProjectsHome;
    ProjectClone = "project.clone": ProjectCloneParams => ProjectJobReply;
    ProjectMake = "project.make": ProjectMakeParams => ProjectAddReply;
    ProjectJobs = "project.jobs": Empty => ProjectJobsReply;
    ProjectJobStop = "project.jobStop": IdParams => Empty;
    ProjectScripts = "project.scripts": ProjectScriptsParams => ProjectAddReply;
    ProjectSuggested = "project.suggested": IdParams => ProjectSuggestedReply;
    ProjectRun = "project.run": ProjectRunParams => TerminalReply;
    ProjectGrants = "project.grants": IdParams => ProjectGrantsReply;
    ProjectGrantRemove = "project.grantRemove": ProjectGrantRemoveParams => Empty;
    // Round 26 (PROJECTS.md): a thread made a project; a project moved to another computer.
    ProjectFromThread = "project.fromThread": ProjectFromThreadParams => ProjectAddReply;
    ProjectMovePlanGet = "project.movePlan": ProjectMoveParams => ProjectMovePlan;
    ProjectMove = "project.move": ProjectMoveParams => ProjectJobReply;
    ProjectReceive = "project.receive": ProjectReceiveParams => ProjectReceiveReply;
    // CLOUD.md
    CloudGet = "cloud.get": Empty => CloudState;
    CloudToken = "cloud.token": CloudTokenParams => CloudState;
    CloudOffersGet = "cloud.offers": CloudProviderParams => CloudOffers;
    CloudCreate = "cloud.create": CloudCreateParams => CloudServerReply;
    CloudPowerSet = "cloud.power": CloudPowerParams => CloudState;
    CloudDelete = "cloud.delete": CloudDeleteParams => CloudState;
    CloudForget = "cloud.forget": IdParams => CloudState;
    CloudRetry = "cloud.retry": IdParams => CloudServerReply;
    CloudSignIn = "cloud.signIn": CloudProviderParams => CloudSignInReply;
    CloudSubscriptionSet = "cloud.subscription": CloudSubscriptionParams => CloudState;
    CloudRefresh = "cloud.refresh": Empty => CloudState;
    CloudHostKeyGet = "cloud.hostKey": CloudHostKeyParams => CloudHostKey;
    CloudSetUp = "cloud.setUp": CloudSetUpParams => CloudSetUpReply;
    DeviceLab = "device.lab": serde_json::Value => serde_json::Value;
    MachineInspect = "machine.inspect": serde_json::Value => serde_json::Value;
    MachineQueue = "machine.queue": serde_json::Value => serde_json::Value;
    MachineUpkeepGet = "machine.upkeep": MachineParams => MachineUpkeep;
    MachineRestart = "machine.restart": MachineRestartParams => Empty;
    // Side chats, second opinions and gists (PROTOCOL-2.md)
    SideOpen = "side.open": SideOpenParams => SideReply;
    SideList = "side.list": SideListParams => SideListReply;
    SideOpinion = "side.opinion": SideOpinionParams => SideReply;
    SideRemove = "side.remove": IdParams => Empty;
    ThreadGist = "thread.gist": ThreadGistParams => ThreadGistReply;
    // IMPORT.md (r14-import)
    ImportSources = "import.sources": Empty => ImportSourcesReply;
    ImportPlanGet = "import.plan": ImportAppParams => ImportPlan;
    ImportStart = "import.start": ImportAppParams => ImportJobReply;
    ImportStop = "import.stop": IdParams => Empty;
    // THEMES.md (round 16)
    ThemeList = "theme.list": Empty => ThemeListReply;
    ThemeGet = "theme.get": ThemeGetParams => ThemeGetReply;
    ThemeSave = "theme.save": ThemeSaveParams => ThemeReply;
    ThemeDelete = "theme.delete": IdParams => Empty;
    ThemeRestore = "theme.restore": ThemeRestoreParams => ThemeReply;
    ThemeUse = "theme.use": ThemeUseParams => ThemeUseReply;
    ThemeReport = "theme.report": ThemeReportParams => Empty;
    // Round 17: a Google Fonts family a theme names, fetched once by the engine and kept.
    ThemeFont = "theme.font": ThemeFontParams => ThemeFontReply;
    // Round 17: an approved icon set's glyphs for every icon Lumen uses, fetched once by the engine and kept.
    ThemeIconsGet = "theme.icons": ThemeIconsParams => ThemeIconsReply;
    // R24-PETS.md (round 24): her composer pets, and "Draw me a pet".
    PetList = "pet.list": Empty => PetListReply;
    PetSave = "pet.save": PetSaveParams => PetReply;
    PetDelete = "pet.delete": PetIdParams => Empty;
    PetDraw = "pet.draw": PetDrawParams => PetDrawReply;
    // r17-terms: a comment in a thread, which never reaches an agent (SET.md, "A guest").
    ThreadComment = "thread.comment": ThreadCommentParams => Empty;
    // ADDONS.md §4 (round 19)
    AddonsList = "addons.list": Empty => AddonsListReply;
    AddonFilesGet = "addon.files": AddonFilesParams => AddonFilesReply;
    AddonCheck = "addon.check": AddonCheckParams => AddonCheckReply;
    AddonInstall = "addon.install": AddonInstallParams => AddonReply;
    AddonWrite = "addon.write": AddonWriteParams => AddonWriteReply;
    AddonAllow = "addon.allow": AddonAllowParams => AddonReply;
    AddonEnable = "addon.enable": AddonEnableParams => AddonReply;
    AddonRevoke = "addon.revoke": AddonRevokeParams => AddonReply;
    AddonRemove = "addon.remove": AddonRemoveParams => Empty;
    AddonExport = "addon.export": IdParams => AddonExportReply;
    AddonSecret = "addon.secret": AddonSecretParams => AddonReply;
    AddonCall = "addon.call": AddonCallParams => serde_json::Value;
    AddonFetch = "addon.fetch": AddonFetchParams => AddonFetchReply;
    AddonStorage = "addon.storage": AddonStorageParams => AddonStorageReply;
    AddonPost = "addon.post": AddonPostParams => AddonPostReply;
    // Amendment 2: Lumen's examples, and what an add-on with threads: read is told of threads.
    AddonsExamples = "addons.examples": Empty => AddonExamplesReply;
    AddonExampleInstall = "addon.example": AddonExampleParams => AddonExampleReply;
    AddonThreads = "addon.threads": AddonThreadsParams => AddonThreadsReply;
    AddonThreadRead = "addon.thread": AddonThreadParams => AddonThreadReply;
    // Lane manage's ask: keep the running version, drop the held one.
    AddonManage = "addon.manage": serde_json::Value => AddonReply;
    AddonKeep = "addon.keep": IdParams => AddonReply;
    // r27-computer (COMPUTER.md)
    ComputerGet = "computer.get": Empty => ComputerState;
    ComputerSet = "computer.set": ComputerSetParams => ComputerState;
    ComputerStop = "computer.stop": ComputerStopParams => Empty;
    ComputerPermOpen = "computer.perm": ComputerPermParams => Empty;
}


/// `EngineInfo.features`: `pending.get`.
pub const FEATURE_PENDING_GET: &str = "pending-get";

/// Methods only a local connection (127.0.0.1 with the local token) may call. A device that calls one gets
/// `unauthorized`.
pub const LOCAL_ONLY: &[&str] = &[
    RemoteGet::NAME,
    RemoteSet::NAME,
    RemoteTailscale::NAME,
    RemotePairStart::NAME,
    RemotePairCancel::NAME,
    DeviceUpdate::NAME,
    DeviceRemove::NAME,
    AttachmentFromPath::NAME,
    AcpPut::NAME,
    AcpRemove::NAME,
    InstancePut::NAME,
    InstanceRemove::NAME,
    ProgramsFind::NAME,
    AgentEnv::NAME,
    AgentEnvSet::NAME,
    AgentPath::NAME,
    PushDevices::NAME,
    UpdateSet::NAME,
    UpdateCheck::NAME,
    DeviceLab::NAME,
    MachineInspect::NAME,
    MachineQueue::NAME,
    UpdateApply::NAME,
    UpdateSeen::NAME,
    UpdateReport::NAME,
    UpdateDownloadGet::NAME,
    // HEALTH.md: a path on this computer, and her shell's own files.
    BackupSave::NAME,
    BackupImport::NAME,
    CliPath::NAME,
];
