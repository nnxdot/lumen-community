//! Installing, updating and signing in an agent from inside the app (`docs/AGENTSETUP.md`): each agent's own
//! installer, updater and sign-in, run by the engine on its own computer as a job of steps whose output the person
//! reads, from the computer itself or from a phone.

use serde::{Deserialize, Serialize};

use crate::*;

/// The feature name an engine with these jobs sends in `EngineInfo.features`.
pub const FEATURE_AGENT_SETUP: &str = "agent-setup";
/// Lines of output kept for each step (the last ones).
pub const AGENT_JOB_LINES: usize = 200;
/// The most characters a line of output keeps.
pub const AGENT_JOB_LINE_CHARS: usize = 400;
/// Jobs running at once on one computer, of every agent together.
pub const AGENT_JOBS_MOST: usize = 3;
/// How long an install or an update may take before it is stopped, in minutes.
pub const AGENT_INSTALL_MINUTES: u64 = 20;
/// How long a sign-in waits for the person before it is stopped, in minutes.
pub const AGENT_SIGN_IN_MINUTES: u64 = 15;
/// How long an ended job stays listed, in minutes.
pub const AGENT_JOB_KEPT_MINUTES: i64 = 10;
/// The most characters typed into a sign-in at once.
pub const AGENT_INPUT_CHARS: usize = 2_000;

string_enum!(
    /// What a job does.
    AgentJobKind { Install = "install", Update = "update", SignIn = "signIn" }
);
string_enum!(
    AgentJobState { Working = "working", Done = "done", Failed = "failed", Stopped = "stopped" }
);
string_enum!(
    AgentJobStepState { Waiting = "waiting", Working = "working", Done = "done", Failed = "failed", Skipped = "skipped" }
);

/// One step of a job: a command the engine runs, or a look it takes (for the agent, its version, its sign-in).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentJobStep {
    pub id: String,
    pub title: String,
    /// The command as the person would type it, when the step runs one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    pub state: AgentJobStepState,
    /// What it printed, as a terminal would show it, the last `AGENT_JOB_LINES` lines. A sign-in's typed text is
    /// never in it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub output: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
}

/// An install, an update or a sign-in of one agent on this computer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentJob {
    pub id: Id,
    pub agent_id: String,
    pub kind: AgentJobKind,
    pub state: AgentJobState,
    pub started_at: Time,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Time>,
    pub steps: Vec<AgentJobStep>,
    /// signIn: the way chosen (`AgentWay.id`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<String>,
    /// signIn: the address the agent asks the person to open, as it printed it (https only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// signIn: the code the agent asks the person to type at that address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// signIn: the agent waits for something typed (a code the page gave): its own words asking.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks: Option<String>,
    /// What happened, in words, once it ended (why it failed, what is ready).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// install, update: the version before (update) and after.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// install that failed or was stopped: what it had put in the home folder could not all be taken out again; the
    /// paths left (`~` for the home folder).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<String>,
    /// R22 (Agents per computer): the computer of the set it runs on, when that is not the engine the app talks to.
    /// Set by the engine that passes the job's events and replies on (SET.md "One door"); never by the one running it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_id: Option<Id>,
}

/// One way to install, update or sign in: the commands it runs, as the person would type them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentWay {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub commands: Vec<String>,
}

/// What Lumen would run for an agent on this computer, before it runs anything (`agent.plan`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentPlan {
    pub agent_id: String,
    /// This computer's name, as the words say it ("on Mac mini").
    pub machine: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install: Option<AgentWay>,
    /// Why it can't be installed from Lumen here, when it can't (and is not installed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update: Option<AgentWay>,
    /// The ways in, the person's plan first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sign_in: Vec<AgentWay>,
    /// Why it can't be signed in from Lumen, when it can't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in_note: Option<String>,
    /// The agent's own page, to open where Lumen can't install it.
    pub site: String,
    /// Where its program is now, when found (`~` for the home folder).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found_at: Option<String>,
    /// The program's path the person chose (AGENTS-36), when one is chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<String>,
    /// r16-devin: every way it can be installed here, the one `install` is first (Devin's own installer, then Homebrew
    /// on a Mac that has it). Left out where there is one way or none; `agent.install` takes one's `way`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub install_ways: Vec<AgentWay>,
    /// r16-devin: where Lumen looked, while it is not found: the program names it looked for, and the folders it
    /// looked in, in order (`~` for the home folder; a chosen path alone where one is chosen).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looked_for: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looked_in: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentIdParams {
    pub agent_id: String,
}

/// r22-updates: `agent.autoUpdate`: whether this agent (each instance its own) updates by itself between turns here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentAutoUpdateParams {
    /// The agent's id (`claude`, `claude~work`).
    pub id: String,
    pub on: bool,
}

/// r22-updates: how long a look for the newest versions waits between looks, and how long one agent's update by
/// itself waits before it tries the same newest version again.
pub const AGENT_LATEST_HOURS: u64 = 6;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentSignInParams {
    pub agent_id: String,
    /// One of the plan's `signIn` ways; the first when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<String>,
}

/// r16-devin: `agent.install`, with one of the plan's `installWays`; the first when absent (an older app sends none).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentInstallParams {
    pub agent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentInputParams {
    pub id: Id,
    /// What the person typed, given to the sign-in as if typed there, then Enter. Never kept.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentPathParams {
    pub agent_id: String,
    /// The program's full path; `null` to look for it again by itself.
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentJobReply {
    pub job: AgentJob,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentJobsReply {
    pub jobs: Vec<AgentJob>,
}

/// `agent.job`: a job is new or changed, as a whole. To the computer's own app and its devices, never a guest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentJobEvent {
    pub job: AgentJob,
}
