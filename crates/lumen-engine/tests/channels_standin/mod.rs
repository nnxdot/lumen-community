//! Stand-ins for Telegram's Bot API, Discord (its REST API and its Gateway) and Slack (its Web API and Socket Mode),
//! on 127.0.0.1, for the channels tests (docs/CHANNELS.md). Nothing here reaches any real service: the engine is
//! pointed at these by `Services::standins`, and with the fake agent it refuses any other address anyway.
#![allow(dead_code)]

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
    sync::{Notify, mpsc},
};
use tokio_tungstenite::tungstenite::Message;

/// One call a stand-in took: its method and path, the Authorization it carried, and its body.
#[derive(Debug, Clone)]
pub struct Call {
    pub method: String,
    pub path: String,
    pub auth: String,
    pub body: Value,
}

#[derive(Default)]
pub struct Inner {
    pub calls: Vec<Call>,
    pub updates: VecDeque<Value>,
    pub update_id: i64,
    pub message_id: i64,
    /// What a Gateway (Discord) or a socket (Slack) is sent next.
    pub discord_tx: Option<mpsc::UnboundedSender<Value>>,
    pub slack_tx: Option<mpsc::UnboundedSender<Value>>,
    pub identify: Option<Value>,
    pub acks: Vec<String>,
    /// Discord's answer to the token, or 4004 for a refused one.
    pub refuse_gateway: bool,
}

#[derive(Clone)]
pub struct StandIn {
    pub inner: Arc<Mutex<Inner>>,
    pub http: String,
    pub ws: String,
    poke: Arc<Notify>,
}

impl StandIn {
    pub async fn start() -> StandIn {
        let h = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let w = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let http = format!("http://127.0.0.1:{}", h.local_addr().unwrap().port());
        let ws = format!("ws://127.0.0.1:{}", w.local_addr().unwrap().port());
        let s = StandIn { inner: Arc::default(), http: http.clone(), ws, poke: Arc::new(Notify::new()) };
        let s2 = s.clone();
        tokio::spawn(async move {
            while let Ok((c, _)) = h.accept().await {
                let s = s2.clone();
                tokio::spawn(async move { s.serve_http(c).await });
            }
        });
        let s3 = s.clone();
        tokio::spawn(async move {
            while let Ok((c, _)) = w.accept().await {
                let s = s3.clone();
                tokio::spawn(async move { s.serve_ws(c).await });
            }
        });
        s
    }

    /// The services as the engine's config takes them: this stand-in for each, its WebSockets on the second port.
    pub fn services(&self) -> lumen_engine::bots::Services {
        let mut sv = lumen_engine::bots::Services::standins(&self.http);
        sv.discord_gateway = format!("{}/discord/gateway", self.ws);
        sv
    }

    pub fn calls(&self) -> Vec<Call> {
        self.inner.lock().unwrap().calls.clone()
    }

    /// Calls to paths that end with `tail`.
    pub fn calls_to(&self, tail: &str) -> Vec<Call> {
        self.calls().into_iter().filter(|c| c.path.ends_with(tail)).collect()
    }

    /// Waits until `f` holds of the calls, 20 s at most.
    pub async fn until(&self, what: &str, f: impl Fn(&[Call]) -> bool) -> Vec<Call> {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        loop {
            let c = self.calls();
            if f(&c) {
                return c;
            }
            if tokio::time::Instant::now() > deadline {
                let seen: Vec<String> = c.iter().map(|c| format!("{} {} {}", c.method, c.path, c.body)).collect();
                panic!("stand-in: timed out waiting for {what}; saw:\n{}", seen.join("\n"));
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }

    /// A Telegram update for the next getUpdates.
    pub fn telegram(&self, update: Value) {
        let mut g = self.inner.lock().unwrap();
        g.update_id += 1;
        let mut u = update;
        u["update_id"] = json!(g.update_id);
        g.updates.push_back(u);
        drop(g);
        self.poke.notify_waiters();
    }

    /// A Telegram message from `user` in a chat (its own id in a private chat).
    pub fn tg_message(&self, user: i64, chat: i64, private: bool, text: &str) {
        let id = {
            let mut g = self.inner.lock().unwrap();
            g.message_id += 1;
            g.message_id
        };
        self.telegram(json!({"message": {"message_id": id, "from": {"id": user, "is_bot": false, "first_name": format!("User{user}"), "username": format!("user{user}")},
            "chat": {"id": chat, "type": if private { "private" } else { "group" }}, "date": 1, "text": text}}));
    }

    /// A Gateway dispatch to the connected Discord session.
    pub async fn discord(&self, t: &str, d: Value) {
        self.push(true, json!({"op": 0, "t": t, "s": 2, "d": d})).await;
    }

    /// Sends to the socket that is open now, waiting (5 s at most) for one after a reconnect.
    async fn push(&self, discord: bool, v: Value) {
        for _ in 0..100 {
            let tx = {
                let g = self.inner.lock().unwrap();
                if discord { g.discord_tx.clone() } else { g.slack_tx.clone() }
            };
            if let Some(tx) = tx
                && tx.send(v.clone()).is_ok()
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("no socket is open");
    }

    /// A Socket Mode envelope to the connected Slack socket.
    pub async fn slack(&self, event: Value) {
        let env = format!("env-{}", lumen_engine::util::random_chars(6));
        self.push(false, json!({"type": "events_api", "envelope_id": env, "payload": {"event": event}})).await;
    }

    async fn serve_http(&self, c: tokio::net::TcpStream) {
        let (r, mut w) = c.into_split();
        let mut r = BufReader::new(r);
        let mut line = String::new();
        if r.read_line(&mut line).await.unwrap_or(0) == 0 {
            return;
        }
        let mut p = line.split_whitespace();
        let (method, path) = (p.next().unwrap_or("").to_string(), p.next().unwrap_or("").to_string());
        let (mut len, mut auth) = (0usize, String::new());
        loop {
            let mut h = String::new();
            if r.read_line(&mut h).await.unwrap_or(0) == 0 {
                return;
            }
            let h = h.trim_end();
            if h.is_empty() {
                break;
            }
            if let Some((k, v)) = h.split_once(':') {
                match k.trim().to_ascii_lowercase().as_str() {
                    "content-length" => len = v.trim().parse().unwrap_or(0),
                    "authorization" => auth = v.trim().to_string(),
                    _ => {}
                }
            }
        }
        let mut body = vec![0u8; len];
        let _ = r.read_exact(&mut body).await;
        let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        let answer = self.answer(&method, &path, &auth, &body).await;
        let text = answer.to_string();
        let out = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
            text.len()
        );
        let _ = w.write_all(out.as_bytes()).await;
    }

    async fn answer(&self, method: &str, path: &str, auth: &str, body: &Value) -> Value {
        if !path.ends_with("/getUpdates") {
            self.inner.lock().unwrap().calls.push(Call {
                method: method.into(),
                path: path.into(),
                auth: auth.into(),
                body: body.clone(),
            });
        }
        let next_id = || {
            let mut g = self.inner.lock().unwrap();
            g.message_id += 1;
            g.message_id
        };
        if let Some(rest) = path.strip_prefix("/telegram/bot") {
            let (token, m) = rest.split_once('/').unwrap_or(("", ""));
            if token == "refused" {
                return json!({"ok": false, "error_code": 401, "description": "Unauthorized"});
            }
            return match m {
                "getMe" => json!({"ok": true, "result": {"id": 7000, "is_bot": true, "username": "lumi_helper_bot", "first_name": "Lumi"}}),
                "getUpdates" => {
                    let offset = body["offset"].as_i64().unwrap_or(0);
                    let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
                    loop {
                        let got: Vec<Value> = {
                            let mut g = self.inner.lock().unwrap();
                            g.updates.retain(|u| u["update_id"].as_i64().unwrap_or(0) >= offset);
                            g.updates.iter().cloned().collect()
                        };
                        if !got.is_empty() || tokio::time::Instant::now() > deadline {
                            return json!({"ok": true, "result": got});
                        }
                        let _ = tokio::time::timeout(Duration::from_millis(200), self.poke.notified()).await;
                    }
                }
                "sendMessage" => {
                    json!({"ok": true, "result": {"message_id": next_id(), "chat": {"id": body["chat_id"]}, "text": body["text"]}})
                }
                "editMessageText" => json!({"ok": true, "result": {"message_id": body["message_id"]}}),
                _ => json!({"ok": true, "result": true}),
            };
        }
        if let Some(rest) = path.strip_prefix("/discord/api") {
            if rest == "/users/@me/channels" {
                return json!({"id": format!("dm-{}", body["recipient_id"].as_str().unwrap_or(""))});
            }
            if rest.ends_with("/messages") && method == "POST" {
                return json!({"id": format!("m{}", next_id()), "channel_id": rest.split('/').nth(2)});
            }
            return json!({"id": "x"});
        }
        if let Some(m) = path.strip_prefix("/slack/api/") {
            return match m {
                "auth.test" => json!({"ok": true, "user_id": "UBOT", "user": "lumi"}),
                "apps.connections.open" => json!({"ok": true, "url": format!("{}/slack/socket", self.ws)}),
                "chat.postMessage" => json!({"ok": true, "channel": body["channel"], "ts": format!("{}.0001", next_id())}),
                _ => json!({"ok": true}),
            };
        }
        json!({"ok": false})
    }

    async fn serve_ws(&self, c: tokio::net::TcpStream) {
        let path = Arc::new(Mutex::new(String::new()));
        let p2 = path.clone();
        #[allow(clippy::result_large_err)]
        let cb = move |req: &tokio_tungstenite::tungstenite::handshake::server::Request,
                       resp: tokio_tungstenite::tungstenite::handshake::server::Response| {
            *p2.lock().unwrap() = req.uri().path().to_string();
            Ok(resp)
        };
        let Ok(mut ws) = tokio_tungstenite::accept_hdr_async(c, cb).await else { return };
        let path = path.lock().unwrap().clone();
        let (tx, mut rx) = mpsc::unbounded_channel::<Value>();
        let discord = path.starts_with("/discord");
        if discord {
            self.inner.lock().unwrap().discord_tx = Some(tx);
            let _ = ws.send(Message::text(json!({"op": 10, "d": {"heartbeat_interval": 45000}}).to_string())).await;
        } else {
            self.inner.lock().unwrap().slack_tx = Some(tx);
            let _ = ws.send(Message::text(json!({"type": "hello"}).to_string())).await;
        }
        loop {
            tokio::select! {
                m = ws.next() => {
                    let Some(Ok(Message::Text(t))) = m else { return };
                    let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
                    if discord && v["op"].as_i64() == Some(2) {
                        let refuse = {
                            let mut g = self.inner.lock().unwrap();
                            g.identify = Some(v.clone());
                            g.refuse_gateway
                        };
                        if refuse {
                            let _ = ws.close(Some(tokio_tungstenite::tungstenite::protocol::CloseFrame { code: 4004u16.into(), reason: "Authentication failed".into() })).await;
                            return;
                        }
                        let ready = json!({"op": 0, "t": "READY", "s": 1, "d": {"user": {"id": "B1", "username": "lumi"}, "guilds": [{"id": "G1"}]}});
                        let _ = ws.send(Message::text(ready.to_string())).await;
                    }
                    if let Some(env) = v["envelope_id"].as_str() {
                        self.inner.lock().unwrap().acks.push(env.to_string());
                    }
                }
                Some(v) = rx.recv() => {
                    if ws.send(Message::text(v.to_string())).await.is_err() {
                        return;
                    }
                }
            }
        }
    }
}
