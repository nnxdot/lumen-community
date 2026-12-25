//! The engine's side of a forward: one HTTP/1.1 request to the page's server on loopback, a new connection each time
//! (`Connection: close`), no compression asked for, and the answer's body read in parts as the device asks for them.
//! Small on purpose: a dev server on this computer is the only thing it ever speaks to.

use std::time::Duration;

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

use super::judge::Address;
use lumen_proto::PREVIEW_ANSWER_MAX;

/// How long a connect may take.
pub const CONNECT: Duration = Duration::from_millis(1500);
/// How long the server may take to start its answer (a dev server builds a page the first time it is asked).
pub const FIRST_BYTE: Duration = Duration::from_secs(60);
/// How long a read in the middle of a body may wait.
pub const READ: Duration = Duration::from_secs(30);
/// The most bytes of an answer's head.
const HEAD_MAX: usize = 64 * 1024;
/// The most headers either way.
const HEADERS_MAX: usize = 100;

/// Headers a forward never passes on, either way: the hop's own, and what the engine sets itself.
pub fn hop(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "connection"
            | "keep-alive"
            | "proxy-connection"
            | "proxy-authorization"
            | "proxy-authenticate"
            | "transfer-encoding"
            | "te"
            | "trailer"
            | "upgrade"
            | "host"
            | "content-length"
            | "accept-encoding"
            | "expect"
    )
}

/// Connects to the address's server: `localhost` tries 127.0.0.1, then ::1.
pub async fn connect(addr: &Address) -> Result<TcpStream, String> {
    for s in addr.sockets() {
        if let Ok(Ok(t)) = tokio::time::timeout(CONNECT, TcpStream::connect(s)).await {
            let _ = t.set_nodelay(true);
            return Ok(t);
        }
    }
    Err(format!("The server at {} is not answering.", addr.host_port()))
}

/// Whether anything answers at the address.
pub async fn answers(addr: &Address) -> bool {
    connect(addr).await.is_ok()
}

enum Mode {
    Length(u64),
    Chunked { left: u64, done: bool },
    Close,
}

/// An answer's body, read in parts.
pub struct Body {
    stream: TcpStream,
    buf: Vec<u8>,
    mode: Mode,
    eof: bool,
    total: u64,
    pub ended: bool,
}

/// An answer's head.
pub struct Head {
    pub status: u16,
    pub headers: Vec<(String, String)>,
}

fn bad(m: &str) -> String {
    format!("The page's server answered in a way the pane cannot read: {m}.")
}

impl Body {
    async fn fill(&mut self, wait: Duration) -> Result<bool, String> {
        if self.eof {
            return Ok(false);
        }
        let mut chunk = vec![0u8; 64 * 1024];
        let n = match tokio::time::timeout(wait, self.stream.read(&mut chunk)).await {
            Ok(Ok(n)) => n,
            Ok(Err(e)) => return Err(format!("The page's server broke off its answer: {e}.")),
            Err(_) => return Err("The page's server stopped in the middle of its answer.".into()),
        };
        if n == 0 {
            self.eof = true;
            return Ok(false);
        }
        self.buf.extend_from_slice(&chunk[..n]);
        Ok(true)
    }

    fn count(&mut self, n: usize) -> Result<(), String> {
        self.total += n as u64;
        if self.total > PREVIEW_ANSWER_MAX {
            return Err(too_big());
        }
        Ok(())
    }

    /// Up to `max` more bytes of the body; an empty part once it has ended (then `ended` is set).
    pub async fn next(&mut self, max: usize) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        while out.len() < max && !self.ended {
            match &mut self.mode {
                Mode::Length(left) => {
                    if *left == 0 {
                        self.ended = true;
                        break;
                    }
                    if self.buf.is_empty() && !self.fill(READ).await? {
                        return Err("The page's server ended its answer early.".into());
                    }
                    let Mode::Length(left) = &mut self.mode else { unreachable!() };
                    let take = (*left).min((max - out.len()) as u64).min(self.buf.len() as u64) as usize;
                    out.extend(self.buf.drain(..take));
                    *left -= take as u64;
                    self.count(take)?;
                }
                Mode::Close => {
                    if self.buf.is_empty() && !self.fill(READ).await? {
                        self.ended = true;
                        break;
                    }
                    let take = (max - out.len()).min(self.buf.len());
                    out.extend(self.buf.drain(..take));
                    self.count(take)?;
                }
                Mode::Chunked { left, done } => {
                    if *done {
                        self.ended = true;
                        break;
                    }
                    if *left == 0 {
                        // A size line: hex, maybe `;extensions`, then CRLF. After the data of the one before, its CRLF.
                        loop {
                            if let Some(i) = find(&self.buf, b"\r\n") {
                                let line = String::from_utf8_lossy(&self.buf[..i]).to_string();
                                self.buf.drain(..i + 2);
                                if line.is_empty() {
                                    continue;
                                }
                                let hex = line.split(';').next().unwrap_or("").trim();
                                let size = u64::from_str_radix(hex, 16).map_err(|_| bad("a chunk's size"))?;
                                let Mode::Chunked { left, done } = &mut self.mode else { unreachable!() };
                                if size == 0 {
                                    *done = true;
                                } else {
                                    *left = size;
                                }
                                break;
                            }
                            if self.buf.len() > 1024 {
                                return Err(bad("a chunk's size line"));
                            }
                            if !self.fill(READ).await? {
                                return Err("The page's server ended its answer early.".into());
                            }
                        }
                        continue;
                    }
                    if self.buf.is_empty() && !self.fill(READ).await? {
                        return Err("The page's server ended its answer early.".into());
                    }
                    let Mode::Chunked { left, .. } = &mut self.mode else { unreachable!() };
                    let take = (*left).min((max - out.len()) as u64).min(self.buf.len() as u64) as usize;
                    out.extend(self.buf.drain(..take));
                    *left -= take as u64;
                    self.count(take)?;
                }
            }
        }
        Ok(out)
    }
}

pub fn too_big() -> String {
    format!("The page's answer is larger than {} MB, more than the pane takes.", PREVIEW_ANSWER_MAX / (1024 * 1024))
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn clean(s: &str) -> bool {
    !s.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0)
}

/// Sends one request and reads its answer's head. The page's own headers go on except the hop's; `Host` is the
/// address's own.
pub async fn fetch(
    addr: &Address,
    method: &str,
    path: &str,
    headers: &[(String, String)],
    body: &[u8],
) -> Result<(Head, Body), String> {
    if method.is_empty() || !method.bytes().all(|b| b.is_ascii_uppercase() || b == b'-') || method.len() > 16 {
        return Err(format!("{method} is not a request the pane makes."));
    }
    if !path.starts_with('/') || !clean(path) || path.contains(' ') {
        return Err("A request's path must start with / and hold no space.".into());
    }
    if headers.len() > HEADERS_MAX {
        return Err(format!("A request has at most {HEADERS_MAX} headers."));
    }
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {}\r\n", addr.host_port());
    for (k, v) in headers {
        if hop(k) || !clean(k) || !clean(v) || k.is_empty() || k.contains(':') {
            continue;
        }
        req.push_str(k);
        req.push_str(": ");
        req.push_str(v);
        req.push_str("\r\n");
    }
    req.push_str("Connection: close\r\nAccept-Encoding: identity\r\n");
    if !body.is_empty() || matches!(method, "POST" | "PUT" | "PATCH") {
        req.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    req.push_str("\r\n");
    let mut stream = connect(addr).await?;
    let sent = async {
        stream.write_all(req.as_bytes()).await?;
        stream.write_all(body).await?;
        stream.flush().await
    };
    tokio::time::timeout(READ, sent)
        .await
        .map_err(|_| "The page's server did not take the request.".to_string())?
        .map_err(|e| format!("The page's server did not take the request: {e}."))?;
    let mut b = Body { stream, buf: Vec::new(), mode: Mode::Close, eof: false, total: 0, ended: false };
    // The head; a 100 Continue before it is passed over.
    let head = loop {
        let end = loop {
            if let Some(i) = find(&b.buf, b"\r\n\r\n") {
                break i;
            }
            if b.buf.len() > HEAD_MAX {
                return Err(bad("its head is too long"));
            }
            if !b.fill(FIRST_BYTE).await? {
                return Err("The page's server closed the connection without an answer.".into());
            }
        };
        let text = String::from_utf8_lossy(&b.buf[..end]).to_string();
        b.buf.drain(..end + 4);
        let mut lines = text.split("\r\n");
        let status_line = lines.next().unwrap_or("");
        let mut parts = status_line.splitn(3, ' ');
        let (ver, code) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        if !ver.starts_with("HTTP/1.") {
            return Err(bad("not HTTP/1"));
        }
        let status: u16 = code.parse().map_err(|_| bad("its status"))?;
        if status == 100 {
            continue;
        }
        let mut hs = Vec::new();
        for l in lines {
            let Some((k, v)) = l.split_once(':') else { continue };
            hs.push((k.trim().to_string(), v.trim().to_string()));
            if hs.len() > HEADERS_MAX {
                return Err(bad("too many headers"));
            }
        }
        break Head { status, headers: hs };
    };
    let get = |n: &str| head.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, v)| v.as_str());
    let no_body = method == "HEAD" || head.status == 204 || head.status == 304 || (100..200).contains(&head.status);
    b.mode = if no_body {
        Mode::Length(0)
    } else if get("transfer-encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked")) {
        Mode::Chunked { left: 0, done: false }
    } else if let Some(n) = get("content-length") {
        let n: u64 = n.trim().parse().map_err(|_| bad("its length"))?;
        if n > PREVIEW_ANSWER_MAX {
            return Err(too_big());
        }
        Mode::Length(n)
    } else {
        Mode::Close
    };
    Ok((head, b))
}
