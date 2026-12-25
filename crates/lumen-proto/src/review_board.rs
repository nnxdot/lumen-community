//! Round 28 (lane review, Sam's 111): the Review page built on her repositories. `review.board`: the repositories
//! her projects push to on GitHub with their default branch's health, their open pull requests (each with why it is
//! hers: she made it, she was asked to review it, an agent of hers made it), the issues given to her, and their
//! security alerts (Dependabot, code scanning, secret scanning), each linked to the thread working on it where there
//! is one. `review.link`: a thread started from an issue or an alert, kept so the row says who is on it.
//!
//! Read through `gh` with the sign-in Lumen uses (docs/GITHUB.md); kept two minutes, and at most once in twenty
//! seconds when asked again with `fresh`. An alert list the sign-in may not read is named in `gaps`, not an error.
//!
//! Round 29 (lane review, Sam's 133): the last board read is kept in the engine's store (it survives a restart) and
//! given at once, with `at` saying when it was read; where it is older than two minutes (or `fresh` asked for it),
//! `reading` says GitHub is being read again behind it, and the `review.board` event brings the new board, or why it
//! could not be read, to every one of her devices. Only the very first read of all waits for GitHub.

use serde::{Deserialize, Serialize};

use crate::*;

/// The `features` name of an engine with `review.board` and `review.link`.
pub const FEATURE_REVIEW_BOARD: &str = "review-board";

string_enum!(
    /// A repository's default branch as its last checks left it (`unknown`: no checks, or not read).
    BoardHealth { Passing = "passing", Failing = "failing", Pending = "pending" }
);

string_enum!(
    /// Why an open pull request is on her board.
    BoardWhy { Mine = "mine", Asked = "asked", Agent = "agent", Other = "other" }
);

string_enum!(
    /// Which of GitHub's security lists an alert is from.
    SecurityKind { Dependabot = "dependabot", Code = "code", Secret = "secret" }
);

string_enum!(
    /// How bad GitHub says an alert is (`none` where it gives no level, as for a found secret).
    AlertLevel { Critical = "critical", High = "high", Medium = "medium", Low = "low", None = "none" }
);

string_enum!(
    /// Why a list could not be read: the sign-in lacks the permission (`scope`), it is off for the repository
    /// (`off`), or GitHub said something else (`failed`).
    GapWhy { Scope = "scope", Off = "off", Failed = "failed" }
);

/// `review.board`. `fresh`: read GitHub again now rather than what was read in the last two minutes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewBoardParams {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fresh: bool,
    /// Read only this continuation, leaving the shared overview and its refresh schedule alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<BoardPage>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BoardPage {
    pub repo: String,
    pub prs: bool,
    pub after: String,
}

/// One repository she follows (one of her projects').
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BoardRepo {
    /// `owner/name`.
    pub repo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    pub health: BoardHealth,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// What gh said where the repository could not be read at all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// An open pull request on her board: its row as `gh.prs` gives it, why it is hers, and its failing checks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BoardPr {
    pub repo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    pub why: BoardWhy,
    #[serde(flatten)]
    pub row: PrRow,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failing: Vec<PrCheck>,
}

/// An open issue given to her, and the thread working on it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BoardIssue {
    pub repo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    #[serde(flatten)]
    pub row: IssueRow,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
}

/// An open security alert.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BoardAlert {
    pub repo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    pub kind: SecurityKind,
    pub number: u64,
    pub title: String,
    pub level: AlertLevel,
    /// The package (Dependabot), and the version range that has the fault.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<String>,
    /// The first version without it, where GitHub knows one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed_in: Option<String>,
    /// The file it is in (a manifest, a source file).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub url: String,
    pub at: Time,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
}

/// A list of a repository's that could not be read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BoardGap {
    pub repo: String,
    pub kind: SecurityKind,
    pub why: GapWhy,
}

/// `review.board`'s reply.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewBoard {
    /// When GitHub was read.
    pub at: Time,
    /// The account it was read as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
    pub repos: Vec<BoardRepo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next: Vec<BoardPage>,
    pub prs: Vec<BoardPr>,
    pub issues: Vec<BoardIssue>,
    pub alerts: Vec<BoardAlert>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gaps: Vec<BoardGap>,
    /// Round 29: GitHub is being read again behind this board; the `review.board` event brings what it reads.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reading: bool,
}

/// Round 29: `review.board`, a read of GitHub behind a kept board has ended: the new board, or why it could not be
/// read (`unavailable`: signed out or gh missing, and the kept board is let go; anything else keeps it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewBoardEvent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board: Option<ReviewBoard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorBody>,
}

string_enum!(
    /// What a `review.link` names.
    BoardLinkKind { Issue = "issue", Alert = "alert" }
);

/// `review.link`: the thread started for an issue or an alert (`threadId` absent: the link is taken away). An
/// alert's `number` is its number in its kind's list, with `alert` naming which (`dependabot` when absent).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewLinkParams {
    pub repo: String,
    pub kind: BoardLinkKind,
    pub number: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert: Option<SecurityKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
}
