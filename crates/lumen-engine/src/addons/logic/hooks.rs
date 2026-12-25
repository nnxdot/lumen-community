//! What starts an add-on's logic by itself (ADDONS.md §3.1): hooks on what happens in her threads, schedules, badges
//! and usage meters on their own timers. Nothing here runs, and no timer is set, unless an active part asks for it.
//!
//! §1.6: no guest action starts a hook. A guest can't start, steer or feed a turn, answer anything or post a message
//! to an agent (`set/door.rs`, `TO_AGENTS`), so no `turn.*`, `request.*`, `question.*` or `thread.message` comes from
//! one; what a guest writes is a comment (`thread.comment`), which is no event a hook hears.
//!
//! Not built in this lane: `file.changed` and `log.line` (a part with them stays inactive, and its page says so).

use std::{sync::Arc, time::Duration};

use lumen_proto::*;
use serde_json::{Value, json};

use super::{CallCtx, Purpose, WALL_HOOK, WALL_POLL, sandbox::Call, store::Part};
use crate::{
    engine::{Engine, State},
    util::now_ms,
};

/// §1.9: hooks an add-on may run in a minute.
pub const HOOKS_PER_MINUTE: usize = 10;
/// The events a hook can hear in this lane.
pub const WHENS: &[&str] =
    &["turn.finished", "turn.failed", "request.waiting", "question.waiting", "thread.message", "schedule"];
/// Badges are asked of her newest threads only.
const BADGE_THREADS: usize = 50;

/// Something happened that a hook may hear.
#[derive(Debug, Clone)]
pub struct Seen {
    pub when: &'static str,
    pub thread_id: Option<Id>,
    pub project_id: Option<Id>,
    pub agent_id: Option<String>,
    pub text: Option<String>,
}

/// Called from `State::emit` with every event, under the state's lock: cheap, and nothing at all while no add-on
/// listens.
pub(crate) fn seen(st: &mut State, ev: &Event) {
    // Round 26 (lane boat): a step that names boat goes to the built-in add-on's own task.
    crate::addons::boat::seen(st, ev);
    if !st.addon_logic.listening {
        return;
    }
    let mut out: Vec<Seen> = Vec::new();
    let of = |st: &State, tid: &str| -> Option<(Option<Id>, String)> {
        if st.bots.is_bot_thread(tid) {
            return None;
        }
        let t = st.threads.get(tid)?;
        if t.rec.shell.side_of.is_some() {
            return None;
        }
        Some((t.rec.shell.project_id.clone(), t.rec.shell.agent_id.clone()))
    };
    match ev {
        Event::Shell(s) => {
            let t = &s.thread;
            let before = st.addon_logic.runs.insert(t.id.clone(), t.run);
            let was_running = matches!(before, Some(RunState::Working | RunState::Waiting));
            if was_running && matches!(t.run, RunState::Idle | RunState::Failed) && of(st, &t.id).is_some() {
                let failed = t.run == RunState::Failed || t.attention.kind == AttentionKind::Failure;
                out.push(Seen {
                    when: if failed { "turn.failed" } else { "turn.finished" },
                    thread_id: Some(t.id.clone()),
                    project_id: t.project_id.clone(),
                    agent_id: Some(t.agent_id.clone()),
                    text: t.attention.detail.clone(),
                });
            }
        }
        Event::ShellGone(g) => {
            st.addon_logic.runs.remove(&g.id);
        }
        Event::Pending(p) => {
            let id = p.pending.id().unwrap_or_default();
            // An add-on's own card starts no hook (it would ask again and again).
            if st.addon_logic.asks.contains_key(id) {
                return;
            }
            if let Some((project, agent)) = of(st, &p.thread_id) {
                let (when, text) = match &p.pending {
                    Pending::Request(r) => {
                        ("request.waiting", r.command.clone().or(r.title.clone()).or(r.path.clone()))
                    }
                    Pending::Question(q) => ("question.waiting", Some(q.text.clone())),
                    _ => return,
                };
                out.push(Seen {
                    when,
                    thread_id: Some(p.thread_id.clone()),
                    project_id: project,
                    agent_id: Some(agent),
                    text,
                });
            }
        }
        Event::Entry(e) => {
            if let Entry::User(u) = &e.entry
                && let Some((project, agent)) = of(st, &e.thread_id)
            {
                out.push(Seen {
                    when: "thread.message",
                    thread_id: Some(e.thread_id.clone()),
                    project_id: project,
                    agent_id: Some(agent),
                    text: Some(crate::util::cap_chars(&u.text, 20_000)),
                });
            }
        }
        _ => {}
    }
    if let Some(tx) = &st.addon_logic.seen_tx {
        for s in out {
            let _ = tx.send(s);
        }
    }
}

/// Whether a hook's `match` takes what was seen.
fn matches(st: &State, part: &Part, s: &Seen) -> bool {
    let Some(m) = &part.matches else { return true };
    if let Some(p) = &m.project {
        let ok =
            s.project_id.as_ref().is_some_and(|pid| pid == p || st.projects.get(pid).is_some_and(|x| &x.name == p));
        if !ok {
            return false;
        }
    }
    if let Some(a) = &m.agent
        && s.agent_id.as_deref() != Some(a.as_str())
    {
        return false;
    }
    true
}

impl Engine {
    /// The hooks' listener: what `seen` sends goes to every active hook that matches.
    pub(crate) fn addon_hooks_listen(self: &Arc<Self>) {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Seen>();
        self.lock().addon_logic.seen_tx = Some(tx);
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            while let Some(s) = rx.recv().await {
                let Some(e) = weak.upgrade() else { return };
                e.addon_hooks_fire(s);
            }
        });
    }

    /// Starts a session for each active hook that hears it, within each add-on's 10 a minute.
    pub(crate) fn addon_hooks_fire(self: &Arc<Self>, s: Seen) {
        let Some((store, _)) = self.addon_store() else { return };
        for a in store.all() {
            if !Self::logic_may_run(store.as_ref(), &a) {
                continue;
            }
            let mut calls = Vec::new();
            {
                let mut st = self.lock();
                for p in a.parts.iter().filter(|p| p.kind == "hook" && p.when.as_deref() == Some(s.when)) {
                    let Some(h) = &p.handler else { continue };
                    if !store.active(&a.id, &p.id) || !matches(&st, p, &s) {
                        continue;
                    }
                    if !hook_allowed(&mut st, &a.id) {
                        st.addon_logic
                            .log(&a.id, &format!("{}: not run, its {HOOKS_PER_MINUTE} hooks a minute were used", p.id));
                        continue;
                    }
                    let event = json!({"when": s.when, "threadId": s.thread_id, "projectId": s.project_id,
                        "agentId": s.agent_id, "text": s.text, "at": now_ms(), "partId": p.id});
                    let ctx = CallCtx {
                        purpose: Purpose::Hook,
                        thread_id: s.thread_id.clone(),
                        project_id: s.project_id.clone(),
                    };
                    calls.push((Call { handler: h.clone(), event, args: json!({}) }, ctx));
                }
            }
            for c in calls {
                let e = self.clone();
                let id = a.id.clone();
                tokio::spawn(async move {
                    e.addon_session(&id, vec![c], WALL_HOOK).await;
                });
            }
        }
    }

    /// The notify-actions for something that happened: the keys Lumen's own notification for it carries (lane phone
    /// attaches them; pressing one is `addon.call {id, handler, args: {threadId, partId}}`).
    pub fn addon_notify_actions(&self, when: &str, thread_id: Option<&str>) -> Vec<Value> {
        let Some((store, _)) = self.addon_store() else { return Vec::new() };
        let st = self.lock();
        let seen = Seen {
            when: "notify",
            thread_id: thread_id.map(str::to_string),
            project_id: thread_id.and_then(|t| st.threads.get(t)).and_then(|t| t.rec.shell.project_id.clone()),
            agent_id: thread_id.and_then(|t| st.threads.get(t)).map(|t| t.rec.shell.agent_id.clone()),
            text: None,
        };
        let mut out = Vec::new();
        for a in store.all() {
            if !Self::logic_may_run(store.as_ref(), &a) {
                continue;
            }
            for p in a.parts.iter().filter(|p| p.kind == "notify-action" && p.when.as_deref() == Some(when)) {
                if p.handler.is_some() && store.active(&a.id, &p.id) && matches(&st, p, &seen) {
                    out.push(json!({"addonId": a.id, "partId": p.id, "handler": p.handler, "title": p.title.clone().unwrap_or_else(|| p.id.clone())}));
                }
            }
        }
        out
    }

    /// The pollers (badges, usage), the schedules' clock and whether anything listens, made again from the store.
    pub(crate) fn addon_pollers_restart(self: &Arc<Self>) {
        let Some((store, _)) = self.addon_store() else { return };
        let mut st = self.lock();
        for t in st.addon_logic.tasks.drain(..) {
            t.abort();
        }
        let (refresh, _) = tokio::sync::watch::channel(());
        let mut listening = false;
        let mut tasks = Vec::new();
        let mut schedules: Vec<(String, Part)> = Vec::new();
        for a in store.all() {
            if !Self::logic_may_run(store.as_ref(), &a) {
                continue;
            }
            for p in &a.parts {
                if p.handler.is_none() || !store.active(&a.id, &p.id) {
                    continue;
                }
                match p.kind.as_str() {
                    "hook" if p.when.as_deref() == Some("schedule") => schedules.push((a.id.clone(), p.clone())),
                    "hook" | "notify-action" => listening = true,
                    "badge" => tasks.push(self.addon_poll_badge(a.id.clone(), p.clone())),
                    "usage" => tasks.push(self.addon_poll_usage(a.id.clone(), p.clone(), refresh.subscribe())),
                    _ => {}
                }
            }
        }
        if !schedules.is_empty() {
            tasks.push(self.addon_schedule_clock(schedules));
        }
        st.addon_logic.usage_refresh = Some(refresh);
        st.addon_logic.listening = listening;
        if !listening {
            st.addon_logic.runs.clear();
        } else if st.addon_logic.runs.is_empty() {
            // What each thread does now, so the first turn to end after this is heard.
            let now: Vec<(Id, RunState)> = st.threads.iter().map(|(id, t)| (id.clone(), t.rec.shell.run)).collect();
            st.addon_logic.runs.extend(now);
        }
        st.addon_logic.tasks = tasks;
    }

    fn addon_poll_badge(self: &Arc<Self>, id: String, part: Part) -> tokio::task::JoinHandle<()> {
        let weak = Arc::downgrade(self);
        let every = Duration::from_secs(part.every.unwrap_or(300).max(60));
        tokio::spawn(async move {
            loop {
                let Some(e) = weak.upgrade() else { return };
                e.addon_badge_round(&id, &part).await;
                drop(e);
                tokio::time::sleep(every).await;
            }
        })
    }

    /// One round of a badge: its handler asked for each of her newest threads; a badge sent only when it changed.
    pub(crate) async fn addon_badge_round(self: &Arc<Self>, id: &str, part: &Part) {
        let Some(h) = part.handler.clone() else { return };
        let threads: Vec<(Id, Option<Id>)> = {
            let st = self.lock();
            let mut v: Vec<&ThreadShell> = st
                .threads
                .iter()
                .filter(|(tid, t)| !st.bots.is_bot_thread(tid) && t.rec.shell.side_of.is_none())
                .map(|(_, t)| &t.rec.shell)
                .collect();
            v.sort_by_key(|s| std::cmp::Reverse(s.updated_at));
            v.into_iter().take(BADGE_THREADS).map(|s| (s.id.clone(), s.project_id.clone())).collect()
        };
        if threads.is_empty() {
            return;
        }
        let calls = threads
            .iter()
            .map(|(tid, pid)| {
                let ev = json!({"when": "badge", "threadId": tid, "projectId": pid, "partId": part.id, "at": now_ms()});
                (
                    Call { handler: h.clone(), event: ev, args: json!({}) },
                    CallCtx { purpose: Purpose::Poll, thread_id: Some(tid.clone()), project_id: pid.clone() },
                )
            })
            .collect();
        let out = self.addon_session(id, calls, WALL_POLL * 3).await;
        let Some((_, core)) = self.addon_store() else { return };
        for ((tid, _), r) in threads.into_iter().zip(out) {
            let Ok(v) = r else { continue };
            let badge = badge_of(&v);
            let key = (id.to_string(), part.id.clone(), tid.clone());
            let changed = {
                let mut st = self.lock();
                let last = st.addon_logic.badges.get(&key).cloned().unwrap_or(Value::Null);
                if last == badge {
                    false
                } else {
                    st.addon_logic.badges.insert(key, badge.clone());
                    true
                }
            };
            if changed {
                core.emit("addon.badge", json!({"addonId": id, "partId": part.id, "threadId": tid,
                    "text": badge.get("text").cloned().unwrap_or(Value::Null), "tone": badge.get("tone").cloned().unwrap_or(Value::Null)}));
            }
        }
    }

    fn addon_poll_usage(
        self: &Arc<Self>,
        id: String,
        part: Part,
        mut refresh: tokio::sync::watch::Receiver<()>,
    ) -> tokio::task::JoinHandle<()> {
        let weak = Arc::downgrade(self);
        let every = Duration::from_secs(part.every.unwrap_or(900).max(300));
        tokio::spawn(async move {
            loop {
                let Some(e) = weak.upgrade() else { return };
                // A click while this handler is running is served by its current answer.
                e.addon_usage_round(&id, &part).await;
                drop(e);
                refresh.borrow_and_update();
                tokio::select! {
                    _ = tokio::time::sleep(every) => {}
                    changed = refresh.changed() => if changed.is_err() { return },
                }
            }
        })
    }

    pub(crate) async fn addon_usage_round(self: &Arc<Self>, id: &str, part: &Part) {
        let Some(h) = part.handler.clone() else { return };
        let ev = json!({"when": "usage", "partId": part.id, "at": now_ms()});
        let ctx = CallCtx { purpose: Purpose::Poll, thread_id: None, project_id: None };
        let r = self
            .addon_session(id, vec![(Call { handler: h, event: ev, args: json!({}) }, ctx)], WALL_POLL)
            .await
            .remove(0);
        let Ok(v) = r else { return };
        let num = |k: &str| v.get(k).and_then(Value::as_f64);
        let (Some(used), Some(limit)) = (num("used"), num("limit")) else {
            self.lock().addon_logic.log(id, &format!("{}: a usage answer needs used and limit", part.id));
            return;
        };
        let unit = v.get("unit").and_then(Value::as_str).map(|u| crate::util::cap_chars(u, 16)).unwrap_or_default();
        let Some((_, core)) = self.addon_store() else { return };
        core.emit(
            "addon.usage",
            json!({"addonId": id, "partId": part.id, "used": used, "limit": limit, "unit": unit,
            "resetsAt": v.get("resetsAt").and_then(Value::as_i64)}),
        );
    }

    /// The schedules' clock: sleeps to the next moment any `schedule` hook's cron line names, then runs those due.
    fn addon_schedule_clock(self: &Arc<Self>, hooks: Vec<(String, Part)>) -> tokio::task::JoinHandle<()> {
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            let zone = crate::schedules::when::Zone::system();
            let whens: Vec<(String, Part, ScheduleWhen)> = hooks
                .into_iter()
                .filter_map(|(id, p)| {
                    let line = p.matches.as_ref()?.cron.clone()?;
                    crate::schedules::when::parse_cron(&line).ok()?;
                    let w: ScheduleWhen = serde_json::from_value(json!({"kind": "cron", "line": line})).ok()?;
                    Some((id, p, w))
                })
                .collect();
            let mut after = now_ms();
            loop {
                let next: Vec<(usize, Time)> = whens
                    .iter()
                    .enumerate()
                    .filter_map(|(i, (_, _, w))| crate::schedules::when::next_after(w, after, &zone).map(|t| (i, t)))
                    .collect();
                let Some(&(_, at)) = next.iter().min_by_key(|x| x.1) else { return };
                let wait = (at - now_ms()).max(0) as u64;
                tokio::time::sleep(Duration::from_millis(wait)).await;
                after = at;
                let Some(e) = weak.upgrade() else { return };
                for (i, t) in next.iter().filter(|x| x.1 == at) {
                    let (id, p, _) = &whens[*i];
                    let allowed = hook_allowed(&mut e.lock(), id);
                    let Some(h) = p.handler.clone().filter(|_| allowed) else { continue };
                    let ev = json!({"when": "schedule", "at": t, "partId": p.id});
                    let ctx = CallCtx { purpose: Purpose::Hook, thread_id: None, project_id: None };
                    let (e2, id2) = (e.clone(), id.clone());
                    tokio::spawn(async move {
                        e2.addon_session(&id2, vec![(Call { handler: h, event: ev, args: json!({}) }, ctx)], WALL_HOOK)
                            .await;
                    });
                }
            }
        })
    }
}

/// §1.9: a hook may run (and is counted), or its add-on used its 10 this minute.
fn hook_allowed(st: &mut State, id: &str) -> bool {
    let now = now_ms();
    let v = st.addon_logic.hook_runs.entry(id.to_string()).or_default();
    v.retain(|t| now - *t < 60_000);
    if v.len() >= HOOKS_PER_MINUTE {
        return false;
    }
    v.push_back(now);
    true
}

/// A badge's answer, tidied: `{text ≤ 24, tone}` or nothing.
fn badge_of(v: &Value) -> Value {
    let Some(text) = v.get("text").and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty()) else {
        return Value::Null;
    };
    let tone = v
        .get("tone")
        .and_then(Value::as_str)
        .filter(|t| matches!(*t, "ok" | "warn" | "bad" | "info"))
        .unwrap_or("info");
    json!({"text": crate::util::cap_chars(text, 24), "tone": tone})
}
