//! r23-inbox (Sam's polish 6, "Titles in plain words"): after its first reply a new thread is given a short title in
//! sentence case ("can u make opus 5.5 say hi" reads "Make Opus 5.5 say hi"). What she typed stays as its first
//! message, and a title she set by hand is never changed (`ThreadRecord::title_by_hand`).
//!
//! How: none of the agents Lumen runs gives a session a title through what Lumen reads of it (their documented
//! output carries the reply, its steps and its usage, never a name), so Lumen asks. Once per thread, after its first
//! reply that ends well, one small request goes to the thread's own agent, on the cheapest model its list names
//! ([`cheapest`]; its own default where none reads as small), in a session of its own, at Plan, with no tools of
//! Lumen's, no memory and nothing of the thread but her first message and the start of the reply (at most
//! [`ASKED_CHARS`] and [`REPLY_CHARS`]). It runs as a side thread of kind `name` that no device is told of (no `side`
//! event, not in `side.list`) and is removed when it has answered. Its answer is cleaned ([`clean`]) and taken only
//! while the title is still not set by hand; a failure or a stop leaves the title as it was.
//!
//! The setting is the computer's: `settings.nameThreads`, "Name new threads" in Settings → General (absent: on).
//! Threads made before this engine are never named (`name_due` is set when a thread is made). A bot's thread, a
//! side thread and a thread on another computer of the set are never named here.

use std::sync::Arc;

use lumen_proto::*;

use crate::{
    agents::RunOutcome,
    engine::{Engine, State},
    util::{cap_chars, title_from},
};

/// What the namer's agent is told when it asks to do anything: it runs nothing.
pub(crate) const DECLINED: &str =
    "Lumen declined this: naming a thread runs nothing and reads nothing. Answer with the title alone.";
/// The most of her first message the request carries.
pub const ASKED_CHARS: usize = 1_200;
/// The most of the reply's start it carries.
pub const REPLY_CHARS: usize = 800;
/// Its first line, which the fake agent knows it by.
pub const NAME_ASK: &str = "Name this conversation for a list of conversations.";

/// The request: what she asked and how the reply began, and how the title is to read.
pub fn prompt(asked: &str, reply: &str) -> String {
    format!(
        "{NAME_ASK} Give it a title of two to six words in sentence case, in the language the person wrote in: \
         plain words, what the conversation is about, no quotation marks, no full stop at the end, no emoji. \
         Answer with the title alone and do nothing else.\n\nThe person wrote:\n{}\n\nThe reply began:\n{}",
        cap_chars(asked.trim(), ASKED_CHARS),
        cap_chars(reply.trim(), REPLY_CHARS),
    )
}

/// The title from the namer's answer: its first line that has words, without quotation marks, a "Title:" before it,
/// Markdown around it or a full stop after it, its first letter upper case, at most 60 characters. None when nothing
/// is left, or when the answer reads as more than a title (a long line, or one that ends in a question).
pub fn clean(answer: &str) -> Option<String> {
    let line = answer.lines().map(str::trim).find(|l| !l.is_empty())?;
    if line.chars().count() > 90 || line.ends_with('?') {
        return None;
    }
    let mut t = line.trim_start_matches(['#', '>', '-', '*', ' ']).trim();
    for p in ["title:", "Title:", "TITLE:"] {
        if let Some(rest) = t.strip_prefix(p) {
            t = rest.trim();
        }
    }
    let t = t.trim_matches(|c: char| {
        matches!(c, '"' | '\'' | '`' | '*' | '_' | '\u{201c}' | '\u{201d}' | '\u{2018}' | '\u{2019}')
    });
    let t = t.trim().trim_end_matches(['.', '!', ':', ';', ',']).trim();
    if t.is_empty() {
        return None;
    }
    let mut cs = t.chars();
    let first = cs.next()?;
    let t: String = first.to_uppercase().chain(cs).collect();
    let t = title_from(&t);
    (!t.is_empty()).then_some(t)
}

/// The cheapest model an agent's list names, by its id and name: one that reads as small (Haiku, mini, nano, Flash,
/// lite, fast, small), the first such in its list. None where none does: the agent's own default.
pub fn cheapest(models: &[Model]) -> Option<String> {
    const SMALL: [&str; 7] = ["haiku", "mini", "nano", "flash", "lite", "fast", "small"];
    models
        .iter()
        .find(|m| {
            let s = format!("{} {}", m.id, m.name).to_lowercase();
            SMALL.iter().any(|w| s.split(|c: char| !c.is_alphanumeric()).any(|p| p == *w))
        })
        .map(|m| m.id.clone())
}

impl Engine {
    /// At a turn's end (`run.rs` `finish`), before its entry is kept. For the namer: its answer names its thread,
    /// and it goes. For a thread due to be named whose turn ended well: the request goes, once.
    pub(crate) fn naming_after(self: &Arc<Self>, st: &mut State, tid: &str, entry: &Entry, outcome: &RunOutcome) {
        // R24-PETS.md: a pet drawing's answer goes out as `pet.drawn` (pets.rs); nothing else here is for it.
        if self.pet_after(st, tid, entry, outcome) {
            return;
        }
        let Some(t) = st.threads.get(tid) else { return };
        let text = match entry {
            Entry::Agent(a) => a.text.clone(),
            _ => return,
        };
        if let Some(of) = t.rec.shell.side_of.clone() {
            if of.kind != SideKind::Name {
                return;
            }
            let title = (*outcome == RunOutcome::Done).then(|| clean(&text)).flatten();
            if let Some(title) = title
                && let Some(o) = st.threads.get_mut(&of.thread_id)
                && !o.rec.title_by_hand
                && o.rec.shell.title != title
            {
                o.rec.shell.title = title;
                st.emit_shell(&self.store, &of.thread_id, true);
            }
            // It goes once its run has wound down (side_remove stops it, which waits on this lock).
            let (engine, id) = (self.clone(), tid.to_string());
            tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                let _ = engine.side_remove(&id);
            });
            return;
        }
        if !t.rec.name_due || *outcome != RunOutcome::Done || text.trim().is_empty() {
            return;
        }
        let agent_id = t.rec.shell.agent_id.clone();
        // A Harness model also chooses the provider and billing endpoint. A
        // local conversation must never silently get a cloud-generated title.
        let harness_model = (agent_id == "harness").then(|| t.rec.shell.model.clone());
        let asked = t.rec.last_text.clone().unwrap_or_else(|| t.rec.shell.title.clone());
        if let Some(t) = st.threads.get_mut(tid) {
            t.rec.name_due = false;
        }
        if !self.naming_on || st.settings.name_threads == Some(false) || t_is_bot(st, &agent_id) {
            return;
        }
        let selected=st.settings.utility_models.get(&agent_id).cloned();
        if let Some(local)=selected.as_deref().and_then(|m|m.strip_prefix(crate::utility::LOCAL)) {
            let (engine,id,local)=(self.clone(),tid.to_string(),local.to_string());
            tokio::spawn(async move {
                let Ok(answer)=crate::utility::generate(&local,&prompt(&asked,&text)).await else {return};
                let Some(title)=clean(&answer) else{return};
                let mut st=engine.lock();
                if st.settings.name_threads==Some(false) || st.settings.utility_models.get(&agent_id)!=selected.as_ref(){return}
                if let Some(t)=st.threads.get_mut(&id) && !t.rec.title_by_hand && t.rec.shell.title!=title {
                    t.rec.shell.title=title;
                    st.emit_shell(&engine.store,&id,true);
                }
            });
            return;
        }
        let model = if let Some(current) = harness_model {
            let Some(model) = selected.or(current) else { return };
            Some(model)
        } else {
            selected.or_else(|| st.agents.iter().find(|a| a.id == agent_id).and_then(|a| cheapest(&a.models)))
        };
        let Ok(id) = self.make_side(st, tid, SideKind::Name, None, Some((agent_id, model)), Access::Plan) else {
            return;
        };
        if let Some(s) = st.threads.get_mut(&id) {
            // The agent's own effort, not the thread's: it is a small request.
            s.rec.shell.effort = None;
        }
        self.start_run(st, &id, prompt(&asked, &text), false);
    }
}

fn t_is_bot(st: &State, agent_id: &str) -> bool {
    st.agents.iter().any(|a| a.id == agent_id && a.bot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_cleaned_to_a_title() {
        assert_eq!(clean("Make Opus 5.5 say hi").as_deref(), Some("Make Opus 5.5 say hi"));
        assert_eq!(clean("\"make Opus 5.5 say hi.\"\n").as_deref(), Some("Make Opus 5.5 say hi"));
        assert_eq!(clean("\n\nTitle: **Doom inside a Lumen thread**").as_deref(), Some("Doom inside a Lumen thread"));
        assert_eq!(clean("# Is this app safe").as_deref(), Some("Is this app safe"));
        assert_eq!(clean("\u{201c}Fix relay retry backoff\u{201d}").as_deref(), Some("Fix relay retry backoff"));
        assert_eq!(clean("   "), None);
        assert_eq!(clean("\"\""), None);
        // More than a title: a question back, or a paragraph.
        assert_eq!(clean("Which conversation do you mean?"), None);
        assert_eq!(clean(&"word ".repeat(30)), None);
        // Never past 60 characters.
        assert!(clean(&"abcdefghij ".repeat(8)).unwrap().chars().count() <= 60);
    }

    #[test]
    fn the_cheapest_model_reads_as_small() {
        let m = |id: &str, name: &str| Model {
            fast_tier: None,
            id: id.into(),
            name: name.into(),
            provider: None,
            efforts: None,
            paid: None,
        };
        assert_eq!(
            cheapest(&[m("opus", "Opus 5.5"), m("sonnet", "Sonnet 5.5"), m("haiku", "Haiku 5.5")]).as_deref(),
            Some("haiku")
        );
        assert_eq!(cheapest(&[m("gpt-6", "GPT-6"), m("gpt-6-mini", "GPT-6 mini")]).as_deref(), Some("gpt-6-mini"));
        assert_eq!(
            cheapest(&[m("gemini-4-pro", "Gemini 4 Pro"), m("gemini-4-flash", "Gemini 4 Flash")]).as_deref(),
            Some("gemini-4-flash")
        );
        assert_eq!(cheapest(&[m("opus", "Opus 5.5")]), None);
        // "minimal" or "Gemini" are not "mini".
        assert_eq!(cheapest(&[m("gemini-4-pro", "Gemini 4 Pro"), m("minimal", "Minimal")]), None);
    }

    #[test]
    fn the_request_carries_her_message_and_the_replys_start() {
        let p = prompt("can u make opus 5.5 say hi", &"Done. ".repeat(400));
        assert!(p.starts_with(NAME_ASK));
        assert!(p.contains("The person wrote:\ncan u make opus 5.5 say hi"));
        assert!(p.len() < ASKED_CHARS + REPLY_CHARS + 600, "{}", p.len());
    }
}
