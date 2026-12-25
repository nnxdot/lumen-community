//! Lumen's one TLS crypto provider (docs/CRYPTO.md, "Links"). Every TLS config in Lumen, client or server, is
//! built from [`provider`], so every connection offers the same key exchanges in the same order:
//!
//! 1. **X25519MLKEM768** (codepoint 0x11EC, draft-ietf-tls-ecdhe-mlkem): ML-KEM-768 (FIPS 203) and X25519 together.
//!    The session's secret is ML-KEM's shared secret followed by X25519's, so an attacker must break both.
//! 2. X25519, then P-256 and P-384: classic, for an older build of Lumen and for services that have no hybrid yet.
//!
//! The rest of the provider is `ring`'s, as before: its ciphers, its signatures, its random numbers. ML-KEM comes from
//! RustCrypto's `ml-kem`, pure Rust, so this builds for every target `ring` builds for (Windows, macOS, Linux,
//! Android, iOS) with no C, assembler or CMake of its own.
//!
//! A client sends both key shares in its first message (the hybrid's, and its X25519 half as a share of its own,
//! which rustls's `hybrid_component` allows): a server that knows the hybrid picks it; an older one picks X25519 from
//! the same message, with no extra round trip.

use std::sync::{Arc, OnceLock};

use ml_kem::{Decapsulate, Encapsulate, Kem, KeyExport, MlKem768, array::Array};
use rustls::{
    CommonState, Error, NamedGroup, PeerMisbehaved, ProtocolVersion,
    crypto::{ActiveKeyExchange, CompletedKeyExchange, CryptoProvider, SharedSecret, SupportedKxGroup, ring},
};

/// ML-KEM-768's encapsulation key: the client's half of the hybrid share.
const MLKEM_KEY: usize = 1184;
/// ML-KEM-768's ciphertext: the server's half.
const MLKEM_CIPHERTEXT: usize = 1088;
/// An X25519 public key.
const X25519_LEN: usize = 32;

/// The hybrid key exchange, X25519MLKEM768. ML-KEM's part comes first in each share and in the secret, as the draft
/// says for this group.
#[derive(Debug)]
pub struct X25519MlKem768;

/// The hybrid group, for a config's list.
pub static X25519MLKEM768: &dyn SupportedKxGroup = &X25519MlKem768;

/// What every Lumen TLS config offers, most wanted first.
pub static GROUPS: &[&dyn SupportedKxGroup] =
    &[X25519MLKEM768, ring::kx_group::X25519, ring::kx_group::SECP256R1, ring::kx_group::SECP384R1];

fn bad_share() -> Error {
    Error::PeerMisbehaved(PeerMisbehaved::InvalidKeyShare)
}

impl SupportedKxGroup for X25519MlKem768 {
    fn start(&self) -> Result<Box<dyn ActiveKeyExchange>, Error> {
        let classical = ring::kx_group::X25519.start()?;
        let (decap, encap) = MlKem768::generate_keypair();
        let mut share = Vec::with_capacity(MLKEM_KEY + X25519_LEN);
        share.extend_from_slice(&encap.to_bytes());
        share.extend_from_slice(classical.pub_key());
        Ok(Box::new(Active { classical, decap, share }))
    }

    /// The server's side: encapsulate to the client's ML-KEM key and agree on X25519 with its other half.
    fn start_and_complete(&self, client_share: &[u8]) -> Result<CompletedKeyExchange, Error> {
        if client_share.len() != MLKEM_KEY + X25519_LEN {
            return Err(bad_share());
        }
        let (pq, classical) = client_share.split_at(MLKEM_KEY);
        let key = Array::try_from(pq).map_err(|_| bad_share())?;
        // FIPS 203's input check (the modulus check) is done here: a key that fails it is refused.
        let encap = ml_kem::EncapsulationKey::<MlKem768>::new(&key).map_err(|_| bad_share())?;
        let (ciphertext, pq_secret) = encap.encapsulate();
        let cl = ring::kx_group::X25519.start_and_complete(classical)?;
        let mut pub_key = Vec::with_capacity(MLKEM_CIPHERTEXT + X25519_LEN);
        pub_key.extend_from_slice(&ciphertext);
        pub_key.extend_from_slice(&cl.pub_key);
        Ok(CompletedKeyExchange {
            group: NamedGroup::X25519MLKEM768,
            pub_key,
            secret: joined(&pq_secret, cl.secret.secret_bytes()),
        })
    }

    fn name(&self) -> NamedGroup {
        NamedGroup::X25519MLKEM768
    }

    fn usable_for_version(&self, version: ProtocolVersion) -> bool {
        version == ProtocolVersion::TLSv1_3
    }
}

/// ML-KEM's secret then X25519's: 64 bytes.
fn joined(pq: &[u8], classical: &[u8]) -> SharedSecret {
    let mut s = Vec::with_capacity(pq.len() + classical.len());
    s.extend_from_slice(pq);
    s.extend_from_slice(classical);
    // SharedSecret wipes its bytes when dropped; this Vec is moved into it.
    SharedSecret::from(s)
}

/// A client's hybrid exchange that waits for the server's share.
struct Active {
    classical: Box<dyn ActiveKeyExchange>,
    decap: ml_kem::DecapsulationKey<MlKem768>,
    share: Vec<u8>,
}

impl ActiveKeyExchange for Active {
    fn complete(self: Box<Self>, server_share: &[u8]) -> Result<SharedSecret, Error> {
        if server_share.len() != MLKEM_CIPHERTEXT + X25519_LEN {
            return Err(bad_share());
        }
        let (pq, classical) = server_share.split_at(MLKEM_CIPHERTEXT);
        let ciphertext = Array::try_from(pq).map_err(|_| bad_share())?;
        let pq_secret = self.decap.decapsulate(&ciphertext);
        let cl = self.classical.complete(classical)?;
        Ok(joined(&pq_secret, cl.secret_bytes()))
    }

    /// The X25519 half, offered as a share of its own too, so an older server picks it with no second round trip.
    fn hybrid_component(&self) -> Option<(NamedGroup, &[u8])> {
        Some((self.classical.group(), self.classical.pub_key()))
    }

    fn complete_hybrid_component(self: Box<Self>, server_share: &[u8]) -> Result<SharedSecret, Error> {
        self.classical.complete(server_share)
    }

    fn pub_key(&self) -> &[u8] {
        &self.share
    }

    fn group(&self) -> NamedGroup {
        NamedGroup::X25519MLKEM768
    }
}

/// The provider every Lumen TLS config is built with: `ring`'s, with [`GROUPS`] as its key exchanges.
pub fn provider() -> Arc<CryptoProvider> {
    static P: OnceLock<Arc<CryptoProvider>> = OnceLock::new();
    P.get_or_init(|| Arc::new(CryptoProvider { kx_groups: GROUPS.to_vec(), ..ring::default_provider() })).clone()
}

/// The provider an older build of Lumen had: `ring`'s as it comes, classic key exchange only. For tests that stand in
/// for an older build at the other end; nothing in Lumen connects with it.
#[doc(hidden)]
pub fn classic_provider() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}

/// Makes [`provider`] the process's default, for a library that builds its own config from the default (the app's
/// updater). Does nothing when one is installed already.
pub fn install_default() {
    let _ = CryptoProvider::install_default((*provider()).clone());
}

/// Whether a finished handshake used the hybrid group.
pub fn is_pq(conn: &CommonState) -> bool {
    conn.negotiated_key_exchange_group().is_some_and(|g| g.name() == NamedGroup::X25519MLKEM768)
}

/// The group a finished handshake used, for a debug log line: "X25519MLKEM768", "X25519", or "none".
pub fn group_name(conn: &CommonState) -> String {
    conn.negotiated_key_exchange_group().map(|g| format!("{:?}", g.name())).unwrap_or_else(|| "none".into())
}

/// Logs the group a handshake agreed on, at debug only: when `LUMEN_NEXT_DEBUG` names `tls` (or is `all`).
pub fn note(what: &str, conn: &CommonState) {
    static ON: OnceLock<bool> = OnceLock::new();
    let on = *ON.get_or_init(|| {
        std::env::var("LUMEN_NEXT_DEBUG").is_ok_and(|v| v.split(',').any(|w| w.trim() == "tls" || w.trim() == "all"))
    });
    if on {
        eprintln!("lumen-tls: {what}: key exchange {}", group_name(conn));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hybrid_shares_and_secrets_agree() {
        let client = X25519MLKEM768.start().unwrap();
        assert_eq!(client.pub_key().len(), MLKEM_KEY + X25519_LEN);
        let server = X25519MLKEM768.start_and_complete(client.pub_key()).unwrap();
        assert_eq!(server.pub_key.len(), MLKEM_CIPHERTEXT + X25519_LEN);
        let secret = client.complete(&server.pub_key).unwrap();
        assert_eq!(secret.secret_bytes().len(), 64);
        assert_eq!(secret.secret_bytes(), server.secret.secret_bytes());
    }

    #[test]
    fn bad_shares_are_refused() {
        assert!(X25519MLKEM768.start_and_complete(&[0u8; 32]).is_err());
        // An ML-KEM key whose coefficients are out of range fails FIPS 203's modulus check.
        assert!(X25519MLKEM768.start_and_complete(&[0xff; MLKEM_KEY + X25519_LEN]).is_err());
        let client = X25519MLKEM768.start().unwrap();
        assert!(client.complete(&[1u8; 40]).is_err());
    }

    #[test]
    fn the_hybrid_is_offered_first() {
        let p = provider();
        assert_eq!(p.kx_groups[0].name(), NamedGroup::X25519MLKEM768);
        assert_eq!(p.kx_groups[1].name(), NamedGroup::X25519);
        assert!(classic_provider().kx_groups.iter().all(|g| g.name() != NamedGroup::X25519MLKEM768));
    }
}
