//! WebView2 otherwise shows its internal http://tauri.localhost origin.
//! Ask in a window-owned system prompt. Only the user's explicit Allow once
//! completes this one pending microphone request. Never remember the answer.
use std::cell::RefCell;
use tauri::Manager;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use webview2_com::{
    take_pwstr,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Deferral, ICoreWebView2PermissionRequestedEventArgs, ICoreWebView2PermissionRequestedEventArgs3,
        COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, COREWEBVIEW2_PERMISSION_STATE_ALLOW,
        COREWEBVIEW2_PERMISSION_STATE_DENY,
    },
    PermissionRequestedEventHandler,
};
use windows::core::{Interface, PWSTR};

// Both COM objects must stay on WebView2's UI thread. Only a boolean travels
// through the dialog callback. A second request while this one is open is denied.
thread_local! {
    static PENDING: RefCell<Option<(ICoreWebView2PermissionRequestedEventArgs, ICoreWebView2Deferral)>> =
        const { RefCell::new(None) };
}

fn finish(allow: bool) {
    if let Some((args, deferred)) = PENDING.with(|p| p.take()) {
        // SAFETY: dispatched on the same UI thread as the original event.
        unsafe {
            if allow {
                let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW);
            }
            let _ = deferred.Complete();
        }
    }
}

pub fn microphone() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("dictation-mic")
        .on_webview_ready(|webview: tauri::Webview| {
            if webview.label() != crate::window::MAIN {
                return;
            }
            let app = webview.app_handle().clone();
            let _ = webview.with_webview(move |platform| {
                // SAFETY: Tauri supplies the active controller on its owning thread.
                let Ok(core) = (unsafe { platform.controller().CoreWebView2() }) else { return };
                let handler = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    // SAFETY: the event and its out parameters live on this UI thread.
                    unsafe {
                        let mut kind = Default::default();
                        args.PermissionKind(&mut kind)?;
                        if kind != COREWEBVIEW2_PERMISSION_KIND_MICROPHONE {
                            return Ok(());
                        }
                        // Older runtimes keep WebView2's own consent flow.
                        let Ok(profile) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() else {
                            return Ok(());
                        };
                        profile.SetSavesInProfile(false)?;
                        args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?;
                        let mut uri = PWSTR::null();
                        args.Uri(&mut uri)?;
                        let origin = take_pwstr(uri);
                        let local = origin.starts_with("http://tauri.localhost/")
                            || (cfg!(debug_assertions) && origin.starts_with("http://127.0.0.1:47723/"));
                        if !local || PENDING.with(|p| p.borrow().is_some()) {
                            return Ok(());
                        }
                        let Some(window) = app.get_webview_window(crate::window::MAIN) else { return Ok(()) };
                        let deferred = args.GetDeferral()?;
                        PENDING.with(|p| p.replace(Some((args, deferred))));
                        let target = app.clone();
                        app.dialog()
                            .message("Allow Lumen to use your microphone for this dictation or voice call?")
                            .title("Lumen · Microphone")
                            .parent(&window)
                            .buttons(MessageDialogButtons::OkCancelCustom("Allow once".into(), "Cancel".into()))
                            .show(move |allowed| {
                                let _ = target.run_on_main_thread(move || finish(allowed));
                            });
                    }
                    Ok(())
                }));
                let mut token = 0;
                // SAFETY: WebView2 retains the handler until this view closes.
                unsafe {
                    let _ = core.add_PermissionRequested(&handler, &mut token);
                }
            });
        })
        .build()
}
