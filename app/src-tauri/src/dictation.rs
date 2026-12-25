//! Offline recognition. Only manage("install") has network access. Audio is a
//! bounded PCM request and words return to the calling webview alone.
use ring::digest::{Context, SHA256};
use serde::Serialize;
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

#[cfg(target_os = "linux")]
#[path = "dictation_linux.rs"]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::microphone;
#[cfg(windows)]
#[path = "dictation_windows.rs"]
mod win_mic;
#[cfg(windows)]
pub use win_mic::microphone;

type Result<T> = std::result::Result<T, &'static str>;

// https://huggingface.co/api/models/ggerganov/whisper.cpp?blobs=true
// Multilingual GGML files, exact LFS object sizes and SHA-256s.
const REV: &str = "5359861c739e955e79d9a303bcbc70fb988958b1";
#[derive(Clone, Copy)]
struct Model {
    id: &'static str,
    bytes: usize,
    hash: &'static str,
}
const MODELS: [Model; 3] = [
    Model { id: "tiny", bytes: 77691713, hash: "be07e048e1e599ad46341c8d2a135645097a538221678b7acdd1b1919c6e1b21" },
    Model { id: "base", bytes: 147951465, hash: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe" },
    Model { id: "small", bytes: 487601967, hash: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b" },
];

fn model(id: &str) -> Result<Model> {
    MODELS.into_iter().find(|m| m.id == id).ok_or("model")
}

fn folder(app: &AppHandle) -> Result<PathBuf> {
    app.path().app_local_data_dir().map(|p| p.join("dictation")).map_err(|_| "storage")
}

fn supported() -> bool {
    // GGML_NATIVE=OFF in .cargo/config.toml. Never enter x86 kernels on
    // machines that lack the instructions enabled by ggml's portable preset.
    #[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
    return std::is_x86_feature_detected!("avx2")
        && std::is_x86_feature_detected!("fma")
        && std::is_x86_feature_detected!("f16c")
        && std::is_x86_feature_detected!("bmi2")
        && std::is_x86_feature_detected!("sse4.2");
    #[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
    cfg!(target_arch = "aarch64")
}

#[derive(Serialize)]
pub struct Item {
    id: &'static str,
    bytes: usize,
    installed: bool,
    present: bool,
}

#[tauri::command]
pub async fn dictation_models(app: AppHandle) -> Result<Vec<Item>> {
    let dir = folder(&app)?;
    if !supported() {
        return Err("unsupported");
    }
    Ok(MODELS
        .iter()
        .map(|m| {
            let meta = dir.join(format!("{}.bin", m.id)).symlink_metadata().ok();
            Item {
                id: m.id,
                bytes: m.bytes,
                present: meta.is_some(),
                installed: meta.is_some_and(|f| f.is_file() && f.len() == m.bytes as u64),
            }
        })
        .collect())
}

// Never parse unverified weights, even after a successful install. On a cold
// load verify exactly the bytes passed to whisper.cpp (also handles Unicode paths).
fn verified(m: Model, mut src: impl Read, mut dest: impl Write, mut progress: impl FnMut(usize)) -> Result<()> {
    let mut hash = Context::new(&SHA256);
    let mut n = 0;
    let mut buf = [0u8; 65536];
    loop {
        let size = src.read(&mut buf).map_err(|_| "read")?;
        if size == 0 {
            break;
        }
        n += size;
        if n > m.bytes {
            return Err("integrity");
        }
        hash.update(&buf[..size]);
        dest.write_all(&buf[..size]).map_err(|_| "storage")?;
        progress(n);
    }
    let hex: String = hash.finish().as_ref().iter().map(|b| format!("{b:02x}")).collect();
    if n != m.bytes || hex != m.hash {
        return Err("integrity");
    }
    Ok(())
}

fn installed(path: &Path, m: Model) -> Result<File> {
    if !path.symlink_metadata().is_ok_and(|f| f.is_file() && f.len() == m.bytes as u64) {
        return Err("integrity");
    }
    File::open(path).map_err(|_| "storage")
}

fn weights(path: &Path, m: Model) -> Result<Vec<u8>> {
    let file = installed(path, m)?;
    let mut data = Vec::new();
    data.try_reserve_exact(m.bytes).map_err(|_| "memory")?;
    verified(m, file, &mut data, |_| {})?;
    Ok(data)
}

fn download(m: Model, path: &Path, progress: tauri::ipc::Channel<usize>) -> Result<()> {
    let roots = rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let tls = rustls::ClientConfig::builder_with_provider(lumen_tls::provider())
        .with_safe_default_protocol_versions()
        .map_err(|_| "network")?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let client = reqwest::blocking::Client::builder()
        .tls_backend_preconfigured(tls)
        .https_only(true)
        .referer(false)
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(900))
        .build()
        .map_err(|_| "network")?;
    let url = format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/{REV}/ggml-{}.bin", m.id);
    let response = client.get(url).send().map_err(|_| "network")?;
    if response.status() != reqwest::StatusCode::OK {
        return Err("network");
    }
    if response.content_length().is_some_and(|n| n != m.bytes as u64) {
        return Err("integrity");
    }

    install(m, path, response, progress)
}

// No path or URI supplied by a webview. Android's document picker returns
// content:// handles, which must be opened through its ContentResolver.
fn pick(app: &AppHandle, m: Model) -> Result<File> {
    use tauri_plugin_dialog::DialogExt;
    let picker = app.dialog().file().set_title(format!("Choose ggml-{}.bin", m.id));
    #[cfg(desktop)]
    let picker = picker.add_filter("Whisper model", &["bin"]);
    let selected = picker.blocking_pick_file().ok_or("cancelled")?;
    #[cfg(desktop)]
    {
        let path = selected.into_path().map_err(|_| "read")?;
        installed(&path, m)
    }
    #[cfg(target_os = "android")]
    {
        use tauri_plugin_fs::{FsExt, OpenOptions};
        let mut options = OpenOptions::new();
        options.read(true);
        app.fs().open(selected, options).map_err(|_| "read")
    }
}

fn install(m: Model, path: &Path, source: impl Read, progress: tauri::ipc::Channel<usize>) -> Result<()> {
    let tmp = path.with_extension("part");
    if tmp.exists() {
        fs::remove_file(&tmp).map_err(|_| "storage")?;
    }
    let mut file = File::create_new(&tmp).map_err(|_| "storage")?;
    let mut last = 0;
    let result = verified(m, source, &mut file, |n| {
        if n - last >= 1_048_576 || n == m.bytes {
            let _ = progress.send(n);
            last = n;
        }
    })
    .and_then(|_| file.sync_all().map_err(|_| "storage"));
    drop(file);
    let result = result.and_then(|_| fs::rename(&tmp, path).map_err(|_| "storage"));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

static MANAGE: Mutex<()> = Mutex::new(());
static CACHE: Mutex<Option<Loaded>> = Mutex::new(None);
struct Loaded {
    id: &'static str,
    ctx: WhisperContext,
    last: Instant,
}

#[tauri::command]
pub async fn dictation_manage(
    app: AppHandle,
    action: String,
    id: String,
    progress: tauri::ipc::Channel<usize>,
) -> Result<()> {
    let m = model(&id)?;
    let dir = folder(&app)?;
    tokio::task::spawn_blocking(move || {
        let _guard = MANAGE.try_lock().map_err(|_| "busy")?;
        if !supported() {
            return Err("unsupported");
        }
        fs::create_dir_all(&dir).map_err(|_| "storage")?;
        if !dir.symlink_metadata().is_ok_and(|f| f.is_dir()) {
            return Err("storage");
        }
        let path = dir.join(format!("{}.bin", m.id));
        match action.as_str() {
            "install" => download(m, &path, progress)?,
            "import" => install(m, &path, pick(&app, m)?, progress)?,
            "verify" => verified(m, installed(&path, m)?, std::io::sink(), |_| {})?,
            "delete" => fs::remove_file(&path).map_err(|_| "storage")?,
            _ => return Err("action"),
        }
        let mut cache = CACHE.lock().map_err(|_| "failed")?;
        if cache.as_ref().is_some_and(|c| c.id == m.id) {
            *cache = None;
        }
        Ok(())
    })
    .await
    .map_err(|_| "failed")?
}

const IDLE: Duration = Duration::from_secs(45);

// Whisper has 50 encoder positions per second. Keep two seconds of padding
// and round up for the accelerated kernels. Final passes keep the full model
// context, even for short phrases.
fn preview_context(samples: usize) -> i32 {
    (samples.div_ceil(320) + 100).next_multiple_of(128).clamp(384, 1408) as i32
}

fn recognize(path: PathBuf, m: Model, lang: String, mut samples: Vec<f32>, preview: bool) -> Result<String> {
    let mut cache = CACHE.lock().map_err(|_| "failed")?;
    if cache.as_ref().is_none_or(|c| c.id != m.id) {
        *cache = None;
        let data = weights(&path, m)?;
        whisper_rs::install_logging_hooks();
        let ctx = WhisperContext::new_from_buffer_with_params(&data, WhisperContextParameters::default())
            .map_err(|_| "load")?;
        *cache = Some(Loaded { id: m.id, ctx, last: Instant::now() });
    }
    let c = cache.as_mut().ok_or("load")?;
    let mut state = c.ctx.create_state().map_err(|_| "memory")?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_n_threads(std::thread::available_parallelism().map_or(2, |n| n.get().min(6) as i32));
    params.set_language(whisper_rs::get_lang_id(&lang).map(|_| lang.as_str()));
    if preview {
        params.set_audio_ctx(preview_context(samples.len()));
        params.set_single_segment(true);
        // Bound the cost of speculative decoding on noise or repeated words.
        params.set_max_tokens((samples.len() / 1000 + 16) as i32);
    }
    params.set_translate(false);
    params.set_no_context(true);
    params.set_no_timestamps(true);
    params.set_suppress_nst(true);
    params.set_temperature_inc(0.0);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    params.set_print_special(false);
    if samples.len() < 16000 {
        samples.resize(16000, 0.0);
    }
    state.full(params, &samples).map_err(|_| "decode")?;
    let mut text = String::new();
    for segment in state.as_iter() {
        if segment.no_speech_probability() < 0.6 {
            text.push_str(&segment.to_str_lossy().map_err(|_| "decode")?);
        }
    }
    c.last = Instant::now();
    Ok(text.trim().to_owned())
}

#[tauri::command]
pub async fn dictation_decode(app: AppHandle, request: tauri::ipc::Request<'_>) -> Result<String> {
    if !supported() {
        return Err("unsupported");
    }
    let header = |name: &str| request.headers().get(name).and_then(|h| h.to_str().ok()).unwrap_or("");
    let m = model(header("x-model"))?;
    let preview = header("x-preview") == "1";
    let lang = header("x-language").to_ascii_lowercase();
    if !(2..=3).contains(&lang.len()) || !lang.bytes().all(|b| b.is_ascii_alphabetic()) {
        return Err("language");
    }
    let path = folder(&app)?.join(format!("{}.bin", m.id));
    // Android's postMessage bridge serializes typed arrays as JSON.
    let json;
    let data = match request.body() {
        tauri::ipc::InvokeBody::Raw(data) => data,
        tauri::ipc::InvokeBody::Json(serde_json::Value::Array(bytes)) if bytes.len() <= 32_000 * 20 => {
            json = bytes
                .iter()
                .map(|b| b.as_u64().and_then(|n| u8::try_from(n).ok()).ok_or("audio"))
                .collect::<Result<Vec<u8>>>()?;
            &json
        }
        _ => return Err("audio"),
    };
    if data.len() < 3200 || data.len() > 32_000 * 20 || data.len() % 2 != 0 {
        return Err("audio");
    }
    let samples = data.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
    let result = tokio::task::spawn_blocking(move || recognize(path, m, lang, samples, preview)).await;
    tokio::spawn(async {
        tokio::time::sleep(IDLE).await;
        let _ = tokio::task::spawn_blocking(|| {
            if let Ok(mut cache) = CACHE.lock()
                && cache.as_ref().is_some_and(|c| c.last.elapsed() >= IDLE)
            {
                *cache = None;
            }
        })
        .await;
    });
    result.map_err(|_| "failed")?
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
#[tauri::command]
pub async fn dictation_shortcut(window: tauri::Window, key: String) -> Result<()> {
    use tauri::Emitter;
    use tauri_plugin_global_shortcut::{GlobalShortcut, ShortcutState};
    if window.label() != crate::window::MAIN {
        return Err("unsupported");
    }
    static KEY: Mutex<String> = Mutex::new(String::new());
    let mut current = KEY.try_lock().map_err(|_| "busy")?;
    if *current == key {
        return Ok(());
    }
    if !matches!(key.as_str(), "" | "Alt+Shift+D" | "Alt+Shift+V" | "Control+Shift+Space") {
        return Err("shortcut");
    }
    let app = window.app_handle();
    let shortcuts = app.try_state::<GlobalShortcut<tauri::Wry>>().ok_or("unsupported")?;
    if !key.is_empty() {
        shortcuts
            .on_shortcut(key.as_str(), |app, _, event| {
                if let Some(w) = app.get_webview_window(crate::window::MAIN) {
                    let down = event.state == ShortcutState::Pressed;
                    if down
                        && (!w.is_visible().unwrap_or(false)
                            || w.is_minimized().unwrap_or(true)
                            || w.set_focus().is_err())
                    {
                        return;
                    }
                    let _ = w.emit_to(crate::window::MAIN, "dictation-hold", down);
                }
            })
            .map_err(|_| "shortcut")?;
    }
    if !current.is_empty() && shortcuts.unregister(current.as_str()).is_err() {
        if !key.is_empty() {
            let _ = shortcuts.unregister(key.as_str());
        }
        return Err("shortcut");
    }
    *current = key;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_keeps_all_audio_and_padding() {
        assert_eq!(preview_context(16000), 384);
        for n in (1600..=320000).step_by(160) {
            let frames = preview_context(n);
            assert!(frames < 1500 && frames % 128 == 0);
            assert!(frames as usize * 320 >= n + 32000);
        }
    }

    #[test]
    fn imports_are_atomic_and_cold_load_rechecks_the_bytes() {
        let m = Model {
            id: "test",
            bytes: 3,
            hash: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        let dir = std::env::temp_dir().join(format!("lumen-dictation-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("測試.bin");
        let channel = || tauri::ipc::Channel::new(|_| Ok(()));
        fs::write(&path, b"old").unwrap();
        assert_eq!(install(m, &path, &b"bad"[..], channel()), Err("integrity"));
        assert_eq!(fs::read(&path).unwrap(), b"old");
        assert!(!path.with_extension("part").exists());
        install(m, &path, &b"abc"[..], channel()).unwrap();
        assert_eq!(weights(&path, m).unwrap(), b"abc");
        fs::write(&path, b"abd").unwrap();
        assert_eq!(weights(&path, m), Err("integrity"));
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn only_exact_objects_pass() {
        let m =
            Model { id: "test", bytes: 3, hash: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" };
        assert!(verified(m, &b"abc"[..], std::io::sink(), |_| {}).is_ok());
        for bad in ["ab", "abd", "abcd"] {
            assert_eq!(verified(m, bad.as_bytes(), std::io::sink(), |_| {}), Err("integrity"));
        }
        assert!(model("../tiny").is_err());
    }
}
