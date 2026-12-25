//! r16-opencode, for the stand-in CLI only (`src/bin/lumen-standin-cli.rs`, as `opencode serve`): a stand-in for
//! OpenCode 2's own server, speaking the shapes of OpenCode 2.4.3's API that the engine uses (R16-OPENCODE.md lists
//! each with its source), with blocking std I/O and threads. Never compiled into the engine; never runs a command.
//!
//! `serve --hostname 127.0.0.1 --port 0 --stdio` prints `{"url": …}` and ends when its input closes, as OpenCode's.
//! Every request needs HTTP Basic `opencode:$OPENCODE_SERVER_PASSWORD`. Each request is logged (`{"http": …}`).
//! `opencode.state.json` may say `"noServe": true` (it refuses to start, as an OpenCode without the server would)
//! or `"noApi2": true` (it starts and answers `/api/info` with 404, as OpenCode 1's server would); `"consoleGo": true`
//! gives its limits report Go's three windows (else `data: null`, not signed in to OpenCode Console).
//!
//! A prompt plays the words of its text, in this order: `leftover` (the reply ends, but the session is left
//! running: the next prompt is not taken until it is interrupted), `retry` (OpenCode's provider tried again),
//! `silent` (nothing for a while), `hang` (nothing until interrupted), `command` (`npm test` under the session's
//! rules: allowed, denied, or asked and waited on), `edit`, `subagent` (a child session that asks to run `ls`),
//! `question` (OpenCode's own question, as a form), `slow` (text for about 6 s, a message steered in read at its next
//! step), `story` (one text part written word by word for about 4 s), `die` (the server ends mid-reply), `fail` (the execution fails); then a short text, a step's cost, the end.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Condvar, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

use super::Ctx;

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

#[derive(Default)]
struct Session {
    rules: Value,
    running: bool,
    /// Left running by a reply that ended (`leftover`): taken for running until interrupted.
    left: bool,
    interrupted: bool,
    /// Messages steered in, not yet read: (inbox id, text).
    inbox: Vec<(String, String)>,
}

#[derive(Default)]
struct St {
    events: Vec<String>,
    sessions: HashMap<String, Session>,
    /// Permission requests and their answers (`once`, `reject`), with the message given.
    replies: HashMap<String, (String, Option<String>)>,
    forms_cancelled: Vec<String>,
    /// r17-ask: forms answered, by id: the answer.
    forms_answered: HashMap<String, Value>,
    n: u64,
}

struct Shared {
    st: Mutex<St>,
    cv: Condvar,
    password: String,
}

impl Shared {
    fn emit(&self, ty: &str, data: Value) {
        let mut st = self.st.lock().unwrap();
        st.n += 1;
        let ev = json!({"id": format!("evt_{:08}", st.n), "created": now(), "type": ty, "data": data});
        st.events.push(ev.to_string());
        self.cv.notify_all();
    }
    fn next(&self, prefix: &str) -> String {
        let mut st = self.st.lock().unwrap();
        st.n += 1;
        format!("{prefix}_{:06}", st.n)
    }
}

pub fn serve(c: &Ctx, args: &[String]) {
    c.log(json!({"serve": args, "env": {
        "password": std::env::var("OPENCODE_SERVER_PASSWORD").is_ok(),
        "config": std::env::var("OPENCODE_CONFIG_CONTENT").ok(),
        "thread": std::env::var("LUMEN_NEXT_THREAD").ok(),
    }, "pid": std::process::id()}));
    if c.state["noServe"] == true {
        eprintln!("error: unknown command \"serve\"");
        std::process::exit(1);
    }
    let host = super::opt(args, "--hostname").unwrap_or("127.0.0.1".into());
    let port: u16 = super::opt(args, "--port").and_then(|p| p.parse().ok()).unwrap_or(4096);
    let listener = match TcpListener::bind((host.as_str(), port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    let addr = listener.local_addr().unwrap();
    let shared = Arc::new(Shared {
        st: Mutex::new(St::default()),
        cv: Condvar::new(),
        password: std::env::var("OPENCODE_SERVER_PASSWORD").unwrap_or_default(),
    });
    // `--stdio`: the address as one line, and the end when standard input closes.
    super::out(json!({"url": format!("http://{}:{}", addr.ip(), addr.port())}));
    std::thread::spawn(|| {
        let mut sink = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut sink);
        std::process::exit(0);
    });
    // Sessions an earlier server left running are in OpenCode's database, and still taken for running here.
    for sid in left_sessions(c) {
        shared.st.lock().unwrap().sessions.insert(sid, Session { left: true, ..Default::default() });
    }
    let ctx = Arc::new(Ctx { dir: c.dir.clone(), name: c.name.clone(), state: c.state.clone() });
    for conn in listener.incoming() {
        let Ok(conn) = conn else { continue };
        let (shared, ctx) = (shared.clone(), ctx.clone());
        std::thread::spawn(move || handle(conn, &shared, &ctx));
    }
}

/// The stand-in's "database" of sessions left running (`<name>.left.json`).
fn left_sessions(c: &Ctx) -> Vec<String> {
    std::fs::read_to_string(c.dir.join(format!("{}.left.json", c.name)))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .unwrap_or_default()
}

fn set_left(c: &Ctx, sid: &str, on: bool) {
    let mut l = left_sessions(c);
    l.retain(|x| x != sid);
    if on {
        l.push(sid.to_string());
    }
    let _ = std::fs::write(c.dir.join(format!("{}.left.json", c.name)), serde_json::to_string(&l).unwrap());
}

fn respond(s: &mut TcpStream, code: u16, body: Option<Value>) {
    let text = body.map(|b| b.to_string()).unwrap_or_default();
    let reason = match code {
        200 => "OK",
        204 => "No Content",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "Error",
    };
    let _ = write!(
        s,
        "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    );
}

fn handle(mut conn: TcpStream, sh: &Arc<Shared>, c: &Ctx) {
    let mut r = BufReader::new(conn.try_clone().unwrap());
    let mut line = String::new();
    if r.read_line(&mut line).is_err() {
        return;
    }
    let mut parts = line.split_whitespace();
    let (method, path) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
    let mut headers = HashMap::new();
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).is_err() || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let len: usize = headers.get("content-length").and_then(|l| l.parse().ok()).unwrap_or(0);
    let mut body = vec![0u8; len];
    let _ = r.read_exact(&mut body);
    let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let want = format!("Basic {}", b64(&format!("opencode:{}", sh.password)));
    if sh.password.is_empty() || headers.get("authorization") != Some(&want) {
        c.log(json!({"http": method, "path": path, "unauthorized": true}));
        return respond(&mut conn, 401, Some(json!({"message": "Unauthorized"})));
    }
    c.log(json!({"http": method, "path": path, "body": body}));
    let segs: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    match (method.as_str(), segs.as_slice()) {
        ("GET", ["openapi.json"]) if c.state["compact"] == true => {
            respond(&mut conn, 200, Some(json!({"paths":{"/api/session/{sessionID}/compact":{"post":{"operationId":"session.compact"}}}})))
        }
        ("POST", ["api", "session", sid, "compact"]) if c.state["compact"] == true => {
            sh.emit("session.compaction.started", json!({"sessionID":sid,"inputID":"msg_compact","reason":"manual"}));
            sh.emit("session.compaction.ended", json!({"sessionID":sid,"reason":"manual","tokens":{"input":7800,"output":200}}));
            respond(&mut conn, 200, Some(json!({"data":{"sessionID":sid,"type":"compaction","id":"msg_compact"}})))
        }
        ("GET", ["api", "info"]) => {
            if c.state["noApi2"] == true {
                return respond(&mut conn, 404, None);
            }
            respond(
                &mut conn,
                200,
                Some(json!({"version": c.state["version"].as_str().unwrap_or("2.4.3"), "pid": std::process::id(), "urls": [], "paths": {"tmp": "/tmp"}})),
            )
        }
        ("GET", ["api", "event"]) => events(conn, sh),
        // r17-agents: the catalogue, as `opencode api` reads it from a running server (`Model.Info` with its variants).
        ("GET", ["api", "model"]) if c.state["noServedModels"] != true => respond(
            &mut conn,
            200,
            Some(json!({"data": [
                {"providerID": "zai-coding-plan", "modelID": "glm-5.3-flash", "name": "GLM-5.3-Flash", "variants": [{"id": "low"}, {"id": "high"}]},
                {"providerID": "openrouter", "modelID": "anthropic/claude-haiku-5.5", "name": "Claude Haiku 5.5", "variants": [{"id": "high"}, {"id": "max"}]},
                {"providerID": "openrouter", "modelID": "plain", "name": "Plain", "variants": []}
            ]})),
        ),
        ("GET", ["api", "provider"]) if c.state["noServedModels"] != true => respond(
            &mut conn,
            200,
            Some(json!({"data": [{"id": "zai-coding-plan", "name": "Z.AI Coding Plan"}, {"id": "openrouter", "name": "OpenRouter"}]})),
        ),
        // r26-usage: OpenCode 2.4.2's limits report (`Location.response`): `data: null` unless the state says it is
        // signed in to OpenCode Console with Go (`"consoleGo": true`), each window with its own reset.
        ("GET", ["api", "experimental", "usage", "limits"]) => {
            let m = |p: f64, at: i64| json!({"percent": p, "limited": false, "resetsAt": at});
            let data = if c.state["consoleGo"] == true {
                json!({"workspace": {"id": "wrk_standin", "usageURL": "http://127.0.0.1:9/wrk_standin/activity/overview"},
                    "go": {"rolling": m(40.0, 1_900_000_000_000), "weekly": m(12.0, 1_900_300_000_000), "monthly": m(5.0, 1_901_000_000_000)},
                    "budgets": []})
            } else {
                Value::Null
            };
            respond(&mut conn, 200, Some(json!({"location": {"directory": "/standin"}, "data": data})))
        }
        ("POST", ["api", "session"]) => {
            let id = sh.next("ses_srv");
            sh.st.lock().unwrap().sessions.insert(id.clone(), Session { rules: body["permissions"].clone(), ..Default::default() });
            sh.emit("session.created", json!({"sessionID": id, "location": body["location"], "slug": "s", "version": "2.4.3"}));
            respond(&mut conn, 200, Some(json!({"data": {"id": id, "title": "New session"}})))
        }
        ("GET", ["api", "session", "active"]) => {
            let st = sh.st.lock().unwrap();
            let active: serde_json::Map<String, Value> = st
                .sessions
                .iter()
                .filter(|(_, s)| s.running || s.left)
                .map(|(k, _)| (k.clone(), json!({"type": "running"})))
                .collect();
            respond(&mut conn, 200, Some(json!({"data": active})))
        }
        ("GET", ["api", "session", sid]) => {
            let mut st = sh.st.lock().unwrap();
            // A session `opencode run` made before (`ses_…` of the run stand-in) is in OpenCode's database too.
            if !st.sessions.contains_key(*sid) && sid.starts_with("ses_") && !sid.starts_with("ses_gone") {
                st.sessions.insert(sid.to_string(), Session::default());
            }
            if st.sessions.contains_key(*sid) {
                respond(&mut conn, 200, Some(json!({"data": {"id": sid}})))
            } else {
                respond(&mut conn, 404, Some(json!({"message": "Session not found"})))
            }
        }
        ("PATCH", ["api", "session", sid]) => {
            if let Some(s) = sh.st.lock().unwrap().sessions.get_mut(*sid) {
                if body.get("permissions").is_some() {
                    s.rules = body["permissions"].clone();
                }
            }
            respond(&mut conn, 204, None)
        }
        ("POST", ["api", "session", sid, "fork"]) => {
            let id = sh.next("ses_fork");
            let rules = sh.st.lock().unwrap().sessions.get(*sid).map(|s| s.rules.clone()).unwrap_or(Value::Null);
            sh.st.lock().unwrap().sessions.insert(id.clone(), Session { rules, ..Default::default() });
            respond(&mut conn, 200, Some(json!({"data": {"id": id, "parentID": sid}})))
        }
        ("POST", ["api", "session", _sid, "model"]) => respond(&mut conn, 204, None),
        ("POST", ["api", "session", sid, "interrupt"]) => {
            let sid = sid.to_string();
            let was = {
                let mut st = sh.st.lock().unwrap();
                match st.sessions.get_mut(&sid) {
                    Some(s) if s.running || s.left => {
                        s.interrupted = true;
                        let left = s.left;
                        s.left = false;
                        Some(left)
                    }
                    _ => None,
                }
            };
            sh.cv.notify_all();
            if was == Some(true) {
                set_left(c, &sid, false);
                sh.emit("session.execution.interrupted", json!({"sessionID": sid, "reason": "user"}));
            }
            respond(&mut conn, 200, Some(json!({"interrupted": was.is_some()})))
        }
        ("POST", ["api", "session", sid, "prompt"]) => {
            let sid = sid.to_string();
            // r17-realagents (O1): as OpenCode 2.4.2 answered a file without its address.
            if let Some(i) = body["files"].as_array().and_then(|f| f.iter().position(|x| x["uri"].as_str().is_none())) {
                let message = format!("Missing key\n  at [\"files\"][{i}][\"uri\"]");
                return respond(&mut conn, 400, Some(json!({"name": "BadRequest", "message": message})));
            }
            let inbox = sh.next("msg_in");
            let text = body["text"].as_str().unwrap_or("").to_string();
            let start = {
                let mut st = sh.st.lock().unwrap();
                let Some(s) = st.sessions.get_mut(&sid) else {
                    drop(st);
                    return respond(&mut conn, 404, Some(json!({"message": "Session not found"})));
                };
                if s.running || s.left {
                    s.inbox.push((inbox.clone(), text.clone()));
                    false
                } else {
                    s.running = true;
                    s.interrupted = false;
                    true
                }
            };
            sh.emit("session.inbox.enqueued", json!({"sessionID": sid, "inboxID": inbox, "item": {"type": "user", "payload": {"text": text}, "delivery": body["delivery"].as_str().unwrap_or("steer")}}));
            respond(&mut conn, 200, Some(json!({"data": {"id": inbox, "sessionID": sid, "type": "user", "delivery": "steer", "payload": {"text": text}, "time": {"created": now()}}})));
            if start {
                let (sh, ctx) = (sh.clone(), Ctx { dir: c.dir.clone(), name: c.name.clone(), state: c.state.clone() });
                std::thread::spawn(move || execute(&sh, &ctx, &sid, &inbox, &text));
            }
        }
        ("POST", ["api", "session", _sid, "permission", rid, "reply"]) => {
            sh.st.lock().unwrap().replies.insert(
                rid.to_string(),
                (body["decision"].as_str().unwrap_or("").to_string(), body["message"].as_str().map(str::to_string)),
            );
            sh.cv.notify_all();
            respond(&mut conn, 204, None)
        }
        ("POST", ["api", "session", _sid, "form", fid, "reply"]) => {
            sh.st.lock().unwrap().forms_answered.insert(fid.to_string(), body["answer"].clone());
            sh.cv.notify_all();
            respond(&mut conn, 204, None)
        }
        ("DELETE", ["api", "session", _sid, "form", fid]) => {
            sh.st.lock().unwrap().forms_cancelled.push(fid.to_string());
            sh.cv.notify_all();
            respond(&mut conn, 204, None)
        }
        _ => respond(&mut conn, 404, Some(json!({"message": format!("no route {method} {path}")}))),
    }
}

/// `GET /api/event`: server-sent events, chunked, `server.connected` first, then every event from now on.
fn events(mut conn: TcpStream, sh: &Arc<Shared>) {
    let _ = write!(conn, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nCache-Control: no-cache\r\n\r\n");
    let chunk = |conn: &mut TcpStream, ev: &str| -> bool {
        let frame = format!("data: {ev}\n\n");
        write!(conn, "{:x}\r\n{frame}\r\n", frame.len()).is_ok() && conn.flush().is_ok()
    };
    let hello = json!({"id": "evt_hello", "created": now(), "type": "server.connected", "data": {"stream": "standin"}});
    if !chunk(&mut conn, &hello.to_string()) {
        return;
    }
    let mut at = sh.st.lock().unwrap().events.len();
    loop {
        let batch: Vec<String> = {
            let mut st = sh.st.lock().unwrap();
            while st.events.len() == at {
                st = sh.cv.wait(st).unwrap();
            }
            let b = st.events[at..].to_vec();
            at = st.events.len();
            b
        };
        for ev in batch {
            if !chunk(&mut conn, &ev) {
                return;
            }
        }
    }
}

/// The rule the session's ruleset gives an action and resource: the last that matches wins (OpenCode's
/// `PermissionPolicy.evaluate`), `allow` when none does.
fn decide(rules: &Value, action: &str, resource: &str) -> String {
    let mut out = "allow".to_string();
    for r in rules.as_array().into_iter().flatten() {
        let a = r["action"].as_str().unwrap_or("");
        let res = r["resource"].as_str().unwrap_or("");
        if (a == "*" || a == action) && super::wildcard(res, resource) {
            out = r["effect"].as_str().unwrap_or("allow").to_string();
        }
    }
    out
}

/// Waits for `f` to say yes, or the session to be interrupted (`false`).
fn wait_for(sh: &Shared, sid: &str, mut f: impl FnMut(&St) -> bool, limit: Duration) -> bool {
    let end = std::time::Instant::now() + limit;
    let mut st = sh.st.lock().unwrap();
    loop {
        if st.sessions.get(sid).is_some_and(|s| s.interrupted) {
            return false;
        }
        if f(&st) {
            return true;
        }
        let left = end.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return false;
        }
        st = sh.cv.wait_timeout(st, left).unwrap().0;
    }
}

fn interrupted(sh: &Shared, sid: &str) -> bool {
    sh.st.lock().unwrap().sessions.get(sid).is_some_and(|s| s.interrupted)
}

fn execute(sh: &Arc<Shared>, c: &Ctx, sid: &str, inbox: &str, text: &str) {
    // Round 16, lane join: the words played are the person's, after what Lumen draws ahead of a session's first
    // message (`<lumen-visuals>`), as the stand-in CLI reads them (bin/lumen-standin-cli.rs). That text ends with
    // the theme tool's line ("…change the theme in use…"), whose "change" played `hang`: every first turn hung.
    let text = text.strip_prefix("<lumen-visuals>\n").and_then(|r| r.split_once("\n</lumen-visuals>\n\n")).map_or(text, |(_, rest)| rest);
    let says = |w: &str| text.contains(w);
    let msg = sh.next("msg_a");
    let end = |how: &str, data: Value| {
        {
            let mut st = sh.st.lock().unwrap();
            if let Some(s) = st.sessions.get_mut(sid) {
                s.running = false;
            }
        }
        sh.emit(how, data);
    };
    let stopped = || {
        let mut st = sh.st.lock().unwrap();
        if let Some(s) = st.sessions.get_mut(sid) {
            s.running = false;
            s.interrupted = false;
        }
        drop(st);
        sh.emit("session.execution.interrupted", json!({"sessionID": sid, "reason": "user"}));
    };
    sh.emit("session.execution.started", json!({"sessionID": sid}));
    sh.emit("session.inbox.delivered", json!({"sessionID": sid, "inboxID": inbox}));
    sh.emit("session.step.started", json!({"sessionID": sid, "assistantMessageID": msg, "agent": "build", "model": {"id": "spark", "providerID": "opencode-go"}, "started": now()}));
    let mut ord = 0u64;
    let say = |ord: &mut u64, t: &str, pieces: bool| {
        sh.emit("session.text.started", json!({"sessionID": sid, "assistantMessageID": msg, "ordinal": *ord}));
        if pieces {
            let mid = t.len() / 2;
            let (a, b) = t.split_at(t.char_indices().map(|(i, _)| i).find(|i| *i >= mid).unwrap_or(0));
            for p in [a, b] {
                sh.emit("session.text.delta", json!({"sessionID": sid, "assistantMessageID": msg, "ordinal": *ord, "delta": p}));
            }
        }
        sh.emit("session.text.ended", json!({"sessionID": sid, "assistantMessageID": msg, "ordinal": *ord, "text": t}));
        *ord += 1;
    };
    // Messages steered in are read here, before its next model call.
    let read_inbox = |ord: &mut u64| {
        let items: Vec<(String, String)> = {
            let mut st = sh.st.lock().unwrap();
            st.sessions.get_mut(sid).map(|s| std::mem::take(&mut s.inbox)).unwrap_or_default()
        };
        for (id, t) in items {
            c.log(json!({"steered": t}));
            sh.emit("session.inbox.delivered", json!({"sessionID": sid, "inboxID": id}));
            say(ord, &format!("Heard: {t}"), true);
        }
    };
    let tool = |id: &str, name: &str, input: Value, action: &str, resource: &str, on: &str| -> bool {
        sh.emit("session.tool.input.started", json!({"sessionID": sid, "assistantMessageID": msg, "id": id, "name": name}));
        sh.emit("session.tool.called", json!({"sessionID": sid, "assistantMessageID": msg, "id": id, "input": input, "executed": true}));
        let rules = sh.st.lock().unwrap().sessions.get(on).map(|s| s.rules.clone()).unwrap_or(Value::Null);
        let effect = decide(&rules, action, resource);
        c.log(json!({"tool": name, "resource": resource, "decided": effect, "session": on}));
        let answer = match effect.as_str() {
            "ask" => {
                let rid = sh.next("per");
                sh.emit("permission.asked", json!({"id": rid, "sessionID": on, "action": action, "resources": [resource], "message": format!("OpenCode asks to {action} {resource}"), "source": {"type": "tool", "messageID": msg, "id": id}}));
                if !wait_for(sh, sid, |st| st.replies.contains_key(&rid), Duration::from_secs(60)) {
                    return false;
                }
                let r = sh.st.lock().unwrap().replies.get(&rid).cloned().unwrap();
                sh.emit("permission.replied", json!({"sessionID": on, "requestID": rid, "reply": r.0}));
                c.log(json!({"replied": r.0, "message": r.1}));
                if r.0 == "reject" { Err(("permission.rejected", r.1.unwrap_or_else(|| "The user rejected permission to use this specific tool call.".into()))) } else { Ok(()) }
            }
            "deny" => Err(("permission.denied", "The user has specified a rule which prevents you from using this specific tool call.".to_string())),
            _ => Ok(()),
        };
        match answer {
            Ok(()) => sh.emit("session.tool.success", json!({"sessionID": sid, "assistantMessageID": msg, "id": id, "content": [{"type": "text", "text": "ok 1\nok 2"}], "metadata": {"exit": 0}, "executed": true})),
            Err((kind, m)) => sh.emit("session.tool.failed", json!({"sessionID": sid, "assistantMessageID": msg, "id": id, "error": {"type": kind, "message": m}, "executed": false})),
        }
        true
    };
    // `leftover`: the reply ends for Lumen, but its session is left running (an execution its program never ended).
    if says("leftover") {
        say(&mut ord, "Left running", false);
        {
            let mut st = sh.st.lock().unwrap();
            if let Some(s) = st.sessions.get_mut(sid) {
                s.running = false;
                s.left = true;
            }
        }
        set_left(c, sid, true);
        sh.emit("session.execution.succeeded", json!({"sessionID": sid}));
        // The next prompt waits in its inbox until the session is interrupted.
        if !wait_for(sh, sid, |st| st.sessions.get(sid).is_some_and(|s| !s.left), Duration::from_secs(600)) {
            let mut st = sh.st.lock().unwrap();
            if let Some(s) = st.sessions.get_mut(sid) {
                s.interrupted = false;
            }
        }
        // What waited in its inbox meanwhile goes now (a prompt after the interrupt started a reply of its own).
        let next = {
            let mut st = sh.st.lock().unwrap();
            match st.sessions.get_mut(sid) {
                Some(s) if !s.inbox.is_empty() => {
                    s.running = true;
                    s.interrupted = false;
                    Some(s.inbox.remove(0))
                }
                _ => None,
            }
        };
        if let Some((id, t)) = next {
            let (sh, ctx, sid) = (sh.clone(), Ctx { dir: c.dir.clone(), name: c.name.clone(), state: c.state.clone() }, sid.to_string());
            std::thread::spawn(move || execute(&sh, &ctx, &sid, &id, &t));
        }
        return;
    }
    if says("retry") {
        let at = now() + 12_000;
        sh.emit("session.status", json!({"sessionID": sid, "status": {"type": "retry", "attempt": 3, "message": "GLM-5.3-Flash is busy", "next": at}}));
        sh.emit("session.retry.scheduled", json!({"sessionID": sid, "assistantMessageID": msg, "attempt": 3, "at": at, "error": {"type": "provider.rate-limit", "message": "GLM-5.3-Flash is busy"}}));
        if !wait_for(sh, sid, |_| false, Duration::from_millis(c.state["retryMs"].as_u64().unwrap_or(1500))) && interrupted(sh, sid) {
            return stopped();
        }
    }
    if says("silent") && !wait_for(sh, sid, |_| false, Duration::from_millis(c.state["silentMs"].as_u64().unwrap_or(1500))) && interrupted(sh, sid) {
        return stopped();
    }
    if says("backgroundcrew") {
        for child in ["ses_inventory", "ses_harness", "ses_gaps"] {
            sh.emit("session.created", json!({"sessionID":child,"parentID":sid}));
            let id = format!("call_{child}");
            sh.emit("session.tool.input.started", json!({"sessionID":sid, "id":id, "name":"subagent"}));
            sh.emit("session.tool.called", json!({"sessionID":sid, "id":id, "input":{"description":child}}));
            let metadata = if child == "ses_gaps" { json!({}) } else { json!({"sessionID":child, "status":"running"}) };
            let receipt = format!("The subagent is working in the background (sessionID: {child}). You will receive a <background-result kind=\"subagent\"> message when it goes idle.");
            sh.emit("session.tool.success", json!({"sessionID":sid, "id":id, "metadata":metadata, "content":[{"type":"text","text":receipt}]}));
        }
        sh.emit("session.execution.succeeded", json!({"sessionID":sid}));
        if !says("hang") {
            let report = |child: &str, status: &str, body: &str| {
                let text = format!("<background-result kind=\"subagent\" sessionID=\"{child}\" state=\"{status}\" description=\"work\">\n{body}\n</background-result>");
                let state = if status == "running" { "completed" } else { status };
                let payload = json!({"metadata":{"source":"subagent","childID":child,"state":state}, "text":text});
                let inbox = sh.next("msg");
                sh.emit("session.inbox.enqueued", json!({"sessionID":sid, "inboxID":inbox, "item":{"type":"synthetic","payload":payload}}));
                if child == "ses_inventory" && status == "completed" {
                    sh.emit("session.execution.succeeded", json!({"sessionID":sid}));
                }
                sh.emit("session.inbox.delivered", json!({"sessionID":sid, "inboxID":inbox}));
            };
            report("ses_unrelated", "completed", "Other job");
            report("ses_inventory", "running", "Waiting on a nested job");
            std::thread::sleep(Duration::from_millis(150));
            report("ses_gaps", "error", "Missing artifacts");
            report("ses_gaps", "error", "Duplicate");
            report("ses_harness", "cancelled", "Cancelled harness");
            sh.emit("session.execution.succeeded", json!({"sessionID":sid}));
            report("ses_inventory", "completed", "Six endpoints");
        }
    }
    if says("hang") {
        wait_for(sh, sid, |_| false, Duration::from_secs(600));
        return stopped();
    }
    if says("command") && !tool("t-cmd", "shell", json!({"command": "npm test"}), "shell", "npm test", sid) {
        return stopped();
    }
    if says("edit") && !tool("t-edit", "edit", json!({"filePath": "lumen-standin.md"}), "edit", "lumen-standin.md", sid) {
        return stopped();
    }
    if says("subagent") {
        let child = sh.next("ses_child");
        let rules = sh.st.lock().unwrap().sessions.get(sid).map(|s| s.rules.clone()).unwrap_or(Value::Null);
        sh.st.lock().unwrap().sessions.insert(child.clone(), Session { rules, ..Default::default() });
        sh.emit("session.created", json!({"sessionID": child, "parentID": sid, "slug": "c", "version": "2.4.3"}));
        if !tool("t-sub", "shell", json!({"command": "ls"}), "shell", "ls", &child) {
            return stopped();
        }
    }
    if says("question") {
        let fid = sh.next("frm");
        sh.emit("form.created", json!({"form": {"id": fid, "sessionID": sid, "title": "Which colour?", "metadata": {"kind": "question"}}}));
        if !wait_for(sh, sid, |st| st.forms_cancelled.contains(&fid), Duration::from_secs(60)) {
            return stopped();
        }
        c.log(json!({"formCancelled": fid}));
    }
    // r17-ask: OpenCode's own question tool through the server, as `@opencode/schema` 2.4.3's `Form.Info` shapes it:
    // a choice of colour (with words of her own allowed) and a yes or no. It waits for the reply or the cancel, then
    // says what came.
    if says("own-form") {
        let fid = sh.next("frm");
        let fields = json!([
            {"key": "colour", "type": "string", "title": "Which colour?", "custom": true,
             "options": [{"value": "red", "label": "Red"}, {"value": "blue", "label": "Blue", "description": "the calm one"}]},
            {"key": "tests", "type": "boolean", "title": "Run the tests after?"}
        ]);
        sh.emit("form.created", json!({"form": {"id": fid, "sessionID": sid, "title": "A question", "metadata": {"kind": "question"}, "fields": fields}}));
        if !wait_for(sh, sid, |st| st.forms_cancelled.contains(&fid) || st.forms_answered.contains_key(&fid), Duration::from_secs(60)) {
            return stopped();
        }
        let got = sh.st.lock().unwrap().forms_answered.get(&fid).cloned();
        c.log(json!({"formAnswered": fid, "answer": got}));
        match got {
            Some(a) => say(&mut ord, &format!("Form answer: {a}"), true),
            None => say(&mut ord, "Form cancelled", true),
        }
    }
    if says("slow") {
        for i in 0..60 {
            if interrupted(sh, sid) {
                return stopped();
            }
            read_inbox(&mut ord);
            say(&mut ord, &format!("line {i}"), false);
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    // r17-realagents (O2): one long text part written word by word (a story), its model call ending only at its end:
    // a message steered in meanwhile is read after it, as OpenCode 2.4.2 did on her PC.
    if says("story") {
        sh.emit("session.text.started", json!({"sessionID": sid, "assistantMessageID": msg, "ordinal": ord}));
        let mut whole = String::new();
        for i in 0..80 {
            if interrupted(sh, sid) {
                return stopped();
            }
            let w = format!("word{i} ");
            whole.push_str(&w);
            sh.emit("session.text.delta", json!({"sessionID": sid, "assistantMessageID": msg, "ordinal": ord, "delta": w}));
            std::thread::sleep(Duration::from_millis(50));
        }
        sh.emit("session.text.ended", json!({"sessionID": sid, "assistantMessageID": msg, "ordinal": ord, "text": whole}));
        ord += 1;
    }
    // r18-live: a model that thinks before it writes (DeepSeek V4.1 Flash on her PC, about 20 s): the thought comes in
    // pieces (`session.reasoning.started`, `.delta`; the published SDK's `reasoning_id`), then the words, and its
    // `.ended` only at the end of the step, as her GLM run's came after every word.
    if says("think") {
        let rid = format!("rs_{msg}");
        sh.emit("session.reasoning.started", json!({"sessionID": sid, "assistantMessageID": msg, "reasoningID": rid}));
        let mut whole = String::new();
        for i in 0..8 {
            if interrupted(sh, sid) {
                return stopped();
            }
            let w = format!("thought{i} ");
            whole.push_str(&w);
            sh.emit("session.reasoning.delta", json!({"sessionID": sid, "assistantMessageID": msg, "reasoningID": rid, "delta": w}));
            std::thread::sleep(Duration::from_millis(100));
        }
        say(&mut ord, "Thought, then said", false);
        std::thread::sleep(Duration::from_millis(100));
        sh.emit("session.reasoning.ended", json!({"sessionID": sid, "assistantMessageID": msg, "reasoningID": rid, "text": whole.trim()}));
    }
    if says("die") {
        say(&mut ord, "About to go", false);
        std::thread::sleep(Duration::from_millis(200));
        eprintln!("panic: the stand-in server died");
        std::process::exit(3);
    }
    if says("fail") {
        return end("session.execution.failed", json!({"sessionID": sid, "error": {"type": "provider.error", "message": "The model refused"}}));
    }
    read_inbox(&mut ord);
    say(&mut ord, "Hello from OpenCode's server", true);
    sh.emit("session.step.ended", json!({"sessionID": sid, "assistantMessageID": msg, "finish": "stop", "cost": 0.02, "tokens": {"input": 100, "output": 10, "reasoning": 0, "cache": {"read": 5, "write": 0}}}));
    read_inbox(&mut ord);
    end("session.execution.succeeded", json!({"sessionID": sid}));
}

fn b64(s: &str) -> String {
    const B: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let d = s.as_bytes();
    let mut out = String::new();
    for ch in d.chunks(3) {
        let b = [ch[0], *ch.get(1).unwrap_or(&0), *ch.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        out.push(B[(n >> 18) as usize & 63] as char);
        out.push(B[(n >> 12) as usize & 63] as char);
        out.push(if ch.len() > 1 { B[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if ch.len() > 2 { B[n as usize & 63] as char } else { '=' });
    }
    out
}
