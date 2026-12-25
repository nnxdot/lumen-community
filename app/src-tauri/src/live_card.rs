//! Live cards on Android (`docs/LIVE.md`, round 23): what agents on her computers do, outside the app.
//!
//! - **In.** Each computer's live set, whole (`LiveSet`): from the `live` event on Stay connected's connection (and
//!   `live.get` when it connects), or from a sealed `live` push when no connection is up. The newest set of each
//!   computer is kept beside the pairing (`live-sets.json`), so a push that wakes a fresh process still knows the
//!   other computers'.
//! - **Out.** One card for `LiveCard.kt`, through the same queue as the notices (`stay::post`): one thread large (its
//!   step, its plan as segments, its time counted on the phone from `startedAt`), or several as one grouped card with a
//!   line each, the one that needs her first. A request's own card is the alert's notice (Allow once, Deny), which
//!   goes when it is answered anywhere; the live card shows that a thread asks. A finished thread shows "Done" for
//!   about a minute: the card carries when it goes (`timeoutAt`), so it goes with no further message.
//! - **Her setting** (Settings, Notifications, "Live cards"): on by default, and what a locked screen shows
//!   (`lock`: `all`, `project` (the default: the project and the time, never a thread's title or a command, as
//!   NOTIFY.md asks), `none`). Off: no card, and the computers are told not to push them.

#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{log::log, words, words_live as wl};

/// The card's number with the system.
pub const NOTICE_ID: i32 = 0x4c49_5645 & 0x3fff_ffff;
pub const NOTICE_TAG: &str = "lumen-live";
/// A set older than this (by the phone's clock) is not shown: its computer has gone quiet.
pub const STALE_MS: i64 = 3 * LIVE_RENEW_MS;

/// What a locked screen shows of a live card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Lock {
    /// Everything the unlocked card shows.
    All,
    /// The project and the time only.
    #[default]
    Project,
    /// Nothing at all.
    None,
}

/// Her setting, kept beside the pairing (`live-cards.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub on: bool,
    pub lock: Lock,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { on: true, lock: Lock::Project }
    }
}

static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static SETS: Mutex<Option<BTreeMap<Id, LiveSet>>> = Mutex::new(None);

/// The shell's folder (the pairing's), as whichever way in first knows it.
pub fn set_dir(dir: &Path) {
    *DIR.lock().unwrap_or_else(|p| p.into_inner()) = Some(dir.to_path_buf());
}

fn dir() -> Option<PathBuf> {
    DIR.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

pub fn settings() -> Settings {
    dir().and_then(|d| std::fs::read(d.join("live-cards.json")).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// She changed the setting: kept, the card drawn again (or taken down), and the computer told whether to push.
pub fn set(s: Settings) -> Settings {
    if let Some(d) = dir() {
        let _ = std::fs::write(d.join("live-cards.json"), serde_json::to_vec(&s).expect("serializes"));
    }
    log(&format!("live cards: {}", if s.on { "on" } else { "off" }));
    redraw();
    #[cfg(mobile)]
    crate::push::connected();
    s
}

/// Whether this phone asks its computers for live cards' pushes.
pub fn wants_push() -> bool {
    settings().on
}

fn with_sets<T>(f: impl FnOnce(&mut BTreeMap<Id, LiveSet>) -> T) -> T {
    let mut g = SETS.lock().unwrap_or_else(|p| p.into_inner());
    let all = g.get_or_insert_with(|| {
        dir().and_then(|d| std::fs::read(d.join("live-sets.json")).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    });
    f(all)
}

#[cfg(test)]
fn sets() -> BTreeMap<Id, LiveSet> {
    with_sets(|all| all.clone())
}

/// Compare, update and save under one lock. Keep the timestamp even when the last thread went away:
/// a late push must not bring it back, including after Android restarts the process.
fn keep(set: LiveSet, push: bool) -> bool {
    with_sets(|all| {
        if let Some(old) = all.get(&set.machine_id) {
            if old.at > set.at || (push && old.at == set.at && !set.threads.is_empty()) {
                return false;
            }
        }
        all.insert(set.machine_id.clone(), set);
        if let Some(d) = dir() {
            let _ = std::fs::write(d.join("live-sets.json"), serde_json::to_vec(all).expect("serializes"));
        }
        true
    })
}

pub fn clear() {
    with_sets(|all| {
        all.clear();
        if let Some(d) = dir() {
            let _ = std::fs::remove_file(d.join("live-sets.json"));
        }
    });
    redraw();
}

/// A set heard on a connection: kept, and the card drawn.
pub fn heard(set: LiveSet) {
    if keep(set, false) {
        redraw();
    }
}

/// A connection came up: its computer's set as it is now.
pub async fn refresh(c: &lumen_client::Client) {
    if let Ok(set) = c.call::<LiveGet>(Empty {}).await {
        heard(set);
    }
}

/// The card from what is held, to Android.
pub fn redraw() {
    crate::stay::post(current());
}

// Socket updates go through the notice queue, pushes can go straight to Android. Number snapshots
// under the same lock so an older queued rendering cannot overwrite a newer cancellation.
fn current() -> Value {
    use std::sync::atomic::{AtomicU64, Ordering};
    static REVISION: AtomicU64 = AtomicU64::new(1);
    with_sets(|all| {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        let mut v = card(&all.values().cloned().collect::<Vec<_>>(), &settings(), now);
        v["live"]["revision"] = json!(REVISION.fetch_add(1, Ordering::Relaxed));
        v
    })
}

/// A thread as the card holds it, with its computer's name.
struct Line<'a> {
    t: &'a LiveThread,
    machine: &'a str,
}

fn rank(s: LiveState) -> u8 {
    match s {
        LiveState::Asks => 0,
        LiveState::Working => 1,
        _ => 2,
    }
}

/// The lines the card shows, in order: what needs her first, then working by the newest start, then done; done lines
/// past their minute and sets gone stale are left out.
fn lines<'a>(sets: &'a [LiveSet], now: Time) -> Vec<Line<'a>> {
    let mut v: Vec<Line> = sets
        .iter()
        .filter(|s| now - s.at < STALE_MS)
        .flat_map(|s| s.threads.iter().map(move |t| Line { t, machine: s.machine.as_str() }))
        .filter(|l| l.t.state != LiveState::Done || l.t.ended_at.is_some_and(|e| now - e < LIVE_DONE_MS))
        .filter(|l| l.t.state != LiveState::Unknown)
        .collect();
    v.sort_by(|a, b| {
        rank(a.t.state)
            .cmp(&rank(b.t.state))
            .then_with(|| b.t.ended_at.unwrap_or(b.t.started_at).cmp(&a.t.ended_at.unwrap_or(a.t.started_at)))
            .then_with(|| a.t.thread_id.cmp(&b.t.thread_id))
    });
    v
}

/// A project's initial, for its square where no icon is shown.
fn initial(name: Option<&str>, title: &str) -> String {
    name.or(Some(title)).and_then(|n| n.trim().chars().find(|c| c.is_alphanumeric())).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "L".into())
}

fn project_json(t: &LiveThread) -> Value {
    json!({
        "id": t.project_id,
        "name": t.project,
        "color": t.color,
        "initial": initial(t.project.as_deref(), &t.title),
        "iconV": t.icon_v,
    })
}

/// The card for `LiveCard.kt`: `{"live": {"show": false}}` when there is nothing to show (or she turned it off).
pub fn card(sets: &[LiveSet], s: &Settings, now: Time) -> Value {
    let ls = lines(sets, now);
    if !s.on || ls.is_empty() {
        return json!({ "live": { "show": false, "tag": NOTICE_TAG, "id": NOTICE_ID } });
    }
    let asking = ls.iter().filter(|l| l.t.state == LiveState::Asks).count();
    let working = ls.iter().filter(|l| l.t.state == LiveState::Working).count();
    let done = ls.iter().filter(|l| l.t.state == LiveState::Done).count();
    let first = &ls[0];
    let t = first.t;
    let lock = match s.lock {
        Lock::All => "all",
        Lock::Project => "project",
        Lock::None => "none",
    };
    let base = json!({
        "show": true,
        // Enforce the stale limit even when no further update arrives.
        "timeoutAt": sets.iter().filter(|s| s.threads.iter().any(|t| matches!(t.state, LiveState::Working | LiveState::Asks)))
            .map(|s| s.at.saturating_add(STALE_MS)).max().unwrap_or(now),
        "tag": NOTICE_TAG,
        "id": NOTICE_ID,
        "lock": lock,
        "channel": wl::CHANNEL,
        "channelText": wl::CHANNEL_TEXT,
        "thread": t.thread_id,
        "project": project_json(t),
        "agentId": t.agent_id,
        "asks": asking > 0,
    });
    let mut v = base;
    let o = v.as_object_mut().expect("an object");
    if ls.len() == 1 {
        // One thread, large: the title, its step, its plan as segments with the agent's mark at the point reached,
        // its time counted on the phone.
        let finished = t.state == LiveState::Done;
        o.insert("title".into(), json!(words::title(&t.title)));
        o.insert("text".into(), json!(wl::line(t)));
        o.insert("sub".into(), json!(place(t.project.as_deref(), first.machine)));
        o.insert("when".into(), json!(t.started_at));
        o.insert("chrono".into(), json!(t.state == LiveState::Working));
        o.insert(
            "chip".into(),
            match t.state {
                LiveState::Asks => json!(wl::CHIP_ASKS),
                LiveState::Done => json!(wl::CHIP_DONE),
                _ => Value::Null,
            },
        );
        o.insert("segments".into(), json!(t.plan_of.min(20)));
        o.insert("done".into(), json!(t.plan_done.min(t.plan_of).min(20)));
        o.insert("finished".into(), json!(finished));
        if let Some(e) = t.ended_at.filter(|_| finished) {
            o.insert("timeoutAt".into(), json!(e + LIVE_DONE_MS));
        }
        o.insert("publicTitle".into(), json!(t.project.clone().unwrap_or_else(|| words::APP.to_string())));
        o.insert("publicText".into(), json!(wl::locked_one(t.state)));
        let mut keys = vec![json!({ "id": "open", "title": wl::OPEN })];
        if t.state == LiveState::Working {
            let asked = json!({ "thread": t.thread_id, "alert": format!("live-{}", t.thread_id), "kind": "review" });
            keys.push(json!({ "id": "stop", "title": wl::STOP, "asked": asked.to_string() }));
        }
        o.insert("keys".into(), Value::Array(keys));
    } else {
        // Several: one grouped card, a line each, the one that needs her first.
        let projects: std::collections::BTreeSet<&str> =
            ls.iter().map(|l| l.t.project_id.as_deref().unwrap_or(l.t.thread_id.as_str())).collect();
        let title = wl::group_title(working, asking, done);
        let rows: Vec<Value> = ls
            .iter()
            .map(|l| {
                json!({
                    "thread": l.t.thread_id,
                    "title": words::title(&l.t.title),
                    "text": wl::line(l.t),
                    "project": project_json(l.t),
                    "agentId": l.t.agent_id,
                    "state": l.t.state.as_str(),
                    "when": l.t.started_at,
                })
            })
            .collect();
        let text = ls.iter().map(|l| format!("{} · {}", l.t.project.clone().unwrap_or_else(|| words::title(&l.t.title)), wl::line(l.t))).collect::<Vec<_>>().join("\n");
        o.insert("title".into(), json!(title));
        o.insert("text".into(), json!(text));
        o.insert("sub".into(), json!(wl::group_where(projects.len())));
        o.insert("lines".into(), Value::Array(rows));
        o.insert("chrono".into(), json!(false));
        o.insert("when".into(), json!(ls.iter().filter(|l| l.t.state != LiveState::Done).map(|l| l.t.started_at).min().unwrap_or(t.started_at)));
        o.insert("chip".into(), json!(if asking > 0 { wl::CHIP_ASKS.to_string() } else { (working + asking).max(ls.len()).to_string() }));
        o.insert("segments".into(), json!(0));
        o.insert("done".into(), json!(0));
        o.insert("finished".into(), json!(working + asking == 0));
        if working + asking == 0 {
            let last = ls.iter().filter_map(|l| l.t.ended_at).max().unwrap_or(now);
            o.insert("timeoutAt".into(), json!(last + LIVE_DONE_MS));
        }
        o.insert("publicTitle".into(), json!(words::APP));
        o.insert("publicText".into(), json!(title));
        o.insert("keys".into(), json!([{ "id": "open", "title": wl::OPEN }]));
    }
    json!({ "live": v })
}

fn place(project: Option<&str>, machine: &str) -> String {
    match (project.map(str::trim).filter(|p| !p.is_empty()), machine.trim()) {
        (Some(p), "") => p.to_string(),
        (Some(p), m) => format!("{p} · {m}"),
        (None, m) => m.to_string(),
    }
}

/// A `live` push opened: kept and drawn, unless she turned live cards off.
pub fn from_push(dir: &Path, set: LiveSet) -> Option<Value> {
    set_dir(dir);
    if !settings().on {
        return None;
    }
    if !keep(set, true) {
        log("live cards: an older set came by push; the newer one stands");
        return None;
    }
    Some(current())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: &str, project: &str, agent: &str, state: LiveState, started: Time) -> LiveThread {
        LiveThread {
            thread_id: id.into(),
            title: format!("Thread {id}"),
            agent_id: agent.into(),
            agent: agent.into(),
            project_id: Some(format!("p-{project}")),
            project: Some(project.into()),
            color: Some("teal".into()),
            icon_v: None,
            state,
            started_at: started,
            step: None,
            plan_done: 0,
            plan_of: 0,
            tool: None,
            pending_id: None,
            ended_at: None,
            files: None,
        }
    }

    fn set(machine: &str, at: Time, threads: Vec<LiveThread>) -> LiveSet {
        LiveSet { machine_id: format!("m-{machine}"), machine: machine.into(), at, threads }
    }

    #[test]
    fn one_thread_shows_large_with_its_step_plan_and_time() {
        let mut a = t("t-1", "relay", "claude", LiveState::Working, 1_000);
        a.title = "Fix relay retry backoff".into();
        a.step = Some(LiveStep { kind: StepKind::Run, what: Some("python3 -m unittest".into()) });
        a.plan_done = 5;
        a.plan_of = 8;
        let v = card(&[set("Mac mini", 2_000, vec![a])], &Settings::default(), 3_000);
        let c = &v["live"];
        assert_eq!(c["show"], true);
        assert_eq!(c["title"], "Fix relay retry backoff");
        assert_eq!(c["text"], "Running python3 -m unittest · 5 of 8 done");
        assert_eq!(c["sub"], "relay · Mac mini");
        assert_eq!(c["when"], 1_000);
        assert_eq!(c["chrono"], true);
        assert!(c["chip"].is_null(), "the chip counts the time itself");
        assert_eq!((c["segments"].as_u64(), c["done"].as_u64()), (Some(8), Some(5)));
        assert_eq!(c["agentId"], "claude");
        assert_eq!(c["project"]["initial"], "R");
        assert_eq!(c["publicTitle"], "relay");
        assert_eq!(c["publicText"], "Working");
        assert_eq!(c["keys"][0]["id"], "open");
        assert_eq!(c["keys"][1]["id"], "stop");
        assert_eq!(c["lock"], "project");
    }

    #[test]
    fn several_projects_are_one_card_the_one_that_asks_first() {
        let mut r = t("t-r", "relay", "codex", LiveState::Asks, 500);
        r.tool = Some(RequestTool::Run);
        let l = t("t-l", "lumen", "claude", LiveState::Working, 900);
        let s = t("t-s", "site", "opencode", LiveState::Working, 1_200);
        let v = card(&[set("Mac mini", 2_000, vec![l, r]), set("workpc", 2_100, vec![s])], &Settings::default(), 3_000);
        let c = &v["live"];
        assert_eq!(c["title"], "3 working · 1 needs you");
        assert_eq!(c["sub"], "3 projects");
        let ids: Vec<&str> = c["lines"].as_array().unwrap().iter().map(|x| x["thread"].as_str().unwrap()).collect();
        assert_eq!(ids, ["t-r", "t-s", "t-l"]);
        assert_eq!(c["lines"][0]["text"], "Asks to run a command");
        assert_eq!(c["chip"], "Asks");
        assert_eq!(c["asks"], true);
        assert_eq!(c["thread"], "t-r", "a tap opens the one that needs her");
        assert_eq!(c["publicText"], "3 working · 1 needs you");
        assert!(!c["text"].as_str().unwrap().contains("Thread"), "the shade's text names projects, the lines name threads");
        // No one asking: the chip counts.
        let a = t("a", "relay", "claude", LiveState::Working, 1);
        let b = t("b", "lumen", "claude", LiveState::Working, 2);
        let v = card(&[set("M", 2, vec![a, b])], &Settings::default(), 3);
        assert_eq!(v["live"]["chip"], "2");
        assert_eq!(v["live"]["asks"], false);
        assert_eq!(v["live"]["title"], "2 working");
    }

    #[test]
    fn a_finished_turn_says_done_for_a_minute_then_goes() {
        let mut d = t("t-d", "site", "opencode", LiveState::Done, 1_000);
        d.ended_at = Some(10_000);
        d.files = Some(6);
        let v = card(&[set("M", 10_000, vec![d.clone()])], &Settings::default(), 20_000);
        assert_eq!(v["live"]["text"], "Done · 6 files changed");
        assert_eq!(v["live"]["finished"], true);
        assert_eq!(v["live"]["timeoutAt"], 10_000 + LIVE_DONE_MS);
        assert_eq!(v["live"]["chip"], "Done");
        assert_eq!(v["live"]["keys"].as_array().unwrap().len(), 1, "nothing to stop");
        let v = card(&[set("M", 10_000, vec![d])], &Settings::default(), 10_000 + LIVE_DONE_MS + 1);
        assert_eq!(v["live"]["show"], false);
        assert_eq!(wl::done(Some(1)), "Done · 1 file changed");
        assert_eq!(wl::done(Some(0)), "Done");
    }

    #[test]
    fn off_or_stale_shows_nothing() {
        let a = t("a", "relay", "claude", LiveState::Working, 1);
        let off = Settings { on: false, ..Settings::default() };
        assert_eq!(card(&[set("M", 2, vec![a.clone()])], &off, 3)["live"]["show"], false);
        assert_eq!(card(&[set("M", 2, vec![a])], &Settings::default(), 2 + STALE_MS)["live"]["show"], false);
        assert_eq!(card(&[], &Settings::default(), 1)["live"]["show"], false);
    }

    #[test]
    fn the_steps_in_words() {
        let s = |k, w: Option<&str>| wl::step(Some(&LiveStep { kind: k, what: w.map(str::to_string) }));
        assert_eq!(s(StepKind::Edit, Some("ThreadStore.kt")), "Editing ThreadStore.kt");
        assert_eq!(s(StepKind::Run, None), "Running a command");
        assert_eq!(s(StepKind::Think, Some("x")), "Thinking");
        assert_eq!(wl::step(None), "Working");
        assert_eq!(wl::asks(Some(RequestTool::Edit)), "Asks to change a file");
        assert_eq!(wl::asks(None), "Asks you a question");
        assert_eq!(wl::group_title(0, 0, 2), "2 done");
    }

    #[test]
    fn the_newest_set_of_each_computer_stands() {
        let tmp = std::env::temp_dir().join(format!("lumen-live-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        set_dir(&tmp);
        *SETS.lock().unwrap() = None;
        let running = |at| set("A", at, vec![t("a", "x", "c", LiveState::Working, 1)]);
        assert!(keep(running(10), false));
        assert!(!keep(set("A", 5, vec![]), true), "an older set is not taken");
        assert!(keep(set("B", 7, vec![t("b", "y", "c", LiveState::Working, 1)]), true));
        assert_eq!(sets().len(), 2);
        assert!(keep(set("A", 11, vec![]), false));
        *SETS.lock().unwrap() = None;
        assert!(from_push(&tmp, running(10)).is_none());
        assert!(from_push(&tmp, running(11)).is_none());
        assert!(sets()["m-A"].threads.is_empty());
        assert_eq!(sets()["m-B"].threads.len(), 1);
        assert!(keep(running(12), true));
        assert_eq!(card(&[running(12)], &Settings::default(), 13)["live"]["timeoutAt"], 12 + STALE_MS);
        assert!(keep(set("A", 13, vec![]), false));
        assert!(keep(set("B", 14, vec![]), true));
        assert_eq!(current()["live"]["show"], false);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn the_push_carries_a_set_the_phone_reads() {
        let msg = PushMessage::Live { live: set("Mac mini", 5, vec![t("a", "relay", "claude", LiveState::Working, 1)]), sent: 5 };
        let v = serde_json::to_value(&msg).unwrap();
        assert_eq!(v["t"], "live");
        assert_eq!(v["live"]["machineId"], "m-Mac mini");
        assert_eq!(v["live"]["threads"][0]["threadId"], "a");
        assert_eq!(v["live"]["threads"][0]["state"], "working");
        assert!(v["live"]["threads"][0].get("planDone").is_none(), "no plan: nothing written");
        let back: PushMessage = serde_json::from_value(v).unwrap();
        assert_eq!(back, msg);
    }
}

/// The cards as Android is given them, written out for the pictures (`LUMEN_LIVE_SAMPLES=<file>`): each state of the
/// drawing, through the same `card` and, for the request, the alert's own notice. Nothing is written without it.
#[cfg(test)]
mod samples {
    use super::*;

    fn t(id: &str, title: &str, project: &str, color: &str, agent: &str, state: LiveState, started: Time) -> LiveThread {
        LiveThread {
            thread_id: id.into(),
            title: title.into(),
            agent_id: agent.into(),
            agent: agent.into(),
            project_id: Some(format!("p-{project}")),
            project: Some(project.into()),
            color: Some(color.into()),
            icon_v: None,
            state,
            started_at: started,
            step: None,
            plan_done: 0,
            plan_of: 0,
            tool: None,
            pending_id: None,
            ended_at: None,
            files: None,
        }
    }

    #[test]
    fn write_samples() {
        let Ok(to) = std::env::var("LUMEN_LIVE_SAMPLES") else { return };
        let now: Time = std::env::var("LUMEN_LIVE_NOW").ok().and_then(|s| s.parse().ok()).unwrap_or(1_795_000_000_000);
        let mut out = vec![];
        let set = |threads| LiveSet { machine_id: "m-1".into(), machine: "Mac mini".into(), at: now, threads };
        out.push(json!({ "name": "empty", "notice": card(&[set(vec![])], &Settings::default(), now) }));
        let mut one = t("t-relay", "Fix relay retry backoff", "relay", "#2f9e8f", "claude", LiveState::Working, now - 192_000);
        one.step = Some(LiveStep { kind: StepKind::Run, what: Some("python3 -m unittest test_lumen_relay".into()) });
        one.plan_done = 5;
        one.plan_of = 8;
        for lock in [Lock::Project, Lock::All] {
            let s = Settings { on: true, lock };
            let tag = if lock == Lock::All { "all" } else { "project" };
            out.push(json!({ "name": format!("one-{tag}"), "notice": card(&[set(vec![one.clone()])], &s, now) }));
            let mut r = t("t-relay", "Fix relay retry backoff", "relay", "#2f9e8f", "codex", LiveState::Asks, now - 300_000);
            r.tool = Some(RequestTool::Run);
            let mut l = t("t-lumen", "Paged thread list", "lumen", "#7c3aed", "claude", LiveState::Working, now - 484_000);
            l.step = Some(LiveStep { kind: StepKind::Edit, what: Some("ThreadStore.kt".into()) });
            let mut w = t("t-site", "Spring launch page", "lumen-site", "#c2410c", "opencode", LiveState::Working, now - 107_000);
            w.step = Some(LiveStep { kind: StepKind::Write, what: Some("pricing.html".into()) });
            out.push(json!({ "name": format!("three-{tag}"), "notice": card(&[set(vec![r, l, w])], &s, now) }));
            let mut d = t("t-site", "Spring launch page", "lumen-site", "#c2410c", "opencode", LiveState::Done, now - 400_000);
            d.ended_at = Some(now - 2_000);
            d.files = Some(6);
            out.push(json!({ "name": format!("done-{tag}"), "notice": card(&[set(vec![d])], &s, now) }));
            let mut a = t("t-relay", "Fix relay retry backoff", "relay", "#2f9e8f", "codex", LiveState::Asks, now - 300_000);
            a.tool = Some(RequestTool::Run);
            out.push(json!({ "name": format!("asks-{tag}"), "notice": card(&[set(vec![a])], &s, now) }));
        }
        // The request's own card: the alert's notice, Allow once and Deny.
        let alert = Alert {
            id: "al-relay-1".into(),
            thread_id: "t-relay".into(),
            kind: AlertKind::Request,
            at: now,
            title: "Fix relay retry backoff".into(),
            agent_id: "codex".into(),
            project_id: Some("p-relay".into()),
            pending_id: Some("q-1".into()),
            tool: Some(RequestTool::Run),
            command: Some("python3 -m unittest test_lumen_relay".into()),
            cwd: Some("/Users/dev/code/relay".into()),
            path: None,
            url: None,
            detail: None,
            exit_code: None,
            files: None,
            bot_id: None,
            bot_name: None,
            pct: None,
            addon: None,
        };
        out.push(json!({ "name": "request", "notice": crate::stay::notice_json(&alert, "Codex", "Mac mini", None) }));
        std::fs::write(to, serde_json::to_string_pretty(&out).unwrap()).unwrap();
    }
}
