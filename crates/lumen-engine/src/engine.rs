//! The engine's state, its connections and every method.
//!
//! One lock holds the state. Every change happens under it and is sent as an event under it, so
//! events go out in the order the state changed. Sending never waits: a connection whose queue is
//! full is dropped. While a connection's request is being handled, events for it are held and
//! sent right after the reply, so a reply always comes before the events it caused.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};

use lumen_proto::*;
use serde_json::Value;
use tokio::sync::{Notify, mpsc};
use tokio_tungstenite::tungstenite::Utf8Bytes;

use crate::{
    agents::{AgentDriver, drivers},
    git,
    proc::{Search, display_path},
    remote::{RemoteRt, Tls},
    run::RunRt,
    store::{DeviceRecord, Store, ThreadRecord},
    util::{Clock, new_id, now_ms, random_chars, title_from},
};

/// Frames a connection may have waiting before it counts as too slow and is dropped.
pub const CONN_QUEUE: usize = 4096;
/// Frames held for a connection while one of its requests is handled.
const HOLD_CAP: usize = 16_384;
/// Messages a thread may have queued.
pub const QUEUE_CAP: usize = 100;
/// AGENTS-11: how long a running agent has to say it took a new access level before the engine holds it there.
const ACCESS_ANSWER: std::time::Duration = std::time::Duration::from_secs(2);
/// The colours a new project's square takes, in turn.
const COLORS: &[&str] = &["#2f9e8f", "#c2410c", "#7c3aed", "#2563eb", "#b45309", "#be185d", "#4d7c0f", "#0e7490"];

#[derive(Debug, Clone)]
pub struct Config {
    /// The data folder.
    pub home: PathBuf,
    /// Turns the scripted agent on: tests and checkers only (`--fake-agent`), and with it every outside service is a
    /// stand-in. The app as built for people never has it (round 26, Sam's 50).
    pub fake_agent: bool,
    /// Where agent programs are looked for.
    pub search: Search,
    /// Frames a connection may have waiting before it is dropped as too slow.
    pub conn_queue: usize,
    /// The wall clock for pairing codes and devices.
    pub clock: Clock,
    /// Where the remote listener binds: every interface (0.0.0.0), or 127.0.0.1 in tests.
    pub remote_bind: std::net::IpAddr,
    /// The remote listener's port: `None` takes the port it had last time, then 47611, then any free one; `Some(0)`
    /// the last one, then any free one (never 47611); `Some(p)` that port.
    pub remote_port: Option<u16>,
    /// Takes the local-only method `test.clock`, which moves the clock on (for end-to-end checks of Send Later and
    /// snoozes that must not wait). Never on in an app.
    pub test_clock: bool,
    /// Override the OS idle probe in isolated tests only.
    pub test_desktop: Option<fn() -> Option<std::time::Duration>>,
    /// r24-tailscale: whether Tailscale is read (`tailscale.rs`). Off unless the app asks or a test names a stand-in.
    pub tailscale: crate::tailscale::Read,
    /// The shell a terminal starts in place of the person's, with its arguments: for tests.
    pub terminal_shell: Option<Vec<String>>,
    /// UPDATES.md: how this engine updates; none in tests.
    pub updates: crate::update::Setup,
    /// The time zone schedules read (SCHEDULES.md): the system's, or a test's.
    pub zone: crate::schedules::Zone,
    /// AGENTSETUP.md: the home folder agents' installers write into; the person's own when `None` (tests give one).
    pub setup_home: Option<PathBuf>,
    /// JOIN.md: Lumen's account service (Lumen's relay), as this build names it; a test's stand-in in tests.
    pub lumen_service: Option<String>,
    /// PROTOCOL-2.md, "Keeping the computer awake": really hold the computer awake while agents work. Off in tests,
    /// which see only whether it would.
    pub keep_awake: bool,
    /// PROTOCOL-2.md, "Agents that outlive a restart": the program a keeper runs as (`<program> keep <folder>`, this
    /// engine's own). `None`: agents run as the engine's own children and end with it (tests, unless they ask).
    pub keeper: Option<PathBuf>,
    /// CHANNELS.md: where Telegram, Discord and Slack are (a test's stand-ins in tests; stand-ins only with the fake
    /// agent).
    pub services: crate::bots::Services,
    /// PROJECTS.md: `-c` settings git clone is given after Lumen's own, for tests (a local bare repository in place
    /// of a remote one). None in an app.
    pub clone_config: Vec<String>,
    /// PROJECTS.md: an engine no app started (a server with nobody at it): where new projects go is its suggested
    /// folder until it is chosen, since no app there can choose it.
    pub projects_home_default: bool,
    /// CLOUD.md: a local stand-in for the providers' APIs (`LUMEN_CLOUD_STANDIN`), loopback http only.
    pub cloud_standin: Option<String>,
    /// CLOUD.md round 22: SSH to her own machines; the system's OpenSSH when `None` (none at all with a stand-in).
    /// Tests give a fake.
    pub cloud_ssh: Option<std::sync::Arc<dyn crate::cloud::ssh::Ssh>>,
    /// GITHUB.md: a local stand-in for GitHub's sign-in and API (`LUMEN_GITHUB_STANDIN`), loopback http only; tests
    /// only. None in an app: GitHub itself.
    pub github_standin: Option<String>,
    /// CLOUD.md: the folder a machine's paths are under for its restarts (`/`; a test's folder in tests).
    pub upkeep_root: Option<PathBuf>,
    /// IMPORT.md: the home folder other apps' histories are read from; the person's own when `None` (tests give one).
    pub import_home: Option<PathBuf>,
    /// TOOLS.md (round 16): read her MCP servers' icons over a connection of the engine's own. Off in tests unless a
    /// test asks (a test's server command must never be started by the engine on its own).
    pub mcp_icons: bool,
    /// Round 18, lane warm (`warm.rs`): keep an ACP agent's process between a thread's turns, and how long an idle one
    /// is kept. On, ten minutes, in an app; a test may turn it off to time or check the fresh start.
    pub warm: bool,
    pub warm_idle: std::time::Duration,
    /// Round 23 (`naming.rs`): name a new thread after its first reply with one small request to its own agent. On in
    /// an app (the setting `nameThreads` can still turn it off); off in tests unless a test asks, since the request is
    /// one more start of the thread's agent that a test's script and its counts don't expect.
    pub naming: bool,
    /// ADDONS.md: every add-on fetch goes to this stand-in (`127.0.0.1:port`, plain http) after its checks. Tests only;
    /// never read from the environment.
    pub addon_fetch_standin: Option<String>,
    /// Round 19 (addfix): when an agent's look had to fall back to a list with no effort levels (OpenCode's
    /// `opencode models`), the engine reads it again by itself after each of these waits until it has levels.
    pub levels_again: Vec<std::time::Duration>,
    /// R20-PQ-IDS, tests only: this engine stands in for one from before round 20 in the set and on the remote
    /// listener: no post-quantum key, none of its proofs sent or checked, and what it hears kept as an older engine
    /// keeps it (no `pqsig`, no `pq`, a `pqkey` read as `unknown`).
    pub test_before_pq: bool,
    /// r22-updates (`setup/updates.rs`): the npm registry each agent's newest version is read from. None reads none
    /// (tests, unless they give a stand-in; `LUMEN_NEXT_NPM_REGISTRY` names one); an app's engine gives npm's own.
    pub agent_registry: Option<String>,
    /// r22-updates: how often an update by itself is looked for (a minute), and the newest versions (six hours).
    pub agent_update_tick: std::time::Duration,
    pub agent_latest_every: std::time::Duration,
}

impl Config {
    pub fn new(home: PathBuf) -> Config {
        Config {
            home,
            fake_agent: false,
            search: Search::default(),
            conn_queue: CONN_QUEUE,
            clock: Clock::system(),
            remote_bind: std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED),
            remote_port: None,
            test_clock: false,
            test_desktop: None,
            tailscale: crate::tailscale::Read::from_env(crate::tailscale::Read::Off),
            terminal_shell: None,
            updates: crate::update::Setup::none(),
            zone: Default::default(),
            setup_home: None,
            services: crate::bots::Services::default(),
            lumen_service: lumen_relay_link::account::built_in_service(),
            keep_awake: false,
            keeper: None,
            clone_config: Vec::new(),
            projects_home_default: false,
            cloud_standin: std::env::var("LUMEN_CLOUD_STANDIN").ok().filter(|v| !v.is_empty()),
            cloud_ssh: None,
            github_standin: std::env::var("LUMEN_GITHUB_STANDIN").ok().filter(|v| !v.is_empty()),
            mcp_icons: true,
            upkeep_root: None,
            import_home: None,
            warm: true,
            warm_idle: crate::warm::IDLE,
            naming: true,
            addon_fetch_standin: None,
            levels_again: crate::probe::LEVELS_AGAIN.to_vec(),
            test_before_pq: false,
            agent_registry: std::env::var("LUMEN_NEXT_NPM_REGISTRY").ok().filter(|v| !v.is_empty()),
            agent_update_tick: std::time::Duration::from_secs(60),
            agent_latest_every: std::time::Duration::from_secs(AGENT_LATEST_HOURS * 3600),
        }
    }
}

#[derive(Debug)]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
}

impl ApiError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        ApiError { code, message: message.into() }
    }
    pub fn bad(m: impl Into<String>) -> Self {
        Self::new(ErrorCode::BadRequest, m)
    }
    pub fn not_found(m: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, m)
    }
    pub fn conflict(m: impl Into<String>) -> Self {
        Self::new(ErrorCode::Conflict, m)
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

pub(crate) struct Conn {
    tx: mpsc::Sender<Utf8Bytes>,
    pub synced: bool,
    pub open: HashSet<Id>,
    /// Requests whose events are held until their replies; the events wait in `held`.
    holds: u32,
    held: Vec<Utf8Bytes>,
    held_since: Option<std::time::Instant>,
    closed: Arc<Notify>,
    /// The paired device this connection is, or `None` for a local connection (127.0.0.1 with the local token).
    pub device: Option<Id>,
    /// CRYPTO.md "Links": a connection over TLS (a device's, a link's): whether it agreed on the post-quantum hybrid.
    /// `None` for a local connection, which has no TLS.
    pub pq: Option<bool>,
}

impl Conn {
    pub(crate) fn backlog(&self) -> Option<(usize, std::time::Duration)> {
        self.held_since.map(|since| (self.held.len(), since.elapsed()))
    }

    fn take_held(&mut self) -> Vec<Utf8Bytes> {
        if let Some((n, age)) = self.backlog() && age.as_secs() >= 3 {
            eprintln!("lumen-engine: released {n} queued frames after {} ms", age.as_millis());
        }
        self.held_since = None;
        std::mem::take(&mut self.held)
    }


    /// Queues a frame; false when the connection is too slow and must go.
    fn push(&mut self, f: Utf8Bytes) -> bool {
        if self.holds == 0 {
            return self.tx.try_send(f).is_ok();
        }
        if self.held.len() >= HOLD_CAP {
            return false;
        }
        self.held_since.get_or_insert_with(std::time::Instant::now);
        self.held.push(f);
        true
    }
}

/// A request handled beside the others (it may take a while, as git can): its events are held only from the moment
/// it takes the hold, just before it changes anything, so a long wait for git holds nothing back.
pub(crate) struct Late {
    pub conn: u64,
    taken: std::sync::atomic::AtomicBool,
    acquired: Notify,
}

impl Late {
    pub fn new(conn: u64) -> Late {
        Late { conn, taken: std::sync::atomic::AtomicBool::new(false), acquired: Notify::new() }
    }
    /// A slow parallel operation must not silently hold the entire event
    /// stream after it starts committing changes. Time only the actual hold.
    pub async fn finish(&self, engine: &Arc<Engine>, method: &str, work: impl Future<Output = Utf8Bytes>) {
        tokio::pin!(work);
        let limit = crate::server::line_limit();
        let expiry = async {
            self.acquired.notified().await;
            tokio::time::sleep(limit).await;
        };
        tokio::select! {
            frame = &mut work => engine.reply(self.conn, frame, self.taken()),
            _ = expiry => {
                engine.release_hold(self.conn);
                engine.note_slow(method);
                engine.reply(self.conn, work.await, false);
            }
        }
    }

    pub fn taken(&self) -> bool {
        self.taken.load(std::sync::atomic::Ordering::SeqCst)
    }
}

pub(crate) struct ThreadRt {
    pub rec: ThreadRecord,
    pub run: Option<RunRt>,
    /// A git operation is changing its files (a restore, a merge…): nothing runs meanwhile.
    pub busy: bool,
}

impl ThreadRt {
    // Project transient state for subscribers, reconnects and thread.open. Never save
    // it to the thread record, so stopping or losing the run also clears it.
    fn live_shell(&self) -> ThreadShell {
        let mut shell = self.rec.shell.clone();
        if base_of(&shell.agent_id) == "claude" {
            shell.compact_window = shell.compact_window.or(self.rec.context_options.window);
        }
        shell.can_compact &= !self.rec.brief && !self.rec.fork_session
            && self.rec.session.is_some() && self.rec.session_agent.as_ref() == Some(&shell.agent_id);
        shell.compacting = self.run.as_ref().is_some_and(|run| run.compacting);
        shell
    }
}

pub(crate) struct State {
    pub seq: u64,
    pub machine: Machine,
    pub projects: HashMap<Id, Project>,
    pub threads: HashMap<Id, ThreadRt>,
    pub writers: HashMap<Id, tokio::sync::watch::Sender<()>>,
    pub agents: Vec<Agent>,
    pub usage: Vec<Usage>,
    pub(crate) conns: HashMap<u64, Conn>,
    pub(crate) desktop: crate::desktop::Presence,
    next_conn: u64,
    pub repo_commits: HashSet<PathBuf>,
    /// (scope, owner, tool, key)
    pub grants: HashSet<(String, String, String, String)>,
    /// pending id -> thread id
    pub pending_index: HashMap<Id, Id>,
    pub next_run: u64,
    /// Paired devices, by id.
    pub devices: HashMap<Id, DeviceRecord>,
    /// CRYPTO.md "Links": who has connected post-quantum, for the downgrade guard.
    pub pq: crate::pq::PqMemory,
    pub remote: RemoteRt,
    pub store: Store,
    pub clock: Clock,
    pub prompts: Vec<SavedPrompt>,
    /// Each agent's own slash commands.
    pub agent_commands: HashMap<String, Vec<SlashCommand>>,
    pub acp_models: crate::agents::acp::catalogue::Cache,
    /// Bind the in-memory Antigravity picker to the same identity as the disk cache.
    pub agy_scopes: HashMap<String, PathBuf>,
    /// Each project's git state as last sent.
    pub git_last: HashMap<Id, GitState>,
    /// PREVIEW.md: the threads' folders watched for a pane, by connection and thread.
    pub(crate) preview_watches: crate::preview::watch::Watches,
    /// When a run last found each agent with a problem (a probe from before then does not clear it).
    pub problem_at: HashMap<String, Time>,
    /// Terminals in threads (`terminal.rs`).
    pub terms: crate::terminal::Terms,
    /// SETTINGS.md.
    pub settings: Settings,
    /// The host name's first label: the engine's own addresses use it, whatever Settings calls the computer.
    pub host: String,
    /// MEMORY.md: each project's memory by project id, with those of projects removed from the list.
    pub memories: HashMap<Id, crate::memory::MemoryRec>,
    /// PUSH.md: the devices' registrations and the pushed alerts that stand.
    pub(crate) push: crate::push::Tap,
    /// LIVE.md (round 23): the live cards' set.
    pub(crate) live: crate::live_card::LiveTap,
    /// BOTS.md.
    pub bots: crate::bots::BotsSt,
    /// SET.md: the set of her devices and computers.
    pub(crate) set: crate::set::SetRt,
    /// SCHEDULES.md.
    pub schedules: crate::schedules::Schedules,
    /// THEMES.md: the kept themes, their versions and deletions.
    pub themes: crate::themes::ThemesSt,
    /// AGENTSETUP.md: installs, updates and sign-ins.
    pub(crate) setup: crate::setup::SetupSt,
    /// TOOLS.md: Lumen's tools for agents and her own MCP servers.
    pub(crate) tools: crate::tools::ToolsSt,
    /// r22-reach: what reaching her other computers keeps (reach/mod.rs).
    pub(crate) reach: crate::reach::ReachSt,
    pub(crate) computer: crate::computer::ComputerSt,
    /// PROTOCOL-2.md, "Spend and budgets": the ledger.
    pub(crate) ledger: crate::spend::Ledger,
    /// CHANNELS.md: bots on Telegram, Discord and Slack; webhooks; the repositories bots work on.
    pub(crate) channels: crate::bots::channels::ChanSt,
    pub(crate) hooks: crate::bots::HooksSt,
    pub(crate) repos: crate::bots::ReposSt,
    /// PROJECTS.md: clones.
    pub(crate) projects_more: crate::projects::ProjectsSt,
    /// ADDONS.md (round 19, lane logic): add-ons' logic.
    pub addon_logic: crate::addons::logic::LogicSt,
    /// Round 19 (addfix): the agents being read again for their effort levels (`probe::Engine::levels_again`).
    pub levels_again: std::collections::HashSet<String>,
}

pub struct Engine {
    pub(crate) st: Mutex<State>,
    pub(crate) store: Store,
    pub(crate) token: String,
    pub(crate) info: EngineInfo,
    pub(crate) home: PathBuf,
    pub(crate) search: Search,
    /// The agents' drivers, in the order they are listed; ACP agents come and go (`acp.put`, `acp.remove`).
    pub(crate) drivers: std::sync::RwLock<Vec<Arc<dyn AgentDriver>>>,
    /// When this engine started, for Settings' About.
    pub(crate) started_at: Time,
    pub(crate) conn_queue: usize,
    /// Told when a snooze is set, so the one snooze timer is set again.
    pub(crate) snooze: Notify,
    pub(crate) usage_refresh: std::sync::Arc<tokio::sync::Mutex<()>>,
    /// Run tasks still going (a stopped run's task lives on until its agent's tree is ended).
    pub(crate) runs_alive: std::sync::atomic::AtomicUsize,
    pub(crate) runs_gone: Notify,
    /// The remote listener's certificate, made when it is first turned on.
    pub(crate) tls: Mutex<Option<Tls>>,
    /// PROTOCOL.md "A held engine": its own files that are there but cannot be read, held rather than made again.
    pub(crate) held: Mutex<Vec<Held>>,
    pub(crate) clock: Clock,
    pub(crate) remote_bind: std::net::IpAddr,
    pub(crate) remote_port: Option<u16>,
    /// Connections on the remote listener that have not said who they are yet.
    pub(crate) unauthed: std::sync::atomic::AtomicUsize,
    /// The remote listener was on when the engine last stopped: [`crate::start`] turns it on again.
    pub(crate) remote_was_on: std::sync::atomic::AtomicBool,
    /// Attachments being uploaded.
    pub(crate) uploads: Mutex<crate::attach::Uploads>,
    /// The GitHub CLI's state, and when it was read.
    pub(crate) gh: Mutex<Option<(std::time::Instant, GhState)>>,
    /// The engine is shutting down: nothing new starts.
    pub(crate) closing: std::sync::atomic::AtomicBool,
    /// `test.clock` is taken.
    pub(crate) test_clock: bool,
    /// r24-tailscale: whether and how Tailscale is read.
    pub(crate) tailscale_read: crate::tailscale::Read,
    /// The person's choices about notices (NOTIFY.md). Locked after the state, never before it.
    pub(crate) alerts: Mutex<AlertSettings>,
    /// MEMORY.md: answers to offers, one at a time.
    pub(crate) offer_lock: tokio::sync::Mutex<()>,
    /// ACCOUNT.md: the account, locked on its own and never while the state is.
    pub(crate) account: Mutex<crate::account::AccountRt>,
    /// JOIN.md: Lumen's account service as this build (or a test) names it.
    pub(crate) lumen_service: Option<String>,
    /// PREVIEW.md: forwards, answers being read and WebSockets.
    pub(crate) preview: crate::preview::PreviewRt,
    /// UPDATES.md.
    pub(crate) updates: crate::update::Updates,
    /// The time zone schedules read.
    pub(crate) zone: crate::schedules::Zone,
    /// REMOTE.md "Once only": the sendIds taken (once.rs).
    pub once: crate::once::Ledger,
    /// GITHUB.md: watched pull requests, the sign-in and what gh said lately.
    pub(crate) github: crate::github::GithubRt,
    /// Round 17 (github): pictures and links' chips (`ghlook.rs`).
    pub(crate) look: crate::ghlook::LookRt,
    /// PROTOCOL-2.md, "Keeping the computer awake".
    pub(crate) awake: crate::awake::Awake,
    /// PROTOCOL-2.md, "Agents that outlive a restart": the keeper's program, where agents are kept.
    pub(crate) keeper: Option<PathBuf>,
    /// Round 18, lane warm: agent processes kept between a thread's turns (`warm.rs`).
    pub warm: Arc<crate::warm::Warm>,
    pub(crate) warm_on: bool,
    /// `Config::naming`: new threads are named (`naming.rs`).
    pub(crate) naming_on: bool,
    /// ADDONS.md: the add-ons (`addons/mod.rs`, the internal API other lanes build on).
    pub addons: std::sync::Arc<crate::addons::Addons>,
    /// ADDONS.md: a stand-in for every host `addon.fetch` reaches (`127.0.0.1:port`, plain http), tests only.
    pub(crate) addon_fetch_standin: Option<String>,
    pub(crate) levels_again: Vec<std::time::Duration>,
    /// r22-updates (`setup/updates.rs`).
    pub(crate) agent_registry: Option<String>,
    /// With the fake agent (tests, checkers) only an address on this computer is called.
    pub(crate) agent_registry_standins_only: bool,
    pub(crate) agent_update_tick: std::time::Duration,
    pub(crate) agent_latest_every: std::time::Duration,
    /// `agent.checkLatest`: look now.
    pub(crate) agent_look_now: Notify,
    /// The engine is ending for a restart: its kept agents go on.
    pub(crate) leaving: Arc<std::sync::atomic::AtomicBool>,
    /// HEALTH.md: Repair by itself, Done by itself, and a restart asked for.
    pub(crate) health: crate::setup::health::HealthRt,
    /// CLOUD.md: her cloud servers, and this machine's restarts.
    pub(crate) cloud: crate::cloud::CloudRt,
    pub(crate) upkeep: crate::upkeep::UpkeepRt,
    /// IMPORT.md: the import running now or last, and where other apps' histories are read from.
    pub(crate) import: crate::import::ImportRt,
    pub(crate) import_home: Option<PathBuf>,
}

/// Counts a run task while it lives.
pub(crate) struct RunAlive(pub(crate) Arc<Engine>);

impl Drop for RunAlive {
    fn drop(&mut self) {
        if self.0.runs_alive.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) == 1 {
            self.0.runs_gone.notify_waiters();
        }
        self.0.awake.follow(&self.0.runs_alive);
    }
}

impl State {
    /// Sends an event to every connection that wants it. Never waits.
    pub fn emit(&mut self, ev: Event) {
        // r22-updates: every list of agents goes out with its update fields as they are known now.
        let ev = match ev {
            Event::Agents(mut e) => {
                crate::setup::updates::dress(&self.setup.upd, &mut self.agents);
                crate::setup::updates::dress(&self.setup.upd, &mut e.agents);
                Event::Agents(e)
            }
            ev => ev,
        };
        self.push_seen(&ev);
        let live = self.live_seen(&ev);
        crate::addons::logic::hooks::seen(self, &ev);
        self.send_event(ev);
        // LIVE.md: the live set an event changed goes out after that event, as every event goes out after the reply to
        // the method that caused it (an emit inside live_seen sent `live` ahead of the shell it came from).
        if live {
            let now = self.clock.now();
            self.live_flush(now);
        }
    }

    /// Sends one event to the connections that want it, after the bots' and side chats' reroutes.
    fn send_event(&mut self, ev: Event) {
        let Some(ev) = crate::bots::reroute(self, ev) else { return };
        let Some(ev) = crate::side::reroute(self, ev) else { return };
        self.seq += 1;
        let seq = self.seq;
        let tid = ev.thread_id().map(str::to_owned);
        // r17-rerunfix: a side thread's shell also goes to a connection that has the side thread itself open (a window
        // of its own, a watcher), not only to those with the thread it is beside: one that opened only the side thread
        // never heard its run end and showed it working for good.
        let side_id = match &ev {
            Event::Side(s) => Some(s.side.id.clone()),
            _ => None,
        };
        let quiet_phone = match &ev {
            Event::Alert(a) => self.desktop.hold(&a.alert),
            Event::AddonNotify(_) => self.desktop.active(),
            _ => false,
        };
        let mut frame: Option<Utf8Bytes> = None;
        let mut dead = Vec::new();
        for (cid, c) in self.conns.iter_mut() {
            if c.device.as_deref().is_some_and(|d| !self.set.loaded || !self.set.is_member(d)) {
                continue;
            }
            if quiet_phone && c.device.is_some() && !self.set.is_peer_conn(*cid) {
                continue;
            }
            let wants = match &tid {
                Some(t) => c.open.contains(t) || side_id.as_ref().is_some_and(|s| c.open.contains(s)),
                None => c.synced,
            };
            if !wants {
                continue;
            }
            let f = frame.get_or_insert_with(|| Utf8Bytes::from(ev.to_frame_json(seq))).clone();
            if !c.push(f) {
                dead.push(*cid);
            }
        }
        // Guest frames are built separately. A new event can never fall through to the owner's frame.
        if !self.set.guests.is_empty() {
            crate::set::door::send_guests(self, &ev, seq);
        }
        for d in dead {
            self.drop_conn(d);
        }
    }

    pub fn drop_conn(&mut self, id: u64) {
        self.desktop.disconnected(id);
        if let Some(c) = self.conns.remove(&id) {
            if c.tx.capacity() == 0 || c.held.len() >= HOLD_CAP {
                eprintln!("lumen-engine: dropping a full live queue (paired={}, held={}, open={})",
                    c.device.is_some(), c.held.len(), c.open.len());
            }
            c.closed.notify_one();
            self.device_left(c.device);
        }
        self.preview_watches.retain(|(c, _), _| *c != id);
    }

    /// Queues a frame for one connection; false when it is not there, or was too slow and is dropped now.
    pub(crate) fn push_to(&mut self, id: u64, f: Utf8Bytes) -> bool {
        let Some(c) = self.conns.get_mut(&id) else { return false };
        if c.push(f) {
            return true;
        }
        self.drop_conn(id);
        false
    }

    /// Takes a connection out without cutting it: what it has queued is still sent, then it closes.
    pub fn release_conn(&mut self, id: u64) {
        if let Some(c) = self.conns.remove(&id) {
            self.device_left(c.device);
        }
        self.preview_watches.retain(|(c, _), _| *c != id);
    }

    /// A device's connection went: when it was its last, it is offline now, seen last now.
    fn device_left(&mut self, device: Option<Id>) {
        let Some(d) = device else { return };
        if self.conns.values().any(|c| c.device.as_deref() == Some(d.as_str())) {
            return;
        }
        if let Some(rec) = self.devices.get_mut(&d) {
            rec.last_seen_at = Some(self.clock.now());
            let rec = rec.clone();
            self.store.put_device(&rec);
            self.emit_remote();
        }
    }

    /// The devices connected now (a device may be listed more than once).
    pub(crate) fn conn_devices(&self) -> impl Iterator<Item = &str> {
        self.conns.values().filter_map(|c| c.device.as_deref())
    }

    /// Drops the connections of one device (`Some`) or of every device (`None`).
    pub(crate) fn drop_device_conns(&mut self, device: Option<&str>) {
        let ids: Vec<u64> = self
            .conns
            .iter()
            .filter(|(_, c)| c.device.as_deref().is_some_and(|d| device.is_none_or(|x| x == d)))
            .map(|(k, _)| *k)
            .collect();
        for id in ids {
            self.drop_conn(id);
        }
    }

    /// Drops a forgotten device's connections, except `keep` (closed by its owner after its reply). The kept one
    /// stays marked as the device, so nothing meant for local connections reaches it meanwhile.
    pub(crate) fn drop_device_conns_except(&mut self, device: &str, keep: Option<u64>) {
        let ids: Vec<u64> = self
            .conns
            .iter()
            .filter(|(k, c)| Some(**k) != keep && c.device.as_deref() == Some(device))
            .map(|(k, _)| *k)
            .collect();
        for id in ids {
            self.drop_conn(id);
        }
    }

    pub fn is_open_anywhere(&self, tid: &str) -> bool {
        self.conns.iter().any(|(id, c)| c.open.contains(tid) && !self.conn_is_guest(*id))
    }

    pub fn thread(&mut self, id: &str) -> ApiResult<&mut ThreadRt> {
        self.threads.get_mut(id).ok_or_else(|| ApiError::not_found(format!("no thread {id}")))
    }

    /// Adds an entry at the end of a thread and sends it.
    pub fn add_entry(&mut self, tid: &str, entry: Entry) {
        let Some(t) = self.threads.get_mut(tid) else { return };
        let ord = t.rec.next_ord;
        t.rec.next_ord += 1;
        t.rec.shell.updated_at = now_ms();
        self.store.put_entry(tid, ord, &entry);
        self.store.put_thread(&t.rec);
        self.emit(Event::Entry(EntryEvent { thread_id: tid.to_string(), entry }));
    }

    pub fn emit_shell(&mut self, store: &Store, tid: &str, persist: bool) {
        if !self.threads.contains_key(tid) {
            return;
        }
        // Round 15: no device is told of a request the thread no longer holds (needs.rs); round 19: an add-on's
        // request is held as an agent's is.
        let persist = crate::needs::square_in(self, tid, now_ms()) || persist;
        let t = &self.threads[tid];
        if persist {
            store.put_thread(&t.rec);
        }
        // r19-spawn: while a helper of it waits for her, it asks (`spawn::lift`).
        let thread = crate::spawn::lift(self, t.live_shell());
        self.emit(Event::Shell(ShellEvent { thread }));
        crate::spawn::shell_went(self, store, tid);
        // r22-reach: an agent started here for another computer's thread tells it how it stands.
        crate::reach::there::shell_moved(self, tid);
    }

    /// Recounts a project's working threads and sends it when the count changed.
    pub fn recount_working(&mut self, project_id: Option<&str>) {
        let Some(pid) = project_id else { return };
        let n = self
            .threads
            .values()
            .filter(|t| t.rec.shell.project_id.as_deref() == Some(pid) && t.rec.shell.run == RunState::Working)
            .count() as u32;
        if let Some(p) = self.projects.get_mut(pid)
            && p.working != n
        {
            p.working = n;
            let project = p.clone();
            self.emit(Event::Project(ProjectEvent { project }));
        }
    }

    fn sorted_projects(&self) -> Vec<Project> {
        let mut v: Vec<Project> = self.projects.values().cloned().collect();
        v.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.name.cmp(&b.name)));
        v
    }

    fn sorted_threads(&self) -> Vec<ThreadShell> {
        let mut v: Vec<ThreadShell> = self
            .threads
            .values()
            .filter(|t| !self.bots.is_bot_thread(&t.rec.shell.id) && t.rec.shell.side_of.is_none())
            .map(|t| crate::spawn::lift(self, t.live_shell()))
            .collect();
        v.sort_by_key(|t| std::cmp::Reverse(t.updated_at));
        v
    }
}

#[cfg(any(target_os = "linux", test))]
fn distro_id(release: &str) -> Option<String> {
    let id = release.lines().find_map(|line| line.strip_prefix("ID="))?.trim().trim_matches(['"', '\'']);
    (!id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)))
        .then(|| id.to_ascii_lowercase())
}

#[test]
fn reads_only_distribution_id() {
    assert_eq!(distro_id("ID_LIKE=debian\nID=\"Ubuntu\"\n"), Some("ubuntu".into()));
    assert_eq!(distro_id("ID=arch"), Some("arch".into()));
    assert_eq!(distro_id("ID_LIKE=debian"), None);
    assert_eq!(distro_id("ID=bad/id"), None);
}

fn this_os() -> Os {
    if cfg!(windows) {
        Os::Windows
    } else if cfg!(target_os = "macos") {
        Os::Mac
    } else {
        Os::Linux
    }
}

/// A folder path made absolute and plain (no `\\?\` on Windows).
fn plain_folder(path: &str) -> ApiResult<PathBuf> {
    let p = Path::new(path);
    if !p.is_absolute() {
        return Err(ApiError::bad("the path must be absolute"));
    }
    let c = crate::proc::real_path(p).map_err(|e| ApiError::not_found(format!("{path}: {e}")))?;
    if !c.is_dir() {
        return Err(ApiError::bad(format!("{path} is not a folder")));
    }
    Ok(PathBuf::from(display_path(&c)))
}

pub(crate) fn same_path(a: &str, b: &str) -> bool {
    if cfg!(any(windows, target_os = "macos")) { a.eq_ignore_ascii_case(b) } else { a == b }
}

fn params<T: serde::de::DeserializeOwned>(v: Value) -> ApiResult<T> {
    let v = if v.is_null() { Value::Object(Default::default()) } else { v };
    serde_json::from_value(v).map_err(|e| ApiError::bad(e.to_string()))
}

// Large socket replies go straight to the outgoing frame. Internal calls and the sendId
// ledger still get a Value. Both paths share routing, permissions and subscription ordering.
fn large_reply<T: serde::Serialize>(wire: Option<&mut crate::server::WireReply>, v: T) -> ApiResult<Value> {
    if let Some(wire) = wire {
        wire.encode(&v);
        Ok(Value::Null)
    } else {
        ok(v)
    }
}

fn ok<T: serde::Serialize>(v: T) -> ApiResult<Value> {
    Ok(serde_json::to_value(v).expect("reply serializes"))
}

impl Engine {
    /// Opens the data folder and loads the state. Threads that were working when the engine last
    /// stopped end as stopped, with an `engine-restarted` notice.
    pub async fn open(config: Config) -> std::io::Result<Arc<Engine>> {
        std::fs::create_dir_all(&config.home)?;
        // Round 16 (recover): a damaged database is set aside and the newest backup put in its place (or an empty
        // one begun), so the engine starts; Health says what happened (setup/recover.rs).
        let db = config.home.join("lumen-next.db");
        let (store, loaded) = match Store::open(&db) {
            Ok(x) => x,
            Err(e) if crate::setup::recover::damaged_db(&e) && crate::setup::recover::db_set_aside(&config.home, &e.to_string()) => {
                match Store::open(&db) {
                    Ok(x) => x,
                    Err(e) if crate::setup::recover::damaged_db(&e) => {
                        crate::setup::recover::db_begin_empty(&config.home);
                        Store::open(&db).map_err(std::io::Error::other)?
                    }
                    Err(e) => return Err(std::io::Error::other(e)),
                }
            }
            Err(e) => return Err(std::io::Error::other(e)),
        };
        let machine_id = match loaded.machine_id {
            Some(id) => id,
            None => {
                let id = new_id("m");
                store.put_meta("machineId", id.clone());
                id
            }
        };
        // The host name's first label: "Sams-Mac-Mini.lan" (a network's domain) and "workpc.local" are shown as
        // "Sams-Mac-Mini" and "workpc". A phone shows this name for the computer it pairs with.
        let host = gethostname::gethostname().to_string_lossy().into_owned();
        let name = host.split('.').next().filter(|n| !n.is_empty()).unwrap_or(&host).to_string();
        let mut settings: Settings =
            loaded.settings.as_deref().and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
        // r22-reach: a cloud computer of hers reaches all her computers unless she scaled it down.
        if settings.threads_reach.is_none() && crate::reach::is_cloud(&config.home) {
            settings.threads_reach = Some(ReachMode::Allowed);
        }
        let shown = settings.machine_name.clone().unwrap_or_else(|| name.clone());
        let settings_awake = settings.keep_awake != Some(false);
        #[cfg(target_os = "linux")]
        let distro = std::fs::read_to_string("/etc/os-release")
            .or_else(|_| std::fs::read_to_string("/usr/lib/os-release"))
            .ok()
            .and_then(|release| distro_id(&release));
        #[cfg(not(target_os = "linux"))]
        let distro = None;
        let machine = Machine { id: machine_id.clone(), name: shown, os: this_os(), distro, online: true, is_self: true };
        let mut features: Vec<String> = [
            "remote",
            // CRYPTO.md "Links": post-quantum key exchange, the downgrade guard and `device.tokenSaved`.
            "pq",
            feature::PAGING,
            feature::EXPORT,
            feature::SEARCH,
            feature::MENTIONS,
            feature::PIN,
            feature::PROMPTS,
            feature::CHECKPOINTS,
            feature::WORKTREES,
            feature::GIT,
            feature::PULL_REQUESTS,
            feature::FORKS,
            feature::STEER,
            feature::SEND_LATER,
            feature::QUEUE_ORDER,
            feature::STOP_AND_SEND,
            feature::AGENT_WAIT,
            feature::ATTACHMENTS,
            feature::SETTINGS,
            feature::REPLY_FILES,
            feature::UNDO_TURN,
            feature::KEEP_AWAKE,
            feature::DICTIONARY,
        ]
        .iter()
        .map(|f| f.to_string())
        .collect();
        features.push(FEATURE_ALERTS.to_string());
        // PROTOCOL-2.md, "Agents that outlive a restart": where this engine keeps its agents.
        if config.keeper.is_some() && cfg!(unix) {
            features.push(feature::KEPT_RUNS.to_string());
        }
        // r27-steer (Sam's 90): Send now and the steer key take a message with pictures or files into the working
        // reply (`queue.rs` `thread_send_now`); an app without it sends such a message when the reply ends.
        features.push(crate::queue::STEER_FILES.to_string());
        // r27-steer (97): every agent steered while it works; Send now never stops a reply.
        features.push(crate::queue::STEER_ALL.to_string());
        if config.fake_agent {
            features.push("fake-agent".to_string());
        }
        features.push(TERMINAL_FEATURE.to_string());
        features.push(FEATURE_MEMORY.to_string());
        features.push(FEATURE_PROJECT_ICONS.to_string());
        features.push(FEATURE_THREAD_NAMES.to_string());
        // R24-PETS.md
        features.push(PETS_FEATURE.to_string());
        features.push(FEATURE_INBOX_DAY.to_string());
        features.push(FEATURE_PUSH.to_string());
        features.push(FEATURE_LIVE_CARDS.to_string());
        features.push(FEATURE_ACCOUNT.to_string());
        features.push("profiles".to_string());
        features.push("profile-sharing".to_string());
        features.push("bot-asides".to_string());
        features.push(FEATURE_IMPORT.to_string());
        features.push(PREVIEW_FEATURE.to_string());
        features.push(PREVIEW_WATCH_FEATURE.to_string());
        features.push(FEATURE_BOTS.to_string());
        features.push(FEATURE_ACCESS_NOTES.to_string());
        features.push(FEATURE_SPENT.to_string());
        features.push(FEATURE_SET.to_string());
        features.push(FEATURE_GUEST_SCOPE.to_string());
        features.push(FEATURE_COST.to_string());
        features.push(FEATURE_UPDATES.to_string());
        features.push(FEATURE_REVIEW_REVERT.to_string());
        features.push(FEATURE_REVIEW_STAGE.to_string());
        features.push(FEATURE_FILES_PANEL.to_string());
        features.push(FEATURE_REPLY_PATHS.to_string());
        features.push(FEATURE_GH_LOOK.to_string());
        features.push(FEATURE_SCHEDULES.to_string());
        features.push(FEATURE_THEMES.to_string());
        features.push(FEATURE_ADDONS.to_string());
        features.push("device-lab".into());
        features.push("utility-models".into());
        features.push("machine-inspect".into());
        features.push("addon-manage".into());
        features.push(crate::once::FEATURE.to_string());
        features.push(crate::comments::FEATURE.to_string());
        features.push(FEATURE_AGENT_SETUP.to_string());
        features.push(FEATURE_PENDING_GET.to_string());
        features.extend([FEATURE_MCP_SERVERS, FEATURE_LUMEN_TOOLS, FEATURE_MCP_STATE, "mcp-gateway"].map(String::from));
        features.push(FEATURE_AGENT_ENV.to_string());
        features.extend([FEATURE_BRANCHES, FEATURE_STASHES, FEATURE_HISTORY, FEATURE_CONFLICTS, FEATURE_GITHUB].map(String::from));
        features.push(FEATURE_REVIEW_BOARD.to_string());
        features.extend([FEATURE_CLOUD, FEATURE_MACHINE_UPKEEP].map(String::from));
        features.extend([FEATURE_ARCHIVE, FEATURE_TAGS, FEATURE_FOLDERS].map(String::from));
        features.push(FEATURE_SPEND.to_string());
        features.push(FEATURE_AGENT_INSTANCES.to_string());
        features.push(FEATURE_FAVOURITES.to_string());
        features.push(FEATURE_LIST_ORDER.to_string());
        features.push(FEATURE_THREAD_FOLDERS.to_string());
        features.push(FEATURE_HEALTH.to_string());
        features.extend(["official-lumi", FEATURE_CHANNELS, FEATURE_HOOKS, FEATURE_BOT_REPOS, FEATURE_BOT_SCHEDULES].map(String::from));
        features.extend([FEATURE_PROJECT_NEW, FEATURE_PROJECT_SCRIPTS, FEATURE_PROJECT_GRANTS, FEATURE_PROJECT_MOVE].map(String::from));
        features.extend([FEATURE_SIDE_CHATS, FEATURE_OPINIONS, FEATURE_GIST, FEATURE_HELPERS, FEATURE_HELPERS_WAKE, FEATURE_REACH, FEATURE_TAILSCALE].map(String::from));
        features.push(FEATURE_SIDE_CHATS_KEPT.to_string());
        features.push("multi-repo".to_string());
        features.push("thread-context".to_string());
        features.push("question-files".to_string());
        features.push(FEATURE_SIDE_ACCESS.to_string());
        // r27-computer (COMPUTER.md).
        features.push(FEATURE_COMPUTER_USE.to_string());
        // r20-mentions: models and projects named with "@", sent as data (mention_kinds.rs).
        features.push(FEATURE_MENTIONS.to_string());
        let info = EngineInfo {
            pq: None,
            version: env!("CARGO_PKG_VERSION").into(),
            protocol: PROTOCOL,
            machine_id,
            features,
            held: vec![],
        };
        let drivers = drivers(config.fake_agent, &config.home);
        // Until detection finishes, every agent is listed as not installed.
        let agents: Vec<Agent> = drivers.iter().map(|d| crate::agents::placeholder(d.id())).collect();
        let usage = agents.iter().map(|a| crate::usage::unreadable(&a.id)).collect();

        let mut threads = HashMap::new();
        let now = now_ms();
        let mut restarted = Vec::new();
        for mut rec in loaded.threads {
            // PROTOCOL-2.md, "Agents that outlive a restart": a run its computer kept is picked up after the open
            // (`adopt_kept`); it is left as it was.
            let kept = rec.shell.agent_id != "harness" && config.keeper.is_some()
                && rec.active_entry.as_ref().is_some_and(|eid| {
                    // r16-answer: a reply that went on in a new part keeps its folder by its first part's id.
                    let dir_id = rec.kept_as.as_ref().unwrap_or(eid);
                    crate::keep::KeptRun::load(&crate::keep::thread_dir(&config.home, &rec.shell.id).join(dir_id))
                        .is_some_and(|k| &k.entry_id == dir_id)
                });
            if kept {
                rec.shell.run = RunState::Working;
                rec.shell.waiting_on = None;
                rec.shell.quiet_since = None;
                store.put_thread(&rec);
                threads.insert(rec.shell.id.clone(), ThreadRt { rec, run: None, busy: false });
                continue;
            }
            if let Some(eid) = rec.active_entry.take() {
                rec.prism_pending = rec.prism_resume.as_ref().is_some_and(|(entry, _, _, _)| *entry == eid)
                    && rec.shell.run == RunState::Working && rec.queue.is_empty() && rec.asked.is_empty();
                // Why it could not carry on: the demo agent runs inside the engine; Windows cannot keep an agent yet.
                let why = if matches!(rec.shell.agent_id.as_str(), "fake" | "harness") {
                    Some("inside")
                } else if cfg!(windows) {
                    Some("not-kept")
                } else if config.keeper.is_some() {
                    Some("gone")
                } else {
                    None
                };
                let dir_id = rec.kept_as.take().unwrap_or_else(|| eid.clone());
                let _ = std::fs::remove_dir_all(crate::keep::thread_dir(&config.home, &rec.shell.id).join(&dir_id));
                restarted.push((rec.shell.id.clone(), eid, rec.next_ord, why));
                rec.next_ord += 1;
            }
            if matches!(rec.shell.run, RunState::Working | RunState::Waiting) {
                rec.shell.run = RunState::Idle;
                rec.shell.attention = Attention::stopped(now);
                // As after a Stop: what was queued waits for the person.
                rec.held = !rec.queue.is_empty();
            }
            // Round 15: a request kept in the list by an older engine, its turn long gone, leaves it now (needs.rs).
            crate::needs::square_record(&mut rec, now);
            // R25-WAKE.md: a thread that waited on helpers when the engine went has none at work now.
            crate::wake::after_restart(&mut rec.shell, now);
            rec.shell.waiting_on = None;
            rec.shell.quiet_since = None;
            store.put_thread(&rec);
            threads.insert(rec.shell.id.clone(), ThreadRt { rec, run: None, busy: false });
        }
        let mut projects: HashMap<Id, Project> = HashMap::new();
        for mut p in loaded.projects {
            p.working = 0;
            projects.insert(p.id.clone(), p);
        }
        for (tid, eid, ord, why) in restarted {
            if let Ok(Some(Entry::Agent(mut a))) = store.entry(&tid, &eid).await
                && a.state == AgentEntryState::Working
            {
                a.state = AgentEntryState::Stopped;
                // HELPERS.md: its helpers went with it, and its next turn is told.
                crate::helpers::end(&mut a.steps, "Stopped when Lumen restarted.", now);
                if let Some(t) = threads.get_mut(&tid) {
                    t.rec.helpers_note = crate::helpers::note(&a.steps);
                    store.put_thread(&t.rec);
                }
                for s in &mut a.steps {
                    if s.state == StepState::Running {
                        s.state = StepState::Stopped;
                    }
                }
                store.put_entry(&tid, 0, &Entry::Agent(a));
            }
            let notice = Entry::Notice(NoticeEntry {
                detail: why.map(str::to_string),
                ..NoticeEntry::new(new_id("e"), now, Notice::EngineRestarted)
            });
            store.put_entry(&tid, ord, &notice);
        }
        let grants = loaded.grants.into_iter().collect();
        let devices = loaded.devices.into_iter().map(|d| (d.id.clone(), d)).collect();
        let mut remote = RemoteRt { port: loaded.remote_port, ..RemoteRt::default() };
        remote.tailnet.book = crate::tailscale::Book::load(&config.home);
        if let Some(r) = loaded.relay.as_deref() {
            // The host id, for the state before the listener is on; the key is made with the first relay set.
            match lumen_relay_link::HostKey::load_or_make(&crate::relay::host_key_path(&config.home)) {
                Ok(k) => {
                    remote.relay.address = Some(r.to_string());
                    remote.relay.own = Some(r.to_string());
                    remote.relay.host_id = Some(k.host_id().to_string());
                }
                Err(e) => eprintln!("lumen-engine: the relay key: {e}"),
            }
        }
        // JOIN.md: the Lumen Relay switch, and whether this build has Lumen's relay at all.
        remote.relay.lumen_off = config.home.join("lumen-relay-off").exists();
        remote.relay.lumen_built = config.lumen_service.is_some();
        let st = State {
            seq: 0,
            machine,
            projects,
            threads,
            writers: HashMap::new(),
            agents,
            usage,
            conns: HashMap::new(),
            desktop: Default::default(),
            next_conn: 1,
            repo_commits: HashSet::new(),
            grants,
            pending_index: HashMap::new(),
            next_run: 1,
            devices,
            pq: crate::pq::PqMemory::load(loaded.pq_links.as_deref()),
            remote,
            store: store.clone(),
            clock: config.clock.clone(),
            prompts: loaded.prompts,
            agent_commands: loaded.commands.into_iter().collect(),
            agy_scopes: HashMap::new(),
            acp_models: crate::agents::acp::catalogue::restore(&config.home, loaded.acp_models.as_deref()),
            git_last: HashMap::new(),
            preview_watches: HashMap::new(),
            problem_at: HashMap::new(),
            terms: crate::terminal::Terms::new(config.terminal_shell.clone()),
            settings,
            host: name,
            memories: loaded.memories.into_iter().map(|m| (m.project_id.clone(), m)).collect(),
            push: Default::default(),
            live: Default::default(),
            bots: Default::default(),
            set: crate::set::SetRt { before_pq: config.test_before_pq, ..Default::default() },
            schedules: Default::default(),
            themes: Default::default(),
            setup: crate::setup::SetupSt::new(config.setup_home.clone()),
            addon_logic: Default::default(),
            levels_again: Default::default(),
            tools: crate::tools::ToolsSt { icons: crate::tools::mcp_icons::IconsSt::new(config.mcp_icons), ..Default::default() },
            reach: Default::default(),
            computer: Default::default(),
            ledger: Default::default(),
            channels: crate::bots::channels::ChanSt::new(config.services.clone(), config.fake_agent),
            hooks: Default::default(),
            repos: Default::default(),
            projects_more: crate::projects::ProjectsSt::new(config.clone_config.clone(), config.projects_home_default),
        };
        let updates = crate::update::Updates::new(config.home.clone(), config.updates.clone());
        let addons = std::sync::Arc::new(crate::addons::Addons::new(&config.home));
        let engine = Arc::new(Engine {
            st: Mutex::new(st),
            store,
            token: random_chars(32),
            info,
            home: config.home,
            search: config.search,
            drivers: std::sync::RwLock::new(drivers),
            started_at: now_ms(),
            conn_queue: config.conn_queue.max(16),
            snooze: Notify::new(),
            usage_refresh: Default::default(),
            runs_alive: std::sync::atomic::AtomicUsize::new(0),
            runs_gone: Notify::new(),
            tls: Mutex::new(None),
            held: Mutex::new(Vec::new()),
            clock: config.clock,
            remote_bind: config.remote_bind,
            remote_port: config.remote_port,
            unauthed: std::sync::atomic::AtomicUsize::new(0),
            remote_was_on: std::sync::atomic::AtomicBool::new(loaded.remote_enabled),
            uploads: Mutex::new(Default::default()),
            gh: Mutex::new(None),
            closing: std::sync::atomic::AtomicBool::new(false),
            test_clock: config.test_clock,
            tailscale_read: config.tailscale.clone(),
            alerts: Mutex::new(AlertSettings::default()),
            offer_lock: tokio::sync::Mutex::new(()),
            account: Mutex::default(),
            preview: Default::default(),
            updates,
            zone: config.zone,
            once: Default::default(),
            health: Default::default(),
            lumen_service: config.lumen_service,
            github: crate::github::GithubRt::new(config.github_standin),
            look: Default::default(),
            awake: crate::awake::Awake::new(config.keep_awake, settings_awake),
            keeper: config.keeper.clone(),
            warm: crate::warm::Warm::new(config.warm_idle),
            warm_on: config.warm,
            naming_on: config.naming,
            addons,
            addon_fetch_standin: config.addon_fetch_standin,
            levels_again: config.levels_again,
            agent_registry_standins_only: config.fake_agent || config.services.standins_only,
            agent_registry: config.agent_registry,
            agent_update_tick: config.agent_update_tick,
            agent_latest_every: config.agent_latest_every,
            agent_look_now: Notify::new(),
            leaving: Default::default(),
            cloud: crate::cloud::CloudRt::new(config.cloud_standin, config.cloud_ssh),
            upkeep: crate::upkeep::UpkeepRt::new(config.upkeep_root),
            import: Default::default(),
            import_home: config.import_home,
        });
        engine.load_alerts().await;
        engine.start_desktop(config.test_desktop).await;
        engine.load_mcp_servers().await;
        engine.load_bots().await;
        engine.load_schedules().await;
        engine.load_themes();
        engine.addons.load();
        // r23-small: Paper's fixes are Lumen's own look now; the example add-on goes.
        engine.addons_retire_paper();
        // Round 19's join: lane logic runs on lane core's store.
        engine.addon_logic_start();
        // r17-agy: theme files written into the folder while the engine was away.
        let _ = Box::pin(engine.themes_adopt()).await;
        engine.load_spend().await;
        engine.warm_outside(&engine.lock());
        engine.watch_pull_requests();
        engine.load_channels().await;
        engine.store.flush().await;
        Ok(engine)
    }

    /// Consume before starting. A second crash during recovery cannot
    /// schedule another attempt. Never revive explicit stops or pending asks.
    pub(crate) async fn recover_prism(self: &Arc<Self>) {
        let settings = crate::agent_env::load(&self.home);
        let mode = settings
            .get("harness")
            .and_then(|rows| rows.iter().find(|v| v.key == "PRISM_RECOVERY"))
            .and_then(|v| v.value.as_deref());
        let enabled = matches!(mode, Some("safe" | "edits"));
        let candidates = {
            let mut st = self.lock();
            st.threads
                .iter_mut()
                .filter_map(|(tid, t)| {
                    if !std::mem::take(&mut t.rec.prism_pending) {
                        return None;
                    }
                    let (_, model, access, cwd) = t.rec.prism_resume.take()?;
                    let files = t.rec.prism_edits.take();
                    self.store.put_thread(&t.rec);
                    if let Some(ref edits) = files
                        && (mode != Some("edits") || !t.rec.prism_memory.as_ref().is_some_and(|m| m.matches(edits)))
                    {
                        return None;
                    }
                    Some((tid.clone(), model, access, cwd, t.rec.next_ord, files))
                })
                .collect::<Vec<_>>()
        };
        if !enabled || candidates.is_empty() {
            return;
        }
        self.store.flush().await;
        for (tid, model, access, cwd, ord, files) in candidates {
            if let Some(edits) = files {
                let root = cwd.clone();
                if !tokio::task::spawn_blocking(move || crate::agents::harness::intact(&root, &edits))
                    .await
                    .unwrap_or(false)
                {
                    continue;
                }
            }
            if !cwd.is_dir() {
                continue;
            }
            let mut st = self.lock();
            let Some(t) = st.threads.get(&tid) else {
                continue;
            };
            let shell = &t.rec.shell;
            if t.rec.next_ord != ord
                || t.busy
                || t.run.is_some()
                || shell.run != RunState::Idle
                || shell.agent_id != "harness"
                || shell.archived
                || shell.side_of.is_some()
                || !t.rec.queue.is_empty()
                || !t.rec.asked.is_empty()
                || st.bots.is_bot_thread(&tid)
                || shell.access != access
                || shell.model.as_ref() != Some(&model)
                || self.thread_folder(&st, &tid) != cwd
                || self.check_agent(&st, "harness").is_err()
                || self.budget_refusal(&st, shell.project_id.as_deref()).is_err()
                || !st
                    .agents
                    .iter()
                    .any(|a| a.id == "harness" && a.models.iter().any(|m| m.id == model))
            {
                continue;
            }
            self.start_run(&mut st, &tid, crate::agents::harness::RECOVER.into(), false);
        }
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    #[track_caller]
    pub(crate) fn lock(&self) -> MutexGuard<'_, State> {
        let g = self.st.lock().unwrap_or_else(|p| p.into_inner());
        // Round 16 (recover): who holds it now, for the watchdog's words when it is held too long.
        crate::watchdog::took(std::panic::Location::caller());
        g
    }

    /// Whether the state's lock can be taken now (the watchdog's look; it never waits for it).
    pub fn state_free(&self) -> bool {
        match self.st.try_lock() {
            Ok(_) => true,
            Err(std::sync::TryLockError::Poisoned(_)) => true,
            Err(std::sync::TryLockError::WouldBlock) => false,
        }
    }

    /// Looks for every agent again and sends the list.
    pub async fn detect_agents(self: &Arc<Self>) {
        self.discover(crate::probe::Pass::Agents).await;
    }

    pub(crate) async fn discover(self: &Arc<Self>, pass: crate::probe::Pass) {
        let mut found = Vec::new();
        for d in self.drivers_now() {
            let mut agent = d.detect(&self.search).await;
            self.restore_agy(&mut agent).await;
            found.push(agent);
        }
        {
            let mut st = self.lock();
            // AGENTSETUP.md: a sign-in that stopped working stays said until it works again.
            for a in &mut found {
                a.signed_out_at = st.agents.iter().find(|b| b.id == a.id).and_then(|b| b.signed_out_at);
                st.restore_acp_models(a);
            }
            // r13-agents: an API key in its own values or this computer's environment signs it in.
            self.dress_agents(&mut found);
            st.agents = found;
            st.schedules.ready = true;
            let agents = st.agents.clone();
            st.emit(Event::Agents(AgentsEvent { agents }));
        }
        // r22-updates: how each is updated here.
        self.update_ways_now();
        // Schedules wait for the agents to be found.
        if pass == crate::probe::Pass::Startup {
            self.recover_prism().await;
        }
        self.snooze.notify_one();
        let later = self.probe_pass(None, pass).await;
        self.levels_again(later);
    }

    pub(crate) fn driver(&self, id: &str) -> Option<Arc<dyn AgentDriver>> {
        self.drivers_now().into_iter().find(|d| d.id() == id)
    }

    /// The drivers as they are now (a copy, so no lock is held while one runs).
    pub(crate) fn drivers_now(&self) -> Vec<Arc<dyn AgentDriver>> {
        self.drivers.read().unwrap_or_else(|p| p.into_inner()).clone()
    }

    // -----------------------------------------------------------------------------------------
    // Connections

    pub(crate) fn add_conn(&self, tx: mpsc::Sender<Utf8Bytes>, closed: Arc<Notify>) -> u64 {
        Self::add_conn_locked(&mut self.lock(), tx, closed, None, None)
    }

    /// Adds a connection under the lock; a device's says so to the local apps (it is online now).
    pub(crate) fn add_conn_locked(
        st: &mut State,
        tx: mpsc::Sender<Utf8Bytes>,
        closed: Arc<Notify>,
        device: Option<Id>,
        pq: Option<bool>,
    ) -> u64 {
        let id = st.next_conn;
        st.next_conn += 1;
        let was_online = device.as_deref().is_some_and(|d| st.conn_devices().any(|x| x == d));
        st.conns.insert(
            id,
            Conn { tx, synced: false, open: HashSet::new(), holds: 0, held: vec![], held_since: None, closed, device: device.clone(), pq },
        );
        if let Some(d) = device
            && !was_online
            && let Some(rec) = st.devices.get_mut(&d)
        {
            rec.last_seen_at = Some(st.clock.now());
            let rec = rec.clone();
            st.store.put_device(&rec);
            st.emit_remote();
        }
        id
    }

    /// Takes a connection out without cutting what it has queued (it closes once that is sent).
    pub(crate) fn release_conn(&self, id: u64) {
        self.lock().release_conn(id);
    }

    /// The device a connection is, if it is one.
    pub(crate) fn conn_device(&self, conn: u64) -> Option<Id> {
        self.lock().conns.get(&conn).and_then(|c| c.device.clone())
    }

    pub(crate) fn remove_conn(&self, id: u64) {
        self.lock().drop_conn(id);
    }

    /// Holds this connection's events until [`Engine::reply`] with `release`.
    pub(crate) fn hold(&self, conn: u64) {
        if let Some(c) = self.lock().conns.get_mut(&conn) {
            c.holds += 1;
        }
    }

    /// For a request handled beside the others: holds its connection's events from now until its reply. Once.
    pub(crate) fn hold_late(&self, late: Option<&Late>) {
        if let Some(l) = late
            && !l.taken.swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            self.hold(l.conn);
            l.acquired.notify_one();
        }
    }

    /// [`Engine::hold_late`] with the state already locked (round 9, lane spend: `thread.sendNow` on an idle thread
    /// called `hold_late` under the lock, which locks again, and the engine stopped answering).
    pub(crate) fn hold_late_locked(st: &mut State, late: Option<&Late>) {
        if let Some(l) = late
            && !l.taken.swap(true, std::sync::atomic::Ordering::SeqCst)
            && let Some(c) = st.conns.get_mut(&l.conn)
        {
            c.holds += 1;
            l.acquired.notify_one();
        }
    }

    /// Sends a reply. `release` ends one hold, and when none is left, whatever was held follows it.
    pub(crate) fn reply(&self, conn: u64, frame: Utf8Bytes, release: bool) {
        let mut st = self.lock();
        let Some(c) = st.conns.get_mut(&conn) else { return };
        let mut alive = if release { c.tx.try_send(frame).is_ok() } else { c.push(frame) };
        if release {
            c.holds = c.holds.saturating_sub(1);
            if c.holds == 0 {
                for f in c.take_held() {
                    if alive {
                        alive = c.tx.try_send(f).is_ok();
                    }
                }
            }
        }
        if !alive {
            st.drop_conn(conn);
        }
    }

    /// Keep slow methods visible in Health without flooding the history on each polling cycle.
    pub(crate) fn note_slow(self: &Arc<Self>, method: &str) {
        self.live_issue(crate::setup::health::LiveIssue::SlowRequest);
        let method = crate::server::diagnostic_method(method);
        if !self.health.first_slow(method) {
            return;
        }
        let secs = crate::server::line_limit().as_secs_f32();
        crate::setup::recover::note(
            &self.home,
            format!("A request ({method}) took over {secs} s, so what came after it went on without waiting for it."),
        );
        self.recovered_take();
    }

    /// A frame sent at once, past whatever the connection holds (`engine.ping`'s answer).
    pub(crate) fn reply_now(&self, conn: u64, frame: Utf8Bytes) {
        let mut st = self.lock();
        let Some(c) = st.conns.get_mut(&conn) else { return };
        if c.tx.try_send(frame).is_err() {
            st.drop_conn(conn);
        }
    }

    /// One hold let go without a reply (a request that took too long goes on beside the line): what was held is
    /// sent once nothing holds the connection.
    pub(crate) fn release_hold(&self, conn: u64) {
        let mut st = self.lock();
        let Some(c) = st.conns.get_mut(&conn) else { return };
        c.holds = c.holds.saturating_sub(1);
        if c.holds > 0 {
            return;
        }
        let mut alive = true;
        for f in c.take_held() {
            if alive {
                alive = c.tx.try_send(f).is_ok();
            }
        }
        if !alive {
            st.drop_conn(conn);
        }
    }

    /// Closes every connection, for a shutdown.
    pub fn close_all(&self) {
        let mut st = self.lock();
        let ids: Vec<u64> = st.conns.keys().copied().collect();
        for id in ids {
            st.drop_conn(id);
        }
    }

    pub fn connections(&self) -> usize {
        self.lock().conns.len()
    }

    // -----------------------------------------------------------------------------------------
    // Methods

    /// Handles one method for a connection that has said `hello`.
    pub(crate) async fn call(
        self: &Arc<Self>,
        conn: u64,
        method: &str,
        p: Value,
        late: Option<&Late>,
    ) -> ApiResult<Value> {
        self.call_into(conn, method, p, late, None).await
    }

    pub(crate) async fn call_into(
        self: &Arc<Self>,
        conn: u64,
        method: &str,
        p: Value,
        late: Option<&Late>,
        wire: Option<&mut crate::server::WireReply>,
    ) -> ApiResult<Value> {
        // Authorize before looking up a cached sendId reply or dispatching any special route.
        self.lock().authorize_guest(conn, method, &p)?;
        // REMOTE.md "Once only": a request with a sendId is done once (once.rs).
        if let Some(r) = self.once_call(conn, method, &p, late).await {
            return r;
        }
        // R17-FIX: `call_routed` waits on every method's own work, so its future is large (and its poll frame is
        // over 600 KB in a debug build). Kept on the heap here, it is never folded into the future of whatever
        // awaits `call` (an agent's Lumen tool, a bot, a connection), which overflowed a Tokio worker's stack.
        Box::pin(self.call_routed(conn, method, p, late, wire)).await
    }

    /// [`Engine::call`] after its sendId was looked at: routed to the computer it concerns, or done here.
    pub(crate) async fn call_routed(
        self: &Arc<Self>,
        conn: u64,
        method: &str,
        p: Value,
        late: Option<&Late>,
        wire: Option<&mut crate::server::WireReply>,
    ) -> ApiResult<Value> {
        let device = self.conn_device(conn);
        // Per-turn checkout access is never routed, replayed by a helper, or delegated to a paired device.
        if method.starts_with("repos.") {
            let st = self.lock();
            if conn == 0 || st.set.is_peer_conn(conn)
                || !st.conns.get(&conn).is_some_and(|c| c.device.is_none() && c.pq.is_none())
            {
                return Err(ApiError::new(ErrorCode::Unauthorized, "Use the local owner's app for linked repositories"));
            }
        }
        // Business acts as this sign-in. Even paired set members need their own sign-in.
        if method == AccountBusiness::NAME {
            let st = self.lock();
            if st.set.is_peer_conn(conn) || !st.conns.get(&conn).is_some_and(|c| c.device.is_none() && c.pq.is_none()) {
                return Err(ApiError::new(ErrorCode::Unauthorized, "This action requires a local sign-in"));
            }
        }
        // r22-reach: a computer of the set reaching this one (over its link only; reach/there.rs).
        if method == REACH_CALL || method == REACH_MOVED {
            return Box::pin(self.reach_link_call(conn, method, p)).await;
        }
        if let Some(r) = Box::pin(self.set_route(conn, method, &p)).await {
            return r;
        }
        // SET.md: a member device may do everything a local connection may.
        let full = self.lock().guest_scope(conn)?.is_none();
        if !full && LOCAL_ONLY.contains(&method) {
            return Err(ApiError::new(ErrorCode::Unauthorized, "only the computer itself may do that"));
        }
        if method.starts_with("memory.")
            && let Some(r) = Box::pin(self.memory_call(method, p.clone())).await
        {
            return r;
        }
        // ADDONS.md §4: a screen asks its add-on's logic (a guest is refused before this: set/door.rs).
        if method == "addon.call" {
            return self.addon_call(p).await;
        }
        // TOOLS.md: a pane's answer to an agent's Preview tool, and her own MCP servers.
        if method == PreviewAnswer::NAME {
            return self.preview_answer(params(p)?);
        }
        if matches!(method, McpDiscover::NAME | McpAttach::NAME | McpApps::NAME | McpRevoke::NAME) {
            if !full { return Err(ApiError::new(ErrorCode::Unauthorized, "Member access required")); }
            return match method {
                McpDiscover::NAME => self.mcp_discover(params(p)?).await,
                McpApps::NAME => Box::pin(self.mcp_apps(params(p)?)).await,
                McpRevoke::NAME => self.mcp_revoke(params(p)?),
                _ => self.mcp_attach(params(p)?),
            };
        }
        if method.starts_with("mcp.")
            && let Some(r) = self.mcp_call(method, p.clone())
        {
            return r;
        }
        // CLOUD.md: her cloud servers (a member's, never a guest's: set/door.rs), and this machine's restarts.
        if method.starts_with("cloud.")
            && let Some(r) = Box::pin(self.cloud_call(method, p.clone())).await
        {
            return r;
        }
        if method=="device.lab" {
            if !full { return Err(ApiError::new(ErrorCode::Unauthorized, "Member access required")); }
            return Box::pin(self.device_lab(params(p)?)).await;
        }
        if matches!(method, "machine.inspect" | "machine.queue") {
            if !full { return Err(ApiError::new(ErrorCode::Unauthorized, "Member access required")); }
            return Box::pin(self.fleet_call(method, p)).await;
        }
        if method.starts_with("machine.")
            && let Some(r) = self.upkeep_call(method, p.clone())
        {
            return r;
        }
        if method.starts_with("preview.") {
            return Box::pin(self.preview_call(conn, method, p)).await;
        }
        // r27-computer (COMPUTER.md): using this computer.
        if method.starts_with("computer.") {
            return Box::pin(self.computer_call(method, p, device.is_none())).await;
        }
        // CHANNELS.md: a bot's channels, webhooks and repositories.
        if (method.starts_with("channel.") || method.starts_with("hook.") || method == BotRepos::NAME)
            && let Some(r) = Box::pin(self.channels_call(method, p.clone())).await
        {
            return r;
        }
        // PROTOCOL-2.md, "Side chats and second opinions" and "Sharing a thread".
        if let Some(e) = crate::side::refusal(self, method, &p, !full) {
            return Err(e);
        }
        if (method.starts_with("side.") || method == ThreadGist::NAME)
            && let Some(r) = Box::pin(self.side_call(method, p.clone())).await
        {
            return r;
        }
        if (method.starts_with("bot") || method.starts_with("thread."))
            && let Some(r) = Box::pin(self.bots_call(conn, method, &p)).await
        {
            return r;
        }
        if method.starts_with("update.")
            && let Some(r) = Box::pin(self.update_call(method, p.clone())).await
        {
            return r;
        }
        // THEMES.md: themes, their versions and the computer's default.
        // r17-agy: a theme file written straight into the folder is in the list it asks for.
        if method == ThemeList::NAME {
            Box::pin(self.themes_adopt()).await;
        }
        if method.starts_with("theme.")
            && let Some(r) = match Box::pin(self.webfonts_call(method, &p)).await { Some(r) => Some(r), None => self.themes_call(method, p.clone()) }
        {
            return r;
        }
        // R24-PETS.md: her composer pets and Draw me a pet.
        if method.starts_with("pet.")
            && let Some(r) = self.pets_call(method, p.clone())
        {
            return r;
        }
        // ADDONS.md §4 (all but addon.call, the logic lane's).
        if method.starts_with("addon")
            && let Some(r) = Box::pin(self.addons_call(conn, method, p.clone())).await
        {
            return r;
        }
        if method.starts_with("schedule")
            && let Some(r) = Box::pin(self.schedule_call(method, p.clone())).await
        {
            return r;
        }
        // r13-agents: an agent's own environment values.
        if method.starts_with("agent.env")
            && let Some(r) = Box::pin(self.agent_env_call(method, p.clone())).await
        {
            return r;
        }
        if method.starts_with("agent.")
            && let Some(r) = Box::pin(self.setup_call(method, p.clone(), device.is_none())).await
        {
            return r;
        }
        if method.starts_with("spend.")
            && let Some(r) = self.spend_call(method, p.clone())
        {
            return r;
        }
        // Round 28 (lane review): the Review page's board (review_board.rs).
        if method.starts_with("review.")
            && let Some(r) = Box::pin(self.board_call(method, p.clone())).await
        {
            return r;
        }
        // HEALTH.md: Check Lumen, Repair, the report, backups, the command on PATH, a restart.
        if (method.starts_with("health.") || method.starts_with("backup.") || method == EngineRestart::NAME || method == CliPath::NAME)
            && let Some(r) = Box::pin(self.health_call(conn, method, p.clone(), device.is_none())).await
        {
            return r;
        }
        if method.starts_with("project.")
            && let Some(r) = Box::pin(self.projects_call(conn, method, p.clone())).await
        {
            return r;
        }
        if method.starts_with("import.")
            && let Some(r) = Box::pin(self.import_call(method, p.clone())).await
        {
            return r;
        }
        if method.starts_with("terminal.") {
            let r = self.terminal_call(conn, method, p);
            return r.unwrap_or_else(|| Err(ApiError::bad(format!("no method {method}"))));
        }
        // NOTIFY.md, "Answering from a notice" (pending_get.rs).
        if method == PendingGet::NAME {
            return self.pending_get(params(p)?);
        }
        if method == ThreadComment::NAME {
            return self.thread_comment(conn, params(p)?);
        }
        // LIVE.md (round 23): this computer's live set; a guest has none.
        if method == LiveGet::NAME {
            let st = self.lock();
            if device.as_deref().is_some_and(|d| !st.set.is_member(d) && st.set.loaded) {
                return Err(ApiError::new(ErrorCode::Unauthorized, "live cards are for her own devices"));
            }
            let now = st.clock.now();
            return Ok(serde_json::to_value(st.live_set(now)).expect("serializes"));
        }
        if method.starts_with("push.") {
            let r = self.push_call(device.as_deref(), method, p);
            return r.unwrap_or_else(|| Err(ApiError::bad(format!("no method {method}"))));
        }
        if method.starts_with("account.join.") {
            return Box::pin(self.account_join_call(full, device.as_deref(), method, p)).await;
        }
        if method.starts_with("account.") {
            return Box::pin(self.account_call(!full, method, p)).await;
        }
        // Round 18, lane warm: a thread forked, undone, edited and sent again, retried or deleted starts its agent
        // fresh next time, as before (`warm.rs`).
        if crate::warm::ends_kept(method)
            && let Some(id) = p.get("id").and_then(Value::as_str)
        {
            self.warm.end(id);
        }
        match method {
            Pair::NAME => Err(ApiError::bad("this connection has said who it is already")),
            RemoteGet::NAME => {
                // r24-tailscale: the tailnet is read again when the last read is a minute old (in its own task).
                self.tailnet_refresh(false);
                ok(self.remote_get())
            }
            RemoteTailscale::NAME => ok(self.tailnet_switch(params::<TailscaleSwitchParams>(p)?.on)?),
            RemoteSet::NAME => {
                let p: RemoteSetParams = params(p)?;
                let r = self.remote_set(p.enabled, p.relay.as_deref())?;
                self.account_card_changed();
                ok(r)
            }
            RemotePairStart::NAME => ok(self.remote_pair_start()?),
            RemoteRelayNew::NAME => ok(self.relay_new_address()?),
            RemoteLumenRelay::NAME => ok(self.relay_lumen_switch(params::<LumenRelayParams>(p)?.on)),
            RemotePairCancel::NAME => ok(self.remote_pair_cancel()),
            DeviceUpdate::NAME => {
                self.device_update(params(p)?)?;
                ok(Empty {})
            }
            DeviceRemove::NAME => {
                let p: IdParams = params(p)?;
                self.device_forget(&p.id, None)?;
                ok(Empty {})
            }
            DeviceLeave::NAME => {
                let Some(d) = device else { return Err(ApiError::bad("this connection is not a device")) };
                self.device_forget(&d, Some(conn))?;
                ok(Empty {})
            }
            Hello::NAME => {
                let p: HelloParams = params(p)?;
                if p.client.name == "lumen-next-shell" && device.is_none() {
                    let mut st = self.lock();
                    if !st.set.is_peer_conn(conn) && st.conns.contains_key(&conn) {
                        st.desktop.shells.insert(conn);
                    }
                }
                let (pq, new_token) = self.hello_pq(conn, p.rotate);
                // R20-PQ-IDS: the engine's own proof (`pq`) is added by the remote listener (server.rs).
                ok(HelloReply { engine: EngineInfo { pq, ..self.info_now() }, pq: None, new_token })
            }
            DeviceTokenSaved::NAME => {
                self.device_token_saved(conn)?;
                ok(Empty {})
            }
            Sync::NAME => large_reply(wire, self.sync(conn)?),
            AgentsRefresh::NAME => {
                let e = self.clone();
                tokio::spawn(async move { e.detect_agents().await });
                ok(Empty {})
            }
            ProjectAdd::NAME => self.project_add(params(p)?).await,
            ProjectUpdate::NAME => self.project_update(params(p)?),
            ProjectRemove::NAME => self.project_remove(params(p)?),
            ProjectIconGet::NAME => ok(self.project_icon(params(p)?)?),
            InboxDay::NAME => {
                let _: Empty = params(p)?;
                ok(self.inbox_day())
            }
            FolderRename::NAME => ok(self.folder_rename(params(p)?)?),
            ProjectIconSet::NAME => ok(self.project_icon_set(!full, params(p)?).await?),
            ThreadCreate::NAME => self.thread_create(late, p["promptSuggestion"] == true, p["fast"] == true, params(p)?).await,
            ThreadOpen::NAME => {
                let compact = p.get("compact") == Some(&Value::Bool(true));
                large_reply(wire, self.thread_open(conn, params(p)?, compact).await?)
            }
            ThreadClose::NAME => {
                let p: IdParams = params(p)?;
                if let Some(c) = self.lock().conns.get_mut(&conn) {
                    c.open.remove(&p.id);
                }
                if full {
                    self.thread_seen(&p.id);
                }
                ok(Empty {})
            }
            ReposSend::NAME => {
                let w = Engine::wrote_by(conn, &p);
                self.repos_send(params(p)?).await?;
                self.she_wrote(w);
                ok(Empty {})
            }
            ReposReview::NAME => ok(self.repos_review(params(p)?).await?),
            ReposLines::NAME => ok(self.repos_lines(params(p)?).await?),
            ReposCommit::NAME => ok(self.repos_commit(late, params(p)?).await?),
            ThreadContext::NAME => {
                if !full || self.lock().conn_is_guest(conn) {
                    return Err(ApiError::new(ErrorCode::Unauthorized, "Only the owner can manage agent context"));
                }
                ok(self.thread_context(params(p)?)?)
            }
            // R25-WAKE.md: her message ends every Lumen call that thread's agent waits in, once it went in.
            ThreadSend::NAME => {
                let w = Engine::wrote_by(conn, &p);
                let r = self.send_with_prediction(p["promptSuggestion"] == true, params(p)?, None).await?;
                self.she_wrote(w);
                ok(r)
            }
            ThreadSteer::NAME => {
                let w = Engine::wrote_by(conn, &p);
                let r = self.thread_steer(late, params(p)?).await?;
                self.she_wrote(w);
                ok(r)
            }
            ThreadSendNow::NAME => {
                let w = Engine::wrote_by(conn, &p);
                let r = self.thread_send_now(late, params(p)?).await?;
                self.she_wrote(w);
                ok(r)
            }
            ThreadRequeue::NAME => {
                self.thread_requeue(params(p)?)?;
                ok(Empty {})
            }
            ThreadStep::NAME => ok(self.thread_step(params(p)?).await?),
            ThreadEntries::NAME => {
                let compact = p.get("compact") == Some(&Value::Bool(true));
                let mut page = self.thread_entries(params(p)?, compact).await?;
                if !full {
                    page.entries.iter_mut().for_each(crate::set::door::guest_entry);
                }
                large_reply(wire, page)
            }
            ThreadExport::NAME => ok(self.thread_export(params(p)?).await?),
            SearchThreads::NAME => ok(self.search_set(conn, params(p)?).await?),
            PromptsList::NAME => ok(self.prompts_list()),
            PromptsPut::NAME => ok(self.prompts_put(params(p)?)?),
            PromptsRemove::NAME => self.prompts_remove(params(p)?),
            FilesSearch::NAME => ok(self.files_search(params(p)?).await?),
            AttachmentBegin::NAME => ok(self.attachment_begin(params(p)?).await?),
            AttachmentChunk::NAME => {
                self.attachment_chunk(params(p)?)?;
                ok(Empty {})
            }
            AttachmentEnd::NAME => ok(self.attachment_end(params(p)?)?),
            AttachmentFromPath::NAME => ok(self.attachment_from_path(params(p)?).await?),
            AttachmentRead::NAME => ok(self.attachment_read(params(p)?).await?),
            ThreadFile::NAME => ok(self.thread_file(conn, params(p)?).await?),
            FilesList::NAME => ok(self.files_list(conn, params(p)?).await?),
            FilesRead::NAME => ok(self.files_read(conn, params(p)?).await?),
            FilesWrite::NAME => ok(self.files_write(conn, params(p)?).await?),
            FilesOpen::NAME => ok(self.files_open(conn, params(p)?).await?),
            PathsCheck::NAME => ok(self.paths_check(conn, params(p)?).await?),
            PathsOpen::NAME => ok(self.paths_open(conn, params(p)?).await?),
            ThreadUndo::NAME => ok(self.thread_undo(late, params(p)?).await?),
            ThreadUndoTurn::NAME => ok(self.thread_undo_turn(late, params(p)?).await?),
            ThreadRestoreUndo::NAME => {
                self.thread_restore_undo(late, params(p)?).await?;
                ok(Empty {})
            }
            ThreadStop::NAME => {
                let p: IdParams = params(p)?;
                // R25-WAKE.md: her Stop: helpers started before it no longer wake this thread's agent.
                crate::wake::stopped(self, &p.id);
                self.stop_by_person(&p.id)?;
                ok(Empty {})
            }
            ThreadRetry::NAME => self.thread_retry(params(p)?),
            ThreadUpdate::NAME => self.thread_update(params(p)?),
            ThreadUnqueue::NAME => self.thread_unqueue(params(p)?),
            ThreadDelete::NAME => self.thread_delete(params(p)?),
            PendingAnswer::NAME => {
                // ADDONS.md: an add-on's install card is answered here, not by a run.
                if let Some(r) = self.addon_card_answer(&p) {
                    return r;
                }
                self.check_seen(&p)?;
                if p.get("fileAnswers").is_some() {
                    return self.answer_files(params(p)?).await;
                }
                self.pending_answer_carried(params(p)?).await
            }
            ReviewGet::NAME => ok(self.review_get(params(p)?).await?),
            ReviewLines::NAME => ok(self.review_lines(params(p)?).await?),
            ReviewViewed::NAME => self.review_viewed(params(p)?).await,
            ReviewSend::NAME => self.review_send(params(p)?),
            ReviewRevert::NAME => ok(self.review_revert(late, params(p)?).await?),
            ReviewStage::NAME => self.review_stage(params(p)?).await,
            UsageReset::NAME => {
                self.consume_reset(params(p)?).await?;
                ok(Empty {})
            }
            UsageRefresh::NAME => {
                let mut st = self.lock();
                let usage = st.usage.clone();
                st.emit(Event::Usage(UsageEvent { usage }));
                // The reply acknowledges the request immediately. Collapse repeated clicks
                // while agent programs are still running and rate-limit even a very fast pass.
                if let Ok(guard) = self.usage_refresh.clone().try_lock_owned() {
                    if let Some(refresh) = &st.addon_logic.usage_refresh {
                        refresh.send_replace(());
                    }
                    let e = self.clone();
                    tokio::spawn(async move {
                        let _guard = guard;
                        let (later, ()) = tokio::join!(e.probe_pass(None, crate::probe::Pass::Usage), tokio::time::sleep(std::time::Duration::from_secs(2)));
                        e.levels_again(later);
                    });
                }
                ok(Empty {})
            }
            AlertsGet::NAME => ok(self.alerts_get(conn)),
            AlertsSet::NAME => ok(self.alerts_set(params(p)?)?),
            ThreadFork::NAME => ok(self.thread_fork(late, params(p)?).await?),
            ThreadEditResend::NAME => ok(self.thread_edit_resend(late, params(p)?).await?),
            ThreadRetryWith::NAME => ok(self.thread_retry_with(late, params(p)?).await?),
            ThreadIsolate::NAME => {
                self.thread_isolate(late, params(p)?).await?;
                ok(Empty {})
            }
            ThreadMerge::NAME => ok(self.thread_merge(late, params(p)?).await?),
            ThreadDiscard::NAME => {
                self.thread_discard(late, params(p)?).await?;
                ok(Empty {})
            }
            GitStateGet::NAME => ok(self.git_state(params(p)?).await?),
            GitBranches::NAME => ok(self.git_branches(params(p)?).await?),
            GitLog::NAME => ok(self.git_log(params(p)?).await?),
            GitCommit::NAME => ok(self.git_commit(late, params(p)?).await?),
            GitMessage::NAME => ok(self.git_message(params(p)?).await?),
            GitPush::NAME => {
                self.git_push(late, params(p)?).await?;
                ok(Empty {})
            }
            GitPull::NAME => {
                self.git_pull(late, params(p)?).await?;
                ok(Empty {})
            }
            PrCreate::NAME => ok(self.pr_create(late, params(p)?).await?),
            PrRefresh::NAME => {
                self.pr_refresh(late, params(p)?).await?;
                ok(Empty {})
            }
            // GITHUB.md (round 9, lane github)
            GitBranchList::NAME => {
                // Optional wire hint. Older callers still get the complete branch comparison.
                let current_only = p.get("currentOnly").and_then(|v| v.as_bool()).unwrap_or(false);
                ok(self.git_branch_list(params(p)?, current_only).await?)
            }
            GitSwitch::NAME => {
                self.git_switch(params(p)?).await?;
                ok(Empty {})
            }
            GitStashes::NAME => ok(self.git_stashes(params(p)?).await?),
            GitStash::NAME => ok(self.git_stash(params(p)?).await?),
            GitHistory::NAME => ok(self.git_history(params(p)?).await?),
            GitShow::NAME => ok(self.git_show(params(p)?).await?),
            GitShowFile::NAME => ok(self.git_show_file(params(p)?).await?),
            GitConflicts::NAME => ok(self.git_conflicts(params(p)?).await?),
            GitResolve::NAME => ok(self.git_resolve(params(p)?).await?),
            GitMergeEnd::NAME => {
                self.git_merge_end(params(p)?).await?;
                ok(Empty {})
            }
            GhPrs::NAME => ok(self.gh_prs(params(p)?).await?),
            GhPr::NAME => ok(self.gh_pr(params(p)?).await?),
            GhPrFile::NAME => ok(self.gh_pr_file(params(p)?).await?),
            GhPrAct::NAME => {
                self.gh_pr_act(params(p)?).await?;
                ok(Empty {})
            }
            GhIssues::NAME => ok(self.gh_issues(params(p)?).await?),
            GhIssue::NAME => ok(self.gh_issue(params(p)?).await?),
            GhIssueComment::NAME => {
                self.gh_issue_comment(params(p)?).await?;
                ok(Empty {})
            }
            GhRepo::NAME => ok(self.gh_repo(params(p)?).await?),
            GhImage::NAME => ok(self.gh_image(params(p)?).await?),
            GhPeekGet::NAME => ok(self.gh_peek(params(p)?).await?),
            GhStatusGet::NAME => ok(self.gh_status().await),
            GhSignInStart::NAME => ok(self.gh_sign_in().await?),
            GhSignInCancel::NAME => ok(self.gh_sign_in_cancel().await),
            GhSignOut::NAME => ok(self.gh_sign_out().await?),
            PrWatchSet::NAME => ok(self.pr_watch(params(p)?).await?),
            SettingsGet::NAME => ok(self.settings_get(full)),
            EngineCost::NAME => {
                let p: EngineCostParams = params(p)?;
                // The app's own process: only the local app's, never a device's or another computer's over a link.
                let local = device.is_none() && !self.lock().set.is_peer_conn(conn);
                let app = p.app_pid.filter(|_| local).and_then(crate::cost::read);
                ok(EngineCostReply { engine: crate::cost::read(std::process::id()), app })
            }
            SettingsSet::NAME => {
                let r = self.settings_set(full, params(p)?)?;
                self.account_card_changed();
                ok(r)
            }
            AcpPut::NAME => ok(self.acp_put(params(p)?).await?),
            InstancePut::NAME => ok(self.instance_put(params(p)?).await?),
            ProgramsFind::NAME => {
                let p: ProgramsFindParams = params(p)?;
                if p.names.len() > 64 || p.names.iter().any(|n| n.is_empty() || n.len() > 128 || n.contains(['/', '\\', '\0'])) {
                    return Err(ApiError::bad("names: at most 64 program names"));
                }
                let found = p.names.into_iter().filter(|n| self.search.find(n).is_some()).collect();
                ok(ProgramsFindReply { found })
            }
            InstanceRemove::NAME => {
                let p: IdParams = params(p)?;
                self.instance_remove(&p.id).await?;
                ok(Empty {})
            }
            AcpRemove::NAME => {
                let p: IdParams = params(p)?;
                self.acp_remove(&p.id).await?;
                ok(Empty {})
            }
            // Round 16 (recover): the checks' own stalls (watchdog.rs), only with LUMEN_NEXT_TEST_STALL=1.
            "test.stall" if crate::watchdog::test_hooks() && device.is_none() => {
                crate::watchdog::test_stall(self, &p).await.map_err(ApiError::bad)
            }
            "test.clock" if self.test_clock && device.is_none() => {
                let advance = p.get("advance").and_then(Value::as_i64).unwrap_or(0);
                if !(0..=400 * 24 * 3600 * 1000).contains(&advance) {
                    return Err(ApiError::bad("advance is 0 to 400 days, in ms"));
                }
                self.clock.advance(advance);
                // The one timer for snoozes and Send Later reads the clock again.
                self.snooze.notify_one();
                ok(serde_json::json!({ "now": self.clock.now() }))
            }
            other => Err(ApiError::bad(format!("no method {other}"))),
        }
    }

    /// Round 15: squares every thread's row with the requests it holds; each that changes is sent and kept.
    fn square_needs(&self, st: &mut State) {
        let now = now_ms();
        // With no add-on asks, square_in can only change a request or question. Most
        // inboxes have neither, so avoid copying and looking up every idle thread ID.
        let addons = !st.addon_logic.asks.is_empty();
        let ids: Vec<Id> = st.threads.iter()
            .filter(|(_, t)| addons || matches!(t.rec.shell.attention.kind, AttentionKind::Request | AttentionKind::Question))
            .map(|(id, _)| id.clone())
            .collect();
        let changed: Vec<Id> = ids.into_iter().filter(|id| crate::needs::square_in(st, id, now)).collect();
        for id in changed {
            st.emit_shell(&self.store, &id, true);
        }
    }

    fn sync(&self, conn: u64) -> ApiResult<Snapshot> {
        let mut st = self.lock();
        if let Some(c) = st.conns.get_mut(&conn) {
            c.synced = true;
        }
        if let Some(scope) = st.guest_scope(conn)? {
            let mut threads: Vec<_> = st.threads.values()
                .filter(|t| st.guest_can_watch(scope, &t.rec.shell.id))
                .map(|t| crate::set::door::guest_shell(t.live_shell()))
                .collect();
            threads.sort_by_key(|t| std::cmp::Reverse(t.updated_at));
            return Ok(Snapshot {
                seq: st.seq,
                engine: self.info_now(),
                machines: vec![st.machine.clone()],
                agents: vec![],
                projects: vec![],
                threads,
                usage: vec![],
                settings: None,
                guest: Some(GuestView {
                    owner: crate::comments::owner_words(&st.machine.name),
                    thread_id: scope.thread_id.clone(),
                }),
            });
        }
        // Round 15: every look squares each row with the requests its thread holds (needs.rs).
        self.square_needs(&mut st);
        // SET.md: a member sees the set's other computers and their lists too.
        let (machines, more_projects, more_threads) = crate::set::door::sync_more(&st, conn);
        let mut projects = st.sorted_projects();
        projects.extend(more_projects);
        let mut threads = st.sorted_threads();
        if !more_threads.is_empty() {
            threads.extend(more_threads);
            threads.sort_by_key(|t| std::cmp::Reverse(t.updated_at));
        }
        Ok(Snapshot {
            seq: st.seq,
            engine: self.info_now(),
            machines,
            agents: st.agents.clone(),
            projects,
            threads,
            usage: st.usage.clone(),
            settings: Some(st.settings.clone()),
            guest: None,
        })
    }

    pub(crate) async fn project_add(self: &Arc<Self>, p: ProjectAddParams) -> ApiResult<Value> {
        let folder = plain_folder(&p.path)?;
        let path = folder.to_string_lossy().into_owned();
        {
            let st = self.lock();
            if st.projects.values().any(|x| same_path(&x.path, &path)) {
                return Err(ApiError::conflict("the folder is already a project"));
            }
        }
        let (is_git, branch) = git::folder_state(&folder).await;
        let name = p.name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| {
            folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone())
        });
        let mut st = self.lock();
        if st.projects.values().any(|x| same_path(&x.path, &path)) {
            return Err(ApiError::conflict("the folder is already a project"));
        }
        let order = st.projects.values().map(|x| x.order + 1).max().unwrap_or(0);
        let project = Project {
            id: new_id("p"),
            name,
            path,
            machine_id: self.info.machine_id.clone(),
            color: COLORS[st.projects.len() % COLORS.len()].to_string(),
            order,
            is_git,
            branch,
            working: 0,
            icon: None,
            icon_letter: false,
            repo: None,
            scripts: vec![],
            moved: None,
        };
        self.store.put_project(&project);
        st.projects.insert(project.id.clone(), project.clone());
        self.memory_adopt(&mut st, &project);
        st.emit(Event::Project(ProjectEvent { project: project.clone() }));
        drop(st);
        // ICONS.md: its icon, looked for in the folder; the project event carries it when found.
        let e = self.clone();
        let pid = project.id.clone();
        tokio::spawn(async move { e.find_icon(&pid).await });
        ok(ProjectAddReply { project })
    }

    fn project_update(&self, p: ProjectUpdateParams) -> ApiResult<Value> {
        let mut st = self.lock();
        let project = st.projects.get_mut(&p.id).ok_or_else(|| ApiError::not_found("no such project"))?;
        if let Some(n) = p.name.filter(|n| !n.trim().is_empty()) {
            project.name = n;
        }
        if let Some(c) = p.color {
            if !(c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|c| c.is_ascii_hexdigit())) {
                return Err(ApiError::bad("color must be #rrggbb"));
            }
            project.color = c;
        }
        if let Some(o) = p.order {
            project.order = o;
        }
        // GITHUB.md (SHELL-49): `owner/name`, or "" for the remote's.
        if let Some(r) = p.repo {
            project.repo = crate::github::repo_setting(&r)?;
        }
        let project = project.clone();
        self.store.put_project(&project);
        st.emit(Event::Project(ProjectEvent { project }));
        ok(Empty {})
    }

    fn project_remove(&self, p: IdParams) -> ApiResult<Value> {
        let mut st = self.lock();
        if let Some(project) = st.projects.get(&p.id) {
            let root = Path::new(&project.path);
            if st.repo_commits.contains(root) || st.threads.values().any(|t| t.run.as_ref().is_some_and(|r| {
                !r.linked_dirs.is_empty() && (t.rec.shell.project_id.as_ref() == Some(&p.id)
                    || r.linked_dirs.iter().any(|path| path == root))
            })) {
                return Err(ApiError::conflict("Stop linked work before removing the project"));
            }
        }
        if st.projects.remove(&p.id).is_none() {
            return Err(ApiError::not_found("no such project"));
        }
        self.store.delete_project(&p.id);
        self.forget_icon(&p.id);
        st.grants.retain(|g| !(g.0 == "project" && g.1 == p.id));
        let affected: Vec<Id> = st
            .threads
            .values()
            .filter(|t| t.rec.shell.project_id.as_deref() == Some(&p.id))
            .map(|t| t.rec.shell.id.clone())
            .collect();
        for tid in affected {
            if let Some(t) = st.threads.get_mut(&tid) {
                t.rec.shell.project_id = None;
            }
            st.emit_shell(&self.store, &tid, true);
        }
        st.emit(Event::ProjectGone(GoneEvent { id: p.id }));
        ok(Empty {})
    }

    pub(crate) async fn thread_create(
        self: &Arc<Self>,
        late: Option<&Late>,
        predict: bool,
        fast: bool,
        p: ThreadCreateParams,
    ) -> ApiResult<Value> {
        if p.access == Access::Unknown {
            return Err(ApiError::bad("unknown access level"));
        }
        if p.text.trim().is_empty() {
            return Err(ApiError::bad("the message is empty"));
        }
        if let Some(b) = &p.base
            && (b.is_empty() || b.starts_with('-') || b.contains(".."))
        {
            return Err(ApiError::bad("not a branch or commit"));
        }
        let attachments = self.resolve_attachments(p.attachments.as_ref()).await?;
        let worktree = p.worktree == Some(true);
        if worktree {
            let st = self.lock();
            let git = p.project_id.as_ref().and_then(|pid| st.projects.get(pid)).is_some_and(|x| x.is_git);
            if !git {
                return Err(ApiError::conflict("a worktree needs a project that is a git repository"));
            }
        }
        let (id, base) = self.thread_create_now(p, attachments, worktree, None, predict, fast, None)?;
        let Some(base) = base else { return ok(ThreadCreateReply { thread_id: id }) };
        let made = self.make_worktree_for_new(late, &id, base).await;
        if let Err(e) = made {
            // No worktree, no thread: nothing ran.
            let mut st = self.lock();
            st.threads.remove(&id);
            self.store.delete_thread(&id);
            st.emit(Event::ShellGone(GoneEvent { id: id.clone() }));
            return Err(e);
        }
        ok(ThreadCreateReply { thread_id: id })
    }

    /// The thread made and its run started; or, for one with a worktree, its message queued until the worktree is
    /// made (the base to make it from is returned).
    #[allow(clippy::type_complexity)]
    /// r22-reach: an agent another computer of hers starts here, beside one of its threads (`reach/there.rs`): made
    /// and started at once, in no list here.
    pub(crate) fn thread_create_beside(self: &Arc<Self>, p: ThreadCreateParams, side: SideOf) -> ApiResult<Id> {
        Ok(self.thread_create_now(p, vec![], false, Some(side), false, false, None)?.0)
    }

    pub(crate) fn thread_create_now(
        self: &Arc<Self>,
        p: ThreadCreateParams,
        attachments: Vec<Attachment>,
        worktree: bool,
        side: Option<SideOf>,
        predict: bool,
        fast: bool,
        team: Option<(Id, (String, String, String, i64))>,
    ) -> ApiResult<(Id, Option<Option<String>>)> {
        let mut st = self.lock();
        self.check_agent(&st, &p.agent_id)?;
        // r20-mentions: a thread's first message always goes to its agent; the models it names are helpers beside it.
        let mentions = crate::mention_kinds::tidy(p.mentions.clone());
        self.check_mentions(&st, &mentions)?;
        if let Some(pid) = &p.project_id
            && !st.projects.contains_key(pid)
        {
            return Err(ApiError::not_found("no such project"));
        }
        self.budget_refusal(&st, p.project_id.as_deref())?;
        let now = now_ms();
        let id = team.as_ref().map(|(id, _)| id.clone()).unwrap_or_else(|| new_id("t"));
        let branch = p.project_id.as_ref().and_then(|pid| st.projects.get(pid)).and_then(|pr| pr.branch.clone());
        let fast_models = if fast {
            vec![crate::probe::fast_choice(&st.agents, &p.agent_id, p.model.as_deref())?]
        } else { vec![] };
        let shell = ThreadShell {
            fast_models,
            id: id.clone(),
            project_id: p.project_id,
            machine_id: self.info.machine_id.clone(),
            title: title_from(&p.text),
            agent_id: p.agent_id,
            model: p.model,
            effort: p.effort,
            access: p.access,
            branch,
            created_at: now,
            updated_at: now,
            run: RunState::Idle,
            attention: Attention::none(now),
            unread: false,
            done: false,
            snoozed_until: None,
            change: None,
            queued: 0,
            pinned: false,
            worktree: None,
            forked_from: None,
            pr: None,
            ahead: None,
            memory_off: false,
            memory_given: None,
            memory_left: 0,
            preview: None,
            schedule_id: None,
            waiting_on: None,
            quiet_since: None,
            agent_wait: None,
            archived: false,
            tags: vec![],
            folder: None,
            context: None,
            can_compact: false,
            compacting: false,
            compact_window: None,
            lumen_tools: None,
            pr_watch: None,
            undone_at: None,
            side_of: side,
            imported: None,
        };
        let mut rec = ThreadRecord::new(shell);
        // r23-inbox (naming.rs): a thread she starts is named after its first reply; a side thread never.
        if let Some((_, origin)) = team {
            // Only send_checked may start this run and bind its answer to the relay ticket.
            rec.team_origin = Some(origin);
            rec.shell.memory_off = true;
            rec.shell.lumen_tools = Some(false);
            rec.name_due = false;
            st.threads.insert(id.clone(), ThreadRt { rec, run: None, busy: false });
            return Ok((id, None));
        }
        rec.name_due = rec.shell.side_of.is_none();
        st.threads.insert(id.clone(), ThreadRt { rec, run: None, busy: false });
        if !worktree {
            self.start_run_inner(&mut st, &id, p.text, false, attachments, mentions, None, None, vec![], predict);
            return Ok((id, None));
        }
        // Its worktree first, then its first message: it waits in the queue meanwhile.
        let t = st.threads.get_mut(&id).expect("thread");
        t.busy = true;
        t.rec.queue.push(QueuedMessage {
            prompt_suggestion: predict,
            id: new_id("u"),
            at: now,
            text: p.text,
            send_at: None,
            attachments: (!attachments.is_empty()).then_some(attachments),
            mentions: (!mentions.is_empty()).then_some(mentions),
        });
        t.rec.shell.queued = 1;
        st.emit_shell(&self.store, &id, true);
        Ok((id, Some(p.base)))
    }

    pub(crate) fn check_agent(&self, st: &State, agent_id: &str) -> ApiResult<()> {
        match st.agents.iter().find(|a| a.id == agent_id) {
            None => Err(ApiError::bad(format!("no agent {agent_id}"))),
            Some(a) if !a.installed => {
                Err(ApiError::new(ErrorCode::Unavailable, format!("{agent_id} is not installed")))
            }
            Some(_) => Ok(()),
        }
    }

    async fn thread_open(self: &Arc<Self>, conn: u64, p: ThreadOpenParams, compact: bool) -> ApiResult<ThreadDetail> {
        let limit = p.limit.unwrap_or(OPEN_LIMIT);
        if limit == 0 || limit > ENTRIES_LIMIT {
            return Err(ApiError::bad("limit is 1 to 500"));
        }
        // Under the lock: what is live now (the working entry as sent so far, pending, queue),
        // and the subscription. Events after this are held for the connection until the reply.
        let (mut shell, live, pending, queue, draft, below, commands, guest) = {
            let mut st = self.lock();
            let guest = st.guest_in_thread(conn, &p.id)?;
            // Round 15: what the thread shows and what its row says are the same (needs.rs).
            st.thread(&p.id)?;
            if !guest && crate::needs::square_in(&mut st, &p.id, now_ms()) {
                st.emit_shell(&self.store, &p.id, true);
            }
            let addon_asks = if guest { Vec::new() } else { crate::addons::logic::command::asks_in(&st, &p.id) };
            let t = st.thread(&p.id)?;
            let live = t.run.as_ref().map(|r| r.entry.clone());
            let mut pending = Vec::new();
            // ADDONS.md: the add-ons' install cards and the requests their commands raise, never for a guest.
            if !guest {
                pending.extend(crate::needs::waiting(t));
                pending.extend(self.addons.cards_in(&p.id));
                pending.extend(addon_asks);
            }
            let marked_read = !guest && t.rec.shell.unread;
            if marked_read {
                t.rec.shell.unread = false;
            }
            let shell = t.live_shell();
            let below = t.rec.next_ord;
            let snap = if guest {
                (crate::set::door::guest_shell(shell), live, pending, vec![], None, below, vec![], true)
            } else {
                let queue = t.rec.queue.clone();
                let draft = t.rec.draft.clone();
                let commands = st.commands_for(&shell.agent_id);
                (shell, live, pending, queue, draft, below, commands, false)
            };
            if let Some(c) = st.conns.get_mut(&conn) {
                c.open.insert(p.id.clone());
            }
            if marked_read {
                st.emit_shell(&self.store, &p.id, true);
            }
            snap
        };
        shell.unread = false;
        let (mut entries, more) = self
            .store
            .history_newest(&p.id, below, limit, compact)
            .await
            .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
        if let Some(live) = live {
            match entries.iter_mut().find(|e| e.id() == Some(live.id.as_str())) {
                Some(slot) => *slot = Entry::Agent(live),
                None => entries.push(Entry::Agent(live)),
            }
        }
        let restores = if guest {
            entries.iter_mut().for_each(crate::set::door::guest_entry);
            vec![]
        } else {
            let st = self.lock();
            st.threads
                .get(&p.id)
                .map(|t| t.rec.restores.iter().rev().map(|r| r.restore.clone()).collect())
                .unwrap_or_default()
        };
        Ok(ThreadDetail { shell, entries, pending, queue, draft, more, restores, commands })
    }

    /// Sends a message to a thread: queued while it works or waits, otherwise a new run.
    pub(crate) fn send_text(self: &Arc<Self>, tid: &str, text: String) -> ApiResult<bool> {
        let p = ThreadSendParams::new(tid, text);
        if p.text.trim().is_empty() {
            return Err(ApiError::bad("the message is empty"));
        }
        let mut st = self.lock();
        let t = st.thread(&p.id)?;
        if t.run.is_some() || t.busy {
            if t.rec.queue.len() >= QUEUE_CAP {
                return Err(ApiError::conflict("the queue is full"));
            }
            t.rec.queue.push(QueuedMessage {
                prompt_suggestion: false,
                id: new_id("u"),
                at: now_ms(),
                text: p.text,
                send_at: None,
                attachments: None,
                mentions: None,
            });
            t.rec.shell.queued = t.rec.queue.len() as u32;
            let queue = t.rec.queue.clone();
            st.emit(Event::Queue(QueueEvent { thread_id: p.id.clone(), queue }));
            st.emit_shell(&self.store, &p.id, true);
            return Ok(true);
        }
        let agent = t.rec.shell.agent_id.clone();
        let project = t.rec.shell.project_id.clone();
        self.check_agent(&st, &agent)?;
        self.budget_refusal(&st, project.as_deref())?;
        self.start_run(&mut st, &p.id, p.text, false);
        Ok(false)
    }

    fn thread_retry(self: &Arc<Self>, p: IdParams) -> ApiResult<Value> {
        let mut st = self.lock();
        let t = st.thread(&p.id)?;
        if t.run.is_some() || t.busy {
            return Err(ApiError::conflict("the thread is working"));
        }
        let text = t.rec.last_text.clone().ok_or_else(|| ApiError::conflict("nothing to retry"))?;
        let agent = t.rec.shell.agent_id.clone();
        let project = t.rec.shell.project_id.clone();
        self.check_agent(&st, &agent)?;
        self.budget_refusal(&st, project.as_deref())?;
        self.start_run(&mut st, &p.id, text, true);
        ok(Empty {})
    }

    /// PROTOCOL-2.md, "The day's tallies" (POLISH.md 20): counted on read from what is in memory, since this computer's
    /// own local midnight. No timer and no scan per event: inbox zero asks when it shows and when its lists change.
    fn inbox_day(&self) -> DayTally {
        let now = now_ms();
        // Local midnight: now less the minutes past it on this computer's clock and the time within this minute.
        let start = match crate::alerts::local_minute(now) {
            Some(m) => now - i64::from(m) * 60_000 - now.rem_euclid(60_000),
            None => now - now.rem_euclid(86_400_000),
        };
        let st = self.lock();
        let mut d = DayTally { start, done: 0, failed: 0, working: 0, done_ids: vec![] };
        let mut done: Vec<(i64, &Id)> = Vec::new();
        for t in st.threads.values().filter(|t| !st.bots.is_bot_thread(&t.rec.shell.id) && t.rec.shell.side_of.is_none()) {
            let s = &t.rec.shell;
            // Round 9: one count with the Inbox's "Done today", which lists `doneIds`: an archived thread has left
            // the Done list, and a failed thread marked done is done, not failed.
            if s.archived {
                continue;
            }
            if let Some(at) = t.rec.done_at.filter(|at| s.done && *at >= start) {
                done.push((at, &s.id));
            }
            if !s.done && s.attention.kind == AttentionKind::Failure && s.attention.at >= start {
                d.failed += 1;
            }
            if s.run == RunState::Working {
                d.working += 1;
            }
        }
        done.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
        d.done = done.len() as u32;
        d.done_ids = done.into_iter().map(|(_, id)| id.clone()).collect();
        d
    }

    pub(crate) fn thread_update(self: &Arc<Self>, p: ThreadUpdateParams) -> ApiResult<Value> {
        self.thread_update_told(p, false)
    }

    /// `thread.update`; `told`: the new level reaches the working agent with the answer that moves it (a plan approved
    /// at a level: Claude Code's allow carries `setMode`, cards.rs), so it is not told a second time and the notice
    /// says at once that the reply goes on at it.
    pub(crate) fn thread_update_told(self: &Arc<Self>, p: ThreadUpdateParams, told: bool) -> ApiResult<Value> {
        let mut st = self.lock();
        if let Some(a) = &p.agent_id {
            self.check_agent(&st, a)?;
        }
        if p.access == Some(Access::Unknown) {
            return Err(ApiError::bad("unknown access level"));
        }
        let t = st.thread(&p.id)?;
        if t.run.as_ref().is_some_and(|r| !r.linked_dirs.is_empty())
            && p.access.is_some_and(|a| a != t.rec.shell.access && a != Access::Plan)
        {
            return Err(ApiError::conflict("Stop the linked turn before increasing access"));
        }
        if p.agent_id.as_ref().is_some_and(|a| *a != t.rec.shell.agent_id) && t.run.is_some() {
            return Err(ApiError::conflict("the agent cannot change while it works"));
        }
        // Round 9: archive, tags and folder (filing.rs), checked and put before the rest so a refusal changes nothing.
        let tags = p.tags.as_deref().map(crate::filing::tags_of).transpose()?;
        let folder = p.folder.as_deref().map(crate::filing::folder_of).transpose()?;

        // r12-activity: what the thread was on, so a change's notice can say "from → to". A thread with no model of
        // its own was on its agent's default.
        let default_model = |st: &State, a: &str| st.agents.iter().find(|x| x.id == a).and_then(|x| x.default_model.clone());
        let fast_choice = if let Some(on) = p.fast {
            let agent = p.agent_id.clone().unwrap_or_else(|| t.rec.shell.agent_id.clone());
            let model = p.model.clone().or_else(|| (agent == t.rec.shell.agent_id).then(|| t.rec.shell.model.clone()).flatten());
            Some((crate::probe::fast_choice(&st.agents, &agent, model.as_deref().filter(|m| !m.is_empty()))?, on))
        } else { None };
        let (was_agent, was_model, was_effort, said) = {
            let t = st.thread(&p.id)?;
            (t.rec.shell.agent_id.clone(), t.rec.shell.model.clone(), t.rec.shell.effort.clone(), t.rec.next_ord > 0)
        };
        let was_model = was_model.or_else(|| default_model(&st, &was_agent));
        let now_model = |st: &State, a: &str| match &p.model {
            Some(m) if !m.is_empty() => Some(m.clone()),
            _ => default_model(st, a),
        };
        let new_agent_model = p.agent_id.as_ref().filter(|a| **a != was_agent).map(|a| now_model(&st, a));
        let same_agent_model = now_model(&st, &was_agent);
        // A program-only change uses the same Codex session, goal and context window.
        let model_key = |m: &String| if base_of(&was_agent) == "codex" {
            crate::daybreak::split(m).1.to_owned()
        } else {
            m.clone()
        };
        let switched = new_agent_model.is_some() || (p.model.is_some()
            && same_agent_model.as_ref().map(model_key) != was_model.as_ref().map(model_key));
        if switched {
            let rec = &st.thread(&p.id)?.rec;
            if rec.context_options.objective.is_some() && rec.session.is_some() && !rec.brief {
                return Err(ApiError::conflict("Clear this session’s goal before changing models"));
            }
        }
        let filed = crate::filing::update(&mut st, &p, tags, folder)?;
        if switched {
            let known = if new_agent_model.is_none() {
                crate::context::model_window(&st, &was_agent, same_agent_model.as_deref())
            } else {
                None // Changing provider always starts a separately briefed session.
            };
            let t = st.thread(&p.id)?;
            if new_agent_model.is_some() {
                t.rec.shell.can_compact = false;
                t.rec.context_options = Default::default();
            }
            // A resumed session can overflow before the provider gets a chance to summarize.
            let fits = known.zip(t.rec.shell.context.as_ref()).is_some_and(|(new, old)| new >= old.size);
            if said && t.rec.shell.side_of.is_none() && !fits {
                t.rec.brief = true;
            }
            Self::reset_fill(&mut st, &p.id);
        }
        let t = st.thread(&p.id)?;
        let now = now_ms();
        let mut notices = Vec::new();
        let s = &mut t.rec.shell;
        let mut changed = filed;
        if let Some(title) = p.title {
            changed |= s.title != title;
            s.title = title;
            // r23-inbox: a title set by hand is never named over (naming.rs).
            t.rec.title_by_hand = true;
            t.rec.name_due = false;
        }
        // TOOLS.md: "Let this thread use Lumen".
        if let Some(on) = p.lumen_tools {
            changed |= s.lumen_tools != Some(on);
            s.lumen_tools = Some(on);
        }
        if let Some(a) = p.access
            && a != s.access
        {
            let was_access = s.access;
            s.access = a;
            changed = true;
            let notice = NoticeEntry {
                access: Some(a),
                from_access: Some(was_access).filter(|w| *w != Access::Unknown),
                ..NoticeEntry::new(new_id("e"), now, Notice::AccessChanged)
            };
            // AGENTS-11: the change reaches a reply that works now, or the engine holds it there; the notice says which.
            let agent = s.agent_id.clone();
            match t.run.as_mut() {
                None => notices.push(notice),
                Some(r) => match if told && base_of(&agent) == "claude" { crate::agents::Live::Reads } else { crate::agents::changes_live(&agent) } {
                    crate::agents::Live::Reads => {
                        r.agent_access = a;
                        notices.push(NoticeEntry { applies: Some(r.rehold(a)), ..notice });
                    }
                    crate::agents::Live::Fixed => notices.push(NoticeEntry { applies: Some(r.rehold(a)), ..notice }),
                    crate::agents::Live::Tells => {
                        // Held at once where it is lower; the notice waits for the agent's answer (a moment at most).
                        r.rehold(a);
                        let answer = crate::run::AccessAnswer::new(self, &p.id, r.id, a, notice);
                        let change = crate::agents::AccessChange { level: a, answer: answer.clone() };
                        if r.access_change.send(change).is_err() {
                            answer.reply_later(false);
                        }
                        answer.timeout(ACCESS_ANSWER);
                    }
                },
            }
        }
        if let Some(a) = p.agent_id
            && a != s.agent_id
        {
            // The new agent starts a session of its own, briefed with the conversation so far.
            t.rec.brief = t.rec.next_ord > 0;
            s.fast_models.clear();
            s.agent_id = a.clone();
            s.model = None;
            s.effort = None;
            changed = true;
            notices.push(NoticeEntry {
                agent_id: Some(a),
                from_agent_id: Some(was_agent.clone()),
                from_model: was_model.clone(),
                model: new_agent_model.clone().flatten(),
                ..NoticeEntry::new(new_id("e"), now, Notice::AgentChanged)
            });
        }
        if let Some((model, on)) = fast_choice {
            s.fast_models.retain(|m| m != &model);
            if on { s.fast_models.push(model); }
            changed = true;
        }
        let agent_stays = new_agent_model.is_none();
        if let Some(m) = p.model {
            s.model = (!m.is_empty()).then_some(m);
            changed = true;
            // r12-activity: the same agent on another model, once the thread has something in it.
            if agent_stays && said && same_agent_model.is_some() && same_agent_model != was_model {
                notices.push(NoticeEntry {
                    from_model: was_model.clone(),
                    model: same_agent_model.clone(),
                    agent_id: Some(was_agent.clone()),
                    ..NoticeEntry::new(new_id("e"), now, Notice::ModelChanged)
                });
            }
        }
        if let Some(e) = p.effort {
            let e = (!e.is_empty()).then_some(e);
            // r12-activity: and on another effort.
            if agent_stays && said && e.is_some() && e != was_effort {
                notices.push(NoticeEntry {
                    from_effort: was_effort.clone(),
                    effort: e.clone(),
                    agent_id: Some(was_agent.clone()),
                    ..NoticeEntry::new(new_id("e"), now, Notice::EffortChanged)
                });
            }
            s.effort = e;
            changed = true;
        }
        let mut look = filed && p.archived == Some(false);
        if let Some(d) = p.done {
            if s.done != d {
                changed = true;
                t.rec.done_at = d.then_some(now);
                if !d {
                    // Manual reopening takes priority until there is new activity.
                    t.rec.unarchived_at = Some(now);
                }
                look |= d;
            }
            s.done = d;
        }
        if let Some(u) = p.unread {
            changed |= s.unread != u;
            s.unread = u;
        }
        if let Some(pin) = p.pinned {
            changed |= s.pinned != pin;
            s.pinned = pin;
        }
        if let Some(on) = p.memory {
            changed |= s.memory_off == on;
            s.memory_off = !on;
        }
        let mut snoozed = false;
        if let Some(z) = p.snoozed_until {
            s.snoozed_until = (z > 0).then_some(z);
            snoozed = true;
            changed = true;
        }
        if let Some(d) = p.draft {
            t.rec.draft = (!d.is_empty()).then_some(d);
        }
        if !notices.is_empty() {
            t.rec.shell.updated_at = now;
        }
        let tid = p.id.clone();
        let mut entries = Vec::new();
        for n in notices {
            let ord = t.rec.next_ord;
            t.rec.next_ord += 1;
            entries.push((ord, Entry::Notice(n)));
        }
        for (ord, entry) in entries {
            self.store.put_entry(&tid, ord, &entry);
            st.emit(Event::Entry(EntryEvent { thread_id: tid.clone(), entry }));
        }
        if changed {
            st.emit_shell(&self.store, &tid, true);
        } else if let Some(t) = st.threads.get(&tid) {
            self.store.put_thread(&t.rec);
        }
        drop(st);
        if snoozed || look {
            self.snooze.notify_one();
        }
        ok(Empty {})
    }

    /// Wakes every thread whose snooze has passed: the field is cleared and a `shell` follows.
    /// Returns when the next snooze ends, if any is left.
    pub(crate) fn wake_snoozed(&self) -> Option<Time> {
        let now = self.clock.now();
        let mut st = self.lock();
        let due: Vec<Id> = st
            .threads
            .values()
            .filter(|t| t.rec.shell.snoozed_until.is_some_and(|z| z <= now))
            .map(|t| t.rec.shell.id.clone())
            .collect();
        for tid in due {
            if let Some(t) = st.threads.get_mut(&tid) {
                t.rec.shell.snoozed_until = None;
            }
            st.emit_shell(&self.store, &tid, true);
        }
        st.threads.values().filter_map(|t| t.rec.shell.snoozed_until).min()
    }

    /// The one snooze timer: it sleeps until the earliest snooze ends, or until a snooze is set,
    /// and with no snooze it only waits to be told. Nothing runs while nothing is snoozed.
    pub async fn snooze_timer(self: Arc<Self>) {
        // Rust's clock stands still while a Mac sleeps, so a long wait is cut into hours and the
        // wall clock read again; that wakes at most once an hour, and only while a snooze is set.
        const MOST: i64 = 60 * 60 * 1000;
        loop {
            let next = [self.wake_snoozed(), self.send_due(), self.schedules_due(), self.archive_due(), self.undone_due()].into_iter().flatten().min();
            match next {
                Some(at) => {
                    let wait = (at - self.clock.now()).clamp(0, MOST) as u64;
                    tokio::select! {
                        _ = tokio::time::sleep(std::time::Duration::from_millis(wait + 1)) => {}
                        _ = self.snooze.notified() => {}
                    }
                }
                None => self.snooze.notified().await,
            }
        }
    }

    fn thread_unqueue(&self, p: ThreadUnqueueParams) -> ApiResult<Value> {
        let mut st = self.lock();
        let t = st.thread(&p.id)?;
        let before = t.rec.queue.len();
        t.rec.queue.retain(|q| q.id != p.queued_id);
        if t.rec.queue.len() == before {
            return Err(ApiError::not_found("no such queued message"));
        }
        t.rec.shell.queued = t.rec.queue.len() as u32;
        let queue = t.rec.queue.clone();
        st.emit(Event::Queue(QueueEvent { thread_id: p.id.clone(), queue }));
        st.emit_shell(&self.store, &p.id, true);
        ok(Empty {})
    }

    fn thread_delete(self: &Arc<Self>, p: IdParams) -> ApiResult<Value> {
        // PROTOCOL-2.md: its side chat and second opinions go with it; a side thread goes by side.remove.
        if crate::side::is_side(&self.lock(), &p.id) {
            self.side_remove(&p.id)?;
            return ok(Empty {});
        }
        self.side_drop_all(&p.id);
        // A move to a worktree that waited is forgotten with the thread.
        if let Some(t) = self.lock().threads.get_mut(&p.id) {
            t.rec.isolate_later = None;
        }
        self.stop_thread(&p.id, false)?;
        let mut st = self.lock();
        if st.threads.get(&p.id).is_some_and(|t| t.busy) {
            return Err(ApiError::conflict("the thread is busy with a change to its files"));
        }
        let folder = self.thread_folder(&st, &p.id);
        let t = st.threads.remove(&p.id).ok_or_else(|| ApiError::not_found("no such thread"))?;
        self.forget_thread_checkpoints(&p.id, folder);
        self.store.delete_thread(&p.id);
        st.grants.retain(|g| !(g.0 == "thread" && g.1 == p.id));
        for c in st.conns.values_mut() {
            c.open.remove(&p.id);
        }
        st.recount_working(t.rec.shell.project_id.as_deref());
        st.emit(Event::ShellGone(GoneEvent { id: p.id.clone() }));
        drop(st);
        self.terminals_of_thread_end(&p.id);
        ok(Empty {})
    }

    /// Starts the first queued message that is due, when the thread is idle, free and its queue is not held.
    pub(crate) fn pump(self: &Arc<Self>, st: &mut State, tid: &str) {
        let now = self.clock.now();
        let Some(t) = st.threads.get_mut(tid) else { return };
        if t.run.is_some() || t.busy || t.rec.held {
            return;
        }
        let Some(i) = t.rec.queue.iter().position(|q| q.send_at.is_none_or(|at| at <= now)) else { return };
        let next = t.rec.queue.remove(i);
        t.rec.shell.queued = t.rec.queue.len() as u32;
        let queue = t.rec.queue.clone();
        let agent = t.rec.shell.agent_id.clone();
        if self.check_agent(st, &agent).is_err() {
            // The agent went: the message waits where it was.
            let t = st.threads.get_mut(tid).expect("thread");
            t.rec.queue.insert(i, next);
            t.rec.shell.queued = t.rec.queue.len() as u32;
            return;
        }
        st.emit(Event::Queue(QueueEvent { thread_id: tid.to_string(), queue }));
        self.start_queued(st, tid, next);
    }

    /// The folder a thread's agent runs in: its project's, or a folder of its own.
    pub(crate) fn thread_folder(&self, st: &State, tid: &str) -> PathBuf {
        // A side chat or second opinion works where its thread does.
        if let Some(of) = crate::side::side_of(st, tid).filter(|o| o.thread_id != tid && o.kind != SideKind::Reached) {
            return self.thread_folder(st, &of.thread_id.clone());
        }
        if let Some(p) = self.bot_folder(st, tid) {
            return p;
        }
        if let Some(t) = st.threads.get(tid)
            && let Some(w) = &t.rec.shell.worktree
        {
            let mut p = PathBuf::from(&w.path);
            if let Some(sub) = t.rec.worktree_sub.as_deref().filter(|s| !s.is_empty()) {
                p = p.join(sub);
            }
            return p;
        }
        let project =
            st.threads.get(tid).and_then(|t| t.rec.shell.project_id.as_ref()).and_then(|p| st.projects.get(p));
        match project {
            Some(p) => PathBuf::from(&p.path),
            None => self.home.join("threads").join(tid),
        }
    }

    /// Stops every run, for a clean shutdown.
    pub fn stop_all(self: &Arc<Self>) {
        self.closing.store(true, std::sync::atomic::Ordering::SeqCst);
        self.end_warm();
        let ids: Vec<Id> =
            self.lock().threads.iter().filter(|(_, t)| t.run.is_some()).map(|(k, _)| k.clone()).collect();
        for id in ids {
            let _ = self.stop_thread(&id, true);
        }
    }

    pub(crate) fn run_alive(self: &Arc<Self>) -> RunAlive {
        self.runs_alive.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.awake.follow(&self.runs_alive);
        RunAlive(self.clone())
    }

    /// Waits until every run task has ended (at most `limit`).
    pub async fn runs_ended(&self, limit: std::time::Duration) {
        let _ = tokio::time::timeout(limit, async {
            loop {
                let gone = self.runs_gone.notified();
                if self.runs_alive.load(std::sync::atomic::Ordering::SeqCst) == 0 {
                    return;
                }
                gone.await;
            }
        })
        .await;
    }

    /// Waits until everything the engine has written is on disk.
    pub async fn flush(&self) {
        self.store.flush().await;
    }

    /// Writes everything and folds the log into the database, for a shutdown.
    pub async fn checkpoint(&self) {
        self.store.checkpoint().await;
    }
}

impl State {
    /// PREVIEW.md: the room left in a connection's queue of frames; `None` when it is gone.
    pub(crate) fn conn_room(&self, id: u64) -> Option<usize> {
        self.conns.get(&id).map(|c| c.tx.capacity())
    }
}
