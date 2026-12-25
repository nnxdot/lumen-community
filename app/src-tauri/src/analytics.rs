//! Optional device analytics. The shell checks the consent generation again at dispatch.
//! Only the fixed schema can cross the network, including for a previous run's crash.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::Manager;

const CONSENT: &str = "analytics-v1";
const PANIC: &str = "analytics-panic-v1";
const BUILD: u64 = lumen_update::BUILD;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

fn since(dir: &Path) -> u64 {
    fs::read_to_string(dir.join(CONSENT)).ok().and_then(|s| s.parse().ok()).unwrap_or(0)
}

fn set(dir: &Path, enabled: bool) -> std::io::Result<()> {
    if enabled {
        fs::create_dir_all(dir)?;
        fs::write(dir.join(CONSENT), now().to_string())?;
    } else {
        if let Err(e) = fs::remove_file(dir.join(CONSENT)) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(e);
            }
        }
    }
    let _ = fs::remove_file(dir.join(PANIC));
    Ok(())
}

// Match analytics/site.js for Rust source locations. Do not retain the source path.
#[cfg(desktop)]
fn site(file: &str, line: u32) -> u32 {
    let name = file.rsplit(['/', '\\']).next().unwrap_or_default();
    if !name.ends_with(".rs") || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) {
        return 0;
    }
    format!("{name}:{line}").bytes().fold(2166136261, |hash, b| (hash ^ u32::from(b)).wrapping_mul(16777619))
}

#[derive(Serialize, Deserialize)]
struct Panic {
    at: u64,
    site: u32,
}

// Android already has CrashNote. No messages, stack frames or network in the hook.
#[cfg(desktop)]
pub fn watch_panics(dir: std::path::PathBuf) {
    if BUILD == 0 {
        return;
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if since(&dir) != 0 {
            let site = info.location().map_or(0, |l| site(l.file(), l.line()));
            if let Ok(data) = serde_json::to_vec(&Panic { at: now(), site }) {
                let _ = fs::write(dir.join(PANIC), data);
            }
        }
        before(info);
    }));
}

#[tauri::command]
pub fn analytics_consent(window: tauri::Window, enabled: Option<bool>) -> Result<serde_json::Value, ()> {
    if window.label() != "main" || BUILD == 0 {
        return Err(());
    }
    let dir = window.path().app_data_dir().map_err(|_| ())?;
    if let Some(on) = enabled {
        set(&dir, on).map_err(|_| ())?;
    }
    let since = since(&dir);
    let panic = if since > 0 {
        fs::read(dir.join(PANIC)).ok().and_then(|s| serde_json::from_slice::<Panic>(&s).ok())
    } else {
        None
    };
    Ok(serde_json::json!({"since": since, "build": BUILD, "panic": panic}))
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    build: u64,
    kind: String,
    agent: String,
    model: String,
    provider: String,
    access: String,
    site: u32,
    count: u8,
}

fn body(rows: &[Row], build: u64) -> Option<String> {
    if rows.is_empty() || rows.len() > 32 {
        return None;
    }
    let schema: serde_json::Value = serde_json::from_str(include_str!("../../src/lib/analytics/schema.json")).ok()?;
    for r in rows {
        if !(1..=build).contains(&r.build) || !(1..=100).contains(&r.count) {
            return None;
        }
        for (key, value) in [
            ("kind", &r.kind),
            ("agent", &r.agent),
            ("model", &r.model),
            ("provider", &r.provider),
            ("access", &r.access),
        ] {
            if !schema[key].as_array()?.iter().any(|v| v.as_str() == Some(value.as_str())) {
                return None;
            }
        }
    }
    Some(serde_json::json!({"os": std::env::consts::OS, "rows": rows}).to_string())
}

#[tauri::command]
pub async fn analytics_send(window: tauri::Window, consent: u64, rows: Vec<Row>) -> Result<(), ()> {
    if window.label() != "main" || consent == 0 || BUILD == 0 {
        return Err(());
    }
    let dir = window.path().app_data_dir().map_err(|_| ())?;
    let body = body(&rows, BUILD).ok_or(())?;
    let roots = rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let tls = rustls::ClientConfig::builder_with_provider(lumen_tls::provider())
        .with_safe_default_protocol_versions()
        .map_err(|_| ())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let client = reqwest::Client::builder()
        .tls_backend_preconfigured(tls)
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|_| ())?;
    if since(&dir) != consent {
        return Err(());
    }
    let response = client
        .post(option_env!("LUMEN_COMMUNITY_ANALYTICS_URL").ok_or(())?)
        .header("Content-Type", "application/json")
        .body(body)
        .send()
        .await
        .map_err(|_| ())?;
    if response.status() == reqwest::StatusCode::NO_CONTENT { Ok(()) } else { Err(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(desktop)]
    #[test]
    fn matches_the_team_site_lookup_without_the_source_path() {
        assert_eq!(site("/private/src/run.rs", 42), 3979759717);
        assert_eq!(site(r"C:\private\run.rs", 42), 3979759717);
        assert_eq!(site("private.txt", 42), 0);
    }

    #[test]
    fn consent_requires_an_explicit_choice_and_can_be_revoked() {
        let dir = std::env::temp_dir().join(format!("lumen-analytics-{}-{}", std::process::id(), now()));
        assert_eq!(since(&dir), 0);
        set(&dir, true).unwrap();
        assert_ne!(since(&dir), 0);
        fs::write(dir.join(PANIC), "123").unwrap();
        set(&dir, false).unwrap();
        assert_eq!(since(&dir), 0);
        assert!(!dir.join(PANIC).exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_known_categories_go_on_the_wire() {
        let mut row = serde_json::json!({"build":31, "count":1, "site":0, "agent":"codex", "model":"gpt-6", "provider":"openai", "access":"plan", "kind":"ui"});
        let encode = |r| body(&[serde_json::from_value(r).unwrap()], 31);
        let report: serde_json::Value = serde_json::from_str(&encode(row.clone()).unwrap()).unwrap();
        assert_eq!(report["rows"][0], row);
        assert_eq!(report.as_object().unwrap().len(), 2);
        for key in ["model", "provider", "access", "agent", "kind"] {
            let mut private = row.clone();
            private[key] = "private".into();
            assert!(encode(private).is_none());
        }
        row["message"] = "private".into();
        assert!(serde_json::from_value::<Row>(row).is_err());
    }
}
