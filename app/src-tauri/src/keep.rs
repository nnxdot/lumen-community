//! The offline copy and the outbox (docs/REMOTE.md, round 9), kept by the shell for the UI in the app's private
//! folder (`offline/` in its data folder) through `lumen_client::keep`. On a phone that folder belongs to the pairing:
//! it is cleared when the computer is forgotten or removes the phone (`client.rs`).

use std::sync::OnceLock;

use lumen_client::keep::Keep;

static KEEP: OnceLock<Keep> = OnceLock::new();

/// At start: where it is kept.
pub(crate) fn set_dir(data: &std::path::Path) {
    let _ = KEEP.set(Keep::new(data.join("offline")));
}

/// Everything kept, away: the computer was forgotten, or removed this device.
pub(crate) fn clear() {
    if let Some(k) = KEEP.get() {
        k.clear();
    }
}

#[tauri::command]
pub(crate) async fn shell_keep_read(name: String) -> Option<String> {
    let k = KEEP.get()?.clone();
    tauri::async_runtime::spawn_blocking(move || k.read(&name)).await.ok().flatten()
}

#[tauri::command]
pub(crate) async fn shell_keep_write(name: String, text: String) -> bool {
    let Some(k) = KEEP.get().cloned() else { return false };
    match tauri::async_runtime::spawn_blocking(move || k.write(&name, &text)).await {
        Ok(Ok(())) => true,
        Ok(Err(e)) => {
            crate::log::log(&format!("could not keep the offline copy or the outbox: {e}"));
            false
        }
        Err(_) => false,
    }
}

#[tauri::command]
pub(crate) async fn shell_keep_clear() {
    let _ = tauri::async_runtime::spawn_blocking(clear).await;
}
