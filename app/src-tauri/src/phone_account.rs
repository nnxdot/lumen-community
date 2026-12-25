//! A phone's own account and its joining by one approval (docs/JOIN.md, "A phone's shell"), and its member key.
//!
//! - **Its own account**, before it has a computer: the phone is the account service's client itself, with its session
//!   in `account.json` in the app's private folder (owner-only). Once it is joined (or paired by a code) it signs that
//!   session out: from then on its Account page is its computer's (ACCOUNT.md).
//! - **Joining**: `lumen_client::join` (the same code the engine's tests run for a phone). The UI is told each step on
//!   the event `phone-account`; it never sees the token, the key or anything sealed.
//! - **Its member key**: `member-key.der` beside `pairing.json`. It signs only this phone's own approval of a new
//!   phone (`lumen_client::join::MemberKey::sign_approval`). Not in the system's keystore in this build (JOIN.md says
//!   why).
//! - **A relay learned**: on each connection to its computer it reads `remote.get` and keeps the computer's relay with
//!   its pairing, so a phone paired before Lumen's relay came on reaches it away from home with no pairing again.
//! - **Its post-quantum key** (R20-PQ-IDS, CRYPTO.md "Identities"): `member-pq.key` beside `member-key.der`, the
//!   32-byte seed of an ML-DSA-65 key, owner-only, never shown to the web UI. It proves the phone in `pair` and every
//!   `hello` beside its token, goes into the set once (`set.pqkey`, signed with both keys), and signs beside the
//!   member key the phone's approvals of new phones.
//!
//! Compiled on every platform (so a computer's build checks it); only a phone calls it.
#![cfg_attr(desktop, allow(dead_code))]

use std::{
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::Duration,
};

use lumen_client::{
    Client,
    join::{JoinError, Joining, JoinedPhone, MemberKey},
    proto,
};
use lumen_proto::link::LinkRelay;
use lumen_relay_link::account::{AccountError, Service, SigninWait, built_in_service};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::log::log;

/// What the phone keeps while signed in by itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Kept {
    service: String,
    session: String,
    login: String,
    since: i64,
}

/// Round 26 (Sam's 45, "login with github on mobile doesnt work"): a sign-in under way, kept beside the account so
/// it goes on when Android stops the app while she types the code in the browser. Gone when it ends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pending {
    flow: String,
    user_code: String,
    verify_at: String,
    expires_at: i64,
}

const SIGNING: &str = "signing.json";

impl Pending {
    /// As the UI is told of it (`signingIn`): never the flow.
    fn shown(&self) -> Value {
        json!({ "userCode": self.user_code, "verifyAt": self.verify_at, "expiresAt": self.expires_at })
    }
}

/// The sign-in kept in `dir`, while it has time left at `at`; one that ran out (or can't be read) is removed.
fn kept_signing(dir: &Path, at: i64) -> Option<Pending> {
    let path = dir.join(SIGNING);
    let p: Option<Pending> = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok());
    match p {
        Some(p) if p.expires_at > at && !p.flow.is_empty() => Some(p),
        _ => {
            let _ = std::fs::remove_file(&path);
            None
        }
    }
}

fn forget_signing(rt: &mut Rt) {
    rt.signing = None;
    if let Some(d) = &rt.dir {
        let _ = std::fs::remove_file(d.join(SIGNING));
    }
}

#[derive(Default)]
struct Rt {
    dir: Option<PathBuf>,
    kept: Option<Kept>,
    loaded: bool,
    signing: Option<Value>,
    /// The account's computers: how many, and the names it can open (none before it joins).
    computers: usize,
    problem: Option<&'static str>,
    join: Option<Value>,
    joining: Option<std::sync::Arc<tokio::sync::Mutex<Joining>>>,
    tasks: Vec<tauri::async_runtime::JoinHandle<()>>,
}

static RT: Mutex<Option<Rt>> = Mutex::new(None);
/// Tells the UI (the shell's event `phone-account`).
static TELL: OnceLock<Box<dyn Fn(Value) + Send + Sync>> = OnceLock::new();

fn with<R>(f: impl FnOnce(&mut Rt) -> R) -> R {
    let mut g = RT.lock().unwrap();
    let rt = g.get_or_insert_with(Rt::default);
    if !rt.loaded {
        rt.loaded = true;
        if let Some(d) = &rt.dir {
            rt.kept = std::fs::read(d.join("account.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
        }
    }
    f(rt)
}

/// The app's private folder, and how to tell the UI. At start, on a phone.
pub(crate) fn init(dir: PathBuf, tell: impl Fn(Value) + Send + Sync + 'static) {
    let _ = TELL.set(Box::new(tell));
    with(|rt| {
        rt.dir = Some(dir.clone());
        rt.loaded = false;
    });
    // Round 26 (Sam's 45): a sign-in the app was stopped in the middle of goes on where it was.
    if let Some(p) = kept_signing(&dir, now()) {
        match service() {
            Ok((address, svc)) => {
                with(|rt| rt.signing = Some(p.shown()));
                wait_signin(address, svc, p);
                log("the phone's own sign-in goes on after a restart");
            }
            Err(_) => with(forget_signing),
        }
    }
}

fn write_private(path: &Path, bytes: &[u8]) {
    let tmp = path.with_extension("tmp");
    let write = || -> std::io::Result<()> {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        std::io::Write::write_all(&mut f, bytes)?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    };
    if let Err(e) = write() {
        log(&format!("{} could not be saved: {e}", path.display()));
    }
}

fn save_kept(rt: &Rt) {
    let Some(d) = &rt.dir else { return };
    match &rt.kept {
        Some(k) => write_private(&d.join("account.json"), &serde_json::to_vec(k).expect("JSON")),
        None => {
            let _ = std::fs::remove_file(d.join("account.json"));
        }
    }
}

/// The phone's member key, made the first time.
pub(crate) fn member_key(dir: &Path) -> Option<MemberKey> {
    let path = dir.join("member-key.der");
    if let Ok(b) = std::fs::read(&path) {
        return MemberKey::from_pkcs8(&b);
    }
    let k = MemberKey::make();
    let _ = std::fs::create_dir_all(dir);
    write_private(&path, k.pkcs8());
    Some(k)
}

/// R20-PQ-IDS: the phone's ML-DSA-65 key, made the first time. A file that is there and does not read as a seed is
/// never made over (the computers that know the old key would refuse a new one): the phone goes on with its token
/// alone until it is paired again. A key that could not be written is not used (the next start would make another).
pub(crate) fn pq_key(dir: &Path) -> Option<std::sync::Arc<lumen_client::pq::PqKey>> {
    use lumen_client::pq::PqKey;
    let path = dir.join("member-pq.key");
    match std::fs::read(&path) {
        Ok(b) => {
            let k = PqKey::from_seed_bytes(&b);
            if k.is_none() {
                log("member-pq.key does not read as a key; going on without it");
            }
            k.map(std::sync::Arc::new)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let (_, seed) = PqKey::make();
            let _ = std::fs::create_dir_all(dir);
            write_private(&path, &seed);
            std::fs::read(&path).ok().and_then(|b| PqKey::from_seed_bytes(&b)).map(std::sync::Arc::new)
        }
        Err(e) => {
            log(&format!("member-pq.key cannot be read ({e}); going on without it"));
            None
        }
    }
}

/// What the UI is shown: `PhoneAccount` in `shell/types.ts`.
pub(crate) fn state() -> Value {
    with(|rt| {
        let mut v = json!({ "built": built_in_service().is_some(), "computers": rt.computers });
        if let Some(k) = &rt.kept {
            v["signedIn"] = json!({ "login": k.login, "provider": "github", "since": k.since });
        }
        if let Some(s) = &rt.signing {
            v["signingIn"] = s.clone();
        }
        if let Some(j) = &rt.join {
            v["join"] = j.clone();
        }
        if let Some(p) = rt.problem {
            v["problem"] = json!(p);
        }
        v
    })
}

fn tell() {
    if let Some(t) = TELL.get() {
        t(state());
    }
}

fn problem(e: &AccountError) -> &'static str {
    match e {
        AccountError::Unreachable(_) => "unreachable",
        AccountError::NotAService(_) => "not-a-service",
        AccountError::Refused { code, .. } => match code.as_str() {
            "unauthorized" => "ended",
            "too-many" => "too-many",
            "provider" => "provider",
            _ => "refused",
        },
    }
}

fn service() -> Result<(String, Service), String> {
    let Some(a) = built_in_service() else { return Err("not-built".into()) };
    let relay = lumen_relay_link::Relay::parse(&a).map_err(|e| e.to_string())?;
    Ok((relay.address(), Service::at_relay(&relay)))
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Reads how many computers the account lists (sealed: the phone can't open them before it joins).
async fn refresh() {
    let Some(k) = with(|rt| rt.kept.clone()) else { return };
    let Ok((_, svc)) = service() else { return };
    match svc.list(&k.session).await {
        Ok(l) => with(|rt| {
            rt.computers = l.entries.len();
            rt.problem = None;
        }),
        Err(e) if e.code() == Some("unauthorized") => with(|rt| {
            rt.kept = None;
            rt.problem = Some("ended");
            save_kept(rt);
        }),
        Err(e) => with(|rt| rt.problem = Some(problem(&e))),
    }
    tell();
}

/// Sign in with GitHub: the code to type at the provider's page, then it waits there by itself.
pub(crate) async fn signin() -> Result<Value, String> {
    let (address, svc) = service()?;
    let start = svc.signin().await.map_err(|e| {
        with(|rt| rt.problem = Some(problem(&e)));
        problem(&e).to_string()
    })?;
    let p = Pending {
        flow: start.flow.clone(),
        user_code: start.user_code.clone(),
        verify_at: start.verify_at.clone(),
        expires_at: now() + (start.expires_in.min(900) * 1000) as i64,
    };
    with(|rt| {
        rt.signing = Some(p.shown());
        rt.problem = None;
        if let Some(d) = &rt.dir {
            write_private(&d.join(SIGNING), &serde_json::to_vec(&p).expect("JSON"));
        }
    });
    wait_signin(address, svc, p);
    tell();
    Ok(state())
}

/// Waits for her to approve the sign-in `p` on GitHub's page, until it runs out: by `signin`, and again at start
/// for one the app was stopped in the middle of (`init`).
fn wait_signin(address: String, svc: Service, p: Pending) {
    let task = tauri::async_runtime::spawn(async move {
        let left = Duration::from_millis((p.expires_at - now()).max(0) as u64);
        let deadline = tokio::time::Instant::now() + left;
        let outcome = loop {
            if tokio::time::Instant::now() >= deadline {
                break Err("expired");
            }
            match svc.signin_wait(&p.flow).await {
                Ok(SigninWait::Waiting) => continue,
                Ok(SigninWait::Denied) => break Err("denied"),
                Ok(SigninWait::Expired) => break Err("expired"),
                Ok(SigninWait::Done { session, account }) => break Ok((session, account)),
                Err(e) if e.code() == Some("not-found") => break Err("expired"),
                Err(_) => tokio::time::sleep(Duration::from_secs(2)).await,
            }
        };
        with(|rt| {
            forget_signing(rt);
            match outcome {
                Ok((session, account)) => {
                    rt.kept = Some(Kept {
                        service: address,
                        session,
                        login: account.login.unwrap_or_default(),
                        since: now(),
                    });
                    save_kept(rt);
                }
                Err(p) => rt.problem = Some(p),
            }
        });
        log("the phone's own sign-in to the account ended");
        refresh().await;
    });
    with(|rt| rt.tasks.push(task));
}


pub(crate) fn cancel() -> Value {
    with(|rt| {
        forget_signing(rt);
        for t in rt.tasks.drain(..) {
            t.abort();
        }
        rt.joining = None;
        rt.join = None;
    });
    tell();
    state()
}

/// Signs the phone's own session out (and stops a join under way). The service is told when it can be reached.
pub(crate) async fn signout() -> Value {
    let kept = with(|rt| {
        for t in rt.tasks.drain(..) {
            t.abort();
        }
        forget_signing(rt);
        rt.join = None;
        rt.joining = None;
        rt.computers = 0;
        let k = rt.kept.take();
        save_kept(rt);
        k
    });
    if let (Some(k), Ok((_, svc))) = (kept, service()) {
        let _ = tokio::time::timeout(Duration::from_secs(3), svc.signout(&k.session)).await;
    }
    tell();
    state()
}

fn join_word(e: &JoinError) -> &'static str {
    match e {
        JoinError::Account(_) => "unreachable",
        JoinError::Ended(w) if w == "refused" => "refused",
        JoinError::Ended(_) => "ended",
        JoinError::Expired => "expired",
        JoinError::Mismatch => "mismatch",
        JoinError::WrongDigits => "digits",
    }
}

fn join_failed(e: &JoinError) {
    log(&format!("joining did not finish: {e}"));
    with(|rt| {
        rt.joining = None;
        rt.join = Some(json!({ "state": "failed", "why": join_word(e) }));
    });
    tell();
}

/// Ask to join: shows "asking"; then the six digits once her device answered; then asks for the four digits once
/// her device approved.
pub(crate) async fn join(name: String, os: &str) -> Result<Value, String> {
    let Some(k) = with(|rt| rt.kept.clone()) else { return Err("signed-out".into()) };
    let (_, svc) = service()?;
    let Some(dir) = with(|rt| rt.dir.clone()) else { return Err("not-a-phone".into()) };
    let key = member_key(&dir).ok_or("the member key could not be read")?;
    let j = match Joining::ask(svc, k.session.clone(), &name, os, &key).await {
        Ok(j) => j,
        Err(e) => {
            join_failed(&e);
            return Ok(state());
        }
    };
    let expires_at = j.expires_at;
    let j = std::sync::Arc::new(tokio::sync::Mutex::new(j));
    with(|rt| {
        rt.joining = Some(j.clone());
        rt.join = Some(json!({ "state": "asking", "expiresAt": expires_at }));
    });
    let task = tauri::async_runtime::spawn(async move {
        let mut g = j.lock().await;
        let digits = match g.digits().await {
            Ok(d) => d,
            Err(e) => return join_failed(&e),
        };
        with(|rt| rt.join = Some(json!({ "state": "digits", "digits": digits, "expiresAt": expires_at })));
        tell();
        match g.result().await {
            Ok(approver) => {
                with(|rt| rt.join = Some(json!({ "state": "confirm", "approver": approver, "expiresAt": expires_at })));
                tell();
            }
            Err(e) => join_failed(&e),
        }
    });
    with(|rt| rt.tasks.push(task));
    tell();
    Ok(state())
}

/// The four digits she typed. On a match, the pairing to keep and connect with; the phone's own session ends.
pub(crate) async fn confirm(digits: String) -> Result<JoinedPhone, String> {
    let Some(j) = with(|rt| rt.joining.clone()) else { return Err("no join".into()) };
    let r = j.lock().await.confirm(&digits).await;
    match r {
        Ok(joined) => {
            log(&format!("joined her devices, approved by {}", joined.approver));
            with(|rt| {
                rt.joining = None;
                rt.join = Some(json!({ "state": "joined", "machineName": joined.machine_name }));
            });
            let _ = signout().await;
            Ok(joined)
        }
        Err(e) => {
            join_failed(&e);
            Err(join_word(&e).into())
        }
    }
}

pub(crate) async fn join_cancel() -> Value {
    let j = with(|rt| {
        for t in rt.tasks.drain(..) {
            t.abort();
        }
        rt.join = None;
        rt.joining.take()
    });
    if let Some(j) = j
        && let Ok(g) = tokio::time::timeout(Duration::from_secs(1), j.lock()).await
    {
        g.cancel().await;
    }
    tell();
    state()
}

/// After a connection to its computer: the phone sends its member key once (`set.key`), and keeps the computer's
/// relay as it says now. Returns the relay when it changed, for the client to try from then on.
pub(crate) async fn after_connect(client: &Client, dir: &Path) -> Option<Option<LinkRelay>> {
    let pairing = dir.join("pairing.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&pairing).ok()?).ok()?;
    if saved.get("keySent").and_then(Value::as_bool) != Some(true)
        && let Some(key) = member_key(dir)
    {
        match client.call::<proto::SetKey>(proto::SetKeyParams { key: key.public_b64() }).await {
            Ok(_) | Err(lumen_client::Error::Api { code: proto::ErrorCode::Conflict, .. }) => {
                saved["keySent"] = json!(true);
                write_private(&pairing, &serde_json::to_vec(&saved).expect("JSON"));
            }
            Err(e) => log(&format!("the member key was not sent: {e}")),
        }
    }
    // R20-PQ-IDS: then its post-quantum key, once: the computer gives the statement, the phone signs it with both.
    if saved.get("keySent").and_then(Value::as_bool) == Some(true)
        && saved.get("pqSent").and_then(Value::as_bool) != Some(true)
        && let (Some(mk), Some(pq), Some(me)) =
            (member_key(dir), pq_key(dir), saved.get("deviceId").and_then(Value::as_str).map(str::to_string))
    {
        let key = pq.public_b64();
        let sent = match client.call::<proto::SetPqKey>(proto::SetPqKeyParams { key: key.clone(), statement: None }).await {
            Ok(proto::SetPqKeyReply { statement: Some(draft) }) => match mk.sign_pqkey(draft, &me, &pq) {
                Ok(s) => client
                    .call::<proto::SetPqKey>(proto::SetPqKeyParams { key, statement: Some(s) })
                    .await
                    .map(|_| true)
                    .unwrap_or_else(|e| {
                        log(&format!("the post-quantum key was not taken: {e}"));
                        false
                    }),
                Err(why) => {
                    log(&format!("the post-quantum key's statement was not signed: {why}"));
                    false
                }
            },
            Ok(_) => true,
            Err(lumen_client::Error::Api { code: proto::ErrorCode::Conflict, message }) if message.contains("already") => {
                true
            }
            // An engine before round 20 has no `set.pqkey`: tried again on a later connection.
            Err(e) => {
                log(&format!("the post-quantum key was not sent: {e}"));
                false
            }
        };
        if sent {
            saved["pqSent"] = json!(true);
            write_private(&pairing, &serde_json::to_vec(&saved).expect("JSON"));
        }
    }
    let r = client.call::<proto::RemoteGet>(proto::Empty {}).await.ok()?;
    learn_addresses(dir, &r.addresses);
    learn(dir, r.relay.as_ref())
}

/// Round 26 (item 19): the computer's own addresses as it says them now (`remote.get` or the `remote` event), kept
/// with the pairing when they changed, so a computer whose address moved (another network, a new lease) is found at
/// the next start without pairing again. A list with nothing in it (no network there just now) changes nothing.
/// Gives the new list when it changed.
pub(crate) fn learn_addresses(dir: &Path, addresses: &[String]) -> Option<Vec<String>> {
    if addresses.is_empty() {
        return None;
    }
    let pairing = dir.join("pairing.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&pairing).ok()?).ok()?;
    let was: Vec<&str> = saved.get("addresses").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    if was.iter().copied().eq(addresses.iter().map(String::as_str)) {
        return None;
    }
    saved["addresses"] = json!(addresses);
    write_private(&pairing, &serde_json::to_vec(&saved).expect("JSON"));
    log("the computer's addresses changed: kept with the pairing");
    Some(addresses.to_vec())
}

/// The computer's relay as it says now (`remote.get` or the `remote` event): kept with the pairing when it changed.
pub(crate) fn learn(dir: &Path, relay: Option<&proto::RelayState>) -> Option<Option<LinkRelay>> {
    let pairing = dir.join("pairing.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&pairing).ok()?).ok()?;
    let now = relay.map(|r| (r.address.clone(), r.host_id.clone()));
    let was = match (saved.get("relay").and_then(Value::as_str), saved.get("hostId").and_then(Value::as_str)) {
        (Some(a), Some(h)) => Some((a.to_string(), h.to_string())),
        _ => None,
    };
    // A relay the computer stopped using is kept: it may come back, and a stale one costs one try at most.
    let Some((address, host)) = now else { return None };
    if was.as_ref() == Some(&(address.clone(), host.clone())) || host.is_empty() {
        return None;
    }
    saved["relay"] = json!(address);
    saved["hostId"] = json!(host);
    write_private(&pairing, &serde_json::to_vec(&saved).expect("JSON"));
    log("the computer's relay changed: kept with the pairing");
    Some(Some(LinkRelay { address, host_id: host }))
}

/// Saves a pairing a join gave, as `pairing.json` holds one (the same fields as a code's).
pub(crate) fn save_joined(dir: &Path, j: &JoinedPhone) {
    let mut v = json!({
        "addresses": j.target.addresses,
        "fingerprint": lumen_proto::link::b64url_encode(&j.target.fingerprint),
        "token": j.target.token,
        "machineName": j.machine_name,
        "deviceId": j.member_id,
        "keySent": true,
    });
    if let Some(r) = &j.target.relay {
        v["relay"] = json!(r.address);
        v["hostId"] = json!(r.host_id);
    }
    write_private(&dir.join("pairing.json"), &serde_json::to_vec(&v).expect("JSON"));
}

/// Signs this phone's own approval of a new phone (`account.join.signed`): the statement the engine gave, checked
/// and signed here, never by the page.
pub(crate) fn sign_approval(statement: Value) -> Result<String, String> {
    let dir = with(|rt| rt.dir.clone()).ok_or("not-a-phone")?;
    let saved: Value = serde_json::from_slice(&std::fs::read(dir.join("pairing.json")).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let me = saved.get("deviceId").and_then(Value::as_str).ok_or("not paired")?;
    let s: proto::Statement = serde_json::from_value(statement).map_err(|e| e.to_string())?;
    let key = member_key(&dir).ok_or("the member key could not be read")?;
    key.sign_approval(&s, me).map_err(str::to_string)
}

/// R20-PQ-IDS: the ML-DSA-65 signature beside [`sign_approval`]'s (`account.join.signed`'s `pqsig`), under the same
/// checks; `None` when this phone has no post-quantum key.
pub(crate) fn sign_approval_pq(statement: Value) -> Result<Option<String>, String> {
    let dir = with(|rt| rt.dir.clone()).ok_or("not-a-phone")?;
    let saved: Value = serde_json::from_slice(&std::fs::read(dir.join("pairing.json")).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let me = saved.get("deviceId").and_then(Value::as_str).ok_or("not paired")?;
    let s: proto::Statement = serde_json::from_value(statement).map_err(|e| e.to_string())?;
    let key = member_key(&dir).ok_or("the member key could not be read")?;
    let Some(pq) = pq_key(&dir) else { return Ok(None) };
    key.sign_approval_pq(&s, me, &pq).map(Some).map_err(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> PathBuf {
        // A folder of its own for each test: two tests started in the same instant shared one (the name was the
        // process and the time), and the one that ended first removed the other's files.
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let d = std::env::temp_dir().join(format!("lumen-phone-account-{}-{}-{n}", std::process::id(), now()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Round 26 (Sam's 45): the sign-in under way is read back after a restart while it has time left, never shows
    /// its flow to the UI, and is removed once it ran out.
    #[test]
    fn a_sign_in_under_way_is_kept_until_it_runs_out() {
        let d = dir();
        let p = Pending { flow: "f-1".into(), user_code: "ABCD-1234".into(), verify_at: "https://github.com/login/device".into(), expires_at: 10_000 };
        write_private(&d.join(SIGNING), &serde_json::to_vec(&p).unwrap());
        assert_eq!(kept_signing(&d, 9_999), Some(p.clone()));
        assert_eq!(p.shown(), json!({"userCode": "ABCD-1234", "verifyAt": "https://github.com/login/device", "expiresAt": 10_000}));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let m = std::fs::metadata(d.join(SIGNING)).unwrap().permissions().mode();
            assert_eq!(m & 0o077, 0, "the sign-in is the user's only");
        }
        assert_eq!(kept_signing(&d, 10_000), None, "it ran out");
        assert!(!d.join(SIGNING).exists(), "and is removed");
        std::fs::write(d.join(SIGNING), b"not json").unwrap();
        assert_eq!(kept_signing(&d, 0), None);
        assert!(!d.join(SIGNING).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_relay_learned_is_kept_with_the_pairing_and_the_key_is_made_once() {
        let d = dir();
        std::fs::write(d.join("pairing.json"), r#"{"addresses":["10.0.0.2:47611"],"fingerprint":"f","token":"t","machineName":"Mac","deviceId":"s-1"}"#).unwrap();
        let rs = proto::RelayState {
            address: "relay.example".into(),
            host_id: "abc".into(),
            reach: proto::RelayReach::Online,
            problem: None,
            retry_at: None,
            lumen: true,
        };
        let got = learn(&d, Some(&rs)).expect("a change");
        assert_eq!(got.unwrap().host_id, "abc");
        assert!(learn(&d, Some(&rs)).is_none(), "the same relay again is no change");
        let v: Value = serde_json::from_slice(&std::fs::read(d.join("pairing.json")).unwrap()).unwrap();
        assert_eq!((v["relay"].as_str(), v["hostId"].as_str(), v["token"].as_str()), (Some("relay.example"), Some("abc"), Some("t")));
        assert!(learn(&d, None).is_none(), "a relay that went is kept");
        // Round 26 (item 19): the computer's addresses as it says them now are kept too, and nothing else is lost.
        let moved = vec!["192.168.1.100:47611".to_string(), "DELTA.local:47611".to_string()];
        assert_eq!(learn_addresses(&d, &moved), Some(moved.clone()));
        assert!(learn_addresses(&d, &moved).is_none(), "the same addresses again are no change");
        assert!(learn_addresses(&d, &[]).is_none(), "no address at all changes nothing");
        let v: Value = serde_json::from_slice(&std::fs::read(d.join("pairing.json")).unwrap()).unwrap();
        assert_eq!(v["addresses"], json!(moved));
        assert_eq!((v["relay"].as_str(), v["token"].as_str()), (Some("relay.example"), Some("t")));
        let k1 = member_key(&d).unwrap().public_b64();
        let k2 = member_key(&d).unwrap().public_b64();
        // R20-PQ-IDS: the post-quantum key too, made once and read back the same; a file that is not a seed is left.
        let q1 = pq_key(&d).unwrap().public_b64();
        assert_eq!(q1, pq_key(&d).unwrap().public_b64());
        assert_eq!(std::fs::read(d.join("member-pq.key")).unwrap().len(), 32);
        let e = dir();
        std::fs::write(e.join("member-pq.key"), b"not a seed").unwrap();
        assert!(pq_key(&e).is_none());
        assert_eq!(std::fs::read(e.join("member-pq.key")).unwrap(), b"not a seed");
        assert_eq!(k1, k2);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let m = std::fs::metadata(d.join("member-key.der")).unwrap().permissions().mode();
            assert_eq!(m & 0o077, 0, "the key is the user's only");
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
