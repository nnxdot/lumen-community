//! The phone's side (docs/REMOTE.md): no engine, no second program. The shell keeps its pairing (addresses,
//! fingerprint, token, the computer's name) in `pairing.json` in the app's private folder and connects through
//! `lumen-client`.
//!
//! - **When it tries.** At start, when the app comes to the front, when the network changes, and while in front
//!   with a pause growing from 1 s to 30. Never in the background: the client is paused there.
//! - **What the UI hears.** `unpaired` (no computer), `connecting`, `open`, `unreachable` (paired, the computer does
//!   not answer), and `removed` (the computer refused the token: the pairing is forgotten).
//! - **Coming to the front with a connection up.** A phone's connection can die silently while the app sleeps, so
//!   the shell asks the engine for a quick answer; with none in 3 s it drops the connection and connects again.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use lumen_client::{Client, ClientEvent, Error, Options, RemotePq, RemoteTarget, Target, proto};
use lumen_proto::{DeviceHello, DeviceOs, link};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    bridge::{Bridge, Inner, forward, set_status},
    log::log,
};

/// What the phone keeps after pairing.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    addresses: Vec<String>,
    /// base64url
    fingerprint: String,
    token: String,
    machine_name: String,
    device_id: String,
    /// The computer's relay (the link's `r=`), when it had one at pairing. A pairing saved before relays has none,
    /// and reads as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relay: Option<String>,
    /// Its host id there (`h=`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    host_id: Option<String>,
    /// JOIN.md: this phone's member key has been sent to the set (`set.key`), or came with its join.
    #[serde(default)]
    key_sent: bool,
    /// R20-PQ-IDS: SHA-256 of the computer's ML-DSA-65 key, base64url: the link's `p=`, or learned on the first
    /// connection that gave one. From then on every connection must prove it. A pairing saved before has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    engine_pq: Option<String>,
    /// R20-PQ-IDS: this phone's post-quantum key is in the set (`set.pqkey`).
    #[serde(default)]
    pq_sent: bool,
}

impl Saved {
    /// How to reach the computer, with this phone's post-quantum key from `dir` (every way it connects proves it).
    fn target(&self, dir: &Path) -> Option<RemoteTarget> {
        let fp = link::b64url_decode(&self.fingerprint)?;
        let engine = match &self.engine_pq {
            Some(e) => Some(link::b64url_decode(e)?.try_into().ok()?),
            None => None,
        };
        Some(RemoteTarget {
            pq: RemotePq { key: crate::phone_account::pq_key(dir), engine },
            addresses: self.addresses.clone(),
            fingerprint: fp.try_into().ok()?,
            token: self.token.clone(),
            relay: match (&self.relay, &self.host_id) {
                (Some(address), Some(host_id)) => {
                    Some(link::LinkRelay { address: address.clone(), host_id: host_id.clone() })
                }
                _ => None,
            },
        })
    }
}

/// The phone's own state beside the bridge's.
#[derive(Default)]
pub(crate) struct Phone {
    dir: OnceLock<PathBuf>,
    saved: Mutex<Option<Saved>>,
    front: AtomicBool,
}

/// The bridge, for the calls that come from Android's own code (the network changed, the device's name).
static BRIDGE: OnceLock<Arc<Inner>> = OnceLock::new();
static DEVICE_NAME: Mutex<Option<String>> = Mutex::new(None);

fn file(dir: &Path) -> PathBuf {
    dir.join("pairing.json")
}

fn load(dir: &Path) -> Option<Saved> {
    serde_json::from_str(&std::fs::read_to_string(file(dir)).ok()?).ok()
}

fn save(dir: &Path, s: &Saved) -> bool {
    let _ = std::fs::create_dir_all(dir);
    let tmp = dir.join("pairing.json.tmp");
    let write = || -> std::io::Result<()> {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        std::io::Write::write_all(&mut f, serde_json::to_string(s).expect("serializes").as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, file(dir))
    };
    match write() {
        Ok(()) => true,
        Err(e) => {
            log(&format!("the pairing could not be saved: {e}"));
            false
        }
    }
}

/// CRYPTO.md "Links": the pairing in `dir` as where the token is kept. Every connection reads the token from it before
/// it tries (one held beside the app's takes a token the app was given meanwhile); `save_too` (the app's own
/// connection) also keeps a new token the computer gives inside a post-quantum session, before it is confirmed.
pub(crate) fn keeper(dir: &Path, save_too: bool) -> lumen_client::Keeper {
    let d = dir.to_path_buf();
    let load_from = d.clone();
    lumen_client::Keeper {
        load: Some(Arc::new(move || load(&load_from).map(|s| s.token))),
        save: save_too.then(|| {
            let f: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(move |token: &str| {
                let Some(mut s) = load(&d) else { return false };
                s.token = token.to_string();
                if !save(&d, &s) {
                    return false;
                }
                if let Some(i) = BRIDGE.get()
                    && let Some(kept) = i.phone.saved.lock().unwrap().as_mut()
                {
                    kept.token = token.to_string();
                }
                log("the computer gave a new token over a post-quantum connection; kept, and the old one ends");
                true
            });
            f
        }),
    }
}

fn this_os() -> DeviceOs {
    if cfg!(target_os = "ios") { DeviceOs::Ios } else { DeviceOs::Android }
}

fn device_name() -> String {
    DEVICE_NAME
        .lock()
        .unwrap()
        .clone()
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| if cfg!(target_os = "ios") { ios_kind().into() } else { "Android phone".into() })
}

/// Round 21 (lane ios): "iPad" or "iPhone", from the system's model id ("iPad14,1"; the simulator's is in
/// SIMULATOR_MODEL_IDENTIFIER). iOS 16 and newer give apps no device name of the person's own without an entitlement.
#[cfg(target_os = "ios")]
fn ios_kind() -> &'static str {
    use std::ffi::{c_char, c_int, c_void};
    unsafe extern "C" {
        fn sysctlbyname(name: *const c_char, oldp: *mut c_void, oldlenp: *mut usize, newp: *mut c_void, newlen: usize) -> c_int;
    }
    let model = std::env::var("SIMULATOR_MODEL_IDENTIFIER").unwrap_or_else(|_| {
        let mut buf = [0u8; 64];
        let mut len = buf.len();
        let ok = unsafe { sysctlbyname(c"hw.machine".as_ptr(), buf.as_mut_ptr().cast(), &mut len, std::ptr::null_mut(), 0) } == 0;
        if ok { String::from_utf8_lossy(&buf[..len.min(buf.len())]).trim_end_matches('\0').to_string() } else { String::new() }
    });
    if model.starts_with("iPad") { "iPad" } else { "iPhone" }
}
#[cfg(not(target_os = "ios"))]
fn ios_kind() -> &'static str {
    "iPhone"
}

fn options(target: Target, dir: Option<&Path>) -> Options {
    Options {
        keeper: dir.map(|d| keeper(d, true)).unwrap_or_default(),
        home: None,
        client_name: "lumen-next-phone".into(),
        client_version: env!("CARGO_PKG_VERSION").into(),
        reconnect: true,
        target,
        retry_first: Duration::from_secs(1),
        retry_most: Duration::from_secs(30),
        relay_keepalive: Duration::from_secs(240),
        route_order: lumen_proto::RouteOrder::Fastest,
    }
}

/// Starts carrying a new client's stream; an older client's stream says nothing more.
fn adopt(inner: &Arc<Inner>, client: Client, rx: tokio::sync::mpsc::UnboundedReceiver<ClientEvent>) {
    let generation = inner.generation.fetch_add(1, Ordering::SeqCst) + 1;
    inner.threads.clear();
    if let Some(old) = inner.client.lock().unwrap().replace(client.clone()) {
        old.close();
    }
    if !inner.phone.front.load(Ordering::SeqCst) {
        client.set_paused(true);
    }
    let i = inner.clone();
    tauri::async_runtime::spawn(async move { forward(i, rx, generation).await });
}

/// The computer refused the token: forget the pairing; the UI shows the Connect screen and says why.
pub(crate) fn removed(inner: &Inner) {
    if let Some(c) = inner.client.lock().unwrap().take() {
        c.close();
    }
    *inner.phone.saved.lock().unwrap() = None;
    if let Some(dir) = inner.phone.dir.get() {
        let _ = std::fs::remove_file(file(dir));
    }
    // REMOTE.md: the offline copy and the outbox go with the pairing.
    crate::keep::clear();
    crate::live_card::clear();
    set_status(inner, "removed");
}

/// What `pair` failed with, as the UI's ShellError.
fn shell_error(e: &Error) -> &'static str {
    match e {
        Error::BadLink(_) => "bad-link",
        Error::WrongCertificate => "wrong-computer",
        Error::Api { code: proto::ErrorCode::Unauthorized, .. } | Error::Refused => "code-used",
        _ => "unreachable",
    }
}

impl Bridge {
    /// At start: connect to the paired computer, if there is one.
    pub fn start_client(&self, dir: PathBuf) {
        let _ = BRIDGE.set(self.inner.clone());
        let _ = self.inner.phone.dir.set(dir.clone());
        self.inner.phone.front.store(true, Ordering::SeqCst);
        let Some(saved) = load(&dir) else {
            log("not paired with a computer");
            set_status(&self.inner, "unpaired");
            return;
        };
        let Some(target) = saved.target(&dir) else {
            log("the saved pairing could not be read; forgetting it");
            let _ = std::fs::remove_file(file(&dir));
            set_status(&self.inner, "unpaired");
            return;
        };
        log(&format!(
            "paired with {}; connecting ({}{})",
            saved.machine_name,
            saved.addresses.join(", "),
            saved.relay.as_deref().map(|r| format!(", then the relay {r}")).unwrap_or_default()
        ));
        *self.inner.phone.saved.lock().unwrap() = Some(saved);
        set_status(&self.inner, "connecting");
        let inner = self.inner.clone();
        tauri::async_runtime::spawn(async move {
            let (client, rx) = Client::start(options(Target::Remote(target), Some(&dir)));
            adopt(&inner, client, rx);
        });
    }

    /// `Shell.info()`: a client, and the computer it is paired with.
    pub fn info(&self) -> Value {
        let os = if cfg!(target_os = "ios") { "ios" } else { "android" };
        let mut v = serde_json::json!({ "kind": "client", "os": os, "deviceName": device_name() });
        if let Some(s) = self.inner.phone.saved.lock().unwrap().as_ref() {
            v["paired"] = serde_json::json!({ "machineName": s.machine_name });
        }
        v
    }

    /// `Shell.pair(link)`: resolves when paired and connected; rejects with a ShellError.
    pub async fn pair(&self, link: String) -> Result<Value, String> {
        let device = DeviceHello { name: device_name(), os: this_os() };
        log("pairing with a link");
        // R20-PQ-IDS: the phone's post-quantum key proves it from its pairing on.
        let pq = RemotePq { key: self.inner.phone.dir.get().and_then(|d| crate::phone_account::pq_key(d)), engine: None };
        let with_key = Target::Remote(RemoteTarget {
            addresses: vec![],
            fingerprint: [0; 32],
            token: String::new(),
            relay: None,
            pq,
        });
        // CRYPTO.md "Links": the token pairing gives is issued inside this connection's TLS: post-quantum with this
        // build's engine.
        let dir = self.inner.phone.dir.get().cloned();
        let (client, paired, snap, rx) = match Client::pair(&link, device, options(with_key, dir.as_deref())).await {
            Ok(x) => x,
            Err(e) => {
                log(&format!("pairing failed: {e}"));
                return Err(shell_error(&e).into());
            }
        };
        let saved = Saved {
            addresses: paired.target.addresses.clone(),
            fingerprint: link::b64url_encode(&paired.target.fingerprint),
            token: paired.target.token.clone(),
            machine_name: paired.machine_name.clone(),
            device_id: paired.device_id.clone(),
            relay: paired.target.relay.as_ref().map(|r| r.address.clone()),
            host_id: paired.target.relay.as_ref().map(|r| r.host_id.clone()),
            key_sent: false,
            engine_pq: paired.target.pq.engine.map(|fp| link::b64url_encode(&fp)),
            pq_sent: false,
        };
        if let Some(dir) = self.inner.phone.dir.get() {
            save(dir, &saved);
        }
        *self.inner.phone.saved.lock().unwrap() = Some(saved);
        log(&format!("paired with {} as {} ({:?})", paired.machine_name, paired.device_id, client.route()));
        crate::notices::reset(&snap);
        crate::bridge::say_route(&self.inner, client.route());
        adopt(&self.inner, client, rx);
        set_status(&self.inner, "open");
        connected(&self.inner);
        // JOIN.md: paired, the phone's Account page is its computer's: its own sign-in, if any, ends.
        tauri::async_runtime::spawn(async { crate::phone_account::signout().await });
        Ok(serde_json::json!({ "machineName": paired.machine_name }))
    }

    /// JOIN.md: the four digits from her approving device. On a match the pairing the join gave is kept and the
    /// phone connects to the computer that approved it.
    pub async fn joined(&self, digits: String) -> Result<Value, String> {
        let joined = crate::phone_account::confirm(digits).await?;
        let Some(dir) = self.inner.phone.dir.get().cloned() else { return Err("not-a-phone".into()) };
        crate::phone_account::save_joined(&dir, &joined);
        let Some(saved) = load(&dir) else { return Err("the pairing could not be saved".into()) };
        let Some(target) = saved.target(&dir) else { return Err("the pairing could not be read".into()) };
        let name = saved.machine_name.clone();
        *self.inner.phone.saved.lock().unwrap() = Some(saved);
        set_status(&self.inner, "connecting");
        let (client, rx) = Client::start(options(Target::Remote(target), Some(&dir)));
        adopt(&self.inner, client, rx);
        Ok(serde_json::json!({ "machineName": name }))
    }

    /// `Shell.forget()`: tells the computer with `device.leave` when it can (3 s at most), then forgets it.
    pub async fn forget(&self) {
        let client = self.inner.client.lock().unwrap().take();
        self.inner.generation.fetch_add(1, Ordering::SeqCst);
        if let Some(c) = client {
            if c.is_connected() {
                let leave = c.call::<proto::DeviceLeave>(proto::Empty {});
                match tokio::time::timeout(Duration::from_secs(3), leave).await {
                    Ok(Ok(_)) => log("told the computer this device is leaving"),
                    _ => log("could not tell the computer this device is leaving"),
                }
            }
            c.close();
        }
        *self.inner.phone.saved.lock().unwrap() = None;
        if let Some(dir) = self.inner.phone.dir.get() {
            let _ = std::fs::remove_file(file(dir));
        }
        crate::keep::clear();
        crate::live_card::clear();
        log("forgot the computer");
        set_status(&self.inner, "unpaired");
    }

    /// The person pressed Try again on the page that says the computer cannot be reached: try now.
    pub fn retry(&self) {
        let client = self.inner.client.lock().unwrap().clone();
        if let Some(c) = client
            && !c.is_connected()
        {
            log("asked to try again");
            c.retry_now();
        }
    }

    /// The app went to the background (`false`) or came to the front (`true`).
    pub fn foreground(&self, front: bool) {
        self.inner.phone.front.store(front, Ordering::SeqCst);
        let client = self.inner.client.lock().unwrap().clone();
        let Some(client) = client else { return };
        client.set_paused(!front);
        if front {
            log("in front again");
            tauri::async_runtime::spawn(async move { client.network_changed().await });
        }
    }
}

/// JOIN.md: connected to its computer: the member key goes once, and the computer's relay is kept as it says now.
pub(crate) fn connected(inner: &Arc<Inner>) {
    let (Some(client), Some(dir)) = (inner.client.lock().unwrap().clone(), inner.phone.dir.get().cloned()) else {
        return;
    };
    // Reconcile even an empty set: a completion or deletion might have happened while asleep.
    let generation = inner.generation.load(Ordering::SeqCst);
    let (i, c) = (inner.clone(), client.clone());
    tauri::async_runtime::spawn(async move {
        if let Ok(set) = c.call::<lumen_proto::LiveGet>(lumen_proto::Empty {}).await
            && i.generation.load(Ordering::SeqCst) == generation
            && i.client.lock().unwrap().is_some()
        {
            crate::live_card::heard(set);
        }
    });
    // R20-PQ-IDS: the computer's post-quantum key, learned on this connection, kept with the pairing.
    if let Target::Remote(t) = client.target()
        && let Some(fp) = t.pq.engine
    {
        let fp = link::b64url_encode(&fp);
        let mut g = inner.phone.saved.lock().unwrap();
        if let Some(s) = g.as_mut()
            && s.engine_pq.as_deref() != Some(fp.as_str())
        {
            log("learned the computer's post-quantum key");
            // pairing.json may have more than this copy (keySent, pqSent written beside it): read, set, write.
            let mut s2 = load(&dir).unwrap_or_else(|| s.clone());
            s2.engine_pq = Some(fp.clone());
            save(&dir, &s2);
            s.engine_pq = Some(fp);
        }
    }
    let i = inner.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(relay) = crate::phone_account::after_connect(&client, &dir).await {
            take_relay(&i, &client, relay);
        }
    });
}

/// JOIN.md: the `remote` event carries the computer's relay as it is now (it took Lumen's relay, or a new address).
pub(crate) fn on_event(inner: &Arc<Inner>, event: &lumen_proto::Event) {
    if let lumen_proto::Event::Live(l) = event {
        crate::live_card::heard(l.live.clone());
        return;
    }
    let lumen_proto::Event::Remote(r) = event else { return };
    let (Some(client), Some(dir)) = (inner.client.lock().unwrap().clone(), inner.phone.dir.get().cloned()) else {
        return;
    };
    // Round 26 (item 19): its addresses too, for the next start.
    if let Some(a) = crate::phone_account::learn_addresses(&dir, &r.remote.addresses)
        && let Some(s) = inner.phone.saved.lock().unwrap().as_mut()
    {
        s.addresses = a;
    }
    if let Some(relay) = crate::phone_account::learn(&dir, r.remote.relay.as_ref()) {
        take_relay(inner, &client, relay);
    }
}

fn take_relay(inner: &Inner, client: &Client, relay: Option<link::LinkRelay>) {
    if let Some(s) = inner.phone.saved.lock().unwrap().as_mut() {
        s.relay = relay.as_ref().map(|r| r.address.clone());
        s.host_id = relay.as_ref().map(|r| r.host_id.clone());
    }
    client.set_relay(relay);
}

/// Android may still report a connected socket after changing networks.
pub fn network_changed() {
    let Some(inner) = BRIDGE.get() else { return };
    if !inner.phone.front.load(Ordering::SeqCst) {
        return;
    }
    if let Some(client) = inner.client.lock().unwrap().clone() {
        log("the network changed; checking the connection");
        tauri::async_runtime::spawn(async move { client.network_changed().await });
    }
}

/// The name the person gave the device (Android's Settings), for pairing.
pub fn set_device_name(name: String) {
    *DEVICE_NAME.lock().unwrap() = Some(name.chars().take(100).collect());
}

/// The phone's connection to its computer, while the shell runs (docs/PUSH.md: registering for push).
pub(crate) fn live_client() -> Option<Client> {
    BRIDGE.get().and_then(|i| i.client.lock().unwrap().clone())
}

/// The device id this phone was given at pairing, read from the folder (a push receiver may run with no shell).
pub(crate) fn saved_device(dir: &Path) -> Option<String> {
    load(dir).map(|s| s.device_id)
}

/// How to reach the paired computer, read from the folder: for answering a request from its notice.
pub(crate) fn saved_target(dir: &Path) -> Option<RemoteTarget> {
    load(dir)?.target(dir)
}

/// The paired computer's name, read from the folder: for Stay connected's notices (NOTIFY.md, round 9).
pub(crate) fn saved_machine(dir: &Path) -> Option<String> {
    load(dir).map(|s| s.machine_name)
}

/// The paired computer's name, while the shell runs.
pub(crate) fn machine_name() -> Option<String> {
    BRIDGE.get().and_then(|i| i.phone.saved.lock().unwrap().as_ref().map(|s| s.machine_name.clone()))
}

#[cfg(target_os = "android")]
mod android {
    //! Called by `MainActivity.kt`.
    use jni::{
        JNIEnv,
        objects::{JObject, JString},
    };

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_MainActivity_nativeNetworkChanged(_env: JNIEnv, _this: JObject) {
        super::network_changed();
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_MainActivity_nativeDeviceName(
        mut env: JNIEnv,
        _this: JObject,
        name: JString,
    ) {
        if let Ok(s) = env.get_string(&name) {
            super::set_device_name(s.into());
        }
    }

    /// A notice of Lumen Next's was tapped: its number (the plugin's) and what was pressed (`tap`). From the
    /// activity's own intent: the plugin's own report of a tap reaches Rust with no notice on Android.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_MainActivity_nativeNoticeTapped(
        mut env: JNIEnv,
        _this: JObject,
        id: jni::sys::jint,
        action: JString,
    ) {
        let action: String = env.get_string(&action).map(String::from).unwrap_or_default();
        std::thread::spawn(move || crate::notices::tapped(crate::sys_notify::key_of(id), &action));
    }
}
