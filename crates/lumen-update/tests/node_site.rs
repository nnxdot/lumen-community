//! The owner's tools (Node) and Lumen's checks (Rust) against each other, both ways (docs/CRYPTO.md, "Releases").
//! Run by `node scripts/release.test.mjs`, which sets the folders; on its own (`cargo test`) it does nothing and says
//! so.
//!
//! - `LUMEN_TEST_NODE_SITE` (with `LUMEN_TEST_NODE_PUB` and `LUMEN_TEST_NODE_PQ_PUB`): a site `release.mjs` signed.
//!   Read here as a build with those keys built in reads it: the list with all three signatures, and each program.
//! - `LUMEN_TEST_RUST_SITE`: a folder to write a site signed here, with keys made here, for `release.mjs check`.

use lumen_update::{
    Keys, PqPublicKey, PublicKey,
    key::{HybridSecretKey, Label, engine_extra},
    release::{Artifact, KIND, Manifest, Release},
};

fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn a_site_the_owner_s_tool_signed_reads_here() {
    let Ok(site) = std::env::var("LUMEN_TEST_NODE_SITE") else {
        eprintln!("skipped: run by node scripts/release.test.mjs");
        return;
    };
    let site = std::path::PathBuf::from(site);
    let read = |p: &str| std::fs::read(site.join(p)).unwrap();
    let text = |p: String| std::fs::read_to_string(p).unwrap();
    let keys = Keys {
        ed: vec![PublicKey::parse(&text(std::env::var("LUMEN_TEST_NODE_PUB").unwrap())).unwrap()],
        pq: vec![PqPublicKey::parse(&text(std::env::var("LUMEN_TEST_NODE_PQ_PUB").unwrap())).unwrap()],
    };
    let list = read("release.json");
    let sig = String::from_utf8(read("release.json.sig")).unwrap();
    let pq = String::from_utf8(read("release.json.pq.sig")).unwrap();
    let m = Manifest::open(&list, &sig, Some(&pq), &keys).expect("the list Node signed checks out with all three");
    // Without its post-quantum signatures it does not; an old build's keys still read it.
    assert!(Manifest::open(&list, &sig, None, &keys).is_err());
    assert!(Manifest::open(&list, &sig, None, &Keys::classic(keys.ed.clone())).is_ok());
    let r = m.stable.expect("a release for everyone");
    assert!(!r.engine.is_empty());
    for (platform, a) in &r.engine {
        let bytes = read(&a.url);
        let d = lumen_update::sha256(&bytes);
        assert_eq!(hex(&d), a.sha256);
        let epq = String::from_utf8(read(&format!("{}.pq.sig", a.url))).unwrap();
        assert!(a.signed(&keys, &d, platform, r.build, Some(&epq)), "{platform}: Node's program signatures");
        assert!(!a.signed(&keys, &d, platform, r.build + 1, Some(&epq)));
    }
    println!("read here: build {} with {} program(s), all three signatures each", r.build, r.engine.len());
}

#[test]
fn a_site_signed_here_for_the_owner_s_tool_to_check() {
    let Ok(out) = std::env::var("LUMEN_TEST_RUST_SITE") else {
        eprintln!("skipped: run by node scripts/release.test.mjs");
        return;
    };
    let out = std::path::PathBuf::from(out);
    let k = HybridSecretKey::generate();
    let prog = b"a program signed by Lumen's Rust".to_vec();
    let d = lumen_update::sha256(&prog);
    let p = "linux-x86_64";
    let url = format!("engine/4/lumen-engine-{p}");
    let (esig, epq) = k.sign(Label::Engine, &d, &engine_extra(p, 4));
    let release = Release {
        version: "0.1.0".into(),
        build: 4,
        date: 1,
        notes: String::new(),
        engine: [(p.to_string(), Artifact { url: url.clone(), sha256: hex(&d), size: prog.len() as u64, sig: esig })]
            .into(),
        app: Default::default(),
    };
    let m = Manifest { kind: KIND.into(), v: 1, issued: 1, stable: Some(release), staged: None, pulled: vec![] };
    let list = serde_json::to_vec_pretty(&m).unwrap();
    let (sig, pq) = k.sign(Label::Release, &lumen_update::sha256(&list), "");
    std::fs::create_dir_all(out.join("site/engine/4")).unwrap();
    std::fs::write(out.join("site/release.json"), &list).unwrap();
    std::fs::write(out.join("site/release.json.sig"), format!("{sig}\n")).unwrap();
    std::fs::write(out.join("site/release.json.pq.sig"), format!("{pq}\n")).unwrap();
    std::fs::write(out.join("site").join(&url), &prog).unwrap();
    std::fs::write(out.join("site").join(format!("{url}.pq.sig")), format!("{epq}\n")).unwrap();
    std::fs::write(out.join("lumen-update.pub"), format!("{}\n", k.ed.public.written())).unwrap();
    std::fs::write(out.join("lumen-update.pq.pub"), format!("{}\n", k.pq.public.written())).unwrap();
    // As Rust reads it, before Node does.
    assert!(Manifest::open(&list, &sig, Some(&pq), &k.keys()).is_ok());
    println!("signed here: {}", out.join("site").display());
}
