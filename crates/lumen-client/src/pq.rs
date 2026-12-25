//! R20-PQ-IDS (`docs/CRYPTO.md`, "Identities"): the post-quantum partner of every member key. ML-DSA-65 (FIPS 204,
//! RustCrypto's `ml-dsa`, pinned), always beside Ed25519 and never in its place: a statement, a link's hello and a
//! device's hello carry both signatures, and each side checks both, so a forger must break both.
//!
//! One module for the engine, the phone's shell and the tests, so the contexts and the encodings are the same
//! everywhere. Keys are kept as their 32-byte seed (FIPS 204's ξ); the public key is 1,952 bytes, a signature 3,309.
//! Signing is deterministic (FIPS 204's `ML-DSA.Sign` with an all-zero `rnd`), which FIPS 204 allows; nothing here
//! signs where a fault could be induced.

use std::{
    collections::HashSet,
    sync::{Mutex, OnceLock},
};

use lumen_proto::link::{b64url_decode, b64url_encode};
use ml_dsa::{EncodedVerifyingKey, MlDsa65, Signature, SigningKey, VerifyingKey};

/// Every ML-DSA signature in Lumen is made under one of these contexts (FIPS 204's `ctx`), so one key never signs
/// two kinds of thing alike. The message under each is the same bytes the Ed25519 signature beside it covers.
pub const CTX_STATEMENT: &[u8] = b"lumen-set-statement-pq-v1";
/// A link's hello (SET.md): over the same 32 exported bytes and role as the Ed25519 hello.
pub const CTX_SET_HELLO: &[u8] = b"lumen-set-hello-pq-v1";
/// The engine proving itself to a device (REMOTE.md): over the 32 bytes the TLS session exports for
/// [`REMOTE_EXPORTER_LABEL`].
pub const CTX_REMOTE_ENGINE: &[u8] = b"lumen-remote-engine-pq-v1";
/// A device proving itself to the engine, beside its token, over the same 32 bytes.
pub const CTX_REMOTE_DEVICE: &[u8] = b"lumen-remote-device-pq-v1";
/// The TLS exporter label of a device's connection (RFC 8446 §7.5; no context).
pub const REMOTE_EXPORTER_LABEL: &[u8] = b"lumen-remote-pq-v1";

/// The sizes of ML-DSA-65's encodings.
pub const PUBLIC_LEN: usize = 1952;
pub const SIGNATURE_LEN: usize = 3309;
pub const SEED_LEN: usize = 32;

/// An ML-DSA-65 key pair. Its `Debug` never shows the seed.
pub struct PqKey {
    sk: SigningKey<MlDsa65>,
    public: Vec<u8>,
}

impl std::fmt::Debug for PqKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PqKey({})", b64url_encode(&self.fingerprint()))
    }
}

impl PqKey {
    /// The key pair of a 32-byte seed (FIPS 204's `ML-DSA.KeyGen_internal(ξ)`).
    pub fn from_seed(seed: &[u8; SEED_LEN]) -> PqKey {
        let sk = SigningKey::<MlDsa65>::from_seed(&(*seed).into());
        let public = sk.expanded_key().verifying_key().encode().as_slice().to_vec();
        PqKey { sk, public }
    }

    /// A new key pair, and the seed to keep it by.
    pub fn make() -> (PqKey, [u8; SEED_LEN]) {
        let mut seed = [0u8; SEED_LEN];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut seed).expect("the system's randomness");
        (PqKey::from_seed(&seed), seed)
    }

    /// Reads a kept seed: exactly 32 bytes.
    pub fn from_seed_bytes(bytes: &[u8]) -> Option<PqKey> {
        let seed: [u8; SEED_LEN] = bytes.try_into().ok()?;
        Some(PqKey::from_seed(&seed))
    }

    pub fn public(&self) -> &[u8] {
        &self.public
    }

    pub fn public_b64(&self) -> String {
        b64url_encode(&self.public)
    }

    /// SHA-256 of the public key: what a pairing link's `p=` carries.
    pub fn fingerprint(&self) -> [u8; 32] {
        fingerprint_of(&self.public)
    }

    /// Signs `msg` under `ctx` (one of the `CTX_` constants).
    pub fn sign(&self, ctx: &[u8], msg: &[u8]) -> Vec<u8> {
        self.sk
            .expanded_key()
            .sign_deterministic(msg, ctx)
            .expect("a context under 256 bytes")
            .encode()
            .as_slice()
            .to_vec()
    }

    pub fn sign_b64(&self, ctx: &[u8], msg: &[u8]) -> String {
        b64url_encode(&self.sign(ctx, msg))
    }
}

/// SHA-256 of a public key's bytes.
pub fn fingerprint_of(public: &[u8]) -> [u8; 32] {
    ring::digest::digest(&ring::digest::SHA256, public).as_ref().try_into().expect("32 bytes")
}

/// Whether `public` (base64url) reads as an ML-DSA-65 public key.
pub fn is_public_b64(public: &str) -> bool {
    b64url_decode(public).is_some_and(|b| b.len() == PUBLIC_LEN)
}

/// Signatures already checked good in this process, by the SHA-256 of what was checked: the set's list is worked out
/// again at every change, and each of its statements would be checked again. Only good ones are kept, at most 20,000.
fn checked() -> &'static Mutex<HashSet<[u8; 32]>> {
    static C: OnceLock<Mutex<HashSet<[u8; 32]>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashSet::new()))
}

fn check_id(public: &[u8], ctx: &[u8], msg: &[u8], sig: &[u8]) -> [u8; 32] {
    let mut c = ring::digest::Context::new(&ring::digest::SHA256);
    for part in [public, ctx, msg, sig] {
        c.update(&(part.len() as u64).to_be_bytes());
        c.update(part);
    }
    c.finish().as_ref().try_into().expect("32 bytes")
}

/// Whether `sig` is `public`'s ML-DSA-65 signature of `msg` under `ctx`.
pub fn verify(public: &[u8], ctx: &[u8], msg: &[u8], sig: &[u8]) -> bool {
    if public.len() != PUBLIC_LEN || sig.len() != SIGNATURE_LEN {
        return false;
    }
    let id = check_id(public, ctx, msg, sig);
    if checked().lock().unwrap_or_else(|p| p.into_inner()).contains(&id) {
        return true;
    }
    let Ok(enc) = EncodedVerifyingKey::<MlDsa65>::try_from(public) else { return false };
    let vk = VerifyingKey::<MlDsa65>::decode(&enc);
    let Ok(s) = Signature::<MlDsa65>::try_from(sig) else { return false };
    let good = vk.verify_with_context(msg, ctx, &s);
    if good {
        let mut c = checked().lock().unwrap_or_else(|p| p.into_inner());
        if c.len() >= 20_000 {
            c.clear();
        }
        c.insert(id);
    }
    good
}

/// [`verify`] with the key and the signature in base64url.
pub fn verify_b64(public: &str, ctx: &[u8], msg: &[u8], sig: &str) -> bool {
    match (b64url_decode(public), b64url_decode(sig)) {
        (Some(p), Some(s)) => verify(&p, ctx, msg, &s),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_and_checks_under_its_own_context_only() {
        let (k, seed) = PqKey::make();
        assert_eq!(k.public().len(), PUBLIC_LEN);
        assert_eq!(PqKey::from_seed(&seed).public(), k.public());
        let sig = k.sign(CTX_SET_HELLO, b"hello");
        assert_eq!(sig.len(), SIGNATURE_LEN);
        assert!(verify(k.public(), CTX_SET_HELLO, b"hello", &sig));
        assert!(!verify(k.public(), CTX_STATEMENT, b"hello", &sig));
        assert!(!verify(k.public(), CTX_SET_HELLO, b"hellO", &sig));
        let (other, _) = PqKey::make();
        assert!(!verify(other.public(), CTX_SET_HELLO, b"hello", &sig));
        let mut bad = sig.clone();
        bad[100] ^= 1;
        assert!(!verify(k.public(), CTX_SET_HELLO, b"hello", &bad));
        assert!(!format!("{k:?}").contains(&b64url_encode(&seed)));
    }
}
