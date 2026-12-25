//! Joining by one approval (`docs/JOIN.md`, "What each side computes"): the new phone (the asker) and the device
//! that approves it agree on a key through the account service, which carries their values and reads nothing. Each
//! side commits before it sees the other's random value, so a service in the middle matches the six digits only by
//! chance. The sealed result, and the four digits that close the join, can come only from the side that holds the
//! other end of the key.
//!
//! Nothing here touches the network: [`super::Service`] carries the values.

use ring::{
    aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    agreement::{self, EphemeralPrivateKey, UnparsedPublicKey, X25519},
    digest, hkdf, hmac,
    rand::SystemRandom,
};
use serde::{Deserialize, Serialize};

use crate::wire;

/// The prefix of every context of a join.
pub const CONTEXT: &str = "lumen-join-v1";
/// The most an info's JSON may be.
pub const INFO_MAX: usize = 512;
/// The most a sealed reveal and a sealed result may be on the wire (base64url characters).
pub const REVEAL_MAX: usize = 1024;
pub const RESULT_MAX: usize = 4096;

/// What the new phone says it is, sealed to the approving device in its reveal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinInfo {
    /// As it names itself (at most 64 characters).
    pub name: String,
    /// `android` or `ios`.
    pub os: String,
    /// Its member key (Ed25519, 32 bytes, base64url).
    pub key: String,
    /// The SHA-256 of its device token, hex: what the set's list holds.
    pub token_hash: String,
}

impl JoinInfo {
    /// Whether it reads as an info should: a name of 1 to 64 characters with no control characters, a phone's
    /// system, a 32-byte key and a 64-character hex hash.
    pub fn is_sound(&self) -> bool {
        let n = self.name.trim();
        !n.is_empty()
            && n.chars().count() <= 64
            && !n.chars().any(char::is_control)
            && matches!(self.os.as_str(), "android" | "ios")
            && wire::unb64(&self.key).is_some_and(|k| k.len() == 32)
            && self.token_hash.len() == 64
            && self.token_hash.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    }
}

/// The approving side's values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// X25519 public key, base64url.
    pub x: String,
    /// 32 random bytes, base64url.
    pub n: String,
}

/// The asker's values, once answered, with its info sealed to the approving side.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reveal {
    pub x: String,
    pub n: String,
    pub sealed: String,
}

fn h(parts: &[&[u8]]) -> [u8; 32] {
    let mut c = digest::Context::new(&digest::SHA256);
    for p in parts {
        c.update(p);
    }
    c.finish().as_ref().try_into().expect("32 bytes")
}

fn ctx(what: &str) -> Vec<u8> {
    format!("{CONTEXT} {what}").into_bytes()
}

struct Len32;
impl hkdf::KeyType for Len32 {
    fn len(&self) -> usize {
        32
    }
}

fn kdf(salt: &[u8], ikm: &[u8], info: &str) -> [u8; 32] {
    let info = ctx(info);
    let parts: [&[u8]; 1] = [&info];
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(ikm);
    let okm = prk.expand(&parts, Len32).expect("32 bytes");
    let mut k = [0u8; 32];
    okm.fill(&mut k).expect("32 bytes");
    k
}

fn seal(key: &[u8; 32], aad: &[u8], plain: &[u8]) -> String {
    let k = LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, key).expect("32 bytes"));
    let mut nonce = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce).expect("the system's random numbers");
    let mut buf = plain.to_vec();
    k.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(aad), &mut buf).expect("seals");
    let mut out = nonce.to_vec();
    out.extend_from_slice(&buf);
    wire::b64(&out)
}

fn open(key: &[u8; 32], aad: &[u8], sealed: &str) -> Option<Vec<u8>> {
    let bytes = wire::unb64(sealed)?;
    if bytes.len() < NONCE_LEN + 16 {
        return None;
    }
    let (nonce, rest) = bytes.split_at(NONCE_LEN);
    let mut rest = rest.to_vec();
    let k = LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, key).expect("32 bytes"));
    let plain = k.open_in_place(Nonce::try_assume_unique_for_key(nonce).ok()?, Aad::from(aad), &mut rest).ok()?;
    Some(plain.to_vec())
}

fn random32() -> [u8; 32] {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).expect("the system's random numbers");
    b
}

fn ephemeral() -> (EphemeralPrivateKey, [u8; 32]) {
    let rng = SystemRandom::new();
    let k = EphemeralPrivateKey::generate(&X25519, &rng).expect("an X25519 key");
    let p: [u8; 32] = k.compute_public_key().expect("its public half").as_ref().try_into().expect("32 bytes");
    (k, p)
}

fn agree(mine: EphemeralPrivateKey, theirs: &[u8]) -> Option<[u8; 32]> {
    if theirs.len() != 32 {
        return None;
    }
    let dh = agreement::agree_ephemeral(mine, &UnparsedPublicKey::new(&X25519, theirs), |s| {
        <[u8; 32]>::try_from(s).ok()
    })
    .ok()??;
    // An all-zero secret means a public key of small order: refused.
    (dh != [0u8; 32]).then_some(dh)
}

fn b32(s: &str) -> Option<[u8; 32]> {
    wire::unb64(s)?.try_into().ok()
}

/// The commitment the asker posts first.
pub fn commitment(id: &str, x_asker: &[u8; 32], n_asker: &[u8; 32], info: &[u8]) -> [u8; 32] {
    h(&[&ctx("commit"), id.as_bytes(), x_asker, n_asker, &h(&[info])])
}

/// The key both sides agreed on, and what follows from it.
pub struct Joined {
    id: String,
    t: [u8; 32],
    dh: [u8; 32],
}

impl Joined {
    fn new(id: &str, dh: [u8; 32], x_asker: &[u8], x_answer: &[u8], n_asker: &[u8], n_answer: &[u8], info: &[u8]) -> Joined {
        let t = h(&[&ctx("transcript"), id.as_bytes(), x_asker, x_answer, n_asker, n_answer, &h(&[info])]);
        Joined { id: id.to_string(), t, dh }
    }

    /// The six digits both screens agree on: shown on the new phone, typed on the approving device.
    pub fn digits(&self) -> String {
        let d = h(&[&ctx("digits"), &self.t]);
        format!("{:06}", u32::from_be_bytes([d[0], d[1], d[2], d[3]]) % 1_000_000)
    }

    /// The four digits that close the join, keyed to this exchange and to the statement that adds the phone: shown on
    /// the approving device, typed on the new phone.
    pub fn confirm(&self, add_id: &str) -> String {
        let k = hmac::Key::new(hmac::HMAC_SHA256, &kdf(&self.t, &self.dh, "confirm"));
        let tag = hmac::sign(&k, add_id.as_bytes());
        let b = tag.as_ref();
        format!("{:04}", u32::from_be_bytes([b[0], b[1], b[2], b[3]]) % 10_000)
    }

    /// Seals the result for the new phone (the approving side).
    pub fn seal_result(&self, plain: &[u8]) -> String {
        seal(&kdf(&self.t, &self.dh, "result"), self.id.as_bytes(), plain)
    }

    /// Opens the result (the new phone); `None` when it was not sealed by the other end of this exchange.
    pub fn open_result(&self, sealed: &str) -> Option<Vec<u8>> {
        if sealed.len() > RESULT_MAX {
            return None;
        }
        open(&kdf(&self.t, &self.dh, "result"), self.id.as_bytes(), sealed)
    }
}

/// The new phone's side.
pub struct Asker {
    pub id: String,
    x: EphemeralPrivateKey,
    x_pub: [u8; 32],
    n: [u8; 32],
    info: Vec<u8>,
}

impl Asker {
    /// A fresh join for this info, with an id of its own.
    pub fn new(info: &JoinInfo) -> Asker {
        let (x, x_pub) = ephemeral();
        Asker { id: super::new_id(), x, x_pub, n: random32(), info: serde_json::to_vec(info).expect("JSON") }
    }

    /// What it posts first (base64url).
    pub fn commit(&self) -> String {
        wire::b64(&commitment(&self.id, &self.x_pub, &self.n, &self.info))
    }

    /// Once answered: its reveal, and the agreed key. `None` when the answer is not a key.
    pub fn reveal(self, answer: &Answer) -> Option<(Reveal, Joined)> {
        let (xa, na) = (b32(&answer.x)?, b32(&answer.n)?);
        let commit = commitment(&self.id, &self.x_pub, &self.n, &self.info);
        let dh = agree(self.x, &xa)?;
        let mut aad = self.id.as_bytes().to_vec();
        aad.extend_from_slice(&commit);
        let sealed = seal(&kdf(self.id.as_bytes(), &dh, "reveal"), &aad, &self.info);
        let joined = Joined::new(&self.id, dh, &self.x_pub, &xa, &self.n, &na, &self.info);
        Some((Reveal { x: wire::b64(&self.x_pub), n: wire::b64(&self.n), sealed }, joined))
    }
}

/// The approving side, from its answer until the reveal.
pub struct Approver {
    x: EphemeralPrivateKey,
    x_pub: [u8; 32],
    n: [u8; 32],
}

impl Default for Approver {
    fn default() -> Self {
        Self::new()
    }
}

impl Approver {
    pub fn new() -> Approver {
        let (x, x_pub) = ephemeral();
        Approver { x, x_pub, n: random32() }
    }

    pub fn answer(&self) -> Answer {
        Answer { x: wire::b64(&self.x_pub), n: wire::b64(&self.n) }
    }

    /// Takes the reveal: checks it against the commitment the join was posted with, opens the info. `None` when
    /// anything fails to check, which ends the join.
    pub fn take(self, id: &str, commit: &str, reveal: &Reveal) -> Option<(Joined, JoinInfo)> {
        let (xn, nn, commit) = (b32(&reveal.x)?, b32(&reveal.n)?, b32(commit)?);
        if reveal.sealed.len() > REVEAL_MAX {
            return None;
        }
        let dh = agree(self.x, &xn)?;
        let mut aad = id.as_bytes().to_vec();
        aad.extend_from_slice(&commit);
        let info_bytes = open(&kdf(id.as_bytes(), &dh, "reveal"), &aad, &reveal.sealed)?;
        if info_bytes.len() > INFO_MAX || commitment(id, &xn, &nn, &info_bytes) != commit {
            return None;
        }
        let info: JoinInfo = serde_json::from_slice(&info_bytes).ok()?;
        if !info.is_sound() {
            return None;
        }
        Some((Joined::new(id, dh, &xn, &self.x_pub, &nn, &self.n, &info_bytes), info))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> JoinInfo {
        JoinInfo {
            name: "Pixel 9".into(),
            os: "android".into(),
            key: wire::b64(&[7u8; 32]),
            token_hash: "a".repeat(64),
        }
    }

    #[test]
    fn both_sides_agree_and_only_they_can_open_the_result() {
        let asker = Asker::new(&info());
        let (id, commit) = (asker.id.clone(), asker.commit());
        let approver = Approver::new();
        let answer = approver.answer();
        let (reveal, n_side) = asker.reveal(&answer).unwrap();
        let (a_side, seen) = approver.take(&id, &commit, &reveal).unwrap();
        assert_eq!(seen, info());
        assert_eq!(n_side.digits(), a_side.digits());
        assert_eq!(n_side.digits().len(), 6);
        assert_eq!(n_side.confirm("add-1"), a_side.confirm("add-1"));
        assert_ne!(a_side.confirm("add-1"), a_side.confirm("add-2"));
        let sealed = a_side.seal_result(b"{\"v\":1}");
        assert_eq!(n_side.open_result(&sealed).unwrap(), b"{\"v\":1}");
        // Another exchange's key opens nothing.
        let other = Asker::new(&info());
        let (_, o) = other.reveal(&Approver::new().answer()).unwrap();
        assert!(o.open_result(&sealed).is_none());
    }

    #[test]
    fn a_reveal_that_does_not_match_its_commitment_is_refused() {
        let asker = Asker::new(&info());
        let id = asker.id.clone();
        let approver = Approver::new();
        let (mut reveal, _) = asker.reveal(&approver.answer()).unwrap();
        // A commitment to another value (a service that swapped what it carried).
        let wrong = wire::b64(&[9u8; 32]);
        assert!(Approver::new().take(&id, &wrong, &reveal).is_none());
        reveal.n = wire::b64(&[1u8; 32]);
        let commit = wire::b64(&[0u8; 32]);
        assert!(approver.take(&id, &commit, &reveal).is_none());
    }

    #[test]
    fn a_man_in_the_middle_gets_two_different_transcripts() {
        // The service answers the phone with its own key and asks the approver with its own commitment: each side's
        // digits come from a different exchange, and matching them is chance alone.
        let phone = Asker::new(&info());
        let (pid, _) = (phone.id.clone(), phone.commit());
        let middle_to_phone = Approver::new();
        let (_, phone_side) = phone.reveal(&middle_to_phone.answer()).unwrap();
        let middle = Asker::new(&JoinInfo { name: "Pixel 9".into(), ..info() });
        let (mid, mcommit) = (middle.id.clone(), middle.commit());
        let approver = Approver::new();
        let (mreveal, _) = middle.reveal(&approver.answer()).unwrap();
        let (approver_side, _) = approver.take(&mid, &mcommit, &mreveal).unwrap();
        assert_ne!(pid, mid);
        // Distinct transcripts (the digits may collide by chance: one in a million).
        assert_ne!(phone_side.t, approver_side.t);
    }

    #[test]
    fn an_unsound_info_is_refused() {
        for bad in [
            JoinInfo { name: "".into(), ..info() },
            JoinInfo { name: "x".repeat(65), ..info() },
            JoinInfo { name: "a\u{7}b".into(), ..info() },
            JoinInfo { os: "windows".into(), ..info() },
            JoinInfo { key: "short".into(), ..info() },
            JoinInfo { token_hash: "A".repeat(64), ..info() },
        ] {
            assert!(!bad.is_sound(), "{bad:?}");
            let asker = Asker::new(&bad);
            let (id, commit) = (asker.id.clone(), asker.commit());
            let approver = Approver::new();
            let (reveal, _) = asker.reveal(&approver.answer()).unwrap();
            assert!(approver.take(&id, &commit, &reveal).is_none());
        }
        assert!(info().is_sound());
    }

    #[test]
    fn a_small_order_key_is_refused() {
        let asker = Asker::new(&info());
        assert!(asker.reveal(&Answer { x: wire::b64(&[0u8; 32]), n: wire::b64(&[1u8; 32]) }).is_none());
    }
}
