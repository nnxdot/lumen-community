//! Updates (docs/UPDATES.md): the engine's side.
//!
//! - **When it looks.** About 30 seconds after it starts, then every six hours (plus up to half an hour that depends
//!   on this computer's place in the line, so computers do not all look at once), and when the person presses Check
//!   now. One task that sleeps; between looks nothing runs. A build without a key or an address never looks.
//! - **What it does with a release.** It reads `release.json`, checks its signature, and [`lumen_update::choose`]s.
//!   A list that cannot be fetched or read, or whose signature is wrong, changes nothing but the words shown.
//! - **On a computer with the app** the app carries the engine: the engine only chooses, and the app downloads and
//!   installs both together (`update.download`, `update.report`). Its settings and state are kept here so that every
//!   device, a phone too, sees them.
//! - **A lone engine** downloads its own program for its platform, checks its size, SHA-256 and signature, runs its
//!   `--self-check`, and swaps it in (`lumen_update::swap`), only when no agent is working. Under a service manager
//!   (`--service`) it then ends with [`RESTART_CODE`] and the manager starts the new build; the guard
//!   (`lumen_update::guard`) puts the old one back if the new one dies twice in its first minutes.

use std::{path::PathBuf, sync::Arc, time::Duration};

use lumen_proto::*;
use lumen_update::{
    BUILD, Keys,
    choose::{Me, Pick, choose},
    fetch::{self, FetchError},
    guard,
    release::{self, Manifest, Release},
    state::{Changed, Kept},
    swap,
};
use serde_json::Value;
use tokio::sync::Notify;

use crate::engine::{ApiError, ApiResult, Engine};

/// What a lone engine ends with after it swapped in a new build: "start me again". A service unit restarts on it.
pub const RESTART_CODE: u8 = 75;
/// Between looks.
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// The first look after a start.
const FIRST: Duration = Duration::from_secs(30);
/// The most a lone engine's program may be.
const PROGRAM_MOST: u64 = 256 * 1024 * 1024;
const SELF_CHECK_TIME: Duration = Duration::from_secs(60);

/// How this engine updates, given by the program that starts it.
#[derive(Debug, Clone)]
pub struct Setup {
    /// Ed25519, and the post-quantum pair when this build has one: then every signature must be all three.
    pub keys: Keys,
    pub base: Option<String>,
    pub carrier: UpdateCarrier,
    /// A lone engine's own program, which it replaces.
    pub exe: Option<PathBuf>,
    /// Run by a service manager (`--service`), which starts it again after [`RESTART_CODE`].
    pub service: bool,
}

impl Setup {
    /// Nothing: an engine that never looks (tests, `--self-check`).
    pub fn none() -> Setup {
        Setup { keys: Keys::default(), base: None, carrier: UpdateCarrier::Engine, exe: None, service: false }
    }
    /// The key and the address built in (and `LUMEN_COMMUNITY_UPDATE_URL` when it runs).
    pub fn from_build(carrier: UpdateCarrier) -> Setup {
        Setup {
            keys: lumen_update::built_in_keys(),
            base: lumen_update::base_url(),
            carrier,
            exe: std::env::current_exe().ok(),
            service: false,
        }
    }
    fn set_up(&self) -> bool {
        !self.keys.is_empty() && self.base.is_some()
    }
}

impl Updates {
    /// CLOUD.md: where Lumen is published and the keys that sign it, when this build names both.
    pub(crate) fn signed_base(&self) -> Option<(String, Keys)> {
        if !self.setup.set_up() {
            return None;
        }
        Some((self.setup.base.clone()?, self.setup.keys.clone()))
    }
}

mod fleet;

/// What the engine holds.
pub struct Updates {
    fleet: fleet::Fleet,
    setup: Setup,
    home: PathBuf,
    inner: std::sync::Mutex<Inner>,
    /// Told on Check now, and when "Update Lumen by itself" is turned on.
    wake: Notify,
    /// One look at a time.
    busy: Arc<tokio::sync::Mutex<()>>,
    /// Told when a lone engine has a new build in place and should end with [`RESTART_CODE`].
    restart: Notify,
    restarting: std::sync::atomic::AtomicBool,
}

struct Inner {
    kept: Kept,
    phase: UpdatePhase,
    /// The release chosen, and whether it was staged.
    chosen: Option<(Release, bool)>,
    staged_share: Option<u8>,
    error: Option<String>,
    /// R22: another computer asked this computer's app to install and restart (`update.set {restart}`); when.
    restart_asked: Option<i64>,
    /// Build 16: the app's download so far, while it downloads (`update.report`).
    progress: Option<lumen_proto::UpdateProgress>,
}

impl Updates {
    pub fn new(home: PathBuf, setup: Setup) -> Updates {
        let mut kept = Kept::load(&home);
        // What changed is shown by the build it describes; one that went back drops it.
        if kept.changed.as_ref().is_some_and(|c| c.build != BUILD) {
            kept.changed = None;
        }
        Updates {
            fleet: fleet::Fleet::load(&home),
            setup,
            home,
            inner: std::sync::Mutex::new(Inner {
                kept,
                phase: UpdatePhase::Idle,
                chosen: None,
                staged_share: None,
                error: None,
                restart_asked: None,
                progress: None,
            }),
            wake: Notify::new(),
            busy: Arc::new(tokio::sync::Mutex::new(())),
            restart: Notify::new(),
            restarting: Default::default(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn save(&self, i: &Inner) {
        if let Err(e) = i.kept.save(&self.home) {
            eprintln!("lumen-engine: the update settings could not be saved: {e}");
        }
    }

    pub fn state(&self) -> UpdateState {
        let i = self.lock();
        let offer = i.chosen.as_ref().map(|(r, staged)| UpdateOffer {
            version: r.version.clone(),
            build: r.build,
            notes: r.notes.clone(),
            staged: *staged,
            size: self.artifact_size(r),
        });
        UpdateState {
            channel: Some(if i.kept.beta { UpdateChannel::Beta } else { UpdateChannel::Stable }),
            set_up: self.setup.set_up(),
            carrier: self.setup.carrier,
            version: env!("CARGO_PKG_VERSION").into(),
            build: BUILD,
            auto: i.kept.auto,
            first: i.kept.first,
            phase: i.phase,
            offer,
            staged_share: i.staged_share,
            checked_at: i.kept.last_check,
            error: i.error.clone(),
            // Shown by the build it describes only (not by the build that is installing it).
            changed: i.kept.changed.as_ref().filter(|c| c.build == BUILD).map(|c| UpdateChanged {
                from_build: c.from,
                version: c.version.clone(),
                build: c.build,
                notes: c.notes.clone(),
            }),
            went_back: i.kept.went_back.as_ref().map(|w| UpdateWentBack { from: w.from, to: w.to, at: w.at }),
            restart_asked: i.restart_asked,
            progress: if i.phase == UpdatePhase::Downloading { i.progress } else { None },
        }
    }

    fn artifact_size(&self, r: &Release) -> u64 {
        let p = lumen_update::platform();
        match self.setup.carrier {
            UpdateCarrier::App => r.app.iter().find(|(k, _)| k.starts_with(&p)).map(|(_, a)| a.size).unwrap_or(0),
            _ => r.engine.get(&p).map(|a| a.size).unwrap_or(0),
        }
    }

    /// Resolves when a lone engine should end so its service manager starts the new build.
    pub async fn restart_wanted(&self) {
        loop {
            let n = self.restart.notified();
            if self.restarting.load(std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            n.await;
        }
    }

    pub fn is_restarting(&self) -> bool {
        self.restarting.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// The guard, at the very start of a lone engine (before its engine opens): counts this start, or puts the build
/// before back. `Err` carries the words for the log; `Ok(true)` means the old build is back in place and this
/// process should end so it starts.
pub fn guard_at_start(home: &std::path::Path, exe: &std::path::Path) -> Result<bool, String> {
    match guard::at_start(home, BUILD) {
        guard::AtStart::Nothing | guard::AtStart::Trying { .. } => Ok(false),
        guard::AtStart::GoBack { bad, good } => {
            swap::go_back(exe).map_err(|e| {
                format!("build {bad} stopped twice in its first minutes, and build {good} could not be put back: {e}")
            })?;
            let mut k = Kept::load(home);
            k.refused.insert(bad);
            k.went_back = Some(lumen_update::state::WentBack { from: bad, to: good, at: lumen_update::now_ms() });
            k.changed = None;
            let _ = k.save(home);
            eprintln!("lumen-engine: build {bad} stopped twice in its first minutes; build {good} is back");
            Ok(true)
        }
    }
}

impl Engine {
    fn update_emit(&self) {
        let update = self.updates.state();
        self.lock().emit(Event::Update(UpdateEvent { update }));
    }

    fn working_count(&self) -> usize {
        let st = self.lock();
        st.setup.working() + st.threads.values().filter(|t| t.rec.shell.run == RunState::Working).count()
    }

    /// The task that looks for updates: at start, then every six hours. Ends at once when updates are not set up.
    pub async fn update_timer(self: Arc<Self>) {
        if !self.updates.setup.set_up() {
            return;
        }
        // A start being tried settles once it has stayed up for the guard's time.
        if self.updates.setup.carrier == UpdateCarrier::Engine && guard::trying(&self.home, BUILD) {
            let e = self.clone();
            tokio::spawn(async move {
                tokio::time::sleep(guard::settle()).await;
                if guard::settled(&e.home, BUILD) {
                    eprintln!("lumen-engine: build {BUILD} has stayed up; it is trusted");
                }
            });
        }
        let place = self.updates.lock().kept.place as u64;
        let spread = Duration::from_secs(place * 18);
        // LUMEN_UPDATE_FIRST (1 to 600 seconds): the first look sooner or later, for tests.
        let mut wait = std::env::var("LUMEN_UPDATE_FIRST")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|s| (1..=600).contains(s))
            .map(Duration::from_secs)
            .unwrap_or(FIRST);
        loop {
            let auto = self.updates.lock().kept.auto && !self.fleet_pending("lumen");
            // Rust's clock stands still while a computer sleeps, so a long wait is cut into hours.
            let until = std::time::SystemTime::now() + wait;
            let woken = loop {
                let left = until.duration_since(std::time::SystemTime::now()).unwrap_or_default();
                if left.is_zero() {
                    break false;
                }
                tokio::select! {
                    _ = tokio::time::sleep(left.min(Duration::from_secs(3600))) => {}
                    _ = self.updates.wake.notified() => break true,
                }
            };
            if auto || woken {
                self.update_look(woken).await;
            }
            wait = EVERY + spread;
        }
    }

    /// One look: the list, the choice, and for a lone engine with "Update Lumen by itself" on, the download and the
    /// swap. `asked`: the person pressed Check now (or Install): a lone engine then downloads even with it off.
    pub async fn update_look(self: &Arc<Self>, asked: bool) {
        if !asked && self.fleet_pending("lumen") { return; }
        let Ok(_one) = self.updates.busy.try_lock() else { return };
        // A download waiting (Ready) or under way keeps its phase; only an idle or failed one shows Checking.
        let before = {
            let mut i = self.updates.lock();
            let before = i.phase;
            if matches!(before, UpdatePhase::Installing | UpdatePhase::Downloading) {
                return;
            }
            if before != UpdatePhase::Ready {
                i.phase = UpdatePhase::Checking;
            }
            before
        };
        self.update_emit();
        let r = self.update_list().await;
        let take = {
            let mut i = self.updates.lock();
            i.kept.last_check = Some(lumen_update::now_ms());
            i.staged_share = None;
            match r {
                Err(e) => {
                    // Nothing changes but the words: a release chosen before stays chosen.
                    i.error = Some(e);
                    if i.phase == UpdatePhase::Checking {
                        i.phase = UpdatePhase::Idle;
                    }
                    self.updates.save(&i);
                    None
                }
                Ok(m) => {
                    i.error = None;
                    let me = Me { build: BUILD, place: i.kept.place, first: i.kept.first };
                    let mut seen = i.kept.seen();
                    let pick = choose(&m, &me, &seen, lumen_update::now_ms());
                    let mut take = None;
                    match pick {
                        Pick::Stale => {
                            i.error = Some(
                                "The update server sent an older list than one already seen; nothing changed.".into(),
                            )
                        }
                        Pick::Take { release, staged } => {
                            seen.learn(&m);
                            if self.platform_has(release) {
                                // A different build than one already downloaded: start again.
                                if i.chosen.as_ref().is_some_and(|(c, _)| c.build != release.build)
                                    && before == UpdatePhase::Ready
                                {
                                    i.phase = UpdatePhase::Idle;
                                }
                                i.chosen = Some((release.clone(), staged));
                                take = Some(release.clone());
                            } else {
                                i.chosen = None;
                                i.error = Some(format!(
                                    "Build {} has no download for {}.",
                                    release.build,
                                    lumen_update::platform()
                                ));
                            }
                        }
                        Pick::NotYet { share, .. } => {
                            seen.learn(&m);
                            i.chosen = None;
                            i.phase = UpdatePhase::Checking;
                            i.staged_share = Some(share);
                        }
                        Pick::Nothing => {
                            seen.learn(&m);
                            i.chosen = None;
                            i.phase = UpdatePhase::Checking;
                        }
                    }
                    i.kept.learn(seen);
                    if i.phase == UpdatePhase::Checking {
                        i.phase = UpdatePhase::Idle;
                    }
                    self.updates.save(&i);
                    take
                }
            }
        };
        self.update_emit();
        let Some(release) = take else { return };
        let auto = self.updates.lock().kept.auto;
        if self.updates.setup.carrier == UpdateCarrier::Engine && (auto || asked) {
            self.update_engine(release).await;
        }
    }

    fn platform_has(&self, r: &Release) -> bool {
        let p = lumen_update::platform();
        match self.updates.setup.carrier {
            UpdateCarrier::App => r.app.keys().any(|k| k == &p || k.starts_with(&format!("{p}-"))),
            _ => r.engine.contains_key(&p),
        }
    }

    async fn update_list(&self) -> Result<Manifest, String> {
        let base = self.updates.setup.base.clone().ok_or(lumen_update::NOT_SET_UP)?;
        let words = |e: FetchError| format!("Could not look for updates: {e}.");
        let beta = self.updates.lock().kept.beta;
        read_channel(&base, &self.updates.setup.keys, beta).await.map_err(|e| match e {
            ListFail::Fetch(e) => words(e),
            ListFail::Refused(e) => {
                let s = e.to_string();
                let mut c = s.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or(s) + "."
            }
        })
    }

    /// A lone engine's download, checks and swap.
    async fn update_engine(self: &Arc<Self>, release: Release) {
        let fail = |this: &Arc<Self>, e: String| {
            {
                let mut i = this.updates.lock();
                i.phase = UpdatePhase::Failed;
                i.error = Some(e);
                this.updates.save(&i);
            }
            this.update_emit();
        };
        let Some(exe) = self.updates.setup.exe.clone() else {
            return fail(self, "This engine does not know where its own program is.".into());
        };
        let p = lumen_update::platform();
        let Some(art) = release.engine.get(&p).cloned() else { return };
        let Some(base) = self.updates.setup.base.clone() else { return };
        let Some(url) = release::resolve(&base, &art.url) else {
            return fail(self, "The release names a download in a place updates cannot come from.".into());
        };
        if self.updates.lock().phase != UpdatePhase::Ready || !swap::new_path(&exe).exists() {
            self.updates.lock().phase = UpdatePhase::Downloading;
            self.update_emit();
            let new = swap::new_path(&exe);
            let got = fetch::get_to_file(&url, &new, PROGRAM_MOST.min(art.size.max(1))).await;
            let checked = match got {
                Err(e) => Err(format!("The download of build {} failed: {e}.", release.build)),
                Ok((n, d)) if n != art.size || hexed(&d) != art.sha256 => Err(format!(
                    "The download of build {} was not the file the release names, so it was not used.",
                    release.build
                )),
                Ok((_, d)) => {
                    let pq = pq_sig_for(&url, &self.updates.setup.keys).await;
                    if art.signed(&self.updates.setup.keys, &d, &p, release.build, pq.as_deref()) {
                        Ok(())
                    } else {
                        Err(format!("Build {} is not signed by Lumen's key, so it was not used.", release.build))
                    }
                }
            };
            let checked = match checked {
                Ok(()) => match swap::make_runnable(&new) {
                    Err(e) => Err(format!("Build {} could not be made runnable: {e}.", release.build)),
                    Ok(()) => match swap::self_check(&new, SELF_CHECK_TIME).await {
                        Ok(b) if b == release.build => Ok(()),
                        Ok(b) => Err(format!(
                            "The download says it is build {b}, not build {}, so it was not used.",
                            release.build
                        )),
                        Err(e) => Err(format!(
                            "Build {} was tried before being put in place, and {e}; this build stays.",
                            release.build
                        )),
                    },
                },
                e => e,
            };
            if let Err(e) = checked {
                let _ = std::fs::remove_file(&new);
                return fail(self, e);
            }
            {
                let mut i = self.updates.lock();
                i.phase = UpdatePhase::Ready;
                self.updates.save(&i);
            }
            self.update_emit();
        }
        // Never under a working agent: wait for the last run to end.
        loop {
            let gone = self.runs_gone.notified();
            if self.working_count() == 0 {
                break;
            }
            gone.await;
        }
        self.update_put_in_place(&exe, &release);
    }

    fn update_put_in_place(&self, exe: &std::path::Path, release: &Release) {
        if let Err(e) = guard::begin(&self.home, BUILD, release.build) {
            let mut i = self.updates.lock();
            i.phase = UpdatePhase::Failed;
            i.error = Some(format!("The update could not be started: {e}."));
            drop(i);
            self.update_emit();
            return;
        }
        if let Err(e) = swap::swap_in(exe) {
            guard::cancel(&self.home);
            {
                let mut i = self.updates.lock();
                i.phase = UpdatePhase::Failed;
                i.error = Some(format!("Build {} could not be put in place: {e}.", release.build));
            }
            self.update_emit();
            return;
        }
        {
            let mut i = self.updates.lock();
            i.kept.changed = Some(Changed {
                from: BUILD,
                build: release.build,
                version: release.version.clone(),
                notes: release.notes.clone(),
            });
            i.kept.went_back = None;
            i.phase = UpdatePhase::Installing;
            i.error = if self.updates.setup.service {
                None
            } else {
                Some(format!("Build {} is in place: restart Lumen's engine to start it.", release.build))
            };
            self.updates.save(&i);
        }
        self.update_emit();
        eprintln!("lumen-engine: build {} is in place of build {BUILD}", release.build);
        if self.updates.setup.service {
            self.updates.restarting.store(true, std::sync::atomic::Ordering::SeqCst);
            self.updates.restart.notify_waiters();
        }
    }

    /// The `update.*` methods.
    pub(crate) async fn update_call(self: &Arc<Self>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        let ok = |s: UpdateState| Some(Ok(serde_json::to_value(s).expect("serializes")));
        match method {
            UpdateGet::NAME => ok(self.updates.state()),
            UpdateSet::NAME => {
                let p: UpdateSetParams = match serde_json::from_value(p) {
                    Ok(p) => p,
                    Err(e) => return Some(Err(ApiError::bad(e.to_string()))),
                };
                if p.restart == Some(true) && self.updates.setup.carrier != UpdateCarrier::App {
                    return Some(Err(ApiError::bad("a lone engine installs its update with update.apply")));
                }
                // Serialize a lane change with checks, queued server swaps and installs.
                let lane = if p.channel.is_some() {
                    let Ok(lock) = self.updates.busy.try_lock() else {
                        return Some(Err(ApiError::new(ErrorCode::Conflict, "Wait for the update to finish.")));
                    };
                    Some(lock)
                } else {
                    None
                };
                let wake = {
                    let mut i = self.updates.lock();
                    if p.restart == Some(true) && i.chosen.is_none() {
                        return Some(Err(ApiError::not_found("no update to install")));
                    }
                    if let Some(channel) = p.channel {
                        if p.restart.is_some() || matches!(i.phase, UpdatePhase::Installing | UpdatePhase::Downloading) {
                            return Some(Err(ApiError::new(ErrorCode::Conflict, "Wait for the update to finish.")));
                        }
                        let beta = channel == UpdateChannel::Beta;
                        if beta != i.kept.beta {
                            if let Err(error) = self.cancel_channel_job() {
                                return Some(Err(error));
                            }
                            let mut next = i.kept.clone();
                            next.beta = beta;
                            next.last_check = None;
                            next.last_error = None;
                            if next.save(&self.updates.home).is_err() {
                                return Some(Err(ApiError::new(ErrorCode::Unavailable, "Could not save the release channel.")));
                            }
                            i.kept = next;
                            i.chosen = None;
                            i.staged_share = None;
                            i.restart_asked = None;
                            i.progress = None;
                            i.phase = UpdatePhase::Idle;
                            i.error = None;
                        }
                    }
                    let was = i.kept.auto;
                    if let Some(a) = p.auto {
                        i.kept.auto = a;
                    }
                    let first_was = i.kept.first;
                    if let Some(f) = p.first {
                        i.kept.first = f;
                    }
                    // R22: the app on this computer hears it in its `update` event and restarts when its turns end.
                    if let Some(r) = p.restart {
                        i.restart_asked = r.then(crate::util::now_ms);
                        if r && i.phase == UpdatePhase::Failed {
                            i.phase = UpdatePhase::Idle;
                            i.error = None;
                        }
                    }
                    self.updates.save(&i);
                    (!was && i.kept.auto) || (!first_was && i.kept.first)
                };
                drop(lane);
                if wake {
                    self.updates.wake.notify_one();
                }
                self.update_emit();
                ok(self.updates.state())
            }
            UpdateCheck::NAME => {
                if !self.updates.setup.set_up() {
                    return Some(Err(ApiError::new(ErrorCode::Unavailable, lumen_update::NOT_SET_UP)));
                }
                let e = self.clone();
                tokio::spawn(async move { e.update_look(true).await });
                ok(self.updates.state())
            }
            UpdateApply::NAME => {
                if self.updates.setup.carrier == UpdateCarrier::App {
                    return Some(Err(ApiError::bad("the app installs its own updates")));
                }
                // Reserve the same lock as the automatic updater before acknowledging an install.
                let Ok(guard) = self.updates.busy.clone().try_lock_owned() else {
                    return Some(Err(ApiError::new(ErrorCode::Conflict, "An update is already in progress.")));
                };
                let release = {
                    let mut i = self.updates.lock();
                    let Some((release, _)) = i.chosen.clone() else {
                        return Some(Err(ApiError::not_found("no update to install")));
                    };
                    if i.phase == UpdatePhase::Installing {
                        return Some(Err(ApiError::new(
                            ErrorCode::Conflict,
                            "An update is already installed. Restart the server.",
                        )));
                    }
                    // A remote caller polls only after seeing an active phase in the reply.
                    if i.phase != UpdatePhase::Ready {
                        i.phase = UpdatePhase::Downloading;
                    }
                    i.error = None;
                    release
                };
                let e = self.clone();
                tokio::spawn(async move {
                    let _guard = guard;
                    e.update_engine(release).await;
                });
                ok(self.updates.state())
            }
            UpdateSeen::NAME => {
                {
                    let mut i = self.updates.lock();
                    i.kept.changed = None;
                    i.kept.went_back = None;
                    self.updates.save(&i);
                }
                self.update_emit();
                ok(self.updates.state())
            }
            UpdateReport::NAME => {
                let p: UpdateReportParams = match serde_json::from_value(p) {
                    Ok(p) => p,
                    Err(e) => return Some(Err(ApiError::bad(e.to_string()))),
                };
                {
                    let mut i = self.updates.lock();
                    let Some((r, _)) = i.chosen.clone().filter(|(r, _)| r.build == p.build) else {
                        return Some(Err(ApiError::not_found("not the update this engine chose")));
                    };
                    if i.phase == UpdatePhase::Installing && p.phase != UpdatePhase::Installing {
                        return Some(Err(ApiError::conflict("The update is already installing.")));
                    }
                    // Build 16: a report of bytes alone (the same phase, a little more come) is sent often; the
                    // state is told to every device at most every half second by the app's own throttle.
                    i.progress = if p.phase == UpdatePhase::Downloading { p.progress } else { None };
                    i.phase = p.phase;
                    i.error = p.error;
                    if p.phase == UpdatePhase::Failed {
                        i.restart_asked = None;
                    }
                    // The app is about to install it: the new build shows what changed once it runs.
                    if p.phase == UpdatePhase::Installing {
                        i.kept.changed = Some(Changed {
                            from: BUILD,
                            build: r.build,
                            version: r.version.clone(),
                            notes: r.notes.clone(),
                        });
                        i.kept.went_back = None;
                        self.updates.save(&i);
                    }
                }
                self.update_emit();
                ok(self.updates.state())
            }
            UpdateDownloadGet::NAME => {
                let p: UpdateDownloadParams = match serde_json::from_value(p) {
                    Ok(p) => p,
                    Err(e) => return Some(Err(ApiError::bad(e.to_string()))),
                };
                let chosen = self.updates.lock().chosen.clone();
                let Some((r, _)) = chosen else { return Some(Err(ApiError::not_found("no update chosen"))) };
                let Some(a) = app_artifact(&r, &p.format) else {
                    return Some(Err(ApiError::not_found(format!(
                        "no {} download for {}",
                        p.format,
                        lumen_update::platform()
                    ))));
                };
                let base = self.updates.setup.base.clone().unwrap_or_default();
                let Some(url) = release::resolve(&base, &a.url) else {
                    return Some(Err(ApiError::bad(
                        "the release names a download in a place updates cannot come from",
                    )));
                };
                Some(Ok(serde_json::to_value(UpdateDownload {
                    version: r.version.clone(),
                    build: r.build,
                    notes: r.notes.clone(),
                    url,
                    sha256: a.sha256.clone(),
                    size: a.size,
                    signature: a.signature.clone(),
                    format: a.format.clone(),
                })
                .expect("serializes")))
            }
            _ => None,
        }
    }

    pub fn updates(&self) -> &Updates {
        &self.updates
    }
}

/// The app's download for this platform in this format: `<platform>-<format>`, or `<platform>` in that format.
fn app_artifact<'a>(r: &'a Release, format: &str) -> Option<&'a lumen_update::release::AppArtifact> {
    let p = lumen_update::platform();
    r.app.get(&format!("{p}-{format}")).or_else(|| r.app.get(&p).filter(|a| a.format == format))
}

/// Why a release list was not read.
pub(crate) enum ListFail {
    Fetch(FetchError),
    Refused(release::Refused),
}

/// The release list at `base`, fetched with its signatures and checked (docs/CRYPTO.md, "Releases"):
/// `release.json.sig` always, and `release.json.pq.sig` when this build has post-quantum keys. A list with no
/// post-quantum signatures is then refused like a list with a bad one: a signature taken off is an attack.
pub(crate) async fn read_list(base: &str, keys: &Keys) -> Result<Manifest, ListFail> {
    read_channel(base, keys, false).await
}

async fn read_channel(base: &str, keys: &Keys, beta: bool) -> Result<Manifest, ListFail> {
    let list = fetch::get(&format!("{base}/release.json"), release::LIST_MOST).await.map_err(ListFail::Fetch)?;
    let sig = fetch::get(&format!("{base}/release.json.sig"), 1024).await.map_err(ListFail::Fetch)?;
    let pq = pq_sig_for(&format!("{base}/release.json"), keys).await;
    Manifest::open_for(&list, &String::from_utf8_lossy(&sig), pq.as_deref(), keys, beta).map_err(ListFail::Refused)
}

/// The post-quantum signatures beside `url` (`<url>.pq.sig`), when this build checks them. None when it does not,
/// or when they can't be fetched (the check that follows then refuses, in a build that needs them).
pub(crate) async fn pq_sig_for(url: &str, keys: &Keys) -> Option<String> {
    if !keys.hybrid() {
        return None;
    }
    let got = fetch::get(&lumen_update::pq_sig_url(url), lumen_update::PQ_SIG_MOST).await.ok()?;
    Some(String::from_utf8_lossy(&got).to_string())
}

fn hexed(d: &[u8; 32]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// `lumen-engine update`: one look now, the download and the swap, without a running engine's help; then a restart
/// through the service manager when one runs this program. Words for the person, and whether a new build went in.
pub async fn cli_update(home: PathBuf, exe: PathBuf) -> Result<String, String> {
    let setup = Setup { exe: Some(exe.clone()), ..Setup::from_build(UpdateCarrier::Engine) };
    if !setup.set_up() {
        return Err(lumen_update::NOT_SET_UP.into());
    }
    // A whole engine is not opened (one may be running on this folder): only what an update needs.
    let ups = Updates::new(home.clone(), setup.clone());
    let base = setup.base.clone().unwrap_or_default();
    let beta = ups.lock().kept.beta;
    let m = read_channel(&base, &setup.keys, beta).await.map_err(|e| match e {
        ListFail::Fetch(e) => format!("Could not look for updates: {e}."),
        ListFail::Refused(e) => e.to_string(),
    })?;
    let pick = {
        let i = ups.lock();
        choose(
            &m,
            &Me { build: BUILD, place: i.kept.place, first: i.kept.first },
            &i.kept.seen(),
            lumen_update::now_ms(),
        )
    };
    let release = match pick {
        Pick::Take { release, .. } => release.clone(),
        Pick::NotYet { build, share } => {
            return Ok(format!(
                "Build {build} is out to {share}% of computers, and this one is not among them yet. This is build {BUILD}."
            ));
        }
        Pick::Nothing => return Ok(format!("Lumen's engine is up to date (build {BUILD}).")),
        Pick::Stale => {
            return Err("The update server sent an older list than one already seen; nothing changed.".into());
        }
    };
    {
        let mut i = ups.lock();
        let mut seen = i.kept.seen();
        seen.learn(&m);
        i.kept.learn(seen);
        ups.save(&i);
    }
    let p = lumen_update::platform();
    let art = release.engine.get(&p).ok_or_else(|| format!("Build {} has no download for {p}.", release.build))?;
    let url =
        release::resolve(&base, &art.url).ok_or("The release names a download in a place updates cannot come from.")?;
    let new = swap::new_path(&exe);
    let (n, d) = fetch::get_to_file(&url, &new, PROGRAM_MOST.min(art.size.max(1)))
        .await
        .map_err(|e| format!("The download of build {} failed: {e}.", release.build))?;
    let refuse = |w: String| {
        let _ = std::fs::remove_file(&new);
        Err(w)
    };
    if n != art.size || hexed(&d) != art.sha256 {
        return refuse(format!(
            "The download of build {} was not the file the release names, so it was not used.",
            release.build
        ));
    }
    let pq = pq_sig_for(&url, &setup.keys).await;
    if !art.signed(&setup.keys, &d, &p, release.build, pq.as_deref()) {
        return refuse(format!("Build {} is not signed by Lumen's key, so it was not used.", release.build));
    }
    swap::make_runnable(&new).map_err(|e| e.to_string())?;
    match swap::self_check(&new, SELF_CHECK_TIME).await {
        Ok(b) if b == release.build => {}
        Ok(b) => {
            return refuse(format!(
                "The download says it is build {b}, not build {}, so it was not used.",
                release.build
            ));
        }
        Err(e) => {
            return refuse(format!(
                "Build {} was tried before being put in place, and {e}; this build stays.",
                release.build
            ));
        }
    }
    guard::begin(&home, BUILD, release.build).map_err(|e| e.to_string())?;
    if let Err(e) = swap::swap_in(&exe) {
        guard::cancel(&home);
        return Err(format!("Build {} could not be put in place: {e}.", release.build));
    }
    {
        let mut i = ups.lock();
        i.kept.changed = Some(Changed {
            from: BUILD,
            build: release.build,
            version: release.version.clone(),
            notes: release.notes.clone(),
        });
        ups.save(&i);
    }
    // PROTOCOL-2.md, "Agents that outlive a restart": the engine that stops for this keeps its agents.
    crate::keep::mark_restart(&home);
    let restarted = crate::service::restart(&exe);
    Ok(match restarted {
        Ok(how) => format!("Build {} is in place of build {BUILD}; {how}.", release.build),
        Err(_) => format!("Build {} is in place of build {BUILD}. Restart Lumen's engine to start it.", release.build),
    })
}
