//! r22-updates (`docs/AGENTSETUP.md`, "Knowing there is an update" and "Updating by itself"): the newest version of
//! each agent from its own published source, whether Lumen can update it here and how (`Agent.latest`, `canUpdate`,
//! `updateWay`), and its update by itself between turns (`Agent.autoUpdate`, on unless she turned it off).
//!
//! The newest versions are looked for at start, every six hours and on `agent.checkLatest`, from npm's registry for
//! the agents published there (one address, `Config.agent_registry`: none in tests unless a test gives its stand-in,
//! and with the fake agent only an address on this computer is ever called). An agent with no published source has
//! no `latest`: it is never guessed.
//!
//! An agent updates by itself when it is on, Lumen can update it, the newest is newer than its version, and no turn
//! of it (or of another instance of its agent, which runs the same program) is running here: the ordinary
//! `agent.update` job, so its steps, words and failure are the screen's as for a press of Update. One try per agent
//! per newest version per six hours.

use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
    time::Duration,
};

use lumen_proto::*;
use serde_json::Value;

use super::plans::{self, Os};
use crate::{
    engine::{ApiError, ApiResult, Engine},
    util::now_ms,
};

/// The agents turned off, in the data folder (`{"off": ["claude~work"]}`); on is the default and is not written.
pub const FILE: &str = "agent-updates.json";

/// The registry an app's engine reads, unless `LUMEN_NEXT_NPM_REGISTRY` names another.
pub const NPM: &str = "https://registry.npmjs.org";

/// How long a look at the registry may take.
const LOOK_TIME: Duration = Duration::from_secs(10);

/// What is known of each agent's updates, kept in the state's `setup`.
#[derive(Default)]
pub struct UpdSt {
    /// The newest version by agent (its base: an instance's program is its agent's).
    pub(crate) latest: HashMap<String, String>,
    /// How each agent found here is updated, in words, by agent id; absent: Lumen can't update it.
    pub(crate) ways: HashMap<String, &'static str>,
    /// The agents she turned off.
    pub(crate) off: BTreeSet<String>,
    /// Each agent's last update by itself: the newest version it tried for, and when.
    tried: HashMap<String, (String, i64)>,
}

/// The npm package an agent is published as, where it is (each one's own install page names it).
pub fn npm_package(base: &str) -> Option<&'static str> {
    match base {
        "claude" => Some("@anthropic-ai/claude-code"),
        "codex" => Some("@openai/codex"),
        "opencode" => Some("opencode-ai"),
        "pi" => Some("@earendil-works/pi-coding-agent"),
        _ => None,
    }
}

/// Sets the update fields of each agent from what is known.
pub fn dress(upd: &UpdSt, agents: &mut [Agent]) {
    for a in agents {
        let acp = a.id.starts_with("acp:") || a.bot;
        a.latest = if acp { None } else { upd.latest.get(base_of(&a.id)).cloned() };
        let way = if a.installed && !acp { upd.ways.get(&a.id).copied() } else { None };
        a.can_update = way.is_some();
        a.update_way = way.map(str::to_string);
        a.auto_update = !upd.off.contains(&a.id);
    }
}

/// A version's numbers (`2.0.14` in "2.0.14 (Claude Code)", `0.46.0` in "codex-cli 0.46.0"): the first run of
/// digits and dots with at least one dot. None where there is none.
pub fn numbers(v: &str) -> Option<Vec<u64>> {
    let b = v.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let start = i;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                i += 1;
            }
            let run = v[start..i].trim_end_matches('.');
            if run.contains('.') {
                return run.split('.').map(|p| p.parse().ok()).collect();
            }
        } else {
            i += 1;
        }
    }
    None
}

/// Whether `latest` is newer than `version`; false when either can't be read.
pub fn newer(latest: &str, version: &str) -> bool {
    match (numbers(latest), numbers(version)) {
        (Some(l), Some(v)) => {
            let n = l.len().max(v.len());
            let pad = |mut x: Vec<u64>| {
                x.resize(n, 0);
                x
            };
            pad(l) > pad(v)
        }
        _ => false,
    }
}

/// Whether an updater's line says it was the newest already ("You are already on the latest version", "Already up
/// to date", "is up to date").
pub fn says_up_to_date(line: &str) -> bool {
    let l = line.to_ascii_lowercase();
    (l.contains("already")
        && (l.contains("latest") || l.contains("newest") || l.contains("up to date") || l.contains("up-to-date")))
        || l.contains("is up to date")
        || l.contains("is up-to-date")
}

fn read_off(home: &std::path::Path) -> BTreeSet<String> {
    let Ok(text) = std::fs::read_to_string(home.join(FILE)) else { return BTreeSet::new() };
    let Ok(v) = serde_json::from_str::<Value>(&text) else { return BTreeSet::new() };
    v["off"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

impl Engine {
    /// At start: the agents turned off.
    pub(crate) fn updates_load(&self) {
        let off = read_off(&self.home);
        self.lock().setup.upd.off = off;
    }

    /// Sends the list with its update fields as they are now (`State::emit` dresses it).
    fn agents_again(&self) {
        let mut st = self.lock();
        let agents = st.agents.clone();
        st.emit(Event::Agents(AgentsEvent { agents }));
    }

    /// How each installed agent is updated here, by where its program is found (no lock held while it looks).
    pub(crate) fn update_ways_now(&self) {
        let agents: Vec<String> = self
            .lock()
            .agents
            .iter()
            .filter(|a| a.installed && !a.bot && !a.id.starts_with("acp:"))
            .map(|a| a.id.clone())
            .collect();
        let (os, have, machine) = (Os::here(), self.have(), self.lock().machine.name.clone());
        let mut ways = HashMap::new();
        for id in agents {
            if !plans::AGENTS.contains(&base_of(&id)) {
                continue;
            }
            let Some(found) = self.found(&id) else { continue };
            if let Ok(w) = Self::update_way(base_of(&id), os, have, &found, &machine) {
                ways.insert(id, plans::way_words(w.id));
            }
        }
        let changed = {
            let mut st = self.lock();
            let changed = st.setup.upd.ways != ways;
            st.setup.upd.ways = ways;
            changed
        };
        if changed {
            self.agents_again();
        }
    }

    /// Looks for each agent's newest version at its source; one that can't be read is left out.
    pub(crate) async fn fetch_latest(&self) -> HashMap<String, String> {
        let Some(registry) = self.agent_registry.clone() else { return HashMap::new() };
        let bases: BTreeSet<String> = self.lock().agents.iter().map(|a| base_of(&a.id).to_string()).collect();
        let mut latest = HashMap::new();
        for base in bases {
            let Some(package) = npm_package(&base) else { continue };
            let url = format!("{}/{package}/latest", registry.trim_end_matches('/'));
            let got = crate::bots::channels::http::request(
                &url,
                self.agent_registry_standins_only,
                "GET",
                &[("accept", "application/json")],
                None,
                LOOK_TIME,
            )
            .await;
            let v = match got {
                Ok(a) if a.ok() => a.json()["version"].as_str().map(str::to_string),
                _ => None,
            };
            if let Some(v) = v.filter(|v| numbers(v).is_some() && v.len() <= 64) {
                latest.insert(base, v);
            }
        }
        latest
    }
    pub(crate) async fn check_latest(&self) {
        if self.agent_registry.is_none() { return; }
        let latest = self.fetch_latest().await;
        let changed = {
            let mut st = self.lock();
            let changed = st.setup.upd.latest != latest;
            st.setup.upd.latest = latest;
            changed
        };
        if changed {
            self.agents_again();
        }
    }

    /// Starts the update by itself of each agent that is due, none while a turn of its agent runs here.
    pub(crate) fn auto_update_pass(self: &Arc<Self>) {
        let due: Vec<String> = {
            let st = self.lock();
            let now = now_ms();
            let again = (AGENT_LATEST_HOURS * 3_600_000) as i64;
            st.agents
                .iter()
                .filter(|a| a.installed && a.can_update && a.auto_update)
                .filter(|a| match (&a.latest, &a.version) {
                    (Some(l), Some(v)) => newer(l, v),
                    _ => false,
                })
                .filter(|a| {
                    let l = a.latest.as_deref().unwrap_or_default();
                    st.setup.upd.tried.get(&a.id).is_none_or(|(v, at)| v != l || now - at >= again)
                })
                // Never under a turn: one of it, or of another instance of its agent (the same program).
                .filter(|a| {
                    !st.threads.values().any(|t| {
                        base_of(&t.rec.shell.agent_id) == base_of(&a.id)
                            && (t.run.is_some() || t.rec.shell.run == RunState::Working)
                    })
                })
                // Nor beside another job of it.
                .filter(|a| !st.setup.busy(&a.id))
                .map(|a| a.id.clone())
                .collect()
        };
        for id in due {
            if self.fleet_pending(&id) { continue; }
            // Shared accounts use the base program's update. A separate executable keeps its own setting.
            if base_of(&id) != id && self.found(&id) == self.found(base_of(&id)) {
                continue;
            }
            let latest = self.lock().agents.iter().find(|a| a.id == id).and_then(|a| a.latest.clone());
            // When all slots are occupied the remaining updates are still due on the next tick.
            if self.lock().setup.working() >= AGENT_JOBS_MOST {
                break;
            }
            if self.agent_job_start(AgentJobKind::Update, &id, None, true).is_ok() {
                self.lock().setup.upd.tried.insert(id, (latest.unwrap_or_default(), now_ms()));
            }
        }
    }

    /// At start, after the agents are found, then every six hours: the newest versions; every tick: updates due.
    pub(crate) async fn agent_updates_timer(self: Arc<Self>) {
        let mut next_look = tokio::time::Instant::now();
        loop {
            if self.closing.load(std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            let ready = self.lock().schedules.ready;
            if ready && tokio::time::Instant::now() >= next_look {
                next_look = tokio::time::Instant::now() + self.agent_latest_every;
                self.check_latest().await;
            }
            if ready {
                self.auto_update_pass();
            }
            tokio::select! {
                _ = tokio::time::sleep(self.agent_update_tick) => {}
                _ = self.agent_look_now.notified() => {
                    next_look = tokio::time::Instant::now();
                }
            }
        }
    }

    pub(crate) fn agent_auto_update(&self, id: &str, on: bool) -> ApiResult<()> {
        if !self.lock().agents.iter().any(|a| a.id == id) {
            return Err(ApiError::not_found(format!("no agent {id}")));
        }
        let off: Vec<String> = {
            let mut st = self.lock();
            if on {
                st.setup.upd.off.remove(id);
            } else {
                st.setup.upd.off.insert(id.to_string());
            }
            st.setup.upd.off.iter().cloned().collect()
        };
        let file = self.home.join(FILE);
        let written = if off.is_empty() {
            match std::fs::remove_file(&file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        } else {
            std::fs::write(&file, serde_json::to_vec_pretty(&serde_json::json!({ "off": off })).expect("a list"))
        };
        written.map_err(|e| ApiError::new(ErrorCode::Internal, format!("the setting could not be kept: {e}")))?;
        self.agents_again();
        // Turned on with an update waiting: it may start now.
        self.agent_look_now.notify_one();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_their_numbers() {
        assert_eq!(numbers("2.0.14 (Claude Code)"), Some(vec![2, 0, 14]));
        assert_eq!(numbers("codex-cli 0.46.0"), Some(vec![0, 46, 0]));
        assert_eq!(numbers("v3000.16.16"), Some(vec![3000, 16, 16]));
        assert_eq!(numbers("version 7"), None);
        assert!(newer("2.0.15", "2.0.14 (Claude Code)"));
        assert!(newer("0.47.0", "codex-cli 0.46.9"));
        assert!(newer("1.10.0", "1.9.9"));
        assert!(!newer("1.2", "1.2.0"));
        assert!(!newer("1.2.0", "1.2.1"));
        assert!(!newer("unknown", "1.0.0"));
    }

    #[test]
    fn an_updater_saying_it_was_newest_is_read() {
        assert!(says_up_to_date("You are already on the latest version"));
        assert!(says_up_to_date("Already up to date."));
        assert!(says_up_to_date("Claude Code is up to date (2.0.14)"));
        assert!(!says_up_to_date("Updated from 1.0 to 1.1"));
        assert!(!says_up_to_date("Downloading the latest version"));
    }

    #[test]
    fn the_list_is_dressed_from_what_is_known() {
        let mut upd = UpdSt::default();
        upd.latest.insert("claude".into(), "2.0.20".into());
        upd.ways.insert("claude".into(), "its own updater");
        upd.off.insert("claude~work".into());
        let a = |id: &str, installed: bool| {
            let mut a = crate::agents::placeholder(id);
            a.installed = installed;
            a
        };
        let mut list = vec![a("claude", true), a("claude~work", true), a("muse", true), a("codex", false)];
        dress(&upd, &mut list);
        assert_eq!(
            (list[0].latest.as_deref(), list[0].can_update, list[0].update_way.as_deref()),
            (Some("2.0.20"), true, Some("its own updater"))
        );
        assert!(list[0].auto_update && !list[1].auto_update);
        // An instance shares its agent's newest, but its way is its own.
        assert_eq!(list[1].latest.as_deref(), Some("2.0.20"));
        assert!(!list[1].can_update && list[1].update_way.is_none());
        assert!(!list[2].can_update && list[2].latest.is_none());
        assert!(!list[3].can_update);
    }
}
