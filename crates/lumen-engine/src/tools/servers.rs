//! Her own MCP servers (AGENTS-23, `docs/TOOLS.md`): kept in the store's `meta` without their secrets, whose values
//! are in the system's keystore (`keystore.rs`); handed to a thread's agent, or a bot's job, for one run (`hand.rs`),
//! and never written into an agent's own settings or her project.

use std::sync::Arc;

use lumen_proto::*;
use serde_json::{Value, json};

use super::keystore;
use crate::{
    engine::{ApiError, ApiResult, Engine},
    util::{new_id, now_ms},
};

/// The key her servers are kept under in the store's `meta`.
const META_KEY: &str = "mcpServers";

/// One of her servers, ready for a run: every value read, secrets from the keystore.
#[derive(Debug, Clone, PartialEq)]
pub struct Given {
    pub name: String,
    pub transport: McpTransport,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub url: Option<String>,
    /// `(key, value, secret)`.
    pub env: Vec<(String, String, bool)>,
    pub headers: Vec<(String, String, bool)>,
}

impl Given {
    /// Whether any of its values is a secret.
    pub fn has_secret(&self) -> bool {
        self.env.iter().chain(&self.headers).any(|v| v.2)
    }
}

fn account(server: &str, key: &str) -> String {
    format!("{server}/{key}")
}

/// A server's name: a short word an agent can name its tools by, and never Lumen's own.
fn good_name(n: &str) -> bool {
    (1..=32).contains(&n.len())
        && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && !n.eq_ignore_ascii_case("lumen")
}

/// An environment variable's or a header's name.
fn good_key(k: &str, header: bool) -> bool {
    (1..=120).contains(&k.len())
        && if header {
            k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        } else {
            k.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        }
}

fn one_line(s: &str) -> bool {
    !s.chars().any(|c| c == '\n' || c == '\r' || c == '\0')
}

impl Engine {
    /// Reads her servers from the store. Called once when the engine opens.
    pub(crate) async fn load_mcp_servers(&self) {
        let found = self
            .store
            .read(|db| {
                use rusqlite::OptionalExtension;
                db.query_row("SELECT value FROM meta WHERE key=?1", [META_KEY], |r| r.get::<_, String>(0)).optional()
            })
            .await
            .ok()
            .flatten();
        if let Some(json) = found {
            match serde_json::from_str::<Vec<McpServer>>(&json) {
                Ok(v) => self.lock().tools.servers = v,
                Err(e) => eprintln!("lumen-engine: her MCP servers could not be read: {e}"),
            }
        }
    }

    pub(crate) fn mcp_call(self: &Arc<Self>, method: &str, p: Value) -> Option<ApiResult<Value>> {
        Some(match method {
            McpList::NAME => {
                // Asked before the lock: on Linux it may ask the session's bus.
                let keystore = keystore::available();
                let reply = {
                    let st = self.lock();
                    McpListReply {
                        servers: st.tools.servers.clone(),
                        keystore,
                        icons: super::mcp_icons::listed(&st),
                        states: super::mcp_icons::states(&st),
                    }
                };
                // Round 16: her servers' icons, read where they are not yet (or changed, or failed a day ago).
                self.mcp_icons_refresh();
                ok(reply)
            }
            McpPut::NAME => match serde_json::from_value::<McpServerPut>(p) {
                Ok(p) => self.mcp_put(p).and_then(|server| {
                    self.mcp_icons_refresh();
                    ok(McpServerReply { server })
                }),
                Err(e) => Err(ApiError::bad(e.to_string())),
            },
            McpRemove::NAME => match serde_json::from_value::<IdParams>(p) {
                Ok(p) => self.mcp_remove(&p.id).map(|_| json!({})),
                Err(e) => Err(ApiError::bad(e.to_string())),
            },
            // Round 23 settings (polish 17): Try again on a server that did not start.
            McpCheck::NAME => match serde_json::from_value::<IdParams>(p) {
                Ok(p) => self.mcp_check(&p.id).map(|_| json!({})),
                Err(e) => Err(ApiError::bad(e.to_string())),
            },
            _ => return None,
        })
    }

    fn mcp_put(&self, p: McpServerPut) -> ApiResult<McpServer> {
        let name = p.name.trim().to_string();
        if !good_name(&name) {
            return Err(ApiError::bad("name: 1 to 32 letters, digits, - or _, and not lumen"));
        }
        let transport = p
            .transport
            .filter(|t| *t != McpTransport::Unknown)
            .ok_or_else(|| ApiError::bad("transport: stdio or http"))?;
        let (command, url) = match transport {
            McpTransport::Stdio => {
                let c = p.command.as_deref().map(str::trim).filter(|c| !c.is_empty() && one_line(c));
                (Some(c.ok_or_else(|| ApiError::bad("command: the program to start"))?.to_string()), None)
            }
            _ => {
                let u = p.url.as_deref().map(str::trim).unwrap_or("");
                if !(u.starts_with("http://") || u.starts_with("https://"))
                    || !one_line(u)
                    || u.len() > 2048
                    || u.contains(' ')
                {
                    return Err(ApiError::bad("url: an http(s) address"));
                }
                (None, Some(u.to_string()))
            }
        };
        if p.args.len() > 64 || p.args.iter().any(|a| !one_line(a) || a.len() > 4096) {
            return Err(ApiError::bad("args: at most 64, each on one line"));
        }
        let header = transport == McpTransport::Http;
        let values = if header { &p.headers } else { &p.env };
        if values.len() > MCP_VALUES_MAX {
            return Err(ApiError::bad(format!("at most {MCP_VALUES_MAX} values")));
        }
        let mut keys = std::collections::HashSet::new();
        for v in values {
            if !good_key(v.key.trim(), header) || !keys.insert(v.key.trim().to_ascii_lowercase()) {
                return Err(ApiError::bad(format!("{}: not a name, or twice", v.key)));
            }
            if v.value.as_deref().is_some_and(|x| !one_line(x) || x.len() > 8192) {
                return Err(ApiError::bad(format!("{}: a value on one line", v.key)));
            }
        }
        let secrets = values.iter().any(|v| v.secret);
        if secrets && !keystore::available() {
            return Err(ApiError::bad(
                "this computer has no keystore Lumen can use, so a server here can hold no secret",
            ));
        }
        let mut st = self.lock();
        let old = match &p.id {
            Some(id) => Some(
                st.tools
                    .servers
                    .iter()
                    .find(|s| &s.id == id)
                    .cloned()
                    .ok_or_else(|| ApiError::not_found("no such server"))?,
            ),
            None => None,
        };
        if st.tools.servers.iter().any(|s| s.name.eq_ignore_ascii_case(&name) && Some(&s.id) != p.id.as_ref()) {
            return Err(ApiError::new(ErrorCode::Conflict, "another server has that name"));
        }
        if old.is_none() && st.tools.servers.len() >= MCP_SERVERS_MAX {
            return Err(ApiError::bad(format!("at most {MCP_SERVERS_MAX} servers")));
        }
        for pid in &p.projects {
            if !st.projects.contains_key(pid) {
                return Err(ApiError::not_found("no such project"));
            }
        }
        let gateway = p.gateway.unwrap_or_else(|| old.as_ref().is_some_and(|s| s.gateway));
        if gateway && header && values.iter().any(|v| !v.secret && matches!(
            v.key.trim().to_ascii_lowercase().as_str(), "authorization" | "proxy-authorization" | "cookie" | "x-api-key"
        )) {
            return Err(ApiError::bad("Store gateway credentials as secrets"));
        }
        let moved = old.as_ref().is_some_and(|s| s.url != url || s.command != command || (!header && s.args != p.args));
        if gateway && moved && values.iter().any(|v| v.secret && v.value.as_deref().is_none_or(str::is_empty)) {
            return Err(ApiError::bad("Enter credentials again for this new address or program"));
        }
        let id = old.as_ref().map(|o| o.id.clone()).unwrap_or_else(|| new_id("mcp"));
        // Secrets go to the keystore; the record keeps only that one is kept.
        let was: Vec<McpValue> =
            old.as_ref().map(|o| if header { o.headers.clone() } else { o.env.clone() }).unwrap_or_default();
        let mut kept = Vec::new();
        for v in values {
            let key = v.key.trim().to_string();
            if v.secret {
                let had = was.iter().any(|w| w.key == key && w.secret && w.set);
                match v.value.as_deref().filter(|x| !x.is_empty()) {
                    Some(value) => keystore::put(&account(&id, &key), value).map_err(ApiError::bad)?,
                    None if had => {}
                    None => return Err(ApiError::bad(format!("{key}: the secret's value"))),
                }
                kept.push(McpValue { key, value: None, secret: true, set: true });
            } else {
                kept.push(McpValue {
                    key,
                    value: Some(v.value.clone().unwrap_or_default()),
                    secret: false,
                    set: false,
                });
            }
        }
        // A secret taken out, or the other kind of values dropped with a change of transport, leaves the keystore.
        let old_all: Vec<McpValue> =
            old.as_ref().map(|o| o.env.iter().chain(&o.headers).cloned().collect()).unwrap_or_default();
        for w in old_all.iter().filter(|w| w.secret && !kept.iter().any(|k| k.secret && k.key == w.key)) {
            keystore::delete(&account(&id, &w.key));
        }
        let exceptions = old.as_ref().filter(|s| s.gateway == gateway && !(gateway && moved))
            .map(|s| s.exceptions.clone()).unwrap_or_default();
        st.tools.gateway.invalidate(&id, None);
        st.tools.icons.invalidate(&id);
        let server = McpServer {
            gateway,
            exceptions,
            id: id.clone(),
            name,
            on: p.on,
            projects: p.projects.clone(),
            transport,
            command,
            args: if header { vec![] } else { p.args.clone() },
            url,
            env: if header { vec![] } else { kept.clone() },
            headers: if header { kept } else { vec![] },
            created_at: old.as_ref().map(|o| o.created_at).unwrap_or_else(now_ms),
        };
        match st.tools.servers.iter_mut().find(|s| s.id == id) {
            Some(s) => *s = server.clone(),
            None => st.tools.servers.push(server.clone()),
        }
        self.mcp_saved(&mut st);
        Ok(server)
    }

    fn mcp_remove(&self, id: &str) -> ApiResult<()> {
        let mut st = self.lock();
        let i =
            st.tools.servers.iter().position(|s| s.id == id).ok_or_else(|| ApiError::not_found("no such server"))?;
        let s = st.tools.servers.remove(i);
        st.tools.gateway.invalidate(id, None);
        st.tools.icons.invalidate(id);
        for v in s.env.iter().chain(&s.headers).filter(|v| v.secret) {
            keystore::delete(&account(&s.id, &v.key));
        }
        self.mcp_saved(&mut st);
        Ok(())
    }

    /// Disable and cut off access before attempting any blocking keystore operations.
    pub(crate) fn mcp_revoke(&self, p: IdParams) -> ApiResult<Value> {
        let mut st = self.lock();
        let server = st.tools.servers.iter_mut().find(|s| s.id == p.id)
            .ok_or_else(|| ApiError::not_found("No such server"))?;
        server.on = false;
        if server.gateway { server.exceptions.clear(); }
        let mut secrets = vec![];
        for values in [&mut server.env, &mut server.headers] {
            values.retain(|v| {
                if v.secret { secrets.push(account(&p.id, &v.key)); }
                !v.secret && !matches!(v.key.to_ascii_lowercase().as_str(),
                    "authorization" | "proxy-authorization" | "cookie" | "x-api-key")
            });
        }
        st.tools.gateway.invalidate(&p.id, None);
        st.tools.icons.invalidate(&p.id);
        self.mcp_saved(&mut st);
        // Serialize with updates so an immediate new sign-in cannot be deleted by an old revocation.
        for key in secrets { keystore::delete(&key); }
        Ok(json!({}))
    }

    pub(crate) fn mcp_attach(&self, p: McpAttachParams) -> ApiResult<Value> {
        let mut st = self.lock();
        let thread = st.threads.get(&p.thread_id).ok_or_else(|| ApiError::not_found("No such conversation"))?;
        if st.bots.is_bot_thread(&p.thread_id) || thread.rec.shell.side_of.is_some() {
            return Err(ApiError::bad("Choose a main conversation"));
        }
        let project = thread.rec.shell.project_id.clone();
        let s = st.tools.servers.iter_mut().find(|s| s.id == p.id)
            .ok_or_else(|| ApiError::not_found("No such server"))?;
        if p.attached && !eligible(s, project.as_ref()) {
            return Err(ApiError::bad("Enable this server for the conversation’s project first"));
        }
        s.exceptions.retain(|t| t != &p.thread_id);
        if p.attached == s.gateway { s.exceptions.push(p.thread_id.clone()); }
        st.tools.gateway.invalidate(&p.id, Some(&p.thread_id));
        self.mcp_saved(&mut st);
        Ok(json!({}))
    }

    /// Kept, and told to her own devices.
    fn mcp_saved(&self, st: &mut crate::engine::State) {
        self.store.put_meta(META_KEY, serde_json::to_string(&st.tools.servers).expect("servers serialize"));
        self.mcp_told(st);
    }

    /// Her servers and their icons, told to her own devices.
    pub(crate) fn mcp_told(&self, st: &mut crate::engine::State) {
        let ev = Event::Mcp(McpEvent {
            servers: st.tools.servers.clone(),
            icons: super::mcp_icons::listed(st),
            states: super::mcp_icons::states(st),
        });
        crate::set::door::emit_where(st, ev, |st, id, c| {
            c.synced && !st.set.is_peer_conn(id) && c.device.as_deref().is_none_or(|d| st.set.is_member(d))
        });
    }

    /// Her servers for a run of this thread: on, and for its project (or every project), with their secrets read
    /// from the keystore outside the state's lock. A server whose secret cannot be read is left out. A bot's job
    /// (round 16, lane mcp) works in no project of hers (its own folder, BOTS.md), so it gets the servers that are on
    /// and for every project; one kept for some projects stays with those projects' threads.
    pub(crate) fn mcp_for_run(&self, tid: &str) -> Vec<Given> {
        let chosen: Vec<McpServer> = {
            let st = self.lock();
            let Some(t) = st.threads.get(tid) else { return vec![] };
            let bot = st.bots.is_bot_thread(tid);
            // r18-live: a second opinion reads and judges: none of her servers (a server's tool may change things).
            if crate::side::is_opinion(&st, tid) {
                return vec![];
            }
            // A quick answer (BOTS.md) reads and answers alone, as fast as it can: none of her servers.
            if bot && st.bots.job_of_thread(tid).and_then(|k| st.bots.jobs.get(k)).is_some_and(|j| j.quick) {
                return vec![];
            }
            let pid = if bot { None } else { t.rec.shell.project_id.clone() };
            st.tools
                .servers
                .iter()
                .filter(|s| !s.gateway && attached(s, tid, pid.as_ref()))
                .cloned()
                .collect()
        };
        chosen.into_iter().filter_map(given).collect()
    }
}

fn eligible(s: &McpServer, project: Option<&Id>) -> bool {
    s.on && (s.projects.is_empty() || project.is_some_and(|p| s.projects.contains(p)))
}

pub(super) fn attached(s: &McpServer, tid: &str, project: Option<&Id>) -> bool {
    eligible(s, project) && s.gateway == s.exceptions.iter().any(|t| t == tid)
}

/// One of her servers ready to be started or called: every value read, its secrets from the keystore (blocking: never
/// under the state's lock). `None` when a secret can't be read.
pub(crate) fn given(s: McpServer) -> Option<Given> {
    let read = |vs: &[McpValue]| -> Option<Vec<(String, String, bool)>> {
        vs.iter()
            .map(|v| {
                if v.secret {
                    keystore::get(&account(&s.id, &v.key)).map(|x| (v.key.clone(), x, true))
                } else {
                    Some((v.key.clone(), v.value.clone().unwrap_or_default(), false))
                }
            })
            .collect()
    };
    Some(Given {
        env: read(&s.env)?,
        headers: read(&s.headers)?,
        name: s.name,
        transport: s.transport,
        command: s.command,
        args: s.args,
        url: s.url,
    })
}

fn ok<T: serde::Serialize>(v: T) -> ApiResult<Value> {
    Ok(serde_json::to_value(v).expect("reply serializes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_keys_are_checked() {
        assert!(good_name("github"));
        assert!(!good_name("lumen"));
        assert!(!good_name("two words"));
        assert!(good_key("GITHUB_TOKEN", false));
        assert!(!good_key("1X", false));
        assert!(good_key("X-Api-Key", true));
        assert!(!good_key("X Api", true));
    }
}
