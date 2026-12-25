//! The relay's address, and opening a WebSocket to it (plain `ws` or `wss`).

use std::{
    io,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};

use futures_util::StreamExt;
use rustls::{ClientConfig, pki_types::ServerName};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::TcpStream,
};
use tokio_rustls::{TlsConnector, client::TlsStream};
use tokio_tungstenite::{
    WebSocketStream, client_async_with_config,
    tungstenite::{self, Message, protocol::WebSocketConfig},
};

use crate::{Error, wire};

/// How long reaching the relay may take: the TCP connection, TLS and the WebSocket's upgrade together.
pub const CONNECT_TIME: Duration = Duration::from_secs(10);

/// The largest frame this side sends, and the one the relay takes by default (64 KB).
pub const FRAME_MAX: usize = 64 * 1024;

/// Where a relay is. Written as in the pairing link's `r=`: `host[:port]` means `wss://host[:port]` (port 443 when
/// left out). A full `ws://` or `wss://` address is also read, so a relay on 127.0.0.1 without TLS can be used.
#[derive(Clone)]
pub struct Relay {
    secure: bool,
    host: String,
    port: u16,
    tls: Option<Arc<ClientConfig>>,
}

impl std::fmt::Debug for Relay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Relay({})", self.base())
    }
}

impl Relay {
    pub fn parse(s: &str) -> Result<Relay, Error> {
        let bad = || Error::BadAddress(s.to_string());
        let (secure, rest) = if let Some(r) = s.strip_prefix("wss://") {
            (true, r)
        } else if let Some(r) = s.strip_prefix("ws://") {
            (false, r)
        } else {
            (true, s)
        };
        let rest = rest.trim_end_matches('/');
        if rest.is_empty() || rest.contains(['/', '?', '#', '@', ' ']) {
            return Err(bad());
        }
        let default_port = if secure { 443 } else { 80 };
        let (host, port) = if let Some(r) = rest.strip_prefix('[') {
            // [v6]:port
            let (h, after) = r.split_once(']').ok_or_else(bad)?;
            let port = match after.strip_prefix(':') {
                Some(p) => p.parse().map_err(|_| bad())?,
                None if after.is_empty() => default_port,
                None => return Err(bad()),
            };
            (h.to_string(), port)
        } else {
            match rest.rsplit_once(':') {
                Some((h, p)) if !h.contains(':') => (h.to_string(), p.parse().map_err(|_| bad())?),
                Some(_) => return Err(bad()),
                None => (rest.to_string(), default_port),
            }
        };
        if host.is_empty() || port == 0 {
            return Err(bad());
        }
        Ok(Relay { secure, host, port, tls: None })
    }

    /// Uses this TLS configuration for a `wss://` relay, in place of the public authorities' roots.
    pub fn with_tls(mut self, config: Arc<ClientConfig>) -> Relay {
        self.tls = Some(config);
        self
    }

    /// The address as the pairing link writes it: `host[:port]` for `wss` (no port when it is 443), the full
    /// `ws://…` otherwise.
    pub fn address(&self) -> String {
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        match (self.secure, self.port) {
            (true, 443) => host,
            (true, p) => format!("{host}:{p}"),
            (false, p) => format!("ws://{host}:{p}"),
        }
    }

    /// The relay's name as a host signs it in its proof ([`wire::relay_name`]).
    pub fn name(&self) -> String {
        wire::relay_name(&self.host)
    }

    /// Whether the relay is plain `ws://` (for 127.0.0.1 and a private network only; see the engine's rule).
    pub fn is_plain(&self) -> bool {
        !self.secure
    }

    /// The relay's host, as given.
    pub fn host(&self) -> &str {
        &self.host
    }

    fn base(&self) -> String {
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        format!("{}://{host}:{}", if self.secure { "wss" } else { "ws" }, self.port)
    }

    fn tls_config(&self) -> Result<Arc<ClientConfig>, Error> {
        if let Some(c) = &self.tls {
            return Ok(c.clone());
        }
        #[cfg(feature = "webpki-roots")]
        {
            let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
            let provider = lumen_tls::provider();
            let mut config = ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .map_err(|e| Error::Unreachable(e.to_string()))?
                .with_root_certificates(roots)
                .with_no_client_auth();
            config.alpn_protocols = vec![b"http/1.1".to_vec()];
            Ok(Arc::new(config))
        }
        #[cfg(not(feature = "webpki-roots"))]
        Err(Error::BadAddress(format!("{}: a wss relay needs a TLS configuration (Relay::with_tls)", self.base())))
    }

    /// The relay's address as HTTP(S), for the account service it may carry (`docs/ACCOUNT.md`): `wss` is `https`,
    /// `ws` is `http`, with the same TLS configuration.
    pub fn http_endpoint(&self) -> crate::account::Endpoint {
        crate::account::Endpoint {
            secure: self.secure,
            host: self.host.clone(),
            port: self.port,
            tls: self.tls.clone(),
        }
    }

    /// Opens a WebSocket to `path` on the relay.
    pub(crate) async fn open(&self, path: &str) -> Result<Ws, Error> {
        tokio::time::timeout(CONNECT_TIME, self.open_inner(path)).await.map_err(|_| Error::Timeout)?
    }

    async fn open_inner(&self, path: &str) -> Result<Ws, Error> {
        let tcp = connect_any(&self.host, self.port)
            .await
            .map_err(|e| Error::Unreachable(format!("{}: {e}", self.base())))?;
        tune(&tcp);
        let conn = if self.secure {
            let name = ServerName::try_from(self.host.clone()).map_err(|_| Error::BadAddress(self.host.clone()))?;
            let tls = TlsConnector::from(self.tls_config()?)
                .connect(name, tcp)
                .await
                .map_err(|e| Error::Unreachable(format!("{}: TLS: {e}", self.base())))?;
            Conn::Tls(Box::new(tls))
        } else {
            Conn::Plain(tcp)
        };
        let url = format!("{}{path}", self.base());
        match client_async_with_config(url, conn, Some(ws_config())).await {
            Ok((ws, _)) => Ok(ws),
            Err(tungstenite::Error::Http(resp)) if resp.status().as_u16() == 503 => Err(Error::RelayFull),
            Err(tungstenite::Error::Http(resp)) => Err(Error::NotARelay(format!("HTTP {}", resp.status()))),
            Err(e) => Err(Error::Unreachable(format!("{}: {e}", self.base()))),
        }
    }
}

/// How long one of the relay's addresses may take to answer before the next is tried.
const ADDRESS_TIME: Duration = Duration::from_secs(3);

/// A TCP connection to the first of the host's addresses that answers: its IPv4 addresses first, then IPv6, each
/// given [`ADDRESS_TIME`]. Trying them in the order the resolver gives under one limit let a single dead address use
/// all of [`CONNECT_TIME`]: a new cloud machine whose IPv6 carries nothing would never reach its relay (R18-CLOUD.md).
async fn connect_any(host: &str, port: u16) -> io::Result<TcpStream> {
    let mut addrs: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host, port)).await?.collect();
    addrs.sort_by_key(|a| a.is_ipv6());
    let mut last = io::Error::new(io::ErrorKind::NotFound, "the name has no address");
    for a in addrs {
        match tokio::time::timeout(ADDRESS_TIME, TcpStream::connect(a)).await {
            Ok(Ok(t)) => return Ok(t),
            Ok(Err(e)) => last = io::Error::new(e.kind(), format!("{a}: {e}")),
            Err(_) => last = io::Error::new(io::ErrorKind::TimedOut, format!("{a}: no answer in {}s", ADDRESS_TIME.as_secs())),
        }
    }
    Err(last)
}

/// A WebSocket to the relay.
pub(crate) type Ws = WebSocketStream<Conn>;

/// Small buffers, written at once: a relay connection holds little memory while it waits.
pub(crate) fn ws_config() -> WebSocketConfig {
    WebSocketConfig::default()
        .read_buffer_size(16 * 1024)
        .write_buffer_size(0)
        .max_write_buffer_size(4 * FRAME_MAX)
        .max_frame_size(Some(FRAME_MAX))
        .max_message_size(Some(FRAME_MAX))
}

fn tune(tcp: &TcpStream) {
    let _ = tcp.set_nodelay(true);
    let ka = socket2::TcpKeepalive::new().with_time(Duration::from_secs(30)).with_interval(Duration::from_secs(10));
    let _ = socket2::SockRef::from(tcp).set_tcp_keepalive(&ka);
}

/// Reads the relay's next text message, skipping pings. A close becomes its error.
pub(crate) async fn next_text(ws: &mut Ws) -> Result<String, Error> {
    loop {
        match ws.next().await {
            Some(Ok(Message::Text(t))) => return Ok(t.to_string()),
            Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => continue,
            Some(Ok(Message::Binary(_))) => return Err(Error::Protocol("a binary frame before joining".into())),
            Some(Ok(Message::Close(frame))) => return Err(close_error(frame)),
            Some(Err(e)) => return Err(Error::Unreachable(e.to_string())),
            None => return Err(Error::Unreachable("the relay closed the connection".into())),
        }
    }
}

pub(crate) fn close_error(frame: Option<tungstenite::protocol::CloseFrame>) -> Error {
    match frame {
        Some(f) => Error::from_close(f.code.into(), &f.reason),
        None => Error::Closed { code: 1005, reason: String::new() },
    }
}

/// Waits for the relay's word that the stream is joined.
pub(crate) async fn wait_joined(ws: &mut Ws) -> Result<(), Error> {
    let text = next_text(ws).await?;
    if text == wire::JOINED {
        Ok(())
    } else {
        Err(Error::Protocol(format!("expected joined, got {} bytes", text.len())))
    }
}

/// A TCP connection to the relay, with or without TLS.
pub enum Conn {
    Plain(TcpStream),
    Tls(Box<TlsStream<TcpStream>>),
}

impl AsyncRead for Conn {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Conn::Plain(s) => Pin::new(s).poll_read(cx, buf),
            Conn::Tls(s) => Pin::new(s.as_mut()).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Conn {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Conn::Plain(s) => Pin::new(s).poll_write(cx, buf),
            Conn::Tls(s) => Pin::new(s.as_mut()).poll_write(cx, buf),
        }
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Conn::Plain(s) => Pin::new(s).poll_flush(cx),
            Conn::Tls(s) => Pin::new(s.as_mut()).poll_flush(cx),
        }
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Conn::Plain(s) => Pin::new(s).poll_shutdown(cx),
            Conn::Tls(s) => Pin::new(s.as_mut()).poll_shutdown(cx),
        }
    }
    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Conn::Plain(s) => Pin::new(s).poll_write_vectored(cx, bufs),
            Conn::Tls(s) => Pin::new(s.as_mut()).poll_write_vectored(cx, bufs),
        }
    }
    fn is_write_vectored(&self) -> bool {
        match self {
            Conn::Plain(s) => s.is_write_vectored(),
            Conn::Tls(s) => s.is_write_vectored(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_read_as_the_link_writes_them() {
        let r = Relay::parse("relay.example").unwrap();
        assert_eq!((r.secure, r.host.as_str(), r.port), (true, "relay.example", 443));
        assert_eq!(r.address(), "relay.example");
        let r = Relay::parse("relay.example:8443").unwrap();
        assert_eq!(r.address(), "relay.example:8443");
        let r = Relay::parse("ws://127.0.0.1:5000/").unwrap();
        assert_eq!((r.secure, r.port), (false, 5000));
        assert_eq!(r.address(), "ws://127.0.0.1:5000");
        let r = Relay::parse("wss://[::1]:9000").unwrap();
        assert_eq!((r.host.as_str(), r.port), ("::1", 9000));
        assert_eq!(r.address(), "[::1]:9000");
        for bad in ["", "ws://", "a/b", "a:b", "a:0", "::1", "user@a", "http://a"] {
            assert!(Relay::parse(bad).is_err(), "{bad}");
        }
    }
}
