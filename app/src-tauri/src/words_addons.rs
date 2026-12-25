//! The words of add-ons on a phone's notices and its share sheet (round 19, lane addons-phone). The shell's words, as
//! `words.rs` and `words_push.rs` are: nothing here is shown by the page.

/// A locked screen's words for an add-on's notice: what kind of thing, and nothing of what it says (ADDONS.md §1.5).
pub const LOCKED: &str = "An add-on has something for you. Unlock to see it.";
/// The notice's subtext: which add-on sent it, and from which computer, so it is never taken for Lumen's own.
pub fn notice(addon: &str, machine: &str) -> String {
    if machine.is_empty() { format!("{addon} · add-on") } else { format!("{addon} · add-on · {machine}") }
}
/// Android's settings list this channel by name, so she can turn every add-on's notices off at once.
pub const CHANNEL_NAME: &str = "From add-ons";
pub const CHANNEL_TEXT: &str = "Notices your add-ons send. Lumen's own notices are under From your computers.";
pub const UNREACHABLE: &str = "The add-on's key could not reach your computer from here. Open Lumen Next to try again.";
pub fn refused(why: &str) -> String {
    let why: String = why.chars().filter(|c| !c.is_control()).take(160).collect();
    if why.trim().is_empty() { "The add-on did not take it.".into() } else { format!("The add-on did not take it: {}", why.trim()) }
}
