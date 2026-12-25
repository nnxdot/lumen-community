//! The words of round 9's lane push: a notice's keys, what a key's answer says, the notices for a phone asking to join
//! and for an agent's sign-in that stopped, and Stay connected's own notice. Plain words, whole sentences
//! (UI-RULES.md section 12), as `words.rs`.

#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use lumen_proto::Alert;

pub const REPLY: &str = "Reply";
pub const STOP: &str = "Stop";
pub const DONE: &str = "Mark done";
pub const OPEN: &str = "Open";
/// Reply's box: its placeholder and its send key.
pub const REPLY_HINT: &str = "Tell the agent what's next";
pub const SEND: &str = "Send";

#[cfg_attr(mobile, allow(dead_code))]
/// A request's notice where Allow stands beside it on a computer: the body is what it allows, then the thread, so a
/// banner's first line is the whole command (`answer::DESKTOP_MOST`).
pub fn allow_body(a: &Alert, what: &str) -> String {
    format!("{what}\n{}", crate::words::title(&a.title))
}

/// What a notice says after a key did not go through, in place of its own words.
pub const CHANGED: &str = "The request changed before your answer reached the computer. Nothing was allowed. Open Lumen Next to see it.";
pub const UNREACHABLE: &str = "Open Lumen Next to answer. The computer could not be reached from here.";
pub fn refused(why: &str) -> String {
    let why = why.trim().trim_end_matches('.');
    if why.is_empty() { "The computer did not take it. Open Lumen Next to see why.".into() } else { format!("The computer did not take it: {why}.") }
}

/// A phone signed in to her account asks to join her devices (JOIN.md). Fixed words: the phone's name is a claim
/// until its digits are checked, and a stolen sign-in can ask too.
pub const JOIN_TITLE: &str = "A phone asks to join your devices";
pub const JOIN_BODY: &str = "A phone signed in to your account asks to join. Approve it only if it is yours and you can see it.";

/// An agent's sign-in stopped working (AGENTSETUP.md, AGENTS-06).
pub fn signed_out_title(agent: &str, machine: Option<&str>) -> String {
    match machine.map(str::trim).filter(|m| !m.is_empty()) {
        Some(m) => format!("{agent}'s sign-in ended on {m}"),
        None => format!("{agent}'s sign-in ended"),
    }
}
pub const SIGNED_OUT_BODY: &str = "Its replies will fail until it is signed in again. Open Settings, Agents to sign in.";
/// As a locked screen shows it: no agent's name.
pub const SIGNED_OUT_LOCKED: &str = "An agent's sign-in ended. Unlock to see it.";
pub const JOIN_LOCKED: &str = "A phone asks to join your devices. Unlock to see it.";

/// Stay connected's own notice on Android (one quiet line, while it holds the connection).
pub const STAY_TITLE: &str = "Staying connected";
pub fn stay_line(machine: &str, how: &str) -> String {
    let m = if machine.trim().is_empty() { "Your computer" } else { machine.trim() };
    match how {
        "network" => format!("{m} · on the same network"),
        "tailscale" => format!("{m} · over Tailscale"),
        "relay" => format!("{m} · through the relay"),
        "unreachable" => format!("{m} · can't be reached now"),
        _ => format!("{m} · connecting…"),
    }
}
/// Android's names for the notices' channels, in the system's settings.
pub const STAY_CHANNEL: &str = "Staying connected";
pub const STAY_CHANNEL_TEXT: &str = "The one quiet notice that shows while Lumen Next holds the connection to your computer.";

/// Android's channel for the notices of what needs her (the same as a push's, `push.rs`).
pub const PUSH_CHANNEL: &str = "From your computers";
pub const PUSH_CHANNEL_TEXT: &str = "When an agent needs you and Lumen Next is closed.";
