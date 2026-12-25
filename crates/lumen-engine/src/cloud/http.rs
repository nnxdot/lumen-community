//! The provider's API over HTTPS (CLOUD.md): one request a connection, JSON each way, with the public authorities'
//! roots. An answer may be chunked and is at most 4 MiB (a provider's list of sizes, with every place each is sold in,
//! is larger than the account client's 64 KiB). Plain http only to a loopback address: a test's stand-in.

use std::{sync::Arc, time::Duration};

use rustls::{ClientConfig, pki_types::ServerName};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
};
use tokio_rustls::TlsConnector;

const ANSWER_MAX: usize = 4 * 1024 * 1024;
const HEAD_MAX: usize = 32 * 1024;
const TIME: Duration = Duration::from_secs(30);

/// Where a provider's API is: `https://host[:port]/path`, or `http://127.0.0.1:port/path` for a stand-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Base {
    secure: bool,
    host: String,
    port: u16,
    path: String,
}

impl Base {
    pub(crate) fn parse(url: &str) -> Result<Base, String> {
        let bad = || format!("not an address a provider's API can be at: {url}");
        let (secure, rest) = if let Some(r) = url.strip_prefix("https://") {
            (true, r)
        } else if let Some(r) = url.strip_prefix("http://") {
            (false, r)
        } else {
            return Err(bad());
        };
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], rest[i..].trim_end_matches('/').to_string()),
            None => (rest, String::new()),
        };
        if authority.is_empty() || authority.contains(['@', ' ', '?', '#']) || path.contains(['?', '#', ' ']) {
            return Err(bad());
        }
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, p)) if !h.contains(':') => (h.to_string(), p.parse::<u16>().map_err(|_| bad())?),
            Some(_) => return Err(bad()),
            None => (authority.to_string(), if secure { 443 } else { 80 }),
        };
        if host.is_empty() || port == 0 {
            return Err(bad());
        }
        // A token is never sent in the clear: plain http only to this computer itself.
        if !secure && !matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1") {
            return Err(format!("{url}: plain http is taken only on this computer (a test's stand-in)"));
        }
        Ok(Base { secure, host, port, path })
    }

    pub(crate) fn is_standin(&self) -> bool {
        !self.secure
    }
}

/// An answer: its status and its body read as JSON (`Null` when it had none, or none that reads).
#[derive(Debug)]
pub(crate) struct Answer {
    pub status: u16,
    pub body: serde_json::Value,
    /// Its `Location` header (Azure's Run Command answers 202 with where to look for its result).
    pub location: Option<String>,
}

trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

fn tls() -> Result<Arc<ClientConfig>, String> {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let provider = lumen_tls::provider();
    let mut c = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    c.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(c))
}

/// One request with the token as a bearer. The token goes in the `Authorization` header and nowhere else.
pub(crate) async fn request(
    base: &Base,
    token: &str,
    method: &str,
    path: &str,
    body: Option<&serde_json::Value>,
) -> Result<Answer, String> {
    let body = body.map(|b| ("application/json", b.to_string().into_bytes()));
    request_with(base, Some(token), method, path, body).await
}

/// One request with any body (Azure's sign-in takes a form) and a bearer token or none (Microsoft's token endpoint and
/// Azure's public price list take none).
pub(crate) async fn request_with(
    base: &Base,
    token: Option<&str>,
    method: &str,
    path: &str,
    body: Option<(&str, Vec<u8>)>,
) -> Result<Answer, String> {
    tokio::time::timeout(TIME, request_inner(base, token, method, path, body))
        .await
        .map_err(|_| format!("no answer in {} s", TIME.as_secs()))?
}

async fn request_inner(
    base: &Base,
    token: Option<&str>,
    method: &str,
    path: &str,
    body: Option<(&str, Vec<u8>)>,
) -> Result<Answer, String> {
    if token.is_some_and(|t| t.contains(['\r', '\n'])) || path.contains(['\r', '\n', ' ']) {
        return Err("a request with a line break".into());
    }
    let tcp =
        TcpStream::connect((base.host.as_str(), base.port)).await.map_err(|e| format!("can't be reached ({e})"))?;
    let _ = tcp.set_nodelay(true);
    let mut io: Box<dyn Io> = if base.secure {
        let name = ServerName::try_from(base.host.clone()).map_err(|_| format!("not a host name: {}", base.host))?;
        let s = TlsConnector::from(tls()?).connect(name, tcp).await.map_err(|e| format!("TLS: {e}"))?;
        Box::new(s)
    } else {
        Box::new(tcp)
    };
    let host = match (base.secure, base.port) {
        (true, 443) | (false, 80) => base.host.clone(),
        (_, p) => format!("{}:{p}", base.host),
    };
    let auth = token.map(|t| format!("Authorization: Bearer {t}\r\n")).unwrap_or_default();
    let mut head = format!(
        "{method} {}{path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: lumen-next-cloud\r\nAccept: application/json\r\n{auth}Connection: close\r\n",
        base.path
    );
    let (kind, bytes) = match body {
        Some((k, b)) => (k, Some(b)),
        None => ("", None),
    };
    match &bytes {
        Some(b) => head.push_str(&format!("Content-Type: {kind}\r\nContent-Length: {}\r\n\r\n", b.len())),
        None if method == "GET" || method == "DELETE" => head.push_str("\r\n"),
        None => head.push_str("Content-Length: 0\r\n\r\n"),
    }
    let e = |x: std::io::Error| format!("the connection broke ({x})");
    io.write_all(head.as_bytes()).await.map_err(e)?;
    if let Some(b) = &bytes {
        io.write_all(b).await.map_err(e)?;
    }
    io.flush().await.map_err(e)?;
    let mut buf = Vec::with_capacity(16 * 1024);
    let mut chunk = [0u8; 16 * 1024];
    loop {
        let n = match io.read(&mut chunk).await {
            Ok(n) => n,
            Err(x) if x.kind() == std::io::ErrorKind::UnexpectedEof && !buf.is_empty() => 0,
            Err(x) => return Err(e(x)),
        };
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() > ANSWER_MAX + HEAD_MAX {
            return Err("an answer too big to read".into());
        }
        if whole(&buf) {
            break;
        }
    }
    parse(&buf).ok_or_else(|| "not an HTTP answer".to_string())
}

/// The head's length, the status, the content length and whether the body is chunked.
fn head_of(buf: &[u8]) -> Option<(usize, u16, Option<usize>, bool)> {
    head_with_location(buf).map(|(a, b, c, d, _)| (a, b, c, d))
}

fn head_with_location(buf: &[u8]) -> Option<(usize, u16, Option<usize>, bool, Option<String>)> {
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut resp = httparse::Response::new(&mut headers);
    let len = match resp.parse(buf).ok()? {
        httparse::Status::Complete(len) => len,
        httparse::Status::Partial => return None,
    };
    let get = |name: &str| {
        resp.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .and_then(|h| std::str::from_utf8(h.value).ok())
            .map(str::trim)
    };
    let chunked = get("transfer-encoding").is_some_and(|t| t.to_ascii_lowercase().contains("chunked"));
    let cl = get("content-length").and_then(|v| v.parse().ok());
    let location = get("location").map(str::to_string);
    Some((len, resp.code?, cl, chunked, location))
}

fn whole(buf: &[u8]) -> bool {
    match head_of(buf) {
        Some((len, _, _, true)) => dechunk(&buf[len..]).is_some(),
        Some((len, _, Some(n), false)) => buf.len() >= len + n,
        _ => false,
    }
}

/// A chunked body put back together; `None` while it is not whole.
fn dechunk(mut b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let line_end = b.windows(2).position(|w| w == b"\r\n")?;
        let size_text = std::str::from_utf8(&b[..line_end]).ok()?;
        let size = usize::from_str_radix(size_text.split(';').next()?.trim(), 16).ok()?;
        b = &b[line_end + 2..];
        if size == 0 {
            return Some(out);
        }
        if b.len() < size + 2 || out.len() + size > ANSWER_MAX {
            return None;
        }
        out.extend_from_slice(&b[..size]);
        b = &b[size + 2..];
    }
}

fn parse(buf: &[u8]) -> Option<Answer> {
    let (len, status, cl, chunked, location) = head_with_location(buf)?;
    let body = if chunked {
        dechunk(&buf[len..])?
    } else {
        let mut b = buf[len..].to_vec();
        if let Some(n) = cl {
            b.truncate(n);
        }
        b
    };
    if body.len() > ANSWER_MAX {
        return None;
    }
    let body =
        if body.is_empty() { serde_json::Value::Null } else { serde_json::from_slice(&body).unwrap_or_default() };
    Some(Answer { status, body, location })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_http_only_to_this_computer() {
        assert!(Base::parse("https://api.hetzner.cloud/v1").is_ok());
        assert!(Base::parse("http://127.0.0.1:4000/hetzner/v1").unwrap().is_standin());
        assert!(Base::parse("http://api.hetzner.cloud/v1").is_err());
        assert!(Base::parse("http://10.0.0.1:80/x").is_err());
        assert!(Base::parse("https://user@api.hetzner.cloud/v1").is_err());
        assert!(Base::parse("ftp://x").is_err());
    }

    #[test]
    fn a_chunked_answer_is_read_whole() {
        let a = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\n{\"a\":\r\n2\r\n1}\r\n0\r\n\r\n";
        assert!(whole(a));
        let p = parse(a).unwrap();
        assert_eq!(p.status, 200);
        assert_eq!(p.body["a"], 1);
        assert!(!whole(&a[..a.len() - 5]));
    }
}
