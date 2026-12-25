//! Live cards (round 23, lane livecards; `docs/LIVE.md`): what a phone shows outside the app while agents work on her
//! computers. A computer keeps one small set of its working threads (the thread, its project, its agent, the step it is
//! on, its plan's progress) and sends it whole: as the `live` event to its own connections, and, to a phone that is not
//! connected and asked for it, as a sealed `live` push (`PushMessage::Live`). Sent whole, so a later set always heals
//! one that was lost or held back; the elapsed time ticks on the phone from `startedAt`, never by a message.

use serde::{Deserialize, Serialize};

use crate::*;

/// The feature name an engine that keeps live cards sends in `EngineInfo.features`.
pub const FEATURE_LIVE_CARDS: &str = "live-cards";
/// A finished thread stays in the set this long (milliseconds), so the phone shows "Done" for about a minute.
pub const LIVE_DONE_MS: i64 = 60_000;
/// Reaffirm quiet, still active cards. Android expires a card after three missed renewals.
pub const LIVE_RENEW_MS: i64 = 5 * 60_000;
/// The most threads a set carries: the ones that need her first, then the newest.
pub const LIVE_MOST: usize = 6;

string_enum!(
    /// Where a thread on a live card stands.
    LiveState {
        /// Its agent works.
        Working = "working",
        /// It waits on her: a request or a question.
        Asks = "asks",
        /// Its turn ended in the last minute.
        Done = "done"
    }
);

/// The step an agent is on, as facts the phone words (`Reading`, `Editing ThreadStore.kt`, `Running npm test`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct LiveStep {
    pub kind: StepKind,
    /// What it acts on, short: a file's name, a command's first line, a tool's or a helper's title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
}

/// One thread on a live card.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct LiveThread {
    pub thread_id: Id,
    pub title: String,
    pub agent_id: String,
    /// The agent's name as this computer's list says it.
    pub agent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    /// The project's name, for its initial where no icon is shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// The project's colour, as the project keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// ICONS.md: the version of the project's icon, when it has one (its bytes by `project.icon`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_v: Option<String>,
    pub state: LiveState,
    /// When the turn began.
    pub started_at: Time,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<LiveStep>,
    /// The agent's plan, when it keeps one: rows done, and rows in all. Both 0 without a plan.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub plan_done: u32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub plan_of: u32,
    /// asks: a request's kind (absent for a question).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<RequestTool>,
    /// asks: the request's id (the card's own notice is the alert's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_id: Option<Id>,
    /// done: when the turn ended, and the files it changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Time>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<u32>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// One computer's live threads, whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct LiveSet {
    pub machine_id: Id,
    pub machine: String,
    /// When the computer made this set (its clock): a phone keeps the newest of each computer's.
    pub at: Time,
    pub threads: Vec<LiveThread>,
}

/// `live`: to a member's connections, when the set changes (at most one every few seconds for a step alone).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct LiveEvent {
    pub live: LiveSet,
}
