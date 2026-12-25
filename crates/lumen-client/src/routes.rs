//! r24-tailscale (docs/TAILSCALE.md): which of a computer's routes to use, the way T3 Code chooses.
//!
//! - **Fastest** (the default): every direct route (the same network, Tailscale, one she added) is tried at once, each
//!   for [`CHECK`] at most, TLS included. They share one head start, [`HEAD_START`]: the first in her order that has
//!   answered when it ends wins (sooner, when every route before it has already failed). None in time: the relay is
//!   tried at once beside them, and the first of the two to answer wins. A connection through the relay is told to
//!   look again soon ([`Won::relay`]), so it moves to a direct route that answers later.
//! - **Saved**: each route in her order, waiting for each one's check, then the relay. Slower to fall back to the
//!   relay, but her order always wins.
//!
//! The kind of a route (network, Tailscale) is read from its host alone ([`kind_of`]). An answer from a Tailscale
//! address while this side's own Tailscale is known to be off is not called Tailscale ([`kind_in_use`]): a stopped
//! Tailscale keeps the addresses it had, and another VPN uses the same range. The engine's key still proves which
//! computer answered, whatever the route.

use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    net::IpAddr,
    time::Duration,
};

use futures_util::{StreamExt, stream::FuturesUnordered};
use lumen_proto::{ROUTE_CHECK_MS, ROUTE_HEAD_START_MS, RouteKind, RouteOrder};

/// The direct routes' shared head start.
pub const HEAD_START: Duration = Duration::from_millis(ROUTE_HEAD_START_MS);
/// How long one direct route may take, TLS included.
pub const CHECK: Duration = Duration::from_millis(ROUTE_CHECK_MS);

/// A route that did not answer within its check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimedOut;

impl From<TimedOut> for String {
    fn from(_: TimedOut) -> String {
        "no answer in time".into()
    }
}

impl From<TimedOut> for crate::Error {
    fn from(_: TimedOut) -> crate::Error {
        crate::Error::Connection("no answer in time".into())
    }
}

/// The connection that won, and how.
#[derive(Debug)]
pub struct Won<T> {
    pub conn: T,
    /// The direct route's index; `None` through the relay.
    pub index: Option<usize>,
    /// It answered after the head start (the relay was tried beside it).
    pub late: bool,
}

impl<T> Won<T> {
    /// Through the relay: look for a direct route again soon.
    pub fn relay(&self) -> bool {
        self.index.is_none()
    }
}

/// The times a race keeps (tests shorten them).
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    pub head_start: Duration,
    pub check: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Timing { head_start: HEAD_START, check: CHECK }
    }
}

/// Races a computer's routes: `direct(i)` opens direct route `i` (of `n`, in her order), `relay` the relay when there
/// is one. On failure, every route's error: `(Some(i), e)` for a direct one, `(None, e)` for the relay.
pub async fn race<T, E, D, DF, R>(
    n: usize,
    direct: D,
    relay: Option<R>,
    order: RouteOrder,
    timing: Timing,
) -> Result<Won<T>, Vec<(Option<usize>, E)>>
where
    D: Fn(usize) -> DF,
    DF: Future<Output = Result<T, E>>,
    R: Future<Output = Result<T, E>>,
    E: From<TimedOut>,
{
    let mut errs: Vec<(Option<usize>, E)> = Vec::new();
    let bounded = |i: usize| {
        let f = direct(i);
        async move {
            match tokio::time::timeout(timing.check, f).await {
                Ok(r) => (i, r),
                Err(_) => (i, Err(E::from(TimedOut))),
            }
        }
    };
    if order == RouteOrder::Saved {
        for i in 0..n {
            match bounded(i).await {
                (_, Ok(conn)) => return Ok(Won { conn, index: Some(i), late: false }),
                (_, Err(e)) => errs.push((Some(i), e)),
            }
        }
        if let Some(r) = relay {
            match r.await {
                Ok(conn) => return Ok(Won { conn, index: None, late: false }),
                Err(e) => errs.push((None, e)),
            }
        }
        return Err(errs);
    }

    let mut pending: FuturesUnordered<_> = (0..n).map(bounded).collect();
    let mut answered: BTreeMap<usize, T> = BTreeMap::new();
    let mut failed: BTreeSet<usize> = BTreeSet::new();
    // The first in order that answered, once every route before it has failed.
    let settled = |answered: &mut BTreeMap<usize, T>, failed: &BTreeSet<usize>| -> Option<(usize, T)> {
        let first = *answered.keys().next()?;
        (0..first).all(|j| failed.contains(&j)).then(|| (first, answered.remove(&first).expect("there")))
    };
    let head = tokio::time::sleep(timing.head_start);
    tokio::pin!(head);
    // Within the head start.
    loop {
        if pending.is_empty() {
            break;
        }
        tokio::select! {
            Some((i, r)) = pending.next() => {
                match r {
                    Ok(conn) => { answered.insert(i, conn); }
                    Err(e) => { failed.insert(i); errs.push((Some(i), e)); }
                }
                if let Some((i, conn)) = settled(&mut answered, &failed) {
                    return Ok(Won { conn, index: Some(i), late: false });
                }
            }
            _ = &mut head => break,
        }
    }
    if let Some((&i, _)) = answered.iter().next() {
        let conn = answered.remove(&i).expect("there");
        return Ok(Won { conn, index: Some(i), late: false });
    }
    // None in time: the relay at once, beside the direct routes still trying.
    let relay = relay.map(Box::pin);
    let mut relay = relay;
    loop {
        if pending.is_empty() && relay.is_none() {
            return Err(errs);
        }
        tokio::select! {
            Some((i, r)) = pending.next(), if !pending.is_empty() => match r {
                Ok(conn) => return Ok(Won { conn, index: Some(i), late: true }),
                Err(e) => errs.push((Some(i), e)),
            },
            r = async { relay.as_mut().expect("guarded").await }, if relay.is_some() => {
                relay = None;
                match r {
                    Ok(conn) => return Ok(Won { conn, index: None, late: false }),
                    Err(e) => errs.push((None, e)),
                }
            }
        }
    }
}

/// The host of `host:port` (an IPv6 address in brackets, or bare when it has no port).
pub fn host_of(address: &str) -> &str {
    let a = address.trim();
    if let Some(rest) = a.strip_prefix('[') {
        return rest.split(']').next().unwrap_or("");
    }
    if a.matches(':').count() > 1 {
        return a; // a bare IPv6 address
    }
    a.rsplit_once(':').map(|(h, _)| h).unwrap_or(a)
}

/// Whether an address is Tailscale's: IPv4 in 100.64.0.0/10, IPv6 in fd7a:115c:a1e0::/48.
pub fn is_tailnet_ip(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            a == 100 && (64..128).contains(&b)
        }
        IpAddr::V6(v6) => {
            let s = v6.segments();
            s[0] == 0xfd7a && s[1] == 0x115c && s[2] == 0xa1e0
        }
    }
}

/// Whether a host is a MagicDNS name (`*.ts.net`, with or without its last dot).
pub fn is_tailnet_name(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    h.ends_with(".ts.net") && h.len() > ".ts.net".len()
}

/// A route's kind by its address alone: Tailscale's range or a MagicDNS name is Tailscale; anything else is the
/// network's (an address she typed is `added` where the caller knows it).
pub fn kind_of(address: &str) -> RouteKind {
    let host = host_of(address);
    let tailnet = match host.parse::<IpAddr>() {
        Ok(ip) => is_tailnet_ip(&ip),
        Err(_) => is_tailnet_name(host),
    };
    if tailnet { RouteKind::Tailscale } else { RouteKind::Network }
}

/// The kind a route that answered is shown as. `own_tailnet`: whether this side's own Tailscale is on (`None`: not
/// known, as on a phone). A Tailscale address that answered while this side's Tailscale is off came some other way
/// (a stopped Tailscale's old address, another VPN in the same range): it is not called Tailscale.
pub fn kind_in_use(address: &str, added: bool, own_tailnet: Option<bool>) -> RouteKind {
    match kind_of(address) {
        RouteKind::Tailscale if own_tailnet == Some(false) => {
            if added {
                RouteKind::Added
            } else {
                RouteKind::Network
            }
        }
        RouteKind::Tailscale => RouteKind::Tailscale,
        _ if added => RouteKind::Added,
        k => k,
    }
}

/// Where a route of this kind goes among a computer's learned routes: the network's first, then Tailscale's, then
/// the ones she added (T3 Code's rank: nearby before tailnet before anything else).
pub fn rank(kind: RouteKind) -> u8 {
    match kind {
        RouteKind::Network => 0,
        RouteKind::Tailscale => 1,
        RouteKind::Added => 2,
        _ => 3,
    }
}

/// A computer's routes in the order they are tried: her saved order first (each one still known or added by her),
/// then the routes it says of itself that are new, each placed after the last of its kind (a new Tailscale name
/// after the Tailscale address), then the ones she added that her order leaves out.
pub fn ordered(learned: &[String], added: &[String], saved: &[String]) -> Vec<(String, RouteKind, bool)> {
    let is_added = |a: &str| added.iter().any(|x| x.eq_ignore_ascii_case(a));
    let known = |a: &str| learned.iter().any(|x| x.eq_ignore_ascii_case(a)) || is_added(a);
    let mut out: Vec<(String, RouteKind, bool)> = Vec::new();
    let has = |out: &Vec<(String, RouteKind, bool)>, a: &str| out.iter().any(|(x, ..)| x.eq_ignore_ascii_case(a));
    for a in saved {
        if known(a) && !has(&out, a) {
            let add = is_added(a);
            out.push((a.clone(), if add { RouteKind::Added } else { kind_of(a) }, add));
        }
    }
    for a in learned.iter().chain(added.iter()) {
        if has(&out, a) {
            continue;
        }
        let add = is_added(a);
        let k = if add { RouteKind::Added } else { kind_of(a) };
        let at = out.iter().rposition(|(_, ok, _)| rank(*ok) <= rank(k)).map(|p| p + 1).unwrap_or(0);
        out.insert(at.min(out.len()), (a.clone(), k, add));
    }
    out
}

/// A route she types: `host`, `host:port`, `[v6]:port` or a bare IPv6 address. The port is 47611 when she gives
/// none. `None` when it can't be one (spaces, a scheme, a path, an empty host, a port out of range).
pub fn read_route(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() || t.len() > 260 || t.contains(char::is_whitespace) || t.contains('/') || t.contains('@') {
        return None;
    }
    let port_ok = |p: &str| p.parse::<u16>().is_ok_and(|p| p > 0);
    if let Some(rest) = t.strip_prefix('[') {
        let (h, after) = rest.split_once(']')?;
        h.parse::<std::net::Ipv6Addr>().ok()?;
        return match after.strip_prefix(':') {
            Some(p) if port_ok(p) => Some(format!("[{h}]:{p}")),
            None if after.is_empty() => Some(format!("[{h}]:{}", lumen_proto::REMOTE_PORT)),
            _ => None,
        };
    }
    if t.parse::<std::net::Ipv6Addr>().is_ok() {
        return Some(format!("[{t}]:{}", lumen_proto::REMOTE_PORT));
    }
    let (host, port) = match t.rsplit_once(':') {
        Some((h, p)) if port_ok(p) => (h, p.to_string()),
        Some(_) => return None,
        None => (t, lumen_proto::REMOTE_PORT.to_string()),
    };
    let label_ok = |l: &str| {
        !l.is_empty() && l.len() <= 63 && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !l.starts_with('-')
    };
    let host = host.trim_end_matches('.');
    if host.is_empty() || !(host.parse::<std::net::Ipv4Addr>().is_ok() || host.split('.').all(label_ok)) {
        return None;
    }
    Some(format!("{}:{port}", host.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn t(head: u64, check: u64) -> Timing {
        Timing { head_start: Duration::from_millis(head), check: Duration::from_millis(check) }
    }

    /// A route that answers (Ok) or fails (Err) after `ms`.
    async fn after(ms: u64, ok: bool, name: &'static str) -> Result<&'static str, String> {
        tokio::time::sleep(Duration::from_millis(ms)).await;
        if ok { Ok(name) } else { Err(format!("{name} failed")) }
    }

    type Plan = Vec<(u64, bool, &'static str)>;
    async fn run(plan: Plan, relay: Option<(u64, bool)>, order: RouteOrder) -> Result<Won<&'static str>, Vec<(Option<usize>, String)>> {
        let p = plan.clone();
        race(
            plan.len(),
            move |i| {
                let (ms, ok, name) = p[i];
                after(ms, ok, name)
            },
            relay.map(|(ms, ok)| after(ms, ok, "relay")),
            order,
            t(500, 2_500),
        )
        .await
    }

    #[tokio::test(start_paused = true)]
    async fn the_first_in_order_that_answers_within_the_head_start_wins() {
        // Tailscale answers first, the network a little later, both within the head start: her order wins.
        let w = run(vec![(120, true, "lan"), (40, true, "tailnet")], Some((10, true)), RouteOrder::Fastest).await.unwrap();
        assert_eq!((w.conn, w.index, w.late), ("lan", Some(0), false));
    }

    #[tokio::test(start_paused = true)]
    async fn a_route_wins_at_once_when_every_route_before_it_failed() {
        let start = tokio::time::Instant::now();
        let w = run(vec![(20, false, "lan"), (40, true, "tailnet")], Some((10, true)), RouteOrder::Fastest).await.unwrap();
        assert_eq!(w.conn, "tailnet");
        assert!(start.elapsed() < Duration::from_millis(100), "it did not wait out the head start");
    }

    #[tokio::test(start_paused = true)]
    async fn none_within_the_head_start_goes_through_the_relay_at_once() {
        let start = tokio::time::Instant::now();
        // The phone left home: the network's address hangs, Tailscale is off; the relay answers in 100 ms.
        let w = run(vec![(2_400, true, "lan"), (5_000, true, "tailnet")], Some((100, true)), RouteOrder::Fastest).await.unwrap();
        assert!(w.relay(), "through the relay");
        assert!(start.elapsed() < Duration::from_millis(700), "the relay was tried at the head start's end, not after every check");
    }

    #[tokio::test(start_paused = true)]
    async fn a_direct_route_that_answers_after_the_head_start_still_beats_a_slow_relay() {
        let w = run(vec![(800, true, "tailnet")], Some((3_000, true)), RouteOrder::Fastest).await.unwrap();
        assert_eq!((w.conn, w.late), ("tailnet", true));
    }

    #[tokio::test(start_paused = true)]
    async fn a_route_is_given_its_check_and_no_more() {
        // A route that would answer at 3 s is past its 2.5 s check; with no relay the race fails, naming each.
        let e = run(vec![(3_000, true, "lan")], None, RouteOrder::Fastest).await.unwrap_err();
        assert_eq!(e, vec![(Some(0), "no answer in time".to_string())]);
    }

    #[tokio::test(start_paused = true)]
    async fn every_failure_is_said_with_its_route() {
        let e = run(vec![(10, false, "lan"), (20, false, "tailnet")], Some((30, false)), RouteOrder::Fastest).await.unwrap_err();
        assert_eq!(e.len(), 3);
        assert!(e.contains(&(None, "relay failed".to_string())));
    }

    #[tokio::test(start_paused = true)]
    async fn the_saved_order_waits_for_each_route_in_turn() {
        let tried = Arc::new(Mutex::new(Vec::new()));
        let plan: Plan = vec![(2_000, true, "first"), (10, true, "second")];
        let p = plan.clone();
        let log = tried.clone();
        let w = race(
            2,
            move |i| {
                log.lock().unwrap().push(i);
                let (ms, ok, name) = p[i];
                after(ms, ok, name)
            },
            Some(after(1, true, "relay")),
            RouteOrder::Saved,
            t(500, 2_500),
        )
        .await
        .unwrap();
        assert_eq!(w.conn, "first", "her first route, though the second and the relay were faster");
        assert_eq!(*tried.lock().unwrap(), vec![0], "the second was never started");
    }

    #[tokio::test(start_paused = true)]
    async fn the_saved_order_goes_to_the_relay_after_every_check() {
        let start = tokio::time::Instant::now();
        let w = run(vec![(9_000, true, "lan")], Some((10, true)), RouteOrder::Saved).await.unwrap();
        assert!(w.relay());
        assert!(start.elapsed() >= Duration::from_millis(2_500));
    }

    #[test]
    fn kinds_by_address() {
        assert_eq!(kind_of("192.168.1.20:47611"), RouteKind::Network);
        assert_eq!(kind_of("100.101.7.9:47611"), RouteKind::Tailscale);
        assert_eq!(kind_of("100.63.0.1:47611"), RouteKind::Network);
        assert_eq!(kind_of("100.128.0.1:47611"), RouteKind::Network);
        assert_eq!(kind_of("[fd7a:115c:a1e0::1234]:47611"), RouteKind::Tailscale);
        assert_eq!(kind_of("[fd7a:115c:a1e1::1]:47611"), RouteKind::Network);
        assert_eq!(kind_of("workpc.tail1234.ts.net:47611"), RouteKind::Tailscale);
        assert_eq!(kind_of("workpc.tail1234.ts.net.:47611"), RouteKind::Tailscale);
        assert_eq!(kind_of("ts.net:47611"), RouteKind::Network);
        assert_eq!(kind_of("workpc.local:47611"), RouteKind::Network);
    }

    #[test]
    fn a_tailnet_answer_while_tailscale_is_off_here_is_not_called_tailscale() {
        assert_eq!(kind_in_use("100.101.7.9:47611", false, Some(true)), RouteKind::Tailscale);
        assert_eq!(kind_in_use("100.101.7.9:47611", false, None), RouteKind::Tailscale);
        assert_eq!(kind_in_use("100.101.7.9:47611", false, Some(false)), RouteKind::Network);
        assert_eq!(kind_in_use("workpc.tail1.ts.net:47611", true, Some(false)), RouteKind::Added);
        assert_eq!(kind_in_use("box.example:47611", true, Some(true)), RouteKind::Added);
    }

    #[test]
    fn routes_keep_her_order_and_new_ones_go_after_their_kind() {
        let learned = vec!["192.168.1.20:47611".to_string(), "100.101.7.9:47611".into(), "workpc.local:47611".into()];
        let added = vec!["box.example:47611".to_string()];
        // No order saved: the network's, then Tailscale's, then hers.
        let o: Vec<String> = ordered(&learned, &added, &[]).into_iter().map(|r| r.0).collect();
        assert_eq!(o, ["192.168.1.20:47611", "workpc.local:47611", "100.101.7.9:47611", "box.example:47611"]);
        // Her order: Tailscale first. The computer then says a MagicDNS name: it goes after the Tailscale address.
        let saved = vec!["100.101.7.9:47611".to_string(), "box.example:47611".into(), "192.168.1.20:47611".into()];
        let mut learned2 = learned.clone();
        learned2.push("workpc.tail1.ts.net:47611".into());
        let o = ordered(&learned2, &added, &saved);
        let names: Vec<&str> = o.iter().map(|r| r.0.as_str()).collect();
        assert_eq!(names[0], "100.101.7.9:47611");
        assert_eq!(names[1], "box.example:47611");
        assert_eq!(names[2], "192.168.1.20:47611");
        assert!(names.contains(&"workpc.tail1.ts.net:47611"));
        assert!(o.iter().any(|r| r.0 == "box.example:47611" && r.2 && r.1 == RouteKind::Added));
        // A route it no longer says, and she didn't add, goes.
        let o = ordered(&learned[..1], &[], &saved);
        assert_eq!(o.len(), 1);
    }

    #[test]
    fn a_typed_route_is_read_or_refused() {
        assert_eq!(read_route("workpc.tail1234.ts.net").as_deref(), Some("workpc.tail1234.ts.net:47611"));
        assert_eq!(read_route(" 100.101.7.9:47700 ").as_deref(), Some("100.101.7.9:47700"));
        assert_eq!(read_route("Box.Example.:8443").as_deref(), Some("box.example:8443"));
        assert_eq!(read_route("fd7a:115c:a1e0::1").as_deref(), Some("[fd7a:115c:a1e0::1]:47611"));
        assert_eq!(read_route("[fd7a:115c:a1e0::1]:9").as_deref(), Some("[fd7a:115c:a1e0::1]:9"));
        for bad in ["", "https://box", "box/v1", "a b", "box:0", "box:70000", "-box", "user@box", "box:port"] {
            assert_eq!(read_route(bad), None, "{bad}");
        }
    }
}
