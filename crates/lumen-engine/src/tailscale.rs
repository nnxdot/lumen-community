//! r24-tailscale (docs/TAILSCALE.md): Tailscale the way T3 Code does it.
//!
//! - **What this computer is on the tailnet.** Read from Tailscale's own `tailscale status --json`, bounded to
//!   [`STATUS_TIME`] (it has been measured at 1.8 to 2.6 s on Windows); with the program missing or failing, by a
//!   network adapter only Tailscale makes: a `tailscale*` adapter with an address in 100.64.0.0/10, or any address in
//!   fd7a:115c:a1e0::/48. No Tailscale account, key or server is ever used, and nothing else on the tailnet is looked
//!   for: joining stays the one gate.
//! - **The stale rule.** A stopped Tailscale still reports the addresses it had; while it says it is not running,
//!   none of them is used, and the links carry no Tailscale route.
//! - **Her switch.** Settings → Devices, Tailscale: on by default; off, the links and the set carry no Tailscale route
//!   of this computer's (kept in `tailscale.json` in the data folder, with her routes for each computer of the set).
//! - **Why the relay fails.** Where its last try stopped ([`relay_stage`]), and an exit node or VPN on this computer
//!   that most likely stops it ([`hint`]), as T3 Code's ConnectReachability says.

use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use lumen_client::routes::is_tailnet_ip;
use lumen_proto::*;
use lumen_relay_link::Error as LinkError;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::engine::{Engine, State};

/// `tailscale status --json` gets this long; then it is stopped.
pub const STATUS_TIME: Duration = Duration::from_millis(3_500);
/// The tailnet is read again when it is asked for and the last read is older than this.
pub const READ_EVERY_MS: i64 = 60_000;
/// The file her switch and routes are kept in, in the data folder.
pub const FILE: &str = "tailscale.json";

/// Whether the engine reads Tailscale, and with which program.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Read {
    /// Never: tests, the checkers' fake agent, a self-check.
    #[default]
    Off,
    /// `tailscale` where it is installed (on the PATH, then the Mac app's and Windows' own places).
    Find,
    /// This program (a stand-in, in tests: it prints a recorded `status --json`).
    Program(PathBuf),
}

impl Read {
    /// `LUMEN_TAILSCALE_PROGRAM`, when set (empty or `none`: off); else `otherwise`.
    pub fn from_env(otherwise: Read) -> Read {
        match std::env::var_os("LUMEN_TAILSCALE_PROGRAM") {
            Some(p) if p.is_empty() || p == "none" => Read::Off,
            Some(p) => Read::Program(PathBuf::from(p)),
            None => otherwise,
        }
    }

    /// The app's own engine reads Tailscale; one run with the fake agent (a test, a check) doesn't.
    pub fn for_app(fake_agent: bool) -> Read {
        Read::from_env(if fake_agent { Read::Off } else { Read::Find })
    }
}

/// What `tailscale status --json` says of this computer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Status {
    /// `BackendState`: `Running` is true, any other is false; absent is not known.
    pub running: Option<bool>,
    /// `Self.DNSName`, without its last dot.
    pub name: Option<String>,
    pub v4: Vec<Ipv4Addr>,
    pub v6: Vec<Ipv6Addr>,
    pub exit_node: Option<ExitNode>,
}

/// Reads `tailscale status --json`. `None` when it is not a JSON object. Fields it does not have are left out;
/// addresses outside Tailscale's ranges are dropped.
pub fn parse_status(json: &str) -> Option<Status> {
    let v: Value = serde_json::from_str(json).ok()?;
    let o = v.as_object()?;
    let me = o.get("Self").and_then(Value::as_object);
    let running = o.get("BackendState").and_then(Value::as_str).map(|s| s == "Running");
    let name = me
        .and_then(|m| m.get("DNSName"))
        .and_then(Value::as_str)
        .map(|n| n.trim().trim_end_matches('.').to_string())
        .filter(|n| !n.is_empty() && n.len() <= 253);
    let mut st = Status { running, name, ..Status::default() };
    for ip in me.and_then(|m| m.get("TailscaleIPs")).and_then(Value::as_array).into_iter().flatten() {
        match ip.as_str().and_then(|s| s.parse::<IpAddr>().ok()) {
            Some(IpAddr::V4(a)) if is_tailnet_ip(&IpAddr::V4(a)) && !st.v4.contains(&a) => st.v4.push(a),
            Some(IpAddr::V6(a)) if is_tailnet_ip(&IpAddr::V6(a)) && !st.v6.contains(&a) => st.v6.push(a),
            _ => {}
        }
    }
    // `ExitNodeStatus` is there only while an exit node is in use; its name is the peer marked `ExitNode: true`.
    if let Some(e) = o.get("ExitNodeStatus").and_then(Value::as_object) {
        let peer = o
            .get("Peer")
            .and_then(Value::as_object)
            .and_then(|p| p.values().find(|x| x.get("ExitNode").and_then(Value::as_bool) == Some(true)));
        let label = peer
            .and_then(|p| p.get("DNSName"))
            .and_then(Value::as_str)
            .and_then(|n| n.split('.').next())
            .filter(|n| !n.is_empty());
        let host = peer.and_then(|p| p.get("HostName")).and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty());
        st.exit_node = Some(ExitNode {
            name: label.or(host).map(str::to_string),
            online: e.get("Online").and_then(Value::as_bool) == Some(true),
        });
    }
    Some(st)
}

/// Whether an adapter is Tailscale's: any address in fd7a:115c:a1e0::/48, or a `tailscale`, `tailscale0`,
/// `tailscaleipv4`… adapter with an address in 100.64.0.0/10. The range alone is shared with other VPNs, and a stopped
/// Tailscale on Linux keeps `tailscale0` with only a link-local address, so the name alone is not enough either.
pub fn is_tailscale_adapter(name: &str, addresses: &[IpAddr]) -> bool {
    let named = {
        let n = name.to_ascii_lowercase();
        n.strip_prefix("tailscale")
            .is_some_and(|rest| rest.is_empty() || rest.bytes().all(|b| b.is_ascii_digit()) || rest == "ipv4" || rest == "ipv6")
    };
    addresses.iter().any(|ip| match ip {
        IpAddr::V6(_) => is_tailnet_ip(ip),
        IpAddr::V4(_) => named && is_tailnet_ip(ip),
    })
}

/// This computer's tailnet addresses as its adapters show them, from `(adapter name, address)` pairs.
pub fn spot_adapters(all: &[(String, IpAddr)]) -> (Vec<Ipv4Addr>, Vec<Ipv6Addr>) {
    let mut by: HashMap<&str, Vec<IpAddr>> = HashMap::new();
    for (n, ip) in all {
        by.entry(n.as_str()).or_default().push(*ip);
    }
    let (mut v4, mut v6) = (Vec::new(), Vec::new());
    let mut names: Vec<&&str> = by.keys().collect();
    names.sort();
    for n in names {
        let ips = &by[*n];
        if !is_tailscale_adapter(n, ips) {
            continue;
        }
        for ip in ips {
            match ip {
                IpAddr::V4(a) if is_tailnet_ip(ip) && !v4.contains(a) => v4.push(*a),
                IpAddr::V6(a) if is_tailnet_ip(ip) && !v6.contains(a) => v6.push(*a),
                _ => {}
            }
        }
    }
    (v4, v6)
}

/// This computer's tailnet from what the program said (if it answered) and what the adapters show. `None` when no
/// Tailscale is seen at all.
pub fn combine(status: Option<&Status>, adapters: (Vec<Ipv4Addr>, Vec<Ipv6Addr>), use_it: bool, at: Time) -> Option<TailnetState> {
    let addresses = |v4: &[Ipv4Addr], v6: &[Ipv6Addr]| -> Vec<String> {
        v4.iter().map(|a| a.to_string()).chain(v6.iter().map(|a| a.to_string())).collect()
    };
    match status {
        // The stale rule: a stopped Tailscale's addresses prove nothing.
        Some(s) if s.running == Some(false) => Some(TailnetState {
            on: false,
            use_it,
            name: s.name.clone(),
            addresses: vec![],
            how: TailnetHow::App,
            exit_node: None,
            at,
        }),
        Some(s) => {
            let (v4, v6) = if s.v4.is_empty() && s.v6.is_empty() { (&adapters.0, &adapters.1) } else { (&s.v4, &s.v6) };
            let list = addresses(v4, v6);
            Some(TailnetState {
                on: s.running == Some(true) || !list.is_empty(),
                use_it,
                name: s.name.clone(),
                addresses: list,
                how: TailnetHow::App,
                exit_node: s.exit_node.clone(),
                at,
            })
        }
        None if adapters.0.is_empty() && adapters.1.is_empty() => None,
        None => Some(TailnetState {
            on: true,
            use_it,
            name: None,
            addresses: addresses(&adapters.0, &adapters.1),
            how: TailnetHow::Adapter,
            exit_node: None,
            at,
        }),
    }
}

/// What a computer's links carry of its tailnet: its first IPv4 address and its MagicDNS name, each with the port,
/// while Tailscale is on here and her switch is on. Nothing otherwise.
pub fn link_routes(t: Option<&TailnetState>, port: u16) -> Vec<String> {
    let Some(t) = t.filter(|t| t.on && t.use_it) else { return vec![] };
    let mut out = Vec::new();
    if let Some(v4) = t.addresses.iter().find(|a| a.parse::<Ipv4Addr>().is_ok()) {
        out.push(format!("{v4}:{port}"));
    }
    if let Some(n) = &t.name {
        out.push(format!("{n}:{port}"));
    }
    out
}

/// The program, where it is installed. Under a forced search path (tests) only that path is looked in.
fn find_program() -> Option<PathBuf> {
    let search = crate::proc::Search::from_env();
    if let Some(p) = search.find("tailscale") {
        return Some(p);
    }
    if search.path.is_some() {
        return None;
    }
    let places: &[&str] = if cfg!(target_os = "macos") {
        &["/Applications/Tailscale.app/Contents/MacOS/Tailscale"]
    } else if cfg!(windows) {
        &[r"C:\Program Files\Tailscale\tailscale.exe"]
    } else {
        &["/usr/bin/tailscale", "/usr/local/bin/tailscale"]
    };
    places.iter().map(PathBuf::from).find(|p| p.is_file())
}

/// Runs `<program> status --json`, bounded to `limit` (the program is stopped past it). Its output, or `None`.
pub async fn run_status(program: &Path, limit: Duration) -> Option<String> {
    let mut cmd = tokio::process::Command::new(program);
    cmd.args(["status", "--json"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        // No console window flashes up for it.
        cmd.creation_flags(0x0800_0000);
    }
    let child = cmd.spawn().ok()?;
    let out = tokio::time::timeout(limit, child.wait_with_output()).await.ok()?.ok()?;
    // `status` exits non-zero while logged out or stopped and still prints the JSON: what it printed counts.
    let text = String::from_utf8(out.stdout).ok()?;
    (!text.trim().is_empty()).then_some(text)
}

/// This computer's addresses by adapter.
fn adapters_now() -> Vec<(String, IpAddr)> {
    if_addrs::get_if_addrs().map(|ifs| ifs.into_iter().map(|i| (i.name.clone(), i.ip())).collect()).unwrap_or_default()
}

/// Reads this computer's tailnet now (outside the lock: it may take seconds).
pub async fn read_now(how: &Read, use_it: bool, at: Time) -> Option<TailnetState> {
    let program = match how {
        Read::Off => return None,
        Read::Find => find_program(),
        Read::Program(p) => Some(p.clone()),
    };
    let status = match program {
        Some(p) => run_status(&p, STATUS_TIME).await.and_then(|t| parse_status(&t)),
        None => None,
    };
    let adapters = tokio::task::spawn_blocking(adapters_now).await.unwrap_or_default();
    combine(status.as_ref(), spot_adapters(&adapters), use_it, at)
}

// ------------------------------------------------------------------------------------------------------------------
// Why the relay fails

/// Where a try to reach the relay stopped, from its error.
pub fn relay_stage(e: &LinkError) -> RelayStage {
    match e {
        LinkError::Unreachable(s) => {
            let l = s.to_ascii_lowercase();
            if l.contains("tls:") || l.contains("certificate") {
                RelayStage::Secure
            } else if l.contains("lookup")
                || l.contains("resolve")
                || l.contains("nodename")
                || l.contains("no such host")
                || l.contains("name or service")
                || l.contains("dns")
            {
                RelayStage::Name
            } else {
                RelayStage::Connect
            }
        }
        LinkError::BadAddress(_) => RelayStage::Name,
        LinkError::Timeout | LinkError::HostNoAnswer => RelayStage::Answer,
        _ => RelayStage::Relay,
    }
}

/// What on this computer most likely stops the relay: a Tailscale exit node (everything goes through it), else, where
/// the relay could not be reached at all, nothing this computer can name.
pub fn hint(stage: Option<RelayStage>, tailnet: Option<&TailnetState>) -> Option<ReachHint> {
    let stage = stage?;
    if !matches!(stage, RelayStage::Name | RelayStage::Connect | RelayStage::Secure | RelayStage::Answer) {
        return None;
    }
    let e = tailnet.filter(|t| t.on).and_then(|t| t.exit_node.as_ref())?;
    Some(ReachHint { kind: ReachHintKind::ExitNode, name: e.name.clone() })
}

// ------------------------------------------------------------------------------------------------------------------
// Her switch and routes, kept

/// One computer's routes as she set them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerBook {
    /// Routes she typed.
    #[serde(default)]
    pub added: Vec<String>,
    /// Her order (learned and added routes), when she moved one.
    #[serde(default)]
    pub order: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub how: Option<RouteOrder>,
}

/// `tailscale.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    #[serde(default = "yes", rename = "use")]
    pub use_it: bool,
    #[serde(default)]
    pub peers: HashMap<Id, PeerBook>,
}

fn yes() -> bool {
    true
}

impl Default for Book {
    fn default() -> Self {
        Book { use_it: true, peers: HashMap::new() }
    }
}

impl Book {
    /// What the data folder keeps; the default when there is none or it can't be read.
    pub fn load(home: &Path) -> Book {
        std::fs::read(home.join(FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Writes it whole to a new file that then takes the old one's place.
    pub fn save(&self, home: &Path) -> std::io::Result<()> {
        let tmp = home.join(format!("{FILE}.new"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(self).expect("serializes"))?;
        std::fs::rename(tmp, home.join(FILE))
    }

    /// A computer's routes in the order they are tried, from what it says of itself.
    pub fn routes(&self, peer: &str, learned: &[String]) -> Vec<PeerRoute> {
        let b = self.peers.get(peer).cloned().unwrap_or_default();
        lumen_client::routes::ordered(learned, &b.added, &b.order)
            .into_iter()
            .map(|(address, kind, added)| PeerRoute { address, kind, added })
            .collect()
    }

    /// `set.routes`: her order for a computer; each route given that it doesn't say of itself is one she added. A
    /// route that can't be read is refused with its text.
    pub fn set(&mut self, peer: &str, learned: &[String], given: &[String], how: Option<RouteOrder>) -> Result<(), String> {
        let mut order: Vec<String> = Vec::new();
        for g in given {
            let r = lumen_client::routes::read_route(g).ok_or_else(|| format!("not an address: {g}"))?;
            if !order.iter().any(|o| o.eq_ignore_ascii_case(&r)) {
                order.push(r);
            }
        }
        if order.len() > 16 {
            return Err("at most 16 routes".into());
        }
        let added: Vec<String> = order.iter().filter(|r| !learned.iter().any(|l| l.eq_ignore_ascii_case(r))).cloned().collect();
        let b = self.peers.entry(peer.to_string()).or_default();
        b.added = added;
        b.order = order;
        if how.is_some() {
            b.how = how;
        }
        Ok(())
    }
}

// ------------------------------------------------------------------------------------------------------------------
// In the engine

/// What the engine keeps of Tailscale, under the state's lock (in `RemoteRt`).
#[derive(Default)]
pub(crate) struct TailnetRt {
    pub now: Option<TailnetState>,
    pub book: Book,
    /// A read is under way.
    pub reading: bool,
    /// When the last read ended (with Tailscale seen or not).
    pub read_at: Option<Time>,
    /// The relay's last stopping place, while it waits.
    pub relay_stage: Option<RelayStage>,
}

impl State {
    /// `RemoteState.tailscale`, `relayStage` and `reachHint`.
    pub(crate) fn tailnet_parts(&self) -> (Option<TailnetState>, Option<RelayStage>, Option<ReachHint>) {
        let t = self.remote.tailnet.now.clone().map(|mut t| {
            t.use_it = self.remote.tailnet.book.use_it;
            t
        });
        let waiting = self.remote.relay.reach == Some(RelayReach::Waiting);
        let stage = if waiting { self.remote.tailnet.relay_stage } else { None };
        (t.clone(), stage, hint(stage, t.as_ref()))
    }

    /// A computer of the set: its routes, the one in use and how they are tried.
    pub(crate) fn peer_routes(&self, peer: &str) -> (Vec<PeerRoute>, Option<RouteOrder>) {
        let learned = self.set.reach.get(peer).map(|r| r.addresses.clone()).unwrap_or_default();
        let routes = self.remote.tailnet.book.routes(peer, &learned);
        (routes, self.remote.tailnet.book.peers.get(peer).and_then(|b| b.how))
    }

    /// Whether this computer's own Tailscale is on (`None`: not known, or not read).
    pub(crate) fn own_tailnet(&self) -> Option<bool> {
        self.remote.tailnet.now.as_ref().map(|t| t.on)
    }
}

impl Engine {
    /// Reads the tailnet again when it was never read or the last read is older than [`READ_EVERY_MS`] (or `force`),
    /// in a task of its own; when it changed, the addresses are made again and `remote` goes out.
    pub(crate) fn tailnet_refresh(self: &Arc<Self>, force: bool) {
        let now = self.clock.now();
        let use_it = {
            let mut st = self.lock();
            if self.tailscale_read == Read::Off || st.remote.tailnet.reading {
                return;
            }
            if !force && st.remote.tailnet.read_at.is_some_and(|at| now - at < READ_EVERY_MS) {
                return;
            }
            st.remote.tailnet.reading = true;
            st.remote.tailnet.book.use_it
        };
        let e = self.clone();
        tokio::spawn(async move {
            let read = read_now(&e.tailscale_read, use_it, now).await;
            let mut st = e.lock();
            st.remote.tailnet.reading = false;
            let same = |a: &Option<TailnetState>, b: &Option<TailnetState>| match (a, b) {
                (Some(a), Some(b)) => TailnetState { at: 0, ..a.clone() } == TailnetState { at: 0, ..b.clone() },
                (None, None) => true,
                _ => false,
            };
            let changed = !same(&st.remote.tailnet.now, &read);
            st.remote.tailnet.read_at = Some(now);
            st.remote.tailnet.now = read;
            if changed {
                e.tailnet_changed(&mut st);
            }
        });
    }

    /// The addresses again, then `remote` and this computer's reach to the set.
    pub(crate) fn tailnet_changed(self: &Arc<Self>, st: &mut State) {
        if st.remote.enabled
            && let Some(port) = st.remote.port
        {
            st.remote.addresses = crate::remote::reach_addresses_with(port, &st.host, st.tailnet_for_links());
        }
        st.emit_remote();
        crate::set::link::tell_reach(self, st, None);
    }

    /// `remote.tailscale`: her switch.
    pub(crate) fn tailnet_switch(self: &Arc<Self>, on: bool) -> crate::engine::ApiResult<RemoteState> {
        let mut st = self.lock();
        if st.remote.tailnet.book.use_it != on {
            st.remote.tailnet.book.use_it = on;
            st.remote.tailnet.book.save(&self.home).map_err(|e| crate::engine::ApiError::new(ErrorCode::Internal, e.to_string()))?;
            self.tailnet_changed(&mut st);
        }
        drop(st);
        self.tailnet_refresh(true);
        Ok(self.lock().remote_state())
    }

    /// `set.routes`: her routes for a computer of the set.
    pub(crate) fn set_routes(self: &Arc<Self>, p: SetRoutesParams) -> crate::engine::ApiResult<SetState> {
        let mut st = self.lock();
        let peer = st
            .set
            .view
            .members
            .values()
            .find(|m| m.member.kind == MemberKind::Computer && (m.member.machine.as_deref() == Some(p.machine_id.as_str()) || m.member.id == p.machine_id))
            .map(|m| m.member.id.clone())
            .ok_or_else(|| crate::engine::ApiError::new(ErrorCode::NotFound, "no such computer in the set"))?;
        if peer == st.set.me {
            return Err(crate::engine::ApiError::bad("this computer's own routes are its addresses"));
        }
        let learned = st.set.reach.get(&peer).map(|r| r.addresses.clone()).unwrap_or_default();
        st.remote.tailnet.book.set(&peer, &learned, &p.routes, p.order).map_err(crate::engine::ApiError::bad)?;
        st.remote.tailnet.book.save(&self.home).map_err(|e| crate::engine::ApiError::new(ErrorCode::Internal, e.to_string()))?;
        self.emit_set(&mut st);
        Ok(self.set_state(&st))
    }
}

impl State {
    /// The tailnet as links should carry it (her switch applied).
    pub(crate) fn tailnet_for_links(&self) -> Option<TailnetState> {
        self.remote.tailnet.now.clone().map(|mut t| {
            t.use_it = self.remote.tailnet.book.use_it;
            t
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A recorded `tailscale status --json` (a Mac on a tailnet, an exit node in use), trimmed to what is read.
    const SAMPLE: &str = include_str!("../tests/fixtures/tailscale-status.json");
    /// The same Mac with Tailscale stopped: the addresses it had are still there.
    const STOPPED: &str = include_str!("../tests/fixtures/tailscale-status-stopped.json");

    #[test]
    fn a_recorded_status_is_read() {
        let s = parse_status(SAMPLE).expect("reads");
        assert_eq!(s.running, Some(true));
        assert_eq!(s.name.as_deref(), Some("sams-mac-mini.tail1234.ts.net"));
        assert_eq!(s.v4, vec!["100.101.7.9".parse::<Ipv4Addr>().unwrap()]);
        assert_eq!(s.v6, vec!["fd7a:115c:a1e0::6c01:709".parse::<Ipv6Addr>().unwrap()]);
        assert_eq!(s.exit_node, Some(ExitNode { name: Some("amsterdam-box".into()), online: true }));
    }

    #[test]
    fn odd_statuses_read_what_they_have() {
        assert_eq!(parse_status("not json"), None);
        assert_eq!(parse_status("[]"), None);
        let s = parse_status(r#"{"Self":{"TailscaleIPs":["10.0.0.1","100.64.0.1",7],"DNSName":"  "}}"#).unwrap();
        assert_eq!(s.running, None);
        assert_eq!(s.name, None);
        assert_eq!(s.v4, vec![Ipv4Addr::new(100, 64, 0, 1)]);
        assert_eq!(s.exit_node, None);
        let s = parse_status(r#"{"BackendState":"NeedsLogin","ExitNodeStatus":{"Online":false},"Peer":{"a":{"ExitNode":true,"HostName":" box "}}}"#).unwrap();
        assert_eq!(s.running, Some(false));
        assert_eq!(s.exit_node, Some(ExitNode { name: Some("box".into()), online: false }));
    }

    #[test]
    fn the_adapter_is_spotted_by_itself() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let ifs = vec![
            ("en0".to_string(), ip("192.168.1.20")),
            // Windows and Linux: Tailscale's own adapter.
            ("Tailscale".to_string(), ip("100.101.7.9")),
            // A Mac: a utun adapter, known by its IPv6 address.
            ("utun4".to_string(), ip("100.70.0.3")),
            ("utun4".to_string(), ip("fd7a:115c:a1e0::1")),
            // Another VPN in the shared range: not Tailscale.
            ("wg0".to_string(), ip("100.80.0.2")),
            // A stopped Tailscale on Linux keeps tailscale0 with a link-local address only.
            ("tailscale0".to_string(), ip("fe80::1")),
        ];
        let (v4, v6) = spot_adapters(&ifs);
        assert_eq!(v4, vec![Ipv4Addr::new(100, 101, 7, 9), Ipv4Addr::new(100, 70, 0, 3)]);
        assert_eq!(v6, vec!["fd7a:115c:a1e0::1".parse::<Ipv6Addr>().unwrap()]);
        assert!(!is_tailscale_adapter("tailscale0", &[ip("fe80::1")]));
        assert!(!is_tailscale_adapter("tailscalefoo", &[ip("100.64.0.1")]));
        assert!(is_tailscale_adapter("tailscale1", &[ip("100.64.0.1")]));
        assert!(spot_adapters(&[("wg0".into(), ip("100.80.0.2"))]).0.is_empty());
    }

    #[test]
    fn a_stopped_tailscale_s_addresses_are_never_used() {
        let s = parse_status(STOPPED).unwrap();
        assert_eq!(s.running, Some(false));
        assert!(!s.v4.is_empty(), "the stopped Tailscale still says its old address");
        // Its adapter may still show it too.
        let t = combine(Some(&s), (vec![Ipv4Addr::new(100, 101, 7, 9)], vec![]), true, 1).unwrap();
        assert!(!t.on);
        assert!(t.addresses.is_empty());
        assert!(link_routes(Some(&t), 47611).is_empty());
    }

    #[test]
    fn without_the_program_the_adapter_tells() {
        assert_eq!(combine(None, (vec![], vec![]), true, 1), None);
        let t = combine(None, (vec![Ipv4Addr::new(100, 101, 7, 9)], vec![]), true, 1).unwrap();
        assert_eq!((t.on, t.how, t.name.clone()), (true, TailnetHow::Adapter, None));
        assert_eq!(link_routes(Some(&t), 47611), vec!["100.101.7.9:47611"]);
    }

    #[test]
    fn links_carry_the_address_and_the_magicdns_name_and_her_switch_takes_both_away() {
        let s = parse_status(SAMPLE).unwrap();
        let t = combine(Some(&s), (vec![], vec![]), true, 1).unwrap();
        assert_eq!(link_routes(Some(&t), 47611), vec!["100.101.7.9:47611", "sams-mac-mini.tail1234.ts.net:47611"]);
        let off = TailnetState { use_it: false, ..t };
        assert!(link_routes(Some(&off), 47611).is_empty());
        assert!(link_routes(None, 47611).is_empty());
    }

    #[test]
    fn the_relay_s_stage_and_the_exit_node_hint() {
        assert_eq!(relay_stage(&LinkError::Unreachable("wss://relay.nnx.fyi: failed to lookup address information".into())), RelayStage::Name);
        assert_eq!(relay_stage(&LinkError::Unreachable("wss://relay.nnx.fyi: Connection refused (os error 61)".into())), RelayStage::Connect);
        assert_eq!(relay_stage(&LinkError::Unreachable("wss://relay.nnx.fyi: TLS: invalid peer certificate".into())), RelayStage::Secure);
        assert_eq!(relay_stage(&LinkError::Timeout), RelayStage::Answer);
        assert_eq!(relay_stage(&LinkError::RelayFull), RelayStage::Relay);
        let s = parse_status(SAMPLE).unwrap();
        let t = combine(Some(&s), (vec![], vec![]), true, 1).unwrap();
        assert_eq!(hint(Some(RelayStage::Connect), Some(&t)), Some(ReachHint { kind: ReachHintKind::ExitNode, name: Some("amsterdam-box".into()) }));
        // A relay that answered and refused is not the exit node's doing.
        assert_eq!(hint(Some(RelayStage::Relay), Some(&t)), None);
        assert_eq!(hint(None, Some(&t)), None);
        let no_exit = TailnetState { exit_node: None, ..t };
        assert_eq!(hint(Some(RelayStage::Connect), Some(&no_exit)), None);
    }

    #[test]
    fn her_routes_are_kept_and_read_back() {
        let dir = std::env::temp_dir().join(format!("lumen-ts-book-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut b = Book::load(&dir);
        assert!(b.use_it, "on by default");
        let learned = vec!["192.168.1.20:47611".to_string(), "100.101.7.9:47611".into()];
        b.set("m1", &learned, &["100.101.7.9:47611".into(), "box.example".into(), "192.168.1.20:47611".into()], Some(RouteOrder::Saved)).unwrap();
        assert!(b.set("m1", &learned, &["https://x".into()], None).is_err());
        b.use_it = false;
        b.save(&dir).unwrap();
        let back = Book::load(&dir);
        assert!(!back.use_it);
        let r = back.routes("m1", &learned);
        assert_eq!(r.iter().map(|r| r.address.as_str()).collect::<Vec<_>>(), ["100.101.7.9:47611", "box.example:47611", "192.168.1.20:47611"]);
        assert!(r[1].added && r[1].kind == RouteKind::Added);
        assert_eq!(r[0].kind, RouteKind::Tailscale);
        assert_eq!(back.peers["m1"].how, Some(RouteOrder::Saved));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_stand_in_program_is_read_and_a_slow_one_is_stopped() {
        // Never Tailscale itself: a script that prints the recorded sample, and one that hangs.
        if cfg!(windows) {
            return;
        }
        let dir = std::env::temp_dir().join(format!("lumen-ts-standin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sample = dir.join("sample.json");
        std::fs::write(&sample, SAMPLE).unwrap();
        let quick = dir.join("quick");
        std::fs::write(&quick, format!("#!/bin/sh\n[ \"$1 $2\" = 'status --json' ] || exit 2\ncat '{}'\n", sample.display())).unwrap();
        let slow = dir.join("slow");
        std::fs::write(&slow, "#!/bin/sh\nsleep 5\necho '{}'\n").unwrap();
        for p in [&quick, &slow] {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let t = read_now(&Read::Program(quick), true, 1).await.expect("read");
        assert_eq!(t.name.as_deref(), Some("sams-mac-mini.tail1234.ts.net"));
        let start = std::time::Instant::now();
        assert_eq!(run_status(&slow, Duration::from_millis(300)).await, None);
        assert!(start.elapsed() < Duration::from_secs(2), "it was stopped at its limit");
        assert_eq!(read_now(&Read::Off, true, 1).await, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_engine_reads_tailscale_only_when_told() {
        // Tests and the checkers' fake agent never read it; the app's engine does.
        assert_eq!(Read::default(), Read::Off);
        if std::env::var_os("LUMEN_TAILSCALE_PROGRAM").is_none() {
            assert_eq!(Read::for_app(true), Read::Off);
            assert_eq!(Read::for_app(false), Read::Find);
        }
    }
}
