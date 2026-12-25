//! Other devices (docs/REMOTE.md), through `lumen-client`: the remote listener on 127.0.0.1 with port 0 in a temp
//! data folder, pairing by code, device tokens, local-only methods, removal, the listener turned off and on, and
//! the same events for a device as for a local client.

mod common;

use std::{
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
    time::Duration,
};

use common::*;
use futures_util::{SinkExt, StreamExt};
use lumen_client::{Client, ClientEvent, Error, Options, PairLink, RemoteTarget, Target, remote};
use lumen_engine::{Running, util::Clock};
use lumen_proto::{link::b64url_decode, *};
use tokio_tungstenite::tungstenite::Message;

/// An engine with the remote listener on loopback, port 0, and a clock the test moves.
struct Remote {
    h: Harness,
    offset: Arc<AtomicI64>,
    local: Client,
    local_ev: Events,
}

async fn remote_engine(home: &std::path::Path, offset: Arc<AtomicI64>) -> Running {
    let mut cfg = config(home, None);
    cfg.clock = Clock::new(move || lumen_engine::util::now_ms() + offset.load(Ordering::SeqCst));
    cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    cfg.remote_port = Some(0);
    lumen_engine::start(cfg, Some(0)).await.expect("engine starts")
}

impl Remote {
    async fn new() -> Remote {
        let tmp = TempDir::new("remote");
        let offset = Arc::new(AtomicI64::new(0));
        let running = remote_engine(&tmp.path().join("home"), offset.clone()).await;
        let h = Harness { tmp, running: Some(running) };
        let (local, _snap, local_ev) = h.client().await;
        Remote { h, offset, local, local_ev }
    }

    async fn pair_start(&self) -> RemoteState {
        self.local.call::<RemotePairStart>(Empty {}).await.unwrap()
    }

    /// The waiting code's link, with the loopback address in place of the computer's own.
    async fn link(&self) -> PairLink {
        let st = self.pair_start().await;
        self.link_of(&st)
    }

    fn link_of(&self, st: &RemoteState) -> PairLink {
        let mut link = PairLink::parse(&st.pairing.as_ref().expect("a code waits").link).unwrap();
        link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
        link
    }

    async fn pair(&self, link: PairLink) -> Result<(Client, lumen_client::Paired, Snapshot, Events), Error> {
        let dev = DeviceHello { name: "Sam's Fold".into(), os: DeviceOs::Android };
        let (c, p, s, rx) = Client::pair_with(link, dev, device_opts()).await?;
        Ok((c, p, s, Events(rx)))
    }

    async fn remote_get(&self) -> RemoteState {
        self.local.call::<RemoteGet>(Empty {}).await.unwrap()
    }
}

fn device_opts() -> Options {
    Options {
        client_name: "phone".into(),
        retry_first: Duration::from_millis(100),
        retry_most: Duration::from_millis(400),
        ..Options::default()
    }
}

fn device_client(target: RemoteTarget) -> (Client, Events) {
    let (c, rx) = Client::start(Options { target: Target::Remote(target), ..device_opts() });
    (c, Events(rx))
}

/// A raw socket to the remote listener, trusted by fingerprint, for frames lumen-client would never send.
async fn raw(st: &RemoteState, fingerprint: [u8; 32]) -> remote::Socket {
    remote::open_one(&format!("127.0.0.1:{}", st.port.unwrap()), fingerprint).await.unwrap().0
}

async fn send_recv(ws: &mut remote::Socket, frame: &str) -> String {
    ws.send(Message::Text(frame.into())).await.unwrap();
    loop {
        match tokio::time::timeout(Duration::from_secs(10), ws.next()).await.expect("an answer") {
            Some(Ok(Message::Text(t))) => return t.to_string(),
            Some(Ok(_)) => continue,
            other => panic!("no answer: {other:?}"),
        }
    }
}

async fn closes(ws: &mut remote::Socket) -> bool {
    closes_within(ws, Duration::from_secs(10)).await
}

async fn closes_within(ws: &mut remote::Socket, limit: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + limit;
    loop {
        match tokio::time::timeout_at(deadline, ws.next()).await {
            Err(_) => return false,
            Ok(None) | Ok(Some(Err(_))) | Ok(Some(Ok(Message::Close(_)))) => return true,
            Ok(Some(Ok(_))) => continue,
        }
    }
}

fn is_unauthorized(e: &Error) -> bool {
    matches!(e, Error::Api { code: ErrorCode::Unauthorized, .. })
}

async fn until_reconnected(ev: &mut Events) {
    ev.until_any(|e| matches!(e, ClientEvent::Reconnected(_))).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn off_by_default_and_the_feature() {
    let r = Remote::new().await;
    let st = r.remote_get().await;
    assert!(!st.enabled && st.port.is_none() && st.addresses.is_empty() && st.devices.is_empty());
    assert!(st.pairing.is_none());
    let hello = r.local.call::<Hello>(HelloParams {
        token: lumen_client::engine_file(Some(&r.h.home())).unwrap().token,
        client: ClientInfo { name: "t".into(), version: "1".into() },
        pq: None,
        rotate: false,
    });
    assert!(hello.await.unwrap().engine.features.contains(&"remote".to_string()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn guest_code_replacement_cancellation_expiry_and_regular_pairing() {
    let r = Remote::new().await;
    let guest = r.local.call::<RemotePairGuest>(Default::default()).await.unwrap();
    let code = guest.pairing.as_ref().unwrap();
    assert!(code.guest && code.thread_id.is_none());
    assert_eq!(r.remote_get().await.pairing.as_ref(), Some(code));
    r.local.call::<RemotePairCancel>(Empty {}).await.unwrap();
    assert!(!r.local.call::<SetGet>(Empty {}).await.unwrap().guest_code);
    assert!(is_unauthorized(&r.pair(r.link_of(&guest)).await.err().unwrap()));

    let expired = r.local.call::<RemotePairGuest>(Default::default()).await.unwrap();
    r.offset.fetch_add(10 * 60 * 1000 + 1, Ordering::SeqCst);
    assert!(is_unauthorized(&r.pair(r.link_of(&expired)).await.err().unwrap()));
    assert!(!r.local.call::<SetGet>(Empty {}).await.unwrap().guest_code);

    let old = r.local.call::<RemotePairGuest>(Default::default()).await.unwrap();
    let regular = r.pair_start().await;
    let json = serde_json::to_value(regular.pairing.as_ref().unwrap()).unwrap();
    assert!(json.get("guest").is_none() && json.get("threadId").is_none());
    assert!(!r.local.call::<SetGet>(Empty {}).await.unwrap().guest_code);
    assert!(is_unauthorized(&r.pair(r.link_of(&old)).await.err().unwrap()));
    let (member, _, snap, _) = r.pair(r.link_of(&regular)).await.unwrap();
    assert!(snap.guest.is_none());
    assert!(member.call::<SetGet>(Empty {}).await.is_ok());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn deleted_or_hidden_threads_cannot_be_shared() {
    let mut r = Remote::new().await;
    let bot = r.local.call::<BotsGet>(BotsGetParams::default()).await.unwrap().bots.remove(0);
    let hidden = RemotePairGuestParams { thread_id: Some(bot.thread_id) };
    assert!(r.local.call::<RemotePairGuest>(hidden).await.is_err());
    let id = r.local.create_thread(create(None, Access::Auto, "hello")).await.unwrap();
    r.local_ev.until_run_ends(&id).await;
    let scope = RemotePairGuestParams { thread_id: Some(id.clone()) };
    let state = r.local.call::<RemotePairGuest>(scope).await.unwrap();
    r.local.call::<ThreadDelete>(IdParams { id }).await.unwrap();
    assert!(is_unauthorized(&r.pair(r.link_of(&state)).await.err().unwrap()));
    assert!(r.remote_get().await.pairing.is_none());
    assert!(r.local.call::<SetGet>(Empty {}).await.unwrap().guests.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pairing_works_and_the_device_is_listed() {
    let mut r = Remote::new().await;
    let st = r.pair_start().await;
    assert!(st.enabled);
    let pairing = st.pairing.clone().unwrap();
    // The link as REMOTE.md writes it.
    let link = PairLink::parse(&pairing.link).unwrap();
    assert!(pairing.link.starts_with("lumen-community://pair?v=1&a="));
    assert!(link.addresses.len() <= 6 && !link.addresses.is_empty());
    assert!(link.addresses.iter().all(|a| a.ends_with(&format!(":{}", st.port.unwrap()))));
    assert_eq!(link.code.len(), 26);
    let f = pairing.link.split("&f=").nth(1).unwrap().split('&').next().unwrap();
    assert_eq!(f.len(), 43);
    assert_eq!(b64url_decode(f).unwrap().len(), 32);
    assert!(pairing.expires_at - lumen_engine::util::now_ms() <= 10 * 60 * 1000);
    // The certificate's files are the user's only.
    for f in ["remote-cert.der", "remote-key.der"] {
        assert_private(&r.h.home().join(f));
    }

    let (dev, paired, snap, mut dev_ev) = r.pair(r.link_of(&st)).await.unwrap();
    assert_eq!(paired.target.token.len(), 43);
    assert_eq!(b64url_decode(&paired.target.token).unwrap().len(), 32);
    assert_eq!(paired.machine_name, snap.machines[0].name);
    assert!(snap.machines[0].is_self);
    // The engine keeps only the token's hash.
    let db = std::fs::read(r.h.home().join("lumen-next.db")).unwrap_or_default();
    let wal = std::fs::read(r.h.home().join("lumen-next.db-wal")).unwrap_or_default();
    let needle = paired.target.token.as_bytes();
    assert!(!db.windows(needle.len()).any(|w| w == needle) && !wal.windows(needle.len()).any(|w| w == needle));

    // The local app hears of it, the code is gone, and the device is online.
    let evs = r.local_ev.until(|e| matches!(e, Event::Remote(x) if x.remote.devices.iter().any(|d| d.online))).await;
    assert!(evs.iter().any(|e| matches!(e, Event::Remote(_))));
    let st = r.remote_get().await;
    assert!(st.pairing.is_none());
    let d = &st.devices[0];
    assert_eq!((d.id.as_str(), d.name.as_str(), d.os), (paired.device_id.as_str(), "Sam's Fold", DeviceOs::Android));
    assert!(d.online && d.last_seen_at.is_some());
    // The device never gets the remote event.
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(!dev_ev.drain().iter().any(|e| matches!(e, Event::Remote(_))));

    // It goes: offline, last seen kept. It comes back with the saved data alone.
    dev.close();
    r.local_ev.until(|e| matches!(e, Event::Remote(x) if x.remote.devices.iter().all(|d| !d.online))).await;
    let seen = r.remote_get().await.devices[0].last_seen_at.unwrap();
    r.offset.fetch_add(5_000, Ordering::SeqCst);
    let (again, mut ev) = device_client(paired.target.clone());
    until_reconnected(&mut ev).await;
    let st = r.remote_get().await;
    assert!(st.devices[0].online && st.devices[0].last_seen_at.unwrap() >= seen + 5_000);
    // device.update renames it.
    r.local
        .call::<DeviceUpdate>(DeviceUpdateParams { id: paired.device_id.clone(), name: "Fold".into() })
        .await
        .unwrap();
    assert_eq!(r.remote_get().await.devices[0].name, "Fold");
    again.close();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wrong_used_expired_and_replaced_codes() {
    let mut r = Remote::new().await;
    // Wrong.
    let mut link = r.link().await;
    let right = link.code.clone();
    link.code = "A".repeat(26);
    assert!(is_unauthorized(&r.pair(link.clone()).await.err().unwrap()));
    // Used: the right code works once.
    link.code = right;
    r.pair(link.clone()).await.unwrap();
    assert!(is_unauthorized(&r.pair(link.clone()).await.err().unwrap()));
    // Expired: ten minutes later it is refused (the clock is moved, nothing waits).
    let link = r.link().await;
    r.offset.fetch_add(10 * 60 * 1000 + 1, Ordering::SeqCst);
    assert!(is_unauthorized(&r.pair(link).await.err().unwrap()));
    assert!(r.remote_get().await.pairing.is_none());
    // Only the newest code is valid.
    let old = r.link().await;
    let new = r.link().await;
    assert_ne!(old.code, new.code);
    assert!(is_unauthorized(&r.pair(old).await.err().unwrap()));
    r.pair(new).await.unwrap();
    // A cancelled code is refused, and its timer is gone.
    let link = r.link().await;
    assert!(r.h.engine().engine.remote_timer_alive());
    let st = r.local.call::<RemotePairCancel>(Empty {}).await.unwrap();
    assert!(st.pairing.is_none());
    assert!(!r.h.engine().engine.remote_timer_alive());
    assert!(is_unauthorized(&r.pair(link).await.err().unwrap()));
    assert_eq!(r.remote_get().await.devices.len(), 2);
    r.local_ev.drain();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn five_wrong_tries_void_the_code() {
    let r = Remote::new().await;
    let link = r.link().await;
    for _ in 0..5 {
        let mut wrong = link.clone();
        wrong.code = "B".repeat(26);
        assert!(is_unauthorized(&r.pair(wrong).await.err().unwrap()));
    }
    assert!(r.remote_get().await.pairing.is_none());
    assert!(!r.h.engine().engine.remote_timer_alive());
    assert!(is_unauthorized(&r.pair(link).await.err().unwrap()));
    assert!(r.remote_get().await.devices.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_wrong_fingerprint_is_refused_by_the_client() {
    let r = Remote::new().await;
    let mut link = r.link().await;
    link.fingerprint[0] ^= 1;
    assert_eq!(r.pair(link.clone()).await.err().unwrap(), Error::WrongCertificate);
    // The code was never sent: it still works with the right fingerprint.
    link.fingerprint[0] ^= 1;
    assert!(r.remote_get().await.pairing.is_some());
    r.pair(link).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tokens_stay_on_their_own_listener() {
    let r = Remote::new().await;
    let st = r.pair_start().await;
    let link = r.link_of(&st);
    let fp = link.fingerprint;
    let (_d, paired, _s, _e) = r.pair(link).await.unwrap();
    let local_token = lumen_client::engine_file(Some(&r.h.home())).unwrap().token;
    let hello = |t: &str| {
        format!(r#"{{"id":1,"method":"hello","params":{{"token":"{t}","client":{{"name":"x","version":"1"}}}}}}"#)
    };
    // The local token on the remote listener: refused, and the socket closes.
    let mut ws = raw(&st, fp).await;
    let reply = send_recv(&mut ws, &hello(&local_token)).await;
    assert!(reply.contains(r#""code":"unauthorized""#), "{reply}");
    assert!(closes(&mut ws).await);
    // Anything but hello or pair first: refused.
    let mut ws = raw(&st, fp).await;
    assert!(send_recv(&mut ws, r#"{"id":1,"method":"sync","params":{}}"#).await.contains("unauthorized"));
    assert!(closes(&mut ws).await);
    // A device token on the local listener: refused.
    let url = format!("ws://127.0.0.1:{}/v1", r.h.engine().port);
    let (mut ws, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
    ws.send(Message::Text(hello(&paired.target.token).into())).await.unwrap();
    let reply = ws.next().await.unwrap().unwrap().into_text().unwrap();
    assert!(reply.contains("unauthorized"), "{reply}");
    // pair on the local listener: refused.
    let (mut ws, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
    ws.send(Message::Text(r#"{"id":1,"method":"pair","params":{"code":"x","device":{"name":"x","os":"ios"},"client":{"name":"x","version":"1"}}}"#.into())).await.unwrap();
    assert!(ws.next().await.unwrap().unwrap().into_text().unwrap().contains("unauthorized"));
    // The device token on the remote listener works.
    let mut ws = raw(&st, fp).await;
    let reply = send_recv(&mut ws, &hello(&paired.target.token)).await;
    assert!(reply.contains(r#""ok""#), "{reply}");
    // A ping (a phone's keepalive through a relay) is answered with a pong, with nothing else sent to it.
    ws.send(Message::Ping(b"keep".to_vec().into())).await.unwrap();
    let pong = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match ws.next().await {
                Some(Ok(Message::Pong(p))) => return p.to_vec(),
                Some(Ok(_)) => continue,
                other => panic!("no pong: {other:?}"),
            }
        }
    })
    .await
    .expect("a pong in time");
    assert_eq!(pong, b"keep");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stranger_that_says_nothing_is_dropped() {
    let r = Remote::new().await;
    let st = r.pair_start().await;
    let fp = r.link_of(&st).fingerprint;
    let mut ws = raw(&st, fp).await;
    assert_eq!(r.h.engine().engine.remote_strangers(), 1);
    // It is closed after ten seconds without a word.
    let t0 = std::time::Instant::now();
    assert!(closes_within(&mut ws, Duration::from_secs(15)).await);
    assert!(t0.elapsed() >= Duration::from_secs(8), "{:?}", t0.elapsed());
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(r.h.engine().engine.remote_strangers(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_guest_cannot_call_local_only_methods_and_a_member_device_can() {
    let r = Remote::new().await;
    // SET.md: a device of the set may do everything the computer may; a guest may not.
    let (member, mp, _s, _e) = r.pair(r.link().await).await.unwrap();
    assert!(member.call::<RemoteGet>(Empty {}).await.is_ok());
    assert!(
        member.call::<DeviceUpdate>(DeviceUpdateParams { id: mp.device_id.clone(), name: "Fold".into() }).await.is_ok()
    );
    let st = r.local.call::<RemotePairGuest>(Default::default()).await.unwrap();
    let link = r.link_of(&st);
    let (dev, paired, _s, _e) = r.pair(link).await.unwrap();
    for m in LOCAL_ONLY {
        let params = match *m {
            "remote.set" => serde_json::json!({"enabled": false}),
            "device.update" => serde_json::json!({"id": paired.device_id, "name": "x"}),
            "device.remove" => serde_json::json!({"id": paired.device_id}),
            "attachment.fromPath" => serde_json::json!({"path": "/etc/hosts"}),
            "acp.put" => serde_json::json!({"id": "x", "command": "x"}),
            "acp.remove" => serde_json::json!({"id": "x"}),
            "instance.put" => serde_json::json!({"base": "claude", "name": "x"}),
            "instance.remove" => serde_json::json!({"id": "claude~x"}),
            "programs.find" => serde_json::json!({"names": ["x"]}),
            "update.report" => serde_json::json!({"build": 1, "phase": "ready"}),
            "update.download" => serde_json::json!({"format": "appimage"}),
            "agent.path" => serde_json::json!({"agentId": "claude", "path": null}),
            "backup.save" => serde_json::json!({"id": "x.lumenbackup", "folder": "/tmp"}),
            "backup.import" => serde_json::json!({"path": "/etc/hosts"}),
            "cli.path" => serde_json::json!({"on": true}),
            "remote.tailscale" => serde_json::json!({"on": true}),
            "device.lab" => serde_json::json!({"action":"list"}),
            "agent.env" => serde_json::json!({"agentId": "claude"}),
            "agent.envSet" => serde_json::json!({"agentId": "claude", "values": []}),
            _ => serde_json::json!({}),
        };
        let r2 = call_raw(&dev, m, params).await;
        assert!(is_unauthorized(&r2.err().unwrap()), "{m}");
    }
    // Still connected and still paired; ordinary methods work.
    assert!(dev.call::<Sync>(Empty {}).await.is_ok());
    let st = r.remote_get().await;
    assert!(st.enabled && st.devices.len() == 2 && st.devices.iter().any(|d| d.name == "Sam's Fold"));
}

/// A local-only method by name.
async fn call_raw(c: &Client, method: &str, params: serde_json::Value) -> Result<serde_json::Value, Error> {
    macro_rules! by {
        ($($t:ty),+) => {
            match method {
                $(n if n == <$t>::NAME => c.call::<$t>(serde_json::from_value(params).unwrap()).await.map(|v| serde_json::to_value(v).unwrap()),)+
                _ => unreachable!(),
            }
        };
    }
    by!(
        RemoteGet,
        RemoteSet,
        RemotePairStart,
        RemotePairCancel,
        DeviceUpdate,
        DeviceRemove,
        AttachmentFromPath,
        AcpPut,
        AcpRemove,
        InstancePut,
        InstanceRemove,
        ProgramsFind,
        PushDevices,
        UpdateSet,
        UpdateCheck,
        DeviceLab,
        MachineInspect,
        MachineQueue,
        UpdateApply,
        UpdateSeen,
        UpdateReport,
        UpdateDownloadGet,
        AgentPath,
        BackupSave,
        BackupImport,
        CliPath,
        AgentEnv,
        AgentEnvSet,
        RemoteTailscale
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remove_drops_and_locks_out_a_device() {
    let mut r = Remote::new().await;
    let (_dev, paired, _s, mut dev_ev) = r.pair(r.link().await).await.unwrap();
    r.local.call::<DeviceRemove>(IdParams { id: paired.device_id.clone() }).await.unwrap();
    // Dropped at once, then refused when it tries again: the client stops for good.
    let evs = dev_ev.until_any(|e| matches!(e, ClientEvent::Refused)).await;
    assert!(evs.iter().any(|e| matches!(e, ClientEvent::Disconnected)));
    assert!(r.remote_get().await.devices.is_empty());
    r.local_ev.until(|e| matches!(e, Event::Remote(x) if x.remote.devices.is_empty())).await;
    // The token stays refused.
    let (_c, mut ev) = device_client(paired.target.clone());
    ev.until_any(|e| matches!(e, ClientEvent::Refused)).await;
    // An unknown device: not found.
    let e = r.local.call::<DeviceRemove>(IdParams { id: paired.device_id }).await.err().unwrap();
    assert!(matches!(e, Error::Api { code: ErrorCode::NotFound, .. }));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_device_can_leave() {
    let r = Remote::new().await;
    let (dev, paired, _s, mut ev) = r.pair(r.link().await).await.unwrap();
    dev.call::<DeviceLeave>(Empty {}).await.unwrap();
    ev.until_any(|e| matches!(e, ClientEvent::Disconnected)).await;
    dev.close();
    assert!(r.remote_get().await.devices.is_empty());
    let (_c, mut ev) = device_client(paired.target);
    ev.until_any(|e| matches!(e, ClientEvent::Refused)).await;
    // A local connection is not a device.
    assert!(r.local.call::<DeviceLeave>(Empty {}).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn off_drops_devices_and_on_lets_them_back() {
    let r = Remote::new().await;
    let (dev, paired, _s, mut ev) = r.pair(r.link().await).await.unwrap();
    let port = r.remote_get().await.port.unwrap();
    let st = r.local.call::<RemoteSet>(RemoteSetParams { enabled: Some(false), relay: None }).await.unwrap();
    assert!(!st.enabled && st.port.is_none() && st.addresses.is_empty() && st.devices.len() == 1);
    ev.until_any(|e| matches!(e, ClientEvent::Disconnected)).await;
    // While off nothing listens: tries fail.
    ev.until_any(|e| matches!(e, ClientEvent::Unreachable(_))).await;
    assert!(tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_err());
    // On again, on the same port: the device is back by itself, still paired.
    let st = r.local.call::<RemoteSet>(RemoteSetParams { enabled: Some(true), relay: None }).await.unwrap();
    assert_eq!(st.port, Some(port));
    until_reconnected(&mut ev).await;
    assert!(dev.is_connected());
    assert!(r.remote_get().await.devices[0].online);
    let _ = paired;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_device_and_a_local_client_see_the_same_events() {
    let mut r = Remote::new().await;
    let (dev, _paired, _s, mut dev_ev) = r.pair(r.link().await).await.unwrap();
    // The device starts a thread running a command for about a second; both open it.
    let tid = dev.create_thread(create(None, Access::FullAccess, "command")).await.unwrap();
    dev.open_thread(&tid).await.unwrap();
    r.local.open_thread(&tid).await.unwrap();
    let a = dev_ev.until_idle(&tid).await;
    let b = r.local_ev.until_idle(&tid).await;
    for evs in [&a, &b] {
        assert!(evs.iter().any(|e| matches!(e, Event::StepOutput(x) if x.thread_id == tid)));
        assert!(
            evs.iter().any(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Working))
        );
    }
    let end = |evs: &[Event]| last_agent_entry(evs).map(|a| (a.id, a.state, a.text, a.steps.len()));
    assert!(end(&a).is_some());
    assert_eq!(end(&a), end(&b));
    // A message sent by the local client reaches the device.
    r.local.send(&tid, "again please").await.unwrap();
    dev_ev.until(|e| matches!(e, Event::Entry(x) if x.thread_id == tid && matches!(&x.entry, Entry::User(u) if u.text == "again please"))).await;
    dev_ev.until_idle(&tid).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remembered_across_a_restart() {
    let tmp = TempDir::new("remote-restart");
    let offset = Arc::new(AtomicI64::new(0));
    let running = remote_engine(&tmp.path().join("home"), offset.clone()).await;
    let mut h = Harness { tmp, running: Some(running) };
    let (local, _s, _e) = h.client().await;
    let st = local.call::<RemotePairStart>(Empty {}).await.unwrap();
    let mut link = PairLink::parse(&st.pairing.unwrap().link).unwrap();
    link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
    let dev = DeviceHello { name: "Fold".into(), os: DeviceOs::Android };
    let (d, paired, _snap, rx) = Client::pair_with(link.clone(), dev, device_opts()).await.unwrap();
    let mut ev = Events(rx);
    local.close();
    h.shutdown().await;
    ev.until_any(|e| matches!(e, ClientEvent::Disconnected)).await;
    // The same folder again: the listener is on, on the same port, with the same certificate, and the device is
    // let back in by itself.
    h.running = Some(remote_engine(&h.home(), offset).await);
    until_reconnected(&mut ev).await;
    let (local, _s, _e) = h.client().await;
    let st = local.call::<RemoteGet>(Empty {}).await.unwrap();
    assert!(st.enabled && st.pairing.is_none() && st.devices.len() == 1 && st.devices[0].online);
    assert_eq!(h.engine().engine.remote_fingerprint().unwrap(), lumen_proto::link::b64url_encode(&link.fingerprint));
    assert!(d.is_connected());
    let _ = paired;
}

/// MEMORY.md, "Who may": a paired device reads and changes a project's memory, saves and dismisses offers and switches
/// a thread off it, as the computer does; every change reaches both.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_device_may_read_and_change_a_projects_memory() {
    let mut r = Remote::new().await;
    let (dev, _paired, _s, mut dev_ev) = r.pair(r.link().await).await.unwrap();
    let dir = r.h.repo("proj");
    let p = r
        .local
        .call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into_owned(), name: None })
        .await
        .unwrap()
        .project;
    let m = dev.call::<MemorySet>(MemorySetParams { project_id: p.id.clone(), on: true }).await.unwrap().memory;
    assert!(m.on);
    r.local_ev.until(|e| matches!(e, Event::Memory(x) if x.on)).await;
    let note = dev
        .call::<MemoryPut>(MemoryPutParams {
            project_id: p.id.clone(),
            text: Some("Use pnpm, never npm.".into()),
            ..Default::default()
        })
        .await
        .unwrap()
        .note;
    r.local_ev.until(|e| matches!(e, Event::Memory(x) if x.count == 1)).await;
    dev.call::<MemoryPut>(MemoryPutParams {
        project_id: p.id.clone(),
        id: Some(note.id.clone()),
        on: Some(false),
        ..Default::default()
    })
    .await
    .unwrap();
    // A thread the device starts makes an offer; the device saves it.
    let tid = dev.create_thread(create(Some(&p.id), Access::FullAccess, "remember this")).await.unwrap();
    dev_ev.until_idle(&tid).await;
    let d = dev.open_thread(&tid).await.unwrap();
    let reply = d.entries.iter().find_map(|e| if let Entry::Agent(a) = e { Some(a.clone()) } else { None }).unwrap();
    let offer = reply.offers.as_ref().unwrap()[0].clone();
    let saved = dev
        .call::<MemoryOfferAnswer>(MemoryOfferParams {
            thread_id: tid.clone(),
            entry_id: reply.id.clone(),
            offer_id: offer.id.clone(),
            save: true,
            text: None,
        })
        .await
        .unwrap();
    assert!(saved.note.is_some());
    dev.call::<ThreadUpdate>(ThreadUpdateParams { id: tid.clone(), memory: Some(false), ..Default::default() })
        .await
        .unwrap();
    let m = r.local.call::<MemoryGet>(MemoryGetParams { project_id: p.id.clone() }).await.unwrap().memory;
    assert_eq!(m.notes.len(), 2);
    assert!(!m.notes[0].on);
    dev.call::<MemoryRemove>(MemoryRemoveParams { project_id: p.id.clone(), id: note.id.clone() }).await.unwrap();
    r.local_ev.until(|e| matches!(e, Event::Memory(x) if x.count == 1)).await;
    r.h.shutdown().await;
}
