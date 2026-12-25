//! A bot outside the app (`docs/CHANNELS.md`): Telegram, her own Discord bot and Slack.
//!
//! - **Set up** in the bot's Settings with a token each, kept in the system's keystore (`tools::keystore`, the store
//!   lane mcp made for MCP secrets): never a file, never the database, never sent to a device again.
//! - **Who may talk to it.** Only the owner's own account on that service, bound once by a code she sends the bot
//!   there in a direct message. Everyone else gets one polite refusal, once, and nothing more. Her words are given to
//!   the job as hers; nothing anyone else wrote ever reaches a job.
//! - **What a job from a channel may do:** the lower of the bot's level and the channel's (Plan at first, never Full
//!   access), judged by the one guard every tool call meets (`tools/`).
//! - **The answer** is streamed there: one message, edited as it grows, at most every 1.5 s, under the bot's name.
//! - **Its name and face** are set on the service when the bot is saved, where the service lets a bot set them.
//! - **Requests from a thread** may be allowed or denied from Telegram or Discord (`asks.rs`), off at first.
//!
//! A channel holds a connection only while it is on: Telegram's long poll, Discord's Gateway (with the heartbeat
//! Discord requires), Slack's Socket Mode. Nothing runs for a channel that is off.

pub mod http;
mod asks;
mod discord;
mod face;
mod slack;
mod telegram;

use std::{collections::HashMap, sync::Arc, time::Duration};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::oneshot;

pub use http::Services;

use super::{Start, lower, note};
use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    tools::keystore,
    util::{cap_chars, now_ms},
};

/// How often a streamed answer is edited, at most.
const STREAM_EVERY: Duration = Duration::from_millis(1500);
/// Stranger accounts told once that the bot is private, kept per channel.
const REFUSED_KEPT: usize = 1000;

/// One of a bot's channels as kept (its token is in the keystore, never here).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChanRec {
    pub bot_id: Id,
    pub kind: ChannelKind,
    pub on: bool,
    pub access: Access,
    #[serde(default)]
    pub approvals: bool,
    #[serde(default)]
    pub owner: Option<ChannelOwner>,
    /// r17-terms: who sent the right code, and the direct message it came in, until she says it is her.
    #[serde(default)]
    pub claim: Option<ChannelOwner>,
    #[serde(default)]
    pub claim_chat: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub code_until: Option<Time>,
    #[serde(default)]
    pub tries: u32,
    #[serde(default)]
    pub handle: Option<String>,
    /// The bot's own account id there (to know a mention of it, and never answer itself).
    #[serde(default)]
    pub me: Option<String>,
    #[serde(default)]
    pub refused: Vec<String>,
    /// Telegram: the next update to ask for.
    #[serde(default)]
    pub offset: i64,
    #[serde(default)]
    pub profile: Option<String>,
    /// What was last set there as its name and face.
    #[serde(default)]
    pub pushed: String,
    /// Discord: the servers it is in (where its nickname is set).
    #[serde(default)]
    pub guilds: Vec<String>,
    /// A token (and Slack's app-level token) is kept in the keystore.
    #[serde(default)]
    pub has_token: bool,
    #[serde(default)]
    pub has_app: bool,
}

/// A channel's live connection.
pub(crate) struct Live {
    pub era: u64,
    pub state: ChannelState,
    pub problem: Option<String>,
    pub token: String,
    pub app_token: String,
    pub task: Option<tokio::task::AbortHandle>,
}

#[derive(Default)]
pub(crate) struct ChanSt {
    pub recs: Vec<ChanRec>,
    pub live: HashMap<(Id, ChannelKind), Live>,
    pub services: Services,
    pub asks: asks::Asks,
    era: u64,
    loaded: bool,
}

impl ChanSt {
    /// Where each service is; stand-ins only when the engine runs the fake agent (tests and checkers).
    pub fn new(mut services: Services, fake_agent: bool) -> ChanSt {
        services.standins_only |= fake_agent;
        ChanSt { services, ..ChanSt::default() }
    }
    pub(crate) fn rec(&self, bot: &str, kind: ChannelKind) -> Option<&ChanRec> {
        self.recs.iter().find(|r| r.bot_id == bot && r.kind == kind)
    }
    pub(crate) fn rec_mut(&mut self, bot: &str, kind: ChannelKind) -> Option<&mut ChanRec> {
        self.recs.iter_mut().find(|r| r.bot_id == bot && r.kind == kind)
    }
}

/// The keystore's account for a channel's token.
fn account(bot: &str, kind: ChannelKind, app: bool) -> String {
    format!("bot/{bot}/{}{}", kind.as_str(), if app { "-app" } else { "" })
}

/// What the service calls itself, in words.
pub(crate) fn place(kind: ChannelKind) -> &'static str {
    match kind {
        ChannelKind::Telegram => "Telegram",
        ChannelKind::Discord => "Discord",
        ChannelKind::Slack => "Slack",
        ChannelKind::Unknown => "there",
    }
}

/// Where a message came from and where its answer goes.
#[derive(Debug, Clone, Default)]
pub(crate) struct Place {
    pub chat: String,
    /// The message it answers.
    pub reply_to: Option<String>,
    /// Slack: the thread it is in.
    pub thread: Option<String>,
}

/// A message posted there, to edit.
#[derive(Debug, Clone, Default)]
pub(crate) struct Posted {
    pub chat: String,
    pub id: String,
}

/// A message a channel heard, as the service vouches for its sender: `user` is the sender's account id there.
#[derive(Debug, Clone, Default)]
pub(crate) struct Heard {
    pub user: String,
    pub name: String,
    /// A direct message (not a group, a server's channel or a Slack channel).
    pub private: bool,
    /// The bot was named in it (a mention), or it is private.
    pub to_me: bool,
    pub text: String,
    pub place: Place,
}

/// A button on a message (an approval's Allow and Deny).
#[derive(Debug, Clone)]
pub(crate) struct Button {
    pub label: &'static str,
    pub data: String,
    pub danger: bool,
}

/// The most characters one message there holds.
fn most(kind: ChannelKind) -> usize {
    match kind {
        ChannelKind::Discord => 1990,
        ChannelKind::Telegram => 4000,
        _ => 3900,
    }
}

/// A text cut into messages of at most `n` characters, at a line where it can.
fn pieces(text: &str, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest: &str = text;
    while rest.chars().count() > n {
        let cut = rest.char_indices().nth(n).map(|(i, _)| i).unwrap_or(rest.len());
        let at = rest[..cut].rfind('\n').filter(|i| *i > cut / 2).unwrap_or(cut);
        out.push(rest[..at].trim_end().to_string());
        rest = rest[at..].trim_start_matches('\n');
    }
    if !rest.trim().is_empty() || out.is_empty() {
        out.push(rest.to_string());
    }
    out
}

/// A streamed answer's words so far: without the lines an answer ends with (`LUMEN-THREAD:` …), which the engine
/// takes out at its end.
pub(crate) fn shown_so_far(text: &str) -> String {
    text.lines().filter(|l| !l.trim_start().starts_with("LUMEN-")).collect::<Vec<_>>().join("\n").trim().to_string()
}

/// Reads a method's params.
pub(crate) fn from<T: serde::de::DeserializeOwned>(p: Value) -> ApiResult<T> {
    serde_json::from_value(p).map_err(|e| ApiError::bad(e.to_string()))
}

/// Two secrets compared in time that does not depend on where they differ.
pub(crate) fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// A new binding code: six digits.
fn new_code() -> String {
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).expect("random");
    format!("{:06}", u32::from_le_bytes(b) % 1_000_000)
}

/// Whether a message is the binding code (alone, or after Telegram's `/start`).
fn is_code(text: &str, code: &str) -> bool {
    let t = text.trim();
    let t = t.strip_prefix("/start").map(str::trim).unwrap_or(t);
    let t: String = t.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    same(t.as_bytes(), code.as_bytes())
}

fn looks_like_code(text: &str) -> bool {
    let t = text.trim();
    let t = t.strip_prefix("/start").map(str::trim).unwrap_or(t);
    let digits: String = t.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    (4..=10).contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_digit())
}

impl Engine {
    fn put_chan(&self, r: &ChanRec) {
        let (b, k, json) = (r.bot_id.clone(), r.kind.as_str(), serde_json::to_string(r).expect("serializes"));
        self.store.write(move |db| {
            db.prepare_cached(
                "INSERT INTO bot_channels(bot_id, kind, json) VALUES(?1, ?2, ?3) \
                 ON CONFLICT(bot_id, kind) DO UPDATE SET json=excluded.json",
            )?
            .execute(rusqlite::params![b, k, json])?;
            Ok(())
        });
    }

    /// Opens the channels' table, the webhooks' and the bots' repositories, and connects every channel that is on.
    pub(crate) async fn load_channels(self: &Arc<Self>) {
        let rows = self
            .store
            .read(|db| {
                db.execute_batch(
                    "CREATE TABLE IF NOT EXISTS bot_channels(bot_id TEXT NOT NULL, kind TEXT NOT NULL, json TEXT NOT NULL, PRIMARY KEY(bot_id, kind));",
                )?;
                let mut q = db.prepare("SELECT json FROM bot_channels")?;
                let rows: Vec<String> = q.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
                Ok(rows)
            })
            .await
            .unwrap_or_default();
        let ons: Vec<(Id, ChannelKind)> = {
            let mut st = self.lock();
            st.channels.recs = rows.iter().filter_map(|j| serde_json::from_str(j).ok()).collect();
            st.channels.loaded = true;
            st.channels.recs.iter().filter(|r| r.on).map(|r| (r.bot_id.clone(), r.kind)).collect()
        };
        self.load_hooks().await;
        self.load_repos().await;
        for (b, k) in ons {
            self.channel_connect(&b, k);
        }
    }

    /// A bot's channels as clients see them.
    pub(crate) fn channels_view(&self, st: &State, bot_id: &str) -> BotChannels {
        let channels = st
            .channels
            .recs
            .iter()
            .filter(|r| r.bot_id == bot_id)
            .map(|r| {
                let live = st.channels.live.get(&(r.bot_id.clone(), r.kind));
                let state = match live {
                    _ if !r.on => ChannelState::Off,
                    Some(l) => l.state,
                    None => ChannelState::Connecting,
                };
                let binding = state == ChannelState::Binding || (state == ChannelState::Ready && r.owner.is_none());
                BotChannel {
                    kind: r.kind,
                    on: r.on,
                    token: r.has_token,
                    app_token: r.kind == ChannelKind::Slack && r.has_app,
                    state: if binding { ChannelState::Binding } else { state },
                    problem: live.and_then(|l| l.problem.clone()).filter(|_| r.on),
                    handle: r.handle.clone(),
                    owner: r.owner.clone(),
                    claim: r.claim.clone(),
                    code: r.code.clone().filter(|_| r.code_until.is_some_and(|u| u > now_ms())),
                    code_until: r.code_until.filter(|u| *u > now_ms() && r.code.is_some()),
                    access: r.access,
                    approvals: r.approvals,
                    profile: r.profile.clone(),
                }
            })
            .collect();
        BotChannels { bot_id: bot_id.to_string(), channels, keystore: keystore::available() }
    }

    fn channels_changed(&self, st: &mut State, bot_id: &str) {
        let channels = self.channels_view(st, bot_id);
        st.emit(Event::Channels(ChannelsEvent { channels }));
    }

    /// The channels', webhooks' and repositories' methods; `None` for any other.
    pub(crate) async fn channels_call(self: &Arc<Self>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        let to = |v: ApiResult<BotChannels>| v.map(|c| serde_json::to_value(c).expect("serializes"));
        Some(match method {
            ChannelLumi::NAME => self.lumi_settings(p).await,
            ChannelGet::NAME => to(from(p).and_then(|q: ChannelGetParams| {
                let st = self.lock();
                st.bots.rec(&q.bot_id).ok_or_else(|| ApiError::not_found("no such bot"))?;
                Ok(self.channels_view(&st, &q.bot_id))
            })),
            ChannelPut::NAME => to(match from(p) {
                Ok(q) => self.channel_put(q),
                Err(e) => Err(e),
            }),
            ChannelRemove::NAME => to(from(p).and_then(|q: ChannelRemoveParams| self.channel_remove(&q.bot_id, q.kind))),
            _ => return self.hooks_call(method, p).await,
        })
    }

    fn channel_put(self: &Arc<Self>, q: ChannelPutParams) -> ApiResult<BotChannels> {
        if q.kind == ChannelKind::Unknown {
            return Err(ApiError::bad("a channel is telegram, discord or slack"));
        }
        let bot_access = self.lock().bots.rec(&q.bot_id).map(|r| r.bot.access).ok_or_else(|| ApiError::not_found("no such bot"))?;
        if let Some(a) = q.access
            && (a == Access::Unknown || a == Access::FullAccess)
        {
            return Err(ApiError::bad("a channel's level is Plan, Auto-edit or Auto"));
        }
        if q.approvals == Some(true) && q.kind == ChannelKind::Slack {
            return Err(ApiError::bad("requests are answered from Telegram or Discord"));
        }
        for (secret, app) in [(&q.token, false), (&q.app_token, true)] {
            let Some(t) = secret else { continue };
            let t = t.trim();
            if t.is_empty() || t.len() > 512 || t.chars().any(|c| c.is_whitespace() || c.is_control()) {
                return Err(ApiError::bad("a token is one word of at most 512 characters"));
            }
            if app && q.kind != ChannelKind::Slack {
                return Err(ApiError::bad("only Slack takes an app-level token"));
            }
            if !keystore::available() {
                return Err(ApiError::bad("this computer has no keystore Lumen can use, so it can keep no token"));
            }
            keystore::put(&account(&q.bot_id, q.kind, app), t).map_err(ApiError::bad)?;
        }
        let reconnect = q.token.is_some() || q.app_token.is_some();
        let mut st = self.lock();
        if st.channels.rec(&q.bot_id, q.kind).is_none() {
            let r = ChanRec {
                bot_id: q.bot_id.clone(),
                kind: q.kind,
                on: false,
                access: Access::Plan,
                approvals: false,
                owner: None,
                claim: None,
                claim_chat: None,
                code: None,
                code_until: None,
                tries: 0,
                handle: None,
                me: None,
                refused: vec![],
                offset: 0,
                profile: None,
                pushed: String::new(),
                guilds: vec![],
                has_token: false,
                has_app: false,
            };
            st.channels.recs.push(r);
        }
        let r = st.channels.rec_mut(&q.bot_id, q.kind).expect("made");
        r.has_token |= q.token.is_some();
        r.has_app |= q.app_token.is_some();
        if let Some(a) = q.access {
            r.access = lower(a, bot_access);
        }
        if let Some(a) = q.approvals {
            r.approvals = a;
        }
        if q.unbind == Some(true) {
            r.owner = None;
            r.claim = None;
            r.claim_chat = None;
            r.code = None;
            r.code_until = None;
        }
        // r17-terms: her answer, on one of her own devices, to the account that sent the code.
        let mut hello: Option<String> = None;
        match (q.confirm, r.claim.is_some()) {
            (Some(true), true) => {
                r.owner = r.claim.take();
                hello = r.claim_chat.take();
            }
            (Some(false), true) => {
                r.claim = None;
                r.claim_chat = None;
            }
            (Some(_), false) => return Err(ApiError::bad("nobody is waiting to be this bot's owner there")),
            _ => {}
        }
        // A new token is a new bot account there: whoever was bound to the old one is not this one's.
        if q.bind == Some(true) || (reconnect && q.token.is_some()) {
            r.owner = None;
            r.claim = None;
            r.claim_chat = None;
            r.code = Some(new_code());
            r.code_until = Some(now_ms() + CHANNEL_CODE_MS);
            r.tries = 0;
            r.refused.clear();
            if q.token.is_some() {
                r.handle = None;
                r.me = None;
                r.offset = 0;
                r.pushed.clear();
            }
        }
        let was_on = r.on;
        if let Some(on) = q.on {
            r.on = on;
        }
        if r.on && r.owner.is_none() && r.claim.is_none() && r.code.is_none() {
            r.code = Some(new_code());
            r.code_until = Some(now_ms() + CHANNEL_CODE_MS);
            r.tries = 0;
        }
        let (on, rec) = (r.on, r.clone());
        self.put_chan(&rec);
        let key = (q.bot_id.clone(), q.kind);
        if let (Some(chat), Some(owner)) = (hello, rec.owner.clone()) {
            let name = st.bots.rec(&q.bot_id).map(|r| r.bot.name.clone()).unwrap_or_default();
            let note = BotNote {
                kind: BotNoteKind::Channel,
                text: Some(format!("Bound to {} on {}.", owner.name, place(q.kind))),
                ..note(&q.bot_id)
            };
            self.bot_line(&mut st, &q.bot_id, note);
            if let Some(l) = st.channels.live.get_mut(&key) {
                l.state = ChannelState::Ready;
                let (e, b, kind, era) = (self.clone(), q.bot_id.clone(), q.kind, l.era);
                tokio::spawn(async move {
                    let t = format!(
                        "Hello, I'm {name}. From now on I answer only you here, and you can talk to me as you do in Lumen."
                    );
                    let _ = e.channel_send(&b, kind, era, &Place { chat, ..Place::default() }, &t, &[]).await;
                });
            }
        }
        if !on {
            if let Some(l) = st.channels.live.remove(&key)
                && let Some(t) = l.task
            {
                t.abort();
            }
        }
        self.channels_changed(&mut st, &q.bot_id);
        let view = self.channels_view(&st, &q.bot_id);
        drop(st);
        if on && (!was_on || reconnect) {
            self.channel_connect(&q.bot_id, q.kind);
        }
        Ok(view)
    }

    fn channel_remove(self: &Arc<Self>, bot_id: &str, kind: ChannelKind) -> ApiResult<BotChannels> {
        let mut st = self.lock();
        st.bots.rec(bot_id).ok_or_else(|| ApiError::not_found("no such bot"))?;
        if let Some(l) = st.channels.live.remove(&(bot_id.to_string(), kind))
            && let Some(t) = l.task
        {
            t.abort();
        }
        st.channels.recs.retain(|r| !(r.bot_id == bot_id && r.kind == kind));
        let (b, k) = (bot_id.to_string(), kind.as_str());
        self.store.write(move |db| {
            db.execute("DELETE FROM bot_channels WHERE bot_id=?1 AND kind=?2", rusqlite::params![b, k])?;
            Ok(())
        });
        keystore::delete(&account(bot_id, kind, false));
        keystore::delete(&account(bot_id, kind, true));
        self.channels_changed(&mut st, bot_id);
        Ok(self.channels_view(&st, bot_id))
    }

    /// A bot was removed: its channels, their tokens, its webhooks and its repositories go with it.
    pub(crate) fn channels_bot_gone(self: &Arc<Self>, bot_id: &str) {
        let kinds: Vec<ChannelKind> =
            self.lock().channels.recs.iter().filter(|r| r.bot_id == bot_id).map(|r| r.kind).collect();
        for k in kinds {
            let _ = self.channel_remove_quiet(bot_id, k);
        }
        self.hooks_bot_gone(bot_id);
        self.repos_bot_gone(bot_id);
    }

    fn channel_remove_quiet(self: &Arc<Self>, bot_id: &str, kind: ChannelKind) -> Option<()> {
        let mut st = self.lock();
        if let Some(l) = st.channels.live.remove(&(bot_id.to_string(), kind))
            && let Some(t) = l.task
        {
            t.abort();
        }
        st.channels.recs.retain(|r| !(r.bot_id == bot_id && r.kind == kind));
        let (b, k) = (bot_id.to_string(), kind.as_str());
        self.store.write(move |db| {
            db.execute("DELETE FROM bot_channels WHERE bot_id=?1 AND kind=?2", rusqlite::params![b, k])?;
            Ok(())
        });
        keystore::delete(&account(bot_id, kind, false));
        keystore::delete(&account(bot_id, kind, true));
        Some(())
    }

    /// Starts (or starts again) a channel's connection: a new generation, so an older loop ends by itself.
    pub(crate) fn channel_connect(self: &Arc<Self>, bot_id: &str, kind: ChannelKind) {
        let token = keystore::get(&account(bot_id, kind, false)).unwrap_or_default();
        let app_token = keystore::get(&account(bot_id, kind, true)).unwrap_or_default();
        let mut st = self.lock();
        st.channels.era += 1;
        let era = st.channels.era;
        let key = (bot_id.to_string(), kind);
        if let Some(t) = st.channels.live.remove(&key).and_then(|l| l.task) {
            t.abort();
        }
        let missing = token.is_empty() || (kind == ChannelKind::Slack && app_token.is_empty());
        let mut live = Live {
            era,
            state: if missing { ChannelState::Failed } else { ChannelState::Connecting },
            problem: missing.then(|| match kind {
                ChannelKind::Slack => "Give the bot token and the app-level token.".to_string(),
                _ => "Give the bot's token.".to_string(),
            }),
            token,
            app_token,
            task: None,
        };
        if !missing {
            let e = self.clone();
            let b = bot_id.to_string();
            let h = match kind {
                ChannelKind::Telegram => tokio::spawn(async move { telegram::run(e, b, era).await }),
                ChannelKind::Discord => tokio::spawn(async move { discord::run(e, b, era).await }),
                _ => tokio::spawn(async move { slack::run(e, b, era).await }),
            };
            live.task = Some(h.abort_handle());
        }
        st.channels.live.insert(key, live);
        self.channels_changed(&mut st, bot_id);
    }

    /// A loop's view of its channel, while it is still the current one: (token, app token, services).
    pub(crate) fn channel_current(&self, bot_id: &str, kind: ChannelKind, era: u64) -> Option<(String, String, Services)> {
        let st = self.lock();
        let l = st.channels.live.get(&(bot_id.to_string(), kind)).filter(|l| l.era == era)?;
        st.channels.rec(bot_id, kind).filter(|r| r.on)?;
        Some((l.token.clone(), l.app_token.clone(), st.channels.services.clone()))
    }

    /// A loop says how its channel is.
    pub(crate) fn channel_state(&self, bot_id: &str, kind: ChannelKind, era: u64, state: ChannelState, problem: Option<String>) {
        let mut st = self.lock();
        let Some(l) = st.channels.live.get_mut(&(bot_id.to_string(), kind)).filter(|l| l.era == era) else { return };
        if l.state == state && l.problem == problem {
            return;
        }
        l.state = state;
        l.problem = problem;
        self.channels_changed(&mut st, bot_id);
    }

    /// A loop learnt who the bot is there (its own id and name); its name and face are set there if they changed.
    pub(crate) fn channel_me(self: &Arc<Self>, bot_id: &str, kind: ChannelKind, era: u64, me: String, handle: String, guilds: Vec<String>) {
        {
            let mut st = self.lock();
            if !st.channels.live.get(&(bot_id.to_string(), kind)).is_some_and(|l| l.era == era) {
                return;
            }
            let Some(r) = st.channels.rec_mut(bot_id, kind) else { return };
            r.me = Some(me);
            r.handle = Some(handle);
            if !guilds.is_empty() {
                r.guilds = guilds;
            }
            let r = r.clone();
            self.put_chan(&r);
            let state = if r.owner.is_some() { ChannelState::Ready } else { ChannelState::Binding };
            // Slack answers only once its socket is open: its `hello` says Ready or Binding (slack.rs), so a code is not
            // offered before Slack can hear it (lane fix2; tests/channels.rs saw Binding before apps.connections.open).
            if kind != ChannelKind::Slack
                && let Some(l) = st.channels.live.get_mut(&(bot_id.to_string(), kind))
            {
                l.state = state;
                l.problem = None;
            }
            self.channels_changed(&mut st, bot_id);
        }
        self.channel_profile(bot_id, kind, false);
    }

    /// The bot was saved: its name and face are set again on each channel where they changed.
    pub(crate) fn channels_bot_saved(self: &Arc<Self>, bot_id: &str) {
        let kinds: Vec<ChannelKind> =
            self.lock().channels.recs.iter().filter(|r| r.bot_id == bot_id && r.on).map(|r| r.kind).collect();
        for k in kinds {
            self.channel_profile(bot_id, k, false);
        }
    }

    /// Sets the bot's name and face on a channel (BOTS-51), when they differ from what was set there last (or `again`).
    pub(crate) fn channel_profile(self: &Arc<Self>, bot_id: &str, kind: ChannelKind, again: bool) {
        let (bot, era) = {
            let st = self.lock();
            let Some(b) = st.bots.rec(bot_id).map(|r| r.bot.clone()) else { return };
            let Some(l) = st.channels.live.get(&(bot_id.to_string(), kind)) else { return };
            if l.state != ChannelState::Ready && l.state != ChannelState::Binding {
                return;
            }
            let sig = face::signature(&b);
            if !again && st.channels.rec(bot_id, kind).is_some_and(|r| r.pushed == sig) {
                return;
            }
            (b, l.era)
        };
        let e = self.clone();
        let b = bot_id.to_string();
        tokio::spawn(async move {
            let png = face::png(&e, &bot).await;
            let said = match kind {
                ChannelKind::Telegram => telegram::profile(&e, &b, era, &bot).await,
                ChannelKind::Discord => discord::profile(&e, &b, era, &bot, png).await,
                _ => slack::profile(&e, &b, era, &bot).await,
            };
            let mut st = e.lock();
            if let Some(r) = st.channels.rec_mut(&b, kind) {
                r.profile = said.clone().err();
                if said.is_ok() {
                    r.pushed = face::signature(&bot);
                }
                let r = r.clone();
                e.put_chan(&r);
            }
            e.channels_changed(&mut st, &b);
        });
    }

    /// A message a channel heard. Who sent it decides everything: the bound owner starts a job; while it waits for its
    /// owner, the code binds whoever sends it in a direct message; anyone else is told once that the bot is private.
    pub(crate) async fn channel_heard(self: &Arc<Self>, bot_id: &str, kind: ChannelKind, era: u64, h: Heard) {
        enum Next {
            Nothing,
            Say(String),
            Job,
        }
        let mut claimed: Option<String> = None;
        let next = {
            let mut st = self.lock();
            if !st.channels.live.get(&(bot_id.to_string(), kind)).is_some_and(|l| l.era == era) {
                return;
            }
            let Some(name) = st.bots.rec(bot_id).map(|r| r.bot.name.clone()) else { return };
            let Some(r) = st.channels.rec_mut(bot_id, kind) else { return };
            if r.me.as_deref() == Some(h.user.as_str()) || h.user.is_empty() {
                return;
            }
            let now = now_ms();
            let mine = r.owner.as_ref().is_some_and(|o| o.id == h.user);
            let next = if mine {
                if h.to_me && !h.text.trim().is_empty() { Next::Job } else { Next::Nothing }
            } else if r.claim.as_ref().is_some_and(|c| c.id == h.user) {
                // r17-terms: waiting for her yes; nothing starts meanwhile.
                Next::Nothing
            } else if r.owner.is_none()
                && h.private
                && let Some(code) = r.code.clone().filter(|_| r.code_until.is_some_and(|u| u > now))
            {
                if is_code(&h.text, &code) {
                    // r17-terms: the code makes a claim, never an owner: she says on one of her own devices that the
                    // account is hers (an agent's plan is one person's), and until then it starts nothing.
                    let who = cap_chars(&h.name, 80);
                    r.claim = Some(ChannelOwner { id: h.user.clone(), name: who.clone(), at: now });
                    r.claim_chat = Some(h.place.chat.clone());
                    r.code = None;
                    r.code_until = None;
                    r.tries = 0;
                    claimed = Some(who);
                    Next::Say(format!(
                        "Thanks. To finish, say yes in Lumen on your own device: it asks whether this {} account is yours. Until then I start nothing.",
                        place(kind)
                    ))
                } else {
                    if looks_like_code(&h.text) {
                        r.tries += 1;
                        if r.tries >= CHANNEL_CODE_TRIES {
                            r.code = None;
                            r.code_until = None;
                        }
                    }
                    Next::Nothing
                }
            } else if h.to_me && !r.refused.contains(&h.user) {
                r.refused.push(h.user.clone());
                let over = r.refused.len().saturating_sub(REFUSED_KEPT);
                r.refused.drain(..over);
                Next::Say(format!("I'm {name}, a private bot. I only answer the person who set me up."))
            } else {
                Next::Nothing
            };
            let r = r.clone();
            self.put_chan(&r);
            if let Some(who) = claimed.take() {
                let note = BotNote {
                    kind: BotNoteKind::Channel,
                    text: Some(format!("{who} on {} wants to be {name}'s owner: is that you?", place(kind))),
                    ..note(bot_id)
                };
                self.bot_line(&mut st, bot_id, note);
                self.channels_changed(&mut st, bot_id);
            }
            if matches!(next, Next::Say(_)) && r.owner.as_ref().is_some_and(|o| o.id == h.user) {
                if let Some(l) = st.channels.live.get_mut(&(bot_id.to_string(), kind)) {
                    l.state = ChannelState::Ready;
                }
                let note = BotNote { kind: BotNoteKind::Channel, text: Some(format!("Bound to {} on {}.", r.owner.as_ref().map(|o| o.name.as_str()).unwrap_or(""), place(kind))), ..note(bot_id) };
                self.bot_line(&mut st, bot_id, note);
                self.channels_changed(&mut st, bot_id);
            }
            next
        };
        match next {
            Next::Nothing => {}
            Next::Say(t) => {
                let _ = self.channel_send(bot_id, kind, era, &h.place, &t, &[]).await;
            }
            Next::Job => self.channel_job(bot_id, kind, era, h).await,
        }
    }

    /// Her message from a channel starts a job; its answer streams back there.
    async fn channel_job(self: &Arc<Self>, bot_id: &str, kind: ChannelKind, era: u64, h: Heard) {
        let (tx, rx) = oneshot::channel::<String>();
        let started = {
            let mut st = self.lock();
            let Some(rec) = st.channels.rec(bot_id, kind).cloned() else { return };
            let Some(bot) = st.bots.rec(bot_id).map(|r| r.bot.clone()) else { return };
            let level = lower(lower(rec.access, bot.access), Access::Auto);
            let said = cap_chars(h.text.trim(), 8000);
            let room = if h.private { "a direct message" } else { "a group, where others can read your answer" };
            let text = format!(
                "She wrote to you on {} ({room}):\n\n{said}\n\nYour answer is posted there as you write it: plain text, at most a few short paragraphs.",
                place(kind)
            );
            let r = self.start_job_with(
                &mut st,
                bot_id,
                text,
                vec![],
                BotJobKind::Channel,
                said,
                None,
                Some((tx, level)),
                Start { via: Some(kind), aside: None, count: true, retry: false, quick_ok: false, voice: false },
            );
            r.map(|()| {
                let tid = bot.thread_id.clone();
                let eid = st.threads.get(&tid).and_then(|t| t.run.as_ref()).map(|r| r.entry.id.clone());
                (tid, eid)
            })
        };
        match started {
            Err(why) => {
                let t = match why {
                    BotRefusal::Busy => "I'm in the middle of something. Ask me again in a moment.",
                    BotRefusal::Paused => "Bots are paused in Lumen just now.",
                    BotRefusal::Off => "I'm switched off in Lumen just now.",
                    BotRefusal::Hour | BotRefusal::Day => "I've done as many jobs as I'm allowed for now. Ask me again later.",
                    _ => "I can't run just now: my agent isn't ready on the computer.",
                };
                let _ = self.channel_send(bot_id, kind, era, &h.place, t, &[]).await;
            }
            Ok((tid, eid)) => {
                let e = self.clone();
                let b = bot_id.to_string();
                tokio::spawn(async move { e.channel_stream(b, kind, era, tid, eid, h.place, rx).await });
            }
        }
    }

    /// Streams a job's answer into the channel: typing, then one message edited as it grows (at most every 1.5 s),
    /// then the whole answer, in more messages where it is long. An answer that cannot be posted comes to the bot's
    /// chat in Lumen, whole.
    async fn channel_stream(
        self: Arc<Self>,
        bot_id: Id,
        kind: ChannelKind,
        era: u64,
        tid: Id,
        eid: Option<Id>,
        at: Place,
        mut rx: oneshot::Receiver<String>,
    ) {
        let _ = self.channel_typing(&bot_id, kind, era, &at).await;
        let mut posted: Option<Posted> = None;
        let mut shown = String::new();
        let mut typed = tokio::time::Instant::now();
        let n = most(kind);
        let answer = loop {
            tokio::select! {
                a = &mut rx => break a.unwrap_or_default(),
                _ = tokio::time::sleep(STREAM_EVERY) => {}
            }
            let now_text = {
                let st = self.lock();
                st.threads
                    .get(&tid)
                    .and_then(|t| t.run.as_ref())
                    .filter(|r| eid.as_ref().is_none_or(|e| *e == r.entry.id))
                    .map(|r| shown_so_far(&r.entry.text))
            };
            let Some(text) = now_text else { continue };
            if text.is_empty() || text == shown {
                if posted.is_none() && typed.elapsed() > Duration::from_secs(4) {
                    let _ = self.channel_typing(&bot_id, kind, era, &at).await;
                    typed = tokio::time::Instant::now();
                }
                continue;
            }
            let first = pieces(&text, n).into_iter().next().unwrap_or_default();
            let piece = format!("{first} …");
            match &posted {
                None => posted = self.channel_send(&bot_id, kind, era, &at, &piece, &[]).await.ok(),
                Some(p) => {
                    let _ = self.channel_edit(&bot_id, kind, era, p, &piece, &[]).await;
                }
            }
            shown = text;
        };
        let answer = answer.trim().to_string();
        let answer = if answer.is_empty() {
            "I couldn't finish that. What happened is in my chat in Lumen.".to_string()
        } else {
            answer
        };
        let parts = pieces(&answer, n);
        let mut failed = None;
        for (i, part) in parts.iter().enumerate() {
            let r = match (&posted, i) {
                (Some(p), 0) => self.channel_edit(&bot_id, kind, era, p, part, &[]).await.map(|_| ()),
                _ => self.channel_send(&bot_id, kind, era, &at, part, &[]).await.map(|_| ()),
            };
            if let Err(e) = r {
                failed = Some(e);
                break;
            }
        }
        if let Some(why) = failed {
            let mut st = self.lock();
            let n = BotNote {
                kind: BotNoteKind::Channel,
                text: Some(cap_chars(&format!("Couldn't post the answer on {} ({why}).", place(kind)), 400)),
                ..note(&bot_id)
            };
            self.bot_line(&mut st, &bot_id, n);
        }
    }

    pub(crate) async fn channel_send(
        &self,
        bot_id: &str,
        kind: ChannelKind,
        era: u64,
        at: &Place,
        text: &str,
        buttons: &[Button],
    ) -> Result<Posted, String> {
        let (token, _, sv) = self.channel_current(bot_id, kind, era).ok_or("the channel is off")?;
        let name = self.lock().bots.rec(bot_id).map(|r| r.bot.name.clone()).unwrap_or_default();
        match kind {
            ChannelKind::Telegram => telegram::send(&sv, &token, at, text, buttons).await,
            ChannelKind::Discord => discord::send(&sv, &token, at, text, buttons).await,
            _ => slack::send(&sv, &token, at, text, &name).await,
        }
    }

    pub(crate) async fn channel_edit(
        &self,
        bot_id: &str,
        kind: ChannelKind,
        era: u64,
        p: &Posted,
        text: &str,
        buttons: &[Button],
    ) -> Result<(), String> {
        let (token, _, sv) = self.channel_current(bot_id, kind, era).ok_or("the channel is off")?;
        match kind {
            ChannelKind::Telegram => telegram::edit(&sv, &token, p, text, buttons).await,
            ChannelKind::Discord => discord::edit(&sv, &token, p, text, buttons).await,
            _ => slack::edit(&sv, &token, p, text).await,
        }
    }

    async fn channel_typing(&self, bot_id: &str, kind: ChannelKind, era: u64, at: &Place) -> Result<(), String> {
        let (token, _, sv) = self.channel_current(bot_id, kind, era).ok_or("the channel is off")?;
        match kind {
            ChannelKind::Telegram => telegram::typing(&sv, &token, at).await,
            ChannelKind::Discord => discord::typing(&sv, &token, at).await,
            _ => Ok(()),
        }
    }

    /// A direct message to the bound owner (where approvals go): its place, opened when the service needs it.
    pub(crate) async fn channel_owner_place(&self, bot_id: &str, kind: ChannelKind, era: u64) -> Option<Place> {
        let owner = self.lock().channels.rec(bot_id, kind)?.owner.clone()?;
        match kind {
            ChannelKind::Discord => {
                let (token, _, sv) = self.channel_current(bot_id, kind, era)?;
                discord::dm(&sv, &token, &owner.id).await.ok().map(|chat| Place { chat, ..Place::default() })
            }
            // A Telegram user's private chat has the user's own id.
            _ => Some(Place { chat: owner.id, ..Place::default() }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_alone_or_after_start() {
        assert!(is_code(" 482913 ", "482913"));
        assert!(is_code("/start 482913", "482913"));
        assert!(is_code("482-913", "482913"));
        assert!(!is_code("482913 please", "482913"));
        assert!(!is_code("482914", "482913"));
        assert!(looks_like_code("123456"));
        assert!(!looks_like_code("hello"));
    }

    #[test]
    fn long_answers_cut_at_lines() {
        let t = format!("{}\n{}", "a".repeat(30), "b".repeat(30));
        let p = pieces(&t, 40);
        assert_eq!(p, vec!["a".repeat(30), "b".repeat(30)]);
        assert_eq!(pieces("short", 40), vec!["short"]);
        assert_eq!(shown_so_far("Done.\nLUMEN-THREAD: t-1\n"), "Done.");
    }
}
