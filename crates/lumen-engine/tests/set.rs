//! The set (docs/SET.md) with two and three real engines in one test, each with its own data folder and ports, the
//! remote listener on loopback, the fake agent, a local relay from `lumen-relay` for the away case, and devices as
//! test clients with their own tokens.

mod common;

use std::{net::SocketAddr, path::PathBuf, time::Duration};

use common::*;
use lumen_client::{Client, ClientEvent, Error, Options, PairLink, RemoteTarget, Target};
use lumen_engine::{Running, set::LinkState};
use lumen_proto::*;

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
    if home.join("usage-fixture").is_dir() {
        cfg.import_home = Some(home.join("usage-fixture"));
    }
    cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    cfg.remote_port = Some(0);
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

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_helper_spawned_after_side_list_opens_on_the_owners_computer() {
    let tmp = TempDir::new("set-helper");
    let (mut a, mut b) = (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await);
    b.join(&a).await;
    all_linked(&[&a, &b]).await;
    fake_ready(&mut b).await;
    let tid = b.local.create_thread(common::create(None, Access::FullAccess, "hello")).await.unwrap();
    b.ev.until_idle(&tid).await;
    a.ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid)).await;
    a.local.open_thread(&tid).await.unwrap();
    let before = a.local.call::<SideList>(SideListParams { thread_id: tid.clone() }).await.unwrap();
    assert!(before.sides.is_empty());
    b.local.send(&tid, r#"tool: spawn_agent {"text":"Say hello from the helper"}"#).await.unwrap();
    let events = a.ev.until(|e| matches!(e, Event::Side(s) if s.thread_id == tid && s.side.run == RunState::Working)).await;
    let Some(Event::Side(s)) = events.last() else { panic!("missing helper") };
    let helper = a.local.open_thread(&s.side.id).await.unwrap();
    assert_eq!(helper.shell.machine_id, s.side.machine_id);
    assert!(helper.entries.iter().any(|e| matches!(e, Entry::User(u) if u.text.contains("Say hello from the helper"))));
    a.stop().await;
    b.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn three_computers_one_set_a_device_on_all_a_thread_on_another_and_a_request_answered_once() {
    fast();
    let tmp = TempDir::new("set3");
    let (mut a, mut b, mut c) =
        (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await, Computer::new(&tmp, "Charlie").await);
    // Each starts as a set of one.
    assert_eq!(a.set().await.members.len(), 1);
    b.join(&a).await;
    // Charlie joins through Bravo's code: it is linked with Alpha too, through what the set says.
    c.join(&b).await;
    all_linked(&[&a, &b, &c]).await;
    for x in [&a, &b, &c] {
        let s = x.set().await;
        assert_eq!(s.members.iter().filter(|m| m.kind == MemberKind::Computer).count(), 3, "{}", x.name);
        assert_eq!(s.set_id, a.set().await.set_id);
    }
    // A machine list of three on each.
    let snap: Snapshot = a.local.call::<Sync>(Empty {}).await.unwrap();
    assert_eq!(snap.machines.len(), 3);
    assert!(snap.machines.iter().all(|m| m.online));

    // A phone pairs with Alpha, and is taken on Charlie with the same token.
    let (phone, paired, _snap, _pev) = pair_phone(&a, a.code(false).await, "Sam's Fold").await;
    until("the phone is in Charlie's list", || c.engine().set_devices().iter().any(|d| d.id == paired.device_id)).await;
    let at_c = target_at(&c, &paired.target.token).await;
    let (phone_c, mut phone_c_ev) = device_client(at_c);
    assert!(connected(&phone_c, &mut phone_c_ev).await, "the phone is taken on Charlie");
    // A member device may do what a local connection may (REMOTE.md's local-only methods, among them).
    let _: RemoteState = phone_c.call::<RemoteGet>(Empty {}).await.unwrap();
    let _: SetState = phone_c.call::<SetGet>(Empty {}).await.unwrap();

    // A project on Bravo; Alpha shows it, and a thread on it is started and streamed from Alpha.
    fake_ready(&mut b).await;
    let dir = repo(&tmp, "bravo-repo");
    let project = add_project(&b, &dir).await;
    assert_eq!(project.machine_id, b.engine().set_computers()[0].member.machine.clone().unwrap());
    a.ev.until(|e| matches!(e, Event::Project(p) if p.project.id == project.id)).await;
    let made: ThreadCreateReply =
        a.local.call::<ThreadCreate>(create(&project.id, "hello from Alpha", Access::Auto)).await.unwrap();
    let tid = made.thread_id.clone();
    let detail = a.local.open_thread(&tid).await.unwrap();
    assert_eq!(detail.shell.machine_id, project.machine_id);
    let seen = a.ev.until_idle(&tid).await;
    assert!(
        seen.iter().any(|e| matches!(e, Event::EntryText(t) if t.thread_id == tid)),
        "the reply streamed through Alpha"
    );
    // Steering it from Alpha: a second message.
    assert!(a.local.send(&tid, "and again").await.is_ok());
    a.ev.until_run_ends(&tid).await;

    // A request on Bravo reaches every device's Inbox; answered once from the phone on Charlie, it is gone everywhere.
    let made: ThreadCreateReply =
        a.local.call::<ThreadCreate>(create(&project.id, "request", Access::Auto)).await.unwrap();
    let rid = made.thread_id.clone();
    let pid = loop {
        let evs = a
            .ev
            .until(|e| matches!(e, Event::Shell(s) if s.thread.id == rid && s.thread.attention.pending_id.is_some()))
            .await;
        if let Some(Event::Shell(s)) = evs.last() {
            break s.thread.attention.pending_id.clone().unwrap();
        }
    };
    phone_c_ev
        .until(|e| matches!(e, Event::Shell(s) if s.thread.id == rid && s.thread.attention.pending_id.as_deref() == Some(pid.as_str())))
        .await;
    let answer = |id: &str| PendingAnswerParams {
        id: id.into(),
        decision: Some(Decision::Allow),
        scope: None,
        note: None,
        choice_id: None,
        text: None,
        ..Default::default()
    };
    phone_c.answer(answer(&pid)).await.expect("answered from the phone on Charlie");
    let again = a.local.answer(answer(&pid)).await;
    assert!(matches!(again, Err(Error::Api { code: ErrorCode::Conflict | ErrorCode::NotFound, .. })), "{again:?}");
    a.ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == rid && s.thread.attention.pending_id.is_none())).await;

    // Removing the phone on Bravo refuses it on all three.
    let _: Empty = b.local.call::<DeviceRemove>(IdParams { id: paired.device_id.clone() }).await.unwrap();
    assert!(refused(&phone_c, &mut phone_c_ev).await, "refused on Charlie");
    drop(phone);
    for x in [&a, &b, &c] {
        until(&format!("the phone is gone from {}", x.name), || {
            !x.engine().set_devices().iter().any(|d| d.id == paired.device_id)
        })
        .await;
        let t = target_at(x, &paired.target.token).await;
        let (p, mut pev) = device_client(t);
        assert!(!connected(&p, &mut pev).await, "the removed phone is refused on {}", x.name);
        p.close();
    }
    for x in [&mut a, &mut b, &mut c] {
        x.stop().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_computer_off_during_a_removal_learns_it_and_an_old_list_cannot_undo_it() {
    fast();
    let tmp = TempDir::new("setoff");
    let (mut a, mut b) = (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await);
    b.join(&a).await;
    all_linked(&[&a, &b]).await;
    let (phone, paired, _s, _e) = pair_phone(&a, a.code(false).await, "Phone").await;
    phone.close();
    until("Bravo has the phone", || b.engine().set_devices().iter().any(|d| d.id == paired.device_id)).await;
    // Bravo is off; its list as it was is kept aside.
    b.stop().await;
    let old_list = std::fs::read(b.home.join("set.json")).unwrap();
    let _: Empty = a.local.call::<DeviceRemove>(IdParams { id: paired.device_id.clone() }).await.unwrap();
    // The old list is put back, as a restored backup would; Bravo starts and connects. (Alpha is off while Bravo
    // starts: Alpha knows where Bravo is since round 7 and would otherwise link the moment Bravo listens, before this
    // test can see what Bravo started with.)
    std::fs::write(b.home.join("set.json"), &old_list).unwrap();
    a.stop().await;
    b.restart().await;
    assert!(b.engine().set_devices().iter().any(|d| d.id == paired.device_id), "Bravo starts with its old list");
    a.restart().await;
    all_linked(&[&a, &b]).await;
    until("Bravo learns the removal", || !b.engine().set_devices().iter().any(|d| d.id == paired.device_id)).await;
    // Alpha never takes it back from Bravo's old copy.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!a.engine().set_devices().iter().any(|d| d.id == paired.device_id));
    let t = target_at(&b, &paired.target.token).await;
    let (p, mut pev) = device_client(t);
    assert!(!connected(&p, &mut pev).await, "refused on Bravo");
    p.close();
    let kept = String::from_utf8(std::fs::read(b.home.join("set.json")).unwrap()).unwrap();
    assert!(kept.contains("\"remove\""), "Bravo kept the removal");
    a.stop().await;
    b.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_guest_sees_one_computers_threads_and_nothing_else() {
    fast();
    let tmp = TempDir::new("setguest");
    let (mut a, mut b) = (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await);
    b.join(&a).await;
    all_linked(&[&a, &b]).await;
    fake_ready(&mut b).await;
    let pb = add_project(&b, &repo(&tmp, "b-repo")).await;
    let tb: ThreadCreateReply = b.local.call::<ThreadCreate>(create(&pb.id, "hello", Access::Auto)).await.unwrap();
    let pa = add_project(&a, &repo(&tmp, "a-repo")).await;
    let foreign = RemotePairGuestParams { thread_id: Some(tb.thread_id.clone()) };
    assert!(a.local.call::<RemotePairGuest>(foreign).await.is_err());
    let (guest, gp, snap, _gev) = pair_phone(&a, a.code(true).await, "A friend's phone").await;
    assert_eq!(snap.machines.len(), 1, "a guest sees this computer alone");
    assert!(snap.projects.is_empty());
    assert!(!snap.threads.iter().any(|t| t.id == tb.thread_id), "nor another computer's threads");
    assert!(!a.engine().set_devices().iter().any(|d| d.id == gp.device_id), "a guest is not in the set");
    let s = a.set().await;
    assert!(s.guests.iter().any(|g| g.id == gp.device_id));
    // r17-terms: threads here, to watch and comment on; the owner's agents, never. The owner makes the threads.
    let made: ThreadCreateReply = a.local.call::<ThreadCreate>(create(&pa.id, "hello", Access::Auto)).await.unwrap();
    assert!(guest.open_thread(&made.thread_id).await.is_ok());
    assert_eq!(snap.guest.as_ref().map(|g| g.owner.as_str()), Some("the owner of Alpha"), "a guest is told it is one");
    // Round 15, lane visuals: a picture outside the thread's folders that the thread named shows to the computer's
    // own app, never to a guest.
    let pic = tmp.path().join("outside-shot.png");
    std::fs::write(&pic, b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").unwrap();
    let said = format!("see {}", pic.to_string_lossy());
    let named: ThreadCreateReply = a.local.call::<ThreadCreate>(create(&pa.id, &said, Access::Auto)).await.unwrap();
    let ask = || ThreadFileParams { thread_id: named.thread_id.clone(), path: pic.to_string_lossy().into_owned(), from: 0, limit: 1024 };
    assert!(guest.call::<ThreadFile>(ask()).await.is_err(), "a guest cannot read files");
    assert!(a.local.call::<ThreadFile>(ask()).await.is_ok(), "the computer's own app is shown what the thread named");
    // A guest's comment: a `comment` notice from its device, which the owner sees.
    let _: Empty = guest
        .call::<ThreadComment>(ThreadCommentParams { id: made.thread_id.clone(), text: "Could it keep the old flag?".into() })
        .await
        .unwrap();
    let seen = a.local.open_thread(&made.thread_id).await.unwrap();
    let c = seen.entries.iter().find_map(|e| match e {
        Entry::Notice(n) if n.notice == Notice::Comment => n.comment.clone(),
        _ => None,
    });
    let c = c.expect("the owner sees the guest's comment");
    assert_eq!((c.text.as_str(), c.from.as_deref(), c.guest), ("Could it keep the old flag?", Some("A friend's phone"), true));
    let t = made.thread_id.clone();
    let to_agents = [
        (ThreadCreate::NAME, serde_json::json!({ "projectId": pa.id, "agentId": "fake", "access": "auto", "text": "hi" })),
        (ThreadSend::NAME, serde_json::json!({ "id": t, "text": "hi" })),
        (ThreadSteer::NAME, serde_json::json!({ "id": t, "text": "hey nvm" })),
        (ThreadSendNow::NAME, serde_json::json!({ "id": t, "queuedId": "u-none" })),
        (ThreadRequeue::NAME, serde_json::json!({ "id": t, "queuedId": "u-none", "text": "x" })),
        (ThreadUnqueue::NAME, serde_json::json!({ "id": t, "queuedId": "u-none" })),
        (ThreadRetry::NAME, serde_json::json!({ "id": t })),
        (ThreadStop::NAME, serde_json::json!({ "id": t })),
        (ThreadFork::NAME, serde_json::json!({ "id": t })),
        (ThreadEditResend::NAME, serde_json::json!({ "id": t, "entryId": "e-none", "text": "x" })),
        (ThreadRetryWith::NAME, serde_json::json!({ "id": t, "agentId": "fake" })),
        (ThreadUndoTurn::NAME, serde_json::json!({ "id": t })),
        (PendingAnswer::NAME, serde_json::json!({ "id": "r-none", "decision": "allow" })),
        (ReviewSend::NAME, serde_json::json!({ "threadId": t, "comments": [] })),
        (MemoryOfferAnswer::NAME, serde_json::json!({ "threadId": t, "entryId": "e-none", "offerId": "o-none", "save": true })),
        (SideOpen::NAME, serde_json::json!({ "threadId": t })),
        (SideOpinion::NAME, serde_json::json!({ "threadId": t })),
        (ThreadUpdate::NAME, serde_json::json!({ "id": t, "agentId": "codex" })),
        (ThreadUpdate::NAME, serde_json::json!({ "id": t, "model": "other" })),
        (ThreadUpdate::NAME, serde_json::json!({ "id": t, "effort": "high" })),
        (ThreadUpdate::NAME, serde_json::json!({ "id": t, "access": "plan" })),
        (ThreadUpdate::NAME, serde_json::json!({ "id": t, "access": "fullAccess" })),
    ];
    for (m, p) in &to_agents {
        let (code, words) = api_words(guest.call_value(m, p.clone()).await);
        assert_eq!(code, ErrorCode::Unauthorized, "{m}: {words}");
        assert!(words.starts_with("Only the owner of Alpha can send to agents here: their plans are theirs."), "{m}: {words}");
    }
    // Even a guest invited to every conversation cannot change the owner's Inbox or access the workspace.
    for m in [
        ThreadUpdate::NAME, ThreadDelete::NAME, ThreadExport::NAME, ThreadUndo::NAME, ThreadRestoreUndo::NAME,
        ThreadFile::NAME, FilesList::NAME, FilesRead::NAME, FilesSearch::NAME, PathsCheck::NAME,
        AttachmentRead::NAME, AttachmentBegin::NAME, AttachmentChunk::NAME, AttachmentEnd::NAME,
        ReviewGet::NAME, ReviewLines::NAME, ReviewViewed::NAME, ThreadStep::NAME, PendingGet::NAME,
        MemoryGet::NAME, GitStateGet::NAME, PromptsPut::NAME, PromptsList::NAME, SearchThreads::NAME,
        InboxDay::NAME, AlertsGet::NAME, RemotePairGuest::NAME, RemotePairStart::NAME, "unknown.method",
    ] {
        let p = serde_json::json!({ "id": t, "threadId": t, "pinned": true, "path": "README.md" });
        assert_eq!(api_words(guest.call_value(m, p).await).0, ErrorCode::Unauthorized, "{m}");
    }
    // The owner's own devices keep every one of them (her phone, a member of the set): never refused for a guest's
    // reason, whatever else the call says.
    let (member, _mp, msnap, _mev) = pair_phone(&a, a.code(false).await, "Sam's Fold").await;
    assert!(msnap.guest.is_none(), "her own device is not a guest");
    for (m, p) in &to_agents {
        let r = member.call_value(m, p.clone()).await;
        assert!(
            !matches!(&r, Err(Error::Api { code: ErrorCode::Unauthorized, .. })),
            "a member is refused {m}: {r:?}"
        );
    }
    member.close();
    for (m, p) in [
        (SetGet::NAME, serde_json::json!({})),
        (RemoteGet::NAME, serde_json::json!({})),
        (ProjectAdd::NAME, serde_json::json!({ "path": "/" })),
        (TerminalOpen::NAME, serde_json::json!({ "threadId": made.thread_id, "cols": 80, "rows": 24 })),
        (SetFolders::NAME, serde_json::json!({})),
    ] {
        let r = guest.call_value(m, p).await;
        assert!(matches!(r, Err(Error::Api { code: ErrorCode::Unauthorized, .. })), "{m}: {r:?}");
    }
    let other = guest.call_value(ThreadOpen::NAME, serde_json::json!({ "id": tb.thread_id })).await;
    assert!(matches!(other, Err(Error::Api { code: ErrorCode::Unauthorized, .. })), "{other:?}");
    // Bravo never takes the guest's token.
    let t = target_at(&b, &gp.target.token).await;
    let (p, mut pev) = device_client(t);
    assert!(!connected(&p, &mut pev).await);
    p.close();
    guest.close();
    a.stop().await;
    b.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn guest_scope_follows_the_code_and_device_through_a_restart() {
    use serde_json::json;

    let tmp = TempDir::new("guest-scope");
    let mut a = Computer::new(&tmp, "Alpha").await;
    fake_ready(&mut a).await;
    let shared = a.local.create_thread(common::create(None, Access::Auto, "shared")).await.unwrap();
    a.ev.until_run_ends(&shared).await;
    let private = a.local.create_thread(common::create(None, Access::Auto, "private")).await.unwrap();
    a.ev.until_run_ends(&private).await;
    a.local.call_value(ThreadUpdate::NAME, json!({"id": shared, "draft": "private draft", "unread": true})).await.unwrap();

    let params = RemotePairGuestParams { thread_id: Some(shared.clone()) };
    let first = a.local.call::<RemotePairGuest>(params.clone()).await.unwrap();
    for bad in [
        json!({"threadId":null}), json!({"threadId":false}), json!({"threadId":" "}), json!({"threadId":"missing"}),
        json!({"thread_id":shared}), json!([]),
    ] {
        assert!(a.local.call_value(RemotePairGuest::NAME, bad).await.is_err());
    }
    assert_eq!(a.local.call::<RemoteGet>(Empty {}).await.unwrap().pairing, first.pairing);
    let renewed = a.local.call::<RemotePairGuest>(params).await.unwrap();
    let code = renewed.pairing.unwrap();
    assert!(code.guest);
    assert_eq!(code.thread_id.as_ref(), Some(&shared));
    assert_ne!(code.link, first.pairing.unwrap().link);
    let waiting = a.set().await;
    assert!(waiting.guest_code);
    assert_eq!(waiting.guest_thread_id.as_ref(), Some(&shared));
    let mut link = PairLink::parse(&code.link).unwrap();
    link.addresses = vec![format!("127.0.0.1:{}", renewed.port.unwrap())];
    let (guest, paired, snap, mut events) = pair_phone(&a, link, "Visitor").await;
    let set = a.set().await;
    assert!(!set.guest_code && set.guest_thread_id.is_none());
    assert_eq!(set.guests[0].thread_id.as_ref(), Some(&shared));
    assert!(snap.engine.features.iter().any(|f| f == "guest-scope"));
    assert_eq!(snap.guest.unwrap().thread_id.as_ref(), Some(&shared));
    assert!(snap.projects.is_empty() && snap.agents.is_empty() && snap.usage.is_empty() && snap.settings.is_none());
    assert_eq!(snap.threads.len(), 1);
    assert_eq!(snap.threads[0].id, shared);
    for method in [ThreadOpen::NAME, ThreadClose::NAME, ThreadEntries::NAME, ThreadComment::NAME] {
        for p in [json!({"id":private,"threadId":shared,"text":"no"}), json!({"threadId":shared})] {
            assert_eq!(api_words(guest.call_value(method, p).await).0, ErrorCode::Unauthorized, "{method}");
        }
    }
    for p in [json!({"id":shared,"threadId":private}), json!({"id":shared,"machineId":"elsewhere"})] {
        assert_eq!(api_words(guest.call_value(ThreadOpen::NAME, p).await).0, ErrorCode::Unauthorized);
    }
    let detail = guest.open_thread(&shared).await.unwrap();
    assert!(detail.draft.is_none() && detail.pending.is_empty() && detail.queue.is_empty());
    assert!(detail.restores.is_empty() && detail.commands.is_empty());
    assert!(detail.entries.iter().any(|e| matches!(e, Entry::User(u) if u.text == "shared")));
    let before = detail.entries.last().unwrap().id().unwrap().to_owned();
    let page = guest.call::<ThreadEntries>(ThreadEntriesParams { id: shared.clone(), before, limit: 20 }).await.unwrap();
    assert!(page.entries.iter().any(|e| matches!(e, Entry::User(u) if u.text == "shared")));
    guest.close_thread(&shared).await.unwrap();
    let owner = a.local.call::<Sync>(Empty {}).await.unwrap();
    assert!(owner.threads.iter().find(|t| t.id == shared).unwrap().unread);

    guest.open_thread(&shared).await.unwrap();
    a.local.call::<ThreadComment>(ThreadCommentParams { id: private.clone(), text: "elsewhere".into() }).await.unwrap();
    let send = json!({"id":private, "text":"another turn", "sendId":"owner-send-001"});
    a.local.call_value(ThreadSend::NAME, send.clone()).await.unwrap();
    assert_eq!(api_words(guest.call_value(ThreadSend::NAME, send).await).0, ErrorCode::Unauthorized);
    a.ev.until_run_ends(&private).await;
    a.local.call::<ThreadDelete>(IdParams { id: private }).await.unwrap();
    guest.call::<ThreadComment>(ThreadCommentParams { id: shared.clone(), text: "looks good".into() }).await.unwrap();
    let seen = events.until(|e| matches!(e, Event::Entry(x) if matches!(&x.entry,
        Entry::Notice(n) if n.comment.as_ref().is_some_and(|c| c.guest && c.text == "looks good")))).await;
    for event in seen {
        match event {
            Event::Shell(s) => assert_eq!(s.thread.id, shared),
            Event::Entry(e) => assert_eq!(e.thread_id, shared),
            other => panic!("unexpected guest event {other:?}"),
        }
    }
    guest.close();
    a.stop().await;
    a.restart().await;
    let mut target = paired.target;
    let remote = a.local.call::<RemoteGet>(Empty {}).await.unwrap();
    target.addresses = vec![format!("127.0.0.1:{}", remote.port.unwrap())];
    let (again, mut ev) = device_client(target);
    assert!(connected(&again, &mut ev).await);
    let snap = again.call::<Sync>(Empty {}).await.unwrap();
    assert_eq!(snap.guest.unwrap().thread_id.as_ref(), Some(&shared));
    assert_eq!(snap.threads.len(), 1);
    a.local.call::<ThreadDelete>(IdParams { id: shared.clone() }).await.unwrap();
    ev.until(|e| matches!(e, Event::ShellGone(g) if g.id == shared)).await;
    fake_ready(&mut a).await;
    let new = a.local.create_thread(common::create(None, Access::Auto, "later")).await.unwrap();
    assert!(again.call::<Sync>(Empty {}).await.unwrap().threads.is_empty());
    assert!(again.open_thread(&new).await.is_err());
    again.call::<DeviceLeave>(Empty {}).await.unwrap();
    assert!(a.set().await.guests.is_empty());
    a.stop().await;
}


struct TestRelay {
    addr: SocketAddr,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl TestRelay {
    async fn start() -> TestRelay {
        let s = lumen_relay::Settings {
            listen: SocketAddr::from(([127, 0, 0, 1], 0)),
            quiet: true,
            shutdown_grace: Duration::from_millis(500),
            ..Default::default()
        };
        let server = lumen_relay::Server::bind(s).await.expect("the relay binds");
        let addr = server.local_addr().unwrap();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(server.run(async {
            let _ = rx.await;
        }));
        TestRelay { addr, stop: Some(tx), task: Some(task) }
    }
    async fn stop(mut self) {
        let _ = self.stop.take().unwrap().send(());
        let _ = self.task.take().unwrap().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_link_through_the_relay_and_a_link_that_drops_mid_turn_without_ending_it() {
    fast();
    let tmp = TempDir::new("setrelay");
    let relay = TestRelay::start().await;
    let (mut a, mut b) = (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await);
    for x in [&a, &b] {
        let _: RemoteState = x
            .local
            .call::<RemoteSet>(RemoteSetParams { enabled: Some(true), relay: Some(format!("ws://{}", relay.addr)) })
            .await
            .unwrap();
    }
    b.join(&a).await;
    all_linked(&[&a, &b]).await;
    // Neither can reach the other's own address any more: only the relay.
    a.engine().set_test_addresses(Some(vec![]));
    b.engine().set_test_addresses(Some(vec![]));
    // Their new reach goes round on the next link (their old addresses still answer, so it comes back directly);
    // after the next drop, the only way left is the relay. On a busy computer a hello made before the change can
    // carry the old reach over one more link, so the link is dropped again until it is the relay's (at most 5 times).
    let both_relay = || {
        matches!(a.engine().set_linked(&b.me()), Some(LinkState::Relay))
            && matches!(b.engine().set_linked(&a.me()), Some(LinkState::Relay))
    };
    relink(&a, &b).await;
    for _ in 0..4 {
        relink(&a, &b).await;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
        while !both_relay() && tokio::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        if both_relay() {
            break;
        }
    }
    until("linked through the relay", both_relay).await;
    // The set's row says so. On a busy computer a ping can be missed just after, and the row says Connecting for the
    // moment the link takes to come back (seen 1 run in about 40 beside other tests): it is read until it says Relay.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        let s = a.set().await;
        let link = s.members.iter().find(|m| m.id == b.me()).unwrap().link;
        if link == Some(LinkHow::Relay) {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "the set's row says {link:?}, not Relay");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // A slow turn on Bravo, watched from Alpha; the link drops and comes back; the turn goes on and ends.
    fake_ready(&mut b).await;
    let pb = add_project(&b, &repo(&tmp, "b-repo")).await;
    a.ev.until(|e| matches!(e, Event::Project(p) if p.project.id == pb.id)).await;
    let made: ThreadCreateReply =
        a.local.call::<ThreadCreate>(create(&pb.id, "command", Access::FullAccess)).await.unwrap();
    let tid = made.thread_id.clone();
    a.local.open_thread(&tid).await.unwrap();
    a.ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Working)).await;
    relink(&a, &b).await;
    let seen = a.ev.until_idle(&tid).await;
    let last = seen.iter().rev().find_map(|e| match e {
        Event::Shell(s) if s.thread.id == tid => Some(s.thread.run),
        _ => None,
    });
    assert_eq!(last, Some(RunState::Idle), "the turn ended by itself, not stopped by the drop");
    let detail = a.local.open_thread(&tid).await.unwrap();
    assert!(
        detail.entries.iter().any(|e| matches!(e, Entry::Agent(x) if x.state == AgentEntryState::Done)),
        "{:?}",
        detail.entries
    );
    a.stop().await;
    b.stop().await;
    relay.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_install_from_before_sets_keeps_its_phones_as_members() {
    fast();
    let tmp = TempDir::new("setmig");
    let mut a = Computer::new(&tmp, "Alpha").await;
    let (phone, paired, _s, _e) = pair_phone(&a, a.code(false).await, "Old phone").await;
    phone.close();
    a.stop().await;
    // As an install from before this round: no set.json.
    std::fs::remove_file(a.home.join("set.json")).unwrap();
    a.restart().await;
    let s = a.set().await;
    assert!(
        s.members.iter().any(|m| m.id == paired.device_id && m.kind == MemberKind::Device),
        "the phone is a member"
    );
    let t = target_at(&a, &paired.target.token).await;
    let (p, mut pev) = device_client(t);
    assert!(connected(&p, &mut pev).await, "and connects with its token as before");
    p.close();
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_project_added_on_another_computer_by_its_folders_and_its_review_and_settings_read_from_here() {
    fast();
    let tmp = TempDir::new("setproj");
    let (mut a, mut b) = (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await);
    b.join(&a).await;
    all_linked(&[&a, &b]).await;
    fake_ready(&mut b).await;
    let bravo = b.engine().set_computers()[0].member.machine.clone().unwrap();
    // Alpha browses Bravo's folders and adds one as a project there.
    let dir = repo(&tmp, "on-bravo");
    let parent = dir.parent().unwrap().to_string_lossy().into_owned();
    let list: SetFoldersReply = a
        .local
        .call::<SetFolders>(SetFoldersParams { machine_id: Some(bravo.clone()), path: Some(parent.clone()) })
        .await
        .unwrap();
    let found = list.folders.iter().find(|f| f.name == "on-bravo").expect("Bravo's folder is listed");
    assert!(found.git);
    let added = a
        .local
        .call_value(ProjectAdd::NAME, serde_json::json!({ "path": found.path, "machineId": bravo }))
        .await
        .unwrap();
    let project: Project = serde_json::from_value(added["project"].clone()).unwrap();
    assert_eq!(project.machine_id, bravo, "the project is Bravo's");
    // Bravo has it as its own.
    let snap_b: Snapshot = b.local.call::<Sync>(Empty {}).await.unwrap();
    assert!(snap_b.projects.iter().any(|p| p.id == project.id && p.machine_id == bravo));
    // A change made on Bravo, reviewed from Alpha: the diff comes across the link.
    let made: ThreadCreateReply =
        a.local.call::<ThreadCreate>(create(&project.id, "change", Access::FullAccess)).await.unwrap();
    a.local.open_thread(&made.thread_id).await.unwrap();
    a.ev.until_run_ends(&made.thread_id).await;
    let review: Review =
        a.local.call::<ReviewGet>(ReviewGetParams { thread_id: made.thread_id.clone() }).await.unwrap();
    assert!(review.files.iter().any(|f| f.path.contains("lumen-fake.md")), "{:?}", review.files);
    // Bravo's own settings, read and set from Alpha.
    let s = a.local.call_value(SettingsGet::NAME, serde_json::json!({ "machineId": bravo })).await.unwrap();
    assert!(s["about"]["hostName"].as_str().is_some());
    let _ = a
        .local
        .call_value(SettingsSet::NAME, serde_json::json!({ "machineId": bravo, "defaultWorktree": true }))
        .await
        .unwrap();
    let mine = a.local.call::<SettingsGet>(Empty {}).await.unwrap();
    let theirs = b.local.call::<SettingsGet>(Empty {}).await.unwrap();
    assert!(theirs.settings.default_worktree && !mine.settings.default_worktree, "Bravo's setting, not Alpha's");
    // Bravo's agents, for New thread's On.
    let m: SetMachineReply = a.local.call::<SetMachine>(MachineIdParams { machine_id: bravo.clone(), refresh_agent: None }).await.unwrap();
    assert!(m.agents.iter().any(|x| x.id == "fake"));
    a.stop().await;
    b.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_computer_joins_by_one_approval_and_a_no_keeps_it_out() {
    fast();
    let tmp = TempDir::new("setask");
    let (mut a, b, c) =
        (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await, Computer::new(&tmp, "Charlie").await);
    // Where Alpha is, without a code: its address and its certificate's fingerprint, as the account would give them.
    let me = a.set().await.members.into_iter().find(|m| m.is_self).unwrap();
    let reach = me.reach.unwrap();
    let remote = a.local.call::<RemoteSet>(RemoteSetParams { enabled: Some(true), relay: None }).await.unwrap();
    let to = SetAskParams {
        addresses: vec![format!("127.0.0.1:{}", remote.port.unwrap())],
        fingerprint: reach.fingerprint.clone(),
        relay: None,
    };
    // Bravo asks; Alpha's Devices shows the ask with four words, and a member allows it.
    let bl = b.local.clone();
    let asked = tokio::spawn({
        let to = to.clone();
        async move { bl.call::<SetAsk>(to).await }
    });
    let evs = a.ev.until(|e| matches!(e, Event::Set(s) if !s.set.asks.is_empty())).await;
    let Some(Event::Set(s)) = evs.last() else { unreachable!() };
    let ask = s.set.asks[0].clone();
    assert_eq!(ask.name, "Bravo");
    assert_eq!(ask.words.split(' ').count(), 4);
    until("Bravo shows the same words", || true).await;
    let bs = b.set().await;
    assert_eq!(
        bs.joining.as_ref().and_then(|j| j.message.clone()),
        Some(ask.words.clone()),
        "both screens show the same four words"
    );
    let _: Empty = a.local.call::<SetAnswer>(SetAnswerParams { id: ask.id.clone(), allow: true }).await.unwrap();
    let joined = asked.await.unwrap();
    assert!(joined.is_ok(), "{joined:?}");
    all_linked(&[&a, &b]).await;
    // Charlie asks and is told no.
    let cl = c.local.clone();
    let asked = tokio::spawn(async move { cl.call::<SetAsk>(to).await });
    let evs = a.ev.until(|e| matches!(e, Event::Set(s) if s.set.asks.iter().any(|x| x.name == "Charlie"))).await;
    let Some(Event::Set(s)) = evs.last() else { unreachable!() };
    let id = s.set.asks.iter().find(|x| x.name == "Charlie").unwrap().id.clone();
    let _: Empty = a.local.call::<SetAnswer>(SetAnswerParams { id, allow: false }).await.unwrap();
    let r = asked.await.unwrap();
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::Unauthorized, .. })), "{r:?}");
    assert_eq!(a.set().await.members.iter().filter(|m| m.kind == MemberKind::Computer).count(), 2);
    a.stop().await;
}

/// A computer that joins with its listener off says where it can be reached before the join is done (round 7,
/// r6link's race): the computer it joined holds its address the moment `set.join` returns, so once it is gone that
/// computer tries it and says "nothing answers at …", never "no address is known for it yet". It was said with the
/// listener still off, and no link ever said it again, so only the joined computer could bring a link back.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_joined_computer_can_be_dialled_from_the_moment_its_join_is_done() {
    fast();
    let tmp = TempDir::new("set-reach");
    let a = Computer::new(&tmp, "Alpha").await;
    let mut b = Computer::new(&tmp, "Bravo").await;
    assert!(!b.local.call::<RemoteGet>(Empty {}).await.unwrap().enabled, "Bravo's listener is off before it joins");
    b.join(&a).await;
    let bravo = b.me();
    let known = a.engine().set_computers().into_iter().find(|c| c.member.id == bravo).and_then(|c| c.reach);
    assert!(
        known.as_ref().is_some_and(|r| !r.addresses.is_empty()),
        "Alpha knows where Bravo is as the join returns: {known:?}"
    );
    // And a change of Bravo's listener reaches Alpha over the link (the listener off: no address, said so).
    let _ = b.local.call::<RemoteSet>(serde_json::from_value(serde_json::json!({ "enabled": false })).unwrap()).await;
    until("Alpha hears Bravo's listener is off", || {
        a.engine()
            .set_computers()
            .into_iter()
            .any(|c| c.member.id == bravo && c.reach.is_some_and(|r| r.addresses.is_empty()))
    })
    .await;
    let _ = b.local.call::<RemoteSet>(serde_json::from_value(serde_json::json!({ "enabled": true })).unwrap()).await;
    until("Alpha hears Bravo's listener is on again", || {
        a.engine()
            .set_computers()
            .into_iter()
            .any(|c| c.member.id == bravo && c.reach.is_some_and(|r| !r.addresses.is_empty()))
    })
    .await;
    let at = a.engine().set_computers().into_iter().find(|c| c.member.id == bravo).unwrap().reach.unwrap().addresses[0]
        .clone();
    b.stop().await;
    // Alpha tries where Bravo was ("nothing answers at …", or what answers there now if another engine of this test
    // process took the port), never "no address is known".
    until("Alpha says why at the address it knows", || {
        matches!(a.engine().set_linked(&bravo), Some(LinkState::Unreachable { why, .. }) if why.contains(&at) && !why.contains("no address"))
    })
    .await;
}

fn api_words(r: Result<serde_json::Value, Error>) -> (ErrorCode, String) {
    match r {
        Err(Error::Api { code, message }) => (code, message),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// Round 7, SET.md's table: what a member phone and a guest get of the features built beside the set, and which of
/// them are refused in words when what they name is on another computer.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_features_built_beside_the_set_for_a_member_a_guest_and_another_computer() {
    fast();
    let tmp = TempDir::new("set-table");
    let (mut a, mut b) = (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await);
    b.join(&a).await;
    all_linked(&[&a, &b]).await;
    fake_ready(&mut a).await;
    fake_ready(&mut b).await;
    let pb = add_project(&b, &repo(&tmp, "b-repo")).await;
    let tb: ThreadCreateReply = b.local.call::<ThreadCreate>(create(&pb.id, "hello", Access::Auto)).await.unwrap();
    until("Alpha lists Bravo's thread", || a.engine().set_computers().len() == 2).await;
    let lumi = a.local.call::<BotsGet>(BotsGetParams::default()).await.unwrap().bots.remove(0);
    // Wait until Alpha knows where Bravo's thread and project are.
    let mut ok = false;
    for _ in 0..400 {
        let s: Snapshot = a.local.call::<Sync>(Empty {}).await.unwrap();
        if s.threads.iter().any(|t| t.id == tb.thread_id) && s.projects.iter().any(|p| p.id == pb.id) {
            ok = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(ok, "Alpha lists Bravo's project and thread");

    // A bot answers about its own computer's threads; a schedule runs its own computer's projects: in words.
    let (code, words) = api_words(
        a.local
            .call_value(
                BotMention::NAME,
                serde_json::json!({ "botId": lumi.id, "threadId": tb.thread_id, "text": "look" }),
            )
            .await,
    );
    assert_eq!(code, ErrorCode::BadRequest);
    assert!(words.contains("Alpha") && words.contains("Bravo"), "{words}");
    let sched = serde_json::json!({
        "name": "Mornings", "projectId": pb.id, "agentId": "fake", "access": "plan", "text": "hello",
        "when": { "kind": "daily", "time": "09:00" }
    });
    let (code, words) = api_words(a.local.call_value(ScheduleCreate::NAME, sched).await);
    assert_eq!(code, ErrorCode::BadRequest);
    assert!(words.contains("Bravo"), "{words}");
    // Bravo's own bots and schedules are Bravo's: Alpha's lists hold Alpha's alone.
    let bl = b.local.call::<BotsGet>(BotsGetParams::default()).await.unwrap();
    let al = a.local.call::<BotsGet>(BotsGetParams::default()).await.unwrap();
    assert!(al.bots.iter().all(|x| bl.bots.iter().all(|y| y.id != x.id)), "no bot of Bravo's is in Alpha's list");

    // A member phone (paired with Alpha) may do what Alpha's own app does: the account's local-only calls are not
    // refused as a device's, and the push list is its to read.
    let (phone, _pp, _ps, _pev) = pair_phone(&a, a.code(false).await, "Fold").await;
    let r = phone.call_value(AccountListSet::NAME, serde_json::json!({ "listed": false })).await;
    if let Err(Error::Api { code, message }) = &r {
        assert!(!(*code == ErrorCode::Unauthorized && message.contains("only the computer itself")), "{message}");
    }
    assert!(phone.call_value(PushDevices::NAME, serde_json::json!({})).await.is_ok());
    assert!(phone.call_value(BotsGet::NAME, serde_json::json!({ "peek": true })).await.is_ok());
    assert!(phone.call_value(ScheduleList::NAME, serde_json::json!({})).await.is_ok());
    assert!(phone.call_value(UpdateGet::NAME, serde_json::json!({})).await.is_ok());

    // A guest: this computer's threads, and pushes for them; nothing of the computer's own features.
    let (guest, _gp, _gs, mut gev) = pair_phone(&a, a.code(true).await, "A friend's phone").await;
    for (m, p) in [
        (BotsGet::NAME, serde_json::json!({ "peek": true })),
        (BotSend::NAME, serde_json::json!({ "id": lumi.id, "text": "hi" })),
        (ScheduleList::NAME, serde_json::json!({})),
        (UpdateGet::NAME, serde_json::json!({})),
        (AccountGet::NAME, serde_json::json!({})),
        (EngineCost::NAME, serde_json::json!({})),
        (PushDevices::NAME, serde_json::json!({})),
        (MemorySet::NAME, serde_json::json!({ "projectId": "p-x", "text": "" })),
        (PreviewOpen::NAME, serde_json::json!({ "threadId": tb.thread_id })),
    ] {
        let (code, _) = api_words(guest.call_value(m, p).await);
        assert_eq!(code, ErrorCode::Unauthorized, "{m}");
    }
    assert!(guest.call_value(PushGet::NAME, serde_json::json!({})).await.is_ok(), "a guest reads its own push state");
    // Alpha changes a bot and a schedule's pause: its member phone hears; its guest hears neither.
    let _: Snapshot = guest.call::<Sync>(Empty {}).await.unwrap();
    let on: BotPutParams = serde_json::from_value(serde_json::json!({ "id": lumi.id, "brief": "Plain." })).unwrap();
    a.local.call::<BotsPut>(on).await.unwrap();
    let pa = add_project(&a, &repo(&tmp, "a-repo")).await;
    let ta: ThreadCreateReply = a.local.call::<ThreadCreate>(create(&pa.id, "hello", Access::Auto)).await.unwrap();
    let evs = gev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == ta.thread_id)).await;
    assert!(
        !evs.iter().any(|e| matches!(
            e,
            Event::Bot(_) | Event::Bots(_) | Event::Schedule(_) | Event::Update(_) | Event::Account(_)
        )),
        "a guest hears none of the computer's own: {evs:?}"
    );
    guest.close();
    phone.close();
    a.stop().await;
    b.stop().await;
}

#[cfg(unix)]
async fn ws_text(
    ws: &mut tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
    what: &str,
) -> String {
    use futures_util::StreamExt;
    loop {
        match tokio::time::timeout(Duration::from_secs(10), ws.next()).await.unwrap_or_else(|_| panic!("no {what}")) {
            Some(Ok(tokio_tungstenite::tungstenite::Message::Text(t))) => return t.to_string(),
            Some(Ok(_)) => continue,
            other => panic!("{other:?}"),
        }
    }
}

/// Round 7: the Preview of a thread on another computer, from this one: its forward is opened there and carried over
/// the link, page, long answer and WebSocket alike, never half-working.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_preview_of_a_thread_on_another_computer_is_carried_through_this_one() {
    use futures_util::SinkExt;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    fast();
    let tmp = TempDir::new("set-preview");
    let (mut a, mut b) = (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await);
    b.join(&a).await;
    all_linked(&[&a, &b]).await;
    fake_ready(&mut b).await;
    let dir = repo(&tmp, "site");
    let pb = add_project(&b, &dir).await;
    let tb: ThreadCreateReply =
        b.local.call::<ThreadCreate>(create(&pb.id, "hello", Access::FullAccess)).await.unwrap();
    for _ in 0..400 {
        let s: Snapshot = a.local.call::<Sync>(Empty {}).await.unwrap();
        if s.threads.iter().any(|t| t.id == tb.thread_id) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let tid = tb.thread_id.clone();
    a.local.open_thread(&tid).await.unwrap();
    // The stand-in dev server, started from Alpha in the thread's terminal on Bravo.
    let t = a
        .local
        .call::<TerminalOpen>(TerminalOpenParams { thread_id: tid.clone(), cols: 100, rows: 30 })
        .await
        .unwrap()
        .terminal;
    let file = dir.join(format!("port-{}", t.id));
    let line = format!(
        "LUMEN_STANDIN_KEEP=1 exec {} --port-file {} </dev/null\r",
        env!("CARGO_BIN_EXE_lumen-preview-standin"),
        file.display()
    );
    a.local.call::<TerminalWrite>(TerminalWriteParams { id: t.id.clone(), data: line }).await.unwrap();
    let mut port = String::new();
    for _ in 0..800 {
        port = std::fs::read_to_string(&file).unwrap_or_default();
        if !port.trim().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let port: u16 = port.trim().parse().expect("the stand-in's port");
    a.local
        .call::<PreviewSet>(PreviewSetParams { thread_id: tid.clone(), url: Some(format!("http://localhost:{port}/")) })
        .await
        .unwrap();
    let check = a.local.call::<PreviewCheckNow>(ThreadIdParams { thread_id: tid.clone() }).await.unwrap();
    assert_eq!(check.state, PreviewState::Ok, "{check:?}");
    // Alpha's own forwarder, over Alpha's connection, to Bravo's forward.
    let pv = lumen_client::preview::Previews::new(a.local.clone());
    let opened = pv.open(&tid).await.unwrap();
    assert_eq!(opened.check.state, PreviewState::Ok);
    let fport = pv.ports()[0];
    let get = |path: &'static str| async move {
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", fport)).await.unwrap();
        let head = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{fport}\r\nConnection: close\r\n\r\n");
        s.write_all(head.as_bytes()).await.unwrap();
        let mut all = Vec::new();
        tokio::time::timeout(Duration::from_secs(60), s.read_to_end(&mut all)).await.unwrap().unwrap();
        let end = all.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        (String::from_utf8_lossy(&all[..end]).to_string(), all[end + 4..].to_vec())
    };
    let (head, body) = get("/hello").await;
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert_eq!(body, b"hello from the stand-in");
    // An answer longer than one reply: its later parts are asked for over the link too.
    let (head, body) = get("/big?n=3000000").await;
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    // (Sent on chunked by the forwarder: its letters are the answer's.)
    assert_eq!(body.iter().filter(|b| **b == b'x').count(), 3_000_000);
    // A WebSocket: its messages come back to Alpha's connection.
    let (mut ws, _) =
        tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{fport}/ws")).await.expect("the socket opens");
    assert_eq!(ws_text(&mut ws, "hello from the server").await, "hello");
    ws.send(tokio_tungstenite::tungstenite::Message::Text("over the set".into())).await.unwrap();
    assert_eq!(ws_text(&mut ws, "echo").await, "echo: over the set");
    drop(ws);
    pv.close(&tid);
    a.stop().await;
    b.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_other_computers_projects_are_kept_on_disk_and_listed_after_a_restart() {
    fast();
    let tmp = TempDir::new("setcache");
    let (mut a, mut b) = (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await);
    b.join(&a).await;
    all_linked(&[&a, &b]).await;
    let pb = add_project(&b, &repo(&tmp, "b-repo")).await;
    a.ev.until(|e| matches!(e, Event::Project(p) if p.project.id == pb.id)).await;
    // Alpha stops and writes what it has of Bravo (on Windows the file was never written: it was renamed while open).
    a.stop().await;
    let cache = std::fs::read_to_string(a.home.join("set-cache.json")).expect("set-cache.json is written");
    assert!(cache.contains(&pb.id), "{cache}");
    let left: Vec<_> = std::fs::read_dir(&a.home)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("set-cache.tmp"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    // With Bravo off, Alpha starts with Bravo's project still listed.
    b.stop().await;
    a.restart().await;
    let snap: Snapshot = a.local.call::<Sync>(Empty {}).await.unwrap();
    assert!(snap.projects.iter().any(|p| p.id == pb.id), "Bravo's project is listed after the restart");
    a.stop().await;
}

/// ADDONS.md §1.6 (lane addons-core): a guest is told there are no add-ons, may call none of their methods, hears none
/// of their events, and is shown no install card; the owner's own phone gets them all.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn safety_6_a_guest_gets_no_addons() {
    let tmp = TempDir::new("setaddonguest");
    let mut a = Computer::new(&tmp, "Alpha").await;
    fake_ready(&mut a).await;
    let file = serde_json::json!({"format": ADDON_FILE_FORMAT, "manifest": {
        "format": "lumen-addon/1", "id": "today", "name": "Today", "version": "1.0.0",
        "parts": [{"kind": "pane", "id": "p", "title": "Today", "entry": "p.html"}]
    }, "files": {"p.html": lumen_engine::util::b64_encode(b"<h1>Today</h1>")}});
    let _ = a.local.call::<AddonInstall>(AddonInstallParams { file }).await.unwrap();
    let (guest, _gp, _snap, mut gev) = pair_phone(&a, a.code(true).await, "A friend's phone").await;
    assert!(guest.call::<AddonsList>(Empty {}).await.unwrap().addons.is_empty(), "a guest is told there are none");
    for (m, p) in [
        (AddonFilesGet::NAME, serde_json::json!({"id": "today", "hash": "x"})),
        (AddonStorage::NAME, serde_json::json!({"id": "today", "op": "list"})),
        (AddonEnable::NAME, serde_json::json!({"id": "today", "enabled": false})),
        (AddonFetch::NAME, serde_json::json!({"id": "today", "url": "https://api.vercel.com/"})),
        (AddonCheck::NAME, serde_json::json!({"manifest": {}})),
    ] {
        let (code, _) = api_words(guest.call_value(m, p).await);
        assert_eq!(code, ErrorCode::Unauthorized, "{m}");
    }
    // A card in a thread the guest watches: the owner sees it, the guest doesn't.
    let made: ThreadCreateReply = a.local.call::<ThreadCreate>(serde_json::from_value(serde_json::json!({"agentId": "fake", "access": "plan", "text": "hi"})).unwrap()).await.unwrap();
    let tid = made.thread_id.clone();
    let _ = guest.open_thread(&tid).await.unwrap();
    let w = a.local.call::<AddonWrite>(AddonWriteParams { thread_id: Some(tid.clone()), manifest: serde_json::json!({
        "format": "lumen-addon/1", "id": "later", "name": "Later", "version": "1.0.0",
        "parts": [{"kind": "template", "id": "t", "title": "T", "text": "x"}]
    }), files: Default::default() }).await.unwrap();
    let pid = w.pending_id.unwrap();
    let owner = a.local.open_thread(&tid).await.unwrap();
    assert!(owner.pending.iter().any(|p| p.id() == Some(pid.as_str())));
    let seen = guest.open_thread(&tid).await.unwrap();
    assert!(!seen.pending.iter().any(|p| matches!(p, Pending::Addon(_))), "no card for a guest");
    tokio::time::sleep(Duration::from_millis(300)).await;
    let heard = gev.drain();
    assert!(!heard.iter().any(|e| matches!(e, Event::Addons(_)) || matches!(e, Event::Pending(p) if matches!(p.pending, Pending::Addon(_)))), "{heard:?}");
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spending_combines_only_originating_counts_and_keeps_offline_peers() {
    fast();
    let tmp = TempDir::new("spend-set");
    // Over a page of the same mirrored history on every machine. Count it once.
    let at = lumen_engine::util::now_ms() - 100;
    let shared = (0..520).map(|i| {
        let line = serde_json::json!({
            "type":"assistant", "sessionId":format!("copy-{i}"), "requestId":"shared",
            "timestamp":at, "message":{"id":format!("msg-{i}"), "model":"claude-sonnet-4-5","usage":{"input_tokens":1}}
        });
        format!("{line}\n")
    }).collect::<String>();
    for (name, input) in [("Alpha", 10), ("Bravo", 20), ("Charlie", 30)] {
        let dir = tmp.path().join(name).join("usage-fixture/.claude/projects/work");
        std::fs::create_dir_all(&dir).unwrap();
        let line = serde_json::json!({
            "type":"assistant", "sessionId":format!("private-session-{name}"), "requestId":name,
            "timestamp":lumen_engine::util::now_ms()-100,
            "message":{"id":name, "model":"claude-opus-5-5","usage":{"input_tokens":input,"output_tokens":input * 10000}}
        });
        std::fs::write(dir.join("session.jsonl"), format!("{line}\n{shared}")).unwrap();
    }
    async fn check(c: &Client, input: u64, replies: u32) {
        let input = input + 520;
        let until = tokio::time::Instant::now() + Duration::from_secs(10);
        loop {
            let r = c.call::<SpendGet>(Empty {}).await.unwrap();
            let o = r.outside.unwrap();
            let counted = r.recent.unwrap().day;
            if o.day.sum.sum.input == input && counted.replies == replies {
                assert_eq!(r.hourly.unwrap().replies.iter().sum::<u32>(), replies);
                assert_eq!(o.days90.sum.sum.input, input);
                assert_eq!(o.days30.sum.sum.input, input);
                let unique = input - 520;
                // The mirrored provider logs report tokens only. No machine should price them.
                for range in [&o.day, &o.days30, &o.days90] {
                    assert_eq!(range.sum.worked, 0.0);
                    assert_eq!(range.sum.sum.usd, 0.0);
                    assert_eq!(range.sum.unpriced, range.sum.sum.replies);
                    assert!(range.sum.unpriced > 520);
                }
                assert_eq!(o.hourly.agents.iter().flat_map(|s| &s.tokens).sum::<u64>(), input + unique * 10000);
                assert!(o.hourly.agents.iter().flat_map(|s| &s.usd).all(|&usd| usd == 0.0));
                assert!((counted.usd - f64::from(replies) * 0.40).abs() < 1e-6);
                return;
            }
            assert!(
                tokio::time::Instant::now() < until,
                "expected {input}/{replies}, got {:?}/{:?}",
                o.day.sum.sum,
                counted
            );
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    }
    let (mut a, mut b, mut c) =
        (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await, Computer::new(&tmp, "Charlie").await);
    fake_ready(&mut a).await;
    let id = a.local.create_thread(common::create(None, Access::FullAccess, "spend $0.40")).await.unwrap();
    a.ev.until_idle(&id).await;
    b.join(&a).await;
    c.join(&b).await;
    all_linked(&[&a, &b, &c]).await;
    let (phone, _, _, _ev) = pair_phone(&a, a.code(false).await, "Phone").await;
    let (guest, _, _, _guest_ev) = pair_phone(&a, a.code(true).await, "Guest").await;
    assert!(guest.call::<SpendGet>(Empty {}).await.is_err());
    for client in [&a.local, &b.local, &c.local, &phone] {
        check(client, 60, 1).await;
    }
    fake_ready(&mut b).await;
    let id = b.local.create_thread(common::create(None, Access::FullAccess, "spend $0.40")).await.unwrap();
    b.ev.until_idle(&id).await;
    for client in [&phone, &a.local, &b.local, &c.local] {
        check(client, 60, 2).await;
    }
    c.local.call::<SpendOutsideSet>(SpendOutsideParams { on: false }).await.unwrap();
    check(&phone, 30, 2).await;
    c.local.call::<SpendOutsideSet>(SpendOutsideParams { on: true }).await.unwrap();
    check(&phone, 60, 2).await;
    a.stop().await;
    let cache = std::fs::read_to_string(a.home.join("set-cache.json")).unwrap();
    assert!(!cache.contains("private-session-"));
    b.stop().await;
    c.stop().await;
    a.restart().await;
    check(&a.local, 60, 2).await;
    b.restart().await;
    all_linked(&[&a, &b]).await;
    check(&b.local, 60, 2).await;
    check(&a.local, 60, 2).await;
    b.stop().await;
    a.stop().await;
}
