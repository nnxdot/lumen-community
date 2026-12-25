//! CRYPTO.md "Links", two computers of a set: their link is post-quantum and each one's row says so; once it has
//! been, a classic link from the other is refused and the row says that, until it links post-quantum again. A test
//! of its own, since an older build's dialling is stood in for by a switch for the whole process.

mod common;

use std::time::Duration;

use common::*;
use lumen_client::{Client, Options, PairLink};
use lumen_engine::{Running, set::LinkState};
use lumen_proto::*;

struct Computer {
    running: Running,
    local: Client,
}

async fn computer(tmp: &TempDir, name: &str) -> Computer {
    let home = tmp.path().join(name);
    let mut cfg = config(&home, None);
    cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    cfg.remote_port = Some(0);
    let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
    let opts = Options { home: Some(home), client_name: "test".into(), ..Options::default() };
    let (local, _snap, _rx) = Client::connect(opts).await.expect("client connects");
    Computer { running, local }
}

impl Computer {
    fn me(&self) -> String {
        self.running.engine.set_me().unwrap().member_id
    }
    fn linked(&self, other: &Computer) -> bool {
        matches!(self.running.engine.set_linked(&other.me()), Some(LinkState::Direct | LinkState::Relay))
    }
    async fn row(&self, other: &Computer) -> SetMember {
        let st = self.local.call::<SetGet>(Empty {}).await.unwrap();
        st.members.into_iter().find(|m| m.id == other.me()).expect("in the set")
    }
}

async fn until(what: &str, mut f: impl AsyncFnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while !f().await {
        assert!(tokio::time::Instant::now() < deadline, "timed out waiting for: {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_set_link_is_post_quantum_and_a_classic_one_after_it_is_refused() {
    lumen_engine::set::link::set_test_timing(2_000, 100, 500);
    let tmp = TempDir::new("pq-set");
    let a = computer(&tmp, "Alpha").await;
    let b = computer(&tmp, "Bravo").await;
    let st: RemoteState = a.local.call::<RemotePairStart>(Empty {}).await.unwrap();
    let mut link = PairLink::parse(&st.pairing.as_ref().unwrap().link).unwrap();
    link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
    b.local.call::<SetJoin>(SetJoinParams { link: link.to_link() }).await.expect("Bravo joins");
    until("linked", async || a.linked(&b) && b.linked(&a)).await;
    // Each says the other's link is post-quantum, and remembers it was.
    until("Alpha's row for Bravo", async || {
        let r = a.row(&b).await;
        r.pq == Some(true) && r.pq_seen
    })
    .await;
    until("Bravo's row for Alpha", async || {
        let r = b.row(&a).await;
        r.pq == Some(true) && r.pq_seen
    })
    .await;
    // Now both dial as an older build did (classic only) and the links drop: every new link is classic, and refused
    // by whichever side takes it. The rows say so.
    lumen_engine::set::link::set_test_classic(true);
    a.running.engine.set_test_drop_links();
    b.running.engine.set_test_drop_links();
    until("the refusal shown", async || {
        let (ra, rb) = (a.row(&b).await, b.row(&a).await);
        (ra.pq_refused_at.is_some() || rb.pq_refused_at.is_some()) && ra.pq.is_none() && rb.pq.is_none()
    })
    .await;
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    assert!(!a.linked(&b) && !b.linked(&a), "no classic link came up");
    // Updated again: post-quantum, linked, and the note goes.
    lumen_engine::set::link::set_test_classic(false);
    until("linked post-quantum again", async || {
        let (ra, rb) = (a.row(&b).await, b.row(&a).await);
        a.linked(&b) && ra.pq == Some(true) && rb.pq == Some(true) && ra.pq_refused_at.is_none()
    })
    .await;
}
