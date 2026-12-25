//! Round 26, lane projects (PROJECTS.md, "A thread becomes a project" and "Moving a project to another computer"): a
//! thread with no project made a project of its folder, inside the folder for new projects; and a project moved from
//! one computer of hers to another over their link, with its git (every branch, the same HEAD, its stashes, its
//! changed and untracked files, its remotes and upstreams) and its threads as history, checked there before it is
//! marked moved here; the folder here is kept. Two real engines in temp folders, the fake agent, repositories made
//! in the test's own folder only.
#![allow(dead_code)]

mod common;

use std::{path::PathBuf, time::Duration};

use common::*;
use lumen_client::{Client, Options, PairLink};
use lumen_engine::{Running, set::LinkState};
use lumen_proto::*;
use serde_json::json;

fn fast() {
    lumen_engine::set::link::set_test_timing(2_000, 100, 1_000);
}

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

async fn local_client(home: &std::path::Path) -> (Client, Events) {
    let opts = Options { home: Some(home.to_path_buf()), client_name: "test".into(), ..Options::default() };
    let (c, _snap, rx) = Client::connect(opts).await.expect("client connects");
    (c, Events(rx))
}

impl Computer {
    async fn new(tmp: &TempDir, name: &str) -> Computer {
        let home = tmp.path().join(name);
        let running = start_engine(&home).await;
        let (local, ev) = local_client(&home).await;
        let _: SettingsReply = local
            .call::<SettingsSet>(serde_json::from_value(json!({ "machineName": name })).unwrap())
            .await
            .unwrap();
        Computer { name: name.into(), home, running: Some(running), local, ev }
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

    async fn stop(&mut self) {
        self.local.close();
        if let Some(r) = self.running.take() {
            r.shutdown().await;
        }
    }

    async fn snap(&self) -> Snapshot {
        self.local.call::<Sync>(Empty {}).await.unwrap()
    }

    async fn home_at(&self, place: &std::path::Path) -> PathBuf {
        let _: ProjectsHome =
            self.local.call::<ProjectHomeSet>(ProjectHomeSetParams { folder: place.to_string_lossy().into() }).await.unwrap();
        std::fs::canonicalize(place).unwrap()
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

async fn fake_ready(c: &mut Computer) {
    let snap = c.snap().await;
    if !snap.agents.iter().any(|a| a.id == "fake" && a.installed) {
        c.ev.until(|e| matches!(e, Event::Agents(a) if a.agents.iter().any(|a| a.id == "fake" && a.installed))).await;
    }
}

async fn thread_in(c: &mut Computer, project: Option<&str>, text: &str) -> String {
    let mut p = json!({ "agentId": "fake", "access": "plan", "text": text });
    if let Some(pid) = project {
        p["projectId"] = json!(pid);
    }
    let t = c.local.call_value(ThreadCreate::NAME, p).await.unwrap();
    let tid = t["id"].as_str().or(t["threadId"].as_str()).unwrap().to_string();
    c.ev.until_idle(&tid).await;
    tid
}

fn out(dir: &std::path::Path, args: &[&str]) -> String {
    let o = std::process::Command::new("git").args(args).current_dir(dir).env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" }).output().unwrap();
    assert!(o.status.success(), "git {args:?}");
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

/// A repository as a person leaves it: two branches (one never pushed), a remote with an upstream, two stashes, a
/// file changed, one staged, one deleted, one new, and a file git ignores.
fn busy_repo(tmp: &TempDir) -> PathBuf {
    let dir = tmp.path().join("tide");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("README.md"), "# Tide\n").unwrap();
    std::fs::write(dir.join("app.js"), "console.log(1)\n").unwrap();
    std::fs::write(dir.join("old.txt"), "old\n").unwrap();
    std::fs::write(dir.join(".gitignore"), "node_modules/\n.env\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "first"]);
    git(&dir, &["checkout", "-q", "-b", "spike"]);
    std::fs::write(dir.join("spike.md"), "spike\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "spike"]);
    git(&dir, &["checkout", "-q", "main"]);
    git(&dir, &["remote", "add", "origin", "https://example.invalid/tide.git"]);
    git(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(&dir, &["config", "branch.main.remote", "origin"]);
    git(&dir, &["config", "branch.main.merge", "refs/heads/main"]);
    std::fs::write(dir.join("app.js"), "console.log('stash one')\n").unwrap();
    git(&dir, &["stash", "push", "-q", "-m", "one"]);
    std::fs::write(dir.join("app.js"), "console.log('stash two')\n").unwrap();
    git(&dir, &["stash", "push", "-q", "-m", "two"]);
    std::fs::write(dir.join("app.js"), "console.log('working')\n").unwrap();
    std::fs::write(dir.join("README.md"), "# Tide, staged\n").unwrap();
    git(&dir, &["add", "README.md"]);
    std::fs::remove_file(dir.join("old.txt")).unwrap();
    std::fs::create_dir_all(dir.join("notes")).unwrap();
    std::fs::write(dir.join("notes/todo.md"), "- move it\n").unwrap();
    std::fs::create_dir_all(dir.join("node_modules/x")).unwrap();
    std::fs::write(dir.join("node_modules/x/index.js"), "ignored\n").unwrap();
    std::fs::write(dir.join(".env"), "SECRET=stays\n").unwrap();
    dir
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_thread_with_no_project_becomes_a_project_of_its_folder() {
    let tmp = TempDir::new("frompj");
    let mut a = Computer::new(&tmp, "Alpha").await;
    fake_ready(&mut a).await;
    let place = a.home_at(&tmp.path().join("alpha-projects")).await;
    let tid = thread_in(&mut a, None, "write notes").await;
    // What its agent left in Lumen's own folder for it.
    let scratch = a.home.join("threads").join(&tid);
    std::fs::create_dir_all(&scratch).unwrap();
    std::fs::write(scratch.join("notes.md"), "kept\n").unwrap();

    // A bad name, and a name taken, are refused before anything moves.
    let r = a.local.call_value(ProjectFromThread::NAME, json!({ "threadId": tid, "name": "a/b" })).await;
    assert!(r.is_err());
    std::fs::create_dir_all(place.join("taken")).unwrap();
    let r = a.local.call_value(ProjectFromThread::NAME, json!({ "threadId": tid, "name": "taken" })).await;
    assert!(r.is_err());
    assert!(scratch.join("notes.md").is_file(), "nothing moved");

    let r = a.local.call_value(ProjectFromThread::NAME, json!({ "threadId": tid, "name": "Tide notes" })).await.unwrap();
    let project: Project = serde_json::from_value(r["project"].clone()).unwrap();
    assert_eq!(project.name, "Tide notes");
    let made = place.join("Tide notes");
    assert_eq!(std::fs::canonicalize(&project.path).unwrap(), std::fs::canonicalize(&made).unwrap());
    assert_eq!(std::fs::read_to_string(made.join("notes.md")).unwrap(), "kept\n");
    assert!(!scratch.exists(), "moved, on the same disk");
    let snap = a.snap().await;
    assert_eq!(snap.threads.iter().find(|t| t.id == tid).unwrap().project_id.as_deref(), Some(project.id.as_str()));
    // In a project now: refused a second time.
    let r = a.local.call_value(ProjectFromThread::NAME, json!({ "threadId": tid, "name": "again" })).await;
    assert!(r.is_err());
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_project_moves_to_another_computer_with_its_git_and_threads() {
    fast();
    let tmp = TempDir::new("movepj");
    let (mut a, mut b) = (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await);
    b.join(&a).await;
    until("linked", || linked(&a, &b) && linked(&b, &a)).await;
    fake_ready(&mut a).await;
    let bravo = b.snap().await.machines.into_iter().find(|m| m.is_self).expect("Bravo's own machine").id;
    let dir = busy_repo(&tmp);
    let p: Project = a
        .local
        .call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    let tid = thread_in(&mut a, Some(&p.id), "look around").await;
    let before_head = out(&dir, &["rev-parse", "HEAD"]);
    let before_stashes = out(&dir, &["rev-list", "-g", "refs/stash"]);

    // What would move, before Bravo has a folder for new projects.
    let plan: ProjectMovePlan =
        serde_json::from_value(a.local.call_value(ProjectMovePlanGet::NAME, json!({ "id": p.id, "to": bravo })).await.unwrap()).unwrap();
    let g = plan.git.clone().expect("a repository");
    assert_eq!(g.branch.as_deref(), Some("main"));
    assert_eq!((g.stashes, g.branches), (2, 2));
    assert_eq!(g.unpushed, ["spike"]);
    assert_eq!(g.untracked, 1, "notes/todo.md; node_modules and .env are ignored");
    assert_eq!(g.changed, 3, "app.js, README.md, old.txt");
    assert_eq!(plan.threads, 1);
    assert!(plan.blocked.is_empty(), "{:?}", plan.blocked);
    assert!(plan.stays.iter().any(|s| s.contains("node_modules")));

    // Bravo hasn't chosen where new projects go: the move says so, and nothing is marked here.
    let r = a.local.call_value(ProjectMove::NAME, json!({ "id": p.id, "to": bravo })).await.unwrap();
    let job: ProjectJob = serde_json::from_value(r["job"].clone()).unwrap();
    assert_eq!(job.kind, ProjectJobKind::Move);
    let evs = a.ev.until(|e| matches!(e, Event::ProjectJob(j) if j.job.id == job.id && j.job.state != ProjectJobState::Working)).await;
    let Some(Event::ProjectJob(end)) = evs.last() else { unreachable!() };
    assert_eq!(end.job.state, ProjectJobState::Failed, "{:?}", end.job);
    assert!(end.job.words.as_deref().unwrap_or("").contains("Choose where new projects go"), "{:?}", end.job.words);
    assert!(a.snap().await.projects.iter().find(|x| x.id == p.id).unwrap().moved.is_none());

    // Chosen there: it moves, and is checked there.
    let place = b.home_at(&tmp.path().join("bravo-projects")).await;
    let r = a.local.call_value(ProjectMove::NAME, json!({ "id": p.id, "to": bravo })).await.unwrap();
    let job: ProjectJob = serde_json::from_value(r["job"].clone()).unwrap();
    let evs = a.ev.until(|e| matches!(e, Event::ProjectJob(j) if j.job.id == job.id && j.job.state != ProjectJobState::Working)).await;
    let Some(Event::ProjectJob(end)) = evs.last() else { unreachable!() };
    assert_eq!(end.job.state, ProjectJobState::Done, "{:?}", end.job);
    let there = place.join("tide");
    assert!(there.join(".git").is_dir());
    assert_eq!(out(&there, &["rev-parse", "HEAD"]), before_head);
    assert_eq!(out(&there, &["symbolic-ref", "--short", "HEAD"]), "main");
    assert_eq!(out(&there, &["rev-list", "-g", "refs/stash"]), before_stashes);
    assert_eq!(out(&there, &["log", "-g", "--format=%gs", "refs/stash"]).lines().collect::<Vec<_>>(), ["On main: two", "On main: one"]);
    assert!(out(&there, &["branch", "--list", "spike"]).contains("spike"));
    assert_eq!(out(&there, &["config", "branch.main.remote"]), "origin");
    assert_eq!(out(&there, &["config", "remote.origin.url"]), "https://example.invalid/tide.git");
    assert_eq!(std::fs::read_to_string(there.join("app.js")).unwrap(), "console.log('working')\n");
    assert_eq!(std::fs::read_to_string(there.join("README.md")).unwrap(), "# Tide, staged\n");
    assert_eq!(std::fs::read_to_string(there.join("notes/todo.md")).unwrap(), "- move it\n");
    assert!(!there.join("old.txt").exists(), "deleted there as here");
    assert!(!there.join(".env").exists() && !there.join("node_modules").exists(), "what git ignores stays");

    // Marked moved here only now; the folder here is as it was.
    let here = a.snap().await.projects.into_iter().find(|x| x.id == p.id).unwrap();
    let moved = here.moved.expect("marked moved");
    assert_eq!(moved.machine_id, bravo);
    assert_eq!(moved.machine_name, "Bravo");
    assert!(dir.join(".git").is_dir() && dir.join(".env").is_file() && dir.join("node_modules/x/index.js").is_file());
    // Bravo has the project, and the thread as history in it.
    let snap_b = b.snap().await;
    let pb = snap_b.projects.iter().find(|x| x.id == moved.project_id).expect("the project there");
    assert_eq!(pb.name, "tide");
    let tb: Vec<_> = snap_b.threads.iter().filter(|t| t.project_id.as_deref() == Some(pb.id.as_str())).collect();
    assert_eq!(tb.len(), 1);
    assert!(tb[0].done && tb[0].run == RunState::Idle);
    assert_ne!(tb[0].id, tid);
    // Moved already: refused, in words.
    let r = a.local.call_value(ProjectMove::NAME, json!({ "id": p.id, "to": bravo })).await;
    assert!(r.is_err());
    // project.receive is between computers only: an app is refused.
    let r = b.local.call_value(ProjectReceive::NAME, json!({ "moveId": "mv-x", "step": "abort" })).await;
    assert!(r.is_err());
    a.stop().await;
    b.stop().await;
}

#[test]
fn a_pack_s_paths_never_leave_its_folder() {
    use lumen_engine::projects::safe_rel;
    assert!(safe_rel("src/app.js", true).is_some());
    for bad in ["../x", "/etc/hosts", ".git/config", "a/.git/hooks/post-checkout", "C:/x", "a\\b"] {
        assert!(safe_rel(bad, true).is_none(), "{bad}");
    }
}
