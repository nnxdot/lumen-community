//! The diagnostics file (`docs/HEALTH.md`; SHELL-40, CONNECT-34): plain text she reads whole before she saves it, and
//! sends wherever she likes; Lumen uploads nothing. It never holds a key, a token or a pairing, a thread's words, a
//! name of hers, or a path outside Lumen's folder, unless she ticks names or paths in. Everything that goes in passes
//! one scrub ([`Scrub`]), the engine's log lines too.

use std::path::Path;

use lumen_proto::*;

use crate::engine::Engine;

/// One scrub, for every line of a report.
pub struct Scrub {
    /// Lumen's data folder, as paths are written (said as `‹Lumen›`).
    data: Vec<String>,
    /// Her home folder (said as `~` when paths are in).
    home: Option<String>,
    /// Names said as their stand-ins unless names are in: (name, stand-in, always).
    names: Vec<(String, &'static str, bool)>,
    paths: bool,
    keep_names: bool,
}

/// What Lumen's own folder is said as.
const LUMEN: &str = "‹Lumen›";
const KEYS: &[&str] = &["sk-", "pk-", "rk-", "ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_", "xoxb-", "xoxp-", "xoxa-", "xoxs-", "AKIA"];
const SECRET_NAMES: &[&str] = &["token", "key", "secret", "password", "passwd", "auth", "code", "bearer", "cookie", "session"];

impl Scrub {
    pub fn new(data: &Path, home: Option<&Path>, paths: bool, keep_names: bool) -> Scrub {
        let mut d = vec![crate::proc::display_path(data)];
        if let Ok(c) = std::fs::canonicalize(data) {
            d.push(crate::proc::display_path(&c));
        }
        d.sort_by_key(|x| std::cmp::Reverse(x.len()));
        d.dedup();
        Scrub { data: d, home: home.map(crate::proc::display_path), names: Vec::new(), paths, keep_names }
    }

    /// `name` said as `instead` (when names are out, or always for a thread's title).
    pub fn name(&mut self, name: &str, instead: &'static str, always: bool) {
        let n = name.trim();
        if n.chars().count() >= 3 && !self.names.iter().any(|(x, _, _)| x.eq_ignore_ascii_case(n)) {
            self.names.push((n.to_string(), instead, always));
            self.names.sort_by_key(|(x, _, _)| std::cmp::Reverse(x.len()));
        }
    }

    pub fn line(&self, s: &str) -> String {
        // Lumen's folder first: its path may hold a space ("Application Support").
        let mut pre = s.to_string();
        for d in &self.data {
            if !d.is_empty() {
                pre = pre.replace(d.as_str(), LUMEN);
            }
        }
        let s = pre.as_str();
        let mut out = String::with_capacity(s.len());
        let mut hide_next = false;
        for (i, part) in s.split(' ').enumerate() {
            if i > 0 {
                out.push(' ');
            }
            if hide_next && !part.is_empty() {
                out.push_str("‹hidden›");
                hide_next = false;
                continue;
            }
            if part.eq_ignore_ascii_case("bearer") || part.eq_ignore_ascii_case("token:") || part.eq_ignore_ascii_case("authorization:") {
                hide_next = true;
            }
            out.push_str(&self.word(part));
        }
        self.names_out(out)
    }

    fn names_out(&self, mut s: String) -> String {
        for (n, instead, always) in &self.names {
            if self.keep_names && !always {
                continue;
            }
            s = replace_ci(&s, n, instead);
        }
        s
    }

    fn word(&self, w: &str) -> String {
        // The word without what wraps it: quotes, brackets, a comma or a full stop after it.
        let lead: String = w.chars().take_while(|c| "\"'`([{<".contains(*c)).collect();
        let rest = &w[lead.len()..];
        let core = rest.trim_end_matches(|c: char| "\"'`)]}>,;.:!?".contains(c));
        let tail = &rest[core.len()..];
        if core.is_empty() {
            return w.to_string();
        }
        format!("{lead}{}{tail}", self.core(core))
    }

    fn core(&self, c: &str) -> String {
        let lower = c.to_ascii_lowercase();
        if lower.starts_with("lumen://") || lower.starts_with("lumen-next://") || lower.starts_with("lumen-community://") {
            return "‹a link›".into();
        }
        for scheme in ["https://", "http://", "wss://", "ws://"] {
            if lower.starts_with(scheme) {
                let after = &c[scheme.len()..];
                let host_end = after.find(['/', '?', '#']).unwrap_or(after.len());
                let host = &after[..host_end];
                let host = host.rsplit('@').next().unwrap_or(host);
                let more = if host_end < after.len() { "/…" } else { "" };
                return format!("{scheme}{}{more}", self.names_out(host.to_string()));
            }
        }
        if let Some((k, v)) = c.split_once('=') {
            let kl = k.to_ascii_lowercase();
            if !v.is_empty() && SECRET_NAMES.iter().any(|s| kl.ends_with(s)) {
                return format!("{k}=‹hidden›");
            }
            return format!("{}={}", self.core(k), self.core(v));
        }
        if is_email(c) {
            return "‹an address›".into();
        }
        if KEYS.iter().any(|k| c.starts_with(k) && c.len() >= k.len() + 12) || tokenish(c) {
            return "‹hidden›".into();
        }
        if c.contains('/') || c.contains('\\') || c.starts_with(LUMEN) {
            return self.path(c);
        }
        c.to_string()
    }

    fn path(&self, p: &str) -> String {
        if let Some(rest) = p.strip_prefix(LUMEN) {
            return format!("{LUMEN}{}", self.lumen_rest(rest));
        }
        let absolute = p.starts_with('/') || p.starts_with('~') || p.starts_with('\\') || p.get(1..3) == Some(":\\") || p.get(1..3) == Some(":/");
        let relative = !absolute && p.split(['/', '\\']).filter(|x| !x.is_empty()).count() >= 2;
        if !absolute && !relative {
            return p.to_string();
        }
        if !self.paths {
            return "‹a path›".into();
        }
        if let Some(h) = &self.home
            && let Some(rest) = p.strip_prefix(h.as_str())
            && (rest.is_empty() || rest.starts_with('/') || rest.starts_with('\\'))
        {
            return format!("~{rest}");
        }
        p.to_string()
    }

    /// Inside Lumen's folder: the folder's own names stay; a thread's or a project's own id or name does not.
    fn lumen_rest(&self, rest: &str) -> String {
        let parts: Vec<&str> = rest.split(['/', '\\']).collect();
        let sep = if rest.contains('\\') { "\\" } else { "/" };
        parts
            .iter()
            .enumerate()
            .map(|(i, x)| if i >= 3 || (i == 2 && (parts[1] == "worktrees" || parts[1] == "threads")) { "…" } else { x })
            .collect::<Vec<_>>()
            .join(sep)
    }
}

fn is_email(c: &str) -> bool {
    let Some((a, b)) = c.split_once('@') else { return false };
    !a.is_empty() && b.contains('.') && !b.starts_with('.') && !b.ends_with('.') && a.chars().all(|x| x.is_ascii_alphanumeric() || "._%+-".contains(x))
}

/// A run of 24 or more letters, digits, `-` and `_` with a digit and a letter in it: a key, a token, an id.
fn tokenish(c: &str) -> bool {
    c.len() >= 24
        && c.chars().all(|x| x.is_ascii_alphanumeric() || x == '-' || x == '_' || x == '+' || x == '=')
        && c.chars().any(|x| x.is_ascii_digit())
        && c.chars().any(|x| x.is_ascii_alphabetic())
}

/// Every place `needle` is in `hay`, whatever its capitals, said as `with`.
fn replace_ci(hay: &str, needle: &str, with: &str) -> String {
    let lh = hay.to_lowercase();
    let ln = needle.to_lowercase();
    if ln.is_empty() || !lh.contains(&ln) || lh.len() != hay.len() {
        return if lh.len() != hay.len() { hay.replace(needle, with) } else { hay.to_string() };
    }
    let mut out = String::with_capacity(hay.len());
    let mut i = 0;
    while let Some(j) = lh[i..].find(&ln) {
        out.push_str(&hay[i..i + j]);
        out.push_str(with);
        i += j + ln.len();
    }
    out.push_str(&hay[i..]);
    out
}

/// A crash's words, scrubbed with no engine at hand: no path, no key, no address.
pub fn scrub_alone(s: &str) -> String {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(std::path::PathBuf::from);
    let data = lumen_proto::data_dir().unwrap_or_default();
    Scrub::new(&data, home.as_deref(), false, false).line(s)
}

fn level_word(l: HealthLevel) -> &'static str {
    match l {
        HealthLevel::Ok => "OK       ",
        HealthLevel::Warn => "LOOK     ",
        HealthLevel::Fail => "WRONG    ",
        HealthLevel::Fixed => "FIXED    ",
        HealthLevel::Couldnt => "NOT FIXED",
        _ => "?        ",
    }
}

/// `2026-11-25 14:02 UTC`.
pub fn when(ms: i64) -> String {
    let (y, m, d, hh, mm) = super::health::ymd_hm(ms);
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02} UTC")
}

impl Engine {
    /// The engine's part of the diagnostics file (the app puts its own lines above it).
    pub(crate) fn report(&self, p: &HealthReportParams, run: &HealthRun) -> HealthReport {
        let person = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(std::path::PathBuf::from);
        let mut s = Scrub::new(&self.home, person.as_deref(), p.paths, p.names);
        let (agents, working, threads_n, devices_n, online_n) = {
            let st = self.lock();
            s.name(&st.machine.name, "this computer", false);
            s.name(&st.host, "this computer", false);
            for d in st.devices.values() {
                s.name(&d.name, "a device", false);
            }
            for pr in st.projects.values() {
                s.name(&pr.name, "a project", false);
            }
            for t in st.threads.values() {
                if t.rec.shell.title.chars().count() >= 6 {
                    s.name(&t.rec.shell.title, "‹a thread›", true);
                }
            }
            if let Some(h) = person.as_deref().and_then(|h| h.file_name()) {
                s.name(&h.to_string_lossy(), "‹you›", false);
            }
            let online = st.conns.values().filter(|c| c.device.is_some()).count();
            (st.agents.clone(), 0u32, st.threads.len(), st.devices.len(), online)
        };
        let _ = (working, threads_n);
        let now = crate::util::now_ms();
        let mut out: Vec<String> = Vec::new();
        let mut put = |l: String| out.push(s.line(&l));
        put("The engine".into());
        put(format!("  {} (protocol {})", lumen_update::version_words(env!("CARGO_PKG_VERSION"), lumen_update::BUILD), PROTOCOL));
        let os = match std::env::consts::OS {
            "macos" => "macOS",
            "windows" => "Windows",
            "linux" => "Linux",
            o => o,
        };
        put(format!("  {os} on {}, running for {}", std::env::consts::ARCH, super::health::span(now - self.started_at)));
        put(format!("  Features: {}", self.info.features.join(", ")));
        put(String::new());
        let c = self.workspace_counts();
        put("The workspace".into());
        put(format!(
            "  {} projects, {} threads ({} working now), {} messages",
            c.projects,
            c.threads,
            self.working_now(),
            c.messages
        ));
        let r = self.remote_get();
        put(format!(
            "  Open to other devices: {}; {} paired, {} connected now; relay: {}",
            if r.enabled { "yes" } else { "no" },
            devices_n,
            online_n,
            r.relay.as_ref().map(|x| x.reach.as_str()).unwrap_or("none")
        ));
        put(String::new());
        put("Agents".into());
        for a in agents.iter().filter(|a| !a.bot) {
            let state = if a.problem == Some(AgentProblem::NotHere) {
                format!("not on {}", if cfg!(windows) { "Windows" } else { "this system" })
            } else if !a.installed {
                "not found".to_string()
            } else {
                match a.problem {
                    Some(AgentProblem::NotSignedIn) => "signed out".into(),
                    Some(AgentProblem::TooOld) => "too old".into(),
                    Some(AgentProblem::FailedToStart) => "would not start".into(),
                    _ => "ready".into(),
                }
            };
            put(format!("  {}{}: {state}", a.name, a.version.as_deref().map(|v| format!(" {v}")).unwrap_or_default()));
        }
        put(String::new());
        put(format!("Check Lumen, {}", when(run.at)));
        for ch in &run.checks {
            put(format!("  {}  {}: {}", level_word(ch.level), ch.title, ch.words));
        }
        put(String::new());
        let live = self.live_history();
        if !live.is_empty() {
            put("Recent live update and agent activity (UTC)".into());
            for (at, label) in live {
                put(format!("  {}  {}", when(at), label.label()));
            }
            put(String::new());
        }
        let st = self.health_state(false);
        put("Done by itself".into());
        if st.did.is_empty() {
            put("  Nothing yet.".into());
        }
        for d in st.did.iter().take(20) {
            put(format!("  {}  {}", when(d.at), d.words));
        }
        put(String::new());
        put("Crash records".into());
        if st.crashes.is_empty() {
            put("  None.".into());
        }
        for c in st.crashes.iter().take(5) {
            put(format!("  {}  {} ({}{})", when(c.at), c.words, c.version, c.place.as_deref().map(|p| format!(", {p}")).unwrap_or_default()));
        }
        put(String::new());
        put("Backups".into());
        put(match st.backups.first() {
            Some(b) => format!("  {} kept; the newest made {}", st.backups.len(), when(b.at)),
            None => "  None yet.".into(),
        });
        if p.log {
            put(String::new());
            put(format!("The engine's log, its last {HEALTH_LOG_LINES} lines"));
            for l in log_tail(&self.home.join("engine.log")) {
                put(format!("  {}", crate::util::cap_chars(&l, HEALTH_LOG_CHARS)));
            }
        }
        let (y, m, d, _, _) = super::health::ymd_hm(now);
        HealthReport { text: out.join("\n"), name: format!("lumen-diagnostics-{y:04}-{m:02}-{d:02}.txt") }
    }
}

/// The last lines of a log, read from its end (at most 256 KB of it).
fn log_tail(p: &Path) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(p) else { return Vec::new() };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let _ = f.seek(SeekFrom::Start(len.saturating_sub(256 << 10)));
    let mut b = Vec::new();
    let _ = f.read_to_end(&mut b);
    let text = String::from_utf8_lossy(&b);
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(HEALTH_LOG_LINES)..].iter().map(|s| s.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(paths: bool, names: bool) -> Scrub {
        let mut s = Scrub::new(Path::new("/Users/dev/Library/Application Support/LumenNext"), Some(Path::new("/Users/dev")), paths, names);
        s.name("Mac mini", "this computer", false);
        s.name("Fix the flaky upload test", "‹a thread›", true);
        s
    }

    #[test]
    fn keys_tokens_links_and_addresses_never_pass() {
        for scheme in ["lumen", "lumen-next", "lumen-community"] {
            assert!(!s(true, true).line(&format!("{scheme}://pair?c=EXAMPLE")).contains("EXAMPLE"));
        }
        let l = s(true, true).line(
            "token=abc123 Bearer eyJhbGciOiJIUzI1NiJ9xyz sk-ant-api03-abcdefghijklmnop ghp_1234567890abcdefghij sam@example.com lumen://pair?c=AB12 https://relay.nnx.fyi/v1?h=xyz",
        );
        for bad in ["abc123", "eyJhbG", "sk-ant", "ghp_", "sam@", "AB12", "h=xyz"] {
            assert!(!l.contains(bad), "{bad} in {l}");
        }
        assert!(l.contains("https://relay.nnx.fyi/…"), "{l}");
    }

    #[test]
    fn paths_outside_lumen_and_names_are_out_unless_ticked() {
        let line = "opened /Users/dev/work/acme/app and /Users/dev/Library/Application Support/LumenNext/engine.log on Mac mini, src/lib/x.ts";
        let out = s(false, false).line(line);
        assert!(!out.contains("acme") && !out.contains("Mac mini") && !out.contains("src/lib"), "{out}");
        assert!(out.contains("this computer"), "{out}");
        let inn = s(true, true).line(line);
        assert!(inn.contains("~/work/acme/app") && inn.contains("Mac mini"), "{inn}");
    }

    #[test]
    fn a_threads_title_is_never_in_even_with_names() {
        let out = s(true, true).line("a run of Fix the flaky upload test ended");
        assert!(!out.contains("flaky"), "{out}");
    }
}
