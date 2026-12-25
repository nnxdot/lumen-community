//! Schedules (docs/SCHEDULES.md) through the client, on an engine whose clock and time zone the test holds: each kind
//! of "when", a clock change both ways, a missed run inside and outside its window, overlap, three failures, the
//! day's cap, a restart keeping the next run, and the limits. Nothing waits for a real hour: the test moves the clock
//! and tells the one timer.

mod common;

use std::{
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
    time::Duration,
};

use common::*;
use lumen_client::{Client, Error, Options};
use lumen_engine::{Running, schedules::Zone, util::Clock};
use lumen_proto::*;

const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;
const DAY: i64 = 24 * HOUR;
/// 2026-11-23 00:00 UTC, a Monday.
const MON: i64 = 1_795_392_000_000;

/// An engine whose wall clock is `now` (moved by the test) and whose zone is `zone`.
struct Timed {
    h: Harness,
    now: Arc<AtomicI64>,
    c: Client,
    ev: Events,
}

impl Timed {
    async fn new(start: i64, zone: Zone) -> Timed {
        let now = Arc::new(AtomicI64::new(start));
        let n = now.clone();
        let h = Harness::with(move |c| {
            c.clock = Clock::new(move || n.load(Ordering::SeqCst));
            c.zone = zone;
        })
        .await;
        let (c, _, ev) = h.client().await;
        Timed { h, now, c, ev }
    }

    /// Sets the wall clock and tells the timer.
    fn set(&self, t: i64) {
        self.now.store(t, Ordering::SeqCst);
        self.h.engine().engine.clock_moved();
    }

    async fn make(&self, p: ScheduleParams) -> Schedule {
        self.c.call::<ScheduleCreate>(p).await.expect("schedule made").schedule
    }

    async fn get(&self, id: &str) -> Schedule {
        let l = self.c.call::<ScheduleList>(Empty {}).await.unwrap();
        l.schedules.into_iter().find(|s| s.id == id).expect("listed")
    }

    async fn runs(&self, id: &str) -> Vec<ScheduleRun> {
        self.c.call::<ScheduleRuns>(ScheduleRunsParams { id: id.into(), limit: None }).await.unwrap().runs
    }

    /// Waits for the schedule's event that `f` takes.
    async fn until(&mut self, id: &str, f: impl Fn(&Schedule) -> bool) -> Schedule {
        let evs = self.ev.until(|e| matches!(e, Event::Schedule(s) if s.schedule.id == id && f(&s.schedule))).await;
        match evs.into_iter().last() {
            Some(Event::Schedule(s)) => s.schedule,
            _ => unreachable!(),
        }
    }

    /// Waits until the schedule's last run has ended.
    async fn ended(&mut self, id: &str) -> Schedule {
        self.until(id, |s| s.last.as_ref().is_some_and(|r| r.state != ScheduleRunState::Working)).await
    }

    /// Run now, then the schedule once that run has ended.
    async fn run_now(&mut self, id: &str) -> Schedule {
        let run = self.c.call::<ScheduleRunNow>(IdParams { id: id.into() }).await.expect("run now").run;
        self.until(id, |s| s.last.as_ref().is_some_and(|r| r.id == run.id && r.state != ScheduleRunState::Working))
            .await
    }

    /// The timer has had its turn: a round trip after a short pause (for asserting that nothing ran).
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_millis(150)).await;
        let _ = self.c.call::<ScheduleList>(Empty {}).await;
    }
}

fn daily(time: &str, days: &[u8]) -> ScheduleWhen {
    ScheduleWhen::Daily { time: time.into(), days: days.to_vec() }
}

/// An unattended schedule: at Full access, as its runs have nobody to answer what they ask (`ScheduleParams::new`
/// itself starts at Accept edits, never Full access unasked).
fn echo(name: &str, when: ScheduleWhen) -> ScheduleParams {
    ScheduleParams { access: Access::FullAccess, ..ScheduleParams::new(name, "fake", "check the nightly build", when) }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_kind_of_when_runs_at_its_time_as_a_thread_of_its_own() {
    // Friday 27 November, 10:00 UTC; the zone is UTC.
    let fri = MON + 4 * DAY;
    let mut t = Timed::new(fri + 10 * HOUR, Zone::fixed(0)).await;

    // Weekdays at 09:00, made on a Friday after nine: Monday.
    let wk = t.make(echo("Nightly build", daily("09:00", &[5, 1, 2, 3, 4, 4]))).await;
    assert_eq!(wk.when, daily("09:00", &[1, 2, 3, 4, 5]), "days are kept sorted, once each");
    assert_eq!(wk.next_at, Some(MON + 7 * DAY + 9 * HOUR));
    assert_eq!(
        (wk.on, wk.by, wk.thread, wk.overlap, wk.catch_up, wk.day_most),
        (true, ScheduleBy::Person, ScheduleThread::New, ScheduleOverlap::Skip, 60, 24)
    );

    // Every day.
    let ev = t.make(echo("Every day", daily("09:00", &[]))).await;
    assert_eq!(ev.next_at, Some(fri + DAY + 9 * HOUR));

    // Every 6 hours from a moment: the first one after now.
    let hr = t.make(echo("Six hours", ScheduleWhen::Hours { every: 6, from: fri + HOUR })).await;
    assert_eq!(hr.next_at, Some(fri + 13 * HOUR));

    // Cron: every 15 minutes, and 09:30 on the 1st of the month.
    let cq = t.make(echo("Quarter", ScheduleWhen::Cron { line: "*/15  * * * *".into() })).await;
    assert_eq!(cq.when, ScheduleWhen::Cron { line: "*/15 * * * *".into() }, "kept with single spaces");
    assert_eq!(cq.next_at, Some(fri + 10 * HOUR + 15 * MIN));
    let cm = t.make(echo("Monthly", ScheduleWhen::Cron { line: "30 9 1 * *".into() })).await;
    // 1 December 2026.
    assert_eq!(cm.next_at, Some(MON + 8 * DAY + 9 * HOUR + 30 * MIN));

    // Once, in an hour.
    let once = t.make(echo("Once", ScheduleWhen::Once { at: fri + 11 * HOUR })).await;
    assert_eq!(once.next_at, Some(fri + 11 * HOUR));

    // schedule.next: the next three, for the dialog.
    let n =
        t.c.call::<ScheduleNext>(ScheduleNextParams { when: daily("09:00", &[1, 2, 3, 4, 5]), count: None })
            .await
            .unwrap();
    assert_eq!(n.next, vec![MON + 7 * DAY + 9 * HOUR, MON + 8 * DAY + 9 * HOUR, MON + 9 * DAY + 9 * HOUR]);

    // The quarter's time comes: one run, a thread of its own marked and titled, the next quarter after it.
    t.set(fri + 10 * HOUR + 15 * MIN);
    let s = t.ended(&cq.id).await;
    let run = s.last.clone().unwrap();
    assert_eq!((run.state, run.due_at, run.why), (ScheduleRunState::Done, fri + 10 * HOUR + 15 * MIN, None));
    assert_eq!(s.next_at, Some(fri + 10 * HOUR + 30 * MIN));
    let tid = run.thread_id.clone().unwrap();
    let snap = t.c.call::<Sync>(Empty {}).await.unwrap();
    let th = snap.threads.iter().find(|x| x.id == tid).unwrap();
    assert_eq!(th.schedule_id.as_deref(), Some(cq.id.as_str()));
    assert_eq!(th.title, "Quarter · 27 Nov");
    assert_eq!(th.agent_id, "fake");

    // Once: runs at its time, then is off and done.
    t.set(fri + 11 * HOUR);
    let s = t.until(&once.id, |s| !s.on).await;
    assert_eq!((s.off_why, s.next_at), (Some(ScheduleOffWhy::Done), None));
    let s = t.ended(&once.id).await;
    assert_eq!(s.last.unwrap().state, ScheduleRunState::Done);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_night_the_clock_goes_forward_a_skipped_time_runs_once_after_the_jump() {
    // At 01:00 UTC on Monday the clock jumps from 02:00 (UTC+1) to 03:00 (UTC+2).
    let jump = MON + HOUR;
    let zone = Zone::new(move |t| if t < jump { HOUR } else { 2 * HOUR });
    let mut t = Timed::new(MON - 2 * HOUR, zone).await;
    let s = t.make(echo("Half past two", daily("02:30", &[]))).await;
    // 02:30 does not happen that night: it runs at 03:30 on the new clock, 01:30 UTC.
    assert_eq!(s.next_at, Some(MON + 90 * MIN));
    // A time after the gap stays where it is: 03:15 is 01:15 UTC.
    let n = t.c.call::<ScheduleNext>(ScheduleNextParams { when: daily("03:15", &[]), count: Some(2) }).await.unwrap();
    assert_eq!(n.next, vec![MON + 75 * MIN, MON + DAY + 75 * MIN]);
    t.set(MON + 90 * MIN);
    let s = t.ended(&s.id).await;
    assert_eq!(s.last.as_ref().unwrap().state, ScheduleRunState::Done);
    // The next is the next day's 02:30, on the new clock.
    assert_eq!(s.next_at, Some(MON + DAY + 30 * MIN));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_night_the_clock_goes_back_a_repeated_time_runs_once() {
    // At 01:00 UTC on Monday the clock goes back from 03:00 (UTC+2) to 02:00 (UTC+1): 02:00 to 03:00 happens twice.
    let back = MON + HOUR;
    let zone = Zone::new(move |t| if t < back { 2 * HOUR } else { HOUR });
    let mut t = Timed::new(MON - 3 * HOUR, zone).await;
    let s = t.make(echo("Half past two", daily("02:30", &[]))).await;
    // The first 02:30 is 00:30 UTC.
    assert_eq!(s.next_at, Some(MON + 30 * MIN));
    t.set(MON + 30 * MIN);
    let s = t.ended(&s.id).await;
    // Not again at the second 02:30 (01:30 UTC): the next is Tuesday's, at UTC+1.
    assert_eq!(s.next_at, Some(MON + DAY + 90 * MIN));
    t.set(MON + 90 * MIN);
    t.settle().await;
    assert_eq!(t.runs(&s.id).await.len(), 1, "the repeated hour ran it twice");

    // Every N hours counts real hours across the change: 3 hours from 23:00 UTC Sunday is 02:00 UTC.
    let h = t.make(echo("Three hours", ScheduleWhen::Hours { every: 3, from: MON - HOUR })).await;
    assert_eq!(h.next_at, Some(MON + 2 * HOUR));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_clock_set_back_does_not_run_a_time_again() {
    let mut t = Timed::new(MON + 8 * HOUR, Zone::fixed(0)).await;
    let s = t.make(echo("Nine", daily("09:00", &[]))).await;
    t.set(MON + 9 * HOUR);
    let s = t.ended(&s.id).await;
    assert_eq!(s.next_at, Some(MON + DAY + 9 * HOUR));
    // Someone sets the clock back an hour, then it passes nine again.
    t.set(MON + 8 * HOUR);
    t.settle().await;
    t.set(MON + 9 * HOUR + MIN);
    t.settle().await;
    assert_eq!(t.runs(&s.id).await.len(), 1);
    assert_eq!(t.get(&s.id).await.next_at, Some(MON + DAY + 9 * HOUR));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_time_missed_while_asleep_runs_once_inside_its_window_and_is_said_missed_outside() {
    let mut t = Timed::new(MON + 8 * HOUR, Zone::fixed(0)).await;
    let s = t.make(echo("Nine", daily("09:00", &[]))).await;
    // The computer wakes at 09:40: inside the hour, so it runs once, late.
    t.set(MON + 9 * HOUR + 40 * MIN);
    let s = t.ended(&s.id).await;
    let r = s.last.clone().unwrap();
    assert_eq!((r.state, r.due_at, r.at), (ScheduleRunState::Done, MON + 9 * HOUR, MON + 9 * HOUR + 40 * MIN));
    assert_eq!(s.look, None);

    // The next morning it wakes at 12:00, three hours late: missed, said so, and the next is the day after.
    t.set(MON + DAY + 12 * HOUR);
    let s = t.until(&s.id, |s| s.last.as_ref().is_some_and(|r| r.state == ScheduleRunState::Missed)).await;
    assert_eq!(s.look, Some(ScheduleLook::Missed));
    assert_eq!(s.next_at, Some(MON + 2 * DAY + 9 * HOUR));
    assert_eq!(s.last.as_ref().unwrap().thread_id, None);
    // A look, then seen.
    let s =
        t.c.call::<ScheduleUpdate>(ScheduleUpdateParams { id: s.id.clone(), seen: Some(true), ..Default::default() })
            .await
            .unwrap()
            .schedule;
    assert_eq!(s.look, None);

    // A window of 0 minutes still runs a few minutes late (the timer's own reach after a sleep)...
    let z = t.make(ScheduleParams { catch_up: Some(0), ..echo("Never late", daily("10:00", &[])) }).await;
    assert_eq!(z.catch_up, 0);
    t.set(MON + 2 * DAY + 10 * HOUR + 4 * MIN);
    let z = t.ended(&z.id).await;
    assert_eq!(z.last.unwrap().state, ScheduleRunState::Done);

    // ...and every hour, off for three days, wakes to one record, not 72 runs.
    let h = t.make(echo("Hourly", ScheduleWhen::Hours { every: 1, from: MON })).await;
    t.set(MON + 6 * DAY + 30 * MIN);
    let h = t.until(&h.id, |s| s.last.is_some()).await;
    assert_eq!(h.last.as_ref().unwrap().state, ScheduleRunState::Missed);
    assert_eq!(h.next_at, Some(MON + 6 * DAY + HOUR));
    assert_eq!(t.runs(&h.id).await.len(), 1);
    // Missed again the next time: folded into the same record.
    t.set(MON + 7 * DAY + 30 * MIN);
    let h = t.until(&h.id, |s| s.last.as_ref().is_some_and(|r| r.count == Some(2))).await;
    assert_eq!(t.runs(&h.id).await.len(), 1);
    assert_eq!(h.last.unwrap().due_at, MON + 6 * DAY + HOUR);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn overlap_skips_or_queues_one_while_the_last_run_works() {
    let mut t = Timed::new(MON, Zone::fixed(0)).await;
    let s = t
        .make(ScheduleParams {
            text: "slow".into(),
            ..echo("Slow", ScheduleWhen::Hours { every: 1, from: MON + HOUR })
        })
        .await;
    let run = t.c.call::<ScheduleRunNow>(IdParams { id: s.id.clone() }).await.unwrap().run;
    assert_eq!((run.state, run.why), (ScheduleRunState::Working, Some(ScheduleRunWhy::Now)));
    let s1 = t.until(&s.id, |s| s.last.as_ref().is_some_and(|r| r.thread_id.is_some())).await;
    let tid = s1.last.unwrap().thread_id.unwrap();
    // Run now again while it works: refused.
    let again = t.c.call::<ScheduleRunNow>(IdParams { id: s.id.clone() }).await;
    assert!(matches!(again, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{again:?}");
    // Its time comes while it works: skipped, and said so.
    t.set(MON + HOUR);
    let sk = t.until(&s.id, |s| s.last.as_ref().is_some_and(|r| r.state == ScheduleRunState::Skipped)).await;
    assert_eq!(sk.last.as_ref().unwrap().why, Some(ScheduleRunWhy::Overlap));
    assert_eq!(sk.next_at, Some(MON + 2 * HOUR));
    // The working one is stopped: its record says so.
    t.c.call::<ThreadStop>(IdParams { id: tid.clone() }).await.unwrap();
    let runs = t.runs(&s.id).await;
    assert_eq!(
        runs.iter().map(|r| r.state).collect::<Vec<_>>(),
        vec![ScheduleRunState::Skipped, ScheduleRunState::Stopped]
    );

    // Queue: one waits, and starts when the working one ends.
    t.c.call::<ScheduleUpdate>(ScheduleUpdateParams {
        id: s.id.clone(),
        overlap: Some(ScheduleOverlap::Queue),
        ..Default::default()
    })
    .await
    .unwrap();
    t.c.call::<ScheduleRunNow>(IdParams { id: s.id.clone() }).await.unwrap();
    let w = t
        .until(&s.id, |s| {
            s.last.as_ref().is_some_and(|r| r.thread_id.is_some() && r.state == ScheduleRunState::Working)
        })
        .await;
    let first = w.last.unwrap();
    t.set(MON + 2 * HOUR);
    let q = t.until(&s.id, |s| s.waiting).await;
    assert_eq!(q.last.as_ref().unwrap().id, first.id, "a waiting run is not a record yet");
    t.c.call::<ThreadStop>(IdParams { id: first.thread_id.clone().unwrap() }).await.unwrap();
    let started = t
        .until(&s.id, |s| !s.waiting && s.last.as_ref().is_some_and(|r| r.id != first.id && r.thread_id.is_some()))
        .await;
    let second = started.last.unwrap();
    assert_ne!(second.thread_id, first.thread_id);
    t.c.call::<ThreadStop>(IdParams { id: second.thread_id.unwrap() }).await.unwrap();
    t.ended(&s.id).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn three_failures_in_a_row_switch_a_schedule_off_and_say_so() {
    let mut t = Timed::new(MON, Zone::fixed(0)).await;
    let s = t.make(ScheduleParams { text: "fail".into(), ..echo("Failing", daily("09:00", &[])) }).await;
    for n in 1..=3u32 {
        let e = t.run_now(&s.id).await;
        assert_eq!(e.last.as_ref().unwrap().state, ScheduleRunState::Failed);
        assert!(e.last.as_ref().unwrap().detail.is_some(), "a failure says why");
        assert_eq!(e.failures, n);
        if n < 3 {
            assert_eq!((e.on, e.look), (true, Some(ScheduleLook::Failed)));
        } else {
            assert_eq!(
                (e.on, e.off_why, e.next_at, e.look),
                (false, Some(ScheduleOffWhy::Failures), None, Some(ScheduleLook::Paused))
            );
        }
    }
    // Turned on again: the count starts again and the look goes.
    let on =
        t.c.call::<ScheduleUpdate>(ScheduleUpdateParams { id: s.id.clone(), on: Some(true), ..Default::default() })
            .await
            .unwrap()
            .schedule;
    assert_eq!((on.on, on.failures, on.look, on.next_at), (true, 0, None, Some(MON + 9 * HOUR)));

    // A done run sets the count back to 0.
    let d = t.make(ScheduleParams { text: "fail".into(), ..echo("Mended", daily("09:00", &[])) }).await;
    assert_eq!(t.run_now(&d.id).await.failures, 1);
    t.c.call::<ScheduleUpdate>(ScheduleUpdateParams {
        id: d.id.clone(),
        text: Some("all good".into()),
        ..Default::default()
    })
    .await
    .unwrap();
    let e = t.run_now(&d.id).await;
    assert_eq!((e.failures, e.look), (0, None));

    // An agent that cannot start is a failure too, and says why.
    let gone = t.make(ScheduleParams { project_id: None, ..echo("No project", daily("09:00", &[])) }).await;
    let dir = h_dir(&t);
    let p =
        t.c.call::<ProjectAdd>(ProjectAddParams { path: dir.to_string_lossy().into(), name: None })
            .await
            .unwrap()
            .project;
    t.c.call::<ScheduleUpdate>(ScheduleUpdateParams {
        id: gone.id.clone(),
        project_id: Some(p.id.clone()),
        ..Default::default()
    })
    .await
    .unwrap();
    t.c.call::<ProjectRemove>(IdParams { id: p.id }).await.unwrap();
    let r = t.c.call::<ScheduleRunNow>(IdParams { id: gone.id.clone() }).await.unwrap().run;
    assert_eq!((r.state, r.why), (ScheduleRunState::Failed, Some(ScheduleRunWhy::CantStart)));
    assert!(r.detail.unwrap().contains("project"));
}

fn h_dir(t: &Timed) -> std::path::PathBuf {
    let d = t.h.tmp.path().join("proj");
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_days_cap_moves_the_next_run_to_tomorrow() {
    let mut t = Timed::new(MON + 9 * HOUR + 30 * MIN, Zone::fixed(0)).await;
    let s = t
        .make(ScheduleParams { day_most: Some(2), ..echo("Hourly", ScheduleWhen::Hours { every: 1, from: MON }) })
        .await;
    for h in [10, 11] {
        t.set(MON + h * HOUR);
        let e = t
            .until(&s.id, |s| {
                s.last.as_ref().is_some_and(|r| r.due_at == MON + h * HOUR && r.state == ScheduleRunState::Done)
            })
            .await;
        assert_eq!(e.next_at, Some(MON + (h + 1) * HOUR));
    }
    t.set(MON + 12 * HOUR);
    let e = t.until(&s.id, |s| s.last.as_ref().is_some_and(|r| r.state == ScheduleRunState::Skipped)).await;
    assert_eq!(e.last.as_ref().unwrap().why, Some(ScheduleRunWhy::DayCap));
    // Tomorrow's first: midnight.
    assert_eq!(e.next_at, Some(MON + DAY));
    // Run now is not held by the cap.
    let r = t.run_now(&s.id).await.last.unwrap();
    assert_eq!((r.state, r.why), (ScheduleRunState::Done, Some(ScheduleRunWhy::Now)));
    t.set(MON + DAY);
    let e = t
        .until(&s.id, |s| s.last.as_ref().is_some_and(|r| r.due_at == MON + DAY && r.state == ScheduleRunState::Done))
        .await;
    assert_eq!(e.next_at, Some(MON + DAY + HOUR));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_kept_thread_takes_every_run() {
    let mut t = Timed::new(MON, Zone::fixed(0)).await;
    let s = t.make(ScheduleParams { thread: Some(ScheduleThread::Keep), ..echo("Kept", daily("09:00", &[])) }).await;
    let a = t.run_now(&s.id).await;
    let tid = a.kept_thread_id.clone().unwrap();
    assert_eq!(a.last.unwrap().thread_id.as_deref(), Some(tid.as_str()));
    t.set(MON + 9 * HOUR);
    let b = t
        .until(&s.id, |s| {
            s.last.as_ref().is_some_and(|r| r.due_at == MON + 9 * HOUR && r.state == ScheduleRunState::Done)
        })
        .await;
    assert_eq!(b.last.unwrap().thread_id.as_deref(), Some(tid.as_str()));
    let d = t.c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
    let said = d.entries.iter().filter(|e| matches!(e, Entry::User(_))).count();
    assert_eq!(said, 2, "both runs in one thread");
    // Deleted: the next run makes a new one and keeps it.
    t.c.call::<ThreadDelete>(IdParams { id: tid.clone() }).await.unwrap();
    let c = t.run_now(&s.id).await;
    assert_ne!(c.kept_thread_id.as_deref(), Some(tid.as_str()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_restart_keeps_the_next_run_and_runs_a_time_it_missed_while_off() {
    let now = Arc::new(AtomicI64::new(MON + 8 * HOUR));
    let tmp = TempDir::new("sched-restart");
    let home = tmp.path().join("home");
    let start = |now: Arc<AtomicI64>| {
        let mut c = config(&home, None);
        c.clock = Clock::new(move || now.load(Ordering::SeqCst));
        c.zone = Zone::fixed(0);
        async move { lumen_engine::start(c, Some(0)).await.expect("engine starts") }
    };
    // A client once the fake agent is found.
    let connect = |home: std::path::PathBuf| async move {
        let opts = Options { home: Some(home), client_name: "test".into(), ..Options::default() };
        let (c, snap, rx) = Client::connect(opts).await.unwrap();
        let mut ev = Events(rx);
        if !snap.agents.iter().any(|a| a.id == "fake" && a.installed) {
            ev.until(|e| matches!(e, Event::Agents(a) if a.agents.iter().any(|a| a.id == "fake" && a.installed))).await;
        }
        (c, ev)
    };
    // Until the schedule's last run is done, by its list (the run may be over before a client connects).
    async fn done(c: &Client, id: &str) -> Schedule {
        let t0 = std::time::Instant::now();
        loop {
            let l = c.call::<ScheduleList>(Empty {}).await.unwrap();
            let s = l.schedules.into_iter().find(|s| s.id == id).unwrap();
            if s.last.as_ref().is_some_and(|r| r.state == ScheduleRunState::Done) {
                return s;
            }
            assert!(t0.elapsed() < Duration::from_secs(20), "never ran: {s:?}");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
    let r1: Running = start(now.clone()).await;
    let (c, _) = connect(home.clone()).await;
    let s = c.call::<ScheduleCreate>(echo("Nine", daily("09:00", &[]))).await.unwrap().schedule;
    assert_eq!(s.next_at, Some(MON + 9 * HOUR));
    drop(c);
    r1.shutdown().await;

    // Started again later the same morning: the next run is still there.
    now.store(MON + 8 * HOUR + 30 * MIN, Ordering::SeqCst);
    let r2 = start(now.clone()).await;
    let (c, _) = connect(home.clone()).await;
    assert_eq!(c.call::<ScheduleList>(Empty {}).await.unwrap().schedules[0].next_at, Some(MON + 9 * HOUR));
    drop(c);
    r2.shutdown().await;

    // Off over nine; started again at 09:20: inside the hour, it runs once.
    now.store(MON + 9 * HOUR + 20 * MIN, Ordering::SeqCst);
    let r3 = start(now.clone()).await;
    let (c, _) = connect(home.clone()).await;
    let x = done(&c, &s.id).await;
    assert_eq!(x.last.as_ref().unwrap().due_at, MON + 9 * HOUR);
    assert_eq!(x.next_at, Some(MON + DAY + 9 * HOUR));
    assert_eq!(
        c.call::<ScheduleRuns>(ScheduleRunsParams { id: s.id.clone(), limit: None }).await.unwrap().runs.len(),
        1
    );
    drop(c);
    r3.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pause_all_holds_every_schedule_and_resuming_runs_nothing_missed() {
    let mut t = Timed::new(MON + 8 * HOUR, Zone::fixed(0)).await;
    let s = t.make(echo("Nine", daily("09:00", &[]))).await;
    t.c.call::<SchedulePause>(SchedulePauseParams { id: None, paused: true }).await.unwrap();
    t.ev.until(|e| matches!(e, Event::SchedulesPaused(p) if p.paused)).await;
    assert!(t.c.call::<ScheduleList>(Empty {}).await.unwrap().paused);
    assert_eq!(t.get(&s.id).await.next_at, None);
    t.set(MON + 9 * HOUR + 5 * MIN);
    t.settle().await;
    assert!(t.runs(&s.id).await.is_empty());
    t.c.call::<SchedulePause>(SchedulePauseParams { id: None, paused: false }).await.unwrap();
    let s2 = t.until(&s.id, |s| s.next_at.is_some()).await;
    assert_eq!(s2.next_at, Some(MON + DAY + 9 * HOUR), "nothing missed meanwhile runs");
    // One schedule off, then on.
    t.c.call::<SchedulePause>(SchedulePauseParams { id: Some(s.id.clone()), paused: true }).await.unwrap();
    let off = t.get(&s.id).await;
    assert_eq!((off.on, off.off_why, off.next_at), (false, Some(ScheduleOffWhy::Person), None));
    t.c.call::<SchedulePause>(SchedulePauseParams { id: Some(s.id.clone()), paused: false }).await.unwrap();
    assert!(t.get(&s.id).await.on);
    // Removed: gone from the list, with an event.
    t.c.call::<ScheduleRemove>(IdParams { id: s.id.clone() }).await.unwrap();
    t.ev.until(|e| matches!(e, Event::ScheduleGone(g) if g.id == s.id)).await;
    assert!(t.c.call::<ScheduleList>(Empty {}).await.unwrap().schedules.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_cannot_be_kept_is_refused_in_words() {
    let t = Timed::new(MON + 8 * HOUR, Zone::fixed(0)).await;
    let bad = async |p: ScheduleParams| match t.c.call::<ScheduleCreate>(p).await {
        Err(Error::Api { message, .. }) => message,
        other => panic!("kept: {other:?}"),
    };
    assert!(bad(echo("", daily("09:00", &[]))).await.contains("name"));
    assert!(bad(echo(&"x".repeat(81), daily("09:00", &[]))).await.contains("80"));
    assert!(bad(ScheduleParams { text: " ".into(), ..echo("a", daily("09:00", &[])) }).await.contains("prompt"));
    assert!(bad(echo("a", daily("9", &[]))).await.contains("09:00"));
    assert!(bad(echo("a", daily("24:00", &[]))).await.contains("09:00"));
    assert!(bad(echo("a", daily("09:00", &[7]))).await.contains("0 (Sunday) to 6"));
    assert!(bad(echo("a", ScheduleWhen::Once { at: MON })).await.contains("passed"));
    assert!(bad(echo("a", ScheduleWhen::Hours { every: 0, from: MON })).await.contains("1 to 168"));
    assert!(bad(echo("a", ScheduleWhen::Cron { line: "0 9 * *".into() })).await.contains("five fields"));
    assert!(bad(echo("a", ScheduleWhen::Cron { line: "0 9 31 2 *".into() })).await.contains("never runs"));
    assert!(bad(ScheduleParams { day_most: Some(97), ..echo("a", daily("09:00", &[])) }).await.contains("1 to 96"));
    assert!(bad(ScheduleParams { catch_up: Some(1441), ..echo("a", daily("09:00", &[])) }).await.contains("1440"));
    assert!(bad(ScheduleParams { by: Some(ScheduleBy::Bot), ..echo("a", daily("09:00", &[])) }).await.contains("bot"));
    assert!(bad(ScheduleParams { access: Access::Unknown, ..echo("a", daily("09:00", &[])) }).await.contains("access"));
    assert!(
        bad(ScheduleParams { agent_id: "nobody".into(), ..echo("a", daily("09:00", &[])) }).await.contains("nobody")
    );
    let wt =
        t.c.call::<ScheduleCreate>(ScheduleParams { worktree: Some(true), ..echo("a", daily("09:00", &[])) }).await;
    assert!(matches!(wt, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{wt:?}");

    // At most 100.
    for i in 0..SCHEDULES_MOST {
        t.make(echo(&format!("n{i}"), ScheduleWhen::Hours { every: 1 + (i as u32 % 24), from: MON })).await;
    }
    assert!(bad(echo("one more", daily("09:00", &[]))).await.contains("100"));
}
