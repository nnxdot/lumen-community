//! Lumi and bots (`docs/BOTS.md`): agents the person makes on a computer, each with a name, a face, a standing brief,
//! an access level for what it does by itself, a spending guard, its own conversations and a memory folder; Lumen's
//! own tools for them; watching threads and the agents' limits.

use serde::{Deserialize, Serialize};

use crate::*;

/// The feature name an engine with bots sends in `EngineInfo.features`.
pub const FEATURE_BOTS: &str = "bots";

/// The most bots one computer keeps.
pub const BOTS_CAP: usize = 20;
/// The most characters a bot's name holds.
pub const BOT_NAME_CHARS: usize = 40;
/// The most characters a bot's standing brief holds.
pub const BOT_BRIEF_CHARS: usize = 8_000;
/// The highest caps the person may set: runs an hour and runs a day.
pub const BOT_CAP_HOUR_MAX: u32 = 120;
pub const BOT_CAP_DAY_MAX: u32 = 1_000;
/// How many other bots one job may ask, at most (as Lumen's `ask_bot`).
pub const BOT_ASKS_PER_JOB: u32 = 3;
/// The tool calls one job may make, at most.
pub const BOT_CALLS_PER_JOB: u32 = 200;
/// The activity rows kept per bot; older ones are deleted.
pub const BOT_ACTIVITY_CAP: usize = 2_000;
/// Earlier conversations a bot keeps; the oldest is deleted past it.
pub const BOT_EARLIER_CAP: usize = 20;

/// A bot's face: a colour and initials, or a picture the person picked (an attachment's id).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotFace {
    /// Stable Winkfold Blots expression. Absent on bots from older engines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blot: Option<String>,
    /// `#rrggbb`.
    pub color: String,
    /// One or two letters.
    pub initials: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<Id>,
}

/// The spending guard: a bot starts at most this many jobs in any hour and in any day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotCaps {
    pub hour: u32,
    pub day: u32,
}

impl Default for BotCaps {
    fn default() -> Self {
        BotCaps { hour: 10, day: 60 }
    }
}

string_enum!(
    /// Which threads a bot watches.
    WatchScope { None = "none", All = "all", Projects = "projects", Threads = "threads" }
);

/// What a bot watches and tells the person of. Driven by the engine's own events: no job runs to watch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotWatch {
    pub scope: WatchScope,
    /// projects: the projects whose threads it watches.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub project_ids: Vec<Id>,
    /// threads: the threads it watches.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub thread_ids: Vec<Id>,
    /// A thread asks for the person (a request or a question).
    pub needs: bool,
    /// A run fails.
    pub fails: bool,
    /// A run ends done (with changes to review or none).
    pub finishes: bool,
    /// The agents' limits: says so when a window's use reaches this percent (1 to 100). Absent: not watched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_pct: Option<u32>,
}

impl Default for BotWatch {
    fn default() -> Self {
        BotWatch {
            scope: WatchScope::None,
            project_ids: vec![],
            thread_ids: vec![],
            needs: true,
            fails: true,
            finishes: false,
            limit_pct: None,
        }
    }
}

/// A bot, as every client sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Bot {
    pub id: Id,
    pub name: String,
    pub face: BotFace,
    /// What it runs on: one of this computer's agents.
    pub agent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Who it is and how it talks, in the person's words.
    pub brief: String,
    /// Its level for what it does by itself, with Lumen's tools and in its own runs. Never above the person's own.
    pub access: Access,
    pub caps: BotCaps,
    /// Off: it runs nothing and watches nothing.
    pub on: bool,
    pub watch: BotWatch,
    /// Its conversation now: a thread of its own, never listed with the person's threads.
    pub thread_id: Id,
    /// Its earlier conversations, newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<Id>,
    /// Made by Lumen the first time Bots was opened.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lumi: bool,
    pub created_at: Time,
    pub order: i64,
    /// Its conversation's state now.
    pub run: RunState,
    /// Jobs started in the last hour and the last day, for the guard.
    pub runs_hour: u32,
    pub runs_day: u32,
    /// What it is waiting on in its conversation (a request or a question), when it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_id: Option<Id>,
    /// Its conversation has lines the person has not seen (a watched thread, an answer).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unread: bool,
    /// Round 9: the last thing said in its conversation now, for the chat list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<BotLast>,
    /// Round 9: how it answers (quick answers, the model for each job, "working on it", when it is stuck).
    #[serde(default, skip_serializing_if = "BotTalk::is_default")]
    pub talk: BotTalk,
    /// Round 9: a job asks the person for a secret now (`request_secret`); answered with `bot.secret`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secret: Option<BotSecretAsk>,
    /// Round 9: how many lines and answers came while nobody had its conversation open (with `unread`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread_count: Option<u32>,
    /// Round 9: its job has shown no progress since this time, for longer than its `talk.stuckAfter`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stuck_since: Option<Time>,
}

string_enum!(
    /// Who said a bot's last thing: the person, the bot, or a line it wrote for what it watches.
    BotLastBy { You = "you", Bot = "bot", Line = "line" }
);

/// The last thing said in a bot's conversation, on one line, at most 200 characters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotLast {
    pub text: String,
    pub at: Time,
    pub by: BotLastBy,
}

/// The most minutes a job may go without progress before the bot says it is stuck, and the fewest.
pub const BOT_STUCK_MIN: u32 = 1;
pub const BOT_STUCK_MAX: u32 = 60;

/// How a bot answers. Defaults: quick answers off, the model picked for each job off, "working on it" on, stuck after
/// five minutes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase", default)]
pub struct BotTalk {
    /// Answer at once: a chat message that needs no work is answered on the agent's lightest model with no Lumen
    /// tools, in 90 seconds at most; it hands over to a full job when it needs the computer.
    pub quick: bool,
    /// Pick the model for each job: chatter on the agent's lightest model, research and long talks on its most
    /// capable, the rest on the bot's own.
    pub pick_model: bool,
    /// Say "Working on it" when a job has said nothing for 10 seconds.
    pub say_working: bool,
    /// Minutes without progress before it says the job is stuck (1 to 60); three times this and the job is stopped.
    pub stuck_after: u32,
    /// TOOLS.md (BOTS-64): "Let <name> use Lumen" is off: its jobs get none of Lumen's tools but its own
    /// `request_secret`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lumen_off: bool,
    /// r22-reach (REACH.md): "Let <name> reach your other computers". Read only unless she says otherwise.
    #[serde(default = "BotReach::read", skip_serializing_if = "BotReach::is_read")]
    pub reach_others: BotReach,
}

impl BotTalk {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl Default for BotTalk {
    fn default() -> Self {
        BotTalk { quick: false, pick_model: false, say_working: true, stuck_after: 5, lumen_off: false, reach_others: BotReach::Read }
    }
}

/// What a job asks the person for: a secret by name (an environment variable's), and what it is for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotSecretAsk {
    pub id: Id,
    pub name: String,
    pub purpose: String,
}

/// Every bot and the one switch over them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotsState {
    pub bots: Vec<Bot>,
    /// Pause all bots: nothing runs and nothing is watched until turned off.
    pub paused: bool,
}

string_enum!(
    /// How a job began: the person in its chat, a mention in a thread, or another bot asking; CHANNELS.md: the person
    /// on Telegram, Discord or Slack (`channel`), a webhook (`hook`), a schedule (`schedule`).
    BotJobKind { Chat = "chat", Mention = "mention", Asked = "asked", Channel = "channel", Hook = "hook", Schedule = "schedule" }
);

string_enum!(
    /// What came of a tool call.
    ToolOutcome { Ok = "ok", Refused = "refused", Failed = "failed" }
);

string_enum!(
    /// Why a call was refused, as a fact the UI words. `level`: the bot's access level does not allow it; `above`:
    /// the thread is at a higher level than the bot; `not-asked`: asking another bot when the person did not ask for it
    /// in this job; `onward`: a bot that was asked may not ask another; `asks-used`: three asks a job; `calls-used`: the
    /// job's tool calls are used up; `busy`: the other bot is working; `off`: it is off or bots are paused; `cap`: its
    /// guard is reached; `not-found`; `bad`: the call's arguments do not read; `not-started`: answering what waits in a
    /// thread the bot did not start itself (BOTS-65).
    ToolRefusal {
        Level = "level", Above = "above", NotAsked = "not-asked", Onward = "onward", AsksUsed = "asks-used",
        CallsUsed = "calls-used", Busy = "busy", Off = "off", Cap = "cap", NotFound = "not-found", Bad = "bad",
        NotStarted = "not-started",
        /// r22-reach: she denied the reach, or allowed reading only; the other computer can't be reached now.
        Denied = "denied", Unreachable = "unreachable",
        /// r27-computer: an app she never lets agents use, or a password field.
        Never = "never",
    }
);

/// One tool call a bot made: listed in its job and in its activity log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotActivity {
    pub id: Id,
    pub bot_id: Id,
    pub at: Time,
    /// The tool's name: `list_threads`, `read_thread`, `ask_thread`, `spawn_agent`, `list_inbox`, `answer_inbox`,
    /// `ask_bot`, `tell`.
    pub tool: String,
    pub outcome: ToolOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<ToolRefusal>,
    /// The job: its conversation and the reply it is in.
    pub job_thread_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_entry_id: Option<Id>,
    pub kind: BotJobKind,
    /// The thread the call was about, when it was about one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    /// The call's arguments on one line, at most 300 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<String>,
    /// r13-bots: what the row is; absent is `call`, a tool call as before. A row that is not a call still fills the
    /// fields above (its `tool` is `tell`, `job`, `saw` or `set`), so an app before it lists it as a call.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<BotActivityWhat>,
    /// r13-bots: the job a call was made in, and a job's own row: one id for the job (never its token).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_id: Option<Id>,
    /// r13-bots, `told`: the line it wrote in its chat. `saw`: the change it saw and kept to itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<BotNote>,
    /// r13-bots, `job`: what began it, on one line (at most 200 characters).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// r13-bots, `job`: how long it took, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms: Option<i64>,
    /// r13-bots, `job`: the agent it ran on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// r13-bots, `job`: what its agent said it cost, where it said money.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usd: Option<f64>,
    /// r13-bots, `job`: the tokens its agent said it used, where it said them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
    /// r13-bots, `job`: how many of Lumen's tools it called.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calls: Option<u32>,
    /// r13-bots, `job`: it was stopped (by the person, or after no progress).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<bool>,
    /// r13-bots, `set`: what the person changed in its settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<BotSetChange>,
}

string_enum!(
    /// r13-bots: what a row of a bot's activity is. `call`: one of Lumen's tools; `told`: a line it wrote in its chat
    /// about a watched thread or a limit; `job`: a job ended (the calls with its `jobId` were made in it); `saw`: a
    /// change in a watched thread it did not tell of (what it tells of is off); `set`: the person changed its settings.
    BotActivityWhat { Call = "call", Told = "told", Job = "job", Saw = "saw", Set = "set" }
);

string_enum!(
    /// r13-bots: which of a bot's settings changed.
    BotSetField { On = "on", Agent = "agent", Model = "model", Access = "access", Watch = "watch", Caps = "caps" }
);

/// r13-bots: one change to a bot's settings, as raw values the UI words (`on`: `true` or `false`; `agent`: its id;
/// `model`: its id, empty for the agent's own; `access`: the level's id; `watch`: the scope's id, with a project's
/// or a thread's ids after a colon and commas; `caps`: `<hour>/<day>`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotSetChange {
    pub field: BotSetField,
    pub from: String,
    pub to: String,
}

string_enum!(
    /// What a bot's note is: in a thread, `answer` (its answer to a mention); in its own chat, `needs`, `failed`,
    /// `finished` (a watched thread), `limit` (an agent's limit reached the threshold), `asked` (another bot asked it).
    /// Round 9: `parts` (under an answer: the threads it spoke of, its sources, the pictures it sent back), `working`
    /// (a job said nothing for 10 seconds), `stuck` (a job showed no progress for its `stuckAfter`), `stopped` (a job
    /// with no progress for three times that was stopped), `secret` (the person gave or declined a secret it asked for).
    /// Round 9, lane voice: `call` (a call with the bot ended: what was said in it is the conversation's entries from
    /// `since` to this line).
    BotNoteKind {
        Answer = "answer", Needs = "needs", Failed = "failed", Finished = "finished", Limit = "limit", Asked = "asked",
        Parts = "parts", Working = "working", Stuck = "stuck", Stopped = "stopped", Secret = "secret",
        /// CHANNELS.md: a line about a channel (an answer it could not post there, a request sent there, bound).
        Channel = "channel",
        Call = "call",
    }
);

/// A source an answer relied on: its address and its title.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotSource {
    pub url: String,
    pub title: String,
}

/// What a `bot-note` or `bot-watch` notice carries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotNote {
    pub bot_id: Id,
    pub kind: BotNoteKind,
    /// The thread it is about (needs, failed, finished); answer: the bot's conversation the answer is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    /// The thread's title then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// answer: the bot's answer (at most 4,000 characters); failed: the failing line; asked: what was asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// limit: whose limit; asked: the bot that asked (its id).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_bot: Option<Id>,
    /// limit: the window and how much of it is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<UsageWindowName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pct: Option<u32>,
    /// parts: the threads the answer spoke of (at most five), its sources (at most five) and the pictures it sent back
    /// (at most four, each an attachment).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<Id>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<BotSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<Attachment>,
    /// parts: the answer it is under. stuck: minutes without progress.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u32>,
    /// call: when the call began, and how long it lasted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<Time>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u32>,
}

// ---------------------------------------------------------------------------------------------
// Methods

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotsGetParams {
    /// Only read: Lumi is not made by it (a thread's `@` list).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub peek: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotPutParams {
    /// Absent: a new bot (`name` and `agentId` are then needed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<BotFace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    /// `""` goes back to the agent's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brief: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<Access>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caps: Option<BotCaps>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watch: Option<BotWatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<i64>,
    /// Round 9.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talk: Option<BotTalk>,
}

/// `bot.search`: words in a bot's conversations (now and earlier) and its memory folder; every bot's without `id`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotSearchParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    pub query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// One place the words were found: a message in a conversation (`threadId`, `entryId`) or a memory file (`file`, its
/// path inside the memory folder).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotSearchHit {
    pub bot_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    pub at: Time,
    /// The words around what was found, on one line.
    pub snippet: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotSearchReply {
    pub hits: Vec<BotSearchHit>,
}

/// `bot.secret`: the person's answer to a job's `request_secret`. `value` absent: declined.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotSecretParams {
    pub id: Id,
    pub ask_id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotReply {
    pub bot: Bot,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotsPauseParams {
    pub paused: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotSendParams {
    pub id: Id,
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Id>,
}

/// `bot.say` (round 9, lane voice): what she said out loud in a call with the bot, as `bot.send` with no attachments.
/// The job is told it is read aloud, and answers in short spoken sentences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotSayParams {
    pub id: Id,
    pub text: String,
}

/// `bot.call` (round 9, lane voice): a call with the bot has ended. `since` is when it began (at most a day ago, not
/// in the future); the engine writes one `call` line in the bot's chat with how long it lasted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotCallParams {
    pub id: Id,
    pub since: Time,
}

string_enum!(
    /// Why a job did not start: the bot is off, bots are paused, its guard is reached for the hour or the day, it is
    /// working already, or its agent cannot run.
    BotRefusal { Off = "off", Paused = "paused", Hour = "hour", Day = "day", Busy = "busy", Agent = "agent" }
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotSendReply {
    /// The job started. When false, `refused` says why and nothing was added.
    pub started: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<BotRefusal>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotMentionParams {
    /// Root bot answer in this same conversation, for a nested reply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aside: Option<Id>,
    pub bot_id: Id,
    /// The thread the person mentioned it in.
    pub thread_id: Id,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotActivityParams {
    pub id: Id,
    /// Older than this time; absent: the newest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Time>,
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotActivityReply {
    /// Newest first.
    pub activity: Vec<BotActivity>,
    pub more: bool,
}

// ---------------------------------------------------------------------------------------------
// Events

/// `bot`: a bot is new or changed (its settings, its conversation's state, its guard's counts).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotEvent {
    pub bot: Bot,
}

/// `bots`: the whole list and the switch, after Pause all and when Lumi is first made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotsEvent {
    pub bots: BotsState,
}

/// `bot.activity`: a bot made a tool call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotActivityEvent {
    pub activity: BotActivity,
}
