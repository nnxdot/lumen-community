//! The app's own updates on a computer (docs/UPDATES.md, "The app"). The app carries the engine, so one update
//! covers both.
//!
//! - **Who chooses.** The engine: it reads the signed release list on its schedule and says what it chose in its
//!   `update` event, so every device sees the same. The shell downloads what the engine chose (`update.download`),
//!   through Tauri's updater plugin, which checks the download's minisign signature against the same key built
//!   into this build; the shell checks its size and SHA-256 against the signed list too, and keeps it in
//!   `<data folder>/app-update/` until the person restarts.
//! - **When it restarts.** Only when the person presses Restart to update. With an agent working it never restarts
//!   without asking: the engine this app started stops with it, and a working turn stops there (its thread stays,
//!   and can be continued after). The person can restart now or when every turn has ended.
//! - **The guard.** Before the new build is installed, the running one is copied aside (an AppImage, a Mac's .app,
//!   Windows' program folder; for a .deb, the package it was last updated with). The new build counts its starts at
//!   the very start of its program, and settles once its engine has answered and it has stayed up two minutes. A
//!   start whose engine does not answer within 90 seconds is ended and counted. After two starts that never settled,
//!   the third puts the copy back, starts it, and the old build says so.
//!
//! A copy that was not installed from one of those (a build run from its folder, a Mac app on a read-only disk image)
//! does not update itself, and says so.

use std::{
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::Duration,
};

use lumen_update::{BUILD, guard, state::Kept};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::{bridge::Bridge, log::log};

/// How long a new build's engine has to answer before the start counts as a failed one.
const ANSWER_WITHIN: Duration = Duration::from_secs(90);

static APP: OnceLock<AppHandle> = OnceLock::new();
static ST: Mutex<St> = Mutex::new(St { downloading: None, remote: None, waiting: false, trying: false, answered: false });

struct St {
    /// The build being downloaded.
    downloading: Option<u64>,
    /// The remote request already handed to the installer (request time, offered build).
    remote: Option<(i64, u64)>,
    /// Restart once no agent is working.
    waiting: bool,
    /// This start of a new build is being tried by the guard.
    trying: bool,
    answered: bool,
}

fn st() -> std::sync::MutexGuard<'static, St> {
    ST.lock().unwrap_or_else(|e| e.into_inner())
}

/// The shell's own folder for updates.
fn dir() -> Option<PathBuf> {
    lumen_proto::data_dir().map(|d| d.join("app-update"))
}

/// The engine's folder, where `updates.json` is.
fn home() -> Option<PathBuf> {
    lumen_proto::data_dir()
}

/// How this copy was installed, as a release names its downloads: `appimage`, `deb`, `app.tar.gz` or `nsis`.
/// `None`: it cannot update itself.
pub fn kind() -> Option<&'static str> {
    use tauri::utils::config::BundleType;
    match tauri::utils::platform::bundle_type()? {
        BundleType::AppImage if std::env::var_os("APPIMAGE").is_some() => Some("appimage"),
        BundleType::Deb => Some("deb"),
        BundleType::App | BundleType::Dmg if bundle().is_some_and(|b| mac_place_ok(&b)) => Some("app.tar.gz"),
        BundleType::Nsis => Some("nsis"),
        _ => None,
    }
}

/// Updates are on in this build and this copy can take them.
fn on() -> bool {
    lumen_update::set_up().is_ok() && kind().is_some()
}

/// A Mac's .app around the running program.
fn bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf)
}

/// Round 27 (Sam's 67: "updating at all from the mac's app itself is broken"). Whether a Mac's .app can be replaced
/// where it is, asked once. Until build 17 any app under `/Volumes/` was refused, to leave out one opened from its disk
/// image; but an app kept on another disk (an external drive, as on a Mac whose own disk is full) is there too, and
/// that copy then said it could not update itself, from Settings and from the update key alike. Now
/// only what really can't be replaced is refused: an app macOS opened from a temporary place (App Translocation, a
/// read-only copy of an app opened straight from Downloads), and one on a disk that can't be written (a disk image).
/// A folder that needs an administrator is fine: Tauri's updater asks for one.
fn mac_place_ok(b: &Path) -> bool {
    static OK: OnceLock<bool> = OnceLock::new();
    *OK.get_or_init(|| match mac_place(b, read_only) {
        Ok(()) => true,
        Err(why) => {
            log(&format!("this copy at {} cannot update itself: {why}", b.display()));
            false
        }
    })
}

/// The rule, apart from the disk: `read_only` says whether a folder's disk can't be written.
fn mac_place(b: &Path, read_only: impl Fn(&Path) -> bool) -> Result<(), &'static str> {
    if b.components().any(|c| c.as_os_str() == "AppTranslocation") {
        return Err("macOS opened it from a temporary place; move Lumen to Applications and open it from there");
    }
    let Some(folder) = b.parent() else { return Err("it has no folder") };
    // Only a disk mounted under /Volumes can be a disk image; the start-up disk is never read-only to its apps.
    if b.starts_with("/Volumes/") && read_only(folder) {
        return Err("its disk can't be written, as a disk image's can't");
    }
    Ok(())
}

/// Whether the disk holding `folder` refuses writes: a file made and taken away at once tells (no new dependency for
/// statfs). Refused for want of rights is not read-only: an administrator can still replace the app.
fn read_only(folder: &Path) -> bool {
    let probe = folder.join(format!(".lumen-update-probe-{}", std::process::id()));
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            false
        }
        Err(e) => e.kind() == std::io::ErrorKind::ReadOnlyFilesystem,
    }
}

/// Tauri's updater, registered only when this build can update. Its block in tauri.conf.json (`plugins.updater`)
/// must be there for the plugin to start at all; its `pubkey` there is empty, and the key built in is given here.
pub fn register(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    if !on() {
        log(&match lumen_update::set_up() {
            Err(w) => w.to_string(),
            Ok(_) => "this copy of Lumen Next was not installed from a package it can update itself from".into(),
        });
        return builder;
    }
    let keys = lumen_update::built_in_keys();
    builder.plugin(tauri_plugin_updater::Builder::new().pubkey(keys.ed[0].minisign()).build())
}

/// At the very start, before Tauri: the guard's count, or the build before put back. True: this process ends now
/// (the build before was started).
pub fn early() -> bool {
    let Some(d) = dir() else { return false };
    match guard::at_start(&d, BUILD) {
        guard::AtStart::Nothing => false,
        guard::AtStart::Trying { starts } => {
            log(&format!("build {BUILD} is new: start {starts} of it is being tried"));
            st().trying = true;
            std::thread::spawn(|| {
                std::thread::sleep(ANSWER_WITHIN);
                if !st().answered
                    && let Some(app) = APP.get()
                {
                    log(&format!(
                        "build {BUILD}'s engine did not answer within {} s; starting again",
                        ANSWER_WITHIN.as_secs()
                    ));
                    app.restart();
                }
            });
            false
        }
        guard::AtStart::GoBack { bad, good } => {
            log(&format!("build {bad} stopped twice in its first minutes: putting build {good} back"));
            match go_back(&d) {
                Ok(start) => {
                    if let Some(h) = home() {
                        let mut k = Kept::load(&h);
                        k.refused.insert(bad);
                        k.went_back =
                            Some(lumen_update::state::WentBack { from: bad, to: good, at: lumen_update::now_ms() });
                        k.changed = None;
                        let _ = k.save(&h);
                    }
                    match std::process::Command::new(&start).args(std::env::args_os().skip(1)).spawn() {
                        Ok(_) => {
                            log(&format!("started build {good} again ({})", start.display()));
                            true
                        }
                        Err(e) => {
                            log(&format!("build {good} is back but could not be started: {e}"));
                            true
                        }
                    }
                }
                Err(e) => {
                    log(&format!("build {good} could not be put back: {e}"));
                    false
                }
            }
        }
    }
}

pub fn init(app: &AppHandle) {
    let _ = APP.set(app.clone());
    // The plugin's HTTP client is built with rustls and no crypto provider of its own: without one installed, its
    // first download panics (seen on Linux, 2026-11-24). Ring, the provider the rest of Lumen Next uses.
    lumen_tls::install_default();
}

/// The engine answered (the bridge is connected): a start being tried settles after the guard's time; and what the
/// engine chose is looked at.
pub fn on_connected() {
    let trying = {
        let mut s = st();
        s.answered = true;
        s.trying
    };
    if trying && let Some(d) = dir() {
        std::thread::spawn(move || {
            std::thread::sleep(guard::settle());
            if guard::settled(&d, BUILD) {
                log(&format!("build {BUILD} has stayed up with its engine answering; it is trusted"));
                st().trying = false;
            }
        });
    }
    if on() {
        tauri::async_runtime::spawn(async {
            if let Ok(v) = call("update.get", json!({})).await
                && let Ok(s) = serde_json::from_value::<lumen_proto::UpdateState>(v)
            {
                consider(&s);
            }
        });
    }
}

/// Every engine event comes past here.
pub fn on_event(ev: &lumen_proto::Event) {
    if let lumen_proto::Event::Update(u) = ev {
        consider(&u.update);
    }
    if st().waiting && crate::notices::summary().working == 0 {
        log("every turn has ended: restarting to update");
        let request = {
            let mut state = st();
            state.waiting = false;
            state.remote
        };
        tauri::async_runtime::spawn(async move {
            if let Err(e) = restart_now(request).await {
                log(&format!("deferred restart failed: {e}"));
                if let Some((_, build)) = request {
                    report(build, "failed", Some(e));
                }
            }
        });
    }
}

/// The person quit before this start settled: it does not count against the build.
pub fn ended_by_choice() {
    // Only the person's Quit; a restart the guard asked for (its engine never answered) still counts.
    if st().trying
        && crate::window::quitting()
        && let Some(d) = dir()
    {
        guard::ended_by_choice(&d, BUILD);
    }
}

/// A download starts by itself when "Update Lumen by itself" is on.
fn consider(s: &lumen_proto::UpdateState) {
    use lumen_proto::{UpdateCarrier, UpdatePhase};
    if s.carrier != UpdateCarrier::App {
        return;
    }
    let request = s.restart_asked.zip(s.offer.as_ref().map(|o| o.build));
    {
        let mut state = st();
        if s.offer.is_none() || (state.remote.is_some() && state.remote != request) {
            state.waiting = false;
            state.remote = None;
        }
    }
    let Some(offer) = &s.offer else { return };
    let build = offer.build;
    if !on() {
        if request.is_some() && s.phase != UpdatePhase::Failed {
            report(build, "failed", Some("This copy cannot install updates. Install the desktop app in its standard location.".into()));
        }
        return;
    }
    // The desktop shell owns remote requests even with the window hidden. An acknowledgement
    // only schedules the download. Do not start the installer until the verified file is ready.
    if matches!(s.phase, UpdatePhase::Idle | UpdatePhase::Ready) {
        if !ready(build) {
            if s.auto || request.is_some() {
                start_download(build);
            }
        } else if s.phase != UpdatePhase::Ready {
            report(build, "ready", None);
        } else if let Some(req) = request {
            let mut state = st();
            if state.remote == Some(req) {
                return;
            }
            state.remote = Some(req);
            drop(state);
            tauri::async_runtime::spawn(async move {
                if let Err(e) = restart_for(false, Some(req)).await {
                    report(build, "failed", Some(e));
                }
            });
        }
    }
}

fn file_for(build: u64) -> Option<PathBuf> {
    dir().map(|d| d.join(format!("build-{build}.download")))
}

fn ready(build: u64) -> bool {
    file_for(build).is_some_and(|f| f.exists()) && file_for(build).is_some_and(|f| f.with_extension("json").exists())
}

fn report(build: u64, phase: &'static str, error: Option<String>) {
    tauri::async_runtime::spawn(async move {
        let mut p = json!({ "build": build, "phase": phase });
        if let Some(e) = error {
            p["error"] = Value::String(e);
        }
        if let Err(e) = call("update.report", p).await {
            log(&format!("the engine was not told the update's state ({phase}): {e}"));
        }
    });
}

/// Build 16: how much of the download has come (`update.report` with `progress`); a lost one is no matter, the next
/// half second says it again.
fn report_progress(build: u64, done: u64, total: Option<u64>) {
    tauri::async_runtime::spawn(async move {
        let mut progress = json!({ "done": done });
        if let Some(t) = total {
            progress["total"] = json!(t);
        }
        let _ = call("update.report", json!({ "build": build, "phase": "downloading", "progress": progress })).await;
    });
}

async fn call(method: &str, params: Value) -> Result<Value, String> {
    let client = APP.get().and_then(|a| a.state::<Bridge>().client()).ok_or("not connected")?;
    client.call_value(method, params).await.map_err(|e| e.to_string())
}

/// The release Tauri's updater takes, from what the engine chose: Tauri's own form of a release.
fn tauri_release(d: &lumen_proto::UpdateDownload) -> Value {
    json!({
        "version": format!("{}+{}", d.version, d.build),
        "notes": d.notes,
        "platforms": { lumen_update::platform(): { "url": d.url, "signature": d.signature } }
    })
}

fn tauri_update(app: &AppHandle, d: &lumen_proto::UpdateDownload) -> Result<tauri_plugin_updater::Update, String> {
    use tauri_plugin_updater::UpdaterExt;
    let never = tauri::Url::parse("https://lumen.invalid/never-fetched").expect("an address");
    let u = app
        .updater_builder()
        // The engine decided; the plugin only downloads, checks the signature and installs.
        .version_comparator(|_, _| true)
        .endpoints(vec![never])
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?;
    u.restore_update(tauri_release(d))
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "the updater did not take the release".into())
}

/// Downloads what the engine chose, once at a time.
pub fn start_download(build: u64) {
    {
        let mut s = st();
        if s.downloading.is_some() {
            return;
        }
        s.downloading = Some(build);
    }
    tauri::async_runtime::spawn(async move {
        // In a task of its own, so that one that dies still lets a later try start.
        let r = match tauri::async_runtime::spawn(download(build)).await {
            Ok(r) => r,
            Err(e) => Err(format!("the download stopped ({e})")),
        };
        st().downloading = None;
        match r {
            Ok(()) => {
                log(&format!("build {build} is downloaded and checked; it goes in at the next restart"));
                report(build, "ready", None);
            }
            Err(e) => {
                log(&format!("the update to build {build} failed: {e}"));
                report(build, "failed", Some(e));
            }
        }
    });
}

async fn download(build: u64) -> Result<(), String> {
    let app = APP.get().ok_or("the app is not ready")?.clone();
    let kind = kind().ok_or("this copy cannot update itself")?;
    let d: lumen_proto::UpdateDownload =
        serde_json::from_value(call("update.download", json!({ "format": kind })).await?).map_err(|e| e.to_string())?;
    if d.build != build {
        return Err("the engine chose another build meanwhile".into());
    }
    report(build, "downloading", None);
    let update = tauri_update(&app, &d)?;
    // Build 16 (Sam: "theres no progress bar"): the bytes as they come, told to the engine at most twice a second (and
    // so to every device); the release's own size where the server gives none.
    let mut done: u64 = 0;
    let mut told = std::time::Instant::now() - std::time::Duration::from_secs(1);
    let size = d.size;
    let bytes = update
        .download(
            move |chunk, total| {
                done += chunk as u64;
                if told.elapsed() >= std::time::Duration::from_millis(500) {
                    told = std::time::Instant::now();
                    report_progress(build, done, total.or((size > 0).then_some(size)));
                }
            },
            || {},
        )
        .await
        .map_err(|e| format!("the download failed or its signature is wrong ({e})"))?;
    // Minisign (above, in the plugin) is Ed25519 only; the size and SHA-256 tie the file to the list, which the
    // engine checked with every key this build has (docs/CRYPTO.md, "Releases").
    if !lumen_update::release::download_matches(&bytes, d.size, &d.sha256) {
        return Err("the download is not the file the release names".into());
    }
    let f = file_for(build).ok_or("no data folder")?;
    let dl = dir().ok_or("no data folder")?;
    std::fs::create_dir_all(&dl).map_err(|e| e.to_string())?;
    // Older downloads go.
    if let Ok(rd) = std::fs::read_dir(&dl) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with("build-") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    lumen_update::state::write_whole(&f, &bytes).map_err(|e| e.to_string())?;
    lumen_update::state::write_whole(&f.with_extension("json"), &serde_json::to_vec(&d).expect("serializes"))
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Restart to update: `now` restarts at once (the UI asked the person first when an agent is working); otherwise
/// it waits for every turn to end. Answers what it did: `restarting`, `waiting`, or an error in words.
pub async fn restart(now: bool) -> Result<&'static str, String> {
    restart_for(now, None).await
}

async fn restart_for(now: bool, request: Option<(i64, u64)>) -> Result<&'static str, String> {
    if !on() {
        return Err(lumen_update::NOT_SET_UP.into());
    }
    if !now && crate::notices::summary().working > 0 {
        st().waiting = true;
        log("Restart to update: waiting for every turn to end");
        return Ok("waiting");
    }
    restart_now(request).await?;
    Ok("restarting")
}

pub fn cancel_wait() {
    st().waiting = false;
}

/// The newest download kept in `d`: its file and what the engine said of it.
fn newest_download(d: &Path) -> Option<(PathBuf, lumen_proto::UpdateDownload)> {
    std::fs::read_dir(d)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            (p.extension().is_some_and(|x| x == "json")
                && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("build-")))
            .then(|| {
                let file = p.with_extension("download");
                if !file.exists() {
                    return None;
                }
                Some((file, serde_json::from_slice::<lumen_proto::UpdateDownload>(&std::fs::read(&p).ok()?).ok()?))
            })
            .flatten()
        })
        .max_by_key(|(_, d)| d.build)
}

/// Round 27 (Sam's 67: "updating a mac from the updater doesnt work"). The update key's Restart, and Update all asked
/// from another computer, start the download and ask for the restart at once (`agents-there/store.svelte.ts`,
/// `state/updates.svelte.ts`). The restart used to find nothing downloaded yet and fail with "no update is
/// downloaded", or, waiting for the turns to end, fail then. It now waits for the download under way, or makes it,
/// and restarts once the build is here and checked.
async fn ensure_downloaded(d: &Path) -> Result<(), String> {
    let chosen = serde_json::from_value::<lumen_proto::UpdateState>(call("update.get", json!({})).await?)
        .map_err(|e| e.to_string())?
        .offer
        .map(|o| o.build);
    if newest_download(d).is_some_and(|(_, dl)| chosen == Some(dl.build)) {
        return Ok(());
    }
    let build = chosen.ok_or("no update is downloaded")?;
    // One under way: wait for it (it reports its own progress and end).
    loop {
        let under_way = st().downloading;
        match under_way {
            Some(_) => tokio::time::sleep(Duration::from_millis(500)).await,
            None => break,
        }
    }
    if newest_download(d).is_some_and(|(_, dl)| dl.build == build) {
        return Ok(());
    }
    {
        let mut s = st();
        if s.downloading.is_some() {
            return Err("another download started meanwhile; try again when it is done".into());
        }
        s.downloading = Some(build);
    }
    let r = download(build).await;
    st().downloading = None;
    match r {
        Ok(()) => {
            report(build, "ready", None);
            Ok(())
        }
        Err(e) => {
            report(build, "failed", Some(e.clone()));
            Err(e)
        }
    }
}

async fn restart_now(request: Option<(i64, u64)>) -> Result<(), String> {
    let app = APP.get().ok_or("the app is not ready")?.clone();
    let d = dir().ok_or("no data folder")?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let (file, dl) = if let Some((_, build)) = request {
        let file = file_for(build).ok_or("no data folder")?;
        let dl: lumen_proto::UpdateDownload = serde_json::from_slice(&std::fs::read(file.with_extension("json")).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        if dl.build != build || build <= BUILD {
            return Err("the downloaded build does not match the request".into());
        }
        (file, dl)
    } else {
        ensure_downloaded(&d).await?;
        newest_download(&d).ok_or("no update is downloaded")?
    };
    // A ready Beta download can outlive enrollment. Require the exact offer
    // again, even for a local restart, before trusting anything on disk.
    let current: lumen_proto::UpdateDownload = serde_json::from_value(
        call("update.download", json!({ "format": kind() })).await?
    ).map_err(|e| e.to_string())?;
    if current != dl || dl.build <= BUILD {
        return Err("The update offer changed. Check again.".into());
    }
    let bytes = std::fs::read(&file).map_err(|e| e.to_string())?;
    if !lumen_update::release::download_matches(&bytes, dl.size, &dl.sha256) {
        let _ = std::fs::remove_file(&file);
        return Err("the downloaded update changed on disk; it was thrown away".into());
    }
    let update = tauri_update(&app, &dl)?;
    keep_current(&d, &bytes)
        .map_err(|e| format!("the running build could not be kept aside, so nothing was installed: {e}"))?;
    if let Some(req) = request {
        // Consent or workload can change while reading/verifying the download.
        let current: lumen_proto::UpdateState = serde_json::from_value(call("update.get", json!({})).await?).map_err(|e| e.to_string())?;
        if current.restart_asked.zip(current.offer.map(|o| o.build)) != Some(req) || st().remote != Some(req) {
            return Ok(());
        }
        if crate::notices::summary().working > 0 {
            st().waiting = true;
            return Ok(());
        }
    }
    guard::begin(&d, BUILD, dl.build).map_err(|e| e.to_string())?;
    // The engine writes what changed for the new build to show.
    if let Err(error) = call("update.report", json!({ "build": dl.build, "phase": "installing" })).await {
        guard::cancel(&d);
        return Err(error);
    }
    log(&format!("installing build {} in place of build {BUILD}, then restarting", dl.build));
    crate::window::quit_for_update();
    // The engine this app started stops first, cleanly, so the new build starts its own; its kept agents go on.
    crate::bridge::RESTARTING.store(true, std::sync::atomic::Ordering::SeqCst);
    let a2 = app.clone();
    let _ = tokio::task::spawn_blocking(move || a2.state::<Bridge>().stop()).await;
    if let Err(e) = update.install(&bytes) {
        log(&format!("build {} could not be installed: {e}; restarting the build there was", dl.build));
        guard::cancel(&d);
    } else {
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_file(file.with_extension("json"));
        if kind() == Some("deb") {
            let _ = std::fs::write(d.join("installed.deb"), &bytes);
        }
    }
    app.restart();
}

// ---- The copy of the running build, and putting it back.

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    let meta = std::fs::symlink_metadata(from)?;
    if meta.file_type().is_symlink() {
        #[cfg(unix)]
        {
            let target = std::fs::read_link(from)?;
            let _ = std::fs::remove_file(to);
            return std::os::unix::fs::symlink(target, to);
        }
    }
    if meta.is_dir() {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

/// Copies the running build aside, in `<dir>/previous/`, before the new one is installed.
fn keep_current(d: &Path, _new: &[u8]) -> std::io::Result<()> {
    let prev = d.join("previous");
    let _ = std::fs::remove_dir_all(&prev);
    std::fs::create_dir_all(&prev)?;
    let what = match kind() {
        Some("appimage") => {
            let src = PathBuf::from(std::env::var_os("APPIMAGE").ok_or_else(|| std::io::Error::other("no APPIMAGE"))?);
            copy_tree(&src, &prev.join("app.AppImage"))?;
            src
        }
        Some("deb") => {
            let had = d.join("installed.deb");
            if !had.exists() {
                // Installed by hand: the package it came from is not here, so there is nothing to go back to.
                log("this copy was installed from a .deb by hand, so the build there is now cannot be kept aside");
                return Ok(());
            }
            std::fs::rename(&had, prev.join("previous.deb"))?;
            had
        }
        Some("app.tar.gz") => {
            let b = bundle().ok_or_else(|| std::io::Error::other("no .app"))?;
            copy_tree(&b, &prev.join("app"))?;
            b
        }
        Some("nsis") => {
            let exe = std::env::current_exe()?;
            let folder = exe.parent().ok_or_else(|| std::io::Error::other("no folder"))?.to_path_buf();
            copy_tree(&folder, &prev.join("program"))?;
            folder
        }
        _ => return Err(std::io::Error::other("this copy cannot update itself")),
    };
    std::fs::write(prev.join("from.txt"), format!("{}\n{BUILD}\n", what.display()))?;
    log(&format!("build {BUILD} is kept aside from {}", what.display()));
    Ok(())
}

/// Puts the kept build back; the program to start.
fn go_back(d: &Path) -> std::io::Result<PathBuf> {
    let prev = d.join("previous");
    let from = std::fs::read_to_string(prev.join("from.txt"))?;
    let place = PathBuf::from(from.lines().next().unwrap_or_default());
    let exe = std::env::current_exe()?;
    if prev.join("app.AppImage").exists() {
        let tmp = place.with_extension("AppImage.going-back");
        std::fs::copy(prev.join("app.AppImage"), &tmp)?;
        std::fs::rename(&tmp, &place)?;
        return Ok(place);
    }
    if prev.join("previous.deb").exists() {
        let deb = prev.join("previous.deb");
        let ok = |c: &mut std::process::Command| c.status().is_ok_and(|s| s.success());
        if !(ok(std::process::Command::new("pkexec").arg("dpkg").arg("-i").arg(&deb))
            || ok(std::process::Command::new("sudo").arg("-n").arg("dpkg").arg("-i").arg(&deb)))
        {
            return Err(std::io::Error::other("the package before could not be installed (it needs an administrator)"));
        }
        let _ = std::fs::rename(&deb, d.join("installed.deb"));
        return Ok(exe);
    }
    if prev.join("app").exists() {
        let failed = d.join("failed.app");
        let _ = std::fs::remove_dir_all(&failed);
        if std::fs::rename(&place, &failed).is_err() {
            std::fs::remove_dir_all(&place)?;
        }
        copy_tree(&prev.join("app"), &place)?;
        let name = exe.file_name().map(PathBuf::from).unwrap_or_default();
        return Ok(place.join("Contents/MacOS").join(name));
    }
    if prev.join("program").exists() {
        // A running program can be renamed on Windows, not overwritten: every file is moved aside first.
        for e in std::fs::read_dir(prev.join("program"))?.flatten() {
            let target = place.join(e.file_name());
            if target.exists() {
                let aside = target.with_extension("failed");
                let _ = std::fs::remove_file(&aside);
                let _ = std::fs::rename(&target, &aside);
            }
            copy_tree(&e.path(), &target)?;
        }
        return Ok(place.join(exe.file_name().unwrap_or_default()));
    }
    Err(std::io::Error::other("no build is kept aside"))
}

/// What the UI shows about this copy: whether it can update itself, and how it was installed.
pub fn info() -> Value {
    let state = st();
    json!({
        "canUpdate": on(),
        "kind": kind(),
        "setUp": lumen_update::set_up().is_ok(),
        "downloading": state.downloading,
        "waiting": state.waiting,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tauri_takes_the_release_in_its_own_form() {
        let d = lumen_proto::UpdateDownload {
            version: "0.1.0".into(),
            build: 8,
            notes: "n".into(),
            url: "https://x/app.AppImage".into(),
            sha256: String::new(),
            size: 1,
            signature: "c2ln".into(),
            format: "appimage".into(),
        };
        let r = tauri_release(&d);
        assert_eq!(r["version"], "0.1.0+8");
        assert_eq!(r["platforms"][lumen_update::platform()]["url"], "https://x/app.AppImage");
        let parsed: tauri_plugin_updater::RemoteRelease = serde_json::from_value(r).unwrap();
        assert_eq!(parsed.version.build.as_str(), "8");
    }

    /// Without `plugins.updater` in tauri.conf.json the plugin refuses to start, and the app with it (seen on Linux,
    /// 2026-11-24): its block must be there, with no key in it.
    #[test]
    fn the_plugin_s_block_is_in_the_config_without_a_key() {
        let conf: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(conf["plugins"]["updater"]["pubkey"], "", "the key is given at run time, never in the file");
    }

    /// Round 27 (Sam's 67): a Mac app kept on another disk updates itself; one macOS opened from a temporary place,
    /// or one on a disk image, does not.
    #[test]
    fn a_mac_app_on_another_disk_can_update_itself() {
        let never = |_: &Path| false;
        let always = |_: &Path| true;
        assert!(mac_place(Path::new("/Applications/Lumen.app"), always).is_ok(), "the start-up disk is never asked");
        assert!(mac_place(Path::new("/Volumes/Data/Apps/Lumen.app"), never).is_ok(), "an external drive");
        assert!(mac_place(Path::new("/Volumes/Lumen/Lumen.app"), always).is_err(), "its disk image");
        assert!(
            mac_place(Path::new("/private/var/folders/x/T/AppTranslocation/ABC/d/Lumen.app"), never).is_err(),
            "opened straight from Downloads"
        );
        // The probe: a folder that can be written is not read-only, and leaves nothing behind.
        let t = std::env::temp_dir().join(format!("lumen-updater-probe-{}", std::process::id()));
        std::fs::create_dir_all(&t).unwrap();
        assert!(!read_only(&t));
        assert_eq!(std::fs::read_dir(&t).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&t);
    }

    /// The newest complete download is the one installed; a build whose file never finished is not.
    #[test]
    fn the_newest_complete_download_is_found() {
        let t = std::env::temp_dir().join(format!("lumen-updater-newest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).unwrap();
        assert!(newest_download(&t).is_none());
        let dl = |b: u64| lumen_proto::UpdateDownload {
            version: "0.1.0".into(),
            build: b,
            notes: String::new(),
            url: format!("https://x/{b}.app.tar.gz"),
            sha256: String::new(),
            size: 1,
            signature: "c2ln".into(),
            format: "app.tar.gz".into(),
        };
        for b in [16u64, 17] {
            std::fs::write(t.join(format!("build-{b}.json")), serde_json::to_vec(&dl(b)).unwrap()).unwrap();
            std::fs::write(t.join(format!("build-{b}.download")), b"x").unwrap();
        }
        std::fs::write(t.join("build-18.json"), serde_json::to_vec(&dl(18)).unwrap()).unwrap();
        assert_eq!(newest_download(&t).map(|(_, d)| d.build), Some(17));
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn a_tree_is_copied_with_its_links() {
        let t = std::env::temp_dir().join(format!("lumen-updater-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(t.join("a/Contents/MacOS")).unwrap();
        std::fs::write(t.join("a/Contents/MacOS/x"), b"x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("MacOS/x", t.join("a/Contents/link")).unwrap();
        copy_tree(&t.join("a"), &t.join("b")).unwrap();
        assert_eq!(std::fs::read(t.join("b/Contents/MacOS/x")).unwrap(), b"x");
        #[cfg(unix)]
        assert_eq!(std::fs::read_link(t.join("b/Contents/link")).unwrap(), PathBuf::from("MacOS/x"));
        let _ = std::fs::remove_dir_all(&t);
    }
}
