//! Round 26, lane projects (`docs/PROJECTS.md`, "A thread becomes a project" and "Moving a project to another
//! computer"): a thread with no project made a project of its folder, and a project carried whole to another computer
//! of hers, its git and all, over the link the two computers already have.

use serde::{Deserialize, Serialize};

use crate::*;

/// `project.fromThread`, `project.movePlan`, `project.move`, `project.receive`, `Project.moved`.
pub const FEATURE_PROJECT_MOVE: &str = "project-move";

/// The most a move carries: the pack (git's bundle, the changed and untracked files, the threads), in bytes.
pub const MOVE_MOST_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// The most files a move carries outside git's bundle (a folder that is no repository, or the changed and untracked
/// files of one).
pub const MOVE_MOST_FILES: u32 = 200_000;
/// The bytes of one piece of a move, before base64: the link's frames stay small, through the relay too.
pub const MOVE_PIECE: usize = 256 * 1024;

/// `project.fromThread`: a thread with no project, and the name of the project its folder becomes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectFromThreadParams {
    pub thread_id: Id,
    /// The project's name, and its folder's in the folder for new projects.
    pub name: String,
}

/// `project.movePlan` and `project.move`: a project, and the computer it goes to (`machineId` of hers).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectMoveParams {
    pub id: Id,
    /// The computer it goes to. `project.movePlan` without it says what would move, to any of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Id>,
}

/// A repository's state, as a move reads it on the computer the project is on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MoveGit {
    /// The branch checked out; absent when HEAD is detached or there is no commit yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// HEAD's commit; absent when there is none yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// Files changed against HEAD (staged or not, deleted too).
    pub changed: u32,
    /// Files git does not track and does not ignore.
    pub untracked: u32,
    /// Stashed changes.
    pub stashes: u32,
    /// Local branches.
    pub branches: u32,
    /// Local branches with no upstream (not pushed anywhere): they exist on this computer only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unpushed: Vec<String>,
}

/// `project.movePlan`'s reply: what a move would carry, what it would not, and what stops it now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectMovePlan {
    /// The bytes the move would carry, about.
    pub size: u64,
    /// The files it would carry outside git's bundle.
    pub files: u32,
    /// The folder's git, when it is a repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git: Option<MoveGit>,
    /// The project's threads, carried as history.
    pub threads: u32,
    /// What stays behind, each in a sentence (files git ignores, her agents' own sessions, …).
    pub stays: Vec<String>,
    /// Why it can't move now, each in a sentence (a thread working, too large, …). Empty when it can.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked: Vec<String>,
}

/// What the computer a project goes to checks once it has unpacked it: the same refs, the same HEAD, the same files
/// changed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MoveCheck {
    /// Every ref and its commit (`refs/heads/main`, …), sorted; `refs/stash` left out (its stashes are below).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<(String, String)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// The branch HEAD names; absent when detached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Each stash's commit, newest first, and its message.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stashes: Vec<(String, String)>,
    /// The paths git reports changed or untracked, sorted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<String>,
    /// For a folder that is no repository: how many files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<u32>,
}

string_enum!(MoveStep { Begin = "begin", Part = "part", End = "end", Abort = "abort" });

/// `project.receive`: one computer of hers sends another a project, in steps, over their link (never from an app).
/// `begin` names it and says the pack's size and SHA-256; the reply's `have` is what is held already of the same
/// pack, so a move cut off goes on from there. Each `part` is the bytes at `offset`. `end` unpacks, checks and adds
/// it; `abort` drops what was held.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectReceiveParams {
    /// The same for every try of one project to one computer.
    pub move_id: Id,
    pub step: MoveStep,
    /// `begin`: the project's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// `begin`: the pack's bytes and its SHA-256 (hex).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// `begin`: what to check once it is unpacked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<MoveCheck>,
    /// `part`: where its bytes go, and the bytes (base64, at most `MOVE_PIECE` of them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectReceiveReply {
    /// The pack's bytes held so far.
    pub have: u64,
    /// `end`: the project made there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<Project>,
}

/// `Project.moved`: the project was moved to another computer of hers. Its folder here is kept as it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectMoved {
    pub machine_id: Id,
    /// The computer's name then.
    pub machine_name: String,
    /// The project there.
    pub project_id: Id,
    /// Its folder there.
    pub path: String,
    pub at: Time,
}
