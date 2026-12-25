//! Push (`docs/PUSH.md`): what an engine and the relay say on the relay's push route, and the sealing of a notice to
//! a device's key, shared by the engine (which seals) and the phone's app (which opens).
//!
//! - **The route.** `wss://<relay>/v1/push`: the same challenge and proof as a control socket (the host's key, bound
//!   to the relay's name), then one JSON request at a time and its answer. The engine opens it when it has something
//!   to send and closes it when it has had nothing for a while; nothing is held for push otherwise.
//! - **The seal.** ChaCha20-Poly1305 under a 32-byte key the device made and gave its computer at registration, over
//!   its TLS connection. A sealed notice is `0x01 || nonce (12 random bytes) || ciphertext and tag`, the associated
//!   data `"lumen-push-v1\n" || device id`, the plain text JSON padded with spaces to a multiple of 512 bytes so its
//!   size says little. The relay and the push service see only the sealed bytes, in base64url.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey};
use serde::{Deserialize, Serialize};
use tokio_tungstenite::tungstenite::Message;

use crate::{
    Error, HostKey, Relay,
    conn::{Ws, close_error, next_text},
    wire,
};

/// The push route.
pub const PUSH_PATH: &str = "/v1/push";
/// The seal's format, its first byte.
pub const SEAL_V1: u8 = 1;
/// The words before the device id in the associated data.
pub const SEAL_CONTEXT: &[u8] = b"lumen-push-v1\n";
/// The plain text is padded to a multiple of this.
pub const PAD: usize = 512;
/// The most plain text a seal takes: its base64url is then 3,452 characters, under the 4,096 bytes a push may carry
/// with its few names.
pub const PLAIN_MAX: usize = 2_560;
/// The most sealed text (base64url) the relay takes in one push.
pub const SEALED_MAX: usize = 3_600;
/// The longest token the relay and the engine take.
pub const TOKEN_MAX: usize = 4_096;
/// How long a request may wait for its answer.
pub const ANSWER_TIME: Duration = Duration::from_secs(20);

/// One push, from the engine to the relay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PushRequest {
    /// The engine's own number for it, given back in the answer.
    pub id: u64,
    /// `fcm` (or `apns`, later).
    pub service: String,
    pub token: String,
    /// The sealed notice, base64url.
    pub data: String,
    /// A notice to show at once (high priority) rather than a silent take-down (normal).
    pub urgent: bool,
    /// How long the push service may hold it for a phone that is off, in seconds (at most 28 days).
    pub ttl: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushRequestFrame {
    pub push: PushRequest,
}

/// What became of a push.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PushOutcome {
    /// The push service took it.
    Sent,
    /// The push service says the token is no longer valid: forget it.
    Gone,
    /// Over the relay's limit for this host or this token, this hour.
    Limited,
    /// The relay or the push service refused it as it is (too big, a token of the wrong shape, a service it lacks).
    Refused,
    /// The push service could not be reached or failed; nothing is known.
    Failed,
    /// Anything a newer relay says.
    #[serde(other)]
    Unknown,
}

/// The relay's answer to one push.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushAnswer {
    pub id: u64,
    pub result: PushOutcome,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushAnswerFrame {
    pub pushed: PushAnswer,
}

/// What the relay says after the proof, before any request: the services it sends through and its hourly limits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PushHello {
    pub services: Vec<String>,
    pub per_host_hour: u32,
    pub per_token_hour: u32,
}

fn aad(device_id: &str) -> Vec<u8> {
    let mut a = SEAL_CONTEXT.to_vec();
    a.extend_from_slice(device_id.as_bytes());
    a
}

fn aead_key(key: &[u8; 32]) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, key).expect("a 32-byte key"))
}

/// Seals `plain` (JSON, at most [`PLAIN_MAX`] bytes) for the device: base64url of `0x01 || nonce || ciphertext`.
/// `None` when it is too long.
pub fn seal(key: &[u8; 32], device_id: &str, plain: &[u8]) -> Option<String> {
    if plain.len() > PLAIN_MAX {
        return None;
    }
    let mut body = plain.to_vec();
    let padded = body.len().div_ceil(PAD).max(1) * PAD;
    body.resize(padded.min(PLAIN_MAX), b' ');
    let mut nonce = [0u8; 12];
    getrandom::fill(&mut nonce).ok()?;
    aead_key(key)
        .seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(aad(device_id)), &mut body)
        .ok()?;
    let mut out = Vec::with_capacity(1 + 12 + body.len());
    out.push(SEAL_V1);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&body);
    Some(wire::b64(&out))
}

/// Opens what [`seal`] made. `None` for anything else: another key, another device, a changed byte.
pub fn open(key: &[u8; 32], device_id: &str, sealed: &str) -> Option<Vec<u8>> {
    let bytes = wire::unb64(sealed)?;
    if bytes.len() < 1 + 12 + 16 || bytes[0] != SEAL_V1 {
        return None;
    }
    let nonce: [u8; 12] = bytes[1..13].try_into().ok()?;
    let mut body = bytes[13..].to_vec();
    let plain =
        aead_key(key).open_in_place(Nonce::assume_unique_for_key(nonce), Aad::from(aad(device_id)), &mut body).ok()?;
    let end = plain.iter().rposition(|b| *b != b' ').map_or(0, |i| i + 1);
    Some(plain[..end].to_vec())
}

/// A new key for a device: 32 random bytes.
pub fn new_key() -> [u8; 32] {
    let mut k = [0u8; 32];
    getrandom::fill(&mut k).expect("the system's random numbers");
    k
}

/// Reads a key as registration gives it (base64url, 32 bytes).
pub fn read_key(s: &str) -> Option<[u8; 32]> {
    wire::unb64(s)?.try_into().ok()
}

/// A token the relay and the engine take: 1 to 4,096 printable ASCII characters, no space.
pub fn token_ok(t: &str) -> bool {
    !t.is_empty() && t.len() <= TOKEN_MAX && t.bytes().all(|b| b.is_ascii_graphic())
}

/// The engine's side of the push route: opened when there is something to send, one request at a time.
pub struct PushLink {
    ws: Ws,
    next: u64,
    hello: PushHello,
    address: String,
}

impl std::fmt::Debug for PushLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PushLink({})", self.address)
    }
}

impl PushLink {
    /// Opens the route and proves the host's key. A relay that sends no pushes answers 404: `NotARelay`.
    pub async fn open(relay: &Relay, key: &HostKey) -> Result<PushLink, Error> {
        let mut ws = relay.open(PUSH_PATH).await?;
        let proved = tokio::time::timeout(Duration::from_secs(10), async {
            let text = next_text(&mut ws).await?;
            let challenge = serde_json::from_str::<wire::Challenge>(&text)
                .ok()
                .and_then(|c| wire::unb64(&c.challenge))
                .filter(|c| c.len() == wire::CHALLENGE_LEN)
                .ok_or_else(|| Error::Protocol("no challenge".into()))?;
            let proof = serde_json::to_string(&key.prove(&challenge, &relay.name())).expect("plain JSON");
            ws.send(Message::text(proof)).await.map_err(|e| Error::Unreachable(e.to_string()))?;
            let text = next_text(&mut ws).await?;
            match serde_json::from_str::<wire::Accepted>(&text) {
                Ok(a) if a.host == key.host_id() => {}
                _ => return Err(Error::Protocol("the relay did not accept the key".into())),
            }
            let text = next_text(&mut ws).await?;
            serde_json::from_str::<PushHello>(&text).map_err(|_| Error::Protocol("no push hello".into()))
        })
        .await
        .map_err(|_| Error::Timeout)??;
        Ok(PushLink { ws, next: 1, hello: proved, address: relay.address() })
    }

    /// The relay's services and limits.
    pub fn hello(&self) -> &PushHello {
        &self.hello
    }

    /// The relay this link goes to, as [`Relay::address`] writes it.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Sends one push and waits for its answer. An error means the link is no good: open another.
    pub async fn send(
        &mut self,
        service: &str,
        token: &str,
        data: &str,
        urgent: bool,
        ttl: u32,
    ) -> Result<PushOutcome, Error> {
        let id = self.next;
        self.next += 1;
        let req = PushRequestFrame {
            push: PushRequest {
                id,
                service: service.to_string(),
                token: token.to_string(),
                data: data.to_string(),
                urgent,
                ttl,
            },
        };
        let text = serde_json::to_string(&req).expect("plain JSON");
        self.ws.send(Message::text(text)).await.map_err(|e| Error::Unreachable(e.to_string()))?;
        tokio::time::timeout(ANSWER_TIME, async {
            loop {
                match self.ws.next().await {
                    Some(Ok(Message::Text(t))) => {
                        if let Ok(a) = serde_json::from_str::<PushAnswerFrame>(&t)
                            && a.pushed.id == id
                        {
                            return Ok(a.pushed.result);
                        }
                    }
                    Some(Ok(Message::Close(frame))) => return Err(close_error(frame)),
                    Some(Ok(_)) => {}
                    Some(Err(e)) => return Err(Error::Unreachable(e.to_string())),
                    None => return Err(Error::Unreachable("the relay closed the connection".into())),
                }
            }
        })
        .await
        .map_err(|_| Error::Timeout)?
    }

    /// Closes the route.
    pub async fn close(mut self) {
        let _ = tokio::time::timeout(Duration::from_secs(2), self.ws.close(None)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seal_opens_only_with_its_key_and_device() {
        let key = new_key();
        let plain = br#"{"t":"gone","alertId":"al-1"}"#;
        let s = seal(&key, "d-1", plain).unwrap();
        assert_eq!(open(&key, "d-1", &s).unwrap(), plain);
        assert!(open(&key, "d-2", &s).is_none(), "another device");
        assert!(open(&new_key(), "d-1", &s).is_none(), "another key");
        let mut b = wire::unb64(&s).unwrap();
        let last = b.len() - 1;
        b[last] ^= 1;
        assert!(open(&key, "d-1", &wire::b64(&b)).is_none(), "a changed byte");
        // Each seal is new, and its size is a multiple of the pad.
        assert_ne!(seal(&key, "d-1", plain).unwrap(), s);
        assert_eq!(wire::unb64(&s).unwrap().len(), 1 + 12 + PAD + 16);
        let full = vec![b'x'; PLAIN_MAX];
        let s = seal(&key, "d-1", &full).unwrap();
        assert!(s.len() <= SEALED_MAX, "{}", s.len());
        assert!(seal(&key, "d-1", &vec![b'x'; PLAIN_MAX + 1]).is_none());
    }

    #[test]
    fn keys_and_tokens_are_read_strictly() {
        let k = new_key();
        assert_eq!(read_key(&wire::b64(&k)), Some(k));
        assert!(read_key("short").is_none());
        assert!(token_ok("fXk2:APA91b-_x"));
        assert!(!token_ok(""));
        assert!(!token_ok("a b"));
        assert!(!token_ok(&"x".repeat(TOKEN_MAX + 1)));
    }
}
