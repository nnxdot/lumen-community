//! Optional thread model for a single ordered UI connection. The engine protocol stays
//! unchanged. UI frames carry a small edit referencing the original payload, so other
//! listeners (voice, notifications, etc.) can still consume the unmodified event.
//! All positions count back from the newest row. Prepending a page or trimming the
//! cache therefore doesn't invalidate edits in flight.
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use lumen_proto::{Entry, Event, ReplyFrame, Step};
use serde_json::{Value, json};

const LIVE_ROWS: usize = 96;
const OUTPUT: usize = 200;
const MAX_THREADS: usize = 32;

// Distinct even when a phone replaces its entire connection.
fn revision() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

enum Request {
    Open(String),
    Close(String),
    Page(String, String),
}

/// Only tags and IDs cross from request submission to the ordered receiver.
#[derive(Default)]
pub struct Requests(Mutex<HashMap<u64, Request>>);

impl Requests {
    pub fn track(&self, tag: u64, method: &str, params: &Value) {
        let Some(id) = params.get("id").and_then(Value::as_str) else { return };
        let req = match method {
            "thread.open" => Request::Open(id.into()),
            "thread.close" => Request::Close(id.into()),
            "thread.entries" => {
                let Some(before) = params.get("before").and_then(Value::as_str) else { return };
                Request::Page(id.into(), before.into())
            }
            _ => return,
        };
        let mut map = self.0.lock().unwrap();
        if map.len() >= 512 {
            map.clear();
        }
        map.insert(tag, req);
    }

    pub fn clear(&self) {
        self.0.lock().unwrap().clear();
    }

    pub fn cancel(&self, tag: u64) {
        self.0.lock().unwrap().remove(&tag);
    }
}

pub struct Threads {
    legacy: bool,
    views: HashMap<String, View>,
}

#[derive(Default)]
struct View {
    rev: u64,
    // IDs for the entire paged history, bodies only for the live tail.
    ids: VecDeque<String>,
    pos: HashMap<String, i64>,
    base: i64,
    live: HashMap<String, Row>,
    pending: Vec<Value>,
    queue: Value,
    commands: Value,
    more: bool,
}

struct Row {
    body: Value,
    steps: HashMap<String, usize>,
    units: usize,
    // Whole replies already contain typed steps. Keep them in that form until
    // an incremental update actually needs field-by-field JSON merging.
    snapshot: Option<Vec<Step>>,
}

fn id(v: &Value) -> Option<&str> {
    v.get("id")?.as_str()
}

impl Row {
    fn new(body: Value) -> Self {
        let mut steps = HashMap::new();
        if let Some(list) = body["steps"].as_array() {
            for (i, step) in list.iter().enumerate() {
                if let Some(key) = id(step) {
                    steps.entry(key.to_owned()).or_insert(i);
                }
            }
        }
        let units = body["text"].as_str().unwrap_or_default().encode_utf16().count();
        Self { body, steps, units, snapshot: None }
    }

    fn materialize(&mut self) {
        if let Some(list) = self.snapshot.take() {
            self.body["steps"] = json!(list);
        }
    }

    fn replace_reply(&mut self, body: Value, steps: Vec<Step>) -> Value {
        // The first transition from partial updates needs a JSON comparison.
        // Subsequent snapshots compare Step directly, including optional fields.
        let old = self.body["steps"].as_array();
        let len = self.snapshot.as_ref().map(Vec::len).or_else(|| old.map(Vec::len));
        let prefix = len.is_some_and(|n| {
            n <= steps.len()
                && (0..n).all(|i| {
                    let key = match &self.snapshot {
                        Some(prev) => Some(prev[i].id.as_str()),
                        None => old.and_then(|v| id(&v[i])),
                    };
                    key == Some(&steps[i].id)
                })
        });
        let changed = if prefix {
            let n = len.unwrap();
            for (i, step) in steps.iter().enumerate().skip(n) {
                self.steps.entry(step.id.clone()).or_insert(i);
            }
            Some(
                steps
                    .iter()
                    .enumerate()
                    .filter_map(|(i, step)| {
                        let same = match &self.snapshot {
                            Some(prev) => prev.get(i) == Some(step),
                            None => old.and_then(|v| v.get(i)).is_some_and(|v| *v == json!(step)),
                        };
                        (!same).then_some(i)
                    })
                    .collect::<Vec<_>>(),
            )
        } else {
            self.steps.clear();
            for (i, step) in steps.iter().enumerate() {
                self.steps.entry(step.id.clone()).or_insert(i);
            }
            None
        };
        let edit = entry_changes(&self.body, &body, changed);
        if self.body["text"] != body["text"] {
            self.units = body["text"].as_str().unwrap_or_default().encode_utf16().count();
        }
        self.body = body;
        self.snapshot = Some(steps);
        edit
    }

    fn agent(&self) -> bool {
        self.body["type"] == "agent"
    }
}

impl View {
    fn back(&self, id: &str) -> Option<usize> {
        let i = (*self.pos.get(id)? - self.base) as usize;
        self.ids.len().checked_sub(i + 1)
    }

    fn push(&mut self, key: &str, entry: Option<Value>) {
        self.pos.insert(key.into(), self.base + self.ids.len() as i64);
        self.ids.push_back(key.into());
        if self.ids.len() > LIVE_ROWS {
            self.live.remove(&self.ids[self.ids.len() - LIVE_ROWS - 1]);
        }
        if let Some(body) = entry {
            self.live.insert(key.into(), Row::new(body));
        }
    }

    fn compact(&mut self) {
        self.ids.drain(..self.ids.len().saturating_sub(LIVE_ROWS));
        self.pos = self.ids.iter().cloned().enumerate().map(|(i, k)| (k, i as i64)).collect();
        self.base = 0;
        self.live.clear();
        self.pending.clear();
        self.queue = Value::Null;
        self.commands = Value::Null;
    }

    fn stamp(&mut self, mut edit: Value) -> Value {
        edit["from"] = self.rev.into();
        self.rev = revision();
        edit["rev"] = self.rev.into();
        edit
    }

    fn open(&mut self, detail: &Value) -> Option<Value> {
        let entries = detail["entries"].as_array()?;
        let mut reuse = Vec::new();
        let overlap = entries.first().and_then(id).and_then(|k| self.back(k));
        if let Some(back) = overlap {
            for entry in entries {
                reuse.push(self.back(id(entry)?).filter(|n| *n <= back));
            }
        }
        let keep = overlap.map_or(0, |back| self.ids.len() - 1 - back);
        while self.ids.len() > keep {
            let key = self.ids.pop_back()?;
            self.pos.remove(&key);
            self.live.remove(&key);
        }
        for (i, entry) in entries.iter().enumerate() {
            let key = id(entry)?;
            if self.pos.contains_key(key) {
                return None;
            }
            self.push(key, (entries.len() - i <= LIVE_ROWS).then(|| entry.clone()));
        }
        self.pending = detail["pending"].as_array()?.clone();
        self.queue = detail["queue"].clone();
        self.commands = detail["commands"].clone();
        self.more = keep > 0 || detail["more"] == true;
        Some(self.stamp(json!({"reuse":reuse,"count":entries.len()})))
    }

    fn page(&mut self, before: &str, page: &Value) -> Option<Value> {
        if self.ids.front()?.as_str() != before {
            return None;
        }
        let mut take = Vec::new();
        for (i, entry) in page["entries"].as_array()?.iter().enumerate().rev() {
            let key = id(entry)?;
            if self.pos.contains_key(key) {
                continue;
            }
            self.base -= 1;
            self.pos.insert(key.into(), self.base);
            self.ids.push_front(key.into());
            if self.ids.len() <= LIVE_ROWS {
                self.live.insert(key.into(), Row::new(entry.clone()));
            }
            take.push(i);
        }
        take.reverse();
        self.more = page["more"] == true;
        Some(self.stamp(json!({"take":take,"more":self.more})))
    }

    fn update(&mut self, event: &mut Event) -> Option<Value> {
        let edit = match event {
            Event::Entry(e) => {
                if let Some(back) = self.back(e.entry.id()?) {
                    let row = self.live.get_mut(e.entry.id()?)?;
                    let changed = if let Entry::Agent(agent) = &mut e.entry {
                        let steps = std::mem::take(&mut agent.steps);
                        row.replace_reply(serde_json::to_value(&e.entry).ok()?, steps)
                    } else {
                        let body = serde_json::to_value(&e.entry).ok()?;
                        let changed = entry_changes(&row.body, &body, None);
                        *row = Row::new(body);
                        changed
                    };
                    json!({"back":back,"changed":changed})
                } else {
                    self.push(e.entry.id()?, Some(serde_json::to_value(&e.entry).ok()?));
                    json!({"insert":true})
                }
            }
            Event::EntryText(e) => {
                let back = self.back(&e.entry_id)?;
                let row = self.live.get_mut(&e.entry_id)?;
                if !row.agent() {
                    return None;
                }
                let Value::String(text) = &mut row.body["text"] else { return None };
                let start = row.units;
                row.units += e.append.encode_utf16().count();
                text.push_str(&e.append);
                json!({"back":back,"start":start})
            }
            Event::Step(e) => {
                let back = self.back(&e.entry_id)?;
                let row = self.live.get_mut(&e.entry_id)?;
                row.materialize();
                let steps = row.body["steps"].as_array_mut()?;
                let step = serde_json::to_value(&e.step).ok()?;
                let key = id(&step)?;
                let (slot, fields) = if let Some(&slot) = row.steps.get(key) {
                    let stored = steps.get_mut(slot)?.as_object_mut()?;
                    let mut fields = Vec::new();
                    for (k, v) in step.as_object()? {
                        if stored.get(k) != Some(v) {
                            stored.insert(k.clone(), v.clone());
                            fields.push(k.clone());
                        }
                    }
                    (slot, Some(fields))
                } else {
                    let slot = steps.len();
                    row.steps.insert(key.into(), slot);
                    steps.push(step);
                    (slot, None)
                };
                // Private step tuple, mirrored by applyEdit. Null means insert.
                let from = self.rev;
                self.rev = revision();
                return Some(json!([from, self.rev, back, slot, fields]));
            }
            Event::StepOutput(e) => {
                let back = self.back(&e.entry_id)?;
                let row = self.live.get_mut(&e.entry_id)?;
                let slot = *row.steps.get(&e.step_id)?;
                row.materialize();
                let target = &mut row.body["steps"].get_mut(slot)?["output"];
                if target.is_null() {
                    *target = json!([]);
                }
                let out = target.as_array_mut()?;
                let start = out.len();
                let trim = (start + e.lines.len()).saturating_sub(OUTPUT);
                out.drain(..trim.min(start));
                out.extend(e.lines.iter().skip(trim.saturating_sub(start)).cloned().map(Value::String));
                json!({"back":back,"slot":slot,"start":start,"trim":trim})
            }
            Event::Plan(e) => {
                let back = self.back(&e.entry_id)?;
                let row = self.live.get_mut(&e.entry_id)?;
                if !row.agent() {
                    return None;
                }
                row.body["plan"] = json!(e.plan);
                let pin = row.body.get("planAt").is_none() && e.plan_at.is_some();
                if pin {
                    row.body["planAt"] = json!(e.plan_at);
                }
                json!({"back":back,"pin":pin})
            }
            Event::Pending(_) | Event::PendingGone(_) => {
                let data = event.data();
                let add = data.get("pending");
                let key = id(add.unwrap_or(&data))?;
                let slot = self.pending.iter().position(|p| id(p) == Some(key));
                if let Some(i) = slot {
                    self.pending.remove(i);
                }
                if let Some(p) = add {
                    self.pending.push(p.clone());
                }
                json!({"slot":slot})
            }
            Event::Queue(e) => {
                self.queue = json!(e.queue);
                json!({})
            }
            Event::Commands(e) => {
                self.commands = json!(e.commands);
                json!({})
            }
            Event::PromptSuggestion(e) => {
                let last = self.live.get(self.ids.back()?)?;
                let show = self.ids.back()? == &e.entry_id
                    && last.agent()
                    && matches!(last.body["state"].as_str(), Some("working" | "done"));
                json!({"show":show})
            }
            _ => return None,
        };
        Some(self.stamp(edit))
    }
}

// A full reply supersedes its previous steps. A partial step event above only
// overwrites the fields present. Reuse matching rows, including expanded tools.
fn entry_changes(old: &Value, new: &Value, steps: Option<Vec<usize>>) -> Value {
    if old["type"] != new["type"] {
        return Value::Null;
    }
    let fields: Vec<_> = new
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(k, v)| *k != "steps" && old.get(*k) != Some(*v))
        .map(|(k, _)| k)
        .collect();
    json!({"fields":fields,"steps":steps})
}

impl Default for Threads {
    fn default() -> Self {
        Self { views: HashMap::new(), legacy: std::env::var("LUMEN_THREAD_STATE").as_deref() == Ok("legacy") }
    }
}

impl Threads {
    /// Streaming updates that the Tauri main window can receive in a single paint.
    pub fn batchable(&self, event: &Event) -> bool {
        matches!(event, Event::Shell(_))
            || (!self.legacy && matches!(event, Event::EntryText(_) | Event::Step(_) | Event::StepOutput(_)))
    }

    pub fn disconnected(&mut self) {
        for view in self.views.values_mut() {
            view.compact();
        }
    }

    /// Call before serializing a UI reply. Never modify the engine's stored data.
    pub fn reply(&mut self, requests: &Requests, reply: &mut ReplyFrame) {
        let Some(req) = requests.0.lock().unwrap().remove(&reply.id) else { return };
        let Some(body) = reply.ok.as_mut() else { return };
        // Patches are local to this client, never supplied by a remote peer.
        if let Some(obj) = body.as_object_mut() {
            obj.remove("_thread");
        }
        if self.legacy {
            return;
        }
        let patch = match req {
            Request::Open(key) => {
                if body["shell"]["id"] != key {
                    return;
                }
                if self.views.len() >= MAX_THREADS
                    && !self.views.contains_key(&key)
                    && let Some(oldest) = self.views.iter().min_by_key(|(_, v)| v.rev).map(|(k, _)| k.clone())
                {
                    self.views.remove(&oldest);
                }
                let patch = self.views.entry(key.clone()).or_default().open(body);
                if patch.is_none() {
                    self.views.remove(&key);
                }
                patch
            }
            Request::Close(key) => {
                if let Some(view) = self.views.get_mut(&key) {
                    view.compact();
                }
                None
            }
            Request::Page(key, before) => self.views.get_mut(&key).and_then(|v| v.page(&before, body)),
        };
        if let Some(edit) = patch {
            body["_thread"] = edit;
        }
    }

    pub fn event(&mut self, seq: u64, mut event: Event) -> String {
        let mut frame = event.to_frame_json(seq);
        if let Some(view) = event.thread_id().and_then(|k| self.views.get_mut(k))
            && let Some(edit) = view.update(&mut event)
        {
            // to_frame_json always emits an object. Keep its typed fast serializer.
            frame.pop();
            frame.push_str(",\"_thread\":");
            frame.push_str(&edit.to_string());
            frame.push('}');
        }
        frame
    }
}

#[cfg(test)]
mod tests;
