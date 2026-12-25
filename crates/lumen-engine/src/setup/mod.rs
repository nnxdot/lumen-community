//! Installing, updating and signing in agents from inside the app (`docs/AGENTSETUP.md`; AGENTS-02, 04, 06, 36,
//! CONNECT-52). A job is the agent's own installer, updater or sign-in, run here as this computer's user, step by
//! step, its output sent as it comes; stoppable; an install that fails or is stopped takes out what it put in.
//! A sign-in runs in a terminal of its own (the agents' sign-ins want one): its address and code go to every device
//! of the person's, what they type back goes to the sign-in and nowhere else, and Lumen keeps none of it.

pub use lumen_agent_setup::{plans, text};
// HEALTH.md (round 9, lane repair).
pub mod backup;
pub mod crash;
pub mod health;
pub mod path;
// Round 16 (recover): files set aside, notes for Health.
pub mod recover;
pub mod report;
// r22-updates: the newest versions and updates by themselves.
pub mod updates;

use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use lumen_proto::*;
use serde_json::Value;
use tokio::sync::{mpsc, watch};

use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    util::{cap_chars, new_id, now_ms},
};
use plans::{Cmd, Have, Os, Prog, Way};

fn params<T: serde::de::DeserializeOwned>(v: Value) -> ApiResult<T> {
    serde_json::from_value(v).map_err(|e| ApiError::bad(e.to_string()))
}

fn ok<T: serde::Serialize>(v: T) -> ApiResult<Value> {
    Ok(serde_json::to_value(v).expect("a reply serializes"))
}

/// The chosen paths, in the data folder.
const PATHS_FILE: &str = "agent-paths.json";

/// The jobs, kept in the state.
#[derive(Default)]
pub struct SetupSt {
    jobs: Vec<Rec>,
    /// The folder installers write into: the person's home, or a test's.
    pub(crate) home: Option<PathBuf>,
    /// r22-updates.
    pub(crate) upd: updates::UpdSt,
}

struct Rec {
    job: AgentJob,
    stop: watch::Sender<bool>,
    /// signIn: what the person types, to the sign-in's terminal.
    input: Option<std::sync::mpsc::Sender<Vec<u8>>>,
    /// signIn: what the person typed, taken out of every line shown after.
    typed: Vec<String>,
}

impl SetupSt {
    pub fn new(home: Option<PathBuf>) -> SetupSt {
        SetupSt { jobs: Vec::new(), home, upd: Default::default() }
    }

    /// r22-updates: a job of this agent is working.
    pub(crate) fn busy(&self, agent: &str) -> bool {
        self.jobs.iter().any(|r| r.job.agent_id == agent && r.job.state == AgentJobState::Working)
    }

    fn sweep(&mut self) {
        let keep = now_ms() - AGENT_JOB_KEPT_MINUTES * 60_000;
        self.jobs.retain(|r| r.job.ended_at.is_none_or(|t| t > keep));
    }

    fn get(&mut self, id: &str) -> Option<&mut Rec> {
        self.jobs.iter_mut().find(|r| r.job.id == id)
    }

    /// Jobs still working, for a restart or an update to wait on.
    pub fn working(&self) -> usize {
        self.jobs.iter().filter(|r| r.job.state == AgentJobState::Working).count()
    }
}

/// The person's home folder, where the agents' installers put them.
fn person_home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// `path` with the home folder said as `~`.
fn tilde(path: &Path, home: Option<&Path>) -> String {
    let shown = crate::proc::display_path(path);
    if let Some(h) = home {
        let h = crate::proc::display_path(h);
        if let Some(rest) = shown.strip_prefix(&h)
            && (rest.is_empty() || rest.starts_with('/') || rest.starts_with('\\'))
        {
            return format!("~{rest}");
        }
    }
    shown
}

fn agent_name(id: &str) -> String {
    crate::agents::describe(id).0.to_string()
}

impl Engine {
    /// At start: the chosen paths, from the data folder.
    pub(crate) fn setup_load(&self) {
        let Ok(text) = std::fs::read_to_string(self.home.join(PATHS_FILE)) else { return };
        let Ok(Value::Object(m)) = serde_json::from_str::<Value>(&text) else { return };
        for (agent, path) in m {
            if let (Some(name), Some(p)) = (plans::programs(&agent).first(), path.as_str()) {
                crate::proc::choose(name, Some(PathBuf::from(p)));
            }
        }
    }

    /// Every job stopped, as the engine ends.
    pub(crate) fn setup_stop_all(&self) {
        let st = self.lock();
        for r in &st.setup.jobs {
            let _ = r.stop.send(true);
        }
    }

    /// Waits (at most `most`) for every job to end, as the engine ends.
    pub(crate) async fn setup_ended(&self, most: Duration) {
        let until = tokio::time::Instant::now() + most;
        while self.lock().setup.working() > 0 && tokio::time::Instant::now() < until {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    pub(crate) async fn setup_call(self: &Arc<Self>, method: &str, p: Value, local: bool) -> Option<ApiResult<Value>> {
        Some(match method {
            AgentPlanGet::NAME => match params::<AgentIdParams>(p) {
                Ok(p) => self.agent_plan(&p.agent_id, local).and_then(ok),
                Err(e) => Err(e),
            },
            // r16-devin: an install may name one of the plan's ways.
            AgentInstall::NAME => match params::<AgentInstallParams>(p) {
                Ok(p) => self
                    .agent_job_start(AgentJobKind::Install, &p.agent_id, p.way.as_deref(), local)
                    .and_then(|job| ok(AgentJobReply { job })),
                Err(e) => Err(e),
            },
            AgentUpdate::NAME => match params::<AgentIdParams>(p) {
                Ok(p) => self
                    .agent_job_start(AgentJobKind::Update, &p.agent_id, None, local)
                    .and_then(|job| ok(AgentJobReply { job })),
                Err(e) => Err(e),
            },
            AgentSignIn::NAME => match params::<AgentSignInParams>(p) {
                Ok(p) => self
                    .agent_job_start(AgentJobKind::SignIn, &p.agent_id, p.way.as_deref(), local)
                    .and_then(|job| ok(AgentJobReply { job })),
                Err(e) => Err(e),
            },
            AgentInput::NAME => match params::<AgentInputParams>(p) {
                Ok(p) => self.agent_input(&p.id, &p.text).and_then(|_| ok(Empty {})),
                Err(e) => Err(e),
            },
            AgentStop::NAME => match params::<IdParams>(p) {
                Ok(p) => self.agent_stop(&p.id).and_then(|_| ok(Empty {})),
                Err(e) => Err(e),
            },
            AgentJobs::NAME => {
                let mut st = self.lock();
                st.setup.sweep();
                ok(AgentJobsReply { jobs: st.setup.jobs.iter().map(|r| r.job.clone()).collect() })
            }
            AgentPath::NAME => match params::<AgentPathParams>(p) {
                Ok(p) => self.agent_path(&p.agent_id, p.path.as_deref(), local).await,
                Err(e) => Err(e),
            },
            // r22-updates.
            AgentAutoUpdate::NAME => match params::<AgentAutoUpdateParams>(p) {
                Ok(p) => self.agent_auto_update(&p.id, p.on).and_then(|_| ok(Empty {})),
                Err(e) => Err(e),
            },
            AgentCheckLatest::NAME => {
                self.agent_look_now.notify_one();
                ok(Empty {})
            }
            _ => return None,
        })
    }

    fn machine_name(&self) -> String {
        self.lock().machine.name.clone()
    }

    fn have(&self) -> Have {
        let f = |n: &str| self.search.find(n).is_some();
        Have {
            npm: f("npm"),
            brew: f("brew"),
            bash: f("bash"),
            curl: f("curl"),
            powershell: f("powershell") || f("pwsh"),
            winget: f("winget"),
        }
    }

    // Detection, the plan and the job must agree even for a symlink in a different manager's bin directory.
    fn update_way(base: &str, os: Os, have: Have, found: &Path, machine: &str) -> Result<Way, String> {
        let real = crate::proc::real_path(found).unwrap_or_else(|_| found.to_owned());
        plans::update_at(base, os, have, &crate::proc::display_path(found), &crate::proc::display_path(&real), machine)
    }

    fn found(&self, agent: &str) -> Option<PathBuf> {
        if agent.starts_with("acp:") {
            return self.acp_command(agent).and_then(|c| self.search.find(&c));
        }
        // r11-more: another instance is looked for as its agent, with its own program where it has one.
        let search = self.instance_search(agent);
        plans::programs(lumen_proto::base_of(agent)).iter().find_map(|n| search.find(n))
    }

    /// r11-more: the search an agent's commands use: another instance's own (its program, its config folder).
    pub(crate) fn instance_search(&self, agent: &str) -> crate::proc::Search {
        if lumen_proto::base_of(agent) == agent {
            return self.search.clone();
        }
        let fake = self.drivers_now().iter().any(|d| d.id() == "fake");
        match crate::agents::instance::load(&self.home, fake).into_iter().find(|d| d.id == agent) {
            Some(d) => self.search.for_instance(d.run()),
            None => self.search.clone(),
        }
    }

    /// r11-more: what a job's commands start with besides `job_env`: another instance's config folder, so its
    /// sign-in is its own.
    fn job_instance_env(&self, job: &str) -> Vec<(String, Option<String>)> {
        let agent = self.lock().setup.get(job).map(|r| r.job.agent_id.clone()).unwrap_or_default();
        self.instance_search(&agent).instance_env()
    }

    /// AGENTS-29: an ACP agent's command, from `acp-agents.json`.
    fn acp_command(&self, agent: &str) -> Option<String> {
        let id = agent.strip_prefix("acp:")?;
        crate::agents::acp::entries(&self.home)
            .into_iter()
            .find(|e| e["id"].as_str() == Some(id))
            .and_then(|e| e["command"].as_str().map(str::to_string))
    }

    /// The agent's name as listed (an ACP agent's own name), else its table's.
    fn shown_name(&self, agent: &str) -> String {
        self.lock().agents.iter().find(|a| a.id == agent).map(|a| a.name.clone()).unwrap_or_else(|| agent_name(agent))
    }

    fn known(&self, agent: &str) -> ApiResult<Agent> {
        if !plans::AGENTS.contains(&lumen_proto::base_of(agent)) && !agent.starts_with("acp:") {
            return Err(ApiError::bad(format!("{agent} is not an agent Lumen installs or signs in")));
        }
        self.lock()
            .agents
            .iter()
            .find(|a| a.id == agent)
            .cloned()
            .ok_or_else(|| ApiError::not_found(format!("no agent {agent}")))
    }

    pub(crate) fn agent_plan(&self, agent: &str, local: bool) -> ApiResult<AgentPlan> {
        let a = self.known(agent)?;
        let machine = self.machine_name();
        let have = self.have();
        let os = Os::here();
        let found = self.found(agent);
        let home = self.lock().setup.home.clone().or_else(person_home);
        if agent.starts_with("acp:") {
            return Ok(self.acp_plan(&a, os, have, machine, found.as_deref(), home.as_deref()));
        }
        // r11-more: another instance installs, updates and signs in as its agent does (in its own folder).
        let base = lumen_proto::base_of(agent);
        let (install, install_note, install_ways) = if a.installed {
            (None, None, vec![])
        } else {
            match plans::install_ways(base, os, have, &machine) {
                Ok(ws) => {
                    let shown: Vec<AgentWay> = ws.iter().map(Way::shown).collect();
                    (shown.first().cloned(), None, if shown.len() > 1 { shown } else { vec![] })
                }
                Err(e) => (None, Some(e), vec![]),
            }
        };
        let (looked_for, looked_in) = self.looked(agent, found.is_some(), home.as_deref());
        let update = match (&found, a.installed) {
            (Some(f), true) => Self::update_way(base, os, have, f, &machine).ok().map(|w| w.shown()),
            _ => None,
        };
        let (sign_in, sign_in_note) = match plans::sign_in(base, local, &machine) {
            Ok(ws) => (ws.iter().map(Way::shown).collect(), None),
            Err(e) => (vec![], Some(e)),
        };
        Ok(AgentPlan {
            agent_id: agent.to_string(),
            machine,
            install,
            install_note,
            update,
            sign_in,
            sign_in_note,
            site: plans::site(base).to_string(),
            found_at: found.as_deref().map(|p| tilde(p, home.as_deref())),
            chosen: plans::programs(base)
                .first()
                .and_then(|n| crate::proc::chosen(n))
                .map(|p| crate::proc::display_path(&p)),
            install_ways,
            looked_for,
            looked_in,
        })
    }

    /// r16-devin: where Lumen looked for an agent that is not found: its program names and the folders, as its search
    /// looks (a chosen path, or another instance's own program, alone). Nothing once it is found.
    fn looked(&self, agent: &str, found: bool, home: Option<&Path>) -> (Vec<String>, Vec<String>) {
        if found {
            return (vec![], vec![]);
        }
        let names: Vec<String> = if agent.starts_with("acp:") {
            self.acp_command(agent).into_iter().collect()
        } else {
            plans::programs(lumen_proto::base_of(agent)).iter().map(|n| n.to_string()).collect()
        };
        let search = self.instance_search(agent);
        let own = search.instance.as_ref().and_then(|i| i.program.clone());
        let chosen = names.first().and_then(|n| crate::proc::chosen(n));
        let dirs: Vec<String> = match own.or(chosen) {
            Some(p) => vec![tilde(&p, home)],
            None => search.looked_in().iter().map(|d| tilde(d, home)).collect(),
        };
        (names, dirs)
    }

    /// AGENTS-29: what Lumen does for an ACP agent: uv, for one started with `uvx`; its own sign-in is its own.
    fn acp_plan(
        &self,
        a: &Agent,
        os: Os,
        have: Have,
        machine: String,
        found: Option<&Path>,
        home: Option<&Path>,
    ) -> AgentPlan {
        let command = self.acp_command(&a.id).unwrap_or_default();
        let looked = self.looked(&a.id, found.is_some(), home);
        let uv = plans::needs_uv(&command);
        let (install, install_note) = match (a.installed, uv) {
            (true, _) => (None, None),
            (false, true) => match plans::uv(os, have, &machine) {
                Ok(w) => (Some(w.shown()), None),
                Err(e) => (None, Some(e)),
            },
            (false, false) => (
                None,
                Some(format!(
                    "{} starts with {command}, which isn't on {machine}. Install it its own way, then Check again.",
                    a.name
                )),
            ),
        };
        AgentPlan {
            agent_id: a.id.clone(),
            machine,
            install,
            install_note,
            update: None,
            sign_in: vec![],
            sign_in_note: Some(format!("{} signs in its own way: see its page, then Check again.", a.name)),
            site: if uv { "https://docs.astral.sh/uv/".into() } else { plans::site(&a.id).to_string() },
            found_at: found.map(|p| tilde(p, home)),
            chosen: None,
            install_ways: vec![],
            looked_for: if a.installed { vec![] } else { looked.0 },
            looked_in: if a.installed { vec![] } else { looked.1 },
        }
    }

    /// AGENTS-36: the program's path the person chose, or none to look for it again by itself. Her own app and
    /// devices only (`LOCAL_ONLY`, never a guest): a path names a program this computer will run.
    async fn agent_path(self: &Arc<Self>, agent: &str, path: Option<&str>, local: bool) -> ApiResult<Value> {
        self.known(agent)?;
        let Some(name) = plans::programs(agent).first().copied() else {
            return Err(ApiError::bad("an ACP agent's program is its command: change it in its entry"));
        };
        let chosen = match path.map(str::trim).filter(|p| !p.is_empty()) {
            None => None,
            Some(p) => {
                let p = PathBuf::from(p);
                if !p.is_absolute() {
                    return Err(ApiError::bad("the path must be the program's full path"));
                }
                if crate::proc::program_at(&p).is_none() {
                    return Err(ApiError::new(
                        ErrorCode::NotFound,
                        format!("there is no program at {} that this computer can run", crate::proc::display_path(&p)),
                    ));
                }
                Some(p)
            }
        };
        crate::proc::choose(name, chosen);
        // The file holds every agent's choice.
        let mut all = serde_json::Map::new();
        for a in plans::AGENTS {
            if let Some(p) = plans::programs(a).first().and_then(|n| crate::proc::chosen(n)) {
                all.insert(a.to_string(), Value::String(p.to_string_lossy().into_owned()));
            }
        }
        let file = self.home.join(PATHS_FILE);
        let written = if all.is_empty() {
            match std::fs::remove_file(&file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        } else {
            std::fs::write(&file, serde_json::to_vec_pretty(&Value::Object(all)).expect("paths serialize"))
        };
        written.map_err(|e| ApiError::new(ErrorCode::Internal, format!("the chosen path could not be kept: {e}")))?;
        self.redetect(agent).await;
        ok(self.agent_plan(agent, local)?)
    }

    fn agent_input(&self, id: &str, text: &str) -> ApiResult<()> {
        if text.chars().count() > AGENT_INPUT_CHARS || text.contains(['\n', '\r']) {
            return Err(ApiError::bad("one line, at most 2,000 characters"));
        }
        let mut st = self.lock();
        let r = st.setup.get(id).ok_or_else(|| ApiError::not_found("no such sign-in"))?;
        let Some(tx) = r.input.as_ref().filter(|_| r.job.state == AgentJobState::Working) else {
            return Err(ApiError::new(ErrorCode::Conflict, "this sign-in is not waiting for anything typed"));
        };
        let mut bytes = text.as_bytes().to_vec();
        bytes.push(b'\r');
        tx.send(bytes).map_err(|_| ApiError::new(ErrorCode::Conflict, "this sign-in has ended"))?;
        if !text.trim().is_empty() {
            r.typed.push(text.trim().to_string());
        }
        // What it asked has been answered; it asks again if it wants more.
        r.job.asks = None;
        let job = r.job.clone();
        st.emit(Event::AgentJob(AgentJobEvent { job }));
        Ok(())
    }

    fn agent_stop(&self, id: &str) -> ApiResult<()> {
        let mut st = self.lock();
        let r = st.setup.get(id).ok_or_else(|| ApiError::not_found("no such job"))?;
        let _ = r.stop.send(true);
        Ok(())
    }

    pub(crate) fn agent_job_start(
        self: &Arc<Self>,
        kind: AgentJobKind,
        agent: &str,
        way: Option<&str>,
        local: bool,
    ) -> ApiResult<AgentJob> {
        if self.closing.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(ApiError::new(ErrorCode::Unavailable, "Lumen is closing"));
        }
        let a = self.known(agent)?;
        let machine = self.machine_name();
        let name = self.shown_name(agent);
        let os = Os::here();
        let have = self.have();
        let found = self.found(agent);
        let refuse = |m: String| Err(ApiError::new(ErrorCode::Conflict, m));
        let acp = agent.starts_with("acp:");
        let chosen: Way = match kind {
            AgentJobKind::Install if acp => {
                if a.installed {
                    return refuse(format!("{name} is installed already"));
                }
                let command = self.acp_command(agent).unwrap_or_default();
                if !plans::needs_uv(&command) {
                    return Err(ApiError::new(
                        ErrorCode::Unavailable,
                        format!("{name} starts with {command}; install it its own way"),
                    ));
                }
                plans::uv(os, have, &machine).map_err(|e| ApiError::new(ErrorCode::Unavailable, e))?
            }
            _ if acp => {
                return Err(ApiError::new(ErrorCode::Unavailable, format!("{name} updates and signs in its own way")));
            }
            AgentJobKind::Install => {
                if a.installed {
                    return refuse(format!("{name} is installed already"));
                }
                let ways = plans::install_ways(lumen_proto::base_of(agent), os, have, &machine)
                    .map_err(|e| ApiError::new(ErrorCode::Unavailable, e))?;
                match way {
                    None => ways.into_iter().next().expect("an install has a way"),
                    Some(w) => {
                        ways.into_iter().find(|x| x.id == w).ok_or_else(|| ApiError::bad(format!("no way {w}")))?
                    }
                }
            }
            AgentJobKind::Update => {
                let Some(f) = found.as_ref().filter(|_| a.installed) else {
                    return refuse(format!("{name} isn't installed on {machine}"));
                };
                Self::update_way(lumen_proto::base_of(agent), os, have, f, &machine)
                    .map_err(|e| ApiError::new(ErrorCode::Unavailable, e))?
            }
            _ => {
                if !a.installed {
                    return refuse(format!("{name} isn't installed on {machine}"));
                }
                let ways = plans::sign_in(lumen_proto::base_of(agent), local, &machine)
                    .map_err(|e| ApiError::new(ErrorCode::Unavailable, e))?;
                match way {
                    None => ways.into_iter().next().expect("a sign-in has a way"),
                    Some(w) => {
                        ways.into_iter().find(|x| x.id == w).ok_or_else(|| ApiError::bad(format!("no way {w}")))?
                    }
                }
            }
        };
        let look = match kind {
            AgentJobKind::SignIn => format!("See that {name} is signed in"),
            _ => format!("Look for {name}"),
        };
        let mut steps: Vec<AgentJobStep> = chosen
            .cmds
            .iter()
            .enumerate()
            .map(|(i, c)| AgentJobStep {
                id: format!("s{}", i + 1),
                title: c.title.clone(),
                command: Some(c.shown.clone()),
                state: AgentJobStepState::Waiting,
                output: vec![],
                exit_code: None,
            })
            .collect();
        steps.push(AgentJobStep {
            id: "look".into(),
            title: look,
            command: None,
            state: AgentJobStepState::Waiting,
            output: vec![],
            exit_code: None,
        });
        let job = AgentJob {
            id: new_id("aj"),
            agent_id: agent.to_string(),
            kind,
            state: AgentJobState::Working,
            started_at: now_ms(),
            ended_at: None,
            steps,
            way: (kind == AgentJobKind::SignIn).then(|| chosen.id.to_string()),
            link: None,
            code: None,
            asks: None,
            words: None,
            before: (kind == AgentJobKind::Update).then(|| a.version.clone()).flatten(),
            after: None,
            left: vec![],
            machine_id: None,
        };
        let (stop_tx, stop_rx) = watch::channel(false);
        {
            let mut st = self.lock();
            st.setup.sweep();
            if st.setup.jobs.iter().any(|r| r.job.agent_id == agent && r.job.state == AgentJobState::Working) {
                return refuse(format!("{name} is being installed or signed in already"));
            }
            if st.setup.working() >= AGENT_JOBS_MOST {
                return refuse(format!("{machine} is busy with other agents. Try again in a minute."));
            }
            st.setup.jobs.push(Rec { job: job.clone(), stop: stop_tx, input: None, typed: vec![] });
            st.emit(Event::AgentJob(AgentJobEvent { job: job.clone() }));
        }
        let e = self.clone();
        let jid = job.id.clone();
        tokio::spawn(async move { e.run_job(jid, kind, chosen, found, a.latest, stop_rx).await });
        Ok(job)
    }

    /// Changes the job under the lock and sends it.
    fn job_change(&self, id: &str, f: impl FnOnce(&mut AgentJob)) {
        let mut st = self.lock();
        let Some(r) = st.setup.get(id) else { return };
        f(&mut r.job);
        let job = r.job.clone();
        st.emit(Event::AgentJob(AgentJobEvent { job }));
    }

    fn job_step(&self, id: &str, step: usize, f: impl FnOnce(&mut AgentJobStep)) {
        self.job_change(id, |j| {
            if let Some(s) = j.steps.get_mut(step) {
                f(s)
            }
        });
    }

    fn job_end(&self, id: &str, state: AgentJobState, words: String) {
        self.job_change(id, |j| {
            j.state = state;
            j.ended_at = Some(now_ms());
            j.words = Some(words);
            j.asks = None;
            for s in &mut j.steps {
                if s.state == AgentJobStepState::Waiting {
                    s.state = AgentJobStepState::Skipped;
                } else if s.state == AgentJobStepState::Working {
                    s.state =
                        if state == AgentJobState::Done { AgentJobStepState::Done } else { AgentJobStepState::Failed };
                }
            }
        });
        self.runs_gone.notify_waiters();
        let mut st = self.lock();
        if let Some(r) = st.setup.get(id) {
            r.input = None;
            r.typed.clear();
        }
    }

    /// Where a command's program is: a helper found by name, or the agent's own.
    fn program(&self, c: &Cmd, found: &Option<PathBuf>) -> Option<PathBuf> {
        match &c.prog {
            Prog::Named("powershell") => self.search.find("powershell").or_else(|| self.search.find("pwsh")),
            Prog::Named(n) => self.search.find(n),
            Prog::Agent => found.clone(),
        }
    }

    /// The variables a job's commands start with: the search path Lumen looks in (only a test's own, when a test set
    /// one), the home folder a test gives, and none of Lumen's own.
    fn job_env(&self) -> Vec<(String, Option<String>)> {
        let mut env: Vec<(String, Option<String>)> = std::env::vars()
            .filter(|(k, _)| k.to_ascii_uppercase().starts_with("LUMEN_NEXT_"))
            .map(|(k, _)| (k, None))
            .collect();
        let path = match &self.search.path {
            Some(p) => p.clone(),
            None => {
                let mut dirs: Vec<PathBuf> =
                    std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
                for d in crate::proc::known_dirs().into_iter().chain(crate::proc::saved_path_dirs()) {
                    if !dirs.contains(&d) {
                        dirs.push(d);
                    }
                }
                std::env::join_paths(dirs).unwrap_or_default()
            }
        };
        env.push(("PATH".into(), Some(path.to_string_lossy().into_owned())));
        if let Some(h) = self.lock().setup.home.clone() {
            let h = h.to_string_lossy().into_owned();
            env.push(("HOME".into(), Some(h.clone())));
            if cfg!(windows) {
                env.push(("USERPROFILE".into(), Some(h)));
            }
        }
        env
    }

    fn job_home(&self) -> Option<PathBuf> {
        self.lock().setup.home.clone().or_else(person_home)
    }

    async fn run_job(
        self: Arc<Self>,
        id: String,
        kind: AgentJobKind,
        way: Way,
        found: Option<PathBuf>,
        target: Option<String>,
        mut stop: watch::Receiver<bool>,
    ) {
        let agent = self.lock().setup.get(&id).map(|r| r.job.agent_id.clone()).unwrap_or_default();
        let name = self.shown_name(&agent);
        let machine = self.machine_name();
        let home = self.job_home();
        let limit = Duration::from_secs(
            60 * if kind == AgentJobKind::SignIn { AGENT_SIGN_IN_MINUTES } else { AGENT_INSTALL_MINUTES },
        );
        let deadline = tokio::time::Instant::now() + limit;
        // r22-updates: the version it is on now, read again just before the update starts (an agent may have
        // updated itself since Lumen last looked, and "from" must be what it really was).
        if kind == AgentJobKind::Update
            && let Some(d) = self.driver(&agent)
        {
            let now = d.detect(&self.search).await.version;
            if now.is_some() {
                self.job_change(&id, |j| j.before = now.clone());
            }
        }
        // What the installer may leave, and which of it was there before (never taken out).
        let leaves: Vec<PathBuf> = match (&home, kind) {
            (Some(h), AgentJobKind::Install) => {
                way.leaves.iter().map(|l| h.join(l)).filter(|p| !p.exists() && !p.is_symlink()).collect()
            }
            _ => vec![],
        };
        let mut ended: Option<(AgentJobState, String)> = None;
        for (i, c) in way.cmds.iter().enumerate() {
            let Some(program) = self.program(c, &found) else {
                let what = match &c.prog {
                    Prog::Named(n) => n.to_string(),
                    Prog::Agent => name.clone(),
                };
                self.job_step(&id, i, |s| s.state = AgentJobStepState::Failed);
                ended =
                    Some((AgentJobState::Failed, format!("Lumen can't find {what} on {machine}, so nothing was run.")));
                break;
            };
            self.job_step(&id, i, |s| s.state = AgentJobStepState::Working);
            let args: Vec<String> = c
                .args
                .iter()
                .map(|a| match (a.strip_prefix("~/"), &home) {
                    (Some(rest), Some(h)) => h.join(rest).to_string_lossy().into_owned(),
                    _ => a.clone(),
                })
                .collect();
            let outcome = if kind == AgentJobKind::SignIn {
                self.run_signin(&id, i, &program, &args, c, &mut stop, deadline).await
            } else {
                self.run_piped(&id, i, &program, &args, c, &mut stop, deadline).await
            };
            match outcome {
                Ran::Exit(0) => self.job_step(&id, i, |s| {
                    s.state = AgentJobStepState::Done;
                    s.exit_code = Some(0);
                }),
                Ran::Exit(code) => {
                    self.job_step(&id, i, |s| {
                        s.state = AgentJobStepState::Failed;
                        s.exit_code = Some(code);
                    });
                    let what = match kind {
                        AgentJobKind::SignIn => "The sign-in",
                        AgentJobKind::Update => "The update",
                        _ => "The installer",
                    };
                    ended = Some((AgentJobState::Failed, format!("{what} stopped with an error (exit code {code}).")));
                    break;
                }
                Ran::Stopped => {
                    ended = Some((AgentJobState::Stopped, "Stopped.".into()));
                    break;
                }
                Ran::TimedOut => {
                    let words = if kind == AgentJobKind::SignIn {
                        format!("Nobody finished signing in within {AGENT_SIGN_IN_MINUTES} minutes, so it was stopped.")
                    } else {
                        format!("It was still running after {AGENT_INSTALL_MINUTES} minutes, so it was stopped.")
                    };
                    ended = Some((AgentJobState::Stopped, words));
                    break;
                }
                Ran::CantStart(e) => {
                    self.job_step(&id, i, |s| {
                        s.state = AgentJobStepState::Failed;
                        s.output.push(e.clone());
                    });
                    ended = Some((
                        AgentJobState::Failed,
                        format!("{} didn't start: {e}", crate::proc::display_path(&program)),
                    ));
                    break;
                }
            }
        }
        let look = way.cmds.len();
        if let Some((state, mut words)) = ended {
            // An install that did not finish takes out what it put in.
            if kind == AgentJobKind::Install {
                let left = self.undo_install(&id, &way, &leaves, home.as_deref()).await;
                if left.is_empty() {
                    words.push_str(" Nothing was left behind.");
                } else {
                    words.push_str(" Some of what it put in could not be taken out.");
                }
                self.job_change(&id, |j| j.left = left);
            }
            self.job_end(&id, state, words);
            return;
        }
        // Every command ran: look again.
        self.job_step(&id, look, |s| s.state = AgentJobStepState::Working);
        self.redetect(&agent).await;
        let now = self.lock().agents.iter().find(|a| a.id == agent).cloned();
        let (state, words, line) = match (kind, now) {
            (AgentJobKind::SignIn, Some(a)) if a.problem == Some(AgentProblem::NotSignedIn) => (
                AgentJobState::Failed,
                format!("The sign-in ended, but {name} still says it isn't signed in. Try again."),
                format!("{name} isn't signed in."),
            ),
            (AgentJobKind::SignIn, Some(_)) => {
                self.signed_in_again(&agent);
                (AgentJobState::Done, format!("Signed in to {name} on {machine}."), format!("{name} is signed in."))
            }
            (_, Some(a)) if a.installed => {
                let at = self.found(&agent).map(|p| tilde(&p, home.as_deref())).unwrap_or_default();
                let v = a.version.clone();
                let before = self.lock().setup.get(&id).and_then(|r| r.job.before.clone());
                self.job_change(&id, |j| j.after = v.clone());
                // A package manager can exit successfully without updating the program Lumen actually runs.
                if kind == AgentJobKind::Update
                    && let Some(want) = target.as_deref()
                    && v.as_deref().is_none_or(|got| updates::numbers(got).is_none() || updates::newer(want, got))
                {
                    let got = v.as_deref().unwrap_or("an unknown version");
                    let why = format!(
                        "{name} at {at} reports {got} after the update. Expected {want} or newer. Check the installation and update channel."
                    );
                    self.job_step(&id, look, |s| {
                        s.state = AgentJobStepState::Failed;
                        s.output = vec![why.clone()];
                    });
                    self.job_end(&id, AgentJobState::Failed, why);
                    return;
                }
                // r22-updates: its updater said it was the newest already.
                let newest = self.lock().setup.get(&id).is_some_and(|r| {
                    r.job.steps.iter().flat_map(|s| s.output.iter()).any(|l| updates::says_up_to_date(l))
                });
                let words = match (kind, &before, &v) {
                    _ if agent.starts_with("acp:") => format!("uv is installed on {machine}, so {name} can start."),
                    (AgentJobKind::Update, Some(b), Some(v)) if b == v || newest => {
                        format!("{name} was up to date already ({v}).")
                    }
                    (AgentJobKind::Update, _, _) if newest => format!("{name} was up to date already."),
                    (AgentJobKind::Update, Some(b), Some(v)) => format!("Updated {name} from {b} to {v}."),
                    (AgentJobKind::Update, _, _) => format!("{name} is updated."),
                    (_, _, Some(v)) => format!("{name} {v} is installed on {machine}."),
                    _ => format!("{name} is installed on {machine}."),
                };
                (AgentJobState::Done, words, format!("Found at {at}"))
            }
            _ => {
                let mut words = format!(
                    "The installer finished, but Lumen can't find {name}. If it was put somewhere Lumen doesn't look, choose its program's path."
                );
                if kind == AgentJobKind::Install {
                    let left = self.undo_install(&id, &way, &leaves, home.as_deref()).await;
                    if !left.is_empty() {
                        words.push_str(" Some of what it put in could not be taken out.");
                    }
                    self.job_change(&id, |j| j.left = left);
                }
                (AgentJobState::Failed, words, format!("{name} isn't where Lumen looks."))
            }
        };
        self.job_step(&id, look, |s| {
            s.state = if state == AgentJobState::Done { AgentJobStepState::Done } else { AgentJobStepState::Failed };
            s.output = vec![line];
        });
        self.job_end(&id, state, words);
    }

    /// Takes out what an install that did not finish put in: the paths it leaves that were not there before, and
    /// its npm package. Returns what is left (`~` for the home folder).
    async fn undo_install(&self, id: &str, way: &Way, leaves: &[PathBuf], home: Option<&Path>) -> Vec<String> {
        let mut left = Vec::new();
        for p in leaves {
            // Only inside the home folder, and never what follows a link out of it.
            let inside = home.is_some_and(|h| p.starts_with(h));
            if !inside || !(p.exists() || p.is_symlink()) {
                continue;
            }
            let gone = if p.is_dir() && !p.is_symlink() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
            if gone.is_err() {
                left.push(tilde(p, home));
            }
        }
        if let Some(package) = way.npm
            && let Some(npm) = self.search.find("npm")
        {
            let c = plans::npm_undo(Os::here(), package);
            let i = self.lock().setup.get(id).map(|r| r.job.steps.len()).unwrap_or(0);
            self.job_change(id, |j| {
                j.steps.push(AgentJobStep {
                    id: "undo".into(),
                    title: c.title.clone(),
                    command: Some(c.shown.clone()),
                    state: AgentJobStepState::Working,
                    output: vec![],
                    exit_code: None,
                })
            });
            let args: Vec<String> = c
                .args
                .iter()
                .map(|a| match (a.strip_prefix("~/"), home) {
                    (Some(rest), Some(h)) => h.join(rest).to_string_lossy().into_owned(),
                    _ => a.clone(),
                })
                .collect();
            let (_tx, mut never) = watch::channel(false);
            let r = self
                .run_piped(id, i, &npm, &args, &c, &mut never, tokio::time::Instant::now() + Duration::from_secs(120))
                .await;
            let fine = matches!(r, Ran::Exit(0));
            self.job_step(id, i, |s| s.state = if fine { AgentJobStepState::Done } else { AgentJobStepState::Failed });
            if !fine {
                left.push(format!("npm's {package}"));
            }
        }
        left
    }

    /// Looks for one agent again (its program, version and sign-in), keeping the others as they are.
    pub(crate) async fn redetect(self: &Arc<Self>, agent: &str) {
        let Some(d) = self.driver(agent) else { return };
        let mut found = d.detect(&self.search).await;
        self.restore_agy(&mut found).await;
        {
            let mut st = self.lock();
            st.restore_acp_models(&mut found);
            if let Some(a) = st.agents.iter_mut().find(|a| a.id == agent) {
                found.signed_out_at = a.signed_out_at;
                self.dress_agents(std::slice::from_mut(&mut found));
                *a = found;
            } else {
                st.agents.push(found);
            }
            let agents = st.agents.clone();
            st.emit(Event::Agents(AgentsEvent { agents }));
        }
        // r22-updates: it may be somewhere else now, updated another way.
        self.update_ways_now();
        self.probe_only(Some(agent)).await;
    }

    /// AGENTS-06: it works again; the warning goes.
    fn signed_in_again(&self, agent: &str) {
        let mut st = self.lock();
        if let Some(a) = st.agents.iter_mut().find(|a| a.id == agent)
            && (a.signed_out_at.is_some() || a.problem == Some(AgentProblem::NotSignedIn))
        {
            a.signed_out_at = None;
            if a.problem == Some(AgentProblem::NotSignedIn) {
                a.problem = None;
                a.sign_in = None;
            }
            let agents = st.agents.clone();
            st.emit(Event::Agents(AgentsEvent { agents }));
        }
    }

    /// A command with its output piped (an installer, an updater): each line as it comes, its input closed.
    #[allow(clippy::too_many_arguments)]
    async fn run_piped(
        &self,
        id: &str,
        step: usize,
        program: &Path,
        args: &[String],
        c: &Cmd,
        stop: &mut watch::Receiver<bool>,
        deadline: tokio::time::Instant,
    ) -> Ran {
        use tokio::io::AsyncBufReadExt;
        let (exe, mut pre) = crate::proc::launch(program);
        pre.extend(args.iter().cloned());
        let mut env = self.job_env();
        env.extend(self.job_instance_env(id));
        env.extend(c.env.iter().map(|(k, v)| (k.to_string(), Some(v.to_string()))));
        let cwd = self.job_home().filter(|h| h.is_dir()).unwrap_or_else(std::env::temp_dir);
        let (mut child, tree) = match crate::proc::spawn(&exe, &pre, &cwd, &env) {
            Ok(x) => x,
            Err(e) => return Ran::CantStart(e.to_string()),
        };
        drop(child.stdin.take());
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        for out in [
            child.stdout.take().map(|o| Box::new(o) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
            child.stderr.take().map(|o| Box::new(o) as _),
        ]
        .into_iter()
        .flatten()
        {
            let tx = tx.clone();
            tokio::spawn(async move {
                let mut lines = tokio::io::BufReader::new(out).split(b'\n');
                while let Ok(Some(l)) = lines.next_segment().await {
                    for line in text::clean(&String::from_utf8_lossy(&l)) {
                        if tx.send(line).is_err() {
                            return;
                        }
                    }
                }
            });
        }
        drop(tx);
        let mut out = Lines::new(self, id, step);
        let mut open = true;
        let ran = loop {
            tokio::select! {
                l = rx.recv(), if open => match l {
                    Some(l) => out.push(l, &[]),
                    None => open = false,
                },
                status = child.wait(), if !open => break match status {
                    Ok(s) => Ran::Exit(s.code().unwrap_or(-1)),
                    Err(e) => Ran::CantStart(e.to_string()),
                },
                _ = stopped(stop) => {
                    crate::proc::kill_tree(&mut child, &tree, Duration::from_secs(3)).await;
                    break Ran::Stopped;
                }
                _ = tokio::time::sleep_until(deadline) => {
                    crate::proc::kill_tree(&mut child, &tree, Duration::from_secs(3)).await;
                    break Ran::TimedOut;
                }
                _ = out.due() => out.flush(),
            }
        };
        out.flush();
        ran
    }

    /// A sign-in in a terminal of its own: what it prints read for its address, code and question; what the person
    /// types sent to it.
    #[allow(clippy::too_many_arguments)]
    async fn run_signin(
        &self,
        id: &str,
        step: usize,
        program: &Path,
        args: &[String],
        c: &Cmd,
        stop: &mut watch::Receiver<bool>,
        deadline: tokio::time::Instant,
    ) -> Ran {
        let (exe, mut pre) = crate::proc::launch(program);
        pre.extend(args.iter().cloned());
        let pair = match portable_pty::native_pty_system().openpty(portable_pty::PtySize {
            rows: 40,
            cols: 200,
            pixel_width: 0,
            pixel_height: 0,
        }) {
            Ok(p) => p,
            Err(e) => return Ran::CantStart(format!("no terminal: {e}")),
        };
        let mut cmd = portable_pty::CommandBuilder::new(&exe);
        cmd.args(&pre);
        if let Some(h) = self.job_home().filter(|h| h.is_dir()) {
            cmd.cwd(h);
        }
        for (k, v) in self.job_env().into_iter().chain(self.job_instance_env(id)) {
            match v {
                Some(v) => cmd.env(k, v),
                None => cmd.env_remove(k),
            }
        }
        cmd.env("TERM", "xterm-256color");
        for (k, v) in &c.env {
            cmd.env(k, v);
        }
        let mut child = match pair.slave.spawn_command(cmd) {
            Ok(c) => c,
            Err(e) => return Ran::CantStart(e.to_string()),
        };
        drop(pair.slave);
        #[cfg(windows)]
        let job = child.as_raw_handle().and_then(crate::proc::win::Job::holding);
        #[cfg(unix)]
        let pid = child.process_id().unwrap_or(0);
        let mut killer = child.clone_killer();
        let (Ok(mut reader), Ok(mut writer)) = (pair.master.try_clone_reader(), pair.master.take_writer()) else {
            let _ = killer.kill();
            return Ran::CantStart("its terminal could not be opened".into());
        };
        let (in_tx, in_rx) = std::sync::mpsc::channel::<Vec<u8>>();
        let answer = in_tx.clone();
        {
            let mut st = self.lock();
            if let Some(r) = st.setup.get(id) {
                r.input = Some(in_tx);
            }
        }
        std::thread::spawn(move || {
            while let Ok(b) = in_rx.recv() {
                if writer.write_all(&b).and_then(|_| writer.flush()).is_err() {
                    break;
                }
            }
        });
        let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Vec<u8>>();
        std::thread::spawn(move || {
            let mut buf = vec![0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let b = buf[..n].to_vec();
                        // A terminal is asked where its cursor is (ConPTY asks before it shows anything): at the top.
                        if b.windows(4).any(|w| w == b"\x1b[6n") {
                            let _ = answer.send(b"\x1b[1;1R".to_vec());
                        }
                        if out_tx.send(b).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        let (done_tx, mut done_rx) = tokio::sync::oneshot::channel::<i32>();
        std::thread::spawn(move || {
            let code = child.wait().map(|s| s.exit_code() as i32).unwrap_or(-1);
            let _ = done_tx.send(code);
        });
        let end_tree = |killer: &mut Box<dyn portable_pty::ChildKiller + Send + std::marker::Sync>| {
            #[cfg(unix)]
            if pid > 0 {
                // SAFETY: killpg has no memory effects; the sign-in leads its own session and group.
                unsafe {
                    libc::killpg(pid as libc::pid_t, libc::SIGKILL);
                }
            }
            #[cfg(windows)]
            if let Some(j) = &job {
                j.terminate();
            }
            let _ = killer.kill();
        };
        let mut out = Lines::new(self, id, step);
        let mut pending = String::new();
        let mut exit: Option<i32> = None;
        let mut open = true;
        let ran = loop {
            tokio::select! {
                b = out_rx.recv(), if open => match b {
                    Some(b) => {
                        pending.push_str(&String::from_utf8_lossy(&b));
                        // Whole lines go in; what is left is a prompt waiting on the person, read as one too.
                        let (whole, rest) = match pending.rfind('\n') {
                            Some(i) => (pending[..=i].to_string(), pending[i + 1..].to_string()),
                            None => (String::new(), pending.clone()),
                        };
                        let typed = self.lock().setup.get(id).map(|r| r.typed.clone()).unwrap_or_default();
                        if !whole.is_empty() {
                            let mut lines = text::clean(&whole);
                            lines.pop();
                            for l in lines {
                                self.read_signin(id, &l, false);
                                out.push(l, &typed);
                            }
                        }
                        pending = rest;
                        let prompt = text::clean(&pending).pop().unwrap_or_default();
                        if !prompt.trim().is_empty() {
                            self.read_signin(id, &prompt, true);
                        }
                        out.prompt(prompt, &typed);
                    }
                    None => open = false,
                },
                code = &mut done_rx, if exit.is_none() => {
                    exit = Some(code.unwrap_or(-1));
                    // What it printed last is still in its terminal: read a moment more.
                    if !open { break Ran::Exit(exit.unwrap_or(-1)); }
                    out.flush();
                }
                _ = tokio::time::sleep(Duration::from_millis(300)), if exit.is_some() => break Ran::Exit(exit.unwrap_or(-1)),
                _ = stopped(stop) => {
                    end_tree(&mut killer);
                    break Ran::Stopped;
                }
                _ = tokio::time::sleep_until(deadline) => {
                    end_tree(&mut killer);
                    break Ran::TimedOut;
                }
                _ = out.due() => out.flush(),
            }
            if !open && let Some(code) = exit {
                break Ran::Exit(code);
            }
        };
        if !matches!(ran, Ran::Exit(_)) {
            end_tree(&mut killer);
        }
        // The pty's master goes with this function: the sign-in's terminal is closed.
        drop(pair.master);
        let typed = self.lock().setup.get(id).map(|r| r.typed.clone()).unwrap_or_default();
        out.prompt(String::new(), &typed);
        out.flush();
        ran
    }

    /// What a sign-in's line asks of the person: its address, code, and a question waiting on them.
    fn read_signin(&self, id: &str, line: &str, prompt: bool) {
        // What the person typed, echoed by the terminal, is never read as the agent's.
        let typed = self.lock().setup.get(id).map(|r| r.typed.clone()).unwrap_or_default();
        let line = &text::scrub(line, &typed);
        let link = text::link(line);
        let code = text::code(line);
        let asks = prompt && text::asks(line);
        if link.is_none() && code.is_none() && !asks {
            return;
        }
        self.job_change(id, |j| {
            if let Some(l) = link {
                j.link = Some(cap_chars(&l, 2_000));
            }
            if let Some(c) = code {
                j.code = Some(c);
            }
            if asks {
                j.asks = Some(cap_chars(text::scrub(line.trim(), &typed).trim_end_matches(['>', ':', ' ']), 200));
            }
        });
    }
}

/// Resolves once the job is asked to stop.
async fn stopped(stop: &mut watch::Receiver<bool>) {
    let _ = stop.wait_for(|s| *s).await;
}

enum Ran {
    Exit(i32),
    Stopped,
    TimedOut,
    CantStart(String),
}

/// A step's output as it comes, sent at most every 150 ms (a timer only while lines wait).
struct Lines<'a> {
    engine: &'a Engine,
    id: String,
    step: usize,
    waiting: Vec<String>,
    prompt: Option<String>,
    shown_prompt: bool,
    due: Option<tokio::time::Instant>,
}

impl<'a> Lines<'a> {
    fn new(engine: &'a Engine, id: &str, step: usize) -> Lines<'a> {
        Lines { engine, id: id.to_string(), step, waiting: vec![], prompt: None, shown_prompt: false, due: None }
    }

    fn push(&mut self, line: String, typed: &[String]) {
        self.waiting.push(cap_chars(&text::scrub(&line, typed), AGENT_JOB_LINE_CHARS));
        self.due.get_or_insert_with(|| tokio::time::Instant::now() + Duration::from_millis(150));
    }

    /// The line it is on and has not ended (a question waiting), shown last until it ends.
    fn prompt(&mut self, line: String, typed: &[String]) {
        let line = cap_chars(&text::scrub(&line, typed), AGENT_JOB_LINE_CHARS);
        if self.prompt.as_deref() != Some(line.as_str()) {
            self.prompt = Some(line);
            self.due.get_or_insert_with(|| tokio::time::Instant::now() + Duration::from_millis(150));
        }
    }

    fn due(&self) -> impl std::future::Future<Output = ()> + use<> {
        let due = self.due;
        async move {
            match due {
                Some(t) => tokio::time::sleep_until(t).await,
                None => std::future::pending().await,
            }
        }
    }

    fn flush(&mut self) {
        self.due = None;
        let waiting = std::mem::take(&mut self.waiting);
        let prompt = self.prompt.clone();
        let had = self.shown_prompt;
        if waiting.is_empty() && prompt.is_none() {
            return;
        }
        let mut shown = false;
        self.engine.job_step(&self.id, self.step, |s| {
            if had {
                s.output.pop();
            }
            s.output.extend(waiting);
            if let Some(p) = prompt.filter(|p| !p.trim().is_empty()) {
                s.output.push(p);
                shown = true;
            }
            let over = s.output.len().saturating_sub(AGENT_JOB_LINES);
            s.output.drain(..over);
        });
        self.shown_prompt = shown;
    }
}

impl State {
    /// AGENTS-06: a reply found the agent's sign-in had stopped working, while it was signed in before.
    pub(crate) fn sign_in_stopped(&mut self, agent: &str) {
        if let Some(a) = self.agents.iter_mut().find(|a| a.id == agent)
            && a.installed
            && a.problem.is_none()
        {
            a.signed_out_at = Some(now_ms());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_folder_is_said_as_a_tilde() {
        let h = PathBuf::from(if cfg!(windows) { r"C:\Users\dev" } else { "/home/dev" });
        let p = h.join(".local").join("bin").join("claude");
        assert!(tilde(&p, Some(&h)).starts_with("~"));
        assert!(
            !tilde(&PathBuf::from(if cfg!(windows) { r"C:\Users\devon\x" } else { "/home/devon/x" }), Some(&h))
                .starts_with('~')
        );
    }
}
