//! The system's keystore, for the secrets of her own MCP servers (`docs/TOOLS.md`): a Mac's Keychain (a generic
//! password, service `Lumen Community MCP`), Windows' Credential Manager (a generic credential, `Lumen Community MCP/<account>`,
//! kept on this computer only), and on Linux the Secret Service of her session (GNOME Keyring, KWallet, KeePassXC:
//! an item with the attributes `service` = `Lumen Community MCP` and `account`, as `secret-tool` and libsecret name them),
//! only where one answers on the session's bus. Nowhere else: with none there is no keystore, and a server can hold
//! no secret. A secret is never written to a file by Lumen.
//!
//! Tests and the checkers use a stand-in held in this process's memory alone (`LUMEN_KEYSTORE_STANDIN=memory`): it
//! writes nothing anywhere and is gone when the engine stops.

/// The keystore's service name.
pub const SERVICE: &str = "Lumen Community MCP";

fn standin() -> bool {
    std::env::var("LUMEN_KEYSTORE_STANDIN").is_ok_and(|v| v == "memory" || v == "refuse" || v == "hang")
}

/// Round 16 (recover): stand-ins for a keystore that is there and refuses everything (`refuse`), and one that never
/// answers (`hang`), as a locked Keychain waiting on a person or a Credential Manager that is busy can.
fn standin_kind() -> String {
    std::env::var("LUMEN_KEYSTORE_STANDIN").unwrap_or_default()
}

/// Round 16 (recover): how long one call to the system's keystore may take: 20 s to read or take out, 60 s to keep
/// (where it may ask her, in the system's own prompt); `LUMEN_KEYSTORE_WAIT_MS` (100 to 120,000) for the checks.
fn wait(keep: bool) -> std::time::Duration {
    let ms = std::env::var("LUMEN_KEYSTORE_WAIT_MS").ok().and_then(|v| v.parse::<u64>().ok()).filter(|ms| (100..=120_000).contains(ms));
    std::time::Duration::from_millis(ms.unwrap_or(if keep { 60_000 } else { 20_000 }))
}

/// Calls the keystore on a thread of its own and waits at most [`wait`]: on the engine's runtime the wait lets the
/// runtime's other work go on (`block_in_place`), so a keystore that waits for a person never stalls the engine, and
/// one that doesn't answer is given up on with the reason. While a call it gave up on has still not come back, the
/// next ones are refused at once rather than each waiting again.
fn bounded<T: Send + 'static>(keep: bool, f: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    use std::sync::{
        Arc,
        atomic::{AtomicU8, AtomicU32, Ordering},
    };
    // Calls given up on that have not come back yet.
    static LATE: AtomicU32 = AtomicU32::new(0);
    if LATE.load(Ordering::SeqCst) > 0 {
        return Err("the system's keystore isn't answering (an earlier request to it hasn't come back)".into());
    }
    let limit = wait(keep);
    let (tx, rx) = std::sync::mpsc::channel();
    // 0 waiting, 1 came back, 2 given up: whichever side moves it from 0 first decides.
    let state = Arc::new(AtomicU8::new(0));
    let st = state.clone();
    std::thread::Builder::new()
        .name("lumen-keystore".into())
        .spawn(move || {
            let r = f();
            if st.compare_exchange(0, 1, Ordering::SeqCst, Ordering::SeqCst).is_err() {
                LATE.fetch_sub(1, Ordering::SeqCst);
            }
            let _ = tx.send(r);
        })
        .map_err(|e| format!("the keystore couldn't be asked: {e}"))?;
    let take = || rx.recv_timeout(limit);
    let got = match tokio::runtime::Handle::try_current() {
        Ok(h) if h.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => tokio::task::block_in_place(take),
        _ => take(),
    };
    if let Ok(r) = got {
        return Ok(r);
    }
    if state.compare_exchange(0, 2, Ordering::SeqCst, Ordering::SeqCst).is_ok() {
        LATE.fetch_add(1, Ordering::SeqCst);
        let secs = limit.as_millis() as f64 / 1000.0;
        eprintln!("lumen-engine: the system's keystore did not answer in {secs} s");
        return Err(format!("the system's keystore didn't answer in {secs} s"));
    }
    // It came back just as the wait ended.
    rx.recv().map_err(|_| "the keystore's answer was lost".to_string())
}

mod memory {
    use std::{collections::HashMap, sync::Mutex};
    static KEPT: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
    pub fn put(account: &str, secret: &str) -> Result<(), String> {
        KEPT.lock()
            .map_err(|_| "the stand-in is broken".to_string())?
            .get_or_insert_with(HashMap::new)
            .insert(account.into(), secret.into());
        Ok(())
    }
    pub fn get(account: &str) -> Option<String> {
        KEPT.lock().ok()?.as_ref()?.get(account).cloned()
    }
    pub fn delete(account: &str) {
        if let Ok(mut k) = KEPT.lock()
            && let Some(m) = k.as_mut()
        {
            m.remove(account);
        }
    }
}

/// Whether this computer has a keystore Lumen can keep a secret in. On Linux: whether a Secret Service answers now
/// (asked at most every 30 seconds; asking never shows an unlock prompt).
pub fn available() -> bool {
    // Only Linux's asks anything (its session's bus); a Mac and Windows always have theirs.
    standin() || if cfg!(target_os = "linux") { bounded(false, imp::answers).unwrap_or(false) } else { imp::answers() }
}

/// Keeps a secret under `account` (`<server id>/<key>`), replacing one kept there.
pub fn put(account: &str, secret: &str) -> Result<(), String> {
    put_in(SERVICE, account, secret)
}

/// The secret kept under `account`, or `None`.
pub fn get(account: &str) -> Option<String> {
    get_in(SERVICE, account)
}

/// Takes the secret kept under `account` out; nothing when there is none.
pub fn delete(account: &str) {
    delete_in(SERVICE, account)
}

/// The same under another service's name (CLOUD.md: `Lumen Community Cloud` for her providers' tokens).
pub fn put_in(service: &str, account: &str, secret: &str) -> Result<(), String> {
    let (service, account, secret) = (service.to_string(), account.to_string(), secret.to_string());
    if standin() {
        return match standin_kind().as_str() {
            "refuse" => Err("the keystore refused it (a stand-in)".into()),
            "hang" => bounded(true, || std::thread::sleep(std::time::Duration::from_secs(3600))).map(|_| ()),
            _ => memory::put(&format!("{service}\n{account}"), &secret),
        };
    }
    bounded(true, move || imp::put(&service, &account, &secret))?
}

pub fn get_in(service: &str, account: &str) -> Option<String> {
    let (service, account) = (service.to_string(), account.to_string());
    if standin() {
        return match standin_kind().as_str() {
            "refuse" => None,
            "hang" => bounded(false, || std::thread::sleep(std::time::Duration::from_secs(3600))).ok().and(None),
            _ => memory::get(&format!("{service}\n{account}")),
        };
    }
    bounded(false, move || imp::get(&service, &account)).ok().flatten()
}

pub fn delete_in(service: &str, account: &str) {
    let (service, account) = (service.to_string(), account.to_string());
    if standin() {
        if standin_kind() == "memory" {
            memory::delete(&format!("{service}\n{account}"));
        }
        return;
    }
    let _ = bounded(false, move || imp::delete(&service, &account));
}

#[cfg(target_os = "macos")]
mod imp {
    pub fn answers() -> bool {
        true
    }
    use security_framework::passwords::{delete_generic_password, get_generic_password, set_generic_password};

    pub fn put(service: &str, account: &str, secret: &str) -> Result<(), String> {
        set_generic_password(service, account, secret.as_bytes()).map_err(|e| format!("the Keychain refused: {e}"))
    }
    pub fn get(service: &str, account: &str) -> Option<String> {
        get_generic_password(service, account).ok().and_then(|b| String::from_utf8(b).ok())
    }
    pub fn delete(service: &str, account: &str) {
        let _ = delete_generic_password(service, account);
    }
}

#[cfg(windows)]
mod imp {
    pub fn answers() -> bool {
        true
    }
    use windows_sys::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
    };

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn target(service: &str, account: &str) -> Vec<u16> {
        wide(&format!("{service}/{account}"))
    }

    pub fn put(service: &str, account: &str, secret: &str) -> Result<(), String> {
        let mut name = target(service, account);
        let mut user = wide("Lumen Next");
        let mut blob = secret.as_bytes().to_vec();
        if blob.len() > 2560 {
            return Err("a secret is at most 2,560 bytes on Windows".into());
        }
        // SAFETY: every pointer is to a buffer on this stack that outlives the call; the rest of the struct is zero.
        unsafe {
            let mut c: CREDENTIALW = std::mem::zeroed();
            c.Type = CRED_TYPE_GENERIC;
            c.TargetName = name.as_mut_ptr();
            c.CredentialBlobSize = blob.len() as u32;
            c.CredentialBlob = blob.as_mut_ptr();
            c.Persist = CRED_PERSIST_LOCAL_MACHINE;
            c.UserName = user.as_mut_ptr();
            if CredWriteW(&c, 0) == 0 {
                return Err("Windows' Credential Manager refused it".into());
            }
        }
        Ok(())
    }

    pub fn get(service: &str, account: &str) -> Option<String> {
        let name = target(service, account);
        // SAFETY: `CredReadW` writes one pointer it allocates, freed with `CredFree` once its blob is copied.
        unsafe {
            let mut p: *mut CREDENTIALW = std::ptr::null_mut();
            if CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) == 0 || p.is_null() {
                return None;
            }
            let c = &*p;
            let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec();
            CredFree(p as *const _);
            String::from_utf8(bytes).ok()
        }
    }

    pub fn delete(service: &str, account: &str) {
        let name = target(service, account);
        // SAFETY: the name is a NUL-ended wide string on this stack.
        unsafe {
            CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0);
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::{
        collections::HashMap,
        sync::Mutex,
        time::{Duration, Instant},
    };

    use secret_service::{EncryptionType, blocking::SecretService};

    /// The last answer to "does a Secret Service answer", and when it was asked.
    static ASKED: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    const ASK_AGAIN: Duration = Duration::from_secs(30);

    fn attrs<'a>(service: &'a str, account: &'a str) -> HashMap<&'a str, &'a str> {
        HashMap::from([("service", service), ("account", account)])
    }

    fn connect<'a>() -> Result<SecretService<'a>, String> {
        SecretService::connect(EncryptionType::Dh).map_err(|e| format!("no Secret Service answers: {e}"))
    }

    pub fn answers() -> bool {
        if let Ok(g) = ASKED.lock()
            && let Some((at, yes)) = *g
            && at.elapsed() < ASK_AGAIN
        {
            return yes;
        }
        // A collection to keep items in, without unlocking it (unlocking may ask the person; that waits for a put).
        let yes = connect().is_ok_and(|ss| ss.get_any_collection().is_ok());
        if let Ok(mut g) = ASKED.lock() {
            *g = Some((Instant::now(), yes));
        }
        yes
    }

    pub fn put(service: &str, account: &str, secret: &str) -> Result<(), String> {
        let ss = connect()?;
        let c = ss.get_default_collection().or_else(|_| ss.get_any_collection()).map_err(|e| format!("the keystore has no collection: {e}"))?;
        // A locked keyring asks the person, in the system's own prompt.
        c.ensure_unlocked().map_err(|e| format!("the keystore is locked: {e}"))?;
        c.create_item(&format!("{service}: {account}"), attrs(service, account), secret.as_bytes(), true, "text/plain")
            .map(|_| ())
            .map_err(|e| format!("the keystore refused: {e}"))
    }

    pub fn get(service: &str, account: &str) -> Option<String> {
        let ss = connect().ok()?;
        let found = ss.search_items(attrs(service, account)).ok()?;
        let item = match found.unlocked.into_iter().next() {
            Some(i) => i,
            None => {
                let i = found.locked.into_iter().next()?;
                i.unlock().ok()?;
                i
            }
        };
        item.get_secret().ok().and_then(|b| String::from_utf8(b).ok())
    }

    pub fn delete(service: &str, account: &str) {
        let Ok(ss) = connect() else { return };
        let Ok(found) = ss.search_items(attrs(service, account)) else { return };
        for i in found.unlocked.iter().chain(found.locked.iter()) {
            let _ = i.delete();
        }
    }
}

#[cfg(not(any(target_os = "macos", windows, target_os = "linux")))]
mod imp {
    pub fn answers() -> bool {
        false
    }
    pub fn put(_service: &str, _account: &str, _secret: &str) -> Result<(), String> {
        Err("this computer has no keystore Lumen can use".into())
    }
    pub fn get(_service: &str, _account: &str) -> Option<String> {
        None
    }
    pub fn delete(_service: &str, _account: &str) {}
}

/// The Secret Service on Linux, against a real one: only with `LUMEN_TEST_SECRET_SERVICE=1`, in a D-Bus session of
/// the test's own with an unlocked keyring (`docs/BUILD.md`, "Linux"), never against the person's own session.
#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn a_secret_is_kept_replaced_read_and_taken_out_of_the_secret_service() {
        if std::env::var("LUMEN_TEST_SECRET_SERVICE").as_deref() != Ok("1") {
            eprintln!("skipped: LUMEN_TEST_SECRET_SERVICE=1 runs it in a session with a Secret Service");
            return;
        }
        let account = format!("test-{}/TOKEN", std::process::id());
        assert!(super::imp::answers());
        assert_eq!(super::imp::get(super::SERVICE, &account), None);
        super::imp::put(super::SERVICE, &account, "first").unwrap();
        assert_eq!(super::imp::get(super::SERVICE, &account).as_deref(), Some("first"));
        super::imp::put(super::SERVICE, &account, "second").unwrap();
        assert_eq!(super::imp::get(super::SERVICE, &account).as_deref(), Some("second"));
        // The same account under another service's name (CLOUD.md's `Lumen Community Cloud`) is another item: neither
        // reads, replaces nor takes out the other's.
        let cloud = "Lumen Community Cloud";
        assert_eq!(super::imp::get(cloud, &account), None);
        super::imp::put(cloud, &account, "cloud's").unwrap();
        assert_eq!(super::imp::get(super::SERVICE, &account).as_deref(), Some("second"));
        assert_eq!(super::imp::get(cloud, &account).as_deref(), Some("cloud's"));
        super::imp::delete(super::SERVICE, &account);
        assert_eq!(super::imp::get(super::SERVICE, &account), None);
        assert_eq!(super::imp::get(cloud, &account).as_deref(), Some("cloud's"));
        super::imp::delete(cloud, &account);
        assert_eq!(super::imp::get(cloud, &account), None);
    }
}
