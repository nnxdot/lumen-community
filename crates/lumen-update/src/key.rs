//! The owner's keys: an Ed25519 key pair whose public half is built into every build (`LUMEN_COMMUNITY_UPDATE_KEY`), and, from
//! round 20, a post-quantum pair beside it (`LUMEN_COMMUNITY_UPDATE_PQ_KEY`: an ML-DSA-65 key and an SLH-DSA-SHA2-128s key,
//! FIPS 204 and FIPS 205). The secret halves stay with the owner, off any machine that builds or serves Lumen.
//!
//! **Hybrid** (docs/CRYPTO.md, "Releases"): a build with the post-quantum keys built in takes a thing only when all
//! three signatures check out over the same words, so an attacker must break Ed25519 and both post-quantum methods. The
//! Ed25519 signature stays where it always was (`release.json.sig`, an engine's `sig`), so builds made before round 20
//! keep reading what is published; the post-quantum ones go beside it (`release.json.pq.sig`, `<program>.pq.sig`).
//! A build without post-quantum keys built in checks Ed25519 alone, as before (`scripts/build.mjs` refuses to make a
//! release that way).
//!
//! A signature here is over one line of words naming what it is for, the SHA-256 of the bytes, and, for a program,
//! the platform and build it is for (docs/UPDATES.md, "Signatures"), so a signature for one thing cannot stand for
//! another. It is written `<key id>:<signature>`, both in hex.
//!
//! The same key also signs the app's own downloads in the form Tauri's updater checks (minisign's): [`PublicKey::minisign`]
//! is the public key in that form, which the app hands the updater at run time.

use ring::signature::{ED25519, UnparsedPublicKey};

use crate::{base64, hex, unhex};

/// What a signature is for: the release list, or a lone engine's program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    Release,
    Live,
    Engine,
}

impl Label {
    fn word(self) -> &'static str {
        match self {
            Label::Live => "live",
            Label::Release => "release",
            Label::Engine => "engine",
        }
    }
}

/// The words a signature is made over.
pub fn message(label: Label, digest: &[u8; 32], extra: &str) -> Vec<u8> {
    format!("lumen-next-update/v1\n{}\n{}\n{extra}", label.word(), hex(digest)).into_bytes()
}

/// What an engine program's signature names beside its digest: the platform and the build.
pub fn engine_extra(platform: &str, build: u64) -> String {
    format!("{platform}\n{build}\n")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicKey {
    /// Eight bytes that name the key, so a signature says which key made it.
    pub id: [u8; 8],
    pub key: [u8; 32],
}

impl PublicKey {
    /// `<16 hex>:<64 hex>`.
    pub fn parse(s: &str) -> Result<PublicKey, String> {
        let (id, key) = s.trim().split_once(':').ok_or("a public key is written <key id>:<key>, in hex")?;
        let id: [u8; 8] = unhex(id).and_then(|v| v.try_into().ok()).ok_or("a key id is 16 hex digits")?;
        let key: [u8; 32] = unhex(key).and_then(|v| v.try_into().ok()).ok_or("a public key is 64 hex digits")?;
        Ok(PublicKey { id, key })
    }

    /// One or two keys, separated by commas; any that cannot be read are left out.
    pub fn parse_list(s: &str) -> Vec<PublicKey> {
        s.split(',').filter(|p| !p.trim().is_empty()).filter_map(|p| PublicKey::parse(p).ok()).collect()
    }

    pub fn id_hex(&self) -> String {
        hex(&self.id)
    }

    pub fn written(&self) -> String {
        format!("{}:{}", hex(&self.id), hex(&self.key))
    }

    /// The key as Tauri's updater takes it: minisign's public key file, in base64.
    pub fn minisign(&self) -> String {
        let mut raw = Vec::with_capacity(42);
        raw.extend_from_slice(b"Ed");
        raw.extend_from_slice(&self.id);
        raw.extend_from_slice(&self.key);
        let file =
            format!("untrusted comment: minisign public key: {}\n{}\n", hex(&self.id).to_uppercase(), base64(&raw));
        base64(file.as_bytes())
    }

    fn check(&self, msg: &[u8], sig: &[u8]) -> bool {
        UnparsedPublicKey::new(&ED25519, self.key).verify(msg, sig).is_ok()
    }
}

/// Whether `sig` (`<key id>:<signature>`) is a good Ed25519 signature by one of `keys` over `label`, `digest` and
/// `extra`. The Ed25519 half alone: what a build made before round 20 checks. Lumen's own checks use
/// [`verify_hybrid`].
pub fn verify(keys: &[PublicKey], label: Label, digest: &[u8; 32], extra: &str, sig: &str) -> bool {
    verify_ed(keys, &message(label, digest, extra), sig)
}

/// Whether `sig` (`<key id>:<signature>`) is a good Ed25519 signature by one of `keys` over `msg`.
pub fn verify_ed(keys: &[PublicKey], msg: &[u8], sig: &str) -> bool {
    let Some((id, s)) = sig.trim().split_once(':') else { return false };
    let (Some(id), Some(s)) = (unhex(id), unhex(s)) else { return false };
    if s.len() != 64 {
        return false;
    }
    keys.iter().filter(|k| k.id[..] == id[..]).any(|k| k.check(msg, &s))
}

// ---- the post-quantum half

/// Bytes of an ML-DSA-65 public key and signature (FIPS 204, table 2).
pub const ML_DSA_65_PUBLIC: usize = 1952;
pub const ML_DSA_65_SIG: usize = 3309;
/// Bytes of an SLH-DSA-SHA2-128s public key and signature (FIPS 205, table 2).
pub const SLH_DSA_128S_PUBLIC: usize = 32;
pub const SLH_DSA_128S_SIG: usize = 7856;

/// The FIPS 204/205 context string a post-quantum signature for `label` is made with: `lumen-next-update/v1:release`
/// or `lumen-next-update/v1:engine`. The words signed name the label too; the context keeps a signature made for one
/// kind of thing from standing for another even if the words were ever alike.
pub fn context(label: Label) -> Vec<u8> {
    format!("lumen-next-update/v1:{}", label.word()).into_bytes()
}

/// The owner's post-quantum public keys: one ML-DSA-65 key and one SLH-DSA-SHA2-128s key under one id, written
/// `<key id>:<ML-DSA-65 key>:<SLH-DSA-SHA2-128s key>` in hex (`lumen-update.pq.pub`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PqPublicKey {
    pub id: [u8; 8],
    pub ml_dsa: Vec<u8>,
    pub slh_dsa: [u8; 32],
}

impl PqPublicKey {
    pub fn parse(s: &str) -> Result<PqPublicKey, String> {
        let mut parts = s.trim().split(':');
        let (Some(id), Some(ml), Some(slh), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
            return Err("a post-quantum public key is written <key id>:<ML-DSA-65 key>:<SLH-DSA key>, in hex".into());
        };
        let id: [u8; 8] = unhex(id).and_then(|v| v.try_into().ok()).ok_or("a key id is 16 hex digits")?;
        let ml_dsa = unhex(ml).filter(|v| v.len() == ML_DSA_65_PUBLIC).ok_or("an ML-DSA-65 key is 3,904 hex digits")?;
        let slh_dsa: [u8; 32] = unhex(slh).and_then(|v| v.try_into().ok()).ok_or("an SLH-DSA key is 64 hex digits")?;
        // It must decode as a key, not only be the right length.
        ml_dsa_key(&ml_dsa).ok_or("not an ML-DSA-65 key")?;
        slh_dsa::VerifyingKey::<slh_dsa::Sha2_128s>::try_from(&slh_dsa[..]).map_err(|_| "not an SLH-DSA key")?;
        Ok(PqPublicKey { id, ml_dsa, slh_dsa })
    }

    /// One or two keys, separated by commas; any that cannot be read are left out.
    pub fn parse_list(s: &str) -> Vec<PqPublicKey> {
        s.split(',').filter(|p| !p.trim().is_empty()).filter_map(|p| PqPublicKey::parse(p).ok()).collect()
    }

    pub fn id_hex(&self) -> String {
        hex(&self.id)
    }

    pub fn written(&self) -> String {
        format!("{}:{}:{}", hex(&self.id), hex(&self.ml_dsa), hex(&self.slh_dsa))
    }

    /// Both post-quantum signatures over `msg`, each with `ctx`.
    fn check(&self, msg: &[u8], ctx: &[u8], ml_sig: &[u8], slh_sig: &[u8]) -> bool {
        ml_dsa_65_ok(&self.ml_dsa, msg, ctx, ml_sig) && slh_dsa_128s_ok(&self.slh_dsa, msg, ctx, slh_sig)
    }
}

/// ML-DSA-65 (FIPS 204, ML-DSA.Verify with a context string), with the `ml-dsa` crate.
pub fn ml_dsa_65_ok(public: &[u8], msg: &[u8], ctx: &[u8], sig: &[u8]) -> bool {
    let Some(key) = ml_dsa_key(public) else { return false };
    let Ok(sig) = ml_dsa::Signature::<ml_dsa::MlDsa65>::try_from(sig) else { return false };
    key.verify_with_context(msg, ctx, &sig)
}

/// SLH-DSA-SHA2-128s (FIPS 205, slh_verify with a context string, pure), with the `slh-dsa` crate.
pub fn slh_dsa_128s_ok(public: &[u8], msg: &[u8], ctx: &[u8], sig: &[u8]) -> bool {
    let Ok(key) = slh_dsa::VerifyingKey::<slh_dsa::Sha2_128s>::try_from(public) else { return false };
    let Ok(sig) = slh_dsa::Signature::<slh_dsa::Sha2_128s>::try_from(sig) else { return false };
    key.try_verify_with_context(msg, ctx, &sig).is_ok()
}

fn ml_dsa_key(bytes: &[u8]) -> Option<ml_dsa::VerifyingKey<ml_dsa::MlDsa65>> {
    let enc = ml_dsa::EncodedVerifyingKey::<ml_dsa::MlDsa65>::try_from(bytes).ok()?;
    Some(ml_dsa::VerifyingKey::<ml_dsa::MlDsa65>::decode(&enc))
}

/// Every key a build trusts: Ed25519 always, and the post-quantum pair when it was built with one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Keys {
    pub ed: Vec<PublicKey>,
    pub pq: Vec<PqPublicKey>,
}

impl Keys {
    /// Ed25519 alone: a build made before round 20, or one made without post-quantum keys.
    pub fn classic(ed: Vec<PublicKey>) -> Keys {
        Keys { ed, pq: vec![] }
    }
    /// No key at all: updates are off.
    pub fn is_empty(&self) -> bool {
        self.ed.is_empty()
    }
    /// Whether every signature must be all three.
    pub fn hybrid(&self) -> bool {
        !self.pq.is_empty()
    }
}

/// Whether `pq_sig` (`<key id>:<ML-DSA-65 signature>:<SLH-DSA signature>`, in hex) is good over `msg` and `ctx` by one
/// of `keys`.
pub fn verify_pq(keys: &[PqPublicKey], msg: &[u8], ctx: &[u8], pq_sig: &str) -> bool {
    let mut parts = pq_sig.trim().split(':');
    let (Some(id), Some(ml), Some(slh), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let (Some(id), Some(ml), Some(slh)) = (unhex(id), unhex(ml), unhex(slh)) else { return false };
    if ml.len() != ML_DSA_65_SIG || slh.len() != SLH_DSA_128S_SIG {
        return false;
    }
    keys.iter().filter(|k| k.id[..] == id[..]).any(|k| k.check(msg, ctx, &ml, &slh))
}

/// The hybrid check over any words: Ed25519 always; and, when `keys` holds post-quantum keys, `pq_sig` too, which
/// must then be there (a signature stripped off is an attack, not an older list).
pub fn verify_words(keys: &Keys, msg: &[u8], ctx: &[u8], ed_sig: &str, pq_sig: Option<&str>) -> bool {
    if !verify_ed(&keys.ed, msg, ed_sig) {
        return false;
    }
    if !keys.hybrid() {
        return true;
    }
    pq_sig.is_some_and(|s| verify_pq(&keys.pq, msg, ctx, s))
}

/// The hybrid check of a thing Lumen installs or runs: [`verify_words`] over [`message`] and [`context`].
pub fn verify_hybrid(
    keys: &Keys,
    label: Label,
    digest: &[u8; 32],
    extra: &str,
    ed_sig: &str,
    pq_sig: Option<&str>,
) -> bool {
    verify_words(keys, &message(label, digest, extra), &context(label), ed_sig, pq_sig)
}

/// The test's post-quantum key pair. Like [`SecretKey`], never the owner's: her keys are made by
/// `scripts/release.mjs keygen` and sign with Node's own crypto.
pub struct PqSecretKey {
    ml: ml_dsa::SigningKey<ml_dsa::MlDsa65>,
    slh: slh_dsa::SigningKey<slh_dsa::Sha2_128s>,
    pub public: PqPublicKey,
}

impl PqSecretKey {
    pub fn generate() -> PqSecretKey {
        let mut seed = [0u8; 32 + 16 * 3 + 8];
        getrandom::fill(&mut seed).expect("the system's random source");
        let ml = ml_dsa::SigningKey::<ml_dsa::MlDsa65>::from_seed(&ml_dsa::B32::from(
            <[u8; 32]>::try_from(&seed[..32]).expect("32 bytes"),
        ));
        let slh = slh_dsa::SigningKey::<slh_dsa::Sha2_128s>::slh_keygen_internal(
            &seed[32..48],
            &seed[48..64],
            &seed[64..80],
        );
        let id: [u8; 8] = seed[80..88].try_into().expect("8 bytes");
        let ml_pub = ml.expanded_key().verifying_key().encode().to_vec();
        // A secret key is sk_seed, sk_prf, then the public key (pk_seed, pk_root): FIPS 205, 9.1.
        let slh_pub: [u8; 32] = slh.to_bytes()[32..].try_into().expect("32 bytes");
        PqSecretKey { ml, slh, public: PqPublicKey { id, ml_dsa: ml_pub, slh_dsa: slh_pub } }
    }

    /// Both post-quantum signatures over any words, written as `release.json.pq.sig` holds them.
    pub fn sign_words(&self, msg: &[u8], ctx: &[u8]) -> String {
        let ml = self.ml.expanded_key().sign_deterministic(msg, ctx).expect("a short context").encode().to_vec();
        let slh = self.slh.try_sign_with_context(msg, ctx, None).expect("a short context").to_bytes();
        format!("{}:{}:{}", hex(&self.public.id), hex(&ml), hex(&slh))
    }

    pub fn sign(&self, label: Label, digest: &[u8; 32], extra: &str) -> String {
        self.sign_words(&message(label, digest, extra), &context(label))
    }
}

/// The Ed25519 key and the post-quantum pair, as the owner's tool holds them: what tests sign a site with.
pub struct HybridSecretKey {
    pub ed: SecretKey,
    pub pq: PqSecretKey,
}

impl HybridSecretKey {
    pub fn generate() -> HybridSecretKey {
        HybridSecretKey { ed: SecretKey::generate(), pq: PqSecretKey::generate() }
    }
    pub fn keys(&self) -> Keys {
        Keys { ed: vec![self.ed.public.clone()], pq: vec![self.pq.public.clone()] }
    }
    /// `(Ed25519 signature, post-quantum signatures)`.
    pub fn sign(&self, label: Label, digest: &[u8; 32], extra: &str) -> (String, String) {
        (self.ed.sign(label, digest, extra), self.pq.sign(label, digest, extra))
    }
}

/// A key pair held in memory. Lumen itself never signs anything: this is for tests, which make a throwaway key
/// when they run. The owner's tool is `scripts/release.mjs`.
pub struct SecretKey {
    pair: ring::signature::Ed25519KeyPair,
    pub public: PublicKey,
}

impl SecretKey {
    pub fn generate() -> SecretKey {
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).expect("a key");
        let pair = ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("the key reads");
        let mut id = [0u8; 8];
        getrandom::fill(&mut id).expect("the system's random source");
        let key: [u8; 32] = ring::signature::KeyPair::public_key(&pair).as_ref().try_into().expect("32 bytes");
        SecretKey { pair, public: PublicKey { id, key } }
    }

    pub fn sign(&self, label: Label, digest: &[u8; 32], extra: &str) -> String {
        self.sign_words(&message(label, digest, extra))
    }

    /// Ed25519 over any words, `<key id>:<signature>`.
    pub fn sign_words(&self, msg: &[u8]) -> String {
        format!("{}:{}", hex(&self.public.id), hex(self.pair.sign(msg).as_ref()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sha256;

    #[test]
    fn a_signature_stands_only_for_what_it_names() {
        let k = SecretKey::generate();
        let other = SecretKey::generate();
        let d = sha256(b"the program");
        let sig = k.sign(Label::Engine, &d, &engine_extra("linux-x86_64", 5));
        let keys = [k.public.clone()];
        assert!(verify(&keys, Label::Engine, &d, &engine_extra("linux-x86_64", 5), &sig));
        // Another build, another platform, another label, other bytes, another key: no.
        assert!(!verify(&keys, Label::Engine, &d, &engine_extra("linux-x86_64", 6), &sig));
        assert!(!verify(&keys, Label::Engine, &d, &engine_extra("darwin-aarch64", 5), &sig));
        assert!(!verify(&keys, Label::Release, &d, &engine_extra("linux-x86_64", 5), &sig));
        assert!(!verify(&keys, Label::Engine, &sha256(b"other"), &engine_extra("linux-x86_64", 5), &sig));
        assert!(!verify(
            std::slice::from_ref(&other.public),
            Label::Engine,
            &d,
            &engine_extra("linux-x86_64", 5),
            &sig
        ));
        // The right key named by another's id is still checked against the id's key only.
        let forged = format!("{}:{}", other.public.id_hex(), sig.split_once(':').unwrap().1);
        assert!(!verify(
            &[k.public.clone(), other.public.clone()],
            Label::Engine,
            &d,
            &engine_extra("linux-x86_64", 5),
            &forged
        ));
        assert!(!verify(&keys, Label::Engine, &d, "", "nonsense"));
    }

    /// NIST's ACVP vectors (tests/acvp, copied from usnistgov/ACVP-Server): what the two crates say of each matches.
    #[test]
    fn nist_vectors() {
        for (file, ok) in [
            ("ml-dsa-65.json", ml_dsa_65_ok as fn(&[u8], &[u8], &[u8], &[u8]) -> bool),
            ("slh-dsa-sha2-128s.json", slh_dsa_128s_ok),
        ] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/acvp").join(file);
            let doc: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            let tests = doc["tests"].as_array().unwrap();
            let (mut good, mut bad) = (0, 0);
            for t in tests {
                let h = |k: &str| unhex(t[k].as_str().unwrap()).unwrap();
                let got = ok(&h("pk"), &h("message"), &h("context"), &h("signature"));
                assert_eq!(got, t["testPassed"].as_bool().unwrap(), "{file} case {}: {}", t["tcId"], t["reason"]);
                if got { good += 1 } else { bad += 1 }
            }
            assert!(good >= 2 && bad >= 4, "{file}: {good} good and {bad} bad cases");
        }
    }

    #[test]
    fn a_post_quantum_signature_stands_only_for_what_it_names() {
        let k = PqSecretKey::generate();
        assert_eq!(k.public.ml_dsa.len(), ML_DSA_65_PUBLIC);
        let d = sha256(b"the program");
        let extra = engine_extra("linux-x86_64", 5);
        let sig = k.sign(Label::Engine, &d, &extra);
        let parts: Vec<&str> = sig.split(':').collect();
        assert_eq!((parts[1].len(), parts[2].len()), (ML_DSA_65_SIG * 2, SLH_DSA_128S_SIG * 2));
        let keys = [k.public.clone()];
        let msg = message(Label::Engine, &d, &extra);
        assert!(verify_pq(&keys, &msg, &context(Label::Engine), &sig));
        assert!(!verify_pq(&keys, &msg, &context(Label::Release), &sig));
        assert!(!verify_pq(&keys, &message(Label::Engine, &d, &engine_extra("linux-x86_64", 6)), &context(Label::Engine), &sig));
        assert!(!verify_pq(&[PqSecretKey::generate().public], &msg, &context(Label::Engine), &sig));
        // Each half on its own is not enough: the ML-DSA signature with another's SLH-DSA one, and the other way.
        let other = k.sign(Label::Release, &d, "");
        let o: Vec<&str> = other.split(':').collect();
        assert!(!verify_pq(&keys, &msg, &context(Label::Engine), &format!("{}:{}:{}", parts[0], parts[1], o[2])));
        assert!(!verify_pq(&keys, &msg, &context(Label::Engine), &format!("{}:{}:{}", parts[0], o[1], parts[2])));
        assert!(!verify_pq(&keys, &msg, &context(Label::Engine), &format!("{}:{}", parts[0], parts[1])));
        assert!(!verify_pq(&keys, &msg, &context(Label::Engine), "nonsense"));
    }

    #[test]
    fn post_quantum_keys_read_back() {
        let k = PqSecretKey::generate();
        let w = k.public.written();
        assert_eq!(PqPublicKey::parse(&w).unwrap(), k.public);
        assert_eq!(PqPublicKey::parse_list(&format!("{w},{w}")).len(), 2);
        assert!(PqPublicKey::parse(&format!("{}:00:{}", k.public.id_hex(), hex(&k.public.slh_dsa))).is_err());
        // An Ed25519 key is not a post-quantum one.
        assert!(PqPublicKey::parse(&SecretKey::generate().public.written()).is_err());
        let h = HybridSecretKey::generate();
        assert!(h.keys().hybrid() && !Keys::classic(h.keys().ed).hybrid() && Keys::default().is_empty());
    }

    #[test]
    fn keys_read_back() {
        let k = SecretKey::generate();
        let w = k.public.written();
        assert_eq!(PublicKey::parse(&w).unwrap(), k.public);
        let two = PublicKey::parse_list(&format!("{w}, {w}"));
        assert_eq!(two.len(), 2);
        assert!(PublicKey::parse("00:11").is_err());
        // Tauri's form decodes to minisign's two lines.
        assert!(!k.public.minisign().is_empty());
    }
}
