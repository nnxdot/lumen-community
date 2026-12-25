//! Alerts (docs/NOTIFY.md), through the client: what is worth a notice, once, and the person's choices about them.

mod common;

use common::*;
use lumen_client::Error;
use lumen_proto::*;

fn alerts(evs: &[Event]) -> Vec<&Alert> {
    evs.iter()
        .filter_map(|e| match e {
            Event::Alert(a) => Some(&a.alert),
            _ => None,
        })
        .collect()
}

/// Everything up to now: an alert is sent right after the shell that made it, so a wait that stops at a shell must
/// take what follows it. `usage.refresh` sends `usage` at once, after anything sent before.
async fn settle(c: &lumen_client::Client, ev: &mut Events) -> Vec<Event> {
    c.call::<UsageRefresh>(Empty {}).await.unwrap();
    ev.until(|e| matches!(e, Event::Usage(_))).await
}

/// A run's events and what follows its last shell.
async fn run_ends(c: &lumen_client::Client, ev: &mut Events, tid: &str) -> Vec<Event> {
    let mut evs = ev.until_run_ends(tid).await;
    evs.extend(settle(c, ev).await);
    evs
}

async fn set(c: &lumen_client::Client, p: AlertsSetParams) -> AlertSettings {
    c.call::<AlertsSet>(p).await.unwrap().settings
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_kind_once_and_nothing_else() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == FEATURE_ALERTS));
    let repo = h.repo("proj");
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;

    // A request: the whole command, the pending to answer, sent to a client that has not opened the thread.
    let tid = c.create_thread(create(Some(&p.id), Access::AcceptEdits, "needs a request")).await.unwrap();
    let evs = ev.until(|e| matches!(e, Event::Alert(_))).await;
    let a = alerts(&evs)[0].clone();
    assert_eq!(a.kind, AlertKind::Request);
    assert_eq!(a.thread_id, tid);
    assert_eq!(a.agent_id, "fake");
    assert_eq!(a.project_id.as_deref(), Some(p.id.as_str()));
    assert_eq!(a.tool, Some(RequestTool::Run));
    assert_eq!(a.command.as_deref(), Some("rm -rf build && npm run build"));
    assert!(a.cwd.is_some());
    assert_eq!(a.title, "needs a request");
    // It comes right after the shell that made it a request, with that shell's pending.
    let shell = evs
        .iter()
        .rev()
        .find_map(|e| match e {
            Event::Shell(s) if s.thread.id == tid => Some(&s.thread),
            _ => None,
        })
        .unwrap();
    assert_eq!(shell.attention.kind, AttentionKind::Request);
    assert_eq!(a.pending_id, shell.attention.pending_id);
    c.answer(PendingAnswerParams {
        id: a.pending_id.clone().unwrap(),
        decision: Some(Decision::Allow),
        scope: Some(Scope::Once),
        ..Default::default()
    })
    .await
    .unwrap();
    // The run then ends with nothing changed: not worth a notice.
    let mut evs = ev.until_idle(&tid).await;
    evs.extend(settle(&c, &mut ev).await);
    assert!(alerts(&evs).is_empty(), "{:?}", alerts(&evs));

    // Changes left for review: the files' count and the first sentence.
    let t2 = c.create_thread(create(Some(&p.id), Access::FullAccess, "change a file")).await.unwrap();
    let evs = run_ends(&c, &mut ev, &t2).await;
    let got = alerts(&evs);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].kind, AlertKind::Review);
    assert_eq!(got[0].files, Some(1));
    assert!(got[0].detail.as_deref().is_some_and(|d| !d.is_empty()));
    assert!(got[0].pending_id.is_none());

    // A failure: its line and exit code.
    let t3 = c.create_thread(create(None, Access::FullAccess, "this will fail")).await.unwrap();
    let evs = run_ends(&c, &mut ev, &t3).await;
    let got = alerts(&evs);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].kind, AlertKind::Failure);
    assert_eq!(got[0].exit_code, Some(1));
    assert_eq!(got[0].detail.as_deref(), Some("Error: Cannot find module 'vite'"));

    // A question: its text.
    let t4 = c.create_thread(create(None, Access::FullAccess, "a question")).await.unwrap();
    let evs = ev.until(|e| matches!(e, Event::Alert(a) if a.alert.thread_id == t4)).await;
    let q = alerts(&evs).into_iter().find(|a| a.thread_id == t4).unwrap().clone();
    assert_eq!(q.kind, AlertKind::Question);
    assert!(q.detail.as_deref().is_some_and(|d| d.ends_with('?')), "{:?}", q.detail);
    c.answer(PendingAnswerParams { id: q.pending_id.unwrap(), text: Some("vitest".into()), ..Default::default() })
        .await
        .unwrap();
    let mut evs = ev.until_idle(&t4).await;
    evs.extend(settle(&c, &mut ev).await);
    assert!(alerts(&evs).is_empty());

    // An echo, and a run that is stopped: nothing.
    let t5 = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
    let evs = run_ends(&c, &mut ev, &t5).await;
    assert!(alerts(&evs).is_empty());
    let t6 = c.create_thread(create(None, Access::FullAccess, "slow")).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == t6 && s.thread.run == RunState::Working)).await;
    c.stop(&t6).await.unwrap();
    let mut evs = ev.until_idle(&t6).await;
    evs.extend(settle(&c, &mut ev).await);
    assert!(alerts(&evs).is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_persons_choices_hold_and_last() {
    let mut h = Harness::new().await;
    let (c, _s, mut ev) = h.client().await;
    let (c2, _s2, mut ev2) = h.client().await;
    let first = c.call::<AlertsGet>(Empty {}).await.unwrap().settings;
    assert_eq!(
        first,
        AlertSettings {
            phone_idle_minutes: Some(2),
            always_phone: Some(false),
            desktop_active: Some(false),
            ..Default::default()
        }
    );
    for bad in [0, 3, 11] {
        let params = AlertsSetParams { phone_idle_minutes: Some(bad), ..Default::default() };
        assert!(c.call::<AlertsSet>(params).await.is_err());
    }
    set(&c, AlertsSetParams { phone_idle_minutes: Some(5), always_phone: Some(true), ..Default::default() }).await;
    assert!(first.kinds.request && first.kinds.question && first.kinds.failure && first.kinds.review);
    assert!(!first.paused && first.quiet.is_none());

    // Requests off: the request still waits, with no alert. Every connection hears the change.
    let s = set(
        &c,
        AlertsSetParams {
            kinds: Some(AlertKindsSet { request: Some(false), ..Default::default() }),
            ..Default::default()
        },
    )
    .await;
    assert!(!s.kinds.request && s.kinds.failure);
    ev2.until(|e| matches!(e, Event::Alerts(a) if !a.settings.kinds.request)).await;
    let t1 = c.create_thread(create(None, Access::AcceptEdits, "needs a request")).await.unwrap();
    let mut evs = ev.until(|e| is_waiting(e, &t1)).await;
    c.stop(&t1).await.unwrap();
    evs.extend(ev.until_idle(&t1).await);
    assert!(alerts(&evs).is_empty());
    // Failures still on.
    let t2 = c.create_thread(create(None, Access::FullAccess, "this will fail")).await.unwrap();
    let evs = run_ends(&c, &mut ev, &t2).await;
    assert_eq!(alerts(&evs).len(), 1);

    // Paused: nothing at all.
    set(&c, AlertsSetParams { paused: Some(true), ..Default::default() }).await;
    let t3 = c.create_thread(create(None, Access::FullAccess, "this will fail")).await.unwrap();
    let evs = run_ends(&c, &mut ev, &t3).await;
    assert!(alerts(&evs).is_empty());
    set(&c, AlertsSetParams { paused: Some(false), ..Default::default() }).await;

    // Quiet hours around this minute: nothing. Hours that do not hold it: the alert.
    let now = lumen_engine::alerts::local_minute(lumen_engine::util::now_ms()).expect("the local time");
    let around = AlertQuiet { from: (now + 1439) % 1440, to: (now + 2) % 1440 };
    let s = set(&c, AlertsSetParams { quiet: Some(Some(around)), ..Default::default() }).await;
    assert_eq!(s.quiet, Some(around));
    let t4 = c.create_thread(create(None, Access::FullAccess, "this will fail")).await.unwrap();
    let evs = run_ends(&c, &mut ev, &t4).await;
    assert!(alerts(&evs).is_empty());
    let away = AlertQuiet { from: (now + 600) % 1440, to: (now + 700) % 1440 };
    set(&c, AlertsSetParams { quiet: Some(Some(away)), ..Default::default() }).await;
    let t5 = c.create_thread(create(None, Access::FullAccess, "this will fail")).await.unwrap();
    let evs = run_ends(&c, &mut ev, &t5).await;
    assert_eq!(alerts(&evs).len(), 1);

    // A bad hour and an empty span are refused, and change nothing.
    for q in [AlertQuiet { from: 1440, to: 3 }, AlertQuiet { from: 5, to: 5 }] {
        let bad = c.call::<AlertsSet>(AlertsSetParams { quiet: Some(Some(q)), ..Default::default() }).await;
        assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })), "{q:?}");
    }

    // A snoozed thread is not worth a notice.
    let t6 = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
    run_ends(&c, &mut ev, &t6).await;
    c.call::<ThreadUpdate>(ThreadUpdateParams {
        id: t6.clone(),
        snoozed_until: Some(lumen_engine::util::now_ms() + 3_600_000),
        ..Default::default()
    })
    .await
    .unwrap();
    c.send(&t6, "this will fail").await.unwrap();
    let evs = run_ends(&c, &mut ev, &t6).await;
    assert!(alerts(&evs).is_empty());

    // The choices last across a restart; `quiet: null` takes the hours away.
    drop(c2);
    drop(c);
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, _s, _ev) = h.client().await;
    let kept = c.call::<AlertsGet>(Empty {}).await.unwrap().settings;
    assert!(!kept.kinds.request && kept.kinds.question);
    assert_eq!(kept.quiet, Some(away));
    assert!(!kept.paused);
    assert_eq!((kept.phone_idle_minutes, kept.always_phone), (Some(5), Some(true)));
    let s = set(&c, AlertsSetParams { quiet: Some(None), ..Default::default() }).await;
    assert_eq!(s.quiet, None);
    assert!(!s.kinds.request, "a change to one setting leaves the others");
}

fn is_waiting(e: &Event, tid: &str) -> bool {
    matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Waiting)
}

#[test]
fn the_local_minute_is_a_minute_of_the_day() {
    let m = lumen_engine::alerts::local_minute(lumen_engine::util::now_ms()).unwrap();
    assert!(m < 1440);
    // An hour later is 60 minutes on, round the clock (no time zone changes by the hour within one hour, except at a
    // change of daylight saving time, when it is 0 or 120).
    let later = lumen_engine::alerts::local_minute(lumen_engine::util::now_ms() + 3_600_000).unwrap();
    let d = (later + 1440 - m) % 1440;
    assert!([0, 60, 120].contains(&d), "{m} then {later}");
}
