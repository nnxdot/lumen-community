//! Schedules (`docs/SCHEDULES.md`): an agent started for the person at set times, each run an ordinary thread.

use serde::{Deserialize, Serialize};

use crate::*;

/// The feature name an engine with schedules sends in `EngineInfo.features`.
pub const FEATURE_SCHEDULES: &str = "schedules";

/// The most schedules a computer keeps.
pub const SCHEDULES_MOST: usize = 100;
/// The most characters a schedule's name has.
pub const SCHEDULE_NAME_CHARS: usize = 80;
/// The most characters a schedule's prompt has.
pub const SCHEDULE_TEXT_CHARS: usize = 20_000;
/// Runs a day at most: the highest `dayMost`, and its default.
pub const SCHEDULE_DAY_MOST: u32 = 96;
pub const SCHEDULE_DAY_DEFAULT: u32 = 24;
/// The longest catch-up window, in minutes, and its default.
pub const SCHEDULE_CATCH_UP_MOST: u32 = 1_440;
pub const SCHEDULE_CATCH_UP_DEFAULT: u32 = 60;
/// Failed runs in a row that switch a schedule off.
pub const SCHEDULE_FAILURES_OFF: u32 = 3;
/// Runs kept for each schedule.
pub const SCHEDULE_RUNS_KEPT: usize = 100;
/// The longest gap of an `hours` schedule.
pub const SCHEDULE_HOURS_MOST: u32 = 168;

string_enum!(
    /// A new thread for each run, or one kept thread.
    ScheduleThread { New = "new", Keep = "keep" }
);
string_enum!(
    /// What a run does when the last one still works.
    ScheduleOverlap { Skip = "skip", Queue = "queue" }
);
string_enum!(
    /// Why a schedule is off.
    ScheduleOffWhy { Person = "person", Failures = "failures", Done = "done" }
);
string_enum!(
    /// Who made a schedule. Only `person` from a client (SCHEDULES.md, "Later").
    /// Who made a schedule: the person, a bot (its `create_schedule`) or a thread's agent (CHANNELS.md, PANELS-47).
    /// Only `person` from a client.
    ScheduleBy { Person = "person", Bot = "bot", Agent = "agent" }
);
string_enum!(
    /// Why a schedule is worth a look.
    ScheduleLook { Failed = "failed", Paused = "paused", Missed = "missed" }
);
string_enum!(
    ScheduleRunState {
        Working = "working",
        Done = "done",
        Failed = "failed",
        Stopped = "stopped",
        Skipped = "skipped",
        Missed = "missed",
    }
);
string_enum!(
    ScheduleRunWhy { Overlap = "overlap", DayCap = "dayCap", CantStart = "cantStart", Restarted = "restarted", Now = "now" }
);

/// When a schedule runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ScheduleWhen {
    /// One run at `at`.
    Once { at: Time },
    /// `time` ("HH:MM") on the chosen days, 0 Sunday to 6; none: every day.
    Daily {
        time: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        days: Vec<u8>,
    },
    /// Every `every` hours of real time from `from`.
    Hours { every: u32, from: Time },
    /// Five cron fields.
    Cron { line: String },
    /// CHANNELS.md: no time; its webhook starts each run (PANELS-46).
    Hook,
    /// CHANNELS.md: its webhook starts a run when the call says CI failed, once a commit (PANELS-45).
    Ci,
    /// A kind this version does not know.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ScheduleRun {
    pub id: Id,
    pub schedule_id: Id,
    pub due_at: Time,
    pub at: Time,
    pub state: ScheduleRunState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<ScheduleRunWhy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Time>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: Id,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    pub agent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    pub access: Access,
    pub worktree: bool,
    pub text: String,
    pub when: ScheduleWhen,
    pub thread: ScheduleThread,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_thread_id: Option<Id>,
    pub overlap: ScheduleOverlap,
    pub catch_up: u32,
    pub day_most: u32,
    pub on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off_why: Option<ScheduleOffWhy>,
    pub by: ScheduleBy,
    pub created_at: Time,
    pub updated_at: Time,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_at: Option<Time>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waiting: bool,
    pub failures: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<ScheduleRun>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<ScheduleLook>,
    /// CHANNELS.md: each run is a job of this bot (BOTS-16), not a thread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_id: Option<Id>,
    /// CHANNELS.md: who made it, when not the person: the bot's or the thread's id, and its name then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_name: Option<String>,
    /// CHANNELS.md: `hook` and `ci`: the webhook that starts it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook_id: Option<Id>,
}

/// `schedule.create`'s params, and every field `schedule.update` may change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ScheduleParams {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    pub agent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    pub access: Access,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<bool>,
    pub text: String,
    pub when: ScheduleWhen,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<ScheduleThread>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlap: Option<ScheduleOverlap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catch_up: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day_most: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<ScheduleBy>,
    /// CHANNELS.md: a bot's job each run (its agent is the bot's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_id: Option<Id>,
}

impl ScheduleParams {
    /// A schedule with the defaults: a new thread each run, skip on overlap, at Accept edits (the engine's own default
    /// level; never Full access unasked).
    pub fn new(
        name: impl Into<String>,
        agent_id: impl Into<String>,
        text: impl Into<String>,
        when: ScheduleWhen,
    ) -> Self {
        ScheduleParams {
            name: name.into(),
            project_id: None,
            agent_id: agent_id.into(),
            model: None,
            effort: None,
            access: Access::AcceptEdits,
            worktree: None,
            text: text.into(),
            when,
            thread: None,
            overlap: None,
            catch_up: None,
            day_most: None,
            on: None,
            by: None,
            bot_id: None,
        }
    }
}

/// `schedule.update`: the id and any field to change; `seen` clears `look`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ScheduleUpdateParams {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// An empty string: no project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// An empty string: the agent's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<Access>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<ScheduleWhen>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<ScheduleThread>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlap: Option<ScheduleOverlap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catch_up: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day_most: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<bool>,
    /// CHANNELS.md: a bot's id, or `""`: a thread each run again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_id: Option<Id>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ScheduleReply {
    pub schedule: Schedule,
    /// CHANNELS.md: a `hook` or `ci` schedule just made: its webhook's address with its secret, shown once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ScheduleListReply {
    pub schedules: Vec<Schedule>,
    pub paused: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SchedulePauseParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    pub paused: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ScheduleRunReply {
    pub run: ScheduleRun,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ScheduleRunsParams {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ScheduleRunsReply {
    pub runs: Vec<ScheduleRun>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ScheduleNextParams {
    pub when: ScheduleWhen,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ScheduleNextReply {
    pub next: Vec<Time>,
}

/// `schedule`: made or changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ScheduleEvent {
    pub schedule: Schedule,
}

/// `schedules.paused`: Pause all turned on or off.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SchedulesPausedEvent {
    pub paused: bool,
}
