//! Add-ons (`docs/ADDONS.md`, round 19, lane addons-core): kept by the engine, synced to every device, never run
//! outside it.
//!
//! **The internal API other lanes build on** (ADDONS.md §9), on [`Addons`], which the engine holds as
//! `Engine::addons` (an `Arc`, so a lane may keep its own handle):
//!
//! - [`Addons::get`]`(id) -> Option<Addon>`: the add-on in use (never a held version or an install card).
//! - [`Addons::granted`]`(id) -> AddonPermissions`: what she granted (empty for none, or an add-on that isn't there).
//! - [`Addons::active`]`(id, part) -> bool`: the part runs: the add-on is on, and every permission the part needs
//!   (logic, its events, notify) is granted.
//! - [`Addons::files`]`(id) -> Files`: its files by path, `addon.json` among them.
//! - [`Addons::subscribe`]`() -> broadcast::Receiver<AddonChange>`: what changed, as it changes.
//! - For the logic lane's host calls, which must go through the same rules as a screen's: [`Addons::storage`] (an
//!   add-on's own store, nothing of another's), and `Engine::addon_fetch` (the proxy, `fetch.rs`: granted hosts only,
//!   secrets filled in by the engine and scrubbed from what comes back).
//!
//! **On disk**, in the engine's home: `addons/<id>/addon.json` (what the engine keeps of it: [`Kept`]),
//! `addons/<id>/held.json` (a version waiting for her allow), `addons/<id>/storage.json`, `addons/<id>/secrets.json`
//! (readable by the user only; never sent anywhere but into a fetch), `addons/blobs/<sha256>` (every file, by its
//! hash), and `addons/cards.json` (install cards waiting in threads, each with its bundle).
//!
//! Lock order: this module's lock may be taken while the engine's state is locked (`thread.open` lists the install
//! cards), never the other way round: nothing here locks the state.

pub mod boat;
pub mod examples;
pub mod fetch;
pub mod gallery;
pub mod join;
pub mod logic;
pub mod look;
pub mod methods;
pub mod tool;
pub mod words;

use std::{
    collections::{BTreeMap, VecDeque},
    path::{Path, PathBuf},
    sync::Mutex,
    time::Instant,
};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::broadcast;

/// An add-on's files by path, `addon.json` among them.
pub type Files = BTreeMap<String, Vec<u8>>;

/// What changed (`Addons::subscribe`). Every change also sends the `addons` event to devices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddonChange {
    /// New, or a new version in use.
    Installed(String),
    /// What it may do changed: a grant, a revoke, on or off (here or on one device).
    Granted(String),
    /// A new version is held back for her allow (the old one keeps running).
    Held(String),
    Removed(String),
}

impl AddonChange {
    pub fn id(&self) -> &str {
        match self {
            AddonChange::Installed(i) | AddonChange::Granted(i) | AddonChange::Held(i) | AddonChange::Removed(i) => i,
        }
    }
}

/// An add-on as the engine keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    #[serde(default)]
    pub project: Option<Id>,
    #[serde(default)]
    pub history: Vec<Bundle>,
    pub manifest: AddonManifest,
    pub origin: AddonOrigin,
    pub hash: String,
    /// path → sha256 (hex) of every file, `addon.json` among them.
    pub index: BTreeMap<String, String>,
    pub granted: AddonPermissions,
    pub enabled: bool,
    #[serde(default)]
    pub devices: BTreeMap<String, bool>,
    pub installed_at: Time,
    pub updated_at: Time,
}

/// A bundle not in use yet: a held update, or an install card's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bundle {
    pub manifest: AddonManifest,
    pub hash: String,
    pub index: BTreeMap<String, String>,
}

/// An install card waiting in a thread, with the bundle it would install.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub pending: AddonPending,
    pub bundle: Bundle,
    /// Who it would be from: `agent` (the `addon` tool), `mine` (one of Lumen's examples).
    #[serde(default = "agent_origin")]
    pub origin: AddonOrigin,
}

fn agent_origin() -> AddonOrigin {
    AddonOrigin::Agent
}

/// The add-on in use, as other lanes read it.
#[derive(Debug, Clone, PartialEq)]
pub struct Addon {
    pub manifest: AddonManifest,
    pub origin: AddonOrigin,
    pub hash: String,
    pub granted: AddonPermissions,
    pub enabled: bool,
    pub devices: BTreeMap<String, bool>,
    pub held: Option<AddonHeld>,
}

impl Addon {
    /// Shown on a device: on as a whole and not turned off there.
    pub fn on_for(&self, device: Option<&str>) -> bool {
        self.enabled && device.and_then(|d| self.devices.get(d)).copied().unwrap_or(true)
    }
}

#[derive(Default)]
struct St {
    list: BTreeMap<String, Kept>,
    held: BTreeMap<String, Bundle>,
    cards: Vec<Card>,
    /// `addon.fetch` calls in the last minute, per add-on (ADDONS.md §1.9).
    fetches: BTreeMap<String, VecDeque<Instant>>,
    /// Hook runs in the last minute, per add-on (`Addons::hook_turn`, for the logic lane).
    hooks: BTreeMap<String, VecDeque<Instant>>,
}

/// The add-ons the engine keeps. See the module's words.
pub struct Addons {
    home: PathBuf,
    st: Mutex<St>,
    tx: broadcast::Sender<AddonChange>,
    /// Round 26 (lane boat): what the built-in add-on boat knows of boat's sandboxes (`boat/mod.rs`).
    pub(crate) boat: boat::Boat,
}

pub(crate) fn sha256_hex(b: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, b).as_ref().iter().map(|x| format!("{x:02x}")).collect()
}

/// The bundle's hash (ADDONS.md §2): the SHA-256 of the sorted `path\0sha256\n` lines.
pub fn bundle_hash(index: &BTreeMap<String, String>) -> String {
    let mut s = String::new();
    for (p, h) in index {
        s.push_str(p);
        s.push('\0');
        s.push_str(h);
        s.push('\n');
    }
    sha256_hex(s.as_bytes())
}

fn write_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

fn pretty<T: Serialize>(v: &T) -> Vec<u8> {
    let mut b = serde_json::to_vec_pretty(v).expect("serializes");
    b.push(b'\n');
    b
}

/// Readable by this user only.
fn private(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = path;
}

impl Addons {
    pub fn new(home: &Path) -> Addons {
        let (tx, _) = broadcast::channel(64);
        Addons { home: home.join("addons"), st: Mutex::new(St::default()), tx, boat: boat::Boat::default() }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, St> {
        self.st.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn dir(&self, id: &str) -> PathBuf {
        self.home.join(id)
    }

    fn blob(&self, sha: &str) -> PathBuf {
        self.home.join("blobs").join(sha)
    }

    // ---------------------------------------------------------------------------------------------------------------
    // The internal API (ADDONS.md §9)

    /// The add-on in use.
    /// When its switch last changed (or its bundle was put in again). Round 27: Boat's default (Sam's 64).
    pub fn updated_at(&self, id: &str) -> Option<Time> {
        self.lock().list.get(id).map(|k| k.updated_at)
    }

    pub fn get(&self, id: &str) -> Option<Addon> {
        let st = self.lock();
        let k = st.list.get(id)?;
        Some(Addon {
            manifest: k.manifest.clone(),
            origin: k.origin,
            hash: k.hash.clone(),
            granted: k.granted.clone(),
            enabled: k.enabled,
            devices: k.devices.clone(),
            held: st.held.get(id).map(|b| held_of(k, b)),
        })
    }

    /// Every add-on in use, by id.
    pub fn all(&self) -> Vec<Addon> {
        let ids: Vec<String> = self.lock().list.keys().cloned().collect();
        ids.iter().filter_map(|i| self.get(i)).collect()
    }

    /// What she granted.
    pub fn granted(&self, id: &str) -> AddonPermissions {
        self.lock().list.get(id).map(|k| k.granted.clone()).unwrap_or_default()
    }

    /// The part runs on the computer: the add-on is on and the part has every permission it needs.
    pub(crate) fn project_scope(&self, id: &str) -> Option<Id> {
        self.lock().list.get(id).and_then(|k|k.project.clone())
    }

    pub fn active(&self, id: &str, part: &str) -> bool {
        let st = self.lock();
        let Some(k) = st.list.get(id) else { return false };
        let Some(p) = k.manifest.part(part) else { return false };
        k.enabled && part_inactive(&k.manifest, p, &k.granted).is_none()
    }

    /// Its files by path (`addon.json` among them); empty for none.
    pub fn files(&self, id: &str) -> Files {
        let index = match self.lock().list.get(id) {
            Some(k) => k.index.clone(),
            None => return Files::new(),
        };
        self.read_index(&index)
    }

    /// What changes, as it changes.
    pub fn subscribe(&self) -> broadcast::Receiver<AddonChange> {
        self.tx.subscribe()
    }

    /// A hook may run now (ADDONS.md §1.9: 10 runs a minute per add-on): counts it when it may.
    pub fn hook_turn(&self, id: &str) -> bool {
        let mut st = self.lock();
        turn(st.hooks.entry(id.to_string()).or_default(), ADDON_HOOK_PER_MINUTE)
    }

    pub(crate) fn fetch_turn(&self, id: &str) -> bool {
        let mut st = self.lock();
        turn(st.fetches.entry(id.to_string()).or_default(), ADDON_FETCH_PER_MINUTE)
    }

    // ---------------------------------------------------------------------------------------------------------------
    // Files and the store

    fn read_index(&self, index: &BTreeMap<String, String>) -> Files {
        index
            .iter()
            .filter_map(|(p, sha)| {
                let b = std::fs::read(self.blob(sha)).ok()?;
                (sha256_hex(&b) == *sha).then(|| (p.clone(), b))
            })
            .collect()
    }

    /// Keeps a bundle's files by hash; its index and hash. `addon.json` is the manifest as the engine reads it.
    pub(crate) fn keep_bundle(&self, manifest: &AddonManifest, files: &Files) -> std::io::Result<Bundle> {
        let mut index = BTreeMap::new();
        let mut all: Files = files.iter().filter(|(p, _)| *p != ADDON_MANIFEST_FILE).map(|(p, b)| (p.clone(), b.clone())).collect();
        all.insert(ADDON_MANIFEST_FILE.to_string(), pretty(manifest));
        for (p, b) in &all {
            let sha = sha256_hex(b);
            let at = self.blob(&sha);
            if !at.exists() {
                write_file(&at, b)?;
            }
            index.insert(p.clone(), sha);
        }
        Ok(Bundle { manifest: manifest.clone(), hash: bundle_hash(&index), index })
    }

    fn save(&self, st: &St, id: &str) {
        let d = self.dir(id);
        match st.list.get(id) {
            Some(k) => {
                let _ = write_file(&d.join("addon.json"), &pretty(k));
            }
            None => {
                let _ = std::fs::remove_dir_all(&d);
            }
        }
        match st.held.get(id) {
            Some(b) => {
                let _ = write_file(&d.join("held.json"), &pretty(b));
            }
            None => {
                let _ = std::fs::remove_file(d.join("held.json"));
            }
        }
    }

    fn save_cards(&self, st: &St) {
        let _ = write_file(&self.home.join("cards.json"), &pretty(&st.cards));
    }

    /// Reads what is kept, at start. An add-on whose files don't read whole stays off and says so in the log.
    pub fn load(&self) {
        let mut st = self.lock();
        if let Ok(rd) = std::fs::read_dir(&self.home) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name == "blobs" || !e.path().is_dir() {
                    continue;
                }
                let read = |f: &str| std::fs::read(e.path().join(f)).ok();
                match read("addon.json").and_then(|b| serde_json::from_slice::<Kept>(&b).ok()) {
                    Some(k) if k.manifest.id == name => {
                        if let Some(b) = read("held.json").and_then(|b| serde_json::from_slice::<Bundle>(&b).ok()) {
                            st.held.insert(name.clone(), b);
                        }
                        st.list.insert(name, k);
                    }
                    _ => eprintln!("lumen-engine: an add-on's record could not be read: {}", e.path().display()),
                }
            }
        }
        st.cards = std::fs::read(self.home.join("cards.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
    }

    // ---------------------------------------------------------------------------------------------------------------
    // What devices are told

    pub fn info(&self, id: &str) -> Option<AddonInfo> {
        let st = self.lock();
        let k = st.list.get(id)?;
        Some(info_of(k, st.held.get(id), self.secrets_set(id)))
    }

    pub fn infos(&self) -> Vec<AddonInfo> {
        let ids: Vec<String> = self.lock().list.keys().cloned().collect();
        ids.iter().filter_map(|i| self.info(i)).collect()
    }

    /// Her add-ons, counted against ADDONS.md §1.9's 50: a built-in one (round 26, `boat`) isn't one of them.
    pub(crate) fn len(&self) -> usize {
        self.lock().list.iter().filter(|(id, k)| !boat::kept_built_in(id, k)).count()
    }

    /// The add-on is one Lumen carries itself (round 26, `boat`): turned off, never removed, exported or written over.
    pub(crate) fn is_built_in(&self, id: &str) -> bool {
        self.lock().list.get(id).is_some_and(|k| boat::kept_built_in(id, k))
    }

    /// The files of the version in use, when the hash is that version's.
    pub fn files_by_hash(&self, id: &str, hash: &str) -> Option<Files> {
        let index = {
            let st = self.lock();
            let k = st.list.get(id)?;
            if k.hash != hash {
                return None;
            }
            k.index.clone()
        };
        Some(self.read_index(&index))
    }

    // ---------------------------------------------------------------------------------------------------------------
    // Changes (the methods in `methods.rs` call these after their checks)

    fn tell(&self, c: AddonChange) {
        let _ = self.tx.send(c);
    }

    /// Puts a bundle in use: new, or a new version taking the place of the one there (grants kept where the new
    /// version still asks for them).
    pub(crate) fn put(&self, b: Bundle, origin: AddonOrigin, grant: AddonPermissions, now: Time) -> AddonInfo {
        let id = b.manifest.id.clone();
        {
            let mut st = self.lock();
            let asked = b.manifest.asked();
            let (granted, enabled, devices, installed_at, origin) = match st.list.get(&id) {
                Some(k) => (k.granted.or(&grant).and(&asked), k.enabled, k.devices.clone(), k.installed_at, stricter(k.origin, origin)),
                None => (grant.and(&asked), true, BTreeMap::new(), now, origin),
            };
            let prev = st.list.get(&id);
            let mut history = prev.map(|p| p.history.clone()).unwrap_or_default();
            if let Some(k) = prev.filter(|k| k.hash != b.hash) {
                history.retain(|v| v.hash != k.hash && v.hash != b.hash);
                history.insert(0, Bundle {manifest:k.manifest.clone(),hash:k.hash.clone(),index:k.index.clone()});
                history.truncate(10);
            }
            let k = Kept {
                project: prev.and_then(|p|p.project.clone()),
                history,
                manifest: b.manifest,
                origin,
                hash: b.hash,
                index: b.index,
                granted,
                enabled,
                devices,
                installed_at,
                updated_at: now,
            };
            st.list.insert(id.clone(), k);
            st.held.remove(&id);
            self.save(&st, &id);
        }
        self.tell(AddonChange::Installed(id.clone()));
        self.info(&id).expect("just put")
    }

    pub(crate) fn hold(&self, b: Bundle) {
        let id = b.manifest.id.clone();
        {
            let mut st = self.lock();
            st.held.insert(id.clone(), b);
            self.save(&st, &id);
        }
        self.tell(AddonChange::Held(id));
    }

    pub(crate) fn held(&self, id: &str) -> Option<Bundle> {
        self.lock().held.get(id).cloned()
    }

    /// Drops a held version (`addon.keep`): the one in use stays.
    pub(crate) fn drop_held(&self, id: &str) -> Option<Bundle> {
        let b = {
            let mut st = self.lock();
            let b = st.held.remove(id);
            self.save(&st, id);
            b
        };
        self.tell(AddonChange::Granted(id.to_string()));
        b
    }

    /// A bundle as `addons.list` would show it, nothing granted (an install card's `addon`).
    pub(crate) fn preview_info(&self, b: &Bundle, origin: AddonOrigin, now: Time) -> AddonInfo {
        let k = Kept {
            project: None, history: vec![],
            manifest: b.manifest.clone(),
            origin,
            hash: b.hash.clone(),
            index: b.index.clone(),
            granted: AddonPermissions::default(),
            enabled: true,
            devices: BTreeMap::new(),
            installed_at: now,
            updated_at: now,
        };
        info_of(&k, None, Vec::new())
    }

    /// What a bundle adds over the version in use: new permissions and new part kinds (ADDONS.md §1.8). `None`: no
    /// add-on of that id is in use.
    pub(crate) fn adds(&self, m: &AddonManifest) -> Option<Vec<String>> {
        let st = self.lock();
        let k = st.list.get(&m.id)?;
        let mut adds = m.asked().minus(&k.manifest.asked());
        let old = k.manifest.kinds();
        for kind in m.kinds() {
            if !old.contains(&kind) {
                adds.push(format!("part:{}", kind.as_str()));
            }
        }
        Some(adds)
    }

    pub(crate) fn origin(&self, id: &str) -> Option<AddonOrigin> {
        self.lock().list.get(id).map(|k| k.origin)
    }

    /// Changes one add-on in place (grants, on and off); `None` when it isn't there.
    pub(crate) fn change<R>(&self, id: &str, f: impl FnOnce(&mut Kept) -> R, now: Time) -> Option<R> {
        let r = {
            let mut st = self.lock();
            let k = st.list.get_mut(id)?;
            let r = f(k);
            k.updated_at = now;
            self.save(&st, id);
            r
        };
        self.tell(AddonChange::Granted(id.to_string()));
        Some(r)
    }

    pub(crate) fn remove(&self, id: &str) -> bool {
        let had = {
            let mut st = self.lock();
            let had = st.list.remove(id).is_some();
            st.held.remove(id);
            st.cards.retain(|c| c.pending.addon_id != id);
            self.save(&st, id);
            self.save_cards(&st);
            had
        };
        if had {
            self.tell(AddonChange::Removed(id.to_string()));
        }
        had
    }

    pub(crate) fn add_card(&self, c: Card) {
        let mut st = self.lock();
        st.cards.retain(|x| !(x.pending.addon_id == c.pending.addon_id && x.pending.thread_id == c.pending.thread_id));
        st.cards.push(c);
        self.save_cards(&st);
    }

    pub(crate) fn take_card(&self, pending_id: &str) -> Option<Card> {
        let mut st = self.lock();
        let i = st.cards.iter().position(|c| c.pending.id == pending_id)?;
        let c = st.cards.remove(i);
        self.save_cards(&st);
        Some(c)
    }

    /// The card for an add-on's version, taken.
    pub(crate) fn take_card_for(&self, id: &str, version: &str) -> Option<Card> {
        let pid = self.lock().cards.iter().find(|c| c.pending.addon_id == id && c.pending.version == version).map(|c| c.pending.id.clone())?;
        self.take_card(&pid)
    }

    pub(crate) fn card(&self, pending_id: &str) -> Option<Card> {
        self.lock().cards.iter().find(|c| c.pending.id == pending_id).cloned()
    }

    /// The install cards waiting in a thread, as `thread.open` lists what waits.
    pub fn cards_in(&self, thread_id: &str) -> Vec<Pending> {
        self.lock().cards.iter().filter(|c| c.pending.thread_id == thread_id).map(|c| Pending::Addon(c.pending.clone())).collect()
    }

    pub fn bundle_files(&self, b: &Bundle) -> Files {
        self.read_index(&b.index)
    }

    // ---------------------------------------------------------------------------------------------------------------
    // Looks (Amendment 2, item 3): the themes an add-on's look parts put in the theme store

    /// Lane addons-gallery calls this when a `look` part puts a theme in the theme store, so `addon.remove` with
    /// `keepLooks: false` takes away only those.
    pub fn note_look(&self, id: &str, theme_id: &str) {
        let mut l = self.looks(id);
        if !l.iter().any(|t| t == theme_id) {
            l.push(theme_id.to_string());
            let _ = write_file(&self.dir(id).join("looks.json"), &pretty(&l));
        }
    }

    /// The themes its look parts put in the theme store.
    pub fn looks(&self, id: &str) -> Vec<String> {
        std::fs::read(self.dir(id).join("looks.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    // ---------------------------------------------------------------------------------------------------------------
    // Secrets (ADDONS.md §1.5): set by her, read only by the proxy

    fn secrets_path(&self, id: &str) -> PathBuf {
        self.dir(id).join("secrets.json")
    }

    fn secrets_read(&self, id: &str) -> BTreeMap<String, String> {
        std::fs::read(self.secrets_path(id)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn secrets_set(&self, id: &str) -> Vec<String> {
        self.secrets_read(id).into_keys().collect()
    }

    pub(crate) fn secret_set(&self, id: &str, name: &str, value: &str) -> std::io::Result<()> {
        let mut all = self.secrets_read(id);
        if value.is_empty() {
            all.remove(name);
        } else {
            all.insert(name.to_string(), value.to_string());
        }
        let p = self.secrets_path(id);
        write_file(&p, &pretty(&all))?;
        private(&p);
        Ok(())
    }

    /// The secrets a fetch may fill in: those set whose names are granted. Only `fetch.rs` reads values.
    pub(crate) fn secrets_for_fetch(&self, id: &str) -> BTreeMap<String, String> {
        let granted = self.granted(id).secrets;
        self.secrets_read(id).into_iter().filter(|(k, _)| granted.contains(k)).collect()
    }

    // ---------------------------------------------------------------------------------------------------------------
    // Storage (ADDONS.md §1.9: 1 MiB an add-on)

    /// An add-on's own small store. `Err` with words for a refusal.
    pub fn storage(&self, id: &str, op: AddonStorageOp, key: Option<&str>, value: Option<Value>) -> Result<AddonStorageReply, String> {
        if self.lock().list.get(id).is_none() {
            return Err(format!("no add-on {id}"));
        }
        let path = self.dir(id).join("storage.json");
        let mut all: BTreeMap<String, Value> =
            std::fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let need_key = || -> Result<String, String> {
            let k = key.ok_or("a key is needed")?;
            if k.is_empty() || k.chars().count() > ADDON_STORAGE_KEY_CHARS || k.chars().any(char::is_control) {
                return Err(format!("a key is 1 to {ADDON_STORAGE_KEY_CHARS} characters of plain text"));
            }
            Ok(k.to_string())
        };
        match op {
            AddonStorageOp::Get => Ok(AddonStorageReply { value: all.get(&need_key()?).cloned(), keys: None }),
            AddonStorageOp::List => Ok(AddonStorageReply { value: None, keys: Some(all.keys().cloned().collect()) }),
            AddonStorageOp::Set | AddonStorageOp::Delete => {
                let k = need_key()?;
                if op == AddonStorageOp::Set {
                    all.insert(k, value.unwrap_or(Value::Null));
                } else {
                    all.remove(&k);
                }
                let bytes = serde_json::to_vec(&all).expect("serializes");
                if bytes.len() > ADDON_STORAGE_BYTES {
                    return Err(format!("an add-on keeps at most {} KiB; this would be {} KiB", ADDON_STORAGE_BYTES / 1024, bytes.len() / 1024));
                }
                write_file(&path, &bytes).map_err(|e| format!("not kept: {e}"))?;
                Ok(AddonStorageReply::default())
            }
            AddonStorageOp::Unknown => Err("op is get, set, delete or list".into()),
        }
    }
}

/// The stricter of two origins: an imported add-on stays imported whoever updates it (ADDONS.md §1.7).
pub(crate) fn stricter(a: AddonOrigin, b: AddonOrigin) -> AddonOrigin {
    match (a, b) {
        (AddonOrigin::Mine, AddonOrigin::Mine) => AddonOrigin::Mine,
        (AddonOrigin::Mine | AddonOrigin::Agent, AddonOrigin::Mine | AddonOrigin::Agent) => AddonOrigin::Agent,
        _ => AddonOrigin::Imported,
    }
}

fn turn(q: &mut VecDeque<Instant>, most: usize) -> bool {
    let now = Instant::now();
    while q.front().is_some_and(|t| now.duration_since(*t).as_secs() >= 60) {
        q.pop_front();
    }
    if q.len() >= most {
        return false;
    }
    q.push_back(now);
    true
}

fn held_of(k: &Kept, b: &Bundle) -> AddonHeld {
    let mut adds = b.manifest.asked().minus(&k.manifest.asked());
    let old = k.manifest.kinds();
    for kind in b.manifest.kinds() {
        if !old.contains(&kind) {
            adds.push(format!("part:{}", kind.as_str()));
        }
    }
    AddonHeld { version: b.manifest.version.clone(), hash: b.hash.clone(), asked: b.manifest.asked(), adds }
}

/// The parts as a device is told of them, with whether each runs and why not.
pub(crate) fn parts_info(m: &AddonManifest, granted: &AddonPermissions, enabled: bool) -> Vec<AddonPartInfo> {
    m.parts
        .iter()
        .map(|p| {
            let why = if !enabled { Some("off".to_string()) } else { part_inactive(m, p, granted) };
            AddonPartInfo { part: p.clone(), active: why.is_none(), why }
        })
        .collect()
}

fn info_of(k: &Kept, held: Option<&Bundle>, secrets_set: Vec<String>) -> AddonInfo {
    let m = &k.manifest;
    AddonInfo {
        project: k.project.clone(),
        history: k.history.iter().map(|b| (b.hash.clone(),b.manifest.version.clone())).collect(),
        id: m.id.clone(),
        name: m.name.clone(),
        version: m.version.clone(),
        description: m.description.clone(),
        author: m.author.clone(),
        licence: m.licence.clone(),
        credits: m.credits.clone(),
        icon: m.icon.clone(),
        origin: k.origin,
        hash: k.hash.clone(),
        parts: parts_info(m, &k.granted, k.enabled),
        asked: m.asked(),
        granted: k.granted.clone(),
        enabled: k.enabled,
        // Names are filled in by the engine (`Engine::addon_info`), which knows her devices.
        devices: k.devices.iter().map(|(d, on)| (d.clone(), AddonDeviceOn { name: String::new(), on: *on })).collect(),
        logic: m.logic.is_some(),
        held: held.map(|b| held_of(k, b)),
        secrets_set,
        installed_at: k.installed_at,
        updated_at: k.updated_at,
    }
}
