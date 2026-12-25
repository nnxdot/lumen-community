//! A cloud machine's user data (CLOUD.md, "The start-up script"): a cloud-config that masks SSH before anything
//! listens, turns password logins off, writes three files only root may read, and runs the first one once.
//!
//! The files go in base64 (`encoding: b64`), so nothing in them can change the YAML around them. `start.sh` is the
//! same for every machine (`Next/cloud/start.sh`); `setup.json` says where Lumen is published and which keys sign it;
//! `join.json` holds the one-time code.

use lumen_proto::link::{LinkRelay, b64url_encode};
use lumen_update::key::{Keys, PublicKey};

use super::setup::Pins;
use serde_json::json;

/// The machine's first script, the same for every machine.
pub const START: &str = include_str!("../../../../cloud/start.sh");
/// What tells her computer how the setting up goes (`setup.rs`), started by `start.sh`.
pub const REPORT: &str = include_str!("../../../../cloud/report.py");

pub struct Given<'a> {
    pub name: &'a str,
    pub base: &'a str,
    pub keys: &'a Keys,
    pub min: u32,
    /// What this app checked with all its keys (`setup::Pins`): the machine runs exactly that.
    pub pins: Option<&'a Pins>,
    pub fingerprint: &'a [u8; 32],
    pub relay: &'a LinkRelay,
    pub code: &'a str,
}

/// Standard base64 with padding, as cloud-init reads `encoding: b64`.
pub fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// What the machine is told about joining her set.
pub fn join_json(g: &Given) -> String {
    json!({
        "v": 1,
        "name": g.name,
        "fingerprint": b64url_encode(g.fingerprint),
        "relay": { "address": g.relay.address, "hostId": g.relay.host_id },
        "code": g.code,
    })
    .to_string()
}

pub fn setup_json(g: &Given) -> String {
    json!({
        "v": 1,
        "name": g.name,
        "base": g.base.trim_end_matches('/'),
        "keys": g.keys.ed.iter().map(PublicKey::written).collect::<Vec<_>>(),
        "min": g.min,
        // docs/CRYPTO.md, "Releases": the machine's Python and OpenSSL check Ed25519 only, so the app, which checked
        // all three signatures, says what to run. start.sh before round 20 and set-up scripts before version 3 do not
        // read this, and check Ed25519 alone as before.
        "pins": g.pins.map(|p| json!({
            "script": p.script_sha256,
            "engine": { "url": p.engine.url, "sha256": p.engine.sha256, "size": p.engine.size, "sig": p.engine.sig,
                        "build": p.engine_build, "platform": super::setup::MACHINE_PLATFORM },
        })),
    })
    .to_string()
}

pub fn build(g: &Given) -> String {
    let file = |path: &str, mode: &str, body: &str| {
        format!(
            "  - path: {path}\n    owner: root:root\n    permissions: '{mode}'\n    encoding: b64\n    content: {}\n",
            base64(body.as_bytes())
        )
    };
    // Lumen's own two scripts go as YAML literal blocks: they are this build's files, whose text is known (no tab, no
    // carriage return, ending in a newline), and base64 made them a third bigger, which Hetzner's 32 KiB can't spare.
    let text = |path: &str, mode: &str, body: &str| {
        debug_assert!(body.ends_with('\n') && !body.contains(['\t', '\r']));
        let mut out = format!("  - path: {path}\n    owner: root:root\n    permissions: '{mode}'\n    content: |\n");
        for line in body.lines() {
            if !line.is_empty() {
                out.push_str("      ");
            }
            out.push_str(line);
            out.push('\n');
        }
        out
    };
    let mut y = String::from(
        "#cloud-config\n\
         # Lumen Community Cloud (docs/CLOUD.md): made by the Lumen app on her computer.\n\
         bootcmd:\n  - [systemctl, mask, --now, ssh.socket, ssh.service]\n\
         ssh_pwauth: false\n\
         disable_root: true\n\
         write_files:\n",
    );
    y.push_str(&file("/root/lumen-setup/setup.json", "0600", &setup_json(g)));
    y.push_str(&file("/root/lumen-setup/join.json", "0600", &join_json(g)));
    y.push_str(&text("/root/lumen-setup/start.sh", "0700", START));
    y.push_str(&text("/root/lumen-setup/report.py", "0600", REPORT));
    y.push_str("runcmd:\n  - [/bin/sh, /root/lumen-setup/start.sh, /root/lumen-setup]\n");
    y
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_is_the_standard_one() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(&[0xfb, 0xff]), "+/8=");
    }

    #[test]
    fn the_user_data_is_small_and_masks_ssh_first() {
        let k = lumen_update::key::SecretKey::generate();
        let relay = LinkRelay { address: "relay.example".into(), host_id: "a".repeat(32) };
        let g = Given {
            name: "lumen-abcdef",
            base: "https://updates.example/",
            keys: &Keys::classic(vec![k.public.clone()]),
            min: 1,
            pins: None,
            fingerprint: &[7; 32],
            relay: &relay,
            code: "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        };
        let y = build(&g);
        assert!(y.starts_with("#cloud-config\n"));
        assert!(y.find("ssh.socket").unwrap() < y.find("write_files").unwrap());
        // Hetzner takes 32 KiB of user data, DigitalOcean 64: room is left for what later versions add.
        assert!(y.len() < 28 * 1024, "{}", y.len());
        assert!(y.contains("path: /root/lumen-setup/report.py"));
        // Lumen's own scripts come back from the YAML byte for byte, as cloud-init writes them.
        for (path, body) in [("/root/lumen-setup/start.sh", START), ("/root/lumen-setup/report.py", REPORT)] {
            let at = y.find(&format!("path: {path}\n")).unwrap();
            let block = &y[at..];
            let block = &block[block.find("content: |\n").unwrap() + 11..];
            let end = block.find("\n  - path:").map(|e| e + 1).or_else(|| block.find("runcmd:")).unwrap_or(block.len());
            let back: String = block[..end]
                .lines()
                .map(|l| format!("{}\n", l.strip_prefix("      ").unwrap_or(l)))
                .collect();
            assert_eq!(back, body, "{path}");
        }
        // The code is in the join file only, never in the clear in the YAML.
        assert!(!y.contains("ABCDEFGHIJKLMNOPQRSTUVWXYZ"));
        assert!(join_json(&g).contains("ABCDEFGHIJKLMNOPQRSTUVWXYZ"));
        assert!(setup_json(&g).contains("\"base\":\"https://updates.example\""));
    }
}
