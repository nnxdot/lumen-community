//! Health (`docs/HEALTH.md`, round 9 lane repair): Check Lumen and Repair, Repair by itself and its Done by itself
//! list, crash records, the diagnostics file she reads before she sends it anywhere, backups with Restore and Reset
//! Workspace, the `lumen` command on PATH, and restarting the engine from a device of hers.

use serde::{Deserialize, Serialize};

use crate::*;

/// The feature name an engine with these methods sends in `EngineInfo.features`.
pub const FEATURE_HEALTH: &str = "health";
/// Done by itself keeps this many entries at most, none older than [`HEALTH_DID_DAYS`].
pub const HEALTH_DID_MOST: usize = 200;
pub const HEALTH_DID_DAYS: i64 = 90;
/// Crash records kept at most.
pub const HEALTH_CRASHES_MOST: usize = 20;
/// Lines of the engine's log a diagnostics file carries at most, and characters a line.
pub const HEALTH_LOG_LINES: usize = 200;
pub const HEALTH_LOG_CHARS: usize = 300;

string_enum!(
    /// How a check came out: fine, worth a look, wrong; and after Repair, fixed or not.
    HealthLevel { Ok = "ok", Warn = "warn", Fail = "fail", Fixed = "fixed", Couldnt = "couldnt" }
);
string_enum!(
    /// A look only (Check Lumen), Repair (her press), or Repair by itself.
    HealthRunKind { Look = "look", Repair = "repair", ByItself = "byItself" }
);
string_enum!(
    DidOutcome { Done = "done", Couldnt = "couldnt" }
);
string_enum!(
    /// Why a backup was made: every day by itself, by her hand, before a Restore or a Reset, or a file she brought.
    BackupWhy { Auto = "auto", Hand = "hand", BeforeRestore = "beforeRestore", BeforeReset = "beforeReset", Kept = "kept" }
);

/// One check, as a person reads it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HealthCheck {
    /// `disk`, `folder`, `database`, `files`, `leftovers`, `logs`, `backups`, `crashes`, `agents`, `terminal`,
    /// `reach`, `engine`.
    pub id: String,
    pub title: String,
    pub level: HealthLevel,
    /// What was found (and, after Repair, what was done), in a sentence.
    pub words: String,
    /// What Repair would do about it, when it can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
    /// Where she can see to it herself: a part of Settings (`agents`, `devices`, `health`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub go: Option<String>,
}

/// A run of every check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HealthRun {
    pub kind: HealthRunKind,
    pub at: Time,
    pub checks: Vec<HealthCheck>,
}

/// Something Repair by itself did, or tried to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct DidEntry {
    pub id: Id,
    pub at: Time,
    /// The check it was about.
    pub check: String,
    pub outcome: DidOutcome,
    /// What it did, in a sentence: never a secret, a path outside Lumen's folder, or a thread's words.
    pub words: String,
}

/// The engine died of an error (a panic): a small record kept in its data folder. Never a thread's words or a path
/// outside the engine's own source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CrashRecord {
    pub id: Id,
    pub at: Time,
    /// The error's own words, scrubbed, at most 300 characters.
    pub words: String,
    /// Where in Lumen's code, as `src/run.rs:120`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    pub version: String,
}

/// What is in a backup, or in the workspace now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BackupCounts {
    pub projects: u32,
    pub threads: u32,
    pub messages: u32,
}

/// One backup: a file in the data folder's `backups`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    /// Its file name.
    pub id: String,
    pub at: Time,
    pub bytes: u64,
    pub why: BackupWhy,
    pub counts: BackupCounts,
    /// The engine's version that made it.
    pub version: String,
}

/// `backup.look`: what a Restore of this backup would replace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BackupLook {
    pub backup: BackupInfo,
    pub now: BackupCounts,
    /// The folder what is here now is kept in, beside the backups (`before-restore-2026-11-25-1402`).
    pub kept_as: String,
    /// Threads working now, which the restart stops.
    pub working: u32,
}

/// The `lumen` command in a terminal on this computer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CliState {
    /// A new terminal finds `lumen` (as the shell's own files read).
    pub on_path: bool,
    /// Lumen put it there (and can take it out).
    pub added: bool,
    /// Where the command is or would be, with the home folder as `~` (`~/.local/bin/lumen`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// The file Lumen writes its lines into, or wrote them into (`~/.zshrc`); absent where none is needed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The lines it adds there, as they would be written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<String>,
    /// Why it can't, or what to do by hand, in a sentence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// `health.get`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HealthState {
    /// Repair by itself (on unless she turned it off).
    pub self_repair: bool,
    /// When Repair by itself last looked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_look: Option<Time>,
    /// The last Check Lumen or Repair, whoever ran it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run: Option<HealthRun>,
    /// Done by itself, newest first.
    pub did: Vec<DidEntry>,
    /// Newest first.
    pub crashes: Vec<CrashRecord>,
    /// Newest first.
    pub backups: Vec<BackupInfo>,
    /// The computer's own app only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cli: Option<CliState>,
    /// Threads working now, which a restart stops.
    pub working: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HealthSetParams {
    pub self_repair: bool,
}

/// `health.report`: what she ticked in beyond what the file always holds.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HealthReportParams {
    /// The engine's last log lines (scrubbed all the same).
    #[serde(default)]
    pub log: bool,
    /// Paths outside Lumen's folders (her projects').
    #[serde(default)]
    pub paths: bool,
    /// Names of her computers and devices.
    #[serde(default)]
    pub names: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HealthReport {
    /// The whole file, as it will be saved.
    pub text: String,
    /// A name for the file (`lumen-diagnostics-2026-11-25.txt`).
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BackupResetParams {
    /// The app has asked twice.
    pub sure: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BackupSaveParams {
    pub id: String,
    /// A folder she chose.
    pub folder: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BackupSaveReply {
    /// The file written.
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BackupImportParams {
    /// A backup file she kept.
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CliPathParams {
    /// true puts `lumen` on PATH; false takes out what Lumen put there.
    pub on: bool,
}

/// `health.did`: Repair by itself did something.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HealthDidEvent {
    pub entries: Vec<DidEntry>,
}
