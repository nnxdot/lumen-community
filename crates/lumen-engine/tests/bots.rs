//! Lumi and bots (docs/BOTS.md) through the client, with the Demo agent as each bot's agent: Lumi made once and off,
//! a chat job and its activity, each of Lumen's tools allowed and refused by the bot's level, the caps, a mention, a
//! watch raising one notice per event and none when quiet, Pause all, a bot turned off, two bots not talking unless
//! asked (and never onward, three asks a job), and everything kept across a restart. No real agent is ever started.

mod common;

use common::*;
use lumen_client::Client;
use lumen_proto::*;

async fn bots(c: &Client) -> BotsState {
    c.call::<BotsGet>(BotsGetParams::default()).await.unwrap()
}

async fn put(c: &Client, p: BotPutParams) -> Bot {
    c.call::<BotsPut>(p).await.unwrap().bot
}

fn change(id: &str) -> BotPutParams {
    BotPutParams {
        id: Some(id.into()),
        name: None,
        face: None,
        agent_id: None,
        model: None,
        effort: None,
        brief: None,
        access: None,
        caps: None,
        on: None,
        watch: None,
        order: None,
        talk: None,
    }
}

/// Lumi, turned on and running on the Demo agent at `access`.
async fn lumi(c: &Client, access: Access) -> Bot {
    let id = bots(c).await.bots[0].id.clone();
    put(c, BotPutParams { on: Some(true), agent_id: Some("fake".into()), access: Some(access), ..change(&id) }).await
}

/// Sends to a bot and waits for its job to end; the job's reply.
async fn job(c: &Client, ev: &mut Events, bot: &Bot, text: &str) -> AgentEntry {
    let before = reply_id(c, &bot.thread_id).await;
    let r =
        c.call::<BotSend>(BotSendParams { id: bot.id.clone(), text: text.into(), attachments: vec![] }).await.unwrap();
    assert!(r.started, "{r:?}");
    after(c, ev, bot, before).await
}

/// The id of a bot's last reply, if any.
async fn reply_id(c: &Client, tid: &str) -> Option<Id> {
    let d = c.open_thread(tid).await.unwrap();
    c.call::<ThreadClose>(IdParams { id: tid.into() }).await.unwrap();
    d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.id.clone()) } else { None })
}

/// Waits for a bot's job that began after the reply `before` to end, and gives its reply.
async fn after(c: &Client, ev: &mut Events, bot: &Bot, before: Option<Id>) -> AgentEntry {
    loop {
        if let Ok(d) = c.open_thread(&bot.thread_id).await {
            c.call::<ThreadClose>(IdParams { id: bot.thread_id.clone() }).await.unwrap();
            let last =
                d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.clone()) } else { None });
            if let Some(a) = last
                && Some(&a.id) != before.as_ref()
                && a.state != AgentEntryState::Working
            {
                return a;
            }
        }
        ev.until(|e| matches!(e, Event::Bot(b) if b.bot.id == bot.id && b.bot.run != RunState::Working)).await;
    }
}

/// Waits for a bot's job, started elsewhere, to end.
async fn ended(c: &Client, ev: &mut Events, bot: &Bot) -> AgentEntry {
    ev.until(|e| matches!(e, Event::Bot(b) if b.bot.id == bot.id && b.bot.run == RunState::Working)).await;
    after(c, ev, bot, None).await
}

/// Its tool calls, oldest first (round 13: the rows that are not calls are `rows`).
async fn activity(c: &Client, bot: &str) -> Vec<BotActivity> {
    let mut a = rows(c, bot).await;
    a.retain(|x| x.what.is_none());
    a
}

/// Every row of its activity, oldest first.
async fn rows(c: &Client, bot: &str) -> Vec<BotActivity> {
    let mut a = c
        .call::<BotActivityGet>(BotActivityParams { id: bot.into(), before: None, limit: 100 })
        .await
        .unwrap()
        .activity;
    a.reverse();
    a
}

/// The outcome of each call in a reply's activity, in order: `ok`, or the refusal.
fn outcomes(a: &[BotActivity]) -> Vec<String> {
    a.iter()
        .map(|x| match x.refused {
            Some(r) => format!("{}:{}", x.tool, r.as_str()),
            None => format!("{}:{}", x.tool, x.outcome.as_str()),
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lumi_is_made_once_off_and_kept() {
    let mut h = Harness::new().await;
    let (c, snap, _ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == "bots"));
    // A peek (a thread's "@") makes nobody.
    assert!(c.call::<BotsGet>(BotsGetParams { peek: true }).await.unwrap().bots.is_empty());
    let s = bots(&c).await;
    assert_eq!(s.bots.len(), 1);
    let l = &s.bots[0];
    assert!(l.lumi && !l.on && l.access == Access::Plan, "{l:?}");
    assert_eq!(l.name, "Lumi");
    assert!(l.brief.contains("Lumi"));
    assert_eq!(bots(&c).await.bots.len(), 1, "made once");
    // Its conversation is never in the lists.
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert!(snap.threads.iter().all(|t| t.id != l.thread_id));
    // Removed, she is not made again.
    c.call::<BotsRemove>(IdParams { id: l.id.clone() }).await.unwrap();
    assert!(bots(&c).await.bots.is_empty());
    let scout = put(
        &c,
        BotPutParams {
            id: None,
            name: Some("Scout".into()),
            agent_id: Some("fake".into()),
            brief: Some("Short.".into()),
            ..change("")
        },
    )
    .await;
    assert!(scout.on && scout.access == Access::Plan);
    assert!(h.home().join("bots").join(&scout.id).join("memory").is_dir(), "a memory folder of its own");
    // The same name twice is refused; a bad face too.
    assert!(
        c.call::<BotsPut>(BotPutParams {
            id: None,
            name: Some("scout".into()),
            agent_id: Some("fake".into()),
            ..change("")
        })
        .await
        .is_err()
    );
    let bad = BotFace { blot: None, color: "red".into(), initials: "S".into(), picture: None };
    assert!(c.call::<BotsPut>(BotPutParams { face: Some(bad), ..change(&scout.id) }).await.is_err());
    drop(c);
    h.shutdown().await;
    h.running = Some(lumen_engine::start(config(&h.home(), None), Some(0)).await.expect("starts again"));
    let (c, _, _) = h.client().await;
    let s = bots(&c).await;
    assert_eq!(s.bots.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), vec!["Scout"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chat_job_calls_tools_and_lists_them() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "hello there")).await.unwrap();
    ev.until_idle(&tid).await;
    let l = lumi(&c, Access::Plan).await;
    let reply = job(&c, &mut ev, &l, "What needs me?").await;
    assert_eq!(reply.state, AgentEntryState::Done);
    // The default call: list_threads, a tool step in the job, and the person's thread in its answer.
    assert_eq!(reply.steps[0].title.as_deref(), Some("mcp__lumen__list_threads"));
    assert!(reply.text.contains(&tid), "{}", reply.text);
    assert!(!reply.text.contains(&l.thread_id), "its own conversation is not one of the person's threads");
    let a = activity(&c, &l.id).await;
    assert_eq!(outcomes(&a), vec!["list_threads:ok"]);
    assert_eq!(a[0].job_thread_id, l.thread_id);
    assert_eq!(a[0].job_entry_id.as_deref(), Some(reply.id.as_str()));
    // A bot's conversation takes no thread.send: only bot.send.
    assert!(c.send(&l.thread_id, "behind its back").await.is_err());
    // The guard's counts.
    let b = bots(&c).await.bots.into_iter().find(|b| b.id == l.id).unwrap();
    assert_eq!((b.runs_hour, b.runs_day), (1, 1));
    // A shell event never named its conversation.
    for e in ev.drain() {
        if let Event::Shell(s) = e {
            assert_ne!(s.thread.id, l.thread_id);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_tool_is_allowed_and_refused_by_level() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let dir = h.repo("proj");
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    // A thread at Plan that waits on a request to run a command, one at Auto-edit that asks a question.
    let asks = c.create_thread(create(Some(&p.id), Access::Plan, "needs permission")).await.unwrap();
    ev.until(
        |e| matches!(e, Event::Shell(s) if s.thread.id == asks && s.thread.attention.kind == AttentionKind::Request),
    )
    .await;
    let Some(Pending::Request(req)) = c.open_thread(&asks).await.unwrap().pending.first().cloned() else {
        panic!("a request")
    };
    let high = c.create_thread(create(Some(&p.id), Access::FullAccess, "hello")).await.unwrap();
    ev.until_idle(&high).await;

    let calls = |pid: &str| {
        format!(
            "tool: list_threads {{}}\ntool: read_thread {{\"threadId\":\"{asks}\"}}\ntool: list_inbox {{}}\n\
tool: ask_thread {{\"threadId\":\"{asks}\",\"text\":\"carry on\"}}\n\
tool: spawn_agent {{\"projectId\":\"{}\",\"text\":\"hello from a bot\",\"agentId\":\"fake\"}}\n\
tool: answer_inbox {{\"pendingId\":\"{pid}\",\"decision\":\"allow\"}}",
            p.id
        )
    };
    // Plan reads and tells; it changes nothing.
    let l = lumi(&c, Access::Plan).await;
    job(&c, &mut ev, &l, &calls(&req.id)).await;
    assert_eq!(
        outcomes(&activity(&c, &l.id).await),
        vec![
            "list_threads:ok",
            "read_thread:ok",
            "list_inbox:ok",
            "ask_thread:level",
            "spawn_agent:level",
            "answer_inbox:not-started"
        ]
    );
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert_eq!(snap.threads.len(), 2, "nothing was started");

    // Auto-edit: it may message a thread at its level or below and deny, never allow a command.
    let l = put(&c, BotPutParams { access: Some(Access::AcceptEdits), ..change(&l.id) }).await;
    let text = format!(
        "tool: ask_thread {{\"threadId\":\"{high}\",\"text\":\"go\"}}\ntool: answer_inbox {{\"pendingId\":\"{}\",\"decision\":\"allow\"}}\ntool: spawn_agent {{\"text\":\"x\"}}",
        req.id
    );
    job(&c, &mut ev, &l, &text).await;
    let a = activity(&c, &l.id).await;
    assert_eq!(outcomes(&a[6..]), vec!["ask_thread:above", "answer_inbox:not-started", "spawn_agent:level"]);
    // Its message reaches the thread at Plan: queued behind the request.
    job(&c, &mut ev, &l, &format!("tool: ask_thread {{\"threadId\":\"{asks}\",\"text\":\"carry on\"}}")).await;
    assert_eq!(outcomes(&activity(&c, &l.id).await[9..]), vec!["ask_thread:ok"]);

    // Auto: it starts a thread at Auto or below, never above.
    let l = put(&c, BotPutParams { access: Some(Access::Auto), ..change(&l.id) }).await;
    let text = format!(
        "tool: spawn_agent {{\"projectId\":\"{}\",\"text\":\"hello from a bot\",\"access\":\"fullAccess\"}}\ntool: spawn_agent {{\"projectId\":\"{}\",\"text\":\"hello from a bot\"}}",
        p.id, p.id
    );
    job(&c, &mut ev, &l, &text).await;
    assert_eq!(outcomes(&activity(&c, &l.id).await[10..]), vec!["spawn_agent:level", "spawn_agent:ok"]);
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    let made = snap.threads.iter().find(|t| t.title.starts_with("From Lumi")).expect("a thread it started");
    assert_eq!(made.access, Access::Auto);

    // Full access (a held key in the app): never in a thread it did not start (BOTS-65), though its level allows it.
    let l = put(&c, BotPutParams { access: Some(Access::FullAccess), ..change(&l.id) }).await;
    job(&c, &mut ev, &l, &format!("tool: answer_inbox {{\"pendingId\":\"{}\",\"decision\":\"allow\"}}", req.id)).await;
    assert_eq!(outcomes(&activity(&c, &l.id).await[12..]), vec!["answer_inbox:not-started"]);
    assert!(c.open_thread(&asks).await.unwrap().pending.iter().any(|p| p.id() == Some(req.id.as_str())), "still asks");
    // In a thread it started, it may allow the command, once.
    let spawn =
        format!("tool: spawn_agent {{\"projectId\":\"{}\",\"text\":\"needs permission\",\"access\":\"plan\"}}", p.id);
    job(&c, &mut ev, &l, &spawn).await;
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    let mine = snap
        .threads
        .iter()
        .find(|t| t.title.starts_with("From Lumi") && t.title.contains("needs permission"))
        .expect("the thread it started")
        .id
        .clone();
    let mine_req = loop {
        if let Some(Pending::Request(r)) = c.open_thread(&mine).await.unwrap().pending.first().cloned() {
            break r;
        }
        ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == mine && s.thread.attention.kind == AttentionKind::Request))
            .await;
    };
    job(&c, &mut ev, &l, &format!("tool: answer_inbox {{\"pendingId\":\"{}\",\"decision\":\"allow\"}}", mine_req.id))
        .await;
    assert_eq!(outcomes(&activity(&c, &l.id).await[13..]), vec!["spawn_agent:ok", "answer_inbox:ok"]);
    assert!(
        c.open_thread(&mine).await.unwrap().pending.iter().all(|p| p.id() != Some(mine_req.id.as_str())),
        "allowed"
    );
    // Unknown and badly called tools are said so, and listed too.
    job(&c, &mut ev, &l, "tool: delete_everything {}\ntool: read_thread {}").await;
    assert_eq!(outcomes(&activity(&c, &l.id).await[15..]), vec!["delete_everything:failed", "read_thread:bad"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_caps_off_and_busy() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let l = lumi(&c, Access::Plan).await;
    let l = put(&c, BotPutParams { caps: Some(BotCaps { hour: 2, day: 2 }), ..change(&l.id) }).await;
    let send = |t: &str| c.call::<BotSend>(BotSendParams { id: l.id.clone(), text: t.into(), attachments: vec![] });
    job(&c, &mut ev, &l, "one").await;
    // Busy: a second message while it works is refused, not queued.
    assert!(send("slow").await.unwrap().started);
    assert_eq!(send("again").await.unwrap().refused, Some(BotRefusal::Busy));
    c.call::<ThreadStop>(IdParams { id: l.thread_id.clone() }).await.unwrap();
    ev.until(|e| matches!(e, Event::Bot(b) if b.bot.id == l.id && b.bot.run != RunState::Working)).await;
    assert_eq!(send("three").await.unwrap().refused, Some(BotRefusal::Hour));
    assert!(
        c.call::<BotsPut>(BotPutParams { caps: Some(BotCaps { hour: 5, day: 2 }), ..change(&l.id) }).await.is_err(),
        "hour above day"
    );
    let l = put(&c, BotPutParams { caps: Some(BotCaps { hour: 10, day: 60 }), on: Some(false), ..change(&l.id) }).await;
    assert_eq!(send("off").await.unwrap().refused, Some(BotRefusal::Off));
    let l = put(&c, BotPutParams { on: Some(true), ..change(&l.id) }).await;
    assert!(send("on again").await.unwrap().started);
    ended(&c, &mut ev, &l).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_mention_answers_in_the_chat_and_as_a_note() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "hello there")).await.unwrap();
    ev.until_idle(&tid).await;
    let before = c.open_thread(&tid).await.unwrap().entries.len();
    let l = lumi(&c, Access::Plan).await;
    let r = c
        .call::<BotMention>(BotMentionParams { aside: None,
            bot_id: l.id.clone(),
            thread_id: tid.clone(),
            text: "Is this stuck?".into(),
        })
        .await
        .unwrap();
    assert!(r.started);
    let reply = ended(&c, &mut ev, &l).await;
    // The person's words in its chat, with the thread named.
    let d = c.open_thread(&l.thread_id).await.unwrap();
    let Some(Entry::User(u)) = d.entries.iter().rev().find(|e| matches!(e, Entry::User(_))) else { panic!() };
    assert!(u.text.contains(&tid) && u.text.contains("Is this stuck?"), "{}", u.text);
    // The note in the thread; the thread's agent got nothing (no new message, no run).
    let d = c.open_thread(&tid).await.unwrap();
    let Some(Entry::Notice(n)) = d.entries.last() else { panic!("a notice") };
    assert_eq!(n.notice, Notice::BotNote);
    let note = n.bot.as_ref().unwrap();
    assert_eq!((note.kind, note.bot_id.as_str()), (BotNoteKind::Answer, l.id.as_str()));
    assert_eq!(note.text.as_deref(), Some(reply.text.trim()));
    assert_eq!(d.entries.len(), before + 1);
    assert!(d.entries[before..].iter().all(|e| !matches!(e, Entry::User(_) | Entry::Agent(_))));
    let root = n.id.clone();
    let aside = |id| BotMentionParams { aside: Some(id), bot_id: l.id.clone(), thread_id: tid.clone(), text: "Why?".into() };
    assert!(c.call::<BotMention>(aside("missing".into())).await.is_err());
    assert!(c.call::<BotMention>(aside(root.clone())).await.unwrap().started);
    ended(&c, &mut ev, &l).await;
    let d = c.open_thread(&tid).await.unwrap();
    let Some(Entry::Notice(child)) = d.entries.last() else { panic!("aside") };
    assert_eq!(child.related_entry.as_ref(), Some(&root));
    assert_eq!(child.detail.as_deref(), Some("Why?"));
    assert!(d.entries[before..].iter().all(|e| matches!(e,Entry::Notice(_))));
    // A mention in a bot's own conversation is refused.
    assert!(
        c.call::<BotMention>(BotMentionParams { aside: None,
            bot_id: l.id.clone(),
            thread_id: l.thread_id.clone(),
            text: "x".into()
        })
        .await
        .is_err()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_watch_raises_one_notice_per_event_and_none_when_quiet() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let l = lumi(&c, Access::Plan).await;
    let w = BotWatch { scope: WatchScope::All, needs: true, fails: true, finishes: true, ..BotWatch::default() };
    let l = put(&c, BotPutParams { watch: Some(w), ..change(&l.id) }).await;
    // Nothing happens: no notice, no line, no job.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(ev.drain().iter().all(|e| !matches!(e, Event::Alert(_) | Event::Entry(_))));

    // A question: one notice, in Lumi's name, and a line in her chat. Answered, the run finishes: one more.
    let tid = c.create_thread(create(None, Access::FullAccess, "ask a question")).await.unwrap();
    let seen = ev.until(|e| matches!(e, Event::Alert(_))).await;
    let Some(Event::Alert(a)) = seen.last() else { panic!() };
    assert_eq!(
        (a.alert.kind, a.alert.bot_id.as_deref(), a.alert.bot_name.as_deref()),
        (AlertKind::Question, Some(l.id.as_str()), Some("Lumi"))
    );
    let pid = a.alert.pending_id.clone().unwrap();
    c.call::<PendingAnswer>(PendingAnswerParams {
        id: pid,
        decision: None,
        scope: None,
        note: None,
        choice_id: Some("vitest".into()),
        text: None,
        ..Default::default()
    })
    .await
    .unwrap();
    let seen = ev.until(|e| matches!(e, Event::Alert(a) if a.alert.kind == AlertKind::Finished)).await;
    assert_eq!(seen.iter().filter(|e| matches!(e, Event::Alert(_))).count(), 1, "one notice per event");
    let d = c.open_thread(&l.thread_id).await.unwrap();
    let lines: Vec<BotNoteKind> = d
        .entries
        .iter()
        .filter_map(|e| if let Entry::Notice(n) = e { n.bot.as_ref().map(|b| b.kind) } else { None })
        .collect();
    assert_eq!(lines, vec![BotNoteKind::Needs, BotNoteKind::Finished]);
    c.call::<ThreadClose>(IdParams { id: l.thread_id.clone() }).await.unwrap();

    // Quiet hours: the line is written, no notice goes.
    c.call::<AlertsSet>(AlertsSetParams {
        kinds: None,
        quiet: Some(Some(AlertQuiet { from: 0, to: 1439 })),
        paused: None,
        ..Default::default()
    })
    .await
    .unwrap();
    c.send(&tid, "fail now").await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Failed)).await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(ev.drain().iter().all(|e| !matches!(e, Event::Alert(_))), "none when quiet");
    let d = c.open_thread(&l.thread_id).await.unwrap();
    assert!(
        matches!(d.entries.last(), Some(Entry::Notice(n)) if n.bot.as_ref().is_some_and(|b| b.kind == BotNoteKind::Failed))
    );
    c.call::<ThreadClose>(IdParams { id: l.thread_id.clone() }).await.unwrap();

    // Limits: said once at the threshold, not again until under it.
    let l =
        put(&c, BotPutParams { watch: Some(BotWatch { limit_pct: Some(20), ..BotWatch::default() }), ..change(&l.id) })
            .await;
    c.call::<AlertsSet>(AlertsSetParams { kinds: None, quiet: Some(None), ..Default::default() }).await.unwrap();
    let u = c.create_thread(create(None, Access::FullAccess, "usage")).await.unwrap();
    let seen = ev.until(|e| matches!(e, Event::Alert(a) if a.alert.kind == AlertKind::Limit)).await;
    let Some(Event::Alert(a)) = seen.last() else { panic!() };
    assert_eq!(
        (a.alert.pct, a.alert.agent_id.as_str(), a.alert.bot_id.as_deref()),
        (Some(25), "fake", Some(l.id.as_str()))
    );
    ev.until_idle(&u).await;
    c.send(&u, "usage").await.unwrap();
    ev.until_run_ends(&u).await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(ev.drain().iter().all(|e| !matches!(e, Event::Alert(_))), "the same limit is said once");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pause_all_stops_and_holds_everything() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let l = lumi(&c, Access::Plan).await;
    let l = put(
        &c,
        BotPutParams { watch: Some(BotWatch { scope: WatchScope::All, ..BotWatch::default() }), ..change(&l.id) },
    )
    .await;
    assert!(
        c.call::<BotSend>(BotSendParams { id: l.id.clone(), text: "slow".into(), attachments: vec![] })
            .await
            .unwrap()
            .started
    );
    ev.until(|e| matches!(e, Event::Bot(b) if b.bot.run == RunState::Working)).await;
    let s = c.call::<BotsPause>(BotsPauseParams { paused: true }).await.unwrap();
    assert!(s.paused);
    ev.until(|e| matches!(e, Event::Bots(b) if b.bots.paused)).await;
    assert_eq!(bots(&c).await.bots[0].run, RunState::Idle, "its job was stopped");
    let r =
        c.call::<BotSend>(BotSendParams { id: l.id.clone(), text: "hello".into(), attachments: vec![] }).await.unwrap();
    assert_eq!(r.refused, Some(BotRefusal::Paused));
    // Watching is held too: the question's notice is the engine's own, not Lumi's.
    c.create_thread(create(None, Access::FullAccess, "ask a question")).await.unwrap();
    let seen = ev.until(|e| matches!(e, Event::Alert(_))).await;
    let Some(Event::Alert(a)) = seen.last() else { panic!() };
    assert!(a.alert.bot_id.is_none());
    c.call::<BotsPause>(BotsPauseParams { paused: false }).await.unwrap();
    assert!(
        c.call::<BotSend>(BotSendParams { id: l.id.clone(), text: "hello".into(), attachments: vec![] })
            .await
            .unwrap()
            .started
    );
    ended(&c, &mut ev, &l).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_bots_talk_only_when_asked_and_never_onward() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let l = lumi(&c, Access::Plan).await;
    let s = put(&c, BotPutParams { id: None, name: Some("Scout".into()), agent_id: Some("fake".into()), ..change("") })
        .await;
    // Not asked by the person: refused, and Scout ran nothing.
    job(&c, &mut ev, &l, &format!("Look around.\ntool: ask_bot {{\"bot\":\"{}\",\"text\":\"hi\"}}", s.id)).await;
    assert_eq!(outcomes(&activity(&c, &l.id).await), vec!["ask_bot:not-asked"]);
    assert_eq!(bots(&c).await.bots[1].runs_hour, 0);
    // Asked by name: Scout answers (its own job, kind asked); its answer comes back to Lumi.
    let inner = serde_json::json!({"bot": "Scout", "text": "What do you see?\ntool: ask_bot {\"bot\":\"Lumi\",\"text\":\"and you?\"}"});
    let reply = job(&c, &mut ev, &l, &format!("Ask Scout what it sees.\ntool: ask_bot {inner}")).await;
    assert!(reply.text.contains("Scout answered"), "{}", reply.text);
    let sa = activity(&c, &s.id).await;
    // Scout, asked, may not ask onward.
    assert!(sa.iter().all(|a| a.kind == BotJobKind::Asked));
    assert!(outcomes(&sa).contains(&"ask_bot:onward".to_string()), "{:?}", outcomes(&sa));
    // Three asks a job, then no more.
    let ask = "tool: ask_bot {\"bot\":\"Scout\",\"text\":\"again\"}";
    job(&c, &mut ev, &l, &format!("Ask Scout four times.\n{ask}\n{ask}\n{ask}\n{ask}")).await;
    let la = outcomes(&activity(&c, &l.id).await);
    assert_eq!(&la[la.len() - 4..], &["ask_bot:ok", "ask_bot:ok", "ask_bot:ok", "ask_bot:asks-used"]);
    // An asked bot that is off is not run.
    put(&c, BotPutParams { on: Some(false), ..change(&s.id) }).await;
    job(&c, &mut ev, &l, &format!("Ask Scout.\n{ask}")).await;
    assert_eq!(outcomes(&activity(&c, &l.id).await).last().unwrap(), "ask_bot:off");
}

/// BOTS-65: a bot asked by another works at the lower of the two levels, as the current Lumen's `ask_bot_level`:
/// a Plan bot cannot have a Full-access bot act for it, and a Full-access bot asking a Plan bot gets Plan.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_asked_bot_works_at_the_lower_of_the_two_levels() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let l = lumi(&c, Access::Plan).await;
    let s = put(
        &c,
        BotPutParams {
            id: None,
            name: Some("Scout".into()),
            agent_id: Some("fake".into()),
            access: Some(Access::FullAccess),
            ..change("")
        },
    )
    .await;
    let inner = |t: &str| serde_json::json!({"bot": "Scout", "text": format!("Start one.\ntool: spawn_agent {{\"text\":\"{t}\"}}\ntool: ask_thread {{\"threadId\":\"x\",\"text\":\"go\"}}")});
    job(&c, &mut ev, &l, &format!("Ask Scout to start a thread.\ntool: ask_bot {}", inner("from scout"))).await;
    let sa = activity(&c, &s.id).await;
    assert_eq!(outcomes(&sa), vec!["spawn_agent:level", "ask_thread:level"], "held to Lumi's Plan");
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert!(snap.threads.iter().all(|t| !t.title.contains("from scout")), "nothing was started");
    // The other way round: Lumi at Full access asking Scout at Plan gets Scout's Plan.
    put(&c, BotPutParams { access: Some(Access::FullAccess), ..change(&l.id) }).await;
    let s = put(&c, BotPutParams { access: Some(Access::Plan), ..change(&s.id) }).await;
    job(&c, &mut ev, &l, &format!("Ask Scout to start a thread.\ntool: ask_bot {}", inner("again from scout"))).await;
    assert_eq!(outcomes(&activity(&c, &s.id).await[2..]), vec!["spawn_agent:level", "ask_thread:level"]);
    // Asked by a Full-access Lumi, a Full-access Scout may start one.
    let s = put(&c, BotPutParams { access: Some(Access::FullAccess), ..change(&s.id) }).await;
    let l2 = bots(&c).await.bots.into_iter().find(|b| b.id == l.id).unwrap();
    job(&c, &mut ev, &l2, &format!("Ask Scout to start a thread.\ntool: ask_bot {}", inner("third from scout"))).await;
    assert_eq!(outcomes(&activity(&c, &s.id).await[4..5]), vec!["spawn_agent:ok"]);
}

/// Round 13: the richer log. A job ends with a row of its own whose id its calls carry, with what began it, its agent
/// and its calls; what it told the person is a row with the note; a change it watches but does not tell of (finishes
/// off) is a quiet `saw` row; a change to its settings is a `set` row, from and to.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn its_activity_holds_what_it_told_ran_saw_and_what_was_changed() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let l = lumi(&c, Access::Plan).await;
    let reply = job(&c, &mut ev, &l, "What needs me?").await;
    let all = rows(&c, &l.id).await;
    let call = all.iter().find(|x| x.what.is_none()).expect("its call");
    let done = all.iter().find(|x| x.what == Some(BotActivityWhat::Job)).expect("the job's row");
    assert!(done.job_id.is_some() && call.job_id == done.job_id, "{call:?} {done:?}");
    assert_eq!(done.said.as_deref(), Some("What needs me?"));
    assert_eq!((done.calls, done.agent_id.as_deref(), done.outcome), (Some(1), Some("fake"), ToolOutcome::Ok));
    assert_eq!(done.job_entry_id.as_deref(), Some(reply.id.as_str()));
    assert!(done.ms.is_some_and(|m| m >= 0) && done.stopped.is_none());

    // A change to what it watches: one set row, from and to. Then every thread, finishes off.
    let p = BotWatch { scope: WatchScope::Projects, needs: true, fails: true, finishes: false, ..BotWatch::default() };
    put(&c, BotPutParams { watch: Some(p), ..change(&l.id) }).await;
    let set: Vec<BotSetChange> = rows(&c, &l.id).await.into_iter().filter_map(|x| x.set).collect();
    let last = set.last().expect("a set row");
    assert_eq!((last.field, last.to.as_str()), (BotSetField::Watch, "projects"), "{set:?}");
    let w = BotWatch { scope: WatchScope::All, needs: true, fails: true, finishes: false, ..BotWatch::default() };
    let l = put(&c, BotPutParams { watch: Some(w), ..change(&l.id) }).await;
    let set: Vec<BotSetChange> = rows(&c, &l.id).await.into_iter().filter_map(|x| x.set).collect();
    assert_eq!(
        set.last(),
        Some(&BotSetChange { field: BotSetField::Watch, from: "projects".into(), to: "all".into() })
    );

    // A question: told, with its note. Answered, the run finishes, which it watches and keeps to itself.
    let tid = c.create_thread(create(None, Access::FullAccess, "ask a question")).await.unwrap();
    let seen = ev.until(|e| matches!(e, Event::Alert(_))).await;
    let Some(Event::Alert(a)) = seen.last() else { panic!() };
    c.call::<PendingAnswer>(PendingAnswerParams {
        id: a.alert.pending_id.clone().unwrap(),
        decision: None,
        scope: None,
        note: None,
        choice_id: Some("vitest".into()),
        text: None,
        ..Default::default()
    })
    .await
    .unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Idle)).await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let all = rows(&c, &l.id).await;
    let told = all.iter().find(|x| x.what == Some(BotActivityWhat::Told)).expect("told");
    assert_eq!(
        (told.thread_id.as_deref(), told.note.as_ref().map(|n| n.kind)),
        (Some(tid.as_str()), Some(BotNoteKind::Needs))
    );
    let saw = all.iter().find(|x| x.what == Some(BotActivityWhat::Saw)).expect("saw");
    assert_eq!(
        (saw.thread_id.as_deref(), saw.note.as_ref().map(|n| n.kind)),
        (Some(tid.as_str()), Some(BotNoteKind::Finished))
    );
    // An app before round 13 reads them as calls it can name.
    assert_eq!((told.tool.as_str(), saw.tool.as_str(), done.tool.as_str()), ("tell", "saw", "job"));
}


#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn lumi_gets_the_destination_reply_without_a_wait_flag() {
    let h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "unrelated earlier turn")).await.unwrap();
    ev.until_idle(&tid).await;
    let l = lumi(&c, Access::Auto).await;
    let reply = job(&c, &mut ev, &l, &format!(
        r#"tool: ask_thread {{"threadId":"{tid}","text":"check the blue marker"}}"#
    )).await;
    assert_eq!(reply.state, AgentEntryState::Done);
    assert!(reply.text.contains("<thread-answer>") && reply.text.contains("blue marker"), "{}",reply.text);
    assert!(!reply.text.contains("unrelated earlier turn"));
}
