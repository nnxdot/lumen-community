//! Her own Discord bot (BOTS-10): the Gateway (a WebSocket the bot keeps open while the channel is on, with the
//! heartbeat Discord asks for), and the REST API for messages. It asks only for messages in servers and direct
//! messages, whose text Discord includes for a mention of the bot and for a DM without any privileged intent. A press
//! of Allow or Deny arrives on the Gateway as an interaction and is answered there. Its face is set with `PATCH
//! /users/@me` and its name as its nickname in each server it is in.

use std::{sync::Arc, time::Duration};

use futures_util::{SinkExt, StreamExt};
use lumen_proto::*;
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

use super::{Button, Heard, Place, Posted, Services, http};
use crate::engine::Engine;

/// GUILD_MESSAGES and DIRECT_MESSAGES.
const INTENTS: u64 = (1 << 9) | (1 << 12);

fn auth(token: &str) -> String {
    format!("Bot {token}")
}

async fn rest(sv: &Services, token: &str, method: &str, path: &str, body: Option<&Value>) -> Result<Value, (u16, String)> {
    let url = format!("{}{path}", sv.discord.trim_end_matches('/'));
    let a = http::json(&url, sv.standins_only, method, &[("Authorization", &auth(token))], body, Duration::from_secs(20))
        .await
        .map_err(|e| (0, e))?;
    let v = a.json();
    if a.ok() {
        return Ok(v);
    }
    let said = v.get("message").and_then(Value::as_str).unwrap_or("no reason given").to_string();
    Err((a.status, format!("Discord answered {}: {said}", a.status)))
}

fn components(buttons: &[Button]) -> Value {
    if buttons.is_empty() {
        return json!([]);
    }
    json!([{"type": 1, "components": buttons.iter().map(|b| json!({"type": 2, "style": if b.danger { 4 } else { 3 }, "label": b.label, "custom_id": b.data})).collect::<Vec<_>>()}])
}

pub(super) async fn send(sv: &Services, token: &str, at: &Place, text: &str, buttons: &[Button]) -> Result<Posted, String> {
    let mut body = json!({"content": text, "allowed_mentions": {"parse": []}, "components": components(buttons)});
    if let Some(r) = &at.reply_to {
        body["message_reference"] = json!({"message_id": r, "fail_if_not_exists": false});
    }
    let v = rest(sv, token, "POST", &format!("/channels/{}/messages", at.chat), Some(&body)).await.map_err(|(_, e)| e)?;
    let id = v.get("id").and_then(Value::as_str).ok_or("Discord gave no message id")?.to_string();
    Ok(Posted { chat: at.chat.clone(), id })
}

pub(super) async fn edit(sv: &Services, token: &str, p: &Posted, text: &str, buttons: &[Button]) -> Result<(), String> {
    let body = json!({"content": text, "allowed_mentions": {"parse": []}, "components": components(buttons)});
    rest(sv, token, "PATCH", &format!("/channels/{}/messages/{}", p.chat, p.id), Some(&body)).await.map(|_| ()).map_err(|(_, e)| e)
}

pub(super) async fn typing(sv: &Services, token: &str, at: &Place) -> Result<(), String> {
    rest(sv, token, "POST", &format!("/channels/{}/typing", at.chat), None).await.map(|_| ()).map_err(|(_, e)| e)
}

/// The direct-message channel with a user.
pub(super) async fn dm(sv: &Services, token: &str, user: &str) -> Result<String, String> {
    let v = rest(sv, token, "POST", "/users/@me/channels", Some(&json!({"recipient_id": user}))).await.map_err(|(_, e)| e)?;
    v.get("id").and_then(Value::as_str).map(str::to_string).ok_or("Discord opened no direct message".into())
}

/// Its picture (the bot's face) and its nickname in each server (the bot's name).
pub(super) async fn profile(e: &Arc<Engine>, bot_id: &str, era: u64, bot: &Bot, png: Option<Vec<u8>>) -> Result<(), String> {
    let (token, _, sv) = e.channel_current(bot_id, ChannelKind::Discord, era).ok_or("the channel is off")?;
    let guilds = e.lock().channels.rec(bot_id, ChannelKind::Discord).map(|r| r.guilds.clone()).unwrap_or_default();
    if let Some(png) = png {
        let avatar = format!("data:image/png;base64,{}", super::face::base64(&png));
        rest(&sv, &token, "PATCH", "/users/@me", Some(&json!({"avatar": avatar}))).await.map_err(|(_, e)| e)?;
    }
    for g in guilds.iter().take(20) {
        let nick = crate::util::cap_chars(&bot.name, 32);
        rest(&sv, &token, "PATCH", &format!("/guilds/{g}/members/@me"), Some(&json!({"nick": nick}))).await.map_err(|(_, e)| e)?;
    }
    Ok(())
}

/// The Gateway while the channel is on.
pub(super) async fn run(e: Arc<Engine>, bot_id: Id, era: u64) {
    let kind = ChannelKind::Discord;
    let mut wait = 2u64;
    loop {
        let Some((token, _, sv)) = e.channel_current(&bot_id, kind, era) else { return };
        match session(&e, &bot_id, era, &token, &sv).await {
            Ok(()) => wait = 2,
            Err(Stop::Refused) => {
                let p = "Discord didn't take the bot token. Reset it on the Bot page and give the new one.".to_string();
                e.channel_state(&bot_id, kind, era, ChannelState::Failed, Some(p));
                return;
            }
            Err(Stop::Gone) => return,
            Err(Stop::Again(why)) => {
                e.channel_state(&bot_id, kind, era, ChannelState::Connecting, Some(format!("Discord can't be reached ({why}).")));
            }
        }
        tokio::time::sleep(Duration::from_secs(wait)).await;
        wait = (wait * 2).min(60);
    }
}

enum Stop {
    Refused,
    Gone,
    Again(String),
}

async fn session(e: &Arc<Engine>, bot_id: &str, era: u64, token: &str, sv: &Services) -> Result<(), Stop> {
    let mut ws = http::socket(&sv.discord_gateway, sv.standins_only).await.map_err(Stop::Again)?;
    let mut beat: Option<tokio::time::Interval> = None;
    let mut seq: Value = Value::Null;
    loop {
        enum Ev {
            Frame(Option<Result<Message, tokio_tungstenite::tungstenite::Error>>),
            Beat,
        }
        let ev = tokio::select! {
            m = ws.next() => Ev::Frame(m),
            _ = tick(&mut beat) => Ev::Beat,
        };
        let frame = match ev {
            Ev::Frame(m) => m,
            Ev::Beat => {
                if e.channel_current(bot_id, ChannelKind::Discord, era).is_none() {
                    let _ = ws.close(None).await;
                    return Err(Stop::Gone);
                }
                ws.send(Message::text(json!({"op": 1, "d": seq}).to_string())).await.map_err(|x| Stop::Again(x.to_string()))?;
                continue;
            }
        };
        let text = match frame {
            Some(Ok(Message::Text(t))) => t.to_string(),
            Some(Ok(Message::Close(c))) => {
                let code = c.map(|c| u16::from(c.code)).unwrap_or(0);
                return Err(if code == 4004 { Stop::Refused } else { Stop::Again(format!("closed {code}")) });
            }
            Some(Ok(_)) => continue,
            Some(Err(x)) => return Err(Stop::Again(x.to_string())),
            None => return Err(Stop::Again("closed".into())),
        };
        if e.channel_current(bot_id, ChannelKind::Discord, era).is_none() {
            let _ = ws.close(None).await;
            return Err(Stop::Gone);
        }
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        if !v["s"].is_null() {
            seq = v["s"].clone();
        }
        match v["op"].as_i64() {
            Some(10) => {
                let ms = v["d"]["heartbeat_interval"].as_u64().unwrap_or(41_250).max(1000);
                let mut b = tokio::time::interval(Duration::from_millis(ms));
                b.tick().await;
                beat = Some(b);
                let identify = json!({"op": 2, "d": {"token": token, "intents": INTENTS,
                    "properties": {"os": std::env::consts::OS, "browser": "lumen-next", "device": "lumen-next"}}});
                ws.send(Message::text(identify.to_string())).await.map_err(|x| Stop::Again(x.to_string()))?;
            }
            Some(1) => {
                ws.send(Message::text(json!({"op": 1, "d": seq}).to_string())).await.map_err(|x| Stop::Again(x.to_string()))?;
            }
            Some(7) | Some(9) => return Err(Stop::Again("Discord asked to reconnect".into())),
            Some(0) => match v["t"].as_str() {
                Some("READY") => {
                    let me = v["d"]["user"]["id"].as_str().unwrap_or("").to_string();
                    let handle = v["d"]["user"]["username"].as_str().unwrap_or("").to_string();
                    let guilds = v["d"]["guilds"]
                        .as_array()
                        .map(|g| g.iter().filter_map(|x| x["id"].as_str().map(str::to_string)).collect())
                        .unwrap_or_default();
                    e.channel_me(bot_id, ChannelKind::Discord, era, me, handle, guilds);
                }
                Some("MESSAGE_CREATE") => {
                    let e2 = e.clone();
                    let (b, d) = (bot_id.to_string(), v["d"].clone());
                    tokio::spawn(async move { heard(&e2, &b, era, &d).await });
                }
                Some("INTERACTION_CREATE") if v["d"]["type"].as_i64() == Some(3) => {
                    let e2 = e.clone();
                    let (b, d) = (bot_id.to_string(), v["d"].clone());
                    let sv2 = sv.clone();
                    tokio::spawn(async move { press(&e2, &b, era, &sv2, &d).await });
                }
                _ => {}
            },
            _ => {}
        }
    }
}

/// The next heartbeat, or never before Discord said how often.
async fn tick(beat: &mut Option<tokio::time::Interval>) {
    match beat {
        Some(b) => {
            b.tick().await;
        }
        None => std::future::pending::<()>().await,
    }
}

async fn heard(e: &Arc<Engine>, bot_id: &str, era: u64, m: &Value) {
    let author = &m["author"];
    if author["bot"].as_bool() == Some(true) {
        return;
    }
    let me = e.lock().channels.rec(bot_id, ChannelKind::Discord).and_then(|r| r.me.clone()).unwrap_or_default();
    let private = m["guild_id"].is_null();
    let named = !me.is_empty()
        && m["mentions"].as_array().is_some_and(|a| a.iter().any(|u| u["id"].as_str() == Some(me.as_str())));
    let mut text = m["content"].as_str().unwrap_or("").to_string();
    if !me.is_empty() {
        text = text.replace(&format!("<@{me}>"), "").replace(&format!("<@!{me}>"), "");
    }
    let name = author["global_name"].as_str().or(author["username"].as_str()).unwrap_or("someone").to_string();
    let h = Heard {
        user: author["id"].as_str().unwrap_or("").to_string(),
        name,
        private,
        to_me: private || named,
        text: text.trim().to_string(),
        place: Place {
            chat: m["channel_id"].as_str().unwrap_or("").to_string(),
            reply_to: m["id"].as_str().map(str::to_string),
            thread: None,
        },
    };
    e.channel_heard(bot_id, ChannelKind::Discord, era, h).await;
}

async fn press(e: &Arc<Engine>, bot_id: &str, era: u64, sv: &Services, i: &Value) {
    let user = i["member"]["user"]["id"].as_str().or(i["user"]["id"].as_str()).unwrap_or("").to_string();
    let data = i["data"]["custom_id"].as_str().unwrap_or("").to_string();
    let at = Posted {
        chat: i["channel_id"].as_str().unwrap_or("").to_string(),
        id: i["message"]["id"].as_str().unwrap_or("").to_string(),
    };
    let press_id = format!("dc{}", i["id"].as_str().unwrap_or(""));
    let said = e.channel_press(bot_id, ChannelKind::Discord, era, &press_id, &user, &data, &at).await;
    // An interaction is answered once: a private line to whoever pressed, or nothing visible.
    let (iid, itok) = (i["id"].as_str().unwrap_or(""), i["token"].as_str().unwrap_or(""));
    let body = match said {
        Some(t) => json!({"type": 4, "data": {"content": t, "flags": 64}}),
        None => json!({"type": 6}),
    };
    let url = format!("{}/interactions/{iid}/{itok}/callback", sv.discord.trim_end_matches('/'));
    let _ = http::json(&url, sv.standins_only, "POST", &[], Some(&body), Duration::from_secs(10)).await;
}
