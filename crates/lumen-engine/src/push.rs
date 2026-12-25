//! Push to a phone whose app is closed (`docs/PUSH.md`).
//!
//! - **Registering.** A device gives its push token and a key of its own (`push.register`, over its TLS connection).
//!   One registration per device, kept in the store's `meta` under `push`. It is forgotten when the push service says
//!   the token is gone, when the device unregisters, and when the device is no longer paired.
//! - **Sending.** When the engine raises an alert (`alerts.rs`, for a thread on this computer, after the person's
//!   kinds, quiet hours and Pause), each registered device gets one push: the alert's facts with the agent's and the
//!   computer's names, sealed to that device's key ([`lumen_relay_link::push::seal`]). The relay passes the sealed
//!   bytes to the push service; neither can read them.
//! - **Taking down.** While a pushed alert stands, the thread's next `shell` that ends it (answered anywhere, done,
//!   snoozed, gone) sends each device that got it a second, silent push that takes the notice down.
//! - **In the set** (SET.md, round 7). A member device's registration, and the end of one, travel to every computer
//!   of the set over the links (`{"t":"push"}`, on each link's start and each change; the newest of each device's
//!   wins), so the computer a thread lives on pushes to a phone that registered with another. A guest's never leaves
//!   the computer it paired with.
//! - **The task.** One task sends, one push at a time, through the relay's push route ([`PushLink`]), which it opens
//!   when there is something to send and closes after 30 s with nothing. With nothing to send it waits on its channel
//!   and holds no timer. A push that cannot go is not tried later: the Inbox has the alert.

use std::{collections::HashMap, sync::Arc, time::Duration};

use lumen_proto::*;
use lumen_relay_link::{
    Error as LinkError,
    push::{self as seal, PushLink, PushOutcome},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Utf8Bytes;

use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    util::cap_chars,
};

/// The key the registrations are kept under in the store's `meta`.
const META_KEY: &str = "push";
/// And when a member device's registration last ended, so an older copy carried in over a link cannot bring it back.
const GONE_KEY: &str = "pushGone";
/// Pushes waiting for the task at most; more are dropped (the Inbox has them).
const QUEUE: usize = 256;
/// The route to the relay is closed after this long with nothing to send.
const LINK_IDLE: Duration = Duration::from_secs(30);
/// How long the push service may hold a notice, or its take-down, for a phone that is off.
const TTL: u32 = 24 * 3600;
/// Alerts kept standing per thread, to take down later.
const STANDING_MOST: usize = 8;

/// One device's registration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Reg {
    pub device_id: Id,
    pub service: PushService,
    pub token: String,
    /// base64url, 32 bytes.
    pub key: String,
    pub since: Time,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_at: Option<Time>,
    /// LIVE.md (round 23): the device takes live cards' pushes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub live: bool,
}

/// A pushed alert that still stands: what to take down, and on which devices.
#[derive(Debug, Clone)]
struct Standing {
    alert_id: Id,
    kind: AlertKind,
    pending: Option<Id>,
    devices: Vec<Id>,
}

/// One push for the task.
#[derive(Debug)]
pub(crate) struct Job {
    device_id: Id,
    service: PushService,
    token: String,
    data: String,
    urgent: bool,
}

/// What the engine keeps for push, under the state's lock.
#[derive(Default)]
pub(crate) struct Tap {
    regs: Vec<Reg>,
    /// Member devices whose registration ended, and when (the set's computers share these with the registrations).
    gone: HashMap<Id, Time>,
    standing: HashMap<Id, Vec<Standing>>,
    tx: Option<mpsc::Sender<Job>>,
    problem: Option<(PushProblem, Time)>,
}

impl Tap {
    fn queue(&self, job: Job) {
        if let Some(tx) = &self.tx
            && tx.try_send(job).is_err()
        {
            eprintln!("lumen-engine: push: too many pushes waiting; one is dropped");
        }
    }
}

/// Whether a pushed alert still stands against its thread as it is now (the same rule as the shell's notices).
fn stands(s: &Standing, t: &ThreadShell) -> bool {
    if t.done || t.snoozed_until.is_some() {
        return false;
    }
    let kind = match t.attention.kind {
        AttentionKind::Request => AlertKind::Request,
        AttentionKind::Question => AlertKind::Question,
        AttentionKind::Failure => AlertKind::Failure,
        AttentionKind::Review => AlertKind::Review,
        _ => return false,
    };
    kind == s.kind && (!matches!(kind, AlertKind::Request | AlertKind::Question) || t.attention.pending_id == s.pending)
}

/// The alert made small enough to seal: the long fields shortened, step by step, until the message fits.
pub(crate) fn fit(msg: impl Fn(&Alert) -> PushMessage, alert: &Alert) -> Option<Vec<u8>> {
    let short = |s: &Option<String>, n: usize| {
        s.as_ref().map(|v| if v.chars().count() > n { format!("{}…", cap_chars(v, n)) } else { v.clone() })
    };
    for n in [usize::MAX, 1_500, 600, 200, 60] {
        let mut a = alert.clone();
        a.title = short(&Some(a.title.clone()), 200).unwrap_or_default();
        a.cwd = short(&a.cwd, 300.min(n));
        if n != usize::MAX {
            a.command = short(&a.command, n);
            a.detail = short(&a.detail, n);
            a.path = short(&a.path, n);
            a.url = short(&a.url, n);
        }
        let plain = serde_json::to_vec(&msg(&a)).ok()?;
        if plain.len() <= seal::PLAIN_MAX {
            return Some(plain);
        }
    }
    None
}

impl State {
    /// Every event, before it is sent: a `shell` that ends a pushed alert takes it down; `remote` (a device paired or
    /// removed) forgets the registrations of devices no longer paired.
    pub(crate) fn push_seen(&mut self, ev: &Event) {
        match ev {
            Event::Shell(s) => {
                let t = &s.thread;
                let Some(list) = self.push.standing.get_mut(&t.id) else { return };
                let (gone, kept): (Vec<Standing>, Vec<Standing>) = list.drain(..).partition(|x| !stands(x, t));
                *list = kept;
                if list.is_empty() {
                    self.push.standing.remove(&t.id);
                }
                for g in gone {
                    self.push_gone(&t.id, g);
                }
            }
            Event::ShellGone(g) => {
                if let Some(list) = self.push.standing.remove(&g.id) {
                    for s in list {
                        self.push_gone(&g.id, s);
                    }
                }
            }
            Event::Remote(_) => self.push_prune(),
            _ => {}
        }
    }

    /// Sends the take-down of one pushed alert to each device that got it.
    fn push_gone(&mut self, tid: &str, s: Standing) {
        let now = self.clock.now();
        let msg = PushMessage::Gone {
            alert_id: s.alert_id.clone(),
            thread_id: tid.to_string(),
            machine_id: self.machine.id.clone(),
            sent: now,
        };
        let plain = serde_json::to_vec(&msg).expect("serializes");
        for d in &s.devices {
            if let Some(job) = self.push_job(d, &plain, false) {
                self.push.queue(job);
            }
        }
    }

    /// Whether a device may have a registration here: paired here, or a device of the set.
    fn push_may(&self, device_id: &str) -> bool {
        self.devices.contains_key(device_id) || self.set.is_member(device_id)
    }

    /// Registrations of devices that are neither paired here nor in the set any more go.
    pub(crate) fn push_prune(&mut self) {
        let before = (self.push.regs.len(), self.push.gone.len());
        let regs = std::mem::take(&mut self.push.regs);
        self.push.regs = regs.into_iter().filter(|r| self.push_may(&r.device_id)).collect();
        if self.set.loaded {
            let gone = std::mem::take(&mut self.push.gone);
            self.push.gone = gone.into_iter().filter(|(d, _)| self.set.is_member(d)).collect();
        }
        if (self.push.regs.len(), self.push.gone.len()) != before {
            self.push_changed();
        }
    }

    /// What this computer tells the set's other computers: the registrations of member devices, and their ends.
    fn push_shared(&self) -> Utf8Bytes {
        let regs: Vec<&Reg> = self.push.regs.iter().filter(|r| self.set.is_member(&r.device_id)).collect();
        let gone: Vec<Value> =
            self.push.gone.iter().map(|(d, at)| serde_json::json!({ "deviceId": d, "at": at })).collect();
        Utf8Bytes::from(serde_json::json!({ "t": "push", "regs": regs, "gone": gone }).to_string())
    }

    /// Tells one link, or every link, the registrations this computer knows.
    pub(crate) fn push_tell(&mut self, only: Option<u64>) {
        if !self.set.loaded {
            return;
        }
        let f = self.push_shared();
        let conns: Vec<u64> = match only {
            Some(c) => vec![c],
            None => self.set.links.values().map(|l| l.conn).collect(),
        };
        for c in conns {
            self.push_to(c, f.clone());
        }
    }

    /// What another computer of the set told: for each member device, the newest of its registration and its end.
    pub(crate) fn push_heard(&mut self, v: &Value) {
        let mut changed = false;
        for g in v.get("gone").and_then(Value::as_array).into_iter().flatten() {
            let (Some(d), Some(at)) = (g.get("deviceId").and_then(Value::as_str), g.get("at").and_then(Value::as_i64))
            else {
                continue;
            };
            if !self.set.is_member(d) || self.push.gone.get(d).is_some_and(|t| *t >= at) {
                continue;
            }
            self.push.gone.insert(d.to_string(), at);
            self.push.regs.retain(|r| !(r.device_id == d && r.since <= at));
            changed = true;
        }
        for r in v.get("regs").and_then(Value::as_array).into_iter().flatten() {
            let Ok(r) = serde_json::from_value::<Reg>(r.clone()) else { continue };
            if !self.set.is_member(&r.device_id)
                || !seal::token_ok(&r.token)
                || seal::read_key(&r.key).is_none()
                || r.service == PushService::Unknown
                || self.push.gone.get(&r.device_id).is_some_and(|t| *t >= r.since)
            {
                continue;
            }
            let d = r.device_id.clone();
            match self.push.regs.iter().position(|x| x.device_id == d) {
                Some(i) if self.push.regs[i].since >= r.since => continue,
                Some(i) => self.push.regs[i] = Reg { last_at: None, ..r },
                None => self.push.regs.push(Reg { last_at: None, ..r }),
            }
            self.push.gone.remove(&d);
            changed = true;
        }
        if changed {
            self.push_changed();
        }
    }

    /// A sealed push for one device, when it is registered and still paired (or still a device of the set).
    fn push_job(&self, device_id: &str, plain: &[u8], urgent: bool) -> Option<Job> {
        if !self.push_may(device_id) {
            return None;
        }
        let r = self.push.regs.iter().find(|r| r.device_id == device_id)?;
        let key = seal::read_key(&r.key)?;
        let data = seal::seal(&key, device_id, plain)?;
        Some(Job { device_id: r.device_id.clone(), service: r.service, token: r.token.clone(), data, urgent })
    }

    /// Raised alongside an alert: one push to each registered device. Only for a thread on this computer: an alert
    /// passed on from another computer of the set is that computer's to push.
    pub(crate) fn push_alert(&mut self, alert: &Alert) {
        self.deliver_push(alert, false);
    }

    pub(crate) fn deliver_push(&mut self, alert: &Alert, members_only: bool) {
        if self.push.regs.is_empty() || self.push.tx.is_none() || !self.threads.contains_key(&alert.thread_id) {
            return;
        }
        let agent = self
            .agents
            .iter()
            .find(|a| a.id == alert.agent_id)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| alert.agent_id.clone());
        let (machine, machine_id, sent) = (self.machine.name.clone(), self.machine.id.clone(), self.clock.now());
        let make = |a: &Alert| PushMessage::Alert {
            alert: a.clone(),
            agent: cap_chars(&agent, 100),
            machine: cap_chars(&machine, 100),
            machine_id: machine_id.clone(),
            sent,
        };
        let Some(plain) = fit(make, alert) else { return };
        // SET.md: a guest gets pushes for this computer's threads and nothing else, never in a bot's name.
        let guest_plain = crate::set::door::guest_alert(self, alert).and_then(|a| fit(make, &a));
        let mut devices = Vec::new();
        let ids: Vec<Id> = self.push.regs.iter().map(|r| r.device_id.clone()).collect();
        for d in ids {
            if !self.set.loaded {
                continue;
            }
            let plain = if self.set.is_member(&d) {
                if !members_only && self.desktop.active() {
                    continue;
                }
                &plain
            } else {
                if members_only {
                    continue;
                }
                let Some(scope) = self.devices.get(&d).and_then(|r| r.guest.as_ref()) else { continue };
                if !self.set.guests.contains(&d) || !self.guest_can_watch(scope, &alert.thread_id) {
                    continue;
                }
                match &guest_plain {
                    Some(g) => g,
                    None => continue,
                }
            };
            if let Some(job) = self.push_job(&d, plain, true) {
                self.push.queue(job);
                devices.push(d);
            }
        }
        if devices.is_empty() {
            return;
        }
        let list = self.push.standing.entry(alert.thread_id.clone()).or_default();
        list.push(Standing {
            alert_id: alert.id.clone(),
            kind: alert.kind,
            pending: alert.pending_id.clone(),
            devices,
        });
        if list.len() > STANDING_MOST {
            list.remove(0);
        }
    }

    /// LIVE.md (round 23): the devices that take live cards' pushes (asked for them, still paired or of the set).
    pub(crate) fn push_live_devices(&self) -> Vec<Id> {
        if self.push.tx.is_none() {
            return Vec::new();
        }
        self.push
            .regs
            .iter()
            .filter(|r| r.live && self.push_may(&r.device_id) && self.set.loaded && self.set.is_member(&r.device_id))
            .map(|r| r.device_id.clone())
            .collect()
    }

    /// One live push to one device (its words already cut to fit).
    pub(crate) fn push_live(&mut self, device_id: &str, plain: &[u8], urgent: bool) {
        if self.set.loaded && self.set.is_member(device_id)
            && let Some(job) = self.push_job(device_id, plain, urgent)
        {
            self.push.queue(job);
        }
    }

    fn push_state(&self) -> PushState {
        let mut devices: Vec<PushDevice> = self
            .push
            .regs
            .iter()
            .filter(|r| self.push_may(&r.device_id))
            .map(|r| PushDevice {
                device_id: r.device_id.clone(),
                service: r.service,
                since: r.since,
                last_at: r.last_at,
            })
            .collect();
        devices.sort_by(|a, b| a.since.cmp(&b.since).then_with(|| a.device_id.cmp(&b.device_id)));
        let relay = self.remote.relay.address.is_some();
        let (problem, problem_at) = match self.push.problem {
            _ if !relay => (Some(PushProblem::NoRelay), None),
            Some((p, at)) => (Some(p), Some(at)),
            None => (None, None),
        };
        PushState { relay, devices, problem, problem_at }
    }

    fn push_mine(&self, device: &str) -> PushMine {
        let s = self.push_state();
        PushMine { registered: s.devices.iter().any(|d| d.device_id == device), relay: s.relay, problem: s.problem }
    }

    /// The registrations changed: kept, and the local apps hear of it.
    fn push_changed(&mut self) {
        let json = serde_json::to_string(&self.push.regs).expect("serializes");
        self.store.put_meta(META_KEY, json);
        let gone = serde_json::to_string(&self.push.gone).expect("serializes");
        self.store.put_meta(GONE_KEY, gone);
        // The set's other computers hear it too (a guest's registration is never told).
        self.push_tell(None);
        let push = self.push_state();
        self.emit(Event::Push(PushEvent { push }));
    }

    fn push_problem(&mut self, p: Option<PushProblem>) {
        let now = self.clock.now();
        if self.push.problem.map(|x| x.0) == p {
            return;
        }
        self.push.problem = p.map(|p| (p, now));
        let push = self.push_state();
        self.emit(Event::Push(PushEvent { push }));
    }
}

fn params<T: serde::de::DeserializeOwned>(v: Value) -> ApiResult<T> {
    let v = if v.is_null() { Value::Object(Default::default()) } else { v };
    serde_json::from_value(v).map_err(|e| ApiError::bad(e.to_string()))
}

fn ok<T: Serialize>(v: T) -> ApiResult<Value> {
    Ok(serde_json::to_value(v).expect("reply serializes"))
}

impl Engine {
    /// Reads the registrations and starts the task that sends. Called once when the engine starts.
    pub(crate) async fn push_start(self: &Arc<Self>) {
        let found = self
            .store
            .read(|db| {
                use rusqlite::OptionalExtension;
                db.query_row("SELECT value FROM meta WHERE key=?1", [META_KEY], |r| r.get::<_, String>(0)).optional()
            })
            .await
            .ok()
            .flatten();
        let regs: Vec<Reg> = match found.map(|j| serde_json::from_str(&j)) {
            Some(Ok(r)) => r,
            Some(Err(e)) => {
                eprintln!("lumen-engine: the push registrations could not be read: {e}");
                Vec::new()
            }
            None => Vec::new(),
        };
        let gone: HashMap<Id, Time> = self
            .store
            .read(|db| {
                use rusqlite::OptionalExtension;
                db.query_row("SELECT value FROM meta WHERE key=?1", [GONE_KEY], |r| r.get::<_, String>(0)).optional()
            })
            .await
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default();
        let (tx, rx) = mpsc::channel(QUEUE);
        {
            let mut st = self.lock();
            st.push.regs = regs;
            st.push.gone = gone;
            st.push.tx = Some(tx);
        }
        tokio::spawn(run(self.clone(), rx));
    }

    /// `push.*`, for a device (`Some`) or a local connection.
    pub(crate) fn push_call(&self, device: Option<&str>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        Some(match method {
            PushRegister::NAME => (|| {
                let p: PushRegisterParams = params(p)?;
                let Some(d) = device else { return Err(ApiError::bad("only a paired device registers for push")) };
                if !seal::token_ok(&p.token) {
                    return Err(ApiError::bad("the token must be 1 to 4,096 printable characters"));
                }
                if seal::read_key(&p.key).is_none() {
                    return Err(ApiError::bad("the key must be 32 bytes, base64url"));
                }
                if p.service == PushService::Unknown {
                    return Err(ApiError::bad("not a push service this engine knows"));
                }
                let mut st = self.lock();
                if !st.push_may(d) {
                    return Err(ApiError::new(ErrorCode::Unauthorized, "this device is not paired"));
                }
                let now = st.clock.now();
                let same = st.push.regs.iter().any(|r| r.device_id == d && r.token == p.token && r.key == p.key && r.live == p.live);
                if !same {
                    st.push.regs.retain(|r| r.device_id != d);
                    st.push.gone.remove(d);
                    st.push.regs.push(Reg {
                        device_id: d.to_string(),
                        service: p.service,
                        token: p.token,
                        key: p.key,
                        since: now,
                        last_at: None,
                        live: p.live,
                    });
                    st.push_changed();
                }
                ok(st.push_mine(d))
            })(),
            PushUnregister::NAME => (|| {
                let _: Empty = params(p)?;
                let Some(d) = device else { return Err(ApiError::bad("only a paired device registers for push")) };
                let mut st = self.lock();
                let before = st.push.regs.len();
                st.push.regs.retain(|r| r.device_id != d);
                if st.push.regs.len() != before {
                    // Its end travels to the set's other computers, which drop their copies.
                    if st.set.is_member(d) {
                        let now = st.clock.now();
                        st.push.gone.insert(d.to_string(), now);
                    }
                    st.push_changed();
                }
                ok(st.push_mine(d))
            })(),
            PushGet::NAME => (|| {
                let _: Empty = params(p)?;
                let st = self.lock();
                match device {
                    Some(d) => ok(st.push_mine(d)),
                    None => {
                        let s = st.push_state();
                        ok(PushMine { registered: false, relay: s.relay, problem: s.problem })
                    }
                }
            })(),
            PushDevices::NAME => (|| {
                let _: Empty = params(p)?;
                ok(self.lock().push_state())
            })(),
            _ => return None,
        })
    }

    /// What the relay said of one push.
    fn push_done(&self, job: &Job, outcome: PushOutcome) {
        let mut st = self.lock();
        let now = st.clock.now();
        match outcome {
            PushOutcome::Sent => {
                if let Some(r) = st.push.regs.iter_mut().find(|r| r.device_id == job.device_id && r.token == job.token)
                {
                    r.last_at = Some(now);
                }
                // Kept with the next change; the apps hear the time with the problem's end, or with the next event.
                let json = serde_json::to_string(&st.push.regs).expect("serializes");
                st.store.put_meta(META_KEY, json);
                st.push_problem(None);
            }
            PushOutcome::Gone => {
                let had = st.push.regs.len();
                st.push.regs.retain(|r| !(r.device_id == job.device_id && r.token == job.token));
                if st.push.regs.len() != had && st.set.is_member(&job.device_id) {
                    st.push.gone.insert(job.device_id.clone(), now);
                }
                st.push_changed();
            }
            PushOutcome::Limited => st.push_problem(Some(PushProblem::Limited)),
            PushOutcome::Refused => st.push_problem(Some(PushProblem::Refused)),
            _ => st.push_problem(Some(PushProblem::Unreachable)),
        }
    }
}

/// Sends what is queued, one at a time, through the relay that is set.
async fn run(engine: Arc<Engine>, mut rx: mpsc::Receiver<Job>) {
    let mut link: Option<PushLink> = None;
    loop {
        let job = if link.is_some() {
            match tokio::time::timeout(LINK_IDLE, rx.recv()).await {
                Ok(Some(j)) => j,
                Ok(None) => return,
                Err(_) => {
                    if let Some(l) = link.take() {
                        l.close().await;
                    }
                    continue;
                }
            }
        } else {
            match rx.recv().await {
                Some(j) => j,
                None => return,
            }
        };
        let address = engine.lock().remote.relay.address.clone();
        let Some(address) = address else {
            engine.lock().push_problem(Some(PushProblem::NoRelay));
            continue;
        };
        let mut outcome = None;
        let mut why = PushProblem::Unreachable;
        for _try in 0..2 {
            if link.as_ref().is_some_and(|l| l.address() != address) {
                link = None;
            }
            if link.is_none() {
                let opened = match (crate::relay::check_relay(&address), engine.relay_key()) {
                    (Ok(relay), Ok(key)) => PushLink::open(&relay, &key).await.map_err(Some),
                    _ => Err(None),
                };
                match opened {
                    Ok(l) => link = Some(l),
                    Err(e) => {
                        why = match e {
                            Some(LinkError::NotARelay(_)) => PushProblem::RelayHasNoPush,
                            _ => PushProblem::Unreachable,
                        };
                        continue;
                    }
                }
            }
            let l = link.as_mut().expect("opened");
            match l.send(job.service.as_str(), &job.token, &job.data, job.urgent, TTL).await {
                Ok(o) => {
                    outcome = Some(o);
                    break;
                }
                Err(_) => link = None,
            }
        }
        match outcome {
            Some(o) => engine.push_done(&job, o),
            None => engine.lock().push_problem(Some(why)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alert(command: Option<String>) -> Alert {
        Alert {
            id: "al-1".into(),
            thread_id: "t-1".into(),
            kind: AlertKind::Request,
            at: 0,
            title: "Fix the upload".into(),
            agent_id: "claude".into(),
            project_id: None,
            pending_id: Some("q-1".into()),
            tool: Some(RequestTool::Run),
            command,
            cwd: Some("/home/dev/code".into()),
            path: None,
            url: None,
            detail: None,
            exit_code: None,
            files: None,
            bot_id: None,
            bot_name: None,
            pct: None,
            addon: None,
        }
    }

    fn msg(a: &Alert) -> PushMessage {
        PushMessage::Alert {
            alert: a.clone(),
            agent: "Claude Code".into(),
            machine: "workpc".into(),
            machine_id: "m-1".into(),
            sent: 1,
        }
    }

    #[test]
    fn a_short_alert_goes_whole_and_a_long_one_shortened() {
        let short = fit(msg, &alert(Some("npm test".into()))).unwrap();
        assert!(String::from_utf8(short).unwrap().contains("\"npm test\""));
        let long = "x".repeat(10_000);
        let plain = fit(msg, &alert(Some(long))).unwrap();
        assert!(plain.len() <= seal::PLAIN_MAX);
        let back: PushMessage = serde_json::from_slice(&plain).unwrap();
        let PushMessage::Alert { alert, .. } = back else { panic!() };
        assert!(alert.command.unwrap().ends_with('…'));
    }

    #[test]
    fn what_stands() {
        let s = Standing {
            alert_id: "al-1".into(),
            kind: AlertKind::Request,
            pending: Some("q-1".into()),
            devices: vec![],
        };
        let mut t: ThreadShell =
            serde_json::from_str(include_str!("../../../fixtures/protocol/thread-shell.json")).unwrap();
        t.done = false;
        t.snoozed_until = None;
        t.attention.kind = AttentionKind::Request;
        t.attention.pending_id = Some("q-1".into());
        assert!(stands(&s, &t));
        t.attention.pending_id = Some("q-2".into());
        assert!(!stands(&s, &t), "another request");
        t.attention.pending_id = Some("q-1".into());
        t.done = true;
        assert!(!stands(&s, &t), "done");
        t.done = false;
        t.attention.kind = AttentionKind::Working;
        assert!(!stands(&s, &t), "answered");
    }
}
