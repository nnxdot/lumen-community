//! A project's memory (docs/MEMORY.md) through the client: the switch, notes and their limits, what each agent is
//! given (the exact bytes the Demo agent and the stand-ins received), the 8 KB cut, a change carried once, a thread
//! switched off, and offers kept across a restart and never given until saved. No real agent is ever started.

mod common;

use common::*;
use lumen_client::Client;
use lumen_proto::*;
use serde_json::{Value, json};

async fn project(c: &Client, h: &Harness, name: &str) -> Project {
    let dir = h.repo(name);
    c.call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project
}

async fn put(c: &Client, pid: &str, text: &str) -> MemoryNote {
    c.call::<MemoryPut>(MemoryPutParams { project_id: pid.into(), text: Some(text.into()), ..Default::default() })
        .await
        .unwrap()
        .note
}

async fn set(c: &Client, pid: &str, on: bool) -> ProjectMemory {
    c.call::<MemorySet>(MemorySetParams { project_id: pid.into(), on }).await.unwrap().memory
}

async fn get(c: &Client, pid: &str) -> ProjectMemory {
    c.call::<MemoryGet>(MemoryGetParams { project_id: pid.into() }).await.unwrap().memory
}

/// The last reply's text in a thread.
async fn last_reply(c: &Client, tid: &str) -> AgentEntry {
    let d = c.open_thread(tid).await.unwrap();
    d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.clone()) } else { None }).expect("a reply")
}

/// What the Demo agent says it received (its `given` script).
fn received(reply: &AgentEntry) -> String {
    let t = &reply.text;
    let a = t.find("````text\n").expect("a code block") + "````text\n".len();
    let b = t[a..].find("\n````").unwrap() + a;
    t[a..b].to_string()
}

async fn run(c: &Client, ev: &mut Events, pid: Option<&str>, text: &str) -> Id {
    let tid = c.create_thread(create(pid, Access::FullAccess, text)).await.unwrap();
    ev.until_idle(&tid).await;
    tid
}

async fn send(c: &Client, ev: &mut Events, tid: &str, text: &str) {
    c.send(tid, text).await.unwrap();
    ev.until_run_ends(tid).await;
}

fn block(notes: &[&str]) -> String {
    memory_block_of(notes, 0)
}

async fn shell(c: &Client, tid: &str) -> ThreadShell {
    c.call::<Sync>(Empty {}).await.unwrap().threads.into_iter().find(|t| t.id == tid).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_switch_notes_and_their_limits() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == "memory"));
    let p = project(&c, &h, "proj").await;
    std::fs::write(std::path::Path::new(&p.path).join("CLAUDE.md"), "the repo's own").unwrap();
    std::fs::write(std::path::Path::new(&p.path).join("AGENTS.md"), "the repo's own").unwrap();

    let m = get(&c, &p.id).await;
    assert!(!m.on, "off by default");
    assert!(m.notes.is_empty());
    assert_eq!(m.files, vec!["AGENTS.md", "CLAUDE.md"]);
    assert_eq!(m.given.notes, 0);

    let m = set(&c, &p.id, true).await;
    assert!(m.on);
    ev.until(|e| matches!(e, Event::Memory(m) if m.on)).await;

    let a = put(&c, &p.id, "  Use pnpm, never npm.\r\n  ").await;
    assert_eq!(a.text, "Use pnpm, never npm.");
    assert_eq!(a.by, MemoryBy::Person);
    assert!(a.on);
    let b = put(&c, &p.id, "The release branch is `stable`.").await;
    let evs = ev.until(|e| matches!(e, Event::Memory(m) if m.count == 2)).await;
    // The event carries what changed, not the whole memory.
    let Some(Event::Memory(m)) = evs.last() else { panic!() };
    assert_eq!(m.note.as_ref().map(|n| n.id.as_str()), Some(b.id.as_str()));
    assert_eq!((m.gone.as_ref(), m.order.as_ref(), m.given.notes), (None, None, 2));

    // Changed, turned off, ordered, removed; every change an event.
    let changed = c
        .call::<MemoryPut>(MemoryPutParams {
            project_id: p.id.clone(),
            id: Some(a.id.clone()),
            text: Some("Use pnpm 10, never npm.".into()),
            on: Some(false),
            ..Default::default()
        })
        .await
        .unwrap()
        .note;
    assert_eq!(changed.text, "Use pnpm 10, never npm.");
    assert!(!changed.on);
    assert!(changed.changed_at.is_some());
    c.call::<MemoryOrder>(MemoryOrderParams { project_id: p.id.clone(), ids: vec![b.id.clone(), a.id.clone()] })
        .await
        .unwrap();
    let evs = ev.until(|e| matches!(e, Event::Memory(m) if m.order.is_some())).await;
    let Some(Event::Memory(m)) = evs.last() else { panic!() };
    assert_eq!(m.order.clone().unwrap(), vec![b.id.clone(), a.id.clone()]);
    assert!(m.note.is_none());
    let m = get(&c, &p.id).await;
    assert_eq!(m.notes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), vec![b.id.as_str(), a.id.as_str()]);
    assert_eq!(m.given.notes, 1, "the note turned off is not given");
    assert_eq!(m.given.bytes as usize, block(&["The release branch is `stable`."]).len());

    // Wrong calls change nothing.
    let bad = |e: lumen_client::Error| format!("{e:?}");
    for text in ["   ", &"x".repeat(2_001), "a\u{7}b"] {
        let e = c
            .call::<MemoryPut>(MemoryPutParams {
                project_id: p.id.clone(),
                text: Some(text.into()),
                ..Default::default()
            })
            .await
            .unwrap_err();
        assert!(bad(e).contains("BadRequest"), "{text:?}");
    }
    assert!(
        c.call::<MemoryPut>(MemoryPutParams {
            project_id: p.id.clone(),
            text: Some("日".repeat(2_000)),
            ..Default::default()
        })
        .await
        .is_ok()
    );
    for ids in [
        vec![a.id.clone()],
        vec![a.id.clone(), a.id.clone(), b.id.clone()],
        vec!["mn-x".into(), a.id.clone(), b.id.clone()],
    ] {
        assert!(c.call::<MemoryOrder>(MemoryOrderParams { project_id: p.id.clone(), ids }).await.is_err());
    }
    let e = c
        .call::<MemoryRemove>(MemoryRemoveParams { project_id: p.id.clone(), id: "mn-none".into() })
        .await
        .unwrap_err();
    assert!(bad(e).contains("NotFound"));
    let e = c.call::<MemoryGet>(MemoryGetParams { project_id: "p-none".into() }).await.unwrap_err();
    assert!(bad(e).contains("NotFound"));
    c.call::<MemoryRemove>(MemoryRemoveParams { project_id: p.id.clone(), id: a.id.clone() }).await.unwrap();
    let evs = ev.until(|e| matches!(e, Event::Memory(m) if m.gone.is_some())).await;
    let Some(Event::Memory(m)) = evs.last() else { panic!() };
    assert_eq!(m.gone.as_deref(), Some(a.id.as_str()));

    // At most 200 notes.
    let have = get(&c, &p.id).await.notes.len();
    for i in have..200 {
        put(&c, &p.id, &format!("Note {i}")).await;
    }
    let e = c
        .call::<MemoryPut>(MemoryPutParams {
            project_id: p.id.clone(),
            text: Some("one too many".into()),
            ..Default::default()
        })
        .await
        .unwrap_err();
    assert!(bad(e).contains("Conflict"));
    assert_eq!(get(&c, &p.id).await.notes.len(), 200);

    // Nothing was written into the folder, and the repo's files were not touched.
    let mut names: Vec<String> =
        std::fs::read_dir(&p.path).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, vec![".git", "AGENTS.md", "CLAUDE.md", "README.md"]);
    assert_eq!(std::fs::read_to_string(std::path::Path::new(&p.path).join("CLAUDE.md")).unwrap(), "the repo's own");

    // Removed from the list and added again from the same folder: the memory comes back.
    c.call::<ProjectRemove>(IdParams { id: p.id.clone() }).await.unwrap();
    let again = c.call::<ProjectAdd>(ProjectAddParams { path: p.path.clone(), name: None }).await.unwrap().project;
    assert_ne!(again.id, p.id);
    let m = get(&c, &again.id).await;
    assert!(m.on);
    assert_eq!(m.notes.len(), 200);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_demo_agent_is_given_the_block_and_a_change_once() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let p = project(&c, &h, "proj").await;
    put(&c, &p.id, "Use pnpm, never npm.").await;
    let second = put(&c, &p.id, "Line one\nline two").await;

    // Off: nothing is given.
    let tid = run(&c, &mut ev, Some(&p.id), "what were you given?").await;
    assert_eq!(received(&last_reply(&c, &tid).await), "what were you given?");
    assert_eq!(shell(&c, &tid).await.memory_given, None);

    // On: a new session is given the block, exactly, ahead of the person's words.
    set(&c, &p.id, true).await;
    let tid = run(&c, &mut ev, Some(&p.id), "what were you given?").await;
    let want = block(&["Use pnpm, never npm.", "Line one\nline two"]);
    assert_eq!(received(&last_reply(&c, &tid).await), format!("{want}\n\nwhat were you given?"));
    assert!(want.contains("- Line one\n  line two\n"));
    let s = shell(&c, &tid).await;
    assert_eq!((s.memory_given, s.memory_left, s.memory_off), (Some(2), 0, false));
    // The person's words are kept apart from it.
    let d = c.open_thread(&tid).await.unwrap();
    let Some(Entry::User(u)) = d.entries.first() else { panic!() };
    assert_eq!(u.text, "what were you given?");

    // The same session again: nothing changed, nothing more.
    send(&c, &mut ev, &tid, "given now?").await;
    assert_eq!(received(&last_reply(&c, &tid).await), "given now?");

    // A change is carried by the next message, once.
    let third = put(&c, &p.id, "The release branch is `stable`.").await;
    c.call::<MemoryPut>(MemoryPutParams {
        project_id: p.id.clone(),
        id: Some(second.id.clone()),
        on: Some(false),
        ..Default::default()
    })
    .await
    .unwrap();
    send(&c, &mut ev, &tid, "given now?").await;
    let change = memory_change(
        &[("a".into(), "Use pnpm, never npm.".into()), (second.id.clone(), "Line one\nline two".into())],
        &[("a".into(), "Use pnpm, never npm.".into()), (third.id.clone(), "The release branch is `stable`.".into())],
    )
    .unwrap();
    assert_eq!(received(&last_reply(&c, &tid).await), format!("{change}\n\ngiven now?"));
    assert!(change.contains("Added:\n- The release branch is `stable`.\n"));
    assert!(change.contains("No longer applies:\n- Line one\n  line two\n"));
    send(&c, &mut ev, &tid, "given now?").await;
    assert_eq!(received(&last_reply(&c, &tid).await), "given now?", "carried once");

    // A thread without a project has none.
    let lone = run(&c, &mut ev, None, "given?").await;
    assert_eq!(received(&last_reply(&c, &lone).await), "given?");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_thread_switched_off_and_on_and_the_project_turned_off() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let p = project(&c, &h, "proj").await;
    set(&c, &p.id, true).await;
    put(&c, &p.id, "Use pnpm, never npm.").await;
    let tid = run(&c, &mut ev, Some(&p.id), "given?").await;
    assert!(received(&last_reply(&c, &tid).await).starts_with("<project-notes>\n"));

    c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), memory: Some(false), ..Default::default() })
        .await
        .unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.memory_off)).await;
    send(&c, &mut ev, &tid, "given?").await;
    assert_eq!(received(&last_reply(&c, &tid).await), format!("{MEMORY_OFF_CHANGE}\n\ngiven?"));
    let s = shell(&c, &tid).await;
    assert_eq!((s.memory_off, s.memory_given), (true, None));
    send(&c, &mut ev, &tid, "given?").await;
    assert_eq!(received(&last_reply(&c, &tid).await), "given?");
    // Its replies make no offers while it is off.
    send(&c, &mut ev, &tid, "remember this").await;
    let r = last_reply(&c, &tid).await;
    assert!(r.offers.is_none() && r.text.contains("Remember: "), "{r:?}");

    // On again: given whole.
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), memory: Some(true), ..Default::default() })
        .await
        .unwrap();
    send(&c, &mut ev, &tid, "given?").await;
    assert_eq!(received(&last_reply(&c, &tid).await), format!("{}\n\ngiven?", block(&["Use pnpm, never npm."])));

    // The project's memory turned off: the session is told once.
    set(&c, &p.id, false).await;
    send(&c, &mut ev, &tid, "given?").await;
    assert_eq!(received(&last_reply(&c, &tid).await), format!("{MEMORY_OFF_CHANGE}\n\ngiven?"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_8_kb_cut_keeps_the_newest() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let p = project(&c, &h, "proj").await;
    set(&c, &p.id, true).await;
    for i in 0..200 {
        put(&c, &p.id, &format!("{i:03} {}", "x".repeat(1_990))).await;
    }
    let m = get(&c, &p.id).await;
    assert_eq!((m.given.notes, m.given.left), (3, 197));
    assert!(m.given.bytes as usize <= MEMORY_BYTES);
    let tid = run(&c, &mut ev, Some(&p.id), "given?").await;
    let got = received(&last_reply(&c, &tid).await);
    let given = got.strip_suffix("\n\ngiven?").unwrap();
    assert!(given.len() <= MEMORY_BYTES, "{}", given.len());
    assert!(
        given.contains("- 197 ") && given.contains("- 198 ") && given.contains("- 199 ") && !given.contains("- 196 ")
    );
    assert!(given.ends_with("197 older notes were left out to keep this short.\n</project-notes>"));
    let s = shell(&c, &tid).await;
    assert_eq!((s.memory_given, s.memory_left), (Some(3), 197));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn offers_are_kept_and_never_given_until_saved() {
    let mut h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let p = project(&c, &h, "proj").await;
    set(&c, &p.id, true).await;
    put(&c, &p.id, "Use pnpm, never npm.").await;
    let tid = run(&c, &mut ev, Some(&p.id), "please remember this").await;
    let r = last_reply(&c, &tid).await;
    assert_eq!(r.text, "I will keep to that. Nothing was run.");
    let offers = r.offers.clone().unwrap();
    assert_eq!(
        offers.iter().map(|o| o.text.as_str()).collect::<Vec<_>>(),
        vec!["Run the tests with `npm test -- --run` before you push.", "The API lives in `src/api`."]
    );
    assert!(offers.iter().all(|o| o.state == OfferState::Offered));
    assert_eq!(get(&c, &p.id).await.notes.len(), 1, "an offer is not a note");

    // The worst case: at most three, cut to the note limit, empty and repeated ones dropped.
    let worst = run(&c, &mut ev, Some(&p.id), "make offers").await;
    let w = last_reply(&c, &worst).await;
    assert_eq!(w.text, "Here are more notes than I may offer.");
    let wo = w.offers.unwrap();
    assert_eq!(wo.len(), 3);
    assert_eq!(wo[0].text.chars().count(), MEMORY_NOTE_CHARS);
    assert!(wo[1].text.starts_with("استخدم"));
    assert!(wo[2].text.starts_with("リリース"));

    // Kept across a restart.
    let home = h.home();
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&home).await);
    let (c, _snap, mut ev) = h.client().await;
    let r = last_reply(&c, &tid).await;
    assert_eq!(r.offers.as_ref().unwrap().len(), 2);

    // Not given to any agent while only offered.
    let fresh = run(&c, &mut ev, Some(&p.id), "given?").await;
    let got = received(&last_reply(&c, &fresh).await);
    assert_eq!(got, format!("{}\n\ngiven?", block(&["Use pnpm, never npm."])));
    assert!(!got.contains("src/api"));

    // Saved, edited first: a note by the agent, given to the next session; the other dismissed.
    let saved = c
        .call::<MemoryOfferAnswer>(MemoryOfferParams {
            thread_id: tid.clone(),
            entry_id: r.id.clone(),
            offer_id: offers[1].id.clone(),
            save: true,
            text: Some("The API lives in `src/api` and `src/rpc`.".into()),
        })
        .await
        .unwrap()
        .note
        .unwrap();
    assert_eq!(
        (saved.by, saved.agent_id.as_deref(), saved.thread_id.as_deref()),
        (MemoryBy::Agent, Some("fake"), Some(tid.as_str()))
    );
    c.call::<MemoryOfferAnswer>(MemoryOfferParams {
        thread_id: tid.clone(),
        entry_id: r.id.clone(),
        offer_id: offers[0].id.clone(),
        save: false,
        text: None,
    })
    .await
    .unwrap();
    let again = c
        .call::<MemoryOfferAnswer>(MemoryOfferParams {
            thread_id: tid.clone(),
            entry_id: r.id.clone(),
            offer_id: offers[0].id.clone(),
            save: true,
            text: None,
        })
        .await
        .unwrap_err();
    assert!(format!("{again:?}").contains("Conflict"));
    let r = last_reply(&c, &tid).await;
    let states: Vec<_> = r.offers.unwrap().iter().map(|o| (o.state, o.note_id.clone())).collect();
    assert_eq!(states, vec![(OfferState::Dismissed, None), (OfferState::Saved, Some(saved.id.clone()))]);
    let next = run(&c, &mut ev, Some(&p.id), "given?").await;
    let got = received(&last_reply(&c, &next).await);
    assert_eq!(
        got,
        format!("{}\n\ngiven?", block(&["Use pnpm, never npm.", "The API lives in `src/api` and `src/rpc`."]))
    );
    assert!(!got.contains("npm test -- --run"), "the dismissed offer is never given");

    // A reply in a thread without memory keeps its lines.
    let lone = run(&c, &mut ev, None, "remember this").await;
    let r = last_reply(&c, &lone).await;
    assert!(r.offers.is_none() && r.text.ends_with("Remember: The API lives in `src/api`."));
}

// ---------------------------------------------------------------------------------------------
// Claude Code, Codex and an ACP agent, against the stand-in

const S: &str = "sess-123";

fn claude_run(reply: &str) -> Value {
    json!([
        {"out": {"type":"system","subtype":"init","session_id":S,"model":"claude-opus-5-5","tools":[]}},
        {"expect": "\"subtype\":\"initialize\""},
        {"expect": "\"type\":\"user\""},
        {"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}},
        {"out": {"type":"stream_event","session_id":S,"parent_tool_use_id":null,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":reply}}}},
        {"out": {"type":"result","subtype":"success","is_error":false,"session_id":S,"result":"done"}},
        {"waitEof": true}
    ])
}

fn with_agent(project: &str, agent: &str, text: &str) -> ThreadCreateParams {
    let mut p = create(Some(project), Access::FullAccess, text);
    p.agent_id = agent.into();
    p
}

fn user_text(s: &StandIn, name: &str, n: usize) -> String {
    let users: Vec<Value> = s.stdin(name).into_iter().filter(|m| m["type"] == "user").collect();
    users[n]["message"]["content"][0]["text"].as_str().unwrap().to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_code_takes_it_in_its_system_prompt() {
    let tmp = TempDir::new("memory-claude");
    let s = StandIn::new(tmp.path(), &["claude"]);
    s.script("claude", json!({"version": "2.1.321 (Claude Code)", "runs": [claude_run("ok"), claude_run("ok\n\nRemember: Use the fixtures."), claude_run("ok")]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    let p = project(&c, &h, "proj").await;
    set(&c, &p.id, true).await;
    put(&c, &p.id, "Use pnpm, never npm.").await;
    let tid = c.create_thread(with_agent(&p.id, "claude", "hello")).await.unwrap();
    ev.until_idle(&tid).await;
    // Round 15, lane visuals: the system prompt is what Lumen draws, then the memory block.
    let want = lumen_engine::agents::with_visuals(Some(&block(&["Use pnpm, never npm."])));
    let argv = s.argv("claude", 0);
    let at = argv.iter().position(|a| a == "--append-system-prompt-file").expect("the flag");
    let file = std::path::PathBuf::from(&argv[at + 1]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), want);
    assert_private(&file);
    assert_eq!(user_text(&s, "claude", 0), "hello", "the message is the person's words alone");

    // The next message carries the change; the system prompt stays the session's own.
    put(&c, &p.id, "The release branch is `stable`.").await;
    c.send(&tid, "again").await.unwrap();
    ev.until_run_ends(&tid).await;
    let argv = s.argv("claude", 1);
    assert!(argv.windows(2).any(|w| w[0] == "--resume" && w[1] == S));
    let at = argv.iter().position(|a| a == "--append-system-prompt-file").unwrap();
    assert_eq!(std::fs::read_to_string(&argv[at + 1]).unwrap(), want);
    let change = "<project-notes-changed>\nThe owner changed this project's standing notes since you were given them. Follow them as they are now.\n\nAdded:\n- The release branch is `stable`.\n</project-notes-changed>";
    assert_eq!(user_text(&s, "claude", 1), format!("{change}\n\nagain"));
    let r = last_reply(&c, &tid).await;
    assert_eq!(r.text, "ok");
    assert_eq!(r.offers.unwrap()[0].text, "Use the fixtures.");

    // Memory off for the project: told once.
    set(&c, &p.id, false).await;
    c.send(&tid, "third").await.unwrap();
    ev.until_run_ends(&tid).await;
    assert_eq!(user_text(&s, "claude", 2), format!("{MEMORY_OFF_CHANGE}\n\nthird"));
}

fn codex_run() -> Value {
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
        note("item/agentMessage/delta", json!({"itemId": "m1", "delta": "ok"})),
        note("turn/completed", json!({"turn": {"id": "turn_1", "status": "completed"}})),
        {"waitEof": true}
    ])
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn codex_takes_it_as_developer_instructions() {
    let tmp = TempDir::new("memory-codex");
    let s = StandIn::new(tmp.path(), &["codex"]);
    s.script("codex", json!({"version": "codex-cli 0.166.0", "runs": [codex_run(), codex_run()]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("codex").await;
    let p = project(&c, &h, "proj").await;
    set(&c, &p.id, true).await;
    put(&c, &p.id, "Use pnpm, never npm.").await;
    let tid = c.create_thread(with_agent(&p.id, "codex", "hello")).await.unwrap();
    ev.until_idle(&tid).await;
    put(&c, &p.id, "日本語のメモ。").await;
    c.send(&tid, "again").await.unwrap();
    ev.until_run_ends(&tid).await;
    let sent = s.stdin("codex");
    let want = lumen_engine::agents::with_visuals(Some(&block(&["Use pnpm, never npm."])));
    let start = sent.iter().find(|m| m["method"] == "thread/start").unwrap();
    assert_eq!(start["params"]["developerInstructions"], want.as_str());
    let resume = sent.iter().find(|m| m["method"] == "thread/resume").unwrap();
    assert_eq!(resume["params"]["developerInstructions"], want.as_str(), "the same block on a resume");
    let turns: Vec<&Value> = sent.iter().filter(|m| m["method"] == "turn/start").collect();
    assert_eq!(turns[0]["params"]["input"][0]["text"], "hello");
    let text = turns[1]["params"]["input"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("<project-notes-changed>\n") && text.contains("Added:\n- 日本語のメモ。\n"), "{text}");
    assert!(text.ends_with("</project-notes-changed>\n\nagain"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_acp_agent_takes_it_ahead_of_the_first_message() {
    let tmp = TempDir::new("memory-acp");
    let s = StandIn::new(tmp.path(), &["myagent"]);
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let cmd = s.dir.join("myagent");
    std::fs::write(home.join("acp-agents.json"), json!([{"id": "test", "command": cmd.to_string_lossy()}]).to_string())
        .unwrap();
    let acp_run = |load: bool| {
        json!([
            {"expect": "\"method\":\"initialize\"", "reply": {"agentCapabilities": {"loadSession": load}, "authMethods": []}},
            {"expect": "\"method\":\"session/", "reply": {"sessionId": "acp_1"}},
            {"expect": "\"method\":\"session/prompt\"", "reply": {"stopReason": "end_turn"}},
            {"waitEof": true}
        ])
    };
    s.script("myagent", json!({"runs": [acp_run(true), acp_run(true), acp_run(false)]}));
    let h = Harness::with_agents(&s, tmp).await;
    let (c, _snap, mut ev) = h.client_for("acp:test").await;
    let p = project(&c, &h, "proj").await;
    set(&c, &p.id, true).await;
    put(&c, &p.id, "Use pnpm, never npm.").await;
    let tid = c.create_thread(with_agent(&p.id, "acp:test", "hello")).await.unwrap();
    ev.until_idle(&tid).await;
    let prompts = || -> Vec<String> {
        s.stdin("myagent")
            .into_iter()
            .filter(|m| m["method"] == "session/prompt")
            .map(|m| m["params"]["prompt"][0]["text"].as_str().unwrap().to_string())
            .collect()
    };
    let first = lumen_engine::agents::with_visuals(Some(&block(&["Use pnpm, never npm."])));
    assert_eq!(prompts()[0], format!("{first}\n\nhello"));
    // Loaded again: only the change.
    put(&c, &p.id, "Second.").await;
    c.send(&tid, "two").await.unwrap();
    ev.until_run_ends(&tid).await;
    let p1 = prompts()[1].clone();
    assert!(p1.starts_with("<project-notes-changed>\n") && p1.ends_with("\n\ntwo"), "{p1}");
    // An agent that cannot load the session starts afresh: the block as it is now.
    c.send(&tid, "three").await.unwrap();
    ev.until_run_ends(&tid).await;
    assert_eq!(
        prompts()[2],
        format!("{}\n\nthree", lumen_engine::agents::with_visuals(Some(&block(&["Use pnpm, never npm.", "Second."]))))
    );
}

/// The cost of a session's start with a full memory: the engine's own work to build the block from 200 notes.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_full_memory_costs_little_at_a_sessions_start() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let p = project(&c, &h, "proj").await;
    set(&c, &p.id, true).await;
    for i in 0..200 {
        put(&c, &p.id, &format!("{i:03} {}", "日本".repeat(990))).await;
    }
    let notes = get(&c, &p.id).await.notes;
    let t0 = std::time::Instant::now();
    for _ in 0..100 {
        let _ = memory_block(&notes);
    }
    let each = t0.elapsed() / 100;
    eprintln!("memory: building the block from 200 notes takes {each:?}");
    assert!(each < std::time::Duration::from_millis(20), "{each:?}");
    let t0 = std::time::Instant::now();
    run(&c, &mut ev, Some(&p.id), "given?").await;
    let full = t0.elapsed();
    let t0 = std::time::Instant::now();
    run(&c, &mut ev, None, "given?").await;
    eprintln!("memory: a Demo run with a full memory {full:?}, without {:?}", t0.elapsed());
}

/// Each note is a row of its own: added, changed, turned off, moved and deleted, all as they were after a restart.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn notes_order_and_changes_survive_a_restart() {
    let mut h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let p = project(&c, &h, "proj").await;
    set(&c, &p.id, true).await;
    let a = put(&c, &p.id, "one").await;
    let b = put(&c, &p.id, "two").await;
    let d = put(&c, &p.id, "three").await;
    c.call::<MemoryPut>(MemoryPutParams {
        project_id: p.id.clone(),
        id: Some(b.id.clone()),
        text: Some("two, changed".into()),
        on: Some(false),
        ..Default::default()
    })
    .await
    .unwrap();
    c.call::<MemoryOrder>(MemoryOrderParams {
        project_id: p.id.clone(),
        ids: vec![d.id.clone(), b.id.clone(), a.id.clone()],
    })
    .await
    .unwrap();
    c.call::<MemoryRemove>(MemoryRemoveParams { project_id: p.id.clone(), id: a.id.clone() }).await.unwrap();
    let e = put(&c, &p.id, "four, after the order").await;
    let before = get(&c, &p.id).await;
    let home = h.home();
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&home).await);
    let (c, _snap, _ev) = h.client().await;
    let after = get(&c, &p.id).await;
    assert_eq!(after, before);
    assert_eq!(
        after.notes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(),
        vec![d.id.as_str(), b.id.as_str(), e.id.as_str()]
    );
    assert_eq!((after.notes[1].text.as_str(), after.notes[1].on), ("two, changed", false));
    assert!(after.on);
}
