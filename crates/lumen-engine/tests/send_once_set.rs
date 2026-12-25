//! REMOTE.md (round 9) across the set: a message with a sendId sent through one computer to a thread on another is
//! done once there, sent again through the first or straight to the second; and `search` asks every other computer
//! linked now, and searches one that cannot be reached by the titles this computer has of its threads. Two real
//! engines, each with its own data folder, the remote listener on loopback and the fake agent.

mod common;

use std::{path::PathBuf, time::Duration};

use common::*;
use lumen_client::{Client, Options};
use lumen_engine::{Running, set::LinkState};
use lumen_proto::*;
use serde_json::json;

struct Computer {
    name: String,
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
        let home: PathBuf = tmp.path().join(name);
        let running = start_engine(&home).await;
        let opts = Options { home: Some(home.clone()), client_name: "test".into(), ..Options::default() };
        let (local, _snap, rx) = Client::connect(opts).await.expect("client connects");
        let _: SettingsReply =
            local.call::<SettingsSet>(serde_json::from_value(json!({ "machineName": name })).unwrap()).await.unwrap();
        Computer { name: name.into(), running: Some(running), local, ev: Events(rx) }
    }
    fn engine(&self) -> &std::sync::Arc<lumen_engine::Engine> {
        &self.running.as_ref().unwrap().engine
    }
    fn me(&self) -> String {
        self.engine().set_me().unwrap().member_id
    }
    async fn join(&self, other: &Computer) {
        let st: RemoteState = other.local.call::<RemotePairStart>(Empty {}).await.unwrap();
        let mut link = lumen_client::PairLink::parse(&st.pairing.as_ref().unwrap().link).unwrap();
        link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
        let r = self.local.call::<SetJoin>(SetJoinParams { link: link.to_link() }).await;
        assert!(r.is_ok(), "{} joins {}: {r:?}", self.name, other.name);
    }
    async fn stop(&mut self) {
        self.local.close();
        if let Some(r) = self.running.take() {
            r.shutdown().await;
        }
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

async fn queue_texts(c: &Client, tid: &str) -> Vec<String> {
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap();
    d.queue.into_iter().map(|q| q.text).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn once_through_another_computer_and_search_across_the_set() {
    lumen_engine::set::link::set_test_timing(2_000, 100, 1_000);
    let tmp = TempDir::new("once-set");
    let (mut a, mut b) = (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await);
    b.join(&a).await;
    until("Alpha linked with Bravo", || linked(&a, &b) && linked(&b, &a)).await;
    let snap: Snapshot = b.local.call::<Sync>(Empty {}).await.unwrap();
    if !snap.agents.iter().any(|x| x.id == "fake" && x.installed) {
        b.ev.until(|e| matches!(e, Event::Agents(x) if x.agents.iter().any(|x| x.id == "fake" && x.installed))).await;
    }
    let bravo = b.engine().set_computers()[0].member.machine.clone().unwrap();

    // A thread on Bravo, started from Alpha, busy for 30 s so what is sent waits in its queue.
    let made = a
        .local
        .call_value(
            ThreadCreate::NAME,
            json!({ "agentId": "fake", "access": "fullAccess", "text": "slow", "machineId": bravo }),
        )
        .await
        .unwrap();
    let tid = made["threadId"].as_str().unwrap().to_string();
    a.local.open_thread(&tid).await.unwrap();
    a.ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Working)).await;
    let _ =
        a.local.call_value(ThreadUpdate::NAME, json!({ "id": tid, "title": "Zebra crossing findings" })).await.unwrap();

    // Sent through Alpha twice, then straight to Bravo: one message, on Bravo.
    let p = json!({ "id": tid, "text": "through alpha", "sendId": "sid-through-a-01" });
    let r1 = a.local.call_value(ThreadSend::NAME, p.clone()).await.unwrap();
    let r2 = a.local.call_value(ThreadSend::NAME, p.clone()).await.unwrap();
    let r3 = b.local.call_value(ThreadSend::NAME, p).await.unwrap();
    assert_eq!((r1.clone(), r2), (json!({ "queued": true }), r1.clone()));
    assert_eq!(r3, r1);
    assert_eq!(queue_texts(&b.local, &tid).await, ["through alpha"]);
    assert!(a.engine().once.len() >= 1 && b.engine().once.len() >= 1, "both keep it");

    // Search from Alpha finds Bravo's thread, asked of Bravo.
    let found: SearchReply =
        a.local.call::<SearchThreads>(SearchParams { query: "zebra".into(), limit: 20 }).await.unwrap();
    assert!(found.hits.iter().any(|h| h.thread_id == tid), "{:?}", found.hits);
    assert!(found.away.is_empty());
    // Bravo's own search is its own.
    let own: SearchReply =
        b.local.call::<SearchThreads>(SearchParams { query: "zebra".into(), limit: 20 }).await.unwrap();
    assert!(own.hits.iter().any(|h| h.thread_id == tid) && own.away.is_empty());

    // Bravo goes away: Alpha names it, and still finds its thread by title from what it has.
    let _ = b.local.call_value(ThreadStop::NAME, json!({ "id": tid })).await;
    let b_id = b.me();
    b.stop().await;
    until("Alpha sees Bravo gone", || {
        !matches!(a.engine().set_linked(&b_id), Some(LinkState::Direct | LinkState::Relay))
    })
    .await;
    let found: SearchReply =
        a.local.call::<SearchThreads>(SearchParams { query: "zebra crossing".into(), limit: 20 }).await.unwrap();
    assert_eq!(found.away, ["Bravo"]);
    assert!(found.hits.iter().any(|h| h.thread_id == tid && h.entry_id.is_none()), "{:?}", found.hits);
    // A word not in the title finds nothing of Bravo's.
    let none: SearchReply =
        a.local.call::<SearchThreads>(SearchParams { query: "giraffe".into(), limit: 20 }).await.unwrap();
    assert!(none.hits.is_empty());
    a.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn first_message_carries_its_local_attachment_to_the_chosen_computer() {
    let tmp = TempDir::new("create-set-attachment");
    let (mut a, mut b) = (Computer::new(&tmp, "Alpha").await, Computer::new(&tmp, "Bravo").await);
    b.join(&a).await;
    until("both linked", || linked(&a, &b) && linked(&b, &a)).await;
    let bravo = b.engine().set_computers()[0].member.machine.clone().unwrap();
    let path = tmp.path().join("image.png");
    let bytes = b"first message attachment";
    std::fs::write(&path, bytes).unwrap();
    let file = a
        .local
        .call::<AttachmentFromPath>(AttachmentFromPathParams { path: path.to_string_lossy().into_owned() })
        .await
        .unwrap()
        .attachment;
    let made = a
        .local
        .call_value(
            ThreadCreate::NAME,
            json!({
                "agentId": "fake", "access": "fullAccess", "text": "look", "machineId": bravo, "attachments": [file.id]
            }),
        )
        .await
        .unwrap();
    let thread = b.local.open_thread(made["threadId"].as_str().unwrap()).await.unwrap();
    let Entry::User(user) = &thread.entries[0] else { panic!("expected first message") };
    let files = user.attachments.as_ref().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].name, "image.png");
    let read = b
        .local
        .call::<AttachmentRead>(AttachmentReadParams { id: files[0].id.clone(), from: 0, limit: 1024 })
        .await
        .unwrap();
    assert_eq!(lumen_engine::util::b64_decode(&read.data).unwrap(), bytes);

    // Reply from Alpha to Bravo's agent with two new attachments. The quote
    // references the old image, but only the new files travel with this send.
    let tid = made["threadId"].as_str().unwrap();
    if thread.shell.run != RunState::Idle {
        b.ev.until_run_ends(tid).await;
    }
    let first = b.local.open_thread(tid).await.unwrap();
    let Entry::Agent(agent) = first.entries.last().unwrap() else { panic!("missing reply") };
    let text = format!("Compare (image 1 png)\n\n> In reply to Fake [entry {}]\n> Image: out/flow.png", agent.id);
    let mut ids = Vec::new();
    let uploads: [(&str, &[u8]); 2] = [("image.png", b"second image"), ("notes.txt", b"some notes")];
    for (name, data) in uploads {
        let path = tmp.path().join(name);
        std::fs::write(&path, data).unwrap();
        let uploaded = a
            .local
            .call::<AttachmentFromPath>(AttachmentFromPathParams { path: path.to_string_lossy().into_owned() })
            .await
            .unwrap();
        ids.push(uploaded.attachment.id);
    }
    let payload = json!({"id":tid, "text":text, "attachments":ids, "sendId":"reply-attachment-001"});
    for _ in 0..2 {
        a.local.call_value(ThreadSend::NAME, payload.clone()).await.unwrap();
    }
    b.ev.until_run_ends(tid).await;
    let result = b.local.open_thread(tid).await.unwrap();
    let sent: Vec<_> = result
        .entries
        .iter()
        .filter_map(|e| match e {
            Entry::User(u) if u.text == text => Some(u),
            _ => None,
        })
        .collect();
    assert_eq!(sent.len(), 1);
    let attached = sent[0].attachments.as_ref().unwrap();
    assert_eq!(attached.len(), 2);
    for (file, (name, data)) in attached.iter().zip(uploads) {
        assert_eq!(file.name, name);
        let read = b
            .local
            .call::<AttachmentRead>(AttachmentReadParams { id: file.id.clone(), from: 0, limit: 1024 })
            .await
            .unwrap();
        assert_eq!(lumen_engine::util::b64_decode(&read.data).unwrap(), data);
    }
    let Entry::Agent(echo) = result.entries.last().unwrap() else { panic!("missing echo") };
    assert!(echo.text.contains(&text));
    assert!(echo.text.contains("Attached: image.png, notes.txt."));
    b.stop().await;
    a.stop().await;
}
