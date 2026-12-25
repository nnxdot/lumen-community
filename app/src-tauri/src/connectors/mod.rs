//! Personal desktop Review reads. No engine RPC, relay, event, persistent page cache or arbitrary HTTP bridge.
use serde_json::Value;

mod api;
mod desktop;
mod rows;
#[cfg(test)]
mod tests;

#[tauri::command]
pub async fn review_connector(window: tauri::WebviewWindow, request: Value) -> Result<Value, &'static str> {
    if window.label() == crate::window::MAIN {
        // Deserialize here so malformed fields never appear in IPC errors.
        return desktop::run(serde_json::from_value(request).map_err(|_| "invalid")?).await;
    }
    Err("denied")
}
