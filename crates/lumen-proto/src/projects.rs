//! A project's own parts (`docs/PROJECTS.md`, round 9, lane projects): a new project by cloning or by making a
//! folder, where new projects go on a computer, her scripts and the Run key, a worktree's setup and its own port,
//! and the Always Allowed list.

use serde::{Deserialize, Serialize};

use crate::*;

/// `project.clone`, `project.make`, `project.home`, `project.homeSet`, `project.jobs`, `project.jobStop`.
pub const FEATURE_PROJECT_NEW: &str = "project-new";
/// `project.scripts`, `project.suggested`, `project.run`; a worktree's setup and port.
pub const FEATURE_PROJECT_SCRIPTS: &str = "project-scripts";
/// `project.grants`, `project.grantRemove`.
pub const FEATURE_PROJECT_GRANTS: &str = "project-grants";

/// The most scripts a project keeps.
pub const SCRIPTS_MOST: usize = 20;
/// The most characters of a script's name.
pub const SCRIPT_NAME_CHARS: usize = 40;
/// The most characters of a script's command.
pub const SCRIPT_COMMAND_CHARS: usize = 4_000;
/// Lines of a clone's output kept (the last ones).
pub const PROJECT_JOB_LINES: usize = 200;
/// The first port a worktree is given, and the step to the next.
pub const WORKTREE_FIRST_PORT: u16 = 4100;
pub const WORKTREE_PORT_STEP: u16 = 10;
/// How long a worktree's setup may run before it is stopped, in minutes.
pub const SETUP_MINUTES: u64 = 20;

/// One of a project's scripts, as she set it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectScript {
    pub name: String,
    /// The whole command, run by her login shell in the thread's folder.
    pub command: String,
    /// It runs when a thread of the project gets a worktree, before the agent starts there. At most one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub setup: bool,
}

/// Where new projects go on a computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectsHome {
    /// The folder she chose at the computer itself; absent until she has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// What the computer's own app offers the first time.
    pub suggested: String,
}

string_enum!(ProjectJobKind {
    Clone = "clone",
    /// Round 26: a project moved to another computer of hers (`project.move`): `source` its folder here, `path` its
    /// folder there.
    Move = "move",
});
string_enum!(ProjectJobState { Working = "working", Done = "done", Failed = "failed", Stopped = "stopped" });

/// A clone on a computer: git's own output as it comes, and its end.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectJob {
    pub id: Id,
    pub kind: ProjectJobKind,
    /// The computer it runs on.
    pub machine_id: Id,
    /// What is cloned, as she gave it.
    pub source: String,
    /// The folder it goes into.
    pub path: String,
    pub state: ProjectJobState,
    pub started_at: Time,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Time>,
    /// What git printed, the last `PROJECT_JOB_LINES` lines; a progress line replaces itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub output: Vec<String>,
    /// Once it is done: the project it made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    /// Once it failed or was stopped: what happened, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
}

/// One "always in this project" answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectGrant {
    pub tool: RequestTool,
    /// The command, path, address or tool's name it allows.
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectHomeSetParams {
    pub folder: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectCloneParams {
    /// https://, ssh://, git@host:path or owner/name (GitHub). From the computer's own app also a folder there.
    pub source: String,
    /// The new folder's name; the repository's own when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The folder to clone into: only from the computer's own app. Where new projects go when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectMakeParams {
    pub name: String,
    /// Only from the computer's own app. Where new projects go when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectJobReply {
    pub job: ProjectJob,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectJobsReply {
    pub jobs: Vec<ProjectJob>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectScriptsParams {
    pub id: Id,
    pub scripts: Vec<ProjectScript>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectSuggestedReply {
    /// What the repository's `.lumen/worktree.json` suggests (its `setup` and `run`). Never run, never kept.
    pub scripts: Vec<ProjectScript>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectRunParams {
    pub thread_id: Id,
    pub name: String,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectGrantsReply {
    pub grants: Vec<ProjectGrant>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectGrantRemoveParams {
    pub id: Id,
    pub tool: RequestTool,
    pub key: String,
}

/// `project.job`: a clone is new or changed, as a whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectJobEvent {
    pub job: ProjectJob,
}
