//! The ledger (round 9, lane spend; `docs/PROTOCOL-2.md`, "Spend and budgets"): what every agent's replies used,
//! as the agents reported it, kept by the engine so every device sees one set of figures; the monthly budgets, their
//! warnings, and the refusal of new turns once one is spent; how full each thread's context is.
//!
//! Nothing is priced here. A reply's dollars are what its agent said it cost; an agent that reports tokens and no
//! money (Codex, Cursor, Antigravity, Muse, an ACP agent without a cost) is counted in tokens only. Claude Code and an
//! ACP agent report what their session has cost so far: the reply cost what it added (`RunSink::session_cost`).
//!
//! Counted when a reply ends (`Engine::spend_note`, one line in `run.rs` for a finished and a stopped run), worked out
//! on read (`spend.get`, `spend.thread`) from what is held in memory, on the computer's own calendar (`Engine::zone`,
//! as `inbox.day` and the schedules read it). No timer.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use lumen_proto::*;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    run::RunSink,
    schedules::when::{DAY, civil, days_from_civil},
    store::Store,
};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS spend(id TEXT PRIMARY KEY, at INTEGER NOT NULL, json TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS spend_at ON spend(at);
CREATE TABLE IF NOT EXISTS spend_sessions(thread_id TEXT PRIMARY KEY, json TEXT NOT NULL);
";

/// Below this an estimate is not worth a line over the message box (Lumen's `RunEstimate.NOTABLE` is the app's; the
/// engine gives every estimate it can make).
const ESTIMATE_OWN: usize = 5;
const ESTIMATE_SIMILAR: usize = 10;
const ESTIMATE_DAYS: i64 = 30;

/// One counted reply, as kept.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Rec {
    /// The reply's entry id.
    pub id: String,
    pub thread: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub agent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// When it was counted (its end).
    pub at: Time,
    #[serde(default)]
    pub i: u64,
    #[serde(default)]
    pub o: u64,
    #[serde(default)]
    pub cr: u64,
    #[serde(default)]
    pub cw: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usd: Option<f64>,
    /// r29-spending: the agent's own session the reply ran in, so its history's use of it is not counted again as
    /// use outside Lumen (`outside.rs`). Absent in replies counted before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
}

impl Rec {
    fn tokens(&self) -> u64 {
        self.i + self.o + self.cr + self.cw
    }
}

/// What the ledger holds in memory.
#[derive(Default)]
pub(crate) struct Ledger {
    /// Every counted reply, oldest first.
    pub recs: Vec<Rec>,
    /// The reply ids counted (a reply is counted once).
    seen: HashSet<String>,
    /// The monthly budget for all agents, and each project's, in dollars.
    pub all: Option<f64>,
    pub projects: HashMap<Id, f64>,
    /// r11-more: the same in tokens. What a budget covers has one or the other, never both.
    pub all_tokens: Option<u64>,
    pub project_tokens: HashMap<Id, u64>,
    /// What each thread's agent session has cost so far, as it last said: (session, dollars).
    sessions: HashMap<Id, (String, f64)>,
    /// For the run now going in each thread: (run, what its session had cost before it).
    run_base: HashMap<Id, (u64, f64)>,
    /// Warnings already given: "<month start>|<project or ''>|<level>".
    said: HashSet<String>,
    /// Each thread's context as last said: tokens used, the window's size (either may come first).
    ctx_used: HashMap<Id, u64>,
    ctx_size: HashMap<Id, u64>,
    /// r29-spending (132): the agents' use outside Lumen, read from their own histories, and whether Settings →
    /// Spending turned it off (kept).
    pub outside: crate::outside::OutsideRt,
    pub outside_off: bool,
}

#[derive(Serialize, Deserialize, Default)]
struct Kept {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    all: Option<f64>,
    #[serde(default)]
    projects: HashMap<Id, f64>,
    // r11-more: budgets in tokens, beside the dollars' (an older engine's data has none and reads as before).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    all_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    project_tokens: HashMap<Id, u64>,
    #[serde(default)]
    said: Vec<String>,
    // r29-spending: the use outside Lumen left out (an older engine's data has none: counted).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    outside_off: bool,
}

fn add(s: &mut SpendSum, r: &Rec) {
    s.replies += 1;
    s.input += r.i;
    s.output += r.o;
    s.cache_read += r.cr;
    s.cache_write += r.cw;
    if let Some(u) = r.usd {
        s.usd += u;
        s.priced += 1;
    }
}

fn cents(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

fn tidy(mut s: SpendSum) -> SpendSum {
    s.usd = cents(s.usd);
    s
}

/// Tokens in the words a refusal says them in: "1,250,000 tokens".
fn token_words(n: u64) -> String {
    let d = n.to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    format!("{out} {}", if n == 1 { "token" } else { "tokens" })
}

fn tokens(s: &SpendSum) -> u64 {
    s.input + s.output + s.cache_read + s.cache_write
}

/// Rows from a map, costliest first, then by tokens, then by key.
fn rows(m: HashMap<String, SpendSum>) -> Vec<SpendRow> {
    let mut v: Vec<SpendRow> = m.into_iter().map(|(key, sum)| SpendRow { key, sum: tidy(sum) }).collect();
    v.sort_by(|a, b| {
        b.sum
            .usd
            .total_cmp(&a.sum.usd)
            .then_with(|| tokens(&b.sum).cmp(&tokens(&a.sum)))
            .then_with(|| a.key.cmp(&b.key))
    });
    v
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    Some(if v.len().is_multiple_of(2) { (v[m - 1] + v[m]) / 2.0 } else { v[m] })
}

const HOUR: Time = 3_600_000;

/// r24-usage: the last 24 hours by the hour and by agent kind (`SpendHourly`): what `recent.day` counts, laid out in
/// hours from the hour `now - 24 h` falls in, every kind kept (instances folded into their agent), costliest first.
fn hourly<'a>(recs: impl Iterator<Item = &'a Rec>, now: Time) -> SpendHourly {
    let from = now - DAY;
    let start = from.div_euclid(HOUR) * HOUR;
    // 24 hours on the hour, 25 (two part hours) otherwise; a reply at `now` exactly is in the last.
    let n = ((now - start + HOUR - 1).div_euclid(HOUR)).clamp(1, SPEND_HOURLY_HOURS as i64 + 1) as usize;
    let mut replies = vec![0u32; n];
    let mut kinds: HashMap<String, (Vec<f64>, Vec<u64>, SpendSum)> = HashMap::new();
    for r in recs.filter(|r| r.at > from && r.at <= now) {
        let h = ((r.at - start).div_euclid(HOUR) as usize).min(n - 1);
        replies[h] += 1;
        let e = kinds.entry(base_of(&r.agent).to_string()).or_insert_with(|| (vec![0.0; n], vec![0; n], SpendSum::default()));
        e.0[h] += r.usd.unwrap_or(0.0);
        e.1[h] += r.tokens();
        add(&mut e.2, r);
    }
    let mut v: Vec<(String, (Vec<f64>, Vec<u64>, SpendSum))> = kinds.into_iter().collect();
    v.sort_by(|a, b| {
        b.1.2.usd.total_cmp(&a.1.2.usd).then_with(|| tokens(&b.1.2).cmp(&tokens(&a.1.2))).then_with(|| a.0.cmp(&b.0))
    });
    let mut agents = Vec::new();
    let mut totals = Vec::new();
    for (key, (usd, toks, sum)) in v {
        agents.push(SpendSeries { key: key.clone(), usd: usd.into_iter().map(cents).collect(), tokens: toks });
        totals.push(SpendRow { key, sum: tidy(sum) });
    }
    SpendHourly { start, hours: n as u32, agents, totals, replies }
}

/// A month on a zone's calendar: its first local midnight, the next month's, and today's.
pub(crate) struct Month {
    pub start: Time,
    pub end: Time,
    pub today: Time,
    pub first_day: i64,
}

impl Engine {
    fn month(&self, now: Time) -> Month {
        let day = self.zone.day(now);
        let (y, m, _) = civil(day);
        let first_day = days_from_civil(y, m, 1);
        let next = if m == 12 { days_from_civil(y + 1, 1, 1) } else { days_from_civil(y, m + 1, 1) };
        Month {
            start: self.zone.day_start(first_day),
            end: self.zone.day_start(next),
            today: self.zone.day_start(day),
            first_day,
        }
    }

    /// Makes the ledger's tables when they are not there and loads them.
    pub(crate) async fn load_spend(&self) {
        let loaded = self
            .store
            .read(|db| {
                db.execute_batch(SCHEMA)?;
                let mut recs = Vec::new();
                for json in
                    db.prepare("SELECT json FROM spend ORDER BY at, id")?.query_map([], |r| r.get::<_, String>(0))?
                {
                    if let Ok(r) = serde_json::from_str::<Rec>(&json?) {
                        recs.push(r);
                    }
                }
                let mut sessions = HashMap::new();
                for row in db
                    .prepare("SELECT thread_id, json FROM spend_sessions")?
                    .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                {
                    let (t, json) = row?;
                    if let Ok(x) = serde_json::from_str::<(String, f64)>(&json) {
                        sessions.insert(t, x);
                    }
                }
                let kept = db
                    .query_row("SELECT value FROM meta WHERE key='spend'", [], |r| r.get::<_, String>(0))
                    .ok()
                    .and_then(|j| serde_json::from_str::<Kept>(&j).ok())
                    .unwrap_or_default();
                Ok((recs, sessions, kept))
            })
            .await;
        let (recs, sessions, kept) = match loaded {
            Ok(x) => x,
            Err(e) => {
                eprintln!("lumen-engine: spend: {e}");
                return;
            }
        };
        let mut st = self.lock();
        let l = &mut st.ledger;
        l.seen = recs.iter().map(|r| r.id.clone()).collect();
        l.recs = recs;
        l.sessions = sessions;
        l.all = kept.all;
        l.projects = kept.projects;
        l.all_tokens = kept.all_tokens;
        l.project_tokens = kept.project_tokens;
        l.said = kept.said.into_iter().collect();
        l.outside_off = kept.outside_off;
    }

    fn spend_keep(&self, st: &State) {
        let l = &st.ledger;
        let kept = Kept {
            all: l.all,
            projects: l.projects.clone(),
            all_tokens: l.all_tokens,
            project_tokens: l.project_tokens.clone(),
            said: l.said.iter().cloned().collect(),
            outside_off: l.outside_off,
        };
        self.store.put_meta("spend", serde_json::to_string(&kept).expect("spend serializes"));
    }

    /// The method calls of `spend.*`; `None` for another method.
    pub(crate) fn spend_call(self: &Arc<Self>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        let ok = |v: Value| Ok(v);
        Some(match method {
            SpendGet::NAME => ok(serde_json::to_value(self.spend_report()).expect("report serializes")),
            SpendThread::NAME => match serde_json::from_value::<ThreadIdParams>(p) {
                Ok(p) => self.thread_spend(&p.thread_id).map(|r| serde_json::to_value(r).expect("serializes")),
                Err(e) => Err(ApiError::bad(e.to_string())),
            },
            SpendBudget::NAME => match serde_json::from_value::<SpendBudgetParams>(p) {
                Ok(p) => self.spend_budget(p).map(|r| serde_json::to_value(r).expect("serializes")),
                Err(e) => Err(ApiError::bad(e.to_string())),
            },
            // r29-spending: Settings → Spending's switch for the use outside Lumen.
            SpendOutsideSet::NAME => match serde_json::from_value::<SpendOutsideParams>(p) {
                Ok(p) => {
                    let mut st = self.lock();
                    st.ledger.outside_off = !p.on;
                    self.spend_keep(&st);
                    st.emit(Event::Spend(SpendEvent { thread_id: None, crossed: None }));
                    ok(serde_json::to_value(SpendOutsideReply { on: p.on }).expect("serializes"))
                }
                Err(e) => Err(ApiError::bad(e.to_string())),
            },
            _ => return None,
        })
    }

    /// `spend.get`: this month on the computer's calendar.
    pub(crate) fn spend_report(self: &Arc<Self>) -> SpendReport {
        let now = self.clock.now();
        let mo = self.month(now);
        let mut st = self.lock();
        for peer in st.set.links.keys().cloned().collect::<Vec<_>>() {
            crate::set::spending::refresh(self, &mut st, &peer, false);
        }
        // Only the report spans computers. No peer record enters the local
        // ledger, its budget checks, or its export to other computers.
        let records = st.ledger.recs.iter().chain(st.set.peers.values().flat_map(|p| p.spending.recs.iter()));
        let today_day = self.zone.day(now);
        let n_days = (today_day - mo.first_day + 1).max(1) as usize;
        let mut month = SpendSum::default();
        let mut today = SpendSum::default();
        let mut days: Vec<SpendSum> = vec![SpendSum::default(); n_days];
        let (mut projects, mut agents, mut models, mut threads) =
            (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::<String, SpendSum>::new());
        for r in records.clone().filter(|r| r.at >= mo.start && r.at < mo.end) {
            add(&mut month, r);
            if r.at >= mo.today {
                add(&mut today, r);
            }
            let d = (self.zone.day(r.at) - mo.first_day) as usize;
            if let Some(s) = days.get_mut(d) {
                add(s, r);
            }
            add(projects.entry(r.project.clone().unwrap_or_default()).or_default(), r);
            add(agents.entry(r.agent.clone()).or_default(), r);
            add(models.entry(r.model.clone().unwrap_or_default()).or_default(), r);
            add(threads.entry(r.thread.clone()).or_default(), r);
        }
        let days = days
            .into_iter()
            .enumerate()
            .map(|(i, sum)| SpendDay { day: self.zone.day_start(mo.first_day + i as i64), sum: tidy(sum) })
            .collect();
        let mut threads = rows(threads);
        threads.truncate(SPEND_THREADS);
        // A forecast once a whole day has gone: this month's dollars over the days gone, for the whole month.
        let gone = (now - mo.start) as f64 / DAY as f64;
        let length = ((mo.end - mo.start) as f64 / DAY as f64).round();
        let forecast = (gone >= 1.0 && month.usd > 0.0).then(|| {
            let per_day = month.usd / gone;
            SpendForecast { usd: cents(per_day * length), per_day: cents(per_day) }
        });
        let budgets = self.budgets(&st, &mo);
        let (recent, trend, daily) = self.spend_recent(records.clone(), now, today_day);
        let (day, day_start) = (|t: Time| self.zone.day(t), |d: i64| self.zone.day_start(d));
        let cal = crate::outside::Cal { month: (mo.start, mo.end), day: &day, day_start: &day_start };
        let outside = self.outside_report(&st, now, &cal);
        SpendReport {
            start: mo.start,
            end: mo.end,
            now,
            month: tidy(month),
            today: tidy(today),
            days,
            projects: rows(projects),
            agents: rows(agents),
            models: rows(models),
            threads,
            forecast,
            budgets,
            recent: Some(recent),
            trend: Some(trend),
            daily: Some(daily),
            hourly: Some(hourly(records, now)),
            outside,
        }
    }

    /// r12-settings: the last 24 hours, 30 and 90 days back from now, and the last [`SPEND_TREND_DAYS`] days on the
    /// calendar by project and by agent (the biggest [`SPEND_TREND_ROWS`] of each, the rest as `"*"`). The ledger
    /// keeps every reply it counted (nothing is ever taken out of it), so 90 days are always there.
    fn spend_recent<'a>(&self, records: impl Iterator<Item = &'a Rec> + Clone, now: Time, today_day: i64) -> (SpendRecent, SpendTrend, SpendDaily) {
        let mut recent = SpendRecent::default();
        let n = SPEND_TREND_DAYS;
        let first = today_day - (n as i64 - 1);
        let start = self.zone.day_start(first);
        type Series = (Vec<f64>, Vec<u64>, SpendSum);
        let (mut projects, mut agents): (HashMap<String, Series>, HashMap<String, Series>) = Default::default();
        // r13-bots: the last 90 calendar days by agent, and each day's replies.
        let n90 = SPEND_DAILY_DAYS;
        let first90 = today_day - (n90 as i64 - 1);
        let start90 = self.zone.day_start(first90);
        let mut agents90: HashMap<String, Series> = HashMap::new();
        let mut replies90 = vec![0u32; n90];
        for r in records.clone().filter(|r| r.at >= start90 && r.at <= now) {
            let d = (self.zone.day(r.at) - first90) as usize;
            if d < n90 {
                replies90[d] += 1;
                // r24-usage: by agent kind (every instance of an agent together, as Spending shows them).
                let e = agents90
                    .entry(base_of(&r.agent).to_string())
                    .or_insert_with(|| (vec![0.0; n90], vec![0; n90], SpendSum::default()));
                e.0[d] += r.usd.unwrap_or(0.0);
                e.1[d] += r.tokens();
                add(&mut e.2, r);
            }
        }
        for r in records.filter(|r| r.at > now - 90 * DAY && r.at <= now) {
            add(&mut recent.days90, r);
            if r.at > now - 30 * DAY {
                add(&mut recent.days30, r);
            }
            if r.at > now - DAY {
                add(&mut recent.day, r);
            }
            if r.at >= start {
                let d = (self.zone.day(r.at) - first) as usize;
                if d < n {
                    for (m, key) in [(&mut projects, r.project.clone().unwrap_or_default()), (&mut agents, r.agent.clone())] {
                        let e = m.entry(key).or_insert_with(|| (vec![0.0; n], vec![0; n], SpendSum::default()));
                        e.0[d] += r.usd.unwrap_or(0.0);
                        e.1[d] += r.tokens();
                        add(&mut e.2, r);
                    }
                }
            }
        }
        let series = |m: HashMap<String, Series>, n: usize, most: usize| -> Vec<SpendSeries> {
            let mut v: Vec<(String, Series)> = m.into_iter().collect();
            v.sort_by(|a, b| {
                b.1.2
                    .usd
                    .total_cmp(&a.1.2.usd)
                    .then_with(|| tokens(&b.1.2).cmp(&tokens(&a.1.2)))
                    .then_with(|| a.0.cmp(&b.0))
            });
            let mut out: Vec<SpendSeries> = Vec::new();
            let mut rest: Option<SpendSeries> = None;
            for (i, (key, (usd, toks, _))) in v.into_iter().enumerate() {
                if i < most {
                    out.push(SpendSeries { key, usd: usd.into_iter().map(cents).collect(), tokens: toks });
                } else {
                    let r = rest.get_or_insert_with(|| SpendSeries { key: "*".into(), usd: vec![0.0; n], tokens: vec![0; n] });
                    for d in 0..n {
                        r.usd[d] = cents(r.usd[d] + usd[d]);
                        r.tokens[d] += toks[d];
                    }
                }
            }
            out.extend(rest);
            out
        };
        recent.day = tidy(recent.day);
        recent.days30 = tidy(recent.days30);
        recent.days90 = tidy(recent.days90);
        // r24-usage: every agent kind in `daily` (there are few, and each has its own colour), none folded into "*".
        let daily = SpendDaily { start: start90, days: n90 as u32, agents: series(agents90, n90, usize::MAX), replies: replies90 };
        let trend = SpendTrend {
            start,
            days: n as u32,
            projects: series(projects, n, SPEND_TREND_ROWS),
            agents: series(agents, n, SPEND_TREND_ROWS),
        };
        (recent, trend, daily)
    }

    /// What this month cost what a budget covers: one project's threads, or all.
    fn spent_on(st: &State, mo: &Month, project: Option<&str>) -> f64 {
        st.ledger
            .recs
            .iter()
            .filter(|r| r.at >= mo.start && r.at < mo.end && (project.is_none() || r.project.as_deref() == project))
            .filter_map(|r| r.usd)
            .sum()
    }

    /// r11-more: the tokens this month's replies used on what a budget covers (every kind the agents said).
    fn tokens_on(st: &State, mo: &Month, project: Option<&str>) -> u64 {
        st.ledger
            .recs
            .iter()
            .filter(|r| r.at >= mo.start && r.at < mo.end && (project.is_none() || r.project.as_deref() == project))
            .map(Rec::tokens)
            .sum()
    }

    fn budgets(&self, st: &State, mo: &Month) -> Vec<Budget> {
        let level = |spent: f64, usd: f64| {
            if spent >= usd {
                BudgetLevel::Over
            } else if spent >= usd * SPEND_WARN_AT {
                BudgetLevel::Warn
            } else {
                BudgetLevel::Ok
            }
        };
        let one = |project: Option<&Id>| -> Option<Budget> {
            let usd = match project {
                Some(id) => st.ledger.projects.get(id).copied(),
                None => st.ledger.all,
            };
            let tokens = match project {
                Some(id) => st.ledger.project_tokens.get(id).copied(),
                None => st.ledger.all_tokens,
            };
            let spent = cents(Self::spent_on(st, mo, project.map(|x| x.as_str())));
            if let Some(t) = tokens {
                let used = Self::tokens_on(st, mo, project.map(|x| x.as_str()));
                return Some(Budget {
                    project_id: project.cloned(),
                    usd: 0.0,
                    spent,
                    level: level(used as f64, t as f64),
                    unit: Some(BudgetUnit::Tokens),
                    tokens: Some(t),
                    spent_tokens: Some(used),
                });
            }
            let usd = usd?;
            Some(Budget {
                project_id: project.cloned(),
                usd,
                spent,
                level: level(spent, usd),
                unit: None,
                tokens: None,
                spent_tokens: None,
            })
        };
        let mut out: Vec<Budget> = one(None).into_iter().collect();
        let mut ps: Vec<&Id> = st.ledger.projects.keys().chain(st.ledger.project_tokens.keys()).collect();
        ps.sort();
        ps.dedup();
        let name = |id: &str| st.projects.get(id).map(|p| p.name.to_lowercase()).unwrap_or_default();
        ps.sort_by(|a, b| name(a).cmp(&name(b)).then_with(|| a.cmp(b)));
        for id in ps.into_iter().filter(|id| st.projects.contains_key(*id)) {
            out.extend(one(Some(id)));
        }
        out
    }

    /// `spend.budget`: sets or removes a budget.
    fn spend_budget(self: &Arc<Self>, p: SpendBudgetParams) -> ApiResult<SpendBudgetsReply> {
        let in_tokens = match p.unit {
            None | Some(BudgetUnit::Usd) => false,
            Some(BudgetUnit::Tokens) => true,
            Some(BudgetUnit::Unknown) => return Err(ApiError::bad("a budget is in dollars or in tokens")),
        };
        // The limit in its unit: dollars rounded to cents, or whole tokens.
        let limit: f64 = if in_tokens {
            match p.tokens {
                Some(t) if t <= SPEND_BUDGET_MOST_TOKENS => t as f64,
                _ => return Err(ApiError::bad("a budget in tokens is a whole number of tokens, from 0 to 1,000,000,000,000")),
            }
        } else {
            if !p.usd.is_finite() || p.usd < 0.0 || p.usd > SPEND_BUDGET_MOST {
                return Err(ApiError::bad("a budget is a number of dollars, from 0 to 1,000,000"));
            }
            (p.usd * 100.0).round() / 100.0
        };
        let mut st = self.lock();
        if let Some(id) = &p.project_id
            && !st.projects.contains_key(id)
        {
            return Err(ApiError::not_found("no such project"));
        }
        let l = &mut st.ledger;
        // One budget for what it covers: setting it in one unit takes the other's away; 0 takes it away in either.
        match &p.project_id {
            None => {
                l.all = None;
                l.all_tokens = None;
                if limit > 0.0 {
                    if in_tokens {
                        l.all_tokens = Some(limit as u64);
                    } else {
                        l.all = Some(limit);
                    }
                }
            }
            Some(id) => {
                l.projects.remove(id);
                l.project_tokens.remove(id);
                if limit > 0.0 {
                    if in_tokens {
                        l.project_tokens.insert(id.clone(), limit as u64);
                    } else {
                        l.projects.insert(id.clone(), limit);
                    }
                }
            }
        }
        // A budget raised past what is spent may warn again this month when it is reached; one lowered under it does
        // not repeat a warning already given at that level.
        let mo = self.month(self.clock.now());
        let key = p.project_id.clone().unwrap_or_default();
        let spent = if in_tokens {
            Self::tokens_on(&st, &mo, p.project_id.as_deref()) as f64
        } else {
            Self::spent_on(&st, &mo, p.project_id.as_deref())
        };
        for (lvl, share) in [("over", 1.0), ("warn", SPEND_WARN_AT)] {
            if limit <= 0.0 || spent < limit * share {
                st.ledger.said.remove(&format!("{}|{key}|{lvl}", mo.start));
            }
        }
        self.spend_keep(&st);
        let budgets = self.budgets(&st, &mo);
        st.emit(Event::Spend(SpendEvent { thread_id: None, crossed: None }));
        Ok(SpendBudgetsReply { budgets })
    }

    /// Why a new turn in a project's thread may not start now: a budget it falls under is spent. In words that say
    /// which and how to raise it.
    pub(crate) fn budget_stop(&self, st: &State, project: Option<&str>) -> Option<String> {
        self.budget_stop_including(st, project, &Spent::default())
    }

    // A running reply only enters the ledger when it ends. Check its reported
    // cumulative usage before allowing another inference in the same reply.
    pub(crate) fn budget_stop_including(&self, st: &State, project: Option<&str>, pending: &Spent) -> Option<String> {
        let tokens = [pending.input, pending.output, pending.cache_read, pending.cache_write]
            .into_iter().flatten().fold(0u64, u64::saturating_add);
        let cost = pending.cost_usd.unwrap_or_default();
        let mo = self.month(self.clock.now());
        let usd = |x: f64| format!("${x:.2}");
        // r11-more: a budget in tokens stops turns the same way, in tokens.
        if let Some(b) = st.ledger.all_tokens {
            let used = Self::tokens_on(st, &mo, None).saturating_add(tokens);
            if used >= b {
                return Some(format!(
                    "Not started: this month's agents have used {} of the monthly budget for all agents ({}). Raise it on the Spending page to carry on.",
                    token_words(used),
                    token_words(b)
                ));
            }
        }
        if let Some(id) = project
            && let Some(b) = st.ledger.project_tokens.get(id).copied()
        {
            let used = Self::tokens_on(st, &mo, Some(id)).saturating_add(tokens);
            if used >= b {
                let name = st.projects.get(id).map(|p| p.name.clone()).unwrap_or_else(|| "this project".into());
                return Some(format!(
                    "Not started: this month's agents have used {} of {name}'s monthly budget ({}). Raise it on the Spending page or in the project's settings to carry on.",
                    token_words(used),
                    token_words(b)
                ));
            }
        }
        if let Some(b) = st.ledger.all {
            let spent = Self::spent_on(st, &mo, None) + cost;
            if spent >= b {
                return Some(format!(
                    "Not started: this month's agents have spent {} of the monthly budget for all agents ({}). Raise it on the Spending page to carry on.",
                    usd(spent),
                    usd(b)
                ));
            }
        }
        let id = project?;
        let b = *st.ledger.projects.get(id)?;
        let spent = Self::spent_on(st, &mo, Some(id)) + cost;
        (spent >= b).then(|| {
            let name = st.projects.get(id).map(|p| p.name.clone()).unwrap_or_else(|| "this project".into());
            format!(
                "Not started: this month's agents have spent {} of {name}'s monthly budget ({}). Raise it on the Spending page or in the project's settings to carry on.",
                usd(spent),
                usd(b)
            )
        })
    }

    /// As [`Engine::budget_stop`], as the error a send gets (the message stays where it was typed).
    pub(crate) fn budget_refusal(&self, st: &State, project: Option<&str>) -> ApiResult<()> {
        match self.budget_stop(st, project) {
            Some(why) => Err(ApiError::conflict(why)),
            None => Ok(()),
        }
    }

    /// A turn that was about to start in a thread whose budget is spent: the message waits at the head of its queue
    /// (held, so nothing starts it until the person sends it again) and a notice says why. `true` when it was held.
    pub(crate) fn budget_hold(
        &self,
        st: &mut State,
        tid: &str,
        text: &str,
        retry: bool,
        attachments: &[Attachment],
        mentions: &[Mention],
    ) -> bool {
        let project = st.threads.get(tid).and_then(|t| t.rec.shell.project_id.clone());
        let Some(why) = self.budget_stop(st, project.as_deref()) else { return false };
        let Some(t) = st.threads.get_mut(tid) else { return false };
        let now = crate::util::now_ms();
        if !retry {
            t.rec.queue.insert(
                0,
                QueuedMessage {
                    prompt_suggestion: false,
                    id: crate::util::new_id("u"),
                    at: now,
                    text: text.to_string(),
                    send_at: None,
                    attachments: (!attachments.is_empty()).then(|| attachments.to_vec()),
                    mentions: (!mentions.is_empty()).then(|| mentions.to_vec()),
                },
            );
            t.rec.shell.queued = t.rec.queue.len() as u32;
        }
        t.rec.held = !t.rec.queue.is_empty();
        let ord = t.rec.next_ord;
        t.rec.next_ord += 1;
        t.rec.shell.updated_at = now;
        let entry = Entry::Notice(NoticeEntry {
            detail: Some(why),
            ..NoticeEntry::new(crate::util::new_id("e"), now, Notice::BudgetStopped)
        });
        let queue = t.rec.queue.clone();
        self.store.put_entry(tid, ord, &entry);
        st.emit(Event::Entry(EntryEvent { thread_id: tid.to_string(), entry }));
        st.emit(Event::Queue(QueueEvent { thread_id: tid.to_string(), queue }));
        st.emit_shell(&self.store, tid, true);
        true
    }

    /// Counts a reply that has ended, once: what its agent reported, in the ledger; then any budget it took past 80%
    /// or its limit is said (once a month each), and devices are told to look again.
    pub(crate) fn spend_note(&self, st: &mut State, tid: &str, entry: &Entry) {
        let Entry::Agent(e) = entry else { return };
        let Some(s) = e.spent.as_deref() else { return };
        let rec = Rec {
            id: e.id.clone(),
            thread: tid.to_string(),
            project: st.threads.get(tid).and_then(|t| t.rec.shell.project_id.clone()),
            agent: e.agent_id.clone(),
            model: e.model.clone(),
            at: self.clock.now(),
            i: s.input.unwrap_or(0),
            o: s.output.unwrap_or(0),
            cr: s.cache_read.unwrap_or(0),
            cw: s.cache_write.unwrap_or(0),
            usd: s.cost_usd.filter(|u| u.is_finite() && *u >= 0.0),
            session: st.threads.get(tid).and_then(|t| t.rec.session.clone()),
        };
        st.ledger.run_base.remove(tid);
        if (rec.tokens() == 0 && rec.usd.is_none()) || !st.ledger.seen.insert(rec.id.clone()) {
            return;
        }
        let json = serde_json::to_string(&rec).expect("rec serializes");
        let (id, at) = (rec.id.clone(), rec.at);
        self.store.write(move |db| {
            db.prepare_cached(
                "INSERT INTO spend(id, at, json) VALUES(?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET json=excluded.json",
            )?
            .execute(params![id, at, json])?;
            Ok(())
        });
        let priced = rec.usd.is_some_and(|u| u > 0.0) || rec.tokens() > 0;
        let project = rec.project.clone();
        st.ledger.recs.push(rec);
        let mut crossed = Vec::new();
        if priced {
            let mo = self.month(self.clock.now());
            for b in self.budgets(st, &mo) {
                let covers = b.project_id.is_none() || b.project_id == project;
                let lvl = match b.level {
                    BudgetLevel::Over => "over",
                    BudgetLevel::Warn => "warn",
                    _ => continue,
                };
                let key = |l: &str| format!("{}|{}|{l}", mo.start, b.project_id.clone().unwrap_or_default());
                if covers && !st.ledger.said.contains(&key(lvl)) {
                    st.ledger.said.insert(key(lvl));
                    if lvl == "over" {
                        st.ledger.said.insert(key("warn"));
                    }
                    crossed.push(SpendCrossed {
                        project_id: b.project_id,
                        level: b.level,
                        spent: b.spent,
                        usd: b.usd,
                        unit: b.unit,
                        tokens: b.tokens,
                        spent_tokens: b.spent_tokens,
                    });
                }
            }
            if !crossed.is_empty() {
                self.spend_keep(st);
            }
        }
        if crossed.is_empty() {
            st.emit(Event::Spend(SpendEvent { thread_id: Some(tid.to_string()), crossed: None }));
        }
        for c in crossed {
            st.emit(Event::Spend(SpendEvent { thread_id: Some(tid.to_string()), crossed: Some(c) }));
        }
    }

    /// `spend.thread`: one thread's whole spend, today's and this month's, by model, and about what its next reply
    /// costs (Lumen's `RunEstimate.nextTurn`: the median of its own last five priced replies on its model; with fewer
    /// than two, of the last ten in its project on that model in the last 30 days).
    fn thread_spend(&self, tid: &str) -> ApiResult<ThreadSpend> {
        let now = self.clock.now();
        let mo = self.month(now);
        let mut st = self.lock();
        let t = st.thread(tid)?;
        let session = t.rec.session.clone();
        let project = t.rec.shell.project_id.clone();
        let mut all = SpendSum::default();
        let mut today = SpendSum::default();
        let mut month = SpendSum::default();
        let mut models: HashMap<String, SpendSum> = HashMap::new();
        let mut first = None;
        let own: Vec<&Rec> = st.ledger.recs.iter().filter(|r| r.thread == tid).collect();
        for r in &own {
            add(&mut all, r);
            if r.at >= mo.today {
                add(&mut today, r);
            }
            if r.at >= mo.start && r.at < mo.end {
                add(&mut month, r);
            }
            add(models.entry(r.model.clone().unwrap_or_default()).or_default(), r);
            first = Some(first.map_or(r.at, |f: Time| f.min(r.at)));
        }
        let estimate = own.last().and_then(|last| {
            let model = last.model.clone();
            let priced = |r: &Rec| r.usd.is_some_and(|u| u > 0.0) && r.model == model;
            let mine: Vec<f64> =
                own.iter().filter(|r| priced(r)).rev().take(ESTIMATE_OWN).filter_map(|r| r.usd).collect();
            if mine.len() >= 2 {
                return median(mine.clone()).map(|usd| SpendEstimate {
                    usd: cents(usd),
                    samples: mine.len() as u32,
                    from: SpendFrom::Thread,
                });
            }
            let since = now - ESTIMATE_DAYS * DAY;
            let like: Vec<f64> = st
                .ledger
                .recs
                .iter()
                .rev()
                .filter(|r| r.thread != tid && r.project == project && r.at >= since && priced(r))
                .take(ESTIMATE_SIMILAR)
                .filter_map(|r| r.usd)
                .collect();
            (like.len() >= 2).then(|| median(like.clone())).flatten().map(|usd| SpendEstimate {
                usd: cents(usd),
                samples: like.len() as u32,
                from: SpendFrom::Project,
            })
        });
        Ok(ThreadSpend {
            thread_id: tid.to_string(),
            all: tidy(all),
            today: tidy(today),
            month: tidy(month),
            models: rows(models),
            first,
            estimate,
            session,
            stop: self.budget_stop(&st, project.as_deref()),
        })
    }

    /// The context a thread's agent session holds, where its agent said both how much and of what window. Sent with
    /// the thread's shell when it changes.
    pub(crate) fn reset_fill(st: &mut State, tid: &str) {
        st.ledger.ctx_used.remove(tid);
        st.ledger.ctx_size.remove(tid);
        if let Some(t) = st.threads.get_mut(tid) {
            t.rec.shell.context = None;
            t.rec.shell.compact_window = None;
        }
    }

    pub(crate) fn spend_context(st: &mut State, store: &Store, tid: &str, used: Option<u64>, size: Option<u64>) {
        // A model change while the old turn streams must not seed the new model’s meter.
        if st.threads.get(tid).is_some_and(|t| t.rec.brief) { return; }
        let l = &mut st.ledger;
        if let Some(u) = used {
            l.ctx_used.insert(tid.to_string(), u);
        }
        if let Some(s) = size.filter(|s| *s > 0) {
            l.ctx_size.insert(tid.to_string(), s);
        }
        let Some(t) = st.threads.get(tid) else { return };
        let used = l.ctx_used.get(tid).copied();
        let size = l.ctx_size.get(tid).copied().or(t.rec.shell.context.as_ref().map(|c| c.size));
        let (Some(used), Some(size)) = (used, size) else { return };
        let fill = ContextFill { used, size };
        if t.rec.shell.context.as_ref() != Some(&fill) {
            st.threads.get_mut(tid).expect("thread").rec.shell.context = Some(fill);
            st.emit_shell(store, tid, true);
        }
    }
}

impl RunSink {
    /// How full the agent's context window is: tokens its session holds now, and the window's size, either as the
    /// agent says it (Claude Code says the first with each message and the second with its result).
    pub fn context(&self, used: Option<u64>, size: Option<u64>) {
        self.with(|e, st| Engine::spend_context(st, &e.store, self.thread_id(), used, size));
    }

    /// What the agent's session has cost so far, as Claude Code (`total_cost_usd`) and an ACP agent (`cost`) say it:
    /// the reply cost what it added since the session last said. A count lower than the session's last (a session
    /// that counts afresh) is taken whole. Kept by thread and session, so the next run of the same session starts
    /// from it.
    pub fn session_cost(&self, total: f64) {
        if !total.is_finite() || total < 0.0 {
            return;
        }
        let run = self.run_id();
        self.with(|e, st| {
            let tid = self.thread_id().to_string();
            let session = st.threads.get(&tid).and_then(|t| t.rec.session.clone()).unwrap_or_default();
            let l = &mut st.ledger;
            let base = match l.run_base.get(&tid) {
                Some((r, b)) if *r == run => *b,
                _ => {
                    let before = l.sessions.get(&tid).filter(|(s, _)| *s == session).map_or(0.0, |(_, c)| *c);
                    let b = if total + 1e-9 < before { 0.0 } else { before };
                    l.run_base.insert(tid.clone(), (run, b));
                    b
                }
            };
            let cost = cents((total - base).max(0.0));
            l.sessions.insert(tid.clone(), (session.clone(), total));
            let json = serde_json::to_string(&(session, total)).expect("serializes");
            let key = tid.clone();
            e.store.write(move |db| {
                db.prepare_cached(
                    "INSERT INTO spend_sessions(thread_id, json) VALUES(?1, ?2) ON CONFLICT(thread_id) DO UPDATE SET json=excluded.json",
                )?
                .execute(params![key, json])?;
                Ok(())
            });
            crate::run::spent_cost(st, &tid, cost);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_median_and_the_rows_order() {
        assert_eq!(median(vec![]), None);
        assert_eq!(median(vec![3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(median(vec![4.0, 1.0, 2.0, 3.0]), Some(2.5));
        let r = |usd, i| SpendSum { usd, input: i, ..Default::default() };
        let got = rows(HashMap::from([
            ("b".into(), r(1.0, 5)),
            ("a".into(), r(1.0, 5)),
            ("c".into(), r(0.0, 900)),
            ("d".into(), r(2.0, 1)),
        ]));
        let keys: Vec<_> = got.iter().map(|x| x.key.as_str()).collect();
        assert_eq!(keys, ["d", "a", "b", "c"]);
    }

    fn rec(agent: &str, at: Time, usd: Option<f64>, i: u64) -> Rec {
        Rec { id: format!("{agent}{at}"), thread: "t".into(), project: None, agent: agent.into(), model: None, at, i, o: 0, cr: 0, cw: 0, usd, session: None }
    }

    /// r24-usage: 24 hours by the hour, every instance folded into its agent, costliest first, the edges as
    /// `recent.day` counts them (after `now - 24 h`, up to `now`).
    #[test]
    fn the_last_24_hours_by_the_hour_and_by_agent_kind() {
        let now: Time = 1_800_000_000_000 + 30 * 60_000; // half past an hour
        let start = (now - DAY).div_euclid(HOUR) * HOUR;
        let recs = vec![
            rec("claude", now - DAY, Some(9.0), 1),            // exactly 24 h back: left out, as recent.day does
            rec("claude", now - DAY + 1, Some(1.0), 10),       // the first hour
            rec("claude~2", now - 3 * HOUR, Some(2.0), 20),    // folded into claude
            rec("claude~api", now - 3 * HOUR + 5, None, 5),    // folded into claude
            rec("codex", now - 10, None, 1_000),               // the last hour
            rec("opencode", now + 1, Some(5.0), 1),            // after now: left out
            rec("acp:goose", now - 2 * HOUR, None, 3),
        ];
        let h = hourly(recs.iter(), now);
        assert_eq!(h.start, start);
        assert_eq!(h.hours, 25, "half past: 24 whole hours and the two halves");
        assert_eq!(h.replies.iter().sum::<u32>(), 5);
        assert_eq!(h.replies[0], 1);
        assert_eq!(*h.replies.last().unwrap(), 1);
        let keys: Vec<_> = h.agents.iter().map(|a| a.key.as_str()).collect();
        assert_eq!(keys, ["claude", "codex", "acp:goose"], "one entry per kind, costliest first, then by tokens");
        let totals: Vec<_> = h.totals.iter().map(|t| (t.key.as_str(), t.sum.usd, t.sum.replies, tokens(&t.sum))).collect();
        assert_eq!(totals, [("claude", 3.0, 3, 35), ("codex", 0.0, 1, 1_000), ("acp:goose", 0.0, 1, 3)]);
        let claude = &h.agents[0];
        assert_eq!(claude.usd.len(), 25);
        assert_eq!(claude.usd.iter().sum::<f64>(), 3.0);
        assert_eq!(claude.tokens[((now - 3 * HOUR - start) / HOUR) as usize], 25);
        // On the hour: 24 hours, a reply at `now` in the last; nothing counted, no agents.
        let even: Time = 1_800_000_000_000 - 1_800_000_000_000 % HOUR;
        let e = hourly([rec("pi", even, None, 1)].iter(), even);
        assert_eq!((e.hours, e.agents.len(), e.replies.len()), (24, 1, 24));
        assert_eq!((e.start, e.replies[23]), (even - DAY, 1));
        assert_eq!(hourly([].iter(), even).agents.len(), 0);
    }

    /// What each agent's output says, read as the ledger counts it (the drivers' own helpers).
    #[test]
    fn each_agents_figures() {
        use crate::agents::{acp, claude, codex};
        use serde_json::json;
        // Claude Code: the context is a message's input, cache read and cache written; each result adds its tokens.
        assert_eq!(
            claude::context_used(
                &json!({"input_tokens": 10, "cache_read_input_tokens": 400, "cache_creation_input_tokens": 90, "output_tokens": 5})
            ),
            Some(500)
        );
        assert_eq!(claude::context_used(&json!({})), None);
        assert_eq!(
            claude::context_window(&json!({"a": {"contextWindow": 200000}, "b": {"contextWindow": 1000000}})),
            None
        );
        assert_eq!(claude::context_window(&json!({"one": {"contextWindow": 327681}})), Some(327681));
        let mut u = Spent::default();
        claude::add_result(
            &mut u,
            &json!({"input_tokens": 3, "output_tokens": 7, "cache_read_input_tokens": 11, "cache_creation_input_tokens": 13}),
        );
        claude::add_result(&mut u, &json!({"input_tokens": 1, "output_tokens": 1}));
        assert_eq!(
            u,
            Spent { input: Some(4), output: Some(8), cache_read: Some(11), cache_write: Some(13), cost_usd: None }
        );
        // AGENTS-15: Fable's week.
        let w = claude::usage_windows(&json!({"rateLimitType": "seven_day_overage_included", "utilization": 0.3}));
        assert_eq!((w[0].name, w[0].model.as_deref()), (UsageWindowName::Week, Some("fable")));
        // Codex: cached input kept apart from the rest; a call that says nothing adds nothing.
        let mut c = Spent::default();
        assert!(codex::add_last(&mut c, &json!({"inputTokens": 100, "cachedInputTokens": 60, "outputTokens": 9})));
        assert!(!codex::add_last(&mut c, &json!({})));
        assert_eq!(
            c,
            Spent { input: Some(40), output: Some(9), cache_read: Some(60), cache_write: None, cost_usd: None }
        );
        assert_eq!(codex::context_used(&json!({"inputTokens": 100, "outputTokens": 9})), Some(109));
        // ACP: a cost in dollars only; a prompt's usage.
        assert_eq!(acp::session_usd(&json!({"amount": 0.5, "currency": "USD"})), Some(0.5));
        assert_eq!(acp::session_usd(&json!({"amount": 0.5, "currency": "EUR"})), None);
        assert_eq!(acp::prompt_spent(&json!({})), None);
        assert_eq!(
            acp::prompt_spent(&json!({"inputTokens": 5, "outputTokens": 2, "cachedReadTokens": 1})),
            Some(Spent { input: Some(5), output: Some(2), cache_read: Some(1), cache_write: None, cost_usd: None })
        );
    }
}
