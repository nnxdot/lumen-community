//! What the relay and both sides agree on: paths, messages, close codes and the encodings. `docs/RELAY.md` is the
//! contract; this is it in code, shared by the relay program and the library.

use serde::{Deserialize, Serialize};

/// The words a host signs before the relay's challenge and the relay's name. (v2: the name was added, so a proof
/// given to one relay is worth nothing at another.)
pub const HOST_CONTEXT: &[u8] = b"lumen-relay-host-v2";
/// The length of the relay's challenge, in bytes.
pub const CHALLENGE_LEN: usize = 32;
/// A host id: 20 bytes of SHA-256, 32 characters of base32.
pub const HOST_ID_LEN: usize = 32;
/// A stream id: 16 random bytes, 26 characters of base32.
pub const STREAM_ID_LEN: usize = 26;

/// The control socket's path.
pub const HOST_PATH: &str = "/v1/host";
/// A host's side of a stream: this, then the stream id.
pub const HOST_STREAM_PATH: &str = "/v1/host/stream/";
/// A device's dial: this, then the host id.
pub const DEVICE_PATH: &str = "/v1/device/";

/// The close codes the relay uses. Limits and refusals are in 4400 to 4499; the reason says which in words.
pub mod code {
    /// A message or path the relay does not take (a text frame on a joined stream, a bad host id).
    pub const BAD_REQUEST: u16 = 4400;
    /// The host's signature did not check out, or it never answered the challenge.
    pub const BAD_SIGNATURE: u16 = 4401;
    /// JOIN.md: this relay takes hosts of accounts that include it (Lumen Pro), and the host's ticket is missing,
    /// not this relay's, or out of time.
    pub const NOT_INCLUDED: u16 = 4403;
    /// No host with that id holds a control socket.
    pub const HOST_NOT_THERE: u16 = 4404;
    /// The host did not open the stream within the wait (10 s).
    pub const HOST_NO_ANSWER: u16 = 4408;
    /// A newer control socket for the same host id took this one's place.
    pub const REPLACED: u16 = 4409;
    /// The stream id is not waiting: unknown, already joined, or its device gave up.
    pub const STREAM_GONE: u16 = 4410;
    /// A frame over the relay's size.
    pub const FRAME_TOO_BIG: u16 = 4413;
    /// A stream with no bytes for the idle time (10 minutes).
    pub const IDLE: u16 = 4420;
    /// A control socket that missed two pings.
    pub const MISSED_PINGS: u16 = 4421;
    /// Too many new device connections a minute, for this host id or from this address.
    pub const TOO_MANY_CONNECTS: u16 = 4429;
    /// The host has as many streams open as it may.
    pub const TOO_MANY_STREAMS: u16 = 4430;
    /// The host has passed its bytes for the day.
    pub const DAY_LIMIT: u16 = 4431;
    /// Too many control sockets held from this address at once.
    pub const TOO_MANY_HOSTS: u16 = 4432;
    /// The relay is stopping. (The WebSocket's own "going away".)
    pub const GOING_AWAY: u16 = 1001;
}

/// The relay's first message on a control socket.
#[derive(Debug, Serialize, Deserialize)]
pub struct Challenge {
    pub challenge: String,
}

/// The host's answer: its public key and its signature of `HOST_CONTEXT || challenge || name`, both base64url, where
/// `name` is the relay's host name as the host dialled it ([`relay_name`]).
#[derive(Debug, Serialize, Deserialize)]
pub struct Proof {
    pub key: String,
    pub sig: String,
    /// JOIN.md: on Lumen's own relay, the account's relay ticket (`POST /v1/account/relay`). Absent elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
}

/// The relay's word that the host is accepted, with its host id.
#[derive(Debug, Serialize, Deserialize)]
pub struct Accepted {
    pub host: String,
}

/// The relay asking the host to open a stream.
#[derive(Debug, Serialize, Deserialize)]
pub struct Open {
    pub open: String,
}

/// Sent by the relay to both ends of a stream once they are joined. Every frame after it is binary.
pub const JOINED: &str = r#"{"joined":true}"#;

const BASE32: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";

/// Base32 (RFC 4648) in lower case, without padding.
pub fn base32(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(5) * 8);
    let (mut acc, mut bits) = (0u32, 0u32);
    for &b in bytes {
        acc = (acc << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(BASE32[((acc >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(BASE32[((acc << (5 - bits)) & 31) as usize] as char);
    }
    out
}

/// True when `s` is `len` characters of base32 in lower case.
pub fn is_base32(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b))
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64url without padding.
pub fn b64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |acc, (i, &b)| acc | (b as u32) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            out.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

/// Reads base64url without padding. None for anything else.
pub fn unb64(s: &str) -> Option<Vec<u8>> {
    if s.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = B64.iter().position(|&x| x == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    // The bits left over must be zero, so each value has one spelling.
    if acc & ((1 << bits) - 1) != 0 {
        return None;
    }
    Some(out)
}

/// The host id of a public key: the first 20 bytes of its SHA-256, in base32.
pub fn host_id_of(public_key: &[u8]) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, public_key);
    base32(&digest.as_ref()[..20])
}

/// A relay's name as a host signs it: the host part of its address, in lower case, without brackets, a port or a
/// trailing dot. `"Relay.Example:443"`, `"relay.example."` and `"relay.example"` are all `relay.example`;
/// `"[::1]:8080"` is `::1`.
pub fn relay_name(authority: &str) -> String {
    let a = authority.trim();
    let host = if let Some(r) = a.strip_prefix('[') {
        r.split_once(']').map(|(h, _)| h).unwrap_or(r)
    } else {
        match a.rsplit_once(':') {
            Some((h, p)) if !h.contains(':') && p.bytes().all(|b| b.is_ascii_digit()) => h,
            _ => a,
        }
    };
    host.trim_end_matches('.').to_ascii_lowercase()
}

/// What a host signs: `HOST_CONTEXT || challenge || relay_name(name)`.
pub fn proof_message(challenge: &[u8], name: &str) -> Vec<u8> {
    let name = relay_name(name);
    let mut msg = Vec::with_capacity(HOST_CONTEXT.len() + challenge.len() + name.len());
    msg.extend_from_slice(HOST_CONTEXT);
    msg.extend_from_slice(challenge);
    msg.extend_from_slice(name.as_bytes());
    msg
}

/// Checks a host's proof against the challenge sent and the names this relay answers to. Returns its host id.
pub fn verify_proof(challenge: &[u8; CHALLENGE_LEN], proof: &Proof, names: &[&str]) -> Option<String> {
    let key = unb64(&proof.key)?;
    let sig = unb64(&proof.sig)?;
    if key.len() != 32 || sig.len() != 64 {
        return None;
    }
    let public = ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, &key);
    names.iter().find(|n| public.verify(&proof_message(challenge, n), &sig).is_ok())?;
    Some(host_id_of(&key))
}

/// A new stream id: 16 random bytes in base32.
pub fn new_stream_id() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("the system's random numbers");
    base32(&b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base32_is_rfc4648_lower() {
        assert_eq!(base32(b""), "");
        assert_eq!(base32(b"f"), "my");
        assert_eq!(base32(b"foobar"), "mzxw6ytboi");
        assert_eq!(base32(&[0u8; 20]).len(), HOST_ID_LEN);
        assert_eq!(base32(&[0u8; 16]).len(), STREAM_ID_LEN);
        assert!(is_base32(&new_stream_id(), STREAM_ID_LEN));
    }

    #[test]
    fn base64url_round_trips() {
        assert_eq!(b64(b"foobar"), "Zm9vYmFy");
        assert_eq!(b64(b"fo"), "Zm8");
        assert_eq!(b64(&[0xfb, 0xff]), "-_8");
        for n in 0..70u8 {
            let v: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37)).collect();
            assert_eq!(unb64(&b64(&v)).unwrap(), v);
        }
        assert!(unb64("Zm9=").is_none());
        assert!(unb64("Z").is_none());
        assert!(unb64("Zm9").is_none(), "non-zero spare bits");
    }
}
