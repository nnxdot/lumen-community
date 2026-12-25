//! The release list: `release.json` at the base address, with its Ed25519 signature in `release.json.sig` and, from
//! round 20, its post-quantum signatures in `release.json.pq.sig` (docs/CRYPTO.md, "Releases")
//! (docs/UPDATES.md, "The release list"). It names the release for everyone (`stable`), maybe a release staged to a
//! share of computers (`staged`), and the builds pulled back (`pulled`), which no computer takes again.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::key::{Keys, Label, verify_hybrid};

pub const KIND: &str = "lumen-next-release";
/// The most bytes a release list may be.
pub const LIST_MOST: u64 = 256 * 1024;
/// The most characters of notes a release carries.
pub const NOTES_MOST: usize = 4000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub kind: String,
    pub v: u32,
    /// When it was signed (Unix ms). A computer never acts on a list older than the newest it has seen.
    pub issued: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stable: Option<Release>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub staged: Option<Staged>,
    /// Builds pulled back. Never taken again by any computer, whatever a later list says of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pulled: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Staged {
    #[serde(flatten)]
    pub release: Release,
    /// 0 to 100: the share of computers that take it. 0 is a release pulled back.
    pub share: u8,
    /// After this (Unix ms) the stage moves nobody: a stage left alone does not go on for ever.
    pub valid_until: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    /// What people read: `0.1.0`.
    pub version: String,
    /// What decides newer: every release has a larger build than the one before.
    pub build: u64,
    /// When it was made (Unix ms).
    pub date: i64,
    /// What changed, in words, shown once after the update.
    #[serde(default)]
    pub notes: String,
    /// A lone engine's program for each platform.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub engine: BTreeMap<String, Artifact>,
    /// The app (with its engine inside) for each platform.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub app: BTreeMap<String, AppArtifact>,
}

/// A lone engine's program.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Artifact {
    /// Relative to the base address, or a whole https address.
    pub url: String,
    pub sha256: String,
    pub size: u64,
    /// The owner's Ed25519 signature over [`Label::Engine`], the digest, the platform and the build. Its
    /// post-quantum signatures are in a file beside the program, `<url>.pq.sig` ([`crate::pq_sig_url`]), not here: a
    /// list stays well under the 256 KB a build made before round 20 reads.
    pub sig: String,
}

impl Artifact {
    /// Whether a downloaded program with this digest is the one signed for `platform` and `build`: Ed25519 always,
    /// and its post-quantum signatures (`pq_sig`, the `.pq.sig` file) when `keys` holds post-quantum keys.
    pub fn signed(&self, keys: &Keys, digest: &[u8; 32], platform: &str, build: u64, pq_sig: Option<&str>) -> bool {
        verify_hybrid(keys, Label::Engine, digest, &crate::key::engine_extra(platform, build), &self.sig, pq_sig)
    }
}

/// The app's download, as Tauri's updater takes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppArtifact {
    pub url: String,
    pub sha256: String,
    pub size: u64,
    /// The minisign signature, in base64, that Tauri's updater checks.
    pub signature: String,
    /// `appimage`, `deb`, `app.tar.gz` (a Mac) or `nsis` (Windows).
    pub format: String,
}

/// Why a list was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// No signature, or not one by a key this build trusts; or, in a build with post-quantum keys, any one of the
    /// three missing or wrong.
    Signature,
    /// It is not a release list this version can read.
    Unreadable(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Signature => write!(f, "the release list is not signed by Lumen's key, so it was not used"),
            Refused::Unreadable(e) => write!(f, "the release list could not be read ({e}), so it was not used"),
        }
    }
}

impl Manifest {
    /// Reads a list after checking its signatures over its exact bytes: `sig` (`release.json.sig`, Ed25519) and, when
    /// `keys` holds post-quantum keys, `pq_sig` (`release.json.pq.sig`), which must then be there. Nothing in it is
    /// looked at before that.
    pub fn open(bytes: &[u8], sig: &str, pq_sig: Option<&str>, keys: &Keys) -> Result<Manifest, Refused> {
        Self::open_for(bytes, sig, pq_sig, keys, false)
    }

    /// The same signed envelope carries a second lane old clients ignore. Stable
    /// remains the floor even when a Beta build is pulled or overtaken.
    pub fn open_for(bytes: &[u8], sig: &str, pq_sig: Option<&str>, keys: &Keys, beta: bool) -> Result<Self, Refused> {
        if !verify_hybrid(keys, Label::Release, &crate::sha256(bytes), "", sig, pq_sig) {
            return Err(Refused::Signature);
        }
        let mut m: Manifest = serde_json::from_slice(bytes).map_err(|e| Refused::Unreadable(e.to_string()))?;
        if m.kind != KIND || m.v != 1 {
            return Err(Refused::Unreadable(format!("{} version {}", m.kind, m.v)));
        }
        if beta {
            #[derive(Deserialize)]
            struct Preview {
                beta: Option<Release>,
                #[serde(rename = "betaStaged")]
                staged: Option<Staged>,
            }
            let preview: Preview = serde_json::from_slice(bytes).map_err(|e| Refused::Unreadable(e.to_string()))?;
            if let Some(r) = preview.beta
                && m.stable.as_ref().is_none_or(|old| r.build > old.build)
            {
                m.stable = Some(r);
            }
            if let Some(s) = preview.staged
                && m.staged.as_ref().is_none_or(|old| s.release.build > old.release.build)
            {
                m.staged = Some(s);
            }
        }
        for r in m.stable.iter().chain(m.staged.as_ref().map(|s| &s.release)) {
            if r.notes.chars().count() > NOTES_MOST {
                return Err(Refused::Unreadable("notes too long".into()));
            }
        }
        if m.staged.as_ref().is_some_and(|s| s.share > 100) {
            return Err(Refused::Unreadable("a share over 100".into()));
        }
        Ok(m)
    }
}

/// Whether the app's download is the file the signed list names: its size and SHA-256. Tauri's updater checks the
/// download's minisign signature, which is Ed25519 alone and cannot change; this ties the file to the list, which a
/// build with post-quantum keys has checked with all three signatures. The shell (`app/src-tauri/src/updater.rs`)
/// checks it after the download and again before it installs, and refuses a file that minisign took but this does not.
pub fn download_matches(bytes: &[u8], size: u64, sha256_hex: &str) -> bool {
    bytes.len() as u64 == size && crate::hex(&crate::sha256(bytes)) == sha256_hex.to_ascii_lowercase()
}

/// A file named by a release: a whole https address, or a path under the base address (no `..`, no `//`).
pub fn resolve(base: &str, url: &str) -> Option<String> {
    if url.starts_with("https://") {
        return Some(url.to_string());
    }
    if url.contains("://") || url.starts_with('/') || url.split('/').any(|p| p.is_empty() || p == "." || p == "..") {
        return None;
    }
    if url.contains(['\\', '?', '#']) {
        return None;
    }
    Some(format!("{}/{url}", base.trim_end_matches('/')))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::key::{HybridSecretKey, PqSecretKey, SecretKey, context};

    pub(crate) fn sample(build: u64) -> Release {
        Release {
            version: "0.1.0".into(),
            build,
            date: 1,
            notes: format!("build {build}"),
            engine: BTreeMap::new(),
            app: BTreeMap::new(),
        }
    }

    fn list_bytes() -> (Manifest, Vec<u8>) {
        let m = Manifest { kind: KIND.into(), v: 1, issued: 5, stable: Some(sample(3)), staged: None, pulled: vec![] };
        let bytes = serde_json::to_vec(&m).unwrap();
        (m, bytes)
    }

    #[test]
    fn a_list_is_read_only_with_a_good_signature() {
        let k = SecretKey::generate();
        let keys = Keys::classic(vec![k.public.clone()]);
        let (m, bytes) = list_bytes();
        let sig = k.sign(Label::Release, &crate::sha256(&bytes), "");
        assert_eq!(Manifest::open(&bytes, &sig, None, &keys).unwrap(), m);
        // Signed by another key.
        let other = SecretKey::generate();
        assert_eq!(Manifest::open(&bytes, &sig, None, &Keys::classic(vec![other.public])), Err(Refused::Signature));
        // One byte changed.
        let mut b2 = bytes.clone();
        b2[10] ^= 1;
        assert_eq!(Manifest::open(&b2, &sig, None, &keys), Err(Refused::Signature));
        // An engine's signature does not stand for a list.
        let esig = k.sign(Label::Engine, &crate::sha256(&bytes), "");
        assert_eq!(Manifest::open(&bytes, &esig, None, &keys), Err(Refused::Signature));
    }

    /// Flips one hex digit in the middle of a `:`-separated part of a signature.
    fn flip(sig: &str, part: usize) -> String {
        let mut parts: Vec<String> = sig.trim().split(':').map(str::to_string).collect();
        let p = &mut parts[part];
        let i = p.len() / 2;
        let c = if &p[i..i + 1] == "0" { "1" } else { "0" };
        p.replace_range(i..i + 1, c);
        parts.join(":")
    }

    #[test]
    fn a_hybrid_build_takes_a_list_only_with_all_three_signatures() {
        let k = HybridSecretKey::generate();
        let keys = k.keys();
        assert!(keys.hybrid());
        let (m, bytes) = list_bytes();
        let (ed, pq) = k.sign(Label::Release, &crate::sha256(&bytes), "");
        assert_eq!(Manifest::open(&bytes, &ed, Some(&pq), &keys).unwrap(), m);

        // A list signed the old way only (Ed25519, no release.json.pq.sig): refused. A stripped signature is an attack.
        assert_eq!(Manifest::open(&bytes, &ed, None, &keys), Err(Refused::Signature));
        assert_eq!(Manifest::open(&bytes, &ed, Some(""), &keys), Err(Refused::Signature));
        // Each signature tampered with alone: Ed25519, ML-DSA-65, SLH-DSA-SHA2-128s.
        assert_eq!(Manifest::open(&bytes, &flip(&ed, 1), Some(&pq), &keys), Err(Refused::Signature));
        assert_eq!(Manifest::open(&bytes, &ed, Some(&flip(&pq, 1)), &keys), Err(Refused::Signature));
        assert_eq!(Manifest::open(&bytes, &ed, Some(&flip(&pq, 2)), &keys), Err(Refused::Signature));
        // The post-quantum signatures without the Ed25519 one: refused (never post-quantum alone).
        assert_eq!(Manifest::open(&bytes, "", Some(&pq), &keys), Err(Refused::Signature));
        // Post-quantum signatures by another post-quantum key, or under another key id: refused.
        let other = PqSecretKey::generate();
        let opq = other.sign(Label::Release, &crate::sha256(&bytes), "");
        assert_eq!(Manifest::open(&bytes, &ed, Some(&opq), &keys), Err(Refused::Signature));
        let renamed = format!("{}:{}", k.pq.public.id_hex(), opq.split_once(':').unwrap().1);
        assert_eq!(Manifest::open(&bytes, &ed, Some(&renamed), &keys), Err(Refused::Signature));
        // The same words under the engine's context: refused (each kind has its own context).
        let wrong_ctx =
            k.pq.sign_words(&crate::key::message(Label::Release, &crate::sha256(&bytes), ""), &context(Label::Engine));
        assert_eq!(Manifest::open(&bytes, &ed, Some(&wrong_ctx), &keys), Err(Refused::Signature));
        // One byte of the list changed: refused even with every signature there.
        let mut b2 = bytes.clone();
        b2[10] ^= 1;
        assert_eq!(Manifest::open(&b2, &ed, Some(&pq), &keys), Err(Refused::Signature));
    }

    #[test]
    fn a_build_made_before_round_20_reads_a_hybrid_signed_list() {
        // Build 10 and older know the Ed25519 key only and never fetch release.json.pq.sig: release.json and
        // release.json.sig are what they always were, so they read it as before.
        let k = HybridSecretKey::generate();
        let (m, bytes) = list_bytes();
        let (ed, _pq) = k.sign(Label::Release, &crate::sha256(&bytes), "");
        let old = Keys::classic(vec![k.ed.public.clone()]);
        assert_eq!(Manifest::open(&bytes, &ed, None, &old).unwrap(), m);
        // And with the old function itself (the Ed25519 check, unchanged since build 1).
        assert!(crate::key::verify(&old.ed, Label::Release, &crate::sha256(&bytes), "", &ed));
    }

    #[test]
    fn an_engine_program_needs_all_three_in_a_hybrid_build() {
        let k = HybridSecretKey::generate();
        let keys = k.keys();
        let d = crate::sha256(b"the program");
        let extra = crate::key::engine_extra("linux-x86_64", 11);
        let (ed, pq) = k.sign(Label::Engine, &d, &extra);
        let art = Artifact { url: "engine/11/lumen-engine-linux-x86_64".into(), sha256: String::new(), size: 1, sig: ed };
        assert!(art.signed(&keys, &d, "linux-x86_64", 11, Some(&pq)));
        assert!(!art.signed(&keys, &d, "linux-x86_64", 11, None));
        assert!(!art.signed(&keys, &d, "linux-x86_64", 12, Some(&pq)));
        assert!(!art.signed(&keys, &d, "linux-aarch64", 11, Some(&pq)));
        assert!(!art.signed(&keys, &crate::sha256(b"other"), "linux-x86_64", 11, Some(&pq)));
        assert!(!art.signed(&keys, &d, "linux-x86_64", 11, Some(&flip(&pq, 1))));
        assert!(!art.signed(&keys, &d, "linux-x86_64", 11, Some(&flip(&pq, 2))));
        let bad_ed = Artifact { sig: flip(&art.sig, 1), ..art.clone() };
        assert!(!bad_ed.signed(&keys, &d, "linux-x86_64", 11, Some(&pq)));
        // A list's post-quantum signatures never stand for a program's.
        let list_pq = k.pq.sign(Label::Release, &d, &extra);
        assert!(!art.signed(&keys, &d, "linux-x86_64", 11, Some(&list_pq)));
        // An old build: Ed25519 alone.
        assert!(art.signed(&Keys::classic(vec![k.ed.public.clone()]), &d, "linux-x86_64", 11, None));
    }

    #[test]
    fn files_stay_under_the_base() {
        assert_eq!(resolve("http://127.0.0.1:9/u/", "engine/5/x").unwrap(), "http://127.0.0.1:9/u/engine/5/x");
        assert!(resolve("https://a", "../x").is_none());
        assert!(resolve("https://a", "/x").is_none());
        assert!(resolve("https://a", "http://b/x").is_none());
        assert!(resolve("https://a", "a//b").is_none());
        assert_eq!(resolve("https://a", "https://cdn/x").unwrap(), "https://cdn/x");
    }
}
