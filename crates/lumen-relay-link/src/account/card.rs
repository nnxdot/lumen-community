//! A computer's card (`docs/ACCOUNT.md`, "The card and its key"): what a member of its set needs to find it, sealed
//! under a key worked out from the set's id, so the service that keeps it reads nothing.

use ring::{
    aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    hkdf,
};
use serde::{Deserialize, Serialize};

use crate::wire;

/// The context every card's key and aad start from.
pub const CARD_CONTEXT: &str = "lumen-account-card-v1";
/// The plain text's size, whatever it holds: a 2-byte length, the JSON, zeros.
pub const PLAIN_LEN: usize = 480;
/// A sealed card's bytes: nonce, plain text, tag.
pub const SEALED_LEN: usize = NONCE_LEN + PLAIN_LEN + 16;
/// A sealed card on the wire: base64url without padding.
pub const CARD_CHARS: usize = (SEALED_LEN * 4).div_ceil(3);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardRelay {
    pub address: String,
    #[serde(rename = "hostId")]
    pub host_id: String,
}

/// What a card says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub v: u8,
    pub name: String,
    pub os: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<CardRelay>,
    #[serde(rename = "setId")]
    pub set_id: String,
    #[serde(rename = "memberId")]
    pub member_id: String,
    pub at: i64,
}

struct Len32;
impl hkdf::KeyType for Len32 {
    fn len(&self) -> usize {
        32
    }
}

fn key(set_id: &str) -> LessSafeKey {
    let salt = hkdf::Salt::new(hkdf::HKDF_SHA256, CARD_CONTEXT.as_bytes());
    let prk = salt.extract(set_id.as_bytes());
    let okm = prk.expand(&[b"card"], Len32).expect("32 bytes is a size HKDF gives");
    let mut k = [0u8; 32];
    okm.fill(&mut k).expect("32 bytes");
    LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &k).expect("a ChaCha20 key is 32 bytes"))
}

fn aad(account_id: &str, entry_id: &str) -> Vec<u8> {
    format!("{CARD_CONTEXT}\n{account_id}\n{entry_id}").into_bytes()
}

/// The JSON of a card, cut to fit: the name is shortened (at a character) until it does.
fn plain_json(card: &Card) -> Vec<u8> {
    let mut c = card.clone();
    loop {
        let j = serde_json::to_vec(&c).expect("a card serializes");
        if j.len() <= PLAIN_LEN - 2 {
            return j;
        }
        if c.name.pop().is_none() {
            // Nothing left to shorten: the rest is fixed-size ids and a relay address. Drop the relay.
            c.relay = None;
            let j = serde_json::to_vec(&c).expect("a card serializes");
            return if j.len() <= PLAIN_LEN - 2 { j } else { b"{}".to_vec() };
        }
    }
}

/// Seals a card for one entry of one account. Its wire form is always [`CARD_CHARS`] characters.
pub fn seal(card: &Card, account_id: &str, entry_id: &str) -> String {
    let json = plain_json(card);
    let mut plain = Vec::with_capacity(PLAIN_LEN + 16);
    plain.extend_from_slice(&(json.len() as u16).to_be_bytes());
    plain.extend_from_slice(&json);
    plain.resize(PLAIN_LEN, 0);
    let mut nonce = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce).expect("the system's random numbers");
    key(&card.set_id)
        .seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(aad(account_id, entry_id)), &mut plain)
        .expect("a card fits");
    let mut out = nonce.to_vec();
    out.extend_from_slice(&plain);
    wire::b64(&out)
}

/// Opens a card with the set's id; `None` when it is another set's, or was changed, or is not a card.
pub fn open(sealed: &str, set_id: &str, account_id: &str, entry_id: &str) -> Option<Card> {
    let bytes = wire::unb64(sealed)?;
    if bytes.len() != SEALED_LEN {
        return None;
    }
    let (nonce, rest) = bytes.split_at(NONCE_LEN);
    let mut rest = rest.to_vec();
    let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
    let plain = key(set_id).open_in_place(nonce, Aad::from(aad(account_id, entry_id)), &mut rest).ok()?;
    let n = u16::from_be_bytes([plain[0], plain[1]]) as usize;
    if n > PLAIN_LEN - 2 {
        return None;
    }
    let card: Card = serde_json::from_slice(&plain[2..2 + n]).ok()?;
    (card.v == 1 && card.set_id == set_id).then_some(card)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str) -> Card {
        Card {
            v: 1,
            name: name.into(),
            os: "linux".into(),
            relay: Some(CardRelay { address: "relay.example".into(), host_id: "a".repeat(32) }),
            set_id: "set-one".into(),
            member_id: "m1".into(),
            at: 1,
        }
    }

    #[test]
    fn a_card_opens_only_for_its_set_account_and_entry() {
        let c = card("Sam's Mac");
        let s = seal(&c, "acct", "entry");
        assert_eq!(s.len(), CARD_CHARS);
        assert_eq!(open(&s, "set-one", "acct", "entry"), Some(c));
        assert_eq!(open(&s, "set-two", "acct", "entry"), None);
        assert_eq!(open(&s, "set-one", "other", "entry"), None);
        assert_eq!(open(&s, "set-one", "acct", "moved"), None);
        let mut b = wire::unb64(&s).unwrap();
        b[40] ^= 1;
        assert_eq!(open(&wire::b64(&b), "set-one", "acct", "entry"), None);
    }

    #[test]
    fn every_card_is_one_size_and_a_long_name_is_cut() {
        let short = seal(&card("a"), "acct", "e");
        let long = seal(&card(&"é".repeat(400)), "acct", "e");
        assert_eq!((short.len(), long.len()), (CARD_CHARS, CARD_CHARS));
        let back = open(&long, "set-one", "acct", "e").unwrap();
        assert!(back.name.chars().all(|c| c == 'é') && !back.name.is_empty());
        assert!(!short.contains("relay") && wire::unb64(&short).unwrap().windows(5).all(|w| w != b"relay"));
    }
}
