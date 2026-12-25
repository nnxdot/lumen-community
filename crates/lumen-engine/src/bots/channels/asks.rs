//! Approving a thread's request from Telegram or Discord (BOTS-12, as the current Lumen's "answer from anywhere").
//!
//! - **Off at first**, per channel (`BotChannel.approvals`), and only where its owner is bound.
//! - **Only a whole command.** A request is sent with Allow and Deny only when it is one shell command of one line of
//!   ordinary printable characters, at most 600, shown whole in a code block, in a thread below Full access. Anything
//!   else (an edit, a plan, a fetch, a long or many-line command) is sent as "answer this in Lumen", with no buttons.
//! - **Only the owner.** A press counts only from the account bound there (its id, as the service vouches for it),
//!   only on the message it was sent as, within 10 minutes, once.
//! - **Once only, and only what was shown.** It is answered with `pending.answer` (`scope: once`, never remembered)
//!   carrying a `sendId` made from the press (REMOTE.md "Once only": a press that comes twice is done once) and `seen`:
//!   the request as it was sent, field for field (lane offline's check), so a request that changed, or no longer
//!   waits, is allowed by nothing.
//! - At most six sent a channel in ten minutes; past that one "N things are waiting" until the ten minutes are over.

use std::{collections::HashMap, sync::Arc};

use lumen_proto::*;
use serde_json::{Value, json};

use super::{Button, Posted, place};
use crate::{
    engine::{Engine, State},
    util::{cap_chars, now_ms, random_chars},
};

/// How long Allow can be pressed.
pub(crate) const ASK_MS: Time = 10 * 60 * 1000;
/// The longest command sent to be allowed there.
pub(crate) const SHOWN_MOST: usize = 600;
const WINDOW_MS: Time = 10 * 60 * 1000;
const WINDOW_MOST: usize = 6;
const PRESSES_KEPT: usize = 2000;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum AskState {
    Sending,
    Open,
    Allowed,
    Denied,
    Over(&'static str),
}

#[derive(Debug, Clone)]
pub(crate) struct Ask {
    pub bot_id: Id,
    pub kind: ChannelKind,
    pub era: u64,
    pub thread_id: Id,
    pub pending_id: Id,
    /// The request as it was sent, for `seen`.
    pub seen: Value,
    pub command: String,
    pub head: String,
    pub until: Time,
    pub message: Option<Posted>,
    pub state: AskState,
}

#[derive(Default)]
pub(crate) struct Asks {
    pub open: HashMap<String, Ask>,
    sent: HashMap<(Id, ChannelKind), Vec<Time>>,
    told_crowd: HashMap<(Id, ChannelKind), Time>,
    presses: HashMap<String, Time>,
}

/// The command, when the request may be allowed from outside Lumen: one shell command, whole.
pub(crate) fn shown_whole(r: &RequestPending) -> Option<String> {
    if r.tool != RequestTool::Run {
        return None;
    }
    let c = r.command.as_deref()?;
    let ok_chars = c.bytes().all(|b| (0x21..=0x7e).contains(&b) || b == b' ');
    let spaced = !c.starts_with(' ') && !c.ends_with(' ') && !c.contains("  ");
    (!c.is_empty() && c.len() <= SHOWN_MOST && ok_chars && spaced && !c.contains("```")).then(|| c.to_string())
}

fn level_words(a: Access) -> &'static str {
    match a {
        Access::Plan => "Plan",
        Access::AcceptEdits => "Auto-edit",
        Access::Auto => "Auto",
        Access::FullAccess => "Full access",
        Access::Unknown => "its level",
    }
}

impl Engine {
    /// A thread's request has just come (called where its alert is raised): sent where approvals go, once.
    pub(crate) fn channels_request(&self, st: &mut State, tid: &str, pending: Option<&Pending>) {
        let Some(Pending::Request(r)) = pending else { return };
        let Some(e) = st.bots.engine.upgrade() else { return };
        if st.bots.is_bot_thread(tid) || st.bots.paused {
            return;
        }
        // The first bot (by its order) that is on, with a channel for approvals, bound and connected.
        let found = st.bots.list.iter().filter(|b| b.bot.on).find_map(|b| {
            [ChannelKind::Telegram, ChannelKind::Discord].into_iter().find_map(|k| {
                let c = st.channels.rec(&b.bot.id, k)?;
                let live = st.channels.live.get(&(b.bot.id.clone(), k))?;
                (c.on && c.approvals && c.owner.is_some() && live.state == ChannelState::Ready)
                    .then(|| (b.bot.id.clone(), b.bot.name.clone(), k, live.era))
            })
        });
        let Some((bot_id, bot_name, kind, era)) = found else { return };
        let Some(t) = st.threads.get(tid) else { return };
        let (title, access, agent) = (t.rec.shell.title.clone(), t.rec.shell.access, t.rec.shell.agent_id.clone());
        let agent = st.agents.iter().find(|a| a.id == agent).map(|a| a.name.clone()).unwrap_or(agent);
        let title = if title.trim().is_empty() { "Untitled thread".to_string() } else { title };
        let computer = st.machine.name.clone();
        let now = now_ms();
        let slot = (bot_id.clone(), kind);
        let recent = st.channels.asks.sent.entry(slot.clone()).or_default();
        recent.retain(|t| now - *t < WINDOW_MS);
        let crowded = recent.len() >= WINDOW_MOST;
        if !crowded {
            recent.push(now);
        }
        let token = random_chars(24);
        let text;
        let mut buttons = vec![];
        let shown = shown_whole(r).filter(|_| access != Access::FullAccess);
        if crowded {
            let told = st.channels.asks.told_crowd.get(&slot).copied().unwrap_or(0);
            if now - told < WINDOW_MS {
                return;
            }
            st.channels.asks.told_crowd.insert(slot, now);
            let n = st.pending_index.len();
            text = format!("{bot_name}: {n} things are waiting for you on {computer}. Open Lumen to answer them.");
        } else if let Some(cmd) = shown {
            text = format!(
                "{bot_name}: {agent} wants to run a command.\nThread: {title} · {computer}\nAsked under: {}\nAllow lets exactly the command below run, once. It can be pressed for 10 minutes.\nThe command, whole:\n```\n{cmd}\n```",
                level_words(access)
            );
            buttons = vec![
                Button { label: "Allow", data: format!("la:{token}:a"), danger: false },
                Button { label: "Deny", data: format!("la:{token}:d"), danger: true },
            ];
            st.channels.asks.open.insert(
                token.clone(),
                Ask {
                    bot_id: bot_id.clone(),
                    kind,
                    era,
                    thread_id: tid.to_string(),
                    pending_id: r.id.clone(),
                    seen: serde_json::to_value(Pending::Request(r.clone())).expect("serializes"),
                    command: cmd,
                    head: format!("{bot_name}: {agent} wanted to run, in “{title}”:"),
                    until: now + ASK_MS,
                    message: None,
                    state: AskState::Sending,
                },
            );
        } else {
            text = format!(
                "{bot_name}: {agent} needs you in “{title}” on {computer}. Answer this in Lumen: only a single command can be answered from {}.",
                place(kind)
            );
        }
        let note = BotNote {
            kind: BotNoteKind::Channel,
            thread_id: Some(tid.to_string()),
            title: Some(title.clone()),
            text: Some(if buttons.is_empty() {
                format!("Told you on {} that {agent} needs you.", place(kind))
            } else {
                format!("Sent to {} for your answer: {agent} wants to run a command.", place(kind))
            }),
            ..super::note(&bot_id)
        };
        self.bot_line(st, &bot_id, note);
        tokio::spawn(async move {
            let Some(at) = e.channel_owner_place(&bot_id, kind, era).await else { return };
            let posted = e.channel_send(&bot_id, kind, era, &at, &text, &buttons).await;
            let mut st = e.lock();
            if let Some(a) = st.channels.asks.open.get_mut(&token) {
                match posted {
                    Ok(p) => {
                        a.message = Some(p);
                        a.state = AskState::Open;
                    }
                    Err(_) => a.state = AskState::Over("not sent"),
                }
            }
        });
    }

    /// A press of Allow or Deny, as the service vouches for who pressed: what to tell the presser (only the owner is
    /// told anything).
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn channel_press(
        self: &Arc<Self>,
        bot_id: &str,
        kind: ChannelKind,
        era: u64,
        press_id: &str,
        user: &str,
        data: &str,
        at: &Posted,
    ) -> Option<String> {
        let now = now_ms();
        let (token, allow) = {
            let rest = data.strip_prefix("la:")?;
            let (t, d) = rest.rsplit_once(':')?;
            (t.to_string(), match d {
                "a" => true,
                "d" => false,
                _ => return None,
            })
        };
        enum Then {
            Say(&'static str),
            Expired(Ask),
            Answer(Ask),
        }
        let then = {
            let mut st = self.lock();
            // A press that comes again is taken once.
            if st.channels.asks.presses.insert(press_id.to_string(), now).is_some() {
                return None;
            }
            if st.channels.asks.presses.len() > PRESSES_KEPT {
                let mut all: Vec<(Time, String)> = st.channels.asks.presses.iter().map(|(k, v)| (*v, k.clone())).collect();
                all.sort();
                for (_, k) in all.into_iter().take(PRESSES_KEPT / 2) {
                    st.channels.asks.presses.remove(&k);
                }
            }
            let owner = st.channels.rec(bot_id, kind).and_then(|r| r.owner.clone());
            let on = st.channels.rec(bot_id, kind).is_some_and(|r| r.on && r.approvals)
                && st.bots.rec(bot_id).is_some_and(|b| b.bot.on)
                && !st.bots.paused;
            // Only the account bound here; anyone else is told nothing.
            if owner.as_ref().is_none_or(|o| o.id != user) {
                return None;
            }
            let a = st.channels.asks.open.get_mut(&token)?;
            if a.bot_id != bot_id || a.kind != kind || a.era != era {
                return None;
            }
            if a.message.as_ref().is_none_or(|m| m.chat != at.chat || m.id != at.id) {
                return None;
            }
            if a.state != AskState::Open {
                Then::Say("This was answered already.")
            } else if !on {
                a.state = AskState::Over("off");
                Then::Say("Requests from here are switched off in Lumen. Answer it in Lumen.")
            } else if now > a.until {
                a.state = AskState::Over("expired");
                Then::Expired(a.clone())
            } else {
                a.state = AskState::Sending;
                Then::Answer(a.clone())
            }
        };
        let ask = match then {
            Then::Say(t) => return Some(t.into()),
            Then::Expired(a) => {
                self.ask_shown(&a, "Expired: answer it in Lumen.").await;
                return Some("Too late to answer here: answer it in Lumen.".into());
            }
            Then::Answer(a) => a,
        };
        let send_id: String =
            press_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').take(64).collect();
        let send_id = if send_id.len() < 8 { format!("{send_id}-press-{}", random_chars(8)) } else { send_id };
        let p = json!({
            "id": ask.pending_id,
            "decision": if allow { "allow" } else { "deny" },
            "scope": "once",
            "sendId": send_id,
            "seen": if allow { ask.seen.clone() } else { Value::Null },
        });
        let mut p = p;
        if !allow {
            p.as_object_mut().map(|o| o.remove("seen"));
            p["note"] = json!(format!("Denied from {}.", place(kind)));
        }
        let r = self.call(0, PendingAnswer::NAME, p, None).await;
        let when = crate::alerts::local_minute(now).map(|m| format!("{:02}:{:02}", m / 60, m % 60)).unwrap_or_default();
        let (state, line, told) = match r {
            Ok(_) if allow => (AskState::Allowed, format!("Allowed by you on {}, {when}.", place(kind)), "Allowed, once."),
            Ok(_) => (AskState::Denied, format!("Denied by you on {}, {when}.", place(kind)), "Denied."),
            Err(_) => (AskState::Over("elsewhere"), "No longer waiting: answered in Lumen, or the turn ended.".into(), "It no longer waits."),
        };
        let a = {
            let mut st = self.lock();
            let Some(a) = st.channels.asks.open.get_mut(&token) else { return Some(told.into()) };
            a.state = state.clone();
            let a = a.clone();
            if matches!(state, AskState::Allowed | AskState::Denied) {
                let title = st.threads.get(&a.thread_id).map(|t| t.rec.shell.title.clone());
                let n = BotNote {
                    kind: BotNoteKind::Channel,
                    thread_id: Some(a.thread_id.clone()),
                    title,
                    text: Some(cap_chars(&format!("{line} {}", a.command), 300)),
                    ..super::note(bot_id)
                };
                self.bot_line(&mut st, bot_id, n);
            }
            a
        };
        self.ask_shown(&a, &line).await;
        Some(told.into())
    }

    /// Edits a sent request to say what came of it, without its buttons.
    async fn ask_shown(&self, a: &Ask, line: &str) {
        let Some(m) = &a.message else { return };
        let text = format!("{}\n{}\n{line}", a.head, a.command);
        let _ = self.channel_edit(&a.bot_id, a.kind, a.era, m, &text, &[]).await;
    }

    /// A thread's run ended: whatever it asked there can no longer be answered.
    pub(crate) fn channels_run_ended(&self, st: &mut State, tid: &str) {
        let over: Vec<Ask> = st
            .channels
            .asks
            .open
            .values_mut()
            .filter(|a| a.thread_id == tid && matches!(a.state, AskState::Open))
            .map(|a| {
                a.state = AskState::Over("ended");
                a.clone()
            })
            .collect();
        st.channels.asks.open.retain(|_, a| matches!(a.state, AskState::Open | AskState::Sending) || a.until > now_ms());
        if over.is_empty() {
            return;
        }
        let Some(e) = st.bots.engine.upgrade() else { return };
        tokio::spawn(async move {
            for a in over {
                e.ask_shown(&a, "No longer waiting: answered in Lumen, or the turn ended.").await;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(tool: RequestTool, cmd: &str) -> RequestPending {
        RequestPending {
            id: "p".into(),
            thread_id: "t".into(),
            at: 0,
            tool,
            title: None,
            command: Some(cmd.into()),
            cwd: None,
            path: None,
            url: None,
            reason: None,
            scopes: vec![],
            plan: None,
            diff: None,
            diff_more: None,
            addon: None,
            reach: None,
            computer: None,
            always: None,
        }
    }

    #[test]
    fn only_one_plain_command_is_shown_whole() {
        assert_eq!(shown_whole(&req(RequestTool::Run, "npm test")), Some("npm test".into()));
        assert_eq!(shown_whole(&req(RequestTool::Run, "rm -rf build\nrm -rf /")), None);
        assert_eq!(shown_whole(&req(RequestTool::Run, "echo ```")), None);
        assert_eq!(shown_whole(&req(RequestTool::Run, "echo  two")), None);
        assert_eq!(shown_whole(&req(RequestTool::Run, "echo \u{202e}x")), None);
        assert_eq!(shown_whole(&req(RequestTool::Run, &"a".repeat(601))), None);
        assert_eq!(shown_whole(&req(RequestTool::Edit, "npm test")), None);
    }

    #[test]
    fn levels_in_words() {
        assert_eq!(level_words(Access::AcceptEdits), "Auto-edit");
    }
}
