//! Other devices (`docs/REMOTE.md`): the remote listener on every interface, TLS 1.3 with a certificate the engine
//! makes for itself, pairing by a one-time code, and the paired devices.
//!
//! - **Off by default.** The listener exists only while it is on. It is turned on by `remote.set` or
//!   `remote.pair.start`, and the engine remembers it across restarts (and the port it took, so a phone's saved
//!   addresses keep working).
//! - **No timer when idle.** The accept loop waits in `accept`. The one timer is a waiting code's expiry, which
//!   exists only while a code waits. Dead connections are found by TCP keepalive in the kernel, not by a ping.
//! - **Trust.** A device trusts the certificate by its fingerprint (SHA-256 of its DER), which the link carries.
//!   The engine trusts a device by its token, of which it keeps only the SHA-256.

use std::{
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::Path,
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use lumen_proto::{link::*, *};
use tokio::net::TcpListener;
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        self, ServerConfig,
        pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    },
};

use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    server::{DEFAULT_PORT, LUMEN_PORT},
    store::DeviceRecord,
    util::same_secret,
};

/// A code works for ten minutes.
pub const CODE_LIFE_MS: i64 = 10 * 60 * 1000;
/// Five wrong tries void a code.
pub const CODE_TRIES: u32 = 5;
/// Connections on the remote listener that have not yet said who they are, at most.
pub const UNAUTHED_MAX: usize = 32;
/// How long a stranger may take to finish TLS and the WebSocket, and then to send its first request.
pub const UNAUTHED_TIME: Duration = Duration::from_secs(10);

/// A code that waits.
pub(crate) struct PairCode {
    /// Code and authority are created, replaced and consumed together under the state lock.
    pub guest: Option<RemotePairGuestParams>,
    pub code: String,
    pub expires_at: Time,
    pub tries: u32,
    pub link: String,
}

/// What the engine keeps about the remote listener, under the state's lock.
#[derive(Default)]
pub(crate) struct RemoteRt {
    pub enabled: bool,
    pub port: Option<u16>,
    pub addresses: Vec<String>,
    pub pairing: Option<PairCode>,
    /// The accept loop, while on.
    pub task: Option<tokio::task::JoinHandle<()>>,
    /// The waiting code's expiry, while a code waits.
    pub expiry: Option<tokio::task::JoinHandle<()>>,
    /// The relay, when one is set (`crate::relay`).
    pub relay: crate::relay::RelayRt,
    /// r24-tailscale: this computer's tailnet, her switch and her routes (`crate::tailscale`).
    pub tailnet: crate::tailscale::TailnetRt,
}

/// The certificate and its key, made once and kept in the data folder.
pub(crate) struct Tls {
    pub acceptor: TlsAcceptor,
    pub fingerprint: [u8; 32],
}

pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    ring::digest::digest(&ring::digest::SHA256, bytes).as_ref().try_into().expect("32 bytes")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Random bytes from the system's source.
pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("the system's random source");
    b
}

/// A new one-time code: 26 characters of base32 (130 random bits).
pub fn new_code() -> String {
    let bytes: [u8; CODE_LEN] = random_bytes();
    // 256 is a multiple of 32, so the low five bits of each byte are uniform.
    bytes.iter().map(|b| BASE32[(b & 31) as usize] as char).collect()
}

/// Writes a file readable by the user only, by writing a new file and moving it in place.
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    {
        let mut f = crate::util::create_private(&tmp)?;
        io::Write::write_all(&mut f, bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

/// Why a file the engine keeps is held (PROTOCOL.md "A held engine"): it is there and cannot be read, or reads as
/// nothing. A file that is not there at all is not held: it is made.
/// R20-PQ-IDS: the 32 bytes a device's TLS session exports for the post-quantum proofs.
pub(crate) fn pq_exporter<D>(c: &rustls::ConnectionCommon<D>) -> Option<[u8; 32]> {
    c.export_keying_material([0u8; 32], lumen_client::pq::REMOTE_EXPORTER_LABEL, None).ok()
}

/// R20-PQ-IDS: whether a device's proof is its key's, over this session.
pub(crate) fn device_pq_good(p: &PqProof, exporter: &[u8; 32]) -> bool {
    lumen_client::pq::is_public_b64(&p.key)
        && lumen_client::pq::verify_b64(&p.key, lumen_client::pq::CTX_REMOTE_DEVICE, exporter, &p.sig)
}

/// R20-PQ-IDS: this engine's proof over a device's session, when it has a post-quantum key.
pub(crate) fn engine_pq_proof(st: &State, exporter: &[u8; 32]) -> Option<PqProof> {
    let k = st.set.pq.as_ref()?;
    Some(PqProof { key: k.public_b64(), sig: k.sign_b64(lumen_client::pq::CTX_REMOTE_ENGINE, exporter) })
}

impl Engine {
    /// R20-PQ-IDS: a device's `hello` past its token. A device the list or this computer knows a post-quantum key of
    /// must prove that key over this session; one with none that proves a key now has it kept here (inside a session
    /// its token already let in), and must prove it from then on. A proof that does not check out is refused.
    pub(crate) fn device_pq_hello(
        &self,
        st: &mut State,
        device: &str,
        proof: Option<&PqProof>,
        exporter: Option<&[u8; 32]>,
    ) -> Result<(), String> {
        let good = |k: &str| {
            proof.zip(exporter).is_some_and(|(p, ex)| {
                p.key == k && lumen_client::pq::verify_b64(k, lumen_client::pq::CTX_REMOTE_DEVICE, ex, &p.sig)
            })
        };
        match Engine::device_pq_required(st, device) {
            crate::set::list::PqOf::Conflict => {
                Err("the set holds two post-quantum keys for this device; pair it again".into())
            }
            crate::set::list::PqOf::Key(k) if good(&k) => Ok(()),
            crate::set::list::PqOf::Key(_) => Err("this device must prove its post-quantum key".into()),
            crate::set::list::PqOf::None if st.set.before_pq => Ok(()),
            crate::set::list::PqOf::None => match (proof, exporter) {
                (None, _) => Ok(()),
                (Some(p), Some(ex)) if device_pq_good(p, ex) => {
                    self.device_pq_keep(st, device, &p.key);
                    Ok(())
                }
                (Some(_), _) => Err("its post-quantum proof did not check out".into()),
            },
        }
    }
}

pub(crate) fn held_read(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(path) {
        Ok(b) if b.is_empty() => Err("it is empty".into()),
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => Err("this user may not read it".into()),
        Err(e) => Err(format!("it cannot be read ({e})")),
    }
}

/// The certificate's files, when one of them is held: which, and why.
pub(crate) struct TlsHeld(pub Held);

/// Loads the certificate and key from the data folder, or makes them the first time. Never over a file that is there
/// and cannot be read or does not parse: that holds (PROTOCOL.md "A held engine"), since a new certificate would
/// turn away every device paired with this one.
pub(crate) fn load_or_make_tls(home: &Path) -> Result<Tls, TlsHeld> {
    let (cert_path, key_path) = (home.join("remote-cert.der"), home.join("remote-key.der"));
    let held = |file: &str, why: String| TlsHeld(Held { part: HeldPart::Certificate, file: file.into(), why });
    let cert = held_read(&cert_path).map_err(|w| held("remote-cert.der", w))?;
    let key = held_read(&key_path).map_err(|w| held("remote-key.der", w))?;
    let (cert, key) = match (cert, key) {
        (Some(c), Some(k)) => (c, k),
        // One of the two alone is of no use: without its key the certificate cannot be served, and a device that
        // trusted it must pair again either way. Both are made.
        _ => {
            // A self-signed certificate: nothing checks its names or dates; a device trusts its fingerprint.
            let made = rcgen::generate_simple_self_signed(vec!["lumen-next".to_string()])
                .map_err(|e| held("remote-cert.der", format!("a certificate could not be made ({e})")))?;
            let cert = made.cert.der().to_vec();
            let key = made.signing_key.serialize_der();
            write_private(&key_path, &key)
                .map_err(|e| held("remote-key.der", format!("it could not be written ({e})")))?;
            write_private(&cert_path, &cert)
                .map_err(|e| held("remote-cert.der", format!("it could not be written ({e})")))?;
            (cert, key)
        }
    };
    let fingerprint = sha256(&cert);
    let provider = lumen_tls::provider();
    let config = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| held("remote-cert.der", e.to_string()))?
        .with_no_client_auth()
        .with_single_cert(vec![CertificateDer::from(cert)], PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)))
        .map_err(|_| held("remote-key.der", "it does not read as this certificate's key".into()))?;
    Ok(Tls { acceptor: TlsAcceptor::from(Arc::new(config)), fingerprint })
}

/// Whether an IPv4 address is in 100.64.0.0/10, the shared range Tailscale gives each computer on a tailnet.
pub fn is_tailscale(ip: &Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 100 && (64..128).contains(&b)
}

/// Where the engine can be reached, most likely first: each private IPv4 address of this computer (192.168, then
/// 10, then 172.16 to 172.31), then its Tailscale address (100.64/10, REMOTE.md), then `<hostname>.local`, each with
/// the port. At most six.
pub fn reach_addresses(port: u16, hostname: &str) -> Vec<String> {
    reach_addresses_with(port, hostname, None)
}

/// r24-tailscale: [`reach_addresses`] with this computer's tailnet as the engine read it (`None`: not read, or no
/// Tailscale seen: an address in the shared range is taken as before).
pub fn reach_addresses_with(port: u16, hostname: &str, tailnet: Option<TailnetState>) -> Vec<String> {
    let mut ifs: Vec<(String, bool, Ipv4Addr)> = Vec::new();
    if let Ok(all) = if_addrs::get_if_addrs() {
        for i in all {
            if let IpAddr::V4(ip) = i.ip() {
                let down = matches!(
                    i.oper_status,
                    if_addrs::IfOperStatus::Down | if_addrs::IfOperStatus::NotPresent | if_addrs::IfOperStatus::LowerLayerDown
                );
                ifs.push((i.name, !down, ip));
            }
        }
    }
    order_addresses_with(&reachable_ips(&ifs), port, hostname, tailnet.as_ref())
}

/// Round 26 (item 19): the IPv4 addresses a phone could reach, from `(interface name, up, address)`. A private address
/// goes in only from an interface that is up and is not a virtual machine's or a container's own switch
/// ([`phone_reachable`]); a Tailscale address always does (the tailnet is read apart, TAILSCALE.md), and the rest are
/// left to [`order_addresses_with`] as before.
pub fn reachable_ips(ifs: &[(String, bool, Ipv4Addr)]) -> Vec<Ipv4Addr> {
    ifs.iter()
        .filter(|(name, up, ip)| !ip.is_private() || is_tailscale(ip) || phone_reachable(name, *up))
        .map(|(_, _, ip)| *ip)
        .collect()
}

/// The interfaces that virtual machines, WSL and containers make for themselves, by the names the systems give them:
/// Linux's and the BSDs' (`docker0`, `br-1a2b`, `veth…`, `virbr0`, `vboxnet0`, `vmnet1`, `lxdbr0`, `cni0`…), the
/// Mac's (`bridge100` for its VMs and Internet Sharing, `bridge0` the Thunderbolt bridge, `vmenet0`), and the words in
/// Windows' own names for its adapters ("vEthernet (WSL)", "vEthernet (Default Switch)", "VirtualBox Host-Only
/// Network", "VMware Network Adapter VMnet8"). A Hyper-V switch she made for her real network ("vEthernet (External)")
/// carries her computer's own address, so a `vEthernet` adapter is left out only by the names Windows gives its own.
const VIRTUAL_PREFIXES: &[&str] = &[
    "docker", "br-", "veth", "virbr", "vboxnet", "vmnet", "vmenet", "lxcbr", "lxdbr", "incusbr", "cni", "flannel",
    "cali", "podman", "kube", "weave", "bridge", "vnic", "vethernet (wsl", "vethernet (default switch", "vethernet (nat",
];
const VIRTUAL_WORDS: &[&str] = &["virtualbox", "vmware", "hyper-v", "docker", "wsl", "parallels", "vpcnet"];

/// Round 26 (item 19): whether a phone could be on the network of the interface `name` (up or down). The number alone
/// says nothing here: Hyper-V's and WSL's switch take any of 172.16/12 (her `172.20.80.1`), Docker's 172.17,
/// VirtualBox's 192.168.56, all private like a real network's. So the interface decides: never one that is down, nor
/// a virtual machine's or a container's own switch.
pub fn phone_reachable(name: &str, up: bool) -> bool {
    let n = name.trim().to_ascii_lowercase();
    // Linux's `veth…` pairs are a container's; Windows' "vEthernet (…)" begins the same way and is judged by the
    // switch's own name instead, so her own switch on the real network ("vEthernet (External)") stays.
    let virtual_prefix =
        VIRTUAL_PREFIXES.iter().any(|p| n.starts_with(p) && (*p != "veth" || !n.starts_with("vethernet")));
    up && !virtual_prefix && !VIRTUAL_WORDS.iter().any(|w| n.contains(w))
}

/// Round 26 (item 19): `link` with the addresses `now`, when they differ from its own and there is at least one;
/// everything else in it (the code, the fingerprint, the relay, the key) as it was.
pub fn relinked(link: &str, now: &[String]) -> Option<String> {
    let mut l = PairLink::parse(link).ok()?;
    if now.is_empty() || l.addresses == now {
        return None;
    }
    l.addresses = now.iter().take(MAX_ADDRESSES).cloned().collect();
    Some(l.to_link())
}

/// `reach_addresses` from a list of this computer's IPv4 addresses. A network's own addresses come first, since a
/// phone on the same network answers there soonest; the Tailscale address keeps its place even when there are more
/// of them than fit, so a phone away from the network still has a way in besides the relay.
pub fn order_addresses(all: &[Ipv4Addr], port: u16, hostname: &str) -> Vec<String> {
    order_addresses_with(all, port, hostname, None)
}

/// r24-tailscale (TAILSCALE.md): [`order_addresses`] with what the engine read of this computer's tailnet. Read and
/// on (and her switch on): its address and its MagicDNS name, after the network's own. Read and off, or her switch
/// off: no Tailscale route at all, and no address in the shared range (a stopped Tailscale's old one proves nothing).
pub fn order_addresses_with(all: &[Ipv4Addr], port: u16, hostname: &str, read: Option<&TailnetState>) -> Vec<String> {
    let mut ips: Vec<Ipv4Addr> = Vec::new();
    let mut found: Option<Ipv4Addr> = None;
    for ip in all {
        if ip.is_private() && !ips.contains(ip) {
            ips.push(*ip);
        } else if is_tailscale(ip) && found.is_none() {
            found = Some(*ip);
        }
    }
    let tail: Vec<String> = match read {
        Some(t) => crate::tailscale::link_routes(Some(t), port),
        None => found.map(|t| format!("{t}:{port}")).into_iter().collect(),
    };
    let rank = |ip: &Ipv4Addr| match ip.octets()[0] {
        192 => 0,
        10 => 1,
        _ => 2,
    };
    ips.sort_by_key(rank);
    let room = MAX_ADDRESSES - 1 - tail.len();
    let mut out: Vec<String> = ips.iter().take(room).map(|ip| format!("{ip}:{port}")).collect();
    out.extend(tail);
    // The mDNS name is the host name's first label ("Sams-Mac-Mini.lan" answers as "Sams-Mac-Mini.local").
    let host = hostname.split('.').next().unwrap_or("");
    if !host.is_empty() && host.len() <= 63 && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        out.push(format!("{host}.local:{port}"));
    }
    out
}

/// Binds the remote listener: `want` if given; else the port it took last time, then 47611, then any free one.
/// `Some(0)` is the last port, then any free one (for tests). Never Lumen's port or the local listener's.
fn bind_remote(bind: IpAddr, want: Option<u16>, last: Option<u16>) -> io::Result<std::net::TcpListener> {
    let try_bind = |p: u16| -> io::Result<std::net::TcpListener> {
        if p != 0 && (p == LUMEN_PORT || p == DEFAULT_PORT) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "that port is not for the remote listener"));
        }
        let l = std::net::TcpListener::bind(SocketAddr::new(bind, p))?;
        l.set_nonblocking(true)?;
        Ok(l)
    };
    if let Some(p) = want.filter(|p| *p != 0) {
        return try_bind(p);
    }
    // Some(0) wants any free port, but the same one again once it had one.
    let first = if want == Some(0) { None } else { Some(REMOTE_PORT) };
    for p in last.into_iter().chain(first) {
        if let Ok(l) = try_bind(p) {
            return Ok(l);
        }
    }
    try_bind(0)
}

impl State {
    /// The remote state as the protocol shows it.
    pub(crate) fn remote_state(&self) -> RemoteState {
        let mut devices: Vec<Device> = self.devices.values().map(|d| self.device_row(d)).collect();
        devices.sort_by(|a, b| a.paired_at.cmp(&b.paired_at).then_with(|| a.id.cmp(&b.id)));
        let r = &self.remote;
        let (tailscale, relay_stage, reach_hint) = self.tailnet_parts();
        RemoteState {
            enabled: r.enabled,
            port: if r.enabled { r.port } else { None },
            addresses: if r.enabled { r.addresses.clone() } else { vec![] },
            devices,
            pairing: r.pairing.as_ref().map(|p| Pairing {
                link: p.link.clone(),
                expires_at: p.expires_at,
                guest: p.guest.is_some(),
                thread_id: p.guest.as_ref().and_then(|g| g.thread_id.clone()),
            }),
            relay: self.relay_state(),
            lumen_relay: Some(self.lumen_relay()),
            tailscale,
            relay_stage,
            reach_hint,
        }
    }

    /// A paired device as Settings → Devices shows it, with how its live connection is protected (CRYPTO.md "Links").
    pub(crate) fn device_row(&self, d: &DeviceRecord) -> Device {
        let pq = self.device_pq(&d.id);
        Device {
            thread_id: d.guest.as_ref().and_then(|g| g.thread_id.clone()),
            id: d.id.clone(),
            name: d.name.clone(),
            os: d.os,
            paired_at: d.paired_at,
            last_seen_at: d.last_seen_at,
            online: pq.is_some(),
            pq: pq.flatten(),
            pq_seen: self.pq.seen(&d.id),
            pq_refused_at: self.pq.refused_at(&d.id),
        }
    }

    /// A device's live connections: `None` when it has none; else whether they are all post-quantum (`Some(None)`
    /// for one without TLS, which a device never has).
    pub(crate) fn device_pq(&self, id: &str) -> Option<Option<bool>> {
        let mut out: Option<Option<bool>> = None;
        for c in self.conns.values().filter(|c| c.device.as_deref() == Some(id)) {
            out = Some(match (out, c.pq) {
                (None, pq) => pq,
                (Some(a), b) => a.zip(b).map(|(a, b)| a && b),
            });
        }
        out
    }

    /// Sends the `remote` event to the local connections that have synced.
    pub(crate) fn emit_remote(&mut self) {
        let remote = self.remote_state();
        self.emit(Event::Remote(RemoteEvent { remote }));
    }

    /// Round 26 (item 19): a waiting code's link remade with this computer's addresses as they are now, when they
    /// changed since it was made (another network, a new address, an adapter gone): the same code, fingerprint, relay
    /// and key, so the card in view shows a link that works and one scanned before still pairs. Whether it changed. A
    /// link with no address at all can't be read, so the old one stays then.
    pub(crate) fn relink_pairing(&mut self) -> bool {
        let now = self.remote.addresses.clone();
        let Some(p) = self.remote.pairing.as_mut() else { return false };
        match relinked(&p.link, &now) {
            Some(l) => {
                p.link = l;
                true
            }
            None => false,
        }
    }

    pub(crate) fn pending_guest(&self) -> Option<&RemotePairGuestParams> {
        self.remote.pairing.as_ref()?.guest.as_ref()
    }

    /// Voids the waiting code, if any, and its expiry timer.
    pub(crate) fn void_code(&mut self) -> bool {
        if let Some(t) = self.remote.expiry.take() {
            t.abort();
        }
        self.remote.pairing.take().is_some()
    }

    /// The device with this token, if any.
    pub(crate) fn device_for_token(&self, token: &str) -> Option<String> {
        let hash = hex(&sha256(token.as_bytes()));
        let mut found = None;
        // Every record is compared, and in constant time. A rotated token that waits to be confirmed is taken too
        // (CRYPTO.md "Links"): the device kept it and its confirmation was lost.
        for d in self.devices.values() {
            let next = d.next_token_hash.as_deref().is_some_and(|n| same_secret(n.as_bytes(), hash.as_bytes()));
            if same_secret(d.token_hash.as_bytes(), hash.as_bytes()) | next {
                found = Some(d.id.clone());
            }
        }
        // SET.md: a device of the set is taken on every computer of it by its token's hash, which its signed add carries.
        if found.is_none() {
            found = self.set.view.by_token_hash(&hash).map(|m| m.member.id.clone());
        }
        found
    }
}

impl Engine {
    pub(crate) fn tls(&self) -> ApiResult<(TlsAcceptor, [u8; 32])> {
        let mut t = self.tls.lock().unwrap_or_else(|p| p.into_inner());
        if t.is_none() {
            match load_or_make_tls(&self.home) {
                Ok(made) => *t = Some(made),
                Err(TlsHeld(h)) => {
                    let msg = format!("the certificate is held: {} {}", h.file, h.why);
                    eprintln!("lumen-engine: {msg}; it is left as it is");
                    self.hold_file(h);
                    return Err(ApiError::new(ErrorCode::Unavailable, msg));
                }
            }
        }
        let t = t.as_ref().expect("made");
        Ok((t.acceptor.clone(), t.fingerprint))
    }

    /// Holds one of the engine's own files (PROTOCOL.md "A held engine"): it stays as it is, and the engine's info
    /// says so to every connection that says hello or syncs from now on.
    pub(crate) fn hold_file(&self, h: Held) {
        let mut held = self.held.lock().unwrap_or_else(|p| p.into_inner());
        if !held.iter().any(|x| x.file == h.file) {
            held.push(h);
        }
    }

    /// The engine's info as it stands now: with what it holds.
    pub(crate) fn info_now(&self) -> EngineInfo {
        let held = self.held.lock().unwrap_or_else(|p| p.into_inner()).clone();
        EngineInfo { held, ..self.info.clone() }
    }

    /// The certificate's fingerprint, base64url, making the certificate if there is none yet.
    pub fn remote_fingerprint(&self) -> Option<String> {
        self.tls().ok().map(|(_, f)| b64url_encode(&f))
    }

    /// Turns the listener on (under the lock). Does nothing when it is on.
    pub(crate) fn remote_on(self: &Arc<Self>, st: &mut State) -> ApiResult<()> {
        if st.remote.enabled {
            return Ok(());
        }
        let (acceptor, _) = self.tls()?;
        let std_listener = bind_remote(self.remote_bind, self.remote_port, st.remote.port).map_err(|e| {
            ApiError::new(ErrorCode::Unavailable, format!("the remote listener could not be opened: {e}"))
        })?;
        let port = std_listener.local_addr().map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?.port();
        let listener =
            TcpListener::from_std(std_listener).map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
        st.remote.enabled = true;
        st.remote.port = Some(port);
        st.remote.addresses = reach_addresses_with(port, &st.host, st.tailnet_for_links());
        st.remote.task = Some(tokio::spawn(crate::server::serve_remote(self.clone(), listener, acceptor)));
        self.store.put_meta("remoteEnabled", "1".into());
        self.store.put_meta("remotePort", port.to_string());
        // r24-tailscale: the tailnet is read (in its own task, after this lock is let go); the addresses follow it.
        {
            let e = self.clone();
            tokio::spawn(async move { e.tailnet_refresh(false) });
        }
        // With a relay set, the host connection to it too. A relay that cannot be started (its key unreadable) is
        // said in the log; the listener stays on.
        if let Err(e) = self.relay_start_set(st) {
            eprintln!("lumen-engine: the relay: {}", e.message);
        }
        Ok(())
    }

    /// Turns the listener off (under the lock): the port closes, the waiting code is voided and every device's
    /// connection is dropped. They stay paired.
    pub(crate) fn remote_off(&self, st: &mut State) {
        if let Some(t) = st.remote.task.take() {
            t.abort();
        }
        let guest = st.pending_guest().is_some();
        st.void_code();
        if guest {
            self.emit_set(st);
        }
        st.remote.enabled = false;
        st.remote.relay.stop();
        st.drop_device_conns(None);
        self.store.put_meta("remoteEnabled", "0".into());
    }

    /// Stops the listener's tasks, for a shutdown; what is remembered stays as it is.
    pub fn remote_shutdown(&self) {
        let mut st = self.lock();
        if let Some(t) = st.remote.task.take() {
            t.abort();
        }
        if let Some(t) = st.remote.expiry.take() {
            t.abort();
        }
        st.remote.relay.stop();
    }

    /// Whether a timer is held for a waiting code: only while a code waits.
    pub fn remote_timer_alive(&self) -> bool {
        self.lock().remote.expiry.as_ref().is_some_and(|t| !t.is_finished())
    }

    /// Unauthenticated connections on the remote listener now.
    pub fn remote_strangers(&self) -> usize {
        self.unauthed.load(Ordering::SeqCst)
    }

    pub(crate) fn remote_get(&self) -> RemoteState {
        let mut st = self.lock();
        if st.remote.enabled
            && let Some(port) = st.remote.port
        {
            st.remote.addresses = reach_addresses_with(port, &st.host, st.tailnet_for_links());
            // Round 26 (item 19): the pairing card asks again while it is open; a link made on another network is
            // remade, and every app showing it is told.
            if st.relink_pairing() {
                st.emit_remote();
            }
        }
        st.remote_state()
    }

    /// `remote.set`: the listener on or off, and the relay's address (`""` for none); each only when given.
    pub(crate) fn remote_set(self: &Arc<Self>, enabled: Option<bool>, relay: Option<&str>) -> ApiResult<RemoteState> {
        let mut st = self.lock();
        let mut changed = false;
        if let Some(r) = relay {
            changed |= self.relay_set(&mut st, r)?;
        }
        if enabled == Some(true) && !st.remote.enabled {
            self.remote_on(&mut st)?;
            changed = true;
        } else if enabled == Some(false) && st.remote.enabled {
            self.remote_off(&mut st);
            changed = true;
        }
        if changed {
            st.emit_remote();
            crate::set::link::tell_reach(self, &mut st, None);
        }
        Ok(st.remote_state())
    }

    /// Whether a host connection to a relay is kept now (for the tests of idle CPU).
    pub fn relay_kept(&self) -> bool {
        !self.lock().remote.relay.tasks.is_empty()
    }

    pub(crate) fn remote_pair_start(self: &Arc<Self>) -> ApiResult<RemoteState> {
        self.start_code(None)
    }

    pub(crate) fn start_code(self: &Arc<Self>, guest: Option<RemotePairGuestParams>) -> ApiResult<RemoteState> {
        let mut st = self.lock();
        if let Some(scope) = &guest {
            if !st.set.loaded {
                return Err(ApiError::new(ErrorCode::Unavailable, "Guest pairing is unavailable"));
            }
            if scope.thread_id.as_deref().is_some_and(|id| !st.shareable_thread(id)) {
                return Err(ApiError::bad("Choose a conversation on this computer"));
            }
        }
        let update_set = guest.is_some() || st.pending_guest().is_some();
        self.remote_on(&mut st)?;
        let (_, fingerprint) = self.tls()?;
        if let Some(port) = st.remote.port {
            st.remote.addresses = reach_addresses_with(port, &st.host, st.tailnet_for_links());
        }
        st.void_code();
        let code = new_code();
        let expires_at = self.clock.now() + CODE_LIFE_MS;
        let link = PairLink {
            addresses: st.remote.addresses.clone(),
            fingerprint,
            code: code.clone(),
            relay: st.link_relay(),
            // R20-PQ-IDS: the engine's ML-DSA-65 key, which its `pair` reply proves.
            pq: st.set.pq.as_ref().map(|k| k.fingerprint()),
        }
        .to_link();
        st.remote.pairing = Some(PairCode { guest, code: code.clone(), expires_at, tries: 0, link });
        // The one timer: when the code runs out it is voided and the local apps are told.
        let me = self.clone();
        st.remote.expiry = Some(tokio::spawn(async move {
            let wait = (expires_at - me.clock.now()).max(0) as u64;
            tokio::time::sleep(Duration::from_millis(wait)).await;
            let mut st = me.lock();
            if st.remote.pairing.as_ref().is_some_and(|p| p.code == code) {
                let expired = st.remote.pairing.take();
                st.remote.expiry = None;
                if expired.is_some_and(|p| p.guest.is_some()) {
                    me.emit_set(&mut st);
                }
                st.emit_remote();
            }
        }));
        if update_set {
            self.emit_set(&mut st);
        }
        st.emit_remote();
        Ok(st.remote_state())
    }

    pub(crate) fn remote_pair_cancel(&self) -> RemoteState {
        let mut st = self.lock();
        self.cancel_code(&mut st);
        st.remote_state()
    }

    pub(crate) fn cancel_code(&self, st: &mut State) {
        let guest = st.pending_guest().is_some();
        if st.void_code() {
            if guest {
                self.emit_set(st);
            }
            st.emit_remote();
        }
    }

    pub(crate) fn device_update(&self, p: DeviceUpdateParams) -> ApiResult<()> {
        let name = p.name.trim();
        if name.is_empty() {
            return Err(ApiError::bad("the name is empty"));
        }
        let name: String = name.chars().take(100).collect();
        let mut st = self.lock();
        let d = st.devices.get_mut(&p.id).ok_or_else(|| ApiError::not_found("no such device"))?;
        if d.name != name {
            d.name = name;
            let rec = d.clone();
            self.store.put_device(&rec);
            st.emit_remote();
        }
        Ok(())
    }

    /// Unpairs a device: its token stops working at once and its connections are dropped, except `keep` (the
    /// connection of a device leaving by itself, which is closed after its reply).
    pub(crate) fn device_forget(&self, id: &str, keep: Option<u64>) -> ApiResult<()> {
        let mut st = self.lock();
        if st.devices.remove(id).is_none() {
            return Err(ApiError::not_found("no such device"));
        }
        self.store.delete_device(id);
        let store = st.store.clone();
        st.pq.forget(&store, id);
        st.drop_device_conns_except(id, keep);
        if st.set.guests.remove(id) {
            self.set_save(&st);
            self.emit_set(&mut st);
        }
        st.emit_remote();
        Ok(())
    }

    /// CRYPTO.md "Links": the downgrade guard for a device saying hello or pairing on a connection whose TLS was
    /// post-quantum (`pq`) or classic. `Err` is the reply that refuses it: `unavailable`, not `unauthorized`, so an
    /// older build keeps its pairing and tries again quietly, and gets in once it is updated.
    pub(crate) fn device_guard(&self, st: &mut State, id: &str, pq: bool) -> ApiResult<bool> {
        let store = st.store.clone();
        let now = self.clock.now();
        match st.pq.check(&store, id, pq, now) {
            crate::pq::Verdict::Go { changed } => Ok(changed),
            crate::pq::Verdict::Refuse => {
                eprintln!("lumen-engine: device {id} connected without post-quantum protection after it had with it; refused");
                st.emit_remote();
                if st.set.is_member(id) {
                    self.emit_set(st);
                }
                Err(ApiError::new(ErrorCode::Unavailable, crate::pq::REFUSED))
            }
        }
    }

    /// A hello with the token a rotation gave (its confirmation was lost): that token is the device's now, and the old
    /// one dies.
    pub(crate) fn token_promote(&self, st: &mut State, id: &str, token: &str) {
        let hash = hex(&sha256(token.as_bytes()));
        if let Some(d) = st.devices.get_mut(id)
            && d.next_token_hash.as_deref().is_some_and(|n| same_secret(n.as_bytes(), hash.as_bytes()))
        {
            d.token_hash = hash;
            d.next_token_hash = None;
            d.token_pq = true;
            let rec = d.clone();
            self.store.put_device(&rec);
        }
    }

    /// `hello` on a connection: whether it is post-quantum (for `EngineInfo.pq`), and a new token when this device's
    /// crossed a classic link and the connection is post-quantum now (CRYPTO.md "Links"). Not for a member device of
    /// a set: its token's hash is signed into the set's list, which every computer of the set takes it by.
    pub(crate) fn hello_pq(&self, conn: u64, rotate: bool) -> (Option<bool>, Option<String>) {
        let mut st = self.lock();
        let Some((device, pq)) = st.conns.get(&conn).map(|c| (c.device.clone(), c.pq)) else { return (None, None) };
        let Some(device) = device else { return (pq, None) };
        if !rotate || pq != Some(true) || st.set.view.member(&device).is_some() {
            return (pq, None);
        }
        let Some(d) = st.devices.get_mut(&device).filter(|d| !d.token_pq) else { return (pq, None) };
        let token = b64url_encode(&random_bytes::<32>());
        // A new one each time it is asked (a lost reply leaves no token the device has but the old one).
        d.next_token_hash = Some(hex(&sha256(token.as_bytes())));
        let rec = d.clone();
        self.store.put_device(&rec);
        (pq, Some(token))
    }

    /// `device.tokenSaved`: the device has kept the new token; the old one dies now. Only on a post-quantum
    /// connection; nothing to do when no new token waits.
    pub(crate) fn device_token_saved(&self, conn: u64) -> ApiResult<()> {
        let mut st = self.lock();
        let (device, pq) = st.conns.get(&conn).map(|c| (c.device.clone(), c.pq)).unwrap_or_default();
        let Some(device) = device else { return Err(ApiError::bad("this connection is not a device")) };
        if pq != Some(true) {
            return Err(ApiError::bad("not on a post-quantum connection"));
        }
        if let Some(d) = st.devices.get_mut(&device)
            && let Some(next) = d.next_token_hash.take()
        {
            d.token_hash = next;
            d.token_pq = true;
            let rec = d.clone();
            self.store.put_device(&rec);
            eprintln!("lumen-engine: device {device} has a new token, issued post-quantum; the old one is dead");
        }
        Ok(())
    }

    /// `pair`: checks the code and, when it is right, makes the device. The code is voided either way once it is
    /// used, and after five wrong tries.
    pub(crate) fn pair_device(&self, st: &mut State, p: &PairParams, pq: bool) -> ApiResult<(DeviceRecord, String)> {
        let now = self.clock.now();
        let unauthorized = |m: &str| ApiError::new(ErrorCode::Unauthorized, m);
        let Some(code) = st.remote.pairing.as_mut() else { return Err(unauthorized("no code is waiting")) };
        if code.expires_at <= now {
            self.cancel_code(st);
            return Err(unauthorized("the code has run out"));
        }
        let given = p.code.trim().to_ascii_uppercase();
        if !same_secret(given.as_bytes(), code.code.as_bytes()) {
            code.tries += 1;
            if code.tries >= CODE_TRIES {
                self.cancel_code(st);
            }
            return Err(unauthorized("wrong code"));
        }
        let guest = code.guest.clone();
        if let Some(scope) = &guest
            && (!st.set.loaded || scope.thread_id.as_deref().is_some_and(|id| !st.shareable_thread(id)))
        {
            self.cancel_code(st);
            return Err(unauthorized("This invitation is no longer available"));
        }
        st.void_code();
        let token = b64url_encode(&random_bytes::<32>());
        let name: String = p.device.name.trim().chars().take(100).collect();
        let rec = DeviceRecord {
            guest,
            id: crate::util::new_id("d"),
            name: if name.is_empty() { "Device".into() } else { name },
            os: if p.device.os == DeviceOs::Unknown { DeviceOs::Android } else { p.device.os },
            paired_at: now,
            last_seen_at: Some(now),
            token_hash: hex(&sha256(token.as_bytes())),
            next_token_hash: None,
            // Issued inside a post-quantum session: never rotated. A classic one is, once the device updates.
            token_pq: pq,
        };
        self.store.put_device(&rec);
        st.devices.insert(rec.id.clone(), rec.clone());
        Ok((rec, token))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reach_addresses_end_with_the_local_name() {
        for (name, want) in [
            ("Sams-Mac-Mini.lan", Some("Sams-Mac-Mini.local:47611")),
            ("workpc", Some("workpc.local:47611")),
            ("workpc.local", Some("workpc.local:47611")),
            ("Sam's Mac", None),
            ("", None),
        ] {
            let a = reach_addresses(47611, name);
            assert!(a.len() <= MAX_ADDRESSES);
            assert!(a.iter().all(|x| x.ends_with(":47611")));
            assert_eq!(a.iter().find(|x| x.contains(".local")).map(String::as_str), want, "{name}");
        }
    }

    #[test]
    fn tailscale_is_100_64_to_100_127() {
        for (ip, want) in [
            ([100, 64, 0, 1], true),
            ([100, 101, 7, 9], true),
            ([100, 127, 255, 254], true),
            ([100, 63, 0, 1], false),
            ([100, 128, 0, 1], false),
            ([10, 64, 0, 1], false),
        ] {
            assert_eq!(is_tailscale(&Ipv4Addr::from(ip)), want, "{ip:?}");
        }
    }

    #[test]
    fn the_link_carries_the_tailscale_address_after_the_network_s_own() {
        let ip = |a: [u8; 4]| Ipv4Addr::from(a);
        // A Mac on Wi-Fi with Tailscale: the network's address, then the tailnet's, then the .local name. Loopback,
        // link-local and public addresses never go in.
        let a = order_addresses(
            &[ip([127, 0, 0, 1]), ip([100, 101, 7, 9]), ip([169, 254, 1, 2]), ip([192, 168, 1, 20]), ip([8, 8, 8, 8])],
            47611,
            "Sams-Mac-Mini.lan",
        );
        assert_eq!(a, ["192.168.1.20:47611", "100.101.7.9:47611", "Sams-Mac-Mini.local:47611"]);
        // Only Tailscale (a server with no private network).
        assert_eq!(order_addresses(&[ip([100, 70, 0, 3])], 47611, ""), ["100.70.0.3:47611"]);
        // More private addresses than fit: the Tailscale one keeps its place, one only, and six at most.
        let many: Vec<Ipv4Addr> =
            (1..=8).map(|n| ip([10, 0, 0, n])).chain([ip([100, 64, 0, 1]), ip([100, 64, 0, 2])]).collect();
        let a = order_addresses(&many, 47611, "workpc");
        assert_eq!(a.len(), MAX_ADDRESSES);
        assert_eq!(a.iter().filter(|x| x.starts_with("100.")).count(), 1);
        assert_eq!(a[MAX_ADDRESSES - 2], "100.64.0.1:47611");
        assert_eq!(a[MAX_ADDRESSES - 1], "workpc.local:47611");
        // And the link those make reads back whole.
        let link =
            PairLink { addresses: a.clone(), fingerprint: [7; 32], code: "A".repeat(CODE_LEN), relay: None, pq: None };
        assert_eq!(PairLink::parse(&link.to_link()).map(|l| l.addresses), Ok(a));
    }

    #[test]
    fn the_link_carries_the_magicdns_name_and_drops_a_stopped_tailnet() {
        // r24-tailscale: read and on, the tailnet's address and its MagicDNS name, after the network's own.
        let ip = |o: [u8; 4]| Ipv4Addr::from(o);
        let on = TailnetState {
            on: true,
            use_it: true,
            name: Some("workpc.tail1234.ts.net".into()),
            addresses: vec!["100.101.7.9".into(), "fd7a:115c:a1e0::1".into()],
            how: TailnetHow::App,
            exit_node: None,
            at: 1,
        };
        let a = order_addresses_with(&[ip([192, 168, 1, 20]), ip([100, 101, 7, 9])], 47611, "workpc", Some(&on));
        assert_eq!(a, ["192.168.1.20:47611", "100.101.7.9:47611", "workpc.tail1234.ts.net:47611", "workpc.local:47611"]);
        // Six at most, and both Tailscale routes keep their place.
        let many: Vec<Ipv4Addr> = (1..=8).map(|i| ip([192, 168, 1, i])).collect();
        let a = order_addresses_with(&many, 47611, "workpc", Some(&on));
        assert_eq!(a.len(), MAX_ADDRESSES);
        assert_eq!(&a[MAX_ADDRESSES - 3..MAX_ADDRESSES - 1], ["100.101.7.9:47611", "workpc.tail1234.ts.net:47611"]);
        // Stopped: its old address on the adapter is not carried, nor anything in the range.
        let stopped = TailnetState { on: false, addresses: vec![], ..on.clone() };
        let a = order_addresses_with(&[ip([192, 168, 1, 20]), ip([100, 101, 7, 9])], 47611, "workpc", Some(&stopped));
        assert_eq!(a, ["192.168.1.20:47611", "workpc.local:47611"]);
        // Her switch off: the same.
        let off = TailnetState { use_it: false, ..on };
        let a = order_addresses_with(&[ip([100, 101, 7, 9])], 47611, "", Some(&off));
        assert!(a.is_empty());
    }

    #[test]
    fn the_link_leaves_out_virtual_switches_and_interfaces_that_are_down() {
        // Round 26, item 19: her PC (her picture) had `192.168.1.100`, WSL's switch `172.20.80.1` and `DELTA.local` in
        // its link. The switch goes; the network, Tailscale and the .local name stay.
        let ip = |o: [u8; 4]| Ipv4Addr::from(o);
        let i = |n: &str, up: bool, o: [u8; 4]| (n.to_string(), up, ip(o));
        let hers = [
            i("Ethernet", true, [192, 168, 1, 100]),
            i("vEthernet (WSL (Hyper-V firewall))", true, [172, 20, 80, 1]),
            i("Tailscale", true, [100, 101, 7, 9]),
            i("Loopback Pseudo-Interface 1", true, [127, 0, 0, 1]),
        ];
        let a = order_addresses(&reachable_ips(&hers), 47611, "DELTA");
        assert_eq!(a, ["192.168.1.100:47611", "100.101.7.9:47611", "DELTA.local:47611"]);
        // The same machine's Default Switch, Docker's NAT, VirtualBox and VMware: each left out.
        for n in [
            "vEthernet (Default Switch)",
            "vEthernet (nat)",
            "VirtualBox Host-Only Network",
            "VMware Network Adapter VMnet8",
            "docker0",
            "br-1a2b3c4d5e6f",
            "veth12ab34",
            "virbr0",
            "vboxnet0",
            "vmnet1",
            "lxdbr0",
            "cni0",
            "bridge100",
            "vmenet0",
        ] {
            assert!(!phone_reachable(n, true), "{n}");
            assert!(reachable_ips(&[i(n, true, [172, 17, 0, 1])]).is_empty(), "{n}");
        }
        // A real network's interface, on each system, and her own Hyper-V switch on the real network.
        for n in ["en0", "en1", "eth0", "enp3s0", "wlan0", "wlp2s0", "br0", "Wi-Fi", "Ethernet 2", "vEthernet (External)"] {
            assert!(phone_reachable(n, true), "{n}");
        }
        // An interface that is down is never tried, whatever it is.
        assert!(!phone_reachable("en0", false));
        assert_eq!(reachable_ips(&[i("en0", false, [192, 168, 1, 20]), i("en1", true, [10, 0, 0, 5])]), [ip([10, 0, 0, 5])]);
        // A Tailscale address stays though its adapter's name says nothing (a Mac's utun), and a link-local one is
        // never carried (order_addresses leaves it out).
        let mac = [i("utun4", true, [100, 101, 7, 9]), i("en0", true, [169, 254, 3, 4]), i("en0", true, [192, 168, 1, 20])];
        assert_eq!(order_addresses(&reachable_ips(&mac), 47611, "Sams-Mac-Mini"), [
            "192.168.1.20:47611",
            "100.101.7.9:47611",
            "Sams-Mac-Mini.local:47611"
        ]);
        // With only virtual switches, the link still has the .local name (and the relay, when set).
        assert_eq!(order_addresses(&reachable_ips(&[i("docker0", true, [172, 17, 0, 1])]), 47611, "workpc"), ["workpc.local:47611"]);
    }

    #[test]
    fn a_waiting_link_is_remade_when_the_addresses_change() {
        // Round 26, item 19: the card in view follows the network; the code, fingerprint, relay and key stay.
        let old = PairLink {
            addresses: vec!["192.168.1.100:47611".into(), "172.20.80.1:47611".into(), "DELTA.local:47611".into()],
            fingerprint: [7; 32],
            code: "K7Q2MZ4XWA3PB6RJ5TN2LC7YDE".into(),
            relay: Some(LinkRelay { address: "relay.example".into(), host_id: "a".repeat(32) }),
            pq: Some([5; 32]),
        };
        let now: Vec<String> = vec!["10.0.0.7:47611".into(), "DELTA.local:47611".into()];
        let made = PairLink::parse(&relinked(&old.to_link(), &now).expect("remade")).unwrap();
        assert_eq!(made, PairLink { addresses: now.clone(), ..old.clone() });
        // The same addresses, or none at all: the link stays as it is.
        assert_eq!(relinked(&old.to_link(), &old.addresses), None);
        assert_eq!(relinked(&old.to_link(), &[]), None);
        assert_eq!(relinked("not a link", &now), None);
    }

    #[test]
    fn codes_are_base32() {
        let c = new_code();
        assert_eq!(c.len(), CODE_LEN);
        assert!(c.bytes().all(|b| BASE32.contains(&b)));
        assert_ne!(new_code(), c);
    }
}
