//! Lumen's tools for agents (docs/TOOLS.md), against the table in that file: it is read here, a caller is started at
//! each level (a thread's run, and a bot's job), each tool's ordinary call is made through the run's own address on
//! the one server, and each cell is checked (`yes`: made, `no`: refused by level and nothing done, `—`: not given).
//! Then the rules beside the table: Plan changes nothing, never above the caller, a thread it started, giving never
//! more than it has, the switch, the server's door (127.0.0.1, the token, no web page) and a dead token, her own MCP
//! servers (kept, their secrets in the keystore stand-in and never sent back) handed to an agent for one run, and the
//! agent's own Preview tools answered by her pane. The Demo agent and the stand-ins only; nothing leaves this computer.

mod common;

use std::{collections::HashMap, path::Path, time::Duration};

use common::*;
use lumen_client::Client;
use lumen_proto::*;
use serde_json::{Value, json};

/// One row of the table.
#[derive(Debug, Clone)]
struct Row {
    name: String,
    kind: String,
    /// Plan, Auto-edit, Auto, Full access: `yes`, `no` or `—`.
    cells: [String; 4],
    bot: String,
}

/// The table, read from docs/TOOLS.md.
fn table() -> Vec<Row> {
    let doc = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/TOOLS.md")).unwrap();
    let start = doc.find("<!-- tools-table -->").expect("the table's start");
    let end = doc.find("<!-- /tools-table -->").expect("the table's end");
    doc[start..end]
        .lines()
        .filter(|l| l.starts_with("| `"))
        .map(|l| {
            let c: Vec<String> = l.trim_matches('|').split('|').map(|x| x.trim().to_string()).collect();
            Row {
                name: c[0].trim_matches('`').to_string(),
                kind: c[1].clone(),
                cells: [c[2].clone(), c[3].clone(), c[4].clone(), c[5].clone()],
                bot: c[6].clone(),
            }
        })
        .collect()
}

#[test]
fn the_table_is_the_engine_s_catalogue() {
    let rows = table();
    assert_eq!(rows.len(), lumen_engine::tools::TOOLS.len() + 1, "every tool and ask_bot, once");
    for t in lumen_engine::tools::TOOLS {
        let r = rows.iter().find(|r| r.name == t.name).unwrap_or_else(|| panic!("{} is not in TOOLS.md", t.name));
        assert_eq!(r.kind, t.kind.as_str(), "{}", t.name);
        for (i, level) in Access::ALL.iter().enumerate() {
            let want = if !t.threads {
                "—"
            } else if level.rank() >= t.kind.needs().rank() {
                "yes"
            } else {
                "no"
            };
            assert_eq!(r.cells[i], want, "{} at {level:?}", t.name);
        }
        assert_eq!(r.bot, if t.bots { "yes" } else { "—" }, "{} for a bot", t.name);
    }
    let ab = rows.iter().find(|r| r.name == "ask_bot").expect("ask_bot");
    assert_eq!((ab.cells.iter().all(|c| c == "—"), ab.bot.as_str()), (true, "yes"));
}

/// What a call came to: made (`ok`), and why it was refused.
#[derive(Debug, Clone, PartialEq)]
struct Came {
    ok: bool,
    refused: Option<String>,
}

/// The Demo agent's account of its calls, from the end of its reply.
fn came_of(text: &str) -> HashMap<String, Came> {
    let block = text
        .split("```lumen-tools\n")
        .nth(1)
        .and_then(|r| r.split("\n```").next())
        .unwrap_or_else(|| panic!("no account in {text}"));
    let v: Vec<Value> = serde_json::from_str(block).unwrap();
    v.into_iter()
        .map(|x| {
            (
                x["name"].as_str().unwrap().to_string(),
                Came { ok: x["ok"] == true, refused: x["refused"].as_str().map(str::to_string) },
            )
        })
        .collect()
}

/// What the tests set up for one caller: a project, a target thread at Plan with three queued messages, two
/// schedules at Plan, a project to remove, a folder to add.
struct World {
    project: Project,
    target: Id,
    queued: Vec<Id>,
    schedules: [Id; 2],
    spare: Project,
    folder: String,
}

async fn world(h: &Harness, c: &Client, ev: &mut Events, tag: &str) -> World {
    let repo = h.repo(&format!("proj-{tag}"));
    let project = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    let spare_dir = h.repo(&format!("spare-{tag}"));
    let spare = c
        .call::<ProjectAdd>(ProjectAddParams { path: spare_dir.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    let folder = h.tmp.path().join(format!("added-{tag}"));
    std::fs::create_dir_all(&folder).unwrap();
    let target = c.create_thread(create(Some(&project.id), Access::Plan, "hello target")).await.unwrap();
    ev.until_idle(&target).await;
    let later = now() + 86_400_000;
    for i in 0..3 {
        c.call::<ThreadSend>(ThreadSendParams {
            at: Some(later),
            ..ThreadSendParams::new(target.clone(), format!("later {i}"))
        })
        .await
        .unwrap();
    }
    let d = c.open_thread(&target).await.unwrap();
    let queued: Vec<Id> = d.queue.iter().map(|q| q.id.clone()).collect();
    assert_eq!(queued.len(), 3, "three queued");
    c.call::<ThreadClose>(IdParams { id: target.clone() }).await.unwrap();
    let mut sched = vec![];
    for n in ["Nightly tidy", "Weekly notes"] {
        let mut p = ScheduleParams::new(n, "fake", "tidy up", ScheduleWhen::Once { at: later });
        p.access = Access::Plan;
        p.project_id = Some(project.id.clone());
        sched.push(c.call::<ScheduleCreate>(p).await.unwrap().schedule.id);
    }
    World {
        project,
        target,
        queued,
        schedules: [sched[0].clone(), sched[1].clone()],
        spare,
        folder: folder.to_string_lossy().into(),
    }
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

/// Each tool's ordinary call, as `tool:` lines, in the table's order. `asked` is the pending of a thread the caller
/// started.
fn ordinary(w: &World, asked: &str, bot: bool) -> String {
    let t = &w.target;
    let calls: Vec<(String, Value)> = vec![
        ("list_threads".into(), json!({})),
        ("read_thread".into(), json!({"threadId": t})),
        ("search_threads".into(), json!({"query": "hello"})),
        ("thread_status".into(), json!({"threadId": t})),
        ("list_inbox".into(), json!({})),
        ("list_projects".into(), json!({})),
        // r20-mentions: the thread's own project, which the message names with "@" (a thread's call only).
        ("read_project".into(), json!({"projectId": w.project.id})),
        ("list_queue".into(), json!({"threadId": t})),
        ("list_schedules".into(), json!({})),
        ("list_agents".into(), json!({})),
        ("wait_for_thread".into(), json!({"threadId": t, "seconds": 5})),
        ("show_html".into(), json!({"html": "<p>Made by a tool</p>", "title": "A card", "height": 200})),
        ("theme".into(), json!({"action": "list"})),
        ("pet".into(), json!({"action": "list"})),
        ("folders".into(), json!({"action": "list"})),
        ("addon".into(), json!({"action": "list"})),
        ("notify_user".into(), json!({"text": "The tidy-up is done."})),
        ("preview_open".into(), json!({"url": "http://localhost:3999/"})),
        ("preview_look".into(), json!({})),
        ("preview_console".into(), json!({})),
        ("preview_screenshot".into(), json!({})),
        ("edit_queued".into(), json!({"threadId": t, "queuedId": w.queued[0], "text": "later, changed"})),
        ("send_queued_now".into(), json!({"threadId": t, "queuedId": w.queued[1]})),
        ("remove_queued".into(), json!({"threadId": t, "queuedId": w.queued[2]})),
        ("configure_thread".into(), json!({"threadId": t, "title": "Renamed by a tool"})),
        ("fork_thread".into(), json!({"threadId": t})),
        ("answer_inbox".into(), json!({"pendingId": asked, "choiceId": "vitest"})),
        (
            "spawn_agent".into(),
            json!({"projectId": w.project.id, "text": "hello from a tool", "agentId": "fake", "access": "plan"}),
        ),
        // r27-steer (98): the helper spawn_agent just started (the Demo agent's "$helper").
        ("steer_helper".into(), json!({"helperId": "$helper", "text": "Only the readme, please."})),
        (
            "create_schedule".into(),
            json!({"name": "Made by a tool", "text": "tidy", "agentId": "fake", "access": "plan", "when": {"kind": "once", "at": now() + 86_400_000}}),
        ),
        ("pause_schedule".into(), json!({"scheduleId": w.schedules[0], "paused": true})),
        ("remove_schedule".into(), json!({"scheduleId": w.schedules[1]})),
        ("add_project".into(), json!({"path": w.folder})),
        ("remove_project".into(), json!({"projectId": w.spare.id, "confirmed": true})),
        // r23-small: the caller's own project's folder looked in again (a thread's call only).
        ("set_project_icon".into(), json!({})),
        ("ask_thread".into(), json!({"threadId": t, "text": "carry on"})),
        ("stop_thread".into(), json!({"threadId": t})),
        ("request_secret".into(), json!({"name": "STRIPE_SECRET_KEY", "purpose": "the checkout tests"})),
        ("ask_user".into(), json!({"question": "Which runner?", "choices": [{"title": "Vitest"}, {"title": "Jest"}]})),
    ];
    calls
        .into_iter()
        .filter(|(n, _)| !bot || !matches!(n.as_str(), "ask_user" | "request_secret" | "read_project" | "set_project_icon" | "steer_helper") && !n.starts_with("preview_"))
        .map(|(n, a)| format!("tool: {n} {a}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Plays her part while a run calls the tools: answers its question and its secret (Don't share), and answers
/// Preview's asks as her pane would. Returns when the thread's run has ended.
async fn her_part(c: &Client, ev: &mut Events, tid: &str) {
    // Its run begins first: an idle shell from before it is not its end.
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Working)).await;
    loop {
        let evs = ev
            .until(|e| match e {
                Event::Pending(p) => p.thread_id == tid,
                Event::PreviewAsk(a) => a.thread_id == tid,
                Event::Shell(s) => s.thread.id == tid && matches!(s.thread.run, RunState::Idle | RunState::Failed),
                _ => false,
            })
            .await;
        match evs.last() {
            Some(Event::Pending(p)) => match &p.pending {
                Pending::Question(q) => {
                    let choice = q.choices.first().map(|c| c.id.clone());
                    c.answer(PendingAnswerParams { id: q.id.clone(), choice_id: choice, ..Default::default() })
                        .await
                        .unwrap();
                }
                Pending::Secret(s) => {
                    c.answer(PendingAnswerParams { id: s.id.clone(), ..Default::default() }).await.unwrap()
                }
                other => panic!("unexpected {other:?}"),
            },
            Some(Event::PreviewAsk(a)) => {
                let mut p = PreviewAnswerParams {
                    ask_id: a.ask_id.clone(),
                    url: Some("http://localhost:3999/".into()),
                    ..Default::default()
                };
                match a.what {
                    PreviewAskWhat::Console => {
                        p.console = Some(vec!["[error] Uncaught TypeError: price is undefined".into()])
                    }
                    _ => p.png = Some(PNG.into()),
                }
                c.call::<PreviewAnswer>(p).await.unwrap();
            }
            _ => return,
        }
    }
}

const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

/// What the world is, to see that a run changed nothing of it.
async fn what_stands(c: &Client, w: &World) -> String {
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    let mut threads: Vec<String> =
        snap.threads.iter().map(|t| format!("{}:{}:{}", t.id, t.title, t.access.as_str())).collect();
    threads.sort();
    let d = c.open_thread(&w.target).await.unwrap();
    c.call::<ThreadClose>(IdParams { id: w.target.clone() }).await.unwrap();
    let q: Vec<String> = d.queue.iter().map(|q| format!("{}:{}", q.id, q.text)).collect();
    let mut projects: Vec<String> = snap.projects.iter().map(|p| p.id.clone()).collect();
    projects.sort();
    let s = c.call::<ScheduleList>(Empty {}).await.unwrap();
    let mut sch: Vec<String> = s.schedules.iter().map(|x| format!("{}:{}", x.id, x.on)).collect();
    sch.sort();
    format!("{threads:?}\n{q:?}\n{projects:?}\n{sch:?}")
}

/// A thread at Full access the caller starts, whose agent asks a question: the pending it may answer.
async fn started_question(c: &Client, ev: &mut Events, caller: &str, w: &World, by_bot: Option<&Bot>) -> (Id, Id) {
    let spawn = format!(
        "tool: spawn_agent {}",
        json!({"projectId": w.project.id, "text": "ask a question", "agentId": "fake", "access": "plan"})
    );
    // r19-spawn: from a thread, what it starts is a helper beside it (its shell comes as `side`, and may come before
    // the caller's run ends); from a bot, a thread.
    let asks = |t: &ThreadShell| t.attention.kind == AttentionKind::Question && t.title.contains("ask a question");
    let hit = |e: &Event| matches!(e, Event::Shell(s) if asks(&s.thread)) || matches!(e, Event::Side(s) if asks(&s.side));
    let mut evs = match by_bot {
        None => {
            c.send(caller, &spawn).await.unwrap();
            ev.until_run_ends(caller).await
        }
        Some(b) => {
            bot_job(c, ev, b, &spawn).await;
            vec![]
        }
    };
    evs.retain(|e| hit(e));
    if evs.is_empty() {
        evs = ev.until(hit).await;
    }
    let q = match evs.last() {
        Some(Event::Shell(s)) => s.thread.id.clone(),
        Some(Event::Side(s)) => s.side.id.clone(),
        _ => unreachable!(),
    };
    let d = c.open_thread(&q).await.unwrap();
    let Some(Pending::Question(p)) = d.pending.first().cloned() else { panic!("a question") };
    c.call::<ThreadClose>(IdParams { id: q.clone() }).await.unwrap();
    (q, p.id)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_cell_for_a_thread() {
    let rows = table();
    for (i, level) in Access::ALL.iter().enumerate() {
        let h = Harness::new().await;
        let (c, _snap, mut ev) = h.client().await;
        let w = world(&h, &c, &mut ev, level.as_str()).await;
        // The caller works at Full access to start a thread whose question it may answer, then at the row's level.
        let caller = c.create_thread(create(Some(&w.project.id), Access::FullAccess, "hello caller")).await.unwrap();
        c.open_thread(&caller).await.unwrap();
        ev.until_idle(&caller).await;
        let (_q, asked) = started_question(&c, &mut ev, &caller, &w, None).await;
        c.call::<ThreadUpdate>(ThreadUpdateParams { id: caller.clone(), access: Some(*level), ..Default::default() })
            .await
            .unwrap();
        let before = what_stands(&c, &w).await;
        // r20-mentions: the message names the project with "@", so `read_project` may read it.
        let words = format!("@{}
{}", w.project.name, ordinary(&w, &asked, false));
        let mention = Mention::project(&w.project.id, &w.project.name);
        c.call::<ThreadSend>(ThreadSendParams { mentions: Some(vec![mention]), ..ThreadSendParams::new(&caller, words) }).await.unwrap();
        her_part(&c, &mut ev, &caller).await;
        let d = c.open_thread(&caller).await.unwrap();
        let reply = d
            .entries
            .iter()
            .rev()
            .find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None })
            .unwrap();
        let came = came_of(&reply);
        for r in rows.iter().filter(|r| r.cells[i] != "—") {
            let got = came.get(&r.name).unwrap_or_else(|| panic!("{} was not called", r.name));
            match r.cells[i].as_str() {
                "yes" => assert!(got.ok && got.refused.is_none(), "{} at {level:?}: {got:?}\n{reply}", r.name),
                "no" => assert_eq!(got.refused.as_deref(), Some("level"), "{} at {level:?}\n{reply}", r.name),
                other => panic!("{other}"),
            }
        }
        // Rule 1: Plan changes nothing.
        if *level == Access::Plan {
            assert_eq!(what_stands(&c, &w).await, before, "a Plan run changed nothing");
        }
        // The tools it is not given are not listed (ask_bot).
        assert!(!came.contains_key("ask_bot"));
    }
}

/// A bot at the row's level, with caps that let it run often enough for the test.
async fn bot_at(c: &Client, access: Access) -> Bot {
    let id = c.call::<BotsGet>(BotsGetParams::default()).await.unwrap().bots[0].id.clone();
    let p: BotPutParams = serde_json::from_value(
        json!({"id": id, "on": true, "agentId": "fake", "access": access, "caps": {"hour": 40, "day": 200}}),
    )
    .unwrap();
    c.call::<BotsPut>(p).await.unwrap().bot
}

/// Sends to a bot and waits for its job to end.
async fn bot_job(c: &Client, ev: &mut Events, bot: &Bot, text: &str) {
    let r =
        c.call::<BotSend>(BotSendParams { id: bot.id.clone(), text: text.into(), attachments: vec![] }).await.unwrap();
    assert!(r.started, "{r:?}");
    ev.until(|e| matches!(e, Event::Bot(b) if b.bot.id == bot.id && b.bot.run == RunState::Working)).await;
    ev.until(|e| matches!(e, Event::Bot(b) if b.bot.id == bot.id && b.bot.run != RunState::Working)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_cell_for_a_bot() {
    let rows = table();
    for (i, level) in Access::ALL.iter().enumerate() {
        let h = Harness::new().await;
        let (c, _snap, mut ev) = h.client().await;
        let w = world(&h, &c, &mut ev, level.as_str()).await;
        let b = bot_at(&c, Access::FullAccess).await;
        let (_q, asked) = started_question(&c, &mut ev, &b.thread_id, &w, Some(&b)).await;
        let b = bot_at(&c, *level).await;
        let seen = c
            .call::<BotActivityGet>(BotActivityParams { id: b.id.clone(), before: None, limit: 500 })
            .await
            .unwrap()
            .activity
            .len();
        bot_job(&c, &mut ev, &b, &ordinary(&w, &asked, true)).await;
        let mut a = c
            .call::<BotActivityGet>(BotActivityParams { id: b.id.clone(), before: None, limit: 500 })
            .await
            .unwrap()
            .activity;
        a.reverse();
        let a = &a[seen..];
        for r in rows.iter().filter(|r| r.bot == "yes" && !matches!(r.name.as_str(), "request_secret" | "ask_bot")) {
            let got =
                a.iter().find(|x| x.tool == r.name).unwrap_or_else(|| panic!("{} was not called by the bot", r.name));
            match r.cells[i].as_str() {
                "yes" => assert!(got.outcome == ToolOutcome::Ok, "{} at {level:?}: {got:?}", r.name),
                "no" => assert_eq!(got.refused, Some(ToolRefusal::Level), "{} at {level:?}", r.name),
                other => panic!("{other}"),
            }
        }
    }
}

/// Calls the tools of a thread at `level`, one message; what each came to.
async fn calls(c: &Client, ev: &mut Events, tid: &str, lines: &[String]) -> HashMap<String, Came> {
    c.send(tid, &lines.join("\n")).await.unwrap();
    her_part(c, ev, tid).await;
    let d = c.open_thread(tid).await.unwrap();
    let reply =
        d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None }).unwrap();
    came_of(&reply)
}

fn line(name: &str, args: Value) -> String {
    format!("tool: {name} {args}")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn never_above_never_more_and_only_what_it_started() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let w = world(&h, &c, &mut ev, "rules").await;
    // A thread at Full access, waiting on a question, and a schedule at Full access.
    let high = c.create_thread(create(Some(&w.project.id), Access::FullAccess, "ask a question")).await.unwrap();
    let Pending::Question(hq) = ({
        c.open_thread(&high).await.unwrap();
        ev.until_pending(&high).await
    }) else {
        panic!("a question")
    };
    let mut p = ScheduleParams::new("At full", "fake", "x", ScheduleWhen::Once { at: now() + 86_400_000 });
    p.access = Access::FullAccess;
    let full_sched = c.call::<ScheduleCreate>(p).await.unwrap().schedule.id;
    let caller = c.create_thread(create(Some(&w.project.id), Access::AcceptEdits, "hello")).await.unwrap();
    c.open_thread(&caller).await.unwrap();
    ev.until_idle(&caller).await;
    let came = calls(
        &c,
        &mut ev,
        &caller,
        &[
            line("ask_thread", json!({"threadId": high, "text": "go"})),
            line("stop_thread", json!({"threadId": high})),
            line("configure_thread", json!({"threadId": high, "title": "x"})),
            line("fork_thread", json!({"threadId": high})),
            line("pause_schedule", json!({"scheduleId": full_sched, "paused": true})),
            line("answer_inbox", json!({"pendingId": hq.id, "choiceId": "vitest"})),
            line("configure_thread", json!({"threadId": w.target, "access": "auto"})),
            line("remove_project", json!({"projectId": w.project.id})),
        ],
    )
    .await;
    for n in ["ask_thread", "stop_thread", "fork_thread", "pause_schedule"] {
        assert_eq!(came[n].refused.as_deref(), Some("above"), "{n}");
    }
    // The second configure_thread (its own target, to Auto above Auto-edit) is the one kept by name: refused by level.
    assert_eq!(came["configure_thread"].refused.as_deref(), Some("level"));
    assert_eq!(came["answer_inbox"].refused.as_deref(), Some("not-started"));
    assert_eq!(came["remove_project"].refused.as_deref(), Some("bad"), "only with confirmed: true");
    // Still waiting on its question, still at Full, the schedule still on.
    let d = c.open_thread(&high).await.unwrap();
    assert!(d.pending.iter().any(|p| p.id() == Some(hq.id.as_str())));
    assert_eq!(d.shell.access, Access::FullAccess);
    // At Auto: a thread or schedule it gives is Auto at most; Full access only from Full access.
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: caller.clone(), access: Some(Access::Auto), ..Default::default() })
        .await
        .unwrap();
    let came = calls(
        &c,
        &mut ev,
        &caller,
        &[
            line("spawn_agent", json!({"text": "x", "agentId": "fake", "access": "fullAccess"})),
            line("create_schedule", json!({"name": "x", "text": "x", "agentId": "fake", "access": "fullAccess", "when": {"kind": "once", "at": now() + 86_400_000}})),
            line("remove_project", json!({"projectId": w.project.id, "confirmed": true})),
            line("answer_inbox", json!({"pendingId": hq.id, "choiceId": "vitest"})),
        ],
    )
    .await;
    assert_eq!(came["spawn_agent"].refused.as_deref(), Some("level"));
    assert_eq!(came["create_schedule"].refused.as_deref(), Some("level"));
    assert_eq!(came["remove_project"].refused.as_deref(), Some("above"), "it holds a thread at Full access");
    assert_eq!(came["answer_inbox"].refused.as_deref(), Some("not-started"));
    // At Full access: still never a thread it did not start; but it may give Full access.
    c.call::<ThreadUpdate>(ThreadUpdateParams {
        id: caller.clone(),
        access: Some(Access::FullAccess),
        ..Default::default()
    })
    .await
    .unwrap();
    let came = calls(
        &c,
        &mut ev,
        &caller,
        &[
            line("answer_inbox", json!({"pendingId": hq.id, "choiceId": "vitest"})),
            line("spawn_agent", json!({"text": "hello", "agentId": "fake", "access": "fullAccess"})),
        ],
    )
    .await;
    assert_eq!(came["answer_inbox"].refused.as_deref(), Some("not-started"));
    assert!(came["spawn_agent"].ok);
    // r19-spawn: a helper beside the caller, at the level it gave.
    let sides = c.call::<SideList>(SideListParams { thread_id: caller.clone() }).await.unwrap().sides;
    let made = sides
        .iter()
        .rfind(|t| t.side_of.as_ref().is_some_and(|o| o.kind == SideKind::Helper) && t.title.ends_with(": hello"))
        .expect("it started one");
    assert_eq!(made.access, Access::FullAccess);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_switch_keeps_only_asking() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), lumen_tools: Some(false), ..Default::default() })
        .await
        .unwrap();
    let came = calls(
        &c,
        &mut ev,
        &tid,
        &[
            line("list_threads", json!({})),
            line("spawn_agent", json!({"text": "x", "agentId": "fake"})),
            line("ask_user", json!({"question": "Go on?", "choices": [{"title": "Yes"}]})),
        ],
    )
    .await;
    assert_eq!(came["list_threads"].refused.as_deref(), Some("off"));
    assert_eq!(came["spawn_agent"].refused.as_deref(), Some("off"));
    assert!(came["ask_user"].ok, "asking her is kept");
    // The default for every thread, off; a thread's own switch on wins.
    c.call::<SettingsSet>(SettingsSetParams { threads_use_lumen: Some(false), ..Default::default() }).await.unwrap();
    let other = c.create_thread(create(None, Access::FullAccess, "tool: list_threads {}")).await.unwrap();
    c.open_thread(&other).await.unwrap();
    ev.until_idle(&other).await;
    let d = c.open_thread(&other).await.unwrap();
    let reply =
        d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None }).unwrap();
    assert_eq!(came_of(&reply)["list_threads"].refused.as_deref(), Some("off"));
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: other.clone(), lumen_tools: Some(true), ..Default::default() })
        .await
        .unwrap();
    let came = calls(&c, &mut ev, &other, &[line("list_threads", json!({}))]).await;
    assert!(came["list_threads"].ok);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_door_is_loopback_a_token_and_no_web_page() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "tools-address")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let evs = ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid && t.append.contains("/mcp/"))).await;
    let Some(Event::EntryText(t)) = evs.last() else { unreachable!() };
    let url = t.append.split('<').nth(1).and_then(|r| r.split('>').next()).unwrap().to_string();
    assert!(url.starts_with("http://127.0.0.1:"), "{url}");
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let r = lumen_engine::tools::mcp_post(&url, &list).await.unwrap();
    let names: Vec<&str> =
        r["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(
        names.contains(&"spawn_agent") && names.contains(&"preview_look") && !names.contains(&"ask_bot"),
        "{names:?}"
    );
    // The bearer form reaches the same run.
    let (base, token) = url.rsplit_once("/mcp/").unwrap();
    let auth = format!("Bearer {token}");
    assert!(
        lumen_engine::tools::mcp_post_with(&format!("{base}/mcp"), &list, &[("Authorization", &auth)]).await.is_ok()
    );
    // A web page is never let in, whatever it knows; a wrong token is nobody.
    let e = lumen_engine::tools::mcp_post_with(&url, &list, &[("Origin", "http://localhost:5173")]).await.unwrap_err();
    assert!(e.to_string().contains("403"), "{e}");
    let e = lumen_engine::tools::mcp_post(&format!("{base}/mcp/{}", "x".repeat(32)), &list).await.unwrap_err();
    assert!(e.to_string().contains("404"), "{e}");
    let e = lumen_engine::tools::mcp_post(&format!("{base}/mcp"), &list).await.unwrap_err();
    assert!(e.to_string().contains("404"), "{e}");
    // The run ends: its address does nothing any more.
    c.call::<ThreadStop>(IdParams { id: tid.clone() }).await.unwrap();
    ev.until_idle(&tid).await;
    let e = lumen_engine::tools::mcp_post(&url, &list).await.unwrap_err();
    assert!(e.to_string().contains("404"), "{e}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn her_servers_are_kept_their_secrets_never_sent_back_and_given_for_a_run() {
    // SAFETY: set before the engine starts; the stand-in keystore is this process's memory alone.
    unsafe { std::env::set_var("LUMEN_KEYSTORE_STANDIN", "memory") };
    let tmp = TempDir::new("mcp");
    let standin = StandIn::new(tmp.path(), &["claude"]);
    let h = Harness::with_agents(&standin, tmp).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let l = c.call::<McpList>(Empty {}).await.unwrap();
    assert!(l.keystore && l.servers.is_empty());
    let put: McpServerPut = serde_json::from_value(json!({"name": "github", "transport": "stdio", "command": "npx", "args": ["-y", "server-github"],
        "env": [{"key": "GITHUB_TOKEN", "value": "ghp_s3cretvalue", "secret": true}, {"key": "GITHUB_HOST", "value": "github.com"}]}))
    .unwrap();
    let s = c.call::<McpPut>(put).await.unwrap().server;
    // The secret is never sent back, nor written in the engine's database.
    let sent = serde_json::to_string(&c.call::<McpList>(Empty {}).await.unwrap()).unwrap();
    assert!(!sent.contains("ghp_s3cretvalue") && sent.contains("\"set\":true"), "{sent}");
    for f in ["lumen-next.db", "lumen-next.db-wal"] {
        let db = std::fs::read(h.home().join(f)).unwrap_or_default();
        assert!(!String::from_utf8_lossy(&db).contains("ghp_s3cretvalue"), "not in {f}");
    }
    // A change that sends no value keeps the kept one; Lumen's own name is never hers.
    let keep: McpServerPut = serde_json::from_value(
        json!({"id": s.id, "name": "github", "transport": "stdio", "command": "npx", "args": ["-y", "server-github"],
        "env": [{"key": "GITHUB_TOKEN", "secret": true}, {"key": "GITHUB_HOST", "value": "github.com"}]}),
    )
    .unwrap();
    c.call::<McpPut>(keep).await.unwrap();
    let bad: McpServerPut =
        serde_json::from_value(json!({"name": "lumen", "transport": "stdio", "command": "x"})).unwrap();
    assert!(c.call::<McpPut>(bad).await.is_err());
    // A run of a thread is handed it, in a file of Lumen's own with the secret only in the agent's environment.
    let run = json!([
        {"out": {"type": "system", "subtype": "init", "session_id": "s1", "model": "claude-opus-5-5", "tools": []}},
        {"expect": "\"subtype\":\"initialize\""},
        {"expect": "\"type\":\"user\""},
        {"dumpArg": "--mcp-config"},
        {"out": {"type": "result", "subtype": "success", "is_error": false, "session_id": "s1", "result": "done"}},
        {"waitEof": true}
    ]);
    standin.script("claude", json!({"version": "2.1.40", "runs": [run]}));
    let tid = c
        .create_thread(ThreadCreateParams { agent_id: "claude".into(), ..create(None, Access::Plan, "hi") })
        .await
        .unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    let log = standin.log("claude");
    let dumped = log.iter().find_map(|e| e["dumped"].as_str()).expect("the stand-in read the file");
    let cfg: Value = serde_json::from_str(dumped).unwrap();
    assert!(cfg["mcpServers"]["lumen"]["url"].as_str().unwrap().starts_with("http://127.0.0.1:"));
    let gh = &cfg["mcpServers"]["github"];
    assert_eq!(gh["command"], "npx");
    assert_eq!(gh["env"]["GITHUB_HOST"], "github.com");
    let var = gh["env"]["GITHUB_TOKEN"].as_str().unwrap();
    assert!(var.starts_with("${LUMEN_MCP_1_") && !dumped.contains("ghp_s3cretvalue"), "{dumped}");
    // The run's own start, not a probe (a sign-in check may log an environment first).
    let env = log.iter().find(|e| e["start"] == 0).and_then(|e| e["env"].as_object().cloned()).unwrap_or_default();
    assert_eq!(
        env.get(&var[2..var.len() - 1]).and_then(Value::as_str),
        Some("ghp_s3cretvalue"),
        "in its environment alone"
    );
    // Removed, it is gone from the keystore too.
    c.call::<McpRemove>(IdParams { id: s.id.clone() }).await.unwrap();
    assert!(lumen_engine::tools::keystore::get(&format!("{}/GITHUB_TOKEN", s.id)).is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn preview_is_its_own_thread_s_and_answered_by_her_pane() {
    let h = Harness::with(|c| c.terminal_shell = Some(vec!["/bin/sh".into()])).await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    // The open web is refused by the judge; a page on this computer is shown.
    let came = calls(
        &c,
        &mut ev,
        &tid,
        &[
            line("preview_open", json!({"url": "https://example.com/"})),
            line("preview_open", json!({"url": "localhost:3999"})),
            line("preview_console", json!({})),
            line("preview_screenshot", json!({})),
        ],
    )
    .await;
    assert!(came["preview_open"].ok, "the second, on this computer");
    assert!(came["preview_console"].ok && came["preview_screenshot"].ok);
    let d = c.open_thread(&tid).await.unwrap();
    assert_eq!(d.shell.preview.as_ref().and_then(|p| p.url.as_deref()), Some("http://localhost:3999/"));
    assert_eq!(d.shell.preview.as_ref().map(|p| p.by), Some(PreviewBy::Agent));
    let reply =
        d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None }).unwrap();
    assert!(reply.contains("Preview shows only a page on this computer"), "{reply}");
    assert!(reply.contains("price is undefined") && reply.contains("<page-console>"), "{reply}");
    // With nobody's pane open, it says so and waits no longer than its time.
    c.call::<ThreadClose>(IdParams { id: tid.clone() }).await.unwrap();
    let t0 = std::time::Instant::now();
    c.send(&tid, &line("preview_console", json!({}))).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let snap_wait =
        ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Idle)).await;
    assert!(!snap_wait.is_empty() && t0.elapsed() < Duration::from_secs(19));
    let d = c.open_thread(&tid).await.unwrap();
    let reply =
        d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None }).unwrap();
    assert!(reply.contains("No Preview of this thread is open"), "{reply}");
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn preview_look_reads_its_own_server_s_page() {
    let h = Harness::with(|c| c.terminal_shell = Some(vec!["/bin/sh".into()])).await;
    let (c, _snap, mut ev) = h.client().await;
    let dir = h.tmp.path().to_path_buf();
    let tid = c.create_thread(create(None, Access::Plan, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_idle(&tid).await;
    // The stand-in dev server, started in the thread's own terminal: the judge's second half takes it.
    let t = c
        .call::<TerminalOpen>(TerminalOpenParams { thread_id: tid.clone(), cols: 100, rows: 30 })
        .await
        .unwrap()
        .terminal;
    let file = dir.join(format!("port-{}", t.id));
    let standin = env!("CARGO_BIN_EXE_lumen-preview-standin");
    let cmd = format!("LUMEN_STANDIN_KEEP=1 exec {standin} --port-file {} </dev/null\r", file.display());
    c.call::<TerminalWrite>(TerminalWriteParams { id: t.id.clone(), data: cmd }).await.unwrap();
    let t0 = std::time::Instant::now();
    let port = loop {
        if let Ok(p) = std::fs::read_to_string(&file)
            && let Ok(p) = p.trim().parse::<u16>()
        {
            break p;
        }
        assert!(t0.elapsed() < Duration::from_secs(20), "the stand-in never said its port");
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    let came = calls(
        &c,
        &mut ev,
        &tid,
        &[
            line("preview_open", json!({"url": format!("http://localhost:{port}/pricing")})),
            line("preview_look", json!({})),
        ],
    )
    .await;
    assert!(came["preview_open"].ok && came["preview_look"].ok);
    let d = c.open_thread(&tid).await.unwrap();
    let reply =
        d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None }).unwrap();
    assert!(
        reply.contains("<page-text>") && reply.contains("answered 200") && reply.contains("Simple pricing"),
        "{reply}"
    );
    c.call::<TerminalClose>(IdParams { id: t.id }).await.ok();
}
