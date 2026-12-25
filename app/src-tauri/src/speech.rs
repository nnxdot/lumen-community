//! Round 9, lane voice: the shell's speech commands, for dictation and calls with a bot (the page's side is
//! `src/lib/voice/native.ts`). Everything stays on the device: a listener is used only where the system hears without
//! a server, and nothing is downloaded or installed here.
//!
//! - Windows: SAPI's own in-process recogniser with its dictation grammar (`speech_win.rs`), the desktop recogniser
//!   Windows installs with a speech language. It never uses a server.
//! - macOS (feature `mac-speech`): the Speech framework with `requiresOnDeviceRecognition`, and none where this Mac can
//!   only recognise on Apple's servers (`speech_mac.rs`). The feature is off until it has been built and heard on a
//!   Mac once: this code was written and never compiled for macOS.
//! - Linux, and a Mac built without the feature: none, said as why (`none`, `not-built`).
//!
//! Speaking is the web view's own (WKWebView and WebView2 give the system's voices); Android has its own (Speech.kt).
//! The page hears through the `speech` event: `{kind: "part" | "final" | "level" | "end", text?, n?, why?}`.
//!
//! r23-dictionary: `speech_listen` takes `hints`, the words her dictionary says to expect (the page's
//! `voice/dictionary/words.ts` makes them: her own first, then agents, models, projects...). A Mac gives them to the
//! recogniser as `contextualStrings`. Windows' SAPI dictation has no way to be told words for one hearing without
//! changing her Windows account's own lexicon (shared with every app, and kept), so it takes none: the page's
//! correction pass is what helps there. What the page sends is bounded again here (`hints`).

use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime};

/// What the system heard, as the page reads it.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
// Where the system has no recogniser here (Linux), nothing is ever heard.
#[cfg_attr(not(any(target_os = "windows", all(target_os = "macos", feature = "mac-speech"))), allow(dead_code))]
pub enum Heard {
    /// The words heard so far in this stretch.
    Part { text: String },
    /// A stretch the recogniser has settled on.
    Final { text: String },
    /// How loud, 0 to 1.
    Level { n: f32 },
    /// It stopped; `why` when it was not asked to (`denied`, `no-mic`, `failed`).
    End {
        #[serde(skip_serializing_if = "Option::is_none")]
        why: Option<&'static str>,
    },
}

/// How a platform tells the page what it heard, from any thread.
pub type Tell = std::sync::Arc<dyn Fn(Heard) + Send + Sync>;

#[derive(Debug, Clone, Serialize)]
pub struct SpeechCaps {
    pub os: &'static str,
    /// `yes`, or why not: `none`, `online`, `denied`, `no-mic`, `not-built`.
    pub listen: &'static str,
}

#[cfg(target_os = "windows")]
#[path = "speech_win.rs"]
mod sys;

#[cfg(all(target_os = "macos", feature = "mac-speech"))]
#[path = "speech_mac.rs"]
mod sys;

#[cfg(not(any(target_os = "windows", all(target_os = "macos", feature = "mac-speech"))))]
mod sys {
    //! No speech of the system's own that hears on the device here.
    use super::Tell;
    pub fn caps(_lang: &str) -> &'static str {
        if cfg!(target_os = "macos") { "not-built" } else { "none" }
    }
    pub fn listen(_lang: &str, _hints: Vec<String>, _tell: Tell, _main: super::Main) -> Result<(), &'static str> {
        Err(caps(""))
    }
    pub fn stop() {}
    pub fn cancel() {}
}

/// Runs work on the app's main thread (the Mac's recogniser lives there).
pub type Main = std::sync::Arc<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>;

const OS: &str = if cfg!(target_os = "macos") {
    "mac"
} else if cfg!(target_os = "windows") {
    "windows"
} else {
    "linux"
};

/// A language as the system's: "en-US", never more than a short tag of letters, digits and dashes.
fn tag(lang: &str) -> String {
    let t: String = lang.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(20).collect();
    if t.is_empty() { "en-US".into() } else { t.replace('_', "-") }
}

/// r23-dictionary: at most this many hints: Apple asks for at most 100 phrases (`contextualStrings`).
pub const HINTS_MAX: usize = 100;
/// The longest hint, in characters: a recogniser is helped by short names.
pub const HINT_CHARS: usize = 60;

/// The hints as a recogniser is given them: trimmed, one line, each once, at most [`HINTS_MAX`] of at most
/// [`HINT_CHARS`] characters; anything else is left out rather than refused, so hearing never fails over a hint.
fn hints(given: Option<Vec<String>>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for h in given.unwrap_or_default() {
        let t = h.split_whitespace().collect::<Vec<_>>().join(" ");
        if t.is_empty() || t.chars().count() > HINT_CHARS || t.chars().any(char::is_control) {
            continue;
        }
        if out.iter().any(|o| o.to_lowercase() == t.to_lowercase()) {
            continue;
        }
        out.push(t);
        if out.len() == HINTS_MAX {
            break;
        }
    }
    out
}

/// Whether this computer hears on the device, read without asking for anything.
#[tauri::command]
pub fn speech_caps(lang: String, local: Option<bool>) -> SpeechCaps {
    // In Whisper mode a slow or unavailable SAPI installation must not block
    // offline startup or model management.
    SpeechCaps { os: OS, listen: if local == Some(true) { "none" } else { sys::caps(&tag(&lang)) } }
}

/// Starts hearing. The system asks for the microphone (and, on a Mac, for speech recognition) the first time.
#[tauri::command]
pub fn speech_listen<R: Runtime>(app: AppHandle<R>, window: tauri::Window<R>, lang: String, hints: Option<Vec<String>>) -> Result<(), String> {
    sys::cancel();
    let label = window.label().to_owned();
    let tell: Tell = std::sync::Arc::new(move |h: Heard| {
        let _ = window.emit_to(label.as_str(), "speech", h);
    });
    let b = app.clone();
    let main: Main = std::sync::Arc::new(move |f: Box<dyn FnOnce() + Send>| {
        let _ = b.run_on_main_thread(f);
    });
    sys::listen(&tag(&lang), self::hints(hints), tell, main).map_err(str::to_string)
}

/// Stops hearing and keeps the words: the last of them come after.
#[tauri::command]
pub fn speech_stop() {
    sys::stop();
}

/// Stops hearing and drops what was not yet given.
#[tauri::command]
pub fn speech_cancel() {
    sys::cancel();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_a_short_tag_and_nothing_else() {
        assert_eq!(tag("en-US"), "en-US");
        assert_eq!(tag("en_GB"), "en-GB");
        assert_eq!(tag(""), "en-US");
        assert_eq!(tag("de-DE; rm -rf /"), "de-DErm-rf");
    }

    #[test]
    fn what_is_heard_reads_as_the_page_expects() {
        let j = |h: Heard| serde_json::to_string(&h).unwrap();
        assert_eq!(j(Heard::Part { text: "hi".into() }), r#"{"kind":"part","text":"hi"}"#);
        assert_eq!(j(Heard::Final { text: "hi.".into() }), r#"{"kind":"final","text":"hi."}"#);
        assert_eq!(j(Heard::End { why: None }), r#"{"kind":"end"}"#);
        assert_eq!(j(Heard::End { why: Some("denied") }), r#"{"kind":"end","why":"denied"}"#);
        assert!(j(Heard::Level { n: 0.5 }).starts_with(r#"{"kind":"level","n":0.5"#));
    }

    #[test]
    fn hints_are_bounded_and_never_refused() {
        assert_eq!(hints(None), Vec::<String>::new());
        let given = vec![" Open  Code ".into(), "".into(), "opencode".into(), "OPEN CODE".into(), "two\nlines".into(), "a\u{7}bell".into(), "x".repeat(61), "Opus 5.5".into()];
        let want = vec!["Open Code".to_string(), "opencode".into(), "two lines".into(), "Opus 5.5".into()];
        assert_eq!(hints(Some(given)), want);
        let many: Vec<String> = (0..250).map(|i| format!("w{i}")).collect();
        let h = hints(Some(many));
        assert_eq!(h.len(), HINTS_MAX);
        assert_eq!(h[0], "w0");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_says_it_has_none() {
        assert_eq!(speech_caps("en-US".into(), None).listen, "none");
        assert_eq!(speech_caps("en-US".into(), None).os, "linux");
    }
}
