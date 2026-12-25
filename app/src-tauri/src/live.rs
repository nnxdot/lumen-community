//! Local device only. No pairing, account sync, or remote engine RPC for patches.
use lumen_update::{BUILD, Keys, live::{self, Cache, Target}, state::Kept};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{path::PathBuf, time::Duration};
use tauri::Manager;

static DISK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
const STORAGE: &str = "Could not read this device's update settings.";

fn device(app: &tauri::AppHandle, channel: Option<&str>) -> Result<(PathBuf, Target, bool), String> {
    let dir = app.path().app_data_dir().map_err(|_| STORAGE)?.join("local-updates");
    let mut local = Kept::load(&dir);
    if channel.is_some() && !cfg!(mobile) {
        return Err("Use the local engine to change channels.".into());
    }
    if let Some(value) = channel {
        local.beta = match value {
            "stable" => false,
            "beta" => true,
            _ => return Err("Unknown release channel.".into()),
        };
    }
    if channel.is_some() || !Kept::path(&dir).exists() {
        local.save(&dir).map_err(|_| STORAGE)?;
    }
    #[cfg(desktop)]
    let settings = Kept::load(&lumen_proto::data_dir().ok_or(STORAGE)?);
    #[cfg(mobile)]
    let settings = &local;
    let target = Target { beta: settings.beta, place: local.place, build: BUILD, platform: lumen_update::platform() };
    Ok((dir, target, settings.auto))
}

fn endpoint() -> Option<reqwest::Url> {
    let url = reqwest::Url::parse(option_env!("LUMEN_COMMUNITY_BETA_FEEDBACK_URL")?).ok()?;
    let loopback = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    ((url.scheme() == "https" || (loopback && url.scheme() == "http"))
        && url.username().is_empty() && url.password().is_none() && url.query().is_none() && url.fragment().is_none())
        .then_some(url)
}

#[cfg(mobile)]
async fn phone_notes(base: &str, target: &Target, keys: &Keys, dir: &std::path::Path) -> Option<Value> {
    use lumen_update::{fetch, release, choose::{Me, Pick, choose}};
    let url = format!("{base}/release.json");
    let body = fetch::get(&url, release::LIST_MOST).await.ok()?;
    let sig = fetch::get(&format!("{url}.sig"), 1024).await.ok()?;
    let pq = fetch::get(&lumen_update::pq_sig_url(&url), lumen_update::PQ_SIG_MOST).await.ok()?;
    let m = release::Manifest::open_for(&body, std::str::from_utf8(&sig).ok()?, Some(std::str::from_utf8(&pq).ok()?), keys, target.beta).ok()?;
    let _lock = DISK.lock().await;
    let mut local = Kept::load(dir);
    if local.beta != target.beta || m.issued < local.issued { return None; }
    let mut seen = local.seen();
    seen.learn(&m);
    local.learn(seen.clone());
    local.save(dir).ok()?;
    let me = Me { build: BUILD.saturating_sub(1), place: target.place, first: false };
    match choose(&m, &me, &seen, lumen_update::now_ms()) {
        Pick::Take { release, .. } => Some(json!({"build": release.build, "notes": release.notes})),
        _ => None,
    }
}

#[tauri::command]
pub async fn shell_live(app: tauri::AppHandle, action: String, channel: Option<String>) -> Result<Value, String> {
    let start = {
        let _lock = DISK.lock().await;
        device(&app, channel.as_deref())?
    };
    let (dir, target, auto) = start;
    let keys = lumen_update::built_in_keys();
    let base = lumen_update::base_url();
    let enabled = keys.hybrid() && !keys.is_empty() && base.is_some() && BUILD > 0;
    #[cfg(desktop)]
    let safe = crate::safe_start::held();
    #[cfg(mobile)]
    let safe = false;
    let mut issue = None;
    let mut incoming = None;
    #[cfg(mobile)]
    let mut release = None;
    #[cfg(desktop)]
    let release: Option<Value> = None;
    if enabled && !safe && (action == "check" || (action == "auto" && auto)) {
        let base = base.as_deref().ok_or(STORAGE)?;
        match live::download(base, &target).await {
            Ok(update) => incoming = update,
            Err(e) => issue = Some(e),
        }
        #[cfg(mobile)]
        {
            release = phone_notes(base, &target, &keys, &dir).await;
        }
    }
    // Never block a local rollback or channel switch on the network.
    let _lock = DISK.lock().await;
    if device(&app, None)?.1.beta != target.beta {
        return Err("The channel changed during this check.".into());
    }
    let file = dir.join(target.path());
    let view = if enabled && !safe {
        // Even a corrupt cache must leave the channel picker available.
        match Cache::load(&file) {
            Ok(mut cache) => {
                if action == "rollback" {
                    cache.rollback();
                    cache.save(&file)?;
                } else if let Some(signed) = incoming {
                    match cache.accept(signed, &keys, &target) {
                        Ok(true) => cache.save(&file)?,
                        Ok(false) => (),
                        Err(e) => issue = Some(e),
                    }
                }
                match cache.view(&keys, &target) {
                    Ok(view) => Some(view),
                    Err(e) => { issue = Some(e); None }
                }
            }
            Err(e) => { issue = Some(e); None }
        }
    } else { None };
    Ok(json!({
        "channel":target.channel(), "build":BUILD, "device":target.platform, "enabled":enabled && !safe,
        "view":view, "issue":issue, "release":release, "destination":endpoint().map(|url| url.to_string())
    }))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feedback {
    channel: String,
    build: u64,
    revision: u64,
    device: String,
    message: String,
}

#[tauri::command]
pub async fn shell_beta_feedback(app: tauri::AppHandle, report: Feedback) -> Result<(), String> {
    let url = endpoint().ok_or("Feedback is not configured in this build.")?;
    {
        let _lock = DISK.lock().await;
        let (dir, target, _) = device(&app, None)?;
        let keys: Keys = lumen_update::built_in_keys();
        let revision = Cache::load(&dir.join(target.path()))?.view(&keys, &target)?.active.map_or(0, |p| p.revision);
        if !target.beta || report.channel != "beta" || report.build != BUILD || report.device != target.platform
            || report.revision != revision || report.message.trim().is_empty() || report.message.chars().count() > 4000
        {
            return Err("The details changed. Review the report again.".into());
        }
    }
    lumen_tls::install_default();
    let failure = "Feedback delivery could not be confirmed.";
    let client = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20)).build().map_err(|_| failure)?;
    let response = client.post(url).header("Content-Type", "application/json")
        .body(serde_json::to_vec(&report).map_err(|_| failure)?).send().await.map_err(|_| failure)?;
    if response.status().is_success() { Ok(()) } else { Err(failure.into()) }
}
