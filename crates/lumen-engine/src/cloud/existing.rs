//! Round 22 (docs/CLOUD.md, "Her own machines"): every machine in her provider accounts listed beside Lumen's own,
//! and Lumen set up on one she already has, by one of three ways that all run the same line:
//!
//! - **SSH** from this computer with her own keys and agent (`ssh.rs`), asked first, the host key shown the first time;
//! - **a command she pastes** into the machine's console (the provider's console page opens from the sheet);
//! - **Azure's Run Command** (`RunShellScript`, through the machine's own agent), asked first.
//!
//! The line downloads the published set-up script, refuses it unless its SHA-256 is the one this app checked with all
//! three of the owner's signatures, and runs it with `--existing -` (version 4 on): it makes the `lumen` user and the
//! engine's service and changes nothing else of the machine's (its SSH, firewall, packages, updates, restarts). What it
//! is given on standard input is one line: how to reach her computer, a one-time code and the engine's SHA-256.
//!
//! The code is kept in the same ledger as a new machine's (`Rec.code_hash`): once, its SHA-256 only, two hours for SSH
//! and Run Command, a day for a pasted command. The machine joins her set as a new one does.
//!
//! **Never**: a machine Lumen didn't make is never deleted, rebuilt or given another firewall; no SSH key or password
//! is read, kept or sent (OpenSSH reads `~/.ssh` and her agent itself).

use std::sync::Arc;

use lumen_proto::{link::LinkRelay, *};
use serde_json::json;

use super::{
    CODE_LIFE_MS, CloudRt, Rec, bad, fail_error, hash_hex,
    providers::{self, Found},
    setup, ssh, unavailable,
};
use crate::engine::{ApiError, ApiResult, Engine};

/// The lowest set-up script that has `--existing` (and changes nothing of a machine's own).
pub const EXISTING_MIN: u32 = 4;
/// How long a pasted command's code works: a day.
pub const CODE_DAY_MS: i64 = 24 * 3600 * 1000;
/// SSH and Run Command: how long the machine may take to join once the set-up ran.
pub const JOIN_MOST_MS: i64 = 30 * 60 * 1000;

/// Standard base64 (with or without padding), as `known_hosts` writes a key.
pub fn b64_std_decode(s: &str) -> Option<Vec<u8>> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.trim_end_matches('=').bytes() {
        acc = acc << 6 | T.iter().position(|x| *x == c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// What the machine is given on standard input: base64url of `{v, name, fingerprint, relay, code, engine}`.
pub fn given(name: &str, fingerprint: &[u8; 32], relay: &LinkRelay, code: &str, engine_sha: &str) -> String {
    let j = json!({
        "v": 1,
        "name": name,
        "fingerprint": link::b64url_encode(fingerprint),
        "relay": { "address": relay.address, "hostId": relay.host_id },
        "code": code,
        "engine": engine_sha,
    });
    link::b64url_encode(j.to_string().as_bytes())
}

/// How the line is run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run<'a> {
    /// Pasted, or Azure's Run Command: the given line in the command itself, `sudo` when not root.
    Paste(&'a str),
    /// Over SSH as root: the given line on standard input.
    Root,
    /// Over SSH as a user with sudo that asks no password (`sudo -n`): the given line on standard input.
    Sudo,
}

/// An address the line may name: what the build's update base is (https, or a test's loopback http), with nothing a
/// shell would read.
fn plain_url(u: &str) -> bool {
    (u.starts_with("https://") || u.starts_with("http://127.0.0.1:"))
        && u.bytes().all(|b| b.is_ascii_alphanumeric() || b"/:.-_~".contains(&b))
}

/// The one line every way runs (POSIX sh).
pub fn command(base: &str, script_sha: &str, run: Run) -> Result<String, String> {
    let base = base.trim_end_matches('/');
    if !plain_url(base) {
        return Err(format!("{base} isn't an address the set-up line can name"));
    }
    if script_sha.len() != 64 || !script_sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("no SHA-256 for the set-up script".into());
    }
    let core = format!(
        "f=$(mktemp) && curl -fsSLo \"$f\" \"{base}/cloud/lumen-server.sh\" && echo \"{script_sha}  $f\" | sha256sum -c --quiet - && "
    );
    Ok(match run {
        Run::Paste(g) => {
            if !g.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
                return Err("the given line isn't base64url".into());
            }
            // In a shell of its own, so how the set-up ended is the line's status without closing her console.
            format!("sh -c '{core}echo {g} | $([ \"$(id -u)\" = 0 ] || echo sudo) sh \"$f\" --existing -; r=$?; rm -f \"$f\"; exit $r'")
        }
        Run::Root => format!("sh -c '{core}sh \"$f\" --existing -; r=$?; rm -f \"$f\"; exit $r'"),
        Run::Sudo => format!("sh -c '{core}sudo -n sh \"$f\" --existing -; r=$?; rm -f \"$f\"; exit $r'"),
    })
}

/// A machine's name as a member's: lower case, up to its first dot.
fn short(n: &str) -> String {
    n.split('.').next().unwrap_or(n).trim().to_ascii_lowercase()
}

/// What can be done with a machine she has, and why not (in words) when nothing can.
fn ways_of(p: CloudProvider, f: &Found) -> (Vec<CloudWay>, Option<String>) {
    let pn = providers::name(p);
    if let Some(os) = f.os.filter(|o| *o != CloudOs::Linux) {
        let what = match os {
            CloudOs::Windows => "Windows",
            _ => "a system other than Linux",
        };
        return (vec![], Some(format!("Lumen sets up Linux machines only, and this one runs {what}.")));
    }
    if f.arm {
        return (vec![], Some("Lumen sets up x86 machines only for now, and this one is Arm.".into()));
    }
    if matches!(f.m.power, Some(CloudPower::Off | CloudPower::Stopping)) {
        return (vec![], Some(format!("It's switched off. Switch it on at {pn} first.")));
    }
    let mut ways = Vec::new();
    if p == CloudProvider::Azure {
        ways.push(CloudWay::RunCommand);
    }
    if f.address.is_some() || p == CloudProvider::Azure {
        ways.push(CloudWay::Ssh);
    }
    ways.push(CloudWay::Command);
    (ways, None)
}

/// The machines of one provider's listing for Cloud's list: not Lumen's, not one this computer keeps a record of.
pub(crate) fn listed(p: CloudProvider, found: &[Found], recs: &[Rec]) -> Vec<CloudMachine> {
    found
        .iter()
        .filter(|f| !f.lumens)
        .filter(|f| !recs.iter().any(|r| r.server.provider == p && r.provider_id.as_deref() == Some(f.m.id.as_str())))
        .map(|f| {
            let (ways, why) = ways_of(p, f);
            CloudMachine {
                provider: p,
                provider_id: f.m.id.clone(),
                name: f.m.name.clone(),
                place: f.m.place.clone(),
                size: f.m.size.clone(),
                cpus: f.cpus,
                memory_gb: f.memory_gb,
                monthly: f.monthly.clone(),
                power: f.m.power,
                os: f.os,
                system: f.system.clone(),
                address: f.address.clone(),
                created_at: f.m.created_at,
                member: None,
                ways,
                why,
                console: providers::console(p, &f.m.id),
            }
        })
        .collect()
}

/// Fills in which machines Lumen is on: a computer of her set by the same name.
pub(crate) fn match_members(machines: &mut [CloudMachine], computers: &[(Id, String)]) {
    for m in machines.iter_mut() {
        let want = short(&m.name);
        m.member = computers.iter().find(|(_, n)| !want.is_empty() && short(n) == want).map(|(id, _)| id.clone());
        if m.member.is_some() {
            m.ways.clear();
            m.why = None;
        }
    }
}

/// A line the set-up said, as a step: `lumen-step: <step> done|failed [why]`.
fn step_of(line: &str) -> Option<(CloudStepId, bool, Option<String>)> {
    let rest = line.split("lumen-step: ").nth(1)?;
    let mut w = rest.splitn(3, ' ');
    let id = CloudStepId::from_str_opt(w.next()?)?;
    let ok = match w.next()? {
        "done" => true,
        "failed" => false,
        _ => return None,
    };
    Some((id, ok, w.next().map(str::to_string)))
}

/// Why a set-up that came back with lines ended badly, in words.
pub fn failure_words(lines: &[String], user: &str, address: &str, port: u16) -> String {
    let all = lines.join("\n");
    let has = |x: &str| all.contains(x);
    if has("Permission denied") {
        format!("{user}@{address} didn't take this computer's SSH keys. Add your key to the SSH agent (ssh-add), or paste the command into its console instead.")
    } else if has("Host key verification failed") || has("REMOTE HOST IDENTIFICATION HAS CHANGED") {
        "The machine's host key isn't the one you accepted, so nothing was sent.".into()
    } else if has("sudo: a password is required") || has("sudo: a terminal is required") || has("sudo: no tty") {
        format!("sudo asks {user} for a password, and Lumen never takes one. Sign in as root, or paste the command into its console instead.")
    } else if has("Connection refused") || has("timed out") || has("No route to host") || has("Could not resolve") {
        format!("{address} didn't answer SSH on port {port}.")
    } else if has("did NOT match") || has(": FAILED") {
        "The set-up script that came isn't the one Lumen checked, so nothing ran.".into()
    } else if let Some(l) = lines.iter().rev().find_map(|l| l.split("lumen-server: ").nth(1)) {
        format!("It stopped: {}", setup::redact(l))
    } else if let Some(l) = lines.iter().rev().find(|l| !l.trim().is_empty()) {
        format!("It stopped: {}", setup::redact(l))
    } else {
        "It stopped before it said anything.".into()
    }
}

impl CloudRt {
    pub(crate) fn ssh(&self) -> Arc<dyn ssh::Ssh> {
        self.ssh.clone()
    }
}

impl Engine {
    /// The machine as the provider lists it now: hers, not Lumen's. Refused in words otherwise.
    async fn cloud_found(&self, p: CloudProvider, id: &str) -> ApiResult<(providers::Api, Found)> {
        let api = self.cloud_api(p)?;
        let all = api.everything().await.map_err(|f| fail_error(&f, p))?;
        let Some(f) = all.into_iter().find(|f| f.m.id == id) else {
            return Err(ApiError::not_found(format!("{} has no such machine in this account.", providers::name(p))));
        };
        if f.lumens {
            return Err(ApiError::conflict("Lumen made that one: it sets itself up."));
        }
        Ok((api, f))
    }

    async fn cloud_address(&self, api: &providers::Api, f: &Found, given: Option<&str>) -> ApiResult<String> {
        if let Some(a) = given.map(str::trim).filter(|a| !a.is_empty()) {
            if !ssh::good_address(a) {
                return Err(bad("That isn't an address SSH can be given: a name or an IP address."));
            }
            return Ok(a.to_string());
        }
        if let Some(a) = &f.address {
            return Ok(a.clone());
        }
        if let Some(z) = api.azure() {
            if let Some(a) = z.address_of(&f.m.id).await.map_err(|e| fail_error(&e, CloudProvider::Azure))? {
                return Ok(a);
            }
        }
        Err(bad("It has no public address. Give the address SSH reaches it at, or paste the command instead."))
    }

    /// `cloud.hostKey`: the machine's SSH host key, read before anything is sent to it.
    pub(crate) async fn cloud_host_key(&self, p: CloudHostKeyParams) -> ApiResult<CloudHostKey> {
        let (api, f) = self.cloud_found(p.provider, &p.provider_id).await?;
        let (ways, why) = ways_of(p.provider, &f);
        if !ways.contains(&CloudWay::Ssh) && p.address.is_none() {
            return Err(bad(why.unwrap_or_else(|| "It can't be reached over SSH.".into())));
        }
        if let Some(w) = why {
            return Err(bad(w));
        }
        let address = self.cloud_address(&api, &f, p.address.as_deref()).await?;
        let port = p.port.unwrap_or(22);
        let ssh = self.cloud.ssh();
        let keys = ssh.host_keys(&address, port).await.map_err(|w| unavailable(format!("{address}: {w}.")))?;
        let k = ssh::best(&keys).ok_or_else(|| unavailable(format!("{address} offered no host key.")))?.clone();
        let known = ssh.known(&address, port, &k).await;
        Ok(CloudHostKey { kind: k.kind(), fingerprint: k.fingerprint(), known, address, port })
    }

    /// Where a machine reaches this computer: its relay (turned on if it was off) and its certificate's fingerprint.
    fn cloud_reach(self: &Arc<Self>) -> ApiResult<(LinkRelay, [u8; 32])> {
        let relay = {
            let mut st = self.lock();
            let relay = match (&st.remote.relay.address, &st.remote.relay.host_id) {
                (Some(a), Some(h)) => LinkRelay { address: a.clone(), host_id: h.clone() },
                _ => {
                    return Err(unavailable(
                        "A cloud server reaches your devices through a relay. Lumen's relay comes with Lumen Pro, or set your own in Devices.",
                    ));
                }
            };
            if !st.remote.enabled {
                self.remote_on(&mut st)?;
                st.emit_remote();
            }
            relay
        };
        let (_, fingerprint) = self.tls()?;
        Ok((relay, fingerprint))
    }

    /// `cloud.setUp`: Lumen set up on a machine she already has.
    pub(crate) async fn cloud_set_up(self: &Arc<Self>, p: CloudSetUpParams) -> ApiResult<CloudSetUpReply> {
        let Some((base, keys)) = self.updates.signed_base() else {
            return Err(unavailable("Cloud isn't set up in this build."));
        };
        if self.cloud.lock().held.is_some() {
            return Err(unavailable("Cloud's list can't be read, so nothing is set up until it can."));
        }
        let (api, f) = self.cloud_found(p.provider, &p.provider_id).await?;
        let (ways, why) = ways_of(p.provider, &f);
        if let Some(w) = why {
            return Err(bad(w));
        }
        if !ways.contains(&p.way) && !(p.way == CloudWay::Ssh && p.address.is_some()) {
            return Err(bad(match p.way {
                CloudWay::RunCommand => "Run Command is Azure's alone.",
                _ => "That way isn't open for this machine.",
            }));
        }
        // Lumen already on it: a computer of her set by its name.
        {
            let st = self.lock();
            let want = short(&f.m.name);
            if st.set.view.computers().any(|m| short(&m.member.name) == want) {
                return Err(ApiError::conflict(format!("Lumen is already on {}: it's one of your computers.", f.m.name)));
            }
        }
        if let Some(r) = self.cloud.lock().recs.iter().find(|r| {
            r.server.provider == p.provider && r.provider_id.as_deref() == Some(p.provider_id.as_str())
        }) {
            if r.server.stage == CloudStage::Joined {
                return Err(ApiError::conflict(format!("Lumen is already on {}.", r.server.name)));
            }
            if r.server.busy.is_some() || (r.server.stage == CloudStage::SettingUp && r.server.way != Some(CloudWay::Command)) {
                return Err(ApiError::conflict("Lumen is being set up on it now."));
            }
        }
        // SSH: the address and the key she accepted, both before anything is made.
        let ssh_to = if p.way == CloudWay::Ssh {
            let user = p.user.clone().unwrap_or_else(|| "root".into());
            if !ssh::good_user(&user) {
                return Err(bad("That isn't a user name SSH can be given."));
            }
            let Some(accepted) = p.host_key.clone() else {
                return Err(bad("Read its host key first (cloud.hostKey), and accept it."));
            };
            let address = self.cloud_address(&api, &f, p.address.as_deref()).await?;
            Some((user, address, p.port.unwrap_or(22), accepted))
        } else {
            None
        };
        let (relay, fingerprint) = self.cloud_reach()?;
        let offered = setup::site_offers(&base, &keys, EXISTING_MIN)
            .await
            .map_err(|why| unavailable(format!("Nothing was run: {why}.")))?;
        let code = crate::remote::new_code();
        let now = self.clock.now();
        let life = if p.way == CloudWay::Command { CODE_DAY_MS } else { CODE_LIFE_MS };
        let name: String = f.m.name.chars().take(64).collect();
        let g = given(&name, &fingerprint, &relay, &code, &offered.pins.engine.sha256);
        let run = match (&ssh_to, p.way) {
            (Some((u, ..)), _) if u != "root" => Run::Sudo,
            (Some(_), _) => Run::Root,
            _ => Run::Paste(&g),
        };
        let line = command(&base, &offered.pins.script_sha256, run).map_err(unavailable)?;
        let server = CloudServer {
            id: crate::util::new_id("c"),
            provider: p.provider,
            name: name.clone(),
            size: CloudSize {
                id: f.m.size.clone().unwrap_or_default(),
                cpus: f.cpus.unwrap_or(0),
                memory_gb: f.memory_gb.unwrap_or(0.0),
                disk_gb: 0,
                monthly: f.monthly.clone(),
                places: vec![],
                suggested: false,
            },
            place: CloudPlace { id: f.m.place.clone().unwrap_or_default(), name: f.m.place.clone().unwrap_or_default() },
            asked_at: now,
            running_at: Some(now),
            joined_at: None,
            stage: CloudStage::SettingUp,
            power: f.m.power,
            member: None,
            machine_id: None,
            problem: None,
            busy: None,
            setup: (p.way != CloudWay::Command).then(|| {
                let mut s = setup::fresh(now);
                s.script = Some(offered.script);
                s.engine_build = Some(offered.engine_build);
                s
            }),
            existing: true,
            way: Some(p.way),
        };
        {
            let mut c = self.cloud.lock();
            // A new command voids the one before it: one record for each machine.
            c.recs.retain(|r| !(r.server.provider == p.provider && r.provider_id.as_deref() == Some(p.provider_id.as_str())));
            c.machines.retain(|m| !(m.provider == p.provider && m.provider_id == p.provider_id));
            c.recs.push(Rec {
                server: server.clone(),
                provider_id: Some(p.provider_id.clone()),
                code_hash: Some(hash_hex(&code)),
                code_until: Some(now + life),
                answer_lost: false,
                report_hash: None,
            });
            self.cloud_save(&c);
        }
        self.cloud_emit();
        let id = server.id.clone();
        match (p.way, ssh_to) {
            (CloudWay::Ssh, Some((user, address, port, accepted))) => {
                let e = self.clone();
                let line = line.clone();
                tokio::spawn(async move { e.cloud_over_ssh(&id, user, address, port, accepted, line, g).await });
            }
            (CloudWay::RunCommand, _) => {
                let e = self.clone();
                let line = line.clone();
                let vm = p.provider_id.clone();
                tokio::spawn(async move {
                    let got = match api.azure() {
                        Some(z) => z.run_command(&vm, &line).await.map_err(|f| f.words(CloudProvider::Azure)),
                        None => Err("Run Command is Azure's alone.".into()),
                    };
                    match got {
                        Ok(out) => {
                            let lines: Vec<String> = out.lines().map(str::to_string).collect();
                            for l in &lines {
                                e.cloud_line(&id, l);
                            }
                            if lines.iter().any(|l| l.contains("lumen-server: ") || l.contains("lumen-step: ") && l.contains(" failed")) {
                                let words = failure_words(&lines, "root", "", 0);
                                e.cloud_failed(&id, words);
                            }
                        }
                        Err(w) => e.cloud_failed(&id, format!("Azure's Run Command didn't run it: {w}")),
                    }
                });
            }
            _ => {}
        }
        self.cloud_watch(&server.id);
        let until = (p.way == CloudWay::Command).then_some(now + life);
        Ok(CloudSetUpReply { server, command: (p.way == CloudWay::Command).then_some(line), until })
    }

    #[allow(clippy::too_many_arguments)]
    async fn cloud_over_ssh(
        self: Arc<Self>,
        id: &str,
        user: String,
        address: String,
        port: u16,
        accepted: String,
        line: String,
        g: String,
    ) {
        let ssh = self.cloud.ssh();
        // The key is read again and must be the one she accepted: nothing is sent to another.
        let keys = match ssh.host_keys(&address, port).await {
            Ok(k) => k,
            Err(w) => return self.cloud_failed(id, format!("{address}: {w}. Nothing was sent.")),
        };
        let Some(key) = keys.iter().find(|k| k.fingerprint() == accepted).cloned() else {
            return self.cloud_failed(id, "The machine's host key isn't the one you accepted, so nothing was sent.".into());
        };
        let t = ssh::Target { address: address.clone(), port, user: user.clone(), key };
        let said: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
        let (e, s2, id2) = (self.clone(), said.clone(), id.to_string());
        let on_line = Box::new(move |l: String| {
            s2.lock().unwrap_or_else(|p| p.into_inner()).push(l.clone());
            e.cloud_line(&id2, &l);
        });
        let ended = ssh.run(&t, &line, &format!("{g}\n"), on_line).await;
        let lines = said.lock().unwrap_or_else(|p| p.into_inner()).clone();
        match ended {
            Ok(0) => {}
            Ok(_) => self.cloud_failed(id, failure_words(&lines, &user, &address, port)),
            Err(w) => self.cloud_failed(id, format!("SSH didn't run: {w}.")),
        }
    }

    /// A line the set-up said: kept (redacted) in the record's log, a step when it names one.
    pub(crate) fn cloud_line(&self, id: &str, line: &str) {
        let now = self.clock.now();
        let kept = setup::redact(line);
        let step = step_of(line);
        if kept.is_empty() && step.is_none() {
            return;
        }
        self.cloud_change(id, |r| {
            let s = r.server.setup.get_or_insert_with(|| setup::fresh(now));
            if !kept.is_empty() {
                s.log.push(kept.clone());
                if s.log.len() > setup::LOG_LINES {
                    s.log.remove(0);
                }
            }
            s.heard_at = Some(now);
            match step {
                Some((sid, true, _)) if !matches!(sid, CloudStepId::Joined | CloudStepId::Ready) => setup::done(s, sid, now),
                Some((sid, false, why)) => {
                    setup::failed(s, sid, now, why.map(|w| setup::redact(&w)).unwrap_or_else(|| "it stopped there".into()))
                }
                _ => {}
            }
        });
    }

    /// The set-up of an existing machine ended badly: in words, and its code spent.
    pub(crate) fn cloud_failed(&self, id: &str, words: String) {
        let now = self.clock.now();
        self.cloud_change(id, |r| {
            if r.server.stage != CloudStage::SettingUp {
                return;
            }
            r.server.stage = CloudStage::Failed;
            r.server.problem = Some(words);
            r.code_hash = None;
            if let Some(s) = r.server.setup.as_mut()
                && let Some(cur) = setup::current(s).map(|x| x.id)
                && setup::current(s).is_some_and(|x| x.state != CloudStepState::Failed)
            {
                setup::failed(s, cur, now, "it stopped there".into());
            }
        });
    }
}

trait FromStrOpt: Sized {
    fn from_str_opt(s: &str) -> Option<Self>;
}

impl FromStrOpt for CloudStepId {
    fn from_str_opt(s: &str) -> Option<Self> {
        setup::ORDER.into_iter().find(|x| x.as_str() == s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_checks_the_script_and_gives_the_code_on_standard_input() {
        let sha = "a".repeat(64);
        let paste = command("https://lumen.nnx.fyi/", &sha, Run::Paste("eyJ2IjoxfQ")).unwrap();
        assert_eq!(
            paste,
            format!(
                "sh -c 'f=$(mktemp) && curl -fsSLo \"$f\" \"https://lumen.nnx.fyi/cloud/lumen-server.sh\" && echo \"{sha}  $f\" | sha256sum -c --quiet - && echo eyJ2IjoxfQ | $([ \"$(id -u)\" = 0 ] || echo sudo) sh \"$f\" --existing -; r=$?; rm -f \"$f\"; exit $r'"
            )
        );
        let root = command("https://lumen.nnx.fyi", &sha, Run::Root).unwrap();
        assert!(root.starts_with("sh -c 'f=$(mktemp)") && root.contains(" sh \"$f\" --existing -;") && !root.contains("sudo"));
        let sudo = command("https://lumen.nnx.fyi", &sha, Run::Sudo).unwrap();
        assert!(sudo.contains("sudo -n sh \"$f\" --existing -"));
        // Nothing a shell would read from the base or the given line.
        assert!(command("https://x.example/$(reboot)", &sha, Run::Root).is_err());
        assert!(command("https://x.example", &sha, Run::Paste("a;b")).is_err());
        assert!(command("ftp://x.example", &sha, Run::Root).is_err());
        assert!(command("https://x.example", "nope", Run::Root).is_err());
    }

    #[test]
    fn steps_and_failures_in_words() {
        assert_eq!(step_of("lumen-step: downloaded done"), Some((CloudStepId::Downloaded, true, None)));
        assert_eq!(
            step_of("x lumen-step: checked failed the list names another engine"),
            Some((CloudStepId::Checked, false, Some("the list names another engine".into())))
        );
        assert_eq!(step_of("lumen-step: nonsense done"), None);
        let w = |l: &str| failure_words(&[l.to_string()], "sam", "203.0.113.7", 22);
        assert!(w("sam@203.0.113.7: Permission denied (publickey).").contains("SSH agent"));
        assert!(w("sudo: a password is required").contains("never takes one"));
        assert!(w("ssh: connect to host 203.0.113.7 port 22: Connection refused").contains("didn't answer SSH"));
        assert!(w("sha256sum: WARNING: 1 computed checksum did NOT match").contains("isn't the one Lumen checked"));
        assert_eq!(w("lumen-server: Lumen sets up x86 machines only, and this one is aarch64"), "It stopped: Lumen sets up x86 machines only, and this one is aarch64");
    }

    #[test]
    fn the_given_line_reads_back() {
        let relay = LinkRelay { address: "relay.example".into(), host_id: "h".repeat(32) };
        let g = given("web-1", &[7; 32], &relay, "ABCDEFGHIJKLMNOPQRSTUVWXYZ", &"b".repeat(64));
        assert!(g.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
        let back: serde_json::Value = serde_json::from_slice(&link::b64url_decode(&g).unwrap()).unwrap();
        assert_eq!(back["name"], "web-1");
        assert_eq!(back["code"], "ABCDEFGHIJKLMNOPQRSTUVWXYZ");
        assert_eq!(back["engine"], "b".repeat(64));
        assert_eq!(back["relay"]["hostId"], "h".repeat(32));
    }

    #[test]
    fn a_member_by_the_same_name_is_lumen_on_it() {
        let mut ms = vec![CloudMachine {
            provider: CloudProvider::Hetzner,
            provider_id: "1".into(),
            name: "Web-1".into(),
            place: None,
            size: None,
            cpus: None,
            memory_gb: None,
            monthly: None,
            power: None,
            os: None,
            system: None,
            address: None,
            created_at: None,
            member: None,
            ways: vec![CloudWay::Command],
            why: None,
            console: None,
        }];
        match_members(&mut ms, &[("m1".into(), "db-1".into())]);
        assert!(ms[0].member.is_none());
        match_members(&mut ms, &[("m2".into(), "web-1.example.com".into())]);
        assert_eq!(ms[0].member.as_deref(), Some("m2"));
        assert!(ms[0].ways.is_empty());
    }
}
