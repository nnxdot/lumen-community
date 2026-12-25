//! The account (`docs/ACCOUNT.md`): a list that only finds things. This is the client side, which an engine (and later
//! a phone's shell) uses to sign in, write its sealed card and read the others; and the card's sealing itself.
//!
//! Nothing here pairs or approves anything. A session token is the caller's to keep; nothing here stores it.

pub mod card;
pub mod device;
pub mod http;
pub mod join;

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio_tungstenite::{
    client_async_with_config,
    tungstenite::{self, Message, client::IntoClientRequest},
};

pub use card::{CARD_CHARS, Card, CardRelay, open, seal};
pub use http::Endpoint;

use crate::{Relay, wire};

/// How long a plain request may take.
pub const REQUEST_TIME: Duration = Duration::from_secs(15);
/// How long the service holds `signin/wait`, and what this side allows for it.
pub const WAIT_HELD: Duration = Duration::from_secs(25);
/// How often a watch pings the service, under its 10-minute idle limit.
pub const WATCH_PING: Duration = Duration::from_secs(240);
/// Entry and ask ids, and an account's id: 26 base32 characters (130 bits).
pub const ID_LEN: usize = 26;

pub const PATH: &str = "/v1/account";

/// What went wrong talking to the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountError {
    /// Nothing answered, or the connection broke.
    Unreachable(String),
    /// Something answered that is not the account service (a relay without it answers 404 to everything).
    NotAService(String),
    /// The service said no: its status, its code and its words, and when to try again for `too-many`.
    Refused { status: u16, code: String, message: String, retry_after: Option<u64> },
}

impl AccountError {
    /// The service's own code, when it answered: `unauthorized`, `too-many`, `full` and the rest.
    pub fn code(&self) -> Option<&str> {
        match self {
            AccountError::Refused { code, .. } => Some(code),
            _ => None,
        }
    }
}

impl std::fmt::Display for AccountError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AccountError::Unreachable(m) => write!(f, "the account service cannot be reached: {m}"),
            AccountError::NotAService(m) => write!(f, "not an account service: {m}"),
            AccountError::Refused { code, message, .. } => write!(f, "{code}: {message}"),
        }
    }
}

impl std::error::Error for AccountError {}

pub type Result<T> = std::result::Result<T, AccountError>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SigninStart {
    pub flow: String,
    pub user_code: String,
    pub verify_at: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountWho {
    pub id: String,
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SigninWait {
    Waiting,
    Denied,
    Expired,
    Done { session: String, account: AccountWho },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub card: String,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    pub id: String,
    pub to: String,
    pub kind: String,
    pub code: String,
    pub at: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountList {
    #[serde(default)]
    pub business: bool,
    #[serde(default)]
    pub founder: bool,
    pub account: AccountWho,
    pub entries: Vec<Entry>,
    pub asks: Vec<Ask>,
    pub sessions: u32,
    /// JOIN.md: the account's live joins (a service before them sends none).
    #[serde(default)]
    pub joins: Vec<JoinSeen>,
}

/// A join as the account's list shows it (JOIN.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinSeen {
    pub id: String,
    pub at: i64,
    pub expires_at: i64,
    /// `asked`, `answered`, `revealed`, `done` or `ended`.
    pub state: String,
    /// This session asked it.
    pub asked: bool,
    /// This session answered it.
    pub answered: bool,
}

/// A join as one of its two sides sees it (JOIN.md, "At the service").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinRecord {
    pub id: String,
    pub at: i64,
    pub expires_at: i64,
    pub state: String,
    pub commit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<join::Answer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reveal: Option<join::Reveal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AskMade {
    pub id: String,
    pub expires_at: i64,
}

/// JOIN.md: Lumen's own account service, which is Lumen's relay: `LUMEN_COMMUNITY_ACCOUNT_SERVICE` when the program runs (tests
/// point it at a stand-in on this computer), else the one given at build time. None in this tree: a build without it
/// says "Lumen's relay isn't set up in this build".
pub fn built_in_service() -> Option<String> {
    let run = std::env::var("LUMEN_COMMUNITY_ACCOUNT_SERVICE").ok().filter(|u| !u.trim().is_empty());
    let built = option_env!("LUMEN_COMMUNITY_ACCOUNT_SERVICE").map(str::to_string).filter(|u| !u.trim().is_empty());
    run.or(built).map(|u| u.trim().to_string())
}

/// A new random id: 26 base32 characters, as entries and asks use.
pub fn new_id() -> String {
    let mut b = [0u8; 17];
    getrandom::fill(&mut b).expect("the system's random numbers");
    let mut s = wire::base32(&b);
    s.truncate(ID_LEN);
    s
}

/// A 4-character code an asking device shows, so the person can tell which request is hers: base32 without the
/// letters that read alike.
pub fn new_ask_code() -> String {
    const ABC: &[u8] = b"ACDEFGHJKMNPQRTVWXY34679";
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).expect("the system's random numbers");
    b.iter().map(|x| ABC[*x as usize % ABC.len()] as char).collect()
}

/// The account service at a relay.
#[derive(Debug, Clone)]
pub struct Service {
    ep: Endpoint,
}

impl Service {
    /// The service at a relay's address, as the pairing link writes it.
    pub fn at_relay(relay: &Relay) -> Service {
        Service { ep: relay.http_endpoint() }
    }

    pub fn at(ep: Endpoint) -> Service {
        Service { ep }
    }

    pub fn endpoint(&self) -> &Endpoint {
        &self.ep
    }

    async fn call<T: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        session: Option<&str>,
        body: Option<Value>,
        time: Duration,
    ) -> Result<T> {
        self.call_with_headers(method, path, session, body, time, &[]).await
    }

    async fn call_with_headers<T: DeserializeOwned>(
        &self,
        method: &str,
        path: &str,
        session: Option<&str>,
        body: Option<Value>,
        time: Duration,
        extra: &[(&str, &str)],
    ) -> Result<T> {
        let auth = session.map(|s| format!("Bearer {s}"));
        let mut headers: Vec<(&str, &str)> = auth.as_deref().map(|a| ("Authorization", a)).into_iter().collect();
        headers.extend_from_slice(extra);
        let bytes = body.map(|b| serde_json::to_vec(&b).expect("JSON"));
        let a = self
            .ep
            .request(method, path, &headers, bytes.as_deref().map(|b| ("application/json", b)), time)
            .await
            .map_err(AccountError::Unreachable)?;
        let v: Option<Value> = serde_json::from_slice(&a.body).ok();
        if (200..300).contains(&a.status) {
            let v = v.ok_or_else(|| AccountError::NotAService(format!("HTTP {} without JSON", a.status)))?;
            return serde_json::from_value(v).map_err(|e| AccountError::NotAService(e.to_string()));
        }
        // An answer in the service's own words is the service's; anything else is not the service.
        match v.as_ref().and_then(|v| v.get("error")).and_then(Value::as_str) {
            Some(code) => Err(AccountError::Refused {
                status: a.status,
                code: code.to_string(),
                message: v.as_ref().and_then(|v| v.get("message")).and_then(Value::as_str).unwrap_or("").to_string(),
                retry_after: a.retry_after,
            }),
            None => Err(AccountError::NotAService(format!("HTTP {}", a.status))),
        }
    }

    pub async fn info(&self) -> Result<Value> {
        self.call("GET", "/v1/account/info", None, None, REQUEST_TIME).await
    }

    pub async fn signin(&self) -> Result<SigninStart> {
        self.call("POST", "/v1/account/signin", None, Some(json!({})), REQUEST_TIME).await
    }

    /// Waits on the service (it holds the request up to 25 s) for the person to type the code at the provider.
    pub async fn signin_wait(&self, flow: &str) -> Result<SigninWait> {
        let v: Value = self
            .call("POST", "/v1/account/signin/wait", None, Some(json!({ "flow": flow })), WAIT_HELD + REQUEST_TIME)
            .await?;
        let bad = || AccountError::NotAService("an unknown sign-in state".into());
        Ok(match v.get("state").and_then(Value::as_str).ok_or_else(bad)? {
            "waiting" => SigninWait::Waiting,
            "denied" => SigninWait::Denied,
            "expired" => SigninWait::Expired,
            "done" => SigninWait::Done {
                session: v.get("session").and_then(Value::as_str).ok_or_else(bad)?.to_string(),
                account: serde_json::from_value(v.get("account").cloned().ok_or_else(bad)?).map_err(|_| bad())?,
            },
            _ => return Err(bad()),
        })
    }

    pub async fn discord(&self, session: &str, command: Value) -> Result<Value> {
        self.call("POST", &format!("{PATH}/discord"), Some(session), Some(command), WAIT_HELD + REQUEST_TIME).await
    }

    pub async fn profile(&self, session: &str, command: Value) -> Result<Value> {
        let headers: &[(&str, &str)] = if command["op"] == "sync" { &[] } else { &[("X-Lumen-Banner", "1")] };
        self.call_with_headers("POST", &format!("{PATH}/profile"), Some(session), Some(command), REQUEST_TIME, headers).await
    }

    /// The minute-by-minute live publisher only needs the revision and sharing flags.
    /// Keep the original request format so older relays can answer it, too.
    pub async fn profile_for_sync(&self, session: &str) -> Result<Value> {
        self.call("POST", &format!("{PATH}/profile"), Some(session), Some(json!({"op":"get"})), REQUEST_TIME).await
    }

    pub async fn business(&self, session: &str, command: Value) -> Result<Value> {
        self.call("POST", &format!("{PATH}/business"), Some(session), Some(command), REQUEST_TIME).await
    }

    pub async fn list(&self, session: &str) -> Result<AccountList> {
        self.call("GET", PATH, Some(session), None, REQUEST_TIME).await
    }

    pub async fn put_entry(&self, session: &str, id: &str, sealed: &str) -> Result<i64> {
        let v: Value = self
            .call("PUT", &format!("{PATH}/entries/{id}"), Some(session), Some(json!({ "card": sealed })), REQUEST_TIME)
            .await?;
        Ok(v.get("at").and_then(Value::as_i64).unwrap_or(0))
    }

    pub async fn delete_entry(&self, session: &str, id: &str) -> Result<()> {
        let _: Value = self.call("DELETE", &format!("{PATH}/entries/{id}"), Some(session), None, REQUEST_TIME).await?;
        Ok(())
    }

    pub async fn ask(&self, session: &str, to: &str, kind: &str, code: &str) -> Result<AskMade> {
        let body = json!({ "to": to, "kind": kind, "code": code });
        self.call("POST", &format!("{PATH}/asks"), Some(session), Some(body), REQUEST_TIME).await
    }

    pub async fn delete_ask(&self, session: &str, id: &str) -> Result<()> {
        let _: Value = self.call("DELETE", &format!("{PATH}/asks/{id}"), Some(session), None, REQUEST_TIME).await?;
        Ok(())
    }

    pub async fn signout(&self, session: &str) -> Result<()> {
        let _: Value =
            self.call("POST", &format!("{PATH}/signout"), Some(session), Some(json!({})), REQUEST_TIME).await?;
        Ok(())
    }

    pub async fn signout_all(&self, session: &str) -> Result<()> {
        let _: Value =
            self.call("POST", &format!("{PATH}/signout-all"), Some(session), Some(json!({})), REQUEST_TIME).await?;
        Ok(())
    }

    /// Deletes the account and everything it holds at the service.
    pub async fn delete_account(&self, session: &str) -> Result<()> {
        let _: Value = self.call("DELETE", PATH, Some(session), None, REQUEST_TIME).await?;
        Ok(())
    }

    /// JOIN.md: a ticket for Lumen's relay, when this account includes it; `not-included` (403) when it doesn't.
    pub async fn relay_ticket(&self, session: &str) -> Result<(String, i64)> {
        let v: Value = self.call("POST", &format!("{PATH}/relay"), Some(session), Some(json!({})), REQUEST_TIME).await?;
        let t = v.get("ticket").and_then(Value::as_str).ok_or_else(|| AccountError::NotAService("no ticket".into()))?;
        Ok((t.to_string(), v.get("expiresAt").and_then(Value::as_i64).unwrap_or(0)))
    }

    // JOIN.md: a join's messages.

    pub async fn join_new(&self, session: &str, id: &str, commit: &str) -> Result<AskMade> {
        let body = json!({ "id": id, "commit": commit });
        self.call("POST", &format!("{PATH}/joins"), Some(session), Some(body), REQUEST_TIME).await
    }

    pub async fn join_get(&self, session: &str, id: &str) -> Result<JoinRecord> {
        self.call("GET", &format!("{PATH}/joins/{id}"), Some(session), None, REQUEST_TIME).await
    }

    pub async fn join_answer(&self, session: &str, id: &str, answer: &join::Answer) -> Result<()> {
        let body = serde_json::to_value(answer).expect("JSON");
        let _: Value = self.call("POST", &format!("{PATH}/joins/{id}/answer"), Some(session), Some(body), REQUEST_TIME).await?;
        Ok(())
    }

    pub async fn join_reveal(&self, session: &str, id: &str, reveal: &join::Reveal) -> Result<()> {
        let body = serde_json::to_value(reveal).expect("JSON");
        let _: Value = self.call("POST", &format!("{PATH}/joins/{id}/reveal"), Some(session), Some(body), REQUEST_TIME).await?;
        Ok(())
    }

    pub async fn join_result(&self, session: &str, id: &str, sealed: &str) -> Result<()> {
        let body = json!({ "sealed": sealed });
        let _: Value = self.call("POST", &format!("{PATH}/joins/{id}/result"), Some(session), Some(body), REQUEST_TIME).await?;
        Ok(())
    }

    /// Waits on the service (it holds the request up to 25 s) for the join to leave `state`.
    pub async fn join_wait(&self, session: &str, id: &str, state: &str) -> Result<JoinRecord> {
        let body = json!({ "state": state });
        self.call("POST", &format!("{PATH}/joins/{id}/wait"), Some(session), Some(body), WAIT_HELD + REQUEST_TIME).await
    }

    /// Ends a join; `refused` when the person said it is not hers.
    pub async fn join_end(&self, session: &str, id: &str, refused: bool) -> Result<()> {
        let body = if refused { json!({ "why": "refused" }) } else { json!({}) };
        let _: Value = self.call("DELETE", &format!("{PATH}/joins/{id}"), Some(session), Some(body), REQUEST_TIME).await?;
        Ok(())
    }

    /// Opens the watch: a WebSocket on which the service says when the list or the asks changed.
    pub async fn watch(&self, session: &str) -> Result<Watch> {
        let conn = tokio::time::timeout(crate::CONNECT_TIME, self.ep.connect())
            .await
            .map_err(|_| AccountError::Unreachable("no answer".into()))?
            .map_err(AccountError::Unreachable)?;
        let scheme = if self.ep.is_plain() { "ws" } else { "wss" };
        let url = format!("{scheme}://{}{PATH}/watch", self.ep.authority());
        let mut req = url.into_client_request().map_err(|e| AccountError::NotAService(e.to_string()))?;
        req.headers_mut().insert(
            "Authorization",
            format!("Bearer {session}").parse().map_err(|_| AccountError::NotAService("a bad session".into()))?,
        );
        let ws = tokio::time::timeout(
            crate::CONNECT_TIME,
            client_async_with_config(req, conn, Some(crate::conn::ws_config())),
        )
        .await
        .map_err(|_| AccountError::Unreachable("no answer".into()))?;
        match ws {
            Ok((ws, _)) => {
                Ok(Watch { ws, ping: tokio::time::interval_at(tokio::time::Instant::now() + WATCH_PING, WATCH_PING) })
            }
            Err(tungstenite::Error::Http(resp)) if resp.status().as_u16() == 401 => Err(AccountError::Refused {
                status: 401,
                code: "unauthorized".into(),
                message: "the session has ended".into(),
                retry_after: None,
            }),
            Err(tungstenite::Error::Http(resp)) if resp.status().as_u16() == 429 => Err(AccountError::Refused {
                status: 429,
                code: "too-many".into(),
                message: "too many watches".into(),
                retry_after: None,
            }),
            Err(tungstenite::Error::Http(resp)) => Err(AccountError::NotAService(format!("HTTP {}", resp.status()))),
            Err(e) => Err(AccountError::Unreachable(e.to_string())),
        }
    }
}

/// What the watch says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchEvent {
    /// `entries` or `asks`.
    Changed(String),
    /// The session ended (signed out everywhere, or the account was deleted).
    Ended,
}

/// A held watch. [`Watch::next`] pings the service itself, every 4 minutes.
pub struct Watch {
    ws: tokio_tungstenite::WebSocketStream<crate::Conn>,
    ping: tokio::time::Interval,
}

impl Watch {
    /// The next thing the service says; an error when the watch is gone (open it again after a pause).
    pub async fn next(&mut self) -> Result<WatchEvent> {
        loop {
            tokio::select! {
                m = self.ws.next() => match m {
                    Some(Ok(Message::Text(t))) => {
                        let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
                        if v.get("ended").and_then(Value::as_bool) == Some(true) {
                            return Ok(WatchEvent::Ended);
                        }
                        if let Some(c) = v.get("changed").and_then(Value::as_str) {
                            return Ok(WatchEvent::Changed(c.to_string()));
                        }
                    }
                    Some(Ok(Message::Close(f))) => {
                        if f.as_ref().is_some_and(|f| u16::from(f.code) == 4401) {
                            return Ok(WatchEvent::Ended);
                        }
                        return Err(AccountError::Unreachable("the watch was closed".into()));
                    }
                    Some(Ok(_)) => {}
                    Some(Err(e)) => return Err(AccountError::Unreachable(e.to_string())),
                    None => return Err(AccountError::Unreachable("the watch was closed".into())),
                },
                _ = self.ping.tick() => {
                    if self.ws.send(Message::Ping(Vec::new().into())).await.is_err() {
                        return Err(AccountError::Unreachable("the watch was closed".into()));
                    }
                }
            }
        }
    }

    pub async fn close(mut self) {
        let _ = tokio::time::timeout(Duration::from_secs(2), self.ws.close(None)).await;
    }
}
