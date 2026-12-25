//! Seeing a new server set itself up (CLOUD.md, "Seeing it set itself up").
//!
//! The machine's start-up (`Next/cloud/start.sh`, in the user data the app gives, so no published file is needed for
//! it) runs a small reporter (`Next/cloud/report.py`) beside the set-up. It reaches this computer the way the join
//! does: through the relay, inside TLS pinned to this computer's certificate (the fingerprint the user data carries),
//! on the link path, so the relay sees sizes and times only. Each report is `{t: "cloud-report", key, steps, log}`:
//! `key` is the SHA-256 of a label and the join code (the code itself never travels for it), of which this computer
//! keeps only the SHA-256 again. A report only changes what the card shows; it can't join, pair or run anything.
//!
//! Her computer times each step from when the one before it ended; past its limit the step is late and the card says
//! what is wrong in words, with Try again and Delete. What the machine says is cut short and has anything that could
//! be a secret taken out before it is kept.

use lumen_proto::*;
use serde_json::Value;

/// The label of the report key: `SHA-256("lumen-next-cloud-report/v1\n" ‖ code)`.
const REPORT_LABEL: &[u8] = b"lumen-next-cloud-report/v1\n";
/// Lines of the set-up log kept, and how long each may be.
pub const LOG_LINES: usize = 60;
const LINE_MOST: usize = 300;

/// Each step's time limit in seconds, from when the step before it ended (the first from when the provider said the
/// machine runs). A real DigitalOcean machine boots and starts cloud-init in about a minute; the downloads are 15 KB
/// and 18 MB.
pub fn limit(id: CloudStepId) -> u32 {
    match id {
        CloudStepId::Downloaded => 8 * 60,
        CloudStepId::Checked => 2 * 60,
        CloudStepId::Installed => 6 * 60,
        CloudStepId::Started => 2 * 60,
        CloudStepId::Joined => 10 * 60,
        CloudStepId::Ready => 3 * 60,
        CloudStepId::Unknown => 60,
    }
}

pub const ORDER: [CloudStepId; 6] = [
    CloudStepId::Downloaded,
    CloudStepId::Checked,
    CloudStepId::Installed,
    CloudStepId::Started,
    CloudStepId::Joined,
    CloudStepId::Ready,
];

fn sha256(b: &[u8]) -> [u8; 32] {
    crate::remote::sha256(b)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The key a machine reports with, from its join code.
pub fn report_key(code: &str) -> [u8; 32] {
    let mut m = REPORT_LABEL.to_vec();
    m.extend_from_slice(code.trim().to_ascii_uppercase().as_bytes());
    sha256(&m)
}

/// What this computer keeps of the report key: its SHA-256, hex.
pub fn report_hash(code: &str) -> String {
    hex(&sha256(&report_key(code)))
}

/// The hash of a report key as given (base64url), when it is one.
pub fn hash_of_given(given: &str) -> Option<String> {
    let k = lumen_proto::link::b64url_decode(given).filter(|k| k.len() == 32)?;
    Some(hex(&sha256(&k)))
}

/// Every step waiting: a server asked for, which the provider hasn't started yet.
pub fn waiting() -> CloudSetup {
    let steps: Vec<CloudStep> = ORDER
        .iter()
        .map(|id| CloudStep { id: *id, state: CloudStepState::Waiting, started_at: None, ended_at: None, limit_secs: limit(*id), why: None })
        .collect();
    CloudSetup { steps, log: vec![], heard_at: None, script: None, engine_build: None }
}

/// The provider says it runs: the first step begins (once).
pub fn begin(s: &mut CloudSetup, now: Time) {
    if s.steps.iter().all(|x| x.state == CloudStepState::Waiting) {
        s.steps[0].state = CloudStepState::Working;
        s.steps[0].started_at = Some(now);
    }
}

pub fn fresh(now: Time) -> CloudSetup {
    let mut s = waiting();
    begin(&mut s, now);
    s
}

/// A line of the machine's log as it may be kept: printable, short, and with anything that could be a code, key,
/// token or signature taken out (a run of 20 or more letters and digits with nothing between them, which no word of
/// the log is: a join code, a key, a hash or a signature always is).
pub fn redact(line: &str) -> String {
    let mut out = String::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        if run.chars().count() >= 20 {
            out.push('…');
        } else {
            out.push_str(run);
        }
        run.clear();
    };
    for c in line.chars() {
        if c.is_ascii_alphanumeric() {
            run.push(c);
        } else {
            flush(&mut run, &mut out);
            if !c.is_control() {
                out.push(c);
            }
        }
    }
    flush(&mut run, &mut out);
    let out = out.trim().to_string();
    if out.chars().count() > LINE_MOST { format!("{}…", out.chars().take(LINE_MOST).collect::<String>()) } else { out }
}

fn step_mut(s: &mut CloudSetup, id: CloudStepId) -> Option<&mut CloudStep> {
    s.steps.iter_mut().find(|x| x.id == id)
}

/// A step done at `at`; the next one begins then.
pub fn done(s: &mut CloudSetup, id: CloudStepId, at: Time) {
    let Some(i) = s.steps.iter().position(|x| x.id == id) else { return };
    // Steps before it are done too (a report may skip one: a script that says only the end).
    for j in 0..=i {
        let st = &mut s.steps[j];
        if st.state != CloudStepState::Done {
            st.state = CloudStepState::Done;
            st.started_at.get_or_insert(at);
            st.ended_at = Some(at.max(st.started_at.unwrap_or(at)));
            st.why = None;
        }
    }
    if let Some(next) = s.steps.get_mut(i + 1)
        && next.state == CloudStepState::Waiting
    {
        next.state = CloudStepState::Working;
        next.started_at = Some(at);
    }
}

pub fn failed(s: &mut CloudSetup, id: CloudStepId, at: Time, why: String) {
    if let Some(st) = step_mut(s, id) {
        st.state = CloudStepState::Failed;
        st.started_at.get_or_insert(at);
        st.ended_at = Some(at);
        st.why = Some(why);
    }
}

/// The step on its way now (working, late or failed), if any.
pub fn current(s: &CloudSetup) -> Option<&CloudStep> {
    s.steps.iter().find(|x| x.state != CloudStepState::Done)
}

/// Takes a report into the setup. Steps are given as `{"<step>": {"state": "done"|"failed", "ago": <seconds>,
/// "why"?: "<words>"}}`, `ago` counted on the machine's own clock back from when it sent, so neither clock need be
/// right. Returns the words of a failure the machine reported, if any.
pub fn take(s: &mut CloudSetup, v: &Value, now: Time) -> Option<String> {
    s.heard_at = Some(now);
    if let Some(n) = v.get("script").and_then(Value::as_u64) {
        s.script = Some(n.min(1_000_000) as u32);
    }
    if let Some(n) = v.get("engine").and_then(Value::as_u64) {
        s.engine_build = Some(n);
    }
    if let Some(lines) = v.get("log").and_then(Value::as_array) {
        let mut log: Vec<String> =
            lines.iter().filter_map(Value::as_str).map(redact).filter(|l| !l.is_empty()).collect();
        if log.len() > LOG_LINES {
            log.drain(..log.len() - LOG_LINES);
        }
        s.log = log;
    }
    let mut failure = None;
    let Some(steps) = v.get("steps").and_then(Value::as_object) else { return None };
    for id in ORDER {
        let Some(r) = steps.get(id.as_str()) else { continue };
        // Joined and ready are this computer's own to say; the machine may only say its join was refused.
        let state = r.get("state").and_then(Value::as_str);
        if id == CloudStepId::Ready || (id == CloudStepId::Joined && state != Some("failed")) {
            continue;
        }
        let ago = r.get("ago").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 86_400.0);
        let at = (now - (ago * 1000.0) as i64).max(0);
        match state {
            Some("done") => {
                if step_mut(s, id).is_some_and(|x| x.state != CloudStepState::Done) {
                    done(s, id, at);
                }
            }
            Some("failed") => {
                let why = r.get("why").and_then(Value::as_str).map(redact).filter(|w| !w.is_empty());
                let why = why.unwrap_or_else(|| "it stopped there".into());
                failed(s, id, at, why.clone());
                failure = Some(format!("It stopped at “{}”: {why}", words(id)));
            }
            _ => {}
        }
    }
    failure
}

/// A step's name as the problem's words say it.
pub fn words(id: CloudStepId) -> &'static str {
    match id {
        CloudStepId::Downloaded => "Downloaded",
        CloudStepId::Checked => "Checked",
        CloudStepId::Installed => "Installed",
        CloudStepId::Started => "Started",
        CloudStepId::Joined => "Joined your devices",
        CloudStepId::Ready => "Ready",
        CloudStepId::Unknown => "a step",
    }
}

/// Why this computer is not where a new server looks for it, in words, from its own host connection to its relay:
/// `None` when it is online there. The server's join and its reports both go to this computer through that relay
/// (`/v1/device/<host id>`), so while it is anything else the server can't say a word or join (R16-CLOUD.md).
pub fn relay_away(relay: Option<&lumen_proto::RelayState>) -> Option<String> {
    use lumen_proto::{RelayProblem as P, RelayReach as R};
    let r = relay?;
    let why = match (r.reach, r.problem) {
        (R::Online, _) => return None,
        (R::Off, _) => "its remote listener is off".to_string(),
        (R::Connecting, _) => "it is still connecting to its relay".to_string(),
        (R::Waiting, Some(P::Refused)) if r.lumen => {
            "Lumen's relay turned it away, as it does a computer whose account doesn't include the relay".to_string()
        }
        (R::Waiting, Some(P::Refused)) => "its relay turned it away".to_string(),
        (R::Waiting, Some(P::Full)) => "its relay is full".to_string(),
        (R::Waiting, Some(P::Replaced)) => "another copy of this computer took its place at the relay".to_string(),
        (R::Waiting, Some(P::NotARelay)) => "what answers at its relay's address isn't a relay".to_string(),
        (R::Waiting, _) => "it can't reach its relay".to_string(),
        (R::Unknown, _) => "its relay connection is in a state this build doesn't know".to_string(),
    };
    Some(format!("This computer isn't on its relay now: {why}. A new server reaches your devices only through it."))
}

/// What is wrong when a step is past its limit, in words she can act on. `away`: `relay_away`'s words, when this
/// computer isn't on its relay.
fn late_words(s: &CloudSetup, id: CloudStepId, provider: &str, away: Option<&str>, path: &Path, now: Time) -> String {
    let w = late_step_words(s, id, provider, path, now);
    match (id, away) {
        (CloudStepId::Downloaded | CloudStepId::Joined, Some(a)) => format!("{w} {a}"),
        _ => w,
    }
}

/// The way a new server's reports come, for a late step's words: this computer's relay and what came through it.
pub(crate) struct Path<'a> {
    /// The relay's address as Settings → Devices writes it.
    pub(crate) relay: Option<&'a str>,
    /// When the provider said the machine runs.
    pub(crate) since: Time,
    pub(crate) seen: &'a super::RelaySeen,
}

impl Path<'_> {
    /// What this computer saw come through its relay since the machine started, for a server never heard from.
    fn came(&self, now: Time) -> String {
        let ago = |t: Time| match (now - t) / 60_000 {
            0 => "less than a minute ago".to_string(),
            1 => "a minute ago".to_string(),
            m => format!("{m} minutes ago"),
        };
        match (&self.seen.broke, self.seen.last) {
            (Some((t, how)), _) if *t >= self.since => {
                format!(" A connection came through the relay {} and broke before it said anything ({how}).", ago(*t))
            }
            (_, Some(t)) if t >= self.since => String::new(),
            _ => " Nothing at all has come to this computer through the relay since then.".to_string(),
        }
    }
}

fn late_step_words(s: &CloudSetup, id: CloudStepId, provider: &str, path: &Path, now: Time) -> String {
    let last = s.log.last().map(|l| format!(" Its last word: “{l}”")).unwrap_or_default();
    let mins = |id| limit(id) / 60;
    match id {
        // The reporter starts before anything is downloaded and says something at least once a minute, so silence is
        // the way to this computer, never lumen.nnx.fyi (R18-CLOUD.md).
        CloudStepId::Downloaded if s.heard_at.is_none() => format!(
            "Stuck before its first report: nothing from it has reached this computer in {} minutes since {provider} \
             started it. A new server reports before it downloads anything, so it either can't reach your relay ({}) or \
             couldn't start its set-up.{}",
            mins(id),
            path.relay.unwrap_or("none set"),
            path.came(now),
        ),
        CloudStepId::Downloaded => format!("Downloading Lumen's set-up has taken over {} minutes.{last}", mins(id)),
        CloudStepId::Checked => format!("Checking what it downloaded has taken over {} minutes.{last}", mins(id)),
        CloudStepId::Installed => format!("Installing has taken over {} minutes.{last}", mins(id)),
        CloudStepId::Started => format!("Lumen's engine hasn't started there in {} minutes.{last}", mins(id)),
        CloudStepId::Joined => format!(
            "It has been trying to join your devices for {} minutes.{last}",
            mins(id)
        ),
        CloudStepId::Ready => "It joined your devices, but this computer can't reach it.".into(),
        CloudStepId::Unknown => "A step is late.".into(),
    }
}

/// Marks the step on its way late when it is past its limit; returns the problem's words for it then, and when the
/// next look is due (ms, her clock) while one is on its way.
pub(crate) fn timing(
    s: &mut CloudSetup,
    now: Time,
    provider: &str,
    away: Option<&str>,
    path: &Path,
) -> (Option<String>, Option<Time>) {
    let words = {
        let Some(cur) = current(s) else { return (None, None) };
        if matches!(cur.state, CloudStepState::Failed | CloudStepState::Waiting) {
            return (None, None);
        }
        let started = cur.started_at.unwrap_or(now);
        let due = started + cur.limit_secs as i64 * 1000;
        if now < due {
            return (None, Some(due));
        }
        if cur.state == CloudStepState::Late {
            return (None, None);
        }
        (cur.id, late_words(s, cur.id, provider, away, path, now))
    };
    if let Some(st) = step_mut(s, words.0) {
        st.state = CloudStepState::Late;
        st.why = Some(words.1.clone());
    }
    (Some(words.1), None)
}

// ---------------------------------------------------------------------------------------------------------------
// Before a machine is asked for: what Lumen's site offers a new server, checked here (nothing billed yet)

/// What a new server will run, as the site offers it now.
pub struct Offered {
    pub script: u32,
    pub engine_build: u64,
    /// What this app checked with every key it has (docs/CRYPTO.md, "Releases"), handed to the machine in
    /// `setup.json` so it runs exactly that: a new machine's own Python and OpenSSL can check Ed25519 only.
    pub pins: Pins,
}

/// The set-up script's SHA-256 and the engine (as the release list named it), both checked here with all three
/// signatures. `start.sh` refuses a script with another SHA-256; `lumen-server.sh --cloud` (version 3 on) takes this
/// engine and no other.
#[derive(Debug, Clone, PartialEq)]
pub struct Pins {
    pub script_sha256: String,
    pub engine: lumen_update::release::Artifact,
    pub engine_build: u64,
}

/// The engine build the site must list for Cloud's servers at least: build 1 (the first published) sets up and joins
/// this build's computers (R16-CLOUD.md, the real runs).
pub const ENGINE_MIN: u64 = 1;
/// The platform a new server is: every size offered is x86.
pub const MACHINE_PLATFORM: &str = "linux-x86_64";

pub fn setup_version(body: &[u8]) -> Option<u32> {
    let text = std::str::from_utf8(body).ok()?;
    text.lines().find_map(|l| l.strip_prefix("LUMEN_CLOUD_SETUP_VERSION=")).and_then(|v| v.trim().parse().ok())
}

/// The words the set-up script's signatures are over: Cloud's own label, its SHA-256 and version.
pub fn setup_words(body: &[u8], version: u32) -> String {
    format!("lumen-next-cloud-setup/v1\n{}\n{version}\n", hex(&sha256(body)))
}

/// The FIPS 204/205 context of the set-up script's post-quantum signatures.
pub const SETUP_CONTEXT: &[u8] = b"lumen-next-cloud-setup/v1";

/// The set-up script's signatures as this app checks them: Ed25519 (`lumen-server.sh.sig`, what `start.sh` also
/// checks) and, when this build has post-quantum keys, `pq_sig` (`lumen-server.sh.pq.sig`) too.
pub fn setup_signed(keys: &lumen_update::Keys, body: &[u8], version: u32, sig: &str, pq_sig: Option<&str>) -> bool {
    lumen_update::key::verify_words(keys, setup_words(body, version).as_bytes(), SETUP_CONTEXT, sig, pq_sig)
}

/// Reads what the site offers a new server, as the machine will: the signed set-up script (at or above `min`) and a
/// signed release list with a stable engine for the machine's platform, whose own signatures check out. Words for her
/// when it doesn't.
pub async fn site_offers(base: &str, keys: &lumen_update::Keys, min: u32) -> Result<Offered, String> {
    use lumen_update::{fetch, release};
    let base = base.trim_end_matches('/');
    let reach = |e: fetch::FetchError| format!("Lumen's site can't be reached from this computer ({e}), and a new server sets itself up from it");
    let script_url = format!("{base}/cloud/lumen-server.sh");
    let script = fetch::get(&script_url, 256 * 1024).await.map_err(reach)?;
    let sig = fetch::get(&format!("{script_url}.sig"), 1024).await.map_err(reach)?;
    let pq = crate::update::pq_sig_for(&script_url, keys).await;
    let version = setup_version(&script).ok_or("the set-up script on Lumen's site names no version")?;
    if !setup_signed(keys, &script, version, &String::from_utf8_lossy(&sig), pq.as_deref()) {
        return Err("the set-up script on Lumen's site isn't signed by every key this app knows, so a server would refuse it".into());
    }
    if version < min {
        return Err(format!("the set-up script on Lumen's site is version {version}, older than this app takes ({min})"));
    }
    let m = crate::update::read_list(base, keys).await.map_err(|e| match e {
        crate::update::ListFail::Fetch(e) => reach(e),
        crate::update::ListFail::Refused(e) => {
            format!("Lumen's release list doesn't check out ({e}), so a server would refuse it")
        }
    })?;
    let stable = m.stable.as_ref().ok_or("Lumen's site lists no released engine yet")?;
    let Some(engine) = stable.engine.get(MACHINE_PLATFORM) else {
        return Err(format!("Lumen's site has no engine for a Linux server ({MACHINE_PLATFORM}) in build {}", stable.build));
    };
    if stable.build < ENGINE_MIN {
        return Err(format!("the engine on Lumen's site is build {}, older than a server needs ({ENGINE_MIN})", stable.build));
    }
    // The engine's own signatures, over the digest the list names: the machine checks its download against that digest.
    let digest: Option<[u8; 32]> = unhex32(&engine.sha256);
    let engine_url =
        release::resolve(base, &engine.url).ok_or("Lumen's release list names the engine at a strange place")?;
    let epq = crate::update::pq_sig_for(&engine_url, keys).await;
    if !digest.is_some_and(|d| engine.signed(keys, &d, MACHINE_PLATFORM, stable.build, epq.as_deref())) {
        return Err(format!(
            "the engine on Lumen's site (build {}) isn't signed by every key this app knows, so a server would refuse it",
            stable.build
        ));
    }
    Ok(Offered {
        script: version,
        engine_build: stable.build,
        pins: Pins { script_sha256: hex(&sha256(&script)), engine: engine.clone(), engine_build: stable.build },
    })
}

fn unhex32(h: &str) -> Option<[u8; 32]> {
    if h.len() != 64 {
        return None;
    }
    let v: Option<Vec<u8>> = (0..32).map(|i| u8::from_str_radix(h.get(2 * i..2 * i + 2)?, 16).ok()).collect();
    v?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOTHING: super::super::RelaySeen = super::super::RelaySeen { last: None, broke: None };

    fn way(since: Time) -> Path<'static> {
        Path { relay: Some("relay.example"), since, seen: &NOTHING }
    }

    #[test]
    fn a_report_key_is_never_the_code_and_only_its_hash_is_kept() {
        let code = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
        let k = report_key(code);
        assert_ne!(&k[..26], code.as_bytes());
        let given = lumen_proto::link::b64url_encode(&k);
        assert_eq!(hash_of_given(&given).unwrap(), report_hash(code));
        assert_eq!(report_hash("abcdefghijklmnopqrstuvwxyz"), report_hash(code), "the code is read as typed");
        assert!(hash_of_given("short").is_none());
    }

    #[test]
    fn anything_that_could_be_a_secret_is_taken_out_of_the_log() {
        assert_eq!(redact("lumen-cloud: running the set-up"), "lumen-cloud: running the set-up");
        assert_eq!(redact("code ABCDEFGHIJKLMNOPQRSTUVWXYZ here"), "code … here");
        assert_eq!(redact("key d3135bfe33614aa6:d3135bfe33614aa6ea2f9492bc32b96f00a68b699d009ab7b10b64f3339b4841"), "key d3135bfe33614aa6:…");
        assert_eq!(redact("tab\there\u{7}"), "tabhere");
        assert!(redact(&"word ".repeat(200)).chars().count() <= LINE_MOST + 1);
        let keep = "lumen-server: GET https://lumen.nnx.fyi/next/engine/1/lumen-engine-linux-x86_64 (18170616 bytes)";
        assert_eq!(redact(keep), keep);
    }

    #[test]
    fn a_late_step_says_when_this_computer_isnt_on_its_relay() {
        use lumen_proto::{RelayProblem, RelayReach, RelayState};
        let r = |reach, problem, lumen| RelayState {
            address: "relay.example".into(),
            host_id: "h".into(),
            reach,
            problem,
            retry_at: None,
            lumen,
        };
        assert_eq!(relay_away(None), None);
        assert_eq!(relay_away(Some(&r(RelayReach::Online, None, true))), None);
        let refused = relay_away(Some(&r(RelayReach::Waiting, Some(RelayProblem::Refused), true))).unwrap();
        assert!(refused.contains("Lumen's relay turned it away"), "{refused}");
        let own = relay_away(Some(&r(RelayReach::Waiting, Some(RelayProblem::Refused), false))).unwrap();
        assert!(own.contains("its relay turned it away") && !own.contains("Lumen's"), "{own}");
        assert!(relay_away(Some(&r(RelayReach::Off, None, true))).unwrap().contains("listener is off"));
        // Said on the steps that wait on the relay (nothing heard; joining), not on the machine's own work.
        let t0 = 1_000_000;
        let mut s = fresh(t0);
        let (w, _) = timing(&mut s, t0 + 9 * 60 * 1000, "DigitalOcean", Some(&refused), &way(t0));
        let w = w.unwrap();
        assert!(w.contains("Stuck before its first report") && w.contains("turned it away"), "{w}");
        let mut s = fresh(t0);
        done(&mut s, CloudStepId::Downloaded, t0 + 1000);
        let (w, _) = timing(&mut s, t0 + 60 * 60 * 1000, "DigitalOcean", Some(&refused), &way(t0));
        assert!(!w.unwrap().contains("turned it away"));
    }

    #[test]
    fn steps_follow_the_reports_and_go_late_by_their_limits() {
        let t0 = 1_000_000;
        let mut s = fresh(t0);
        assert_eq!(current(&s).unwrap().id, CloudStepId::Downloaded);
        // Nothing heard for 8 minutes: late, in words that say so.
        let (w, due) = timing(&mut s, t0 + 1000, "DigitalOcean", None, &way(t0));
        assert!(w.is_none() && due == Some(t0 + 8 * 60 * 1000));
        let (w, _) = timing(&mut s, t0 + 8 * 60 * 1000, "DigitalOcean", None, &way(t0));
        let w = w.unwrap();
        assert!(w.contains("nothing from it has reached this computer in 8 minutes since DigitalOcean started it"), "{w}");
        assert!(w.contains("can't reach your relay (relay.example)") && w.contains("Nothing at all has come"), "{w}");
        assert_eq!(s.steps[0].state, CloudStepState::Late);
        // A late step that then gets done moves on.
        let r = json!({ "script": 2, "engine": 5, "steps": { "downloaded": { "state": "done", "ago": 2 },
            "checked": { "state": "done", "ago": 1 } }, "log": ["lumen-cloud: the set-up script (version 2) is signed"] });
        let now = t0 + 9 * 60 * 1000;
        assert!(take(&mut s, &r, now).is_none());
        assert_eq!(s.steps[0].state, CloudStepState::Done);
        assert_eq!(s.steps[1].ended_at, Some(now - 1000));
        assert_eq!(current(&s).unwrap().id, CloudStepId::Installed);
        assert_eq!(current(&s).unwrap().started_at, Some(now - 1000));
        assert_eq!((s.script, s.engine_build), (Some(2), Some(5)));
        // A failure the machine says is kept with its words.
        let r = json!({ "steps": { "installed": { "state": "failed", "ago": 0, "why": "the engine could not be installed" } } });
        let f = take(&mut s, &r, now + 5000).unwrap();
        assert!(f.contains("Installed") && f.contains("could not be installed"), "{f}");
        assert_eq!(timing(&mut s, now + 3_600_000, "Hetzner", None, &way(now)), (None, None), "a failed step isn't timed");
        // Joined and ready are never the machine's to say.
        let mut s = fresh(t0);
        take(&mut s, &json!({ "steps": { "joined": { "state": "done" }, "ready": { "state": "done" } } }), t0);
        assert!(s.steps.iter().all(|x| x.state != CloudStepState::Done));
    }

    #[test]
    fn a_server_never_heard_from_is_told_by_what_came_through_the_relay() {
        let t0 = 10_000_000;
        let late = |seen: &super::super::RelaySeen| {
            let mut s = fresh(t0);
            let p = Path { relay: Some("relay-next.example"), since: t0, seen };
            timing(&mut s, t0 + 9 * 60 * 1000, "Hetzner", None, &p).0.unwrap()
        };
        // A phone's connection before the machine started counts for nothing.
        let w = late(&super::super::RelaySeen { last: Some(t0 - 1), broke: Some((t0 - 1, "TLS".into())) });
        assert!(w.contains("Nothing at all has come"), "{w}");
        // Something came since (a phone, say): nothing more can be said.
        let w = late(&super::super::RelaySeen { last: Some(t0 + 60_000), broke: None });
        assert!(!w.contains("Nothing at all") && !w.contains("broke"), "{w}");
        // A connection that broke: said, with how and when.
        let w = late(&super::super::RelaySeen {
            last: Some(t0 + 120_000),
            broke: Some((t0 + 120_000, "TLS with this computer didn't finish".into())),
        });
        assert!(w.contains("broke before it said anything (TLS with this computer didn't finish)"), "{w}");
        assert!(w.contains("7 minutes ago"), "{w}");
    }
}
