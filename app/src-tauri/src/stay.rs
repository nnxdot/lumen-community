//! Android hearing from the computer with the app closed, with no push service (docs/NOTIFY.md, "With the app
//! closed"; PLATFORM-04, CONNECT-45).
//!
//! - **Stay connected** (off until she turns it on): a foreground service (`StayService.kt`, under one quiet notice)
//!   keeps the process, and this module keeps a connection of its own to the paired computer, synced, so every
//!   `alert` the engine raises (after its kinds, Do not disturb and Pause) reaches the phone as it happens. Android
//!   starts the service again after a reboot and after an update (`StayBoot.kt`). Its tries to connect pause longer
//!   than the app's (up to five minutes) and start again at once when the network changes.
//! - **A check every 15 minutes** otherwise (`StayCheck.kt`, Android's job scheduler, while paired): one connection,
//!   what needs her since the last check, and closed. It keeps the kinds and Pause the engine keeps, and the quiet
//!   hours by the phone's clock.
//! - **What to show** goes to Android through one queue (`post`, read by `NoticeLoop` in `PushNotices.kt` on a thread
//!   of its own that waits with no timer): a notice to show (`{"show": …}`, the in-app notice's own words, its keys),
//!   one to take down (`{"cancel": …}`), and how the connection stands (`{"stay": …}`, for the service's line). The
//!   app's own in-app notices go the same way on Android, so every notice has the same keys.
//! - **The keys** are `answer.rs`'s: the person's press comes back through `PushActionReceiver` to [`act_now`], which
//!   uses whichever connection is up (this one, the app's) or makes one, within eight seconds.

#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{Condvar, Mutex},
};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    answer::{self, Asked, Key, Surface},
    heard::Heard,
    words, words_push as wp,
};


// ------------------------------------------------------------------------------------------------------------------
// The queue to Android

static QUEUE: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static WAKE: Condvar = Condvar::new();
/// At most this many wait; older ones go first (a notice shown late is worth less than a new one).
const QUEUE_MOST: usize = 64;

/// Something for Android to show, take down or say: JSON for `PushNotices.handle`.
pub fn post(v: Value) {
    let mut q = QUEUE.lock().unwrap_or_else(|p| p.into_inner());
    if q.len() >= QUEUE_MOST {
        q.pop_front();
    }
    q.push_back(v.to_string());
    WAKE.notify_one();
}

/// The next thing for Android, waiting for it with no timer.
pub fn next() -> String {
    let mut q = QUEUE.lock().unwrap_or_else(|p| p.into_inner());
    loop {
        if let Some(s) = q.pop_front() {
            return s;
        }
        q = WAKE.wait(q).unwrap_or_else(|p| p.into_inner());
    }
}

// ------------------------------------------------------------------------------------------------------------------
// A notice as Android shows it

/// A notice's number with the system, the same every time for an alert (a take-down finds it by it).
pub fn notice_number(alert_id: &str) -> i32 {
    let d = alert_id.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    (d & 0x3fff_ffff) as i32
}

fn key_json(k: &[Key]) -> Value {
    Value::Array(k.iter().map(|k| json!({ "id": k.id(), "title": k.title(), "reply": *k == Key::Reply })).collect())
}

/// The notice for an alert, for `PushNotices.kt`: the in-app notice's words, what a locked screen shows instead, its
/// keys with Allow and without (the phone measures the line and picks), and what the keys act on. `question`: its
/// question, when it was read (for its choices).
pub fn notice_json(a: &Alert, agent: &str, machine: &str, question: Option<&QuestionPending>) -> Value {
    let (title, body) = words::notice(a, agent);
    let (public_title, public_body) = words::notice_locked(a);
    let (with_allow, asked) = answer::keys(a, question, Surface::Android, true);
    let (without, _) = answer::keys(a, question, Surface::Android, false);
    let allows = with_allow.contains(&Key::Allow);
    let what = asked.shown.as_ref().and_then(|s| s.what()).map(str::to_string);
    let mut v = json!({
        "show": {
            "id": notice_number(&a.id),
            "tag": a.thread_id,
            "title": title,
            "body": body,
            "publicTitle": public_title,
            "publicBody": public_body,
            "machine": machine,
            "thread": a.thread_id,
            "keys": key_json(&with_allow),
            "keysNoAllow": key_json(&without),
            "asked": serde_json::to_string(&asked).expect("serializes"),
            "replyHint": wp::REPLY_HINT,
            "send": wp::SEND,
            "openToAnswer": wp::UNREACHABLE,
            "channel": wp::PUSH_CHANNEL,
            "channelText": wp::PUSH_CHANNEL_TEXT,
        }
    });
    // Allow stands only where this line is shown whole: the phone measures it (PushNotices.kt). Sent only when there
    // is one: an empty field read by Android's optString is the word "null" (Sam, 2026-12-04: a finished turn's
    // notice said "null").
    if let (true, Some(w)) = (allows, what) {
        v["show"]["allowLine"] = json!(w);
    }
    // Round 19 (addons-phone): an add-on's key on a failure's or a finished run's notice, in Open's place.
    crate::addon_phone::add_alert_keys(&mut v, a);
    v
}

/// A notice that is not an alert (a phone asking to join, a sign-in that stopped): it opens `place` when tapped.
pub fn extra_json(id: &str, title: &str, body: &str, locked: &str, machine: &str, place: &str) -> Value {
    json!({
        "show": {
            "id": notice_number(id),
            "tag": "lumen-extra",
            "title": title,
            "body": body,
            "publicTitle": words::APP,
            "publicBody": locked,
            "machine": machine,
            "place": place,
            "keys": [],
            "keysNoAllow": [],
            "channel": wp::PUSH_CHANNEL,
            "channelText": wp::PUSH_CHANNEL_TEXT,
        }
    })
}

pub fn cancel_json(a_id: &str, thread: &str) -> Value {
    json!({ "cancel": { "id": notice_number(a_id), "tag": thread } })
}

pub fn cancel_extra_json(id: &str) -> Value {
    json!({ "cancel": { "id": notice_number(id), "tag": "lumen-extra" } })
}

/// The places a notice that is not about one thread opens (read by `links`' sibling, `notices::open_place`).
pub const PLACE_JOIN: &str = "settings:account";
pub fn place_agent(id: &str) -> String {
    format!("settings:agents:{id}")
}

/// The two extra notices, for whichever connection heard them.
pub fn extras(heard: &mut Heard, ev: &Event, machine: &str) -> (Vec<Value>, Vec<String>) {
    let mut show = vec![];
    let mut gone = vec![];
    match ev {
        Event::Agents(a) => {
            for (id, name) in heard.agents(&a.agents) {
                show.push(extra_json(
                    &format!("signin:{id}"),
                    &wp::signed_out_title(&name, Some(machine)),
                    wp::SIGNED_OUT_BODY,
                    wp::SIGNED_OUT_LOCKED,
                    machine,
                    &place_agent(&id),
                ));
            }
        }
        Event::Account(a) => {
            for j in heard.account(&a.account) {
                show.push(extra_json(&format!("join:{}", j.id), wp::JOIN_TITLE, wp::JOIN_BODY, wp::JOIN_LOCKED, machine, PLACE_JOIN));
            }
            for j in &a.account.joins {
                if j.state != AccountJoinState::Asks {
                    gone.push(format!("join:{}", j.id));
                }
            }
        }
        _ => {}
    }
    (show, gone)
}

// ------------------------------------------------------------------------------------------------------------------
// The check every 15 minutes

/// What the checks have shown, kept beside the pairing (`stay-seen.json`).
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Checked {
    /// The computer's time of the newest attention the last check saw; `None` before the first check, which only
    /// notes what waits.
    #[serde(default)]
    pub(crate) last_at: Option<Time>,
    /// What was shown, by the request or question's id, or the thread, kind and moment.
    #[serde(default)]
    pub(crate) shown: Vec<String>,
    #[serde(default)]
    deferred: Vec<String>,
}

pub(crate) const CHECKED_MOST: usize = 300;

pub(crate) fn checked_file(dir: &Path) -> PathBuf {
    dir.join("stay-seen.json")
}

/// Whether `minute` (0 to 1439, the phone's clock) is inside the quiet hours.
pub fn quiet_now(q: Option<&AlertQuiet>, minute: u32) -> bool {
    let Some(q) = q else { return false };
    if q.from == q.to {
        return false;
    }
    if q.from < q.to { (q.from..q.to).contains(&minute) } else { minute >= q.from || minute < q.to }
}

/// The key a check remembers a thread's attention by.
pub fn check_key(t: &ThreadShell) -> String {
    match &t.attention.pending_id {
        Some(p) => p.clone(),
        None => format!("{}:{}:{}", t.id, t.attention.kind.as_str(), t.attention.at),
    }
}

impl Checked {
    /// Advance the ordinary watermark even when a desktop is active. Only a still
    /// pending request or question with its original ID may cross that watermark.
    pub(crate) fn collect(&mut self, threads: &[ThreadShell], settings: &AlertSettings, minute: u32) -> Vec<Alert> {
        let mut shown = self.shown.clone();
        shown.extend_from_slice(&settings.phone_muted);
        let list = candidates(threads, settings, minute, self.last_at, &shown, &self.deferred);
        let limit = if settings.desktop_active == Some(true) { 0 } else { 5 };
        self.deferred = list.iter().skip(limit).filter_map(|a| a.pending_id.clone()).collect();
        list.into_iter().take(limit).collect()
    }
}

#[cfg(test)]
fn to_raise(threads: &[ThreadShell], settings: &AlertSettings, minute: u32, last_at: Option<Time>, shown: &[String]) -> Vec<Alert> {
    candidates(threads, settings, minute, last_at, shown, &[]).into_iter().take(5).collect()
}

fn candidates(
    threads: &[ThreadShell], settings: &AlertSettings, minute: u32, last_at: Option<Time>,
    shown: &[String], deferred: &[String],
) -> Vec<Alert> {
    if settings.paused || quiet_now(settings.quiet.as_ref(), minute) {
        return vec![];
    }
    let Some(last) = last_at else { return vec![] };
    threads
        .iter()
        .filter(|t| !t.done && t.snoozed_until.is_none())
        .filter(|t| t.attention.at > last || t.attention.pending_id.as_ref().is_some_and(|id| deferred.contains(id)))
        .filter_map(|t| {
            let kind = match t.attention.kind {
                AttentionKind::Request if settings.kinds.request => AlertKind::Request,
                AttentionKind::Question if settings.kinds.question => AlertKind::Question,
                AttentionKind::Failure if settings.kinds.failure => AlertKind::Failure,
                AttentionKind::Review if settings.kinds.review => AlertKind::Review,
                _ => return None,
            };
            if shown.contains(&check_key(t)) {
                return None;
            }
            Some(Alert {
                id: format!("chk-{}", check_key(t)),
                thread_id: t.id.clone(),
                kind,
                at: t.attention.at,
                title: t.title.clone(),
                agent_id: t.agent_id.clone(),
                project_id: t.project_id.clone(),
                pending_id: t.attention.pending_id.clone(),
                tool: t.attention.tool,
                command: None,
                cwd: None,
                path: None,
                url: None,
                detail: t.attention.detail.clone(),
                exit_code: t.attention.exit_code,
                files: t.change.as_ref().map(|c| c.files),
                bot_id: None,
                bot_name: None,
                pct: None,
                addon: None,
            })
        })
        .take(CHECKED_MOST)
        .collect()
}


/// What a pressed key acts on, as its notice carried it: `None` (the app only opens) for anything that is not exactly
/// that, or names a thread or request by something that is not an id.
pub fn read_asked(s: &str) -> Option<Asked> {
    let a: Asked = serde_json::from_str(s).ok()?;
    let ok = crate::links::id_ok(&a.thread)
        && crate::links::id_ok(&a.alert)
        && a.pending.as_deref().is_none_or(crate::links::id_ok);
    ok.then_some(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(id: &str, kind: AttentionKind, pending: Option<&str>, at: Time) -> ThreadShell {
        let mut t: ThreadShell = serde_json::from_value(json!({
            "id": id, "machineId": "m-1", "title": "Fix the upload", "agentId": "fake", "access": "acceptEdits",
            "createdAt": 1, "updatedAt": at, "run": "idle", "attention": { "kind": "none", "at": at },
            "done": false, "unread": false, "queued": 0
        }))
        .expect("a thread shell");
        t.attention.kind = kind;
        t.attention.pending_id = pending.map(str::to_string);
        t
    }

    #[test]
    fn the_queue_hands_over_in_order_and_keeps_the_newest() {
        while QUEUE.lock().unwrap().pop_front().is_some() {}
        post(json!({"n": 1}));
        post(json!({"n": 2}));
        assert_eq!(next(), r#"{"n":1}"#);
        assert_eq!(next(), r#"{"n":2}"#);
        for i in 0..(QUEUE_MOST + 5) {
            post(json!({ "n": i }));
        }
        assert_eq!(QUEUE.lock().unwrap().len(), QUEUE_MOST);
        assert_eq!(next(), r#"{"n":5}"#);
        while QUEUE.lock().unwrap().pop_front().is_some() {}
    }

    #[test]
    fn desktop_check_keeps_only_unanswered_prompts() {
        let mut s = AlertSettings { desktop_active: Some(true), ..Default::default() };
        let threads = vec![
            shell("a", AttentionKind::Review, None, 110),
            shell("b", AttentionKind::Question, Some("p"), 120),
            shell("c", AttentionKind::Request, Some("q"), 121),
        ];
        let mut check = Checked { last_at: Some(100), ..Default::default() };
        assert!(check.collect(&threads, &s, 600).is_empty());
        check.last_at = Some(121);
        s.desktop_active = Some(false);
        let got = check.collect(&threads[..2], &s, 600);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].pending_id.as_deref(), Some("p"));
        assert!(check.collect(&threads, &s, 600).is_empty());
        check.last_at = Some(100);
        s.phone_muted.push(check_key(&threads[0]));
        assert!(check.collect(&threads[..1], &s, 600).is_empty());
    }

    #[test]
    fn a_check_raises_what_is_new_of_the_kinds_she_keeps() {
        let s = AlertSettings::default();
        let threads = vec![
            shell("t-1", AttentionKind::Request, Some("q-1"), 100),
            shell("t-2", AttentionKind::Review, None, 90),
            shell("t-3", AttentionKind::Working, None, 120),
            shell("t-4", AttentionKind::Question, Some("q-4"), 40),
        ];
        // The first check only notes.
        assert!(to_raise(&threads, &s, 600, None, &[]).is_empty());
        let got: Vec<String> = to_raise(&threads, &s, 600, Some(50), &[]).iter().map(|a| a.thread_id.clone()).collect();
        assert_eq!(got, ["t-1", "t-2"]);
        // Shown before: not again.
        assert_eq!(to_raise(&threads, &s, 600, Some(50), &["q-1".into()]).len(), 1);
        // Paused, a kind off, the quiet hours by the phone's clock.
        assert!(to_raise(&threads, &AlertSettings { paused: true, ..s.clone() }, 600, Some(50), &[]).is_empty());
        let mut no_review = s.clone();
        no_review.kinds.review = false;
        assert_eq!(to_raise(&threads, &no_review, 600, Some(50), &[]).len(), 1);
        let quiet = AlertSettings { quiet: Some(AlertQuiet { from: 22 * 60, to: 7 * 60 }), ..s.clone() };
        assert!(to_raise(&threads, &quiet, 23 * 60, Some(50), &[]).is_empty());
        assert!(to_raise(&threads, &quiet, 3 * 60, Some(50), &[]).is_empty());
        assert_eq!(to_raise(&threads, &quiet, 12 * 60, Some(50), &[]).len(), 2);
        // Done or snoozed: nothing.
        let mut done = threads.clone();
        done[0].done = true;
        done[1].snoozed_until = Some(1);
        assert!(to_raise(&done, &s, 600, Some(50), &[]).is_empty());
    }

    #[test]
    fn a_notice_for_android_carries_its_words_its_keys_and_what_they_act_on() {
        let t = shell("t-1", AttentionKind::Request, Some("q-1"), 100);
        let mut a = to_raise(&[t], &AlertSettings::default(), 600, Some(1), &[]).remove(0);
        a.tool = Some(RequestTool::Run);
        a.command = Some("npm test".into());
        let v = notice_json(&a, "Claude Code", "Mac mini", None);
        let s = &v["show"];
        assert_eq!(s["title"], "Claude Code wants to run a command");
        assert_eq!(s["publicTitle"], "Lumen Next");
        assert!(!s["publicBody"].as_str().unwrap().contains("npm"), "a locked screen shows no command");
        assert_eq!(s["allowLine"], "npm test");
        assert_eq!(s["keys"][0]["id"], "allow");
        assert_eq!(s["keysNoAllow"][0]["id"], "deny");
        assert_eq!(s["keys"][2]["reply"], true);
        let asked: Asked = serde_json::from_str(s["asked"].as_str().unwrap()).unwrap();
        assert_eq!(asked.pending.as_deref(), Some("q-1"));
        assert_eq!(asked.shown.unwrap().command.as_deref(), Some("npm test"));
        // A command that cannot be shown whole: no line to measure, and no Allow either way.
        a.command = Some("make && make install\nrm -rf /".into());
        let v = notice_json(&a, "Claude Code", "Mac mini", None);
        assert!(v["show"].get("allowLine").is_none());
        assert_eq!(v["show"]["keys"][0]["id"], "deny");
    }

    #[test]
    fn a_pressed_key_with_a_forged_target_only_opens_the_app() {
        assert!(read_asked(r#"{"thread":"t-1","alert":"al-1","kind":"request","pending":"q-1"}"#).is_some());
        assert!(read_asked(r#"{"thread":"../x","alert":"a","kind":"request","pending":"q-1"}"#).is_none());
        assert!(read_asked(r#"{"thread":"t-1","alert":"a","kind":"request","pending":"q 1"}"#).is_none());
        assert!(read_asked("not json").is_none());
    }

    #[test]
    fn quiet_hours_cross_midnight() {
        let q = AlertQuiet { from: 22 * 60, to: 7 * 60 };
        assert!(quiet_now(Some(&q), 23 * 60) && quiet_now(Some(&q), 0) && !quiet_now(Some(&q), 7 * 60));
        let day = AlertQuiet { from: 9 * 60, to: 17 * 60 };
        assert!(quiet_now(Some(&day), 12 * 60) && !quiet_now(Some(&day), 18 * 60));
        assert!(!quiet_now(None, 0));
    }
}

/// The notices as Android is given them, written out for a look at their words (`LUMEN_NOTICE_SAMPLES=<file>`;
/// the design pass draws them). Nothing is written without it.
#[cfg(test)]
mod samples {
    use super::*;

    fn alert(kind: AlertKind, tool: Option<RequestTool>, command: Option<&str>, title: &str) -> Alert {
        Alert {
            id: format!("al-{}", title.len()),
            thread_id: "t-1".into(),
            kind,
            at: 5,
            title: title.into(),
            agent_id: "claude".into(),
            project_id: None,
            pending_id: matches!(kind, AlertKind::Request | AlertKind::Question).then(|| "q-1".to_string()),
            tool,
            command: command.map(str::to_string),
            cwd: Some("/Users/dev/code/lumen".into()),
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

    #[test]
    fn write_samples() {
        let Ok(to) = std::env::var("LUMEN_NOTICE_SAMPLES") else { return };
        let mut out = vec![];
        let mut add = |name: &str, v: Value| out.push(json!({ "name": name, "notice": v }));
        add("request, short command", notice_json(&alert(AlertKind::Request, Some(RequestTool::Run), Some("npm test"), "Fix the upload"), "Claude Code", "Mac mini", None));
        add("request, long command", notice_json(&alert(AlertKind::Request, Some(RequestTool::Run), Some("rm -rf build && npm run build -- --filter=@lumen/app --verbose && npm test"), "A thread with a long title that goes on past the end of a notice"), "Claude Code", "Mac mini", None));
        let mut q = alert(AlertKind::Question, None, None, "Pick a test runner");
        q.detail = Some("Which test runner should I use?".into());
        let qp = QuestionPending { id: "q-1".into(), thread_id: "t-1".into(), at: 5, text: "Which?".into(), choices: vec![Choice { id: "a".into(), title: "Vitest".into(), detail: None }, Choice { id: "b".into(), title: "Jest".into(), detail: None }], allow_text: true, multi: false, header: None, more: None };
        add("question with two choices", notice_json(&q, "Codex", "Mac mini", Some(&qp)));
        let mut f = alert(AlertKind::Failure, None, None, "Nightly build");
        f.detail = Some("notarytool: error: The keychain is locked.".into());
        f.exit_code = Some(1);
        add("failure", notice_json(&f, "Codex", "build-box", None));
        let mut r = alert(AlertKind::Review, None, None, "Monthly limits in the meter");
        r.files = Some(14);
        add("review", notice_json(&r, "OpenCode", "Mac mini", None));
        add("join request", extra_json("join:J1", wp::JOIN_TITLE, wp::JOIN_BODY, wp::JOIN_LOCKED, "Mac mini", PLACE_JOIN));
        add("sign-in ended", extra_json("signin:claude", &wp::signed_out_title("Claude Code", Some("Mac mini")), wp::SIGNED_OUT_BODY, wp::SIGNED_OUT_LOCKED, "Mac mini", &place_agent("claude")));
        add("stay connected", json!({ "stay": { "title": wp::STAY_TITLE, "line": wp::stay_line("Mac mini", "relay") } }));
        add("stay connected, away", json!({ "stay": { "title": wp::STAY_TITLE, "line": wp::stay_line("Mac mini", "unreachable") } }));
        std::fs::write(to, serde_json::to_string_pretty(&out).unwrap()).unwrap();
    }
}
