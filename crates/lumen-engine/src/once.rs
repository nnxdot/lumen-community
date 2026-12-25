//! REMOTE.md "Once only" (round 9): a message, a queue change or an answer that carries a `sendId` is done once,
//! however many times it arrives. A phone's outbox sends again whatever got no answer, with the same sendId, so a
//! reply lost on the way back never doubles a message.
//!
//! - **What is kept.** Each sendId taken, with its method, what it was for (the thread, or for `pending.answer` the
//!   request) and the reply given, in memory and in the database's own table, for 14 days and at most 5,000.
//! - **A second arrival** gets the first's reply and does nothing. One that comes while the first is still being done
//!   waits for it. A first that failed did nothing, so it is forgotten and the next arrival is done afresh.
//! - **Where.** In [`Engine::call`], before the method is routed: a computer in between keeps the sendId and passes it
//!   on unchanged, and the computer the thread is on keeps it too, so either leg may lose its reply.
//! - `pending.answer` with `seen` (an Allow that waited on a phone) is checked where the request is, by
//!   [`Engine::check_seen`]: still waiting, and equal to what the phone showed, field for field.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use lumen_proto::*;
use rusqlite::params;
use serde_json::Value;
use tokio::sync::{OnceCell, watch};

use crate::{
    engine::{ApiError, ApiResult, Engine, Late},
    util::now_ms,
};

/// `EngineInfo.features`: `sendId` on the six methods, and `seen` on `pending.answer`.
pub const FEATURE: &str = "send-once";
/// The methods that take a sendId.
pub const METHODS: &[&str] = &[
    ThreadSend::NAME,
    ThreadSteer::NAME,
    ThreadSendNow::NAME,
    ThreadRequeue::NAME,
    ThreadUnqueue::NAME,
    PendingAnswer::NAME,
];
/// How long a sendId is kept.
pub const KEEP_MS: i64 = 14 * 24 * 3600 * 1000;
/// How many are kept at most; the oldest go first.
pub const KEEP_MOST: usize = 5000;
/// The start of the message of a refused Allow whose request is not the one the phone showed.
pub const CHANGED: &str = "changed:";

const TABLE: &str =
    "CREATE TABLE IF NOT EXISTS once_ids(id TEXT PRIMARY KEY, at INTEGER NOT NULL, json TEXT NOT NULL);";

type Outcome = Option<Result<Value, (ErrorCode, String)>>;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Took {
    method: String,
    on: String,
    reply: Value,
    at: i64,
}

enum Slot {
    /// Being done now; its outcome comes on the channel.
    Doing {
        method: String,
        on: String,
        rx: watch::Receiver<Outcome>,
    },
    Done(Took),
}

/// The sendIds this engine took.
#[derive(Default)]
pub struct Ledger {
    slots: Mutex<HashMap<String, Slot>>,
    loaded: OnceCell<()>,
}

impl Ledger {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Slot>> {
        self.slots.lock().unwrap_or_else(|p| p.into_inner())
    }
    /// How many are kept (for tests).
    pub fn len(&self) -> usize {
        self.lock().values().filter(|s| matches!(s, Slot::Done(_))).count()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A sendId as REMOTE.md has it: 8 to 64 characters of A–Z a–z 0–9 _ -.
pub fn valid_send_id(s: &str) -> bool {
    (8..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Takes the Doing slot out again if the call that set it never finished (its future was dropped).
struct Doing<'a> {
    ledger: &'a Ledger,
    id: String,
    done: bool,
}

impl Drop for Doing<'_> {
    fn drop(&mut self) {
        if !self.done {
            let mut g = self.ledger.lock();
            if matches!(g.get(&self.id), Some(Slot::Doing { .. })) {
                g.remove(&self.id);
            }
        }
    }
}

impl Engine {
    /// The sendIds kept in the database, once, before the first is looked at.
    async fn once_load(&self) {
        self.once
            .loaded
            .get_or_init(|| async {
                let since = now_ms() - KEEP_MS;
                let rows = self
                    .store
                    .read(move |db| {
                        db.execute_batch(TABLE)?;
                        db.execute("DELETE FROM once_ids WHERE at < ?1", params![since])?;
                        let mut out = Vec::new();
                        for r in db
                            .prepare("SELECT id, json FROM once_ids")?
                            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                        {
                            out.push(r?);
                        }
                        Ok(out)
                    })
                    .await
                    .unwrap_or_default();
                let mut g = self.once.lock();
                for (id, json) in rows {
                    if let Ok(t) = serde_json::from_str::<Took>(&json) {
                        g.entry(id).or_insert(Slot::Done(t));
                    }
                }
            })
            .await;
    }

    /// The request done once by its sendId, or `None` when it carries none (or is not one of the six methods): then
    /// it is done as before.
    pub(crate) async fn once_call(
        self: &Arc<Self>,
        conn: u64,
        method: &str,
        p: &Value,
        late: Option<&Late>,
    ) -> Option<ApiResult<Value>> {
        if !METHODS.contains(&method) {
            return None;
        }
        let sid = p.get("sendId")?;
        let Some(sid) = sid.as_str().filter(|s| valid_send_id(s)) else {
            return Some(Err(ApiError::bad("sendId is 8 to 64 characters of A-Z, a-z, 0-9, _ and -")));
        };
        let on = p.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
        self.once_load().await;
        let other = || ApiError::bad("that sendId was used for another request");
        loop {
            // What to do, decided under the lock and acted on after it.
            enum Next {
                Answer(ApiResult<Value>),
                Wait(watch::Receiver<Outcome>),
                Do(watch::Sender<Outcome>),
            }
            let next = {
                let mut g = self.once.lock();
                match g.get(sid) {
                    Some(Slot::Done(t)) if t.method != method || t.on != on => Next::Answer(Err(other())),
                    Some(Slot::Done(t)) => Next::Answer(Ok(t.reply.clone())),
                    Some(Slot::Doing { method: m, on: o, .. }) if m != method || *o != on => Next::Answer(Err(other())),
                    Some(Slot::Doing { rx, .. }) => Next::Wait(rx.clone()),
                    None => {
                        let (tx, rx) = watch::channel::<Outcome>(None);
                        g.insert(sid.to_string(), Slot::Doing { method: method.to_string(), on: on.clone(), rx });
                        Next::Do(tx)
                    }
                }
            };
            let mut rx = match next {
                Next::Answer(r) => return Some(r),
                Next::Wait(rx) => rx,
                Next::Do(tx) => {
                    let mut guard = Doing { ledger: &self.once, id: sid.to_string(), done: false };
                    let r = Box::pin(self.call_routed(conn, method, p.clone(), late, None)).await;
                    self.once_record(sid, method, &on, &r);
                    guard.done = true;
                    let _ = tx.send(Some(r.as_ref().map(Value::clone).map_err(|e| (e.code, e.message.clone()))));
                    return Some(r);
                }
            };
            // The first is being done: its outcome, then its reply; a first that failed did nothing, so this one is
            // done afresh (the loop finds its slot gone).
            loop {
                let o = rx.borrow().clone();
                match o {
                    Some(Ok(v)) => return Some(Ok(v)),
                    Some(Err(_)) => break,
                    None => {}
                }
                if rx.changed().await.is_err() {
                    break;
                }
            }
            tokio::task::yield_now().await;
        }
    }

    /// Keeps a sendId whose request was done, in memory and on disk; forgets one whose request failed.
    fn once_record(&self, sid: &str, method: &str, on: &str, r: &ApiResult<Value>) {
        let mut g = self.once.lock();
        let Ok(v) = r else {
            g.remove(sid);
            return;
        };
        let t = Took { method: method.to_string(), on: on.to_string(), reply: v.clone(), at: now_ms() };
        let json = serde_json::to_string(&t).expect("serializes");
        g.insert(sid.to_string(), Slot::Done(t.clone()));
        let over = g.len() > KEEP_MOST;
        if over {
            let mut done: Vec<(i64, String)> = g
                .iter()
                .filter_map(|(k, s)| match s {
                    Slot::Done(t) => Some((t.at, k.clone())),
                    Slot::Doing { .. } => None,
                })
                .collect();
            done.sort();
            let extra = g.len().saturating_sub(KEEP_MOST);
            for (_, k) in done.into_iter().take(extra) {
                g.remove(&k);
            }
        }
        let (id, at) = (sid.to_string(), t.at);
        self.store.write(move |db| {
            db.execute_batch(TABLE)?;
            db.prepare_cached(
                "INSERT INTO once_ids(id, at, json) VALUES(?1, ?2, ?3) \
                 ON CONFLICT(id) DO UPDATE SET at=excluded.at, json=excluded.json",
            )?
            .execute(params![id, at, json])?;
            if over {
                db.execute(
                    "DELETE FROM once_ids WHERE id NOT IN (SELECT id FROM once_ids ORDER BY at DESC LIMIT ?1)",
                    params![KEEP_MOST as i64],
                )?;
            }
            Ok(())
        });
    }

    /// `pending.answer` with `seen`: the request must still wait here and be the one the phone showed, field for field.
    /// Called where the request is (after a method is routed). Nothing when `seen` is not given.
    pub(crate) fn check_seen(&self, p: &Value) -> ApiResult<()> {
        let Some(seen) = p.get("seen") else { return Ok(()) };
        if p.get("decision").and_then(Value::as_str) != Some(Decision::Allow.as_str()) {
            return Err(ApiError::bad("seen goes with an Allow only"));
        }
        let id = p.get("id").and_then(Value::as_str).unwrap_or_default();
        let st = self.lock();
        let changed = |why: &str| ApiError::conflict(format!("{CHANGED} {why}. Nothing was allowed."));
        let Some(tid) = st.pending_index.get(id) else {
            return Err(changed("the request no longer waits (it was answered or withdrawn)"));
        };
        let now = st
            .threads
            .get(tid)
            .and_then(|t| t.run.as_ref())
            .and_then(|r| r.pendings.iter().find(|x| x.pending.id() == Some(id)))
            .map(|x| serde_json::to_value(&x.pending).expect("serializes"));
        match now {
            None => Err(changed("the request no longer waits (it was answered or withdrawn)")),
            Some(v) if !matches!(v.get("type").and_then(Value::as_str), Some("request")) => {
                Err(ApiError::bad("seen is for a request"))
            }
            Some(v) if &v != seen => Err(changed("the request is not the one that was on screen")),
            Some(_) => Ok(()),
        }
    }
}
