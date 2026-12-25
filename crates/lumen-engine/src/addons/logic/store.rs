//! What lane logic needs from lane core (ADDONS.md §9), as a trait, and the few fields of the manifest it reads.
//!
//! **A stand-in.** Lane core builds the store (`addons/mod.rs`: `Addons::get`, `granted`, `active`, `files`,
//! `subscribe`) and its methods (`addon.fetch`, `addon.storage`, `addon.post`, the events). Until the lanes are
//! joined, logic codes against [`Store`] and [`Core`] here, and its tests use [`Memory`]. At the merge:
//! `impl logic::Store for Addons` (each method one line: `get` maps core's `Addon` into [`Addon`] through
//! serde, since the field names are the contract's), `impl logic::Core for Engine` over core's own functions, and
//! `Engine::addon_logic_join(store, core)` at the engine's start (`mod.rs`). Nothing else changes.

use std::{collections::HashMap, sync::Arc};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// ADDONS.md §3.2, as granted (or asked). Every field absent is nothing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Permissions {
    /// `"read"` or `"write"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threads: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub net: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<FileGrant>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub commands: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub notify: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub secrets: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<String>,
}

impl Permissions {
    pub fn reads_threads(&self) -> bool {
        matches!(self.threads.as_deref(), Some("read" | "write"))
    }
    pub fn writes_threads(&self) -> bool {
        self.threads.as_deref() == Some("write")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FileGrant {
    /// A project's name or id, or `*`.
    pub project: String,
    /// A glob relative to the project (`logs/**`).
    pub path: String,
    /// `"read"` or `"write"` (write also reads).
    pub mode: String,
}

/// §3.1's `match`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Match {
    pub project: Option<String>,
    pub agent: Option<String>,
    pub path: Option<String>,
    pub file: Option<String>,
    pub pattern: Option<String>,
    pub cron: Option<String>,
}

/// One part, with the fields logic reads (§3.1). Others are kept in `rest` and never read here.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Part {
    pub kind: String,
    pub id: String,
    pub handler: Option<String>,
    pub when: Option<String>,
    #[serde(rename = "match")]
    pub matches: Option<Match>,
    pub every: Option<u64>,
    /// `tools`: `"all"` or a list of agent ids.
    pub agents: Option<Value>,
    pub bots: Option<bool>,
    pub title: Option<String>,
    pub name: Option<String>,
    pub label: Option<String>,
    #[serde(flatten)]
    pub rest: serde_json::Map<String, Value>,
}

/// An add-on as logic sees it: its manifest's fields, the origin the engine set, and whether it is on.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Addon {
    pub id: String,
    pub name: String,
    pub version: String,
    /// `mine`, `agent` or `imported` (§1.7); set by the engine, never by the file.
    pub origin: String,
    pub hash: String,
    /// The path of `logic.js` in its files, if it has logic.
    pub logic: Option<String>,
    pub parts: Vec<Part>,
    pub enabled: bool,
}

impl Addon {
    pub fn part(&self, id: &str) -> Option<&Part> {
        self.parts.iter().find(|p| p.id == id)
    }
}

/// Its files by path.
pub type Files = HashMap<String, Vec<u8>>;

/// ADDONS.md §9: lane core's store, as lane logic uses it.
pub trait Store: Send + Sync + 'static {
    fn get(&self, id: &str) -> Option<Addon>;
    /// Every add-on (logic walks them for hooks, badges, usage and tools).
    fn all(&self) -> Vec<Addon>;
    fn granted(&self, id: &str) -> Permissions;
    /// A part may run: the add-on on, the part's permissions granted, and for `imported` the grants that let logic run.
    fn active(&self, id: &str, part: &str) -> bool;
    fn files(&self, id: &str) -> Files;
    /// Told whenever the list or a grant changes.
    fn subscribe(&self) -> tokio::sync::broadcast::Receiver<()>;
}

/// What core answers an `addon.fetch` (§4).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Fetched {
    pub status: u16,
    pub headers: HashMap<String, String>,
    /// base64
    pub body: String,
}

pub type CoreFuture<T> = std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, String>> + Send>>;

/// ADDONS.md §4's methods core owns, which logic's host calls go through: the proxy (§1.2: the granted hosts,
/// `{{secret:NAME}}` filled in by the engine, the caps), the store and posting. And its events.
pub trait Core: Send + Sync + 'static {
    fn fetch(&self, addon: &str, req: Value) -> CoreFuture<Fetched>;
    fn storage(&self, addon: &str, op: &str, key: Option<String>, value: Option<Value>) -> CoreFuture<Value>;
    fn post(&self, addon: &str, thread_id: &str, text: &str) -> CoreFuture<Value>;
    /// `addon.badge`, `addon.usage`, `addon.notify`, `addon.say` (§4), to her own devices only.
    fn emit(&self, name: &str, data: Value);
}

/// A store in memory: the tests', and the engine's until core's is joined (then it holds nothing, so no add-on runs).
#[derive(Default)]
pub struct Memory {
    pub inner: std::sync::Mutex<MemoryInner>,
    tx: std::sync::OnceLock<tokio::sync::broadcast::Sender<()>>,
}

#[derive(Default)]
pub struct MemoryInner {
    pub addons: HashMap<String, (Addon, Permissions, Files)>,
}

impl Memory {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }
    fn tx(&self) -> &tokio::sync::broadcast::Sender<()> {
        self.tx.get_or_init(|| tokio::sync::broadcast::channel(16).0)
    }
    /// Puts an add-on in (as an install allowed with `granted` would).
    pub fn put(&self, a: Addon, granted: Permissions, files: Files) {
        self.inner.lock().unwrap().addons.insert(a.id.clone(), (a, granted, files));
        let _ = self.tx().send(());
    }
    pub fn grant(&self, id: &str, p: Permissions) {
        if let Some(x) = self.inner.lock().unwrap().addons.get_mut(id) {
            x.1 = p;
        }
        let _ = self.tx().send(());
    }
    pub fn remove(&self, id: &str) {
        self.inner.lock().unwrap().addons.remove(id);
        let _ = self.tx().send(());
    }
}

/// The permission a part kind needs before it may run (§3.1, §3.2), beyond logic itself: the stand-in's rule (lane
/// core's `active` decides at the merge). A hook's events are implied by the hook; a badge reads threads; a
/// notify-action is a key on a notification.
pub fn part_needs(p: &Part, g: &Permissions) -> bool {
    match p.kind.as_str() {
        "badge" => g.reads_threads(),
        "notify-action" => g.notify,
        _ => true,
    }
}

impl Store for Memory {
    fn get(&self, id: &str) -> Option<Addon> {
        self.inner.lock().unwrap().addons.get(id).map(|x| x.0.clone())
    }
    fn all(&self) -> Vec<Addon> {
        let mut v: Vec<Addon> = self.inner.lock().unwrap().addons.values().map(|x| x.0.clone()).collect();
        v.sort_by(|a, b| a.id.cmp(&b.id));
        v
    }
    fn granted(&self, id: &str) -> Permissions {
        self.inner.lock().unwrap().addons.get(id).map(|x| x.1.clone()).unwrap_or_default()
    }
    fn active(&self, id: &str, part: &str) -> bool {
        let g = self.inner.lock().unwrap();
        let Some((a, perms, _)) = g.addons.get(id) else { return false };
        let Some(p) = a.part(part) else { return false };
        if !a.enabled {
            return false;
        }
        // §1.7: an imported add-on has screens only until she grants more; with nothing granted no logic runs.
        if a.origin == "imported" && perms == &Permissions::default() && p.handler.is_some() {
            return false;
        }
        part_needs(p, perms)
    }
    fn files(&self, id: &str) -> Files {
        self.inner.lock().unwrap().addons.get(id).map(|x| x.2.clone()).unwrap_or_default()
    }
    fn subscribe(&self) -> tokio::sync::broadcast::Receiver<()> {
        self.tx().subscribe()
    }
}
