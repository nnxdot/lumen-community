//! A project's memory (`docs/MEMORY.md`): its notes, kept in the engine's database by project; what each run is
//! given; and the offers taken out of a reply's end. Nothing here writes into a project's folder.

use std::{path::Path, sync::Arc};

use lumen_proto::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    git,
    util::{new_id, now_ms},
};

/// A project's memory as kept. A project removed from the list keeps its record (its `path` finds it again).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryRec {
    pub project_id: Id,
    pub path: String,
    #[serde(default)]
    pub on: bool,
    /// Kept as rows of their own (`memory_notes`), not in this record's JSON.
    #[serde(default, skip_serializing)]
    pub notes: Vec<MemoryNote>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

impl MemoryRec {
    fn new(project: &Project) -> MemoryRec {
        MemoryRec { project_id: project.id.clone(), path: project.path.clone(), on: false, notes: vec![], origin: None }
    }
}

/// What a session holds, kept with its thread: the block it started with (`None`: it started without one) and the
/// notes it knows now (`None`: it holds no memory).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Held {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub known: Option<Vec<(Id, String)>>,
}

impl Held {
    pub fn is_empty(&self) -> bool {
        self.block.is_none() && self.known.is_none()
    }
}

/// What one run is given (MEMORY.md, "What agents are given").
#[derive(Debug, Clone, Default)]
pub struct Given {
    /// The block the session started with.
    pub block: Option<String>,
    /// The block as it is now, for an agent that starts afresh anyway.
    pub now: Option<String>,
    /// The change carried ahead of this message.
    pub change: Option<String>,
    /// The run's reply may make offers: its session holds memory.
    pub offers: bool,
}

fn internal(e: impl std::fmt::Display) -> ApiError {
    ApiError::new(ErrorCode::Internal, e.to_string())
}

/// The repository files the folder has.
fn repo_files(folder: &Path) -> Vec<String> {
    MEMORY_REPO_FILES.iter().filter(|n| folder.join(n).is_file()).map(|n| n.to_string()).collect()
}

impl State {
    /// The notes a run in this thread should hold now: `None` when it takes no memory.
    pub(crate) fn memory_now(&self, tid: &str) -> Option<(String, Vec<Id>, usize)> {
        let t = self.threads.get(tid)?;
        if t.rec.shell.memory_off {
            return None;
        }
        let pid = t.rec.shell.project_id.as_ref()?;
        let m = self.memories.get(pid).filter(|m| m.on)?;
        Some(memory_block(&m.notes))
    }

    fn note_texts(&self, tid: &str, ids: &[Id]) -> Vec<(Id, String)> {
        let pid = self.threads.get(tid).and_then(|t| t.rec.shell.project_id.clone());
        let Some(m) = pid.and_then(|p| self.memories.get(&p)) else { return vec![] };
        ids.iter().filter_map(|i| m.notes.iter().find(|n| &n.id == i).map(|n| (i.clone(), n.text.clone()))).collect()
    }

    /// Works out what a run that is starting is given, and records it with the thread. `new_session`: the run does
    /// not continue the agent's own session.
    pub(crate) fn memory_for_run(&mut self, tid: &str, new_session: bool) -> Given {
        let now = self.memory_now(tid);
        let now_known = now.as_ref().map(|(_, ids, _)| self.note_texts(tid, ids));
        let Some(t) = self.threads.get_mut(tid) else { return Given::default() };
        let held = &mut t.rec.memory;
        let mut change = None;
        if new_session {
            held.block = now.as_ref().map(|(b, _, _)| b.clone());
            held.known = now_known.clone();
        } else {
            match (&held.known, &now_known) {
                (None, None) => {}
                (None, Some(k)) => {
                    // Turned on again for a session that holds none: given whole.
                    change = now.as_ref().map(|(b, _, _)| b.clone());
                    held.known = Some(k.clone());
                }
                (Some(_), None) => {
                    change = Some(MEMORY_OFF_CHANGE.to_string());
                    held.known = None;
                }
                (Some(before), Some(after)) => {
                    if let Some(c) = memory_change(before, after) {
                        change = Some(if c.len() > MEMORY_BYTES { now.as_ref().expect("now").0.clone() } else { c });
                    }
                    held.known = Some(after.clone());
                }
            }
        }
        let offers = held.known.is_some();
        t.rec.shell.memory_given = held.known.as_ref().map(|k| k.len() as u32);
        t.rec.shell.memory_left = match (&held.known, &now) {
            (Some(_), Some((_, _, left))) => *left as u32,
            _ => 0,
        };
        Given { block: held.block.clone(), now: now.map(|(b, _, _)| b), change, offers }
    }

    pub(crate) fn project_memory(&self, pid: &str) -> Option<ProjectMemory> {
        let p = self.projects.get(pid)?;
        let m = self.memories.get(pid).cloned().unwrap_or_else(|| MemoryRec::new(p));
        let (block, ids, left) = memory_block(&m.notes);
        Some(ProjectMemory {
            project_id: pid.to_string(),
            on: m.on,
            notes: m.notes,
            given: MemoryGiven { notes: ids.len() as u32, bytes: block.len() as u32, left: left as u32 },
            files: repo_files(Path::new(&p.path)),
            origin: m.origin,
        })
    }

    /// Takes the offers out of a reply that has ended, when its session holds memory.
    pub(crate) fn take_reply_offers(&self, tid: &str, entry: &mut AgentEntry) {
        let Some((rest, texts)) = take_offers(&entry.text) else { return };
        let notes: Vec<String> = self
            .threads
            .get(tid)
            .and_then(|t| t.rec.shell.project_id.as_ref())
            .and_then(|p| self.memories.get(p))
            .map(|m| m.notes.iter().map(|n| n.text.trim().to_lowercase()).collect())
            .unwrap_or_default();
        let mut offers: Vec<MemoryOffer> = Vec::new();
        for t in texts {
            let key = t.trim().to_lowercase();
            if notes.contains(&key) || offers.iter().any(|o| o.text.trim().to_lowercase() == key) {
                continue;
            }
            offers.push(MemoryOffer { id: new_id("mo"), text: t, state: OfferState::Offered, note_id: None });
            if offers.len() == MEMORY_OFFERS {
                break;
            }
        }
        entry.text = rest;
        entry.offers = (!offers.is_empty()).then_some(offers);
    }
}

impl Engine {
    /// The `memory` event: what changed, with the switch and what a new session is given now.
    fn memory_emit(&self, st: &mut State, pid: &str, note: Option<MemoryNote>, gone: Option<Id>, order: bool) {
        let Some(m) = st.memories.get(pid) else { return };
        let (block, ids, left) = memory_block(&m.notes);
        let ev = MemoryEvent {
            project_id: pid.to_string(),
            on: m.on,
            given: MemoryGiven { notes: ids.len() as u32, bytes: block.len() as u32, left: left as u32 },
            count: m.notes.len() as u32,
            note,
            gone,
            order: order.then(|| m.notes.iter().map(|n| n.id.clone()).collect()),
        };
        st.emit(Event::Memory(ev));
    }

    /// A new note's place in the store: after every other (memory.order gives places 0 to 199; a new note's comes
    /// from the clock, with the count to break a tie in the same millisecond).
    fn note_place(&self, st: &State, pid: &str) -> i64 {
        now_ms() * 1_000 + st.memories.get(pid).map_or(0, |m| m.notes.len() as i64)
    }

    fn memory_save(&self, st: &State, pid: &str) {
        if let Some(m) = st.memories.get(pid) {
            self.store.put_memory(m);
        }
    }

    /// The project's record, made when it has none.
    fn memory_rec<'a>(st: &'a mut State, pid: &str) -> ApiResult<&'a mut MemoryRec> {
        let p = st.projects.get(pid).ok_or_else(|| ApiError::not_found("no such project"))?.clone();
        Ok(st.memories.entry(pid.to_string()).or_insert_with(|| MemoryRec::new(&p)))
    }

    /// A project added again from a folder that had a memory takes that memory.
    pub(crate) fn memory_adopt(&self, st: &mut State, project: &Project) {
        let old = st
            .memories
            .iter()
            .find(|(k, m)| !st.projects.contains_key(*k) && crate::engine::same_path(&m.path, &project.path))
            .map(|(k, _)| k.clone());
        if let Some(old) = old
            && let Some(mut m) = st.memories.remove(&old)
        {
            self.store.rekey_memory(&old, &project.id);
            m.project_id = project.id.clone();
            m.path = project.path.clone();
            self.store.put_memory(&m);
            st.memories.insert(project.id.clone(), m);
        }
    }

    /// Reads the project's `origin` again (a git run; not under the lock).
    async fn memory_origin(&self, pid: &str) {
        let path = { self.lock().projects.get(pid).map(|p| p.path.clone()) };
        let Some(path) = path else { return };
        let origin = git::run(Path::new(&path), &["config", "--get", "remote.origin.url"])
            .await
            .and_then(|o| normalise_origin(&git::trim_line(&o)));
        let mut st = self.lock();
        if let Some(m) = st.memories.get_mut(pid)
            && m.origin != origin
        {
            m.origin = origin;
            self.memory_save(&st, pid);
        }
    }

    pub(crate) async fn memory_call(self: &Arc<Self>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        fn params<T: serde::de::DeserializeOwned>(v: Value) -> ApiResult<T> {
            serde_json::from_value(v).map_err(|e| ApiError::bad(e.to_string()))
        }
        fn ok<T: Serialize>(v: T) -> ApiResult<Value> {
            Ok(serde_json::to_value(v).expect("reply serializes"))
        }
        Some(match method {
            MemoryGet::NAME => match params::<MemoryGetParams>(p) {
                Ok(p) => {
                    let known = self.lock().memories.contains_key(&p.project_id);
                    if known {
                        self.memory_origin(&p.project_id).await;
                    }
                    let st = self.lock();
                    st.project_memory(&p.project_id)
                        .map(|memory| serde_json::to_value(MemoryReply { memory }).expect("reply"))
                        .ok_or_else(|| ApiError::not_found("no such project"))
                }
                Err(e) => Err(e),
            },
            MemorySet::NAME => match params::<MemorySetParams>(p) {
                Ok(p) => {
                    let r = self.memory_set(&p);
                    if r.is_ok() {
                        self.memory_origin(&p.project_id).await;
                    }
                    r.and_then(|_| {
                        let st = self.lock();
                        ok(MemoryReply { memory: st.project_memory(&p.project_id).expect("project") })
                    })
                }
                Err(e) => Err(e),
            },
            MemoryPut::NAME => params(p).and_then(|p| self.memory_put(p)).and_then(ok),
            MemoryRemove::NAME => params(p).and_then(|p| self.memory_remove(p)).and_then(|_| ok(Empty {})),
            MemoryOrder::NAME => params(p).and_then(|p| self.memory_order(p)).and_then(|_| ok(Empty {})),
            MemoryOfferAnswer::NAME => match params::<MemoryOfferParams>(p) {
                Ok(p) => self.memory_offer(p).await.and_then(ok),
                Err(e) => Err(e),
            },
            _ => return None,
        })
    }

    fn memory_set(&self, p: &MemorySetParams) -> ApiResult<()> {
        let mut st = self.lock();
        let m = Self::memory_rec(&mut st, &p.project_id)?;
        m.on = p.on;
        self.memory_save(&st, &p.project_id);
        self.memory_emit(&mut st, &p.project_id, None, None, false);
        Ok(())
    }

    fn memory_put(&self, p: MemoryPutParams) -> ApiResult<MemoryNoteReply> {
        let text = p.text.as_deref().map(memory_text).transpose().map_err(ApiError::bad)?;
        let mut st = self.lock();
        if !st.projects.contains_key(&p.project_id) {
            return Err(ApiError::not_found("no such project"));
        }
        if let Some(tid) = &p.thread_id {
            let t = st.threads.get(tid).ok_or_else(|| ApiError::not_found("no such thread"))?;
            if t.rec.shell.project_id.as_deref() != Some(p.project_id.as_str()) {
                return Err(ApiError::bad("the thread is not in this project"));
            }
        }
        let now = now_ms();
        let m = Self::memory_rec(&mut st, &p.project_id)?;
        let new = p.id.is_none();
        let note = match &p.id {
            None => {
                let Some(text) = text else { return Err(ApiError::bad("a new note needs text")) };
                if m.notes.len() >= MEMORY_NOTES {
                    return Err(ApiError::conflict("a project's memory holds at most 200 notes"));
                }
                let note = MemoryNote {
                    id: new_id("mn"),
                    text,
                    on: p.on.unwrap_or(true),
                    by: MemoryBy::Person,
                    agent_id: None,
                    thread_id: p.thread_id.clone(),
                    at: now,
                    changed_at: None,
                };
                m.notes.push(note.clone());
                note
            }
            Some(id) => {
                let n = m.notes.iter_mut().find(|n| &n.id == id).ok_or_else(|| ApiError::not_found("no such note"))?;
                if let Some(t) = text
                    && t != n.text
                {
                    n.text = t;
                    n.changed_at = Some(now);
                }
                if let Some(on) = p.on {
                    n.on = on;
                }
                n.clone()
            }
        };
        self.memory_save(&st, &p.project_id);
        let place = new.then(|| self.note_place(&st, &p.project_id));
        self.store.put_memory_note(&p.project_id, place, &note);
        self.memory_emit(&mut st, &p.project_id, Some(note.clone()), None, false);
        Ok(MemoryNoteReply { note })
    }

    fn memory_remove(&self, p: MemoryRemoveParams) -> ApiResult<()> {
        let mut st = self.lock();
        let m = Self::memory_rec(&mut st, &p.project_id)?;
        let before = m.notes.len();
        m.notes.retain(|n| n.id != p.id);
        if m.notes.len() == before {
            return Err(ApiError::not_found("no such note"));
        }
        self.store.delete_memory_note(&p.project_id, &p.id);
        self.memory_emit(&mut st, &p.project_id, None, Some(p.id.clone()), false);
        Ok(())
    }

    fn memory_order(&self, p: MemoryOrderParams) -> ApiResult<()> {
        let mut st = self.lock();
        let m = Self::memory_rec(&mut st, &p.project_id)?;
        let mut seen = std::collections::HashSet::new();
        if p.ids.len() != m.notes.len()
            || !p.ids.iter().all(|i| seen.insert(i.as_str()) && m.notes.iter().any(|n| &n.id == i))
        {
            return Err(ApiError::bad("ids must name every note once"));
        }
        let mut notes = std::mem::take(&mut m.notes);
        m.notes = p
            .ids
            .iter()
            .map(|i| {
                let at = notes.iter().position(|n| &n.id == i).expect("checked");
                notes.swap_remove(at)
            })
            .collect();
        self.store.order_memory_notes(&p.project_id, p.ids.clone());
        self.memory_emit(&mut st, &p.project_id, None, None, true);
        Ok(())
    }

    async fn memory_offer(&self, p: MemoryOfferParams) -> ApiResult<MemoryOfferReply> {
        let text = p.text.as_deref().map(memory_text).transpose().map_err(ApiError::bad)?;
        // One answer at a time, so that two answers to the same offer cannot both pass.
        let _one = self.offer_lock.lock().await;
        let pid = {
            let mut st = self.lock();
            let t = st.thread(&p.thread_id)?;
            if t.run.as_ref().is_some_and(|r| r.entry.id == p.entry_id) {
                return Err(ApiError::conflict("the reply is still being written"));
            }
            t.rec.shell.project_id.clone()
        };
        let Some(Entry::Agent(mut entry)) = self.store.entry(&p.thread_id, &p.entry_id).await.map_err(internal)? else {
            return Err(ApiError::not_found("no such reply"));
        };
        let offer = entry
            .offers
            .as_mut()
            .and_then(|o| o.iter_mut().find(|o| o.id == p.offer_id))
            .ok_or_else(|| ApiError::not_found("no such offer"))?;
        if offer.state != OfferState::Offered {
            return Err(ApiError::conflict("the offer was answered already"));
        }
        let mut st = self.lock();
        let mut note = None;
        if p.save {
            let pid = pid
                .filter(|p| st.projects.contains_key(p))
                .ok_or_else(|| ApiError::conflict("the thread has no project to remember it in"))?;
            let text = match text {
                Some(t) => t,
                None => memory_text(&offer.text).map_err(ApiError::bad)?,
            };
            let m = Self::memory_rec(&mut st, &pid)?;
            if m.notes.len() >= MEMORY_NOTES {
                return Err(ApiError::conflict("a project's memory holds at most 200 notes"));
            }
            let n = MemoryNote {
                id: new_id("mn"),
                text,
                on: true,
                by: MemoryBy::Agent,
                agent_id: Some(entry.agent_id.clone()),
                thread_id: Some(p.thread_id.clone()),
                at: now_ms(),
                changed_at: None,
            };
            m.notes.push(n.clone());
            offer.state = OfferState::Saved;
            offer.note_id = Some(n.id.clone());
            self.memory_save(&st, &pid);
            let place = self.note_place(&st, &pid);
            self.store.put_memory_note(&pid, Some(place), &n);
            self.memory_emit(&mut st, &pid, Some(n.clone()), None, false);
            note = Some(n);
        } else {
            offer.state = OfferState::Dismissed;
        }
        let entry = Entry::Agent(entry);
        self.store.put_entry(&p.thread_id, 0, &entry);
        st.emit(Event::Entry(EntryEvent { thread_id: p.thread_id.clone(), entry }));
        Ok(MemoryOfferReply { note })
    }
}
