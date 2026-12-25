//! The app's download (docs/UPDATES.md, "The app"; docs/CRYPTO.md, "Releases"): Tauri's updater checks its minisign
//! signature, which is Ed25519 alone and cannot change. The shell then checks the file's size and SHA-256 against the
//! release list, which a build with post-quantum keys took only with all three signatures
//! (`release::download_matches`, called by `app/src-tauri/src/updater.rs` after the download and before installing).
//! Here a file whose minisign signature Tauri's own checker takes, but which is not the file the list names, is
//! refused.

use lumen_update::{
    key::{HybridSecretKey, Label},
    release::{AppArtifact, KIND, Manifest, Release, download_matches},
};
use ring::signature::{Ed25519KeyPair, KeyPair};

/// A minisign key and a signature over `bytes` in minisign's own form, as Tauri's updater takes them (the legacy
/// Ed25519-over-the-file form, which the plugin accepts: it calls minisign-verify with legacy allowed).
fn minisign(pair: &Ed25519KeyPair, id: [u8; 8], bytes: &[u8]) -> (String, String) {
    use base64_like::b64;
    let mut pk = b"Ed".to_vec();
    pk.extend_from_slice(&id);
    pk.extend_from_slice(pair.public_key().as_ref());
    let sig = pair.sign(bytes);
    let mut raw = b"Ed".to_vec();
    raw.extend_from_slice(&id);
    raw.extend_from_slice(sig.as_ref());
    let trusted = "timestamp:1\tfile:Lumen.AppImage\tversion:0.1.0+11";
    let global = pair.sign(&[sig.as_ref(), trusted.as_bytes()].concat());
    let text = format!(
        "untrusted comment: test\n{}\ntrusted comment: {trusted}\n{}\n",
        b64(&raw),
        b64(global.as_ref())
    );
    (b64(&pk), text)
}

mod base64_like {
    pub fn b64(bytes: &[u8]) -> String {
        const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in bytes.chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            s.push(A[(n >> 18) as usize & 63] as char);
            s.push(A[(n >> 12) as usize & 63] as char);
            s.push(if c.len() > 1 { A[(n >> 6) as usize & 63] as char } else { '=' });
            s.push(if c.len() > 2 { A[n as usize & 63] as char } else { '=' });
        }
        s
    }
}

fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn a_download_minisign_takes_but_the_list_does_not_name_is_refused() {
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new()).unwrap();
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
    let id = [9, 8, 7, 6, 5, 4, 3, 2];

    // The file the owner signed and listed, and another file signed with the same minisign key (what someone holding,
    // or able to forge, the Ed25519 key alone could serve).
    let listed = b"build 11 of the app".to_vec();
    let other = b"something else, also signed".to_vec();

    // The hybrid-signed list names the listed file.
    let k = HybridSecretKey::generate();
    let p = lumen_update::platform();
    let release = Release {
        version: "0.1.0".into(),
        build: 11,
        date: 1,
        notes: String::new(),
        engine: Default::default(),
        app: [(
            format!("{p}-appimage"),
            AppArtifact {
                url: "app/11/Lumen.AppImage".into(),
                sha256: hex(&lumen_update::sha256(&listed)),
                size: listed.len() as u64,
                signature: String::new(),
                format: "appimage".into(),
            },
        )]
        .into(),
    };
    let m = Manifest { kind: KIND.into(), v: 1, issued: 1, stable: Some(release), staged: None, pulled: vec![] };
    let bytes = serde_json::to_vec(&m).unwrap();
    let (ed, pq) = k.sign(Label::Release, &lumen_update::sha256(&bytes), "");
    let m = Manifest::open(&bytes, &ed, Some(&pq), &k.keys()).unwrap();
    let a = &m.stable.as_ref().unwrap().app[&format!("{p}-appimage")];

    for (file, named) in [(&listed, true), (&other, false)] {
        // Tauri's own check of the minisign signature takes both files.
        let (pk, sig) = minisign(&pair, id, file);
        let pk = minisign_verify::PublicKey::from_base64(&pk).unwrap();
        let sig = minisign_verify::Signature::decode(&sig).unwrap();
        assert!(pk.verify(file, &sig, true).is_ok(), "minisign takes it");
        // The shell's check against the hybrid-signed list takes only the one the list names.
        assert_eq!(download_matches(file, a.size, &a.sha256), named);
    }
    // The right bytes with a size or SHA-256 that is not the list's: refused.
    assert!(!download_matches(&listed, a.size + 1, &a.sha256));
    assert!(!download_matches(&listed, a.size, &"0".repeat(64)));
}
