//! When a schedule runs (SCHEDULES.md, "When it runs"): this computer's time zone as a seam a test can replace, wall
//! times on it across clock changes, cron lines, and the next time after a moment. Pure arithmetic over a zone's
//! offset: no timer here.

use std::sync::Arc;

use lumen_proto::{ScheduleWhen, Time};

pub const MINUTE: i64 = 60_000;
pub const HOUR: i64 = 60 * MINUTE;
pub const DAY: i64 = 24 * HOUR;
/// How far ahead a cron line is looked through for its next time: four years and a day (a 29 February line).
const CRON_DAYS: i64 = 4 * 366 + 1;

/// A time zone: the offset of local time from UTC, in milliseconds, at a moment (Unix milliseconds). The system's
/// own, read at each moment (so a change of zone or of the rules is seen), or one a test makes.
#[derive(Clone)]
pub struct Zone(Arc<dyn Fn(Time) -> i64 + Send + Sync>);

impl Zone {
    /// This computer's zone, as the system says it at each moment.
    pub fn system() -> Zone {
        Zone(Arc::new(system_offset))
    }
    pub fn new(f: impl Fn(Time) -> i64 + Send + Sync + 'static) -> Zone {
        Zone(Arc::new(f))
    }
    /// A zone that is always `offset` ms from UTC.
    pub fn fixed(offset: i64) -> Zone {
        Zone(Arc::new(move |_| offset))
    }
    pub fn offset(&self, t: Time) -> i64 {
        (self.0)(t)
    }
    /// The local day (days since 1970-01-01 on the local calendar) that `t` falls on.
    pub fn day(&self, t: Time) -> i64 {
        (t + self.offset(t)).div_euclid(DAY)
    }
    /// The moment a local wall time (milliseconds since 1970-01-01 00:00 on the local calendar) happens. A time the
    /// clock skips (the night it goes forward) happens as far after the jump as it was into the gap; a time the clock
    /// passes twice (the night it goes back) happens the first time.
    pub fn moment(&self, wall: i64) -> Time {
        let before = self.offset(wall - DAY);
        let after = self.offset(wall + DAY);
        let (a, b) = (wall - before, wall - after);
        let real = |t: Time| t + self.offset(t) == wall;
        match (real(a), real(b)) {
            (true, true) => a.min(b),
            (true, false) => a,
            (false, true) => b,
            (false, false) => a,
        }
    }
    /// The moment local midnight of a local day happens.
    pub fn day_start(&self, day: i64) -> Time {
        self.moment(day * DAY)
    }
}

impl Default for Zone {
    fn default() -> Self {
        Zone::system()
    }
}

impl std::fmt::Debug for Zone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Zone")
    }
}

#[cfg(unix)]
fn system_offset(t: Time) -> i64 {
    let secs: libc::time_t = t.div_euclid(1000) as libc::time_t;
    // SAFETY: localtime_r writes only into `tm`, which lives on this stack; both pointers are valid.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let r = unsafe { libc::localtime_r(&secs, &mut tm) };
    if r.is_null() {
        return 0;
    }
    tm.tm_gmtoff as i64 * 1000
}

#[cfg(windows)]
fn system_offset(t: Time) -> i64 {
    use windows_sys::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime},
    };
    // FILETIME counts 100 ns from 1601-01-01; Unix time starts 11,644,473,600 s later. Whole seconds only.
    let Some(ticks) = t.div_euclid(1000).checked_add(11_644_473_600).and_then(|s| s.checked_mul(10_000_000)) else {
        return 0;
    };
    let Ok(ticks) = u64::try_from(ticks) else { return 0 };
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    let mut back = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    // SAFETY: each pointer is to a value on this stack of the type the call names; a null zone is the current one.
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc) == 0
            || SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0
            || SystemTimeToFileTime(&local, &mut back) == 0
        {
            return 0;
        }
    }
    let local_ticks = ((back.dwHighDateTime as u64) << 32) | back.dwLowDateTime as u64;
    (local_ticks as i64 - ticks as i64) / 10_000
}

#[cfg(not(any(unix, windows)))]
fn system_offset(_t: Time) -> i64 {
    0
}

/// The calendar date of a day number: (year, month 1 to 12, day 1 to 31). Howard Hinnant's algorithm.
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// The day number of a calendar date.
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The weekday of a day number, 0 Sunday to 6 Saturday.
pub fn weekday(days: i64) -> u32 {
    (days + 4).rem_euclid(7) as u32
}

/// Which minutes, hours, days, months and weekdays match: a cron line, or a daily schedule made into one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Matcher {
    minutes: u64,
    hours: u32,
    /// Bits 1 to 31.
    dom: u32,
    /// Bits 1 to 12.
    months: u16,
    /// Bits 0 (Sunday) to 6.
    dow: u8,
    dom_any: bool,
    dow_any: bool,
}

impl Matcher {
    fn day(&self, days: i64) -> bool {
        let (_, m, d) = civil(days);
        if self.months & (1 << m) == 0 {
            return false;
        }
        let dom = self.dom & (1 << d) != 0;
        let dow = self.dow & (1 << weekday(days)) != 0;
        match (self.dom_any, self.dow_any) {
            (true, true) => true,
            (false, true) => dom,
            (true, false) => dow,
            // As in cron: both restricted, either one.
            (false, false) => dom || dow,
        }
    }

    /// The first matching moment after `after`, looking `days` local days ahead.
    fn next(&self, after: Time, zone: &Zone, days: i64) -> Option<Time> {
        let first = zone.day(after);
        for d in first..first + days {
            if !self.day(d) {
                continue;
            }
            // Within a day the moments rise with the wall time, except where a gap moves its times on by the gap:
            // the smallest one after `after` is kept, looking at most three hours past the first found.
            let mut best: Option<(Time, i64)> = None;
            'day: for h in 0..24 {
                if self.hours & (1 << h) == 0 {
                    continue;
                }
                for m in 0..60 {
                    if self.minutes & (1 << m) == 0 {
                        continue;
                    }
                    let wall = d * DAY + h * HOUR + m * MINUTE;
                    if let Some((_, w0)) = best
                        && wall > w0 + 3 * HOUR
                    {
                        break 'day;
                    }
                    let t = zone.moment(wall);
                    if t > after && best.is_none_or(|(b, _)| t < b) {
                        best = Some((t, best.map_or(wall, |(_, w)| w)));
                    }
                }
            }
            if let Some((t, _)) = best {
                return Some(t);
            }
        }
        None
    }
}

/// Reads `HH:MM` (00:00 to 23:59).
pub fn parse_time(s: &str) -> Result<(u32, u32), String> {
    let bad = || format!("“{s}” is not a time: write it as 09:00");
    let (h, m) = s.split_once(':').ok_or_else(bad)?;
    if h.is_empty() || h.len() > 2 || m.len() != 2 {
        return Err(bad());
    }
    let h: u32 = h.parse().map_err(|_| bad())?;
    let m: u32 = m.parse().map_err(|_| bad())?;
    if h > 23 || m > 59 {
        return Err(bad());
    }
    Ok((h, m))
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const DAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

/// One field's values as bits, `lo` to `hi`. Names are for months and weekdays (their first value is `lo`).
fn field(s: &str, lo: u32, hi: u32, names: &[&str], what: &str) -> Result<u64, String> {
    let bad = |why: &str| format!("the {what} field “{s}”: {why}");
    let num = |x: &str| -> Result<u32, String> {
        let l = x.to_ascii_lowercase();
        if let Some(i) = names.iter().position(|n| *n == l) {
            return Ok(lo + i as u32);
        }
        let n: u32 = x.parse().map_err(|_| bad(&format!("“{x}” is not a number")))?;
        if n < lo || n > hi {
            return Err(bad(&format!("{n} is not {lo} to {hi}")));
        }
        Ok(n)
    };
    if s.is_empty() {
        return Err(bad("it is empty"));
    }
    let mut bits = 0u64;
    for item in s.split(',') {
        let (range, step) = match item.split_once('/') {
            Some((r, st)) => {
                let n: u32 = st.parse().map_err(|_| bad(&format!("the step “{st}” is not a number")))?;
                if n == 0 || n > hi {
                    return Err(bad("a step is 1 or more"));
                }
                (r, n)
            }
            None => (item, 1),
        };
        let (a, b) = if range == "*" {
            (lo, hi)
        } else if let Some((a, b)) = range.split_once('-') {
            let (a, b) = (num(a)?, num(b)?);
            if a > b {
                return Err(bad(&format!("the range {a}-{b} runs backwards")));
            }
            (a, b)
        } else {
            let a = num(range)?;
            // "5/15": from 5 to the end, as cron reads it.
            (a, if step > 1 { hi } else { a })
        };
        let mut v = a;
        while v <= b {
            bits |= 1 << v;
            v += step;
        }
    }
    Ok(bits)
}

/// Reads a five-field cron line.
pub fn parse_cron(line: &str) -> Result<Matcher, String> {
    let f: Vec<&str> = line.split_whitespace().collect();
    if f.len() != 5 {
        return Err(format!(
            "a cron line has five fields (minute, hour, day of the month, month, day of the week); this one has {}",
            f.len()
        ));
    }
    let minutes = field(f[0], 0, 59, &[], "minute")?;
    let hours = field(f[1], 0, 23, &[], "hour")? as u32;
    let dom = field(f[2], 1, 31, &[], "day of the month")? as u32;
    let months = field(f[3], 1, 12, &MONTHS, "month")? as u16;
    let mut dow = field(f[4], 0, 7, &DAYS, "day of the week")?;
    if dow & (1 << 7) != 0 {
        dow = (dow & 0x7f) | 1;
    }
    Ok(Matcher {
        minutes,
        hours,
        dom,
        months,
        dow: dow as u8,
        dom_any: f[2].starts_with('*'),
        dow_any: f[4].starts_with('*'),
    })
}

fn daily(time: &str, days: &[u8]) -> Result<Matcher, String> {
    let (h, m) = parse_time(time)?;
    if days.iter().any(|d| *d > 6) {
        return Err("a day of the week is 0 (Sunday) to 6".into());
    }
    let dow = if days.is_empty() { 0x7f } else { days.iter().fold(0u8, |b, d| b | (1 << d)) };
    Ok(Matcher {
        minutes: 1 << m,
        hours: 1 << h,
        dom: u32::MAX,
        months: u16::MAX,
        dow,
        dom_any: true,
        dow_any: days.is_empty(),
    })
}

/// Whether a `when` can be kept: its fields are valid and it has a time after `now`. The words say what is wrong.
pub fn check(when: &ScheduleWhen, now: Time, zone: &Zone) -> Result<(), String> {
    match when {
        ScheduleWhen::Once { at } if *at <= now => Err("that time has passed".into()),
        ScheduleWhen::Once { at } if *at > now + 366 * DAY => Err("a time is at most a year ahead".into()),
        ScheduleWhen::Once { .. } => Ok(()),
        ScheduleWhen::Daily { time, days } => daily(time, days).map(|_| ()),
        ScheduleWhen::Hours { every, .. } if !(1..=lumen_proto::SCHEDULE_HOURS_MOST).contains(every) => {
            Err(format!("every 1 to {} hours", lumen_proto::SCHEDULE_HOURS_MOST))
        }
        ScheduleWhen::Hours { .. } => Ok(()),
        ScheduleWhen::Cron { line } => {
            let m = parse_cron(line)?;
            match m.next(now, zone, CRON_DAYS) {
                Some(_) => Ok(()),
                None => Err("this line never runs".into()),
            }
        }
        // CHANNELS.md: started by its webhook, never by a time.
        ScheduleWhen::Hook | ScheduleWhen::Ci => Ok(()),
        ScheduleWhen::Unknown => Err("not a kind of time this engine knows".into()),
    }
}

/// The first time after `after` that `when` runs; `None` when it never runs again.
pub fn next_after(when: &ScheduleWhen, after: Time, zone: &Zone) -> Option<Time> {
    match when {
        ScheduleWhen::Once { at } => (*at > after).then_some(*at),
        ScheduleWhen::Daily { time, days } => daily(time, days).ok()?.next(after, zone, 9),
        ScheduleWhen::Hours { every, from } => {
            let step = i64::from(*every).max(1) * HOUR;
            if *from > after {
                return Some(*from);
            }
            Some(from + ((after - from) / step + 1) * step)
        }
        ScheduleWhen::Cron { line } => parse_cron(line).ok()?.next(after, zone, CRON_DAYS),
        ScheduleWhen::Hook | ScheduleWhen::Ci | ScheduleWhen::Unknown => None,
    }
}

/// A sorted copy of a daily schedule's days without repeats (0 to 6 checked by [`check`]).
pub fn tidy(when: ScheduleWhen) -> ScheduleWhen {
    match when {
        ScheduleWhen::Daily { time, mut days } => {
            days.sort_unstable();
            days.dedup();
            if days.len() == 7 {
                days.clear();
            }
            ScheduleWhen::Daily { time, days }
        }
        ScheduleWhen::Cron { line } => {
            ScheduleWhen::Cron { line: line.split_whitespace().collect::<Vec<_>>().join(" ") }
        }
        w => w,
    }
}

/// "24 Nov": the local day of `t`, for a run's thread title.
pub fn short_date(t: Time, zone: &Zone) -> String {
    let (_, m, d) = civil(zone.day(t));
    const NAMES: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{d} {}", NAMES[(m - 1) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-11-23 00:00 UTC, a Monday.
    const MON: Time = 1_795_392_000_000;

    #[test]
    fn calendar() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(days_from_civil(2026, 11, 23) * DAY, MON);
        assert_eq!(weekday(MON / DAY), 1);
        assert_eq!(civil(days_from_civil(2028, 2, 29)), (2028, 2, 29));
    }

    #[test]
    fn cron_fields() {
        assert!(parse_cron("0 9 * * 1-5").is_ok());
        assert!(parse_cron("*/15 * * * *").is_ok());
        assert!(parse_cron("0 9 * jan,jul MON-fri").is_ok());
        assert!(parse_cron("0 9 * *").unwrap_err().contains("five fields"));
        assert!(parse_cron("60 9 * * *").unwrap_err().contains("0 to 59"));
        assert!(parse_cron("0 9 5-1 * *").unwrap_err().contains("backwards"));
        assert!(parse_cron("0 9 * * */0").is_err());
        let z = Zone::fixed(0);
        assert_eq!(
            check(&ScheduleWhen::Cron { line: "0 0 30 2 *".into() }, MON, &z).unwrap_err(),
            "this line never runs"
        );
        // 29 February: within four years.
        assert!(check(&ScheduleWhen::Cron { line: "0 0 29 2 *".into() }, MON, &z).is_ok());
        // 7 is Sunday too.
        assert_eq!(parse_cron("0 0 * * 7").unwrap(), parse_cron("0 0 * * 0").unwrap());
    }

    #[test]
    fn either_day_field_as_cron() {
        let z = Zone::fixed(0);
        // The 1st of a month or a Friday: from Monday 23 November, Friday 27th comes first.
        let n = next_after(&ScheduleWhen::Cron { line: "0 0 1 * 5".into() }, MON, &z).unwrap();
        assert_eq!(n, MON + 4 * DAY);
    }
}
