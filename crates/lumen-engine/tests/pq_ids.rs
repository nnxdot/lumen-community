//! R20-PQ-IDS (docs/CRYPTO.md, "Identities"): post-quantum keys beside every member key, with real engines on
//! loopback and phones as `lumen-client` stand-ins. An engine from before round 20 is stood in for by
//! `Config::test_before_pq` (no key, no proofs sent or checked, what it hears kept as an older engine keeps it); an
//! old phone by a client with no post-quantum key. Nothing leaves 127.0.0.1.

mod common;

use std::{path::PathBuf, sync::Arc, time::Duration};

use common::*;
use lumen_client::{Client, ClientEvent, Error, Options, PairLink, RemotePq, RemoteTarget, Target, join::MemberKey, pq::PqKey};
use lumen_engine::{Running, set::LinkState};
use lumen_proto::*;

fn fast() {
    lumen_engine::set::link::set_test_timing(2_000, 100, 1_000);
}

struct Computer {
    name: String,
    home: PathBuf,
    running: Option<Running>,
    local: Client,
}

async fn start_engine(home: &std::path::Path, before_pq: bool) -> Running {
    let mut cfg = config(home, None);
    cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    cfg.remote_port = Some(0);
    cfg.test_before_pq = before_pq;
    lumen_engine::start(cfg, Some(0)).await.expect("engine starts")
}

async fn local_client(home: &std::path::Path) -> Client {
    let opts = Options { home: Some(home.to_path_buf()), client_name: "test".into(), ..Options::default() };
    Client::connect(opts).await.expect("client connects").0
}

impl Computer {
    async fn new(tmp: &TempDir, name: &str, before_pq: bool) -> Computer {
        let home = tmp.path().join(name);
        let running = start_engine(&home, before_pq).await;
        let local = local_client(&home).await;
        let _: SettingsReply = local
            .call::<SettingsSet>(serde_json::from_value(serde_json::json!({ "machineName": name })).unwrap())
            .await
            .unwrap();
        Computer { name: name.into(), home, running: Some(running), local }
    }
    fn engine(&self) -> &Arc<lumen_engine::Engine> {
        &self.running.as_ref().unwrap().engine
    }
    fn me(&self) -> String {
        self.engine().set_me().unwrap().member_id
    }
    async fn set(&self) -> SetState {
        self.local.call::<SetGet>(Empty {}).await.unwrap()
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
    async fn restart(&mut self, before_pq: bool) {
        self.running = Some(start_engine(&self.home, before_pq).await);
        self.local = local_client(&self.home).await;
    }
    /// The statements in `set.json`, as kept on disk.
    fn statements(&self) -> Vec<Statement> {
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(self.home.join("set.json")).unwrap()).unwrap();
        serde_json::from_value(v["statements"].clone()).unwrap()
    }
    /// A member's post-quantum key, as this computer's list has it.
    fn pq_of(&self, id: &str) -> Option<String> {
        let c = self.engine().set_computers().into_iter().find(|c| c.member.id == id).map(|c| c.member);
        let d = self.engine().set_devices().into_iter().find(|m| m.id == id);
        c.or(d).and_then(|m| m.pq)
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

async fn all_linked(cs: &[&Computer]) {
    for a in cs {
        for b in cs {
            if a.name != b.name {
                until(&format!("{} linked with {}", a.name, b.name), || linked(a, b)).await;
            }
        }
    }
}

fn phone_opts(pq: Option<Arc<PqKey>>) -> Options {
    Options {
        client_name: "phone".into(),
        retry_first: Duration::from_millis(100),
        retry_most: Duration::from_millis(400),
        target: Target::Remote(RemoteTarget {
            addresses: vec![],
            fingerprint: [0; 32],
            token: String::new(),
            relay: None,
            pq: RemotePq { key: pq, engine: None },
        }),
        ..Options::default()
    }
}

async fn pair(link: PairLink, pq: Option<Arc<PqKey>>) -> Result<(Client, lumen_client::Paired), Error> {
    let dev = DeviceHello { name: "Sam's Fold".into(), os: DeviceOs::Android };
    Client::pair_with(link, dev, phone_opts(pq)).await.map(|(c, p, _, _)| (c, p))
}

/// Connects with `target` and says how the first try went: connected, or the engine's error.
async fn try_connect(target: RemoteTarget) -> Result<Client, Error> {
    let (c, mut rx) = Client::start(Options { target: Target::Remote(target), ..phone_opts(None) });
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        match tokio::time::timeout_at(deadline, rx.recv()).await {
            Ok(Some(ClientEvent::Reconnected(_))) => return Ok(c),
            Ok(Some(ClientEvent::Unreachable(e))) => {
                c.close();
                return Err(e);
            }
            Ok(Some(ClientEvent::Refused)) => {
                c.close();
                return Err(Error::Refused);
            }
            Ok(Some(_)) => continue,
            _ => {
                c.close();
                return Err(Error::Disconnected);
            }
        }
    }
}

fn is_pq_refusal(e: &Error) -> bool {
    matches!(e, Error::Api { code: ErrorCode::Conflict, message } if message.contains("post-quantum"))
}

fn the_key() -> Arc<PqKey> {
    Arc::new(PqKey::make().0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_new_computers_sign_with_both_keys_and_link_with_both_proofs() {
    fast();
    let tmp = TempDir::new("pqids");
    let a = Computer::new(&tmp, "alpha", false).await;
    let b = Computer::new(&tmp, "beta", false).await;
    b.join(&a).await;
    all_linked(&[&a, &b]).await;
    // Each knows the other's post-quantum key, from its own pqkey statement.
    until("both pq keys known on both", || a.pq_of(&b.me()).is_some() && b.pq_of(&a.me()).is_some()).await;
    assert_eq!(a.pq_of(&a.me()), b.pq_of(&a.me()));
    let list = a.statements();
    let pqkeys: Vec<&Statement> = list.iter().filter(|s| s.kind == StatementKind::PqKey).collect();
    assert_eq!(pqkeys.len(), 2, "one pqkey each");
    // Every statement signed since a computer's pqkey carries both signatures; those before are in its keep.
    for s in &list {
        let kept = pqkeys.iter().any(|k| k.by == s.by && k.keep.contains(&lumen_client::join::statement_id(s)));
        assert!(!s.pqsig.is_empty() || kept, "{:?} by {} has no pqsig and was not kept", s.kind, s.by);
    }
    // A rename travels and is taken (dual-signed).
    let _: SettingsReply = b
        .local
        .call::<SettingsSet>(serde_json::from_value(serde_json::json!({ "machineName": "beta two" })).unwrap())
        .await
        .unwrap();
    until("the rename reached alpha", || {
        a.engine().set_computers().iter().any(|c| c.member.id == b.me() && c.member.name == "beta two")
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_computer_with_a_key_that_comes_back_without_its_proof_is_not_linked() {
    fast();
    let tmp = TempDir::new("pqids");
    let a = Computer::new(&tmp, "alpha", false).await;
    let mut b = Computer::new(&tmp, "beta", false).await;
    b.join(&a).await;
    all_linked(&[&a, &b]).await;
    until("beta's pq key known on alpha", || a.pq_of(&b.me()).is_some()).await;
    let b_id = b.me();
    // beta comes back as an engine that sends no post-quantum proof (its key file unread, or an old build put back).
    b.stop().await;
    b.restart(true).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(!linked(&a, &b), "no link without beta's pq proof");
    match a.engine().set_linked(&b_id) {
        Some(LinkState::Unreachable { why, .. }) => assert!(why.contains("post-quantum"), "{why}"),
        other => panic!("alpha says {other:?}"),
    }
    // Still in alpha's list: nothing removed it; it is only not taken without its proof.
    assert!(a.set().await.members.iter().any(|m| m.id == b_id));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mixed_new_and_old_computers_in_one_set_keep_syncing() {
    fast();
    let tmp = TempDir::new("pqids");
    let a = Computer::new(&tmp, "alpha", false).await;
    let old = Computer::new(&tmp, "olden", true).await;
    let b = Computer::new(&tmp, "beta", false).await;
    old.join(&a).await;
    b.join(&a).await;
    all_linked(&[&a, &old, &b]).await;
    // The old computer has no pq key, and keeps none of the others' (it reads a pqkey as unknown).
    assert!(a.pq_of(&old.me()).is_none() && b.pq_of(&old.me()).is_none());
    until("beta and alpha know each other's pq keys", || a.pq_of(&b.me()).is_some() && b.pq_of(&a.me()).is_some())
        .await;
    assert!(old.pq_of(&a.me()).is_none());
    assert!(old.statements().iter().all(|s| s.kind != StatementKind::PqKey && s.pqsig.is_empty()));
    // A phone paired on alpha (dual-signed add) is a member on all three.
    let (phone, paired) = pair(a.code().await, None).await.expect("pairs");
    phone.close();
    let id = paired.device_id.clone();
    for c in [&a, &old, &b] {
        until(&format!("the phone is a member on {}", c.name), || c.engine().set_devices().iter().any(|m| m.id == id))
            .await;
    }
    // The old computer renames itself (Ed25519 alone): the new ones take it.
    let _: SettingsReply = old
        .local
        .call::<SettingsSet>(serde_json::from_value(serde_json::json!({ "machineName": "olden two" })).unwrap())
        .await
        .unwrap();
    for c in [&a, &b] {
        until(&format!("the old one's rename on {}", c.name), || {
            c.engine().set_computers().iter().any(|m| m.member.id == old.me() && m.member.name == "olden two")
        })
        .await;
    }
    // A removal made on the old computer reaches the new ones; one made on a new one reaches the old one.
    old.local.call::<DeviceRemove>(IdParams { id: id.clone() }).await.unwrap();
    for c in [&a, &old, &b] {
        until(&format!("the phone removed on {}", c.name), || !c.engine().set_devices().iter().any(|m| m.id == id))
            .await;
    }
    let (phone2, paired2) = pair(b.code().await, None).await.expect("pairs on beta");
    phone2.close();
    let id2 = paired2.device_id.clone();
    until("phone 2 on the old one", || old.engine().set_devices().iter().any(|m| m.id == id2)).await;
    b.local.call::<DeviceRemove>(IdParams { id: id2.clone() }).await.unwrap();
    for c in [&a, &old, &b] {
        until(&format!("phone 2 removed on {}", c.name), || !c.engine().set_devices().iter().any(|m| m.id == id2))
            .await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_phone_pairs_with_p_and_proves_its_key_and_its_token_alone_is_refused() {
    let tmp = TempDir::new("pqids");
    let a = Computer::new(&tmp, "alpha", false).await;
    let link = a.code().await;
    let engine_fp = link.pq.expect("the link carries p=");
    let key = the_key();
    let (phone, paired) = pair(link, Some(key.clone())).await.expect("pairs");
    phone.close();
    assert_eq!(paired.target.pq.engine, Some(engine_fp), "the engine proved the key the link named");
    // The phone connects again with its token and its proof.
    try_connect(paired.target.clone()).await.expect("connects").close();
    // The token alone (copied off the phone, say) is refused, and not as `removed`.
    let bare = RemoteTarget { pq: RemotePq::default(), ..paired.target.clone() };
    let e = try_connect(bare).await.err().expect("refused");
    assert!(is_pq_refusal(&e), "{e:?}");
    // The token with another key's proof: refused.
    let other = RemoteTarget { pq: RemotePq { key: Some(the_key()), engine: None }, ..paired.target.clone() };
    assert!(is_pq_refusal(&try_connect(other).await.err().expect("refused")));
    // A link whose p= names another key: the phone refuses the computer (it is not the one the code named).
    let mut wrong = a.code().await;
    wrong.pq = Some([9; 32]);
    assert!(matches!(pair(wrong, Some(the_key())).await.err(), Some(Error::WrongCertificate)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_old_phone_still_pairs_and_connects() {
    let tmp = TempDir::new("pqids");
    let a = Computer::new(&tmp, "alpha", false).await;
    // An old phone: no key of its own, and it reads no p= (a link without it is the same to it).
    let mut link = a.code().await;
    link.pq = None;
    let (phone, paired) = pair(link, None).await.expect("an old phone pairs");
    phone.close();
    let mut t = paired.target.clone();
    t.pq = RemotePq::default();
    for _ in 0..2 {
        try_connect(t.clone()).await.expect("an old phone connects").close();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_existing_pairing_upgrades_on_reconnect_and_then_needs_the_proof() {
    let tmp = TempDir::new("pqids");
    let a = Computer::new(&tmp, "alpha", false).await;
    let mut link = a.code().await;
    link.pq = None;
    let (phone, paired) = pair(link, None).await.expect("paired before round 20");
    phone.close();
    let before = RemoteTarget { pq: RemotePq::default(), ..paired.target.clone() };
    // Both update: the phone makes its key and connects with it; it learns the engine's, the engine keeps the phone's.
    let key = the_key();
    let up = RemoteTarget { pq: RemotePq { key: Some(key.clone()), engine: None }, ..before.clone() };
    let c = try_connect(up.clone()).await.expect("the first connection after both updated");
    let learned = match c.target() {
        Target::Remote(t) => t.pq.engine,
        Target::Local => None,
    };
    c.close();
    let fp = learned.expect("the phone learned the engine's pq key");
    assert_eq!(Some(fp), a.code().await.pq, "the key the engine's codes name");
    // From then on: the proof is needed.
    let e = try_connect(before.clone()).await.err().expect("the token alone is refused now");
    assert!(is_pq_refusal(&e), "{e:?}");
    let other = RemoteTarget { pq: RemotePq { key: Some(the_key()), engine: None }, ..before.clone() };
    assert!(is_pq_refusal(&try_connect(other).await.err().expect("another key is refused")));
    // And it still works with it, the engine's key pinned on the phone's side too.
    let pinned = RemoteTarget { pq: RemotePq { key: Some(key), engine: Some(fp) }, ..before.clone() };
    try_connect(pinned.clone()).await.expect("connects with both").close();
    // A phone that pinned a key the engine does not prove drops the connection.
    let mut bad = pinned;
    bad.pq.engine = Some([1; 32]);
    assert!(matches!(try_connect(bad).await.err(), Some(Error::WrongCertificate)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_member_phones_pq_key_goes_into_the_set_and_another_computer_then_needs_its_proof() {
    fast();
    let tmp = TempDir::new("pqids");
    let a = Computer::new(&tmp, "alpha", false).await;
    let b = Computer::new(&tmp, "beta", false).await;
    b.join(&a).await;
    all_linked(&[&a, &b]).await;
    let key = the_key();
    let (phone, paired) = pair(a.code().await, Some(key.clone())).await.expect("pairs");
    let id = paired.device_id.clone();
    // Its shell's steps: the member key (`set.key`), then the pq key (`set.pqkey`: a draft, signed with both, back).
    let mk = MemberKey::make();
    phone.call::<SetKey>(SetKeyParams { key: mk.public_b64() }).await.unwrap();
    let draft = phone
        .call::<SetPqKey>(SetPqKeyParams { key: key.public_b64(), statement: None })
        .await
        .unwrap()
        .statement
        .expect("a draft");
    // A draft altered to name something else is not signed by the phone.
    let mut odd = draft.clone();
    odd.member.token_hash = Some("ab".into());
    assert!(mk.sign_pqkey(odd, &id, &key).is_err());
    let signed = mk.sign_pqkey(draft.clone(), &id, &key).unwrap();
    // A pqkey whose ML-DSA signature is broken is refused.
    let mut broken = signed.clone();
    broken.pqsig = the_key().sign_b64(lumen_client::pq::CTX_STATEMENT, &statement_signed_bytes(&broken));
    assert!(phone.call::<SetPqKey>(SetPqKeyParams { key: key.public_b64(), statement: Some(broken) }).await.is_err());
    phone.call::<SetPqKey>(SetPqKeyParams { key: key.public_b64(), statement: Some(signed) }).await.unwrap();
    assert_eq!(a.pq_of(&id), Some(key.public_b64()));
    until("beta has the phone's pq key", || b.pq_of(&id) == Some(key.public_b64())).await;
    // Once is enough: a second is refused.
    assert!(phone.call::<SetPqKey>(SetPqKeyParams { key: key.public_b64(), statement: None }).await.is_err());
    phone.close();
    // The phone reaches beta with the same token: its proof is needed there too.
    let set = b.set().await;
    let me = set.members.iter().find(|m| m.is_self).unwrap();
    let reach = me.reach.clone().unwrap();
    let fp = lumen_proto::link::b64url_decode(&reach.fingerprint).unwrap();
    let at_b = RemoteTarget {
        addresses: reach.addresses,
        fingerprint: fp.try_into().unwrap(),
        token: paired.target.token.clone(),
        relay: None,
        pq: RemotePq { key: Some(key.clone()), engine: None },
    };
    try_connect(at_b.clone()).await.expect("the phone connects to beta with its proof").close();
    let bare = RemoteTarget { pq: RemotePq::default(), ..at_b };
    assert!(is_pq_refusal(&try_connect(bare).await.err().expect("its token alone is refused on beta")));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_phone_and_an_old_computer() {
    let tmp = TempDir::new("pqids");
    let old = Computer::new(&tmp, "olden", true).await;
    let link = old.code().await;
    assert!(link.pq.is_none(), "an old computer's code has no p=");
    let key = the_key();
    let (phone, paired) = pair(link, Some(key.clone())).await.expect("a new phone pairs with an old computer");
    phone.close();
    assert!(paired.target.pq.engine.is_none(), "nothing to learn from an old computer");
    try_connect(paired.target.clone()).await.expect("and connects").close();
    // Its pqkey is not taken there (an old engine has no set.pqkey): the phone goes on with its token.
    let c = try_connect(paired.target.clone()).await.unwrap();
    assert!(c.call::<SetPqKey>(SetPqKeyParams { key: key.public_b64(), statement: None }).await.is_err());
    c.close();
}
