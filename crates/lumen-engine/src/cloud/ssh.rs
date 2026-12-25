//! Round 22 (docs/CLOUD.md, "Her own machines"): SSH from this computer to a machine she already has, with her own
//! keys and agent, behind a trait so tests use a fake and never a real connection.
//!
//! The real one runs the system's OpenSSH (`ssh-keyscan`, `ssh-keygen -F`, `ssh`), which reads `~/.ssh` and her agent
//! itself: Lumen never reads, keeps or sends a key or a password. Every connection is made with `BatchMode=yes` (no
//! prompt, no password) and `StrictHostKeyChecking=yes` against her own `known_hosts` and a file of one line, the host
//! key she accepted, made for that one run and removed after it.

use std::{future::Future, pin::Pin, sync::Arc, time::Duration};

pub type Fut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A host key the machine offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostKey {
    /// `ssh-ed25519`, `ecdsa-sha2-nistp256`, `ssh-rsa`.
    pub algo: String,
    /// The key itself, base64 as `known_hosts` writes it.
    pub key: String,
}

impl HostKey {
    /// `SHA256:…` as `ssh` shows it: the SHA-256 of the key's bytes, base64 with no padding.
    pub fn fingerprint(&self) -> String {
        let raw = crate::cloud::existing::b64_std_decode(&self.key).unwrap_or_default();
        let h = crate::remote::sha256(&raw);
        let mut b = crate::cloud::userdata::base64(&h);
        while b.ends_with('=') {
            b.pop();
        }
        format!("SHA256:{b}")
    }

    /// `ED25519`, `ECDSA`, `RSA`.
    pub fn kind(&self) -> String {
        match self.algo.as_str() {
            "ssh-ed25519" => "ED25519".into(),
            a if a.starts_with("ecdsa-") => "ECDSA".into(),
            "ssh-rsa" => "RSA".into(),
            a => a.to_ascii_uppercase(),
        }
    }

    fn rank(&self) -> u8 {
        match self.algo.as_str() {
            "ssh-ed25519" => 0,
            a if a.starts_with("ecdsa-") => 1,
            "ssh-rsa" => 2,
            _ => 3,
        }
    }
}

/// The key `ssh` itself would prefer to check: Ed25519, then ECDSA, then RSA.
pub fn best(keys: &[HostKey]) -> Option<&HostKey> {
    keys.iter().min_by_key(|k| k.rank())
}

/// Where to connect, as whom, and the one host key the connection takes.
#[derive(Debug, Clone)]
pub struct Target {
    pub address: String,
    pub port: u16,
    pub user: String,
    pub key: HostKey,
}

/// How a run ended: the program's exit code, or why it never ran.
pub type Ended = Result<i32, String>;

/// SSH as Cloud needs it. Each line the machine says (out and err) goes to `line` as it comes.
pub trait Ssh: Send + Sync + std::fmt::Debug {
    /// The host keys the machine offers, read before anything is sent to it (unauthenticated, as `ssh-keyscan`).
    fn host_keys<'a>(&'a self, address: &'a str, port: u16) -> Fut<'a, Result<Vec<HostKey>, String>>;
    /// Whether her own `known_hosts` already knows the machine by this key.
    fn known<'a>(&'a self, address: &'a str, port: u16, key: &'a HostKey) -> Fut<'a, bool>;
    /// Runs `command` there with `input` on its standard input.
    fn run<'a>(
        &'a self,
        t: &'a Target,
        command: &'a str,
        input: &'a str,
        line: Box<dyn Fn(String) + Send + Sync>,
    ) -> Fut<'a, Ended>;
}

/// A name or address a connection may be made to: letters, digits, dots, dashes and colons (IPv6), no leading dash.
pub fn good_address(a: &str) -> bool {
    !a.is_empty()
        && a.len() <= 253
        && !a.starts_with('-')
        && a.bytes().all(|b| b.is_ascii_alphanumeric() || b".-:".contains(&b))
}

/// A user name `ssh` is given: what `useradd` takes, no leading dash.
pub fn good_user(u: &str) -> bool {
    !u.is_empty()
        && u.len() <= 32
        && !u.starts_with('-')
        && u.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn known_name(address: &str, port: u16) -> String {
    if port == 22 { address.to_string() } else { format!("[{address}]:{port}") }
}

/// The system's OpenSSH.
#[derive(Debug, Default)]
pub struct System;

const KEYSCAN_SECS: u64 = 10;
/// A set-up over SSH: the download, the checks and the install, at most.
const RUN_MOST: Duration = Duration::from_secs(20 * 60);

impl Ssh for System {
    fn host_keys<'a>(&'a self, address: &'a str, port: u16) -> Fut<'a, Result<Vec<HostKey>, String>> {
        Box::pin(async move {
            if !good_address(address) {
                return Err("not an address SSH can be given".into());
            }
            let out = tokio::process::Command::new("ssh-keyscan")
                .args(["-T", &KEYSCAN_SECS.to_string(), "-p", &port.to_string(), "--", address])
                .stdin(std::process::Stdio::null())
                .kill_on_drop(true)
                .output();
            let out = tokio::time::timeout(Duration::from_secs(KEYSCAN_SECS + 5), out)
                .await
                .map_err(|_| "no answer".to_string())?
                .map_err(|e| format!("ssh-keyscan isn't on this computer ({e})"))?;
            let keys = parse_keyscan(&String::from_utf8_lossy(&out.stdout));
            if keys.is_empty() {
                return Err(format!("nothing answered SSH at {address} port {port}"));
            }
            Ok(keys)
        })
    }

    fn known<'a>(&'a self, address: &'a str, port: u16, key: &'a HostKey) -> Fut<'a, bool> {
        Box::pin(async move {
            if !good_address(address) {
                return false;
            }
            let Ok(out) = tokio::process::Command::new("ssh-keygen")
                .args(["-F", &known_name(address, port)])
                .stdin(std::process::Stdio::null())
                .kill_on_drop(true)
                .output()
                .await
            else {
                return false;
            };
            String::from_utf8_lossy(&out.stdout).lines().any(|l| {
                let mut w = l.split_whitespace();
                let (_, a, k) = (w.next(), w.next(), w.next());
                a == Some(key.algo.as_str()) && k == Some(key.key.as_str())
            })
        })
    }

    fn run<'a>(
        &'a self,
        t: &'a Target,
        command: &'a str,
        input: &'a str,
        line: Box<dyn Fn(String) + Send + Sync>,
    ) -> Fut<'a, Ended> {
        Box::pin(async move {
            use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
            if !good_address(&t.address) || !good_user(&t.user) {
                return Err("not an address or user SSH can be given".into());
            }
            // The one key she accepted, in a file of its own for this run (a temporary folder's path has no spaces,
            // which ssh's option would split on).
            let dir = std::env::temp_dir().join(format!("lumen-ssh-{}", crate::util::new_id("k")));
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let pinned = dir.join("known_hosts");
            let wrote = crate::util::create_private(&pinned).and_then(|mut f| {
                std::io::Write::write_all(
                    &mut f,
                    format!("{} {} {}\n", known_name(&t.address, t.port), t.key.algo, t.key.key).as_bytes(),
                )
            });
            if let Err(e) = wrote {
                let _ = std::fs::remove_dir_all(&dir);
                return Err(e.to_string());
            }
            let known = format!("UserKnownHostsFile=~/.ssh/known_hosts {}", pinned.display());
            let mut child = match tokio::process::Command::new("ssh")
                .args([
                    "-T",
                    "-o",
                    "BatchMode=yes",
                    "-o",
                    "StrictHostKeyChecking=yes",
                    "-o",
                    &known,
                    "-o",
                    "PasswordAuthentication=no",
                    "-o",
                    "KbdInteractiveAuthentication=no",
                    "-o",
                    "ConnectTimeout=15",
                    "-o",
                    "ServerAliveInterval=30",
                    "-o",
                    "LogLevel=ERROR",
                    "-p",
                    &t.port.to_string(),
                    "-l",
                    &t.user,
                    "--",
                    &t.address,
                    command,
                ])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .kill_on_drop(true)
                .spawn()
            {
                Ok(c) => c,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(format!("ssh isn't on this computer ({e})"));
                }
            };
            if let Some(mut i) = child.stdin.take() {
                let _ = i.write_all(input.as_bytes()).await;
                drop(i);
            }
            let line = Arc::new(line);
            let read = |r: Option<Box<dyn tokio::io::AsyncRead + Unpin + Send>>| {
                let line = line.clone();
                async move {
                    let Some(r) = r else { return };
                    let mut lines = tokio::io::BufReader::new(r).lines();
                    while let Ok(Some(l)) = lines.next_line().await {
                        line(l);
                    }
                }
            };
            let out = read(child.stdout.take().map(|x| Box::new(x) as _));
            let err = read(child.stderr.take().map(|x| Box::new(x) as _));
            let ended = tokio::time::timeout(RUN_MOST, async {
                tokio::join!(out, err);
                child.wait().await
            })
            .await;
            let _ = std::fs::remove_dir_all(&dir);
            match ended {
                Ok(Ok(s)) => Ok(s.code().unwrap_or(-1)),
                Ok(Err(e)) => Err(e.to_string()),
                Err(_) => Err(format!("it took longer than {} minutes", RUN_MOST.as_secs() / 60)),
            }
        })
    }
}

/// Where no SSH may be made: an engine with a stand-in for the providers (a test, a checker) and no fake given.
#[derive(Debug, Default)]
pub struct Refused;

impl Ssh for Refused {
    fn host_keys<'a>(&'a self, _: &'a str, _: u16) -> Fut<'a, Result<Vec<HostKey>, String>> {
        Box::pin(async { Err("SSH is off in this engine (a stand-in's)".to_string()) })
    }
    fn known<'a>(&'a self, _: &'a str, _: u16, _: &'a HostKey) -> Fut<'a, bool> {
        Box::pin(async { false })
    }
    fn run<'a>(&'a self, _: &'a Target, _: &'a str, _: &'a str, _: Box<dyn Fn(String) + Send + Sync>) -> Fut<'a, Ended> {
        Box::pin(async { Err("SSH is off in this engine (a stand-in's)".to_string()) })
    }
}

/// `ssh-keyscan`'s lines: `<host> <algo> <key>`, comments skipped.
pub fn parse_keyscan(out: &str) -> Vec<HostKey> {
    let mut keys: Vec<HostKey> = Vec::new();
    for l in out.lines() {
        if l.starts_with('#') {
            continue;
        }
        let w: Vec<&str> = l.split_whitespace().collect();
        if w.len() < 3 {
            continue;
        }
        let (algo, key) = (w[1], w[2]);
        let good = algo.bytes().all(|b| b.is_ascii_alphanumeric() || b"-@.".contains(&b))
            && key.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b));
        let k = HostKey { algo: algo.into(), key: key.into() };
        if good && !keys.contains(&k) {
            keys.push(k);
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyscan_read_and_the_fingerprint_as_ssh_shows_it() {
        // The key blob of "ssh-ed25519" with 32 zero bytes.
        let mut blob = Vec::new();
        for part in [b"ssh-ed25519".as_slice(), &[0u8; 32]] {
            blob.extend_from_slice(&(part.len() as u32).to_be_bytes());
            blob.extend_from_slice(part);
        }
        let b64 = crate::cloud::userdata::base64(&blob);
        let out = format!("# 1.2.3.4:22 SSH-2.0-OpenSSH_9.6\n1.2.3.4 ssh-rsa AAAAB3Nza\n1.2.3.4 ssh-ed25519 {b64}\nbad line\n");
        let keys = parse_keyscan(&out);
        assert_eq!(keys.len(), 2);
        let k = best(&keys).unwrap();
        assert_eq!(k.kind(), "ED25519");
        let want = {
            let h = crate::remote::sha256(&blob);
            let mut s = crate::cloud::userdata::base64(&h);
            while s.ends_with('=') {
                s.pop();
            }
            format!("SHA256:{s}")
        };
        assert_eq!(k.fingerprint(), want);
        assert_eq!(known_name("1.2.3.4", 22), "1.2.3.4");
        assert_eq!(known_name("::1", 2222), "[::1]:2222");
    }

    #[test]
    fn only_plain_addresses_and_users() {
        assert!(good_address("203.0.113.7") && good_address("2001:db8::1") && good_address("box.example.com"));
        assert!(!good_address("-oProxyCommand=x") && !good_address("a b") && !good_address("a;b"));
        assert!(good_user("root") && good_user("sam.s") && !good_user("-l") && !good_user("a b"));
    }
}
