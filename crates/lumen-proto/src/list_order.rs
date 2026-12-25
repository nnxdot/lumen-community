//! Round 27 (lane lists, Sam's 96: "allow me to drag threads around in inbox and thread view"): her own order of the
//! threads in the Inbox and in Threads, kept with her settings (`Settings.listOrders`), so it survives a restart and
//! every device connected to the computer has the same order, as it has the rest of her settings. `settings.set` with
//! `listOrders` replaces the whole of it; `{}` (or a place left out) is the usual order.
//!
//! ```text
//! listOrders?: { inbox?: ["<thread id>"], threads?: ["<thread id>"] }
//! ```
//!
//! Each place is one list of thread ids in her order; the app shows a thread not in it (a new one) first. A thread
//! another computer of hers has may be in it, so the ids are not checked against this computer's threads; they are
//! trimmed, an id given twice is kept once (its first place), and an empty, too long or many-line id, or more than
//! [`LIST_ORDER_MAX`] in a place, is refused. The app's own rules are the same (app `inbox/order.ts`, `tidyOrders`).

use serde::{Deserialize, Serialize};

use crate::Id;

/// At most this many thread ids in each place.
pub const LIST_ORDER_MAX: usize = 2000;
/// The length of a thread's id, in characters.
pub const LIST_ORDER_ID_MAX: usize = 200;
/// The `features` name of an engine that keeps `listOrders` in the settings.
pub const FEATURE_LIST_ORDER: &str = "list-order";

/// Her order of each place's threads.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ListOrders {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inbox: Vec<Id>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<Id>,
}

fn place(ids: Vec<Id>, name: &str) -> Result<Vec<Id>, String> {
    let mut out: Vec<Id> = Vec::with_capacity(ids.len());
    for id in ids {
        let t = id.trim();
        if t.is_empty() || t.chars().count() > LIST_ORDER_ID_MAX || t.chars().any(char::is_control) {
            return Err(format!("listOrders: a thread id is 1 to {LIST_ORDER_ID_MAX} characters on one line ({name})"));
        }
        if !out.iter().any(|x| x == t) {
            out.push(t.to_string());
        }
    }
    if out.len() > LIST_ORDER_MAX {
        return Err(format!("listOrders: at most {LIST_ORDER_MAX} threads in {name}"));
    }
    Ok(out)
}

impl ListOrders {
    pub fn is_empty(&self) -> bool {
        self.inbox.is_empty() && self.threads.is_empty()
    }

    /// As given, trimmed, each once; an id that can't be one, or too many, is refused.
    pub fn tidy(self) -> Result<ListOrders, String> {
        Ok(ListOrders { inbox: place(self.inbox, "inbox")?, threads: place(self.threads, "threads")? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&str]) -> Vec<Id> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn her_order_is_trimmed_kept_once_and_checked() {
        let o = ListOrders { inbox: ids(&[" t1", "t2", "t1 "]), threads: vec![] };
        assert_eq!(o.tidy().unwrap(), ListOrders { inbox: ids(&["t1", "t2"]), threads: vec![] });
        assert!(ListOrders { inbox: ids(&[""]), threads: vec![] }.tidy().is_err());
        assert!(ListOrders { inbox: vec![], threads: ids(&["a\nb"]) }.tidy().is_err());
        let many = (0..=LIST_ORDER_MAX).map(|i| format!("t{i}")).collect();
        assert!(ListOrders { inbox: vec![], threads: many }.tidy().is_err());
    }

    #[test]
    fn the_usual_order_is_left_out_and_read_back() {
        assert_eq!(serde_json::to_string(&ListOrders::default()).unwrap(), "{}");
        let o: ListOrders = serde_json::from_str(r#"{"threads":["t9","t2"]}"#).unwrap();
        assert_eq!(o.threads, ids(&["t9", "t2"]));
        assert!(o.inbox.is_empty());
    }
}
