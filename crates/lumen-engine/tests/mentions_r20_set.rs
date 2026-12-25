//! r20-mentions across the set: a project of another computer of hers, named with "@" in a thread here, is named to
//! the agent with that computer and an honest note that it can't be read from here (Lumen has no route to another
//! computer's files for an agent). Two real engines on 127.0.0.1, the fake agent.
#![allow(dead_code)]

mod common;

use std::{path::PathBuf, time::Duration};

use common::*;
use lumen_client::{Client, Options, PairLink};
use lumen_engine::{Running, set::LinkState};
use lumen_proto::*;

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

impl Computer {
    async fn new(tmp: &TempDir, name: &str) -> Computer {
        let home = tmp.path().join(name);
        let running = start_engine(&home).await;
        let opts = Options { home: Some(home.clone()), client_name: "test".into(), ..Options::default() };
        let (local, _snap, rx) = Client::connect(opts).await.expect("client connects");
        let _: SettingsReply = local
            .call::<SettingsSet>(serde_json::from_value(serde_json::json!({ "machineName": name })).unwrap())
            .await
            .unwrap();
        Computer { name: name.into(), home, running: Some(running), local, ev: Events(rx) }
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
}

async fn until(what: &str, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timed out waiting for: {what}");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

fn linked(a: &Computer, b: &Computer) -> bool {
    matches!(a.engine().set_linked(&b.me()), Some(LinkState::Direct | LinkState::Relay))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_project_on_another_computer_is_named_with_an_honest_note_and_not_read() {
    lumen_engine::set::link::set_test_timing(2_000, 100, 1_000);
    let tmp = TempDir::new("r20-set");
    let mut a = Computer::new(&tmp, "deskpc").await;
    let b = Computer::new(&tmp, "minimac").await;
    a.join(&b).await;
    until("linked", || linked(&a, &b) && linked(&b, &a)).await;

    let dir = tmp.path().join("demoserver");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("hi.txt"), "the far words").unwrap();
    let p = b
        .local
        .call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into(), name: Some("DEMOServer".into()) })
        .await
        .unwrap()
        .project;
    // Computer A lists B's project (the set's shared lists).
    let mut seen = false;
    for _ in 0..200 {
        let snap: Snapshot = a.local.call::<Sync>(Empty {}).await.unwrap();
        if snap.projects.iter().any(|x| x.id == p.id) {
            seen = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(seen, "A lists B's project");

    let tid = a.local.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
    a.local.open_thread(&tid).await.unwrap();
    a.ev.until_idle(&tid).await;
    let send = ThreadSendParams {
        mentions: Some(vec![Mention::project(&p.id, "DEMOServer")]),
        ..ThreadSendParams::new(&tid, "Show what you were given, like @DEMOServer")
    };
    a.local.call::<ThreadSend>(send).await.unwrap();
    a.ev.until_idle(&tid).await;
    let all = reply_words(&a, &tid).await;
    assert!(all.contains("another computer of theirs, minimac") && all.contains("no way to let you read it"), "{all}");
    let d: ThreadDetail = a.local.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
    let u = d.entries.iter().rev().find_map(|e| if let Entry::User(u) = e { Some(u) } else { None }).unwrap();
    assert_eq!(u.mentions.as_ref().unwrap()[0].reach, Some(MentionReach::Away));
    // Nor through Lumen's own tool.
    let call = format!("tool: read_project {{\"projectId\": \"{}\", \"path\": \"hi.txt\"}}", p.id);
    a.local.call::<ThreadSend>(ThreadSendParams::new(&tid, call)).await.unwrap();
    a.ev.until_idle(&tid).await;
    let all = reply_words(&a, &tid).await;
    assert!(all.contains("not-asked") && !all.contains("the far words"), "its files were never read from here: {all}");
}

/// Everything the reply to her last message says, in its parts and steps.
async fn reply_words(a: &Computer, tid: &str) -> String {
    let d: ThreadDetail = a.local.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap();
    let after = d.entries.iter().rposition(|e| matches!(e, Entry::User(_))).unwrap();
    d.entries[after..]
        .iter()
        .filter_map(|e| if let Entry::Agent(x) = e { Some(x) } else { None })
        .flat_map(|x| x.steps.iter().filter_map(|s| s.answer.clone().or(s.detail.clone())).chain([x.text.clone()]))
        .collect::<Vec<_>>()
        .join("
")
}
