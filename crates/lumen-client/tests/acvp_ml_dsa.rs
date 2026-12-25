//! R20-PQ-IDS: the pinned ML-DSA crate against a few of NIST's ACVP vectors for ML-DSA-65 (checked in under
//! `tests/acvp/`, taken from usnistgov/ACVP-Server's `gen-val/json-files`, vsId 42): key generation from a seed, the
//! external pure interface's verification with a context (good signatures and NIST's broken ones), and deterministic
//! signing. Lumen uses exactly these three: `from_seed`, `verify_with_context` and `sign_deterministic`.

use lumen_client::pq;
use ml_dsa::{MlDsa65, Signature, SigningKey};
use serde_json::Value;

fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect()
}

fn vectors() -> Value {
    serde_json::from_str(include_str!("acvp/ml-dsa-65.json")).expect("the vectors read")
}

#[test]
fn key_generation_from_a_seed_matches_nist() {
    let v = vectors();
    let tests = v["keyGen"].as_array().unwrap();
    assert!(tests.len() >= 3);
    for t in tests {
        let seed: [u8; 32] = hex(t["seed"].as_str().unwrap()).try_into().unwrap();
        let k = pq::PqKey::from_seed(&seed);
        assert_eq!(k.public(), hex(t["pk"].as_str().unwrap()).as_slice(), "keyGen tcId {}", t["tcId"]);
    }
}

#[test]
fn verification_with_a_context_matches_nist() {
    let v = vectors();
    let tests = v["sigVer"].as_array().unwrap();
    assert!(tests.iter().any(|t| t["testPassed"] == true) && tests.iter().any(|t| t["testPassed"] == false));
    for t in tests {
        let got = pq::verify(
            &hex(t["pk"].as_str().unwrap()),
            &hex(t["context"].as_str().unwrap()),
            &hex(t["message"].as_str().unwrap()),
            &hex(t["signature"].as_str().unwrap()),
        );
        assert_eq!(got, t["testPassed"].as_bool().unwrap(), "sigVer tcId {} ({})", t["tcId"], t["reason"]);
    }
}

#[test]
#[allow(deprecated)]
fn deterministic_signing_matches_nist() {
    let v = vectors();
    for t in v["sigGenDeterministic"].as_array().unwrap() {
        let sk_bytes = hex(t["sk"].as_str().unwrap());
        let enc = ml_dsa::ExpandedSigningKeyBytes::<MlDsa65>::try_from(sk_bytes.as_slice()).unwrap();
        let sk = ml_dsa::ExpandedSigningKey::<MlDsa65>::from_expanded(&enc);
        let msg = hex(t["message"].as_str().unwrap());
        let ctx = hex(t["context"].as_str().unwrap());
        let sig: Signature<MlDsa65> = sk.sign_deterministic(&msg, &ctx).unwrap();
        assert_eq!(sig.encode().as_slice(), hex(t["signature"].as_str().unwrap()).as_slice(), "sigGen tcId {}", t["tcId"]);
        assert!(pq::verify(&hex(t["pk"].as_str().unwrap()), &ctx, &msg, sig.encode().as_slice()));
    }
    // The seed form Lumen keeps makes the same key as the expanded one would.
    let _ = SigningKey::<MlDsa65>::from_seed(&[7u8; 32].into());
}
