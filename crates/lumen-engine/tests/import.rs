//! IMPORT.md (r14-import): threads from old Lumen, T3 Code, Claude Code, Codex, OpenCode and Pi, read from made-up
//! histories in `tests/import/` laid out as each app lays out its own under a home folder (copied into a test's
//! folder, `@HOME@` put as that folder), and the databases built from `t3code.sql`, `opencode.sql` and `codex-*.sql` and left
//! open with their write-ahead log unmerged, as a running app leaves them. Nothing outside the test's folder is read:
//! the engine's import home is that folder. The only agent is the stand-in.

mod common;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use common::*;
use lumen_proto::*;
use serde_json::json;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests").join("import")
}

fn copy_in(from: &Path, to: &Path, home: &str) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let t = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_in(&e.path(), &t, home);
        } else {
            let bytes = std::fs::read(e.path()).unwrap();
            let text = String::from_utf8_lossy(&bytes).replace("@HOME@", home);
            std::fs::write(t, text).unwrap();
        }
    }
}

/// A home folder with every app's history, its project folders (not `old/tool`, which is gone), and the two
/// databases still open (returned: dropping them closes them).
fn person(tmp: &Path) -> (PathBuf, Vec<rusqlite::Connection>) {
    let home = tmp.join("person");
    let h = home.to_string_lossy().replace('\\', "/");
    copy_in(&fixtures().join("home"), &home, &h);
    for d in ["code/shop", "code/site", ".t3/worktrees/shop/fix"] {
        std::fs::create_dir_all(home.join(d)).unwrap();
    }
    let mut open = vec![];
    for (sql, file) in [
        ("t3code.sql", ".t3/userdata/statev2.sqlite"),
        ("opencode.sql", ".local/share/opencode/opencode.db"),
        ("codex-state.sql", ".codex/state_5.sqlite"),
        ("codex-history.sql", ".codex/thread_history_1.sqlite"),
    ] {
        let path = home.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;").unwrap();
        let text = std::fs::read_to_string(fixtures().join(sql)).unwrap().replace("@HOME@", &h);
        db.execute_batch(&text).unwrap();
        open.push(db);
    }
    (home, open)
}

/// Every file under a folder with its bytes' digest: what an import must leave as it was.
fn digests(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let e = e.unwrap();
            if e.file_type().unwrap().is_dir() {
                stack.push(e.path());
            } else {
                let bytes = std::fs::read(e.path()).unwrap();
                out.insert(e.path(), ring_digest(&bytes));
            }
        }
    }
    out
}

fn ring_digest(b: &[u8]) -> Vec<u8> {
    // A cheap digest is enough to tell a change: length and a rolling sum.
    let mut h: u64 = 1469598103934665603;
    for x in b {
        h = (h ^ *x as u64).wrapping_mul(1099511628211);
    }
    let mut v = h.to_le_bytes().to_vec();
    v.extend((b.len() as u64).to_le_bytes());
    v
}

async fn engine(tmp: TempDir, home: &Path, standin: Option<&StandIn>) -> Harness {
    let mut cfg = config(&tmp.path().join("home"), standin.map(|s| s.dir.clone().into_os_string()));
    cfg.import_home = Some(home.to_path_buf());
    let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
    Harness { tmp, running: Some(running) }
}

async fn import(c: &lumen_client::Client, ev: &mut Events, app: ImportApp) -> ImportJob {
    let job = c.call::<ImportStart>(ImportAppParams { app }).await.unwrap().job;
    let evs = ev
        .until(|e| matches!(e, Event::Import(i) if i.job.id == job.id && matches!(i.job.state, ImportState::Done | ImportState::Stopped | ImportState::Failed)))
        .await;
    match evs.last() {
        Some(Event::Import(i)) => i.job.clone(),
        _ => unreachable!(),
    }
}

/// The job as its events tell it, once `done` says so; 60 s at most.
async fn wait_job(ev: &mut Events, id: &str, done: impl Fn(&ImportJob) -> bool) -> ImportJob {
    let mut last = None;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        let got = tokio::time::timeout_at(deadline, ev.0.recv())
            .await
            .unwrap_or_else(|_| panic!("timed out; last {last:?}"))
            .expect("events");
        match got {
            lumen_client::ClientEvent::Event { event: Event::Import(i), .. } if i.job.id == id => {
                if done(&i.job) || i.job.ended_at.is_some() {
                    return i.job;
                }
                last = Some(i.job);
            }
            lumen_client::ClientEvent::Event { .. } => {}
            other => panic!("the connection: {other:?}"),
        }
    }
}

async fn threads(c: &lumen_client::Client) -> (Vec<ThreadShell>, Vec<Project>) {
    let s = c.call::<Sync>(Empty {}).await.unwrap();
    (s.threads, s.projects)
}

async fn entries(c: &lumen_client::Client, id: &str) -> Vec<Entry> {
    c.call::<ThreadOpen>(ThreadOpenParams { id: id.into(), limit: Some(500) }).await.unwrap().entries
}

fn agent(e: &Entry) -> &AgentEntry {
    match e {
        Entry::Agent(a) => a,
        other => panic!("not a reply: {other:?}"),
    }
}

fn user(e: &Entry) -> &str {
    match e {
        Entry::User(u) => &u.text,
        other => panic!("not hers: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_source_is_found_and_none_is_changed() {
    let tmp = TempDir::new("import-find");
    let (home, _open) = person(tmp.path());
    let before = digests(&home);
    let h = engine(tmp, &home, None).await;
    let (c, snap, _ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_IMPORT));
    let r = c.call::<ImportSources>(Empty {}).await.unwrap();
    let by: BTreeMap<&str, &ImportSource> = r.sources.iter().map(|s| (s.app.as_str(), s)).collect();
    assert_eq!(by.keys().copied().collect::<Vec<_>>(), ["claude", "codex", "lumen", "opencode", "pi", "t3code"]);
    // The damaged Claude Code file counts as one of its threads; a sub-agent's transcript does not.
    assert_eq!(by["claude"].threads, 4);
    assert_eq!(by["codex"].threads, 3, "two rollouts, and a thread its database alone holds");
    assert_eq!(by["lumen"].threads, 3);
    assert_eq!(by["t3code"].threads, 3, "the deleted one is not counted");
    assert_eq!(by["opencode"].threads, 1, "a sub-agent's session is not a thread");
    assert_eq!(by["pi"].threads, 1);
    assert!(r.sources.iter().all(|s| s.imported == 0 && s.problem.is_none()));
    assert!(r.sources.iter().all(|s| s.last_at.is_none()), "round 23 settings: none brought in yet");
    let peek = &by["claude"].peek;
    assert_eq!(peek.len(), 3, "the newest that read: {peek:?}");
    assert!(peek.iter().any(|p| p.title == "Tax in the cart" && p.messages == 2));
    assert!(by["pi"].peek.iter().any(|p| p.title == "Line count"));
    // The plan for each, then every import: nothing in the person's folders changed (the open databases neither).
    let plan = c.call::<ImportPlanGet>(ImportAppParams { app: ImportApp::Claude }).await.unwrap();
    assert_eq!(plan.threads, 4);
    let shop = plan.places.iter().find(|p| p.folder.replace('\\', "/").ends_with("/code/shop")).expect("shop");
    assert_eq!((shop.threads, shop.name.as_str(), shop.project_id.is_none(), shop.gone), (1, "shop", true, false));
    assert!(plan.places.iter().any(|p| p.folder.replace('\\', "/").ends_with("/old/tool") && p.gone));
    assert_eq!(plan.no_project, 2, "the home folder is no project, and the damaged file has no folder");
    let (t, p) = threads(&c).await;
    assert!(t.is_empty() && p.is_empty(), "a plan writes nothing");
    let (c2, _s, mut ev) = h.client().await;
    for app in ImportApp::ALL {
        let job = import(&c2, &mut ev, app).await;
        assert_eq!(job.state, ImportState::Done, "{app:?}: {job:?}");
    }
    // Round 23 settings (polish 21): each source says when it was last brought in, and an import that brings nothing
    // new leaves that time where it was.
    // (The keys are written beside the threads: asked until they are, two seconds at most.)
    let mut after = c2.call::<ImportSources>(Empty {}).await.unwrap();
    for _ in 0..40 {
        if after.sources.iter().all(|s| s.last_at.is_some()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        after = c2.call::<ImportSources>(Empty {}).await.unwrap();
    }
    let last: BTreeMap<&str, Option<Time>> = after.sources.iter().map(|s| (s.app.as_str(), s.last_at)).collect();
    assert!(last.values().all(|t| t.is_some()), "{last:?}");
    tokio::time::sleep(Duration::from_millis(20)).await;
    let again = import(&c2, &mut ev, ImportApp::Claude).await;
    assert_eq!(again.state, ImportState::Done);
    let later = c2.call::<ImportSources>(Empty {}).await.unwrap();
    let claude = later.sources.iter().find(|s| s.app == ImportApp::Claude).unwrap();
    assert_eq!(claude.last_at, last["claude"], "nothing new came in");
    drop(c);
    assert_eq!(before, digests(&home), "an import changed the source");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn claude_code_threads_come_in_whole_and_once() {
    let tmp = TempDir::new("import-claude");
    let (home, _open) = person(tmp.path());
    let h = engine(tmp, &home, None).await;
    let (c, _snap, mut ev) = h.client().await;
    let job = import(&c, &mut ev, ImportApp::Claude).await;
    assert_eq!((job.total, job.done, job.added, job.updated, job.projects), (4, 4, 3, 0, 1), "{job:?}");
    assert_eq!(job.skipped, vec![ImportSkip { why: ImportSkipWhy::Unreadable, count: 1 }]);
    let (ts, ps) = threads(&c).await;
    assert_eq!(ts.len(), 3);
    assert_eq!(ps.len(), 1);
    assert_eq!(ps[0].name, "shop");
    let tax = ts.iter().find(|t| t.title == "Tax in the cart").expect("its own title");
    assert_eq!(tax.project_id.as_deref(), Some(ps[0].id.as_str()));
    assert!(tax.done && !tax.unread && tax.run == RunState::Idle && tax.attention.kind == AttentionKind::None);
    let imp = tax.imported.as_ref().unwrap();
    assert_eq!((imp.app, imp.resumable, imp.folder.as_deref()), (ImportApp::Claude, true, None));
    assert_eq!(tax.created_at, 1_795_168_800_000);
    assert_eq!(tax.updated_at, 1_795_168_813_500);
    let e = entries(&c, &tax.id).await;
    assert!(matches!(&e[0], Entry::Notice(n) if n.notice == Notice::Imported && n.detail.as_deref() == Some("claude")));
    assert_eq!(user(&e[1]), "Make the cart total include tax");
    let a = agent(&e[2]);
    assert_eq!(e.len(), 3, "{e:?}");
    assert_eq!(a.text, "I will look at the cart first.\n\nThe total now includes tax.");
    assert_eq!(a.model.as_deref(), Some("claude-opus-5-5"));
    assert_eq!(a.state, AgentEntryState::Done);
    assert_eq!(a.steps.len(), 2);
    assert_eq!(
        (a.steps[0].kind, a.steps[0].command.as_deref(), a.steps[0].state),
        (StepKind::Run, Some("npm test -- cart"), StepState::Ok)
    );
    assert_eq!(a.steps[0].output.as_ref().unwrap(), &vec!["PASS cart.test.js".to_string(), "3 tests passed".into()]);
    assert_eq!(a.steps[0].ms, Some(6000));
    assert_eq!((a.steps[1].kind, a.steps[1].path.as_deref()), (StepKind::Edit, Some("src/cart.js")));
    assert!(!a.text.contains("sub-agent"), "a sidechain's words stay out");
    // In the home folder: no project, and its session cannot be carried on from Lumen's own folder for it.
    let disk = ts.iter().find(|t| t.title.starts_with("What is my disk")).unwrap();
    assert!(disk.project_id.is_none());
    assert!(!disk.imported.as_ref().unwrap().resumable);
    // A folder that is gone: no project, the folder kept; a slash command as she typed it; the reply's failure.
    let gone = ts.iter().find(|t| t.title == "/review main").expect("the command");
    assert!(gone.project_id.is_none());
    assert!(gone.imported.as_ref().unwrap().folder.as_deref().unwrap().replace('\\', "/").ends_with("/old/tool"));
    let g = entries(&c, &gone.id).await;
    assert_eq!(agent(&g[2]).state, AgentEntryState::Failed);
    // Again: nothing new, nothing made twice.
    let again = import(&c, &mut ev, ImportApp::Claude).await;
    assert_eq!((again.added, again.updated), (0, 0), "{again:?}");
    assert_eq!(threads(&c).await.0.len(), 3);
    // She carried it on in Claude Code: only what is new comes in, after what was there.
    let file = home.join(".claude/projects/-HOME-code-shop/11111111-1111-4111-8111-111111111111.jsonl");
    let mut text = std::fs::read_to_string(&file).unwrap();
    for l in [
        json!({"type":"user","uuid":"c-u9","sessionId":"x","timestamp":"2026-11-28T10:00:00Z","message":{"role":"user","content":"And round it"}}),
        json!({"type":"assistant","uuid":"c-a9","sessionId":"x","timestamp":"2026-11-28T10:00:03Z","message":{"role":"assistant","content":[{"type":"text","text":"Rounded to cents."}]}}),
    ] {
        text.push_str(&format!("{l}\n"));
    }
    std::fs::write(&file, text).unwrap();
    let more = import(&c, &mut ev, ImportApp::Claude).await;
    assert_eq!((more.added, more.updated), (0, 1), "{more:?}");
    let (ts, _) = threads(&c).await;
    assert_eq!(ts.len(), 3);
    let e2 = entries(&c, &tax.id).await;
    assert_eq!(e2.len(), 5);
    assert_eq!(e2[..3], e[..]);
    assert_eq!(user(&e2[3]), "And round it");
    assert_eq!(agent(&e2[4]).text, "Rounded to cents.");
    assert_eq!(ts.iter().find(|t| t.id == tax.id).unwrap().updated_at, 1_795_860_003_000);
    // Deleted here: an import never brings it back.
    c.call::<ThreadDelete>(IdParams { id: tax.id.clone() }).await.unwrap();
    std::fs::write(&file, std::fs::read_to_string(&file).unwrap() + "\n").unwrap();
    let after = import(&c, &mut ev, ImportApp::Claude).await;
    assert_eq!(after.added, 0);
    assert_eq!(after.skipped.iter().find(|s| s.why == ImportSkipWhy::Deleted).map(|s| s.count), Some(1));
    assert_eq!(threads(&c).await.0.len(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_other_source_reads_as_its_app_wrote_it() {
    let tmp = TempDir::new("import-each");
    let (home, _open) = person(tmp.path());
    let h = engine(tmp, &home, None).await;
    let (c, _snap, mut ev) = h.client().await;
    let find = |ts: &[ThreadShell], title: &str| {
        ts.iter().find(|t| t.title == title).cloned().unwrap_or_else(|| panic!("{title}: {ts:?}"))
    };

    // Codex: an older rollout read from its response items, a newer one from its app-server items alone.
    let job = import(&c, &mut ev, ImportApp::Codex).await;
    assert_eq!((job.added, job.projects), (3, 2), "{job:?}");
    let (ts, _) = threads(&c).await;
    let files = find(&ts, "Files in the shop");
    assert_eq!((files.agent_id.as_str(), files.model.as_deref()), ("codex", Some("gpt-6-codex")));
    assert!(files.imported.as_ref().unwrap().resumable);
    let e = entries(&c, &files.id).await;
    assert_eq!(e.len(), 3, "the environment is not hers: {e:?}");
    assert_eq!(user(&e[1]), "List the files");
    let a = agent(&e[2]);
    assert_eq!(a.steps[0].command.as_deref(), Some("ls"));
    assert_eq!(a.steps[0].output.as_ref().unwrap(), &vec!["README.md".to_string(), "src".into()]);
    assert_eq!((a.steps[1].kind, a.steps[1].path.as_deref()), (StepKind::Edit, Some("src/a.js")));
    assert_eq!(a.text, "Two entries: README.md and src.");
    let site = find(&ts, "Build the site");
    let e = entries(&c, &site.id).await;
    assert_eq!(e.len(), 3, "{e:?}");
    let a = agent(&e[2]);
    assert_eq!((a.steps[0].state, a.steps[0].exit_code, a.steps[0].ms), (StepState::Failed, Some(1), Some(3000)));
    assert_eq!((a.steps[1].add, a.steps[1].del), (Some(2), Some(1)));
    assert_eq!(a.state, AgentEntryState::Stopped);
    // From its database alone (its rollout file gone), from a copy while Codex has it open.
    let fast = find(&ts, "Speed up the site build");
    assert!(fast.imported.as_ref().unwrap().resumable);
    assert_eq!((fast.created_at, fast.updated_at), (1_796_000_000_000, 1_796_000_090_000));
    let e = entries(&c, &fast.id).await;
    assert_eq!(user(&e[1]), "Make the build faster");
    let a = agent(&e[2]);
    assert_eq!(a.text, "The build now caches its deps.");
    assert_eq!(
        (a.steps[0].command.as_deref(), a.steps[0].ms, a.steps[0].output.as_ref().map(|o| o.len())),
        (Some("npm run build"), Some(58_000), Some(1))
    );
    assert_eq!((a.steps[1].kind, a.steps[1].path.as_deref()), (StepKind::Edit, Some("vite.config.js")));

    // Old Lumen: its project's folder, its Chats as no project, a side chat left out, a cut-off file read from its
    // safe copy, Swift's times.
    let job = import(&c, &mut ev, ImportApp::Lumen).await;
    assert_eq!((job.added, job.projects), (2, 0), "{job:?}");
    assert_eq!(job.skipped, vec![ImportSkip { why: ImportSkipWhy::Side, count: 1 }]);
    let (ts, ps) = threads(&c).await;
    let ship = find(&ts, "Shipping rates");
    let shop = ps.iter().find(|p| p.name == "shop").unwrap();
    assert_eq!(ship.project_id.as_deref(), Some(shop.id.as_str()));
    assert_eq!(ship.created_at, 1_763_307_200_000);
    assert!(ship.imported.as_ref().unwrap().resumable, "a Claude Code session in its own folder");
    let e = entries(&c, &ship.id).await;
    let a = agent(&e[2]);
    assert_eq!(a.text, "Adding it.\n\nOne test fails; I left it for you.");
    assert_eq!(
        (a.steps[0].kind, a.steps[0].path.as_deref(), a.steps[0].state),
        (StepKind::Read, Some("src/ship.js"), StepState::Ok)
    );
    assert_eq!((a.steps[1].kind, a.steps[1].state), (StepKind::Run, StepState::Failed));
    let recipes = find(&ts, "Recipe ideas");
    assert!(recipes.project_id.is_none());
    assert!(recipes.imported.as_ref().unwrap().resumable, "Codex carries on from anywhere");
    assert_eq!(agent(&entries(&c, &recipes.id).await[2]).text, "Dal, soup and a salad.");

    // T3 Code: from a copy of its open database (its last rows only in the log), each kind of item, the latest
    // session, a worktree's folder kept, a thread with messages only.
    let job = import(&c, &mut ev, ImportApp::T3code).await;
    assert_eq!(job.added, 3, "{job:?}");
    let (ts, _) = threads(&c).await;
    let coupons = find(&ts, "Coupon codes");
    assert_eq!(coupons.project_id.as_deref(), Some(shop.id.as_str()));
    assert!(coupons.imported.as_ref().unwrap().resumable);
    let e = entries(&c, &coupons.id).await;
    assert_eq!(e.len(), 3, "{e:?}");
    let a = agent(&e[2]);
    assert_eq!(a.text, "Adding a coupon field.\n\nDone: coupons work.");
    let kinds: Vec<StepKind> = a.steps.iter().map(|s| s.kind).collect();
    assert_eq!(kinds, [StepKind::Run, StepKind::Edit, StepKind::Fetch], "the child item is not a step of its own");
    assert_eq!(a.steps[0].ms, Some(5000));
    assert_eq!(a.steps[2].state, StepState::Failed);
    let wt = find(&ts, "Worktree fix");
    assert!(wt.imported.as_ref().unwrap().folder.as_deref().unwrap().ends_with(".t3/worktrees/shop/fix"));
    assert_eq!(agent(&entries(&c, &wt.id).await[2]).state, AgentEntryState::Failed);
    let old = find(&ts, "Old messages only");
    assert_eq!(agent(&entries(&c, &old.id).await[2]).text, "Hello back.");

    // OpenCode: its newer tables, a sub-agent's session left out, its tools' names read as steps.
    let job = import(&c, &mut ev, ImportApp::Opencode).await;
    assert_eq!(job.added, 1, "{job:?}");
    let (ts, ps) = threads(&c).await;
    let dark = find(&ts, "Dark mode for the site");
    let site_p = ps.iter().find(|p| p.name == "site").unwrap();
    assert_eq!(dark.project_id.as_deref(), Some(site_p.id.as_str()));
    assert_eq!(dark.model.as_deref(), Some("claude-opus-5-5"));
    let a = agent(&entries(&c, &dark.id).await[2]).clone();
    assert_eq!(a.text, "Reading the styles.\n\nDark mode is in.");
    assert_eq!((a.steps[0].kind, a.steps[0].path.as_deref()), (StepKind::Read, Some("style.css")));
    assert_eq!(
        (a.steps[1].kind, a.steps[1].state, a.steps[1].command.as_deref()),
        (StepKind::Run, StepState::Failed, Some("npm run lint"))
    );

    // Pi: the branch that ends with the last entry; the abandoned answer is not shown.
    let job = import(&c, &mut ev, ImportApp::Pi).await;
    assert_eq!(job.added, 1, "{job:?}");
    let (ts, _) = threads(&c).await;
    let pi = find(&ts, "Line count");
    let e = entries(&c, &pi.id).await;
    let a = agent(&e[2]);
    assert_eq!(a.text, "120 lines.");
    assert_eq!(a.steps[0].command.as_deref(), Some("wc -l src/*"));
    assert!(pi.imported.as_ref().unwrap().resumable);
    // Searchable like her own.
    let found = c.call::<SearchThreads>(SearchParams { query: "lentils".into(), limit: 20 }).await.unwrap();
    assert!(found.hits.iter().any(|h| h.thread_id == recipes.id), "{found:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn continue_carries_on_the_session_or_briefs_a_new_one() {
    let tmp = TempDir::new("import-continue");
    let (home, _open) = person(tmp.path());
    let standin = StandIn::new(tmp.path(), &["claude"]);
    let reply = |sid: &str| {
        json!([
            {"out": {"type":"system","subtype":"init","session_id":sid,"model":"claude-opus-5-5","tools":[]}},
            {"expect": "\"subtype\":\"initialize\""},
            {"expect": "\"type\":\"user\""},
            {"out": {"type":"assistant","session_id":sid,"parent_tool_use_id":null,"message":{"role":"assistant","model":"claude-opus-5-5","content":[{"type":"text","text":"Carried on."}]}}},
            {"out": {"type":"result","subtype":"success","is_error":false,"session_id":sid,"result":"Carried on.","total_cost_usd":0.01}},
            {"waitEof": true}
        ])
    };
    standin.script("claude", json!({"version": "2.1.40 (Claude Code)", "runs": [reply("11111111-1111-4111-8111-111111111111"), reply("new-one")]}));
    let h = engine(tmp, &home, Some(&standin)).await;
    let (c, _snap, mut ev) = h.client_for("claude").await;
    import(&c, &mut ev, ImportApp::Claude).await;
    let (ts, _) = threads(&c).await;
    let tax = ts.iter().find(|t| t.title == "Tax in the cart").unwrap().clone();
    let disk = ts.iter().find(|t| t.title.starts_with("What is my disk")).unwrap().clone();
    c.call::<ThreadSend>(ThreadSendParams::new(tax.id.clone(), "One more thing")).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tax.id && s.thread.run == RunState::Idle && s.thread.attention.kind != AttentionKind::None)).await;
    let argv = standin.argv("claude", 0);
    assert!(argv.windows(2).any(|w| w[0] == "--resume" && w[1] == "11111111-1111-4111-8111-111111111111"), "{argv:?}");
    c.call::<ThreadSend>(ThreadSendParams::new(disk.id.clone(), "And now?")).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == disk.id && s.thread.run == RunState::Idle && s.thread.attention.kind != AttentionKind::None)).await;
    let argv = standin.argv("claude", 1);
    assert!(!argv.iter().any(|a| a == "--resume"), "{argv:?}");
    let told: Vec<String> = standin
        .stdin("claude")
        .iter()
        .filter(|m| m["type"] == "user")
        .filter_map(|m| m["message"]["content"][0]["text"].as_str().map(str::to_string))
        .collect();
    let last = told.last().unwrap();
    assert!(
        last.contains("This conversation began before this session")
            && last.contains("What is my disk usage?")
            && last.contains("And now?"),
        "{last}"
    );
    // Carried on in Lumen: a later import leaves it as it is.
    let file = home.join(".claude/projects/-HOME-code-shop/11111111-1111-4111-8111-111111111111.jsonl");
    std::fs::write(&file, std::fs::read_to_string(&file).unwrap() + "\n").unwrap();
    let job = import(&c, &mut ev, ImportApp::Claude).await;
    assert_eq!(job.skipped.iter().find(|s| s.why == ImportSkipWhy::CarriedOn).map(|s| s.count), Some(1), "{job:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ten_thousand_threads_and_a_very_large_one_without_holding_the_engine() {
    let tmp = TempDir::new("import-big");
    let home = tmp.path().join("person");
    let dir = home.join(".claude/projects/-big");
    std::fs::create_dir_all(&dir).unwrap();
    for i in 0..10_000u32 {
        let id = format!("{i:08x}-0000-4000-8000-000000000000");
        let rows = [
            json!({"type":"user","uuid":format!("u{i}"),"sessionId":id,"timestamp":"2026-11-20T10:00:00Z","message":{"role":"user","content":format!("Question {i}")}}),
            json!({"type":"assistant","uuid":format!("a{i}"),"sessionId":id,"timestamp":"2026-11-20T10:00:01Z","message":{"role":"assistant","content":[{"type":"text","text":format!("Answer {i}")}]}}),
        ];
        std::fs::write(dir.join(format!("{id}.jsonl")), rows.iter().map(|r| format!("{r}\n")).collect::<String>())
            .unwrap();
    }
    // One session of 20,000 lines (10,000 turns), about 4 MB.
    let mut big = String::new();
    for n in 0..10_000u32 {
        big.push_str(&format!("{}\n", json!({"type":"user","uuid":format!("bu{n}"),"timestamp":"2026-11-21T10:00:00Z","message":{"role":"user","content":format!("Turn {n} {}", "x".repeat(80))}})));
        big.push_str(&format!("{}\n", json!({"type":"assistant","uuid":format!("ba{n}"),"timestamp":"2026-11-21T10:00:01Z","message":{"role":"assistant","content":[{"type":"text","text":format!("Reply {n} {}", "y".repeat(80))}]}})));
    }
    std::fs::write(dir.join("ffffffff-ffff-4fff-8fff-ffffffffffff.jsonl"), big).unwrap();
    let h = engine(tmp, &home, None).await;
    let (c, _snap, mut ev) = h.client().await;
    let started = Instant::now();
    let job = c.call::<ImportStart>(ImportAppParams { app: ImportApp::Claude }).await.unwrap().job;
    let first = wait_job(&mut ev, &job.id, |j| j.done >= 1000).await;
    assert!(first.added >= 1000, "{first:?}");
    // While it runs, the engine answers at once, and a second import is refused.
    let mut slowest = Duration::ZERO;
    for _ in 0..5 {
        let t = Instant::now();
        c.call::<Sync>(Empty {}).await.unwrap();
        slowest = slowest.max(t.elapsed());
    }
    assert!(c.call::<ImportStart>(ImportAppParams { app: ImportApp::Claude }).await.is_err(), "one import at a time");
    wait_job(&mut ev, &job.id, |j| j.done >= 2000).await;
    c.call::<ImportStop>(IdParams { id: job.id.clone() }).await.unwrap();
    let last = wait_job(&mut ev, &job.id, |j| j.ended_at.is_some()).await;
    assert_eq!(last.state, ImportState::Stopped, "{last:?}");
    assert!(slowest < Duration::from_secs(2), "the engine waited {slowest:?} while importing");
    let (ts, _) = threads(&c).await;
    assert_eq!(ts.len() as u32, last.added, "every thread written is whole and counted");
    // The rest, then: no thread twice, the big one whole.
    let again = c.call::<ImportStart>(ImportAppParams { app: ImportApp::Claude }).await.unwrap().job;
    let rest = wait_job(&mut ev, &again.id, |j| j.ended_at.is_some()).await;
    assert_eq!(rest.state, ImportState::Done);
    let (ts, _) = threads(&c).await;
    assert_eq!(ts.len(), 10_001, "{rest:?}");
    let mut ids: Vec<&str> = ts.iter().map(|t| t.title.as_str()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 10_001, "no thread twice");
    let big = ts.iter().find(|t| t.title.starts_with("Turn 0 ")).unwrap();
    let page = c.call::<ThreadOpen>(ThreadOpenParams { id: big.id.clone(), limit: Some(500) }).await.unwrap();
    assert!(page.more);
    assert_eq!(agent(page.entries.last().unwrap()).text, format!("Reply 9999 {}", "y".repeat(80)));
    eprintln!("ten thousand threads in {:?}", started.elapsed());
}
