//! Round 15: GitHub's device sign-in. Lane fixes (item 3): every end is said (approved, declined, expired, no
//! network), a phone that left for GitHub's page reads the end when it comes back, and a sign-in on another computer
//! of the set reaches the phone that started it. Lane github: the engine runs the device flow itself with Lumen's own
//! registered app, honours `slow_down`, keeps the token in the keystore (a test's stand-in in memory) and nowhere a
//! device or a file can see it, gives it to gh as `GH_TOKEN` and to git as one header for that one process, and
//! deletes it on sign-out.
//!
//! GitHub is a stand-in on loopback in this file (`GitHub`), answering the device code and token endpoints in the
//! order a test gives, and `/user`; nothing here reaches GitHub.

mod common;

use std::{
    path::Path,
    time::{Duration, Instant},
};

use common::{github::*, *};
use lumen_client::{Client, ClientEvent, Error, Options, PairLink, RemoteTarget, Target};
use lumen_engine::{Running, set::LinkState};
use lumen_proto::*;

// ---------------------------------------------------------------------------------------------------------------

fn signin(e: &Event, machine: Option<&str>, f: impl Fn(&GhSignIn) -> bool) -> bool {
    matches!(e, Event::Github(g) if machine.is_none_or(|m| g.machine_id == m) && g.status.sign_in.as_ref().is_some_and(&f))
}

fn last_status(evs: &[Event]) -> GhStatus {
    match evs.last() {
        Some(Event::Github(g)) => g.status.clone(),
        _ => unreachable!(),
    }
}

fn ended(s: &GhSignIn) -> bool {
    !matches!(s.state, GhSignInState::Starting | GhSignInState::Waiting)
}

async fn harness(gh: &GitHub, standin: Option<&StandIn>, tmp: TempDir) -> Harness {
    keystore_in_memory();
    let search = standin.map(|s| s.dir.clone().into_os_string());
    let mut cfg = config(&tmp.path().join("home"), search);
    cfg.github_standin = Some(gh.url.clone());
    let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
    Harness { tmp, running: Some(running) }
}

/// Every file under a folder, read as bytes.
fn every_file(dir: &Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else if let Ok(b) = std::fs::read(&p) {
                out.push((p, b));
            }
        }
    }
    out
}

fn holds(b: &[u8], what: &str) -> bool {
    b.windows(what.len()).any(|w| w == what.as_bytes())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_end_of_the_sign_in_is_said() {
    let gh = GitHub::new().await;
    let h = harness(&gh, None, TempDir::new("ghends")).await;
    let (c, _snap, mut ev) = h.client().await;
    let cases: Vec<(Option<Ans>, Vec<Ans>, GhSignInState, Option<GhSignInWhy>, Option<&str>)> = vec![
        (None, vec![Ans::Pending, Ans::Denied], GhSignInState::Failed, Some(GhSignInWhy::Denied), None),
        (None, vec![Ans::Pending, Ans::Expired], GhSignInState::TimedOut, Some(GhSignInWhy::Expired), None),
        // Three looks in a row with no answer: GitHub out of reach. One alone is waited out.
        (None, vec![Ans::Close, Ans::Pending, Ans::Close, Ans::Close, Ans::Close], GhSignInState::Failed, Some(GhSignInWhy::Network), Some("")),
        (Some(Ans::Close), vec![], GhSignInState::Failed, Some(GhSignInWhy::Network), Some("")),
        (Some(Ans::Disabled), vec![], GhSignInState::Failed, None, Some("device_flow_disabled")),
        (None, vec![Ans::Disabled], GhSignInState::Failed, None, Some("device_flow_disabled")),
        (None, vec![Ans::Odd("incorrect_device_code")], GhSignInState::Failed, None, Some("GitHub: incorrect_device_code")),
    ];
    for (start, plan, state, why, words) in cases {
        gh.play(start.clone(), &plan);
        c.call::<GhSignInStart>(GhMachineParams::default()).await.unwrap();
        let evs = ev.until(|e| signin(e, None, ended)).await;
        let st = last_status(&evs);
        let s = st.sign_in.clone().unwrap();
        assert_eq!((s.state, s.why), (state, why), "{start:?} {plan:?}");
        match words {
            Some(w) => assert!(s.words.as_deref().is_some_and(|x| x.contains(w)), "{:?} says {w}", s.words),
            None => assert!(s.words.is_none(), "{:?}", s.words),
        }
        assert!(s.code.is_none() && s.url.is_none(), "an ended sign-in shows no code");
        assert_eq!((st.via, st.login), (None, None), "nothing signed in");
        // A device that looks now reads the same end.
        let again = c.call::<GhStatusGet>(GhMachineParams::default()).await.unwrap();
        assert_eq!(again.sign_in.unwrap().state, state);
    }
    // Approved on GitHub's page.
    gh.play(None, &[Ans::Pending, Ans::Token]);
    let st = c.call::<GhSignInStart>(GhMachineParams::default()).await.unwrap();
    assert!(st.sign_in.is_some());
    let evs = ev.until(|e| signin(e, None, |s| s.state == GhSignInState::Waiting)).await;
    let w = last_status(&evs).sign_in.unwrap();
    assert_eq!((w.code.as_deref(), w.url.as_deref()), (Some("AB12-CD34"), Some("https://github.com/login/device")));
    let evs = ev.until(|e| signin(e, None, ended)).await;
    let st = last_status(&evs);
    assert_eq!(st.sign_in.as_ref().unwrap().state, GhSignInState::SignedIn);
    assert_eq!((st.via, st.login.as_deref()), (Some(GhVia::Lumen), Some("sam")));
    // gh isn't on this engine's path: signed in all the same, and gh is said to be missing.
    assert_eq!(st.gh, GhState::Missing);

    // What GitHub was asked: Lumen's own app, the scopes Lumen's features need, no client secret, then the login.
    let seen = gh.seen();
    let code = seen.iter().find(|r| r.path == "/login/device/code").unwrap().form();
    assert!(code.contains(&("client_id".into(), CLIENT_ID.into())));
    assert!(code.contains(&("scope".into(), "repo read:org gist workflow".into())), "{code:?}");
    let poll = gh.polls()[0].form();
    assert!(poll.contains(&("client_id".into(), CLIENT_ID.into())));
    assert!(poll.contains(&("device_code".into(), "dc-standin".into())));
    assert!(poll.contains(&("grant_type".into(), "urn:ietf:params:oauth:grant-type:device_code".into())));
    assert!(seen.iter().all(|r| !r.body.contains("client_secret")), "no client secret is ever sent");
    assert!(seen.iter().all(|r| r.header("accept") == Some("application/json")), "JSON answers asked for");
    let user = seen.iter().find(|r| r.path == "/user").expect("the login read");
    assert_eq!(user.header("authorization"), Some(format!("Bearer {TOKEN}").as_str()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slow_down_adds_its_seconds_and_stop_ends_it() {
    let gh = GitHub::new().await;
    let h = harness(&gh, None, TempDir::new("ghslow")).await;
    let (c, _snap, mut ev) = h.client().await;
    gh.play(None, &[Ans::Pending, Ans::SlowDown(None), Ans::Pending, Ans::Token]);
    c.call::<GhSignInStart>(GhMachineParams::default()).await.unwrap();
    ev.until(|e| signin(e, None, |s| s.state == GhSignInState::SignedIn)).await;
    let at: Vec<Instant> = gh.polls().iter().map(|r| r.at).collect();
    assert_eq!(at.len(), 4);
    let gap = |i: usize| at[i + 1].duration_since(at[i]);
    assert!(gap(0) >= Duration::from_millis(950) && gap(0) < Duration::from_millis(3000), "GitHub's interval: {:?}", gap(0));
    // After slow_down: the interval and 5 s more, and it stays so.
    assert!(gap(1) >= Duration::from_millis(5950), "slow_down adds 5 s: {:?}", gap(1));
    assert!(gap(2) >= Duration::from_millis(5950), "and keeps it: {:?}", gap(2));
    c.call::<GhSignOut>(GhMachineParams::default()).await.unwrap();

    // Stop while it waits: Cancelled, and GitHub is asked no more.
    gh.play(None, &[]);
    c.call::<GhSignInStart>(GhMachineParams::default()).await.unwrap();
    ev.until(|e| signin(e, None, |s| s.state == GhSignInState::Waiting)).await;
    let st = c.call::<GhSignInCancel>(GhMachineParams::default()).await.unwrap();
    assert!(st.sign_in.is_some());
    let evs = ev.until(|e| signin(e, None, ended)).await;
    assert_eq!(last_status(&evs).sign_in.unwrap().state, GhSignInState::Cancelled);
    let n = gh.polls().len();
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert_eq!(gh.polls().len(), n, "no look after Stop");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_token_stays_in_the_keystore_and_signing_out_deletes_it() {
    let gh = GitHub::new().await;
    let tmp = TempDir::new("ghkeep");
    let home = tmp.path().join("home");
    let mut h = harness(&gh, None, tmp).await;
    let (c, _snap, mut ev) = h.client().await;
    gh.play(None, &[Ans::Token]);
    c.call::<GhSignInStart>(GhMachineParams::default()).await.unwrap();
    let mut evs = ev.until(|e| signin(e, None, |s| s.state == GhSignInState::SignedIn)).await;
    let st = c.call::<GhStatusGet>(GhMachineParams::default()).await.unwrap();
    assert_eq!((st.via, st.login.as_deref()), (Some(GhVia::Lumen), Some("sam")));
    // Kept in the keystore (the test's stand-in in memory, one item for this engine's folder).
    let account = format!("github.com\n{}", home.display());
    assert_eq!(lumen_engine::tools::keystore::get_in("Lumen Community GitHub", &account).as_deref(), Some(TOKEN));
    // Never in an event, a reply, or any file of the engine's (its database, its logs, its settings).
    let sync = c.call::<Sync>(Empty {}).await.unwrap();
    evs.extend(ev.drain());
    for e in &evs {
        assert!(!format!("{e:?}").contains(TOKEN), "an event holds the token");
    }
    assert!(!serde_json::to_string(&st).unwrap().contains(TOKEN));
    assert!(!format!("{sync:?}").contains(TOKEN));
    for (p, b) in every_file(&home) {
        assert!(!holds(&b, TOKEN), "{} holds the token", p.display());
        assert!(!holds(&b, &lumen_engine::util::b64_encode(format!("x-access-token:{TOKEN}").as_bytes())), "{}", p.display());
    }
    assert!(!home.join("github-token.json").exists(), "no token file where a keystore answers");
    let info = std::fs::read_to_string(home.join("github.json")).unwrap();
    assert!(info.contains("\"login\":\"sam\""), "{info}");
    assert_private(&home.join("github.json"));

    // A restart reads it back.
    drop(c);
    h.shutdown().await;
    let cfg = {
        let mut cfg = config(&home, None);
        cfg.github_standin = Some(gh.url.clone());
        cfg
    };
    h.running = Some(lumen_engine::start(cfg, Some(0)).await.unwrap());
    let (c, _snap, mut ev) = h.client().await;
    let st = c.call::<GhStatusGet>(GhMachineParams::default()).await.unwrap();
    assert_eq!((st.via, st.login.as_deref()), (Some(GhVia::Lumen), Some("sam")), "kept through a restart");

    // Signing out deletes it, and every device hears.
    let out = c.call::<GhSignOut>(GhMachineParams::default()).await.unwrap();
    assert_eq!((out.via, out.login, out.sign_in), (None, None, None));
    ev.until(|e| matches!(e, Event::Github(g) if g.status.via.is_none())).await;
    assert_eq!(lumen_engine::tools::keystore::get_in("Lumen Community GitHub", &account), None);
    assert!(!home.join("github.json").exists());
    // Signing out again, with nothing signed in and no gh here, is no fault.
    let again = c.call::<GhSignOut>(GhMachineParams::default()).await.unwrap();
    assert_eq!(again.via, None);
    // GitHub isn't asked to take it back (that needs a client secret Lumen has none of).
    assert!(gh.seen().iter().all(|r| !r.path.starts_with("/applications")));
    h.shutdown().await;
}

/// A test's engine with no stand-in never reaches GitHub: it refuses to sign in.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_test_engine_without_a_standin_never_reaches_github() {
    keystore_in_memory();
    let h = Harness::new().await;
    let (c, _snap, _ev) = h.client().await;
    let r = c.call::<GhSignInStart>(GhMachineParams::default()).await;
    assert!(matches!(r, Err(Error::Api { code: ErrorCode::Unavailable, .. })), "{r:?}");
}

// ---------------------------------------------------------------------------------------------------------------
// gh and git get the token for their own process alone

fn gh_script(standin: &StandIn) {
    standin.script(
        "gh",
        serde_json::json!({"byArgs": {
            "auth status": [{"err": "You are not logged into any GitHub hosts. To log in, run: gh auth login"}, {"exit": 1}],
            "api graphql": [{"out": {"data": {"repository": {"issues": {"nodes": [], "pageInfo": {"hasNextPage": false}}}}}}, {"exit": 0}],
        }}),
    );
}

fn git_out(dir: &Path, args: &[&str]) -> String {
    let o = std::process::Command::new("git").args(args).current_dir(dir).output().unwrap();
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gh_and_git_push_get_the_token_for_their_own_process_alone() {
    let gh = GitHub::new().await;
    let tmp = TempDir::new("ghenv");
    let standin = StandIn::new(tmp.path(), &["gh"]);
    gh_script(&standin);
    let h = harness(&gh, Some(&standin), tmp).await;
    let (c, _snap, mut ev) = h.client().await;

    // Before Lumen's own sign-in: gh's own (here signed out), and gh is given no token.
    let st = c.call::<GhStatusGet>(GhMachineParams::default()).await.unwrap();
    assert_eq!((st.gh, st.via), (GhState::SignedOut, None));

    gh.play(None, &[Ans::Token]);
    c.call::<GhSignInStart>(GhMachineParams::default()).await.unwrap();
    ev.until(|e| signin(e, None, |s| s.state == GhSignInState::SignedIn)).await;
    let st = c.call::<GhStatusGet>(GhMachineParams::default()).await.unwrap();
    assert_eq!((st.gh, st.via), (GhState::Ready, Some(GhVia::Lumen)), "Lumen's own wins over gh's signed-out state");

    // A project whose remote is the stand-in's address (GitHub's, in a test).
    let dir = h.repo("proj");
    git(&dir, &["remote", "add", "origin", &format!("{}/acme/proj.git", gh.url)]);
    let global_before = git_out(&dir, &["config", "--global", "--list"]);
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    c.call::<ProjectUpdate>(ProjectUpdateParams { id: p.id.clone(), name: None, color: None, order: None, repo: Some("acme/proj".into()) })
        .await
        .unwrap();
    let place = GitPlace { thread_id: None, project_id: Some(p.id.clone()), repo: None };

    // gh: GH_TOKEN in that process's environment.
    c.call::<GhIssues>(GhListParams { after: None, place: place.clone(), state: PrListState::Open, limit: 30 }).await.unwrap();
    let runs = standin.log("gh");
    let issue = runs.iter().find(|e| e["argv"][1] == "graphql").expect("gh issue list ran");
    assert_eq!(issue["env"]["GH_TOKEN"].as_str(), Some(TOKEN));
    assert_eq!(issue["env"]["GH_NO_UPDATE_NOTIFIER"].as_str(), Some("1"));
    assert!(runs.iter().all(|e| e["argv"][0] != "auth" || e["argv"][1] == "status"), "gh's own sign-in is never touched");

    // git push: the token as one header for GitHub's address, from the process's environment; nothing kept.
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "Say hi")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until_run_ends(&tid).await;
    let pushed = c.call::<GitPush>(ThreadIdParams { thread_id: tid.clone() }).await;
    let Err(Error::Api { message, .. }) = pushed else { panic!("the stand-in takes no push: {pushed:?}") };
    assert!(!message.contains(TOKEN), "git's words hold no token: {message}");
    let to_git: Vec<Req> = gh.seen().into_iter().filter(|r| r.path.starts_with("/acme/proj.git")).collect();
    assert!(!to_git.is_empty(), "git asked the stand-in");
    let basic = format!("Basic {}", lumen_engine::util::b64_encode(format!("x-access-token:{TOKEN}").as_bytes()));
    assert!(to_git.iter().all(|r| r.header("authorization") == Some(basic.as_str())), "{:?}", to_git[0].headers);
    for f in ["config"] {
        let t = std::fs::read_to_string(dir.join(".git").join(f)).unwrap();
        assert!(!t.contains(TOKEN) && !t.contains("extraheader") && !t.contains("helper"), "the repository's {f}: {t}");
    }
    assert_eq!(git_out(&dir, &["config", "--global", "--list"]), global_before, "no global git setting");

    // GitHub no longer takes the token (taken back on GitHub's page): gh's words say so, Lumen forgets it.
    standin.script("gh", serde_json::json!({"byArgs": {
        "auth status": [{"err": "You are not logged into any GitHub hosts."}, {"exit": 1}],
        "api graphql": [{"err": "HTTP 401: Bad credentials (https://api.github.com/graphql)"}, {"exit": 1}],
    }}));
    let r = c.call::<GhPrs>(GhListParams { after: None, place, state: PrListState::Open, limit: 30 }).await;
    assert!(matches!(&r, Err(Error::Api { code: ErrorCode::Unavailable, message }) if message.contains("not signed in")), "{r:?}");
    ev.until(|e| matches!(e, Event::Github(g) if g.status.via.is_none())).await;
    let st = c.call::<GhStatusGet>(GhMachineParams::default()).await.unwrap();
    assert_eq!((st.gh, st.via), (GhState::SignedOut, None));
}

// ---------------------------------------------------------------------------------------------------------------
// Phones: one computer, and two in a set (as tests/set.rs makes them)

async fn start_engine(home: &Path, search: Option<&Path>, gh: &GitHub) -> Running {
    keystore_in_memory();
    let mut cfg = config(home, search.map(|s| s.as_os_str().to_owned()));
    cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    cfg.remote_port = Some(0);
    cfg.github_standin = Some(gh.url.clone());
    lumen_engine::start(cfg, Some(0)).await.expect("engine starts")
}

struct Computer {
    running: Running,
    local: Client,
    ev: Events,
}

impl Computer {
    async fn new(home: &Path, name: &str, gh: &GitHub) -> Computer {
        let running = start_engine(home, None, gh).await;
        let opts = Options { home: Some(home.to_path_buf()), client_name: "test".into(), ..Options::default() };
        let (local, _snap, rx) = Client::connect(opts).await.expect("client connects");
        let _: SettingsReply = local
            .call::<SettingsSet>(serde_json::from_value(serde_json::json!({ "machineName": name })).unwrap())
            .await
            .unwrap();
        Computer { running, local, ev: Events(rx) }
    }
    async fn code(&self) -> PairLink {
        let st: RemoteState = self.local.call::<RemotePairStart>(Empty {}).await.unwrap();
        let mut link = PairLink::parse(&st.pairing.as_ref().expect("a code waits").link).unwrap();
        link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
        link
    }
    fn me(&self) -> String {
        self.running.engine.set_me().unwrap().member_id
    }
    async fn machine(&self) -> String {
        self.local.call::<Sync>(Empty {}).await.unwrap().engine.machine_id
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

async fn pair_phone(link: PairLink) -> (Client, lumen_client::Paired, Events) {
    let dev = DeviceHello { name: "Redfox's phone".into(), os: DeviceOs::Android };
    let (cl, p, _s, rx) = Client::pair_with(link, dev, phone_opts()).await.expect("pairs");
    (cl, p, Events(rx))
}

async fn connected(c: &Client, ev: &mut Events) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while !c.is_connected() {
        match tokio::time::timeout_at(deadline, ev.0.recv()).await {
            Ok(Some(ClientEvent::Refused)) => panic!("refused"),
            Ok(Some(_)) => {}
            _ => assert!(c.is_connected(), "connects"),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_phone_that_left_for_githubs_page_reads_the_end_when_it_comes_back() {
    let gh = GitHub::new().await;
    let tmp = TempDir::new("ghaway");
    let mut a = Computer::new(&tmp.path().join("a"), "Alpha", &gh).await;
    let (phone, paired, mut pev) = pair_phone(a.code().await).await;
    // GitHub says yes only when the test lets it (after the phone has gone).
    gh.play(None, &[Ans::Pending; 400]);
    phone.call::<GhSignInStart>(GhMachineParams::default()).await.unwrap();
    let evs = pev.until(|e| signin(e, None, |s| s.state == GhSignInState::Waiting)).await;
    assert_eq!(last_status(&evs).sign_in.unwrap().code.as_deref(), Some("AB12-CD34"));
    // The phone opens GitHub's page; Android takes its connection away meanwhile.
    phone.close();
    gh.play(None, &[Ans::Token]);
    a.ev.until(|e| signin(e, None, |s| s.state == GhSignInState::SignedIn)).await;
    // Back in Lumen: a new connection, and one look says how it ended.
    let target = RemoteTarget { relay: None, ..paired.target.clone() };
    let (back, rx) = Client::start(Options { target: Target::Remote(target), ..phone_opts() });
    let mut bev = Events(rx);
    connected(&back, &mut bev).await;
    let st = back.call::<GhStatusGet>(GhMachineParams::default()).await.unwrap();
    assert_eq!(st.sign_in.map(|s| s.state), Some(GhSignInState::SignedIn));
    assert_eq!((st.via, st.login.as_deref()), (Some(GhVia::Lumen), Some("sam")));
    back.close();
    a.running.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_sign_in_on_another_computer_of_the_set_reaches_the_phone_that_started_it() {
    lumen_engine::set::link::set_test_timing(2_000, 100, 1_000);
    let gh = GitHub::new().await;
    let tmp = TempDir::new("ghset");
    let a = Computer::new(&tmp.path().join("a"), "Alpha", &gh).await;
    let b = Computer::new(&tmp.path().join("b"), "Beta", &gh).await;
    let link = a.code().await;
    b.local.call::<SetJoin>(SetJoinParams { link: link.to_link() }).await.expect("Beta joins");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    let linked = |x: &Computer, y: &Computer| matches!(x.running.engine.set_linked(&y.me()), Some(LinkState::Direct | LinkState::Relay));
    while !(linked(&a, &b) && linked(&b, &a)) {
        assert!(tokio::time::Instant::now() < deadline, "linked");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let beta = b.machine().await;
    let (phone, _paired, mut pev) = pair_phone(a.code().await).await;
    gh.play(None, &[Ans::Pending; 400]);
    // Through Alpha, for Beta's sign-in.
    let st = phone.call::<GhSignInStart>(GhMachineParams { machine_id: Some(beta.clone()) }).await.unwrap();
    assert!(st.sign_in.is_some());
    let evs = pev.until(|e| signin(e, Some(&beta), |s| s.state == GhSignInState::Waiting)).await;
    assert_eq!(last_status(&evs).sign_in.unwrap().code.as_deref(), Some("AB12-CD34"), "the code, from Beta, on the phone");
    gh.play(None, &[Ans::Token]);
    let evs = pev.until(|e| signin(e, Some(&beta), |s| s.state == GhSignInState::SignedIn)).await;
    assert_eq!(last_status(&evs).via, Some(GhVia::Lumen));
    // Beta holds the sign-in; Alpha does not.
    let alpha = a.local.call::<GhStatusGet>(GhMachineParams::default()).await.unwrap();
    assert_eq!(alpha.via, None);
    phone.close();
    b.running.shutdown().await;
    a.running.shutdown().await;
}
