//! r17-terms: comments in a thread (SET.md, "A guest"). An agent's plan is its owner's alone (Antigravity's terms,
//! 6(c), and every other agent's personal plan), so a guest watches the owner's threads and writes comments instead of
//! sending to the agent. A comment is a `comment` notice: no briefing (`fork::briefing` reads only messages and
//! replies), no tool and no turn reads it, so it never reaches an agent. The owner reads it and may send its words on
//! themselves.

use lumen_proto::*;
use serde_json::Value;

use crate::{
    engine::{ApiError, ApiResult, Engine},
    util::{new_id, now_ms},
};

/// `EngineInfo.features`: `thread.comment`, and `Snapshot.guest` for a guest's connection.
pub const FEATURE: &str = "comments";
/// The most characters a comment holds.
pub const MOST: usize = 4000;

/// How a guest's refusal names whose agents they are.
pub fn owner_words(machine: &str) -> String {
    format!("the owner of {machine}")
}

/// What a guest is told when it tries to reach an agent.
pub fn refusal_words(machine: &str) -> String {
    let owner = owner_words(machine);
    format!("Only {owner} can send to agents here: their plans are theirs. You can watch and comment.")
}

impl Engine {
    /// `thread.comment`: a comment at the end of the thread, from this connection's device. A guest's is news to the
    /// owner: the thread is marked unread.
    pub(crate) fn thread_comment(&self, conn: u64, p: ThreadCommentParams) -> ApiResult<Value> {
        let text = p.text.trim();
        if text.is_empty() {
            return Err(ApiError::bad("a comment needs words"));
        }
        if text.chars().count() > MOST {
            return Err(ApiError::bad("a comment is at most 4,000 characters"));
        }
        let mut st = self.lock();
        let guest = st.guest_in_thread(conn, &p.id)?;
        st.thread(&p.id)?;
        let from = st
            .conns
            .get(&conn)
            .and_then(|c| c.device.clone())
            .and_then(|d| st.devices.get(&d).map(|x| x.name.clone()));
        let mut n = NoticeEntry::new(new_id("e"), now_ms(), Notice::Comment);
        n.comment = Some(CommentNote { text: text.to_string(), from, guest });
        st.add_entry(&p.id, Entry::Notice(n));
        if guest && let Some(t) = st.threads.get_mut(&p.id) {
            t.rec.shell.unread = true;
        }
        st.emit_shell(&self.store, &p.id, true);
        Ok(serde_json::json!({}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_refusal_names_the_owner() {
        assert_eq!(
            refusal_words("Sam's Mac"),
            "Only the owner of Sam's Mac can send to agents here: their plans are theirs. You can watch and comment."
        );
    }
}
