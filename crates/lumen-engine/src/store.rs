//! SQLite in WAL mode. The writer batches changes and dispatches history and full-text
//! queries to separate read-only connections after committing preceding writes.

mod workers;
use std::{path::Path, sync::mpsc};
use workers::{Job, Reader};

use lumen_proto::{Entry, Project, QueuedMessage, ThreadShell};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

#[derive(Clone)]
pub struct Store {
    tx: mpsc::Sender<Job>,
}

/// One entry a full-text search found (`Store::search`).
#[derive(Debug, Clone)]
pub struct SaidHit {
    pub thread_id: String,
    pub entry_id: String,
    pub snippet: String,
    pub at: i64,
    /// The entry's `type`: `user` or `agent`.
    pub kind: Option<String>,
    pub agent_id: Option<String>,
}

/// What the engine keeps about a thread besides its entries.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadRecord {
    /// Local ownership of an isolated Teams run (person, room, base commit, revision).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_origin: Option<(String, String, String, i64)>,
    #[serde(default)]
    pub context_options: lumen_proto::ContextReply,
    #[serde(default)]
    pub image_ord: Option<i64>,
    pub shell: ThreadShell,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<String>,
    #[serde(default)]
    pub queue: Vec<QueuedMessage>,
    /// The agent's own session to resume, and which agent it belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_agent: Option<String>,
    /// The next entry's position.
    #[serde(default)]
    pub next_ord: i64,
    /// The agent entry that was working, for a restart to end it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_entry: Option<String>,
    /// One-shot recovery permit, bound to a still read-only personal run.
    #[serde(default, skip_serializing_if="Option::is_none")]
    pub prism_resume: Option<(String, String, lumen_proto::Access, std::path::PathBuf)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prism_memory: Option<crate::agents::harness::Memory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prism_edits: Option<std::collections::BTreeMap<String,[u8;32]>>,
    #[serde(skip)]
    pub prism_pending: bool,
    /// The last message the person sent, for retry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_text: Option<String>,
    /// Restores of its files, oldest first, the newest 20.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub restores: Vec<RestoreRec>,
    /// The queue waits for the person: its last run was stopped or failed. A send or a queue edit ends it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
    /// The next run forks `session` (the agent's own fork) rather than continuing it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fork_session: bool,
    /// The next run starts a new session briefed with the conversation so far.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub brief: bool,
    /// With a worktree: the folder inside it the thread works in (a project in a subfolder of its repository).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree_sub: Option<String>,
    /// With a worktree: the commit it was made from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree_commit: Option<String>,
    /// `thread.isolate` while working: the move waits for the run's end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isolate_later: Option<IsolateLater>,
    /// MEMORY.md: what its agent's session holds of the project's memory.
    #[serde(default, skip_serializing_if = "crate::memory::Held::is_empty")]
    pub memory: crate::memory::Held,
    /// When the person last marked it done, for the day's tallies (`inbox.day`, POLISH.md 20); cleared when undone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_at: Option<i64>,
    /// HELPERS.md: what its agent's next turn is told first: the helpers its last turn left unfinished.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helpers_note: Option<String>,
    /// When a device last left it (`thread.close`): its reply was seen, for `autoArchive` `whenDone`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen_at: Option<i64>,
    /// When it was last brought back from the archive: the clock leaves it until something new happens in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unarchived_at: Option<i64>,
    /// TOOLS.md: the thread whose agent started it with `spawn_agent`: the one caller whose tools may answer what it
    /// asks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_by: Option<String>,
    /// r16-answer: questions whose turn ended before the person answered them. They stay on her screen; an answer
    /// goes to the agent as her next message. Kept while the engine runs (a restart takes them down).
    #[serde(skip)]
    pub asked: Vec<lumen_proto::QuestionPending>,
    /// r16-answer: a kept run whose reply went on in a new part (`words_into_reply`): the id its kept folder is
    /// named by (its first part's), for a restart to find it. Cleared when the next run starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_as: Option<String>,
    /// r23-inbox (`naming.rs`): a new thread waits to be named after its first reply. Set when it is made (so a thread
    /// from before is never renamed), cleared when the request goes or a title is set by hand.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub name_due: bool,
    /// r23-inbox: its title was set by hand (`thread.update` with `title`): never named over.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub title_by_hand: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IsolateLater {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    #[serde(default)]
    pub carry: bool,
}

impl ThreadRecord {
    /// A new thread's record.
    pub fn new(shell: ThreadShell) -> ThreadRecord {
        ThreadRecord {
            team_origin: None,
            context_options: Default::default(),
            image_ord: None,
            shell,
            draft: None,
            queue: vec![],
            session: None,
            session_agent: None,
            next_ord: 0,
            active_entry: None,
            prism_memory: None,
            prism_edits: None,
            prism_resume: None,
            prism_pending: false,
            last_text: None,
            restores: vec![],
            held: false,
            fork_session: false,
            brief: false,
            worktree_sub: None,
            worktree_commit: None,
            isolate_later: None,
            memory: Default::default(),
            done_at: None,
            helpers_note: None,
            seen_at: None,
            unarchived_at: None,
            started_by: None,
            asked: vec![],
            kept_as: None,
            name_due: false,
            title_by_hand: false,
        }
    }
}

/// A restore as kept: what the protocol shows, the checkout it was made in, and the files as they were before it
/// was undone.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreRec {
    #[serde(flatten)]
    pub restore: lumen_proto::Restore,
    pub place: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redo: Option<String>,
}

/// A paired device as kept: what the protocol shows, and the SHA-256 of its token (never the token).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRecord {
    /// Keep guest authority with the credential, including across a lost or stale set.json.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest: Option<lumen_proto::RemotePairGuestParams>,
    pub id: String,
    pub name: String,
    pub os: lumen_proto::DeviceOs,
    pub paired_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen_at: Option<i64>,
    /// Hex.
    pub token_hash: String,
    /// CRYPTO.md "Links": a new token issued inside a post-quantum session, waiting for the device to say it kept it
    /// (`device.tokenSaved`, or a hello with it). Until then the old one still works. Hex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_token_hash: Option<String>,
    /// The token was issued inside a post-quantum session (at pairing, or by a rotation): it never crossed a classic
    /// link, so it is not rotated again. False on a record from before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub token_pq: bool,
}

/// Everything loaded at start.
pub struct Loaded {
    pub prompts: Vec<lumen_proto::SavedPrompt>,
    /// Each agent's own slash commands, as it last reported them.
    pub commands: Vec<(String, Vec<lumen_proto::SlashCommand>)>,
    pub acp_models: Option<String>,
    pub machine_id: Option<String>,
    /// The remote listener was on when the engine last stopped.
    pub remote_enabled: bool,
    /// The port it last listened on.
    pub remote_port: Option<u16>,
    /// The relay's address, when one is set (RELAY.md).
    pub relay: Option<String>,
    /// SETTINGS.md, as JSON; `None` before any was set.
    pub settings: Option<String>,
    pub devices: Vec<DeviceRecord>,
    /// CRYPTO.md "Links": the downgrade guard's marks (`crate::pq`), as JSON.
    pub pq_links: Option<String>,
    pub projects: Vec<Project>,
    pub threads: Vec<ThreadRecord>,
    /// MEMORY.md: each project's memory, kept also for projects removed from the list.
    pub memories: Vec<crate::memory::MemoryRec>,
    pub grants: Vec<(String, String, String, String)>,
}

const SCHEMA: &str = "
PRAGMA journal_mode=WAL;
PRAGMA synchronous=NORMAL;
PRAGMA cache_size=-1024;
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS projects(id TEXT PRIMARY KEY, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS threads(id TEXT PRIMARY KEY, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS entries(thread_id TEXT NOT NULL, id TEXT NOT NULL, ord INTEGER NOT NULL, json TEXT NOT NULL,
  PRIMARY KEY(thread_id, id));
CREATE INDEX IF NOT EXISTS entries_ord ON entries(thread_id, ord);
CREATE TABLE IF NOT EXISTS grants(scope TEXT NOT NULL, owner TEXT NOT NULL, tool TEXT NOT NULL, key TEXT NOT NULL,
  PRIMARY KEY(scope, owner, tool, key));
CREATE TABLE IF NOT EXISTS devices(id TEXT PRIMARY KEY, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS viewed(thread_id TEXT NOT NULL, path TEXT NOT NULL, mark TEXT NOT NULL,
  PRIMARY KEY(thread_id, path));
CREATE TABLE IF NOT EXISTS prompts(id TEXT PRIMARY KEY, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS memory(project_id TEXT PRIMARY KEY, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS memory_notes(project_id TEXT NOT NULL, id TEXT NOT NULL, ord INTEGER NOT NULL, json TEXT NOT NULL,
  PRIMARY KEY(project_id, id));
CREATE TABLE IF NOT EXISTS attachments(id TEXT PRIMARY KEY, at INTEGER NOT NULL, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS imports(app TEXT NOT NULL, source_id TEXT NOT NULL, thread_id TEXT NOT NULL, mark TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY(app, source_id));
CREATE TABLE IF NOT EXISTS checkpoints(id TEXT PRIMARY KEY, place TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS checkpoint_users(id TEXT NOT NULL, thread_id TEXT NOT NULL, PRIMARY KEY(id, thread_id));
CREATE VIRTUAL TABLE IF NOT EXISTS said USING fts5(text, thread_id UNINDEXED, entry_id UNINDEXED, at UNINDEXED,
  tokenize='unicode61 remove_diacritics 2');
";

impl Store {
    /// Opens (or makes) the database and loads what the engine keeps in memory.
    pub fn open(path: &Path) -> rusqlite::Result<(Store, Loaded)> {
        let db = Connection::open(path)?;
        db.execute_batch(SCHEMA)?;
        db.set_prepared_statement_cache_capacity(32);
        let loaded = load(&db)?;
        let tx = workers::start(db);
        Ok((Store { tx }, loaded))
    }

    /// Queues `f` after prior writes. A previously dispatched query may still be running.
    pub fn write(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<()> + Send + 'static) {
        let _ = self.tx.send(Job::Batch(Box::new(move |db| {
            if let Err(e) = f(db) {
                eprintln!("lumen-engine: store: {e}");
            }
        })));
    }

    /// Runs on the writer: some callers create tables or mutate rows while reading.
    /// Only known read-only queries should use the reader connections.
    pub async fn read<T: Send + 'static>(
        &self,
        f: impl FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
    ) -> rusqlite::Result<T> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let _ = self.tx.send(Job::Batch(Box::new(move |db| {
            let _ = tx.send(f(db));
        })));
        rx.await.unwrap_or(Err(rusqlite::Error::InvalidQuery))
    }

    /// Waits for the writer to commit previous changes. Independent readers may still be running.
    pub async fn flush(&self) {
        let _ = self.barrier(|_| Ok(())).await;
    }

    /// Folds the write-ahead log into the database, so the next start has nothing to replay.
    pub async fn checkpoint(&self) {
        let _ = self.barrier(|db| db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")).await;
    }

    pub fn put_meta(&self, key: &'static str, value: String) {
        self.write(move |db| {
            db.prepare_cached(
                "INSERT INTO meta(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            )?
            .execute(params![key, value])?;
            Ok(())
        });
    }

    pub fn put_meta_owned(&self, key: String, value: String) {
        self.write(move |db| {
            db.prepare_cached(
                "INSERT INTO meta(key, value) VALUES(?1, ?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            )?
            .execute(params![key, value])?;
            Ok(())
        });
    }

    pub fn put_device(&self, d: &DeviceRecord) {
        let id = d.id.clone();
        let json = serde_json::to_string(d).expect("device serializes");
        self.write(move |db| {
            db.prepare_cached(
                "INSERT INTO devices(id, json) VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET json=excluded.json",
            )?
            .execute(params![id, json])?;
            Ok(())
        });
    }

    pub fn delete_device(&self, id: &str) {
        let id = id.to_string();
        self.write(move |db| {
            db.prepare_cached("DELETE FROM devices WHERE id=?1")?.execute(params![id])?;
            Ok(())
        });
    }

    pub fn put_project(&self, p: &Project) {
        let id = p.id.clone();
        let json = serde_json::to_string(p).expect("project serializes");
        self.write(move |db| {
            db.prepare_cached(
                "INSERT INTO projects(id, json) VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET json=excluded.json",
            )?
            .execute(params![id, json])?;
            Ok(())
        });
    }

    pub fn delete_project(&self, id: &str) {
        let id = id.to_string();
        self.write(move |db| {
            db.prepare_cached("DELETE FROM projects WHERE id=?1")?.execute(params![id])?;
            db.prepare_cached("DELETE FROM grants WHERE scope='project' AND owner=?1")?.execute(params![id])?;
            Ok(())
        });
    }

    pub fn put_thread(&self, r: &ThreadRecord) {
        let id = r.shell.id.clone();
        let json = serde_json::to_string(r).expect("thread serializes");
        self.write(move |db| {
            db.prepare_cached(
                "INSERT INTO threads(id, json) VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET json=excluded.json",
            )?
            .execute(params![id, json])?;
            Ok(())
        });
    }

    pub fn delete_thread(&self, id: &str) {
        let id = id.to_string();
        self.write(move |db| {
            for sql in [
                "DELETE FROM threads WHERE id=?1",
                "DELETE FROM entries WHERE thread_id=?1",
                "DELETE FROM viewed WHERE thread_id=?1",
                "DELETE FROM grants WHERE scope='thread' AND owner=?1",
                "DELETE FROM said WHERE thread_id=?1",
            ] {
                db.prepare_cached(sql)?.execute(params![id])?;
            }
            Ok(())
        });
    }

    /// Writes an entry. `ord` is used only when the entry is new. What was said in it is indexed for search once
    /// it is whole (a person's message, or a reply that has ended).
    pub fn put_entry(&self, thread_id: &str, ord: i64, e: &Entry) {
        self.write_entry(thread_id, ord, e, true);
    }

    /// For a freshly allocated prompt or the first completion of a new reply. Working
    /// snapshots have no search row, so there is nothing to delete from the FTS table.
    pub(crate) fn put_unindexed_entry(&self, thread_id: &str, ord: i64, e: &Entry) {
        self.write_entry(thread_id, ord, e, false);
    }

    fn write_entry(&self, thread_id: &str, ord: i64, e: &Entry, replace_search: bool) {
        let tid = thread_id.to_string();
        let id = e.id().unwrap_or_default().to_string();
        let json = serde_json::to_string(e).expect("entry serializes");
        let said = searchable(e);
        self.write(move |db| {
            db.prepare_cached(
                "INSERT INTO entries(thread_id, id, ord, json) VALUES(?1, ?2, ?3, ?4)
                 ON CONFLICT(thread_id, id) DO UPDATE SET json=excluded.json",
            )?
            .execute(params![tid, id, ord, json])?;
            if let Some((text, at)) = said {
                index(db, &tid, &id, &text, at, replace_search)?;
            }
            Ok(())
        });
    }

    /// IMPORT.md: a new thread's entries, in order from `ord`, in one write. Nothing of the thread is indexed yet, so
    /// what was said is added to search without looking for an older copy to take out (an FTS table finds that by
    /// reading all of it, which made a large import slow down as it went).
    pub fn put_fresh_entries(&self, thread_id: &str, ord: i64, entries: Vec<Entry>) {
        let tid = thread_id.to_string();
        let rows: Vec<(String, String, Option<(String, i64)>)> = entries
            .iter()
            .map(|e| (e.id().unwrap_or_default().to_string(), serde_json::to_string(e).expect("entry serializes"), searchable(e)))
            .collect();
        self.write(move |db| {
            let mut put = db.prepare_cached(
                "INSERT INTO entries(thread_id, id, ord, json) VALUES(?1, ?2, ?3, ?4)
                 ON CONFLICT(thread_id, id) DO UPDATE SET json=excluded.json",
            )?;
            let mut said = db.prepare_cached("INSERT INTO said(text, thread_id, entry_id, at) VALUES(?1, ?2, ?3, ?4)")?;
            for (i, (id, json, s)) in rows.into_iter().enumerate() {
                put.execute(params![tid, id, ord + i as i64, json])?;
                if let Some((text, at)) = s {
                    said.execute(params![text, tid, id, at])?;
                }
            }
            Ok(())
        });
    }

    /// Writes entries copied from another thread (a fork), in order from `ord`.
    pub fn put_entries(&self, thread_id: &str, ord: i64, entries: Vec<Entry>) {
        for (i, e) in entries.iter().enumerate() {
            self.put_entry(thread_id, ord + i as i64, e);
        }
    }

    /// The newest `limit` entries below `below`, oldest first, and whether older ones exist.
    pub async fn entries_newest(
        &self,
        thread_id: &str,
        below: i64,
        limit: u32,
    ) -> rusqlite::Result<(Vec<Entry>, bool)> {
        self.history_newest(thread_id, below, limit, false).await
    }

    pub(crate) async fn history_newest(
        &self, thread_id: &str, below: i64, limit: u32, compact: bool,
    ) -> rusqlite::Result<(Vec<Entry>, bool)> {
        let tid = thread_id.to_string();
        self.query(Reader::History, move |db| {
            let mut st =
                db.prepare_cached("SELECT json FROM entries WHERE thread_id=?1 AND ord<?2 ORDER BY ord DESC LIMIT ?3")?;
            page(&mut st, params![tid, below, limit as i64 + 1], limit, compact)
        })
        .await
    }

    /// Up to `limit` entries just older than the entry `before`, oldest first, and whether older ones exist. `None`
    /// when there is no such entry.
    pub async fn entries_before(
        &self,
        thread_id: &str,
        before: &str,
        limit: u32,
    ) -> rusqlite::Result<Option<(Vec<Entry>, bool)>> {
        self.history_before(thread_id, before, limit, false).await
    }

    pub(crate) async fn history_before(
        &self, thread_id: &str, before: &str, limit: u32, compact: bool,
    ) -> rusqlite::Result<Option<(Vec<Entry>, bool)>> {
        let (tid, before) = (thread_id.to_string(), before.to_string());
        self.query(Reader::History, move |db| {
            let ord: Option<i64> = db
                .prepare_cached("SELECT ord FROM entries WHERE thread_id=?1 AND id=?2")?
                .query_row(params![tid, before], |r| r.get(0))
                .optional()?;
            let Some(ord) = ord else { return Ok(None) };
            let mut st =
                db.prepare_cached("SELECT json FROM entries WHERE thread_id=?1 AND ord<?2 ORDER BY ord DESC LIMIT ?3")?;
            page(&mut st, params![tid, ord, limit as i64 + 1], limit, compact).map(Some)
        })
        .await
    }

    /// Entries that match a full-text query, best first, each with who said it (the entry's `type`, and its
    /// `agentId` when an agent said it).
    pub async fn search(&self, query: String, limit: u32) -> rusqlite::Result<Vec<SaidHit>> {
        self.query(Reader::Search, move |db| {
            // The join is one-to-one. Rank and limit first so a common word doesn't
            // require an entries lookup for every matching message.
            let mut st = db.prepare_cached(
                "SELECT s.thread_id, s.entry_id, s.excerpt, s.at,
                        json_extract(e.json, '$.type'), json_extract(e.json, '$.agentId')
                 FROM (SELECT thread_id, entry_id, snippet(said, 0, '', '', '…', 16) AS excerpt,
                              at, bm25(said) AS score
                       FROM said WHERE said MATCH ?1 ORDER BY score LIMIT ?2) s
                 LEFT JOIN entries e ON e.thread_id = s.thread_id AND e.id = s.entry_id
                 ORDER BY s.score",
            )?;
            let rows = st.query_map(params![query, limit as i64], |r| {
                Ok(SaidHit {
                    thread_id: r.get(0)?,
                    entry_id: r.get(1)?,
                    snippet: r.get(2)?,
                    at: r.get(3)?,
                    kind: r.get(4)?,
                    agent_id: r.get(5)?,
                })
            })?;
            rows.collect()
        })
        .await
    }

    /// The newest entry of a thread that an agent wrote in words and finished: what an `@` mention of the thread
    /// carries (PROTOCOL-2.md).
    pub async fn last_answer(&self, thread_id: &str) -> rusqlite::Result<Option<String>> {
        let tid = thread_id.to_string();
        self.query(Reader::History, move |db| {
            let mut st = db.prepare_cached(
                "SELECT json FROM entries WHERE thread_id=?1 AND json_extract(json, '$.type')='agent'
                 AND json_extract(json, '$.state')<>'working' AND trim(json_extract(json, '$.text'))<>''
                 ORDER BY ord DESC LIMIT 1",
            )?;
            let json: Option<String> = st.query_row(params![tid], |r| r.get(0)).optional()?;
            Ok(json.and_then(|j| match serde_json::from_str::<Entry>(&j) {
                Ok(Entry::Agent(a)) => Some(a.text),
                _ => None,
            }))
        })
        .await
    }

    /// A checkpoint: where it was taken, and that `thread_id` uses it.
    pub fn put_checkpoint(&self, id: &str, place: &str, at: i64, thread_id: &str) {
        let (id, place, tid) = (id.to_string(), place.to_string(), thread_id.to_string());
        self.write(move |db| {
            db.prepare_cached("INSERT OR IGNORE INTO checkpoints(id, place, at) VALUES(?1, ?2, ?3)")?
                .execute(params![id, place, at])?;
            db.prepare_cached("INSERT OR IGNORE INTO checkpoint_users(id, thread_id) VALUES(?1, ?2)")?
                .execute(params![id, tid])?;
            Ok(())
        });
    }

    /// Another thread uses these checkpoints too (a fork's copies).
    pub fn share_checkpoints(&self, ids: Vec<String>, thread_id: &str) {
        let tid = thread_id.to_string();
        self.write(move |db| {
            for id in ids {
                db.prepare_cached("INSERT OR IGNORE INTO checkpoint_users(id, thread_id) VALUES(?1, ?2)")?
                    .execute(params![id, tid])?;
            }
            Ok(())
        });
    }

    pub async fn checkpoint_place(&self, id: &str) -> rusqlite::Result<Option<String>> {
        let id = id.to_string();
        self.read(move |db| {
            db.prepare_cached("SELECT place FROM checkpoints WHERE id=?1")?
                .query_row(params![id], |r| r.get(0))
                .optional()
        })
        .await
    }

    pub async fn checkpoints_of(&self, thread_id: &str) -> rusqlite::Result<Vec<String>> {
        let tid = thread_id.to_string();
        self.read(move |db| {
            db.prepare_cached("SELECT id FROM checkpoint_users WHERE thread_id=?1")?
                .query_map(params![tid], |r| r.get(0))?
                .collect()
        })
        .await
    }

    pub fn drop_checkpoint_user(&self, thread_id: &str) {
        let tid = thread_id.to_string();
        self.write(move |db| {
            db.prepare_cached("DELETE FROM checkpoint_users WHERE thread_id=?1")?.execute(params![tid])?;
            Ok(())
        });
    }

    pub fn drop_checkpoint_use(&self, id: &str, thread_id: &str) {
        let (id, tid) = (id.to_string(), thread_id.to_string());
        self.write(move |db| {
            db.prepare_cached("DELETE FROM checkpoint_users WHERE id=?1 AND thread_id=?2")?
                .execute(params![id, tid])?;
            Ok(())
        });
    }

    /// Of these checkpoints, those no thread uses any more; they are forgotten.
    pub async fn unused_checkpoints(&self, ids: Vec<String>) -> rusqlite::Result<Vec<String>> {
        self.read(move |db| {
            let mut out = Vec::new();
            for id in ids {
                let used: Option<i64> = db
                    .prepare_cached("SELECT 1 FROM checkpoint_users WHERE id=?1 LIMIT 1")?
                    .query_row(params![id], |r| r.get(0))
                    .optional()?;
                if used.is_none() {
                    db.prepare_cached("DELETE FROM checkpoints WHERE id=?1")?.execute(params![id])?;
                    out.push(id);
                }
            }
            Ok(out)
        })
        .await
    }

    /// The newest of a thread's messages from the person that has a checkpoint.
    pub async fn last_checkpointed(&self, thread_id: &str) -> rusqlite::Result<Option<lumen_proto::UserEntry>> {
        let tid = thread_id.to_string();
        self.query(Reader::History, move |db| {
            let mut st = db.prepare_cached(
                "SELECT json FROM entries WHERE thread_id=?1 AND json LIKE '{\"type\":\"user\"%' AND json LIKE '%\"checkpoint\":%'
                 ORDER BY ord DESC",
            )?;
            let rows = st.query_map(params![tid], |r| r.get::<_, String>(0))?;
            for json in rows {
                if let Ok(Entry::User(u)) = serde_json::from_str::<Entry>(&json?)
                    && u.checkpoint.is_some()
                {
                    return Ok(Some(u));
                }
            }
            Ok(None)
        })
        .await
    }

    pub fn put_attachment(&self, r: &crate::attach::AttachmentRec) {
        let (id, at) = (r.attachment.id.clone(), r.at);
        let json = serde_json::to_string(r).expect("attachment serializes");
        self.write(move |db| {
            db.prepare_cached("INSERT OR REPLACE INTO attachments(id, at, json) VALUES(?1, ?2, ?3)")?
                .execute(params![id, at, json])?;
            Ok(())
        });
    }

    pub fn delete_attachment(&self, id: &str) {
        let id = id.to_string();
        self.write(move |db| {
            db.prepare_cached("DELETE FROM attachments WHERE id=?1")?.execute(params![id])?;
            Ok(())
        });
    }

    pub async fn attachment(&self, id: &str) -> rusqlite::Result<Option<crate::attach::AttachmentRec>> {
        let id = id.to_string();
        self.read(move |db| {
            let json: Option<String> = db
                .prepare_cached("SELECT json FROM attachments WHERE id=?1")?
                .query_row(params![id], |r| r.get(0))
                .optional()?;
            Ok(json.and_then(|j| serde_json::from_str(&j).ok()))
        })
        .await
    }

    /// Only consulted at the storage limit. Never evict an original image still in a chat or its queue.
    pub(crate) async fn referenced_images(&self) -> rusqlite::Result<std::collections::HashSet<String>> {
        self.read(|db| {
            let mut stmt = db.prepare_cached(
                "SELECT json_extract(a.value, '$.id') FROM entries e, json_each(e.json, '$.attachments') a
                 WHERE json_extract(e.json, '$.type')='user' AND json_extract(a.value, '$.kind')='image'
                 UNION SELECT json_extract(a.value, '$.id') FROM threads t, json_each(t.json, '$.queue') q,
                 json_each(q.value, '$.attachments') a WHERE json_extract(a.value, '$.kind')='image'"
            )?;
            stmt.query_map([], |row| row.get::<_, String>(0))?.collect()
        }).await
    }

    pub async fn attachments(&self) -> rusqlite::Result<Vec<crate::attach::AttachmentRec>> {
        self.read(|db| {
            let mut st = db.prepare_cached("SELECT json FROM attachments")?;
            let rows = st.query_map([], |r| r.get::<_, String>(0))?;
            let mut out = Vec::new();
            for j in rows {
                if let Ok(r) = serde_json::from_str(&j?) {
                    out.push(r);
                }
            }
            Ok(out)
        })
        .await
    }

    pub fn put_prompt(&self, p: &lumen_proto::SavedPrompt) {
        let id = p.id.clone();
        let json = serde_json::to_string(p).expect("prompt serializes");
        self.write(move |db| {
            db.prepare_cached(
                "INSERT INTO prompts(id, json) VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET json=excluded.json",
            )?
            .execute(params![id, json])?;
            Ok(())
        });
    }

    /// A memory's own fields (the switch, its folder, its origin); its notes are rows of their own, so that a change
    /// writes one note, not the whole memory.
    pub fn put_memory(&self, m: &crate::memory::MemoryRec) {
        let id = m.project_id.clone();
        let json = serde_json::to_string(m).expect("memory serializes");
        self.write(move |db| {
            db.prepare_cached(
                "INSERT INTO memory(project_id, json) VALUES(?1, ?2) ON CONFLICT(project_id) DO UPDATE SET json=excluded.json",
            )?
            .execute(params![id, json])?;
            Ok(())
        });
    }

    pub fn delete_memory(&self, project_id: &str) {
        let id = project_id.to_string();
        self.write(move |db| {
            db.prepare_cached("DELETE FROM memory WHERE project_id=?1")?.execute(params![id])?;
            db.prepare_cached("DELETE FROM memory_notes WHERE project_id=?1")?.execute(params![id])?;
            Ok(())
        });
    }

    /// A memory's notes move to another project id (a project added again from the same folder).
    pub fn rekey_memory(&self, from: &str, to: &str) {
        let (from, to) = (from.to_string(), to.to_string());
        self.write(move |db| {
            db.prepare_cached("UPDATE memory_notes SET project_id=?2 WHERE project_id=?1")?
                .execute(params![from, to])?;
            db.prepare_cached("DELETE FROM memory WHERE project_id=?1")?.execute(params![from])?;
            Ok(())
        });
    }

    /// A note: `ord` for a new one (its place), `None` for a change, which keeps its place.
    pub fn put_memory_note(&self, project_id: &str, ord: Option<i64>, n: &lumen_proto::MemoryNote) {
        let (pid, id) = (project_id.to_string(), n.id.clone());
        let json = serde_json::to_string(n).expect("note serializes");
        self.write(move |db| {
            match ord {
                Some(ord) => db
                    .prepare_cached(
                        "INSERT OR REPLACE INTO memory_notes(project_id, id, ord, json) VALUES(?1, ?2, ?3, ?4)",
                    )?
                    .execute(params![pid, id, ord, json])?,
                None => db
                    .prepare_cached("UPDATE memory_notes SET json=?3 WHERE project_id=?1 AND id=?2")?
                    .execute(params![pid, id, json])?,
            };
            Ok(())
        });
    }

    pub fn delete_memory_note(&self, project_id: &str, id: &str) {
        let (pid, id) = (project_id.to_string(), id.to_string());
        self.write(move |db| {
            db.prepare_cached("DELETE FROM memory_notes WHERE project_id=?1 AND id=?2")?.execute(params![pid, id])?;
            Ok(())
        });
    }

    /// The notes' places, in this order.
    pub fn order_memory_notes(&self, project_id: &str, ids: Vec<String>) {
        let pid = project_id.to_string();
        self.write(move |db| {
            let mut q = db.prepare_cached("UPDATE memory_notes SET ord=?3 WHERE project_id=?1 AND id=?2")?;
            for (i, id) in ids.iter().enumerate() {
                q.execute(params![pid, id, i as i64])?;
            }
            Ok(())
        });
    }

    pub fn delete_prompt(&self, id: &str) {
        let id = id.to_string();
        self.write(move |db| {
            db.prepare_cached("DELETE FROM prompts WHERE id=?1")?.execute(params![id])?;
            Ok(())
        });
    }

    /// Writes an agent entry from a reference, without copying it into an [`Entry`] first.
    pub fn put_agent_entry(&self, thread_id: &str, ord: i64, e: &lumen_proto::AgentEntry) {
        // The same internally tagged object as Entry::Agent, serialized in one pass.
        #[derive(serde::Serialize)]
        #[serde(tag = "type", rename_all = "camelCase")]
        enum BorrowedEntry<'a> {
            Agent(&'a lumen_proto::AgentEntry),
        }
        let json = serde_json::to_string(&BorrowedEntry::Agent(e)).expect("entry serializes");
        let (tid, id) = (thread_id.to_string(), e.id.clone());
        self.write(move |db| {
            db.prepare_cached(
                "INSERT INTO entries(thread_id, id, ord, json) VALUES(?1, ?2, ?3, ?4)
                 ON CONFLICT(thread_id, id) DO UPDATE SET json=excluded.json",
            )?
            .execute(params![tid, id, ord, json])?;
            Ok(())
        });
    }

    /// A thread's entries with a position below `below`, oldest first.
    pub async fn entries(&self, thread_id: &str, below: i64) -> rusqlite::Result<Vec<Entry>> {
        let tid = thread_id.to_string();
        self.query(Reader::History, move |db| {
            let mut st = db.prepare_cached("SELECT json FROM entries WHERE thread_id=?1 AND ord<?2 ORDER BY ord")?;
            read_entries(&mut st, params![tid, below])
        })
        .await
    }

    pub async fn entry(&self, thread_id: &str, id: &str) -> rusqlite::Result<Option<Entry>> {
        let (tid, id) = (thread_id.to_string(), id.to_string());
        self.query(Reader::History, move |db| {
            db.prepare_cached("SELECT json FROM entries WHERE thread_id=?1 AND id=?2")?
                .query_row(params![tid, id], read_entry)
                .optional()
                .map(Option::flatten)
        })
        .await
    }

    pub fn put_grant(&self, scope: &str, owner: &str, tool: &str, key: &str) {
        let v = [scope, owner, tool, key].map(str::to_string);
        self.write(move |db| {
            db.prepare_cached("INSERT OR IGNORE INTO grants(scope, owner, tool, key) VALUES(?1, ?2, ?3, ?4)")?
                .execute(params![v[0], v[1], v[2], v[3]])?;
            Ok(())
        });
    }

    /// PROJECTS.md: an Always Allowed answer taken back.
    pub fn delete_grant(&self, scope: &str, owner: &str, tool: &str, key: &str) {
        let v = [scope, owner, tool, key].map(str::to_string);
        self.write(move |db| {
            db.prepare_cached("DELETE FROM grants WHERE scope=?1 AND owner=?2 AND tool=?3 AND key=?4")?
                .execute(params![v[0], v[1], v[2], v[3]])?;
            Ok(())
        });
    }

    pub fn set_viewed(&self, thread_id: &str, path: &str, mark: Option<String>) {
        let (tid, path) = (thread_id.to_string(), path.to_string());
        self.write(move |db| {
            match mark {
                Some(m) => db
                    .prepare_cached(
                        "INSERT INTO viewed(thread_id, path, mark) VALUES(?1, ?2, ?3)
                         ON CONFLICT(thread_id, path) DO UPDATE SET mark=excluded.mark",
                    )?
                    .execute(params![tid, path, m])?,
                None => db
                    .prepare_cached("DELETE FROM viewed WHERE thread_id=?1 AND path=?2")?
                    .execute(params![tid, path])?,
            };
            Ok(())
        });
    }

    pub async fn viewed(&self, thread_id: &str) -> rusqlite::Result<Vec<(String, String)>> {
        let tid = thread_id.to_string();
        self.read(move |db| {
            let mut st = db.prepare_cached("SELECT path, mark FROM viewed WHERE thread_id=?1")?;
            let rows = st.query_map(params![tid], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect()
        })
        .await
    }
}

fn load(db: &Connection) -> rusqlite::Result<Loaded> {
    let meta = |key: &str| -> rusqlite::Result<Option<String>> {
        db.query_row("SELECT value FROM meta WHERE key=?1", [key], |r| r.get(0)).optional()
    };
    let machine_id = meta("machineId")?;
    let remote_enabled = meta("remoteEnabled")?.as_deref() == Some("1");
    let remote_port = meta("remotePort")?.and_then(|p| p.parse().ok());
    let relay = meta("relay")?.filter(|r| !r.is_empty());
    let settings = meta("settings")?;
    let pq_links = meta("pqLinks")?;
    let mut devices = Vec::new();
    for json in db.prepare("SELECT json FROM devices")?.query_map([], |r| r.get::<_, String>(0))? {
        match serde_json::from_str(&json?) {
            Ok(d) => devices.push(d),
            Err(e) => eprintln!("lumen-engine: a device could not be read: {e}"),
        }
    }
    let mut projects = Vec::new();
    for json in db.prepare("SELECT json FROM projects")?.query_map([], |r| r.get::<_, String>(0))? {
        match serde_json::from_str(&json?) {
            Ok(p) => projects.push(p),
            Err(e) => eprintln!("lumen-engine: a project could not be read: {e}"),
        }
    }
    let mut threads = Vec::new();
    for json in db.prepare("SELECT json FROM threads")?.query_map([], |r| r.get::<_, String>(0))? {
        match serde_json::from_str(&json?) {
            Ok(t) => threads.push(t),
            Err(e) => eprintln!("lumen-engine: a thread could not be read: {e}"),
        }
    }
    let grants = db
        .prepare("SELECT scope, owner, tool, key FROM grants")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut prompts = Vec::new();
    for json in db.prepare("SELECT json FROM prompts")?.query_map([], |r| r.get::<_, String>(0))? {
        if let Ok(p) = serde_json::from_str(&json?) {
            prompts.push(p);
        }
    }
    let mut memories: Vec<crate::memory::MemoryRec> = Vec::new();
    for json in db.prepare("SELECT json FROM memory")?.query_map([], |r| r.get::<_, String>(0))? {
        match serde_json::from_str(&json?) {
            Ok(m) => memories.push(m),
            Err(e) => eprintln!("lumen-engine: a project's memory could not be read: {e}"),
        }
    }
    for row in db
        .prepare("SELECT project_id, json FROM memory_notes ORDER BY project_id, ord, id")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
    {
        let (pid, json) = row?;
        match (memories.iter_mut().find(|m| m.project_id == pid), serde_json::from_str(&json)) {
            (Some(m), Ok(n)) => m.notes.push(n),
            (_, Err(e)) => eprintln!("lumen-engine: a memory's note could not be read: {e}"),
            (None, _) => {}
        }
    }
    let mut commands = Vec::new();
    for row in db
        .prepare("SELECT key, value FROM meta WHERE key LIKE 'commands:%'")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
    {
        let (k, v) = row?;
        if let Ok(list) = serde_json::from_str(&v) {
            commands.push((k["commands:".len()..].to_string(), list));
        }
    }
    // A database from before search: what was said is indexed once.
    if meta("searchIndexed")?.is_none() {
        let mut rows = Vec::new();
        for row in db
            .prepare("SELECT thread_id, id, json FROM entries")?
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
        {
            rows.push(row?);
        }
        db.execute_batch("BEGIN")?;
        for (tid, id, json) in rows {
            if let Some((text, at)) = serde_json::from_str::<Entry>(&json).ok().as_ref().and_then(searchable) {
                index(db, &tid, &id, &text, at, true)?;
            }
        }
        db.execute("INSERT OR REPLACE INTO meta(key, value) VALUES('searchIndexed', '1')", [])?;
        db.execute_batch("COMMIT")?;
    }
    Ok(Loaded {
        prompts,
        commands,
        acp_models: meta("acpModels")?,
        machine_id,
        remote_enabled,
        remote_port,
        relay,
        settings,
        devices,
        pq_links,
        projects,
        threads,
        memories,
        grants,
    })
}

/// What search finds in an entry: a person's words, or a reply's text once it has ended. Capped at 256 KB.
fn searchable(e: &Entry) -> Option<(String, i64)> {
    let (text, at) = match e {
        Entry::User(u) => (u.text.as_str(), u.at),
        Entry::Agent(a) if a.state != lumen_proto::AgentEntryState::Working => (a.text.as_str(), a.at),
        _ => return None,
    };
    if text.trim().is_empty() {
        return None;
    }
    let mut t = text.to_string();
    crate::util::cap_bytes(&mut t, 256 * 1024);
    Some((t, at))
}

fn index(db: &Connection, tid: &str, id: &str, text: &str, at: i64, replace: bool) -> rusqlite::Result<()> {
    if replace {
        // Both identifiers are UNINDEXED in FTS5. This scans all the user's history.
        db.prepare_cached("DELETE FROM said WHERE thread_id=?1 AND entry_id=?2")?.execute(params![tid, id])?;
    }
    db.prepare_cached("INSERT INTO said(text, thread_id, entry_id, at) VALUES(?1, ?2, ?3, ?4)")?
        .execute(params![text, tid, id, at])?;
    Ok(())
}

// Parse while the SQLite row is alive. Large command outputs need no intermediate String.
// Keep skipping malformed entries and propagating database / column errors.
fn read_entry(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<Entry>> {
    Ok(serde_json::from_str(row.get_ref(0)?.as_str()?).ok())
}

fn read_entries(st: &mut rusqlite::Statement<'_>, p: impl rusqlite::Params) -> rusqlite::Result<Vec<Entry>> {
    let mut rows = st.query(p)?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        if let Some(entry) = read_entry(row)? {
            out.push(entry);
        }
    }
    Ok(out)
}

/// Reads a page queried newest first with one row more than `limit`: oldest first, and whether there were more.
fn page(
    st: &mut rusqlite::CachedStatement<'_>,
    p: impl rusqlite::Params,
    limit: u32,
    compact: bool,
) -> rusqlite::Result<(Vec<Entry>, bool)> {
    // Don't decode the next multi-megabyte reply just to discover that
    // there's more. Always admit one row so a large reply can't block paging.
    let mut remaining: usize = if compact { 3 << 20 } else { usize::MAX };
    let mut rows = st.query(p)?;
    let mut out = Vec::new();
    let mut more = false;
    while let Some(row) = rows.next()? {
        let len = row.get_ref(0)?.as_str()?.len();
        if out.len() == limit as usize || (!out.is_empty() && len > remaining) {
            more = true;
            break;
        }
        if let Some(mut entry) = read_entry(row)? {
            if compact { crate::extras::compact_entry(&mut entry); }
            remaining = remaining.saturating_sub(len);
            out.push(entry);
        }
    }
    out.reverse();
    Ok((out, more))
}

#[cfg(test)]
mod release_tests {
    use super::*;
    use lumen_proto::{AgentEntry, AgentEntryState, UserEntry};

    #[tokio::test]
    async fn first_index_and_edits_keep_one_search_hit_and_preserve_paging() {
        let (store, _) = Store::open(Path::new(":memory:")).unwrap();
        let user = Entry::User(UserEntry::new("u".into(), 10, "needle one".into()));
        store.put_unindexed_entry("t", 0, &user);
        let mut reply: AgentEntry = serde_json::from_value(serde_json::json!({
            "id": "a", "at": 11, "agentId": "fake", "state": "working", "steps": [],
            "text": "needle two\n\"日本語\""
        })).unwrap();
        store.put_agent_entry("t", 1, &reply);
        assert_eq!(store.entry("t", "a").await.unwrap(), Some(Entry::Agent(reply.clone())));
        assert_eq!(store.search("needle".into(), 10).await.unwrap().len(), 1);
        reply.state = AgentEntryState::Done;
        store.put_unindexed_entry("t", 1, &Entry::Agent(reply.clone()));
        assert_eq!(store.search("needle".into(), 10).await.unwrap().len(), 2);
        reply.text = "replacement".into();
        let edited = Entry::Agent(reply);
        store.put_entry("t", 1, &edited);
        store.put_entry("t", 1, &edited);
        assert_eq!(store.search("needle".into(), 10).await.unwrap().len(), 1);
        assert_eq!(store.search("replacement".into(), 10).await.unwrap().len(), 1);
        assert_eq!(store.entries_newest("t", 2, 1).await.unwrap(), (vec![edited], true));
        assert_eq!(store.entries_before("t", "a", 1).await.unwrap(), Some((vec![user], false)));
    }
}
