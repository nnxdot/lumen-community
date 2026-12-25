//! The little HTTP the relay speaks: one request head, then a WebSocket upgrade or a short answer.

use std::{
    io,
    net::IpAddr,
    pin::Pin,
    task::{Context, Poll},
};

use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf},
    net::TcpStream,
};
use tokio_rustls::server::TlsStream;

/// The longest request head the relay reads.
const HEAD_MAX: usize = 8 * 1024;

/// A connection to the relay: plain TCP behind a proxy, or with the relay's own TLS.
pub enum Io {
    Plain(TcpStream),
    Tls(Box<TlsStream<TcpStream>>),
}

impl AsyncRead for Io {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Io::Plain(s) => Pin::new(s).poll_read(cx, buf),
            Io::Tls(s) => Pin::new(s.as_mut()).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Io {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Io::Plain(s) => Pin::new(s).poll_write(cx, buf),
            Io::Tls(s) => Pin::new(s.as_mut()).poll_write(cx, buf),
        }
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Io::Plain(s) => Pin::new(s).poll_flush(cx),
            Io::Tls(s) => Pin::new(s.as_mut()).poll_flush(cx),
        }
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Io::Plain(s) => Pin::new(s).poll_shutdown(cx),
            Io::Tls(s) => Pin::new(s.as_mut()).poll_shutdown(cx),
        }
    }
}

/// What the relay needs from a request head.
pub struct Head {
    pub method: String,
    pub path: String,
    /// `Sec-WebSocket-Key`, when the request asks for a WebSocket (version 13, `Upgrade: websocket`).
    pub ws_key: Option<String>,
    /// A request that names `Upgrade: websocket` but lacks the rest.
    pub bad_upgrade: bool,
    /// The address the proxy says the request came from, when the relay is told to read it.
    pub forwarded: Option<IpAddr>,
    /// The `Host` header: the name a host dialled, which its proof is bound to (when the relay is given no `--name`).
    pub host: Option<String>,
}

/// Reads one request head. Returns it and whatever came after it.
pub async fn read_head(io: &mut Io, address_header: Option<&str>) -> io::Result<(Head, Vec<u8>)> {
    let mut buf = Vec::with_capacity(1024);
    loop {
        let mut chunk = [0u8; 1024];
        let n = io.read(&mut chunk).await?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        buf.extend_from_slice(&chunk[..n]);
        let mut headers = [httparse::EMPTY_HEADER; 32];
        let mut req = httparse::Request::new(&mut headers);
        match req.parse(&buf) {
            Ok(httparse::Status::Complete(len)) => {
                let head = to_head(&req, address_header);
                return Ok((head, buf.split_off(len)));
            }
            Ok(httparse::Status::Partial) if buf.len() < HEAD_MAX => continue,
            Ok(httparse::Status::Partial) => return Err(io::Error::new(io::ErrorKind::InvalidData, "head too long")),
            Err(e) => return Err(io::Error::new(io::ErrorKind::InvalidData, e)),
        }
    }
}

fn to_head(req: &httparse::Request<'_, '_>, address_header: Option<&str>) -> Head {
    let get = |name: &str| {
        req.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .and_then(|h| std::str::from_utf8(h.value).ok())
            .map(str::trim)
    };
    let has_token = |name: &str, token: &str| {
        req.headers
            .iter()
            .filter(|h| h.name.eq_ignore_ascii_case(name))
            .filter_map(|h| std::str::from_utf8(h.value).ok())
            .flat_map(|v| v.split(','))
            .any(|t| t.trim().eq_ignore_ascii_case(token))
    };
    let wants_ws = has_token("upgrade", "websocket");
    let ws_ok = wants_ws && has_token("connection", "upgrade") && get("sec-websocket-version") == Some("13");
    let ws_key = if ws_ok { get("sec-websocket-key").filter(|k| !k.is_empty()).map(str::to_string) } else { None };
    // The proxy appends the address it saw: the last entry is the one it vouches for.
    let forwarded = address_header
        .and_then(|name| req.headers.iter().rev().find(|h| h.name.eq_ignore_ascii_case(name)).map(|h| h.value))
        .and_then(|v| std::str::from_utf8(v).ok())
        .and_then(|v| v.rsplit(',').next())
        .and_then(|v| v.trim().parse().ok());
    Head {
        method: req.method.unwrap_or("").to_string(),
        path: req.path.unwrap_or("").split('?').next().unwrap_or("").to_string(),
        bad_upgrade: wants_ws && ws_key.is_none(),
        ws_key,
        forwarded,
        host: get("host").map(str::to_string),
    }
}

/// A short answer, then the connection closes.
pub async fn respond(io: &mut Io, status: &str, content_type: &str, body: &[u8]) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    io.write_all(head.as_bytes()).await?;
    io.write_all(body).await?;
    io.flush().await?;
    let _ = io.shutdown().await;
    Ok(())
}

/// Accepts the WebSocket upgrade.
pub async fn switch(io: &mut Io, key: &str) -> io::Result<()> {
    let accept = tokio_tungstenite::tungstenite::handshake::derive_accept_key(key.as_bytes());
    let head = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
    );
    io.write_all(head.as_bytes()).await?;
    io.flush().await
}
