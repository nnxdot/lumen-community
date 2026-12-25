//! Slack (BOTS-09): her own Slack app in Socket Mode, so no address of this computer is ever needed. Two tokens: the
//! bot token (`xoxb-`, for the Web API) and the app-level token (`xapp-`, with `connections:write`, for the socket).
//! A direct message to the app and a mention of it (`app_mention`) reach the bot; every envelope is acknowledged.
//! Answers are posted under the bot's own name (`username`, which needs `chat:write.customize`; without it, under the
//! app's name, and Settings says so). Slack takes a bot's picture only from the app's settings.

use std::{sync::Arc, time::Duration};

use futures_util::{SinkExt, StreamExt};
use lumen_proto::*;
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

use super::{Heard, Place, Posted, Services, http};
use crate::engine::Engine;

async fn api(sv: &Services, token: &str, method: &str, body: &Value) -> Result<Value, String> {
    let url = format!("{}/{method}", sv.slack.trim_end_matches('/'));
    let bearer = format!("Bearer {token}");
    let a = http::json(&url, sv.standins_only, "POST", &[("Authorization", &bearer)], Some(body), Duration::from_secs(20))
        .await?;
    let v = a.json();
    if a.ok() && v.get("ok").and_then(Value::as_bool) == Some(true) {
        return Ok(v);
    }
    Err(v.get("error").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| format!("Slack answered {}", a.status)))
}

pub(super) async fn send(sv: &Services, token: &str, at: &Place, text: &str, name: &str) -> Result<Posted, String> {
    let mut body = json!({"channel": at.chat, "text": text, "unfurl_links": false});
    if let Some(t) = &at.thread {
        body["thread_ts"] = json!(t);
    }
    if !name.is_empty() {
        body["username"] = json!(name);
    }
    let v = match api(sv, token, "chat.postMessage", &body).await {
        Err(e) if e == "missing_scope" && !name.is_empty() => {
            body.as_object_mut().map(|o| o.remove("username"));
            api(sv, token, "chat.postMessage", &body).await?
        }
        r => r?,
    };
    let ts = v["ts"].as_str().ok_or("Slack gave no message time")?.to_string();
    Ok(Posted { chat: v["channel"].as_str().unwrap_or(&at.chat).to_string(), id: ts })
}

pub(super) async fn edit(sv: &Services, token: &str, p: &Posted, text: &str) -> Result<(), String> {
    api(sv, token, "chat.update", &json!({"channel": p.chat, "ts": p.id, "text": text})).await.map(|_| ())
}

/// Slack shows the name with each message; whether it may (`chat:write.customize`) is learnt when it first posts.
pub(super) async fn profile(_e: &Arc<Engine>, _bot_id: &str, _gen: u64, _bot: &Bot) -> Result<(), String> {
    Ok(())
}

pub(super) async fn run(e: Arc<Engine>, bot_id: Id, era: u64) {
    let kind = ChannelKind::Slack;
    let mut wait = 2u64;
    loop {
        let Some((token, app, sv)) = e.channel_current(&bot_id, kind, era) else { return };
        // Who it is: the bot's own user, to know a mention and never answer itself.
        match api(&sv, &token, "auth.test", &json!({})).await {
            Ok(v) => {
                let me = v["user_id"].as_str().unwrap_or("").to_string();
                let handle = v["user"].as_str().map(|u| format!("@{u}")).unwrap_or_default();
                e.channel_me(&bot_id, kind, era, me, handle, vec![]);
            }
            Err(x) if matches!(x.as_str(), "invalid_auth" | "not_authed" | "account_inactive" | "token_revoked") => {
                let p = "Slack didn't take the bot token (xoxb-). Copy it again from OAuth & Permissions.".to_string();
                e.channel_state(&bot_id, kind, era, ChannelState::Failed, Some(p));
                return;
            }
            Err(x) => {
                e.channel_state(&bot_id, kind, era, ChannelState::Connecting, Some(format!("Slack can't be reached ({x}).")));
                tokio::time::sleep(Duration::from_secs(wait)).await;
                wait = (wait * 2).min(60);
                continue;
            }
        }
        let url = match api(&sv, &app, "apps.connections.open", &json!({})).await {
            Ok(v) => v["url"].as_str().unwrap_or("").to_string(),
            Err(x) if matches!(x.as_str(), "invalid_auth" | "not_authed" | "not_allowed_token_type") => {
                let p = "Slack didn't take the app-level token (xapp-). Make one with connections:write under Basic Information.".to_string();
                e.channel_state(&bot_id, kind, era, ChannelState::Failed, Some(p));
                return;
            }
            Err(x) => {
                e.channel_state(&bot_id, kind, era, ChannelState::Connecting, Some(format!("Slack can't be reached ({x}).")));
                tokio::time::sleep(Duration::from_secs(wait)).await;
                wait = (wait * 2).min(60);
                continue;
            }
        };
        match session(&e, &bot_id, era, &url, &sv).await {
            Ok(()) => wait = 2,
            Err(None) => return,
            Err(Some(why)) => {
                e.channel_state(&bot_id, kind, era, ChannelState::Connecting, Some(format!("Slack can't be reached ({why}).")));
                tokio::time::sleep(Duration::from_secs(wait)).await;
                wait = (wait * 2).min(60);
            }
        }
    }
}

/// One socket: until Slack asks to reconnect (`Ok`), the channel is no longer current (`Err(None)`), or it fails.
async fn session(e: &Arc<Engine>, bot_id: &str, era: u64, url: &str, sv: &Services) -> Result<(), Option<String>> {
    let mut ws = http::socket(url, sv.standins_only).await.map_err(Some)?;
    while let Some(m) = ws.next().await {
        if e.channel_current(bot_id, ChannelKind::Slack, era).is_none() {
            let _ = ws.close(None).await;
            return Err(None);
        }
        let text = match m {
            Ok(Message::Text(t)) => t.to_string(),
            Ok(Message::Close(_)) => return Ok(()),
            Ok(_) => continue,
            Err(x) => return Err(Some(x.to_string())),
        };
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        if let Some(env) = v["envelope_id"].as_str() {
            ws.send(Message::text(json!({"envelope_id": env}).to_string())).await.map_err(|x| Some(x.to_string()))?;
        }
        match v["type"].as_str() {
            Some("hello") => {
                let owned = e.lock().channels.rec(bot_id, ChannelKind::Slack).is_some_and(|r| r.owner.is_some());
                let state = if owned { ChannelState::Ready } else { ChannelState::Binding };
                e.channel_state(bot_id, ChannelKind::Slack, era, state, None);
            }
            Some("disconnect") => return Ok(()),
            Some("events_api") => {
                let ev = v["payload"]["event"].clone();
                let e2 = e.clone();
                let b = bot_id.to_string();
                tokio::spawn(async move { heard(&e2, &b, era, &ev).await });
            }
            _ => {}
        }
    }
    Err(Some("closed".into()))
}

async fn heard(e: &Arc<Engine>, bot_id: &str, era: u64, ev: &Value) {
    if ev["bot_id"].is_string() || ev["subtype"].is_string() {
        return;
    }
    let kind = ev["type"].as_str().unwrap_or("");
    let private = ev["channel_type"].as_str() == Some("im");
    if !(kind == "app_mention" || (kind == "message" && private)) {
        return;
    }
    let me = e.lock().channels.rec(bot_id, ChannelKind::Slack).and_then(|r| r.me.clone()).unwrap_or_default();
    let mut text = ev["text"].as_str().unwrap_or("").to_string();
    if !me.is_empty() {
        text = text.replace(&format!("<@{me}>"), "");
    }
    let ts = ev["ts"].as_str().unwrap_or("").to_string();
    let user = ev["user"].as_str().unwrap_or("").to_string();
    let h = Heard {
        name: user.clone(),
        user,
        private,
        to_me: true,
        text: text.trim().to_string(),
        place: Place {
            chat: ev["channel"].as_str().unwrap_or("").to_string(),
            reply_to: None,
            thread: Some(ev["thread_ts"].as_str().map(str::to_string).unwrap_or(ts)).filter(|_| !private),
        },
    };
    e.channel_heard(bot_id, ChannelKind::Slack, era, h).await;
}
