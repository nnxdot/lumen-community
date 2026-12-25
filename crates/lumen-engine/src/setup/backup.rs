//! Backups, Restore and Reset Workspace (`docs/HEALTH.md`, CONNECT-46).
//!
//! A backup is one file she keeps: a copy of Lumen's database (projects, threads and their messages, settings,
//! saved prompts, memory, schedules, bots) made with SQLite's own `VACUUM INTO`, with what reaches this computer taken
//! out (pairings, the relay's address and keys, the sendIds) and a small table saying what it holds. One is made every
//! day while there are threads (kept a week, then one a week for a month), and when she asks. The files of her
//! projects, and the pictures and files attached in threads, are never in it.
//!
//! Restore and Reset never change the database under a running engine: each makes a backup of what is there now
//! (listed, so one Restore takes it back), leaves a note for the next start, and the engine restarts; the start
//! carries the note out before the database is opened.

use std::path::{Path, PathBuf};

use lumen_proto::*;
use rusqlite::{Connection, OpenFlags, params};
use serde::{Deserialize, Serialize};

use crate::{
    engine::{ApiError, ApiResult, Engine},
    util::now_ms,
};

pub const DIR: &str = "backups";
pub const EXT: &str = "lumenbackup";
/// The note a Restore or a Reset leaves for the next start.
const NOTE: &str = "backup-next-start.json";
const DB: &str = "lumen-next.db";
/// Tables never carried in a backup, nor written by a Restore: who reaches this computer, and what is done once.
const NOT_CARRIED: &[&str] = &["devices", "once_ids", "lumen_backup"];
/// What Reset Workspace empties: projects and threads and what belongs to them.
const RESET: &[&str] = &[
    "projects",
    "threads",
    "entries",
    "viewed",
    "memory",
    "memory_notes",
    "attachments",
    "checkpoints",
    "checkpoint_users",
    "said",
    "schedules",
    "schedule_runs",
];
const AUTO_DAYS: i64 = 7;
const WEEKLY_DAYS: i64 = 30;
const HAND_MOST: usize = 20;
const BEFORE_MOST: usize = 5;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    /// `restore` or `reset`.
    act: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    at: Time,
}

fn why_word(w: BackupWhy) -> &'static str {
    w.as_str()
}

fn why_of(s: &str) -> BackupWhy {
    serde_json::from_value(serde_json::Value::String(s.into())).unwrap_or(BackupWhy::Hand)
}

fn suffix(w: BackupWhy) -> &'static str {
    match w {
        BackupWhy::Auto => "-daily",
        BackupWhy::BeforeRestore => "-before-restore",
        BackupWhy::BeforeReset => "-before-reset",
        BackupWhy::Kept => "-kept",
        _ => "",
    }
}

/// A backup's id is a plain file name in `backups`; anything else is refused.
fn file_of(home: &Path, id: &str) -> ApiResult<PathBuf> {
    let plain = !id.is_empty()
        && !id.contains(['/', '\\', ':'])
        && !id.starts_with('.')
        && id.ends_with(&format!(".{EXT}"));
    let p = home.join(DIR).join(id);
    if !plain || !p.is_file() {
        return Err(ApiError::new(ErrorCode::NotFound, "no such backup"));
    }
    Ok(p)
}

fn counts(db: &Connection, schema: &str) -> BackupCounts {
    let n = |sql: &str| db.query_row(&sql.replace("S.", &format!("{schema}.")), [], |r| r.get::<_, i64>(0)).unwrap_or(0) as u32;
    BackupCounts {
        projects: n("SELECT count(*) FROM S.projects"),
        threads: n("SELECT count(*) FROM S.threads"),
        messages: n("SELECT count(*) FROM S.entries WHERE json LIKE '{\"type\":\"user\"%' OR json LIKE '{\"type\":\"agent\"%'"),
    }
}

/// What a backup file says it is, or `None` when it is not one of Lumen's.
pub fn read(path: &Path) -> Option<BackupInfo> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()?;
    let get = |k: &str| db.query_row("SELECT value FROM lumen_backup WHERE key = ?1", [k], |r| r.get::<_, String>(0)).ok();
    if get("madeBy").as_deref() != Some("lumen-next") {
        return None;
    }
    let num = |k: &str| get(k).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    Some(BackupInfo {
        id: path.file_name()?.to_string_lossy().into_owned(),
        at: num("at"),
        bytes: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
        why: why_of(&get("why").unwrap_or_default()),
        counts: BackupCounts { projects: num("projects") as u32, threads: num("threads") as u32, messages: num("messages") as u32 },
        version: get("version").unwrap_or_default(),
    })
}

/// Every backup, newest first.
pub fn list(home: &Path) -> Vec<BackupInfo> {
    let mut out: Vec<BackupInfo> = std::fs::read_dir(home.join(DIR))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == EXT))
        .filter_map(|e| read(&e.path()))
        .collect();
    out.sort_by(|a, b| b.at.cmp(&a.at).then(b.id.cmp(&a.id)));
    out
}

/// Makes a backup of the database at `home` (the engine's writes flushed first, or none running) into `backups`.
pub fn make(home: &Path, why: BackupWhy) -> Result<BackupInfo, String> {
    let dir = home.join(DIR);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let at = now_ms();
    let stem = format!("lumen-{}{}", super::health::stamp(at), suffix(why));
    let mut name = format!("{stem}.{EXT}");
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{stem}-{n}.{EXT}");
        n += 1;
    }
    let tmp = dir.join(format!(".{name}.making"));
    let _ = std::fs::remove_file(&tmp);
    let made = (|| -> rusqlite::Result<()> {
        let src = Connection::open_with_flags(home.join(DB), OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        src.busy_timeout(std::time::Duration::from_secs(5))?;
        src.execute("VACUUM INTO ?1", [tmp.to_string_lossy()])?;
        drop(src);
        let b = Connection::open(&tmp)?;
        for t in NOT_CARRIED {
            if has_table(&b, "main", t) {
                b.execute_batch(&format!("DELETE FROM \"{t}\";"))?;
            }
        }
        // Of the database's own notes only the settings travel (the relay's address and keys never do).
        b.execute("DELETE FROM meta WHERE key <> 'settings'", [])?;
        let c = counts(&b, "main");
        b.execute_batch("CREATE TABLE lumen_backup(key TEXT PRIMARY KEY, value TEXT NOT NULL);")?;
        let put = |k: &str, v: String| b.execute("INSERT INTO lumen_backup(key, value) VALUES(?1, ?2)", params![k, v]);
        put("madeBy", "lumen-next".into())?;
        put("at", at.to_string())?;
        put("why", why_word(why).into())?;
        put("version", env!("CARGO_PKG_VERSION").into())?;
        put("projects", c.projects.to_string())?;
        put("threads", c.threads.to_string())?;
        put("messages", c.messages.to_string())?;
        b.execute_batch("VACUUM;")?;
        Ok(())
    })();
    if let Err(e) = made {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    private(&tmp);
    std::fs::rename(&tmp, dir.join(&name)).map_err(|e| e.to_string())?;
    prune(home);
    read(&dir.join(&name)).ok_or_else(|| "the backup could not be read back".into())
}

/// Readable by this user alone, as the rest of the data folder.
fn private(p: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600));
    }
    let _ = p;
}

fn has_table(db: &Connection, schema: &str, name: &str) -> bool {
    db.query_row(&format!("SELECT count(*) FROM {schema}.sqlite_master WHERE type = 'table' AND name = ?1"), [name], |r| {
        r.get::<_, i64>(0)
    })
    .unwrap_or(0)
        > 0
}

/// Daily backups: every one from the last week, then one a week for a month. By hand: the last 20. Made before a
/// Restore or a Reset: the last 5 of each. A file she brought is never taken out by itself.
pub fn prune(home: &Path) {
    let all = list(home);
    let now = now_ms();
    let mut gone: Vec<&BackupInfo> = Vec::new();
    let mut weeks: Vec<i64> = Vec::new();
    for b in all.iter().filter(|b| b.why == BackupWhy::Auto) {
        let age = now - b.at;
        if age <= AUTO_DAYS * 86_400_000 {
            continue;
        }
        let week = b.at.div_euclid(7 * 86_400_000);
        if age > WEEKLY_DAYS * 86_400_000 || weeks.contains(&week) {
            gone.push(b);
        } else {
            weeks.push(week);
        }
    }
    for (why, most) in [(BackupWhy::Hand, HAND_MOST), (BackupWhy::BeforeRestore, BEFORE_MOST), (BackupWhy::BeforeReset, BEFORE_MOST)] {
        gone.extend(all.iter().filter(|b| b.why == why).skip(most));
    }
    for b in gone {
        let _ = std::fs::remove_file(home.join(DIR).join(&b.id));
    }
}

/// At the engine's start, before the database opens: a Restore or a Reset that was asked for. Says what it did, or
/// why it did nothing, for the log.
pub fn at_start(home: &Path) -> Option<String> {
    let note_path = home.join(NOTE);
    let text = std::fs::read_to_string(&note_path).ok()?;
    let _ = std::fs::remove_file(&note_path);
    let note: Note = serde_json::from_str(&text).ok()?;
    let r = match note.act.as_str() {
        "restore" => note
            .id
            .as_deref()
            .ok_or_else(|| "no backup named".to_string())
            .and_then(|id| file_of(home, id).map_err(|e| e.message))
            .and_then(|f| restore_into(home, &f).map_err(|e| e.to_string()))
            .map(|_| format!("restored the backup {}", note.id.as_deref().unwrap_or(""))),
        "reset" => reset_now(home).map(|_| "reset the workspace".to_string()).map_err(|e| e.to_string()),
        _ => Err("an unknown note".into()),
    };
    Some(match r {
        Ok(s) => s,
        Err(e) => format!("a restore or reset could not be done ({e}); the workspace is as it was"),
    })
}

/// The backup's tables in place of the database's, in one transaction: every table the backup carries that this
/// database has, by the columns both have. Pairings, the relay and the sendIds stay as they are.
fn restore_into(home: &Path, file: &Path) -> rusqlite::Result<()> {
    let db = Connection::open(home.join(DB))?;
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    db.execute("ATTACH DATABASE ?1 AS b", [file.to_string_lossy()])?;
    let tables: Vec<(String, String)> = {
        let mut q = db.prepare("SELECT name, coalesce(sql, '') FROM b.sqlite_master WHERE type = 'table'")?;
        q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.collect::<Result<_, _>>()?
    };
    let virtuals: Vec<String> =
        tables.iter().filter(|(_, s)| s.to_uppercase().starts_with("CREATE VIRTUAL")).map(|(n, _)| n.clone()).collect();
    db.execute_batch("BEGIN IMMEDIATE;")?;
    let done = (|| -> rusqlite::Result<()> {
        for (t, _) in &tables {
            let shadow = virtuals.iter().any(|v| t.starts_with(&format!("{v}_")));
            if t.starts_with("sqlite_") || shadow || NOT_CARRIED.contains(&t.as_str()) || !has_table(&db, "main", t) {
                continue;
            }
            if t == "meta" {
                db.execute("DELETE FROM main.meta WHERE key = 'settings'", [])?;
                db.execute("INSERT INTO main.meta(key, value) SELECT key, value FROM b.meta WHERE key = 'settings'", [])?;
                continue;
            }
            let cols = |schema: &str| -> rusqlite::Result<Vec<String>> {
                if virtuals.contains(t) {
                    return Ok(Vec::new());
                }
                let mut q = db.prepare(&format!("PRAGMA {schema}.table_info(\"{t}\")"))?;
                q.query_map([], |r| r.get::<_, String>(1))?.collect()
            };
            let (mine, theirs) = (cols("main")?, cols("b")?);
            db.execute_batch(&format!("DELETE FROM main.\"{t}\";"))?;
            if virtuals.contains(t) {
                db.execute_batch(&format!("INSERT INTO main.\"{t}\" SELECT * FROM b.\"{t}\";"))?;
            } else {
                let both: Vec<String> = mine.into_iter().filter(|c| theirs.contains(c)).map(|c| format!("\"{c}\"")).collect();
                if both.is_empty() {
                    continue;
                }
                let list = both.join(", ");
                db.execute_batch(&format!("INSERT INTO main.\"{t}\"({list}) SELECT {list} FROM b.\"{t}\";"))?;
            }
        }
        Ok(())
    })();
    match done {
        Ok(()) => db.execute_batch("COMMIT;")?,
        Err(e) => {
            let _ = db.execute_batch("ROLLBACK;");
            return Err(e);
        }
    }
    db.execute_batch("DETACH DATABASE b;")?;
    Ok(())
}

/// Projects and threads and what belongs to them, emptied. Settings, saved prompts, bots and pairings stay; the
/// files of her projects are never touched.
fn reset_now(home: &Path) -> rusqlite::Result<()> {
    let db = Connection::open(home.join(DB))?;
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    db.execute_batch("BEGIN IMMEDIATE;")?;
    for t in RESET {
        if has_table(&db, "main", t) {
            db.execute_batch(&format!("DELETE FROM \"{t}\";"))?;
        }
    }
    db.execute_batch("COMMIT;")
}

impl Engine {
    /// A backup now (the store flushed by the caller).
    pub(crate) fn backup_make(&self, why: BackupWhy) -> ApiResult<BackupInfo> {
        make(&self.home, why).map_err(|e| ApiError::new(ErrorCode::Internal, format!("the backup could not be made: {e}")))
    }

    pub(crate) fn workspace_counts(&self) -> BackupCounts {
        Connection::open_with_flags(self.home.join(DB), OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
            .map(|db| counts(&db, "main"))
            .unwrap_or_default()
    }

    pub(crate) fn backup_look(&self, id: &str) -> ApiResult<BackupLook> {
        let f = file_of(&self.home, id)?;
        let backup = read(&f).ok_or_else(|| ApiError::bad("this is not a backup of Lumen's"))?;
        Ok(BackupLook {
            backup,
            now: self.workspace_counts(),
            kept_as: format!("lumen-{}{}.{EXT}", super::health::stamp(now_ms()), suffix(BackupWhy::BeforeRestore)),
            working: self.working_now(),
        })
    }

    /// Makes a backup of what is here now, then leaves the note; the caller asks for the restart.
    pub(crate) fn backup_restore(&self, id: &str) -> ApiResult<()> {
        let f = file_of(&self.home, id)?;
        read(&f).ok_or_else(|| ApiError::bad("this is not a backup of Lumen's"))?;
        self.backup_make(BackupWhy::BeforeRestore)?;
        self.note(Note { act: "restore".into(), id: Some(id.into()), at: now_ms() })
    }

    pub(crate) fn backup_reset(&self) -> ApiResult<()> {
        self.backup_make(BackupWhy::BeforeReset)?;
        self.note(Note { act: "reset".into(), id: None, at: now_ms() })
    }

    fn note(&self, n: Note) -> ApiResult<()> {
        super::health::write_atomic(&self.home.join(NOTE), serde_json::to_string(&n).expect("note").as_bytes())
            .map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))
    }

    /// A copy of a backup into a folder she chose, never over a file that is there.
    pub(crate) fn backup_save(&self, id: &str, folder: &Path) -> ApiResult<BackupSaveReply> {
        let f = file_of(&self.home, id)?;
        if !folder.is_absolute() || !folder.is_dir() {
            return Err(ApiError::new(ErrorCode::NotFound, "no such folder"));
        }
        let stem = id.trim_end_matches(&format!(".{EXT}"));
        let mut to = folder.join(id);
        let mut n = 2;
        while to.exists() {
            to = folder.join(format!("{stem}-{n}.{EXT}"));
            n += 1;
        }
        std::fs::copy(&f, &to).map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
        Ok(BackupSaveReply { path: crate::proc::display_path(&to) })
    }

    /// A backup file she kept, brought into the list (as a copy; the file she picked is left as it is).
    pub(crate) fn backup_import(&self, path: &Path) -> ApiResult<BackupInfo> {
        if !path.is_absolute() || !path.is_file() {
            return Err(ApiError::new(ErrorCode::NotFound, "no such file"));
        }
        let info = read(path).ok_or_else(|| ApiError::bad("this file is not a backup of Lumen's"))?;
        let dir = self.home.join(DIR);
        std::fs::create_dir_all(&dir).map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
        let stem = format!("lumen-{}{}", super::health::stamp(info.at), suffix(BackupWhy::Kept));
        let mut name = format!("{stem}.{EXT}");
        let mut n = 2;
        while dir.join(&name).exists() {
            name = format!("{stem}-{n}.{EXT}");
            n += 1;
        }
        let to = dir.join(&name);
        std::fs::copy(path, &to).map_err(|e| ApiError::new(ErrorCode::Internal, e.to_string()))?;
        private(&to);
        let ok = Connection::open(&to)
            .and_then(|db| db.execute("UPDATE lumen_backup SET value = 'kept' WHERE key = 'why'", []))
            .is_ok();
        if !ok {
            let _ = std::fs::remove_file(&to);
            return Err(ApiError::bad("this file is not a backup of Lumen's"));
        }
        read(&to).ok_or_else(|| ApiError::bad("this file is not a backup of Lumen's"))
    }
}
