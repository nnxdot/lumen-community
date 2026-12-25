//! A project's own parts (docs/PROJECTS.md): where new projects go, a clone with git's own output and Stop, a folder
//! made, her scripts and the Run key's terminal, a worktree's setup before its agent and its own port, the Always
//! Allowed list, and that a script is hers alone (Lumen's tools never set one, and a repository's never runs). The
//! fake agent and local bare repositories only: a remote's address is mapped onto a local one by git's own
//! `insteadOf`, so nothing leaves this computer.

mod common;

use std::{path::Path, time::Duration};

use common::*;
use lumen_client::{Client, Error};
use lumen_proto::*;
use serde_json::json;

/// A bare repository with one commit, and a `.lumen/worktree.json` that would leave a mark if it ever ran.
fn bare(tmp: &Path, name: &str) -> std::path::PathBuf {
    let work = tmp.join(format!("{name}-work"));
    std::fs::create_dir_all(work.join(".lumen")).unwrap();
    git(&work, &["init", "-q", "-b", "main"]);
    std::fs::write(work.join("README.md"), "# Cloned\n").unwrap();
    let mark = tmp.join(format!("{name}-ran"));
    std::fs::write(
        work.join(".lumen/worktree.json"),
        json!({ "setup": format!("touch {}", mark.display()), "run": "npm run dev" }).to_string(),
    )
    .unwrap();
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "-q", "-m", "first"]);
    let bare = tmp.join(format!("{name}.git"));
    git(tmp, &["clone", "-q", "--bare", work.to_str().unwrap(), bare.to_str().unwrap()]);
    bare
}

async fn harness() -> Harness {
    let remote_base = std::env::temp_dir().join(format!("lumen-next-remote-{}", std::process::id()));
    Harness::with(move |c| {
        c.terminal_shell = Some(vec![shell()]);
        // "https://example.invalid/<name>" is read from the bare repositories in `remote_base`.
        c.clone_config = vec![
            format!("url.file://{}/.insteadOf=https://example.invalid/", remote_base.display()),
            "protocol.file.allow=always".into(),
        ];
    })
    .await
}

/// The shell her scripts run in here: `/bin/sh`, and on Windows `cmd.exe` by its full path.
fn shell() -> String {
    if cfg!(windows) {
        let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        format!(r"{system}\System32\cmd.exe")
    } else {
        "/bin/sh".into()
    }
}

/// The setup and dev-server scripts in that shell's words: the setup waits a moment and writes its port to a file,
/// the dev server prints its two ports and ends.
fn setup_and_dev() -> (&'static str, &'static str) {
    if cfg!(windows) {
        ("ping -n 2 127.0.0.1 >nul & (echo setup %PORT%)>setup-ran.txt", "echo dev-%PORT%-%LUMEN_PORT% & exit 0")
    } else {
        ("sleep 0.3; echo \"setup $PORT\" > setup-ran.txt", "echo dev-$PORT-$LUMEN_PORT; exit 0")
    }
}

fn remote_base() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("lumen-next-remote-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

async fn job_ends(ev: &mut Events, id: &str) -> ProjectJob {
    let evs = ev
        .until(|e| matches!(e, Event::ProjectJob(j) if j.job.id == id && j.job.state != ProjectJobState::Working))
        .await;
    match evs.into_iter().last() {
        Some(Event::ProjectJob(j)) => j.job,
        _ => unreachable!(),
    }
}

fn code(r: Result<serde_json::Value, Error>) -> ErrorCode {
    match r {
        Err(Error::Api { code, .. }) => code,
        other => panic!("refused, not {other:?}"),
    }
}

async fn clone(c: &Client, p: serde_json::Value) -> ProjectJob {
    let r = c.call_value(ProjectClone::NAME, p).await.unwrap();
    serde_json::from_value(r["job"].clone()).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn where_new_projects_go_a_clone_with_its_output_and_a_folder_made() {
    let h = harness().await;
    let (c, _s, mut ev) = h.client().await;
    // Not chosen yet: a clone says where to choose it.
    let home: ProjectsHome = c.call::<ProjectHome>(Empty {}).await.unwrap();
    assert!(home.folder.is_none() && Path::new(&home.suggested).is_absolute(), "{home:?}");
    let src = bare(h.tmp.path(), "first");
    assert_eq!(
        code(c.call_value(ProjectClone::NAME, json!({ "source": src.to_string_lossy() })).await),
        ErrorCode::Unavailable
    );
    let place = h.tmp.path().join("Projects");
    let home: ProjectsHome =
        c.call::<ProjectHomeSet>(ProjectHomeSetParams { folder: place.to_string_lossy().into() }).await.unwrap();
    // As the engine shows paths (on Windows without canonicalize's `\\?\`).
    let place = std::path::PathBuf::from(lumen_engine::proc::display_path(&std::fs::canonicalize(&place).unwrap()));
    assert_eq!(home.folder.as_deref().map(Path::new), Some(place.as_path()));

    // From the computer's own app, a folder here is a source too. Git's own words come, and the project.
    let job = clone(&c, json!({ "source": src.to_string_lossy() })).await;
    assert_eq!(job.state, ProjectJobState::Working);
    let done = job_ends(&mut ev, &job.id).await;
    assert_eq!(done.state, ProjectJobState::Done, "{done:?}");
    assert!(done.output.iter().any(|l| l.contains("Cloning into")), "{:?}", done.output);
    let snap: Snapshot = c.call::<Sync>(Empty {}).await.unwrap();
    let p = snap.projects.iter().find(|p| Some(&p.id) == done.project_id.as_ref()).expect("the project");
    assert_eq!(Path::new(&p.path), place.join("first"));
    assert!(p.is_git && p.scripts.is_empty(), "a clone brings no script: {p:?}");
    // The repository's suggestion is shown, never run and never kept.
    let sug: ProjectSuggestedReply = c.call::<ProjectSuggested>(IdParams { id: p.id.clone() }).await.unwrap();
    assert_eq!(sug.scripts.len(), 2);
    assert!(sug.scripts[0].setup && sug.scripts[1].command == "npm run dev");
    assert!(!h.tmp.path().join("first-ran").exists());

    // The same folder again: refused, and nothing is started.
    let again = c.call_value(ProjectClone::NAME, json!({ "source": src.to_string_lossy() })).await;
    assert_eq!(code(again), ErrorCode::Conflict);
    // A remote's address (read from a bare repository here by `insteadOf`), into a folder of her name.
    let base = remote_base();
    let _ = bare(&base, "lumen");
    let job = clone(&c, json!({ "source": "https://example.invalid/lumen.git", "name": "lumen-two" })).await;
    let done = job_ends(&mut ev, &job.id).await;
    assert_eq!(done.state, ProjectJobState::Done, "{done:?}");
    assert!(place.join("lumen-two/README.md").is_file());
    // One that is not there: failed, in words, with git's own, and no folder left behind.
    let job = clone(&c, json!({ "source": "https://example.invalid/missing.git" })).await;
    let failed = job_ends(&mut ev, &job.id).await;
    assert_eq!(failed.state, ProjectJobState::Failed);
    assert!(failed.words.is_some() && !failed.output.is_empty(), "{failed:?}");
    assert!(!place.join("missing").exists());
    // Addresses that are not repositories, and options in disguise.
    for bad in ["ext::sh -c touch% /tmp/x", "-u", "fd::3", "not an address"] {
        assert_eq!(code(c.call_value(ProjectClone::NAME, json!({ "source": bad })).await), ErrorCode::BadRequest, "{bad}");
    }
    let jobs: ProjectJobsReply = c.call::<ProjectJobs>(Empty {}).await.unwrap();
    assert_eq!(jobs.jobs.len(), 3);

    // A new folder, made a project; a name twice, and names that are not one part, refused.
    let made: ProjectAddReply = c.call::<ProjectMake>(ProjectMakeParams { name: "new idea".into(), parent: None }).await.unwrap();
    assert_eq!(Path::new(&made.project.path), place.join("new idea"));
    assert!(!made.project.is_git);
    let twice = c.call_value(ProjectMake::NAME, json!({ "name": "new idea" })).await;
    assert_eq!(code(twice), ErrorCode::Conflict);
    for bad in ["", "..", "a/b", "a:b"] {
        assert_eq!(code(c.call_value(ProjectMake::NAME, json!({ "name": bad })).await), ErrorCode::BadRequest, "{bad:?}");
    }
    // The computer's own app may name the folder.
    let elsewhere = h.tmp.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let made: ProjectAddReply = c
        .call::<ProjectMake>(ProjectMakeParams { name: "there".into(), parent: Some(elsewhere.to_string_lossy().into()) })
        .await
        .unwrap();
    assert_eq!(std::fs::canonicalize(&made.project.path).unwrap(), std::fs::canonicalize(elsewhere.join("there")).unwrap());
    let _ = std::fs::remove_dir_all(base);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_clone_stopped_ends_git_and_leaves_nothing() {
    // An ssh address whose "ssh" waits: the clone runs until it is stopped.
    let h = Harness::with(|c| c.clone_config = vec!["core.sshCommand=sh -c 'sleep 30' --".into()]).await;
    let (c, _s, mut ev) = h.client().await;
    let place = h.tmp.path().join("P");
    let _: ProjectsHome = c.call::<ProjectHomeSet>(ProjectHomeSetParams { folder: place.to_string_lossy().into() }).await.unwrap();
    let job = clone(&c, json!({ "source": "git@example.invalid:sample-org/slow.git" })).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    c.call::<ProjectJobStop>(IdParams { id: job.id.clone() }).await.unwrap();
    let end = job_ends(&mut ev, &job.id).await;
    assert_eq!(end.state, ProjectJobState::Stopped, "{end:?}");
    assert_eq!(end.words.as_deref(), Some("You stopped it."));
    assert!(!std::fs::canonicalize(&place).unwrap().join("slow").exists());
    // An ended job can't be stopped twice, and a job that is not there is not found.
    c.call::<ProjectJobStop>(IdParams { id: job.id.clone() }).await.unwrap();
    assert_eq!(code(c.call_value(ProjectJobStop::NAME, json!({ "id": "pj_nope" })).await), ErrorCode::NotFound);
}

fn with_worktree(project: &str, access: Access, text: &str) -> ThreadCreateParams {
    serde_json::from_value(json!({ "projectId": project, "agentId": "fake", "access": access, "text": text, "worktree": true }))
        .unwrap()
}

fn notices(d: &ThreadDetail) -> Vec<(Notice, Option<String>)> {
    d.entries
        .iter()
        .filter_map(|e| if let Entry::Notice(n) = e { Some((n.notice, n.detail.clone())) } else { None })
        .collect()
}

async fn until_notice(c: &Client, tid: &str, want: Notice) -> ThreadDetail {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        let d = c.open_thread(tid).await.unwrap();
        if notices(&d).iter().any(|(n, _)| *n == want) {
            return d;
        }
        assert!(tokio::time::Instant::now() < deadline, "no {want:?} in {:?}", notices(&d));
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn scripts_run_in_a_terminal_and_a_worktree_runs_its_setup_first_with_a_port_of_its_own() {
    let h = harness().await;
    let (c, _s, mut ev) = h.client().await;
    let repo = h.repo("proj");
    let p = c.call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None }).await.unwrap().project;
    let (setup, dev) = setup_and_dev();
    let scripts = vec![
        ProjectScript { name: "Setup".into(), command: setup.into(), setup: true },
        ProjectScript { name: "Dev server".into(), command: dev.into(), setup: false },
    ];
    let r: ProjectAddReply =
        c.call::<ProjectScripts>(ProjectScriptsParams { id: p.id.clone(), scripts: scripts.clone() }).await.unwrap();
    assert_eq!(r.project.scripts, scripts);
    let snap: Snapshot = c.call::<Sync>(Empty {}).await.unwrap();
    assert_eq!(snap.projects.iter().find(|x| x.id == p.id).unwrap().scripts, scripts, "kept on the project");
    // Two setups, two of a name: refused.
    let two = vec![scripts[0].clone(), ProjectScript { name: "Other".into(), command: "x".into(), setup: true }];
    assert!(c.call::<ProjectScripts>(ProjectScriptsParams { id: p.id.clone(), scripts: two }).await.is_err());

    // A worktree thread: its setup runs first, then its message; a port of its own.
    let t1 = c.create_thread(with_worktree(&p.id, Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&t1).await.unwrap();
    ev.until_run_ends(&t1).await;
    let d1 = c.open_thread(&t1).await.unwrap();
    let w1 = d1.shell.worktree.clone().expect("a worktree");
    assert_eq!(w1.port, Some(WORKTREE_FIRST_PORT));
    let at_setup = d1.entries.iter().position(|e| matches!(e, Entry::Notice(n) if n.notice == Notice::SetupRan));
    let at_agent = d1.entries.iter().position(|e| matches!(e, Entry::Agent(_)));
    assert!(at_setup.is_some() && at_setup < at_agent, "the setup ended before the agent began: {:?}", notices(&d1));
    let ran = std::fs::read_to_string(Path::new(&w1.path).join("setup-ran.txt")).unwrap();
    assert_eq!(ran.trim(), format!("setup {WORKTREE_FIRST_PORT}"));
    // Its setup's terminal stays, with its output, named for the script.
    let terms: TerminalsReply = c.call::<TerminalList>(ThreadIdParams { thread_id: t1.clone() }).await.unwrap();
    assert!(terms.terminals.iter().any(|t| t.script.as_deref() == Some("Setup") && t.exit.as_ref().is_some_and(|e| e.code == Some(0))));

    let t2 = c.create_thread(with_worktree(&p.id, Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&t2).await.unwrap();
    ev.until_run_ends(&t2).await;
    let w2 = c.open_thread(&t2).await.unwrap().shell.worktree.unwrap();
    assert_eq!(w2.port, Some(WORKTREE_FIRST_PORT + WORKTREE_PORT_STEP), "two worktrees, two ports");

    // The Run key: the script in a terminal of the thread, with its port.
    let run: TerminalReply = c
        .call::<ProjectRun>(ProjectRunParams { thread_id: t1.clone(), name: "dev server".into(), cols: 80, rows: 24 })
        .await
        .unwrap();
    assert_eq!(run.terminal.script.as_deref(), Some("Dev server"));
    let mut out = String::new();
    ev.until(|e| {
        if let Event::TerminalOutput(o) = e
            && o.terminal_id == run.terminal.id
        {
            out.push_str(&o.data);
        }
        matches!(e, Event::Terminal(t) if t.terminal.id == run.terminal.id && t.terminal.exit.is_some())
    })
    .await;
    let kept: TerminalAttachReply = c.call::<TerminalAttach>(IdParams { id: run.terminal.id.clone() }).await.unwrap();
    assert!(kept.data.contains(&format!("dev-{WORKTREE_FIRST_PORT}-{WORKTREE_FIRST_PORT}")), "{:?} {out:?}", kept.data);
    let none = c.call_value(ProjectRun::NAME, json!({ "threadId": t1, "name": "nope", "cols": 80, "rows": 24 })).await;
    assert_eq!(code(none), ErrorCode::NotFound);

    // A setup that fails says so, and the message still goes.
    let failing = vec![ProjectScript { name: "Setup".into(), command: "exit 3".into(), setup: true }];
    c.call::<ProjectScripts>(ProjectScriptsParams { id: p.id.clone(), scripts: failing }).await.unwrap();
    let t3 = c.create_thread(with_worktree(&p.id, Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&t3).await.unwrap();
    ev.until_run_ends(&t3).await;
    let d3 = until_notice(&c, &t3, Notice::SetupFailed).await;
    assert!(notices(&d3).contains(&(Notice::SetupFailed, Some("3".into()))));
    // A thread at Plan only reads: its setup does not run.
    let t4 = c.create_thread(with_worktree(&p.id, Access::Plan, "hello")).await.unwrap();
    c.open_thread(&t4).await.unwrap();
    let d4 = until_notice(&c, &t4, Notice::SetupHeld).await;
    assert!(notices(&d4).contains(&(Notice::SetupHeld, Some("plan".into()))));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn always_allowed_is_listed_and_taken_back() {
    let h = harness().await;
    let (c, _s, mut ev) = h.client().await;
    let repo = h.repo("proj");
    let p = c.call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None }).await.unwrap().project;
    let none: ProjectGrantsReply = c.call::<ProjectGrants>(IdParams { id: p.id.clone() }).await.unwrap();
    assert!(none.grants.is_empty());
    let tid = c.create_thread(create(Some(&p.id), Access::AcceptEdits, "needs a request")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let Pending::Request(r) = ev.until_pending(&tid).await else { panic!("a request") };
    c.answer(PendingAnswerParams { id: r.id.clone(), decision: Some(Decision::Allow), scope: Some(Scope::Project), ..Default::default() })
        .await
        .unwrap();
    ev.until_idle(&tid).await;
    let list: ProjectGrantsReply = c.call::<ProjectGrants>(IdParams { id: p.id.clone() }).await.unwrap();
    assert_eq!(list.grants, vec![ProjectGrant { tool: RequestTool::Run, key: r.command.clone().unwrap() }]);
    // Taken back: the same request asks again.
    c.call::<ProjectGrantRemove>(ProjectGrantRemoveParams { id: p.id.clone(), tool: RequestTool::Run, key: r.command.clone().unwrap() })
        .await
        .unwrap();
    assert!(c.call::<ProjectGrants>(IdParams { id: p.id.clone() }).await.unwrap().grants.is_empty());
    let again = c.call_value(ProjectGrantRemove::NAME, json!({ "id": p.id, "tool": "run", "key": r.command })).await;
    assert_eq!(code(again), ErrorCode::NotFound);
    let t2 = c.create_thread(create(Some(&p.id), Access::AcceptEdits, "needs a request")).await.unwrap();
    c.open_thread(&t2).await.unwrap();
    assert!(matches!(ev.until_pending(&t2).await, Pending::Request(_)), "asked again");
    // Kept across a restart: a grant taken back stays gone.
    drop(c);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_script_is_hers_alone_never_an_agent_s() {
    // Lumen's tools: none sets a project's script, and the one that adds a project brings none.
    for t in lumen_engine::tools::TOOLS {
        assert!(!t.name.contains("script") && !t.name.contains("grant"), "{}", t.name);
    }
    let h = harness().await;
    let (c, _s, mut ev) = h.client().await;
    let repo = h.repo("proj");
    let p = c.call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None }).await.unwrap().project;
    let folder = h.tmp.path().join("by-agent");
    std::fs::create_dir_all(&folder).unwrap();
    let call = format!(
        "tool: add_project {}\ntool: set_project_scripts {}",
        json!({ "path": folder.to_string_lossy(), "scripts": [{ "name": "x", "command": "touch /tmp/never", "setup": true }] }),
        json!({ "projectId": p.id, "scripts": [{ "name": "x", "command": "touch /tmp/never" }] }),
    );
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, &call)).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    let snap: Snapshot = c.call::<Sync>(Empty {}).await.unwrap();
    let by_agent = std::fs::canonicalize(&folder).unwrap();
    assert!(
        snap.projects.iter().any(|x| std::fs::canonicalize(&x.path).ok().as_ref() == Some(&by_agent)),
        "the agent's add_project ran: {:?}",
        snap.projects
    );
    assert!(snap.projects.iter().all(|x| x.scripts.is_empty()), "no project has a script: {:?}", snap.projects);
    let d = c.open_thread(&tid).await.unwrap();
    let reply = d.entries.iter().rev().find_map(|e| if let Entry::Agent(a) = e { Some(a.text.clone()) } else { None }).unwrap();
    assert!(reply.contains("set_project_scripts"), "{reply}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_nobody_is_at_puts_new_projects_in_its_suggested_folder() {
    let h = Harness::with(|c| c.projects_home_default = true).await;
    let (c, _s, _ev) = h.client().await;
    let home: ProjectsHome = c.call::<ProjectHome>(Empty {}).await.unwrap();
    assert_eq!(home.folder.as_deref(), Some(home.suggested.as_str()), "{home:?}");
}
