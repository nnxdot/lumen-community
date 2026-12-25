//! PROTOCOL-2.md, step 1, through `lumen-client`: paging, pin, export, search, saved prompts, files for `@` and
//! slash commands, against an engine with the fake agent.

mod common;

use common::*;
use lumen_client::Error;
use lumen_proto::*;

async fn send_and_wait(c: &lumen_client::Client, ev: &mut Events, tid: &str, text: &str) {
    c.send(tid, text).await.unwrap();
    ev.until_run_ends(tid).await;
}

fn ids(entries: &[Entry]) -> Vec<String> {
    entries.iter().filter_map(|e| e.id().map(str::to_string)).collect()
}

// Exercise the real socket with a short conversation containing a very large reply.
// The number of messages alone doesn't bound the amount of saved tool output.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn large_tool_history_stays_connected() {
    let h = Harness::new().await;
    let (c, _, mut events) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "first")).await.unwrap();
    events.until_run_ends(&tid).await;
    let original = c.open_thread(&tid).await.unwrap();
    let Entry::Agent(mut agent) = original.entries.last().unwrap().clone() else { panic!("missing reply") };
    h.engine().engine.flush().await;
    for count in [1200, 5000] {
        agent.steps = (0..count).map(|i| {
            let mut step = Step::new(format!("s-{i}"), StepKind::Run, 123);
            step.state = StepState::Ok;
            step.output = Some(vec![format!("{i}:{}", "🐾".repeat(1024))]);
            step
        }).collect();
        let json = serde_json::to_string(&Entry::Agent(agent.clone())).unwrap();
        eprintln!("testing {} bytes", json.len());
        {
            let db = rusqlite::Connection::open(h.home().join("lumen-next.db")).unwrap();
            assert_eq!(db.execute("UPDATE entries SET json=? WHERE thread_id=? AND id=?",
                rusqlite::params![json, tid, agent.id]).unwrap(), 1);
        }
        let compact = c.call_value("thread.open", serde_json::json!({"id":tid,"limit":16,"compact":true})).await.unwrap();
        let size = serde_json::to_vec(&compact).unwrap().len();
        eprintln!("compact open: {size} bytes");
        assert!(size < json.len() / 10);
        assert_eq!(compact["more"], true);
        let summary = &compact["entries"][0]["steps"][count - 1];
        assert!(summary.get("output").is_none());
        assert_eq!(summary["detailEntry"], agent.id);
        let key = ThreadStepParams { id: tid.clone(), entry_id: agent.id.clone(), step_id: format!("s-{}", count - 1) };
        assert_eq!(c.call::<ThreadStep>(key.clone()).await.unwrap(), agent.steps[count - 1]);
        let wrong = ThreadStepParams { entry_id: "missing".into(), ..key };
        assert!(matches!(c.call::<ThreadStep>(wrong).await, Err(Error::Api { code: ErrorCode::NotFound, .. })));
        let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: Some(16) }).await.unwrap();
        assert!(matches!(d.entries.last(), Some(Entry::Agent(a)) if *a == agent));
    }
    send_and_wait(&c, &mut events, &tid, "still here").await;
    let tail = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: Some(2) }).await.unwrap();
    assert!(tail.more);
    let before = tail.entries[0].id().unwrap().to_string();
    let small = c.call_value("thread.open", serde_json::json!({"id":tid,"limit":16,"compact":true})).await.unwrap();
    assert_eq!(small["more"], true);
    assert_eq!(small["entries"].as_array().unwrap().len(), 2);
    let page = c.call_value("thread.entries", serde_json::json!({"id":tid,"before":before,"limit":64,"compact":true})).await.unwrap();
    assert_eq!(page["entries"][0]["steps"][0]["detailEntry"], agent.id);
    let earlier = c.call_value("thread.entries",
        serde_json::json!({"id":tid,"before":agent.id,"limit":64,"compact":true})).await.unwrap();
    assert_eq!(earlier["entries"][0]["text"], "first");
    assert_eq!(earlier["more"], false);
    let older = c.call::<ThreadEntries>(ThreadEntriesParams { id: tid, before, limit: 64 }).await.unwrap();
    assert!(matches!(older.entries.last(), Some(Entry::Agent(a)) if *a == agent));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn entries_come_in_pages() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "one")).await.unwrap();
    ev.until_run_ends(&tid).await;
    for t in ["two", "three", "four"] {
        send_and_wait(&c, &mut ev, &tid, t).await;
    }
    let all = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
    assert_eq!(all.entries.len(), 8);
    assert!(!all.more);
    let all_ids = ids(&all.entries);

    // The newest three, oldest first, and more before them.
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: Some(3) }).await.unwrap();
    assert!(d.more);
    assert_eq!(ids(&d.entries), all_ids[5..].to_vec());
    // Then the pages before them, until there are no more.
    let p = c
        .call::<ThreadEntries>(ThreadEntriesParams { id: tid.clone(), before: all_ids[5].clone(), limit: 3 })
        .await
        .unwrap();
    assert_eq!(ids(&p.entries), all_ids[2..5].to_vec());
    assert!(p.more);
    let p = c
        .call::<ThreadEntries>(ThreadEntriesParams { id: tid.clone(), before: all_ids[2].clone(), limit: 3 })
        .await
        .unwrap();
    assert_eq!(ids(&p.entries), all_ids[..2].to_vec());
    assert!(!p.more);
    // The limits.
    let bad =
        c.call::<ThreadEntries>(ThreadEntriesParams { id: tid.clone(), before: all_ids[2].clone(), limit: 501 }).await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{bad:?}");
    let bad = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: Some(0) }).await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    let gone =
        c.call::<ThreadEntries>(ThreadEntriesParams { id: tid.clone(), before: "e-nope".into(), limit: 3 }).await;
    assert!(matches!(gone, Err(Error::Api { code: ErrorCode::NotFound, .. })));
    // A working reply is in its page as it is now.
    c.send(&tid, "slow").await.unwrap();
    ev.until(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid)).await;
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: Some(2) }).await.unwrap();
    match d.entries.last() {
        Some(Entry::Agent(a)) => assert_eq!(a.state, AgentEntryState::Working),
        other => panic!("{other:?}"),
    }
    c.stop(&tid).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pin_and_export() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "Fix the upload test")).await.unwrap();
    ev.until_run_ends(&tid).await;
    send_and_wait(&c, &mut ev, &tid, "command").await;
    c.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), pinned: Some(true), ..Default::default() })
        .await
        .unwrap();
    let evs = ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid)).await;
    assert!(shells(&evs, &tid).last().unwrap().pinned);
    let snap = c.call::<Sync>(Empty {}).await.unwrap();
    assert!(snap.threads.iter().find(|t| t.id == tid).unwrap().pinned);

    let x = c.call::<ThreadExport>(IdParams { id: tid.clone() }).await.unwrap();
    assert_eq!(x.filename, "Fix the upload test.md");
    assert!(x.markdown.starts_with("# Fix the upload test\n\n_Demo agent · "), "{}", x.markdown);
    assert!(x.markdown.contains("> Fix the upload test\n"));
    assert!(x.markdown.contains("> command\n"));
    assert!(x.markdown.contains("- `Ran npm test`"));
    assert!(x.markdown.contains("All 30 test files pass."));
    assert!(x.markdown.contains("_Worked "));
    let none = c.call::<ThreadExport>(IdParams { id: "t-nope".into() }).await;
    assert!(matches!(none, Err(Error::Api { code: ErrorCode::NotFound, .. })));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn search_finds_titles_and_what_was_said() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    for f in [feature::PAGING, feature::EXPORT, feature::SEARCH, feature::PROMPTS] {
        assert!(snap.engine.features.iter().any(|x| x == f), "{f}");
    }
    let a = c.create_thread(create(None, Access::FullAccess, "Upload timer race")).await.unwrap();
    ev.until_run_ends(&a).await;
    let b = c.create_thread(create(None, Access::FullAccess, "Something else entirely")).await.unwrap();
    ev.until_run_ends(&b).await;
    send_and_wait(&c, &mut ev, &b, "the zebra crossing uploads").await;

    let r = c.call::<SearchThreads>(SearchParams { query: "upload".into(), limit: 10 }).await.unwrap();
    // The title first, then what was said (the person's words and the echo), prefixes included.
    assert_eq!(r.hits[0].thread_id, a);
    assert!(r.hits[0].entry_id.is_none());
    assert!(r.hits.iter().any(|h| h.thread_id == b && h.entry_id.is_some() && h.snippet.contains("zebra")));
    let r = c.call::<SearchThreads>(SearchParams { query: "zebra crossing".into(), limit: 10 }).await.unwrap();
    assert!(!r.hits.is_empty() && r.hits.iter().all(|h| h.thread_id == b && h.title == "Something else entirely"));
    // Words that would be query syntax are only words.
    let r = c.call::<SearchThreads>(SearchParams { query: "\"zebra\" OR NEAR(".into(), limit: 10 }).await.unwrap();
    assert!(r.hits.is_empty(), "{r:?}");
    let r = c.call::<SearchThreads>(SearchParams { query: "   ".into(), limit: 10 }).await.unwrap();
    assert!(r.hits.is_empty());
    let bad = c.call::<SearchThreads>(SearchParams { query: "x".into(), limit: 51 }).await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    // A deleted thread is found no more.
    c.call::<ThreadDelete>(IdParams { id: b.clone() }).await.unwrap();
    let r = c.call::<SearchThreads>(SearchParams { query: "zebra".into(), limit: 10 }).await.unwrap();
    assert!(r.hits.is_empty(), "{r:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn saved_prompts() {
    let legacy: SavedPrompt = serde_json::from_str(r#"{"id":"old","name":"Review","text":"Check","order":1}"#).unwrap();
    assert!(!legacy.favorite);
    let mut h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    assert!(c.call::<PromptsList>(Empty {}).await.unwrap().prompts.is_empty());
    let p1 = c
        .call::<PromptsPut>(PromptsPutParams {
            id: None,
            name: "Review".into(),
            text: "Review it.".into(),
            order: None,
            favorite: None,
        })
        .await
        .unwrap()
        .prompt;
    let evs = ev.until(|e| matches!(e, Event::Prompts(_))).await;
    let Some(Event::Prompts(pe)) = evs.last() else { unreachable!() };
    assert_eq!(pe.prompts, vec![p1.clone()]);
    let p2 = c
        .call::<PromptsPut>(PromptsPutParams {
            id: None,
            name: "Tests".into(),
            text: "Run the tests.".into(),
            order: None,
            favorite: None,
        })
        .await
        .unwrap()
        .prompt;
    assert_eq!(p2.order, p1.order + 1);
    assert!(!p1.favorite && !p2.favorite);
    c.call::<PromptsPut>(PromptsPutParams {
        id: Some(p2.id.clone()),
        name: p2.name.clone(),
        text: p2.text.clone(),
        order: None,
        favorite: Some(true),
    })
    .await
    .unwrap();
    let starred = c.call::<PromptsList>(Empty {}).await.unwrap().prompts;
    assert_eq!(starred[0].id, p2.id);
    assert_eq!(starred[0].order, p2.order);
    // Editing and moving from a client that omits the field must preserve the star.
    c.call::<PromptsPut>(PromptsPutParams {
        id: Some(p2.id.clone()),
        name: "Tests".into(),
        text: "Run them all.".into(),
        order: Some(-1),
        favorite: None,
    })
    .await
    .unwrap();
    let list = c.call::<PromptsList>(Empty {}).await.unwrap().prompts;
    assert_eq!(list.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Tests", "Review"]);
    assert_eq!(list[0].text, "Run them all.");
    let bad = c
        .call::<PromptsPut>(PromptsPutParams {
            id: None,
            name: " ".into(),
            text: "x".into(),
            order: None,
            favorite: None,
        })
        .await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    let none = c
        .call::<PromptsPut>(PromptsPutParams {
            id: Some("sp-x".into()),
            name: "a".into(),
            text: "b".into(),
            order: None,
            favorite: None,
        })
        .await;
    assert!(matches!(none, Err(Error::Api { code: ErrorCode::NotFound, .. })));
    c.call::<PromptsRemove>(IdParams { id: p1.id.clone() }).await.unwrap();
    // Kept across a restart.
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, _snap, _ev) = h.client().await;
    let list = c.call::<PromptsList>(Empty {}).await.unwrap().prompts;
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, p2.id);
    assert!(list[0].favorite);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn files_for_mentions() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let repo = h.repo("proj");
    std::fs::create_dir_all(repo.join("src")).unwrap();
    std::fs::write(repo.join("src/upload.ts"), "x").unwrap();
    std::fs::write(repo.join("src/upload.test.ts"), "x").unwrap();
    std::fs::write(repo.join(".gitignore"), "secret.txt\n").unwrap();
    std::fs::write(repo.join("secret.txt"), "x").unwrap();
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    let r = c
        .call::<FilesSearch>(FilesSearchParams {
            thread_id: None,
            project_id: Some(p.id.clone()),
            query: "upload".into(),
            limit: 10,
        })
        .await
        .unwrap();
    assert_eq!(r.paths, vec!["src/upload.ts", "src/upload.test.ts"]);
    let r = c
        .call::<FilesSearch>(FilesSearchParams {
            thread_id: None,
            project_id: Some(p.id.clone()),
            query: "".into(),
            limit: 50,
        })
        .await
        .unwrap();
    assert!(r.paths.contains(&"README.md".to_string()) && r.paths.contains(&".gitignore".to_string()));
    assert!(!r.paths.iter().any(|p| p.contains("secret")), "{:?}", r.paths);
    // By a thread, its folder's.
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "hi")).await.unwrap();
    ev.until_run_ends(&tid).await;
    let r = c
        .call::<FilesSearch>(FilesSearchParams {
            thread_id: Some(tid),
            project_id: None,
            query: "readme".into(),
            limit: 1,
        })
        .await
        .unwrap();
    assert_eq!(r.paths, vec!["README.md"]);
    // Outside git: no hidden files, no build folders.
    let plain = h.tmp.path().join("plain");
    std::fs::create_dir_all(plain.join("node_modules/x")).unwrap();
    std::fs::create_dir_all(plain.join(".hidden")).unwrap();
    std::fs::create_dir_all(plain.join("docs")).unwrap();
    std::fs::write(plain.join("node_modules/x/notes.md"), "x").unwrap();
    std::fs::write(plain.join(".hidden/notes.md"), "x").unwrap();
    std::fs::write(plain.join("docs/notes.md"), "x").unwrap();
    std::fs::write(plain.join(".env"), "x").unwrap();
    let q = c
        .call::<ProjectAdd>(ProjectAddParams { path: plain.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    let r = c
        .call::<FilesSearch>(FilesSearchParams { thread_id: None, project_id: Some(q.id), query: "".into(), limit: 50 })
        .await
        .unwrap();
    assert_eq!(r.paths, vec!["docs/notes.md"]);
    let bad = c
        .call::<FilesSearch>(FilesSearchParams { thread_id: None, project_id: None, query: "".into(), limit: 5 })
        .await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slash_commands_in_a_thread() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::FullAccess, "hi")).await.unwrap();
    ev.until_run_ends(&tid).await;
    let d = c.open_thread(&tid).await.unwrap();
    let names: Vec<&str> = d.commands.iter().map(|c| c.name.as_str()).collect();
    for n in ["fork", "undo", "export", "worktree", "merge", "commit", "pr"] {
        assert!(names.contains(&n), "{n}: {names:?}");
    }
    assert!(d.commands.iter().all(|c| c.source == CommandSource::Lumen && c.description.is_none()));
}
