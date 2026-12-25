//! Each link supplies only the originating engine's counters. Clients never
//! wait for a round trip, and a triangle of links cannot echo a total back.
//! The receiver applies its own calendar and rolling cutoffs, even offline.
use std::sync::Arc;

use lumen_proto::{Event, SpendEvent, Time};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{door, link};
use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    outside::{self, read::Bucket},
    schedules::when::DAY,
    spend::Rec,
};

pub(super) const METHOD: &str = "link.spending";
const PAGE: usize = 512;
const HISTORY: Time = 91 * DAY;

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Cache {
    pub recs: Vec<Rec>,
    pub buckets: Vec<Bucket>,
    revision: Option<Time>,
    #[serde(skip)]
    pending: Option<u64>,
    #[serde(skip)]
    again: bool,
    #[serde(skip)]
    checked: Time,
}

#[derive(Serialize, Deserialize)]
struct Query {
    after: Option<String>,
    revision: Option<Time>,
    offset: usize,
}

#[derive(Serialize, Deserialize)]
struct Page {
    reset: bool,
    recs: Vec<Rec>,
    more: bool,
    revision: Option<Time>,
    buckets: Vec<Bucket>,
    next: Option<usize>,
}

// Keep raw provider session identifiers local. The fingerprint lets another
// engine recognize the same session in a copied history.
pub(crate) fn fingerprint(id: &str) -> String {
    if id.is_empty() {
        return String::new();
    }
    let hash = ring::digest::digest(&ring::digest::SHA256, id.as_bytes());
    lumen_proto::link::b64url_encode(hash.as_ref())
}

// Only called by set_route for an authenticated computer link.
pub(super) fn page(engine: &Arc<Engine>, p: &Value) -> ApiResult<Value> {
    let q: Query = serde_json::from_value(p.clone()).map_err(|e| ApiError::bad(e.to_string()))?;
    let cutoff = engine.clock.now() - HISTORY;
    let (mut recs, reset, more, snap, sessions, disabled) = {
        let st = engine.lock();
        engine.warm_outside(&st);
        let ledger = &st.ledger;
        let start = q.after.as_ref().and_then(|id| ledger.recs.iter().rposition(|r| &r.id == id));
        let mut rows = ledger.recs[start.map_or(0, |i| i + 1)..].iter().filter(|r| r.at >= cutoff);
        let recs = rows.by_ref().take(PAGE).cloned().collect::<Vec<_>>();
        let more = rows.next().is_some();
        let snap = ledger.outside.snap();
        let sessions = if !more && !ledger.outside_off && snap.revision != q.revision {
            outside::lumen_sessions(&st)
        } else {
            Default::default()
        };
        (recs, start.is_none(), more, snap, sessions, ledger.outside_off)
    };
    for r in &mut recs {
        r.session = r.session.as_deref().map(fingerprint);
    }
    // Keep the last good generation while a restarting peer warms up.
    let revision = if disabled { None } else { snap.revision.or(q.revision) };
    let mut buckets = vec![];
    let mut next = None;
    if !more && revision != q.revision && !disabled {
        let end = q.offset.saturating_add(PAGE).min(snap.buckets.len());
        for b in snap.buckets.get(q.offset..end).unwrap_or_default() {
            if b.hour < cutoff || sessions.get(&b.session).is_some_and(|from| b.hour + outside::read::HOUR > *from) {
                continue;
            }
            buckets.push(b.clone());
        }
        if end < snap.buckets.len() {
            next = Some(end);
        }
    }
    serde_json::to_value(Page { reset, recs, more, revision, buckets, next }).map_err(|e| ApiError::bad(e.to_string()))
}

pub(crate) fn notify(st: &mut State) {
    // Apps only. Forwarding the refresh to other links creates a feedback loop.
    door::emit_list(st, Event::Spend(SpendEvent { thread_id: None, crossed: None }));
}

pub(crate) fn refresh(engine: &Arc<Engine>, st: &mut State, peer: &str, force: bool) {
    let Some(link) = st.set.links.get(peer) else { return };
    let id = link.id;
    let Some(c) = st.set.peers.get_mut(peer).map(|c| &mut c.spending) else { return };
    let now = crate::util::now_ms();
    if !force && now - c.checked < outside::AGAIN {
        return;
    }
    if c.pending == Some(id) {
        c.again |= force;
        return;
    }
    c.checked = now;
    c.pending = Some(id);
    c.again = false;
    let after = c.recs.last().map(|r| r.id.clone());
    let revision = c.revision;
    let peer = peer.to_owned();
    let e = engine.clone();
    tokio::spawn(async move {
        let result = fetch(&e, &peer, Query { after, revision, offset: 0 }).await;
        let mut st = e.lock();
        if st.set.links.get(&peer).map(|l| l.id) != Some(id) {
            return;
        }
        let Some(c) = st.set.peers.get_mut(&peer).map(|c| &mut c.spending) else { return };
        c.pending = None;
        let again = c.again;
        if let Some(mut delta) = result {
            let changed = !delta.recs.is_empty() || (delta.reset && !c.recs.is_empty()) || delta.revision != c.revision;
            if delta.reset {
                c.recs.clear();
            }
            c.recs.append(&mut delta.recs);
            let cutoff = e.clock.now() - HISTORY;
            c.recs.retain(|r| r.at >= cutoff);
            if delta.revision != c.revision {
                c.buckets = delta.buckets;
                c.revision = delta.revision;
            }
            if changed {
                notify(&mut st);
            }
        }
        if again {
            refresh(&e, &mut st, &peer, true);
        }
    });
}

// Commit only complete generations. A dropped link leaves the previous cache intact.
async fn fetch(e: &Arc<Engine>, peer: &str, mut q: Query) -> Option<Page> {
    let mut delta = Page { reset: false, recs: vec![], more: false, revision: None, buckets: vec![], next: None };
    loop {
        let reply = link::call(e, peer, METHOD, serde_json::to_value(&q).ok()?).await.ok()?;
        let mut page: Page = serde_json::from_value(reply).ok()?;
        if page.reset && !delta.recs.is_empty() {
            return None;
        }
        if page.more && (page.recs.is_empty() || page.recs.last().map(|r| &r.id) == q.after.as_ref()) {
            return None;
        }
        delta.reset |= page.reset;
        if let Some(last) = page.recs.last() {
            q.after = Some(last.id.clone());
        }
        delta.recs.append(&mut page.recs);
        if page.more {
            continue;
        }
        if q.offset != 0 && page.revision != delta.revision {
            return None;
        }
        delta.revision = page.revision;
        delta.buckets.append(&mut page.buckets);
        let Some(offset) = page.next else { return Some(delta) };
        if offset <= q.offset {
            return None;
        }
        q.offset = offset;
    }
}
