//! One door (SET.md; ROUND6.md decision 6): an app talks to one engine, which shows the set's other computers, their
//! projects and their threads' shells (kept current by events over the links; never a copy of another computer's
//! entries), and passes on every method that concerns another computer's thread, project, terminal, review, memory or
//! setting, with its reply and the open thread's events coming back.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio_tungstenite::tungstenite::Utf8Bytes;

use super::{LinkState, link, unauthorized, unavailable};
use crate::engine::{ApiError, ApiResult, Conn, Engine, State};

/// The most shells and projects kept for one other computer.
const MAX_SHELLS: usize = 20_000;
const MAX_PROJECTS: usize = 2_000;
/// The most folders `set.folders` lists.
const MAX_FOLDERS: usize = 500;

/// What another computer has, as it last said.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PeerCache {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distro: Option<String>,
    #[serde(default)]
    pub spending: super::spending::Cache,
    pub projects: HashMap<Id, Project>,
    pub threads: HashMap<Id, ThreadShell>,
    #[serde(default)]
    pub agents: Vec<Agent>,
    #[serde(default)]
    pub default_agent: Option<String>,
    /// R22: when this computer last heard from it (its lists or an event over its link).
    #[serde(default)]
    pub seen_at: Option<Time>,
    /// Threads this computer told it to stop sending (nobody here has them open).
    #[serde(skip)]
    pub closed: HashSet<Id>,
}

/// `link.sync`'s reply: a computer's own lists, never what it shows of others.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LinkSync {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distro: Option<String>,
    pub projects: Vec<Project>,
    pub threads: Vec<ThreadShell>,
    pub agents: Vec<Agent>,
    #[serde(default)]
    pub default_agent: Option<String>,
}

/// Sends an event to the connections `want` picks. Never waits.
pub(crate) fn emit_where(st: &mut State, ev: Event, want: impl Fn(&State, u64, &Conn) -> bool) {
    st.seq += 1;
    let frame = Utf8Bytes::from(ev.to_frame_json(st.seq));
    let ids: Vec<u64> = st.conns.iter()
        .filter(|(id, c)| !st.conn_is_guest(**id) && want(st, **id, c))
        .map(|(id, _)| *id)
        .collect();
    for id in ids {
        st.push_to(id, frame.clone());
    }
}

/// A list event from another computer, to this computer's apps and member devices that have synced.
pub(super) fn emit_list(st: &mut State, ev: Event) {
    emit_where(st, ev, |st, id, c| {
        c.synced && !st.set.is_peer_conn(id) && c.device.as_deref().is_none_or(|d| st.set.is_member(d))
    });
}

fn os_of(m: &Member) -> Os {
    match m.os {
        Some(DeviceOs::Mac) => Os::Mac,
        Some(DeviceOs::Windows) => Os::Windows,
        _ => Os::Linux,
    }
}

/// The machines as a member sees them: this computer, then the other computers of the set.
pub(crate) fn machines(st: &State) -> Vec<Machine> {
    let mut out = vec![st.machine.clone()];
    for m in st.set.view.computers() {
        if m.member.id == st.set.me {
            continue;
        }
        let Some(machine) = m.member.machine.clone() else { continue };
        let online = matches!(link::state_of(st, &m.member.id), LinkState::Direct | LinkState::Relay);
        let distro = st.set.peers.get(&m.member.id).and_then(|p| p.distro.clone());
        out.push(Machine { id: machine, name: m.member.name.clone(), os: os_of(&m.member), distro, online, is_self: false });
    }
    out
}

/// Sends the machine list to members.
pub(crate) fn emit_machines(st: &mut State) {
    let all = machines(st);
    emit_list(st, Event::Machines(MachinesEvent { machines: all }));
}

/// What `sync` adds for a member: the machines, and the other computers' projects and shells. A guest and a link
/// get this computer's alone.
pub(crate) fn sync_more(st: &State, conn: u64) -> (Vec<Machine>, Vec<Project>, Vec<ThreadShell>) {
    if !st.set.loaded || st.set.is_peer_conn(conn) || st.conn_is_guest(conn) {
        return (vec![st.machine.clone()], vec![], vec![]);
    }
    let mut projects = Vec::new();
    let mut threads = Vec::new();
    for c in st.set.peers.values() {
        projects.extend(c.projects.values().cloned());
        threads.extend(c.threads.values().cloned());
    }
    projects.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.name.cmp(&b.name)));
    (machines(st), projects, threads)
}

/// `link.sync`, on the computer asked: its own lists; the link now hears its list events.
pub(crate) fn link_sync(engine: &Engine, conn: u64) -> Value {
    let mut st = engine.lock();
    if let Some(c) = st.conns.get_mut(&conn) {
        c.synced = true;
    }
    let mut projects: Vec<Project> = st.projects.values().cloned().collect();
    projects.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.name.cmp(&b.name)));
    let threads: Vec<ThreadShell> = st.threads.values().filter(|t| t.rec.shell.side_of.is_none()).map(|t| t.rec.shell.clone()).collect();
    serde_json::to_value(LinkSync {
        distro: st.machine.distro.clone(),
        projects,
        threads,
        agents: st.agents.clone(),
        default_agent: st.settings.default_agent.clone(),
    })
    .expect("serializes")
}

fn index_shell(st: &mut State, peer: &str, s: &ThreadShell) {
    st.set.index.insert(s.id.clone(), peer.to_string());
    if let Some(p) = &s.attention.pending_id {
        st.set.index.insert(p.clone(), peer.to_string());
    }
}

/// Another computer's lists, as it gave them when its link came up: what is new or changed is sent on, what went is
/// gone here too.
pub(crate) fn apply_sync(engine: &Arc<Engine>, peer: &str, conn: u64, s: LinkSync) {
    let mut st = engine.lock();
    if !st.set.links.get(peer).is_some_and(|link| link.conn == conn) {
        return;
    }
    let old = st.set.peers.remove(peer).unwrap_or_default();
    let distro_changed = old.distro != s.distro;
    let mut cache = PeerCache {
        distro: s.distro,
        spending: old.spending,
        agents: s.agents,
        default_agent: s.default_agent,
        seen_at: Some(crate::util::now_ms()),
        closed: old.closed.clone(),
        ..Default::default()
    };
    for p in s.projects.into_iter().take(MAX_PROJECTS) {
        cache.projects.insert(p.id.clone(), p);
    }
    for t in s.threads.into_iter().take(MAX_SHELLS) {
        cache.threads.insert(t.id.clone(), t);
    }
    st.set.index.retain(|_, m| m != peer);
    for p in cache.projects.keys() {
        st.set.index.insert(p.clone(), peer.to_string());
    }
    let shells: Vec<ThreadShell> = cache.threads.values().cloned().collect();
    for t in &shells {
        index_shell(&mut st, peer, t);
    }
    let gone_threads: Vec<Id> = old.threads.keys().filter(|k| !cache.threads.contains_key(*k)).cloned().collect();
    let gone_projects: Vec<Id> = old.projects.keys().filter(|k| !cache.projects.contains_key(*k)).cloned().collect();
    let changed_projects: Vec<Project> =
        cache.projects.values().filter(|p| old.projects.get(&p.id) != Some(*p)).cloned().collect();
    let changed_threads: Vec<ThreadShell> =
        cache.threads.values().filter(|t| old.threads.get(&t.id) != Some(*t)).cloned().collect();
    st.set.peers.insert(peer.to_string(), cache);
    if distro_changed {
        emit_machines(&mut st);
    }
    super::spending::refresh(engine, &mut st, peer, true);
    for p in changed_projects {
        emit_list(&mut st, Event::Project(ProjectEvent { project: p }));
    }
    for t in changed_threads {
        emit_list(&mut st, Event::Shell(ShellEvent { thread: t }));
    }
    for id in gone_threads {
        emit_list(&mut st, Event::ShellGone(GoneEvent { id }));
    }
    for id in gone_projects {
        emit_list(&mut st, Event::ProjectGone(GoneEvent { id }));
    }
    drop(st);
    // r22-reach: the cards of agents started there are asked how they stand.
    crate::reach::card::link_back(engine, peer);
}

/// The threads of `peer` open on this computer's connections now.
pub(crate) fn open_here(st: &State, peer: &str) -> Vec<Id> {
    let mut v: HashSet<Id> = HashSet::new();
    for (id, c) in st.conns.iter() {
        if st.set.is_peer_conn(*id) {
            continue;
        }
        for t in &c.open {
            if st.set.index.get(t).map(String::as_str) == Some(peer) {
                v.insert(t.clone());
            }
        }
    }
    v.into_iter().collect()
}

/// After a link came back: the threads open here are opened there again, and their entries are read again (the
/// apps hear `entries.reset`), so nothing written while the link was down is missed. The turn there went on.
pub(crate) async fn reopen(engine: &Arc<Engine>, peer: &str) {
    let open = open_here(&engine.lock(), peer);
    for tid in open {
        let _ = link::call(engine, peer, ThreadOpen::NAME, serde_json::json!({ "id": tid, "limit": 1 })).await;
        let mut st = engine.lock();
        emit_where(&mut st, Event::EntriesReset(EntriesResetEvent { thread_id: tid.clone() }), |st, id, c| {
            !st.set.is_peer_conn(id) && c.open.contains(&tid)
        });
    }
}

/// An event from another computer, over its link.
pub(crate) fn peer_event(engine: &Arc<Engine>, peer: &str, name: &str, data: Value) {
    let Ok(mut ev) = Event::from_parts(name, data) else { return };
    let mut st = engine.lock();
    if preview_socket_event(&mut st, peer, &ev) {
        return;
    }
    if !st.set.peers.contains_key(peer) {
        st.set.peers.insert(peer.to_string(), PeerCache::default());
    }
    if let Some(c) = st.set.peers.get_mut(peer) {
        c.seen_at = Some(crate::util::now_ms());
    }
    // R22 (Agents per computer): an install, update or sign-in running there, for the device that started it from
    // here (or any of hers): its events come on, named with that computer's machine id.
    if let Event::AgentJob(j) = &mut ev {
        j.job.machine_id = st.set.view.member(peer).and_then(|m| m.machine.clone());
        st.set.index.insert(j.job.id.clone(), peer.to_string());
        emit_list(&mut st, ev);
        return;
    }
    if matches!(ev, Event::Spend(_)) {
        super::spending::refresh(engine, &mut st, peer, true);
        return;
    }
    if let Some(tid) = ev.thread_id().map(str::to_owned) {
        match &ev {
            // A helper spawned after side.list is first learned from its owner's event.
            // Route its thread.open to the same peer before the card can ask for it.
            Event::Side(s) => index_shell(&mut st, peer, &s.side),
            Event::Pending(p) => {
                if let Some(id) = p.pending.id() {
                    st.set.index.insert(id.to_string(), peer.to_string());
                }
            }
            Event::Terminal(t) => {
                st.set.index.insert(t.terminal.id.clone(), peer.to_string());
            }
            _ => {}
        }
        let wanted = st.conns.iter().any(|(id, c)| !st.set.is_peer_conn(*id) && c.open.contains(&tid));
        if wanted {
            emit_where(&mut st, ev, |st, id, c| !st.set.is_peer_conn(id) && c.open.contains(&tid));
        } else if st.set.peers.get_mut(peer).is_some_and(|c| c.closed.insert(tid.clone())) {
            // Nobody here has it open any more: that computer stops sending it.
            link::tell(&mut st, peer, ThreadClose::NAME, serde_json::json!({ "id": tid }));
        }
        return;
    }
    let cache = st.set.peers.get_mut(peer).expect("made above");
    match &ev {
        Event::Shell(s) => {
            if cache.threads.len() >= MAX_SHELLS && !cache.threads.contains_key(&s.thread.id) {
                return;
            }
            cache.threads.insert(s.thread.id.clone(), s.thread.clone());
            let t = s.thread.clone();
            index_shell(&mut st, peer, &t);
        }
        Event::ShellGone(g) => {
            cache.threads.remove(&g.id);
        }
        Event::Project(p) => {
            if cache.projects.len() >= MAX_PROJECTS && !cache.projects.contains_key(&p.project.id) {
                return;
            }
            cache.projects.insert(p.project.id.clone(), p.project.clone());
            st.set.index.insert(p.project.id.clone(), peer.to_string());
        }
        Event::ProjectGone(g) => {
            cache.projects.remove(&g.id);
        }
        Event::Agents(a) => {
            cache.agents = a.agents.clone();
            return;
        }
        Event::Settings(s) => {
            cache.default_agent = s.settings.default_agent.clone();
            return;
        }
        // PROJECTS.md: a clone on that computer, for the device that started it from here.
        Event::Git(_) | Event::Memory(_) | Event::ProjectJob(_) => {}
        // Round 15: GitHub's sign-in on that computer, for the device that started it from here (its `machineId`).
        Event::Github(_) => {}
        // Its own machines, settings, notices, remote state, prompts and usage are its own.
        _ => return,
    }
    emit_list(&mut st, ev);
}

/// A computer left the set: what it had leaves the lists.
pub(crate) fn drop_peer(_engine: &Engine, st: &mut State, peer: &str) {
    let Some(cache) = st.set.peers.remove(peer) else { return };
    super::spending::notify(st);
    st.set.index.retain(|_, m| m != peer);
    for id in cache.threads.into_keys() {
        emit_list(st, Event::ShellGone(GoneEvent { id }));
    }
    for id in cache.projects.into_keys() {
        emit_list(st, Event::ProjectGone(GoneEvent { id }));
    }
}

fn cache_file(engine: &Engine) -> PathBuf {
    engine.home.join("set-cache.json")
}

/// Writes the other computers' shells, so they stay listed (greyed) after a restart while those computers are off.
pub(crate) fn save_cache(engine: &Engine, st: &State) {
    let Ok(bytes) = serde_json::to_vec(&st.set.peers) else { return };
    let path = cache_file(engine);
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let r = (|| -> std::io::Result<()> {
        // Closed before the rename: Windows will not rename a file that is still open without sharing.
        {
            let mut f = crate::util::create_private(&tmp)?;
            std::io::Write::write_all(&mut f, &bytes)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, &path)
    })();
    if let Err(e) = r {
        eprintln!("lumen-engine: set-cache.json could not be written: {e}");
    }
}

pub(crate) fn load_cache(engine: &Engine, st: &mut State) {
    let Some(peers): Option<HashMap<Id, PeerCache>> =
        std::fs::read(cache_file(engine)).ok().and_then(|b| serde_json::from_slice(&b).ok())
    else {
        return;
    };
    for (peer, cache) in peers {
        if peer == st.set.me || !st.set.is_member(&peer) {
            continue;
        }
        for p in cache.projects.keys() {
            st.set.index.insert(p.clone(), peer.clone());
        }
        let shells: Vec<ThreadShell> = cache.threads.values().cloned().collect();
        st.set.peers.insert(peer.clone(), cache);
        for t in &shells {
            index_shell(st, &peer, t);
        }
    }
}

// ------------------------------------------------------------------------------------------------------------------
// Guests

/// Only these methods can address a thread. Each takes the same required `id` field.
const GUEST_THREAD: &[&str] = &[ThreadOpen::NAME, ThreadClose::NAME, ThreadEntries::NAME, ThreadComment::NAME];

/// Session maintenance and this device's own notifications. addons.list always returns the empty guest view.
const GUEST_SESSION: &[&str] = &[
    Hello::NAME, Sync::NAME, DeviceLeave::NAME, DeviceTokenSaved::NAME,
    PushRegister::NAME, PushUnregister::NAME, PushGet::NAME, AddonsList::NAME,
];

impl State {
    pub(crate) fn shareable_thread(&self, id: &str) -> bool {
        self.threads.get(id).is_some_and(|t| {
            let s = &t.rec.shell;
            s.id == id && s.machine_id == self.machine.id && s.side_of.is_none() && !self.bots.is_bot_thread(id)
        })
    }

    /// Zero is the internal caller. A disconnected connection or an unclassified device is never local.
    pub(crate) fn guest_scope(&self, conn: u64) -> ApiResult<Option<&RemotePairGuestParams>> {
        if conn == 0 {
            return Ok(None);
        }
        let denied = || unauthorized("This connection is no longer authorized");
        let c = self.conns.get(&conn).ok_or_else(denied)?;
        let Some(d) = &c.device else { return Ok(None) };
        if !self.set.loaded {
            return Err(denied());
        }
        if self.set.is_member(d) {
            return Ok(None);
        }
        if !self.set.guests.contains(d) {
            return Err(denied());
        }
        self.devices.get(d).and_then(|r| r.guest.as_ref()).map(Some).ok_or_else(denied)
    }

    pub(crate) fn guest_can_watch(&self, scope: &RemotePairGuestParams, id: &str) -> bool {
        scope.thread_id.as_deref().is_none_or(|only| only == id) && self.shareable_thread(id)
    }

    /// Recheck under the same lock as a subscription or comment.
    pub(crate) fn guest_in_thread(&self, conn: u64, id: &str) -> ApiResult<bool> {
        let Some(scope) = self.guest_scope(conn)? else { return Ok(false) };
        if !self.guest_can_watch(scope, id) {
            return Err(unauthorized("This conversation is unavailable to this guest"));
        }
        Ok(true)
    }

    pub(crate) fn authorize_guest(&self, conn: u64, method: &str, p: &Value) -> ApiResult<()> {
        let Some(scope) = self.guest_scope(conn)? else { return Ok(()) };
        if let Some(error) = guest_refusal(method, p, &self.machine.name) {
            return Err(error);
        }
        if GUEST_THREAD.contains(&method) {
            let id = p.get("id").and_then(Value::as_str).unwrap_or_default();
            if !self.guest_can_watch(scope, id)
                || p.get("threadId").is_some_and(|v| v.as_str() != Some(id))
                || p.get("machineId").is_some_and(|v| v.as_str() != Some(self.machine.id.as_str()))
            {
                return Err(unauthorized("This conversation is unavailable to this guest"));
            }
        }
        Ok(())
    }
}

/// r17-terms: what starts, retries, steers, forks or feeds an agent's turn, changes what a thread's agent runs, or
/// answers for the owner. A guest had these before; it is now told whose plans they are (`comments::refusal_words`).
/// Side chats and second opinions (`side.*`) were never a guest's.
const TO_AGENTS: &[&str] = &[
    ThreadCreate::NAME,
    ThreadSend::NAME,
    ThreadStop::NAME,
    ThreadRetry::NAME,
    ThreadUnqueue::NAME,
    PendingAnswer::NAME,
    ReviewSend::NAME,
    ThreadSteer::NAME,
    ThreadRequeue::NAME,
    ThreadSendNow::NAME,
    ThreadFork::NAME,
    ThreadEditResend::NAME,
    ThreadRetryWith::NAME,
    ThreadUndoTurn::NAME,
    MemoryOfferAnswer::NAME,
    SideOpen::NAME,
    SideOpinion::NAME,
    BotMention::NAME,
    BotSend::NAME,
];

/// The same conversation view for sync, open and live updates. Do not expose links to other threads,
/// pending actions, the workspace, or the owner's filing and queue.
pub(crate) fn guest_shell(mut t: ThreadShell) -> ThreadShell {
    t.attention = Attention::none(t.updated_at);
    t.unread = false;
    t.project_id = None;
    t.worktree = None;
    t.branch = None;
    t.forked_from = None;
    t.pr = None;
    t.pr_watch = None;
    t.preview = None;
    t.schedule_id = None;
    t.waiting_on = None;
    t.imported = None;
    t.agent_wait = None;
    t.change = None;
    t.ahead = None;
    t.context = None;
    t.memory_given = None;
    t.memory_left = 0;
    t.queued = 0;
    t.tags.clear();
    t.folder = None;
    t.fast_models.clear();
    t
}

/// Keep messages, replies, plans and comments. Tool output, diffs, helper links and file handles are private.
pub(crate) fn guest_entry(entry: &mut Entry) {
    match entry {
        Entry::User(u) => {
            u.attachments = None;
            u.mentions = None;
            u.checkpoint = None;
        }
        Entry::Agent(a) => {
            a.steps.clear();
            a.failure = None;
            a.offers = None;
            a.spent = None;
            a.resets_at = None;
        }
        Entry::Notice(n) => {
            let mut safe = NoticeEntry::new(n.id.clone(), n.at, n.notice);
            safe.comment = n.comment.take();
            *n = safe;
        }
        Entry::Unknown => {}
    }
}

/// A positive event list. Even events on an open thread (terminals, previews, approvals, etc.) are private
/// unless listed here. ShellGone follows removal, so its id is checked against the invitation separately.
pub(crate) fn send_guests(st: &mut State, ev: &Event, seq: u64) {
    let id: &str = match ev {
        Event::Shell(s) => &s.thread.id,
        Event::ShellGone(g) => &g.id,
        Event::Alert(a) => &a.alert.thread_id,
        _ => match ev.thread_id() {
            Some(id) => id,
            None => return,
        },
    };
    let recipients: Vec<_> = st.conns.iter().filter_map(|(&conn, c)| {
        let Ok(Some(scope)) = st.guest_scope(conn) else { return None };
        let subscribed = if ev.thread_id().is_some() { c.open.contains(id) } else { c.synced };
        (subscribed && scope.thread_id.as_deref().is_none_or(|only| only == id)).then_some(conn)
    }).collect();
    if recipients.is_empty() {
        return;
    }
    let Some(safe) = for_guest(st, ev) else { return };
    let frame = Utf8Bytes::from(safe.to_frame_json(seq));
    for conn in recipients {
        st.push_to(conn, frame.clone());
    }
}

fn for_guest(st: &State, ev: &Event) -> Option<Event> {
    match ev {
        Event::Shell(s) if st.shareable_thread(&s.thread.id) => {
            Some(Event::Shell(ShellEvent { thread: guest_shell(s.thread.clone()) }))
        }
        Event::ShellGone(_) => Some(ev.clone()),
        Event::Alert(a) => guest_alert(st, &a.alert).map(|alert| Event::Alert(AlertEvent { alert })),
        Event::Entry(e) if st.shareable_thread(&e.thread_id) => {
            let mut e = e.clone();
            guest_entry(&mut e.entry);
            Some(Event::Entry(e))
        }
        Event::EntryText(_) | Event::Plan(_) | Event::EntriesReset(_)
            if ev.thread_id().is_some_and(|id| st.shareable_thread(id)) => Some(ev.clone()),
        _ => None,
    }
}

pub(crate) fn guest_alert(st: &State, a: &Alert) -> Option<Alert> {
    if !st.shareable_thread(&a.thread_id) || a.addon.is_some() {
        return None;
    }
    let mut a = a.clone();
    a.bot_id = None;
    a.bot_name = None;
    a.project_id = None;
    a.pending_id = None;
    a.command = None;
    a.cwd = None;
    a.path = None;
    a.url = None;
    a.detail = None;
    a.pct = None;
    Some(a)
}

/// Methods that are this computer's own and are refused in words when what they name is on another computer of the
/// set (round 7's table): a bot answers about its own computer's threads, and a schedule runs projects of the
/// computer that keeps it.
pub(crate) fn here_only(engine: &Engine, method: &str, p: &Value) -> Option<ApiError> {
    let key = match method {
        BotMention::NAME => "threadId",
        ScheduleCreate::NAME | ScheduleUpdate::NAME => "projectId",
        _ => return None,
    };
    let id = p.get(key).and_then(Value::as_str)?;
    let st = engine.lock();
    let peer = st.set.index.get(id)?;
    let name = st.set.view.member(peer).map(|m| m.name.clone()).unwrap_or_else(|| "another computer".into());
    let here = st.machine.name.clone();
    Some(ApiError::bad(if method == BotMention::NAME {
        format!(
            "A bot answers about the threads of the computer it lives on. This one lives on {here}, and the thread is on {name}."
        )
    } else {
        format!(
            "A schedule runs on the computer that keeps it, and that project is on {name}. Schedules here are {here}'s."
        )
    }))
}

/// Why a guest may not do this, or `None` when it may. `machine` is this computer's name, for whose agents they are.
pub(crate) fn guest_refusal(method: &str, p: &Value, machine: &str) -> Option<ApiError> {
    // Keep the same denial as every other non-peer caller without routing a guest request.
    if method == link::LINK_RELAY_TICKET {
        return Some(unauthorized("only a computer of this set may ask for that"));
    }
    if TO_AGENTS.contains(&method)
        || (method == ThreadUpdate::NAME && ["agentId", "model", "effort", "fast", "access"].iter().any(|k| p.get(*k).is_some()))
    {
        return Some(unauthorized(&crate::comments::refusal_words(machine)));
    }
    if !GUEST_THREAD.contains(&method) && !GUEST_SESSION.contains(&method) {
        return Some(unauthorized("Guests can only watch shared conversations and comment on them."));
    }
    None
}

// ------------------------------------------------------------------------------------------------------------------
// Passing methods on

/// Methods never passed on: they are this computer's, or the set's.
fn never(method: &str) -> bool {
    matches!(
        method,
        ChannelLumi::NAME | Hello::NAME
            | Sync::NAME
            | Pair::NAME
            | SearchThreads::NAME
            | InboxDay::NAME
            | UsageRefresh::NAME
            | UsageReset::NAME
            | AttachmentFromPath::NAME
            | REACH_CALL
            | REACH_MOVED
            | "test.clock"
    ) || method.starts_with("repos.")
        || method.starts_with("remote.")
        || method.starts_with("device.")
        || method.starts_with("prompts.")
        || method.starts_with("alerts.")
        || method.starts_with("account.")
        || method.starts_with("push.")
        || method.starts_with("cloud.")
        || method.starts_with("theme.")
        // R24-PETS.md: her pets are this computer's, as its themes are.
        || method.starts_with("pet.")
        // ADDONS.md: the add-ons are this computer's own.
        || method.starts_with("addon")
        || (method.starts_with("set.") && !matches!(method, SetFolders::NAME | SetMachine::NAME))
}

/// The other computer (its member id) a method concerns, or `None` for this one.
pub(crate) fn target(engine: &Engine, method: &str, p: &Value) -> Option<Id> {
    if never(method) {
        return None;
    }
    let st = engine.lock();
    if let Some(m) = p.get("machineId").and_then(Value::as_str) {
        if m == engine.info.machine_id || m == st.set.me {
            return None;
        }
        return Some(st.set.view.by_machine(m).map(|x| x.member.id.clone()).unwrap_or_else(|| m.to_string()));
    }
    // A preview's forward and socket (PREVIEW.md) are where the thread's computer opened them.
    for key in ["threadId", "projectId", "id", "forwardId", "socketId"] {
        if let Some(v) = p.get(key).and_then(Value::as_str)
            && let Some(m) = st.set.index.get(v)
        {
            return Some(m.clone());
        }
    }
    None
}

/// The ids in a reply that name something on that computer (a terminal, an upload): later calls with them go there.
fn index_reply(st: &mut State, peer: &str, method: &str, v: &Value) {
    let mut add = |id: Option<&str>| {
        if let Some(id) = id {
            st.set.index.insert(id.to_string(), peer.to_string());
        }
    };
    match method {
        AttachmentBegin::NAME => add(v.get("id").and_then(Value::as_str)),
        // PROJECTS.md: a project's script runs in a terminal of the thread, as one opened.
        TerminalOpen::NAME | ProjectRun::NAME => add(v.pointer("/terminal/id").and_then(Value::as_str)),
        TerminalList::NAME => {
            for t in v.get("terminals").and_then(Value::as_array).into_iter().flatten() {
                add(t.get("id").and_then(Value::as_str));
            }
        }
        ThreadCreate::NAME | ThreadFork::NAME | ThreadEditResend::NAME | ThreadRetryWith::NAME => {
            add(v.get("id").and_then(Value::as_str));
            add(v.get("threadId").and_then(Value::as_str));
        }
        // Round 26: a thread made a project there.
        ProjectAdd::NAME | ProjectFromThread::NAME => add(v.pointer("/project/id").and_then(Value::as_str)),
        ThreadUndoTurn::NAME => add(v.get("branchId").and_then(Value::as_str)),
        // PROTOCOL-2.md: a side chat or second opinion is on its thread's computer.
        SideOpen::NAME | SideOpinion::NAME => add(v.pointer("/side/id").and_then(Value::as_str)),
        SideList::NAME => {
            for s in v.get("sides").and_then(Value::as_array).into_iter().flatten() {
                add(s.get("id").and_then(Value::as_str));
            }
        }
        PreviewOpen::NAME => add(v.get("forwardId").and_then(Value::as_str)),
        PreviewFetch::NAME | PreviewMore::NAME => add(v.get("more").and_then(Value::as_str)),
        PreviewWsOpen::NAME => add(v.get("socketId").and_then(Value::as_str)),
        // R22: a job there (agent.stop and agent.input name it by its id).
        AgentInstall::NAME | AgentUpdate::NAME | AgentSignIn::NAME => add(v.pointer("/job/id").and_then(Value::as_str)),
        AgentJobs::NAME => {
            for j in v.get("jobs").and_then(Value::as_array).into_iter().flatten() {
                add(j.get("id").and_then(Value::as_str));
            }
        }
        _ => {}
    }
}

/// What a preview carried to another computer leaves when it is done: the ids that named it there.
fn unindex_preview(st: &mut State, method: &str, p: &Value) {
    let key = match method {
        PreviewClose::NAME | PreviewMore::NAME => "id",
        PreviewWsClose::NAME => "socketId",
        _ => return,
    };
    if let Some(id) = p.get(key).and_then(Value::as_str) {
        st.set.index.remove(id);
        st.set.sockets.remove(id);
    }
}

/// Sockets, and messages each, held while their opening reply is on its way.
const EARLY_SOCKETS: usize = 64;
const EARLY_EVENTS: usize = 256;

/// A preview's WebSocket on another computer: its messages come back over the link to the connection here that
/// opened it, and nowhere else. False when the event is not one.
fn preview_socket_event(st: &mut State, peer: &str, ev: &Event) -> bool {
    let (sid, closed) = match ev {
        Event::PreviewWsMessage(m) => (m.socket_id.clone(), false),
        Event::PreviewWsClosed(c) => (c.socket_id.clone(), true),
        _ => return false,
    };
    let Some((_, conn)) = st.set.sockets.get(&sid).cloned() else {
        // Not named yet: its server spoke before the reply that opened it came back. Held, a few at most.
        if st.set.early.len() < EARLY_SOCKETS || st.set.early.contains_key(&sid) {
            let held = st.set.early.entry(sid).or_insert_with(|| (peer.to_string(), Vec::new()));
            if held.1.len() < EARLY_EVENTS {
                held.1.push(ev.clone());
            }
        }
        return true;
    };
    if closed {
        st.set.sockets.remove(&sid);
        st.set.index.remove(&sid);
    }
    emit_where(st, ev.clone(), |_, id, _| id == conn);
    true
}

/// The link to `peer` dropped: each preview socket carried over it is closed here, in words.
pub(crate) fn link_lost_sockets(st: &mut State, peer: &str) {
    let gone: Vec<(Id, u64)> =
        st.set.sockets.iter().filter(|(_, (p, _))| p == peer).map(|(s, (_, c))| (s.clone(), *c)).collect();
    let name = st.set.view.member(peer).map(|m| m.name.clone()).unwrap_or_else(|| "that computer".into());
    st.set.early.retain(|_, (p, _)| p != peer);
    for (sid, conn) in gone {
        st.set.sockets.remove(&sid);
        st.set.index.remove(&sid);
        let ev = Event::PreviewWsClosed(PreviewWsClosedEvent {
            socket_id: sid,
            code: Some(1001),
            reason: Some(format!("The link to {name} dropped.")),
        });
        emit_where(st, ev, |_, id, _| id == conn);
    }
}

/// Uploads made here that a message to another computer's thread names are copied there first (each at most 20 MB,
/// ten a message, as anywhere), and the message names the copies.
async fn carry_attachments(engine: &Arc<Engine>, peer: &str, p: &mut Value) -> ApiResult<()> {
    let Some(ids) = p.get("attachments").and_then(Value::as_array).cloned() else { return Ok(()) };
    let mut out = Vec::new();
    for id in ids {
        let Some(id) = id.as_str() else { continue };
        let there = engine.lock().set.index.get(id).map(String::as_str) == Some(peer);
        if there {
            out.push(Value::String(id.to_string()));
            continue;
        }
        let rec = engine
            .store
            .attachment(id)
            .await
            .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?
            .ok_or_else(|| ApiError::not_found(format!("no attachment {id}")))?;
        let a = &rec.attachment;
        let begun = link::call(
            engine,
            peer,
            AttachmentBegin::NAME,
            serde_json::json!({ "name": a.name, "mime": a.mime, "size": a.size }),
        )
        .await?;
        let new_id = begun.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
        let mut from = 0u64;
        let mut seq = 0u32;
        while from < a.size {
            let chunk = engine
                .attachment_read(AttachmentReadParams { id: id.to_string(), from, limit: ATTACHMENT_CHUNK as u64 })
                .await?;
            let n = crate::util::b64_decode(&chunk.data).map(|b| b.len() as u64).unwrap_or(0);
            if n == 0 {
                break;
            }
            link::call(
                engine,
                peer,
                AttachmentChunk::NAME,
                serde_json::json!({ "id": new_id, "seq": seq, "data": chunk.data }),
            )
            .await?;
            from += n;
            seq += 1;
        }
        link::call(engine, peer, AttachmentEnd::NAME, serde_json::json!({ "id": new_id })).await?;
        engine.lock().set.index.insert(new_id.clone(), peer.to_string());
        out.push(Value::String(new_id));
    }
    p["attachments"] = Value::Array(out);
    Ok(())
}

/// Passes a method on to the computer it concerns and gives back its reply. An open thread's events come back over
/// the link while it is open here.
pub(crate) async fn forward(
    engine: &Arc<Engine>,
    conn: u64,
    peer: &str,
    method: &str,
    mut p: Value,
) -> ApiResult<Value> {
    let tid = p.get("id").and_then(Value::as_str).map(str::to_owned);
    match method {
        ThreadOpen::NAME => {
            let Some(tid) = tid.clone() else { return Err(ApiError::bad("thread.open needs an id")) };
            let mut st = engine.lock();
            if let Some(c) = st.conns.get_mut(&conn) {
                c.open.insert(tid.clone());
            }
            if let Some(c) = st.set.peers.get_mut(peer) {
                c.closed.remove(&tid);
            }
        }
        ThreadClose::NAME => {
            let Some(tid) = tid.clone() else { return Ok(serde_json::json!({})) };
            let mut st = engine.lock();
            if let Some(c) = st.conns.get_mut(&conn) {
                c.open.remove(&tid);
            }
            let still = st.conns.iter().any(|(id, c)| !st.set.is_peer_conn(*id) && c.open.contains(&tid));
            if still {
                return Ok(serde_json::json!({}));
            }
            if let Some(c) = st.set.peers.get_mut(peer) {
                c.closed.insert(tid.clone());
            }
            link::tell(&mut st, peer, ThreadClose::NAME, p);
            return Ok(serde_json::json!({}));
        }
        PendingAnswer::NAME if p.get("fileAnswers").is_some() => carry_attachments(engine, peer, &mut p).await?,
        ThreadCreate::NAME | ThreadSend::NAME | ThreadEditResend::NAME => carry_attachments(engine, peer, &mut p).await?,
        _ => {}
    }
    let asked = p.clone();
    let mut r = link::call(engine, peer, method, p).await;
    let mut st = engine.lock();
    unindex_preview(&mut st, method, &asked);
    // R22: an agent job's reply names the computer it runs on, as its events do (`peer_event`).
    if let Ok(v) = &mut r
        && let Some(machine) = st.set.view.member(peer).and_then(|m| m.machine.clone())
    {
        if let Some(j) = v.get_mut("job").and_then(Value::as_object_mut) {
            j.insert("machineId".into(), Value::String(machine.clone()));
        }
        if method == AgentJobs::NAME
            && let Some(js) = v.get_mut("jobs").and_then(Value::as_array_mut)
        {
            for j in js.iter_mut().filter_map(Value::as_object_mut) {
                j.insert("machineId".into(), Value::String(machine.clone()));
            }
        }
    }
    // R22: a computer that can't be reached answers `set.machine` with its agents as it last said them, marked so.
    if method == SetMachine::NAME
        && r.is_err()
        && let Some(c) = st.set.peers.get(peer)
    {
        let seen = c.seen_at.or(match link::state_of(&st, peer) {
            LinkState::Unreachable { since, .. } => Some(since),
            _ => None,
        });
        return Ok(serde_json::to_value(SetMachineReply {
            agents: c.agents.clone(),
            default_agent: c.default_agent.clone(),
            cached: true,
            seen_at: seen,
        })
        .expect("serializes"));
    }
    match &r {
        Ok(v) => {
            index_reply(&mut st, peer, method, v);
            if method == PreviewWsOpen::NAME
                && let Some(sid) = v.get("socketId").and_then(Value::as_str)
            {
                st.set.sockets.insert(sid.to_string(), (peer.to_string(), conn));
                // What its server said before this reply came, in order, then the rest as it comes.
                if let Some((_, held)) = st.set.early.remove(sid) {
                    for ev in held {
                        preview_socket_event(&mut st, peer, &ev);
                    }
                }
            }
        }
        Err(_) if method == ThreadOpen::NAME => {
            if let (Some(tid), Some(c)) = (tid, st.conns.get_mut(&conn)) {
                c.open.remove(&tid);
            }
        }
        Err(_) => {}
    }
    r
}

/// `set.folders`: the folders in a folder here (the person's home folder when none is given), hidden ones left out.
/// Round 26 (C7): a path she typed may start with `~`, and a link to a folder is listed as a folder.
pub(crate) async fn folders(p: SetFoldersParams) -> ApiResult<SetFoldersReply> {
    let start = match p.path.filter(|s| !s.trim().is_empty()) {
        Some(s) => typed_path(s.trim(), home_folder()),
        None => home_folder().ok_or_else(|| ApiError::not_found("no home folder"))?,
    };
    if !start.is_absolute() {
        return Err(ApiError::bad("the path must be absolute"));
    }
    tokio::task::spawn_blocking(move || -> ApiResult<SetFoldersReply> {
        // The folder itself, through any link on the way (a loop of links fails here, and is said).
        let dir = crate::proc::real_path(&start).map_err(|e| {
            // Said as a person would: she typed or pasted this path into the picker.
            ApiError::not_found(match e.kind() {
                std::io::ErrorKind::NotFound => format!("There is no folder at {}.", start.display()),
                std::io::ErrorKind::PermissionDenied => format!("Lumen is not allowed to open {}.", start.display()),
                _ => format!("{} can't be opened: {e}", start.display()),
            })
        })?;
        if !dir.is_dir() {
            return Err(ApiError::not_found(format!("{} is not a folder", start.display())));
        }
        let (folders, more) = list_folders(&dir)?;
        Ok(SetFoldersReply {
            path: crate::proc::display_path(&dir),
            parent: dir.parent().map(crate::proc::display_path),
            folders,
            more,
        })
    })
    .await
    .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?
}

/// Round 26 (C7): `~` and `~/…` as her home folder, as she would type them; anything else as it is.
fn typed_path(s: &str, home: Option<PathBuf>) -> PathBuf {
    match (s.strip_prefix('~'), home) {
        (Some(""), Some(h)) => h,
        (Some(rest), Some(h)) if rest.starts_with('/') || rest.starts_with('\\') => h.join(&rest[1..]),
        _ => PathBuf::from(s),
    }
}

/// The folders in `dir`, sorted, hidden ones left out, and whether there were more than `MAX_FOLDERS`. Round 26 (C7):
/// a link whose target is a folder is listed as one, under its own name and path (opening it lists its target); a
/// link to a file, a broken link and a loop of links (its target can't be read) are left out. A repository behind a
/// link is marked as one. Nothing is followed further than the one entry: the picker opens one folder at a time.
fn list_folders(dir: &std::path::Path) -> ApiResult<(Vec<FolderItem>, bool)> {
    let rd = std::fs::read_dir(dir).map_err(|e| ApiError::not_found(format!("{}: {e}", dir.display())))?;
    let mut folders: Vec<FolderItem> = Vec::new();
    let mut more = false;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = e.path();
        let folder = match e.file_type() {
            Ok(t) if t.is_dir() => true,
            // `metadata` follows the link: an error is a broken link or a loop.
            Ok(t) if t.is_symlink() => std::fs::metadata(&path).is_ok_and(|m| m.is_dir()),
            _ => false,
        };
        if !folder {
            continue;
        }
        if folders.len() >= MAX_FOLDERS {
            more = true;
            break;
        }
        folders.push(FolderItem { git: path.join(".git").exists(), name, path: crate::proc::display_path(&path) });
    }
    folders.sort_by_key(|f| f.name.to_lowercase());
    Ok((folders, more))
}

fn home_folder() -> Option<PathBuf> {
    let v = if cfg!(windows) { std::env::var_os("USERPROFILE") } else { std::env::var_os("HOME") };
    v.filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The words for a computer that cannot be reached, for a refusal.
pub(crate) fn cannot_reach(st: &State, peer: &str) -> ApiError {
    let name = st.set.view.member(peer).map(|m| m.name.clone()).unwrap_or_else(|| "That computer".into());
    if !st.set.is_member(peer) {
        return ApiError::not_found(format!("{name} is not a computer of this set."));
    }
    let why = match link::state_of(st, peer) {
        LinkState::Unreachable { why, .. } => format!(" ({why})"),
        _ => " (it is being connected to)".into(),
    };
    unavailable(format!("{name} can't be reached now{why}. Nothing was sent to it; try again when it is back."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_path_may_start_with_home() {
        let h = Some(PathBuf::from("/Users/dev"));
        assert_eq!(typed_path("~", h.clone()), PathBuf::from("/Users/dev"));
        assert_eq!(typed_path("~/Documents/lumen-next", h.clone()), PathBuf::from("/Users/dev/Documents/lumen-next"));
        assert_eq!(typed_path("/Volumes/Data", h.clone()), PathBuf::from("/Volumes/Data"));
        // Someone else's home, or no home known: left as typed (and refused as not absolute).
        assert_eq!(typed_path("~bob/x", h), PathBuf::from("~bob/x"));
        assert_eq!(typed_path("~/x", None), PathBuf::from("~/x"));
    }

    /// Round 26, C7: her `~/Documents/lumen-next` is a link to a folder on another disk, and the picker skipped it.
    #[cfg(unix)]
    #[test]
    fn the_folder_picker_lists_links_to_folders_and_never_loops() {
        use std::os::unix::fs::symlink;
        let root = std::env::temp_dir().join(format!("lumen-c7-{}-{}", std::process::id(), crate::util::now_ms()));
        let (docs, away) = (root.join("Documents"), root.join("Expansion"));
        std::fs::create_dir_all(away.join("lumen-next/.git")).unwrap();
        std::fs::create_dir_all(away.join("notes")).unwrap();
        std::fs::create_dir_all(docs.join("plain")).unwrap();
        std::fs::create_dir_all(docs.join(".hidden")).unwrap();
        std::fs::write(away.join("file.txt"), "x").unwrap();
        symlink(away.join("lumen-next"), docs.join("lumen-next")).unwrap();
        symlink(away.join("notes"), docs.join("notes")).unwrap();
        symlink(away.join("file.txt"), docs.join("a-file")).unwrap();
        symlink(away.join("nowhere"), docs.join("broken")).unwrap();
        symlink(docs.join("loop-b"), docs.join("loop-a")).unwrap();
        symlink(docs.join("loop-a"), docs.join("loop-b")).unwrap();
        symlink("..", docs.join("up")).unwrap();
        let (list, more) = list_folders(&docs).unwrap();
        let names: Vec<&str> = list.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["lumen-next", "notes", "plain", "up"]);
        assert!(!more);
        let repo = &list[0];
        assert!(repo.git, "a repository behind a link is marked as one");
        assert_eq!(repo.path, crate::proc::display_path(&docs.join("lumen-next")), "listed under its own path");
        assert!(!list[1].git && !list[2].git);
        // Opening a link lists its target; a loop of links is refused, never followed round.
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let open = |p: PathBuf| rt.block_on(folders(SetFoldersParams { machine_id: None, path: Some(p.to_string_lossy().into_owned()) }));
        let inside = open(docs.join("lumen-next")).unwrap();
        assert_eq!(PathBuf::from(&inside.path), crate::proc::real_path(away.join("lumen-next")).unwrap());
        assert!(open(docs.join("loop-a")).is_err());
        assert!(open(docs.join("a-file")).is_err(), "a file is not a folder");
        // `up` goes to the parent and stops there: one folder at a time, nothing walked.
        let up = open(docs.join("up")).unwrap();
        assert_eq!(PathBuf::from(&up.path), crate::proc::real_path(&root).unwrap());
        let _ = std::fs::remove_dir_all(&root);
    }
}
