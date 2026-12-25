//! Undo This Turn (PROTOCOL-2.md, "Undo This Turn"), and Edit and send again and Fork from an older message never
//! handing an agent the turns cut away: on the real engine through the client, with the demo agent and with stand-ins
//! for Claude Code, Codex and OpenCode. No real agent is ever started.

mod common;

use std::path::Path;

use common::*;
use lumen_client::{Client, Error};
use lumen_proto::*;
use serde_json::{Value, json};

async fn add(c: &Client, dir: &Path) -> Project {
    c.call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None }).await.unwrap().project
}

async fn detail(c: &Client, tid: &str) -> ThreadDetail {
    c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap()
}

fn users(d: &ThreadDetail) -> Vec<UserEntry> {
    d.entries
        .iter()
        .filter_map(|e| match e {
            Entry::User(u) => Some(u.clone()),
            _ => None,
        })
        .collect()
}

fn ids(d: &ThreadDetail) -> Vec<String> {
    d.entries.iter().filter_map(|e| e.id().map(str::to_string)).collect()
}

fn undo(id: &str, entry: Option<&str>) -> ThreadUndoTurnParams {
    ThreadUndoTurnParams { id: id.into(), entry_id: entry.map(str::to_string) }
}

fn conflict<T: std::fmt::Debug>(r: Result<T, Error>) -> String {
    match r {
        Err(Error::Api { code: ErrorCode::Conflict, message }) => message,
        other => panic!("not a conflict: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn undo_this_turn_takes_the_turn_out_keeps_it_on_a_branch_and_puts_the_files_back() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == feature::UNDO_TURN));
    let dir = h.repo("undo");
    let p = add(&c, &dir).await;
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "hello first")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    c.send(&tid, "change the notes").await.unwrap();
    ev.until_run_ends(&tid).await;
    assert!(dir.join("lumen-fake.md").exists(), "the demo agent wrote its file");
    c.send(&tid, "and a third").await.unwrap();
    ev.until_run_ends(&tid).await;
    let before = detail(&c, &tid).await;
    let all_ids = ids(&before);
    let second = users(&before)[1].clone();
    assert!(second.checkpoint.is_some(), "a checkpoint before the second message");

    let r = c.call::<ThreadUndoTurn>(undo(&tid, Some(&second.id))).await.unwrap();
    assert_eq!((r.turns, r.files), (2, UndoFiles::Restored));
    assert_eq!(r.draft.as_deref(), Some("change the notes"), "its words go back into the message box");
    assert!(!dir.join("lumen-fake.md").exists(), "the files are back as they were before it");
    let restore = r.restore.clone().expect("the restore");

    // This thread: what came before, then the restore's notice; the draft holds the words.
    let now = detail(&c, &tid).await;
    assert_eq!(users(&now).iter().map(|u| u.text.as_str()).collect::<Vec<_>>(), ["hello first"]);
    assert_eq!(now.draft.as_deref(), Some("change the notes"));
    let last = now.entries.last().unwrap();
    assert!(
        matches!(last, Entry::Notice(n) if n.notice == Notice::TurnUndone && n.restore_id.as_deref() == Some(restore.id.as_str()) && n.detail.as_deref() == Some(r.branch_id.as_str())),
        "{last:?}"
    );
    // The branch: every entry, under its own id, beside it, with the session carried on.
    let b = detail(&c, &r.branch_id).await;
    assert_eq!(ids(&b), all_ids, "every message is kept on the branch");
    assert!(b.shell.title.ends_with(" (undone)"), "{}", b.shell.title);
    assert!(b.shell.undone_at.is_some());
    assert_eq!(b.shell.forked_from.as_ref().map(|f| (f.thread_id.as_str(), f.entry_id.as_deref())), Some((tid.as_str(), Some(second.id.as_str()))));
    assert_eq!(b.shell.project_id, now.shell.project_id);
    assert_eq!(b.shell.run, RunState::Idle);
    // What was said in it is found there too.
    let hits = c.call::<SearchThreads>(SearchParams { query: "third".into(), limit: 10 }).await.unwrap().hits;
    assert!(hits.iter().any(|h| h.thread_id == r.branch_id), "{hits:?}");
    assert!(!hits.iter().any(|h| h.thread_id == tid && h.entry_id.is_some()), "{hits:?}");

    // Its agent starts again briefed with what is left: none of the undone turns.
    c.send(&tid, "go on").await.unwrap();
    let evs = ev.until_run_ends(&tid).await;
    let a = last_agent_entry(&evs).unwrap();
    assert!(a.text.contains("This conversation began before this session"), "{}", a.text);
    assert!(a.text.contains("hello first") && !a.text.contains("change the notes") && !a.text.contains("third"), "{}", a.text);

    // The files' restore can itself be undone.
    c.call::<ThreadRestoreUndo>(ThreadRestoreUndoParams { id: tid.clone(), restore_id: restore.id }).await.unwrap();
    assert!(dir.join("lumen-fake.md").exists());

    // A restart keeps both as they are.
    drop(c);
    let mut h = h;
    h.shutdown().await;
    let r2 = lumen_engine::start(config(&h.home(), None), Some(0)).await.unwrap();
    let opts = lumen_client::Options { home: Some(h.home()), client_name: "test".into(), ..Default::default() };
    let (c2, _s, _rx) = Client::connect(opts).await.unwrap();
    assert_eq!(ids(&detail(&c2, &r.branch_id).await), all_ids);
    assert_eq!(users(&detail(&c2, &tid).await).len(), 2, "hello first, and go on");
    r2.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_undo_this_turn_refuses_and_where_the_files_stay() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    // No project: no checkpoint, the conversation still goes back; the last message by default.
    let tid = c.create_thread(create(None, Access::FullAccess, "plain one")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    c.send(&tid, "plain two").await.unwrap();
    ev.until_run_ends(&tid).await;
    let r = c.call::<ThreadUndoTurn>(undo(&tid, None)).await.unwrap();
    assert_eq!((r.turns, r.files, r.restore.is_none()), (1, UndoFiles::NoCheckpoint, true));
    assert_eq!(users(&detail(&c, &tid).await).len(), 1);
    // The draft is left alone when it holds words.
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), draft: Some("mine".into()), ..Default::default() }).await.unwrap();
    let r = c.call::<ThreadUndoTurn>(undo(&tid, None)).await.unwrap();
    assert_eq!(r.draft, None);
    assert_eq!(detail(&c, &tid).await.draft.as_deref(), Some("mine"));
    assert!(users(&detail(&c, &tid).await).is_empty());
    // Undone again, a branch's title says it once.
    let b = detail(&c, &r.branch_id).await;
    c.open_thread(&r.branch_id).await.unwrap();
    c.send(&r.branch_id, "more there").await.unwrap();
    ev.until_run_ends(&r.branch_id).await;
    let r3 = c.call::<ThreadUndoTurn>(undo(&r.branch_id, None)).await.unwrap();
    assert_eq!(detail(&c, &r3.branch_id).await.shell.title, b.shell.title);

    // Nothing of the person's: not found. A reply's id: bad request. Another thread's: not found.
    let none = c.call::<ThreadUndoTurn>(undo(&tid, None)).await;
    assert!(matches!(none, Err(Error::Api { code: ErrorCode::NotFound, .. })), "{none:?}");
    let reply = detail(&c, &r.branch_id).await.entries.iter().find_map(|e| match e {
        Entry::Agent(a) => Some(a.id.clone()),
        _ => None,
    });
    let bad = c.call::<ThreadUndoTurn>(undo(&r.branch_id, reply.as_deref())).await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{bad:?}");

    // While it works: refused, and nothing changed.
    let w = c.create_thread(create(None, Access::FullAccess, "slow")).await.unwrap();
    c.open_thread(&w).await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == w)).await;
    assert!(conflict(c.call::<ThreadUndoTurn>(undo(&w, None)).await).contains("working"));
    c.call::<ThreadStop>(IdParams { id: w.clone() }).await.unwrap();
    ev.until_idle(&w).await;
    assert_eq!(users(&detail(&c, &w).await).len(), 1);

    // A checkpoint taken in another checkout (the project's, before the thread moved to a worktree) is never put
    // back where the thread works now: the files stay, the conversation goes back.
    let dir = h.repo("moved");
    let p = add(&c, &dir).await;
    let m = c.create_thread(create(Some(&p.id), Access::FullAccess, "change it here")).await.unwrap();
    c.open_thread(&m).await.unwrap();
    ev.until_run_ends(&m).await;
    assert!(dir.join("lumen-fake.md").exists());
    c.call::<ThreadIsolate>(ThreadIsolateParams { id: m.clone(), base: None, carry: Some(false) }).await.unwrap();
    let r = c.call::<ThreadUndoTurn>(undo(&m, None)).await.unwrap();
    assert_eq!(r.files, UndoFiles::Elsewhere);
    assert!(dir.join("lumen-fake.md").exists(), "the project's folder was left alone");
    let wt = detail(&c, &m).await.shell.worktree.expect("still in its worktree");
    assert!(!Path::new(&wt.path).join("lumen-fake.md").exists());
    let b = detail(&c, &r.branch_id).await;
    assert_eq!(b.shell.worktree.as_ref().map(|w| w.path.clone()), Some(wt.path), "the branch works in the same worktree");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_undone_branch_archives_itself_a_week_on_and_never_goes() {
    let h = Harness::with(|c| c.test_clock = true).await;
    let (c, _snap, mut ev) = h.client().await;
    let mut branches = Vec::new();
    for word in ["one", "two", "three"] {
        let t = c.create_thread(create(None, Access::FullAccess, word)).await.unwrap();
        c.open_thread(&t).await.unwrap();
        ev.until_run_ends(&t).await;
        branches.push(c.call::<ThreadUndoTurn>(undo(&t, None)).await.unwrap().branch_id);
    }
    let (plain, pinned, used) = (&branches[0], &branches[1], &branches[2]);
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: pinned.clone(), pinned: Some(true), ..Default::default() }).await.unwrap();
    c.open_thread(used).await.unwrap();
    c.send(used, "said again there").await.unwrap();
    ev.until_run_ends(used).await;
    c.call_value("test.clock", json!({ "advance": 6 * 86_400_000 })).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!detail(&c, plain).await.shell.archived, "not before a week");
    c.call_value("test.clock", json!({ "advance": 86_400_000 + 1000 })).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if &s.thread.id == plain && s.thread.archived)).await;
    assert!(!detail(&c, pinned).await.shell.archived, "a pinned one stays");
    assert!(!detail(&c, used).await.shell.archived, "one used since stays");
    // Archived, never deleted: its entries are there.
    assert!(!detail(&c, plain).await.entries.is_empty());
}

// ---------- per agent: no agent is handed the turns cut away ----------

const S: &str = "sess-1";

fn claude_turn(words: &str) -> Value {
    json!([
        {"out": {"type":"system","subtype":"init","session_id":S,"model":"m","tools":[]}},
        {"expect": "\"subtype\":\"initialize\""},
        {"expect": "\"type\":\"user\""},
        {"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}},
        {"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":words}}}},
        {"out": {"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done"}},
        {"waitEof": true}
    ])
}

fn agent_create(agent: &str, text: &str) -> ThreadCreateParams {
    let mut p = create(None, Access::FullAccess, text);
    p.agent_id = agent.into();
    p
}

/// Three turns, then: an edit of the second, a fork from the first reply, and an undo of the second; each next run
/// must start no session of the old one and be told only what was kept. `said` reads the last message the agent was
/// given and whether it was asked to resume.
async fn three_turns_then_cut(c: &Client, ev: &mut Events, agent: &str, said: impl Fn() -> (String, bool)) {
    let tid = c.create_thread(agent_create(agent, "first ask")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    for t in ["second ask", "third ask"] {
        c.send(&tid, t).await.unwrap();
        ev.until_run_ends(&tid).await;
    }
    let (text, resumed) = said();
    assert!(resumed, "{agent}: a turn in the same thread resumes its session ({text})");
    let d = detail(c, &tid).await;
    let us = users(&d);

    // Edit and send again from the second message.
    let e = c
        .call::<ThreadEditResend>(ThreadEditResendParams { id: tid.clone(), entry_id: us[1].id.clone(), text: "second, edited".into(), attachments: None })
        .await
        .unwrap()
        .thread_id;
    ev.until_run_ends(&e).await;
    let (text, resumed) = said();
    assert!(!resumed, "{agent}: an edit starts a session of its own");
    assert!(text.contains("first ask") && text.contains("second, edited"), "{agent}: {text}");
    assert!(!text.contains("second ask") && !text.contains("third ask"), "{agent}: the turns cut away reach it: {text}");

    // Fork from the first reply, then a message there.
    let first_reply = d.entries.iter().find_map(|e| match e {
        Entry::Agent(a) => Some(a.id.clone()),
        _ => None,
    });
    let f = c.call::<ThreadFork>(ThreadForkParams { id: tid.clone(), entry_id: first_reply }).await.unwrap().thread_id;
    c.send(&f, "from the fork").await.unwrap();
    ev.until_run_ends(&f).await;
    let (text, resumed) = said();
    assert!(!resumed, "{agent}: a fork from the middle starts a session of its own");
    assert!(text.contains("first ask") && !text.contains("second ask") && !text.contains("third ask"), "{agent}: {text}");

    // Undo This Turn from the second message, then a message in the thread.
    c.call::<ThreadUndoTurn>(undo(&tid, Some(&us[1].id))).await.unwrap();
    c.send(&tid, "after the undo").await.unwrap();
    ev.until_run_ends(&tid).await;
    let (text, resumed) = said();
    assert!(!resumed, "{agent}: after an undo the thread starts a new session");
    assert!(text.contains("first ask") && !text.contains("second ask") && !text.contains("third ask"), "{agent}: {text}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_code_is_never_handed_the_turns_cut_away() {
    let tmp = TempDir::new("undo-claude");
    let s = StandIn::new(tmp.path(), &["claude"]);
    let runs: Vec<Value> = (0..6).map(|i| claude_turn(&format!("answer {i}"))).collect();
    s.script("claude", json!({"version": "2.1.40", "runs": runs}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let said = || {
        let starts = s.log("claude").into_iter().filter(|e| e.get("start").is_some()).count();
        let argv = s.argv("claude", starts - 1);
        let users: Vec<Value> = s.stdin("claude").into_iter().filter(|m| m["type"] == "user").collect();
        let text = users.last().unwrap()["message"]["content"][0]["text"].as_str().unwrap().to_string();
        (text, argv.contains(&"--resume".to_string()))
    };
    three_turns_then_cut(&c, &mut ev, "claude", said).await;
}

fn codex_turn(words: &str) -> Value {
    let note = |method: &str, mut p: Value| {
        p["threadId"] = json!("thr_1");
        p["turnId"] = json!("turn_1");
        json!({"out": {"method": method, "params": p}})
    };
    json!([
        {"expect": "\"method\":\"initialize\"", "reply": {"userAgent": "stand-in"}},
        {"expect": "\"method\":\"initialized\""},
        {"expect": "\"method\":\"thread/", "reply": {"thread": {"id": "thr_1"}}},
        {"expect": "\"method\":\"turn/start\"", "reply": {"turn": {"id": "turn_1"}}},
        note("item/agentMessage/delta", json!({"itemId": "m1", "delta": words})),
        note("turn/completed", json!({"turn": {"id": "turn_1", "status": "completed"}})),
        {"waitEof": true}
    ])
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn codex_is_never_handed_the_turns_cut_away() {
    let tmp = TempDir::new("undo-codex");
    let s = StandIn::new(tmp.path(), &["codex"]);
    let runs: Vec<Value> = (0..6).map(|i| codex_turn(&format!("answer {i}"))).collect();
    s.script("codex", json!({"version": "codex-cli 0.98.0", "runs": runs}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let said = || {
        let sent = s.stdin("codex");
        let opened = sent.iter().filter(|m| m["method"] == "thread/start" || m["method"] == "thread/resume").last().cloned().unwrap();
        let turn = sent.iter().filter(|m| m["method"] == "turn/start").last().cloned().unwrap();
        (turn["params"]["input"].to_string(), opened["method"] == "thread/resume")
    };
    three_turns_then_cut(&c, &mut ev, "codex", said).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opencode_is_never_handed_the_turns_cut_away() {
    // r16-opencode: these play `opencode run` (the fallback); `opencode_serve.rs` plays OpenCode's own server.
    unsafe { std::env::set_var("LUMEN_NEXT_OPENCODE_SERVE", "0") };
    let tmp = TempDir::new("undo-opencode");
    let dir = tmp.path().join("agents bin");
    std::fs::create_dir_all(&dir).unwrap();
    let exe = std::path::PathBuf::from(env!("CARGO_BIN_EXE_lumen-standin-cli"));
    #[cfg(unix)]
    std::os::unix::fs::symlink(&exe, dir.join("opencode")).unwrap();
    #[cfg(windows)]
    std::fs::copy(&exe, dir.join("opencode.exe")).unwrap();
    let s = StandIn { dir };
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("opencode").await;
    let said = || {
        let start = s.log("opencode").into_iter().filter(|e| e.get("start").is_some()).last().unwrap();
        let argv: Vec<String> = start["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect();
        // The stand-in logs the first 400 and the last 200 characters of what it was given: all of it here.
        assert!(start["inputLen"].as_u64().unwrap() <= 600, "{start}");
        let (head, tail) = (start["inputHead"].as_str().unwrap(), start["inputTail"].as_str().unwrap());
        (format!("{head}{tail}"), argv.iter().any(|a| a == "-s"))
    };
    three_turns_then_cut(&c, &mut ev, "opencode", said).await;
}
