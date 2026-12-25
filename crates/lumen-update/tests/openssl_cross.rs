//! The post-quantum signatures against OpenSSL 3.5 (docs/CRYPTO.md, "Releases"), both ways: OpenSSL signs and
//! Lumen's Rust checks, and the other way round. The owner's tool signs with Node's crypto, which is OpenSSL 3.5
//! underneath, so this also checks what `scripts/pq-sign.mjs` relies on: the SubjectPublicKeyInfo prefixes it turns a
//! raw public key into, and that the FIPS 204/205 context string means the same on both sides.
//!
//! Needs an `openssl` that knows ML-DSA-65 and SLH-DSA-SHA2-128s (3.5 or newer): `LUMEN_TEST_OPENSSL`, else `openssl`
//! on PATH. Skipped, and said, without one. Everything happens in a folder of the test's, given to OpenSSL by
//! relative names, so a wrapper that runs another system's OpenSSL in the same folder works too (on workpc:
//! `wsl -d Ubuntu -- openssl %*` in a .cmd file).

use std::{path::Path, process::Command};

use lumen_update::key::{Label, PqPublicKey, PqSecretKey, context, message, verify_pq};

/// As `scripts/pq-sign.mjs` writes them.
const ML_SPKI: &str = "308207b2300b0609608648016503040312038207a100";
const SLH_SPKI: &str = "3030300b0609608648016503040314032100";

fn openssl() -> String {
    std::env::var("LUMEN_TEST_OPENSSL").unwrap_or_else(|_| "openssl".into())
}

fn run(dir: &Path, args: &[&str]) -> bool {
    Command::new(openssl()).args(args).current_dir(dir).output().is_ok_and(|o| o.status.success())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn ready() -> bool {
    let o = Command::new(openssl()).args(["list", "-signature-algorithms"]).output();
    let text = o.map(|o| String::from_utf8_lossy(&o.stdout).to_uppercase()).unwrap_or_default();
    let ok = text.contains("ML-DSA-65") && text.contains("SLH-DSA-SHA2-128S");
    if !ok {
        eprintln!("skipped: no OpenSSL 3.5 with ML-DSA-65 and SLH-DSA-SHA2-128s (set LUMEN_TEST_OPENSSL)");
    }
    ok
}

#[test]
fn openssl_and_lumen_read_each_other_s_post_quantum_signatures() {
    if !ready() {
        return;
    }
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pq-openssl-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let digest = lumen_update::sha256(b"a release list");
    let msg = message(Label::Release, &digest, "");
    let ctx = String::from_utf8(context(Label::Release)).unwrap();
    std::fs::write(dir.join("m"), &msg).unwrap();

    // OpenSSL signs; Lumen checks.
    let mut parts = vec![];
    let mut pubs = vec![];
    for (alg, prefix) in [("ML-DSA-65", ML_SPKI), ("SLH-DSA-SHA2-128s", SLH_SPKI)] {
        assert!(run(&dir, &["genpkey", "-algorithm", alg, "-out", &format!("{alg}.pem")]), "{alg} key");
        assert!(run(&dir, &["pkey", "-in", &format!("{alg}.pem"), "-pubout", "-outform", "DER", "-out", &format!("{alg}.der")]));
        let der = std::fs::read(dir.join(format!("{alg}.der"))).unwrap();
        assert_eq!(hex(&der[..prefix.len() / 2]), prefix, "{alg}: the SubjectPublicKeyInfo prefix pq-sign.mjs uses");
        pubs.push(hex(&der[prefix.len() / 2..]));
        let opt = format!("context-string:{ctx}");
        assert!(run(
            &dir,
            &["pkeyutl", "-sign", "-rawin", "-in", "m", "-inkey", &format!("{alg}.pem"), "-pkeyopt", &opt, "-out", &format!("{alg}.sig")]
        ));
        parts.push(hex(&std::fs::read(dir.join(format!("{alg}.sig"))).unwrap()));
    }
    let key = PqPublicKey::parse(&format!("0102030405060708:{}:{}", pubs[0], pubs[1])).expect("OpenSSL's keys read");
    let sig = format!("0102030405060708:{}:{}", parts[0], parts[1]);
    assert!(verify_pq(std::slice::from_ref(&key), &msg, &context(Label::Release), &sig));
    assert!(!verify_pq(std::slice::from_ref(&key), &msg, &context(Label::Engine), &sig), "another context");

    // Lumen signs; OpenSSL checks, with the right context and not with another.
    let k = PqSecretKey::generate();
    let s = k.sign(Label::Release, &digest, "");
    let s: Vec<&str> = s.split(':').collect();
    for (alg, prefix, public, sig) in [
        ("ML-DSA-65", ML_SPKI, k.public.ml_dsa.clone(), s[1]),
        ("SLH-DSA-SHA2-128s", SLH_SPKI, k.public.slh_dsa.to_vec(), s[2]),
    ] {
        std::fs::write(dir.join(format!("lumen-{alg}.der")), [unhex(prefix), public].concat()).unwrap();
        std::fs::write(dir.join(format!("lumen-{alg}.sig")), unhex(sig)).unwrap();
        let verify = |ctx: &str| {
            run(
                &dir,
                &[
                    "pkeyutl", "-verify", "-rawin", "-in", "m", "-pubin", "-keyform", "DER", "-inkey",
                    &format!("lumen-{alg}.der"), "-pkeyopt", &format!("context-string:{ctx}"), "-sigfile",
                    &format!("lumen-{alg}.sig"),
                ],
            )
        };
        assert!(verify(&ctx), "OpenSSL takes Lumen's {alg} signature");
        assert!(!verify("lumen-next-update/v1:engine"), "OpenSSL refuses it under another context");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
