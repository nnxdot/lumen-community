// WebKitGTK leaves media permissions to the embedder. Ask afresh for
// audio-only requests from the local app. No persistent or video grant.
use glib::prelude::Cast;
use tauri::Manager;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use webkit2gtk::{
    PermissionRequestExt, SettingsExt, UserMediaPermissionRequest, UserMediaPermissionRequestExt, WebViewExt,
};

pub fn microphone() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("dictation-mic")
        .on_webview_ready(|webview: tauri::Webview| {
            let app = webview.app_handle().clone();
            let _ = webview.with_webview(move |platform| {
                let view = platform.inner();
                if let Some(settings) = view.settings() {
                    settings.set_enable_media_stream(true);
                }
                view.connect_permission_request(move |view, request| {
                    let Some(media) = request.downcast_ref::<UserMediaPermissionRequest>() else {
                        return false;
                    };
                    let local = view.uri().is_some_and(|uri| {
                        uri.starts_with("tauri://localhost/")
                            || (cfg!(debug_assertions) && uri.starts_with("http://127.0.0.1:47723/"))
                    });
                    if !local || !media.is_for_audio_device() || media.is_for_video_device() {
                        request.deny();
                        return true;
                    }
                    let (answer, receive) = tokio::sync::oneshot::channel();
                    app.dialog()
                        .message("Allow Lumen to use your microphone for this dictation or call?")
                        .buttons(MessageDialogButtons::OkCancelCustom("Allow once".into(), "Cancel".into()))
                        .show(move |ok| {
                            let _ = answer.send(ok);
                        });
                    let request = request.clone();
                    glib::MainContext::default().spawn_local(async move {
                        if receive.await.unwrap_or(false) {
                            request.allow();
                        } else {
                            request.deny();
                        }
                    });
                    true
                });
            });
        })
        .build()
}
