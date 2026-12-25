//! Something shared to Lumen from another app (round 19, lane addons-phone; ADDONS.md §3.1 `share`).
//!
//! Android's share sheet has one "Lumen" target (`MainActivity.kt`, `ACTION_SEND` of text). What it carries is kept
//! here, once, and the page is told (`lumen://open`, then `shell_take_open` says `place: "share"` and
//! `shell_take_share` gives it): the page lists the add-ons' share parts and a plain "Send to a thread". **Nothing is
//! sent by a share**: it fills a message box, and she presses Send (as a link only opens a place, links.rs).
//!
//! Every part is untrusted: at most [`TEXT_MOST`] characters of text and [`SUBJECT_MOST`] of subject, no control
//! characters but line breaks and tabs. A newer share replaces one not yet taken.

#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::sync::Mutex;

use serde_json::{Value, json};

/// What a share may carry (a long article pasted whole is still a message's size).
pub const TEXT_MOST: usize = 64 * 1024;
pub const SUBJECT_MOST: usize = 200;

static WAITING: Mutex<Option<(String, String, String)>> = Mutex::new(None);

/// Text from another app, made safe to hold: no control characters but `\n` and `\t`, `\r\n` as `\n`, cut to `most`.
pub fn clean(s: &str, most: usize) -> String {
    s.replace("\r\n", "\n")
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .take(most)
        .collect::<String>()
        .trim()
        .to_string()
}

/// A share arrived: kept, and the page told. Empty text and subject: nothing.
pub fn arrive(text: &str, subject: &str) {
    arrive_with_files(text, subject, String::new());
}

fn arrive_with_files(text:&str, subject:&str, token:String) {
    let text = clean(text, TEXT_MOST);
    let subject = clean(subject, SUBJECT_MOST).replace(['\n', '\t'], " ");
    if text.is_empty() && subject.is_empty() && token.is_empty() {
        return;
    }
    *WAITING.lock().unwrap_or_else(|p| p.into_inner()) = Some((text, subject, token));
    crate::log::log("a share arrived from another app");
    crate::notices::open_for_link();
}

pub fn waiting() -> bool {
    WAITING.lock().unwrap_or_else(|p| p.into_inner()).is_some()
}

/// The share, once: `{"text", "subject"}`, or `null`.
pub fn take() -> Value {
    match WAITING.lock().unwrap_or_else(|p| p.into_inner()).take() {
        Some((text, subject, token)) if !token.is_empty() => json!({"text":text,"subject":subject,"token":token}),
        Some((text, subject, _)) => json!({ "text": text, "subject": subject }),
        None => Value::Null,
    }
}

#[cfg(target_os = "android")]
mod android {
    //! Called by `MainActivity.kt` with what an `ACTION_SEND` intent carried.
    use jni::{
        JNIEnv,
        objects::{JObject, JString},
    };

    fn text(env: &mut JNIEnv, s: &JString) -> String {
        if s.is_null() {
            return String::new();
        }
        env.get_string(s).map(String::from).unwrap_or_default()
    }

    #[unsafe(no_mangle)]
    pub extern "system" fn Java_fyi_nnx_lumen_next_MainActivity_nativeShared(mut env: JNIEnv, _this: JObject, t: JString, s: JString, token:JString) {
        let token = text(&mut env, &token);
        let t = text(&mut env, &t);
        let s = text(&mut env, &s);
        // MainActivity cuts it already; a second bound before anything reads it.
        if t.len() > super::TEXT_MOST * 4 || s.len() > 4096 {
            return;
        }
        super::arrive_with_files(&t, &s, token);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_held_once_and_cleaned() {
        assert_eq!(clean("a\r\nb\u{0}\u{1b}[31mc\td", 100), "a\nb[31mc\td");
        assert_eq!(clean(&"x".repeat(TEXT_MOST + 10), TEXT_MOST).len(), TEXT_MOST);
        *WAITING.lock().unwrap() = Some(("hi".into(), "s".into(), String::new()));
        assert!(waiting());
        assert_eq!(take()["text"], "hi");
        assert!(take().is_null(), "taken once");
    }
}
