//! Spend and budgets (round 9, lane spend; `docs/PROTOCOL-2.md`, "Spend and budgets"): what every agent's replies
//! used, added up by the engine so every device sees the same figures, and the monthly budgets that stop new turns.

use serde::{Deserialize, Serialize};

use crate::*;

/// The `features` name of an engine that keeps the ledger and answers `spend.*`.
pub const FEATURE_SPEND: &str = "spend";
/// Of a budget, the share at which it warns.
pub const SPEND_WARN_AT: f64 = 0.8;
/// The most dollars a budget may be.
pub const SPEND_BUDGET_MOST: f64 = 1_000_000.0;
/// The most tokens a budget may be (r11-more): a thousand billion.
pub const SPEND_BUDGET_MOST_TOKENS: u64 = 1_000_000_000_000;
/// The costliest threads a report lists.
pub const SPEND_THREADS: usize = 10;

/// What a set of replies used. `usd` counts only replies whose agent said what they cost (`priced` of them); the
/// tokens count every reply that said them. Tokens a field never reported are 0.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendSum {
    pub usd: f64,
    /// Replies counted (each reported tokens, money or both).
    pub replies: u32,
    /// Of them, those that reported money.
    pub priced: u32,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

/// One row of a breakdown: a project (`key` its id, `""` for threads with no project), an agent (its id), a model
/// (as the agent named it, `""` when it named none) or a thread (its id).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendRow {
    pub key: String,
    #[serde(flatten)]
    pub sum: SpendSum,
}

/// One day of this month on the computer's calendar.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendDay {
    /// The day's local midnight.
    pub day: Time,
    #[serde(flatten)]
    pub sum: SpendSum,
}

string_enum!(
    /// Where a budget stands: under 80%, from 80%, at or past it.
    BudgetLevel { Ok = "ok", Warn = "warn", Over = "over" }
);

string_enum!(
    /// What a budget counts (r11-more): dollars, as every budget did before, or tokens (input, output and the cache's,
    /// as the agents said them), for a plan that is not paid by the dollar. Absent on the wire: dollars.
    BudgetUnit { Usd = "usd", Tokens = "tokens" }
);

/// A monthly budget: for all agents (no `projectId`) or one project's. In dollars (`usd`, `spent`), or, with `unit`
/// `tokens`, in tokens (`tokens`, `spentTokens`; `usd` is then 0 and `spent` the dollars spent all the same).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Budget {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    pub usd: f64,
    /// Spent this month on what it covers.
    pub spent: f64,
    pub level: BudgetLevel,
    /// Absent: dollars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<BudgetUnit>,
    /// A budget in tokens: its limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
    /// A budget in tokens: the tokens spent this month on what it covers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spent_tokens: Option<u64>,
}

/// The month so far at this rate: a forecast, never a figure spent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendForecast {
    /// What the whole month comes to at `perDay`.
    pub usd: f64,
    /// This month's dollars over the days gone so far.
    pub per_day: f64,
}

/// `spend.get`: this month on the computer's calendar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendReport {
    /// The month's first midnight and the next month's.
    pub start: Time,
    pub end: Time,
    pub now: Time,
    pub month: SpendSum,
    pub today: SpendSum,
    /// Every day from the first to today, oldest first (a day with nothing is there with zeros).
    pub days: Vec<SpendDay>,
    /// Each costliest first (by dollars, then tokens).
    pub projects: Vec<SpendRow>,
    pub agents: Vec<SpendRow>,
    pub models: Vec<SpendRow>,
    /// The month's costliest threads, at most [`SPEND_THREADS`].
    pub threads: Vec<SpendRow>,
    /// Left out before a full day has gone, or with nothing priced.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forecast: Option<SpendForecast>,
    /// All agents' first, then the projects' by name of id.
    pub budgets: Vec<Budget>,
    /// r12-settings: the last 24 hours, 30 days and 90 days back from `now` (not the calendar's). Left out by an engine
    /// before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recent: Option<SpendRecent>,
    /// r12-settings: the last [`SPEND_TREND_DAYS`] days, by project and by agent, for their graphs. Left out by an
    /// engine before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trend: Option<SpendTrend>,
    /// r13-bots: the last [`SPEND_DAILY_DAYS`] days on the computer's calendar by agent, and the replies of each day,
    /// for This month's one chart (30 or 90 days). Left out by an engine before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily: Option<SpendDaily>,
    /// r24-usage: the last 24 hours by the hour and by agent kind, for Spending's 24 hours. Left out by an engine before
    /// it (the app then offers only 30 and 90 days).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hourly: Option<SpendHourly>,
    /// r29-spending (Sam's 132): what the agents used outside Lumen, from their own histories on this computer
    /// (`spend_outside.rs`). Left out by an engine before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside: Option<SpendOutside>,
}

/// r24-usage: how many hours a report's `hourly` covers.
pub const SPEND_HOURLY_HOURS: usize = 24;

/// r24-usage: the last [`SPEND_HOURLY_HOURS`] hours, counted back from `now` (exactly what `recent.day` counts): hour
/// `i` holds the replies counted in `[start + i h, start + (i + 1) h)`, where `start` is the hour that `now - 24 h` falls
/// in (on the hour, UTC), and the first hour only those after `now - 24 h`. By agent kind (`claude`, `codex`: every
/// instance of one agent together, [`base_of`]), every kind (there are few), the costliest first; `totals` holds each
/// kind's whole 24 hours with its replies, in the same order, and `replies` each hour's.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendHourly {
    pub start: Time,
    pub hours: u32,
    pub agents: Vec<SpendSeries>,
    pub totals: Vec<SpendRow>,
    pub replies: Vec<u32>,
}

/// r13-bots: how many days a report's `daily` covers (today and the days before it).
pub const SPEND_DAILY_DAYS: usize = 90;

/// r13-bots: the last days by agent (the biggest [`SPEND_TREND_ROWS`] over those days, the rest as `"*"`), and every
/// day's replies, oldest first. r24-usage: by agent kind (every instance of an agent together, [`base_of`]) and every
/// kind, none as `"*"` (an app before it still reads it as it did).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendDaily {
    /// The first day's local midnight.
    pub start: Time,
    pub days: u32,
    pub agents: Vec<SpendSeries>,
    pub replies: Vec<u32>,
}

/// r12-settings: how many days a report's trend covers (today and the days before it).
pub const SPEND_TREND_DAYS: usize = 30;
/// r12-settings: the most rows each of a trend's breakdowns has; the rest are one row, `key` `"*"`.
pub const SPEND_TREND_ROWS: usize = 6;

/// r12-settings: what was used in the last 24 hours, 30 days and 90 days, counted back from now.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendRecent {
    pub day: SpendSum,
    pub days30: SpendSum,
    pub days90: SpendSum,
}

/// r12-settings: one row of a trend: a project's or an agent's dollars and tokens on each day, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendSeries {
    /// As in [`SpendRow`]; `"*"` for the rest together.
    pub key: String,
    pub usd: Vec<f64>,
    pub tokens: Vec<u64>,
}

/// r12-settings: the last days on the computer's calendar, by project and by agent: the biggest
/// [`SPEND_TREND_ROWS`] of each by dollars then tokens over those days, the rest as one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendTrend {
    /// The first day's local midnight; each series has one value a day from it to today.
    pub start: Time,
    pub days: u32,
    pub projects: Vec<SpendSeries>,
    pub agents: Vec<SpendSeries>,
}

/// About what the next reply in a thread costs, from recent replies like it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendEstimate {
    pub usd: f64,
    /// How many replies it was worked out from.
    pub samples: u32,
    /// `thread`: this thread's own last replies on its model; `project`: recent replies on the model in its project.
    pub from: SpendFrom,
}

string_enum!(SpendFrom { Thread = "thread", Project = "project" });

/// `spend.thread`: one thread's spend.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadSpend {
    pub thread_id: Id,
    /// Its whole life, today and this month on the computer's calendar.
    pub all: SpendSum,
    pub today: SpendSum,
    pub month: SpendSum,
    /// By model, costliest first.
    pub models: Vec<SpendRow>,
    /// When its first counted reply was written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<Time>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate: Option<SpendEstimate>,
    /// The agent's own session the thread continues, to copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Why a new turn in this thread would not start now, in the words a send would be refused with (a spent
    /// budget); absent while turns may start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendBudgetParams {
    /// Absent: the budget for all agents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    /// Dollars a month; 0 removes it. Not read for a budget in tokens.
    #[serde(default)]
    pub usd: f64,
    /// `tokens`: a budget in tokens (`tokens` a month; 0 removes it). Absent: dollars. A budget set in one unit
    /// takes the place of the other's for what it covers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<BudgetUnit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendBudgetsReply {
    pub budgets: Vec<Budget>,
}

/// A budget passed 80% or reached its limit this month (said once a month for each).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendCrossed {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    pub level: BudgetLevel,
    pub spent: f64,
    pub usd: f64,
    /// As [`Budget`]'s: a budget in tokens says its limit and what is spent of it in tokens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<BudgetUnit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spent_tokens: Option<u64>,
}

/// `spend`: what was spent changed (a reply was counted, a budget set). A device showing a figure asks again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SpendEvent {
    /// The thread whose reply was counted; absent when a budget changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crossed: Option<SpendCrossed>,
}
