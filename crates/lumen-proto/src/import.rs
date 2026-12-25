//! r14-import (`docs/IMPORT.md`): threads brought in from old Lumen, T3 Code and the agents' own histories on this
//! computer. Every source is read only; what is written is Lumen Next's own threads, each keyed by its source and its
//! id there, so importing again never makes a second copy and adds only what is new.

use serde::{Deserialize, Serialize};

use crate::*;

/// The `features` name of an engine that imports threads (`import.*`, `ThreadShell.imported`).
pub const FEATURE_IMPORT: &str = "import";
/// The newest threads a source shows before anything is imported.
pub const IMPORT_PREVIEW: usize = 5;

string_enum!(
    /// Where an imported thread came from: old Lumen (1.x, its engine's own folder), T3 Code, or an agent's own
    /// history (Claude Code, Codex, OpenCode, Pi).
    ImportApp { Lumen = "lumen", T3code = "t3code", Claude = "claude", Codex = "codex", Opencode = "opencode", Pi = "pi" }
);

impl ImportApp {
    /// Every source, in the order the Import page lists them.
    pub const ALL: [ImportApp; 6] =
        [ImportApp::Lumen, ImportApp::T3code, ImportApp::Claude, ImportApp::Codex, ImportApp::Opencode, ImportApp::Pi];
}

/// `ThreadShell.imported`: the thread came from another app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ImportedFrom {
    pub app: ImportApp,
    /// When it was imported (first).
    pub at: Time,
    /// Its agent's own session is kept: the next message carries it on there. Absent: the next message starts a new
    /// session told of the conversation so far.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resumable: bool,
    /// The folder it ran in, where that is not its project's (a folder no longer on this computer, a worktree).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
}

/// One of the newest threads a source holds, shown before anything is imported.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ImportPeek {
    pub title: String,
    pub at: Time,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// Messages in it, hers and the agent's.
    pub messages: u32,
}

string_enum!(
    /// Why a source cannot be read: its files are there but none reads (`unreadable`), or they are of a version this
    /// engine does not know (`newer`).
    ImportProblem { Unreadable = "unreadable", Newer = "newer" }
);

/// A source found on this computer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ImportSource {
    pub app: ImportApp,
    /// What it reads, as a path on this computer (`~/.claude/projects`).
    pub place: String,
    /// Threads it holds.
    pub threads: u32,
    /// Of them, already in Lumen.
    pub imported: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub newest: Option<Time>,
    /// The newest few, newest first (at most [`IMPORT_PREVIEW`]).
    #[serde(default)]
    pub peek: Vec<ImportPeek>,
    /// Its agent's sessions can be carried on (Claude Code's, Codex's, OpenCode's).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub continues: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<ImportProblem>,
    /// Round 23 settings (polish 21): when a thread of it last came into Lumen, new or brought up to date; absent:
    /// never.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_at: Option<Time>,
}

/// One folder a source's threads ran in, and the project they go to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ImportPlace {
    pub folder: String,
    pub threads: u32,
    /// The project it goes to now; absent: a new project is made for it (`name`), or, `gone`, none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    /// The project's name: the one it has, or the new one's.
    pub name: String,
    /// The folder is not on this computer any more: its threads go to No project, the folder kept in their info.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
}

/// `import.plan`: where a source's threads would go, before anything is written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ImportPlan {
    pub app: ImportApp,
    /// Most threads first.
    pub places: Vec<ImportPlace>,
    /// Threads with no folder: they go to No project.
    pub no_project: u32,
    pub threads: u32,
    /// Of them, already in Lumen (only what is new in them is added).
    pub already: u32,
}

string_enum!(ImportState { Reading = "reading", Writing = "writing", Done = "done", Stopped = "stopped", Failed = "failed" });

string_enum!(
    /// Why a thread was not imported: it could not be read, it held nothing, it was carried on in Lumen since it was
    /// imported (so its history here is newer than the source's), it was deleted here, or it is a side chat of
    /// another thread.
    ImportSkipWhy {
        Unreadable = "unreadable", Empty = "empty", CarriedOn = "carried-on", Deleted = "deleted", Side = "side"
    }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ImportSkip {
    pub why: ImportSkipWhy,
    pub count: u32,
}

/// An import, while it runs and once it ended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ImportJob {
    pub id: Id,
    pub app: ImportApp,
    pub state: ImportState,
    pub started_at: Time,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Time>,
    /// Threads to look at, and looked at so far.
    pub total: u32,
    pub done: u32,
    /// New threads, and threads that had something new.
    pub added: u32,
    pub updated: u32,
    /// Projects it made.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub projects: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<ImportSkip>,
    /// state failed: what went wrong, as a fact (an error's words).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ImportSourcesReply {
    pub sources: Vec<ImportSource>,
    /// The import running now, or the last one since the engine started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<ImportJob>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ImportAppParams {
    pub app: ImportApp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ImportJobReply {
    pub job: ImportJob,
}

/// `import`: an import's progress (at most about four a second) and its end.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ImportEvent {
    pub job: ImportJob,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_imported_mark_is_small() {
        let m = ImportedFrom { app: ImportApp::Claude, at: 5, resumable: true, folder: None };
        assert_eq!(serde_json::to_value(&m).unwrap(), serde_json::json!({"app": "claude", "at": 5, "resumable": true}));
        let m: ImportedFrom = serde_json::from_value(serde_json::json!({"app": "gemini", "at": 1})).unwrap();
        assert_eq!(m.app, ImportApp::Unknown);
        assert!(!m.resumable);
    }
}
