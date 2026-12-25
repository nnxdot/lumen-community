//! Two notices that are not an engine's alert (NOTIFY.md, "Two more notices"): a phone signed in to her account asks
//! to join her devices (JOIN.md; lane account left it with none), and an agent's sign-in stopped working
//! (AGENTSETUP.md, AGENTS-06; the app says it once in a toast, and this is the notice for when the app is not in
//! front). Both are read from what the shell's connection hears (`account` and `agents` events), the same on a
//! computer and on a phone, and said once each.

use std::collections::{HashMap, HashSet};

use lumen_proto::*;

/// What the shell has heard so far, to say each thing once.
#[derive(Debug, Default)]
pub struct Heard {
    /// Each agent's `signedOutAt` as last heard; `None` until the first list.
    signed_out: Option<HashMap<String, Option<Time>>>,
    /// The joins said already.
    joins: HashSet<String>,
}

impl Heard {
    /// An agents list (the snapshot's or an `agents` event): the agents whose sign-in stopped working since the last
    /// list, as `(id, name)`. The first list is only noted: what stopped before is the app's toast to say.
    pub fn agents(&mut self, list: &[Agent]) -> Vec<(String, String)> {
        let now: HashMap<String, Option<Time>> = list.iter().map(|a| (a.id.clone(), a.signed_out_at)).collect();
        let Some(before) = self.signed_out.replace(now) else { return vec![] };
        list.iter()
            .filter(|a| a.signed_out_at.is_some() && before.get(&a.id).is_some_and(|b| b.is_none() || *b != a.signed_out_at))
            .map(|a| (a.id.clone(), a.name.clone()))
            .collect()
    }

    /// The account as it is now: the joins newly asking that a device here may approve, each once.
    pub fn account(&mut self, a: &AccountState) -> Vec<AccountJoin> {
        let mut new = vec![];
        for j in &a.joins {
            if j.state == AccountJoinState::Asks && self.joins.insert(j.id.clone()) {
                new.push(j.clone());
            }
        }
        // Forget the ones gone, so the list stays small (a join lasts ten minutes).
        let live: HashSet<&String> = a.joins.iter().map(|j| &j.id).collect();
        self.joins.retain(|id| live.contains(id));
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(id: &str, out: Option<Time>) -> Agent {
        let ev: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/protocol/event.agents.json")).unwrap();
        let first = ev.pointer("/data/agents/0").or_else(|| ev.pointer("/agents/0")).cloned().unwrap();
        let mut a: Agent = serde_json::from_value(first).unwrap();
        a.id = id.into();
        a.name = format!("Agent {id}");
        a.signed_out_at = out;
        a
    }

    fn account(joins: &[(&str, &str)]) -> AccountState {
        serde_json::from_value(serde_json::json!({
            "listed": false, "computers": [], "asks": [],
            "joins": joins.iter().map(|(id, st)| serde_json::json!({"id": id, "at": 1, "expiresAt": 2, "state": st})).collect::<Vec<_>>()
        }))
        .unwrap()
    }

    #[test]
    fn a_sign_in_that_stopped_is_said_once_and_not_for_the_first_list() {
        let mut h = Heard::default();
        assert!(h.agents(&[agent("claude", Some(5)), agent("codex", None)]).is_empty());
        assert!(h.agents(&[agent("claude", Some(5)), agent("codex", None)]).is_empty());
        assert_eq!(h.agents(&[agent("claude", Some(5)), agent("codex", Some(9))]), [("codex".to_string(), "Agent codex".to_string())]);
        assert!(h.agents(&[agent("claude", Some(5)), agent("codex", Some(9))]).is_empty());
        // Signed in again, then out again: said again.
        assert!(h.agents(&[agent("codex", None)]).is_empty());
        assert_eq!(h.agents(&[agent("codex", Some(20))]).len(), 1);
    }

    #[test]
    fn a_join_request_is_said_once_and_taken_back_when_it_no_longer_asks() {
        let mut h = Heard::default();
        let a = account(&[("J1", "asks"), ("J2", "elsewhere")]);
        assert_eq!(h.account(&a).iter().map(|j| j.id.as_str()).collect::<Vec<_>>(), ["J1"]);
        assert!(h.account(&a).is_empty());
        let later = account(&[("J1", "ended"), ("J3", "asks")]);
        assert_eq!(h.account(&later).len(), 1);
    }
}
