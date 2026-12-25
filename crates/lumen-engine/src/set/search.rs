//! REMOTE.md "Search across her computers" (round 9, CONNECT-14): `search` from a local connection or a member device
//! asks every other computer of the set that is linked now, side by side, 3 s each at most, and gives one list. A
//! computer that cannot be asked is searched by its threads' titles in this computer's copy of its shells, and named in
//! `away`. A search over a link covers this computer only. Guests cannot search.

use std::{collections::HashSet, sync::Arc, time::Duration};

use lumen_proto::*;

use super::link;
use crate::engine::{ApiResult, Engine};

/// How long another computer has to answer.
const EACH: Duration = Duration::from_secs(3);

impl Engine {
    pub(crate) async fn search_set(self: &Arc<Self>, conn: u64, p: SearchParams) -> ApiResult<SearchReply> {
        if self.lock().conn_is_guest(conn) {
            return Err(super::unauthorized("Guests cannot search this computer"));
        }
        let local = self.search(p.clone()).await?;
        let words: Vec<String> = p.query.split_whitespace().map(str::to_lowercase).collect();
        // Who to ask, and what this computer has of the ones it cannot.
        let (linked, mut away, mut cached) = {
            let st = self.lock();
            if !st.set.loaded || st.set.peer_conns.contains_key(&conn) || words.is_empty() {
                return Ok(local);
            }
            let mut linked = Vec::new();
            let mut away = Vec::new();
            let mut cached = Vec::new();
            for m in st.set.view.computers() {
                let id = &m.member.id;
                if *id == st.set.me {
                    continue;
                }
                if st.set.links.contains_key(id) {
                    linked.push((id.clone(), m.member.name.clone()));
                    continue;
                }
                away.push(m.member.name.clone());
                if let Some(c) = st.set.peers.get(id) {
                    for s in c.threads.values() {
                        let t = s.title.to_lowercase();
                        if words.iter().all(|w| t.contains(w.as_str())) {
                            cached.push(SearchHit {
                                thread_id: s.id.clone(),
                                entry_id: None,
                                title: s.title.clone(),
                                snippet: s.title.clone(),
                                at: s.updated_at,
                                said_by: None,
                                agent_id: None,
                            });
                        }
                    }
                }
            }
            (linked, away, cached)
        };
        if linked.is_empty() && away.is_empty() {
            return Ok(local);
        }
        let asks = linked.iter().map(|(id, name)| {
            let params = serde_json::to_value(&p).expect("serializes");
            async move {
                let r = tokio::time::timeout(EACH, link::call(self, id, SearchThreads::NAME, params)).await;
                let hits = match r {
                    Ok(Ok(v)) => serde_json::from_value::<SearchReply>(v).ok().map(|r| r.hits),
                    _ => None,
                };
                (name.clone(), hits)
            }
        });
        let mut all = local.hits;
        for (name, hits) in futures_util::future::join_all(asks).await {
            match hits {
                Some(h) => all.extend(h),
                None => away.push(name),
            }
        }
        all.append(&mut cached);
        Ok(SearchReply { hits: merge(all, p.limit as usize), away })
    }
}

/// Title hits first, then hits in what was said, each newest first; a thread's title, or an entry, once.
fn merge(all: Vec<SearchHit>, limit: usize) -> Vec<SearchHit> {
    let (mut titles, mut said): (Vec<SearchHit>, Vec<SearchHit>) = all.into_iter().partition(|h| h.entry_id.is_none());
    titles.sort_by_key(|h| std::cmp::Reverse(h.at));
    said.sort_by_key(|h| std::cmp::Reverse(h.at));
    let mut seen = HashSet::new();
    titles
        .into_iter()
        .chain(said)
        .filter(|h| seen.insert((h.thread_id.clone(), h.entry_id.clone())))
        .take(limit)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(t: &str, e: Option<&str>, at: Time) -> SearchHit {
        SearchHit {
            thread_id: t.into(),
            entry_id: e.map(Into::into),
            title: t.into(),
            snippet: t.into(),
            at,
            said_by: None,
            agent_id: None,
        }
    }

    #[test]
    fn titles_first_then_what_was_said_each_newest_first_once_each() {
        let all = vec![
            hit("a", Some("1"), 5),
            hit("b", None, 1),
            hit("c", None, 9),
            hit("a", Some("2"), 7),
            hit("c", None, 9),
        ];
        let m = merge(all, 10);
        let got: Vec<(&str, Option<&str>)> = m.iter().map(|h| (h.thread_id.as_str(), h.entry_id.as_deref())).collect();
        assert_eq!(got, vec![("c", None), ("b", None), ("a", Some("2")), ("a", Some("1"))]);
        assert_eq!(merge(vec![hit("a", None, 1), hit("b", None, 2)], 1).len(), 1);
    }
}
