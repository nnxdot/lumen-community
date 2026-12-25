//! The set (`docs/SET.md`): the person's own devices and computers. Every computer keeps the list (`set.json` in the
//! data folder); a change is a statement signed by a member, applied at once and carried to every linked computer;
//! a removal always wins. A member can do everything on every computer; a guest is paired with one computer for its
//! threads only.
//!
//! - [`list`]: the statements and the list worked out from them.
//! - [`link`]: one held connection to each other computer of the set, direct or through the relay.
//! - [`door`]: what a computer shows of the others and passes on to them.

pub mod door;
pub mod heard;
pub mod link;
pub mod list;
/// Search across the set's computers (REMOTE.md, round 9).
mod search;
pub(crate) mod spending;

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};

use lumen_client::pq::PqKey;
use lumen_proto::{link::b64url_encode, *};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    store::DeviceRecord,
    util::new_id,
};

pub use list::View;

/// This device's or computer's own place in the set (SET.md, "What other lanes may call").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetMe {
    pub member_id: Id,
    pub set_id: String,
    pub kind: MemberKind,
    pub public_key: [u8; 32],
}

/// How another computer stands, as [`Engine::set_computers`] gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkState {
    This,
    Direct,
    Relay,
    Connecting,
    Unreachable { since: Time, why: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SetComputer {
    pub member: Member,
    pub is_self: bool,
    pub reach: Option<Reach>,
    pub state: LinkState,
}

/// The member key: Ed25519, kept as `relay-key.der` (the relay's host key is the same key).
pub(crate) struct MemberKey {
    pub pair: Ed25519KeyPair,
}

impl MemberKey {
    pub fn load(home: &Path) -> std::io::Result<MemberKey> {
        let path = home.join("relay-key.der");
        lumen_relay_link::HostKey::load_or_make(&path)?;
        let bytes = std::fs::read(&path)?;
        let pair = Ed25519KeyPair::from_pkcs8_maybe_unchecked(&bytes)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, format!("not an Ed25519 key: {e}")))?;
        Ok(MemberKey { pair })
    }
    pub fn public(&self) -> [u8; 32] {
        self.pair.public_key().as_ref().try_into().expect("32 bytes")
    }
    pub fn public_b64(&self) -> String {
        b64url_encode(self.pair.public_key().as_ref())
    }
    pub fn sign(&self, msg: &[u8]) -> [u8; 64] {
        self.pair.sign(msg).as_ref().try_into().expect("64 bytes")
    }
}

/// R20-PQ-IDS: the member key's post-quantum partner, `member-pq.key` beside `relay-key.der`: the 32-byte seed of an
/// ML-DSA-65 key (FIPS 204's ξ), owner-only like the other. Made the first time; never made again over a file that is
/// there and cannot be read (that would give this computer a second key, and the set would take nothing new from it).
pub(crate) const PQ_KEY_FILE: &str = "member-pq.key";

/// R20-PQ-IDS, tests only: what an engine from before round 20 makes of statements it hears: it has no `pqsig` or
/// `pq` field, and reads a `pqkey` as `unknown`.
pub(crate) fn as_before_pq(statements: Vec<Statement>) -> Vec<Statement> {
    statements
        .into_iter()
        .map(|mut s| {
            s.pqsig.clear();
            s.member.pq = None;
            if s.kind == StatementKind::PqKey {
                s.kind = StatementKind::Unknown;
            }
            s
        })
        .collect()
}

/// R20-PQ-IDS: the post-quantum keys of the devices paired here, by device id.
pub(crate) const DEVICE_PQ_FILE: &str = "device-pq.json";

fn load_device_pq(home: &Path) -> HashMap<Id, String> {
    let Ok(b) = std::fs::read(home.join(DEVICE_PQ_FILE)) else { return HashMap::new() };
    serde_json::from_slice::<Value>(&b)
        .ok()
        .and_then(|v| serde_json::from_value(v.get("devices")?.clone()).ok())
        .unwrap_or_default()
}

pub(crate) fn load_pq_key(home: &Path) -> Result<PqKey, String> {
    let path = home.join(PQ_KEY_FILE);
    match crate::remote::held_read(&path)? {
        Some(b) => PqKey::from_seed_bytes(&b).ok_or_else(|| "it is not a 32-byte seed".to_string()),
        None => {
            let (k, seed) = PqKey::make();
            write_private(&path, &seed).map_err(|e| format!("it could not be written ({e})"))?;
            Ok(k)
        }
    }
}

/// How another computer stands while it has no link.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Waiting {
    Connecting,
    Unreachable { since: Time, why: String },
}

/// A join waiting for a member's answer: the connection that asks waits on `answer`.
pub(crate) struct Ask {
    pub ask: JoinAsk,
    pub answer: Option<tokio::sync::oneshot::Sender<bool>>,
}

/// What the engine keeps about the set, under the state's lock.
#[derive(Default)]
pub(crate) struct SetRt {
    pub loaded: bool,
    pub me: Id,
    pub statements: Vec<Statement>,
    pub view: View,
    /// This computer's guests (device ids, paired here by a guest code).
    pub guests: HashSet<Id>,
    /// How each computer can be reached, as last heard.
    pub reach: HashMap<Id, Reach>,
    pub key: Option<Arc<MemberKey>>,
    /// R20-PQ-IDS: the member key's ML-DSA-65 partner (`None` when `member-pq.key` is held: Ed25519 alone then).
    pub pq: Option<Arc<PqKey>>,
    /// R20-PQ-IDS: the ML-DSA-65 keys of devices paired here, by device id, as their own connections gave them
    /// (`device-pq.json`): a guest's, and a member's before its `pqkey` is in the list.
    pub device_pq: HashMap<Id, String>,
    /// R20-PQ-IDS, tests only (`Config::test_before_pq`): acts as an engine from before round 20.
    pub before_pq: bool,
    /// Links up now, by the other computer's member id.
    pub links: HashMap<Id, link::LinkRt>,
    /// Connections that are links, by connection id: the other computer's member id.
    pub peer_conns: HashMap<u64, Id>,
    /// The task that keeps trying each other computer.
    pub dialers: HashMap<Id, link::Dialer>,
    pub waiting: HashMap<Id, Waiting>,
    /// What each other computer has, as it last said: shells only.
    pub peers: HashMap<Id, door::PeerCache>,
    /// Which computer each thread, project, request, terminal and upload of another computer is on.
    pub index: HashMap<Id, Id>,
    /// Preview sockets opened on another computer through this one (PREVIEW.md over the set): its member id, and
    /// the connection here that opened each, which alone hears its messages.
    pub sockets: HashMap<Id, (Id, u64)>,
    /// A socket's messages that came over the link before the reply that named it (its server spoke first): held
    /// until that reply is in, by socket id, with the computer they came from.
    pub early: HashMap<Id, (Id, Vec<Event>)>,
    /// Computers whose join is going on as a link right now (either end of it): their dialer waits for that link
    /// rather than dial at once, which would make two links and drop one with what was asked on it.
    pub coming: HashSet<Id>,
    pub asks: Vec<Ask>,
    pub joining: Option<Joining>,
    pub next_link: u64,
    /// A device leaving by itself: its own connection, closed after its reply.
    pub leaving: Option<u64>,
    /// For tests: the addresses this computer says it has, in place of its own (none: only its relay).
    pub test_addresses: Option<Vec<String>>,
    /// JOIN.md: which removals each computer of the set has said it holds (`heard`).
    pub heard: HashMap<Id, BTreeSet<String>>,
}

/// `set.json`.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetFile {
    v: u32,
    me: Id,
    set_id: String,
    statements: Vec<Statement>,
    #[serde(default)]
    guests: Vec<Id>,
    #[serde(default)]
    reach: HashMap<Id, Reach>,
    /// JOIN.md: which removals each computer has said it holds.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    heard: HashMap<Id, BTreeSet<String>>,
}

impl SetRt {
    pub fn is_member(&self, id: &str) -> bool {
        !self.guests.contains(id) && self.view.is_member(id)
    }
    pub fn my_member(&self) -> Option<&Member> {
        self.view.member(&self.me)
    }
    /// The other computers of the set, by member id.
    pub fn others(&self) -> Vec<Id> {
        self.view.computers().filter(|m| m.member.id != self.me).map(|m| m.member.id.clone()).collect()
    }
    pub fn is_peer_conn(&self, conn: u64) -> bool {
        self.peer_conns.contains_key(&conn)
    }
}

/// The context strings other lanes may not use.
fn reserved(context: &str) -> bool {
    context.starts_with("lumen-set-") || context.starts_with("lumen-relay-")
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    {
        let mut f = crate::util::create_private(&tmp)?;
        std::io::Write::write_all(&mut f, bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)
}

pub(crate) fn unavailable(m: impl Into<String>) -> ApiError {
    ApiError::new(ErrorCode::Unavailable, m)
}

pub(crate) fn unauthorized(m: impl Into<String>) -> ApiError {
    ApiError::new(ErrorCode::Unauthorized, m)
}

impl State {
    /// Missing and unclassified connections are excluded from member-only data too.
    pub(crate) fn conn_is_guest(&self, conn: u64) -> bool {
        !matches!(self.guest_scope(conn), Ok(None))
    }
}

impl Engine {
    fn set_file(&self) -> PathBuf {
        self.home.join("set.json")
    }

    /// Writes `set.json` (under the lock: it is small and changes rarely).
    pub(crate) fn set_save(&self, st: &State) {
        let f = SetFile {
            v: 1,
            me: st.set.me.clone(),
            set_id: st.set.view.set_id.clone(),
            statements: st.set.statements.clone(),
            guests: {
                let mut g: Vec<Id> = st.set.guests.iter().cloned().collect();
                g.sort();
                g
            },
            reach: st.set.reach.clone(),
            heard: st.set.heard.clone(),
        };
        if let Err(e) = write_private(&self.set_file(), &serde_json::to_vec(&f).expect("serializes")) {
            eprintln!("lumen-engine: set.json could not be written: {e}");
        }
    }

    /// Loads the set at start, or makes it: this computer's set of one, with the devices paired with it before sets
    /// as its members (the migration: nobody pairs again). Then starts trying the set's other computers.
    ///
    /// PROTOCOL.md "A held engine": a key or a `set.json` that is there and cannot be read (or does not parse) is
    /// held, never made again over: the set stays off, the file stays as it is, and the engine's info says so.
    pub fn set_start(self: &Arc<Self>) {
        // A key that is there and cannot be read is held; only a key that is not there at all is made.
        let key_path = self.home.join("relay-key.der");
        if let Err(why) = crate::remote::held_read(&key_path) {
            eprintln!("lumen-engine: the member key is held: relay-key.der {why}; the set is off");
            return self.hold_file(Held { part: HeldPart::Key, file: "relay-key.der".into(), why });
        }
        let key = match MemberKey::load(&self.home) {
            Ok(k) => Arc::new(k),
            Err(e) => {
                eprintln!("lumen-engine: the member key is held: relay-key.der {e}; the set is off");
                let why = if e.kind() == std::io::ErrorKind::InvalidData {
                    "it does not read as a key".to_string()
                } else {
                    e.to_string()
                };
                return self.hold_file(Held { part: HeldPart::Key, file: "relay-key.der".into(), why });
            }
        };
        let file: Option<SetFile> = match crate::remote::held_read(&self.set_file()) {
            Ok(None) => None,
            Ok(Some(b)) => match serde_json::from_slice::<SetFile>(&b) {
                Ok(f) if f.v == 1 => Some(f),
                Ok(f) => {
                    let why = format!("it is version {}, which this engine does not know", f.v);
                    eprintln!("lumen-engine: set.json is held: {why}; the set is off");
                    return self.hold_file(Held { part: HeldPart::Set, file: "set.json".into(), why });
                }
                Err(_) => {
                    eprintln!("lumen-engine: set.json is held: it does not read as a set; the set is off");
                    return self.hold_file(Held {
                        part: HeldPart::Set,
                        file: "set.json".into(),
                        why: "it does not read as a set".into(),
                    });
                }
            },
            Err(why) => {
                eprintln!("lumen-engine: set.json is held: {why}; the set is off");
                return self.hold_file(Held { part: HeldPart::Set, file: "set.json".into(), why });
            }
        };
        let before_pq = self.lock().set.before_pq;
        let pq = match load_pq_key(&self.home) {
            Ok(_) if before_pq => None,
            Ok(k) => Some(Arc::new(k)),
            Err(why) => {
                eprintln!(
                    "lumen-engine: {PQ_KEY_FILE} {why}; this computer signs with Ed25519 alone until it can be read"
                );
                None
            }
        };
        let device_pq = load_device_pq(&self.home);
        let mut st = self.lock();
        st.set.key = Some(key.clone());
        st.set.pq = pq;
        st.set.device_pq = device_pq;
        // A guest must never become a member during pre-set migration or set recovery.
        st.set.guests = st.devices.values().filter(|d| d.guest.is_some()).map(|d| d.id.clone()).collect();
        match file {
            Some(f) => {
                st.set.me = f.me;
                st.set.view = list::evaluate(&f.set_id, &f.statements);
                st.set.statements = list::prune(f.statements, &st.set.view);
                // Older builds recorded all-thread guests only in set.json.
                for id in f.guests {
                    if let Some(d) = st.devices.get_mut(&id) && d.guest.is_none() {
                        d.guest = Some(RemotePairGuestParams::default());
                        self.store.put_device(d);
                    }
                    st.set.guests.insert(id);
                }
                st.set.reach = f.reach;
                st.set.heard = f.heard;
            }
            None => self.set_new(&mut st, &key),
        }
        // This computer was removed while it was off: it starts a set of its own again.
        if !st.set.is_member(&st.set.me.clone()) {
            self.set_new(&mut st, &key);
        }
        // Any device paired here that is neither a member nor a guest (an install that went back and forth).
        let strays: Vec<DeviceRecord> = st
            .devices
            .values()
            .filter(|d| !st.set.is_member(&d.id) && !st.set.guests.contains(&d.id))
            .cloned()
            .collect();
        let made: Vec<Statement> = strays.iter().map(|d| self.device_statement(&st, d)).collect();
        if !made.is_empty() {
            self.set_merge(&mut st, made, None);
        }
        st.set.loaded = true;
        // R20-PQ-IDS: this computer's post-quantum key into the list, once.
        self.set_pq_announce(&mut st);
        self.set_save(&st);
        // The cached shells of the other computers, as they were when last heard.
        door::load_cache(self, &mut st);
        let others = st.set.others();
        if !others.is_empty() && !st.remote.enabled {
            // Its computers must reach it: the remote listener is on while it is in a set with others.
            if let Err(e) = self.remote_on(&mut st) {
                eprintln!("lumen-engine: {}", e.message);
            }
        }
        for o in others {
            link::start_dialer(self, &mut st, &o);
        }
    }

    /// A set of one: this computer, with every device paired with it as a member.
    fn set_new(&self, st: &mut State, key: &MemberKey) {
        let me = new_id("s");
        let first = list::sign_both(
            &key.pair,
            st.set.pq.as_deref(),
            Statement {
                v: 1,
                set: String::new(),
                kind: StatementKind::Add,
                member: self.my_member_for(st, &me, key),
                by: me.clone(),
                at: self.clock.now(),
                keep: vec![],
                sig: String::new(),
                pqsig: String::new(),
            },
        );
        let set_id = list::statement_id(&first);
        st.set.me = me;
        st.set.statements = vec![first];
        st.set.view = list::evaluate(&set_id, &st.set.statements);
        let devices: Vec<DeviceRecord> =
            st.devices.values().filter(|d| !st.set.guests.contains(&d.id)).cloned().collect();
        let made: Vec<Statement> = devices.iter().map(|d| self.device_statement(st, d)).collect();
        st.set.statements.extend(made);
        st.set.view = list::evaluate(&set_id, &st.set.statements);
        // R20-PQ-IDS: and this computer's post-quantum key, from the first.
        if let Some(pq) = st.set.pq.clone() {
            let member = Member {
                id: st.set.me.clone(),
                kind: MemberKind::Computer,
                name: String::new(),
                os: None,
                key: None,
                token_hash: None,
                machine: None,
                pq: Some(pq.public_b64()),
            };
            let keep = Self::set_signed_before(st, &st.set.me.clone());
            let s = self.set_statement(st, StatementKind::PqKey, member, keep);
            st.set.statements.push(s);
            st.set.view = list::evaluate(&set_id, &st.set.statements);
        }
    }

    /// R20-PQ-IDS: the post-quantum key a device must prove on this computer: its `pqkey` in the list, else the one its
    /// own connection gave here (a guest's, or a member's before its `pqkey` is in).
    pub(crate) fn device_pq_required(st: &State, device: &str) -> list::PqOf {
        if st.set.before_pq {
            return list::PqOf::None;
        }
        match st.set.view.pq_of(device) {
            list::PqOf::None => match st.set.device_pq.get(device) {
                Some(k) => list::PqOf::Key(k.clone()),
                None => list::PqOf::None,
            },
            other => other,
        }
    }

    /// R20-PQ-IDS: keeps a device's post-quantum key here (`device-pq.json`, owner-only).
    pub(crate) fn device_pq_keep(&self, st: &mut State, device: &str, key: &str) {
        st.set.device_pq.insert(device.to_string(), key.to_string());
        self.device_pq_save(st);
    }

    pub(crate) fn device_pq_save(&self, st: &State) {
        let f = serde_json::json!({ "v": 1, "devices": st.set.device_pq });
        if let Err(e) = write_private(&self.home.join(DEVICE_PQ_FILE), &serde_json::to_vec(&f).expect("JSON")) {
            eprintln!("lumen-engine: {DEVICE_PQ_FILE} could not be written: {e}");
        }
    }

    fn my_member_for(&self, st: &State, id: &str, key: &MemberKey) -> Member {
        Member {
            id: id.to_string(),
            kind: MemberKind::Computer,
            name: st.machine.name.clone(),
            os: Some(match st.machine.os {
                Os::Mac => DeviceOs::Mac,
                Os::Windows => DeviceOs::Windows,
                _ => DeviceOs::Linux,
            }),
            key: Some(key.public_b64()),
            token_hash: None,
            machine: Some(self.info.machine_id.clone()),
            pq: None,
        }
    }

    /// A signed statement by this computer.
    ///
    /// R20-PQ-IDS: signed with both keys. A member's `pq` goes only into a `pqkey` statement: an engine before round
    /// 20 drops the field it does not know and would then find any other statement's signature wrong.
    pub(crate) fn set_statement(
        &self,
        st: &State,
        kind: StatementKind,
        mut member: Member,
        keep: Vec<String>,
    ) -> Statement {
        let key = st.set.key.clone().expect("the set is loaded");
        if kind != StatementKind::PqKey {
            member.pq = None;
        }
        list::sign_both(
            &key.pair,
            st.set.pq.as_deref(),
            Statement {
                v: 1,
                set: st.set.view.set_id.clone(),
                kind,
                member,
                by: st.set.me.clone(),
                at: self.clock.now(),
                keep,
                sig: String::new(),
                pqsig: String::new(),
            },
        )
    }

    /// R20-PQ-IDS: the statements `who` signed that stand now, by id (a `pqkey` keeps them on Ed25519 alone).
    pub(crate) fn set_signed_before(st: &State, who: &str) -> Vec<String> {
        let mut v: Vec<String> = st
            .set
            .statements
            .iter()
            .filter(|s| s.by == who && s.kind != StatementKind::PqKey)
            .map(list::statement_id)
            .filter(|id| st.set.view.valid.contains(id))
            .collect();
        v.sort();
        v.dedup();
        v
    }

    /// R20-PQ-IDS: this computer's ML-DSA-65 key into the list, once (a `pqkey` statement signed with both keys,
    /// keeping what it signed before). Nothing when it has no such key, or the list has one for it already; a
    /// different one already there is said in the log (only someone with its Ed25519 key could have made it).
    pub(crate) fn set_pq_announce(self: &Arc<Self>, st: &mut State) {
        let Some(pq) = st.set.pq.clone() else { return };
        let me = st.set.me.clone();
        let Some(kind) = st.set.view.member(&me).map(|m| m.kind) else { return };
        match st.set.view.pq_of(&me) {
            list::PqOf::Key(k) if k == pq.public_b64() => return,
            list::PqOf::None => {}
            _ => {
                eprintln!(
                    "lumen-engine: the set holds another post-quantum key for this computer; statements made here are \
                     no longer taken by the computers that hold it"
                );
                return;
            }
        }
        let member = Member {
            id: me.clone(),
            kind,
            name: String::new(),
            os: None,
            key: None,
            token_hash: None,
            machine: None,
            pq: Some(pq.public_b64()),
        };
        let keep = Self::set_signed_before(st, &me);
        let s = self.set_statement(st, StatementKind::PqKey, member, keep);
        self.set_merge(st, vec![s], None);
    }

    fn device_statement(&self, st: &State, d: &DeviceRecord) -> Statement {
        let member = Member {
            id: d.id.clone(),
            kind: MemberKind::Device,
            name: d.name.clone(),
            os: Some(d.os),
            key: None,
            token_hash: Some(d.token_hash.clone()),
            machine: None,
            pq: None,
        };
        self.set_statement(st, StatementKind::Add, member, vec![])
    }

    /// Takes statements in (made here, or heard from `from`): keeps the valid ones, applies what changed (a removed
    /// device's connections close and its token dies; a removed computer's link closes and its threads leave the
    /// lists; a new computer is tried), saves, tells the members' apps and sends what is new on to every other link.
    /// Returns whether anything was new.
    pub(crate) fn set_merge(self: &Arc<Self>, st: &mut State, incoming: Vec<Statement>, from: Option<&str>) -> bool {
        let incoming = if st.set.before_pq { as_before_pq(incoming) } else { incoming };
        // R20-PQ-IDS: a statement known here comes again when it carries a `pqsig` this copy lacks or has otherwise (a
        // copy an engine before round 20 passed on has none); the list keeps the copy whose `pqsig` checks out.
        let known: HashMap<String, String> =
            st.set.statements.iter().map(|s| (list::statement_id(s), s.pqsig.clone())).collect();
        let set_id = st.set.view.set_id.clone();
        let new: Vec<Statement> = incoming
            .into_iter()
            .filter(|s| {
                s.set == set_id
                    && match known.get(&list::statement_id(s)) {
                        None => true,
                        Some(had) => !s.pqsig.is_empty() && *had != s.pqsig,
                    }
            })
            .take(list::MAX_STATEMENTS)
            .collect();
        if new.is_empty() {
            return false;
        }
        let mut all = st.set.statements.clone();
        all.extend(new.iter().cloned());
        if all.len() > list::MAX_STATEMENTS {
            eprintln!(
                "lumen-engine: the set's list is full ({} statements); new ones are refused",
                list::MAX_STATEMENTS
            );
            return false;
        }
        let view = list::evaluate(&set_id, &all);
        if view.members.len() > list::MAX_MEMBERS {
            eprintln!("lumen-engine: the set has as many members as it may ({})", list::MAX_MEMBERS);
            return false;
        }
        // What is new here: a statement not known before, or known with another `pqsig` than the one kept now.
        let pruned = list::prune(all, &view);
        let fresh: HashSet<String> = new.iter().map(list::statement_id).collect();
        let accepted: Vec<Statement> = pruned
            .iter()
            .filter(|s| {
                let id = list::statement_id(s);
                fresh.contains(&id) && known.get(&id) != Some(&s.pqsig)
            })
            .cloned()
            .collect();
        if accepted.is_empty() {
            return false;
        }
        let before = std::mem::replace(&mut st.set.view, view);
        st.set.statements = pruned;
        // Who left, and who came.
        let gone: Vec<Id> = before.members.keys().filter(|id| !st.set.view.is_member(id)).cloned().collect();
        let came: Vec<Id> = st.set.view.members.keys().filter(|id| !before.is_member(id)).cloned().collect();
        let me = st.set.me.clone();
        let mut i_left = false;
        for id in &gone {
            if *id == me {
                i_left = true;
                continue;
            }
            self.set_forget_member(st, id);
        }
        for id in &came {
            if st.set.view.member(id).is_some_and(|m| m.kind == MemberKind::Computer) && *id != me {
                link::start_dialer(self, st, id);
            }
        }
        // JOIN.md: this computer has every removal its list holds, and says so.
        heard::after_merge(st);
        // Names that changed: this computer's own, and the others' machines.
        self.set_save(st);
        link::spread(st, &accepted, from);
        if i_left {
            self.set_left(st);
        }
        door::emit_machines(st);
        self.emit_set(st);
        st.emit_remote();
        // ACCOUNT.md: a listed computer's card carries the set's id and its name (written only when it changed).
        self.account_card_changed();
        true
    }

    /// A member is gone from the list: its tokens die and its connections close here, or, a computer, its link
    /// closes and what it had leaves the lists.
    fn set_forget_member(&self, st: &mut State, id: &str) {
        if st.devices.remove(id).is_some() {
            self.store.delete_device(id);
        }
        let keep = st.set.leaving;
        st.drop_device_conns_except(id, keep);
        if st.set.device_pq.remove(id).is_some() {
            self.device_pq_save(st);
        }
        link::forget_peer(st, id);
        door::drop_peer(self, st, id);
        st.set.reach.remove(id);
    }

    /// This computer was removed from the set: it is a set of one again, alone (every device paired here was the set's
    /// and goes with it, except guests).
    fn set_left(&self, st: &mut State) {
        for id in st.set.others() {
            link::forget_peer(st, &id);
            door::drop_peer(self, st, &id);
        }
        let devices: Vec<Id> = st.devices.keys().filter(|d| !st.set.guests.contains(*d)).cloned().collect();
        for d in devices {
            st.devices.remove(&d);
            self.store.delete_device(&d);
            st.drop_device_conns(Some(&d));
        }
        st.set.reach.clear();
        st.set.heard.clear();
        let key = st.set.key.clone().expect("loaded");
        self.set_new(st, &key);
        self.set_save(st);
    }

    /// `set.get`, as this computer sees the set.
    pub(crate) fn set_state(&self, st: &State) -> SetState {
        let online: HashSet<&str> = st.conn_devices().collect();
        let mut members: Vec<SetMember> = st
            .set
            .view
            .members
            .values()
            .map(|m| {
                let mut row = SetMember {
                    id: m.member.id.clone(),
                    kind: m.member.kind,
                    name: m.member.name.clone(),
                    os: m.member.os,
                    added_at: m.added_at,
                    added_by: m.added_by.clone(),
                    machine: m.member.machine.clone(),
                    online: false,
                    link: None,
                    since: None,
                    why: None,
                    last_seen_at: None,
                    reach: None,
                    is_self: m.member.id == st.set.me,
                    pq: None,
                    pq_seen: st.pq.seen(&m.member.id),
                    pq_refused_at: st.pq.refused_at(&m.member.id),
                    route: None,
                    routes: vec![],
                    route_order: None,
                };
                match m.member.kind {
                    MemberKind::Computer => {
                        let state = link::state_of(st, &m.member.id);
                        row.online = matches!(state, LinkState::This | LinkState::Direct | LinkState::Relay);
                        row.link = Some(match &state {
                            LinkState::This => LinkHow::This,
                            LinkState::Direct => LinkHow::Direct,
                            LinkState::Relay => LinkHow::Relay,
                            LinkState::Connecting => LinkHow::Connecting,
                            LinkState::Unreachable { .. } => LinkHow::Unreachable,
                        });
                        if let LinkState::Unreachable { since, why } = state {
                            row.since = Some(since);
                            row.why = Some(why);
                        }
                        row.pq = st.set.links.get(&m.member.id).map(|l| l.pq);
                        row.reach = if row.is_self {
                            Some(link::my_reach(self, st))
                        } else {
                            st.set.reach.get(&m.member.id).cloned()
                        };
                        // r24-tailscale: its routes, and the one a link this computer dialled came up on.
                        if !row.is_self {
                            (row.routes, row.route_order) = st.peer_routes(&m.member.id);
                            row.route = st.set.links.get(&m.member.id).and_then(|l| l.route.clone());
                        }
                    }
                    _ => {
                        row.online = online.contains(m.member.id.as_str());
                        row.pq = st.device_pq(&m.member.id).flatten();
                        row.last_seen_at = st.devices.get(&m.member.id).and_then(|d| d.last_seen_at);
                    }
                }
                row
            })
            .collect();
        // This computer first, then the other computers, then the devices; each by when it joined.
        members.sort_by(|a, b| {
            (!a.is_self, a.kind != MemberKind::Computer, a.added_at, &a.id).cmp(&(
                !b.is_self,
                b.kind != MemberKind::Computer,
                b.added_at,
                &b.id,
            ))
        });
        let mut guests: Vec<Device> = st
            .devices
            .values()
            .filter(|d| st.set.guests.contains(&d.id))
            .map(|d| st.device_row(d))
            .collect();
        guests.sort_by_key(|g| g.paired_at);
        SetState {
            set_id: st.set.view.set_id.clone(),
            me: st.set.me.clone(),
            members,
            guests,
            asks: st.set.asks.iter().map(|a| a.ask.clone()).collect(),
            guest_code: st.pending_guest().is_some(),
            guest_thread_id: st.pending_guest().and_then(|g| g.thread_id.clone()),
            joining: st.set.joining.clone(),
        }
    }

    /// Sends `set` to the members' connections that have synced (never a guest's, never a link).
    pub(crate) fn emit_set(&self, st: &mut State) {
        // A device removed from the set leaves its push registration everywhere (PUSH.md in the set).
        st.push_prune();
        let set = self.set_state(st);
        door::emit_where(st, Event::Set(SetEvent { set }), |st, id, c| {
            c.synced && !st.set.is_peer_conn(id) && c.device.as_deref().is_none_or(|d| st.set.is_member(d))
        });
    }

    /// After `pair`: the device is a member (signed by this computer, carried to every computer of the set), or, from
    /// a guest code, this computer's guest.
    pub(crate) fn set_paired(self: &Arc<Self>, st: &mut State, rec: &DeviceRecord) {
        if !st.set.loaded {
            return;
        }
        if rec.guest.is_some() {
            st.set.guests.insert(rec.id.clone());
            self.set_save(st);
            self.emit_set(st);
            return;
        }
        let s = self.device_statement(st, rec);
        self.set_merge(st, vec![s], None);
    }

    /// Removes a member from the set, from any of its devices or computers: signed here, applied here at once, and
    /// carried to every computer it can reach now (the others hear when they next connect to any member).
    pub(crate) fn set_remove(self: &Arc<Self>, st: &mut State, id: &str) -> ApiResult<()> {
        let Some(m) = st.set.view.member(id).cloned() else { return Err(ApiError::not_found("not in the set")) };
        let keep = list::signed_by(&st.set.statements, &st.set.view, id);
        let s = self.set_statement(st, StatementKind::Remove, m, keep);
        self.set_merge(st, vec![s], None);
        Ok(())
    }

    /// Renames a member everywhere.
    pub(crate) fn set_rename(self: &Arc<Self>, st: &mut State, id: &str, name: &str) -> bool {
        let Some(mut m) = st.set.view.member(id).cloned() else { return false };
        if m.name == name {
            return false;
        }
        m.name = name.to_string();
        let s = self.set_statement(st, StatementKind::Name, m, vec![]);
        self.set_merge(st, vec![s], None)
    }

    // ------------------------------------------------------------------------------------------------------------
    // What other lanes may call (SET.md).

    /// This computer's member id, the set's id and its public key.
    pub fn set_me(&self) -> Option<SetMe> {
        let st = self.lock();
        let key = st.set.key.as_ref()?;
        Some(SetMe {
            member_id: st.set.me.clone(),
            set_id: st.set.view.set_id.clone(),
            kind: MemberKind::Computer,
            public_key: key.public(),
        })
    }

    /// Signs `context` + "\n" + `msg` with this computer's member key. `None` for a reserved context or no key.
    pub fn set_sign(&self, context: &str, msg: &[u8]) -> Option<[u8; 64]> {
        if reserved(context) {
            return None;
        }
        let key = self.lock().set.key.clone()?;
        let mut m = context.as_bytes().to_vec();
        m.push(b'\n');
        m.extend_from_slice(msg);
        Some(key.sign(&m))
    }

    /// The computers of the set, this one first, with how to reach each and how it stands now.
    pub fn set_computers(&self) -> Vec<SetComputer> {
        let st = self.lock();
        let mut out: Vec<SetComputer> = st
            .set
            .view
            .computers()
            .map(|m| {
                let is_self = m.member.id == st.set.me;
                SetComputer {
                    member: m.member.clone(),
                    is_self,
                    reach: if is_self {
                        Some(link::my_reach(self, &st))
                    } else {
                        st.set.reach.get(&m.member.id).cloned()
                    },
                    state: link::state_of(&st, &m.member.id),
                }
            })
            .collect();
        out.sort_by_key(|c| !c.is_self);
        out
    }

    /// The set's devices.
    pub fn set_devices(&self) -> Vec<Member> {
        let st = self.lock();
        st.set.view.members.values().filter(|m| m.member.kind == MemberKind::Device).map(|m| m.member.clone()).collect()
    }

    /// Joins the set of the computer whose pairing link this is (`lumen-engine join <link>`).
    pub async fn set_join(self: &Arc<Self>, link: &str) -> Result<(), String> {
        let fut: std::pin::Pin<Box<dyn std::future::Future<Output = ApiResult<()>> + Send + '_>> =
            Box::pin(link::join(self, link));
        fut.await.map_err(|e| e.message)
    }

    /// For tests: the addresses this computer gives the others in place of its own (`Some(vec![])`: its relay only).
    pub fn set_test_addresses(&self, a: Option<Vec<String>>) {
        self.lock().set.test_addresses = a;
    }

    /// For tests: every link drops now, as a network that went away would end them; both sides try again.
    pub fn set_test_drop_links(&self) {
        let mut st = self.lock();
        let conns: Vec<u64> = st.set.links.values().map(|l| l.conn).collect();
        for c in conns {
            st.drop_conn(c);
        }
    }

    /// For tests: the number of the link to this computer that is up now (a new link has a new number).
    pub fn set_test_link_id(&self, member: &str) -> Option<u64> {
        self.lock().set.links.get(member).map(|l| l.id)
    }

    /// Whether a link to this computer of the set is up now (for tests).
    pub fn set_linked(&self, member: &str) -> Option<LinkState> {
        let st = self.lock();
        st.set.is_member(member).then(|| link::state_of(&st, member))
    }

    /// Stops the links and writes the cache of the other computers' shells, for a shutdown.
    pub fn set_shutdown(&self) {
        let mut st = self.lock();
        door::save_cache(self, &st);
        for (_, d) in st.set.dialers.drain() {
            d.task.abort();
        }
        let links: Vec<link::LinkRt> = st.set.links.drain().map(|(_, l)| l).collect();
        for l in links {
            st.set.peer_conns.remove(&l.conn);
            st.drop_conn(l.conn);
        }
    }

    // ------------------------------------------------------------------------------------------------------------
    // Methods

    /// Methods of the set, and what a connection may do: a guest only threads here; every method that concerns
    /// another computer's thread, project, terminal, review, memory or setting is passed on to it. `None`: the engine
    /// handles it as before.
    pub(crate) async fn set_route(self: &Arc<Self>, conn: u64, method: &str, p: &Value) -> Option<ApiResult<Value>> {
        let (peer, guest, loaded) = {
            let st = self.lock();
            (st.set.peer_conns.get(&conn).cloned(), st.conn_is_guest(conn), st.set.loaded)
        };
        if !loaded {
            return None;
        }
        if let Some(peer) = peer {
            // A link's requests are its computer's own, done here; never passed on again.
            return match method {
                spending::METHOD => Some(spending::page(self, p)),
                link::LINK_SYNC => Some(Ok(door::link_sync(self, conn))),
                "link.lumiReport" => Some(self.receive_report(p.clone(), None, None).await),
                link::LINK_RELAY_TICKET => Some(self.relay_ticket_for_peer().await),
                SetMachine::NAME | SetFolders::NAME => Some(self.set_local_method(conn, method, p).await),
                _ => {
                    let _ = peer;
                    None
                }
            };
        }
        // R19-TICKET: only a computer of the set, over its link, may ask for a ticket; never a device or a guest.
        if method == link::LINK_RELAY_TICKET {
            return Some(Err(ApiError::new(ErrorCode::Unauthorized, "only a computer of this set may ask for that")));
        }
        // Already authorized before sendId replay in call_into. Never forward a guest request.
        if guest {
            return None;
        }
        match method {
            SetGet::NAME
            | SetKey::NAME
            | SetPqKey::NAME
            | SetJoin::NAME
            | SetRoutes::NAME
            | SetAsk::NAME
            | SetAnswer::NAME
            | RemotePairGuest::NAME
            | SetHistory::NAME => {
                return Some(self.set_local_method(conn, method, p).await);
            }
            DeviceRemove::NAME => {
                let id = p.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
                let mut st = self.lock();
                if st.set.is_member(&id) {
                    return Some(self.set_remove(&mut st, &id).map(|_| serde_json::json!({})));
                }
                return None;
            }
            DeviceLeave::NAME => {
                let mut st = self.lock();
                let id = st.conns.get(&conn).and_then(|c| c.device.clone()).filter(|d| st.set.is_member(d))?;
                // Its reply goes out on this connection, which then closes (server.rs); the rest of its connections, and
                // it on every computer of the set, go now.
                st.set.leaving = Some(conn);
                let r = self.set_remove(&mut st, &id).map(|_| serde_json::json!({}));
                st.set.leaving = None;
                return Some(r);
            }
            DeviceUpdate::NAME => {
                let id = p.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
                let name: String =
                    p.get("name").and_then(Value::as_str).unwrap_or_default().trim().chars().take(100).collect();
                let mut st = self.lock();
                if st.set.is_member(&id) && !name.is_empty() {
                    self.set_rename(&mut st, &id, &name);
                }
                // A device's record here is renamed by the engine too (falls through).
                if !st.devices.contains_key(&id) {
                    return Some(if st.set.is_member(&id) {
                        Ok(serde_json::json!({}))
                    } else {
                        Err(ApiError::not_found("no such device"))
                    });
                }
                return None;
            }
            _ => {}
        }
        // This computer's name is the set's name for it too.
        if method == SettingsSet::NAME && p.get("machineName").is_some() && door::target(self, method, p).is_none() {
            let r = parse(p).and_then(|x| self.settings_set(true, x));
            if r.is_ok() {
                {
                    let mut st = self.lock();
                    let (me, name) = (st.set.me.clone(), st.machine.name.clone());
                    self.set_rename(&mut st, &me, &name);
                }
                // ACCOUNT.md: a listed computer's card carries its name.
                self.account_card_changed();
            }
            return Some(r.map(|v| serde_json::to_value(v).expect("serializes")));
        }
        if let Some(e) = door::here_only(self, method, p) {
            return Some(Err(e));
        }
        match door::target(self, method, p) {
            Some(machine) => Some(door::forward(self, conn, &machine, method, p.clone()).await),
            None if matches!(method, SetFolders::NAME | SetMachine::NAME) => {
                Some(self.set_local_method(conn, method, p).await)
            }
            None => None,
        }
    }

    async fn set_local_method(self: &Arc<Self>, conn: u64, method: &str, p: &Value) -> ApiResult<Value> {
        let ok = |v: Value| Ok(v);
        match method {
            SetGet::NAME => {
                let st = self.lock();
                ok(serde_json::to_value(self.set_state(&st)).expect("serializes"))
            }
            SetKey::NAME => {
                let p: SetKeyParams = parse(p)?;
                let bytes = lumen_proto::link::b64url_decode(&p.key).filter(|b| b.len() == 32);
                if bytes.is_none() {
                    return Err(ApiError::bad("a key is 32 bytes, base64url"));
                }
                let mut st = self.lock();
                let device = st.conns.get(&conn).and_then(|c| c.device.clone());
                let Some(id) = device.filter(|d| st.set.is_member(d)) else {
                    return Err(ApiError::bad("only a member device sends its key"));
                };
                let mut m = st.set.view.member(&id).cloned().expect("a member");
                if m.key.is_some() {
                    return Err(ApiError::conflict("this device has a key already"));
                }
                m.key = Some(p.key);
                let s = self.set_statement(&st, StatementKind::Key, m, vec![]);
                self.set_merge(&mut st, vec![s], None);
                ok(serde_json::json!({}))
            }
            SetPqKey::NAME => {
                if self.lock().set.before_pq {
                    return Err(ApiError::bad(format!("no method {method}")));
                }
                let p: SetPqKeyParams = parse(p)?;
                if !lumen_client::pq::is_public_b64(&p.key) {
                    return Err(ApiError::bad("an ML-DSA-65 public key is 1,952 bytes, base64url"));
                }
                let mut st = self.lock();
                let device = st.conns.get(&conn).and_then(|c| c.device.clone());
                let Some(id) = device.filter(|d| st.set.is_member(d)) else {
                    return Err(ApiError::bad("only a member device sends its post-quantum key"));
                };
                match st.set.view.pq_of(&id) {
                    list::PqOf::None => {}
                    _ => return Err(ApiError::conflict("this device has a post-quantum key already")),
                }
                // The key it proved on this connection, if it proved one: the same key, or nothing.
                if st.set.device_pq.get(&id).is_some_and(|k| *k != p.key) {
                    return Err(ApiError::conflict("that is not the key this device proved here"));
                }
                let m = st.set.view.member(&id).cloned().expect("a member");
                if m.key.is_none() {
                    return Err(ApiError::conflict("send the member key first (set.key)"));
                }
                let Some(s) = p.statement else {
                    // The statement to sign: the device's own, keeping what it signed before.
                    let draft = Statement {
                        v: 1,
                        set: st.set.view.set_id.clone(),
                        kind: StatementKind::PqKey,
                        member: Member {
                            id: id.clone(),
                            kind: m.kind,
                            name: String::new(),
                            os: None,
                            key: None,
                            token_hash: None,
                            machine: None,
                            pq: Some(p.key),
                        },
                        by: id.clone(),
                        at: self.clock.now(),
                        keep: Self::set_signed_before(&st, &id),
                        sig: String::new(),
                        pqsig: String::new(),
                    };
                    return ok(serde_json::to_value(SetPqKeyReply { statement: Some(draft) }).expect("serializes"));
                };
                if s.kind != StatementKind::PqKey
                    || s.by != id
                    || s.member.id != id
                    || s.member.pq.as_deref() != Some(p.key.as_str())
                    || s.set != st.set.view.set_id
                {
                    return Err(ApiError::bad("that is not this device's pqkey statement"));
                }
                let sid = list::statement_id(&s);
                self.set_merge(&mut st, vec![s], None);
                if !st.set.view.valid.contains(&sid) {
                    return Err(ApiError::bad("its signatures did not check out"));
                }
                self.device_pq_keep(&mut st, &id, &p.key);
                ok(serde_json::to_value(SetPqKeyReply { statement: None }).expect("serializes"))
            }
            SetRoutes::NAME => {
                let p: SetRoutesParams = parse(p)?;
                ok(serde_json::to_value(self.set_routes(p)?).expect("serializes"))
            }
            SetJoin::NAME => {
                let p: SetJoinParams = parse(p)?;
                {
                    let st = self.lock();
                    if st.conns.get(&conn).is_some_and(|c| c.device.is_some()) {
                        return Err(unauthorized("a computer joins another's set at the computer itself"));
                    }
                }
                // Boxed with its type named: the join's link goes on to serve this engine's methods, which lead back here.
                let fut: std::pin::Pin<Box<dyn std::future::Future<Output = ApiResult<()>> + Send + '_>> =
                    Box::pin(link::join(self, &p.link));
                fut.await?;
                let st = self.lock();
                ok(serde_json::to_value(self.set_state(&st)).expect("serializes"))
            }
            SetAsk::NAME => {
                let p: SetAskParams = parse(p)?;
                {
                    let st = self.lock();
                    if st.conns.get(&conn).is_some_and(|c| c.device.is_some()) {
                        return Err(unauthorized("a computer asks to join another's set at the computer itself"));
                    }
                }
                let fingerprint: [u8; 32] = lumen_proto::link::b64url_decode(&p.fingerprint)
                    .and_then(|b| b.try_into().ok())
                    .ok_or_else(|| ApiError::bad("the fingerprint is 32 bytes, base64url"))?;
                if p.addresses.is_empty() && p.relay.is_none() || p.addresses.len() > lumen_proto::link::MAX_ADDRESSES {
                    return Err(ApiError::bad("one to six addresses, or a relay"));
                }
                let target = link::Target {
                    addresses: p.addresses,
                    fingerprint,
                    relay: p.relay.map(|r| lumen_proto::link::LinkRelay { address: r.address, host_id: r.host_id }),
                    code: None,
                };
                let fut: std::pin::Pin<Box<dyn std::future::Future<Output = ApiResult<()>> + Send + '_>> =
                    Box::pin(link::ask(self, target));
                fut.await?;
                let st = self.lock();
                ok(serde_json::to_value(self.set_state(&st)).expect("serializes"))
            }
            SetAnswer::NAME => {
                let p: SetAnswerParams = parse(p)?;
                let mut st = self.lock();
                let Some(i) = st.set.asks.iter().position(|a| a.ask.id == p.id) else {
                    return Err(ApiError::conflict("that ask has been answered or has gone"));
                };
                let mut a = st.set.asks.remove(i);
                if let Some(tx) = a.answer.take() {
                    let _ = tx.send(p.allow);
                }
                self.emit_set(&mut st);
                ok(serde_json::json!({}))
            }
            RemotePairGuest::NAME => {
                if !p.is_object() {
                    return Err(ApiError::bad("Expected guest pairing options"));
                }
                let r = self.start_code(Some(parse(p)?))?;
                ok(serde_json::to_value(r).expect("serializes"))
            }
            SetFolders::NAME => ok(serde_json::to_value(door::folders(parse(p)?).await?).expect("serializes")),
            SetHistory::NAME => {
                let st = self.lock();
                ok(serde_json::to_value(heard::history(&st)).expect("serializes"))
            }
            SetMachine::NAME => {
                // Refresh the selected provider in place. A full detect would first
                // replace every catalogue with the driver's startup defaults.
                if let Some(id) = p.get("refreshAgent").and_then(Value::as_str) {
                    let ready = self.lock().agents.iter().any(|a| a.id == id && a.installed && !a.bot && !a.checking);
                    if ready {
                        let later = self.probe_only(Some(id)).await;
                        self.levels_again(later);
                    }
                }
                let st = self.lock();
                ok(serde_json::to_value(SetMachineReply {
                    agents: st.agents.clone(),
                    default_agent: st.settings.default_agent.clone(),
                    cached: false,
                    seen_at: None,
                })
                .expect("serializes"))
            }
            _ => Err(ApiError::bad(format!("no method {method}"))),
        }
    }
}

pub(crate) fn parse<T: serde::de::DeserializeOwned>(v: &Value) -> ApiResult<T> {
    let v = if v.is_null() { Value::Object(Default::default()) } else { v.clone() };
    serde_json::from_value(v).map_err(|e| ApiError::bad(e.to_string()))
}
