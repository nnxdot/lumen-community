//! Round 9, lane voice (BOTS.md, "Talking with a bot out loud"): a call with a bot. The app hears her and speaks the
//! bot's answers on the device; the engine only learns which messages were said out loud (`bot.say`, so the job
//! answers in short spoken sentences) and, when she hangs up, writes one `call` line in the bot's chat
//! (`bot.call`). What was said stays in the conversation as its ordinary entries, from `since` to that line.

use std::sync::Arc;

use lumen_proto::*;

use crate::{
    engine::{ApiError, ApiResult, Engine},
    util::now_ms,
};

/// The longest call a line is written for, and how far ahead of the engine's clock a device's may be.
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const SKEW_MS: i64 = 2 * 60 * 1000;
/// The most one turn said out loud may hold.
const SAID_MAX: usize = 4_000;

/// What a job said out loud is told, inside its brief.
pub(super) const SPOKEN: &str = "\nThe person is talking with you out loud, in a call: what you write is read aloud \
on their device. Answer in a few short spoken sentences, plain words only: no lists, tables, headings, code blocks, \
links or emoji. Name a thread by its title. If something needs their approval, say so in one sentence; they approve \
it with a tap, never by voice.\n";

/// The block given to a job said out loud: the brief with `SPOKEN` before its end.
pub(super) fn spoken(mut block: String) -> String {
    let at = block.rfind("</lumen-bot>").unwrap_or(block.len());
    block.insert_str(at, SPOKEN);
    block
}

/// A call's length as the line says it: "0:42", "12:05", "1:02:09".
pub(super) fn length(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

impl Engine {
    /// `bot.say`: what she said out loud, as `bot.send` with no attachments, and its job told it is read aloud.
    pub(crate) fn bot_say(self: &Arc<Self>, p: BotSayParams) -> ApiResult<BotSendReply> {
        if p.text.trim().is_empty() {
            return Err(ApiError::bad("the message is empty"));
        }
        if p.text.chars().count() > SAID_MAX {
            return Err(ApiError::bad("what was said is at most 4,000 characters"));
        }
        let mut st = self.lock();
        if st.bots.rec(&p.id).is_none() {
            return Err(ApiError::not_found("no such bot"));
        }
        let said = p.text.clone();
        let how = super::Start { via: None, aside: None, count: true, retry: false, quick_ok: true, voice: true };
        Ok(match self.start_job_with(&mut st, &p.id, p.text, vec![], BotJobKind::Chat, said, None, None, how) {
            Ok(()) => BotSendReply { started: true, refused: None },
            Err(r) => BotSendReply { started: false, refused: Some(r) },
        })
    }

    /// `bot.call`: she hung up. One `call` line in the bot's current conversation, with when it began and how long.
    pub(crate) fn bot_call(&self, p: BotCallParams) -> ApiResult<()> {
        let now = now_ms();
        if p.since > now + SKEW_MS || p.since < now - DAY_MS {
            return Err(ApiError::bad("a call began within the last day"));
        }
        let mut st = self.lock();
        if st.bots.rec(&p.id).is_none() {
            return Err(ApiError::not_found("no such bot"));
        }
        let seconds = ((now - p.since).max(0) / 1000) as u32;
        let note = BotNote { kind: BotNoteKind::Call, since: Some(p.since.min(now)), seconds: Some(seconds), ..super::note(&p.id) };
        self.bot_line(&mut st, &p.id, note);
        let words = format!("Call, {}", length(seconds));
        self.bot_journal(&mut st, &p.id, format!("talked with the person out loud: {words}"));
        self.bot_last(&mut st, &p.id, &words, BotLastBy::Line);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_calls_length_reads_as_a_clock() {
        assert_eq!(length(0), "0:00");
        assert_eq!(length(42), "0:42");
        assert_eq!(length(725), "12:05");
        assert_eq!(length(3729), "1:02:09");
    }

    #[test]
    fn the_spoken_words_go_inside_the_block() {
        let b = spoken("<lumen-bot>\nYou are Lumi.\n</lumen-bot>".into());
        assert!(b.ends_with(&format!("{SPOKEN}</lumen-bot>")));
        assert!(b.starts_with("<lumen-bot>\nYou are Lumi.\n"));
    }
}
