//! r29-spending (132): what each agent's own history says it used, read where the importers (`import/`) find the
//! histories, without importing anything. Every file is only read; a database is read from a copy (`Copied`).
//!
//! Each format, from the agents' own source and docs:
//! - Claude Code (`~/.claude/projects/<folder>/*.jsonl`, and a sub-agent's in `<session>/subagents/`): an `assistant`
//!   line's `message.usage` (`input_tokens`, `output_tokens`, `cache_read_input_tokens`,
//!   `cache_creation_input_tokens`), `message.model`, `sessionId`, `timestamp`. One message is written as a line a
//!   block, each with the same usage, so a message is counted once by `message.id` and `requestId`, across files too
//!   (a resumed session copies its lines). Only an older Claude Code wrote money (`costUSD`); other entries contribute tokens only.
//! - Codex (`~/.codex/sessions/**/rollout-*.jsonl`, `archived_sessions/`): `event_msg` lines of `token_count`, whose
//!   `info.total_token_usage` is the session's running count (`input_tokens` with its `cached_input_tokens`,
//!   `output_tokens`); a message used what the count grew by (`last_token_usage` where it fell back). The model is
//!   the last `turn_context`'s. Token counts only. A thread Codex keeps only in its databases is not read here.
//! - Pi (`~/.pi/agent/sessions/<folder>/*.jsonl`): an assistant `message` entry's `message.usage` (`input`, `output`,
//!   `cacheRead`, `cacheWrite`, `cost.total` in dollars, from Pi's own model prices), `message.model`. Every branch of a
//!   session counts: each message was made.
//! - OpenCode (`~/.local/share/opencode/opencode.db`): an assistant message's `cost` (dollars, from OpenCode's own
//!   model prices) and `tokens` (`input`, `output`, `reasoning`, `cache.read`, `cache.write`), `modelID`; a sub-agent's
//!   session is counted under the session it came from.
//! - T3 Code is not read: it runs Claude Code and Codex, whose own histories have its use already.
//!
//! What was read is kept per file (its size, time and how far it was read) with the use by hour, model and session,
//! so a second look reads only what is new: a file that grew from where it was left, one that shrank from its start,
//! a database whole when it changed.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::{Path, PathBuf},
};

use lumen_proto::{OutsideSource, Time};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::import::{Copied, Places, files_in, model::time_of};

pub const HOUR: Time = 3_600_000;

/// The agents read, in the order Spending lists them.
pub const AGENTS: [&str; 4] = ["claude", "codex", "pi", "opencode"];

/// What a set of messages used.
#[derive(Serialize, Deserialize, Debug, Clone, Default, PartialEq)]
pub struct Sum {
    pub n: u32,
    pub priced: u32,
    pub unpriced: u32,
    pub i: u64,
    pub o: u64,
    pub cr: u64,
    pub cw: u64,
    /// Dollars the history wrote.
    pub usd: f64,
    /// Legacy inferred cost, accepted for compatibility with old indexes and peers.
    pub worked: f64,
}

impl Sum {
    pub fn add(&mut self, x: &Sum) {
        self.n += x.n;
        self.priced += x.priced;
        self.unpriced += x.unpriced;
        self.i += x.i;
        self.o += x.o;
        self.cr += x.cr;
        self.cw += x.cw;
        self.usd += x.usd;
        self.worked += x.worked;
    }

    pub fn tokens(&self) -> u64 {
        self.i + self.o + self.cr + self.cw
    }

    pub(super) fn reported_only(&mut self) {
        self.worked = 0.0;
        self.unpriced = self.n.saturating_sub(self.priced);
    }

    fn of(u: &Use) -> Sum {
        let mut s = Sum { n: 1, i: u.i, o: u.o, cr: u.cr, cw: u.cw, ..Default::default() };
        match u.usd {
            Some(d) => {
                s.usd = d;
                s.priced = 1;
            }
            None => s.unpriced = 1,
        }
        s
    }
}

/// One message's use, as its history says it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Use {
    pub at: Time,
    pub model: String,
    pub session: String,
    pub i: u64,
    pub o: u64,
    pub cr: u64,
    pub cw: u64,
    /// Dollars, where the history wrote them.
    pub usd: Option<f64>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Key {
    pub hour: Time,
    pub model: String,
    pub session: String,
}

type SourceId = &'static str;

/// The use of one agent's messages in one hour, on one model, in one session.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Bucket {
    #[serde(deserialize_with = "agent_id")]
    pub agent: SourceId,
    pub hour: Time,
    pub model: String,
    pub session: String,
    pub sum: Sum,
}

/// What a file's reading carries from one line to the next (and from one look to the next).
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct Carry {
    /// Its session, from the file's name or its first lines.
    pub session: String,
    /// Codex: the model of the last `turn_context`, and the session's count so far (in, cached, out).
    pub model: Option<String>,
    pub prev: Option<[u64; 3]>,
}

#[derive(Serialize, Deserialize, Default)]
struct FileBook {
    #[serde(deserialize_with = "agent_id")]
    agent: SourceId,
    /// Its size and time when last read (a database's with its log's), and how far it was read.
    size: u64,
    mtime: i64,
    offset: u64,
    /// Its number, for the Claude message ids it holds.
    n: u32,
    carry: Carry,
    #[serde(with = "entries")]
    buckets: HashMap<Key, Sum>,
}

/// Everything read so far, kept between looks while the engine runs.
#[derive(Serialize, Deserialize, Default)]
pub struct Book {
    files: HashMap<PathBuf, FileBook>,
    /// Claude messages counted (by a hash of their id and request id), and the file each was counted in.
    claude_ids: HashMap<u64, u32>,
    next: u32,
}

fn agent_id<'de, D: serde::Deserializer<'de>>(de: D) -> Result<&'static str, D::Error> {
    let name = String::deserialize(de)?;
    AGENTS.into_iter().find(|x| *x == name).ok_or_else(|| serde::de::Error::custom("unknown usage source"))
}

// JSON keys cannot be structs. Store each hourly key beside its sum.
mod entries {
    use super::*;
    pub fn serialize<S: serde::Serializer>(map: &HashMap<Key, Sum>, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(map.iter())
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(de: D) -> Result<HashMap<Key, Sum>, D::Error> {
        Ok(Vec::<(Key, Sum)>::deserialize(de)?.into_iter().collect())
    }
}

impl Book {
    // Private, disposable index. No messages or command output. Reuse only for
    // the same set of history roots and reader version.
    pub(super) fn restore(&mut self, file: &Path, at: &Places) -> bool {
        type Index = ((PathBuf, Option<PathBuf>, Option<PathBuf>), Book);
        let Some(((home, xdg, pi), mut book)) =
            std::fs::read(file).ok().and_then(|b| serde_json::from_slice::<Index>(&b).ok())
        else {
            return false;
        };
        if home != at.home || xdg != at.xdg_data || pi != at.pi_dir {
            return false;
        }
        book.files.retain(|path, file| {
            if !path.is_file() {
                return false;
            }
            for sum in file.buckets.values_mut() {
                sum.reported_only();
            }
            true
        });
        let kept: std::collections::HashSet<_> = book.files.values().map(|f| f.n).collect();
        book.claude_ids.retain(|_, n| kept.contains(n));
        *self = book;
        true
    }

    pub(super) fn save(&self, file: &Path, at: &Places) {
        if let Ok(data) = serde_json::to_vec(&((&at.home, &at.xdg_data, &at.pi_dir), self)) {
            let _ = crate::setup::health::write_atomic(file, &data);
        }
    }

    /// Every bucket, of every file read so far (a file gone since is still counted: its use happened).
    pub fn buckets(&self) -> Vec<Bucket> {
        let mut out = vec![];
        for f in self.files.values() {
            for (k, s) in &f.buckets {
                out.push(Bucket { agent: f.agent, hour: k.hour, model: k.model.clone(), session: k.session.clone(), sum: s.clone() });
            }
        }
        out
    }
}

fn hash(s: &str) -> u64 {
    let mut h: u64 = 1469598103934665603;
    for b in s.bytes() {
        h = (h ^ b as u64).wrapping_mul(1099511628211);
    }
    h
}

fn mark(f: &Path) -> Option<(u64, i64)> {
    let m = std::fs::metadata(f).ok()?;
    let at = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    Some((m.len(), at))
}

fn n(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_f64().filter(|x| x.is_finite() && *x >= 0.0).map(|x| x as u64)).unwrap_or(0)
}

fn money(v: &Value) -> Option<f64> {
    v.as_f64().filter(|x| x.is_finite() && *x > 0.0)
}

/// A Claude Code line's use; `ids` keeps the messages counted, `file` is the file's number.
pub fn claude_line(line: &str, carry: &Carry, ids: &mut HashMap<u64, u32>, file: u32) -> Option<Use> {
    if !line.contains("\"usage\"") {
        return None;
    }
    let v: Value = serde_json::from_str(line).ok()?;
    if v["type"] != "assistant" {
        return None;
    }
    let m = &v["message"];
    let u = &m["usage"];
    if !u.is_object() {
        return None;
    }
    let model = m["model"].as_str().unwrap_or("");
    if model.starts_with('<') {
        return None;
    }
    if let Some(id) = m["id"].as_str() {
        let h = hash(&format!("{id}:{}", v["requestId"].as_str().unwrap_or("")));
        if ids.contains_key(&h) {
            return None;
        }
        ids.insert(h, file);
    }
    let use_ = Use {
        at: time_of(&v["timestamp"]),
        model: model.to_string(),
        session: v["sessionId"].as_str().map(str::to_string).unwrap_or_else(|| carry.session.clone()),
        i: n(&u["input_tokens"]),
        o: n(&u["output_tokens"]),
        cr: n(&u["cache_read_input_tokens"]),
        cw: n(&u["cache_creation_input_tokens"]),
        usd: money(&v["costUSD"]),
    };
    (use_.i + use_.o + use_.cr + use_.cw > 0 || use_.usd.is_some()).then_some(use_)
}

/// A Codex rollout line's use (a `token_count` that grew the session's count); other lines it reads set the carry.
pub fn codex_line(line: &str, carry: &mut Carry) -> Option<Use> {
    if !line.contains("token_count") && !line.contains("turn_context") && !line.contains("session_meta") {
        return None;
    }
    let v: Value = serde_json::from_str(line).ok()?;
    let p = &v["payload"];
    match v["type"].as_str()? {
        "session_meta" => {
            if let Some(id) = p["id"].as_str() {
                carry.session = id.to_string();
            }
            None
        }
        "turn_context" => {
            if let Some(m) = p["model"].as_str() {
                carry.model = Some(m.to_string());
            }
            None
        }
        "event_msg" if p["type"] == "token_count" => {
            let info = &p["info"];
            let get = |x: &Value| x.is_object().then(|| [n(&x["input_tokens"]), n(&x["cached_input_tokens"]), n(&x["output_tokens"])]);
            let total = get(&info["total_token_usage"]);
            let d = match (total, carry.prev) {
                (Some(t), Some(p)) if t.iter().zip(p).all(|(a, b)| *a >= b) => [t[0] - p[0], t[1] - p[1], t[2] - p[2]],
                (Some(t), None) => t,
                _ => get(&info["last_token_usage"])?,
            };
            if total.is_some() {
                carry.prev = total;
            }
            if d == [0, 0, 0] {
                return None;
            }
            let cached = d[1].min(d[0]);
            Some(Use {
                at: time_of(&v["timestamp"]),
                model: carry.model.clone().unwrap_or_default(),
                session: carry.session.clone(),
                i: d[0] - cached,
                o: d[2],
                cr: cached,
                cw: 0,
                usd: None,
            })
        }
        _ => None,
    }
}

/// A Pi session line's use (an assistant message's); its header sets the session.
pub fn pi_line(line: &str, carry: &mut Carry) -> Option<Use> {
    if !line.contains("\"usage\"") && !line.contains("\"session\"") {
        return None;
    }
    let v: Value = serde_json::from_str(line).ok()?;
    if v["type"] == "session" {
        if let Some(id) = v["id"].as_str() {
            carry.session = id.to_string();
        }
        return None;
    }
    let m = &v["message"];
    if v["type"] != "message" || m["role"] != "assistant" || !m["usage"].is_object() {
        return None;
    }
    let u = &m["usage"];
    let at = match time_of(&m["timestamp"]) {
        0 => time_of(&v["timestamp"]),
        t => t,
    };
    let use_ = Use {
        at,
        model: m["model"].as_str().unwrap_or("").to_string(),
        session: carry.session.clone(),
        i: n(&u["input"]),
        o: n(&u["output"]),
        cr: n(&u["cacheRead"]),
        cw: n(&u["cacheWrite"]),
        usd: money(&u["cost"]["total"]),
    };
    (use_.i + use_.o + use_.cr + use_.cw > 0 || use_.usd.is_some()).then_some(use_)
}

/// An OpenCode assistant message's use, from its `data`.
pub fn opencode_message(data: &Value, session: &str, created: Time) -> Option<Use> {
    let role = data["role"].as_str().unwrap_or("assistant");
    if role != "assistant" {
        return None;
    }
    let t = if data["tokens"].is_object() { &data["tokens"] } else { &data["usage"] };
    let pick = |a: &str, b: &str| n(&t[a]).max(n(&t[b]));
    let use_ = Use {
        at: match time_of(&data["time"]["created"]) {
            0 => created,
            x => x,
        },
        model: data["modelID"]
            .as_str()
            .or(data["model"]["id"].as_str())
            .or(data["model"]["modelID"].as_str())
            .or(data["model"].as_str())
            .unwrap_or("")
            .to_string(),
        session: session.to_string(),
        i: pick("input", "inputTokens"),
        o: pick("output", "outputTokens") + pick("reasoning", "reasoningTokens"),
        cr: n(&t["cache"]["read"]).max(n(&t["cachedInputTokens"])),
        cw: n(&t["cache"]["write"]),
        usd: money(&data["cost"]),
    };
    (use_.i + use_.o + use_.cr + use_.cw > 0 || use_.usd.is_some()).then_some(use_)
}

fn put(buckets: &mut HashMap<Key, Sum>, u: &Use) {
    let key = Key { hour: u.at.div_euclid(HOUR) * HOUR, model: u.model.clone(), session: u.session.clone() };
    buckets.entry(key).or_default().add(&Sum::of(u));
}

#[derive(Clone, Copy)]
enum Kind {
    Claude,
    Codex,
    Pi,
}

impl Book {
    /// Reads a JSON Lines file from where it was left: whole lines only (a line still being written waits).
    fn jsonl(&mut self, f: &Path, agent: SourceId, kind: Kind, session: &str) -> bool {
        let Some((size, mtime)) = mark(f) else { return false };
        let next = self.next;
        let book = self.files.entry(f.to_path_buf()).or_insert_with(|| FileBook { agent, n: next, ..Default::default() });
        if book.n == next {
            self.next += 1;
        }
        if book.size == size && book.mtime == mtime && book.offset > 0 {
            return false;
        }
        let fresh = size < book.offset || (size == book.size && mtime != book.mtime);
        let Ok(mut file) = std::fs::File::open(f) else { return false };
        let mut changed = fresh && !book.buckets.is_empty();
        if fresh || book.offset == 0 {
            // Shorter than where it was left: written again, so read again from its start.
            let n = book.n;
            if fresh {
                self.claude_ids.retain(|_, x| *x != n);
            }
            let book = self.files.get_mut(f).expect("there");
            book.offset = 0;
            book.buckets.clear();
            book.carry = Carry { session: session.to_string(), ..Default::default() };
        }
        let book = self.files.get_mut(f).expect("there");
        book.size = size;
        book.mtime = mtime;
        if file.seek(SeekFrom::Start(book.offset)).is_err() {
            return false;
        }
        let mut r = BufReader::with_capacity(1 << 16, file);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match r.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(k) => {
                    if buf.last() != Some(&b'\n') {
                        break;
                    }
                    book.offset += k as u64;
                    let line = String::from_utf8_lossy(&buf);
                    let got = match kind {
                        Kind::Claude => claude_line(&line, &book.carry, &mut self.claude_ids, book.n),
                        Kind::Codex => codex_line(&line, &mut book.carry),
                        Kind::Pi => pi_line(&line, &mut book.carry),
                    };
                    if let Some(u) = got {
                        put(&mut book.buckets, &u);
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    /// Reads OpenCode's database again when it (or its log) changed since the last look.
    fn opencode(&mut self, db: &Path, scratch: &Path) -> bool {
        let Some((size, mtime)) = mark(db) else { return false };
        let wal = PathBuf::from(format!("{}-wal", db.display()));
        let (ws, wm) = mark(&wal).unwrap_or((0, 0));
        let (size, mtime) = (size + ws, mtime.max(wm));
        let next = self.next;
        let book = self.files.entry(db.to_path_buf()).or_insert_with(|| FileBook { agent: "opencode", n: next, ..Default::default() });
        if book.n == next {
            self.next += 1;
        }
        if book.size == size && book.mtime == mtime && book.offset > 0 {
            return false;
        }
        let Ok(found) = opencode_uses(db, scratch) else { return false };
        let book = self.files.get_mut(db).expect("there");
        book.size = size;
        book.mtime = mtime;
        book.offset = 1;
        let before = std::mem::take(&mut book.buckets);
        for u in &found {
            put(&mut book.buckets, u);
        }
        book.buckets != before
    }
}

/// Every assistant message OpenCode's database holds, each under its session's root (a sub-agent's parent).
pub fn opencode_uses(db: &Path, scratch: &Path) -> Result<Vec<Use>, String> {
    let (_copy, c) = Copied::open(db, scratch)?;
    let count = |t: &str| -> i64 { c.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0)).unwrap_or(-1) };
    let (v2, v1) = (count("session_v2"), count("session"));
    if v2 < 0 && v1 < 0 {
        return Err("newer".into());
    }
    // As the importer reads it: the newer tables where they hold sessions.
    let newer = v2 > 0 || v1 <= 0;
    let (sessions, messages) = if newer {
        ("SELECT id, parent_id FROM session_v2", "SELECT session_id, time_created, data FROM session_message WHERE type='assistant'")
    } else {
        ("SELECT id, parent_id FROM session", "SELECT session_id, time_created, data FROM message")
    };
    let mut parent: HashMap<String, String> = HashMap::new();
    let mut st = c.prepare(sessions).map_err(|e| e.to_string())?;
    for (id, p) in st
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))
        .map_err(|e| e.to_string())?
        .flatten()
    {
        if let Some(p) = p.filter(|p| !p.is_empty()) {
            parent.insert(id, p);
        }
    }
    let root = |s: &str| {
        let mut at = s.to_string();
        for _ in 0..16 {
            match parent.get(&at) {
                Some(p) => at = p.clone(),
                None => break,
            }
        }
        at
    };
    let mut out = vec![];
    let mut st = c.prepare(messages).map_err(|e| e.to_string())?;
    for (sid, created, data) in st
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?, r.get::<_, Option<String>>(2)?)))
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let Some(v) = data.and_then(|d| serde_json::from_str::<Value>(&d).ok()) else { continue };
        let created = time_of(&serde_json::json!(created.unwrap_or(0)));
        if let Some(u) = opencode_message(&v, &root(&sid), created) {
            out.push(u);
        }
    }
    Ok(out)
}

fn walk(dir: &Path, depth: u32, keep: &dyn Fn(&str) -> bool, out: &mut Vec<PathBuf>) {
    for p in files_in(dir).unwrap_or_default() {
        if p.is_dir() {
            if depth > 0 {
                walk(&p, depth - 1, keep, out);
            }
        } else if p.file_name().and_then(|n| n.to_str()).is_some_and(keep) {
            out.push(p);
        }
    }
}

/// A Codex rollout's session id, from its name (as the importer reads it): the last 36 characters before `.jsonl`.
fn codex_id(name: &str) -> String {
    let stem = name.trim_start_matches("rollout-").trim_end_matches(".jsonl");
    stem.get(stem.len().saturating_sub(36)..).unwrap_or(stem).to_string()
}

fn stem(f: &Path) -> String {
    f.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string()
}

/// Reads what is new in every agent's history at `at`. Whether anything changed, and each agent found.
pub fn read_all(book: &mut Book, at: &Places, scratch: &Path) -> (bool, Vec<OutsideSource>) {
    let mut changed = false;
    let mut sources = vec![];
    // Claude Code: each project's sessions and, under a session's folder, its sub-agents'.
    let root = at.home.join(".claude").join("projects");
    if root.is_dir() {
        let mut files = vec![];
        walk(&root, 3, &|n| n.ends_with(".jsonl"), &mut files);
        files.sort();
        for f in &files {
            changed |= book.jsonl(f, "claude", Kind::Claude, &stem(f));
        }
        sources.push(OutsideSource { agent: "claude".into(), files: files.len() as u32, money: false });
    }
    // Codex: its rollouts.
    let root = at.home.join(".codex");
    if root.join("sessions").is_dir() || root.join("archived_sessions").is_dir() {
        let mut files = vec![];
        let keep = |n: &str| n.starts_with("rollout-") && n.ends_with(".jsonl");
        walk(&root.join("sessions"), 4, &keep, &mut files);
        walk(&root.join("archived_sessions"), 1, &keep, &mut files);
        files.sort();
        for f in &files {
            let id = codex_id(f.file_name().and_then(|n| n.to_str()).unwrap_or(""));
            changed |= book.jsonl(f, "codex", Kind::Codex, &id);
        }
        sources.push(OutsideSource { agent: "codex".into(), files: files.len() as u32, money: false });
    }
    // Pi: one folder a project, `<time>_<id>.jsonl`.
    let root = at.pi_dir.clone().unwrap_or_else(|| at.home.join(".pi").join("agent")).join("sessions");
    if root.is_dir() {
        let mut files = vec![];
        walk(&root, 1, &|n| n.ends_with(".jsonl"), &mut files);
        files.sort();
        for f in &files {
            let s = stem(f);
            let id = s.rsplit('_').next().unwrap_or(&s).to_string();
            changed |= book.jsonl(f, "pi", Kind::Pi, &id);
        }
        sources.push(OutsideSource { agent: "pi".into(), files: files.len() as u32, money: true });
    }
    // OpenCode: its database.
    let db = at.xdg_data.clone().unwrap_or_else(|| at.home.join(".local").join("share")).join("opencode").join("opencode.db");
    if db.is_file() {
        changed |= book.opencode(&db, scratch);
        sources.push(OutsideSource { agent: "opencode".into(), files: 1, money: true });
    }
    // Claude Code wrote money once (`costUSD`): say so where any of its messages had it.
    if book.files.values().any(|f| f.agent == "claude" && f.buckets.values().any(|s| s.priced > 0))
        && let Some(s) = sources.iter_mut().find(|s| s.agent == "claude")
    {
        s.money = true;
    }
    (changed, sources)
}
