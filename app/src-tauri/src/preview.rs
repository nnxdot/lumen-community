//! The Preview pane's forward in the app (docs/PREVIEW.md, "The forward"): the same forwarder on every platform, a
//! computer as a phone. Each thread's preview is served at `http://127.0.0.1:<port of its own>` inside this app's
//! process, from the engine over the connection the shell already holds, so the page is an origin of its own: it
//! cannot reach the app's window, its Tauri API or the engine's token, and the CSP's `frame-src` lets the pane show
//! only loopback.

use std::sync::Mutex;

use lumen_client::{Client, preview::Previews};
use serde_json::{Value, json};

use crate::bridge::Bridge;

/// The previews of the connection that is up, made again when the shell connects anew.
#[derive(Default)]
pub struct PreviewState(Mutex<Option<(Client, Previews)>>);

impl PreviewState {
    fn for_client(&self, client: Client) -> Previews {
        let mut g = self.0.lock().unwrap();
        if let Some((c, p)) = g.as_ref()
            && c.same(&client)
        {
            return p.clone();
        }
        let p = Previews::new(client.clone());
        *g = Some((client, p.clone()));
        p
    }
}

/// Opens a thread's preview: `{url, origin, check}` for the pane's frame.
#[tauri::command]
pub async fn preview_open(
    bridge: tauri::State<'_, Bridge>,
    previews: tauri::State<'_, PreviewState>,
    thread: String,
) -> Result<Value, String> {
    let client = bridge.client().ok_or("not connected")?;
    let p = previews.for_client(client);
    let o = p.open(&thread).await.map_err(|e| e.to_string())?;
    Ok(json!({ "url": o.url, "origin": o.origin, "check": o.check }))
}

/// Closes a thread's preview: its port and the engine's forward. Async, so Tauri runs it on its runtime and not on
/// the app's main thread (round 11: closing a preview there panicked in `tokio::spawn` and took the app down);
/// `Previews::close` is safe off a runtime as well.
#[tauri::command]
pub async fn preview_close(previews: tauri::State<'_, PreviewState>, thread: String) -> Result<(), String> {
    let p = previews.0.lock().unwrap().as_ref().map(|(_, p)| p.clone());
    if let Some(p) = p {
        p.close(&thread);
    }
    Ok(())
}
