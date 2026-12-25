//! The counters behind the limits: a bucket of new connections and a meter of bytes. Both are worked out when
//! used, so they hold no timer.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

const DAY: Duration = Duration::from_secs(24 * 3600);

/// A token bucket: `per_minute` new connections a minute, at most `per_minute` at once.
#[derive(Debug)]
pub struct Bucket {
    tokens: f64,
    last: Instant,
}

impl Bucket {
    pub fn new(per_minute: u32, now: Instant) -> Bucket {
        Bucket { tokens: per_minute as f64, last: now }
    }

    fn refill(&mut self, per_minute: u32, now: Instant) {
        let cap = per_minute as f64;
        self.tokens = (self.tokens + now.duration_since(self.last).as_secs_f64() * cap / 60.0).min(cap);
        self.last = now;
    }

    /// Takes one. False when there is none left.
    pub fn take(&mut self, per_minute: u32, now: Instant) -> bool {
        if per_minute == 0 {
            return true;
        }
        self.refill(per_minute, now);
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }

    /// True when it is full again, so forgetting it changes nothing.
    pub fn full(&self, per_minute: u32, now: Instant) -> bool {
        let elapsed = now.duration_since(self.last).as_secs_f64();
        self.tokens + elapsed * per_minute as f64 / 60.0 >= per_minute as f64
    }
}

#[derive(Debug)]
struct MeterState {
    /// Bytes that may pass now; below zero, a debt to wait out.
    tokens: f64,
    last: Instant,
    day_start: Instant,
    day_bytes: u64,
}

/// Bytes through one host's streams: a pace per second and a cap per day.
#[derive(Debug)]
pub struct Meter {
    per_second: u64,
    per_day: u64,
    state: Mutex<MeterState>,
}

/// Over the day's bytes.
#[derive(Debug, PartialEq, Eq)]
pub struct DaySpent;

impl Meter {
    pub fn new(per_second: u64, per_day: u64, now: Instant) -> Meter {
        Meter {
            per_second,
            per_day,
            state: Mutex::new(MeterState { tokens: per_second as f64, last: now, day_start: now, day_bytes: 0 }),
        }
    }

    /// Counts `n` bytes. Returns how long to wait before passing them on, to keep the pace; `DaySpent` once the
    /// day's bytes are passed.
    pub fn take(&self, n: usize, now: Instant) -> Result<Duration, DaySpent> {
        let mut s = self.state.lock().unwrap();
        if now.duration_since(s.day_start) >= DAY {
            s.day_start = now;
            s.day_bytes = 0;
        }
        s.day_bytes += n as u64;
        if self.per_day > 0 && s.day_bytes > self.per_day {
            return Err(DaySpent);
        }
        if self.per_second == 0 {
            return Ok(Duration::ZERO);
        }
        let rate = self.per_second as f64;
        s.tokens = (s.tokens + now.duration_since(s.last).as_secs_f64() * rate).min(rate);
        s.last = now;
        s.tokens -= n as f64;
        Ok(if s.tokens < 0.0 { Duration::from_secs_f64(-s.tokens / rate) } else { Duration::ZERO })
    }

    /// True when the day's bytes are all used.
    pub fn day_spent(&self, now: Instant) -> bool {
        let s = self.state.lock().unwrap();
        self.per_day > 0 && now.duration_since(s.day_start) < DAY && s.day_bytes >= self.per_day
    }

    /// True when nothing has been counted in the current day, so forgetting it changes nothing.
    pub fn unused(&self, now: Instant) -> bool {
        let s = self.state.lock().unwrap();
        s.day_bytes == 0 || now.duration_since(s.day_start) >= DAY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bucket_gives_its_minute_then_refills() {
        let t = Instant::now();
        let mut b = Bucket::new(20, t);
        assert!((0..20).all(|_| b.take(20, t)));
        assert!(!b.take(20, t));
        assert!(b.take(20, t + Duration::from_secs(3)), "one back every 3 s");
        assert!(!b.full(20, t + Duration::from_secs(3)));
        assert!(b.full(20, t + Duration::from_secs(64)));
    }

    #[test]
    fn a_meter_paces_and_caps() {
        let t = Instant::now();
        let m = Meter::new(1000, 5000, t);
        assert_eq!(m.take(1000, t), Ok(Duration::ZERO));
        assert_eq!(m.take(500, t), Ok(Duration::from_millis(500)));
        assert_eq!(m.take(500, t + Duration::from_secs(2)), Ok(Duration::ZERO));
        assert!(!m.day_spent(t));
        assert_eq!(m.take(3000, t + Duration::from_secs(9)), Ok(Duration::from_secs(2)), "a second's worth at most");
        assert!(m.day_spent(t + Duration::from_secs(9)));
        assert_eq!(m.take(1, t + Duration::from_secs(10)), Err(DaySpent));
        assert!(!m.day_spent(t + DAY) && m.unused(t + DAY));
        assert_eq!(m.take(10, t + DAY), Ok(Duration::ZERO));
    }
}
