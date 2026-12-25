//! docs/CHANNELS.md, against local stand-ins for Telegram, Discord and Slack, with the Demo agent as each bot's agent:
//! a token kept in the keystore's stand-in and never sent back; the owner bound by a code she sends; one polite
//! refusal to anyone else, once; her messages as jobs at the channel's level, their answers streamed back; the bot's
//! name and face set there; requests allowed from Telegram only by the owner, once, only what was shown; and the
//! engine refusing any address that is not this computer. No real service and no real agent is ever reached.

mod channels_standin;
mod common;

use std::time::Duration;

use channels_standin::StandIn;
use common::*;
use lumen_client::Client;
use lumen_proto::*;
use serde_json::json;

async fn world() -> (StandIn, Harness, Client, Events) {
    // SAFETY: every test of this binary sets the same value before its engine starts.
    unsafe { std::env::set_var("LUMEN_KEYSTORE_STANDIN", "memory") };
    let s = StandIn::start().await;
    let sv = s.services();
    let h = Harness::with(move |c| c.services = sv).await;
    let (c, _, ev) = h.client().await;
    (s, h, c, ev)
}

async fn lumi(c: &Client, access: Access) -> Bot {
    let id = c.call::<BotsGet>(BotsGetParams::default()).await.unwrap().bots[0].id.clone();
    let mut p: BotPutParams = serde_json::from_value(json!({"id": id})).unwrap();
    p.on = Some(true);
    p.agent_id = Some("fake".into());
    p.access = Some(access);
    c.call::<BotsPut>(p).await.unwrap().bot
}

async fn put(c: &Client, p: serde_json::Value) -> BotChannels {
    c.call::<ChannelPut>(serde_json::from_value(p).unwrap()).await.unwrap()
}

async fn channels(c: &Client, bot: &str) -> BotChannels {
    c.call::<ChannelGet>(ChannelGetParams { bot_id: bot.into() }).await.unwrap()
}

/// r17-terms: the account that sent the code is the owner only once she says yes on her own device.
async fn confirm(c: &Client, bot: &str, kind: ChannelKind) -> BotChannel {
    until_channel(c, bot, kind, |x| x.claim.is_some()).await;
    let k = serde_json::to_value(kind).unwrap();
    put(c, json!({"botId": bot, "kind": k, "confirm": true})).await;
    until_channel(c, bot, kind, |x| x.owner.is_some()).await
}

/// Waits until the bot's channel of this kind holds what `f` wants.
async fn until_channel(c: &Client, bot: &str, kind: ChannelKind, f: impl Fn(&BotChannel) -> bool) -> BotChannel {
    for _ in 0..400 {
        if let Some(ch) = channels(c, bot).await.channels.into_iter().find(|x| x.kind == kind)
            && f(&ch)
        {
            return ch;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the channel never got there: {:?}", channels(c, bot).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn telegram_answers_only_the_owner_it_was_bound_to() {
    let (s, _h, c, _ev) = world().await;
    let b = lumi(&c, Access::Auto).await;
    let ch = put(&c, json!({"botId": b.id, "kind": "telegram", "token": "tg-secret-token", "on": true})).await;
    // The token is kept and never sent back.
    assert!(!serde_json::to_string(&ch).unwrap().contains("tg-secret-token"));
    let ch = until_channel(&c, &b.id, ChannelKind::Telegram, |x| x.state == ChannelState::Binding && x.handle.is_some()).await;
    assert!(ch.token);
    assert_eq!(ch.handle.as_deref(), Some("@lumi_helper_bot"));
    assert_eq!(ch.access, Access::Plan, "a channel starts at Plan");
    let code = ch.code.clone().expect("a binding code");
    assert_eq!(code.len(), 6);
    // Its name and descriptions were set there (BOTS-51).
    s.until("its name set", |c| c.iter().any(|c| c.path.ends_with("/setMyName") && c.body["name"] == "Lumi")).await;
    assert!(s.calls_to("/setMyDescription")[0].body["description"].as_str().unwrap().contains("A Lumen bot"));

    // While the code waits nobody can be told from her: a direct message that is not the code gets no answer, and a
    // wrong code counts against it.
    s.tg_message(99, 99, true, "hello?");
    s.tg_message(99, 99, true, &code.chars().rev().collect::<String>());
    // A code in a group binds nobody.
    s.tg_message(99, -5, false, &format!("@lumi_helper_bot {code}"));
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert!(channels(&c, &b.id).await.channels[0].owner.is_none());

    // The code, from her, in a direct message, makes a claim; it binds her once she says yes in Lumen (r17-terms).
    s.tg_message(42, 42, true, &format!("/start {code}"));
    let ch = until_channel(&c, &b.id, ChannelKind::Telegram, |x| x.claim.is_some()).await;
    assert!(ch.owner.is_none(), "a code alone binds nobody");
    assert_eq!(ch.claim.as_ref().unwrap().id, "42");
    s.until("asked to say yes", |c| c.iter().any(|c| c.path.ends_with("/sendMessage") && c.body["chat_id"] == 42
        && c.body["text"].as_str().is_some_and(|t| t.contains("say yes in Lumen")))).await;
    // Until then it starts nothing.
    s.tg_message(42, 42, true, "tool: spawn_agent {\"text\":\"hello\",\"agentId\":\"fake\"}");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !s.calls_to("/sendMessage").iter().any(|c| c.body["text"].as_str().is_some_and(|t| t.contains("demo agent"))),
        "a claim starts no job"
    );
    let ch = confirm(&c, &b.id, ChannelKind::Telegram).await;
    assert_eq!(ch.owner.as_ref().unwrap().id, "42");
    assert_eq!(ch.state, ChannelState::Ready);
    assert!(ch.code.is_none(), "the code is used up");
    s.until("hello", |c| c.iter().any(|c| c.path.ends_with("/sendMessage") && c.body["chat_id"] == 42)).await;

    // A stranger is told once, and never again.
    s.tg_message(77, 77, true, "hello again");
    s.until("one refusal", |c| c.iter().any(|c| c.path.ends_with("/sendMessage") && c.body["chat_id"] == 77)).await;
    s.tg_message(77, 77, true, "and again");
    s.tg_message(99, 99, true, "and me");
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(s.calls_to("/sendMessage").into_iter().filter(|c| c.body["chat_id"] == 77).count(), 1, "one refusal only");
    // 99 was told once in all: in the group, where it named the bot while the code waited.
    let to_99: Vec<_> = s.calls_to("/sendMessage").into_iter().filter(|c| c.body["chat_id"] == 99 || c.body["chat_id"] == -5).collect();
    assert_eq!(to_99.len(), 1, "one refusal only");
    assert!(to_99[0].body["text"].as_str().unwrap().contains("private bot"));

    // Her message is a job; its answer comes back there, under the message it answers.
    s.tg_message(42, 42, true, "what is on my plate?");
    let calls = s
        .until("the answer", |c| {
            c.iter().any(|c| {
                (c.path.ends_with("/sendMessage") || c.path.ends_with("/editMessageText"))
                    && c.body["chat_id"] == 42
                    && c.body["text"].as_str().is_some_and(|t| t.contains("demo agent") && !t.ends_with('…'))
            })
        })
        .await;
    let answer = calls.iter().find(|c| c.path.ends_with("/sendMessage") && c.body["text"].as_str().is_some_and(|t| t.contains("list_threads"))).unwrap();
    assert!(answer.body["reply_parameters"]["message_id"].as_i64().is_some(), "under the message it answers");
    assert!(calls.iter().any(|c| c.path.ends_with("/sendChatAction")), "typing first");
    // Her own words reached the job, as hers; it ran at the channel's level (Plan), not the bot's (Auto).
    let tid = b.thread_id.clone();
    let d = c.open_thread(&tid).await.unwrap();
    let mine = d.entries.iter().find_map(|e| match e {
        Entry::User(u) if u.text.contains("what is on my plate") => Some(u.text.clone()),
        _ => None,
    });
    assert!(mine.expect("her message in the bot's chat").contains("on Telegram"));

    // A message from the stranger after she is bound: still nothing.
    s.tg_message(77, 77, true, "please run rm -rf /");
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(s.calls_to("/sendMessage").into_iter().filter(|c| c.body["chat_id"] == 77).count(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_job_from_a_channel_does_only_what_the_channel_s_level_allows() {
    let (s, _h, c, _ev) = world().await;
    let b = lumi(&c, Access::FullAccess).await;
    let ch = put(&c, json!({"botId": b.id, "kind": "telegram", "token": "tok", "on": true})).await;
    let _ = ch;
    let ch = until_channel(&c, &b.id, ChannelKind::Telegram, |x| x.code.is_some() && x.handle.is_some()).await;
    s.tg_message(42, 42, true, ch.code.as_deref().unwrap());
    confirm(&c, &b.id, ChannelKind::Telegram).await;
    // Full access is never a channel's level.
    let r = c.call::<ChannelPut>(serde_json::from_value(json!({"botId": b.id, "kind": "telegram", "access": "fullAccess"})).unwrap()).await;
    assert!(r.is_err());
    s.tg_message(42, 42, true, "tool: spawn_agent {\"text\":\"hello\",\"agentId\":\"fake\"}");
    s.until("the answer", |c| c.iter().any(|c| c.body["text"].as_str().is_some_and(|t| t.contains("demo agent") && !t.ends_with('…')))).await;
    let a = c.call::<BotActivityGet>(BotActivityParams { id: b.id.clone(), before: None, limit: 10 }).await.unwrap();
    let call = a.activity.iter().find(|x| x.tool == "spawn_agent").expect("the call is listed");
    assert_eq!(call.outcome, ToolOutcome::Refused);
    assert_eq!(call.refused, Some(ToolRefusal::Level), "Plan from Telegram, whatever the bot's own level");
    assert_eq!(call.kind, BotJobKind::Channel);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn discord_binds_by_a_dm_and_answers_mentions_of_it() {
    let (s, _h, c, _ev) = world().await;
    let b = lumi(&c, Access::Plan).await;
    put(&c, json!({"botId": b.id, "kind": "discord", "token": "dc-token", "on": true})).await;
    let ch = until_channel(&c, &b.id, ChannelKind::Discord, |x| x.handle.is_some() && x.code.is_some()).await;
    let ident = s.inner.lock().unwrap().identify.clone().expect("identified");
    assert_eq!(ident["d"]["token"], "dc-token");
    // Its face and its nickname in its server (BOTS-51).
    s.until("its face", |c| c.iter().any(|c| c.path.ends_with("/users/@me") && c.body["avatar"].as_str().is_some_and(|a| a.starts_with("data:image/png;base64,")))).await;
    s.until("its nickname", |c| c.iter().any(|c| c.path.ends_with("/guilds/G1/members/@me") && c.body["nick"] == "Lumi")).await;
    assert!(s.calls().iter().all(|c| c.path.starts_with("/discord") && (c.auth == "Bot dc-token" || c.path.contains("/interactions/"))));
    // A code in a server's channel binds nobody: only a direct message does.
    let code = ch.code.unwrap();
    s.discord("MESSAGE_CREATE", json!({"id": "1", "channel_id": "C1", "guild_id": "G1", "author": {"id": "U42", "username": "sam"}, "content": format!("<@B1> {code}"), "mentions": [{"id": "B1"}]})).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(channels(&c, &b.id).await.channels[0].owner.is_none());
    s.discord("MESSAGE_CREATE", json!({"id": "2", "channel_id": "D42", "author": {"id": "U42", "username": "sam", "global_name": "Sam"}, "content": code, "mentions": []})).await;
    let ch = confirm(&c, &b.id, ChannelKind::Discord).await;
    assert_eq!(ch.owner.unwrap().name, "Sam");
    // Her message in a server without naming the bot is not for it; naming it is.
    s.discord("MESSAGE_CREATE", json!({"id": "3", "channel_id": "C1", "guild_id": "G1", "author": {"id": "U42", "username": "sam"}, "content": "just chatting", "mentions": []})).await;
    s.discord("MESSAGE_CREATE", json!({"id": "4", "channel_id": "C1", "guild_id": "G1", "author": {"id": "U42", "username": "sam"}, "content": "<@B1> how are the builds?", "mentions": [{"id": "B1"}]})).await;
    let calls = s.until("the answer in C1", |c| c.iter().any(|c| c.path.contains("/channels/C1/messages") && c.body["content"].as_str().is_some_and(|t| t.contains("demo agent") && !t.ends_with('…')))).await;
    assert!(calls.iter().all(|c| !c.body["content"].as_str().unwrap_or("").contains("just chatting")));
    let first = calls.iter().find(|c| c.path.ends_with("/channels/C1/messages") && c.method == "POST" && c.body["content"].as_str().is_some_and(|t| t.contains("list_threads"))).unwrap();
    assert_eq!(first.body["message_reference"]["message_id"], "4");
    assert_eq!(first.body["allowed_mentions"]["parse"], json!([]), "it never pings anyone");
    // A stranger naming it is told once.
    s.discord("MESSAGE_CREATE", json!({"id": "5", "channel_id": "C1", "guild_id": "G1", "author": {"id": "U9", "username": "x"}, "content": "<@B1> hi", "mentions": [{"id": "B1"}]})).await;
    s.until("a refusal", |c| c.iter().any(|c| c.body["content"].as_str().is_some_and(|t| t.contains("private bot")) && c.body["message_reference"]["message_id"] == "5")).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slack_through_socket_mode_with_every_envelope_acknowledged() {
    let (s, _h, c, _ev) = world().await;
    let b = lumi(&c, Access::Plan).await;
    // Slack needs both tokens.
    put(&c, json!({"botId": b.id, "kind": "slack", "token": "xoxb-1", "on": true})).await;
    let ch = until_channel(&c, &b.id, ChannelKind::Slack, |x| x.state == ChannelState::Failed).await;
    assert!(ch.problem.unwrap().contains("app-level"));
    put(&c, json!({"botId": b.id, "kind": "slack", "appToken": "xapp-1"})).await;
    let r = c.call::<ChannelPut>(serde_json::from_value(json!({"botId": b.id, "kind": "telegram", "appToken": "x"})).unwrap()).await;
    assert!(r.is_err(), "only Slack takes an app-level token");
    put(&c, json!({"botId": b.id, "kind": "slack", "on": false})).await;
    put(&c, json!({"botId": b.id, "kind": "slack", "on": true})).await;
    let ch = until_channel(&c, &b.id, ChannelKind::Slack, |x| x.state == ChannelState::Binding && x.handle.is_some()).await;
    assert!(ch.token && ch.app_token);
    let open = s.calls_to("/apps.connections.open");
    assert_eq!(open.last().unwrap().auth, "Bearer xapp-1");
    let code = ch.code.unwrap();
    s.slack(json!({"type": "message", "channel_type": "im", "channel": "DM1", "user": "U42", "text": code, "ts": "1.1"})).await;
    confirm(&c, &b.id, ChannelKind::Slack).await;
    s.slack(json!({"type": "app_mention", "channel": "C9", "user": "U42", "text": "<@UBOT> summarise today", "ts": "2.2"})).await;
    let calls = s.until("the answer", |c| c.iter().any(|c| (c.path.ends_with("/chat.update") || c.path.ends_with("/chat.postMessage")) && c.body["text"].as_str().is_some_and(|t| t.contains("demo agent") && !t.ends_with('…')))).await;
    let post = calls.iter().find(|c| c.path.ends_with("/chat.postMessage") && c.body["channel"] == "C9" && c.body["text"].as_str().is_some_and(|t| t.contains("list_threads"))).unwrap();
    assert_eq!(post.body["username"], "Lumi", "under the bot's own name");
    assert_eq!(post.body["thread_ts"], "2.2", "in the thread it was asked in");
    assert_eq!(post.auth, "Bearer xoxb-1");
    assert!(s.inner.lock().unwrap().acks.len() >= 2, "every envelope acknowledged");
}

async fn asks(ev: &mut Events, tid: &str) {
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.attention.kind == AttentionKind::Request)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_request_is_allowed_from_telegram_only_by_her_once_and_only_as_shown() {
    let (s, h, c, mut ev) = world().await;
    let b = lumi(&c, Access::Plan).await;
    put(&c, json!({"botId": b.id, "kind": "telegram", "token": "tok", "on": true})).await;
    let ch = until_channel(&c, &b.id, ChannelKind::Telegram, |x| x.code.is_some() && x.handle.is_some()).await;
    s.tg_message(42, 42, true, ch.code.as_deref().unwrap());
    confirm(&c, &b.id, ChannelKind::Telegram).await;
    // Off at first: a request goes nowhere.
    let dir = h.repo("proj");
    let p = c.call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None }).await.unwrap().project;
    let mk = |text: &str| ThreadCreateParams {
        project_id: Some(p.id.clone()),
        agent_id: "fake".into(),
        model: None,
        effort: None,
        access: Access::AcceptEdits,
        text: text.into(),
        worktree: None,
        base: None,
        attachments: None,
        mentions: None,
    };
    let t1 = c.create_thread(mk("run the command")).await.unwrap();
    asks(&mut ev, &t1).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(s.calls_to("/sendMessage").iter().all(|c| c.body["reply_markup"].is_null() || c.body["reply_markup"]["inline_keyboard"] == json!([])));
    c.call::<ThreadStop>(IdParams { id: t1.clone() }).await.unwrap();

    put(&c, json!({"botId": b.id, "kind": "telegram", "approvals": true})).await;
    let r = c.call::<ChannelPut>(serde_json::from_value(json!({"botId": b.id, "kind": "slack", "approvals": true})).unwrap()).await;
    assert!(r.is_err(), "requests are answered from Telegram or Discord");
    let t2 = c.create_thread(mk("run the command")).await.unwrap();
    asks(&mut ev, &t2).await;
    let Some(Pending::Request(req)) = c.open_thread(&t2).await.unwrap().pending.first().cloned() else { panic!("a request") };
    assert_eq!(req.command.as_deref(), Some("npm test"));
    let calls = s.until("the request with its keys", |c| c.iter().any(|c| c.body["reply_markup"]["inline_keyboard"][0][0]["text"] == "Allow")).await;
    let sent = calls.iter().rev().find(|c| c.body["reply_markup"]["inline_keyboard"][0][0]["text"] == "Allow").unwrap().clone();
    assert_eq!(sent.body["chat_id"], 42, "to her own chat");
    let text = sent.body["text"].as_str().unwrap();
    assert!(text.contains("```\nnpm test\n```"), "the command, whole: {text}");
    let data = sent.body["reply_markup"]["inline_keyboard"][0][0]["callback_data"].as_str().unwrap().to_string();
    let sent_id = {
        // The id the stand-in gave that message: the last sendMessage answered before now.
        let g = s.inner.lock().unwrap();
        g.message_id
    };
    let press = |id: &str, user: i64, message: i64| {
        json!({"callback_query": {"id": id, "from": {"id": user, "is_bot": false, "first_name": "x"}, "data": data,
            "message": {"message_id": message, "chat": {"id": 42, "type": "private"}}}})
    };
    // A press from anyone else does nothing and is told nothing.
    s.telegram(press("cb-stranger-1", 99, sent_id));
    s.until("the stranger's press answered", |c| c.iter().any(|c| c.path.ends_with("/answerCallbackQuery") && c.body["callback_query_id"] == "cb-stranger-1")).await;
    let a = s.calls_to("/answerCallbackQuery");
    assert!(a.last().unwrap().body["text"].is_null(), "nothing said to a stranger");
    assert!(matches!(c.open_thread(&t2).await.unwrap().pending.first(), Some(Pending::Request(_))), "still waits");
    // Hers allows it, once.
    s.telegram(press("cb-owner-1", 42, sent_id));
    ev.until_idle(&t2).await;
    s.until("told she allowed it", |c| c.iter().any(|c| c.path.ends_with("/editMessageText") && c.body["text"].as_str().is_some_and(|t| t.contains("Allowed by you on Telegram")))).await;
    let told = s.calls_to("/answerCallbackQuery").into_iter().find(|c| c.body["callback_query_id"] == "cb-owner-1").unwrap();
    assert_eq!(told.body["text"], "Allowed, once.");
    // The same press again is taken once; another press now is told it was answered.
    s.telegram(press("cb-owner-1", 42, sent_id));
    s.telegram(press("cb-owner-2", 42, sent_id));
    s.until("the second press", |c| c.iter().any(|c| c.body["callback_query_id"] == "cb-owner-2")).await;
    let second = s.calls_to("/answerCallbackQuery").into_iter().find(|c| c.body["callback_query_id"] == "cb-owner-2").unwrap();
    assert_eq!(second.body["text"], "This was answered already.");

    // Anything but one plain command (here an edit) is sent with no keys: answer it in Lumen.
    let mut edit = mk("change the readme");
    edit.access = Access::Plan;
    let t3 = c.create_thread(edit).await.unwrap();
    asks(&mut ev, &t3).await;
    let Some(Pending::Request(req3)) = c.open_thread(&t3).await.unwrap().pending.first().cloned() else { panic!("a request") };
    assert_ne!(req3.tool, RequestTool::Run);
    let calls = s.until("told to answer in Lumen", |c| c.iter().any(|c| c.body["text"].as_str().is_some_and(|t| t.contains("Answer this in Lumen")))).await;
    let last = calls.iter().rev().find(|c| c.body["text"].as_str().is_some_and(|t| t.contains("Answer this in Lumen"))).unwrap();
    assert!(last.body["reply_markup"].is_null());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_token_says_so_and_a_removed_channel_takes_its_token() {
    let (s, _h, c, _ev) = world().await;
    let b = lumi(&c, Access::Plan).await;
    put(&c, json!({"botId": b.id, "kind": "telegram", "token": "refused", "on": true})).await;
    let ch = until_channel(&c, &b.id, ChannelKind::Telegram, |x| x.state == ChannelState::Failed).await;
    assert!(ch.problem.unwrap().contains("BotFather"));
    s.inner.lock().unwrap().refuse_gateway = true;
    put(&c, json!({"botId": b.id, "kind": "discord", "token": "bad", "on": true})).await;
    let ch = until_channel(&c, &b.id, ChannelKind::Discord, |x| x.state == ChannelState::Failed).await;
    assert!(ch.problem.unwrap().contains("Reset it"));
    let after = c.call::<ChannelRemove>(ChannelRemoveParams { bot_id: b.id.clone(), kind: ChannelKind::Telegram }).await.unwrap();
    assert!(after.channels.iter().all(|x| x.kind != ChannelKind::Telegram));
    // Turned back on with no token, it has none to use.
    put(&c, json!({"botId": b.id, "kind": "telegram", "on": true})).await;
    let ch = until_channel(&c, &b.id, ChannelKind::Telegram, |x| x.state == ChannelState::Failed).await;
    assert!(!ch.token);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_engine_reaches_no_real_service_while_it_runs_the_fake_agent() {
    // SAFETY: as every test here.
    unsafe { std::env::set_var("LUMEN_KEYSTORE_STANDIN", "memory") };
    // The real services' addresses, with the fake agent: refused before anything is sent.
    let h = Harness::with(|c| c.services = lumen_engine::bots::Services { standins_only: false, ..Default::default() }).await;
    let (c, _, _ev) = h.client().await;
    let b = lumi(&c, Access::Plan).await;
    put(&c, json!({"botId": b.id, "kind": "telegram", "token": "123:abc", "on": true})).await;
    let ch = until_channel(&c, &b.id, ChannelKind::Telegram, |x| x.problem.is_some()).await;
    assert!(ch.problem.unwrap().contains("not this computer"), "the real Telegram is never called from a test");
}
