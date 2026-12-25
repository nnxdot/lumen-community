//! Restarts for security updates on a machine nobody sits at (CLOUD.md, "The engine on the machine"; CONNECT-27).
//!
//! Cloud's set-up puts in a helper, as root: `lumen-reboot.path` watches `/run/lumen-reboot/` and restarts the machine
//! when a file named `request` appears there (at most once in 15 minutes). The engine asks for that:
//! - by itself, once `/run/reboot-required` is there and nothing has run or changed for 30 minutes;
//! - from a device, `machine.restart`, which says first what it would stop.
//!
//! Only an engine whose machine has the helper does any of this. It watches `/run` for the file (no timer until it is
//! there), then looks every 10 minutes while it waits.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use lumen_proto::*;
use serde_json::Value;

use crate::engine::{ApiError, ApiResult, Engine};

const HELPER: &str = "usr/local/libexec/lumen-reboot";
const REQUESTS: &str = "run/lumen-reboot";
const NEEDED: &str = "run/reboot-required";
const NEEDED_PKGS: &str = "run/reboot-required.pkgs";
/// Nothing has run or changed for this long before it restarts by itself.
const QUIET_MS: i64 = 30 * 60 * 1000;
const LOOK_EVERY: Duration = Duration::from_secs(600);

#[derive(Default)]
pub struct UpkeepRt {
    /// The folder the machine's paths are under: `/`, or a test's.
    root: Option<PathBuf>,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    since: Option<Time>,
    restarting_at: Option<Time>,
    watching: bool,
}

impl UpkeepRt {
    pub(crate) fn new(root: Option<PathBuf>) -> UpkeepRt {
        UpkeepRt { root, inner: Mutex::default() }
    }
    fn path(&self, rel: &str) -> PathBuf {
        self.root.clone().unwrap_or_else(|| PathBuf::from("/")).join(rel)
    }
    /// The helper is there: a Linux machine Cloud set up (or a test's folder).
    pub(crate) fn helper(&self) -> bool {
        (cfg!(target_os = "linux") || self.root.is_some()) && self.path(HELPER).is_file()
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }
}

fn packages(p: &Path) -> Vec<String> {
    std::fs::read_to_string(p)
        .map(|t| {
            let mut v: Vec<String> = t.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect();
            v.dedup();
            v.truncate(50);
            v
        })
        .unwrap_or_default()
}

impl Engine {
    /// What runs now that a restart would stop: turns, agents' sign-ins and installs, and an engine update.
    fn upkeep_running(&self) -> u32 {
        let st = self.lock();
        let turns = st.threads.values().filter(|t| t.rec.shell.run == RunState::Working).count();
        (turns + st.setup.working()) as u32
    }

    /// When something last changed here (a thread's last change).
    fn upkeep_last_change(&self) -> Time {
        let st = self.lock();
        st.threads.values().map(|t| t.rec.shell.updated_at).max().unwrap_or(0)
    }

    pub(crate) fn upkeep_state(&self) -> MachineUpkeep {
        let u = &self.upkeep;
        let helper = u.helper();
        let needed = helper && u.path(NEEDED).exists();
        let i = u.lock();
        MachineUpkeep {
            helper,
            needed,
            packages: if needed { packages(&u.path(NEEDED_PKGS)) } else { vec![] },
            since: if needed { i.since } else { None },
            running: self.upkeep_running(),
            restarting_at: i.restarting_at,
        }
    }

    /// Asks the helper to restart the machine.
    fn upkeep_ask(&self) -> ApiResult<()> {
        let dir = self.upkeep.path(REQUESTS);
        std::fs::write(dir.join("request"), b"")
            .map_err(|e| ApiError::new(ErrorCode::Unavailable, format!("The restart helper can't be asked ({e}).")))?;
        self.upkeep.lock().restarting_at = Some(self.clock.now());
        Ok(())
    }

    pub(crate) fn upkeep_call(&self, method: &str, p: Value) -> Option<ApiResult<Value>> {
        Some(match method {
            MachineUpkeepGet::NAME => Ok(serde_json::to_value(self.upkeep_state()).expect("serializes")),
            MachineRestart::NAME => {
                let p: MachineRestartParams = match crate::set::parse(&p) {
                    Ok(p) => p,
                    Err(e) => return Some(Err(e)),
                };
                if !self.upkeep.helper() {
                    return Some(Err(ApiError::new(
                        ErrorCode::Unavailable,
                        "This computer can't be restarted from Lumen: only a server Cloud set up has the helper for it.",
                    )));
                }
                let running = self.upkeep_running();
                if running > p.stops {
                    return Some(Err(ApiError::conflict(format!(
                        "More is running there now than when you looked ({running}). Look again before you restart it."
                    ))));
                }
                self.upkeep_ask().map(|_| serde_json::json!({}))
            }
            _ => return None,
        })
    }

    /// At start, on a machine with the helper: watches for `/run/reboot-required` and restarts when it is quiet.
    pub(crate) fn upkeep_start(self: &Arc<Self>) {
        if !self.upkeep.helper() {
            return;
        }
        {
            let mut i = self.upkeep.lock();
            if i.watching {
                return;
            }
            i.watching = true;
        }
        let e = self.clone();
        tokio::spawn(async move {
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<()>();
            // `/run` itself, not recursively: the file appears and goes there. A watch that can't be made is looked
            // after by the slow look below.
            let run = e.upkeep.path("run");
            let _watcher = {
                use notify::Watcher;
                let tx = tx.clone();
                notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
                    if ev.is_ok_and(|ev| ev.paths.iter().any(|p| p.file_name().is_some_and(|n| n == "reboot-required")))
                    {
                        let _ = tx.send(());
                    }
                })
                .and_then(|mut w| w.watch(&run, notify::RecursiveMode::NonRecursive).map(|_| w))
                .ok()
            };
            let watched = _watcher.is_some();
            let _ = tx.send(());
            loop {
                if e.upkeep.path(NEEDED).exists() {
                    let now = e.clock.now();
                    e.upkeep.lock().since.get_or_insert(now);
                    let quiet = e.upkeep_running() == 0 && now - e.upkeep_last_change() >= QUIET_MS;
                    let asked = e.upkeep.lock().restarting_at.is_some_and(|t| now - t < 6 * 3600 * 1000);
                    if quiet && !asked {
                        match e.upkeep_ask() {
                            Ok(()) => println!("lumen-engine: restarting the machine for its security updates"),
                            Err(err) => eprintln!("lumen-engine: {}", err.message),
                        }
                    }
                    // While it waits: a look every 10 minutes.
                    tokio::select! {
                        _ = rx.recv() => {}
                        _ = tokio::time::sleep(LOOK_EVERY) => {}
                    }
                } else {
                    e.upkeep.lock().since = None;
                    if watched {
                        if rx.recv().await.is_none() {
                            return;
                        }
                    } else {
                        tokio::time::sleep(LOOK_EVERY).await;
                    }
                }
            }
        });
    }
}
