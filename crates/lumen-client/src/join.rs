//! A phone joining her devices by one approval (`docs/JOIN.md`), and a phone's member key. What a phone's shell
//! runs, and what the tests run for a phone: the same code.
//!
//! - [`MemberKey`]: the phone's Ed25519 member key (SET.md). It signs one kind of thing only: an `add` of a new device
//!   whose signer is the phone itself, which is what approving a new phone is.
//! - [`Joining`]: the new phone's side. It asks, waits for her device's answer, reveals, shows the six digits, waits for
//!   the sealed result, and takes the four digits she types. Only on a match does it give the computer to connect to.

use lumen_proto::{
    MemberKind, Statement, StatementKind,
    link::{LinkRelay, b64url_encode},
};
use lumen_relay_link::account::{
    AccountError, Service,
    join::{Asker, JoinInfo, Joined},
};
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
    signature::{Ed25519KeyPair, KeyPair},
};
use serde::Deserialize;

use crate::RemoteTarget;

/// A phone's member key.
pub struct MemberKey {
    pkcs8: Vec<u8>,
    pair: Ed25519KeyPair,
}

impl MemberKey {
    /// A new key.
    pub fn make() -> MemberKey {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).expect("an Ed25519 key").as_ref().to_vec();
        MemberKey::from_pkcs8(&pkcs8).expect("a key just made reads")
    }

    pub fn from_pkcs8(bytes: &[u8]) -> Option<MemberKey> {
        let pair = Ed25519KeyPair::from_pkcs8_maybe_unchecked(bytes).ok()?;
        Some(MemberKey { pkcs8: bytes.to_vec(), pair })
    }

    /// Its PKCS #8 bytes, for the shell to keep in the app's private folder.
    pub fn pkcs8(&self) -> &[u8] {
        &self.pkcs8
    }

    /// Its public half, 32 bytes base64url (the list's `key`).
    pub fn public_b64(&self) -> String {
        b64url_encode(self.pair.public_key().as_ref())
    }

    /// Signs an approval: an `add` of a new device, signed by `me`. Anything else is refused, so a page that asks
    /// this phone to sign can have it sign nothing but an approval it made.
    pub fn sign_approval(&self, s: &Statement, me: &str) -> Result<String, &'static str> {
        if s.v != 1 || s.kind != StatementKind::Add || s.member.kind != MemberKind::Device {
            return Err("only an approval of a new phone is signed");
        }
        if s.by != me || s.member.id == me {
            return Err("only this phone's own approval is signed");
        }
        Ok(b64url_encode(self.pair.sign(&lumen_proto::statement_signed_bytes(s)).as_ref()))
    }

    /// R20-PQ-IDS: the ML-DSA-65 signature beside [`MemberKey::sign_approval`]'s, over the same bytes, under the same
    /// checks (`account.join.signed`'s `pqsig`).
    pub fn sign_approval_pq(&self, s: &Statement, me: &str, pq: &crate::pq::PqKey) -> Result<String, &'static str> {
        self.sign_approval(s, me)?;
        Ok(pq.sign_b64(crate::pq::CTX_STATEMENT, &lumen_proto::statement_signed_bytes(s)))
    }

    /// R20-PQ-IDS: signs this device's own `pqkey` statement (the draft `set.pqkey` gave) with both its keys. Anything
    /// but a `pqkey` of this device for this key, naming nothing else, is refused.
    pub fn sign_pqkey(&self, mut s: Statement, me: &str, pq: &crate::pq::PqKey) -> Result<Statement, &'static str> {
        let m = &s.member;
        if s.v != 1
            || s.kind != StatementKind::PqKey
            || s.by != me
            || m.id != me
            || m.pq.as_deref() != Some(pq.public_b64().as_str())
            || m.key.is_some()
            || m.token_hash.is_some()
            || m.machine.is_some()
        {
            return Err("only this device's own post-quantum key is signed");
        }
        s.sig.clear();
        s.pqsig.clear();
        let bytes = lumen_proto::statement_signed_bytes(&s);
        s.sig = b64url_encode(self.pair.sign(&bytes).as_ref());
        s.pqsig = pq.sign_b64(crate::pq::CTX_STATEMENT, &bytes);
        Ok(s)
    }
}

fn sha256(b: &[u8]) -> Vec<u8> {
    digest::digest(&digest::SHA256, b).as_ref().to_vec()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// A new device token: 32 random bytes base64url, and its SHA-256 in hex (what the list holds).
pub fn new_token() -> (String, String) {
    let mut b = [0u8; 32];
    SystemRandom::new().fill(&mut b).expect("the system's random numbers");
    let token = b64url_encode(&b);
    let hash = hex(&sha256(token.as_bytes()));
    (token, hash)
}

/// A statement's id (SET.md): the SHA-256 of its signed bytes, base64url.
pub fn statement_id(s: &Statement) -> String {
    b64url_encode(&sha256(&lumen_proto::statement_signed_bytes(s)))
}

/// Why a join did not finish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinError {
    /// The account service said no, or could not be reached.
    Account(AccountError),
    /// Her device said it is not hers (`refused`), or the join was ended (`ended`).
    Ended(String),
    /// Its ten minutes are up.
    Expired,
    /// What came back was not sealed by the device that answered, or is not this phone's approval.
    Mismatch,
    /// The four digits typed are not the ones her device shows. One try: the join is over.
    WrongDigits,
}

impl std::fmt::Display for JoinError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JoinError::Account(e) => write!(f, "{e}"),
            JoinError::Ended(w) => write!(f, "the join ended ({w})"),
            JoinError::Expired => write!(f, "the join's time is up"),
            JoinError::Mismatch => write!(f, "the answer did not check out"),
            JoinError::WrongDigits => write!(f, "those digits are not the ones shown"),
        }
    }
}

impl From<AccountError> for JoinError {
    fn from(e: AccountError) -> JoinError {
        if e.code() == Some("not-found") { JoinError::Expired } else { JoinError::Account(e) }
    }
}

/// The computer a joined phone connects to first: the approving device's.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Via {
    pub member_id: String,
    #[serde(default)]
    pub machine: String,
    pub name: String,
    #[serde(default)]
    pub os: Option<String>,
    #[serde(default)]
    pub addresses: Vec<String>,
    pub fingerprint: String,
    #[serde(default)]
    pub relay: Option<ViaRelay>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViaRelay {
    pub address: String,
    pub host_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Approver {
    pub id: String,
    pub name: String,
}

/// The sealed result, opened.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    pub v: u32,
    pub set_id: String,
    pub add: Statement,
    pub via: Via,
    pub approver: Approver,
}

/// What a join gave once the four digits matched: how to reach the computer, and who this phone is now.
#[derive(Debug, Clone)]
pub struct JoinedPhone {
    pub target: RemoteTarget,
    /// This phone's member id (its `deviceId`).
    pub member_id: String,
    pub machine_name: String,
    pub set_id: String,
    pub approver: String,
}

/// The new phone's side of a join.
pub struct Joining {
    svc: Service,
    session: String,
    pub id: String,
    pub expires_at: i64,
    asker: Option<Asker>,
    joined: Option<Joined>,
    token: String,
    info: JoinInfo,
    opened: Option<Opened>,
    state: String,
}

impl Joining {
    /// Asks to join: a fresh exchange, and this phone's token. The key is the phone's own member key.
    pub async fn ask(svc: Service, session: String, name: &str, os: &str, key: &MemberKey) -> Result<Joining, JoinError> {
        let (token, token_hash) = new_token();
        let name: String = name.trim().chars().filter(|c| !c.is_control()).take(64).collect();
        let info = JoinInfo {
            name: if name.is_empty() { "Phone".into() } else { name },
            os: os.into(),
            key: key.public_b64(),
            token_hash,
        };
        let asker = Asker::new(&info);
        let made = svc.join_new(&session, &asker.id, &asker.commit()).await?;
        Ok(Joining {
            svc,
            session,
            id: made.id,
            expires_at: made.expires_at,
            asker: Some(asker),
            joined: None,
            token,
            info,
            opened: None,
            state: "asked".into(),
        })
    }

    /// Waits on the service until the join leaves its state (held waits; nothing else runs).
    async fn next(&mut self) -> Result<lumen_relay_link::account::JoinRecord, JoinError> {
        loop {
            let r = self.svc.join_wait(&self.session, &self.id, &self.state).await?;
            if r.state == self.state {
                continue;
            }
            self.state = r.state.clone();
            if r.state == "ended" {
                return Err(JoinError::Ended(r.why.unwrap_or_else(|| "ended".into())));
            }
            return Ok(r);
        }
    }

    /// Waits for her device to answer, then reveals: the six digits to show.
    pub async fn digits(&mut self) -> Result<String, JoinError> {
        if let Some(j) = &self.joined {
            return Ok(j.digits());
        }
        let r = self.next().await?;
        let (Some(answer), Some(asker)) = (r.answer, self.asker.take()) else { return Err(JoinError::Mismatch) };
        let Some((reveal, joined)) = asker.reveal(&answer) else {
            let _ = self.svc.join_end(&self.session, &self.id, false).await;
            return Err(JoinError::Mismatch);
        };
        self.svc.join_reveal(&self.session, &self.id, &reveal).await?;
        self.state = "revealed".into();
        let d = joined.digits();
        self.joined = Some(joined);
        Ok(d)
    }

    /// Waits for the sealed result and opens it: checks that it adds this phone, as it asked. Returns the
    /// approving device's name, as it calls itself.
    pub async fn result(&mut self) -> Result<String, JoinError> {
        if let Some(o) = &self.opened {
            return Ok(o.approver.name.clone());
        }
        let r = self.next().await?;
        let joined = self.joined.as_ref().ok_or(JoinError::Mismatch)?;
        let plain = r.result.as_deref().and_then(|s| joined.open_result(s)).ok_or(JoinError::Mismatch)?;
        let o: Opened = serde_json::from_slice(&plain).map_err(|_| JoinError::Mismatch)?;
        let m = &o.add.member;
        let mine = o.v == 1
            && o.add.kind == StatementKind::Add
            && m.kind == MemberKind::Device
            && m.key.as_deref() == Some(self.info.key.as_str())
            && m.token_hash.as_deref() == Some(self.info.token_hash.as_str())
            && o.add.set == o.set_id
            && lumen_proto::link::b64url_decode(&o.via.fingerprint).is_some_and(|f| f.len() == 32);
        if !mine {
            return Err(JoinError::Mismatch);
        }
        let name = o.approver.name.clone();
        self.opened = Some(o);
        Ok(name)
    }

    /// The four digits she typed from her approving device. One try: wrong ones end the join. On a match, how to
    /// reach the computer that has this phone's approval first.
    pub async fn confirm(&mut self, typed: &str) -> Result<JoinedPhone, JoinError> {
        let typed: String = typed.chars().filter(|c| !c.is_whitespace()).collect();
        let (Some(joined), Some(o)) = (self.joined.as_ref(), self.opened.as_ref()) else {
            return Err(JoinError::Mismatch);
        };
        if joined.confirm(&statement_id(&o.add)) != typed {
            let _ = self.svc.join_end(&self.session, &self.id, false).await;
            self.opened = None;
            self.joined = None;
            return Err(JoinError::WrongDigits);
        }
        let fp = lumen_proto::link::b64url_decode(&o.via.fingerprint).ok_or(JoinError::Mismatch)?;
        Ok(JoinedPhone {
            target: RemoteTarget {
                addresses: o.via.addresses.iter().take(lumen_proto::link::MAX_ADDRESSES).cloned().collect(),
                fingerprint: fp.try_into().map_err(|_| JoinError::Mismatch)?,
                token: self.token.clone(),
                relay: o.via.relay.as_ref().map(|r| LinkRelay { address: r.address.clone(), host_id: r.host_id.clone() }),
                // R20-PQ-IDS: the phone's shell adds its own key; the engine's is learned on the first connection.
                pq: Default::default(),
            },
            member_id: o.add.member.id.clone(),
            machine_name: o.via.name.clone(),
            set_id: o.set_id.clone(),
            approver: o.approver.name.clone(),
        })
    }

    /// Stops asking: ends the join at the service.
    pub async fn cancel(&self) {
        let _ = self.svc.join_end(&self.session, &self.id, false).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_proto::Member;

    fn add(by: &str, kind: MemberKind) -> Statement {
        Statement {
            v: 1,
            set: "set".into(),
            kind: StatementKind::Add,
            member: Member {
                id: "s-new".into(),
                kind,
                name: "Pixel".into(),
                os: None,
                key: None,
                token_hash: Some("ab".into()),
                machine: None,
                pq: None,
            },
            by: by.into(),
            at: 1,
            keep: vec![],
            sig: String::new(),
            pqsig: String::new(),
        }
    }

    #[test]
    fn a_member_key_signs_only_its_own_approval_of_a_new_phone() {
        let k = MemberKey::make();
        let again = MemberKey::from_pkcs8(k.pkcs8()).unwrap();
        assert_eq!(k.public_b64(), again.public_b64());
        assert!(k.sign_approval(&add("s-me", MemberKind::Device), "s-me").is_ok());
        assert!(k.sign_approval(&add("s-other", MemberKind::Device), "s-me").is_err());
        assert!(k.sign_approval(&add("s-me", MemberKind::Computer), "s-me").is_err());
        let mut rm = add("s-me", MemberKind::Device);
        rm.kind = StatementKind::Remove;
        assert!(k.sign_approval(&rm, "s-me").is_err());
        let mut me = add("s-me", MemberKind::Device);
        me.member.id = "s-me".into();
        assert!(k.sign_approval(&me, "s-me").is_err());
    }

    #[test]
    fn a_token_and_its_hash() {
        let (t, h) = new_token();
        assert_eq!(t.len(), 43);
        assert_eq!(h, hex(&sha256(t.as_bytes())));
        assert_eq!(h.len(), 64);
    }
}
