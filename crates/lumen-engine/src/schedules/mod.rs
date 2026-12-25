//! Schedules (`docs/SCHEDULES.md`): an agent started at set times, each run an ordinary thread.
//!
//! The schedules live in the engine's state, under its one lock; they are kept in two tables of their own. Nothing
//! here keeps a timer: the engine's one timer (`Engine::snooze_timer`) asks [`Engine::schedules_due`] when the next
//! run is and wakes then. A run's end is told by the run itself ([`Engine::schedule_run_ended`]).

pub use lumen_schedule as when;

use std::sync::Arc;

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use when::Zone;
use when::{MINUTE, check, next_after, tidy};

use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    util::{cap_chars, new_id},
};

/// A run no more than this late always runs, whatever its window: the timer reads the wall clock again at most this
/// often after a sleep (it wakes every [`RECHECK`] while a schedule is on).
const GRACE: i64 = 10 * MINUTE;
/// While a schedule is on, the timer reads the wall clock at least this often: a computer's sleep stops the clock a
/// timer counts by.
const RECHECK: i64 = 5 * MINUTE;
/// Runs a list of a schedule's last runs gives at most, and by default.
const RUNS_LIMIT: u32 = 100;
const RUNS_DEFAULT: u32 = 20;

/// A schedule as the engine keeps it: what the protocol shows, and its count of runs on the current local day.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub schedule: Schedule,
    /// The local day `day_count` counts.
    #[serde(default)]
    pub day: i64,
    #[serde(default)]
    pub day_count: u32,
    /// The engine's own number of the run started for the working record (not kept: a restart ends every run).
    #[serde(skip)]
    pub run_seq: Option<u64>,
    /// The run that works now. A skipped or missed run recorded meanwhile is the newest (`last`), not this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<ScheduleRun>,
    /// CHANNELS.md: what a webhook's call adds to the next run's prompt (its body, as data).
    #[serde(skip)]
    pub extra: Option<String>,
}

/// CHANNELS.md: a schedule its webhook starts, never a time.
pub(crate) fn by_hook(w: &ScheduleWhen) -> bool {
    matches!(w, ScheduleWhen::Hook | ScheduleWhen::Ci)
}

impl Kept {
    /// Changes the working run, and `last` where it is the same run.
    fn work_mut(&mut self, f: impl Fn(&mut ScheduleRun)) -> Option<ScheduleRun> {
        let w = self.work.as_mut()?;
        f(w);
        let w = w.clone();
        if let Some(l) = self.schedule.last.as_mut().filter(|l| l.id == w.id) {
            *l = w.clone();
        }
        Some(w)
    }
}

/// Every schedule, oldest first, and Pause all.
#[derive(Debug, Default)]
pub struct Schedules {
    pub list: Vec<Kept>,
    pub paused: bool,
    /// The agents have been looked for: before then nothing could start.
    pub ready: bool,
}

impl Schedules {
    fn find(&self, id: &str) -> ApiResult<usize> {
        self.list.iter().position(|k| k.schedule.id == id).ok_or_else(|| ApiError::not_found("no such schedule"))
    }
}

/// What a run started under the lock still needs, out of it.
enum Start {
    /// Started in the kept thread already.
    Done,
    /// A new thread to make.
    Thread { sid: Id, run: Id, params: Box<ThreadCreateParams> },
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS schedules(id TEXT PRIMARY KEY, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS schedule_runs(schedule_id TEXT NOT NULL, id TEXT NOT NULL, at INTEGER NOT NULL,
  json TEXT NOT NULL, PRIMARY KEY(schedule_id, id));
CREATE INDEX IF NOT EXISTS schedule_runs_at ON schedule_runs(schedule_id, at);
INSERT OR IGNORE INTO meta(key, value) VALUES('schedulesVersion', '1');
";

fn params<T: serde::de::DeserializeOwned>(v: Value) -> ApiResult<T> {
    serde_json::from_value(v).map_err(|e| ApiError::bad(e.to_string()))
}
fn ok<T: Serialize>(v: T) -> ApiResult<Value> {
    Ok(serde_json::to_value(v).expect("reply serializes"))
}

impl Engine {
    /// The schedules' methods; `None` for a method that is not one of them.
    pub(crate) async fn schedule_call(self: &Arc<Self>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        Some(match method {
            ScheduleList::NAME => {
                let st = self.lock();
                ok(ScheduleListReply {
                    schedules: st.schedules.list.iter().map(|k| k.schedule.clone()).collect(),
                    paused: st.schedules.paused,
                })
            }
            ScheduleCreate::NAME => match params(p) {
                Ok(p) => self.schedule_create(p).and_then(|(s, hook_url)| ok(ScheduleReply { schedule: s, hook_url })),
                Err(e) => Err(e),
            },
            ScheduleUpdate::NAME => match params(p) {
                Ok(p) => self.schedule_update(p).and_then(|(s, hook_url)| ok(ScheduleReply { schedule: s, hook_url })),
                Err(e) => Err(e),
            },
            SchedulePause::NAME => match params(p) {
                Ok(p) => self.schedule_pause(p).and_then(|_| ok(Empty {})),
                Err(e) => Err(e),
            },
            ScheduleRemove::NAME => match params::<IdParams>(p) {
                Ok(p) => self.schedule_remove(&p.id).and_then(|_| ok(Empty {})),
                Err(e) => Err(e),
            },
            ScheduleRunNow::NAME => match params::<IdParams>(p) {
                Ok(p) => self.schedule_run_now(&p.id).and_then(|run| ok(ScheduleRunReply { run })),
                Err(e) => Err(e),
            },
            ScheduleRuns::NAME => match params::<ScheduleRunsParams>(p) {
                Ok(p) => self.schedule_runs(p).await.and_then(|runs| ok(ScheduleRunsReply { runs })),
                Err(e) => Err(e),
            },
            ScheduleNext::NAME => match params::<ScheduleNextParams>(p) {
                Ok(p) => self.schedule_next(p).and_then(|next| ok(ScheduleNextReply { next })),
                Err(e) => Err(e),
            },
            _ => return None,
        })
    }

    /// Tells the one timer the clock moved (a test's clock).
    pub fn clock_moved(&self) {
        self.snooze.notify_one();
    }

    // ---------------------------------------------------------------------------------------------
    // The store

    /// Makes the schedules' tables when they are not there and loads them. A record left working by an engine that
    /// stopped is ended as stopped.
    pub(crate) async fn load_schedules(&self) {
        let loaded = self
            .store
            .read(|db| {
                db.execute_batch(SCHEMA)?;
                let paused = db
                    .query_row("SELECT value FROM meta WHERE key='schedulesPaused'", [], |r| r.get::<_, String>(0))
                    .ok()
                    .as_deref()
                    == Some("1");
                let mut out = Vec::new();
                for json in db.prepare("SELECT json FROM schedules")?.query_map([], |r| r.get::<_, String>(0))? {
                    match serde_json::from_str::<Kept>(&json?) {
                        Ok(k) => out.push(k),
                        Err(e) => eprintln!("lumen-engine: a schedule could not be read: {e}"),
                    }
                }
                Ok((out, paused))
            })
            .await;
        let (mut list, paused) = match loaded {
            Ok(x) => x,
            Err(e) => {
                eprintln!("lumen-engine: schedules: {e}");
                return;
            }
        };
        list.sort_by(|a, b| a.schedule.created_at.cmp(&b.schedule.created_at).then(a.schedule.id.cmp(&b.schedule.id)));
        let now = self.clock.now();
        for k in &mut list {
            k.schedule.waiting = false;
            if let Some(r) = k.work_mut(|r| {
                r.state = ScheduleRunState::Stopped;
                r.why = Some(ScheduleRunWhy::Restarted);
                r.ended_at = Some(now);
            }) {
                put_run(&self.store, &r);
            }
            k.work = None;
            put_kept(&self.store, k);
        }
        let mut st = self.lock();
        let ready = st.schedules.ready;
        st.schedules = Schedules { list, paused, ready };
    }

    // ---------------------------------------------------------------------------------------------
    // Methods

    fn schedule_create(self: &Arc<Self>, p: ScheduleParams) -> ApiResult<(Schedule, Option<String>)> {
        let now = self.clock.now();
        let mut st = self.lock();
        if st.schedules.list.len() >= SCHEDULES_MOST {
            return Err(ApiError::bad(format!("at most {SCHEDULES_MOST} schedules")));
        }
        if matches!(p.by, Some(ScheduleBy::Bot | ScheduleBy::Agent)) {
            return Err(ApiError::bad("a bot's schedules are made by the bot"));
        }
        let mut s = Schedule {
            id: new_id("sc"),
            name: String::new(),
            project_id: None,
            agent_id: String::new(),
            model: None,
            effort: None,
            access: Access::AcceptEdits,
            worktree: false,
            text: String::new(),
            when: ScheduleWhen::Unknown,
            thread: ScheduleThread::New,
            kept_thread_id: None,
            overlap: ScheduleOverlap::Skip,
            catch_up: SCHEDULE_CATCH_UP_DEFAULT,
            day_most: SCHEDULE_DAY_DEFAULT,
            on: true,
            off_why: None,
            by: ScheduleBy::Person,
            created_at: now,
            updated_at: now,
            next_at: None,
            waiting: false,
            failures: 0,
            last: None,
            look: None,
            bot_id: None,
            by_id: None,
            by_name: None,
            hook_id: None,
        };
        let u = ScheduleUpdateParams {
            id: s.id.clone(),
            name: Some(p.name),
            project_id: Some(p.project_id.unwrap_or_default()),
            agent_id: Some(p.agent_id),
            model: p.model,
            effort: p.effort,
            access: Some(p.access),
            worktree: p.worktree,
            text: Some(p.text),
            when: Some(p.when),
            thread: p.thread,
            overlap: p.overlap,
            catch_up: p.catch_up,
            day_most: p.day_most,
            on: p.on,
            seen: None,
            bot_id: p.bot_id,
        };
        self.apply(&st, &mut s, u, now)?;
        if s.on {
            s.next_at = if st.schedules.paused { None } else { next_after(&s.when, now, &self.zone) };
        }
        let hooked = by_hook(&s.when);
        let k = Kept { schedule: s.clone(), day: self.zone.day(now), day_count: 0, run_seq: None, work: None, extra: None };
        put_kept(&self.store, &k);
        st.schedules.list.push(k);
        if !hooked {
            st.emit(Event::Schedule(ScheduleEvent { schedule: s.clone() }));
        }
        drop(st);
        self.snooze.notify_one();
        // CHANNELS.md: a schedule its webhook starts gets its address now, shown once.
        if hooked && let Some((s, url)) = self.schedule_hook_made(&s.id) {
            return Ok((s, Some(url)));
        }
        Ok((s, None))
    }

    /// Gives a schedule its webhook, and says so: the schedule, and the address once.
    fn schedule_hook_made(self: &Arc<Self>, sid: &str) -> Option<(Schedule, String)> {
        let (name, ci) = {
            let st = self.lock();
            let k = st.schedules.list.iter().find(|k| k.schedule.id == sid)?;
            (k.schedule.name.clone(), k.schedule.when == ScheduleWhen::Ci)
        };
        self.hooks_schedule_gone(sid);
        let (hid, url) = self.hook_for_schedule(sid, &name, ci);
        let mut st = self.lock();
        let i = st.schedules.list.iter().position(|k| k.schedule.id == sid)?;
        st.schedules.list[i].schedule.hook_id = Some(hid);
        self.schedule_changed(&mut st, i);
        Some((st.schedules.list[i].schedule.clone(), url))
    }

    /// CHANNELS.md: who made a schedule, when a bot's or a thread's agent made it with `create_schedule`.
    pub(crate) fn schedule_made_by(&self, sid: &str, by: ScheduleBy, by_id: &str, by_name: &str) {
        let mut st = self.lock();
        let Some(i) = st.schedules.list.iter().position(|k| k.schedule.id == sid) else { return };
        let s = &mut st.schedules.list[i].schedule;
        s.by = by;
        s.by_id = Some(by_id.to_string());
        s.by_name = Some(cap_chars(by_name, 80));
        self.schedule_changed(&mut st, i);
    }

    /// A bot was removed: its schedules go with it.
    pub(crate) fn schedules_bot_gone(&self, bot_id: &str) {
        let ids: Vec<Id> = self
            .lock()
            .schedules
            .list
            .iter()
            .filter(|k| k.schedule.bot_id.as_deref() == Some(bot_id))
            .map(|k| k.schedule.id.clone())
            .collect();
        for id in ids {
            let _ = self.schedule_remove(&id);
        }
    }

    /// A webhook's call starts its schedule's run (`hook`, `ci`), with the body after the prompt, as data. Refused
    /// while it is off, under Pause all, while its last run works (skip) or after its day's runs.
    pub(crate) fn schedule_hooked(self: &Arc<Self>, sid: &str, said: String) -> Result<(), String> {
        if self.closing.load(std::sync::atomic::Ordering::SeqCst) {
            return Err("the engine is stopping".into());
        }
        let now = self.clock.now();
        let start = {
            let mut st = self.lock();
            let i = st.schedules.find(sid).map_err(|e| e.message)?;
            let s = &st.schedules.list[i].schedule;
            if !s.on {
                return Err("the schedule is off".into());
            }
            if st.schedules.paused {
                return Err("every schedule is paused".into());
            }
            let today = self.zone.day(now);
            let k = &st.schedules.list[i];
            if k.day == today && k.day_count >= k.schedule.day_most {
                self.record(&mut st, i, now, now, ScheduleRunState::Skipped, Some(ScheduleRunWhy::DayCap), None);
                self.schedule_changed(&mut st, i);
                return Err("it ran as often as it may today".into());
            }
            if self.still_working(&st, i) {
                let s = &mut st.schedules.list[i].schedule;
                if s.overlap == ScheduleOverlap::Queue && !s.waiting {
                    s.waiting = true;
                    st.schedules.list[i].extra = Some(said);
                    self.schedule_changed(&mut st, i);
                    return Ok(());
                }
                self.record(&mut st, i, now, now, ScheduleRunState::Skipped, Some(ScheduleRunWhy::Overlap), None);
                self.schedule_changed(&mut st, i);
                return Err("its last run is still working".into());
            }
            st.schedules.list[i].extra = Some(said);
            self.begin_run(&mut st, i, now, false)
        };
        self.finish_start(start);
        Ok(())
    }

    /// Checks and applies a change to `s`; `next_at` is worked out again by the caller where `when` or `on` changed.
    fn apply(&self, st: &State, s: &mut Schedule, u: ScheduleUpdateParams, now: Time) -> ApiResult<()> {
        if let Some(n) = u.name {
            let n = n.trim().to_string();
            if n.is_empty() {
                return Err(ApiError::bad("a schedule has a name"));
            }
            if n.chars().count() > SCHEDULE_NAME_CHARS {
                return Err(ApiError::bad(format!("a name is at most {SCHEDULE_NAME_CHARS} characters")));
            }
            s.name = n;
        }
        if let Some(t) = u.text {
            if t.trim().is_empty() {
                return Err(ApiError::bad("the prompt is empty"));
            }
            if t.chars().count() > SCHEDULE_TEXT_CHARS {
                return Err(ApiError::bad(format!("a prompt is at most {SCHEDULE_TEXT_CHARS} characters")));
            }
            s.text = t;
        }
        if let Some(a) = u.agent_id {
            if !st.agents.iter().any(|x| x.id == a) {
                return Err(ApiError::not_found(format!("no agent {a}")));
            }
            if a != s.agent_id {
                s.model = None;
                s.effort = None;
            }
            s.agent_id = a;
        }
        if let Some(m) = u.model {
            s.model = (!m.is_empty()).then_some(m);
        }
        if let Some(e) = u.effort {
            s.effort = (!e.is_empty()).then_some(e);
        }
        if let Some(a) = u.access {
            if a == Access::Unknown {
                return Err(ApiError::bad("unknown access level"));
            }
            s.access = a;
        }
        if let Some(pid) = u.project_id {
            if !pid.is_empty() && !st.projects.contains_key(&pid) {
                return Err(ApiError::not_found("no such project"));
            }
            if s.project_id.as_deref().unwrap_or("") != pid {
                s.kept_thread_id = None;
            }
            s.project_id = (!pid.is_empty()).then_some(pid);
        }
        if let Some(w) = u.worktree {
            s.worktree = w;
        }
        if s.worktree && !s.project_id.as_ref().and_then(|p| st.projects.get(p)).is_some_and(|p| p.is_git) {
            return Err(ApiError::conflict("a worktree needs a project that is a git repository"));
        }
        if let Some(w) = u.when {
            let w = tidy(w);
            check(&w, now, &self.zone).map_err(ApiError::bad)?;
            s.when = w;
        }
        if let Some(t) = u.thread {
            if t == ScheduleThread::Unknown {
                return Err(ApiError::bad("thread is new or keep"));
            }
            if t != s.thread {
                s.kept_thread_id = None;
            }
            s.thread = t;
        }
        if let Some(o) = u.overlap {
            if o == ScheduleOverlap::Unknown {
                return Err(ApiError::bad("overlap is skip or queue"));
            }
            s.overlap = o;
            if o == ScheduleOverlap::Skip {
                s.waiting = false;
            }
        }
        if let Some(c) = u.catch_up {
            if c > SCHEDULE_CATCH_UP_MOST {
                return Err(ApiError::bad(format!("a run is caught up at most {SCHEDULE_CATCH_UP_MOST} minutes late")));
            }
            s.catch_up = c;
        }
        if let Some(d) = u.day_most {
            if !(1..=SCHEDULE_DAY_MOST).contains(&d) {
                return Err(ApiError::bad(format!("1 to {SCHEDULE_DAY_MOST} runs a day")));
            }
            s.day_most = d;
        }
        if let Some(on) = u.on {
            if on && !s.on {
                s.failures = 0;
                s.look = None;
            }
            s.on = on;
            s.off_why = (!on).then_some(ScheduleOffWhy::Person);
            if !on {
                s.waiting = false;
            }
        }
        if u.seen == Some(true) {
            s.look = None;
        }
        // CHANNELS.md (BOTS-16): each run is a job of this bot; its agent is the bot's.
        if let Some(b) = u.bot_id {
            if b.is_empty() {
                s.bot_id = None;
            } else {
                let bot = st.bots.rec(&b).ok_or_else(|| ApiError::not_found("no such bot"))?;
                s.agent_id = bot.bot.agent_id.clone();
                s.thread = ScheduleThread::New;
                s.worktree = false;
                s.bot_id = Some(b);
            }
        }
        s.updated_at = now;
        Ok(())
    }

    fn schedule_update(self: &Arc<Self>, u: ScheduleUpdateParams) -> ApiResult<(Schedule, Option<String>)> {
        let now = self.clock.now();
        let mut st = self.lock();
        let i = st.schedules.find(&u.id)?;
        let mut s = st.schedules.list[i].schedule.clone();
        let was_hooked = by_hook(&s.when);
        let was_ci = s.when == ScheduleWhen::Ci;
        let again = u.when.is_some() || u.on.is_some();
        let only_seen = u == ScheduleUpdateParams { id: u.id.clone(), seen: u.seen, ..Default::default() };
        self.apply(&st, &mut s, u, now)?;
        if only_seen {
            s.updated_at = st.schedules.list[i].schedule.updated_at;
        }
        if again {
            s.next_at = None;
            if s.on {
                s.next_at = if st.schedules.paused { None } else { next_after(&s.when, now, &self.zone) };
                if s.next_at.is_none() && !st.schedules.paused && !by_hook(&s.when) {
                    return Err(ApiError::bad("that time has passed"));
                }
            }
        }
        let hooked = by_hook(&s.when);
        let rehook = hooked && (!was_hooked || was_ci != (s.when == ScheduleWhen::Ci));
        if was_hooked && !hooked {
            s.hook_id = None;
        }
        st.schedules.list[i].schedule = s.clone();
        self.schedule_changed(&mut st, i);
        drop(st);
        self.snooze.notify_one();
        if was_hooked && !hooked {
            self.hooks_schedule_gone(&s.id);
        }
        if rehook && let Some((s, url)) = self.schedule_hook_made(&s.id) {
            return Ok((s, Some(url)));
        }
        Ok((s, None))
    }

    fn schedule_pause(self: &Arc<Self>, p: SchedulePauseParams) -> ApiResult<()> {
        let now = self.clock.now();
        let mut st = self.lock();
        match p.id {
            Some(id) => {
                let i = st.schedules.find(&id)?;
                let s = &st.schedules.list[i].schedule;
                if s.on == !p.paused {
                    return Ok(());
                }
                let mut s = s.clone();
                self.apply(&st, &mut s, ScheduleUpdateParams { id, on: Some(!p.paused), ..Default::default() }, now)?;
                s.next_at = None;
                if s.on && !st.schedules.paused {
                    s.next_at = next_after(&s.when, now, &self.zone);
                    if s.next_at.is_none() && !by_hook(&s.when) {
                        return Err(ApiError::bad("that time has passed"));
                    }
                }
                st.schedules.list[i].schedule = s;
                self.schedule_changed(&mut st, i);
            }
            None => {
                if st.schedules.paused == p.paused {
                    return Ok(());
                }
                st.schedules.paused = p.paused;
                self.store.put_meta("schedulesPaused", if p.paused { "1" } else { "0" }.into());
                for i in 0..st.schedules.list.len() {
                    let s = &mut st.schedules.list[i].schedule;
                    if !s.on {
                        continue;
                    }
                    // Paused: no next time; resumed: worked out from now, so nothing missed meanwhile runs.
                    s.next_at = if p.paused { None } else { next_after(&s.when, now, &self.zone) };
                    if s.next_at.is_none() && !p.paused && !by_hook(&s.when) {
                        s.on = false;
                        s.off_why = Some(ScheduleOffWhy::Done);
                    }
                    s.waiting = s.waiting && !p.paused;
                    self.schedule_changed(&mut st, i);
                }
                st.emit(Event::SchedulesPaused(SchedulesPausedEvent { paused: p.paused }));
            }
        }
        drop(st);
        self.snooze.notify_one();
        Ok(())
    }

    fn schedule_remove(&self, id: &str) -> ApiResult<()> {
        let mut st = self.lock();
        let i = st.schedules.find(id)?;
        st.schedules.list.remove(i);
        let id = id.to_string();
        let gone = id.clone();
        self.store.write(move |db| {
            db.prepare_cached("DELETE FROM schedules WHERE id=?1")?.execute([&id])?;
            db.prepare_cached("DELETE FROM schedule_runs WHERE schedule_id=?1")?.execute([&id])?;
            Ok(())
        });
        st.emit(Event::ScheduleGone(GoneEvent { id: gone.clone() }));
        drop(st);
        // CHANNELS.md: its webhook goes with it.
        self.hooks_schedule_gone(&gone);
        Ok(())
    }

    fn schedule_run_now(self: &Arc<Self>, id: &str) -> ApiResult<ScheduleRun> {
        if self.closing.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(ApiError::conflict("the engine is stopping"));
        }
        let now = self.clock.now();
        let mut st = self.lock();
        let i = st.schedules.find(id)?;
        if self.still_working(&st, i) {
            return Err(ApiError::conflict("its last run is still working"));
        }
        let start = self.begin_run(&mut st, i, now, true);
        let k = &st.schedules.list[i];
        let run = k.work.clone().or_else(|| k.schedule.last.clone()).expect("a run was recorded");
        drop(st);
        self.finish_start(start);
        Ok(run)
    }

    async fn schedule_runs(&self, p: ScheduleRunsParams) -> ApiResult<Vec<ScheduleRun>> {
        let limit = p.limit.unwrap_or(RUNS_DEFAULT);
        if limit == 0 || limit > RUNS_LIMIT {
            return Err(ApiError::bad(format!("limit is 1 to {RUNS_LIMIT}")));
        }
        {
            self.lock().schedules.find(&p.id)?;
        }
        let id = p.id.clone();
        self.store
            .read(move |db| {
                let mut q = db.prepare_cached(
                    "SELECT json FROM schedule_runs WHERE schedule_id=?1 ORDER BY at DESC, rowid DESC LIMIT ?2",
                )?;
                let rows = q.query_map(rusqlite::params![id, limit], |r| r.get::<_, String>(0))?;
                let mut out = Vec::new();
                for j in rows {
                    if let Ok(r) = serde_json::from_str::<ScheduleRun>(&j?) {
                        out.push(r);
                    }
                }
                Ok(out)
            })
            .await
            .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))
    }

    fn schedule_next(&self, p: ScheduleNextParams) -> ApiResult<Vec<Time>> {
        let count = p.count.unwrap_or(3);
        if !(1..=10).contains(&count) {
            return Err(ApiError::bad("count is 1 to 10"));
        }
        let now = self.clock.now();
        let w = tidy(p.when);
        check(&w, now, &self.zone).map_err(ApiError::bad)?;
        let mut out = Vec::new();
        let mut after = now;
        while out.len() < count as usize {
            match next_after(&w, after, &self.zone) {
                Some(t) => {
                    out.push(t);
                    after = t;
                }
                None => break,
            }
        }
        Ok(out)
    }

    // ---------------------------------------------------------------------------------------------
    // The timer

    /// Starts every schedule whose time has come, once (a run missed by more than its window is recorded as missed),
    /// and works out each one's next time from now. Returns when the timer should look again: the earliest next run,
    /// at most [`RECHECK`] ahead while any schedule is on. Called by the engine's one timer.
    pub(crate) fn schedules_due(self: &Arc<Self>) -> Option<Time> {
        if self.closing.load(std::sync::atomic::Ordering::SeqCst) {
            return None;
        }
        let now = self.clock.now();
        let mut starts = Vec::new();
        let next = {
            let mut st = self.lock();
            // Before the agents are found nothing could start; finding them tells the timer.
            if st.schedules.paused || !st.schedules.ready {
                return None;
            }
            for i in 0..st.schedules.list.len() {
                let s = &st.schedules.list[i].schedule;
                let Some(due) = s.next_at.filter(|t| s.on && *t <= now) else { continue };
                if let Some(x) = self.fire(&mut st, i, due, now) {
                    starts.push(x);
                }
            }
            st.schedules.list.iter().filter_map(|k| k.schedule.next_at.filter(|_| k.schedule.on)).min()
        };
        for s in starts {
            self.finish_start(Some(s));
        }
        next.map(|t| t.min(now + RECHECK))
    }

    /// One schedule's time has come (`due`): run it, or say why not; then its next time.
    fn fire(self: &Arc<Self>, st: &mut State, i: usize, due: Time, now: Time) -> Option<Start> {
        let window = (i64::from(st.schedules.list[i].schedule.catch_up) * MINUTE).max(GRACE);
        let today = self.zone.day(now);
        let k = &mut st.schedules.list[i];
        if k.day != today {
            k.day = today;
            k.day_count = 0;
        }
        let mut after = now;
        let mut start = None;
        if now - due > window {
            self.record(st, i, due, now, ScheduleRunState::Missed, None, None);
            st.schedules.list[i].schedule.look = Some(ScheduleLook::Missed);
        } else if st.schedules.list[i].day_count >= st.schedules.list[i].schedule.day_most {
            self.record(st, i, due, now, ScheduleRunState::Skipped, Some(ScheduleRunWhy::DayCap), None);
            // The next run is tomorrow's first.
            after = self.zone.day_start(today + 1) - 1;
        } else if self.still_working(st, i) {
            let s = &mut st.schedules.list[i].schedule;
            if s.overlap == ScheduleOverlap::Queue && !s.waiting {
                s.waiting = true;
            } else {
                self.record(st, i, due, now, ScheduleRunState::Skipped, Some(ScheduleRunWhy::Overlap), None);
            }
        } else {
            start = self.begin_run(st, i, due, false);
        }
        let s = &mut st.schedules.list[i].schedule;
        s.next_at = next_after(&s.when, after.max(now), &self.zone);
        if s.next_at.is_none() {
            s.on = false;
            s.off_why = s.off_why.or(Some(ScheduleOffWhy::Done));
        }
        self.schedule_changed(st, i);
        start
    }

    /// Whether the schedule's last run (or, keeping a thread, that thread) still works.
    fn still_working(&self, st: &State, i: usize) -> bool {
        let s = &st.schedules.list[i].schedule;
        if st.schedules.list[i].work.is_some() {
            return true;
        }
        s.thread == ScheduleThread::Keep
            && s.kept_thread_id.as_ref().and_then(|t| st.threads.get(t)).is_some_and(|t| t.run.is_some() || t.busy)
    }

    /// Records a run as working and starts it: in the kept thread at once, or by a new thread made outside the lock.
    /// A run that cannot start is recorded as failed (cantStart).
    fn begin_run(self: &Arc<Self>, st: &mut State, i: usize, due: Time, now_asked: bool) -> Option<Start> {
        let now = self.clock.now();
        let mut s = st.schedules.list[i].schedule.clone();
        if let Some(extra) = st.schedules.list[i].extra.take() {
            s.text = format!("{}\n\n{extra}", s.text);
        }
        let why = now_asked.then_some(ScheduleRunWhy::Now);
        if let Some(bid) = s.bot_id.clone() {
            return self.begin_bot_run(st, i, &s, &bid, due, why);
        }
        let cant = match self.check_agent(st, &s.agent_id) {
            Err(e) => Some(e.message),
            Ok(()) if s.project_id.as_ref().is_some_and(|p| !st.projects.contains_key(p)) => {
                Some("its project is no longer in Lumen".to_string())
            }
            Ok(()) => None,
        };
        let today = self.zone.day(now);
        let k = &mut st.schedules.list[i];
        if k.day != today {
            k.day = today;
            k.day_count = 0;
        }
        k.day_count += 1;
        k.schedule.waiting = false;
        if let Some(why_not) = cant {
            self.record(st, i, due, now, ScheduleRunState::Failed, Some(ScheduleRunWhy::CantStart), Some(why_not));
            self.count_failure(st, i);
            self.schedule_changed(st, i);
            return None;
        }
        let run = self.record(st, i, due, now, ScheduleRunState::Working, why, None);
        let kept = s.kept_thread_id.clone().filter(|t| s.thread == ScheduleThread::Keep && st.threads.contains_key(t));
        if let Some(tid) = kept {
            self.start_run_with(st, &tid, s.text.clone(), false, vec![]);
            let seq = st.threads.get(&tid).and_then(|t| t.run.as_ref()).map(|r| r.id);
            let k = &mut st.schedules.list[i];
            k.run_seq = seq;
            if let Some(r) = k.work_mut(|r| r.thread_id = Some(tid.clone())) {
                put_run(&self.store, &r);
            }
            self.schedule_changed(st, i);
            return Some(Start::Done);
        }
        st.schedules.list[i].run_seq = None;
        self.schedule_changed(st, i);
        Some(Start::Thread {
            sid: s.id.clone(),
            run,
            params: Box::new(ThreadCreateParams {
                project_id: s.project_id.clone(),
                agent_id: s.agent_id.clone(),
                model: s.model.clone(),
                effort: s.effort.clone(),
                access: s.access,
                text: s.text.clone(),
                worktree: s.worktree.then_some(true),
                base: None,
                attachments: None,
                mentions: None,
            }),
        })
    }

    /// CHANNELS.md (BOTS-16): a run that is a bot's job, in its conversation, under its guard and level (and never
    /// above the schedule's). Refused by the bot's guard, it is a failed run that says why.
    fn begin_bot_run(
        self: &Arc<Self>,
        st: &mut State,
        i: usize,
        s: &Schedule,
        bid: &str,
        due: Time,
        why: Option<ScheduleRunWhy>,
    ) -> Option<Start> {
        let now = self.clock.now();
        let today = self.zone.day(now);
        let k = &mut st.schedules.list[i];
        if k.day != today {
            k.day = today;
            k.day_count = 0;
        }
        k.day_count += 1;
        k.schedule.waiting = false;
        let tid = st.bots.rec(bid).map(|r| r.bot.thread_id.clone());
        let started = match &tid {
            None => Err("its bot is no longer in Lumen".to_string()),
            Some(_) => self.schedule_bot_job(st, bid, &s.name, &s.text, s.access).map_err(|why| match why {
                BotRefusal::Off => "its bot is off".to_string(),
                BotRefusal::Paused => "bots are paused".to_string(),
                BotRefusal::Busy => "its bot was busy".to_string(),
                BotRefusal::Hour | BotRefusal::Day => "its bot had run as often as its guard allows".to_string(),
                _ => "its bot's agent can't run".to_string(),
            }),
        };
        match started {
            Err(why_not) => {
                self.record(st, i, due, now, ScheduleRunState::Failed, Some(ScheduleRunWhy::CantStart), Some(why_not));
                self.count_failure(st, i);
                self.schedule_changed(st, i);
            }
            Ok(()) => {
                let tid = tid.expect("a bot");
                self.record(st, i, due, now, ScheduleRunState::Working, why, None);
                let seq = st.threads.get(&tid).and_then(|t| t.run.as_ref()).map(|r| r.id);
                let k = &mut st.schedules.list[i];
                k.run_seq = seq;
                if let Some(r) = k.work_mut(|r| r.thread_id = Some(tid.clone())) {
                    put_run(&self.store, &r);
                }
                self.schedule_changed(st, i);
            }
        }
        Some(Start::Done)
    }

    /// Makes a run's new thread, out of the lock.
    fn finish_start(self: &Arc<Self>, start: Option<Start>) {
        let Some(Start::Thread { sid, run, params }) = start else { return };
        let e = self.clone();
        tokio::spawn(async move {
            let made = e.thread_create(None, false, false, *params).await;
            let tid = made.and_then(|v| {
                v.get("threadId").and_then(Value::as_str).map(str::to_string).ok_or_else(|| ApiError::bad("no thread"))
            });
            e.thread_made(&sid, &run, tid);
        });
    }

    /// A run's thread was made (or could not be): it is marked as the schedule's, titled, and kept where the schedule
    /// keeps one. A run that already ended meanwhile is recorded now.
    fn thread_made(self: &Arc<Self>, sid: &str, run: &str, tid: ApiResult<Id>) {
        let now = self.clock.now();
        let mut st = self.lock();
        let Some(i) = st.schedules.list.iter().position(|k| k.schedule.id == sid) else { return };
        let ours = st.schedules.list[i].work.as_ref().is_some_and(|r| r.id == run);
        let tid = match tid {
            Ok(t) => t,
            Err(e) => {
                if ours {
                    self.end_record(
                        &mut st,
                        i,
                        ScheduleRunState::Failed,
                        Some(ScheduleRunWhy::CantStart),
                        Some(e.message),
                        now,
                    );
                }
                return;
            }
        };
        let s = st.schedules.list[i].schedule.clone();
        let title = format!("{} · {}", s.name, when::short_date(now, &self.zone));
        if let Some(t) = st.threads.get_mut(&tid) {
            t.rec.shell.title = title;
            t.rec.shell.schedule_id = Some(s.id.clone());
            // r23-inbox: a schedule's run keeps the schedule's title; it is never named (naming.rs).
            t.rec.name_due = false;
        }
        st.emit_shell(&self.store, &tid, true);
        if s.thread == ScheduleThread::Keep {
            st.schedules.list[i].schedule.kept_thread_id = Some(tid.clone());
        }
        if !ours {
            self.schedule_changed(&mut st, i);
            return;
        }
        if let Some(r) = st.schedules.list[i].work_mut(|r| r.thread_id = Some(tid.clone())) {
            put_run(&self.store, &r);
        }
        let (seq, ended) = match st.threads.get(&tid) {
            Some(t) => (t.run.as_ref().map(|r| r.id), t.run.is_none() && !t.busy && t.rec.queue.is_empty()),
            None => (None, true),
        };
        st.schedules.list[i].run_seq = seq;
        if ended {
            let (state, detail) = outcome(&st, &tid);
            self.end_record(&mut st, i, state, None, detail, now);
        } else {
            self.schedule_changed(&mut st, i);
        }
    }

    /// A run in a thread ended (its reply ended, failed or was stopped), told under the lock by the run itself. The
    /// schedule whose working run it was records how it ended; one that waits for it starts now.
    pub(crate) fn schedule_run_ended(self: &Arc<Self>, st: &mut State, tid: &str, run: u64) {
        // CHANNELS.md: what the run asked on Telegram or Discord can no longer be answered there.
        self.channels_run_ended(st, tid);
        let Some(i) = st.schedules.list.iter().position(|k| {
            k.work.as_ref().is_some_and(|r| r.thread_id.as_deref() == Some(tid)) && k.run_seq.is_none_or(|s| s == run)
        }) else {
            return;
        };
        let (state, detail) = outcome(st, tid);
        let now = self.clock.now();
        self.end_record(st, i, state, None, detail, now);
    }

    /// Ends the working record; counts a failure, clears the count on a done run; starts one that waits.
    fn end_record(
        self: &Arc<Self>,
        st: &mut State,
        i: usize,
        state: ScheduleRunState,
        why: Option<ScheduleRunWhy>,
        detail: Option<String>,
        now: Time,
    ) {
        let k = &mut st.schedules.list[i];
        k.run_seq = None;
        let detail = detail.map(|d| cap_chars(&d, 500));
        if let Some(r) = k.work_mut(|r| {
            r.state = state;
            if why.is_some() {
                r.why = why;
            }
            r.detail = detail.clone();
            r.ended_at = Some(now);
        }) {
            put_run(&self.store, &r);
        }
        k.work = None;
        match state {
            ScheduleRunState::Failed => self.count_failure(st, i),
            ScheduleRunState::Done => {
                let s = &mut st.schedules.list[i].schedule;
                s.failures = 0;
                s.look = None;
            }
            _ => {}
        }
        let waiting = st.schedules.list[i].schedule.waiting && st.schedules.list[i].schedule.on;
        self.schedule_changed(st, i);
        if waiting && !self.closing.load(std::sync::atomic::Ordering::SeqCst) {
            let e = self.clone();
            let sid = st.schedules.list[i].schedule.id.clone();
            // Out of this lock, after whatever the run's end does next (a queued message of the person's goes first).
            tokio::spawn(async move { e.start_waiting(&sid) });
        }
    }

    /// The run that waited for the last one starts, if it still waits and nothing works now.
    fn start_waiting(self: &Arc<Self>, sid: &str) {
        let now = self.clock.now();
        let start = {
            let mut st = self.lock();
            let Some(i) = st.schedules.list.iter().position(|k| k.schedule.id == sid) else { return };
            let s = &st.schedules.list[i].schedule;
            if !s.waiting || !s.on || st.schedules.paused || self.still_working(&st, i) {
                return;
            }
            self.begin_run(&mut st, i, now, false)
        };
        self.finish_start(start);
    }

    /// A failed run: three in a row switch the schedule off.
    fn count_failure(&self, st: &mut State, i: usize) {
        let s = &mut st.schedules.list[i].schedule;
        s.failures += 1;
        s.look = Some(ScheduleLook::Failed);
        if s.failures >= SCHEDULE_FAILURES_OFF {
            s.on = false;
            s.off_why = Some(ScheduleOffWhy::Failures);
            s.next_at = None;
            s.waiting = false;
            s.look = Some(ScheduleLook::Paused);
        }
    }

    /// Adds a run record (a skipped or missed one folds into the last when that was the same), and returns its id.
    #[allow(clippy::too_many_arguments)]
    fn record(
        &self,
        st: &mut State,
        i: usize,
        due: Time,
        now: Time,
        state: ScheduleRunState,
        why: Option<ScheduleRunWhy>,
        detail: Option<String>,
    ) -> Id {
        let s = &mut st.schedules.list[i].schedule;
        let folds = matches!(state, ScheduleRunState::Skipped | ScheduleRunState::Missed);
        if folds && let Some(r) = s.last.as_mut().filter(|r| r.state == state && r.why == why) {
            r.count = Some(r.count.unwrap_or(1) + 1);
            r.at = now;
            r.due_at = due;
            put_run(&self.store, r);
            return r.id.clone();
        }
        let r = ScheduleRun {
            id: new_id("sr"),
            schedule_id: s.id.clone(),
            due_at: due,
            at: now,
            state,
            why,
            thread_id: None,
            detail: detail.map(|d| cap_chars(&d, 500)),
            count: None,
            ended_at: (state != ScheduleRunState::Working).then_some(now),
        };
        put_run(&self.store, &r);
        let id = r.id.clone();
        if state == ScheduleRunState::Working {
            st.schedules.list[i].work = Some(r.clone());
        }
        st.schedules.list[i].schedule.last = Some(r);
        id
    }

    /// Keeps a schedule and sends it.
    fn schedule_changed(&self, st: &mut State, i: usize) {
        let k = &st.schedules.list[i];
        put_kept(&self.store, k);
        let schedule = k.schedule.clone();
        st.emit(Event::Schedule(ScheduleEvent { schedule }));
    }
}

/// How a thread's last run ended, read from its shell: failed (with the failure's first line), stopped, or done.
fn outcome(st: &State, tid: &str) -> (ScheduleRunState, Option<String>) {
    let Some(t) = st.threads.get(tid) else { return (ScheduleRunState::Stopped, None) };
    let s = &t.rec.shell;
    if s.run == RunState::Failed || s.attention.kind == AttentionKind::Failure {
        (ScheduleRunState::Failed, s.attention.detail.clone())
    } else if s.attention.kind == AttentionKind::Stopped {
        (ScheduleRunState::Stopped, None)
    } else {
        (ScheduleRunState::Done, None)
    }
}

fn put_kept(store: &crate::store::Store, k: &Kept) {
    let id = k.schedule.id.clone();
    let json = serde_json::to_string(k).expect("schedule serializes");
    store.write(move |db| {
        db.prepare_cached(
            "INSERT INTO schedules(id, json) VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET json=excluded.json",
        )?
        .execute(rusqlite::params![id, json])?;
        Ok(())
    });
}

/// Keeps a run, and only the newest [`SCHEDULE_RUNS_KEPT`] of its schedule's.
fn put_run(store: &crate::store::Store, r: &ScheduleRun) {
    let (sid, id, at) = (r.schedule_id.clone(), r.id.clone(), r.at);
    let json = serde_json::to_string(r).expect("run serializes");
    store.write(move |db| {
        db.prepare_cached(
            "INSERT INTO schedule_runs(schedule_id, id, at, json) VALUES(?1, ?2, ?3, ?4)
             ON CONFLICT(schedule_id, id) DO UPDATE SET at=excluded.at, json=excluded.json",
        )?
        .execute(rusqlite::params![sid, id, at, json])?;
        db.prepare_cached(
            "DELETE FROM schedule_runs WHERE schedule_id=?1 AND rowid NOT IN
             (SELECT rowid FROM schedule_runs WHERE schedule_id=?1 ORDER BY at DESC, rowid DESC LIMIT ?2)",
        )?
        .execute(rusqlite::params![sid, SCHEDULE_RUNS_KEPT as i64])?;
        Ok(())
    });
}
