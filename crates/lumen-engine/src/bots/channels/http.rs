//! A small HTTP/1.1 client for the services a bot is reached on (Telegram, Discord, Slack), and their WebSockets
//! (Discord's Gateway, Slack's Socket Mode). One request a connection; a JSON body each way; an answer of at most
//! 4 MB, read whole by its length, its chunks or the connection's end. https with the public authorities' roots;
//! plain http only to this computer (the stand-ins tests use).
//!
//! **Stand-ins only** (`Services::standins_only`, on whenever the engine runs the fake agent: every test and checker):
//! an address that is not this computer is refused before anything is sent, so a test can never reach a real service.

use std::{sync::Arc, time::Duration};

use rustls::{ClientConfig, pki_types::ServerName};
use serde_json::Value;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
};

const ANSWER_MAX: usize = 4 * 1024 * 1024;
const CONNECT: Duration = Duration::from_secs(15);

/// Where each service is: the real ones, or a test's stand-ins.
#[derive(Debug, Clone)]
pub struct Services {
    pub telegram: String,
    pub discord: String,
    pub discord_gateway: String,
    pub slack: String,
    /// r23-usage2: OpenCode Go's meters (`agents/opencode_go.rs`), `GET` with the Go key as a bearer token.
    pub opencode_go: String,
    /// Only addresses on this computer are called (set for the fake agent: tests and checkers).
    pub standins_only: bool,
}

impl Default for Services {
    /// The real services, unless the environment names stand-ins (`LUMEN_NEXT_TELEGRAM_API` …, for the checkers'
    /// engine), and stand-ins only when `LUMEN_NEXT_STANDINS_ONLY` is set.
    fn default() -> Self {
        let env = |k: &str, d: &str| std::env::var(k).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| d.to_string());
        Services {
            telegram: env("LUMEN_NEXT_TELEGRAM_API", "https://api.telegram.org"),
            discord: env("LUMEN_NEXT_DISCORD_API", "https://discord.com/api/v10"),
            discord_gateway: env("LUMEN_NEXT_DISCORD_GATEWAY", "wss://gateway.discord.gg/?v=10&encoding=json"),
            slack: env("LUMEN_NEXT_SLACK_API", "https://slack.com/api"),
            opencode_go: env("LUMEN_NEXT_OPENCODE_GO_API", crate::agents::opencode_go::USAGE_URL),
            standins_only: std::env::var("LUMEN_NEXT_STANDINS_ONLY").is_ok(),
        }
    }
}

impl Services {
    /// Stand-ins at one address (tests): every service under its own path there.
    pub fn standins(base: &str) -> Services {
        let ws = base.replacen("http://", "ws://", 1);
        Services {
            telegram: format!("{base}/telegram"),
            discord: format!("{base}/discord/api"),
            discord_gateway: format!("{ws}/discord/gateway"),
            slack: format!("{base}/slack/api"),
            opencode_go: format!("{base}/opencode-go/usage"),
            standins_only: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Url {
    pub secure: bool,
    pub host: String,
    pub port: u16,
    /// The path and query, from `/`.
    pub path: String,
}

pub(crate) fn parse(url: &str) -> Result<Url, String> {
    let bad = || format!("not an address Lumen calls: {}", url.chars().take(80).collect::<String>());
    let (secure, rest) = if let Some(r) = url.strip_prefix("https://").or_else(|| url.strip_prefix("wss://")) {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://").or_else(|| url.strip_prefix("ws://")) {
        (false, r)
    } else {
        return Err(bad());
    };
    let (auth, path) = match rest.find(['/', '?']) {
        Some(i) => (&rest[..i], rest[i..].to_string()),
        None => (rest, "/".to_string()),
    };
    let path = if path.starts_with('?') { format!("/{path}") } else { path };
    if auth.is_empty() || auth.contains('@') || path.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(bad());
    }
    let (host, port) = match auth.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') => (h.to_string(), p.parse::<u16>().map_err(|_| bad())?),
        Some(_) => return Err(bad()),
        None => (auth.to_string(), if secure { 443 } else { 80 }),
    };
    Ok(Url { secure, host, port, path })
}

fn loopback(host: &str) -> bool {
    host == "localhost" || host.parse::<std::net::IpAddr>().is_ok_and(|a| a.is_loopback())
}

/// Whether Lumen may call this address: https anywhere (unless stand-ins only), plain http only on this computer.
pub(crate) fn check(u: &Url, standins_only: bool) -> Result<(), String> {
    if standins_only && !loopback(&u.host) {
        return Err(format!("{} is not this computer: a test calls only stand-ins", u.host));
    }
    if !u.secure && !loopback(&u.host) {
        return Err(format!("{} is not reached over plain http", u.host));
    }
    Ok(())
}

fn tls() -> Result<Arc<ClientConfig>, String> {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let provider = lumen_tls::provider();
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

pub(crate) trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

/// A connection to `u`, with TLS for https and wss.
pub(crate) async fn open(u: &Url) -> Result<Box<dyn Io>, String> {
    let tcp = tokio::time::timeout(CONNECT, TcpStream::connect((u.host.as_str(), u.port)))
        .await
        .map_err(|_| format!("{} did not answer", u.host))?
        .map_err(|e| format!("{}: {e}", u.host))?;
    let _ = tcp.set_nodelay(true);
    if !u.secure {
        return Ok(Box::new(tcp));
    }
    let name = ServerName::try_from(u.host.clone()).map_err(|_| format!("not a host name: {}", u.host))?;
    let s = tokio::time::timeout(CONNECT, tokio_rustls::TlsConnector::from(tls()?).connect(name, tcp))
        .await
        .map_err(|_| format!("{} did not answer", u.host))?
        .map_err(|e| format!("{}: TLS: {e}", u.host))?;
    Ok(Box::new(s))
}

/// An answer: its status and body.
#[derive(Debug)]
pub struct Answer {
    pub status: u16,
    pub retry_after: Option<u64>,
    pub body: Vec<u8>,
    /// Round 16, lane mcp: the answer's headers, each name in lower case (an MCP server's `mcp-session-id`).
    pub headers: Vec<(String, String)>,
}

impl Answer {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// One request: `body` with its content type; `headers` as they are. Never follows a redirect.
pub async fn request(
    url: &str,
    standins_only: bool,
    method: &str,
    headers: &[(&str, &str)],
    body: Option<(&str, &[u8])>,
    time: Duration,
) -> Result<Answer, String> {
    request_max(url, standins_only, method, headers, body, time, ANSWER_MAX).await
}

/// Round 16, lane mcp: `request` that stops reading once the answer's body passes `max` bytes (an MCP server's
/// picture: 64 KB), so a large answer is never held whole.
pub async fn request_max(
    url: &str,
    standins_only: bool,
    method: &str,
    headers: &[(&str, &str)],
    body: Option<(&str, &[u8])>,
    time: Duration,
    max: usize,
) -> Result<Answer, String> {
    let u = parse(url)?;
    check(&u, standins_only)?;
    tokio::time::timeout(time, inner(&u, method, headers, body, max.min(ANSWER_MAX)))
        .await
        .map_err(|_| format!("{} gave no answer in {} s", u.host, time.as_secs()))?
}

/// A JSON request: `(status, body)`.
pub async fn json(
    url: &str,
    standins_only: bool,
    method: &str,
    headers: &[(&str, &str)],
    body: Option<&Value>,
    time: Duration,
) -> Result<Answer, String> {
    let bytes = body.map(|b| serde_json::to_vec(b).expect("json"));
    request(url, standins_only, method, headers, bytes.as_deref().map(|b| ("application/json; charset=utf-8", b)), time)
        .await
}

async fn inner(u: &Url, method: &str, headers: &[(&str, &str)], body: Option<(&str, &[u8])>, max: usize) -> Result<Answer, String> {
    let mut conn = open(u).await?;
    let host = if (u.secure && u.port == 443) || (!u.secure && u.port == 80) {
        u.host.clone()
    } else {
        format!("{}:{}", u.host, u.port)
    };
    // An Accept the caller gives (an MCP server's, which wants an event stream allowed too) stands for the usual one.
    let accept = if headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("accept")) { "" } else { "Accept: application/json\r\n" };
    let mut head = format!(
        "{method} {} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: LumenNext (https://lumen.nnx.fyi, 1)\r\n{accept}Accept-Encoding: identity\r\nConnection: close\r\n",
        u.path
    );
    for (k, v) in headers {
        if k.contains(['\r', '\n', ':']) || v.contains(['\r', '\n']) {
            return Err("a header with a line break".into());
        }
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    match body {
        Some((kind, b)) => head.push_str(&format!("Content-Type: {kind}\r\nContent-Length: {}\r\n\r\n", b.len())),
        None if method == "GET" => head.push_str("\r\n"),
        None => head.push_str("Content-Length: 0\r\n\r\n"),
    }
    let io = |e: std::io::Error| format!("{}: {e}", u.host);
    conn.write_all(head.as_bytes()).await.map_err(io)?;
    if let Some((_, b)) = body {
        conn.write_all(b).await.map_err(io)?;
    }
    conn.flush().await.map_err(io)?;
    let mut buf = Vec::with_capacity(8192);
    let mut chunk = [0u8; 16384];
    loop {
        let n = match conn.read(&mut chunk).await {
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof && !buf.is_empty() => 0,
            Err(e) => return Err(io(e)),
        };
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() > max + 16384 {
            return Err(if max == ANSWER_MAX { format!("{}: an answer over 4 MB", u.host) } else { format!("{}: an answer over {} KB", u.host, max / 1024) });
        }
        if let Some(a) = whole(&buf)? {
            return Ok(a);
        }
    }
    whole_at_end(&buf).ok_or_else(|| format!("{}: not an HTTP answer", u.host))
}

struct Head {
    headers: Vec<(String, String)>,
    status: u16,
    len: usize,
    length: Option<usize>,
    chunked: bool,
    retry_after: Option<u64>,
}

fn head(buf: &[u8]) -> Result<Option<Head>, String> {
    let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") else { return Ok(None) };
    let text = String::from_utf8_lossy(&buf[..end]);
    let mut lines = text.split("\r\n");
    let status = lines
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or("not an HTTP answer")?;
    let (mut length, mut chunked, mut retry_after) = (None, false, None);
    let mut headers = Vec::new();
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
            headers.push((k.clone(), v.to_string()));
            match k.as_str() {
                "content-length" => length = v.parse().ok(),
                "transfer-encoding" => chunked = v.to_ascii_lowercase().contains("chunked"),
                "retry-after" => retry_after = v.parse::<f64>().ok().map(|s| s.ceil() as u64),
                _ => {}
            }
        }
    }
    Ok(Some(Head { headers, status, len: end + 4, length, chunked, retry_after }))
}

/// The chunks of a chunked body, when they are all there.
fn unchunk(mut b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let i = b.windows(2).position(|w| w == b"\r\n")?;
        let size = usize::from_str_radix(String::from_utf8_lossy(&b[..i]).split(';').next()?.trim(), 16).ok()?;
        b = &b[i + 2..];
        if size == 0 {
            return Some(out);
        }
        if b.len() < size + 2 {
            return None;
        }
        out.extend_from_slice(&b[..size]);
        b = &b[size + 2..];
    }
}

fn whole(buf: &[u8]) -> Result<Option<Answer>, String> {
    let Some(h) = head(buf)? else { return Ok(None) };
    let rest = &buf[h.len..];
    let body = if h.chunked {
        unchunk(rest)
    } else if let Some(n) = h.length {
        (rest.len() >= n).then(|| rest[..n].to_vec())
    } else {
        None
    };
    Ok(body.map(|body| Answer { status: h.status, retry_after: h.retry_after, body, headers: h.headers }))
}

fn whole_at_end(buf: &[u8]) -> Option<Answer> {
    let h = head(buf).ok()??;
    let rest = &buf[h.len..];
    let body = if h.chunked { unchunk(rest)? } else { rest[..h.length.unwrap_or(rest.len()).min(rest.len())].to_vec() };
    Some(Answer { status: h.status, retry_after: h.retry_after, body, headers: h.headers })
}

pub(crate) type Socket = tokio_tungstenite::WebSocketStream<Box<dyn Io>>;

/// A WebSocket to `url` (`wss://`, or `ws://` on this computer).
pub(crate) async fn socket(url: &str, standins_only: bool) -> Result<Socket, String> {
    let u = parse(url)?;
    check(&u, standins_only)?;
    let conn = open(&u).await?;
    let cfg = tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(16 << 20))
        .max_frame_size(Some(16 << 20));
    let (ws, _) = tokio::time::timeout(CONNECT, tokio_tungstenite::client_async_with_config(url, conn, Some(cfg)))
        .await
        .map_err(|_| format!("{} did not answer", u.host))?
        .map_err(|e| format!("{}: {e}", u.host))?;
    Ok(ws)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer_while_stand_ins_only() {
        let real = parse("https://api.telegram.org/botX/getMe").unwrap();
        assert!(check(&real, true).is_err());
        assert!(check(&real, false).is_ok());
        let plain = parse("http://api.telegram.org/x").unwrap();
        assert!(check(&plain, false).is_err());
        let local = parse("http://127.0.0.1:9/telegram/botX/getMe").unwrap();
        assert!(check(&local, true).is_ok());
        assert_eq!(local.path, "/telegram/botX/getMe");
        assert!(parse("https://user@host/x").is_err());
    }

    #[test]
    fn answers_read_whole() {
        let a = whole(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nabcd\r\n2\r\nef\r\n0\r\n\r\n").unwrap().unwrap();
        assert_eq!(a.body, b"abcdef");
        assert!(whole(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nabc").unwrap().is_none());
        let a = whole_at_end(b"HTTP/1.1 429 Too\r\nRetry-After: 1.5\r\n\r\n{}").unwrap();
        assert_eq!((a.status, a.retry_after, a.body.as_slice()), (429, Some(2), &b"{}"[..]));
    }

    /// Round 16, lane mcp: a capped request stops reading once the answer passes its cap (a server's picture: 64 KB),
    /// where the server would have sent 2 MB and never closes.
    #[tokio::test]
    async fn a_capped_request_stops_at_its_cap() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut c, _) = l.accept().await.unwrap();
            let mut req = [0u8; 1024];
            let _ = c.read(&mut req).await;
            let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: 2097152\r\n\r\n").await;
            let block = [0u8; 16384];
            for _ in 0..128 {
                if c.write_all(&block).await.is_err() {
                    break;
                }
            }
            tokio::time::sleep(Duration::from_secs(10)).await;
        });
        let url = format!("http://127.0.0.1:{port}/huge.png");
        let e = request_max(&url, true, "GET", &[], None, Duration::from_secs(5), 64 * 1024).await.unwrap_err();
        assert!(e.contains("over 64 KB"), "{e}");
    }
}
