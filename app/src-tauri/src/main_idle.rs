//! Round 16 (lane android): Tauri, as it builds, asks the WebView's version through Android's main thread
//! (`tauri-runtime-wry`'s `webview_runtime_installed: wry::webview_version().is_ok()`) and gives up after 10 s. When
//! the main thread is still busy starting the activity by then (a slow or loaded phone, a cold start after Android
//! ended the app for memory), two things go wrong: Tauri decides there is no WebView and refuses to make the page
//! (`WebviewRuntimeNotInstalled`), and when the main thread does answer, wry's `tx.send(..).unwrap()` finds the
//! question gone and panics on the main thread, which ends the app (seen on the Fold emulator: `main_pipe.rs:389`,
//! "called `Result::unwrap()` on an `Err` value: SendError", then SIGABRT). So the shell builds only once the main
//! thread has had its first idle moment (MainActivity's idle handler calls `nativeMainIdle`), when the question is
//! answered at once. It waits at most a minute, then goes on as before.

use std::sync::{Condvar, Mutex};
use std::time::Duration;

static IDLE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// The main thread was idle once.
pub fn mark() {
    let (m, c) = &IDLE;
    *m.lock().unwrap_or_else(|p| p.into_inner()) = true;
    c.notify_all();
}

/// Waits for [`mark`], at most `most`; whether it came.
pub fn wait(most: Duration) -> bool {
    let (m, c) = &IDLE;
    let g = m.lock().unwrap_or_else(|p| p.into_inner());
    match c.wait_timeout_while(g, most, |idle| !*idle) {
        Ok((g, _)) => *g,
        Err(p) => *p.into_inner().0,
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_fyi_nnx_lumen_next_MainActivity_nativeMainIdle(_env: jni::JNIEnv, _this: jni::objects::JObject) {
    mark();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_waits_for_the_main_thread_and_no_longer_than_it_is_told() {
        assert!(!wait(Duration::from_millis(20)), "nothing marked yet");
        let t = std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(30));
            mark();
        });
        assert!(wait(Duration::from_secs(5)));
        t.join().unwrap();
        // Once idle, it stays so: a later wait returns at once.
        let at = std::time::Instant::now();
        assert!(wait(Duration::from_secs(5)));
        assert!(at.elapsed() < Duration::from_secs(1));
    }
}
