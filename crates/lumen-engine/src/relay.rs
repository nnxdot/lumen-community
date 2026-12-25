//! A relay (`docs/RELAY.md`): when a relay address is set and the remote listener is on, the engine keeps one host
//! connection to the relay and serves each stream a device opens through it exactly as a connection on its remote
//! listener: the same TLS 1.3 with the engine's own certificate, then `pair` or `hello` with a device token. The relay
//! only carries the bytes; it sees none of them.
//!
//! - **Off by default.** No relay set: nothing here runs.
//! - **One timer.** With a relay set and the listener on, the only timer is the library's ping on its control socket
//!   (every 25 s), and its pause before trying again while the relay cannot be reached.
//! - **The host key** (Ed25519, `relay-key.der` in the data folder, owner-only) is made the first time a relay is
//!   set. Its host id goes in the pairing link as `h=`, with the relay as `r=`.

use std::{net::IpAddr, sync::Arc};

use lumen_proto::*;
use lumen_relay_link::{Error as LinkError, Host, HostKey, HostOptions, HostStatus, Relay};

use crate::engine::{ApiError, ApiResult, Engine, State};

/// R19-TICKET: a ticket for Lumen's relay, handed over by a signed-in computer of the set.
#[derive(Clone)]
pub(crate) struct PeerTicket {
    /// The relay it is for, as `Relay::address` writes it.
    pub relay: String,
    pub ticket: String,
    pub expires_at: Time,
}

/// R19-TICKET: a peer ticket is asked for again this long before it ends.
const PEER_REFRESH_BEFORE_MS: i64 = 24 * 60 * 60 * 1000;

/// What the engine keeps about its relay, under the state's lock.
#[derive(Default)]
pub(crate) struct RelayRt {
    /// The address in use, as the link writes it (`Relay::address`): her own when she set one, else Lumen's relay
    /// while she is signed in to the account and the Lumen Relay switch is on (JOIN.md).
    pub address: Option<String>,
    /// JOIN.md: the address she set herself, when she did. `None` with `address` set: Lumen's relay is in use.
    pub own: Option<String>,
    /// JOIN.md: the account's service, which is Lumen's relay, while signed in there.
    pub lumen_at: Option<String>,
    /// JOIN.md: the Lumen Relay switch is off (the file `lumen-relay-off` in the data folder).
    pub lumen_off: bool,
    /// JOIN.md: this build names Lumen's account service (or a test gave one).
    pub lumen_built: bool,
    /// JOIN.md: the account's ticket for Lumen's relay (Lumen Pro), once the service gave one; and the service's word
    /// that this account doesn't include the relay.
    pub ticket: Option<String>,
    pub lumen_no: bool,
    /// A ticket is being asked for now.
    pub ticket_asking: bool,
    /// R19-TICKET: a ticket a signed-in computer of the set fetched for this one (which has no session of its own),
    /// for the relay it names; never logged, never in an event.
    pub peer_ticket: Option<PeerTicket>,
    /// R19-TICKET: asking the set's computers now; one should be asked once a link comes up; a computer answered
    /// that her account doesn't include the relay.
    pub peer_asking: bool,
    pub peer_wanted: bool,
    pub peer_no: bool,
    /// R19-TICKET: the wait before the peer ticket is asked for again (a day before it ends).
    pub peer_refresh: Option<tokio::task::AbortHandle>,
    /// This computer's host id there, once its key is made.
    pub host_id: Option<String>,
    pub reach: Option<RelayReach>,
    pub problem: Option<RelayProblem>,
    pub retry_at: Option<Time>,
    /// The tasks that hold the host connection and watch it, while it is kept.
    pub tasks: Vec<tokio::task::AbortHandle>,
}

impl RelayRt {
    /// Stops the host connection, if one is kept: its tasks end, and with them the control socket.
    pub fn stop(&mut self) {
        for t in self.tasks.drain(..) {
            t.abort();
        }
        self.reach = None;
        self.problem = None;
        self.retry_at = None;
    }
}

/// A plain `ws://` relay is taken only on this computer or a private network (for a relay on 127.0.0.1, and an
/// emulator reaching the computer at 10.0.2.2). Anywhere else the relay must be `wss://`, so that the path to it is
/// private as well as what passes through.
fn plain_is_fine(host: &str) -> bool {
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        Ok(IpAddr::V6(v6)) => v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00 || v6.is_unicast_link_local(),
        Err(_) => false,
    }
}

/// Reads a relay address as `remote.set` takes it, by RELAY.md's rules.
pub(crate) fn check_relay(address: &str) -> ApiResult<Relay> {
    let relay = Relay::parse(address.trim()).map_err(|e| ApiError::bad(e.to_string()))?;
    if relay.is_plain() && !plain_is_fine(relay.host()) {
        return Err(ApiError::bad("a relay that is not on this computer or its network must be wss://"));
    }
    if !link::is_relay_address(&relay.address()) {
        return Err(ApiError::bad("not a relay address"));
    }
    Ok(relay)
}

fn problem_of(e: &LinkError) -> RelayProblem {
    match e {
        LinkError::NotARelay(_) | LinkError::Protocol(_) => RelayProblem::NotARelay,
        LinkError::RelayFull => RelayProblem::Full,
        LinkError::BadSignature | LinkError::TooManyConnects | LinkError::DayLimit => RelayProblem::Refused,
        LinkError::Closed { code, .. } if (4400..4500).contains(code) => RelayProblem::Refused,
        LinkError::Replaced => RelayProblem::Replaced,
        LinkError::Timeout | LinkError::HostNoAnswer => RelayProblem::Timeout,
        _ => RelayProblem::Unreachable,
    }
}

impl State {
    pub(crate) fn relay_state(&self) -> Option<RelayState> {
        let r = &self.remote.relay;
        let address = r.address.clone()?;
        let reach = if self.remote.enabled { r.reach.unwrap_or(RelayReach::Connecting) } else { RelayReach::Off };
        Some(RelayState {
            address,
            host_id: r.host_id.clone().unwrap_or_default(),
            reach,
            problem: if reach == RelayReach::Waiting { r.problem } else { None },
            retry_at: if reach == RelayReach::Waiting { r.retry_at } else { None },
            lumen: r.own.is_none(),
        })
    }

    /// JOIN.md: the Lumen Relay switch and whether it can be used now.
    pub(crate) fn lumen_relay(&self) -> LumenRelay {
        let r = &self.remote.relay;
        let ready = if r.lumen_at.is_some() && r.lumen_no {
            LumenRelayReady::NotIncluded
        } else if r.lumen_at.is_some() {
            LumenRelayReady::Yes
        } else if r.lumen_built {
            LumenRelayReady::SignedOut
        } else {
            LumenRelayReady::NotBuilt
        };
        LumenRelay { on: !r.lumen_off, ready, address: r.lumen_at.clone() }
    }

    /// The link's relay part, when one is set.
    pub(crate) fn link_relay(&self) -> Option<link::LinkRelay> {
        let r = &self.remote.relay;
        Some(link::LinkRelay { address: r.address.clone()?, host_id: r.host_id.clone()? })
    }
}

impl Engine {
    /// The host key, made the first time; its host id is kept in the state. JOIN.md: after New Relay Address, the
    /// key made for it (`relay-host-key.der`), not the member key.
    pub(crate) fn relay_key(&self) -> ApiResult<HostKey> {
        HostKey::load_or_make(&host_key_path(&self.home))
            .map_err(|e| ApiError::new(ErrorCode::Internal, format!("the relay key: {e}")))
    }

    /// JOIN.md: works out the relay in use (her own, else Lumen's while signed in and the switch is on) and, when
    /// it changed, starts or stops the host connection and tells the apps, the set's computers and the card.
    /// Under the lock. Returns whether anything changed.
    pub(crate) fn relay_choose(self: &Arc<Self>, st: &mut State) -> bool {
        let r = &st.remote.relay;
        // Lumen's relay only with the account's ticket (JOIN.md: the relay itself refuses a host without one).
        let lumen_ok = !r.lumen_off && !r.lumen_no && r.ticket.is_some();
        // R19-TICKET: not signed in here, Lumen's relay through a ticket a computer of the set fetched for it.
        let peer = if r.lumen_off { None } else { r.peer_ticket.as_ref().map(|p| p.relay.clone()) };
        let want = r.own.clone().or_else(|| if lumen_ok { r.lumen_at.clone() } else { None }).or(peer);
        if want == st.remote.relay.address {
            return false;
        }
        match want {
            None => {
                st.remote.relay.address = None;
                st.remote.relay.stop();
            }
            Some(a) => {
                let Ok(relay) = check_relay(&a) else { return false };
                let Ok(key) = self.relay_key() else { return false };
                st.remote.relay.host_id = Some(key.host_id().to_string());
                st.remote.relay.address = Some(relay.address());
                if st.remote.enabled
                    && let Err(e) = self.relay_start(st, relay, key)
                {
                    eprintln!("lumen-engine: the relay: {}", e.message);
                }
            }
        }
        st.emit_remote();
        crate::set::link::tell_reach(self, st, None);
        self.account_card_changed();
        true
    }

    /// JOIN.md: the account signed in at this service (or signed out, `None`): Lumen's relay follows.
    pub(crate) fn relay_lumen(self: &Arc<Self>, at: Option<String>) {
        let mut st = self.lock();
        let at = at.and_then(|a| check_relay(&a).ok()).map(|r| r.address());
        let same = st.remote.relay.lumen_at == at;
        if !same {
            st.remote.relay.lumen_at = at.clone();
            st.remote.relay.ticket = None;
            st.remote.relay.lumen_no = false;
            if !self.relay_choose(&mut st) {
                st.emit_remote();
            }
        }
        drop(st);
        // Signed in: the account is asked for its ticket (every sign-in and start; again when the relay turns it away).
        if at.is_some() {
            self.relay_ticket_ask();
        }
    }

    /// JOIN.md: asks the account service for a ticket for Lumen's relay; with one, the relay comes on (or its host
    /// connection starts again with it); with the service's no, the Lumen Relay row says the relay isn't included.
    pub(crate) fn relay_ticket_ask(self: &Arc<Self>) {
        {
            let mut st = self.lock();
            if st.remote.relay.ticket_asking || st.remote.relay.lumen_at.is_none() {
                return;
            }
            st.remote.relay.ticket_asking = true;
        }
        let me = self.clone();
        tokio::spawn(async move {
            let got = match me.session() {
                Some((svc, session)) => Some(svc.relay_ticket(&session).await),
                None => None,
            };
            let mut st = me.lock();
            st.remote.relay.ticket_asking = false;
            match got {
                Some(Ok((t, _))) => {
                    st.remote.relay.ticket = Some(t);
                    st.remote.relay.lumen_no = false;
                    // In use already (a new ticket after the old one ran out): the host connection starts again with it.
                    let lumen_in_use = st.remote.relay.own.is_none() && st.remote.relay.address.is_some();
                    if lumen_in_use && st.remote.enabled {
                        if let (Some(a), Ok(key)) = (st.remote.relay.address.clone(), me.relay_key())
                            && let Ok(relay) = check_relay(&a)
                            && let Err(e) = me.relay_start(&mut st, relay, key)
                        {
                            eprintln!("lumen-engine: the relay: {}", e.message);
                        }
                    } else if !me.relay_choose(&mut st) {
                        st.emit_remote();
                    }
                }
                Some(Err(e)) if e.code() == Some("not-included") => {
                    st.remote.relay.ticket = None;
                    st.remote.relay.lumen_no = true;
                    if !me.relay_choose(&mut st) {
                        st.emit_remote();
                    }
                }
                // Not reached now: asked again at the next sign-in, start, or refusal by the relay.
                _ => {}
            }
        });
    }

    /// JOIN.md: the Lumen Relay switch.
    pub(crate) fn relay_lumen_switch(self: &Arc<Self>, on: bool) -> RemoteState {
        let path = self.home.join("lumen-relay-off");
        if on {
            let _ = std::fs::remove_file(&path);
        } else {
            let _ = crate::util::create_private(&path);
        }
        let mut st = self.lock();
        st.remote.relay.lumen_off = !on;
        if !self.relay_choose(&mut st) {
            st.emit_remote();
        }
        st.remote_state()
    }

    /// JOIN.md, New Relay Address (CONNECT-36): a new host key for the relay alone, so this computer's host id there
    /// changes. Its member key, certificate and set stay; the card, the set's computers and the phones connected now
    /// hear the new id.
    pub(crate) fn relay_new_address(self: &Arc<Self>) -> ApiResult<RemoteState> {
        let path = self.home.join("relay-host-key.der");
        let fresh = path.with_extension("new");
        let _ = std::fs::remove_file(&fresh);
        HostKey::load_or_make(&fresh).map_err(|e| ApiError::new(ErrorCode::Internal, format!("the relay key: {e}")))?;
        std::fs::rename(&fresh, &path).map_err(|e| ApiError::new(ErrorCode::Internal, format!("the relay key: {e}")))?;
        let key = self.relay_key()?;
        let mut st = self.lock();
        st.remote.relay.host_id = Some(key.host_id().to_string());
        if let Some(a) = st.remote.relay.address.clone()
            && st.remote.enabled
            && let Ok(relay) = check_relay(&a)
            && let Err(e) = self.relay_start(&mut st, relay, key)
        {
            eprintln!("lumen-engine: the relay: {}", e.message);
        }
        st.emit_remote();
        crate::set::link::tell_reach(self, &mut st, None);
        drop(st);
        self.account_card_changed();
        Ok(self.lock().remote_state())
    }

    /// Sets the relay's address (or none, with `""`), under the lock. Returns whether anything changed. With the
    /// listener on, the host connection is started again for the new address.
    pub(crate) fn relay_set(self: &Arc<Self>, st: &mut State, address: &str) -> ApiResult<bool> {
        if address.trim().is_empty() {
            if st.remote.relay.own.take().is_none() {
                return Ok(false);
            }
            self.store.put_meta("relay", String::new());
            // JOIN.md: Lumen's relay again, when signed in; else none. The same address kept is still news: it is
            // Lumen's now.
            self.relay_choose(st);
            return Ok(true);
        }
        let relay = check_relay(address)?;
        let written = relay.address();
        if st.remote.relay.own.as_deref() == Some(written.as_str()) {
            return Ok(false);
        }
        st.remote.relay.own = Some(written.clone());
        let key = self.relay_key()?;
        st.remote.relay.host_id = Some(key.host_id().to_string());
        st.remote.relay.address = Some(written.clone());
        self.store.put_meta("relay", written);
        if st.remote.enabled {
            self.relay_start(st, relay, key)?;
        }
        Ok(true)
    }

    /// Starts the host connection for the relay that is set, when the listener is on (under the lock).
    pub(crate) fn relay_start_set(self: &Arc<Self>, st: &mut State) -> ApiResult<()> {
        let Some(address) = st.remote.relay.address.clone() else { return Ok(()) };
        if !st.remote.enabled {
            return Ok(());
        }
        let relay = check_relay(&address)?;
        let key = self.relay_key()?;
        st.remote.relay.host_id = Some(key.host_id().to_string());
        self.relay_start(st, relay, key)
    }

    fn relay_start(self: &Arc<Self>, st: &mut State, relay: Relay, key: HostKey) -> ApiResult<()> {
        st.remote.relay.stop();
        st.remote.relay.reach = Some(RelayReach::Connecting);
        let (acceptor, _) = self.tls()?;
        // JOIN.md: on Lumen's relay (not one she set), the account's ticket goes with the host's proof.
        let r = &st.remote.relay;
        let account = if r.own.is_none() { r.ticket.clone() } else { None };
        // R19-TICKET: else a ticket a signed-in computer of the set fetched, for exactly this relay.
        let peer = r.peer_ticket.as_ref().filter(|p| p.relay == relay.address()).map(|p| p.ticket.clone());
        let ticket = account.or(peer);
        let mut host = Host::start(relay, key, HostOptions { ticket, ..HostOptions::default() });
        let mut status = host.status();
        let me = self.clone();
        let watch = tokio::spawn(async move {
            loop {
                let s = status.borrow_and_update().clone();
                me.relay_status(s);
                if status.changed().await.is_err() {
                    break;
                }
            }
        });
        let me = self.clone();
        let accept = tokio::spawn(async move {
            while let Some(stream) = host.accept().await {
                tokio::spawn(crate::server::serve_stream(me.clone(), stream, acceptor.clone(), true));
            }
        });
        st.remote.relay.tasks = vec![watch.abort_handle(), accept.abort_handle()];
        Ok(())
    }

    /// Where the host connection stands now; the local apps hear of a change.
    fn relay_status(self: &Arc<Self>, s: HostStatus) {
        // JOIN.md: Lumen's relay turned the ticket away (it ran out): ask the account for a new one.
        let no_ticket = matches!(&s, HostStatus::Waiting { error: LinkError::Closed { code: 4403, .. }, .. });
        // Read before the state's lock (the account's lock is never taken under it here).
        let signed_out = no_ticket && self.session().is_none();
        if no_ticket {
            self.relay_ticket_ask();
            // R19-TICKET: not signed in here: a signed-in computer of the set is asked to vouch for this one.
            if signed_out {
                self.relay_ticket_from_peers();
            }
        }
        let (reach, problem, retry_at) = match &s {
            HostStatus::Connecting => (RelayReach::Connecting, None, None),
            HostStatus::Online => (RelayReach::Online, None, None),
            HostStatus::Waiting { error, retry_in } => {
                (RelayReach::Waiting, Some(problem_of(error)), Some(self.clock.now() + retry_in.as_millis() as i64))
            }
        };
        let mut st = self.lock();
        if st.remote.relay.tasks.is_empty() {
            return;
        }
        // R19-TICKET: refused for want of a ticket on a computer with no session: say why in words of its own.
        let problem = if signed_out {
            Some(if st.remote.relay.peer_no { RelayProblem::NotIncluded } else { RelayProblem::NoTicket })
        } else {
            problem
        };
        // r24-tailscale: where the last try stopped, for "which stage" and the exit node's hint.
        let stage = match &s {
            HostStatus::Waiting { error, .. } if !signed_out => Some(crate::tailscale::relay_stage(error)),
            _ => None,
        };
        let stage_changed = st.remote.tailnet.relay_stage != stage;
        st.remote.tailnet.relay_stage = stage;
        let r = &mut st.remote.relay;
        // A pause's end moves on each try; it alone is not news for the apps unless the reach or problem changed.
        let changed = r.reach != Some(reach) || r.problem != problem || stage_changed;
        r.reach = Some(reach);
        r.problem = problem;
        r.retry_at = retry_at;
        if changed {
            st.emit_remote();
        }
    }
}

impl Engine {
    /// R19-TICKET, the signed-in side: a computer of the set asks over its link (only a link reaches this; never a
    /// device or a guest). The ticket is fetched with this computer's own session and handed back; nothing logs it.
    pub(crate) async fn relay_ticket_for_peer(self: &Arc<Self>) -> ApiResult<serde_json::Value> {
        let Some((svc, session)) = self.session() else {
            return Err(ApiError::new(ErrorCode::Unavailable, "this computer isn't signed in to the account"));
        };
        let relay = self.lock().remote.relay.lumen_at.clone();
        let Some(relay) = relay else {
            return Err(ApiError::new(ErrorCode::Unavailable, "this computer has no Lumen relay"));
        };
        match svc.relay_ticket(&session).await {
            Ok((ticket, expires_at)) => {
                Ok(serde_json::json!({ "ticket": ticket, "expiresAt": expires_at, "relay": relay }))
            }
            Err(e) if e.code() == Some("not-included") => Ok(serde_json::json!({ "notIncluded": true })),
            Err(_) => Err(ApiError::new(ErrorCode::Unavailable, "the account service couldn't be reached")),
        }
    }

    /// R19-TICKET, the side with no session (a cloud server, or a computer of hers not signed in): asks each linked
    /// computer of the set in turn until one hands over a ticket. With none linked or none signed in, it waits for
    /// the next link to come up (`relay_ticket_peer_link_up`) and the next refusal by the relay; nothing polls.
    pub(crate) fn relay_ticket_from_peers(self: &Arc<Self>) {
        let peers = {
            let mut st = self.lock();
            st.remote.relay.peer_wanted = true;
            if st.remote.relay.peer_asking {
                return;
            }
            let peers: Vec<String> = st.set.links.keys().cloned().collect();
            if peers.is_empty() {
                return;
            }
            st.remote.relay.peer_asking = true;
            peers
        };
        let me = self.clone();
        tokio::spawn(async move {
            let mut got = None;
            let mut no = false;
            for p in peers {
                let Ok(v) = crate::set::link::call(&me, &p, crate::set::link::LINK_RELAY_TICKET, serde_json::json!({}))
                    .await
                else {
                    continue;
                };
                if v.get("notIncluded").and_then(serde_json::Value::as_bool) == Some(true) {
                    no = true;
                    continue;
                }
                let ticket = v.get("ticket").and_then(serde_json::Value::as_str);
                let ends = v.get("expiresAt").and_then(serde_json::Value::as_i64);
                let relay = v.get("relay").and_then(serde_json::Value::as_str).and_then(|a| check_relay(a).ok());
                if let (Some(t), Some(ends), Some(relay)) = (ticket, ends, relay)
                    && t.len() <= 200
                {
                    got = Some(PeerTicket { relay: relay.address(), ticket: t.to_string(), expires_at: ends });
                    break;
                }
            }
            let mut st = me.lock();
            st.remote.relay.peer_asking = false;
            let Some(t) = got else {
                if no != st.remote.relay.peer_no {
                    st.remote.relay.peer_no = no;
                    if st.remote.relay.problem.is_some_and(|p| matches!(p, RelayProblem::NoTicket | RelayProblem::NotIncluded)) {
                        st.remote.relay.problem = Some(if no { RelayProblem::NotIncluded } else { RelayProblem::NoTicket });
                        st.emit_remote();
                    }
                }
                return;
            };
            st.remote.relay.peer_wanted = false;
            st.remote.relay.peer_no = false;
            let wait = (t.expires_at - PEER_REFRESH_BEFORE_MS - me.clock.now()).max(60_000) as u64;
            let matches = st.remote.relay.address.as_deref() == Some(t.relay.as_str());
            st.remote.relay.peer_ticket = Some(t);
            // Asked again a day before it ends, from whichever signed-in computer answers then.
            if let Some(old) = st.remote.relay.peer_refresh.take() {
                old.abort();
            }
            let again = me.clone();
            st.remote.relay.peer_refresh = Some(
                tokio::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
                    again.lock().remote.relay.peer_refresh = None;
                    again.relay_ticket_from_peers();
                })
                .abort_handle(),
            );
            // Hosting now with a good ticket: it stays as it is; else the host connection starts with this one.
            if matches {
                if st.remote.enabled && st.remote.relay.reach != Some(RelayReach::Online) {
                    if let (Some(a), Ok(key)) = (st.remote.relay.address.clone(), me.relay_key())
                        && let Ok(relay) = check_relay(&a)
                        && let Err(e) = me.relay_start(&mut st, relay, key)
                    {
                        eprintln!("lumen-engine: the relay: {}", e.message);
                    }
                }
            } else if !me.relay_choose(&mut st) {
                st.emit_remote();
            }
        });
    }

    /// R19-TICKET: a link to a computer of the set came up: when a ticket is wanted here, it is asked now.
    pub(crate) fn relay_ticket_peer_link_up(self: &Arc<Self>) {
        let wanted = self.lock().remote.relay.peer_wanted;
        if wanted && self.session().is_none() {
            self.relay_ticket_from_peers();
        }
    }
}

/// The relay's host key: the one New Relay Address made, else the member key (`SET.md`: one key per engine).
pub(crate) fn host_key_path(home: &std::path::Path) -> std::path::PathBuf {
    let own = home.join("relay-host-key.der");
    if own.exists() { own } else { home.join("relay-key.der") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_relays_only_nearby() {
        for ok in
            ["ws://127.0.0.1:47640", "ws://localhost:1", "ws://10.0.2.2:47999", "ws://192.168.1.5:80", "ws://[::1]:9"]
        {
            assert!(check_relay(ok).is_ok(), "{ok}");
        }
        for bad in ["ws://relay.example", "ws://8.8.8.8:80", "relay example", "wss://relay.example/v1", ""] {
            assert!(check_relay(bad).is_err(), "{bad}");
        }
        assert_eq!(check_relay("relay.example").unwrap().address(), "relay.example");
        assert_eq!(check_relay("wss://relay.example:443").unwrap().address(), "relay.example");
        assert_eq!(check_relay("relay.example:8443").unwrap().address(), "relay.example:8443");
    }
}
