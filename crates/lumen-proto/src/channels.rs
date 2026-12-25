//! A bot outside the app (`docs/CHANNELS.md`, round 9 lane channels): Telegram, her own Discord bot and Slack, each
//! bound to the owner's own account there by a code she types; requests allowed from Telegram or Discord; webhooks that
//! start a bot's job or a schedule; and the repositories a bot may work on.

use serde::{Deserialize, Serialize};

use crate::*;

/// `EngineInfo.features`: a bot can be reached on Telegram, Discord and Slack.
pub const FEATURE_CHANNELS: &str = "bot-channels";
/// `EngineInfo.features`: webhooks (`hook.*`) and schedules started by one (`hook`, `ci`).
pub const FEATURE_HOOKS: &str = "hooks";
/// `EngineInfo.features`: a bot works on the person's repositories (`bot.repos`).
pub const FEATURE_BOT_REPOS: &str = "bot-repos";
/// `EngineInfo.features`: schedules that run a bot, and bots' and agents' schedules beside hers.
pub const FEATURE_BOT_SCHEDULES: &str = "bot-schedules";

/// A binding code lasts this long.
pub const CHANNEL_CODE_MS: Time = 10 * 60 * 1000;
/// Wrong codes sent while one waits void it.
pub const CHANNEL_CODE_TRIES: u32 = 5;
/// Calls of one webhook an hour, at most and by default.
pub const HOOK_PER_HOUR_MOST: u32 = 120;
pub const HOOK_PER_HOUR_DEFAULT: u32 = 20;
/// The most webhooks a computer keeps.
pub const HOOKS_MOST: usize = 50;
/// The most of a webhook's body a job is given.
pub const HOOK_BODY_CHARS: usize = 20_000;
/// The most repositories a bot works on.
pub const BOT_REPOS_MOST: usize = 20;

string_enum!(
    /// Where a bot is reached outside the app.
    ChannelKind { Telegram = "telegram", Discord = "discord", Slack = "slack" }
);

string_enum!(
    /// A channel now: `off`; `connecting` (to the service); `binding` (connected, waiting for the owner's code);
    /// `ready` (answers its owner); `failed` (`problem` says why).
    ChannelState { Off = "off", Connecting = "connecting", Binding = "binding", Ready = "ready", Failed = "failed" }
);

/// The one account on the service the bot answers: its id there (never a name, which changes hands) and how the
/// service named it when it was bound.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ChannelOwner {
    pub id: String,
    pub name: String,
    pub at: Time,
}

/// One of a bot's channels, as every client sees it. Its token is never sent: `token` says one is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotChannel {
    pub kind: ChannelKind,
    pub on: bool,
    /// A token is kept in the system's keystore.
    pub token: bool,
    /// Slack: its app-level token (Socket Mode) is kept too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub app_token: bool,
    pub state: ChannelState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// The bot's own name there, as the service gave it (`@lumi_helper_bot`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<ChannelOwner>,
    /// r17-terms: the account that sent the right code, waiting for her yes on one of her own devices (`channel.put`
    /// with `confirm`) before it is the owner. Until then it starts nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claim: Option<ChannelOwner>,
    /// While binding: the code she sends the bot there, and until when it works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_until: Option<Time>,
    /// What a job asked from here may do: at most the bot's own level, never Full access. Plan at first.
    pub access: Access,
    /// Telegram and Discord: a thread's request is sent here to be allowed or denied (off at first).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub approvals: bool,
    /// Why the bot's name or face could not be set there, the last time it was tried.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// A bot's channels: one row per kind it has set up; `keystore` false where this computer can keep no token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotChannels {
    pub bot_id: Id,
    pub channels: Vec<BotChannel>,
    pub keystore: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ChannelGetParams {
    pub bot_id: Id,
}

/// `channel.put`: sets a channel up or changes it. `token` and `appToken` are kept in the keystore and never sent
/// back; `bind` makes a new code (and forgets the owner bound before); `unbind` forgets the owner.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ChannelPutParams {
    pub bot_id: Id,
    pub kind: ChannelKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<Access>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approvals: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bind: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unbind: Option<bool>,
    /// r17-terms: her answer to `claim`: `true` makes that account the owner; `false` forgets it and makes a new code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirm: Option<bool>,
}

impl Default for ChannelKind {
    fn default() -> Self {
        ChannelKind::Telegram
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ChannelRemoveParams {
    pub bot_id: Id,
    pub kind: ChannelKind,
}

/// `channels`: a bot's channels changed (their settings, their state, the owner bound).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ChannelsEvent {
    pub channels: BotChannels,
}

/// A webhook: an address on this computer with a secret in it. Called, it starts a bot's job (with `text` and the
/// body as data) or its schedule's run. Its secret is shown once, when it is made or given a new address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Hook {
    pub id: Id,
    pub name: String,
    /// The bot whose job it starts; or
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_id: Option<Id>,
    /// the schedule whose run it starts (`when.kind` `hook` or `ci`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedule_id: Option<Id>,
    /// A bot's: what to do when it is called.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// A bot's: what its job may do, at most the bot's own level. Plan at first.
    pub access: Access,
    pub on: bool,
    pub per_hour: u32,
    /// Only a call whose body says CI failed starts it, once a commit.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ci: bool,
    pub created_at: Time,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_at: Option<Time>,
    pub count: u32,
    /// Calls turned away in the last hour (over `perHour`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub refused: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HookListReply {
    pub hooks: Vec<Hook>,
    /// `http://127.0.0.1:<port>` while the hooks' listener runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HookCreateParams {
    pub name: String,
    pub bot_id: Id,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<Access>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_hour: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HookUpdateParams {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<Access>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per_hour: Option<u32>,
    /// A new secret: the old address stops working, and the new one is in the reply, once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_address: Option<bool>,
}

/// A webhook made or changed; `url` (with its secret) only when it was made or given a new address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HookReply {
    pub hook: Hook,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct HookEvent {
    pub hook: Hook,
}

/// `bot.repos`: the projects (git repositories) a bot may work on; without `repos`, read them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotReposParams {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repos: Option<Vec<Id>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BotReposReply {
    pub repos: Vec<Id>,
    /// The branch prefix its branches take (`lumi/`).
    pub prefix: String,
}
