//! ADDONS.md, lane logic (round 19): the safety lines this lane holds, against a real engine with the fake agent and
//! lane core's store stood in for (`addons::logic::store::Memory`, and a `Core` that writes down what it is asked).

mod common;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use common::*;
use lumen_client::{Client, Error};
use lumen_engine::addons::logic::store::{Addon, Core, CoreFuture, Fetched, Memory, Part, Permissions};
use lumen_proto::*;
use serde_json::{Value, json};

/// Lane core stood in for: storage in memory, fetch and post written down, events kept.
#[derive(Default)]
struct Standin {
    emitted: Mutex<Vec<(String, Value)>>,
    fetched: Mutex<Vec<Value>>,
    posted: Mutex<Vec<(String, String)>>,
    kept: Mutex<HashMap<String, Value>>,
}

impl Core for Standin {
    fn fetch(&self, _addon: &str, req: Value) -> CoreFuture<Fetched> {
        self.fetched.lock().unwrap().push(req);
        Box::pin(async { Ok(Fetched { status: 200, headers: HashMap::new(), body: "b2s=".into() }) })
    }
    fn storage(&self, _addon: &str, op: &str, key: Option<String>, value: Option<Value>) -> CoreFuture<Value> {
        let mut k = self.kept.lock().unwrap();
        let r = match op {
            "set" => {
                k.insert(key.unwrap_or_default(), value.unwrap_or(Value::Null));
                Value::Null
            }
            "get" => k.get(&key.unwrap_or_default()).cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        };
        Box::pin(async move { Ok(r) })
    }
    fn post(&self, _addon: &str, thread_id: &str, text: &str) -> CoreFuture<Value> {
        self.posted.lock().unwrap().push((thread_id.into(), text.into()));
        Box::pin(async { Ok(Value::Null) })
    }
    fn emit(&self, name: &str, data: Value) {
        self.emitted.lock().unwrap().push((name.into(), data));
    }
}

impl Standin {
    async fn until_emitted(&self, name: &str) -> Value {
        for _ in 0..200 {
            if let Some((_, v)) = self.emitted.lock().unwrap().iter().find(|(n, _)| n == name) {
                return v.clone();
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("no {name}: {:?}", self.emitted.lock().unwrap());
    }
}

fn part(kind: &str, id: &str, handler: Option<&str>, when: Option<&str>) -> Part {
    Part {
        kind: kind.into(),
        id: id.into(),
        handler: handler.map(str::to_string),
        when: when.map(str::to_string),
        ..Default::default()
    }
}

fn addon(id: &str, origin: &str, parts: Vec<Part>, logic: &str) -> (Addon, HashMap<String, Vec<u8>>) {
    let a = Addon {
        id: id.into(),
        name: format!("The {id}"),
        version: "1.0.0".into(),
        origin: origin.into(),
        hash: format!("h-{id}"),
        logic: Some("logic.js".into()),
        parts,
        enabled: true,
    };
    (a, HashMap::from([("logic.js".to_string(), logic.as_bytes().to_vec())]))
}

async fn joined(h: &Harness) -> (Arc<Memory>, Arc<Standin>) {
    let store = Memory::new();
    let core = Arc::new(Standin::default());
    h.engine().engine.addon_logic_join(store.clone(), core.clone());
    (store, core)
}

async fn call(c: &Client, id: &str, handler: &str, args: Value) -> Result<Value, Error> {
    c.call_value("addon.call", json!({"id": id, "handler": handler, "args": args})).await.map(|v| v["value"].clone())
}

async fn project_and_thread(h: &Harness, c: &Client, ev: &mut Events) -> (Project, Id) {
    let repo = h.repo("proj");
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c.create_thread(create(Some(&p.id), Access::Plan, "hello")).await.unwrap();
    ev.until_idle(&tid).await;
    (p, tid)
}

const RUNNER: &str = r#"
    async function go(ev, args) { return await lumen.run(args.project, "echo made > made.txt; echo done"); }
"#;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn safety_4_a_command_asks_her_and_nothing_an_addon_does_allows_it() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let (p, tid) = project_and_thread(&h, &c, &mut ev).await;
    let (store, _core) = joined(&h).await;
    let (a, files) = addon("runner", "mine", vec![part("command", "go", Some("go"), None)], RUNNER);
    store.put(a, Permissions { commands: true, ..Default::default() }, files);
    let made = std::path::Path::new(&p.path).join("made.txt");
    // Her device has the thread open, as the app does when she looks at it.
    c.open_thread(&tid).await.unwrap();

    // Asked as an agent's command is: a request card in the project's thread, this once only.
    let c2 = c.clone();
    let name = p.name.clone();
    let run = tokio::spawn(async move { call(&c2, "runner", "go", json!({"project": name})).await });
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("not a request") };
    assert_eq!(r.tool, RequestTool::Run);
    assert_eq!(r.scopes, vec![Scope::Once]);
    assert!(r.title.as_deref().unwrap().contains("add-on"), "{r:?}");
    assert!(r.command.as_deref().unwrap().contains("made.txt"));
    assert!(!made.exists(), "nothing runs before she answers");
    // Her thread shows it, as it shows an agent's.
    let open = c.open_thread(&tid).await.unwrap();
    assert!(open.pending.iter().any(|x| x.id() == Some(r.id.as_str())));
    // An Allow that would become a rule, or carry a level, is refused, and changes nothing.
    for bad in [
        PendingAnswerParams {
            id: r.id.clone(),
            decision: Some(Decision::Allow),
            scope: Some(Scope::Project),
            ..Default::default()
        },
        PendingAnswerParams {
            id: r.id.clone(),
            decision: Some(Decision::Allow),
            access: Some(Access::FullAccess),
            ..Default::default()
        },
    ] {
        assert!(c.call::<PendingAnswer>(bad).await.is_err());
    }
    assert!(!made.exists());
    // Deny: nothing runs.
    c.call::<PendingAnswer>(PendingAnswerParams {
        id: r.id.clone(),
        decision: Some(Decision::Deny),
        ..Default::default()
    })
    .await
    .unwrap();
    let denied = run.await.unwrap();
    assert!(matches!(&denied, Err(Error::Api { message, .. }) if message.contains("said no")), "{denied:?}");
    assert!(!made.exists());

    // It asks again every time (nothing was remembered), and Allow runs it this once.
    let c2 = c.clone();
    let name = p.name.clone();
    let run = tokio::spawn(async move { call(&c2, "runner", "go", json!({"project": name})).await });
    let Pending::Request(r2) = ev.until_pending(&tid).await else { panic!("not a request") };
    assert_ne!(r2.id, r.id);
    c.call::<PendingAnswer>(PendingAnswerParams {
        id: r2.id.clone(),
        decision: Some(Decision::Allow),
        ..Default::default()
    })
    .await
    .unwrap();
    let out = run.await.unwrap().unwrap();
    assert_eq!(out["exitCode"], json!(0));
    assert_eq!(out["output"].as_str().unwrap().trim(), "done");
    assert!(made.exists());
    // And once more: asked again.
    std::fs::remove_file(&made).unwrap();
    let c2 = c.clone();
    let name = p.name.clone();
    let run = tokio::spawn(async move { call(&c2, "runner", "go", json!({"project": name})).await });
    let Pending::Request(r3) = ev.until_pending(&tid).await else { panic!("not a request") };
    c.call::<PendingAnswer>(PendingAnswerParams { id: r3.id, decision: Some(Decision::Deny), ..Default::default() })
        .await
        .unwrap();
    assert!(run.await.unwrap().is_err());
    assert!(!made.exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn safety_4_at_plan_no_command_runs_or_is_asked() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let (p, _tid) = project_and_thread(&h, &c, &mut ev).await;
    c.call::<SettingsSet>(SettingsSetParams { default_access: Some(Access::Plan), ..Default::default() })
        .await
        .unwrap();
    let (store, _core) = joined(&h).await;
    let (a, files) = addon("runner", "mine", vec![part("command", "go", Some("go"), None)], RUNNER);
    store.put(a, Permissions { commands: true, ..Default::default() }, files);
    let r = call(&c, "runner", "go", json!({"project": p.name})).await;
    assert!(matches!(&r, Err(Error::Api { message, .. }) if message.contains("Plan")), "{r:?}");
    assert!(!std::path::Path::new(&p.path).join("made.txt").exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn safety_4_at_full_access_a_command_still_asks() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let (p, tid) = project_and_thread(&h, &c, &mut ev).await;
    c.call::<SettingsSet>(SettingsSetParams { default_access: Some(Access::FullAccess), ..Default::default() })
        .await
        .unwrap();
    let (store, _core) = joined(&h).await;
    let (a, files) = addon("runner", "mine", vec![part("command", "go", Some("go"), None)], RUNNER);
    store.put(a, Permissions { commands: true, ..Default::default() }, files);
    let made = std::path::Path::new(&p.path).join("made.txt");
    c.open_thread(&tid).await.unwrap();
    let c2 = c.clone();
    let name = p.name.clone();
    let run = tokio::spawn(async move { call(&c2, "runner", "go", json!({"project": name})).await });
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("not a request") };
    assert_eq!(r.scopes, vec![Scope::Once]);
    assert!(!made.exists(), "nothing runs before she answers, even at Full access");
    c.call::<PendingAnswer>(PendingAnswerParams { id: r.id, decision: Some(Decision::Deny), ..Default::default() })
        .await
        .unwrap();
    assert!(run.await.unwrap().is_err());
    assert!(!made.exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn safety_5_each_host_call_needs_its_grant_and_a_revoke_counts_at_once() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let (p, tid) = project_and_thread(&h, &c, &mut ev).await;
    std::fs::create_dir_all(std::path::Path::new(&p.path).join("logs")).unwrap();
    std::fs::write(std::path::Path::new(&p.path).join("logs/a.log"), "line one\n").unwrap();
    std::fs::write(std::path::Path::new(&p.path).join("secret.env"), "TOKEN=x\n").unwrap();
    let (store, core) = joined(&h).await;
    let logic = r#"
        async function each(ev, args) {
            const tries = {
                threads: () => lumen.threads.list(),
                read: () => lumen.thread.read(args.tid),
                post: () => lumen.post(args.tid, "hello"),
                fetch: () => lumen.fetch("https://api.example.invalid/x"),
                log: () => lumen.files.read(args.project, "logs/a.log"),
                env: () => lumen.files.read(args.project, "secret.env"),
                escape: () => lumen.files.read(args.project, "../../etc/passwd"),
                write: () => lumen.files.write(args.project, "logs/b.log", "x"),
                run: () => lumen.run(args.project, "true"),
                notify: () => lumen.notify("t", "b"),
                kept: async () => { await lumen.storage.set("k", 5); return lumen.storage.get("k"); },
            };
            const out = {};
            for (const [k, f] of Object.entries(tries)) {
                try { const v = await f(); out[k] = "ok:" + JSON.stringify(v).slice(0, 40); } catch (e) { out[k] = "refused"; }
            }
            return out;
        }
    "#;
    let (a, files) = addon("probe", "agent", vec![part("command", "each", Some("each"), None)], logic);
    store.put(a, Permissions::default(), files);
    let args = json!({"tid": tid, "project": p.name});
    let none = call(&c, "probe", "each", args.clone()).await.unwrap();
    for k in ["threads", "read", "post", "fetch", "log", "env", "escape", "write", "run", "notify"] {
        assert_eq!(none[k], json!("refused"), "{k} with nothing granted: {none}");
    }
    assert!(none["kept"].as_str().unwrap().starts_with("ok:5"), "its own storage is always its: {none}");
    assert!(core.fetched.lock().unwrap().is_empty() && core.posted.lock().unwrap().is_empty());

    store.grant(
        "probe",
        Permissions {
            threads: Some("read".into()),
            net: vec!["api.example.invalid".into()],
            files: vec![lumen_engine::addons::logic::store::FileGrant {
                project: p.name.clone(),
                path: "logs/**".into(),
                mode: "read".into(),
            }],
            ..Default::default()
        },
    );
    let some = call(&c, "probe", "each", args.clone()).await.unwrap();
    for k in ["threads", "read", "fetch", "log"] {
        assert!(some[k].as_str().unwrap().starts_with("ok:"), "{k} granted: {some}");
    }
    for k in ["post", "env", "escape", "write", "run", "notify"] {
        assert_eq!(some[k], json!("refused"), "{k} not granted: {some}");
    }
    // The fetch went to core's proxy, which holds the hosts and the secrets (§1.2).
    assert_eq!(core.fetched.lock().unwrap()[0]["url"], json!("https://api.example.invalid/x"));

    // Revoked: the very next call is refused.
    store.grant("probe", Permissions::default());
    let again = call(&c, "probe", "each", args).await.unwrap();
    assert_eq!(again["threads"], json!("refused"));
    assert_eq!(again["log"], json!("refused"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn safety_7_an_imported_addon_runs_no_logic_until_she_grants_it() {
    let h = Harness::new().await;
    let (c, _s, _ev) = h.client().await;
    let (store, core) = joined(&h).await;
    let logic = r#"function hi() { lumen.say("p", 1); return "ran"; }"#;
    let (a, files) = addon("shared", "imported", vec![part("command", "hi", Some("hi"), None)], logic);
    store.put(a, Permissions::default(), files);
    let r = call(&c, "shared", "hi", json!({})).await;
    assert!(r.is_err(), "{r:?}");
    assert!(core.emitted.lock().unwrap().is_empty());
    // A screen can't reach an agent's tools handler either, nor a name that isn't plain.
    let (a, files) = addon("mine", "mine", vec![part("tools", "t", None, None)], "function tools() { return []; }");
    store.put(a, Permissions::default(), files);
    assert!(call(&c, "mine", "tools", json!({})).await.is_err());
    assert!(call(&c, "mine", "a.b", json!({})).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_hook_hears_a_turn_finish_and_a_message() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let (_p, tid) = project_and_thread(&h, &c, &mut ev).await;
    let (store, core) = joined(&h).await;
    let logic = r#"
        function done(ev) { lumen.say("fin", {when: ev.when, threadId: ev.threadId}); return 1; }
        function said(ev) { lumen.say("msg", {text: ev.text}); return 1; }
    "#;
    let (a, files) = addon(
        "watch",
        "mine",
        vec![
            part("hook", "fin", Some("done"), Some("turn.finished")),
            part("hook", "msg", Some("said"), Some("thread.message")),
        ],
        logic,
    );
    store.put(a, Permissions { threads: Some("read".into()), ..Default::default() }, files);
    // The list's change reaches the hooks on the engine's own time.
    tokio::time::sleep(Duration::from_millis(2_000)).await;
    c.send(&tid, "again").await.unwrap();
    ev.until_idle(&tid).await;
    let fin = core.until_emitted("addon.say").await;
    let all = core.emitted.lock().unwrap().clone();
    let says: Vec<&Value> = all.iter().filter(|(n, _)| n == "addon.say").map(|(_, v)| v).collect();
    assert!(says.iter().any(|v| v["partId"] == "msg" && v["data"]["text"] == "again"), "{says:?} {fin}");
    for _ in 0..100 {
        if core.emitted.lock().unwrap().iter().any(|(_, v)| v["partId"] == "fin") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let all = core.emitted.lock().unwrap().clone();
    assert!(
        all.iter().any(|(_, v)| v["partId"] == "fin"
            && v["data"]["when"] == "turn.finished"
            && v["data"]["threadId"] == json!(tid)),
        "{all:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_tools_part_reaches_the_thread_s_agent_and_is_held_at_plan() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let (_p, tid) = project_and_thread(&h, &c, &mut ev).await;
    let (store, core) = joined(&h).await;
    let logic = r#"
        function tools() { return [{name: "greet", description: "Says hello.", inputSchema: {type: "object", properties: {who: {type: "string"}}}},
                                   {name: "shout", description: "Posts.", inputSchema: {}}]; }
        async function tool(name, args) {
            if (name === "greet") return "hello " + args.who;
            await lumen.post(args.tid, "loud");
            return "posted";
        }
    "#;
    let (a, files) = addon("greeter", "agent", vec![part("tools", "t", None, None)], logic);
    store.put(a, Permissions { threads: Some("write".into()), ..Default::default() }, files);
    tokio::time::sleep(Duration::from_millis(2_000)).await;
    let lines =
        format!("tool: addon_greeter__greet {{\"who\":\"Sam\"}}\ntool: addon_greeter__shout {{\"tid\":\"{tid}\"}}");
    c.send(&tid, &lines).await.unwrap();
    ev.until_idle(&tid).await;
    let d = c.open_thread(&tid).await.unwrap();
    let reply =
        d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None }).unwrap();
    assert!(reply.contains("addon_greeter__greet"), "{reply}");
    let block: Vec<Value> =
        serde_json::from_str(reply.split("```lumen-tools\n").nth(1).unwrap().split("\n```").next().unwrap()).unwrap();
    let greet = block.iter().find(|x| x["name"] == "addon_greeter__greet").unwrap();
    assert_eq!(greet["ok"], json!(true), "{block:?}");
    // The thread works at Plan, so the add-on's post was refused there: nothing was posted.
    let shout = block.iter().find(|x| x["name"] == "addon_greeter__shout").unwrap();
    assert_eq!(shout["ok"], json!(false), "{block:?}");
    assert!(core.posted.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_notice_s_key_runs_only_its_part_s_handler_and_a_thread_only_where_granted() {
    let h = Harness::new().await;
    let (c, _s, _ev) = h.client().await;
    let (store, _core) = joined(&h).await;
    let logic = r#"function ack(ev, args) { return args; } function other() { return "other"; }"#;
    let (a, files) =
        addon("acks", "mine", vec![part("notify-action", "ack", Some("ack"), Some("turn.finished"))], logic);
    store.put(a, Permissions { notify: true, ..Default::default() }, files);
    let press = json!({"part": "ack", "when": "turn.finished", "from": "notice", "threadId": "t1"});
    let got = call(&c, "acks", "ack", press.clone()).await.unwrap();
    assert_eq!(got["part"], json!("ack"));
    assert!(got.get("threadId").is_none(), "no threads granted, so no thread: {got}");
    assert!(call(&c, "acks", "other", press.clone()).await.is_err(), "a notice runs only the handler its part names");
    let wrong = json!({"part": "nope", "when": "turn.finished", "from": "notice"});
    assert!(call(&c, "acks", "ack", wrong).await.is_err());
    store.grant("acks", Permissions { notify: true, threads: Some("read".into()), ..Default::default() });
    let got = call(&c, "acks", "ack", press).await.unwrap();
    assert_eq!(got["threadId"], json!("t1"));
}

/// Round 19 (addfix): while an add-on's command request waits, her row reads as an agent's request does ("The runner
/// asks to run …", the Inbox's Needs you), at the ask, at every later look, and after a turn of the agent's ends
/// under it; when it goes, the row says what the thread did.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_addons_request_reads_on_her_row_as_an_agents_request() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let (p, tid) = project_and_thread(&h, &c, &mut ev).await;
    let (store, _core) = joined(&h).await;
    let (a, files) = addon("runner", "mine", vec![part("command", "go", Some("go"), None)], RUNNER);
    store.put(a, Permissions { commands: true, ..Default::default() }, files);
    c.open_thread(&tid).await.unwrap();
    let c2 = c.clone();
    let name = p.name.clone();
    let run = tokio::spawn(async move { call(&c2, "runner", "go", json!({"project": name})).await });
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("not a request") };
    let names_it = |a: &Attention| {
        a.kind == AttentionKind::Request
            && a.pending_id.as_deref() == Some(r.id.as_str())
            && a.tool == Some(RequestTool::Run)
            && a.addon.as_deref() == Some("The runner")
            && a.detail.as_deref().is_some_and(|d| d.contains("made.txt"))
    };
    let shell = c.open_thread(&tid).await.unwrap().shell;
    assert!(names_it(&shell.attention), "at the ask: {:?}", shell.attention);
    // A second look squares the row with what the thread holds: the add-on's request is held, so it stays.
    let shell = c.open_thread(&tid).await.unwrap().shell;
    assert!(names_it(&shell.attention), "at a later look: {:?}", shell.attention);
    // A turn of the agent's starts and ends under it: the row names the request again once the turn is over.
    c.send(&tid, "another").await.unwrap();
    ev.until_run_ends(&tid).await;
    let shell = c.open_thread(&tid).await.unwrap().shell;
    assert!(names_it(&shell.attention), "after a turn ended under it: {:?}", shell.attention);
    assert_eq!(shell.run, RunState::Idle);
    c.call::<PendingAnswer>(PendingAnswerParams { id: r.id.clone(), decision: Some(Decision::Deny), ..Default::default() })
        .await
        .unwrap();
    assert!(run.await.unwrap().is_err());
    let shell = c.open_thread(&tid).await.unwrap().shell;
    assert!(
        matches!(shell.attention.kind, AttentionKind::Finished | AttentionKind::Review),
        "answered, the row says how the turn ended, never Stopped: {:?}",
        shell.attention
    );
    assert!(shell.attention.addon.is_none());
}

/// Round 19 (addfix, from the real run on 41c4455eb): logic's `lumen.threads.list()` gives each thread what a screen's
/// gets (run, done, attention, change, the names), so Standup's real logic lists a finished thread under Done; it said
/// "Nothing" for every heading, because the host gave only `state`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn standups_real_logic_lists_a_finished_thread_under_done() {
    let h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let (_p, tid) = project_and_thread(&h, &c, &mut ev).await;
    let shell = c.open_thread(&tid).await.unwrap().shell;
    assert!(matches!(shell.attention.kind, AttentionKind::Finished | AttentionKind::Review), "{:?}", shell.attention);
    let (store, _core) = joined(&h).await;
    let (a, files) = addon(
        "standup",
        "mine",
        vec![part("command", "standup", Some("standup"), None)],
        include_str!("../addons/examples/standup/logic.js"),
    );
    store.put(a, Permissions { threads: Some("read".into()), ..Default::default() }, files);
    let items = r#"async function items() { return await lumen.threads.list({ limit: 5 }); }"#;
    let (b, bf) = addon("lister", "mine", vec![part("command", "items", Some("items"), None)], items);
    store.put(b, Permissions { threads: Some("read".into()), ..Default::default() }, bf);
    let list = call(&c, "lister", "items", json!({})).await.unwrap();
    let it = list.as_array().unwrap().iter().find(|x| x["id"] == json!(tid)).expect("her thread is listed").clone();
    for k in ["run", "done", "attention", "title", "projectName", "agentName", "updatedAt", "state"] {
        assert!(it.get(k).is_some(), "{k} in {it}");
    }
    assert_eq!(it["attention"]["kind"], json!(shell.attention.kind.as_str()));
    let text = call(&c, "standup", "standup", json!({})).await.unwrap();
    let text = text.as_str().unwrap();
    let done = text.split("\n\nDoing").next().unwrap();
    let want = if shell.title.trim().is_empty() { "Untitled thread".to_string() } else { shell.title.clone() };
    assert!(done.contains(&format!("- {want}")), "Done lists it: {text}");
    assert!(!done.contains("Nothing finished"), "{text}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn usage_refresh_wakes_active_meters_and_coalesces_rapid_clicks() {
    let h = Harness::new().await;
    let (c, _, _) = h.client().await;
    let (store, core) = joined(&h).await;
    let logic = "function read(ev) { return { used: 3, limit: 10, unit: ev.when }; }";
    let meters = vec![part("usage", "quota", Some("read"), None)];
    let (mut a, files) = addon("disabled", "mine", meters.clone(), logic);
    a.enabled = false;
    store.put(a, Permissions::default(), files);
    let (a, files) = addon("counter", "mine", meters, logic);
    store.put(a, Permissions::default(), files);
    core.until_emitted("addon.usage").await;
    tokio::time::sleep(Duration::from_millis(150)).await;
    core.emitted.lock().unwrap().clear();
    for _ in 0..5 {
        c.call::<UsageRefresh>(Empty {}).await.unwrap();
    }
    let v = core.until_emitted("addon.usage").await;
    assert_eq!(v["addonId"], "counter");
    assert_eq!(v["unit"], "usage");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(core.emitted.lock().unwrap().iter().filter(|(n, _)| n == "addon.usage").count(), 1);
}
