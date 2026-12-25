//! The Lumen Next engine: runs coding agents and serves `docs/PROTOCOL.md` on 127.0.0.1.
//!
//! [`start`] opens a data folder, binds the WebSocket and writes `engine.json`; the program
//! `lumen-engine` is a thin shell around it.

/// The account (docs/ACCOUNT.md).
pub mod account;
mod account_join;
pub mod agents;
pub mod agent_env;
pub mod always;
/// The `lumen` command in a terminal (docs/HEALTH.md).
pub mod cli;
/// Notifications (docs/NOTIFY.md).
pub mod alerts;
mod desktop;
pub mod attach;
pub mod awake;
/// Lumi and bots (docs/BOTS.md).
pub mod bots;
pub mod cards;
pub mod checkpoint;
// r17-terms: comments in a thread, which never reach an agent.
pub mod comments;
mod context;
mod multirepo;
pub mod cloud;
pub mod cost;
mod daybreak;
pub mod engine;
pub mod extras;
/// Archive, tags and folders (round 9).
pub mod filing;
/// The Files panel (PROTOCOL-2.md, round 9).
pub mod files;
pub mod paths;
pub mod fork;
pub mod git;
pub mod gitops;
// GITHUB.md (round 9, lane github)
pub mod github;
// Round 15, lane github: Lumen's own GitHub sign-in.
pub mod github_auth;
pub mod ghlook;
pub mod gitrepo;
pub mod helpers;
pub mod keep;
pub mod icons;
/// Threads brought in from other apps (docs/IMPORT.md).
pub mod import;
/// A project's memory (docs/MEMORY.md).
pub mod memory;
pub mod mentions;
pub mod mention_kinds;
mod device_lab;
mod utility;
pub mod naming;
/// A message, a queue change or an answer done once by its sendId (docs/REMOTE.md, round 9).
pub mod once;
/// NOTIFY.md: a request or question read for a notice's keys.
mod pending_get;
/// Round 15: a row names a request only while its thread holds one.
mod needs;
/// The Preview pane (docs/PREVIEW.md).
pub mod preview;
pub mod probe;
/// A project's own parts: new by cloning or a folder, scripts, a worktree's setup and port (docs/PROJECTS.md).
pub mod projects;
pub mod proc;
/// Push to a phone whose app is closed (docs/PUSH.md).
pub mod pq;
pub mod push;
// LIVE.md (round 23): live cards on a phone.
pub mod live_card;
pub mod queue;
/// Round 29 (Sam's 142): a model's raw markers in its reply's words.
mod raw_marks;
pub mod relay;
/// r24-tailscale (docs/TAILSCALE.md).
pub mod tailscale;
pub mod remote;
pub mod reply_files;
mod review;
mod review_git;
// Round 28 (lane review): the Review page's repositories, pull requests, issues and alerts.
mod review_board;
pub mod run;
/// Schedules (docs/SCHEDULES.md).
pub mod schedules;
pub mod secret;
pub mod server;
pub mod service;
/// SET.md: the set of her devices and computers.
pub mod set;
pub mod setup;
pub mod settings;
/// Spend and budgets (round 9, lane spend; PROTOCOL-2.md).
pub mod spend;
// r29-spending (132): the agents' use outside Lumen, from their own histories.
pub mod outside;
pub mod side;
pub mod spawn;
pub mod store;
pub mod terminal;
pub mod tools;
// r22-reach: a thread that reaches her other computers (docs/REACH.md).
pub(crate) mod reach;
// r27-computer: using the computer (docs/COMPUTER.md).
pub mod computer;
pub mod undo;
/// Updates (docs/UPDATES.md).
pub mod update;
pub mod upkeep;
pub mod usage;
pub use lumen_engine_util as util;
pub mod warm;
// R25-WAKE.md: helpers report back to the thread's agent by themselves.
pub mod wake;
// Round 16 (recover): the engine notices its own stall.
pub mod watchdog;
// Round 15, lane visuals: what agents are told about drawing in a reply, and show_html.
pub mod visuals;
// Round 16, lane theme: themes kept with versions, shared with the set, and the theme tool (THEMES.md).
pub mod themes;
// Round 28 (lane folders, Sam's 105): the agents' `folders` tool.
pub mod folders;
// R24-PETS.md: her composer pets and Draw me a pet.
pub mod pets;
// Round 19, lane addons-core: add-ons kept, checked, granted and synced (ADDONS.md).
pub mod addons;
pub mod webfonts;
pub mod iconsets;

use std::{fs::File, io, path::PathBuf, sync::Arc};

pub use engine::{Config, Engine};

/// A running engine.
pub struct Running {
    pub engine: Arc<Engine>,
    pub port: u16,
    pub home: PathBuf,
    serve: tokio::task::JoinHandle<()>,
    snooze: tokio::task::JoinHandle<()>,
    _lock: File,
}

/// Starts an engine on `port` (see [`server::bind`]): one per data folder.
pub async fn start(config: Config, port: Option<u16>) -> io::Result<Running> {
    std::fs::create_dir_all(&config.home)?;
    // Opened without truncating: on Windows, truncating a file another engine holds locked fails, and that must
    // read as "another engine", not as an error.
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(config.home.join("engine.lock"))?;
    // A lock just let go can linger a moment (a child started at that instant holds a copy of
    // the file until it runs its program), so try for a little while.
    let mut tries = 0;
    loop {
        match lock.try_lock() {
            Ok(()) => break,
            Err(std::fs::TryLockError::WouldBlock) if tries < 40 => {
                tries += 1;
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(io::Error::new(io::ErrorKind::AddrInUse, "another engine is using this data folder"));
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(e),
        }
    }
    let home = config.home.clone();
    // HEALTH.md: a Restore or a Reset asked for before the restart, done before the database opens.
    if let Some(said) = setup::backup::at_start(&home) {
        eprintln!("lumen-engine: {said}");
    }
    // Round 16 (recover): each of its own files that can't be read is set aside before anything reads it.
    setup::recover::at_start(&home);
    let engine = Engine::open(config).await?;
    // What was recovered, at the top of Health's list.
    engine.recovered_take();
    let listener = server::bind(port).await?;
    let port = listener.local_addr()?.port();
    server::write_engine_file(&home, port, engine.token())?;
    engine.preview.local_port.store(port, std::sync::atomic::Ordering::SeqCst);
    {
        let e = engine.clone();
        tokio::spawn(async move {
            e.sweep_attachments().await;
            e.setup_load();
            e.updates_load();
            e.discover(crate::probe::Pass::Startup).await;
            e.find_icons().await;
        });
    }
    // r23-small (ICONS.md "Seen by itself"): a working project's icon is seen again by itself.
    engine.icons_watch();
    let serve = tokio::spawn(server::serve(engine.clone(), listener));
    // The remote listener, when it was on when the engine last stopped.
    if engine.remote_was_on.swap(false, std::sync::atomic::Ordering::SeqCst)
        && let Err(e) = engine.remote_set(Some(true), None)
    {
        eprintln!("lumen-engine: {}", e.message);
    }
    engine.set_start();
    // PROTOCOL-2.md, "Agents that outlive a restart": the runs an engine before this one kept carry on.
    engine.adopt_kept().await;
    // CLOUD.md: the servers on their way, a machine's own join, and its restarts.
    engine.cloud_load();
    engine.cloud_join_start();
    engine.upkeep_start();
    let snooze = tokio::spawn(engine.clone().snooze_timer());
    engine.push_start().await;
    engine.live_start();
    // The account, when it was signed in when the engine last stopped (docs/ACCOUNT.md).
    engine.account_start();
    tokio::spawn(engine.clone().fleet_timer());
    tokio::spawn(engine.clone().update_timer());
    // r22-updates: the agents' newest versions, and their updates by themselves between turns.
    tokio::spawn(engine.clone().agent_updates_timer());
    // HEALTH.md: Repair by itself and the day's backup.
    tokio::spawn(engine.clone().health_timer());
    Ok(Running { engine, port, home, serve, snooze, _lock: lock })
}

impl Running {
    /// Stops every run, writes what is left and removes `engine.json`.
    pub async fn shutdown(self) {
        self.serve.abort();
        self.snooze.abort();
        self.engine.set_shutdown();
        self.engine.remote_shutdown();
        self.engine.account_stop();
        // Ending for a restart, kept agents go on (PROTOCOL-2.md, "Agents that outlive a restart"); runs whose
        // agents are not kept stop as before.
        let keeping = self.engine.keeping_agents();
        self.engine.stop_all_but_kept(keeping);
        // AGENTSETUP.md: installs and sign-ins end with their programs.
        self.engine.setup_stop_all();
        self.engine.setup_ended(std::time::Duration::from_secs(5)).await;
        // Each terminal ends with its whole process tree.
        self.engine.terminals_end(std::time::Duration::from_secs(5)).await;
        // Each run ends its agent's whole process tree in its own task; wait for that, so no agent outlives the
        // engine (a runtime dropped first would end only the agents themselves, not what they started).
        self.engine.runs_ended_but_kept(keeping, std::time::Duration::from_secs(8)).await;
        self.engine.close_all();
        self.engine.checkpoint().await;
        server::remove_engine_file(&self.home);
    }
}

// Desktop packaging can compile this crate directly as the executable. Use
// the normal CLI entry point and keep the library target for other consumers.
#[cfg(lumen_standalone)]
extern crate self as lumen_engine;
#[cfg(lumen_standalone)]
#[path = "main.rs"]
mod program;
#[cfg(lumen_standalone)]
fn main() -> std::process::ExitCode {
    program::main()
}
