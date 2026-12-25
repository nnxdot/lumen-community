//! PROJECTS.md across the set: a phone of hers makes a project on another computer of hers, by a clone or a new
//! folder, always inside the folder chosen on that computer for new projects (a phone never names a path there), and
//! hears the clone's progress through the computer it talks to; where new projects go is chosen only at the computer
//! itself; a guest sets no script, starts no clone and reads no Always Allowed list. Two real engines, the fake agent,
//! a bare repository on disk.
#![allow(dead_code)]

mod common;

use std::{path::PathBuf, time::Duration};

use common::*;
use lumen_client::{Client, ClientEvent, Error, Options, PairLink, RemoteTarget, Target};
use lumen_engine::{Running, set::LinkState};
use lumen_proto::*;
use serde_json::json;

fn fast() {
    // Pings every 2 s and pauses of 100 ms to 1 s, so a test sees a drop and a return within seconds.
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
    // PROJECTS.md: "https://example.invalid/<name>" is read from the bare repositories beside the data folders, so a
    // clone never leaves this computer.
    let beside = home.parent().unwrap().to_path_buf();
    cfg.clone_config =
        vec![format!("url.file://{}/.insteadOf=https://example.invalid/", beside.display()), "protocol.file.allow=always".into()];
    // A thread's terminal is a plain shell (the Preview across the set starts its stand-in server there).
    #[cfg(unix)]
    {
        cfg.terminal_shell = Some(vec!["/bin/sh".into()]);
    }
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
            .call::<SettingsSet>(serde_json::from_value(serde_json::json!({ "machineName": name })).unwrap())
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

    async fn set(&self) -> SetState {
        self.local.call::<SetGet>(Empty {}).await.unwrap()
    }

    /// A code's link, with the loopback address in place of the computer's own.
    async fn code(&self, guest: bool) -> PairLink {
        let st: RemoteState = if guest {
            self.local.call::<RemotePairGuest>(Default::default()).await.unwrap()
        } else {
            self.local.call::<RemotePairStart>(Empty {}).await.unwrap()
        };
        let mut link = PairLink::parse(&st.pairing.as_ref().expect("a code waits").link).unwrap();
        link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
        link
    }

    async fn stop(&mut self) {
        self.local.close();
        if let Some(r) = self.running.take() {
            r.shutdown().await;
        }
    }

    async fn restart(&mut self) {
        let running = start_engine(&self.home).await;
        self.running = Some(running);
        let (local, ev) = local_client(&self.home).await;
        self.local = local;
        self.ev = ev;
    }

    async fn join(&self, other: &Computer) {
        let link = other.code(false).await;
        let r = self.local.call::<SetJoin>(SetJoinParams { link: link.to_link() }).await;
        assert!(r.is_ok(), "{} joins {}: {r:?}", self.name, other.name);
    }
}

/// Waits until `f` holds, for up to 20 s.
async fn until(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timed out waiting for: {what}");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

/// Drops every link of `a`, and waits until a new one to `b` is up.
async fn relink(a: &Computer, b: &Computer) {
    let before = a.engine().set_test_link_id(&b.me());
    a.engine().set_test_drop_links();
    until("a new link", || {
        let now = a.engine().set_test_link_id(&b.me());
        now.is_some() && now != before && linked(b, a)
    })
    .await;
}

fn linked(a: &Computer, b: &Computer) -> bool {
    matches!(a.engine().set_linked(&b.me()), Some(LinkState::Direct | LinkState::Relay))
}

async fn all_linked(cs: &[&Computer]) {
    for a in cs {
        for b in cs {
            if a.name != b.name {
                until(&format!("{} linked with {}", a.name, b.name), || linked(a, b)).await;
            }
        }
    }
}

fn phone_opts() -> Options {
    Options {
        client_name: "phone".into(),
        retry_first: Duration::from_millis(100),
        retry_most: Duration::from_millis(400),
        ..Options::default()
    }
}

async fn pair_phone(_c: &Computer, link: PairLink, name: &str) -> (Client, lumen_client::Paired, Snapshot, Events) {
    let dev = DeviceHello { name: name.into(), os: DeviceOs::Android };
    let (cl, p, s, rx) = Client::pair_with(link, dev, phone_opts()).await.expect("pairs");
    (cl, p, s, Events(rx))
}

/// The phone's way to another computer of the set: its addresses and fingerprint from `set.get`, the same token.
async fn target_at(c: &Computer, token: &str) -> RemoteTarget {
    let set = c.set().await;
    let me = set.members.iter().find(|m| m.is_self).unwrap();
    let reach = me.reach.clone().unwrap();
    let fp = lumen_proto::link::b64url_decode(&reach.fingerprint).unwrap();
    RemoteTarget { addresses: reach.addresses, fingerprint: fp.try_into().unwrap(), token: token.into(), relay: None, pq: Default::default() }
}

fn device_client(target: RemoteTarget) -> (Client, Events) {
    let (c, rx) = Client::start(Options { target: Target::Remote(target), ..phone_opts() });
    (c, Events(rx))
}

async fn connected(c: &Client, ev: &mut Events) -> bool {
    loop {
        if c.is_connected() {
            return true;
        }
        match tokio::time::timeout(Duration::from_secs(20), ev.0.recv()).await {
            Ok(Some(ClientEvent::Refused)) => return false,
            Ok(Some(_)) => continue,
            _ => return c.is_connected(),
        }
    }
}

async fn refused(c: &Client, ev: &mut Events) -> bool {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        match tokio::time::timeout_at(deadline, ev.0.recv()).await {
            Ok(Some(ClientEvent::Refused)) => return true,
            Ok(Some(_)) => continue,
            _ => return !c.is_connected(),
        }
    }
}

fn repo(tmp: &TempDir, name: &str) -> PathBuf {
    let dir = tmp.path().join(name);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("README.md"), "# A project\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "first"]);
    dir
}

async fn add_project(c: &Computer, dir: &std::path::Path) -> Project {
    c.local
        .call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project
}

fn create(project: &str, text: &str, access: Access) -> ThreadCreateParams {
    serde_json::from_value(serde_json::json!({
        "projectId": project, "agentId": "fake", "access": access, "text": text
    }))
    .unwrap()
}

async fn fake_ready(c: &mut Computer) {
    let snap: Snapshot = c.local.call::<Sync>(Empty {}).await.unwrap();
    if !snap.agents.iter().any(|a| a.id == "fake" && a.installed) {
        c.ev.until(|e| matches!(e, Event::Agents(a) if a.agents.iter().any(|a| a.id == "fake" && a.installed))).await;
    }
}


fn code(r: Result<serde_json::Value, Error>) -> ErrorCode {
    match r {
        Err(Error::Api { code, .. }) => code,
        other => panic!("refused, not {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_phone_makes_a_project_on_another_computer_inside_its_folder_for_new_projects() {
    fast();
    let tmp = TempDir::new("projset");
    let (mut a, mut b) = (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await);
    b.join(&a).await;
    all_linked(&[&a, &b]).await;
    fake_ready(&mut b).await;
    let bravo = b.engine().set_computers()[0].member.machine.clone().unwrap();
    let (phone, _pp, _snap, mut pev) = pair_phone(&a, a.code(false).await, "Sam's phone").await;

    // Not chosen on Bravo yet: the phone is told to choose it there, and can't choose it itself, nor can Alpha.
    let home = phone.call_value(ProjectHome::NAME, json!({ "machineId": bravo })).await.unwrap();
    assert!(home.get("folder").is_none(), "{home}");
    let src = repo(&tmp, "shared-work");
    let bare = tmp.path().join("shared.git");
    git(tmp.path(), &["clone", "-q", "--bare", src.to_str().unwrap(), bare.to_str().unwrap()]);
    let r = phone.call_value(ProjectClone::NAME, json!({ "machineId": bravo, "source": "sample-org/shared" })).await;
    assert_eq!(code(r), ErrorCode::Unavailable);
    let place = tmp.path().join("bravo-projects");
    for (who, c) in [("the phone", &phone), ("Alpha", &a.local)] {
        let r = c.call_value(ProjectHomeSet::NAME, json!({ "machineId": bravo, "folder": place.to_string_lossy() })).await;
        assert_eq!(code(r), ErrorCode::Unauthorized, "{who}");
    }
    let r = phone.call_value(ProjectHomeSet::NAME, json!({ "folder": place.to_string_lossy() })).await;
    assert_eq!(code(r), ErrorCode::Unauthorized, "nor Alpha's from the phone");
    let _: ProjectsHome = b.local.call::<ProjectHomeSet>(ProjectHomeSetParams { folder: place.to_string_lossy().into() }).await.unwrap();
    let place = std::fs::canonicalize(&place).unwrap();

    // The phone never names a path there: not a folder to clone into, nor one to clone from.
    let r = phone
        .call_value(ProjectMake::NAME, json!({ "machineId": bravo, "name": "x", "parent": tmp.path().to_string_lossy() }))
        .await;
    assert_eq!(code(r), ErrorCode::Unauthorized);
    let r = phone.call_value(ProjectClone::NAME, json!({ "machineId": bravo, "source": bare.to_string_lossy() })).await;
    assert_eq!(code(r), ErrorCode::BadRequest);
    let r = phone.call_value(ProjectClone::NAME, json!({ "machineId": bravo, "source": format!("file://{}", bare.display()) })).await;
    assert_eq!(code(r), ErrorCode::BadRequest);

    // A new folder there, made a project of Bravo's.
    let made = phone.call_value(ProjectMake::NAME, json!({ "machineId": bravo, "name": "from-phone" })).await.unwrap();
    let made: Project = serde_json::from_value(made["project"].clone()).unwrap();
    assert_eq!(made.machine_id, bravo);
    assert!(place.join("from-phone").is_dir());

    // A clone there: Bravo's git clones a "remote" (its address mapped onto the bare repository by Bravo's own git
    // settings for this test), and the phone hears it end through Alpha.
    let r = phone
        .call_value(ProjectClone::NAME, json!({ "machineId": bravo, "source": "https://example.invalid/shared.git" }))
        .await
        .unwrap();
    let job: ProjectJob = serde_json::from_value(r["job"].clone()).unwrap();
    assert_eq!(job.machine_id, bravo);
    let evs = pev.until(|e| matches!(e, Event::ProjectJob(j) if j.job.id == job.id && j.job.state != ProjectJobState::Working)).await;
    let Some(Event::ProjectJob(end)) = evs.last() else { unreachable!() };
    assert_eq!(end.job.state, ProjectJobState::Done, "{:?}", end.job);
    assert!(place.join("shared/README.md").is_file(), "cloned into Bravo's folder for new projects");
    let pid = end.job.project_id.clone().unwrap();
    // The phone lists it as Bravo's, through Alpha.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        let snap: Snapshot = phone.call::<Sync>(Empty {}).await.unwrap();
        if snap.projects.iter().any(|p| p.id == pid && p.machine_id == bravo) {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "the clone's project is not listed on the phone");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let jobs = phone.call_value(ProjectJobs::NAME, json!({ "machineId": bravo })).await.unwrap();
    assert_eq!(jobs["jobs"].as_array().map(Vec::len), Some(1));

    // Scripts set from the phone are Bravo's project's; a guest of Alpha's does none of it.
    let scripts = json!([{ "name": "Dev", "command": "npm run dev" }]);
    let r = phone.call_value(ProjectScripts::NAME, json!({ "id": made.id, "scripts": scripts })).await.unwrap();
    assert_eq!(r["project"]["scripts"][0]["name"], "Dev");
    let snap_b: Snapshot = b.local.call::<Sync>(Empty {}).await.unwrap();
    assert_eq!(snap_b.projects.iter().find(|p| p.id == made.id).unwrap().scripts.len(), 1);
    let pa = add_project(&a, &repo(&tmp, "a-repo")).await;
    let (guest, _gp, _gs, _gev) = pair_phone(&a, a.code(true).await, "A friend's phone").await;
    for (m, p) in [
        (ProjectScripts::NAME, json!({ "id": pa.id, "scripts": scripts })),
        (ProjectClone::NAME, json!({ "source": "sample-org/shared" })),
        (ProjectMake::NAME, json!({ "name": "guest" })),
        (ProjectHome::NAME, json!({})),
        (ProjectGrants::NAME, json!({ "id": pa.id })),
        (ProjectGrantRemove::NAME, json!({ "id": pa.id, "tool": "run", "key": "x" })),
        (ProjectRun::NAME, json!({ "threadId": "t_x", "name": "Dev", "cols": 80, "rows": 24 })),
        (ProjectSuggested::NAME, json!({ "id": pa.id })),
    ] {
        assert_eq!(code(guest.call_value(m, p).await), ErrorCode::Unauthorized, "a guest's {m}");
    }
    guest.close();

    // A script run from the phone in a thread of Bravo's runs in a terminal on Bravo, and the phone reaches that
    // terminal by its id afterwards, through Alpha (the door indexes `project.run`'s terminal as `terminal.open`'s).
    let echo = json!([{ "name": "Say", "command": "echo said-on-bravo" }]);
    phone.call_value(ProjectScripts::NAME, json!({ "id": made.id, "scripts": echo })).await.unwrap();
    let t = phone
        .call_value(ThreadCreate::NAME, serde_json::to_value(create(&made.id, "hello", Access::Plan)).unwrap())
        .await
        .unwrap();
    let tid = t["id"].as_str().or(t["threadId"].as_str()).unwrap().to_string();
    let run = phone.call_value(ProjectRun::NAME, json!({ "threadId": tid, "name": "Say", "cols": 80, "rows": 24 })).await.unwrap();
    let term = run["terminal"]["id"].as_str().unwrap().to_string();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        let kept = phone.call_value(TerminalAttach::NAME, json!({ "id": term })).await.expect("the terminal is reached on Bravo");
        if kept["data"].as_str().is_some_and(|d| d.contains("said-on-bravo")) {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "the script's output never came: {kept}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    phone.call_value(TerminalClose::NAME, json!({ "id": term })).await.expect("and closed there");
    phone.close();
    a.stop().await;
    b.stop().await;
}
