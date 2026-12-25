//! Member phone alerts follow activity on the owner's desktop apps. Thread events, guest
//! devices and desktop notices never use this filter. Only a short-lived bit crosses a link.
use crate::engine::{Engine, State};
use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio_tungstenite::tungstenite::Utf8Bytes;
#[path = "desktop_idle.rs"]
mod idle;

const TTL: Duration = Duration::from_secs(10);
const KEY: &str = "phone-presence-v1";

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Policy {
    minutes: u32,
    always: bool,
    revision: u64,
    origin: String,
}
impl Default for Policy {
    fn default() -> Self {
        Self { minutes: 2, always: false, revision: 0, origin: String::new() }
    }
}
impl Policy {
    fn newer(&self, old: &Self) -> bool {
        matches!(self.minutes, 1 | 2 | 5 | 10)
            && self.origin.len() <= 128
            && self.revision < u64::MAX - 1
            && (self.revision, &self.origin) > (old.revision, &old.origin)
    }
}
#[derive(Default)]
pub(crate) struct Presence {
    pub shells: HashSet<u64>,
    policy: Policy,
    advertised: bool,
    // Measured by this process. No input content or application names.
    sample: Option<(Instant, Duration)>,
    peers: HashMap<String, (u64, Instant)>,
    pending: HashMap<Id, Alert>,
    pub muted: std::collections::VecDeque<String>,
}
impl Presence {
    pub fn disconnected(&mut self, id: u64) {
        self.shells.remove(&id);
        self.peers.retain(|_, (conn, _)| *conn != id);
    }
    fn local(&self) -> bool {
        !self.shells.is_empty()
            && self.sample.is_some_and(|(at, idle)| {
                at.elapsed() < TTL
                    && idle.saturating_add(at.elapsed()) < Duration::from_secs(self.policy.minutes as u64 * 60)
            })
    }
    pub fn active(&self) -> bool {
        !self.policy.always && (self.local() || self.peers.values().any(|(_, at)| at.elapsed() < TTL))
    }
    pub fn fill(&self, s: &mut AlertSettings) {
        s.phone_idle_minutes = Some(self.policy.minutes);
        s.always_phone = Some(self.policy.always);
    }
    pub fn hold(&mut self, a: &Alert) -> bool {
        let active = self.active();
        if active && matches!(a.kind, AlertKind::Review | AlertKind::Failure) {
            let kind = if a.kind == AlertKind::Review { "review" } else { "failure" };
            self.muted.push_back(format!("{}:{}:{}", a.thread_id, kind, a.at));
            if self.muted.len() > 300 {
                self.muted.pop_front();
            }
        }
        if matches!(a.kind, AlertKind::Request | AlertKind::Question) {
            self.pending.remove(&a.thread_id);
            if active && a.pending_id.is_some() {
                self.pending.insert(a.thread_id.clone(), a.clone());
            }
        }
        active
    }
}

impl State {
    pub(crate) fn tell_desktop(&mut self, only: Option<u64>) {
        if self.set.links.is_empty() {
            return;
        }
        let frame=Utf8Bytes::from(json!({"t":"desktop","active":!self.desktop.policy.always && self.desktop.local(),"policy":self.desktop.policy}).to_string());
        let ids: Vec<_> = self.set.links.values().map(|l| l.conn).filter(|c| only.is_none_or(|o| o == *c)).collect();
        for c in ids {
            self.push_to(c, frame.clone());
        }
    }

    fn release_phone(&mut self, settings: &AlertSettings) {
        if self.desktop.pending.is_empty() {
            return;
        }
        let blocked = settings.paused
            || settings
                .quiet
                .is_some_and(|q| crate::alerts::local_minute(self.clock.now()).is_some_and(|m| q.holds(m)));
        let active = self.desktop.active();
        for (tid, a) in std::mem::take(&mut self.desktop.pending) {
            if !active && (blocked || !settings.kinds.on(a.kind)) {
                continue;
            }
            let Some(t) = self.threads.get(&tid) else { continue };
            let s = crate::spawn::lift(self, t.rec.shell.clone());
            if s.done
                || s.snoozed_until.is_some()
                || s.attention.pending_id != a.pending_id
                || !matches!(
                    (s.attention.kind, a.kind),
                    (AttentionKind::Request, AlertKind::Request) | (AttentionKind::Question, AlertKind::Question)
                )
            {
                continue;
            }
            if active {
                self.desktop.pending.insert(tid, a);
                continue;
            }
            // No second desktop event, add-on event, channel post or guest push.
            self.deliver_push(&a, true);
            let ids: Vec<_> = self
                .conns
                .iter()
                .filter(|(id, c)| {
                    c.synced
                        && !self.set.is_peer_conn(**id)
                        && self.set.loaded
                        && c.device.as_deref().is_some_and(|d| self.set.is_member(d))
                })
                .map(|(id, _)| *id)
                .collect();
            self.seq += 1;
            let frame = Utf8Bytes::from(Event::Alert(AlertEvent { alert: a }).to_frame_json(self.seq));
            for id in ids {
                self.push_to(id, frame.clone());
            }
        }
    }
}
impl Engine {
    pub(crate) async fn start_desktop(self: &Arc<Self>, probe: Option<fn() -> Option<Duration>>) {
        if let Ok(raw) = self
            .store
            .read(|db| db.query_row("SELECT value FROM meta WHERE key=?1", [KEY], |r| r.get::<_, String>(0)))
            .await
            && let Ok(p) = serde_json::from_str::<Policy>(&raw)
            && p.newer(&Policy::default())
        {
            self.lock().desktop.policy = p;
        }
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            loop {
                let Some(e) = weak.upgrade() else { return };
                let needed = {
                    let st = e.lock();
                    !st.desktop.shells.is_empty()
                        && !st.desktop.policy.always
                        && (st.set.view.members.len() > 1 || !st.set.links.is_empty())
                };
                let sample = if !needed {
                    None
                } else {
                    tokio::task::spawn_blocking(probe.unwrap_or(idle::sample)).await.ok().flatten()
                };
                {
                    let mut st = e.lock();
                    let was = st.desktop.advertised;
                    st.desktop.sample = sample.map(|d| (Instant::now(), d));
                    st.desktop.advertised = st.desktop.local() && !st.desktop.policy.always;
                    if was || st.desktop.advertised {
                        st.tell_desktop(None);
                    }
                    if !st.desktop.pending.is_empty() {
                        let settings = e.alerts.lock().unwrap_or_else(|p| p.into_inner()).clone();
                        st.release_phone(&settings);
                    }
                }
                drop(e);
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        });
    }
    fn save_phone(&self, st: &mut State) {
        self.store.put_meta(KEY, serde_json::to_string(&st.desktop.policy).expect("phone policy"));
        st.tell_desktop(None);
    }
    pub(crate) fn phone_settings(&self, st: &mut State, minutes: Option<u32>, always: Option<bool>) {
        if minutes.is_none() && always.is_none() {
            return;
        }
        let p = &mut st.desktop.policy;
        p.revision = p.revision.saturating_add(1);
        p.origin = st.machine.id.clone();
        if let Some(v) = minutes {
            p.minutes = v;
        }
        if let Some(v) = always {
            p.always = v;
        }
        self.save_phone(st);
    }
    pub(crate) fn desktop_heard(&self, st: &mut State, peer: &str, conn: u64, v: &Value) {
        if !st.set.links.get(peer).is_some_and(|l| l.conn == conn) || !st.set.is_member(peer) {
            return;
        }
        if v["active"] == true {
            st.desktop.peers.insert(peer.into(), (conn, Instant::now()));
        } else {
            st.desktop.peers.remove(peer);
        }
        if let Ok(p) = serde_json::from_value::<Policy>(v["policy"].clone())
            && p.newer(&st.desktop.policy)
        {
            st.desktop.policy = p;
            self.save_phone(st);
            let mut settings = self.alerts.lock().unwrap_or_else(|p| p.into_inner()).clone();
            st.desktop.fill(&mut settings);
            st.emit(Event::Alerts(AlertsEvent { settings }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presence_expires_and_only_live_desktop_connections_count() {
        let mut d = Presence::default();
        d.sample = Some((Instant::now(), Duration::ZERO));
        assert!(!d.active());
        d.shells.insert(1);
        assert!(d.active());
        d.sample = Some((Instant::now(), Duration::from_secs(120)));
        assert!(!d.active());
        d.sample = Some((Instant::now() - TTL, Duration::ZERO));
        assert!(!d.active());
        d.peers.insert("other".into(), (2, Instant::now() - TTL));
        assert!(!d.active());
        d.peers.insert("other".into(), (3, Instant::now()));
        d.disconnected(2);
        assert!(d.active());
        d.policy.always = true;
        assert!(!d.active());
        d.policy.always = false;
        d.disconnected(3);
        assert!(!d.active());
    }
}
