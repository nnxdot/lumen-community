//! The engine protocol, version 1: every object, method and event in `docs/PROTOCOL.md`.
//!
//! The JSON these types read and write is the document's, exactly: `camelCase` names, absent
//! optionals left out (never `null`), unknown fields ignored, and an unknown enum value read as
//! the enum's `Unknown` variant instead of failing. The engine never writes `Unknown`.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub mod link;
pub mod methods;
pub use methods::*;

/// The protocol version this crate speaks.
pub const PROTOCOL: u32 = 1;

pub type Id = String;
/// Unix milliseconds.
pub type Time = i64;

macro_rules! string_enum {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $variant:ident = $wire:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[cfg_attr(feature = "specta", derive(specta::Type))]
        pub enum $name {
            $($(#[$vm])* #[serde(rename = $wire)] $variant,)+
            /// A value this version does not know. Read only; never written by the engine.
            #[serde(other, rename = "unknown")]
            Unknown,
        }
        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $wire,)+ Self::Unknown => "unknown" }
            }
        }
    };
}

// After the macro above, which it uses.
// Notifications (docs/NOTIFY.md).
pub mod themeshare;
pub use themeshare::*;
// R24-PETS.md (round 24, lane pets)
pub mod pets;
pub use pets::*;
// A theme's own agent marks (round 18, lane marks).
pub mod marks;
pub use marks::*;
pub mod alerts;
pub use alerts::*;
pub mod round2;
pub use round2::*;
pub mod terminal;
pub use terminal::*;
pub mod settings;
pub use settings::*;
pub mod memory;
pub use memory::*;
// Push (docs/PUSH.md).
pub mod push;
pub use push::*;
// Live cards on a phone (docs/LIVE.md, round 23).
pub mod live;
pub use live::*;
pub mod account;
pub use account::*;
// The Preview pane (docs/PREVIEW.md).
pub mod preview;
pub use preview::*;
// Lumi and bots (docs/BOTS.md).
pub mod bots;
pub use bots::*;
pub mod agent_notes;
pub use agent_notes::*;
// SET.md: the set of her devices and computers.
pub mod set;
pub use set::*;
// r20-mentions: a model or a project named with "@".
pub mod mentions;
pub use mentions::*;
pub mod update;
pub use update::*;
pub mod schedules;
pub use schedules::*;
// AGENTSETUP.md
pub mod agent_setup;
pub use agent_setup::*;
// Revert and stage from the review (PROTOCOL.md).
pub mod review_git;
pub use review_git::*;
// The Files panel (PROTOCOL-2.md, round 9).
pub mod files;
pub use files::*;
// Lumen's tools and her own MCP servers (docs/TOOLS.md).
pub mod tools;
pub use tools::*;
// r22-reach: a thread that reaches her other computers (docs/REACH.md).
pub mod reach;
pub use reach::*;
// r27-computer: using the computer (docs/COMPUTER.md).
pub mod computer;
pub use computer::*;
// Round 9, lane spend: the ledger and budgets.
pub mod spend;
pub use spend::*;
pub mod spend_outside;
pub use spend_outside::*;
// GITHUB.md (round 9, lane github)
pub mod github;
pub use github::*;
// Round 28 (lane review): the Review page's repositories, pull requests, issues and alerts.
pub mod review_board;
pub use review_board::*;
// HEALTH.md (round 9, lane repair)
pub mod health;
pub use health::*;
// CHANNELS.md: a bot on Telegram, Discord and Slack; webhooks; a bot's repositories.
pub mod channels;
pub use channels::*;
// PROJECTS.md
pub mod projects;
pub use projects::*;
// Round 26: a thread made a project, and a project moved to another computer (PROJECTS.md).
pub mod project_move;
pub use project_move::*;
// Cloud (docs/CLOUD.md).
pub mod cloud;
pub use cloud::*;
// Side chats, second opinions and gists (docs/PROTOCOL-2.md, round 9).
pub mod side;
pub use side::*;
// r11-more: several instances of one agent (docs/AGENTSETUP.md, "Several of one agent").
pub mod instances;
pub use instances::*;
// r13-agents: an agent's own environment values, and a sign-in by API key (docs/AGENTSETUP.md).
pub mod agent_env;
pub use agent_env::*;
// r14-import: threads brought in from old Lumen, T3 Code and the agents' own histories (docs/IMPORT.md).
pub mod import;
pub use import::*;
// THEMES.md (round 16, lane theme)
pub mod theme;
pub use theme::*;
// A theme's working marks: the glow and the line (round 26, lane look).
pub mod theme_work;
pub use theme_work::*;
// ADDONS.md (round 19, lane addons-core)
pub mod addon;
pub use addon::*;
// Round 26 (lane newthread): her starred models and agents, kept with the settings.
pub mod favourites;
pub use favourites::*;
// Round 27 (lane lists, Sam's 96): her own order of the Inbox and Threads, kept with the settings.
pub mod list_order;
pub use list_order::*;
// Round 28 (lane folders, Sam's 105): her folders of threads, kept with the settings; a theme's folder defaults.
pub mod thread_folders;
pub use thread_folders::*;
pub mod boat;
pub use boat::*;

string_enum!(
    /// Lumen's access levels, with Lumen's ids.
    Access { Plan = "plan", AcceptEdits = "acceptEdits", Auto = "auto", FullAccess = "fullAccess" }
);

impl Access {
    /// All four levels, lowest first.
    pub const ALL: [Access; 4] = [Access::Plan, Access::AcceptEdits, Access::Auto, Access::FullAccess];

    /// Where the level stands, lowest first; `None` for a level this version does not know, which is never run
    /// (fail closed: an unknown level is refused, never read as the widest).
    pub fn rank(self) -> Option<u8> {
        Access::ALL.iter().position(|a| *a == self).map(|i| i as u8)
    }
}

string_enum!(
    /// PROTOCOL.md: when an access change made while a reply works reaches it. `now`: the agent works at the new
    /// level from now. `held`: the agent cannot change while it works, so the engine holds it to the new, lower level
    /// and stops the reply at the first thing that level would not allow. `next`: the new, higher level applies from
    /// the next message; this reply goes on at the level it began at.
    AccessApplies { Now = "now", Held = "held", Next = "next" }
);

/// What an agent does about commands at a level. `Unknown` is also the wire value `unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum AccessKind {
    Asks,
    Reviewed,
    Sandboxed,
    Unasked,
    #[serde(other)]
    Unknown,
}

string_enum!(Os { Mac = "mac", Windows = "windows", Linux = "linux" });
string_enum!(
    /// What a paired device runs (REMOTE.md).
    DeviceOs { Android = "android", Ios = "ios", Mac = "mac", Windows = "windows", Linux = "linux" }
);
string_enum!(AgentProblem {
    NotSignedIn = "not-signed-in", TooOld = "too-old", FailedToStart = "failed-to-start",
    /// r11-more: the agent does not run on this computer's system (Muse on Windows): not a fault to fix.
    NotHere = "not-here",
});
string_enum!(RunState { Idle = "idle", Working = "working", Waiting = "waiting", Failed = "failed" });
string_enum!(AttentionKind {
    Request = "request", Question = "question", Failure = "failure", Review = "review",
    Working = "working", Finished = "finished", Stopped = "stopped", None = "none",
    /// ADDONS.md: an add-on's install card waits in the thread (`pendingId` the card's).
    Addon = "addon",
});
string_enum!(AgentEntryState { Working = "working", Done = "done", Stopped = "stopped", Failed = "failed" });
string_enum!(StepKind {
    Read = "read", Edit = "edit", Write = "write", Run = "run", Search = "search",
    Fetch = "fetch", Think = "think", Tool = "tool",
    /// A sub-agent the agent started: `title` is its name, `detail` its task (PROTOCOL-2.md).
    Agent = "agent",
});
string_enum!(StepState { Running = "running", Ok = "ok", Failed = "failed", Denied = "denied", Stopped = "stopped" });
string_enum!(PlanState { Todo = "todo", Doing = "doing", Done = "done" });
string_enum!(Notice {
    Stopped = "stopped", AccessChanged = "access-changed", AgentChanged = "agent-changed",
    /// PROTOCOL.md: the engine stopped a reply it held to a lower level; `access` is the level, `detail` what it began.
    AccessHeld = "access-held",
    Retried = "retried", EngineRestarted = "engine-restarted",
    Restored = "restored", RestoreUndone = "restore-undone", WorktreeMade = "worktree-made", Merged = "merged",
    Discarded = "discarded", Committed = "committed", Pushed = "pushed", PrOpened = "pr-opened",
    // BOTS.md
    BotNote = "bot-note", BotWatch = "bot-watch",
    /// review.revert: `detail` the path, `restoreId` the restore that undoes it.
    Reverted = "reverted",
    /// PROTOCOL-2.md "Spend and budgets": a turn not started because a monthly budget is spent; `detail` says which
    /// and how to raise it. The message waits in the queue.
    BudgetStopped = "budget-stopped",
    /// GITHUB.md: a watched pull request changed (`detail` what happened) and one merged when green.
    PrWatch = "pr-watch", PrMerged = "pr-merged", Switched = "switched",
    /// PROTOCOL-2.md, "Undo This Turn": `detail` the branch that keeps the turns, `restoreId` the files' restore.
    TurnUndone = "turn-undone",
    /// PROJECTS.md: a worktree's setup script ended well (`detail` its name), failed (`detail` its exit code), or was
    /// not run (`detail` why: `plan`).
    SetupRan = "setup-ran", SetupFailed = "setup-failed", SetupHeld = "setup-held",
    /// r12-activity: the thread's agent stays and its model changed (`fromModel`, `model`), or its effort did
    /// (`fromEffort`, `effort`). Written only once the thread has something in it.
    ModelChanged = "model-changed", EffortChanged = "effort-changed",
    /// IMPORT.md: the thread's first entry when it was brought in from another app; `detail` the app's id.
    Imported = "imported",
    /// r17-terms (SET.md, "A guest"): a comment written in the thread, `comment` its words. It never reaches an
    /// agent: no briefing, no tool and no turn reads it.
    Comment = "comment",
    /// ADDONS.md: a message an add-on posted (`addon.post`), `addon` its words and whose. It never reaches an agent.
    AddonNote = "addon-note",
    /// R25-WAKE.md: Lumen told the thread's agent, by itself, how helpers it started stand (`helpers`: each one's
    /// name, agent, model and how it ended or that it waits for the person), and the reply below this notice is the
    /// agent's answer to it. Not the person's message. `detail` is the same in one plain sentence, for a reader that
    /// draws only words.
    Context = "context", AgentQuestion = "agent-question",
    HelpersTold = "helpers-told",
});
// R25-WAKE.md: how a helper stood when Lumen told its thread's agent.
string_enum!(HelperOutcome { Finished = "finished", Failed = "failed", Stopped = "stopped", Waiting = "waiting" });
string_enum!(RequestTool {
    Run = "run", Edit = "edit", Write = "write", Read = "read", Fetch = "fetch", Other = "other",
    /// The agent finished planning and asks to build (Claude Code's ExitPlanMode): `plan` holds the plan.
    Plan = "plan",
    /// r22-reach: the thread's agent asks to reach another computer of hers (`reach` holds what and where).
    Reach = "reach",
    /// r27-computer: the agent asks to use an app on this computer (`computer` holds which and what for).
    Computer = "computer",
});
string_enum!(
    /// Why a reply failed, where the engine can tell, so the app can offer the way out (THREAD-08).
    FailureKind { NotInstalled = "not-installed", SignedOut = "signed-out", Offline = "offline", Limit = "limit" }
);
string_enum!(
    /// Where a secret an agent asked for goes (THREAD-52): back to the agent alone, or into the project's env file.
    SecretDelivery { Agent = "agent", EnvFile = "env-file" }
);
string_enum!(
    /// once: this time. thread: from now on in this thread. project: in any thread of the project.
    /// r22-reach: a reach is allowed `computer` (always, for every thread, for that computer) or `read` (this thread may
    /// read that computer's threads; this call, when it would send or start, is not made).
    Scope { Once = "once", Thread = "thread", Project = "project", Computer = "computer", Read = "read" }
);
string_enum!(FileStatus { Added = "added", Modified = "modified", Deleted = "deleted", Renamed = "renamed" });
string_enum!(DiffKind { Hunk = "hunk", Context = "context", Add = "add", Del = "del" });
string_enum!(UsageWindowName { FiveHours = "5h", Week = "week", Month = "month" });
string_enum!(Decision { Allow = "allow", Deny = "deny" });
string_enum!(Side { Old = "old", New = "new" });
string_enum!(PendingOutcome { Allowed = "allowed", Denied = "denied", Answered = "answered", Withdrawn = "withdrawn" });
string_enum!(ErrorCode {
    BadRequest = "bad-request", Unauthorized = "unauthorized", NotFound = "not-found",
    Conflict = "conflict", Unavailable = "unavailable", Internal = "internal",
});

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct EngineInfo {
    pub version: String,
    pub protocol: u32,
    pub machine_id: Id,
    pub features: Vec<String>,
    /// PROTOCOL.md "A held engine": files this engine keeps that are there but cannot be read, which it holds rather
    /// than make again over them. Left out when there are none (and by an engine before it).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<Held>,
    /// CRYPTO.md "Links": on a device's connection, whether it is post-quantum protected (its TLS agreed on the
    /// hybrid X25519MLKEM768). Left out on a local connection (no TLS) and by an older engine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq: Option<bool>,
}

/// PROTOCOL.md "A held engine": which of the engine's own files it holds, the file's name (never a path) and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Held {
    pub part: HeldPart,
    pub file: String,
    pub why: String,
}

/// What a held file is for: the list of her devices and computers (`set.json`), the computer's own key
/// (`relay-key.der`), or the certificate devices check (`remote-cert.der`, `remote-key.der`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum HeldPart {
    Set,
    Key,
    Certificate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Machine {
    pub id: Id,
    pub name: String,
    pub os: Os,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distro: Option<String>,
    pub online: bool,
    #[serde(rename = "self")]
    pub is_self: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Model {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fast_tier: Option<String>,
    pub id: String,
    pub name: String,
    /// AGENTS-A.md: who serves the model, where an agent offers several providers' models (OpenCode's
    /// `provider/model`). Left out where the agent has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// AGENTS-A.md: this model's own effort levels (OpenCode's variants); where present they replace
    /// `Agent.efforts` for it, and `[]` says it has none. Left out: the agent's list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub efforts: Option<Vec<String>>,
    /// r11-more: how the model is paid for, where the engine can tell (OpenCode's providers and prices): the picker
    /// groups an agent's models by it. Left out: the agent's own way (a plan for Claude Code, Codex, Cursor,
    /// Antigravity and Muse).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid: Option<ModelPaid>,
}

string_enum!(
    /// r11-more: a model that comes with a plan she signed in with, one billed per token through a key, or a free one.
    ModelPaid { Plan = "plan", Api = "api", Free = "free" }
);

/// `Record<Access, …>`: what the agent does about commands at each level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AccessTable {
    pub plan: AccessKind,
    pub accept_edits: AccessKind,
    pub auto: AccessKind,
    pub full_access: AccessKind,
}

impl AccessTable {
    pub fn get(&self, level: Access) -> AccessKind {
        match level {
            Access::Plan => self.plan,
            Access::AcceptEdits => self.accept_edits,
            Access::Auto => self.auto,
            Access::FullAccess => self.full_access,
            Access::Unknown => AccessKind::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub mark: String,
    pub installed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<AgentProblem>,
    pub models: Vec<Model>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub efforts: Option<Vec<String>>,
    pub access: AccessTable,
    /// What this agent can do through Lumen (PROTOCOL-2.md).
    #[serde(default)]
    pub can: Vec<AgentAbility>,
    /// When `problem` is `not-signed-in`: the command that signs in, to show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<String>,
    /// ICONS.md: a bot (Lumi, and any made later) keeps a round face; an agent has no picture. Left out for an agent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bot: bool,
    /// AGENTS-B.md: words beside each access level the agent cannot be held to. Left out when it is held to all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_notes: Option<AccessNotes>,
    /// AGENTSETUP.md: when a reply found this agent's sign-in had stopped working, while it was signed in before.
    /// Left out once it works again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_out_at: Option<Time>,
    /// r11-more (`docs/AGENTSETUP.md`, "Several of one agent"): another instance of this agent (`claude`), with its own
    /// name, account and settings; its id is `<base>~<name>`. Left out for the first instance, whose id is the agent's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// r12-settings (`docs/AGENTSETUP.md`, "Each agent's plan"): its sign-in is being read for the first time (another
    /// instance just added or changed), so neither signed in nor out is known yet. Left out once its look has ended.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub checking: bool,
    /// r12-settings: the plan its account is on, in the words its own program reports it locally ("Claude Max",
    /// "ChatGPT Plus", OpenCode's providers). Left out where the program says none: never guessed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    /// r12-activity: another instance's tint, an index into the app's small palette (`INSTANCE_TINTS`), kept with the
    /// instance so removing one never re-colours the others. Left out for the first instance, whose tile is grey.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint: Option<u8>,
    /// r13-agents: it is signed in with an API key, found in this variable (its own values, or this computer's
    /// environment). Left out where none is found.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<AgentKey>,
    /// r22-updates (`docs/AGENTSETUP.md`, "Knowing there is an update"): the newest version known for this agent from
    /// its own published source (npm's registry for an npm package). Left out when unknown or not looked for: never
    /// guessed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest: Option<String>,
    /// r22-updates: Lumen can update it on this computer (`setup/plans.rs` `update` has a way for where it was found).
    /// Left out when false: an older engine's agents can't be updated by the update key.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_update: bool,
    /// r22-updates: that way in words: "its own updater", "npm", "Homebrew", "winget", "its installer again". Left out
    /// when it can't be updated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_way: Option<String>,
    /// r22-updates: it updates by itself between turns on this computer (each instance its own). Left out when on.
    #[serde(default = "crate::tools::yes", skip_serializing_if = "crate::tools::is_yes")]
    pub auto_update: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: Id,
    pub name: String,
    pub path: String,
    pub machine_id: Id,
    pub color: String,
    pub order: i64,
    pub is_git: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    pub working: u32,
    /// ICONS.md: the icon the engine found in the folder or was given; its bytes by `project.icon`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<ProjectIcon>,
    /// ICONS.md: the person chose the letter; the engine looks for no icon until asked to again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub icon_letter: bool,
    /// GITHUB.md (SHELL-49): its GitHub repository, `owner/name`, where it was set; otherwise its remote's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    /// PROJECTS.md: her scripts, in her order. Left out when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scripts: Vec<ProjectScript>,
    /// Round 26 (PROJECTS.md, "Moving a project"): it was moved to another computer of hers; its folder here is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moved: Option<ProjectMoved>,
}

/// ICONS.md: a project's icon. `v` changes whenever the bytes do; `name` is the file it came from (its path inside the
/// folder, with `/`; a file picked from outside it: its name only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectIcon {
    pub v: String,
    pub from: IconFrom,
    pub name: String,
    /// r23-small (ICONS.md "Seen by itself"): a picked file inside the project's folder, at `name`, which the engine
    /// reads again when it changes. Left out for a file found in a usual place (always inside) and for one picked from
    /// elsewhere on the computer (its name is its file name only).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_folder: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum IconFrom {
    Found,
    Picked,
}

/// The feature an engine with project icons and bots names (ICONS.md).
pub const FEATURE_PROJECT_ICONS: &str = "project-icons";
/// r23-inbox: the feature an engine that names a new thread after its first reply names (`settings.nameThreads`; a
/// title set by hand is never changed).
pub const FEATURE_THREAD_NAMES: &str = "thread-names";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ChangeCount {
    pub files: u32,
    pub add: u32,
    pub del: u32,
}

/// What the lists show for a thread.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadShell {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fast_models: Vec<String>,
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<Id>,
    pub machine_id: Id,
    pub title: String,
    pub agent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    pub access: Access,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    pub created_at: Time,
    pub updated_at: Time,
    pub run: RunState,
    pub attention: Attention,
    pub unread: bool,
    pub done: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snoozed_until: Option<Time>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<ChangeCount>,
    pub queued: u32,
    #[serde(default)]
    pub pinned: bool,
    /// The thread works in a worktree of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<Worktree>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forked_from: Option<ForkedFrom>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pr: Option<PullRequest>,
    /// Commits its branch has that its base lacks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ahead: Option<u32>,
    /// MEMORY.md: the thread was switched not to take its project's memory. Written only when true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub memory_off: bool,
    /// Notes the agent's session holds now; absent when it was given no memory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_given: Option<u32>,
    /// Notes left out when it was last given the memory. Written only when not 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub memory_left: u32,
    /// PREVIEW.md: the address its Preview pane shows and those its agent printed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<ThreadPreview>,
    /// SCHEDULES.md: the schedule that started it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedule_id: Option<Id>,
    /// HELPERS.md: its run only waits on the agent's own helpers (its result may have come, the turn held open).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting_on: Option<WaitingOn>,
    /// HELPERS.md: its run has said nothing since then, long enough that it may be stuck (15 minutes, or two hours
    /// while one of its own tool calls is open), with nothing waiting on the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet_since: Option<Time>,
    /// r16-opencode (feature `agent-wait`): what the agent's own program says its reply waits on while it works (its
    /// provider busy and tried again), or that it has said nothing for a while; gone at its next word.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_wait: Option<AgentWait>,
    /// PROTOCOL-2.md, "Archive, tags and folders": out of every list but the Threads list's Archived group. Written
    /// only when true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    /// Its tags, each lower case with no `#` and no space, in the order they were added. Written only when it has one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// The folder of its project's list it is in, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// PROTOCOL-2.md: how full the agent's context window was after its last reply, where the agent says. No engine
    /// fills it yet (the numbers are a later lane's); the app draws its gauge from it once one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<ContextFill>,
    /// This session's driver offers a native compact command.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_compact: bool,
    /// Live context work on the active run. Absent on idle threads and earlier engines.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub compacting: bool,
    /// Per-session compaction window for the compact shortcut. Omitted for provider defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compact_window: Option<u64>,
    /// TOOLS.md: "Let this thread use Lumen", set for this thread; absent: `Settings.threadsUseLumen`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lumen_tools: Option<bool>,
    /// GITHUB.md: the pull request it watches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pr_watch: Option<PrWatch>,
    /// PROTOCOL-2.md, "Undo This Turn": a branch Undo This Turn left, and when. It archives itself a week on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undone_at: Option<Time>,
    /// PROTOCOL-2.md, "Side chats and second opinions": a side thread, and what it is beside. Never in the lists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_of: Option<SideOf>,
    /// IMPORT.md: it was brought in from another app.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub imported: Option<ImportedFrom>,
}

/// How much of an agent's context window a thread's session holds, in tokens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ContextFill {
    pub used: u64,
    pub size: u64,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// Why a thread is in the Inbox, as facts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Attention {
    pub kind: AttentionKind,
    pub at: Time,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// request: what kind of thing it asks to do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<RequestTool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<Time>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// request: the add-on that asks (ADDONS.md §1.4), by its name; never set for an agent's request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addon: Option<String>,
    /// r23-inbox: working: the kind of the step running now (`detail` is its command, path or title), so a row says
    /// what the agent does in words ("Editing renderer.ts"). Absent from an older engine and between steps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<StepKind>,
}

impl Attention {
    pub fn none(at: Time) -> Self {
        Attention {
            kind: AttentionKind::None,
            at,
            pending_id: None,
            detail: None,
            tool: None,
            started_at: None,
            exit_code: None,
            addon: None,
            step: None,
        }
    }

    /// A run cut short: by Stop, or by an engine restart.
    pub fn stopped(at: Time) -> Self {
        Attention { kind: AttentionKind::Stopped, ..Attention::none(at) }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ThreadDetail {
    pub shell: ThreadShell,
    pub entries: Vec<Entry>,
    pub pending: Vec<Pending>,
    pub queue: Vec<QueuedMessage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<String>,
    /// Older entries exist that were not sent.
    #[serde(default)]
    pub more: bool,
    /// The newest 20.
    #[serde(default)]
    pub restores: Vec<Restore>,
    /// What "/" offers in this thread.
    #[serde(default)]
    pub commands: Vec<SlashCommand>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Entry {
    User(UserEntry),
    Agent(AgentEntry),
    Notice(NoticeEntry),
    /// An entry type this version does not know.
    #[serde(other)]
    Unknown,
}

impl Entry {
    pub fn id(&self) -> Option<&str> {
        match self {
            Entry::User(e) => Some(&e.id),
            Entry::Agent(e) => Some(&e.id),
            Entry::Notice(e) => Some(&e.id),
            Entry::Unknown => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UserEntry {
    /// External channel the bot received this message through. Absent for local messages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<ChannelKind>,
    pub id: Id,
    pub at: Time,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<Attachment>>,
    /// The files as they were just before this message ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkpoint: Option<Id>,
    /// r17-steer: when the working agent took this message into its reply (Send now, the steer key); left out for a
    /// message that began a turn of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steered: Option<Time>,
    /// r17-steer: true while the working agent has this message in its input and has not read it yet (Claude Code in
    /// a tool call of its own, a sub-agent's, reads it at the call's end); `steered` is then when it was sent in, and
    /// becomes when it was read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<bool>,
    /// r20-mentions: the models and projects the message named with "@", as sent (a project's `reach` set by the
    /// engine). Left out when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mentions: Option<Vec<Mention>>,
}

impl UserEntry {
    pub fn new(id: Id, at: Time, text: String) -> Self {
        UserEntry { id, at, text, via: None, attachments: None, checkpoint: None, steered: None, unread: None, mentions: None }
    }
}

/// One reply: everything the agent did and said for one message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentEntry {
    pub id: Id,
    pub at: Time,
    pub agent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// r12-activity: the effort the reply ran at, where the thread chose one when it began (left out for the agent's
    /// own, and on replies written before).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    pub state: AgentEntryState,
    pub text: String,
    pub steps: Vec<Step>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<Vec<PlanRow>>,
    /// Round 24 (lane reply): how much of `text` had been written when the plan first came, in UTF-16 code units (as
    /// `Step::text_at`), so the plan is drawn where it began. None on replies kept before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_at: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worked_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
    /// MEMORY.md: notes the agent offered at the end of the reply; set when it ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offers: Option<Vec<MemoryOffer>>,
    /// AGENTS-B.md: what this reply used, where its agent reports it (every agent that reports it: Cursor, OpenCode,
    /// Antigravity, Muse).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spent: Option<Box<Spent>>,
    /// state failed: what kind of failure, where the engine can tell (THREAD-08).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_kind: Option<FailureKind>,
    /// failureKind limit: when the limit resets, where it is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<Time>,
    /// r16-answer: this part of the reply ended where the person answered its question or sent a message into it;
    /// the reply goes on in the next agent entry, after her words. Written only when true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub goes_on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: Id,
    pub kind: StepKind,
    pub state: StepState,
    pub started_at: Time,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub add: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub del: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<Vec<String>>,
    /// Only on compact history reads. Fetch the original with thread.step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail_entry: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// A step taken by a sub-agent: the id of its `agent` step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Id>,
    /// HELPERS.md: one of the agent's own helpers that works apart from the turn (a sub-agent started in the
    /// background, a command it left running); its state follows the helper, not the tool call that started it.
    /// Written only when true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub background: bool,
    /// HELPERS.md: a helper that watches something (Claude Code's Monitor) rather than runs to an end. Written only
    /// when true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub watch: bool,
    /// HELPERS.md: what a finished sub-agent found, or what a finished background command said of its end. Round 17:
    /// a thought's whole thinking (its first words are its detail), at most ANSWER_CHARS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    /// HELPERS.md: why a helper was stopped before it finished (with its turn, by its agent, by Lumen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// HELPERS.md: an edit's or a write's own change, at most [`STEP_DIFF_LINES`] lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<Vec<DiffLine>>,
    /// Lines of the change left out of `diff`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff_more: Option<u32>,
    /// r17-subagents: what a finished sub-agent used, as its agent said with its hand-back (Claude Code's `<usage>`
    /// and `<tools-used-before-summary>`, or its result's totals).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used: Option<HelperUsed>,
    /// r19-spawn: a helper agent Lumen started beside this thread for its agent (`spawn_agent`): the side thread's id.
    /// Its steps are that thread's own; this step's state and answer follow it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<Id>,
    /// r22-reach: an agent this thread's agent started on another computer of hers: shown as a card, kept current by
    /// that computer (`docs/REACH.md`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<StepRemote>,
    /// Round 24 (lane reply): how much of its reply's `text` had been written when this step was added, in UTF-16
    /// code units (what a JavaScript string's length counts), so the app draws the reply in the order it happened:
    /// words, the steps that came next, more words. Set by the engine on a top-level step when it first joins its
    /// reply and kept through the step's later changes; none on a sub-agent's own steps or on replies kept before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_at: Option<u32>,
    /// Where a top-level helper returned, independently of where it started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_at: Option<HelperResultAt>,
    /// r27-steer (Sam's 98): words this reply's agent told one of its helpers while it worked (`steer_helper`): the
    /// helper's thread id; `title` is the helper's name, `detail` the words. Shown as one quiet line under the helper.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told: Option<Id>,
}

/// The parent can already be in another reply, or idle, when a helper finishes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HelperResultAt {
    pub at: Time,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<Id>,
    pub text_at: u32,
    pub steps: u32,
}

/// r17-subagents: a sub-agent's own totals, each written only when its agent gave it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HelperUsed {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_uses: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms: Option<i64>,
    /// The tools it used, by their agent's own names (`mcp__lumen__theme`), at most 20.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<String>,
}

impl Step {
    /// A running step of `kind` with nothing else set.
    pub fn new(id: Id, kind: StepKind, started_at: Time) -> Self {
        Step {
            id,
            kind,
            state: StepState::Running,
            started_at,
            ms: None,
            title: None,
            path: None,
            add: None,
            del: None,
            command: None,
            cwd: None,
            exit_code: None,
            output: None,
            detail_entry: None,
            detail: None,
            parent: None,
            background: false,
            watch: false,
            answer: None,
            why: None,
            diff: None,
            diff_more: None,
            used: None,
            thread: None,
            remote: None,
            text_at: None,
            result_at: None,
            told: None,
        }
    }
}

/// HELPERS.md: the most lines of an edit's own change a step keeps, and the most characters of each.
pub const STEP_DIFF_LINES: usize = 400;
pub const STEP_DIFF_CHARS: usize = 500;
/// HELPERS.md: the most characters of a helper's answer.
pub const ANSWER_CHARS: usize = 4_000;
/// r18-stream: a thought's whole thinking, at most (Sam: "just cut off half the time"); a reply's steps carry it once.
pub const THOUGHT_CHARS: usize = 16_000;

/// HELPERS.md: what a turn only waits on, when the agent itself does nothing and its own helpers work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct WaitingOn {
    /// Its sub-agents at work. Written only when not 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub agents: u32,
    /// Its commands running in the background. Written only when not 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub commands: u32,
    /// What it watches. Written only when not 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub watches: u32,
    /// The first command's line, or the first watch's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
    /// When it began to only wait.
    pub since: Time,
}

/// r16-opencode: what a working reply waits on, as its agent says (OpenCode's own retry status), or that it has said
/// nothing for `quiet` milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentWait {
    /// When it began to wait (its last word, for a silence).
    pub since: Time,
    /// The agent is trying again: which try this is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<u32>,
    /// When it tries again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_at: Option<Time>,
    /// The agent's own words for why (its provider's error).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// The model it waits on, as the thread names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// The caps on a step's kept output (PROTOCOL.md: 200 lines, 2,000 characters each) and detail.
pub const OUTPUT_LINES: usize = 200;
pub const OUTPUT_LINE_CHARS: usize = 2_000;
pub const DETAIL_CHARS: usize = 500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PlanRow {
    pub text: String,
    pub state: PlanState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct NoticeEntry {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub related_thread: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub related_entry: Option<Id>,
    /// Context receipt position within relatedEntry (UTF-16 units and top-level step count).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_at: Option<[u32; 2]>,
    pub id: Id,
    pub at: Time,
    pub notice: Notice,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<Access>,
    /// `access-changed` while a reply works: when the change reaches it. Left out when nothing was working.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub applies: Option<AccessApplies>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// A branch, a commit's short id, a pull request's number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// `restored`, `restore-undone`: the restore it is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_id: Option<Id>,
    /// BOTS.md: `bot-note` (a bot's answer in a thread) and `bot-watch` (a line in a bot's own chat).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<BotNote>,
    /// r12-activity: what a change came from, so the thread can say "from → to". `agent-changed`: the agent before
    /// (`fromAgentId`, `fromModel`) and the new agent's model (`model`); `access-changed`: the level before
    /// (`fromAccess`); `model-changed`: `fromModel` and `model`; `effort-changed`: `fromEffort` and `effort`. Each is
    /// left out where it was not known (a notice written before these fields: the thread then says only the new).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_agent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_access: Option<Access>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// r17-terms: a `comment` notice's words and who wrote them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<CommentNote>,
    /// ADDONS.md: an `addon-note` notice's add-on and words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addon: Option<AddonNote>,
    /// R25-WAKE.md: a `helpers-told` notice's helpers, in the order they ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helpers: Option<Vec<HelperTold>>,
    /// r26-helpers (C6): a `helpers-told` notice starts a turn of its own (a wake turn): the files' checkpoint taken
    /// before it ran, as a message of hers carries one (`UserEntry.checkpoint`). Left out outside a repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checkpoint: Option<String>,
}

/// R25-WAKE.md: one helper in a `helpers-told` notice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HelperTold {
    /// As its card names it ("Gemini", or the label a mention gave it).
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub outcome: HelperOutcome,
    /// Its side thread here, or its thread on the other computer (`computer` set).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    /// The other computer's name, for an agent started there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub computer: Option<String>,
}

/// r17-terms: a comment in a thread. A guest writes one where the owner would send to the agent; the owner reads it
/// and may send it on to the agent themselves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct CommentNote {
    pub text: String,
    /// The device that wrote it, as it is named here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Written by a guest (SET.md, "A guest"); left out for the owner's own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guest: bool,
}

impl NoticeEntry {
    pub fn new(id: Id, at: Time, notice: Notice) -> Self {
        NoticeEntry {
            related_thread: None,
            related_entry: None,
            context_at: None,
            id,
            at,
            notice,
            access: None,
            applies: None,
            agent_id: None,
            detail: None,
            restore_id: None,
            bot: None,
            from_agent_id: None,
            from_model: None,
            model: None,
            from_access: None,
            from_effort: None,
            effort: None,
            comment: None,
            addon: None,
            helpers: None,
            checkpoint: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct QueuedMessage {
    /// Per-send opt-in. Never replay a paid prediction after restarting.
    #[serde(skip)]
    pub prompt_suggestion: bool,
    pub id: Id,
    /// When it was queued.
    pub at: Time,
    pub text: String,
    /// Send Later: not before this time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_at: Option<Time>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<Attachment>>,
    /// r20-mentions: the models and projects it names, acted on as it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mentions: Option<Vec<Mention>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Pending {
    Request(RequestPending),
    Question(QuestionPending),
    Secret(SecretPending),
    /// ADDONS.md: an add-on's install card (`addon.write`), answered with `addon.allow` or `pending.answer`.
    Addon(AddonPending),
    #[serde(other)]
    Unknown,
}

impl Pending {
    pub fn id(&self) -> Option<&str> {
        match self {
            Pending::Request(p) => Some(&p.id),
            Pending::Question(p) => Some(&p.id),
            Pending::Secret(p) => Some(&p.id),
            Pending::Addon(p) => Some(&p.id),
            Pending::Unknown => None,
        }
    }
}

/// An agent wants to do something its access level makes it ask for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RequestPending {
    pub id: Id,
    pub thread_id: Id,
    pub at: Time,
    pub tool: RequestTool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub scopes: Vec<Scope>,
    /// plan: the plan, in Markdown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    /// edit, write: the change itself, at most `ASK_DIFF_LINES` lines (THREAD-07).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff: Option<Vec<DiffLine>>,
    /// Lines of the change left out of `diff`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diff_more: Option<u32>,
    /// ADDONS.md §1.4: an add-on's command, not an agent's: the add-on's name, so a device says who asks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addon: Option<String>,
    /// r22-reach: `tool: reach`, what the agent asks to do on another computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<ReachAsk>,
    /// r27-computer: `tool: computer`, the app the agent asks to use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub computer: Option<ComputerAsk>,
    /// r26-helpers: what an Always (this thread or the project) covers beyond this request, by `tool`: run, the
    /// command's program and subcommand (`npm test`); edit, write and read, the folder (every file in it); fetch, the
    /// site (`https://github.com`); other, the tool's name. Left out where Always covers only this exact request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub always: Option<String>,
}

/// The most lines a request's `diff` carries.
pub const ASK_DIFF_LINES: usize = 400;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub id: Id,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// An agent asks the person something.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct QuestionPending {
    pub id: Id,
    pub thread_id: Id,
    pub at: Time,
    pub text: String,
    pub choices: Vec<Choice>,
    pub allow_text: bool,
    /// Choose any that apply: the answer may hold several choices (THREAD-06).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multi: bool,
    /// A short name for the question, as a chip when several are asked at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    /// The agent asked several at once: the others, in order. They are answered together (`answers`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub more: Option<Vec<QuestionPart>>,
}

/// One more question of a question asked with others.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct QuestionPart {
    pub text: String,
    pub choices: Vec<Choice>,
    pub allow_text: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multi: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
}

/// An agent asks for a secret (an API key, a token), which never passes through the conversation (THREAD-52).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SecretPending {
    pub id: Id,
    pub thread_id: Id,
    pub at: Time,
    /// What it is, as an environment variable's name ("STRIPE_SECRET_KEY").
    pub name: String,
    /// What it is for, in the agent's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
    pub delivery: SecretDelivery,
    /// env-file: the file, from the project's folder (".env").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// env-file: git already ignores the file (otherwise it is added to .gitignore).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ignored: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub thread_id: Id,
    pub base: String,
    pub files: Vec<ReviewFile>,
    pub truncated: bool,
    /// How long the thread's agents worked, summed over its replies (polish 27); absent before any reply ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worked_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewFile {
    pub path: String,
    pub status: FileStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub add: u32,
    pub del: u32,
    pub binary: bool,
    pub viewed: bool,
    pub lines: u32,
    /// What of its change is in the index (`review-stage`); absent: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staged: Option<Staged>,
}

/// The most files a review lists.
pub const REVIEW_FILES: usize = 2_000;
/// The most lines `review.lines` returns at once.
pub const REVIEW_LINES_LIMIT: u32 = 2_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: DiffKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UsageWindow {
    pub name: UsageWindowName,
    pub used_pct: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<Time>,
    /// The model a window counts for alone, as the agent names it in lower case ("opus" for Claude Code's weekly
    /// Opus limit). Absent for a window that counts the agent's whole use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// r18-agyuse: a limit a group of models shares (Antigravity's `agy usage`: "Gemini Models", "Claude and GPT
    /// models"), the group's name as the agent gives it. `model` then holds the same name, so an app from before shows
    /// each window once, named. Absent for every other window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// r18-agyuse: the models in that group, as the agent names them. Empty for every other window.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group_models: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_tickets: Option<ResetTickets>,
    pub agent_id: String,
    pub readable: bool,
    pub windows: Vec<UsageWindow>,
    /// When the engine last read these figures from the agent. Absent while they were never read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Time>,
    /// The agent reports no limits at all: nothing will ever be read for it (an ACP agent).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_limits: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub seq: u64,
    pub engine: EngineInfo,
    pub machines: Vec<Machine>,
    pub agents: Vec<Agent>,
    pub projects: Vec<Project>,
    pub threads: Vec<ThreadShell>,
    pub usage: Vec<Usage>,
    /// SETTINGS.md: what new threads start with. Absent from an engine without `settings`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<Settings>,
    /// r17-terms: this connection is a guest's (SET.md, "A guest"): it watches and comments, and only the computer's
    /// owner sends to agents. Left out for the owner's own devices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest: Option<GuestView>,
}

/// r17-terms: what a guest's app is told of where it is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GuestView {
    /// Only for a guest invited to one thread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    /// Whose agents they are, as the refusal names them ("the owner of Sam's Mac").
    pub owner: String,
}

// ---------------------------------------------------------------------------------------------
// Other devices (REMOTE.md)

/// A device paired with this engine: a phone, or another computer acting as one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Device {
    /// Only for a guest invited to one thread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    pub id: Id,
    /// As the device named itself; the person may rename it.
    pub name: String,
    pub os: DeviceOs,
    pub paired_at: Time,
    /// The last time it was connected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen_at: Option<Time>,
    /// Connected now.
    pub online: bool,
    /// CRYPTO.md "Links": while connected, whether its connection is post-quantum protected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq: Option<bool>,
    /// It has connected post-quantum at least once, so a classic connection from it is refused from then on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pq_seen: bool,
    /// The last time a classic connection from it was refused for that reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pq_refused_at: Option<Time>,
}

/// A pairing code that waits: its link and when it stops working.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Pairing {
    /// Authority of this exact link. Both fields are omitted for ordinary pairing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guest: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    pub link: String,
    pub expires_at: Time,
}

/// The remote listener and the paired devices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RemoteState {
    pub enabled: bool,
    /// When enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// `"192.168.1.20:47611"`, when enabled.
    pub addresses: Vec<String>,
    pub devices: Vec<Device>,
    /// While a code is waiting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pairing: Option<Pairing>,
    /// When a relay address is set (RELAY.md): where it is and whether the engine reaches it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<RelayState>,
    /// JOIN.md: Lumen's relay, which comes with signing in to the account. Absent from an engine before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lumen_relay: Option<LumenRelay>,
    /// r24-tailscale (TAILSCALE.md): this computer on a tailnet. Absent when no Tailscale is seen here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tailscale: Option<TailnetState>,
    /// r24-tailscale: the relay is waiting: where its last try stopped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay_stage: Option<RelayStage>,
    /// r24-tailscale: the relay is waiting and something on this computer most likely stops it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach_hint: Option<ReachHint>,
}

string_enum!(
    /// Whether Lumen's relay can be used now: signed in to the account (`yes`), not signed in, or none in this build.
    LumenRelayReady { Yes = "yes", SignedOut = "signed-out", NotBuilt = "not-built", NotIncluded = "not-included" }
);

/// The Lumen Relay switch and where it stands (JOIN.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct LumenRelay {
    /// The person's switch (on unless she turned it off).
    pub on: bool,
    pub ready: LumenRelayReady,
    /// The account service's address, which is Lumen's relay, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

string_enum!(
    /// How the engine's host connection to its relay stands. `off`: the remote listener is off, so no connection is
    /// kept; `connecting`; `online` (devices can reach this computer through it); `waiting` to try again.
    RelayReach { Off = "off", Connecting = "connecting", Online = "online", Waiting = "waiting" }
);

string_enum!(
    /// Why the last try to reach the relay ended, as a fact for the UI to word.
    RelayProblem {
        /// Nothing answered at the address, or the connection broke.
        Unreachable = "unreachable",
        /// Something answered that is not a relay.
        NotARelay = "not-a-relay",
        /// The relay holds as many connections as it may.
        Full = "full",
        /// The relay did not take this computer's key, or refused its connections.
        Refused = "refused",
        /// Another engine with this computer's key took its place at the relay.
        Replaced = "replaced",
        /// No answer in time.
        Timeout = "timeout",
        /// R19-TICKET: Lumen's relay wants a ticket, this computer isn't signed in, and no signed-in computer of the
        /// set answered to vouch for it.
        NoTicket = "no-ticket",
        /// R19-TICKET: a signed-in computer of the set answered that her account doesn't include the relay.
        NotIncluded = "not-included",
    }
);

/// The engine's relay, when one is set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RelayState {
    /// As the pairing link's `r=` writes it: `relay.example`, `relay.example:8443` or `ws://127.0.0.1:47640`.
    pub address: String,
    /// This computer's host id at the relay (the link's `h=`).
    pub host_id: String,
    pub reach: RelayReach,
    /// `waiting`: why the last try ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<RelayProblem>,
    /// `waiting`: when the next try is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_at: Option<Time>,
    /// JOIN.md: this is Lumen's relay, in use because she is signed in (not an address she typed).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lumen: bool,
}

/// The port the remote listener takes when it is free.
pub const REMOTE_PORT: u16 = 47611;

// ---------------------------------------------------------------------------------------------
// Frames

/// `{"id": 7, "method": "thread.send", "params": {…}}`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RequestFrame {
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ErrorBody {
    pub code: ErrorCode,
    pub message: String,
}

/// `{"id": 7, "ok": {…}}` or `{"id": 7, "err": {…}}`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReplyFrame {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ok: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub err: Option<ErrorBody>,
}

/// `{"event": "shell", "seq": 412, "data": {…}}`
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventFrame {
    pub event: String,
    pub seq: u64,
    pub data: Value,
}

/// Any frame the engine sends.
#[derive(Debug, Clone, PartialEq)]
pub enum ServerFrame {
    Reply(ReplyFrame),
    Event(EventFrame),
}

impl ServerFrame {
    pub fn parse(text: &str) -> Result<ServerFrame, serde_json::Error> {
        #[derive(Deserialize)]
        struct Probe {
            #[serde(default)]
            event: Option<String>,
        }
        let probe: Probe = serde_json::from_str(text)?;
        if probe.event.is_some() {
            Ok(ServerFrame::Event(serde_json::from_str(text)?))
        } else {
            Ok(ServerFrame::Reply(serde_json::from_str(text)?))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Events

macro_rules! events {
    ($($wire:literal => $variant:ident($data:ident)),+ $(,)?) => {
        /// Every event, typed. `Unknown` keeps an event this version does not know. (A thread's shell is the largest
        /// and by far the most common, so nothing is boxed.)
        #[allow(clippy::large_enum_variant)]
        #[derive(Debug, Clone, PartialEq)]
        pub enum Event {
            $($variant($data),)+
            Unknown { event: String, data: Value },
        }

        impl Event {
            /// The event's name on the wire.
            pub fn name(&self) -> &str {
                match self { $(Event::$variant(_) => $wire,)+ Event::Unknown { event, .. } => event }
            }

            /// Reads an event from its name and data.
            pub fn from_parts(event: &str, data: Value) -> Result<Event, serde_json::Error> {
                Ok(match event {
                    $($wire => Event::$variant(serde_json::from_value(data)?),)+
                    _ => Event::Unknown { event: event.to_string(), data },
                })
            }

            pub fn data(&self) -> Value {
                match self {
                    $(Event::$variant(d) => serde_json::to_value(d).expect("event data serializes"),)+
                    Event::Unknown { data, .. } => data.clone(),
                }
            }

            /// Writes the whole frame, `{"event":…,"seq":…,"data":…}`, without an intermediate tree.
            pub fn to_frame_json(&self, seq: u64) -> String {
                #[derive(Serialize)]
                struct Out<'a, T: Serialize> { event: &'a str, seq: u64, data: &'a T }
                match self {
                    $(Event::$variant(d) => serde_json::to_string(&Out { event: $wire, seq, data: d }),)+
                    Event::Unknown { event, data } => serde_json::to_string(&Out { event, seq, data }),
                }.expect("event serializes")
            }

            /// The thread a thread event belongs to; `None` for list events.
            pub fn thread_id(&self) -> Option<&str> {
                match self {
                    Event::Entry(d) => Some(&d.thread_id),
                    Event::EntryText(d) => Some(&d.thread_id),
                    Event::PromptSuggestion(d) => Some(&d.thread_id),
                    Event::Step(d) => Some(&d.thread_id),
                    Event::StepOutput(d) => Some(&d.thread_id),
                    Event::Plan(d) => Some(&d.thread_id),
                    Event::Pending(d) => Some(&d.thread_id),
                    Event::PendingGone(d) => Some(&d.thread_id),
                    Event::Queue(d) => Some(&d.thread_id),
                    Event::Review(d) => Some(&d.thread_id),
                    Event::EntriesReset(d) => Some(&d.thread_id),
                    Event::Commands(d) => Some(&d.thread_id),
                    Event::Terminal(d) => Some(&d.terminal.thread_id),
                    Event::TerminalGone(d) => Some(&d.thread_id),
                    Event::TerminalOutput(d) => Some(&d.thread_id),
                    Event::PreviewChanged(d) => Some(&d.thread_id),
                    Event::PreviewAsk(d) => Some(&d.thread_id),
                    Event::Side(d) => Some(&d.thread_id),
                    Event::SideGone(d) => Some(&d.thread_id),
                    _ => None,
                }
            }
        }

        impl TryFrom<EventFrame> for Event {
            type Error = serde_json::Error;
            fn try_from(f: EventFrame) -> Result<Event, serde_json::Error> { Event::from_parts(&f.event, f.data) }
        }

        /// The event names, in the order PROTOCOL.md lists them.
        pub const EVENT_NAMES: &[&str] = &[$($wire),+];
    };
}

events! {
    "shell" => Shell(ShellEvent),
    "shell.gone" => ShellGone(GoneEvent),
    "project" => Project(ProjectEvent),
    "project.gone" => ProjectGone(GoneEvent),
    "machines" => Machines(MachinesEvent),
    "agents" => Agents(AgentsEvent),
    "usage" => Usage(UsageEvent),
    "entry" => Entry(EntryEvent),
    "entry.text" => EntryText(EntryTextEvent),
    "prompt.suggestion" => PromptSuggestion(PromptSuggestionEvent),
    "step" => Step(StepEvent),
    "step.output" => StepOutput(StepOutputEvent),
    "plan" => Plan(PlanEvent),
    "pending" => Pending(PendingEvent),
    "pending.gone" => PendingGone(PendingGoneEvent),
    "queue" => Queue(QueueEvent),
    "review" => Review(ReviewEvent),
    "alert" => Alert(AlertEvent),
    "alerts" => Alerts(AlertsEvent),
    "remote" => Remote(RemoteEvent),
    "entries.reset" => EntriesReset(EntriesResetEvent),
    "prompts" => Prompts(PromptsEvent),
    "commands" => Commands(CommandsEvent),
    "git" => Git(GitEvent),
    "settings" => Settings(SettingsEvent),
    "memory" => Memory(MemoryEvent),
    "terminal" => Terminal(TerminalEvent),
    "terminal.gone" => TerminalGone(TerminalGoneEvent),
    "terminal.output" => TerminalOutput(TerminalOutputEvent),
    "push" => Push(PushEvent),
    "account" => Account(AccountEvent),
    "preview.ws.message" => PreviewWsMessage(PreviewWsMessageEvent),
    "preview.ws.closed" => PreviewWsClosed(PreviewWsClosedEvent),
    "preview.changed" => PreviewChanged(PreviewChangedEvent),
    // BOTS.md
    "bot" => Bot(BotEvent),
    "bot.gone" => BotGone(GoneEvent),
    "bots" => Bots(BotsEvent),
    "bot.activity" => BotActivity(BotActivityEvent),
    "set" => Set(SetEvent),
    "update" => Update(UpdateEvent),
    "schedule" => Schedule(ScheduleEvent),
    "schedule.gone" => ScheduleGone(GoneEvent),
    "schedules.paused" => SchedulesPaused(SchedulesPausedEvent),
    // AGENTSETUP.md
    "agent.job" => AgentJob(AgentJobEvent),
    // TOOLS.md
    "mcp" => Mcp(McpEvent),
    // CLOUD.md
    "cloud" => Cloud(CloudEvent),
    "preview.ask" => PreviewAsk(PreviewAskEvent),
    "spend" => Spend(SpendEvent),
    // GITHUB.md
    "github" => Github(GithubEvent),
    // HEALTH.md
    "health.did" => HealthDid(HealthDidEvent),
    // CHANNELS.md
    "channels" => Channels(ChannelsEvent),
    "hook" => Hook(HookEvent),
    "hook.gone" => HookGone(GoneEvent),
    // PROJECTS.md
    "project.job" => ProjectJob(ProjectJobEvent),
    // PROTOCOL-2.md, "Side chats and second opinions"
    "side" => Side(SideEvent),
    "side.gone" => SideGone(SideGoneEvent),
    // IMPORT.md
    "import" => Import(ImportEvent),
    // THEMES.md
    "theme" => Theme(ThemeEvent),
    "theme.gone" => ThemeGone(GoneEvent),
    // R24-PETS.md
    "pet" => Pet(PetEvent),
    "pet.gone" => PetGone(PetGoneEvent),
    "pet.drawn" => PetDrawn(PetDrawnEvent),
    // ADDONS.md §4
    "addons" => Addons(AddonsEvent),
    "addon.badge" => AddonBadge(AddonBadgeEvent),
    "addon.usage" => AddonUsage(AddonUsageEvent),
    "addon.notify" => AddonNotify(AddonNotifyEvent),
    "addon.say" => AddonSay(AddonSayEvent),
    // LIVE.md (round 23): a computer's live threads, whole.
    "live" => Live(LiveEvent),
    // r27-computer (COMPUTER.md)
    "computer" => Computer(ComputerEvent),
    // r29-review (review_board.rs): a board read behind the kept one.
    "review.board" => ReviewBoard(ReviewBoardEvent),
}

/// `remote`: sent to local connections that have called `sync`, whenever the remote state changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct RemoteEvent {
    pub remote: RemoteState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ShellEvent {
    pub thread: ThreadShell,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct GoneEvent {
    pub id: Id,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ProjectEvent {
    pub project: Project,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MachinesEvent {
    pub machines: Vec<Machine>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct AgentsEvent {
    pub agents: Vec<Agent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UsageEvent {
    pub usage: Vec<Usage>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct EntryEvent {
    pub thread_id: Id,
    pub entry: Entry,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PromptSuggestionEvent {
    pub thread_id: Id,
    pub entry_id: Id,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct EntryTextEvent {
    pub thread_id: Id,
    pub entry_id: Id,
    pub append: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct StepEvent {
    pub thread_id: Id,
    pub entry_id: Id,
    pub step: Step,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct StepOutputEvent {
    pub thread_id: Id,
    pub entry_id: Id,
    pub step_id: Id,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PlanEvent {
    pub thread_id: Id,
    pub entry_id: Id,
    pub plan: Vec<PlanRow>,
    /// Round 24 (lane reply): the reply's `planAt`, so a device that hears the plan live draws it where it began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_at: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PendingEvent {
    pub thread_id: Id,
    pub pending: Pending,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PendingGoneEvent {
    pub thread_id: Id,
    pub id: Id,
    pub outcome: PendingOutcome,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct QueueEvent {
    pub thread_id: Id,
    pub queue: Vec<QueuedMessage>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ReviewEvent {
    pub thread_id: Id,
}

// ---------------------------------------------------------------------------------------------
// engine.json

/// What the engine writes to `engine.json` in its data folder while it listens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineFile {
    pub port: u16,
    pub token: String,
    pub pid: u32,
    pub version: String,
    pub protocol: u32,
}

/// The engine's own folder: `LUMEN_COMMUNITY_HOME`, or the platform's application data folder plus
/// `LumenCommunity`.
pub fn data_dir() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    if let Some(home) = std::env::var_os("LUMEN_COMMUNITY_HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(home));
    }
    let base: Option<PathBuf> = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library").join("Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
    };
    base.map(|b| b.join("LumenCommunity"))
}
