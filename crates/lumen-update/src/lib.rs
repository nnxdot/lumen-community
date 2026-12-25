//! How Lumen Next updates itself (`docs/UPDATES.md`).
//!
//! - [`key`]: the owner's public keys (Ed25519 and, from round 20, ML-DSA-65 and SLH-DSA-SHA2-128s), built in at
//!   build time, and the hybrid signatures they check.
//! - [`release`]: the signed release list (`release.json` and `release.json.sig`) and what it says.
//! - [`choose`]: which release this computer takes: the newest for everyone, or a staged one by its share.
//! - [`state`]: what a computer keeps (its place in the line, the newest list it has seen, what was pulled back).
//! - [`fetch`]: a download with a size cap, https only (plain http to this computer only, for tests).
//! - [`guard`]: an update is tried before it is trusted, and put back when it dies twice in its first minutes.
//! - [`swap`]: a lone engine's own program replaced, and put back.
//!
//! Nothing here starts a timer or a thread: the engine and the app call it from what they already run.

#![forbid(unsafe_code)]

pub mod choose;
pub mod fetch;
pub mod guard;
pub mod key;
pub mod live;
pub mod release;
pub mod state;
pub mod swap;

pub use key::{Keys, PqPublicKey, PublicKey};

/// This build's number, from `LUMEN_COMMUNITY_RELEASE_BUILD` at build time: every release has a larger one than the release before,
/// and it is what decides newer and older. A build made without it is build 0, older than any release.
pub const BUILD: u64 = parse_build(option_env!("LUMEN_COMMUNITY_RELEASE_BUILD"));

/// The version people read (`0.1.0`), with the build after it when there is one: `0.1.0 (build 7)`.
pub fn version_words(version: &str, build: u64) -> String {
    if build == 0 { format!("{version} (a build of its own)") } else { format!("{version} (build {build})") }
}

const fn parse_build(s: Option<&str>) -> u64 {
    let Some(s) = s else { return 0 };
    let b = s.as_bytes();
    let mut i = 0;
    let mut n: u64 = 0;
    while i < b.len() {
        let c = b[i];
        if c < b'0' || c > b'9' {
            panic!("LUMEN_COMMUNITY_RELEASE_BUILD must be a whole number");
        }
        n = n * 10 + (c - b'0') as u64;
        i += 1;
    }
    n
}

/// The public keys this build trusts, from `LUMEN_COMMUNITY_UPDATE_KEY` at build time (`<key id>:<public key>`, in hex; two
/// may be given, separated by a comma, while a key is being changed) and `LUMEN_COMMUNITY_UPDATE_PQ_KEY` (`<key id>:<ML-DSA-65
/// key>:<SLH-DSA-SHA2-128s key>`, likewise). No Ed25519 key: this build has updates off. With post-quantum keys,
/// every signature it checks must be all three (docs/CRYPTO.md, "Releases").
pub fn built_in_keys() -> Keys {
    Keys {
        ed: option_env!("LUMEN_COMMUNITY_UPDATE_KEY").map(PublicKey::parse_list).unwrap_or_default(),
        pq: option_env!("LUMEN_COMMUNITY_UPDATE_PQ_KEY").map(PqPublicKey::parse_list).unwrap_or_default(),
    }
}

/// Where a thing's post-quantum signatures are, beside it: `release.json.pq.sig`, `<program>.pq.sig`.
pub fn pq_sig_url(url: &str) -> String {
    format!("{url}.pq.sig")
}

/// The most bytes a post-quantum signature file may be (it is about 22,000).
pub const PQ_SIG_MOST: u64 = 64 * 1024;

/// Where updates come from: one base address. `LUMEN_COMMUNITY_UPDATE_URL` when the program runs (tests point it at a folder
/// served on this computer), else the one given at build time. None: updates are off.
pub fn base_url() -> Option<String> {
    let run = std::env::var("LUMEN_COMMUNITY_UPDATE_URL").ok().filter(|u| !u.trim().is_empty());
    let built = option_env!("LUMEN_COMMUNITY_UPDATE_URL").map(str::to_string).filter(|u| !u.trim().is_empty());
    run.or(built).map(|u| u.trim().trim_end_matches('/').to_string())
}

/// Whether this build can update at all, and if not, why, in words.
pub fn set_up() -> Result<(Keys, String), &'static str> {
    let keys = built_in_keys();
    if keys.is_empty() {
        return Err(NOT_SET_UP);
    }
    let Some(url) = base_url() else { return Err(NOT_SET_UP) };
    Ok((keys, url))
}

pub const NOT_SET_UP: &str = "Updates are not set up in this build";

/// This computer as a release names it: `linux-x86_64`, `darwin-aarch64`, `windows-x86_64` (Tauri's names).
pub fn platform() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        o => o,
    };
    format!("{os}-{}", std::env::consts::ARCH)
}

/// Unix milliseconds.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(H[(b >> 4) as usize] as char);
        s.push(H[(b & 15) as usize] as char);
    }
    s
}

pub(crate) fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.as_bytes();
    if !s.len().is_multiple_of(2) {
        return None;
    }
    let v = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    };
    s.chunks(2).map(|p| Some(v(p[0])? << 4 | v(p[1])?)).collect()
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(A[(n >> 18) as usize & 63] as char);
        s.push(A[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { A[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { A[n as usize & 63] as char } else { '=' });
    }
    s
}

/// SHA-256 of some bytes.
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    ring::digest::digest(&ring::digest::SHA256, bytes).as_ref().try_into().expect("32 bytes")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_helpers() {
        assert_eq!(parse_build(Some("42")), 42);
        assert_eq!(parse_build(None), 0);
        assert_eq!(hex(&[0, 255, 16]), "00ff10");
        assert_eq!(unhex("00ff10").unwrap(), vec![0, 255, 16]);
        assert!(unhex("0g").is_none());
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(version_words("0.1.0", 7), "0.1.0 (build 7)");
    }
}
