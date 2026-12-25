//! r27-usage (Sam's answer 2 of 2026-12-07, "Yes read Opencode sign in files"): OpenCode Go's meters for someone whose
//! OpenCode has only a Go key. OpenCode's own report (`/api/experimental/usage/limits`, `agents/opencode.rs`) comes
//! first; it answers `data: null` without a Console sign-in, and then these meters are read as round 23 read them
//! (commit 4c6cc4ff0, taken out in round 24's cd59c4736) and as old Lumen read them (`opencode_go_limits` in
//! `Server/lumen-server.py`): `GET https://opencode.ai/zen/go/v1/usage` with the Go key as a bearer token answers
//! `{"usage": {"rolling"|"weekly"|"monthly": {"status", "percent" (0 to 100), "resetsAt" (ISO 8601)}}}`; 401 (an
//! unknown or expired key) or 403 (no Go plan) passes to the next key.
//!
//! The key is the one OpenCode itself uses, read **read-only** from its own data folder (`$XDG_DATA_HOME/opencode`,
//! else `~/.local/share/opencode`: the same place on a Mac, a PC and Linux, as OpenCode keeps it). OpenCode 2 keeps its
//! sign-ins in its database (`opencode.db`, or the file `OPENCODE_DB` names, table `credential`: `integration_id`,
//! `value` as JSON, `active`, `time_created`); older versions in `auth.json`. In order: the active `opencode-go` key in
//! the database (`{"type": "key", "key"}`), the `opencode` (Zen) key there, `auth.json`'s `opencode-go`
//! (`{"type": "api", "key"}`), else `OPENCODE_API_KEY`; and last a Console sign-in's access token (`opencode`,
//! `{"type": "oauth", "access", "expires"}`) while it has not expired (OpenCode renews it; Lumen never does). Nothing
//! of OpenCode's is ever written. A key is sent nowhere but to the usage address, never logged (the HTTP client's
//! errors name the host only), never kept, and never sent to the app or the phone: only the meters leave the engine.
//!
//! In an engine that calls only stand-ins (the fake agent: every test and checker) the person's own OpenCode files and
//! environment are never read: only a test's home (`line_turn::set_user_home_for_tests`) or an instance's own folder.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use lumen_proto::{UsageWindow, UsageWindowName};
use serde_json::Value;

/// The real address (`Services::opencode_go`, `LUMEN_NEXT_OPENCODE_GO_API`; a test sets its stand-in there).
pub const USAGE_URL: &str = "https://opencode.ai/zen/go/v1/usage";
/// A credential made for some other OpenCode server is not one opencode.ai knows.
const CONSOLE: &str = "https://opencode.ai/console";
const ASK_TIME: Duration = Duration::from_secs(10);

/// Where the meters are asked for, and whether only this computer may be called.
#[derive(Debug, Clone)]
pub struct GoReach {
    pub url: String,
    pub standins_only: bool,
}

/// OpenCode's data folder (`…/opencode`). `own` reads an instance's or the agent's own values (they win); the
/// computer's environment counts only where the engine may read the person's files (`person`).
pub fn data_folder(own: &dyn Fn(&str) -> Option<String>, person: bool) -> Option<PathBuf> {
    let abs = |v: Option<String>| v.map(PathBuf::from).filter(|p| p.is_absolute());
    if let Some(x) = abs(own("XDG_DATA_HOME")) {
        return Some(x.join("opencode"));
    }
    let overridden = super::line_turn::user_home_overridden();
    if !overridden && !person {
        return None;
    }
    if !overridden && let Some(x) = abs(std::env::var("XDG_DATA_HOME").ok()) {
        return Some(x.join("opencode"));
    }
    super::line_turn::user_home().map(|h| h.join(".local").join("share").join("opencode"))
}

/// The active key of one integration in OpenCode's database, opened read-only; `None` where there is none, it is
/// another server's, or the database can't be read.
fn stored(db: &rusqlite::Connection, integration: &str) -> Option<String> {
    let value: String = db
        .query_row(
            "SELECT value FROM credential WHERE integration_id = ?1 AND active IS NOT 0 \
             ORDER BY active DESC, time_created DESC, id DESC LIMIT 1",
            [integration],
            |r| r.get(0),
        )
        .ok()?;
    let v: Value = serde_json::from_str(&value).ok()?;
    if let Some(server) = v["metadata"]["server"].as_str()
        && server.trim_end_matches('/') != CONSOLE
    {
        return None;
    }
    if v["type"] != "key" {
        return None;
    }
    v["key"].as_str().map(str::trim).filter(|k| !k.is_empty()).map(str::to_string)
}

/// A Console sign-in's access token (`opencode`, `{"type": "oauth", "access", "expires"}`) while it is good at `now`
/// (milliseconds); a row with no expiry is taken as good. `None` for any other row, another server's, or none.
fn signed_in_token(db: &rusqlite::Connection, now: i64) -> Option<String> {
    let mut q = db
        .prepare(
            "SELECT value FROM credential WHERE integration_id = 'opencode' AND active IS NOT 0 \
             ORDER BY active DESC, time_created DESC, id DESC",
        )
        .ok()?;
    let rows: Vec<String> = q.query_map([], |r| r.get(0)).ok()?.flatten().collect();
    rows.iter().find_map(|value| {
        let v: Value = serde_json::from_str(value).ok()?;
        if v["type"] != "oauth" {
            return None;
        }
        if let Some(server) = v["metadata"]["server"].as_str()
            && server.trim_end_matches('/') != CONSOLE
        {
            return None;
        }
        if v["expires"].as_i64().is_some_and(|t| t <= now) {
            return None;
        }
        v["access"].as_str().map(str::trim).filter(|k| !k.is_empty()).map(str::to_string)
    })
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// OpenCode's keys here that may carry the Go plan, Go's own first, without repeats (`opencode_go_keys`). `folder` is
/// OpenCode's data folder; `env` the variables that count (`OPENCODE_API_KEY`, `OPENCODE_DB`).
pub fn keys(folder: Option<&Path>, env: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    keys_at(folder, env, now_ms())
}

fn keys_at(folder: Option<&Path>, env: &dyn Fn(&str) -> Option<String>, now: i64) -> Vec<String> {
    let (mut db_go, mut db_zen, mut console) = (None, None, None);
    let mut auth_go = None;
    if let Some(folder) = folder {
        let name = env("OPENCODE_DB").filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "opencode.db".into());
        let file = folder.join(name);
        if file.is_file() {
            let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
            if let Ok(db) = rusqlite::Connection::open_with_flags(&file, flags) {
                let _ = db.busy_timeout(Duration::from_secs(1));
                db_go = stored(&db, "opencode-go");
                db_zen = stored(&db, "opencode");
                console = signed_in_token(&db, now);
            }
        }
        if let Some(v) =
            std::fs::read(folder.join("auth.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        {
            let e = &v["opencode-go"];
            if e["type"] == "api" {
                auth_go = e["key"].as_str().map(str::trim).filter(|k| !k.is_empty()).map(str::to_string);
            }
        }
    }
    let go = auth_go.or_else(|| env("OPENCODE_API_KEY").map(|k| k.trim().to_string()).filter(|k| !k.is_empty()));
    let own = db_go.clone().or_else(|| go.clone());
    let mut out: Vec<String> = Vec::new();
    for k in [own, db_zen, db_go, go, console].into_iter().flatten() {
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

/// The usage reply as windows: the rolling five hours, the week and the month, each only where it is in the reply.
pub fn limits_from(body: &Value) -> Vec<UsageWindow> {
    let usage = &body["usage"];
    [("rolling", UsageWindowName::FiveHours), ("weekly", UsageWindowName::Week), ("monthly", UsageWindowName::Month)]
        .into_iter()
        .filter_map(|(k, name)| {
            let m = &usage[k];
            let pct = m["percent"].as_f64()?;
            let resets_at = match &m["resetsAt"] {
                Value::String(s) => super::antigravity::rfc3339_ms(s),
                Value::Number(n) => n.as_f64().map(|t| t as i64),
                _ => None,
            };
            Some(UsageWindow {
                name,
                used_pct: pct.clamp(0.0, 100.0),
                resets_at,
                model: None,
                group: None,
                group_models: vec![],
            })
        })
        .collect()
}

/// Asks with each key in turn. `Some(windows)` once one answers with meters; a key without the Go plan (401, 403)
/// passes to the next; anything else (no answer, another status, a reply with no meters) ends it with `None`, so the
/// last reading stands.
pub async fn read_with(reach: &GoReach, keys: &[String]) -> Option<Vec<UsageWindow>> {
    use crate::bots::channels::http;
    for key in keys {
        let bearer = format!("Bearer {key}");
        let a = http::request(&reach.url, reach.standins_only, "GET", &[("Authorization", &bearer)], None, ASK_TIME)
            .await
            .ok()?;
        match a.status {
            401 | 403 => continue,
            200..=299 => {
                let w = limits_from(&a.json());
                return (!w.is_empty()).then_some(w);
            }
            _ => return None,
        }
    }
    None
}

/// OpenCode Go's meters for an agent whose own values are `own` (an instance's folder, its own `OPENCODE_API_KEY`).
pub async fn read(reach: &GoReach, own: Vec<(String, Option<String>)>) -> Option<Vec<UsageWindow>> {
    let person = !reach.standins_only;
    let lookup = move |k: &str| -> Option<String> {
        if let Some((_, v)) = own.iter().rev().find(|(n, _)| n == k) {
            return v.clone();
        }
        if person && !super::line_turn::user_home_overridden() { std::env::var(k).ok() } else { None }
    };
    let keys = tokio::task::spawn_blocking(move || {
        let folder = data_folder(&lookup, person);
        keys(folder.as_deref(), &lookup)
    })
    .await
    .ok()?;
    if keys.is_empty() {
        return None;
    }
    read_with(reach, &keys).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "lumen-go-{tag}-{}-{}",
            std::process::id(),
            crate::util::random_chars(6)
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn env(v: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let m: HashMap<String, String> = v.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        move |k| m.get(k).cloned()
    }

    /// A database shaped as OpenCode's `credential` table.
    fn db(folder: &Path, rows: &[(&str, Value, i64, i64)]) {
        let c = rusqlite::Connection::open(folder.join("opencode.db")).unwrap();
        c.execute_batch(
            "CREATE TABLE credential (id TEXT PRIMARY KEY, integration_id TEXT, value TEXT, active INTEGER, time_created INTEGER)",
        )
        .unwrap();
        for (i, (integ, v, active, t)) in rows.iter().enumerate() {
            c.execute(
                "INSERT INTO credential VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![format!("c{i}"), integ, v.to_string(), active, t],
            )
            .unwrap();
        }
    }

    #[test]
    fn the_databases_go_key_first_then_auth_json_then_the_variable_then_zen() {
        let f = tmp("order");
        db(
            &f,
            &[
                ("opencode-go", json!({"type": "key", "key": "go-old"}), 1, 1),
                (
                    "opencode-go",
                    json!({"type": "key", "key": "go-db", "metadata": {"server": "https://opencode.ai/console/"}}),
                    1,
                    2,
                ),
                ("opencode-go", json!({"type": "key", "key": "go-off"}), 0, 3),
                ("opencode", json!({"type": "key", "key": "zen-db"}), 1, 1),
                (
                    "opencode",
                    json!({"type": "key", "key": "zen-elsewhere", "metadata": {"server": "https://other.example/console"}}),
                    1,
                    5,
                ),
            ],
        );
        std::fs::write(f.join("auth.json"), json!({"opencode-go": {"type": "api", "key": "go-auth"}}).to_string())
            .unwrap();
        let e = env(&[("OPENCODE_API_KEY", "go-env")]);
        // The database's newest active Go key, then auth.json's (not the variable). Its newest active Zen key is another
        // server's, which opencode.ai doesn't know: no Zen key (as old Lumen read it).
        assert_eq!(keys(Some(&f), &e), ["go-db", "go-auth"]);
        // Its newest Zen key is opencode.ai's: the second try.
        let g = tmp("zen");
        db(
            &g,
            &[
                ("opencode", json!({"type": "key", "key": "zen-db"}), 1, 1),
                ("opencode-go", json!({"type": "key", "key": "go-db"}), 1, 1),
            ],
        );
        assert_eq!(keys(Some(&g), &env(&[])), ["go-db", "zen-db"]);
    }

    #[test]
    fn without_a_database_auth_json_then_the_variable() {
        let f = tmp("auth");
        std::fs::write(
            f.join("auth.json"),
            json!({"opencode-go": {"type": "api", "key": " go-auth "}, "opencode": {"type": "api", "key": "z"}})
                .to_string(),
        )
        .unwrap();
        assert_eq!(keys(Some(&f), &env(&[("OPENCODE_API_KEY", "go-env")])), ["go-auth"]);
        let g = tmp("env");
        std::fs::write(g.join("auth.json"), json!({"opencode-go": {"type": "oauth", "access": "x"}}).to_string())
            .unwrap();
        assert_eq!(keys(Some(&g), &env(&[("OPENCODE_API_KEY", "go-env")])), ["go-env"]);
        assert!(keys(Some(&g), &env(&[])).is_empty());
        assert!(keys(None, &env(&[])).is_empty());
        assert_eq!(keys(None, &env(&[("OPENCODE_API_KEY", "go-env")])), ["go-env"]);
    }

    #[test]
    fn a_database_named_by_opencode_db_is_read_only() {
        let f = tmp("named");
        db(&f, &[("opencode-go", json!({"type": "key", "key": "go-db"}), 1, 1)]);
        std::fs::rename(f.join("opencode.db"), f.join("other.db")).unwrap();
        let before = std::fs::read(f.join("other.db")).unwrap();
        assert_eq!(keys(Some(&f), &env(&[("OPENCODE_DB", "other.db")])), ["go-db"]);
        assert!(keys(Some(&f), &env(&[])).is_empty());
        assert_eq!(std::fs::read(f.join("other.db")).unwrap(), before, "OpenCode's database is never written");
    }

    /// r27-usage: OpenCode 2's Console sign-in (`opencode`, oauth) is the last try, only while its token is good.
    #[test]
    fn a_console_sign_in_is_the_last_try_while_it_is_good() {
        let f = tmp("oauth");
        db(
            &f,
            &[
                ("opencode-go", json!({"type": "key", "key": "go-db"}), 1, 1),
                ("opencode", json!({"type": "oauth", "access": "tok-new", "refresh": "r", "expires": 2_000}), 1, 3),
                ("opencode", json!({"type": "oauth", "access": "tok-old", "refresh": "r", "expires": 500}), 1, 2),
            ],
        );
        std::fs::write(f.join("auth.json"), json!({"opencode-go": {"type": "api", "key": "go-auth"}}).to_string())
            .unwrap();
        assert_eq!(keys_at(Some(&f), &env(&[]), 1_000), ["go-db", "go-auth", "tok-new"]);
        assert_eq!(keys_at(Some(&f), &env(&[]), 3_000), ["go-db", "go-auth"], "an expired token is never sent");
        // A Go key alone (no Console sign-in): that key, nothing else.
        let g = tmp("go-only");
        db(&g, &[("opencode-go", json!({"type": "key", "key": "go-only"}), 1, 1)]);
        assert_eq!(keys_at(Some(&g), &env(&[]), 1_000), ["go-only"]);
    }

    #[test]
    fn an_instances_own_folder_wins() {
        let mine = tmp("instance");
        let own = env(&[("XDG_DATA_HOME", mine.to_str().unwrap())]);
        assert_eq!(data_folder(&own, false), Some(mine.join("opencode")));
        // A relative folder is not one.
        let rel = env(&[("XDG_DATA_HOME", "rel")]);
        if !crate::agents::line_turn::user_home_overridden() {
            assert_eq!(data_folder(&rel, false), None, "an engine of stand-ins never reads the person's own folder");
        }
    }

    #[test]
    fn the_reply_as_windows_with_their_resets() {
        let w = limits_from(&json!({"usage": {
            "rolling": {"status": "ok", "percent": 12.5, "resetsAt": "2026-12-04T15:30:00Z"},
            "monthly": {"status": "ok", "percent": 140, "resetsAt": "2027-01-01T00:00:00.500+01:00"},
        }}));
        assert_eq!(w.len(), 2, "no week in the reply: no week shown");
        assert_eq!(
            (w[0].name, w[0].used_pct, w[0].resets_at),
            (UsageWindowName::FiveHours, 12.5, Some(1_796_398_200_000))
        );
        assert_eq!(
            (w[1].name, w[1].used_pct, w[1].resets_at),
            (UsageWindowName::Month, 100.0, Some(1_798_758_000_500))
        );
        let none = limits_from(&json!({"usage": {"weekly": {"status": "ok", "percent": 3, "resetsAt": "soon"}}}));
        assert_eq!(
            (none[0].name, none[0].resets_at),
            (UsageWindowName::Week, None),
            "a reset that isn't a time is left out"
        );
        assert!(limits_from(&json!({"error": "x"})).is_empty());
    }

    /// A stand-in for opencode.ai on this computer: each key's answer, and the keys it was asked with.
    async fn standin(
        answers: Vec<(&'static str, u16, Value)>,
    ) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/zen/go/v1/usage", l.local_addr().unwrap());
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = asked.clone();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let mut buf = vec![0u8; 8192];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).to_string();
                let key = head
                    .lines()
                    .find_map(|l| l.strip_prefix("Authorization: Bearer "))
                    .unwrap_or("")
                    .trim()
                    .to_string();
                seen.lock().unwrap().push(key.clone());
                let (status, body) = answers
                    .iter()
                    .find(|(k, _, _)| *k == key)
                    .map(|(_, s, b)| (*s, b.to_string()))
                    .unwrap_or((500, "{}".into()));
                let reply = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = s.write_all(reply.as_bytes()).await;
            }
        });
        (url, asked)
    }

    #[tokio::test]
    async fn a_key_without_the_go_plan_passes_to_the_next() {
        let meters = json!({"usage": {"rolling": {"status": "ok", "percent": 40, "resetsAt": "2026-12-04T15:30:00Z"},
                                      "weekly": {"status": "ok", "percent": 20, "resetsAt": "2026-12-08T00:00:00Z"}}});
        let (url, asked) = standin(vec![("no-plan", 403, json!({"error": "no go"})), ("zen", 200, meters)]).await;
        let reach = GoReach { url, standins_only: true };
        let w = read_with(&reach, &["no-plan".into(), "zen".into()]).await.unwrap();
        assert_eq!(
            w.iter().map(|w| (w.name, w.used_pct)).collect::<Vec<_>>(),
            [(UsageWindowName::FiveHours, 40.0), (UsageWindowName::Week, 20.0)]
        );
        assert_eq!(*asked.lock().unwrap(), ["no-plan", "zen"]);
        // No key carries the plan: no meters.
        assert!(read_with(&reach, &["no-plan".into()]).await.is_none());
        // A failure ends it (the last reading stands), without trying the next key.
        asked.lock().unwrap().clear();
        assert!(read_with(&reach, &["broken".into(), "zen".into()]).await.is_none());
        assert_eq!(*asked.lock().unwrap(), ["broken"]);
    }

    #[tokio::test]
    async fn a_stand_in_engine_never_calls_opencode_ai() {
        let reach = GoReach { url: USAGE_URL.into(), standins_only: true };
        assert!(read_with(&reach, &["k".into()]).await.is_none());
    }
}
