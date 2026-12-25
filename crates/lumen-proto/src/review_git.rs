//! Rejecting a change and staging it from the review (PROTOCOL.md, "Review: revert and stage"): one changed file or
//! one hunk of it put back as HEAD has it, a checkpoint taken first so it can be undone; a file or a hunk staged or
//! taken out of the index; and what each file has staged.

use serde::{Deserialize, Serialize};

use crate::*;

/// The feature name an engine with `review.revert` sends in `EngineInfo.features`.
pub const FEATURE_REVIEW_REVERT: &str = "review-revert";
/// The feature name an engine with `review.stage`, `ReviewFile.staged` and `git.commit` with `staged` sends.
pub const FEATURE_REVIEW_STAGE: &str = "review-stage";

string_enum!(
    /// What a changed file has in the index: all of its change, or some of it.
    Staged { All = "all", Part = "part" }
);

/// A hunk of a `review.lines` page and what of it is staged: `at` is the hunk line's place in the page's `lines`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct StagedHunk {
    pub at: u32,
    pub staged: Staged,
}

/// One hunk of a file's diff as `review.lines` gave it: its place among the file's hunks (0 the first) and its
/// header line's text, so a file that changed since is refused rather than the wrong lines touched.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewHunk {
    pub index: u32,
    pub header: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewRevertParams {
    pub thread_id: Id,
    pub path: String,
    /// Absent: the whole file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hunk: Option<ReviewHunk>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewRevertReply {
    /// The restore that undoes it (`thread.restore.undo`): its checkpoint is the files as they were just before.
    pub restore: Restore,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewStageParams {
    pub thread_id: Id,
    pub path: String,
    /// Absent: the whole file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hunk: Option<ReviewHunk>,
    /// Takes it out of the index instead.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unstage: bool,
}
