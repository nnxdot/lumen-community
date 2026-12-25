//! The join of round 19's lanes: lane logic's [`Store`] and [`Core`] (`logic/store.rs`) over lane core's store
//! ([`Addons`]) and methods (the proxy, storage, posts, the events). Called once at the engine's start
//! ([`Engine::addon_logic_start`]); until then nothing of an add-on's logic runs.
//!
//! The mapping is by serde: logic's types carry the contract's field names, so core's manifest, parts and
//! permissions read straight into them; what logic doesn't know (core's `logic` permission, a part's screen fields)
//! is left aside.

use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};

use lumen_proto::*;
use serde_json::{Value, json};
use tokio::sync::broadcast;

use super::{
    Addons,
    logic::store::{self as ls, Core, CoreFuture, Fetched, Store},
};
use crate::engine::Engine;

/// Core's store as logic reads it.
pub struct StoreJoin {
    addons: Arc<Addons>,
    tx: broadcast::Sender<()>,
}

fn as_logic(a: &super::Addon) -> ls::Addon {
    ls::Addon {
        id: a.manifest.id.clone(),
        name: a.manifest.name.clone(),
        version: a.manifest.version.clone(),
        origin: a.origin.as_str().to_string(),
        hash: a.hash.clone(),
        logic: a.manifest.logic.clone(),
        parts: a.manifest.parts.iter().filter_map(|p| serde_json::to_value(p).ok().and_then(|v| serde_json::from_value(v).ok())).collect(),
        enabled: a.enabled,
    }
}

impl StoreJoin {
    pub fn new(addons: Arc<Addons>) -> Arc<Self> {
        let (tx, _) = broadcast::channel(64);
        let mut rx = addons.subscribe();
        let fwd = tx.clone();
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {
                        let _ = fwd.send(());
                    }
                    Err(broadcast::error::RecvError::Closed) => return,
                }
            }
        });
        Arc::new(Self { addons, tx })
    }
}

impl Store for StoreJoin {
    fn get(&self, id: &str) -> Option<ls::Addon> {
        self.addons.get(id).map(|a| as_logic(&a))
    }
    fn all(&self) -> Vec<ls::Addon> {
        let mut v: Vec<ls::Addon> = self.addons.all().iter().map(as_logic).collect();
        v.sort_by(|a, b| a.id.cmp(&b.id));
        v
    }
    fn granted(&self, id: &str) -> ls::Permissions {
        serde_json::to_value(self.addons.granted(id)).ok().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
    }
    fn active(&self, id: &str, part: &str) -> bool {
        // Core's rule: on, and every permission the part needs (logic, its events, notify) granted. An imported
        // add-on has no `logic` until she grants it one by one (§1.7), so its logic parts are inactive until then.
        self.addons.active(id, part)
    }
    fn files(&self, id: &str) -> ls::Files {
        self.addons.files(id).into_iter().collect()
    }
    fn subscribe(&self) -> broadcast::Receiver<()> {
        self.tx.subscribe()
    }
}

/// Core's methods as logic's host calls reach them. Holds the engine weakly (the engine holds this).
pub struct CoreJoin {
    engine: Weak<Engine>,
}

fn gone() -> String {
    "Lumen is stopping.".into()
}

impl Core for CoreJoin {
    fn fetch(&self, addon: &str, req: Value) -> CoreFuture<Fetched> {
        let e = self.engine.upgrade();
        let id = addon.to_string();
        Box::pin(async move {
            let e = e.ok_or_else(gone)?;
            let mut v = req;
            if let Some(o) = v.as_object_mut() {
                o.insert("id".into(), json!(id));
            }
            let p: AddonFetchParams = serde_json::from_value(v).map_err(|x| format!("The request doesn't read: {x}"))?;
            let r = e.addon_fetch(p).await?;
            Ok(Fetched { status: r.status, headers: r.headers.into_iter().collect::<HashMap<_, _>>(), body: r.body })
        })
    }
    fn storage(&self, addon: &str, op: &str, key: Option<String>, value: Option<Value>) -> CoreFuture<Value> {
        let e = self.engine.upgrade();
        let id = addon.to_string();
        let op = op.to_string();
        Box::pin(async move {
            let e = e.ok_or_else(gone)?;
            let o: AddonStorageOp = serde_json::from_value(json!(op)).map_err(|_| format!("Lumen has no storage.{op}"))?;
            let r = e.addons.storage(&id, o, key.as_deref(), value)?;
            Ok(match o {
                AddonStorageOp::Get => r.value.unwrap_or(Value::Null),
                AddonStorageOp::List => json!(r.keys.unwrap_or_default()),
                _ => Value::Null,
            })
        })
    }
    fn post(&self, addon: &str, thread_id: &str, text: &str) -> CoreFuture<Value> {
        let e = self.engine.upgrade();
        let p = AddonPostParams { id: addon.to_string(), thread_id: thread_id.to_string(), text: text.to_string() };
        Box::pin(async move {
            let e = e.ok_or_else(gone)?;
            let r = e.addon_post(p).map_err(|x| x.message)?;
            Ok(json!({"entryId": r.entry_id}))
        })
    }
    fn emit(&self, name: &str, data: Value) {
        let Some(e) = self.engine.upgrade() else { return };
        let mut d = data;
        // Logic sends a badge with no text as none: the event's `""` (and a tone for it).
        if name == "addon.badge"
            && let Some(o) = d.as_object_mut()
        {
            if !o.get("text").is_some_and(Value::is_string) {
                o.insert("text".into(), json!(""));
            }
            if !o.get("tone").is_some_and(|t| matches!(t.as_str(), Some("ok" | "warn" | "bad" | "info"))) {
                o.insert("tone".into(), json!("info"));
            }
        }
        let ev = match name {
            "addon.badge" => serde_json::from_value(d).map(Event::AddonBadge),
            "addon.usage" => serde_json::from_value(d).map(Event::AddonUsage),
            "addon.notify" => serde_json::from_value(d).map(Event::AddonNotify),
            "addon.say" => serde_json::from_value(d).map(Event::AddonSay),
            _ => return,
        };
        match ev {
            // `State::emit` never gives an add-on's event to a guest (set/door.rs guest event list).
            Ok(ev) => e.lock().emit(ev),
            Err(x) => eprintln!("lumen-engine: an add-on's {name} didn't read: {x}"),
        }
    }
}

impl Engine {
    /// Joins lane logic to lane core's store: once, at the engine's start.
    pub(crate) fn addon_logic_start(self: &Arc<Self>) {
        let store = StoreJoin::new(self.addons.clone());
        let core = Arc::new(CoreJoin { engine: Arc::downgrade(self) });
        self.addon_logic_join(store, core);
        // Round 26 (lane boat): the built-in add-on boat, and its task.
        self.boat_start();
    }
}
