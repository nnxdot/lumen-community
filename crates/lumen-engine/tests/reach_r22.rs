//! r22-reach (docs/REACH.md): a thread that reaches her other computers. Two real engines on 127.0.0.1 linked as a
//! set, the fake agent only, nothing off this computer: the list, reading, sending, starting an agent there and its
//! card, the request's reaches (once, this thread, always for that computer, reading only) and Deny, a computer that
//! can't be reached, a bot's Read only default, a cloud computer's default, and the reach tools' own table.
#![allow(dead_code)]

mod common;

use std::{path::PathBuf, time::Duration};

use common::*;
use lumen_client::{Client, Options, PairLink};
use lumen_engine::{Running, set::LinkState};
use lumen_proto::*;
use serde_json::{Value, json};

struct Computer {
    name: String,
    home: PathBuf,
    running: Option<Running>,
    local: Client,
    ev: Events,
}

async fn start_engine(home: &std::path::Path) -> Running {
    let mut cfg = config(home, None);
    cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    cfg.remote_port = Some(0);
    lumen_engine::start(cfg, Some(0)).await.expect("engine starts")
}

impl Computer {
    async fn new(tmp: &TempDir, name: &str) -> Computer {
        Computer::with(tmp, name, |_| {}).await
    }
    async fn with(tmp: &TempDir, name: &str, before: impl FnOnce(&std::path::Path)) -> Computer {
        let home = tmp.path().join(name);
        std::fs::create_dir_all(&home).unwrap();
        before(&home);
        let running = start_engine(&home).await;
        let opts = Options { home: Some(home.clone()), client_name: "test".into(), ..Options::default() };
        let (local, _snap, rx) = Client::connect(opts).await.expect("client connects");
        let _: SettingsReply =
            local.call::<SettingsSet>(serde_json::from_value(json!({ "machineName": name })).unwrap()).await.unwrap();
        Computer { name: name.into(), home, running: Some(running), local, ev: Events(rx) }
    }
    fn engine(&self) -> &std::sync::Arc<lumen_engine::Engine> {
        &self.running.as_ref().unwrap().engine
    }
    fn me(&self) -> String {
        self.engine().set_me().unwrap().member_id
    }
    async fn code(&self) -> PairLink {
        let st: RemoteState = self.local.call::<RemotePairStart>(Empty {}).await.unwrap();
        let mut link = PairLink::parse(&st.pairing.as_ref().expect("a code waits").link).unwrap();
        link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
        link
    }
    async fn join(&self, other: &Computer) {
        let link = other.code().await;
        let r = self.local.call::<SetJoin>(SetJoinParams { link: link.to_link() }).await;
        assert!(r.is_ok(), "{} joins {}: {r:?}", self.name, other.name);
    }
    async fn settings(&self, v: Value) -> Settings {
        self.local.call::<SettingsSet>(serde_json::from_value(v).unwrap()).await.unwrap().settings
    }
    async fn thread(&mut self, access: Access, text: &str) -> Id {
        let tid = self.local.create_thread(create(None, access, text)).await.unwrap();
        self.local.open_thread(&tid).await.unwrap();
        self.ev.until_idle(&tid).await;
        tid
    }
    async fn snapshot(&self) -> Snapshot {
        self.local.call::<Sync>(Empty {}).await.unwrap()
    }
}

async fn until(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timed out waiting for: {what}");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

fn linked(a: &Computer, b: &Computer) -> bool {
    matches!(a.engine().set_linked(&b.me()), Some(LinkState::Direct | LinkState::Relay))
}

/// Two computers of one set, linked; B knows A's lists and A knows B's.
async fn pair(tmp: &TempDir) -> (Computer, Computer) {
    lumen_engine::set::link::set_test_timing(2_000, 100, 1_000);
    let a = Computer::new(tmp, "deskpc").await;
    let b = Computer::new(tmp, "minimac").await;
    a.join(&b).await;
    until("linked", || linked(&a, &b) && linked(&b, &a)).await;
    (a, b)
}

/// What a call came to, and its words.
#[derive(Debug)]
struct Came {
    ok: bool,
    refused: Option<String>,
    words: String,
    asked: Vec<RequestPending>,
}

/// Her answer to a reach request, if one comes.
type Answer = Option<(Decision, Option<Scope>)>;

/// Sends the tool lines to a thread and plays her part: each reach request is answered as `answer` says (none: a
/// request is a failure). What each call came to, by name (the last call of a name wins).
async fn calls(c: &mut Computer, tid: &str, lines: &[String], answer: Answer) -> std::collections::HashMap<String, Came> {
    c.local.call::<ThreadSend>(ThreadSendParams::new(tid, lines.join("\n"))).await.unwrap();
    c.ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Working)).await;
    let mut asked = Vec::new();
    loop {
        let evs = c
            .ev
            .until(|e| match e {
                Event::Pending(p) => p.thread_id == tid,
                Event::Shell(s) => s.thread.id == tid && matches!(s.thread.run, RunState::Idle | RunState::Failed),
                _ => false,
            })
            .await;
        match evs.last() {
            Some(Event::Pending(p)) => {
                let Pending::Request(r) = &p.pending else { panic!("unexpected {:?}", p.pending) };
                let (decision, scope) = answer.unwrap_or_else(|| panic!("no request was expected: {r:?}"));
                asked.push(r.clone());
                c.local
                    .answer(PendingAnswerParams { id: r.id.clone(), decision: Some(decision), scope, ..Default::default() })
                    .await
                    .unwrap();
            }
            _ => break,
        }
    }
    let d = c.local.open_thread(tid).await.unwrap();
    let reply = d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None }).unwrap();
    let block = reply.split("```lumen-tools\n").nth(1).and_then(|r| r.split("\n```").next()).unwrap_or_else(|| panic!("{reply}"));
    let v: Vec<Value> = serde_json::from_str(block).unwrap();
    let mut out = std::collections::HashMap::new();
    for x in v {
        let name = x["name"].as_str().unwrap().to_string();
        let words = reply
            .split(&format!("**{name}**"))
            .last()
            .map(|r| r.split("\n\n").next().unwrap_or("").to_string())
            .unwrap_or_default();
        out.insert(name, Came { ok: x["ok"] == true, refused: x["refused"].as_str().map(str::to_string), words, asked: asked.clone() });
    }
    out
}

fn line(name: &str, args: Value) -> String {
    format!("tool: {name} {args}")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_thread_lists_her_computers_and_reads_one_once_she_allows_it() {
    let tmp = TempDir::new("r22-reach-list");
    let (mut a, mut b) = pair(&tmp).await;
    // A thread on B, for A's thread to read.
    let there = b.thread(Access::Plan, "the far thread says hello").await;
    until("A knows B's thread", || true).await;
    let tid = a.thread(Access::Auto, "hello").await;

    // The list needs no asking.
    let came = calls(&mut a, &tid, &[line("list_computers", json!({}))], None).await;
    let l = &came["list_computers"];
    assert!(l.ok && l.words.contains("minimac") && l.words.contains("\"online\": true"), "{l:?}");

    // Asks first by default: allowed once, the threads are read; the next call asks again.
    let came = calls(&mut a, &tid, &[line("computer_threads", json!({"computer": "minimac"}))], Some((Decision::Allow, Some(Scope::Once)))).await;
    let r = &came["computer_threads"];
    assert!(r.ok && r.words.contains("On minimac"), "{r:?}");
    assert_eq!(r.asked.len(), 1);
    let ask = r.asked[0].reach.as_ref().expect("a reach request");
    assert_eq!((ask.action, ask.computer.as_str(), ask.online), (ReachAction::Read, "minimac", true));
    assert_eq!(r.asked[0].tool, RequestTool::Reach);
    assert_eq!(r.asked[0].scopes, vec![Scope::Once, Scope::Thread, Scope::Computer]);
    let came = calls(
        &mut a,
        &tid,
        &[line("computer_read_thread", json!({"computer": "minimac", "threadId": there}))],
        Some((Decision::Allow, Some(Scope::Thread))),
    )
    .await;
    let r = &came["computer_read_thread"];
    assert!(r.ok && r.words.contains("the far thread says hello"), "{r:?}");
    assert_eq!(r.asked.len(), 1, "once asks again");

    // For this thread: no more asking, for reading or sending.
    let came = calls(&mut a, &tid, &[line("computer_threads", json!({"computer": "minimac"}))], None).await;
    assert!(came["computer_threads"].ok);

    // Another thread still asks; Deny is refused with nothing done.
    let other = a.thread(Access::Auto, "hello again").await;
    let came = calls(&mut a, &other, &[line("computer_threads", json!({"computer": "minimac"}))], Some((Decision::Deny, None))).await;
    assert_eq!(came["computer_threads"].refused.as_deref(), Some("denied"));

    // Always for minimac: a third thread does not ask, and the setting says so.
    let came = calls(&mut a, &other, &[line("computer_threads", json!({"computer": "minimac"}))], Some((Decision::Allow, Some(Scope::Computer)))).await;
    assert!(came["computer_threads"].ok);
    let snap = a.snapshot().await;
    let minimac = snap.machines.iter().find(|x| x.name == "minimac").unwrap().id.clone();
    let s = a.local.call::<SettingsGet>(Empty {}).await.unwrap();
    assert_eq!(s.settings.reach_always, vec![minimac.clone()]);
    let third = a.thread(Access::Auto, "a third").await;
    let came = calls(&mut a, &third, &[line("computer_threads", json!({"computer": "minimac"}))], None).await;
    assert!(came["computer_threads"].ok);

    // Off: refused off, nothing asked.
    a.settings(json!({"threadsReach": "off"})).await;
    let came = calls(&mut a, &third, &[line("computer_threads", json!({"computer": "minimac"}))], None).await;
    assert_eq!(came["computer_threads"].refused.as_deref(), Some("off"));
    // Which computers: one not among them is refused off.
    a.settings(json!({"threadsReach": "allowed", "reachComputers": ["m-nothing"]})).await;
    let came = calls(&mut a, &third, &[line("computer_threads", json!({"computer": "minimac"}))], None).await;
    assert_eq!(came["computer_threads"].refused.as_deref(), Some("off"));
    let s = a.settings(json!({"reachComputers": []})).await;
    assert!(s.reach_computers.is_none(), "an empty list is every computer");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_started_there_is_a_card_here_and_in_no_list_there() {
    let tmp = TempDir::new("r22-reach-start");
    let (mut a, b) = pair(&tmp).await;
    let tid = a.thread(Access::FullAccess, "hello").await;

    // Reading only: a start is refused, and reading is allowed for the thread from then on.
    let start = line(
        "computer_start_agent",
        json!({"computer": "minimac", "agentId": "fake", "text": "run the tests there", "access": "auto", "title": "Run the tests"}),
    );
    let came = calls(&mut a, &tid, std::slice::from_ref(&start), Some((Decision::Allow, Some(Scope::Read)))).await;
    let r = &came["computer_start_agent"];
    assert_eq!(r.refused.as_deref(), Some("denied"), "{r:?}");
    let ask = r.asked[0].reach.clone().unwrap();
    assert_eq!(ask.action, ReachAction::Start);
    assert_eq!(ask.agent_id.as_deref(), Some("fake"));
    assert_eq!(ask.level, Some(Access::Auto));
    assert_eq!(ask.words.as_deref(), Some("run the tests there"));
    assert_eq!(r.asked[0].scopes, vec![Scope::Once, Scope::Thread, Scope::Computer, Scope::Read]);
    let came = calls(&mut a, &tid, &[line("computer_threads", json!({"computer": "minimac"}))], None).await;
    assert!(came["computer_threads"].ok, "read only for the thread");

    // Allowed once, at Full access (her word: it may): started, heard to its end, a card in the reply.
    let full = line(
        "computer_start_agent",
        json!({"computer": "minimac", "agentId": "fake", "text": "run the tests there", "access": "fullAccess", "title": "Run the tests"}),
    );
    let status = line("computer_agent_status", json!({"computer": "minimac", "threadId": "$helper", "seconds": 30}));
    let came = calls(&mut a, &tid, &[full, status], Some((Decision::Allow, Some(Scope::Once)))).await;
    let r = &came["computer_start_agent"];
    assert!(r.ok && r.words.contains("as thread"), "{r:?}");
    let s = &came["computer_agent_status"];
    assert!(s.ok && s.words.contains("finished"), "{s:?}");
    let remote_tid = r.words.split(", as thread ").nth(1).unwrap().split(';').next().unwrap().trim().to_string();

    // There: a thread beside A's, at Full access, in no list.
    {
        let st = b.snapshot().await;
        assert!(!st.threads.iter().any(|t| t.id == remote_tid), "not in that computer's list");
    }
    // Here: the card, finished, with its last words, kept current by reach.moved.
    let mut card = None;
    for _ in 0..200 {
        let d = a.local.open_thread(&tid).await.unwrap();
        card = d.entries.iter().find_map(|e| match e {
            Entry::Agent(x) => x.steps.iter().find(|s| s.remote.as_ref().is_some_and(|r| r.thread_id == remote_tid)).cloned(),
            _ => None,
        });
        if card.as_ref().is_some_and(|c| c.state == StepState::Ok) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let card = card.expect("a card in the reply");
    let rm = card.remote.clone().unwrap();
    assert_eq!((card.state, rm.state, rm.level, rm.computer.as_str()), (StepState::Ok, RemoteRun::Finished, Access::FullAccess, "minimac"));
    assert!(card.answer.is_some(), "its last words: {card:?}");
    assert_eq!(card.detail.as_deref(), Some("Run the tests"), "its task on the card");
    // The thread there was told who asked, and opened from here (passed on by its id).
    let d: ThreadDetail = a.local.call::<ThreadOpen>(ThreadOpenParams { id: remote_tid.clone(), limit: None }).await.unwrap();
    let first = d.entries.iter().find_map(|e| if let Entry::User(u) = e { Some(u.text.clone()) } else { None }).unwrap();
    assert!(first.starts_with("From the thread") && first.contains("on deskpc") && first.contains("run the tests there"), "{first}");
    assert_eq!(d.shell.side_of.as_ref().map(|o| o.kind), Some(SideKind::Reached));

    // Above what it may give: a thread at Auto may not start one at Full access, and is refused before she is asked.
    let auto = a.thread(Access::Auto, "an auto thread").await;
    let came = calls(&mut a, &auto, &[line("computer_start_agent", json!({"computer": "minimac", "agentId": "fake", "text": "x", "access": "fullAccess"}))], None).await;
    assert_eq!(came["computer_start_agent"].refused.as_deref(), Some("level"));
    // Plan may not start anything.
    let plan = a.thread(Access::Plan, "a plan thread").await;
    let came = calls(&mut a, &plan, &[line("computer_start_agent", json!({"computer": "minimac", "agentId": "fake", "text": "x"}))], None).await;
    assert_eq!(came["computer_start_agent"].refused.as_deref(), Some("level"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sending_is_held_to_its_level_there_and_an_offline_computer_is_said() {
    let tmp = TempDir::new("r22-reach-send");
    let (mut a, mut b) = pair(&tmp).await;
    a.settings(json!({"threadsReach": "allowed"})).await;
    let low = b.thread(Access::Plan, "a plan thread there").await;
    let high = b.thread(Access::FullAccess, "a full thread there").await;
    let tid = a.thread(Access::AcceptEdits, "hello").await;
    let came = calls(&mut a, &tid, &[line("computer_send", json!({"computer": "minimac", "threadId": low, "text": "carry on please"}))], None).await;
    assert!(came["computer_send"].ok, "{:?}", came["computer_send"]);
    b.ev.until_idle(&low).await;
    let d = b.local.open_thread(&low).await.unwrap();
    assert!(d.entries.iter().any(|e| matches!(e, Entry::User(u) if u.text.contains("on deskpc") && u.text.contains("carry on please"))));
    let came = calls(&mut a, &tid, &[line("computer_send", json!({"computer": "minimac", "threadId": high, "text": "x"}))], None).await;
    assert_eq!(came["computer_send"].refused.as_deref(), Some("above"));
    // Plan may not send.
    let plan = a.thread(Access::Plan, "plan").await;
    let came = calls(&mut a, &plan, &[line("computer_send", json!({"computer": "minimac", "threadId": low, "text": "x"}))], None).await;
    assert_eq!(came["computer_send"].refused.as_deref(), Some("level"));

    // The other computer goes away: refused in words, nothing kept to send.
    let mut b = b;
    let b_me = b.me();
    b.running.take().unwrap().shutdown().await;
    until("B is gone", || !matches!(a.engine().set_linked(&b_me), Some(LinkState::Direct | LinkState::Relay))).await;
    let came = calls(&mut a, &tid, &[line("computer_threads", json!({"computer": "minimac"}))], None).await;
    let r = &came["computer_threads"];
    assert_eq!(r.refused.as_deref(), Some("unreachable"), "{r:?}");
    assert!(r.words.contains("minimac"), "{r:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_bot_reads_only_by_default_and_a_cloud_computer_reaches_by_default() {
    let tmp = TempDir::new("r22-reach-bot");
    let (mut a, _b) = pair(&tmp).await;
    let bots = a.local.call::<BotsGet>(BotsGetParams::default()).await.unwrap().bots;
    let lumi = &bots[0];
    assert_eq!(lumi.talk.reach_others, BotReach::Read, "Read only by default");
    let p: BotPutParams = serde_json::from_value(json!({"id": lumi.id, "on": true, "agentId": "fake", "access": "auto", "caps": {"hour": 40, "day": 200}})).unwrap();
    let bot = a.local.call::<BotsPut>(p).await.unwrap().bot;
    let ev = &mut a.ev;
    let text = [
        line("computer_threads", json!({"computer": "minimac"})),
        line("computer_start_agent", json!({"computer": "minimac", "agentId": "fake", "text": "x"})),
    ]
    .join("\n");
    let r = a.local.call::<BotSend>(BotSendParams { id: bot.id.clone(), text, attachments: vec![] }).await.unwrap();
    assert!(r.started);
    ev.until(|e| matches!(e, Event::Bot(b) if b.bot.id == bot.id && b.bot.run == RunState::Working)).await;
    ev.until(|e| matches!(e, Event::Bot(b) if b.bot.id == bot.id && b.bot.run != RunState::Working)).await;
    let act = a.local.call::<BotActivityGet>(BotActivityParams { id: bot.id.clone(), before: None, limit: 50 }).await.unwrap().activity;
    let read = act.iter().find(|x| x.tool == "computer_threads").expect("read");
    let start = act.iter().find(|x| x.tool == "computer_start_agent").expect("start");
    assert_eq!(read.outcome, ToolOutcome::Ok, "{read:?}");
    assert_eq!(start.refused, Some(ToolRefusal::Level), "{start:?}");

    // A cloud computer: its set-up's mark in the data folder, and its threads reach without asking.
    let cloud = Computer::with(&tmp, "lumen-vs5was", |home| std::fs::write(home.join("cloud-setup.json"), "{}").unwrap()).await;
    let s = cloud.local.call::<SettingsGet>(Empty {}).await.unwrap();
    assert_eq!(s.settings.threads_reach, Some(ReachMode::Allowed));
    // Scaled down, it stays as she set it.
    let s = cloud.settings(json!({"threadsReach": "ask"})).await;
    assert_eq!(s.threads_reach, Some(ReachMode::Ask));
}

/// The reach tools' table in docs/REACH.md is the engine's catalogue.
#[test]
fn the_reach_table_is_the_engine_s_catalogue() {
    let doc = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/REACH.md")).unwrap();
    let start = doc.find("<!-- reach-table -->").expect("the table's start");
    let end = doc.find("<!-- /reach-table -->").expect("the table's end");
    let rows: Vec<Vec<String>> = doc[start..end]
        .lines()
        .filter(|l| l.starts_with("| `"))
        .map(|l| l.trim_matches('|').split('|').map(|x| x.trim().to_string()).collect())
        .collect();
    assert_eq!(rows.len(), lumen_engine::tools::REACH_TOOLS.len());
    for t in lumen_engine::tools::REACH_TOOLS {
        let r = rows.iter().find(|r| r[0].trim_matches('`') == t.name).unwrap_or_else(|| panic!("{} is not in REACH.md", t.name));
        assert_eq!(r[1], t.kind.as_str(), "{}", t.name);
        for (i, level) in Access::ALL.iter().enumerate() {
            let want = if level.rank() >= t.kind.needs().rank() { "yes" } else { "no" };
            assert_eq!(r[2 + i], want, "{} at {level:?}", t.name);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stopping_a_helper_on_the_other_computer_wakes_its_parent() {
    let tmp = TempDir::new("reach-stop-helper");
    let (mut a, b) = pair(&tmp).await;
    a.settings(json!({"threadsReach": "allowed"})).await;
    let tid = a.thread(Access::FullAccess, "hello").await;
    let start = r#"tool: computer_start_agent {"computer":"minimac","agentId":"fake","text":"a \u0073low job"}"#;
    let came = calls(&mut a, &tid, &[start.into()], None).await;
    let started = &came["computer_start_agent"];
    assert!(started.ok, "{started:?}");
    let hid = started.words.split(", as thread ").nth(1).unwrap().split(';').next().unwrap().trim();
    b.local.stop(hid).await.unwrap();
    for _ in 0..200 {
        let d = a.local.open_thread(&tid).await.unwrap();
        let notices: Vec<_> = d.entries.iter().filter_map(|e| match e {
            Entry::Notice(n) if n.notice == Notice::HelpersTold => n.helpers.as_ref(),
            _ => None,
        }).flatten().collect();
        if !notices.is_empty() && d.shell.run == RunState::Idle {
            assert_eq!(notices.len(), 1);
            assert_eq!(notices[0].outcome, HelperOutcome::Stopped);
            assert_eq!(notices[0].thread_id.as_deref(), Some(hid));
            assert_eq!(notices[0].computer.as_deref(), Some("minimac"));
            assert!(d.shell.waiting_on.is_none());
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no stop notice from the other computer");
}
