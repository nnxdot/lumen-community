//! Telegram (BOTS-08): the Bot API by long poll (`getUpdates`, 50 s at a time), so no address of this computer is
//! ever needed. Who sent a message is `from.id`, as Telegram says it; a press of Allow or Deny is a callback query,
//! answered with `answerCallbackQuery`. Its name and descriptions are set with `setMyName` and `setMyDescription`; a
//! Telegram bot's picture is set only in @BotFather.

use std::{sync::Arc, time::Duration};

use lumen_proto::*;
use serde_json::{Value, json};

use super::{Button, Heard, Place, Posted, Services, http};
use crate::engine::Engine;

const POLL_S: u64 = 50;

fn url(sv: &Services, token: &str, method: &str) -> String {
    format!("{}/bot{token}/{method}", sv.telegram.trim_end_matches('/'))
}

/// One Bot API call: its `result`, or Telegram's words for why not.
async fn call(sv: &Services, token: &str, method: &str, body: Value, wait: Duration) -> Result<Value, (u16, String)> {
    let a = http::json(&url(sv, token, method), sv.standins_only, "POST", &[], Some(&body), wait)
        .await
        .map_err(|e| (0, e))?;
    let v = a.json();
    if a.ok() && v.get("ok").and_then(Value::as_bool) == Some(true) {
        return Ok(v.get("result").cloned().unwrap_or(Value::Null));
    }
    let said = v.get("description").and_then(Value::as_str).unwrap_or("no reason given").to_string();
    let code = v.get("error_code").and_then(Value::as_u64).map(|c| c as u16).unwrap_or(a.status);
    Err((code, said))
}

/// A chat's id as Telegram gave it: a number.
fn chat(id: &str) -> Value {
    id.parse::<i64>().map(Value::from).unwrap_or_else(|_| Value::from(id))
}

fn keyboard(buttons: &[Button]) -> Value {
    if buttons.is_empty() {
        return json!({"inline_keyboard": []});
    }
    json!({"inline_keyboard": [buttons.iter().map(|b| json!({"text": b.label, "callback_data": b.data})).collect::<Vec<_>>()]})
}

pub(super) async fn send(sv: &Services, token: &str, at: &Place, text: &str, buttons: &[Button]) -> Result<Posted, String> {
    let mut body = json!({"chat_id": chat(&at.chat), "text": text, "link_preview_options": {"is_disabled": true}});
    if let Some(r) = &at.reply_to {
        body["reply_parameters"] = json!({"message_id": r.parse::<i64>().unwrap_or(0), "allow_sending_without_reply": true});
    }
    if !buttons.is_empty() {
        body["reply_markup"] = keyboard(buttons);
    }
    let r = call(sv, token, "sendMessage", body, Duration::from_secs(20)).await.map_err(|(_, e)| e)?;
    let id = r.get("message_id").map(|v| v.to_string()).ok_or("Telegram gave no message id")?;
    Ok(Posted { chat: at.chat.clone(), id })
}

pub(super) async fn edit(sv: &Services, token: &str, p: &Posted, text: &str, buttons: &[Button]) -> Result<(), String> {
    let body = json!({"chat_id": chat(&p.chat), "message_id": p.id.parse::<i64>().unwrap_or(0), "text": text,
        "link_preview_options": {"is_disabled": true}, "reply_markup": keyboard(buttons)});
    match call(sv, token, "editMessageText", body, Duration::from_secs(20)).await {
        Ok(_) => Ok(()),
        // The same words again is not a failure.
        Err((_, e)) if e.contains("not modified") => Ok(()),
        Err((_, e)) => Err(e),
    }
}

pub(super) async fn typing(sv: &Services, token: &str, at: &Place) -> Result<(), String> {
    call(sv, token, "sendChatAction", json!({"chat_id": chat(&at.chat), "action": "typing"}), Duration::from_secs(10))
        .await
        .map(|_| ())
        .map_err(|(_, e)| e)
}

/// Its name, and the descriptions shown before a chat starts, from the bot's name and brief.
pub(super) async fn profile(e: &Arc<Engine>, bot_id: &str, era: u64, bot: &Bot) -> Result<(), String> {
    let (token, _, sv) = e.channel_current(bot_id, ChannelKind::Telegram, era).ok_or("the channel is off")?;
    let t = Duration::from_secs(20);
    call(&sv, &token, "setMyName", json!({"name": crate::util::cap_chars(&bot.name, 64)}), t).await.map_err(|(_, e)| e)?;
    let about = super::face::about(bot);
    call(&sv, &token, "setMyDescription", json!({"description": crate::util::cap_chars(&about, 512)}), t)
        .await
        .map_err(|(_, e)| e)?;
    call(&sv, &token, "setMyShortDescription", json!({"short_description": crate::util::cap_chars(&super::face::short(bot), 120)}), t)
        .await
        .map_err(|(_, e)| e)?;
    Ok(())
}

/// The loop while the channel is on: who it is, then updates, until it is not the current loop.
pub(super) async fn run(e: Arc<Engine>, bot_id: Id, era: u64) {
    let kind = ChannelKind::Telegram;
    let mut wait = 2u64;
    // Who it is.
    loop {
        let Some((token, _, sv)) = e.channel_current(&bot_id, kind, era) else { return };
        match call(&sv, &token, "getMe", json!({}), Duration::from_secs(20)).await {
            Ok(me) => {
                let id = me.get("id").map(|v| v.to_string()).unwrap_or_default();
                let handle = me.get("username").and_then(Value::as_str).map(|u| format!("@{u}")).unwrap_or_default();
                e.channel_me(&bot_id, kind, era, id, handle, vec![]);
                break;
            }
            Err((401 | 404, _)) => {
                let p = "Telegram didn't take the token. Copy it again from @BotFather.".to_string();
                e.channel_state(&bot_id, kind, era, ChannelState::Failed, Some(p));
                return;
            }
            Err((_, why)) => {
                e.channel_state(&bot_id, kind, era, ChannelState::Connecting, Some(format!("Telegram can't be reached ({why}).")));
                tokio::time::sleep(Duration::from_secs(wait)).await;
                wait = (wait * 2).min(60);
            }
        }
    }
    wait = 2;
    loop {
        let Some((token, _, sv)) = e.channel_current(&bot_id, kind, era) else { return };
        let offset = e.lock().channels.rec(&bot_id, kind).map(|r| r.offset).unwrap_or(0);
        let body = json!({"offset": offset, "timeout": POLL_S, "limit": 50, "allowed_updates": ["message", "callback_query"]});
        let got = call(&sv, &token, "getUpdates", body, Duration::from_secs(POLL_S + 15)).await;
        let updates = match got {
            Ok(Value::Array(u)) => {
                wait = 2;
                u
            }
            Ok(_) => vec![],
            Err((401 | 404, _)) => {
                let p = "Telegram didn't take the token. Copy it again from @BotFather.".to_string();
                e.channel_state(&bot_id, kind, era, ChannelState::Failed, Some(p));
                return;
            }
            Err((409, _)) => {
                let p = "Another program reads this bot's messages (a webhook or another copy). Only one can.".to_string();
                e.channel_state(&bot_id, kind, era, ChannelState::Failed, Some(p));
                tokio::time::sleep(Duration::from_secs(60)).await;
                continue;
            }
            Err((_, why)) => {
                e.channel_state(&bot_id, kind, era, ChannelState::Connecting, Some(format!("Telegram can't be reached ({why}).")));
                tokio::time::sleep(Duration::from_secs(wait)).await;
                wait = (wait * 2).min(60);
                continue;
            }
        };
        let owned = e.lock().channels.rec(&bot_id, kind).is_some_and(|r| r.owner.is_some());
        e.channel_state(&bot_id, kind, era, if owned { ChannelState::Ready } else { ChannelState::Binding }, None);
        for u in updates {
            let next = u.get("update_id").and_then(Value::as_i64).unwrap_or(0) + 1;
            {
                let mut st = e.lock();
                if let Some(r) = st.channels.rec_mut(&bot_id, kind) {
                    r.offset = r.offset.max(next);
                    let r = r.clone();
                    e.put_chan(&r);
                }
            }
            if let Some(q) = u.get("callback_query") {
                press(&e, &bot_id, era, q).await;
            } else if let Some(m) = u.get("message") {
                heard(&e, &bot_id, era, m).await;
            }
        }
    }
}

async fn heard(e: &Arc<Engine>, bot_id: &str, era: u64, m: &Value) {
    let from = &m["from"];
    if from["is_bot"].as_bool() == Some(true) {
        return;
    }
    let text = m["text"].as_str().unwrap_or("").to_string();
    let chat = &m["chat"];
    let private = chat["type"].as_str() == Some("private");
    let handle = e.lock().channels.rec(bot_id, ChannelKind::Telegram).and_then(|r| r.handle.clone()).unwrap_or_default();
    let named = !handle.is_empty() && text.to_lowercase().contains(&handle.to_lowercase());
    let replied = m["reply_to_message"]["from"]["is_bot"].as_bool() == Some(true)
        && m["reply_to_message"]["from"]["username"].as_str().is_some_and(|u| format!("@{u}").eq_ignore_ascii_case(&handle));
    let text = if named { text.replace(&handle, "").replace(&handle.to_lowercase(), "") } else { text };
    let name = [from["first_name"].as_str(), from["last_name"].as_str()].into_iter().flatten().collect::<Vec<_>>().join(" ");
    let name = from["username"].as_str().map(|u| format!("@{u}")).unwrap_or(name);
    let h = Heard {
        user: from["id"].to_string().trim_matches('"').to_string(),
        name,
        private,
        to_me: private || named || replied,
        text: text.trim().to_string(),
        place: Place { chat: chat["id"].to_string(), reply_to: Some(m["message_id"].to_string()), thread: None },
    };
    if h.user == "null" {
        return;
    }
    e.channel_heard(bot_id, ChannelKind::Telegram, era, h).await;
}

async fn press(e: &Arc<Engine>, bot_id: &str, era: u64, q: &Value) {
    let user = q["from"]["id"].to_string();
    let data = q["data"].as_str().unwrap_or("").to_string();
    let at = Posted { chat: q["message"]["chat"]["id"].to_string(), id: q["message"]["message_id"].to_string() };
    let press_id = format!("tg{}", q["id"].as_str().unwrap_or(""));
    let said = e.channel_press(bot_id, ChannelKind::Telegram, era, &press_id, &user, &data, &at).await;
    if let Some((token, _, sv)) = e.channel_current(bot_id, ChannelKind::Telegram, era) {
        let mut body = json!({"callback_query_id": q["id"]});
        if let Some(t) = said {
            body["text"] = json!(t);
        }
        let _ = call(&sv, &token, "answerCallbackQuery", body, Duration::from_secs(10)).await;
    }
}
