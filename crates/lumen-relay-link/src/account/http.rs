//! A small HTTP/1.1 client: one request a connection, a JSON body each way, an answer of at most 64 KiB (176 KiB for profiles), read by its
//! Content-Length, as chunks (as GitHub answers) or to the connection's close. Enough for the account service and an
//! identity provider's device flow, and nothing more.

use std::{sync::Arc, time::Duration};

use rustls::{ClientConfig, pki_types::ServerName};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use tokio_rustls::TlsConnector;

use crate::Conn;

/// The most an answer may be.
const ANSWER_MAX: usize = 64 * 1024;

/// Where requests go: `http(s)://host[:port]`, with no path.
#[derive(Clone)]
pub struct Endpoint {
    pub(crate) secure: bool,
    pub(crate) host: String,
    pub(crate) port: u16,
    pub(crate) tls: Option<Arc<ClientConfig>>,
}

impl std::fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Endpoint({})", self.base())
    }
}

/// An answer: its status, its `Retry-After` in seconds when it has one, and its body.
#[derive(Debug)]
pub struct Answer {
    pub status: u16,
    pub retry_after: Option<u64>,
    pub body: Vec<u8>,
}

impl Endpoint {
    /// Reads `http://host[:port]` or `https://host[:port]` (a path, a query or user info is refused). Plain `http` is
    /// taken only at a loopback address or `localhost`: the caller decides about private networks.
    pub fn parse(url: &str) -> Result<Endpoint, String> {
        let bad = || format!("not an http(s) address: {url}");
        let (secure, rest) = if let Some(r) = url.strip_prefix("https://") {
            (true, r)
        } else if let Some(r) = url.strip_prefix("http://") {
            (false, r)
        } else {
            return Err(bad());
        };
        let rest = rest.trim_end_matches('/');
        if rest.is_empty() || rest.contains(['/', '?', '#', '@', ' ']) {
            return Err(bad());
        }
        let default_port = if secure { 443 } else { 80 };
        let (host, port) = if let Some(r) = rest.strip_prefix('[') {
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
        Ok(Endpoint { secure, host, port, tls: None })
    }

    /// Uses this TLS configuration in place of the public authorities' roots.
    pub fn with_tls(mut self, config: Arc<ClientConfig>) -> Endpoint {
        self.tls = Some(config);
        self
    }

    pub fn is_plain(&self) -> bool {
        !self.secure
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    /// `http(s)://host:port`.
    pub fn base(&self) -> String {
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        format!("{}://{host}:{}", if self.secure { "https" } else { "http" }, self.port)
    }

    /// Browser origin, omitting the default port.
    pub fn origin(&self) -> String {
        format!("{}://{}", if self.secure { "https" } else { "http" }, self.authority())
    }

    /// The `Host` header: the port only when it is not the scheme's own.
    pub(crate) fn authority(&self) -> String {
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        match (self.secure, self.port) {
            (true, 443) | (false, 80) => host,
            (_, p) => format!("{host}:{p}"),
        }
    }

    fn tls_config(&self) -> Result<Arc<ClientConfig>, String> {
        if let Some(c) = &self.tls {
            return Ok(c.clone());
        }
        #[cfg(feature = "webpki-roots")]
        {
            let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
            let provider = lumen_tls::provider();
            let mut config = ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .map_err(|e| e.to_string())?
                .with_root_certificates(roots)
                .with_no_client_auth();
            config.alpn_protocols = vec![b"http/1.1".to_vec()];
            Ok(Arc::new(config))
        }
        #[cfg(not(feature = "webpki-roots"))]
        Err(format!("{}: https needs a TLS configuration (Endpoint::with_tls)", self.base()))
    }

    /// A TCP connection, with TLS for `https`.
    pub(crate) async fn connect(&self) -> Result<Conn, String> {
        let tcp =
            TcpStream::connect((self.host.as_str(), self.port)).await.map_err(|e| format!("{}: {e}", self.base()))?;
        let _ = tcp.set_nodelay(true);
        if !self.secure {
            return Ok(Conn::Plain(tcp));
        }
        let name = ServerName::try_from(self.host.clone()).map_err(|_| format!("not a host name: {}", self.host))?;
        let tls = TlsConnector::from(self.tls_config()?)
            .connect(name, tcp)
            .await
            .map_err(|e| format!("{}: TLS: {e}", self.base()))?;
        Ok(Conn::Tls(Box::new(tls)))
    }

    /// One request. `body` is sent with its content type when given; `headers` are added as they are.
    pub async fn request(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<(&str, &[u8])>,
        time: Duration,
    ) -> Result<Answer, String> {
        tokio::time::timeout(time, self.request_inner(method, path, headers, body))
            .await
            .map_err(|_| format!("{}: no answer in {} s", self.base(), time.as_secs()))?
    }

    async fn request_inner(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<(&str, &[u8])>,
    ) -> Result<Answer, String> {
        let mut conn = self.connect().await?;
        let mut head = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nUser-Agent: lumen-next\r\nAccept: application/json\r\nAccept-Encoding: identity\r\nConnection: close\r\n",
            self.authority()
        );
        for (k, v) in headers {
            if k.contains(['\r', '\n', ':']) || v.contains(['\r', '\n']) {
                return Err("a header with a line break".into());
            }
            head.push_str(&format!("{k}: {v}\r\n"));
        }
        match body {
            Some((kind, bytes)) => {
                head.push_str(&format!("Content-Type: {kind}\r\nContent-Length: {}\r\n\r\n", bytes.len()))
            }
            None if method == "GET" || method == "DELETE" => head.push_str("\r\n"),
            None => head.push_str("Content-Length: 0\r\n\r\n"),
        }
        let io = |e: std::io::Error| format!("{}: {e}", self.base());
        conn.write_all(head.as_bytes()).await.map_err(io)?;
        if let Some((_, bytes)) = body {
            conn.write_all(bytes).await.map_err(io)?;
        }
        conn.flush().await.map_err(io)?;
        let mut buf = Vec::with_capacity(4096);
        let mut chunk = [0u8; 8192];
        let mut reading = Reading::default();
        let limit = if path == "/v1/account/profile" { 176 * 1024 } else { ANSWER_MAX };
        loop {
            let n = match conn.read(&mut chunk).await {
                Ok(n) => n,
                // A server that closes without TLS's close_notify still sent its whole answer (or it is cut short,
                // which the reading below tells).
                Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof && !buf.is_empty() => 0,
                Err(e) => return Err(io(e)),
            };
            if n == 0 {
                return match reading.step_limited(&buf, true, limit) {
                    Ok(Some(a)) => Ok(a),
                    Ok(None) => Err(format!("{}: the answer was cut short", self.base())),
                    Err(e) => Err(format!("{}: {e}", self.base())),
                };
            }
            buf.extend_from_slice(&chunk[..n]);
            if buf.len() > limit + 8192 {
                return Err(format!("{}: an answer over {limit} bytes", self.base()));
            }
            if let Some(a) = reading.step_limited(&buf, false, limit).map_err(|e| format!("{}: {e}", self.base()))? {
                return Ok(a);
            }
        }
    }
}

/// How an answer's body ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Framing {
    /// After this many bytes.
    Length(usize),
    /// After its last (empty) chunk.
    Chunked,
    /// When the server closes.
    Close,
}

/// An answer's head, once it is whole.
#[derive(Debug)]
struct Head {
    status: u16,
    retry_after: Option<u64>,
    /// Where the body starts in the bytes read.
    len: usize,
    framing: Framing,
}

/// Reading one answer as its bytes come: the head once, then the body by its framing. `step` is given everything
/// read so far each time and answers `Some` once the answer is whole.
#[derive(Default)]
struct Reading {
    head: Option<Head>,
    chunks: Chunks,
}

impl Reading {
    #[cfg(test)]
    fn step(&mut self, buf: &[u8], closed: bool) -> Result<Option<Answer>, String> {
        self.step_limited(buf, closed, ANSWER_MAX)
    }

    fn step_limited(&mut self, buf: &[u8], closed: bool, limit: usize) -> Result<Option<Answer>, String> {
        if self.head.is_none() {
            match head(buf, limit)? {
                Some(h) => self.head = Some(h),
                None if closed => return Err("the answer was cut short before its head ended".into()),
                None => return Ok(None),
            }
        }
        let Some(h) = &self.head else { return Ok(None) };
        let rest = &buf[h.len..];
        let body = match h.framing {
            Framing::Length(n) if rest.len() >= n => rest[..n].to_vec(),
            Framing::Length(n) if closed => {
                return Err(format!("the answer was cut short: {} of its {n} bytes came", rest.len()));
            }
            Framing::Length(_) => return Ok(None),
            Framing::Chunked => match self.chunks.step(rest, limit)? {
                true => std::mem::take(&mut self.chunks.body),
                // The last chunk came and the server closed before the trailers' end: the body is whole.
                false if closed && self.chunks.state == State::Trailer => std::mem::take(&mut self.chunks.body),
                false if closed => return Err("the answer was cut short before its last chunk".into()),
                false => return Ok(None),
            },
            Framing::Close if closed => rest.to_vec(),
            Framing::Close => {
                if rest.len() > limit {
                    return Err(format!("an answer over {limit} bytes"));
                }
                return Ok(None);
            }
        };
        if body.len() > limit {
            return Err(format!("an answer over {limit} bytes"));
        }
        Ok(Some(Answer { status: h.status, retry_after: h.retry_after, body }))
    }
}

/// The head of the answer in `buf` once it is whole, an interim `1xx` answer passed over.
fn head(buf: &[u8], limit: usize) -> Result<Option<Head>, String> {
    let mut start = 0;
    loop {
        let mut headers = [httparse::EMPTY_HEADER; 48];
        let mut resp = httparse::Response::new(&mut headers);
        let len = match resp.parse(&buf[start..]) {
            Ok(httparse::Status::Complete(len)) => start + len,
            Ok(httparse::Status::Partial) => return Ok(None),
            Err(e) => return Err(format!("not an HTTP answer: {e}")),
        };
        let status = resp.code.ok_or("not an HTTP answer: no status")?;
        if (100..200).contains(&status) && status != 101 {
            start = len;
            continue;
        }
        let all = |name: &str| {
            resp.headers
                .iter()
                .filter(|h| h.name.eq_ignore_ascii_case(name))
                .map(|h| String::from_utf8_lossy(h.value).trim().to_ascii_lowercase())
                .collect::<Vec<_>>()
        };
        let retry_after = all("retry-after").first().and_then(|v| v.parse().ok());
        if let Some(enc) = all("content-encoding").iter().find(|e| !e.is_empty() && *e != "identity") {
            return Err(format!("an answer in an encoding this client does not read: {enc}"));
        }
        // Transfer codings, in the order they were applied: only `chunked` is read, and it must come last.
        let codings: Vec<String> = all("transfer-encoding")
            .iter()
            .flat_map(|v| v.split(',').map(|c| c.trim().to_string()).collect::<Vec<_>>())
            .filter(|c| !c.is_empty())
            .collect();
        let framing = if !codings.is_empty() {
            if codings.iter().any(|c| c != "chunked") || codings.len() > 1 {
                return Err(format!(
                    "an answer in a transfer coding this client does not read: {}",
                    codings.join(", ")
                ));
            }
            // A Transfer-Encoding overrides any Content-Length (RFC 9112, 6.3).
            Framing::Chunked
        } else if status == 204 || status == 304 {
            Framing::Length(0)
        } else {
            let lengths = all("content-length");
            match lengths.first() {
                None => Framing::Close,
                Some(first) => {
                    let n: usize =
                        first.parse().map_err(|_| format!("a Content-Length that is not a number: {first}"))?;
                    if lengths.iter().any(|l| l != first) {
                        return Err("an answer with two different Content-Lengths".into());
                    }
                    if n > limit {
                        return Err(format!("an answer over {limit} bytes"));
                    }
                    Framing::Length(n)
                }
            }
        };
        return Ok(Some(Head { status, retry_after, len, framing }));
    }
}

/// Where a chunked body's reading is.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum State {
    /// At a chunk's size line.
    #[default]
    Size,
    /// Inside a chunk's data, with this many bytes of it to come.
    Data(usize),
    /// At the line break after a chunk's data.
    DataEnd,
    /// After the last chunk, at a trailer line (or the empty line that ends them).
    Trailer,
    Done,
}

/// A chunked body (RFC 9112, 7.1) decoded as its bytes come: sizes in hex with any extensions ignored, the data,
/// the last chunk of size 0, and trailers read past and ignored.
#[derive(Default)]
struct Chunks {
    /// How far into the body's bytes reading has got.
    at: usize,
    state: State,
    body: Vec<u8>,
}

/// The longest chunk-size line (with its extensions) or trailer line taken.
const LINE_MAX: usize = 4096;

impl Chunks {
    /// Reads on through `raw` (the body's bytes so far, from its first); true once the body is whole.
    fn step(&mut self, raw: &[u8], limit: usize) -> Result<bool, String> {
        loop {
            let rest = &raw[self.at..];
            match self.state {
                State::Done => return Ok(true),
                State::Size => {
                    let Some(nl) = rest.iter().position(|b| *b == b'\n') else {
                        if rest.len() > LINE_MAX {
                            return Err("a chunk's size line is too long".into());
                        }
                        return Ok(false);
                    };
                    if nl > LINE_MAX {
                        return Err("a chunk's size line is too long".into());
                    }
                    if !rest.first().is_some_and(u8::is_ascii_hexdigit) {
                        return Err(format!("a chunk size that is not a number: {:?}", shown(&rest[..nl])));
                    }
                    let (used, size) = match httparse::parse_chunk_size(&rest[..=nl]) {
                        Ok(httparse::Status::Complete(c)) => c,
                        _ => return Err(format!("a chunk size that is not a number: {:?}", shown(&rest[..nl]))),
                    };
                    let size = usize::try_from(size).unwrap_or(usize::MAX);
                    if size > limit.saturating_sub(self.body.len()) {
                        return Err(format!("an answer over {limit} bytes"));
                    }
                    self.at += used;
                    self.state = if size == 0 { State::Trailer } else { State::Data(size) };
                }
                State::Data(left) => {
                    if rest.is_empty() {
                        return Ok(false);
                    }
                    let n = left.min(rest.len());
                    self.body.extend_from_slice(&rest[..n]);
                    self.at += n;
                    self.state = if n == left { State::DataEnd } else { State::Data(left - n) };
                }
                State::DataEnd => {
                    if rest.len() < 2 {
                        if rest.first().is_some_and(|b| *b != b'\r') {
                            return Err("a chunk's data runs past its size".into());
                        }
                        return Ok(false);
                    }
                    if &rest[..2] != b"\r\n" {
                        return Err("a chunk's data runs past its size".into());
                    }
                    self.at += 2;
                    self.state = State::Size;
                }
                State::Trailer => {
                    let Some(nl) = rest.iter().position(|b| *b == b'\n') else {
                        if rest.len() > LINE_MAX {
                            return Err("a trailer line is too long".into());
                        }
                        return Ok(false);
                    };
                    if nl > LINE_MAX {
                        return Err("a trailer line is too long".into());
                    }
                    let line = &rest[..nl];
                    self.at += nl + 1;
                    if line.is_empty() || line == b"\r" {
                        self.state = State::Done;
                    }
                }
            }
        }
    }
}

/// A few bytes of what a server sent, for a refusal's words.
fn shown(b: &[u8]) -> String {
    String::from_utf8_lossy(&b[..b.len().min(24)]).trim_end_matches('\r').to_string()
}

/// `application/x-www-form-urlencoded`, for a provider's endpoints.
pub fn form(pairs: &[(&str, &str)]) -> String {
    let enc = |s: &str| {
        let mut out = String::new();
        for b in s.bytes() {
            match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
                b' ' => out.push('+'),
                _ => out.push_str(&format!("%{b:02X}")),
            }
        }
        out
    };
    pairs.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&")
}

/// Reads a form body back (for the stand-in provider).
pub fn unform(s: &str) -> Vec<(String, String)> {
    let dec = |s: &str| {
        let b = s.as_bytes();
        let mut out = Vec::with_capacity(b.len());
        let mut i = 0;
        while i < b.len() {
            match b[i] {
                b'+' => out.push(b' '),
                b'%' if i + 2 < b.len() => {
                    match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                        Ok(v) => {
                            out.push(v);
                            i += 2;
                        }
                        Err(_) => out.push(b'%'),
                    }
                }
                c => out.push(c),
            }
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    };
    s.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (dec(k), dec(v)),
            None => (dec(p), String::new()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        let e = Endpoint::parse("https://github.com").unwrap();
        assert_eq!((e.secure, e.port, e.authority()), (true, 443, "github.com".to_string()));
        let e = Endpoint::parse("http://127.0.0.1:9000/").unwrap();
        assert_eq!((e.secure, e.port, e.authority()), (false, 9000, "127.0.0.1:9000".to_string()));
        for bad in ["github.com", "https://a/b", "ftp://a", "https://", "https://a:0"] {
            assert!(Endpoint::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn forms_both_ways() {
        let f = form(&[("client_id", "a b"), ("grant_type", "urn:x:y")]);
        assert_eq!(f, "client_id=a+b&grant_type=urn%3Ax%3Ay");
        assert_eq!(unform(&f), vec![("client_id".into(), "a b".into()), ("grant_type".into(), "urn:x:y".into())]);
        assert_eq!(unform("a=%zz&b"), vec![("a".into(), "%zz".into()), ("b".into(), String::new())]);
    }

    /// Feeds `parts` to a reading one after another, as reads would bring them, then closes.
    fn read(parts: &[&[u8]]) -> Result<Answer, String> {
        let mut buf = Vec::new();
        let mut r = Reading::default();
        for p in parts {
            buf.extend_from_slice(p);
            if let Some(a) = r.step(&buf, false)? {
                return Ok(a);
            }
        }
        r.step(&buf, true)?.ok_or_else(|| "cut short".into())
    }

    /// The same, one byte a read.
    fn read_bytewise(raw: &[u8]) -> Result<Answer, String> {
        read(&raw.chunks(1).collect::<Vec<_>>())
    }

    const GITHUB_HEAD: &str = "HTTP/1.1 200 OK\r\nDate: Sat, 28 Nov 2026 09:00:00 GMT\r\nContent-Type: application/json; charset=utf-8\r\nTransfer-Encoding: chunked\r\nVary: Accept-Encoding, Accept, X-Requested-With\r\n\r\n";

    #[test]
    fn answers_are_read_by_their_length() {
        let raw = b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 2\r\nRetry-After: 30\r\n\r\n{}extra";
        let a = read(&[raw]).unwrap();
        assert_eq!((a.status, a.retry_after, a.body.as_slice()), (429, Some(30), &b"{}"[..]));
        // Whole as soon as its length has come, without waiting for the close.
        let mut r = Reading::default();
        assert!(r.step(&raw[..raw.len() - 5], false).unwrap().is_some());
        assert!(read(&[b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n{}"]).unwrap_err().contains("cut short"));
        assert!(read(&[b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nContent-Length: 3\r\n\r\n{}"]).is_err());
        assert!(read(&[b"HTTP/1.1 200 OK\r\nContent-Length: 99999999\r\n\r\n"]).unwrap_err().contains("over"));
        let a = read(&[b"HTTP/1.1 204 No Content\r\n\r\n"]).unwrap();
        assert_eq!((a.status, a.body.len()), (204, 0));
    }

    #[test]
    fn answers_are_read_to_the_close() {
        let a = read(&[b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{\"a\"", b":1}"]).unwrap();
        assert_eq!(a.body, b"{\"a\":1}");
        assert!(read(&[b"HTTP/1.1 200 OK\r\nContent-"]).unwrap_err().contains("head"));
    }

    #[test]
    fn a_chunked_answer_as_github_sends_it() {
        let body = r#"{"device_code":"x","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device","expires_in":899,"interval":5}"#;
        let raw = format!("{GITHUB_HEAD}{:x}\r\n{body}\r\n0\r\n\r\n", body.len());
        let a = read(&[raw.as_bytes()]).unwrap();
        assert_eq!((a.status, a.body.as_slice()), (200, body.as_bytes()));
        let a = read_bytewise(raw.as_bytes()).unwrap();
        assert_eq!(a.body, body.as_bytes());
        // Upper-case hex sizes, several chunks, extensions, a trailer.
        let raw = format!(
            "{GITHUB_HEAD}A\r\n0123456789\r\n3;name=value;x\r\nabc\r\n1 ; q=\"a;b\"\r\nd\r\n0;last\r\nX-Checksum: 1\r\nX-Other: 2\r\n\r\n"
        );
        assert_eq!(read(&[raw.as_bytes()]).unwrap().body, b"0123456789abcd");
        assert_eq!(read_bytewise(raw.as_bytes()).unwrap().body, b"0123456789abcd");
        // Whole at the last chunk's end, before the server closes; what follows is not read.
        let mut r = Reading::default();
        let raw = format!("{GITHUB_HEAD}2\r\n{{}}\r\n0\r\n\r\nHTTP/1.1 junk");
        assert_eq!(r.step(raw.as_bytes(), false).unwrap().unwrap().body, b"{}");
        // A Transfer-Encoding overrides a Content-Length.
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\nTransfer-Encoding: Chunked\r\n\r\n2\r\n{}\r\n0\r\n\r\n";
        assert_eq!(read(&[raw]).unwrap().body, b"{}");
        // The server closes after the last chunk without the empty line that ends the trailers.
        assert_eq!(read(&[format!("{GITHUB_HEAD}2\r\n{{}}\r\n0\r\n").as_bytes()]).unwrap().body, b"{}");
        // An interim 100 Continue is passed over.
        let raw = format!("HTTP/1.1 100 Continue\r\n\r\n{GITHUB_HEAD}2\r\n{{}}\r\n0\r\n\r\n");
        assert_eq!(read_bytewise(raw.as_bytes()).unwrap().body, b"{}");
    }

    #[test]
    fn a_chunked_answer_that_is_wrong_is_refused_plainly() {
        let bad = |rest: &str| read(&[format!("{GITHUB_HEAD}{rest}").as_bytes()]).unwrap_err();
        assert!(bad("zz\r\nab\r\n0\r\n\r\n").contains("not a number"), "{}", bad("zz\r\n"));
        assert!(bad("\r\nab\r\n0\r\n\r\n").contains("not a number"));
        assert!(bad("-1\r\nab\r\n0\r\n\r\n").contains("not a number"));
        assert!(bad("2x\r\nab\r\n0\r\n\r\n").contains("not a number"));
        assert!(bad("ffffffffffffffffff\r\n").contains("not a number"));
        assert!(bad("2\r\nabc\r\n0\r\n\r\n").contains("runs past"));
        assert!(bad("2\nab\r\n0\r\n\r\n").contains("not a number"));
        // Closed early: in a size line, in the data, before the last chunk.
        assert!(bad("2").contains("cut short"));
        assert!(bad("5\r\nab").contains("cut short"));
        assert!(bad("2\r\nab\r\n").contains("cut short"));
        // Too big: one chunk said to be, or many that add up.
        assert!(bad(&format!("{:x}\r\n", ANSWER_MAX + 1)).contains("over"));
        let many = format!("{:x}\r\n{}\r\n", 40_000, "a".repeat(40_000)).repeat(2);
        assert!(bad(&many).contains("over"));
        assert!(bad(&format!("1;{}\r\n", "e".repeat(LINE_MAX + 10))).contains("too long"));
        assert!(bad(&format!("0\r\nX: {}", "t".repeat(LINE_MAX + 10))).contains("too long"));
        // Codings this client does not read.
        let r = read(&[b"HTTP/1.1 200 OK\r\nTransfer-Encoding: gzip, chunked\r\n\r\n0\r\n\r\n"]).unwrap_err();
        assert!(r.contains("transfer coding"), "{r}");
        let r = read(&[b"HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: 2\r\n\r\n{}"]).unwrap_err();
        assert!(r.contains("encoding"), "{r}");
    }

    /// A server on 127.0.0.1 that answers one request with `answer`, written in the pieces given with a pause
    /// between them, then closes.
    async fn server(pieces: Vec<Vec<u8>>) -> Endpoint {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut tcp, _) = l.accept().await.unwrap();
            let mut got = Vec::new();
            let mut b = [0u8; 4096];
            while !got.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = tcp.read(&mut b).await.unwrap();
                if n == 0 {
                    return;
                }
                got.extend_from_slice(&b[..n]);
            }
            for p in pieces {
                let _ = tcp.write_all(&p).await;
                let _ = tcp.flush().await;
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
            let _ = tcp.shutdown().await;
            // Read on to the client's close, so what it sent unread never turns the close into a reset.
            while tcp.read(&mut b).await.is_ok_and(|n| n > 0) {}
        });
        Endpoint::parse(&format!("http://{addr}")).unwrap()
    }

    async fn ask(pieces: Vec<Vec<u8>>) -> Result<Answer, String> {
        server(pieces)
            .await
            .request("POST", "/login/device/code", &[], Some(("a/b", b"x=1")), Duration::from_secs(5))
            .await
    }

    #[tokio::test]
    async fn a_chunked_answer_over_a_connection() {
        let body =
            br#"{"device_code":"d","user_code":"ABCD-EFGH","verification_uri":"https://github.com/login/device"}"#;
        // One chunk, in one write.
        let one = [GITHUB_HEAD.as_bytes(), format!("{:x}\r\n", body.len()).as_bytes(), body, b"\r\n0\r\n\r\n"].concat();
        assert_eq!(ask(vec![one.clone()]).await.unwrap().body, body);
        // The same, a byte a write.
        assert_eq!(ask(one.chunks(1).map(<[u8]>::to_vec).collect()).await.unwrap().body, body);
        // Several chunks with an extension and a trailer, in a few writes.
        let mut several = GITHUB_HEAD.as_bytes().to_vec();
        for (i, c) in body.chunks(17).enumerate() {
            several.extend_from_slice(format!("{:X};n={i}\r\n", c.len()).as_bytes());
            several.extend_from_slice(c);
            several.extend_from_slice(b"\r\n");
        }
        several.extend_from_slice(b"0\r\nServer-Timing: x\r\n\r\n");
        let pieces = several.chunks(23).map(<[u8]>::to_vec).collect();
        let a = ask(pieces).await.unwrap();
        assert_eq!((a.status, a.body.as_slice()), (200, &body[..]));
        // Too big.
        let big = [GITHUB_HEAD.as_bytes(), format!("{:x}\r\n", ANSWER_MAX + 1).as_bytes()].concat();
        assert!(ask(vec![big]).await.unwrap_err().contains("over"));
        // Malformed size.
        let bad = [GITHUB_HEAD.as_bytes(), b"nope\r\n"].concat();
        assert!(ask(vec![bad]).await.unwrap_err().contains("not a number"));
        // Closed early.
        let cut = [GITHUB_HEAD.as_bytes(), b"40\r\n{\"device_code\""].concat();
        assert!(ask(vec![cut]).await.unwrap_err().contains("cut short"));
        // Closed with nothing said.
        assert!(ask(vec![]).await.is_err());
    }
}
