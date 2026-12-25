//! The machine's side of joining (CLOUD.md, "The engine on the machine"): the set-up hands the join file to the
//! engine (`lumen-engine cloud-join <file>`), which keeps it as `cloud-join.json` in its data folder (owner only) and
//! joins her set by itself at its start, through the relay, with the one-time code. It tries again while her computer
//! can't be reached, and deletes the file once it has joined or the code is refused. The timer lives only while the
//! file does.

use std::{path::Path, sync::Arc, time::Duration};

use lumen_proto::{ErrorCode, link::LinkRelay};
use serde::Deserialize;

use crate::{engine::Engine, set::link::Target};

pub const FILE: &str = "cloud-join.json";

#[derive(Debug, Clone, Deserialize)]
struct JoinFile {
    v: u32,
    name: String,
    fingerprint: String,
    relay: RelayPart,
    code: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RelayPart {
    address: String,
    host_id: String,
}

fn read(text: &str) -> Result<(JoinFile, Target), String> {
    let j: JoinFile = serde_json::from_str(text).map_err(|e| format!("the join file can't be read: {e}"))?;
    if j.v != 1 {
        return Err("the join file is of a version this engine doesn't know".into());
    }
    let fingerprint: [u8; 32] = lumen_proto::link::b64url_decode(&j.fingerprint)
        .and_then(|v| v.try_into().ok())
        .ok_or("the join file's fingerprint isn't 32 bytes of base64url")?;
    let code = j.code.trim().to_ascii_uppercase();
    if code.len() != 26 || !code.bytes().all(|b| b.is_ascii_uppercase() || (b'2'..=b'7').contains(&b)) {
        return Err("the join file's code isn't a code".into());
    }
    let host_ok = j.relay.host_id.len() == 32 && j.relay.host_id.bytes().all(|b| b.is_ascii_alphanumeric());
    if !host_ok || j.relay.address.is_empty() || j.relay.address.len() > 300 {
        return Err("the join file's relay isn't one".into());
    }
    let relay = LinkRelay { address: j.relay.address.clone(), host_id: j.relay.host_id.to_ascii_lowercase() };
    Ok((j.clone(), Target { addresses: vec![], fingerprint, relay: Some(relay), code: Some(code) }))
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // Owner only: 0600 on Unix, and on Windows an access list of its own (not the folder's).
    let mut f = crate::util::create_private(path)?;
    std::io::Write::write_all(&mut f, bytes)?;
    f.sync_all()
}

/// `lumen-engine cloud-join <file>`: checks the file, keeps it in the data folder for the engine, and deletes it
/// where it was. The engine joins at its next start (the set-up installs the service after this).
pub fn take_file(home: &Path, from: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(from).map_err(|e| format!("{}: {e}", from.display()))?;
    let (j, _) = read(&text)?;
    std::fs::create_dir_all(home).map_err(|e| e.to_string())?;
    write_private(&home.join(FILE), text.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::remove_file(from).map_err(|e| format!("{}: {e}", from.display()))?;
    Ok(format!("{} will join its owner's set when the engine starts.", j.name))
}

impl Engine {
    /// At the engine's start: joins with `cloud-join.json` when it is there.
    pub(crate) fn cloud_join_start(self: &Arc<Self>) {
        let path = self.home.join(FILE);
        let Ok(text) = std::fs::read_to_string(&path) else { return };
        let (j, target) = match read(&text) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("lumen-engine: {e}; it is put aside");
                let _ = std::fs::rename(&path, self.home.join("cloud-join.unread.json"));
                return;
            }
        };
        let e = self.clone();
        tokio::spawn(async move {
            let mut pause = Duration::from_secs(10);
            // The code is dead two hours after it was made; the file can't be older than the machine.
            let until = std::time::Instant::now() + Duration::from_millis(super::CODE_LIFE_MS as u64);
            loop {
                let fut: std::pin::Pin<Box<dyn std::future::Future<Output = _> + Send>> =
                    Box::pin(crate::set::link::join_target(&e, target.clone()));
                match fut.await {
                    Ok(()) => {
                        println!("lumen-engine: {} joined its owner's set", j.name);
                        let _ = std::fs::remove_file(&path);
                        return;
                    }
                    Err(err) if err.code == ErrorCode::Unavailable && std::time::Instant::now() < until => {
                        eprintln!("lumen-engine: joining: {}; trying again in {} s", err.message, pause.as_secs());
                        tokio::time::sleep(pause).await;
                        pause = (pause * 2).min(Duration::from_secs(300));
                    }
                    Err(err) => {
                        eprintln!("lumen-engine: could not join its owner's set: {}", err.message);
                        let _ = std::fs::remove_file(&path);
                        return;
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_join_file_is_read_strictly() {
        let good = r#"{"v":1,"name":"lumen-abcdef","fingerprint":"BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc","relay":{"address":"relay.example","hostId":"abcdefghijklmnopqrstuvwxyz234567"},"code":"ABCDEFGHIJKLMNOPQRSTUVWXYZ"}"#;
        let (_, t) = read(good).unwrap();
        assert!(t.addresses.is_empty());
        assert_eq!(t.code.as_deref(), Some("ABCDEFGHIJKLMNOPQRSTUVWXYZ"));
        assert!(read(&good.replace("\"v\":1", "\"v\":2")).is_err());
        assert!(read(&good.replace("ABCDEFGHIJKLMNOPQRSTUVWXYZ", "short")).is_err());
        assert!(read(&good.replace("abcdefghijklmnopqrstuvwxyz234567", "x")).is_err());
        assert!(read("{}").is_err());
    }
}
