//! The set's history and which computers have heard each removal (`docs/JOIN.md`, CONNECT-29 and CONNECT-62).
//!
//! - **History** is the list's own signed statements, newest first, with names as the list knows them.
//! - **Heard**: each computer keeps, beside the list, which removals each computer of the set has said it holds, and
//!   sends the whole map on every link as it starts and whenever it changes (`{"t":"heard","heard":{…}}`). A
//!   computer that hears more than it knew keeps it and sends it on, so the map reaches every computer as the list
//!   does. Only removals the list holds, and computers of the set, are kept.

use std::collections::{BTreeSet, HashMap};

use lumen_proto::*;
use serde_json::Value;
use tokio_tungstenite::tungstenite::Utf8Bytes;

use crate::engine::{Engine, State};

use super::list;

/// The valid removals of the list, by statement id.
fn removals(st: &State) -> BTreeSet<String> {
    st.set
        .statements
        .iter()
        .filter(|s| s.kind == StatementKind::Remove)
        .map(list::statement_id)
        .filter(|id| st.set.view.valid.contains(id))
        .collect()
}

/// This computer holds every removal in its list: says so in its own entry. Whether that changed anything.
pub(crate) fn mine(st: &mut State) -> bool {
    let all = removals(st);
    let me = st.set.me.clone();
    let entry = st.set.heard.entry(me).or_default();
    if *entry == all {
        return false;
    }
    *entry = all;
    true
}

/// Keeps the map to the set's computers and its removals.
fn tidy(st: &mut State) {
    let all = removals(st);
    let computers: Vec<Id> = st.set.view.computers().map(|m| m.member.id.clone()).collect();
    st.set.heard.retain(|k, _| computers.contains(k));
    for v in st.set.heard.values_mut() {
        v.retain(|id| all.contains(id));
    }
}

fn frame(st: &State) -> Utf8Bytes {
    Utf8Bytes::from(serde_json::json!({ "t": "heard", "heard": st.set.heard }).to_string())
}

/// Sends the map on every link but `except`'s (or on one link only).
pub(crate) fn tell(st: &mut State, only: Option<u64>, except: Option<&str>) {
    if !st.set.loaded {
        return;
    }
    let f = frame(st);
    let conns: Vec<u64> = match only {
        Some(c) => vec![c],
        None => st.set.links.iter().filter(|(p, _)| Some(p.as_str()) != except).map(|(_, l)| l.conn).collect(),
    };
    for c in conns {
        st.push_to(c, f.clone());
    }
}

/// After the list changed: this computer's own entry, and the map sent on when it changed.
pub(crate) fn after_merge(st: &mut State) {
    tidy(st);
    if mine(st) {
        tell(st, None, None);
    }
}

/// A link said what it knows (`{"t":"heard"}`). Whether anything was new here.
pub(crate) fn take(engine: &Engine, st: &mut State, v: &Value, from: &str) -> bool {
    let Some(map) = v.get("heard").and_then(Value::as_object) else { return false };
    let all = removals(st);
    let me = st.set.me.clone();
    let mut changed = false;
    for (who, ids) in map {
        if *who == me || !st.set.view.member(who).is_some_and(|m| m.kind == MemberKind::Computer) {
            continue;
        }
        let Some(ids) = ids.as_array() else { continue };
        let entry = st.set.heard.entry(who.clone()).or_default();
        for id in ids.iter().filter_map(Value::as_str).take(list::MAX_STATEMENTS) {
            if all.contains(id) && entry.insert(id.to_string()) {
                changed = true;
            }
        }
    }
    if changed {
        engine.set_save(st);
        tell(st, None, Some(from));
        engine.emit_set(st);
    }
    changed
}

/// `set.history`: every statement, newest first; a removal with which computers have it and which don't yet.
pub(crate) fn history(st: &State) -> SetHistoryReply {
    // Names as the list knows them, the members that were removed included (their add stays in the list).
    let mut names: HashMap<&str, (&str, MemberKind)> = HashMap::new();
    for s in &st.set.statements {
        if s.kind == StatementKind::Add {
            names.entry(s.member.id.as_str()).or_insert((s.member.name.as_str(), s.member.kind));
        }
    }
    let who = |id: &str, fallback: &Member| -> HistoryWho {
        let now = st.set.view.member(id);
        match (now, names.get(id)) {
            (Some(m), _) => HistoryWho { id: id.to_string(), name: m.name.clone(), kind: m.kind },
            (None, Some((n, k))) => HistoryWho { id: id.to_string(), name: n.to_string(), kind: *k },
            (None, None) => HistoryWho { id: id.to_string(), name: fallback.name.clone(), kind: fallback.kind },
        }
    };
    let computers: Vec<Id> = st.set.view.computers().map(|m| m.member.id.clone()).collect();
    let mut entries: Vec<HistoryEntry> = st
        .set
        .statements
        .iter()
        // R20-PQ-IDS: a `pqkey` is not a change she made, and an app before round 20 knows no such line.
        .filter(|s| s.kind != StatementKind::PqKey && st.set.view.valid.contains(&list::statement_id(s)))
        .map(|s| {
            let id = list::statement_id(s);
            let heard = (s.kind == StatementKind::Remove).then(|| {
                let (yes, not_yet): (Vec<Id>, Vec<Id>) = computers
                    .iter()
                    .cloned()
                    .partition(|c| st.set.heard.get(c).is_some_and(|h| h.contains(&id)));
                Heard { yes, not_yet }
            });
            // A rename shows the name it gave; anything else the member as the list knows it now.
            let member = if s.kind == StatementKind::Name {
                HistoryWho { id: s.member.id.clone(), name: s.member.name.clone(), kind: s.member.kind }
            } else {
                who(&s.member.id, &s.member)
            };
            HistoryEntry {
                id,
                at: s.at,
                kind: s.kind,
                member,
                by: who(&s.by, &s.member),
                heard,
            }
        })
        .collect();
    entries.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.id.cmp(&a.id)));
    SetHistoryReply { entries }
}
