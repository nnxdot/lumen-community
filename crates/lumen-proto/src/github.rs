//! Branches, stashes, history, merge conflicts and GitHub inside the app (docs/GITHUB.md, round 9 lane github):
//! a checkout's branches with what each is ahead and behind, switching and making one; its stashes; its history with
//! the parents to draw its graph and a commit's own page; a stopped merge's conflicts, file by file; and, through the
//! `gh` program on the computer, a repository's pull requests, a pull request's page, commenting, reviewing and merging
//! it, watching it from a thread, its issues and its own page, and signing `gh` in from a device.
//!
//! Every method names its place as a thread (its checkout: its worktree, or its project's folder) or a project (its
//! folder), and every git or gh command runs there and nowhere else.

use serde::{Deserialize, Serialize};

use crate::*;

/// Branches with their counts, switching and making one (`git.branchList`, `git.switch`).
pub const FEATURE_BRANCHES: &str = "branches";
/// `git.stashes`, `git.stash`.
pub const FEATURE_STASHES: &str = "stashes";
/// `git.history`, `git.show`, `git.showFile`.
pub const FEATURE_HISTORY: &str = "history";
/// `git.conflicts`, `git.resolve`, `git.mergeEnd`.
pub const FEATURE_CONFLICTS: &str = "conflicts";
/// `gh.*`, `pr.watch`, `ThreadShell.prWatch`, `Project.repo`.
pub const FEATURE_GITHUB: &str = "github";
/// Round 17 (github): labels' colours, `gh.image` (avatars and GitHub's own pictures, fetched by the engine) and
/// `gh.peek` (a GitHub link's state and title, for its chip in a message).
pub const FEATURE_GH_LOOK: &str = "gh-look";

/// Where a git or gh method works: a thread's checkout, or a project's folder. One of them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GitPlace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    /// Round 16 (ghlinks): any repository on GitHub, `owner/name`, for the `gh.*` methods (a GitHub link opened in
    /// Lumen). Named alone, gh runs in the engine's own folder; beside a thread or a project, it names the repository
    /// instead of the project's own. The `git.*` methods ignore it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Branches

/// A branch and what it has that the one it is measured against lacks, and the other way.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BranchInfo {
    /// `main`, or a remote one's `origin/main`.
    pub name: String,
    pub current: bool,
    pub remote: bool,
    /// Its last commit's time.
    pub at: Time,
    /// Its last commit's subject.
    pub subject: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upstream: Option<String>,
    /// Its upstream was deleted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    /// What `ahead` and `behind` count against: its upstream, else the repository's default branch. Absent: nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub against: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    /// A thread of this computer whose own worktree is on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BranchListReply {
    /// The current one first, then the others newest first; local ones before remote ones. At most 300.
    pub branches: Vec<BranchInfo>,
    /// The repository's default branch (`origin/HEAD`, else `main` or `master` where one exists).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    /// The place is a thread's own worktree: it stays on its branch, so it cannot switch.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub worktree: bool,
    /// Files changed and not committed.
    pub dirty: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GitSwitchParams {
    #[serde(flatten)]
    pub place: GitPlace,
    /// A local branch, or a remote one (`origin/x`): its local branch, made to follow it when there is none.
    pub branch: String,
    /// Makes `branch` first, from `from` (default HEAD).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub create: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// With `create`: makes it and stays where it is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stay: bool,
}

// ---------------------------------------------------------------------------------------------
// Stashes

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Stash {
    /// Its commit: how it is named to `git.stash`, so a list renumbered since never reaches another one.
    pub id: String,
    /// Its place now (`stash@{index}`).
    pub index: u32,
    pub message: String,
    pub at: Time,
    /// The branch it was made on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Its files (at most 50), untracked ones too.
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct StashesReply {
    pub stashes: Vec<Stash>,
}

string_enum!(StashAction { Push = "push", Apply = "apply", Pop = "pop", Drop = "drop" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GitStashParams {
    #[serde(flatten)]
    pub place: GitPlace,
    pub action: StashAction,
    /// The stash's `id` (not push).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// push: its message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// History

/// One commit of a history, with what a graph needs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GraphCommit {
    pub id: String,
    pub short: String,
    pub subject: String,
    pub at: Time,
    pub author: String,
    /// Its parents' ids, the first parent first.
    pub parents: Vec<String>,
    /// The branches and tags at it (`HEAD -> main`, `origin/main`, `tag: v1`), as git names them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GitHistoryParams {
    #[serde(flatten)]
    pub place: GitPlace,
    /// 1 to 500.
    pub limit: u32,
    /// Commits already shown, to go on after them.
    #[serde(default, skip_serializing_if = "zero32")]
    pub skip: u32,
    /// Every branch, not only HEAD's history.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all: bool,
    /// One branch's (or a commit's) history instead of HEAD's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GitHistoryReply {
    /// Newest first, in an order where a commit comes before its parents.
    pub commits: Vec<GraphCommit>,
    pub more: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CommitFile {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub status: FileStatus,
    pub add: u32,
    pub del: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub binary: bool,
}

/// A commit's page: what it says and what it changed (against its first parent).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CommitPage {
    #[serde(flatten)]
    pub commit: GraphCommit,
    /// The message after its subject.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
    /// When it was committed, where that differs from when it was written (`at`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub committed_at: Option<Time>,
    /// At most 300.
    pub files: Vec<CommitFile>,
    /// More files than `files` holds.
    #[serde(default, skip_serializing_if = "zero32")]
    pub more_files: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GitShowParams {
    #[serde(flatten)]
    pub place: GitPlace,
    /// A commit's id (or its short id).
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GitShowReply {
    pub commit: CommitPage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GitShowFileParams {
    #[serde(flatten)]
    pub place: GitPlace,
    pub id: String,
    pub path: String,
}

/// One file's diff: at most 3,000 lines; `total` is how many it has.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FileDiffReply {
    pub lines: Vec<DiffLine>,
    pub total: u32,
}

// ---------------------------------------------------------------------------------------------
// Conflicts

string_enum!(StoppedOp { Merge = "merge", Rebase = "rebase", CherryPick = "cherry-pick", Revert = "revert" });

/// One part of a conflicted file: lines both sides agree on, or a conflict with each side's lines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ConflictPart {
    /// Lines outside any conflict (absent in a conflict).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ours: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theirs: Option<Vec<String>>,
    /// What both started from, where the file was written with it (diff3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ConflictFile {
    pub path: String,
    /// A fingerprint of the file as read: `git.resolve` refuses (`conflict`) if it changed since.
    pub seen: String,
    /// Its parts in order. Empty when the file has no markers git can show (deleted on one side, binary).
    pub parts: Vec<ConflictPart>,
    /// How many of `parts` are conflicts.
    pub conflicts: u32,
    /// Why it has no parts: `deleted` (on one side), `binary`, `too-big`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ConflictsReply {
    /// What is stopped part way; absent when nothing is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub op: Option<StoppedOp>,
    /// The branch or commit being brought in, as git names it (`feature/x`, `a1b2c3d`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theirs: Option<String>,
    /// The branch it is brought into.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ours: Option<String>,
    /// Files still conflicted, at most 200.
    pub files: Vec<ConflictFile>,
}

string_enum!(ConflictPick { Ours = "ours", Theirs = "theirs", Both = "both", Base = "base" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GitResolveParams {
    #[serde(flatten)]
    pub place: GitPlace,
    pub path: String,
    /// The `seen` it was read with.
    pub seen: String,
    /// One pick per conflict, in order; or
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picks: Option<Vec<ConflictPick>>,
    /// the whole file as it should be; or
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// one side's whole file (also for a file deleted on one side: `theirs` when theirs deleted it deletes it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<ConflictPick>,
}

string_enum!(MergeEnd { Continue = "continue", Abort = "abort" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GitMergeEndParams {
    #[serde(flatten)]
    pub place: GitPlace,
    pub end: MergeEnd,
}

// ---------------------------------------------------------------------------------------------
// GitHub: pull requests

string_enum!(PrReview { Approved = "approved", Changes = "changes", Required = "required", None = "none" });
string_enum!(PrListState { Open = "open", Closed = "closed", Merged = "merged", Done = "done", All = "all" });

/// A pull request in a list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PrRow {
    pub number: u64,
    pub title: String,
    pub state: PrState,
    pub author: String,
    /// Its branch and the one it goes into.
    pub head: String,
    pub base: String,
    /// When it last changed.
    pub at: Time,
    pub url: String,
    pub checks: PrChecks,
    pub review: PrReview,
    pub comments: u32,
    pub add: u32,
    pub del: u32,
    /// A thread of this computer that opened it or watches it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    /// Round 17: its labels with their colours.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<GhLabel>,
}

/// Round 17 (github): a label as GitHub keeps it: its name and its colour (six hex digits, no `#`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhLabel {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhListParams {
    #[serde(flatten)]
    pub place: GitPlace,
    pub state: PrListState,
    /// Opaque end cursor from the previous page of the same list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// 1 to 100.
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhPrsReply {
    /// `owner/name`.
    pub repo: String,
    pub prs: Vec<PrRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

string_enum!(CheckState { Passing = "passing", Failing = "failing", Pending = "pending", Skipped = "skipped" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PrCheck {
    pub name: String,
    pub state: CheckState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    /// Its page on GitHub.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PrFile {
    pub path: String,
    pub add: u32,
    pub del: u32,
}

string_enum!(PrEventKind { Comment = "comment", Review = "review", Commit = "commit" });

/// One thing in a pull request's conversation, in time order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PrEvent {
    pub kind: PrEventKind,
    pub at: Time,
    pub author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
    /// A review's verdict.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<PrReview>,
    /// A commit's short id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
}

/// A comment left on a line of a pull request's files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PrLineComment {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    pub author: String,
    pub at: Time,
    pub body: String,
}

string_enum!(Mergeable { Yes = "yes", Conflicts = "conflicts", Checking = "checking" });

/// A pull request's page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PrPage {
    #[serde(flatten)]
    pub row: PrRow,
    pub repo: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
    pub created_at: Time,
    pub mergeable: Mergeable,
    pub check_runs: Vec<PrCheck>,
    pub files: Vec<PrFile>,
    pub events: Vec<PrEvent>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub line_comments: Vec<PrLineComment>,
    /// The signed-in account's own pull request: it cannot approve it or ask for changes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mine: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhNumberParams {
    #[serde(flatten)]
    pub place: GitPlace,
    pub number: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhPrReply {
    pub pr: PrPage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhPrFileParams {
    #[serde(flatten)]
    pub place: GitPlace,
    pub number: u64,
    pub path: String,
}

string_enum!(PrAction {
    Comment = "comment", Approve = "approve", RequestChanges = "request-changes", Merge = "merge", Ready = "ready"
});
string_enum!(MergeMethod { Squash = "squash", Merge = "merge", Rebase = "rebase" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhPrActParams {
    #[serde(flatten)]
    pub place: GitPlace,
    pub number: u64,
    pub action: PrAction,
    /// What is said: needed for a comment and for request-changes, optional for an approval.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// merge: default squash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<MergeMethod>,
}

// ---------------------------------------------------------------------------------------------
// Watching a pull request (PANELS-19, THREAD-48)

/// What a thread watching a pull request keeps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PrWatch {
    pub number: u64,
    /// Tells the agent when its checks fail, a review or comments arrive, or it conflicts.
    pub tell_agent: bool,
    /// Squash-merges it once every check passed, it has no conflicts and no change was asked for.
    pub merge_when_green: bool,
    pub since: Time,
    /// The last look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looked: Option<Time>,
    /// Its checks at the last look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks: Option<PrChecks>,
    /// Why the last look failed, in gh's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PrWatchParams {
    pub thread_id: Id,
    /// Stops watching.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// Default: the thread's own pull request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tell_agent: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub merge_when_green: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PrWatchReply {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watch: Option<PrWatch>,
}

// ---------------------------------------------------------------------------------------------
// Issues and the repository

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct IssueRow {
    pub number: u64,
    pub title: String,
    /// `open` or `closed`.
    pub open: bool,
    pub author: String,
    pub at: Time,
    pub url: String,
    pub comments: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labels: Vec<String>,
    /// Round 17: the labels with their colours (`labels` stays for older apps).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<GhLabel>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhIssuesReply {
    pub repo: String,
    pub issues: Vec<IssueRow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct IssuePage {
    #[serde(flatten)]
    pub row: IssueRow,
    pub repo: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
    pub created_at: Time,
    /// Its comments in order (kind `comment`).
    pub events: Vec<PrEvent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhIssueReply {
    pub issue: IssuePage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhCommentParams {
    #[serde(flatten)]
    pub place: GitPlace,
    pub number: u64,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RepoPage {
    /// `owner/name`.
    pub repo: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub private: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_branch: Option<String>,
    pub stars: u32,
    pub forks: u32,
    pub open_issues: u32,
    pub open_prs: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pushed_at: Option<Time>,
    /// Its README as Markdown, at most 64 KB.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub readme: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhRepoReply {
    pub repo: RepoPage,
}

// ---------------------------------------------------------------------------------------------
// Round 17 (github): pictures and a link's chip

/// A picture on GitHub's own hosts (an avatar, a README's or a comment's picture): the engine fetches it (those hosts
/// only, at most 3 MiB, kept on disk) and hands it over; the app never reaches the internet for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhImageParams {
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhImageReply {
    /// `image/png`, `image/jpeg`, `image/gif`, `image/webp` or `image/svg+xml`, read from the bytes.
    pub mime: String,
    /// The bytes, standard base64.
    pub data: String,
}

/// What a GitHub link names: a repository (`number` none) or its issue or pull request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhPeekRef {
    /// `owner/name`.
    pub repo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhPeekParams {
    /// At most 16.
    pub refs: Vec<GhPeekRef>,
}

string_enum!(GhPeekKind { Pr = "pr", Issue = "issue", Repo = "repo", None = "none" });

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhPeek {
    pub repo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<u64>,
    /// `none`: GitHub didn't show it to this account (or it isn't there).
    pub kind: GhPeekKind,
    /// An issue's `open` or `closed`; a pull request's `open`, `draft`, `merged` or `closed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<PrState>,
    /// The issue's or pull request's title, or the repository's description.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhPeekReply {
    pub items: Vec<GhPeek>,
}

// ---------------------------------------------------------------------------------------------
// Signing gh in on this computer from a device (PANELS-24, CONNECT-28)

string_enum!(GhSignInState {
    Starting = "starting", Waiting = "waiting", SignedIn = "signed-in", Failed = "failed", TimedOut = "timed-out",
    Cancelled = "cancelled"
});

string_enum!(GhSignInWhy {
    /// Round 15: GitHub was told no on its page.
    Denied = "denied",
    /// The code ran out before GitHub was told yes (GitHub's 15 minutes, or Lumen's).
    Expired = "expired",
    /// The computer could not reach GitHub.
    Network = "network"
});

string_enum!(GhVia {
    /// Round 15: Lumen's own sign-in, with Lumen's own GitHub app: its token is what Lumen's gh commands and pushes get.
    Lumen = "lumen",
    /// gh's own sign-in on the computer (`gh auth login` there), used where Lumen holds none.
    Gh = "gh"
});

/// GitHub's device sign-in running here: the code and the page to type it in, shown on the device that asked. Round
/// 15: the engine runs it with Lumen's own app and keeps the token in the computer's keystore; a device never sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhSignIn {
    pub id: Id,
    pub state: GhSignInState,
    /// The one-time code, `ABCD-1234`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// GitHub's own device page (`https://github.com/login/device`) and nothing else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Why it failed, in gh's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// Round 15: how it ended, when it ended other than signed in or cancelled and Lumen can tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<GhSignInWhy>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhStatus {
    pub gh: GhState,
    /// The account it is signed in as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
    /// A sign-in under way or just ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<GhSignIn>,
    /// Round 15: whose sign-in Lumen uses here, when it is signed in (an older engine says none: gh's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<GhVia>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GhMachineParams {
    /// Another computer of the set's (passed on there).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_id: Option<Id>,
}

/// `github`: the sign-in's state changed; to every member device and the local app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GithubEvent {
    pub machine_id: Id,
    pub status: GhStatus,
}

fn zero32(n: &u32) -> bool {
    *n == 0
}
