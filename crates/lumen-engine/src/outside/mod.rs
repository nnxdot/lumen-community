//! Agent usage outside Lumen. Start indexing on launch and serve the last
//! snapshot immediately while changed histories refresh in the background.
//! The private file index stays on this computer. Linked computers exchange
//! usage counters, with opaque fingerprints for matching mirrored sessions.
//!
//! Sessions Lumen ran are left out: a thread's agent session (from its import's time on, for a thread imported from
//! the agent's own history) and every session a counted reply ran in, from about the first such reply. The use is
//! counted by hour, so a session's hour in which Lumen ran it is left out whole.

pub mod price;
pub mod read;

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicI64, Ordering},
    },
};

use lumen_proto::*;

use crate::{
    engine::{Engine, State},
    import::Places,
    schedules::when::DAY,
};
use read::{Bucket, HOUR, Sum};

/// A read starts at most this often, however often Spending asks.
pub const AGAIN: Time = 60_000;

/// What the last read found.
#[derive(Clone, Default)]
pub struct Snap {
    pub buckets: Arc<Vec<Bucket>>,
    pub sources: Vec<OutsideSource>,
    pub read_at: Option<Time>,
    /// Unchanged scans must not make every linked computer download the history again.
    pub revision: Option<Time>,
}

/// The reading, kept in the ledger: its book (locked by the read alone), what it last found, whether one is going and
/// when the last started.
#[derive(Default)]
pub struct OutsideRt {
    book: Arc<Mutex<read::Book>>,
    snap: Arc<Mutex<Snap>>,
    reading: Arc<AtomicBool>,
    started: AtomicI64,
}

impl OutsideRt {
    pub fn snap(&self) -> Snap {
        self.snap.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn reading(&self) -> bool {
        self.reading.load(Ordering::SeqCst)
    }

    /// Notify local views as soon as the index is available. Notify peers
    /// only after the scan has verified the new generation.
    pub fn ask(&self, now: Time, at: Places, scratch: PathBuf, done: impl Fn(bool) + Send + 'static) -> bool {
        let last = self.started.load(Ordering::SeqCst);
        if last != 0 && now >= last && now - last < AGAIN {
            return false;
        }
        if self.reading.swap(true, Ordering::SeqCst) {
            return false;
        }
        self.started.store(now, Ordering::SeqCst);
        let (book, snap, reading) = (self.book.clone(), self.snap.clone(), self.reading.clone());
        let go = std::thread::Builder::new().name("lumen-outside-use".into()).spawn(move || {
            let first = snap.lock().map(|s| s.read_at.is_none()).unwrap_or(true);
            let index = scratch.with_file_name("outside-index-v1.json");
            let mut changed = first;
            if let Ok(mut b) = book.lock() {
                let snapshot = |book: &read::Book| {
                    let mut buckets = book.buckets();
                    buckets.retain(|x| x.hour >= now - 91 * DAY);
                    for x in &mut buckets {
                        x.session = crate::set::spending::fingerprint(&x.session);
                    }
                    Arc::new(buckets)
                };
                let restored = first && b.restore(&index, &at);
                if restored {
                    let cached = snapshot(&b);
                    if let Ok(mut s) = snap.lock() {
                        s.buckets = cached;
                    }
                    // Never hold the snapshot lock while waking an app.
                    done(false);
                }
                let (updated, sources) = read::read_all(&mut b, &at, &scratch);
                changed |= updated;
                let buckets = (updated || (first && !restored)).then(|| snapshot(&b));
                if let Ok(mut s) = snap.lock() {
                    s.read_at = Some(crate::util::now_ms());
                    s.sources = sources;
                    if let Some(buckets) = buckets {
                        s.buckets = buckets;
                    }
                    if changed {
                        s.revision = s.read_at;
                    }
                }
                if updated {
                    b.save(&index, &at);
                }
            }
            reading.store(false, Ordering::SeqCst);
            done(changed);
        });
        if go.is_err() {
            self.reading.store(false, Ordering::SeqCst);
            return false;
        }
        true
    }
}

/// The sessions Lumen ran, each with when Lumen's use of it starts (before then it was the agent's own).
pub(crate) fn lumen_sessions(st: &State) -> HashMap<String, Time> {
    let mut out: HashMap<String, Time> = HashMap::new();
    let mut keep = |s: &str, from: Time| {
        if s.is_empty() {
            return;
        }
        let e = out.entry(s.to_string()).or_insert(from);
        *e = (*e).min(from);
    };
    for t in st.threads.values() {
        if let Some(s) = t.rec.session.as_deref() {
            keep(s, t.rec.shell.imported.as_ref().map_or(Time::MIN, |i| i.at));
        }
    }
    // A thread deleted since: the sessions its counted replies ran in, from an hour before the first (a reply is
    // counted as it ends).
    for r in &st.ledger.recs {
        if let Some(s) = r.session.as_deref() {
            keep(s, r.at - HOUR);
        }
    }
    out.into_iter().map(|(id, from)| (crate::set::spending::fingerprint(&id), from)).collect()
}

/// A model's row: its id without a provider's prefix or a date at its end, so one model written two ways
/// (`claude-sonnet-4-5-20250929` by Claude Code, `anthropic/claude-sonnet-4-5` by OpenCode) is one row.
pub fn model_key(m: &str) -> String {
    let m = m.rsplit('/').next().unwrap_or(m);
    match m.rsplit_once('-') {
        Some((head, tail)) if tail.len() == 8 && tail.bytes().all(|b| b.is_ascii_digit()) => head.to_string(),
        _ => m.to_string(),
    }
}

fn cents(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

fn outside_sum(s: &Sum) -> OutsideSum {
    OutsideSum {
        sum: SpendSum {
            usd: cents(s.usd),
            replies: s.n,
            priced: s.priced,
            input: s.i,
            output: s.o,
            cache_read: s.cr,
            cache_write: s.cw,
        },
        worked: cents(s.worked),
        unpriced: s.unpriced,
    }
}

/// Rows costliest first (reported dollars only), then by tokens, then by key.
fn rows(m: HashMap<String, Sum>) -> Vec<OutsideRow> {
    let mut v: Vec<(String, Sum)> = m.into_iter().collect();
    v.sort_by(|a, b| {
        b.1.usd
            .total_cmp(&a.1.usd)
            .then_with(|| b.1.tokens().cmp(&a.1.tokens()))
            .then_with(|| a.0.cmp(&b.0))
    });
    v.into_iter().map(|(key, s)| OutsideRow { key, sum: outside_sum(&s) }).collect()
}

#[derive(Default)]
struct RangeSums {
    sum: Sum,
    agents: HashMap<String, Sum>,
    models: HashMap<String, Sum>,
}

impl RangeSums {
    fn add(&mut self, b: &Bucket) {
        self.sum.add(&b.sum);
        self.agents.entry(b.agent.to_string()).or_default().add(&b.sum);
        self.models.entry(model_key(&b.model)).or_default().add(&b.sum);
    }

    fn done(self) -> OutsideRange {
        OutsideRange { sum: outside_sum(&self.sum), agents: rows(self.agents), models: rows(self.models) }
    }
}

/// The calendar a report is laid out on: the month's start and end, and the zone's day of a time and a day's start.
pub(crate) struct Cal<'a> {
    pub month: (Time, Time),
    pub day: &'a dyn Fn(Time) -> i64,
    pub day_start: &'a dyn Fn(i64) -> Time,
}

/// `SpendReport.outside` from what was read, leaving out Lumen's own sessions.
pub(crate) fn report(snap: &Snap, reading: bool, lumen: &HashMap<String, Time>, now: Time, cal: &Cal) -> SpendOutside {
    report_rows(snap, reading, lumen, now, cal, snap.buckets.iter())
}

pub(crate) fn outside_only(b: &Bucket, lumen: &HashMap<String, Time>, now: Time) -> bool {
    b.hour <= now && lumen.get(&b.session).is_none_or(|from| b.hour + HOUR <= *from)
}

fn report_rows<'a>(
    snap: &Snap,
    reading: bool,
    lumen: &HashMap<String, Time>,
    now: Time,
    cal: &Cal,
    buckets: impl Iterator<Item = &'a Bucket>,
) -> SpendOutside {
    let (mut month, mut day, mut d30, mut d90) =
        (RangeSums::default(), RangeSums::default(), RangeSums::default(), RangeSums::default());
    // The last 90 days on the calendar, by agent; the last 24 hours by the hour.
    let today = (cal.day)(now);
    let n90 = SPEND_DAILY_DAYS;
    let first90 = today - (n90 as i64 - 1);
    let start90 = (cal.day_start)(first90);
    let mut daily: HashMap<&'static str, (Vec<f64>, Vec<u64>, Sum)> = HashMap::new();
    let mut replies90 = vec![0u32; n90];
    let from24 = now - DAY;
    let start24 = from24.div_euclid(HOUR) * HOUR;
    let n24 = ((now - start24 + HOUR - 1).div_euclid(HOUR)).clamp(1, SPEND_HOURLY_HOURS as i64 + 1) as usize;
    let mut hourly: HashMap<&'static str, (Vec<f64>, Vec<u64>, Sum)> = HashMap::new();
    let mut replies24 = vec![0u32; n24];
    for b in buckets.filter(|b| outside_only(b, lumen, now)) {
        // Legacy peer buckets may include imputed costs. Keep measured tokens
        // and reported USD only, for totals, ordering, daily and hourly charts.
        let mut measured;
        let b = if b.sum.worked != 0.0 {
            measured = b.clone();
            measured.sum.reported_only();
            &measured
        } else { b };
        // An hour counts in a range it ends in or reaches into.
        let end = b.hour + HOUR;
        if b.hour >= cal.month.0 && b.hour < cal.month.1 {
            month.add(b);
        }
        if end > now - 90 * DAY {
            d90.add(b);
            if end > now - 30 * DAY {
                d30.add(b);
            }
            if end > from24 {
                day.add(b);
                let h = ((b.hour - start24).max(0).div_euclid(HOUR) as usize).min(n24 - 1);
                replies24[h] += b.sum.n;
                let e = hourly.entry(b.agent).or_insert_with(|| (vec![0.0; n24], vec![0; n24], Sum::default()));
                e.0[h] += b.sum.usd;
                e.1[h] += b.sum.tokens();
                e.2.add(&b.sum);
            }
        }
        if b.hour >= start90 {
            let d = ((cal.day)(b.hour) - first90) as usize;
            if d < n90 {
                replies90[d] += b.sum.n;
                let e = daily.entry(b.agent).or_insert_with(|| (vec![0.0; n90], vec![0; n90], Sum::default()));
                e.0[d] += b.sum.usd;
                e.1[d] += b.sum.tokens();
                e.2.add(&b.sum);
            }
        }
    }
    let series = |m: HashMap<&'static str, (Vec<f64>, Vec<u64>, Sum)>| -> (Vec<SpendSeries>, Vec<SpendRow>) {
        let mut v: Vec<_> = m.into_iter().collect();
        v.sort_by(|a, b| {
            b.1.2.usd
                .total_cmp(&a.1.2.usd)
                .then_with(|| b.1.2.tokens().cmp(&a.1.2.tokens()))
                .then_with(|| a.0.cmp(b.0))
        });
        let mut out = vec![];
        let mut totals = vec![];
        for (key, (usd, tokens, sum)) in v {
            out.push(SpendSeries { key: key.to_string(), usd: usd.into_iter().map(cents).collect(), tokens });
            let mut s = outside_sum(&sum).sum;
            s.usd = cents(sum.usd);
            totals.push(SpendRow { key: key.to_string(), sum: s });
        }
        (out, totals)
    };
    let (daily, _) = series(daily);
    let (hours, totals) = series(hourly);
    SpendOutside {
        on: true,
        reading,
        read_at: snap.read_at,
        sources: snap.sources.clone(),
        month: month.done(),
        day: day.done(),
        days30: d30.done(),
        days90: d90.done(),
        daily: SpendDaily { start: start90, days: n90 as u32, agents: daily, replies: replies90 },
        hourly: SpendHourly { start: start24, hours: n24 as u32, agents: hours, totals, replies: replies24 },
    }
}

impl Engine {
    /// Where the histories are read: a test's home where one is set; none for an engine of stand-ins (tests and the
    /// checks never read the person's own); otherwise the person's home.
    pub(crate) fn outside_places(&self) -> Option<Places> {
        match &self.import_home {
            Some(h) => Places::of(Some(h.clone())),
            None if self.agent_registry_standins_only => None,
            None => Places::of(None),
        }
    }

    pub(crate) fn warm_outside(self: &Arc<Self>, st: &State) {
        if st.ledger.outside_off {
            return;
        }
        let Some(at) = self.outside_places() else { return };
        let engine = Arc::downgrade(self);
        st.ledger.outside.ask(self.clock.now(), at, self.home().join("import-copies"), move |changed| {
            if let Some(e) = engine.upgrade() {
                let mut st = e.lock();
                if changed {
                    st.emit(Event::Spend(SpendEvent { thread_id: None, crossed: None }));
                } else {
                    crate::set::spending::notify(&mut st);
                }
            }
        });
    }

    /// `SpendReport.outside`, and a read started when one is due. `None` where there is nothing to read from.
    pub(crate) fn outside_report(self: &Arc<Self>, st: &State, now: Time, cal: &Cal) -> Option<SpendOutside> {
        if st.ledger.outside_off {
            return Some(SpendOutside { on: false, ..Default::default() });
        }
        if self.outside_places().is_none() && st.set.peers.values().all(|p| p.spending.buckets.is_empty()) {
            return None;
        }
        self.warm_outside(st);
        let rt = &st.ledger.outside;
        let snap = rt.snap();
        if st.set.peers.is_empty() {
            return Some(report(&snap, rt.reading(), &lumen_sessions(st), now, cal));
        }
        let (lumen, rows) = spending_rows(st, &snap);
        Some(report_rows(&snap, rt.reading(), &lumen, now, cal, rows))
    }
}

/// Spending and Profiles must agree about mirrored sessions and imported replies.
pub(crate) fn spending_rows<'a>(
    st: &'a State, snap: &'a Snap,
) -> (HashMap<String, Time>, impl Iterator<Item = &'a Bucket>) {
    let mut lumen = lumen_sessions(st);
    // A session may also be present in a synchronized history folder.
    // Compare opaque identifiers across computers, never raw session ids.
    let mut machines = vec![(st.set.me.as_str(), snap.buckets.as_slice())];
    for (machine, peer) in &st.set.peers {
        for r in &peer.spending.recs {
            if let Some(id) = &r.session {
                let from = r.at - HOUR;
                let start = lumen.entry(id.clone()).or_insert(from);
                *start = (*start).min(from);
            }
        }
        machines.push((machine, &peer.spending.buckets));
    }
    // Stable order gives all devices the same owner for mirrored sessions.
    machines.sort_unstable_by_key(|m| m.0);
    let mut seen = HashMap::new();
    let rows =
        machines.into_iter().flat_map(|(id, rows)| rows.iter().map(move |b| (id, b))).filter_map(move |(id, b)| {
            let key = (b.agent, b.hour, b.model.as_str(), b.session.as_str());
            (b.session.is_empty() || *seen.entry(key).or_insert(id) == id).then_some(b)
        });
    (lumen, rows)
}

#[cfg(test)]
mod tests;
