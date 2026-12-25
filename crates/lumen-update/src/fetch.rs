//! A download: HTTP/1.1 GET over https with the public authorities' roots, a size cap, a cap on a stalled read,
//! and redirects that stay on https. Plain http only to this computer itself (tests serve a folder on 127.0.0.1).
//! A body shorter than its `Content-Length`, or a chunked body cut before its end, is refused as cut short; either
//! way every file's size and SHA-256 are checked against the signed list before anything uses it.

use std::{path::Path, sync::Arc, time::Duration};

use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    net::TcpStream,
};

const CONNECT: Duration = Duration::from_secs(15);
/// A read that brings nothing for this long ends the download.
const STALL: Duration = Duration::from_secs(30);
const HEAD_MOST: usize = 16 * 1024;
const REDIRECTS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    BadAddress(String),
    Unreachable(String),
    /// The server answered with this status.
    Status(u16),
    TooBig,
    /// The connection ended before the whole file came.
    CutShort,
    Stalled,
    Disk(String),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::BadAddress(a) => write!(f, "{a} is not an address updates can come from"),
            FetchError::Unreachable(e) => write!(f, "the update server could not be reached ({e})"),
            FetchError::Status(404) => write!(f, "the update server has no such file"),
            FetchError::Status(s) => write!(f, "the update server answered {s}"),
            FetchError::TooBig => write!(f, "the file is bigger than an update can be"),
            FetchError::CutShort => write!(f, "the download was cut short"),
            FetchError::Stalled => write!(f, "the download stopped moving"),
            FetchError::Disk(e) => write!(f, "the download could not be written ({e})"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Url {
    secure: bool,
    host: String,
    port: u16,
    path: String,
}

fn parse(url: &str) -> Result<Url, FetchError> {
    let bad = || FetchError::BadAddress(url.chars().take(200).collect());
    let (secure, rest) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = url.strip_prefix("http://") {
        (false, r)
    } else {
        return Err(bad());
    };
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if authority.contains('@') || path.contains(char::is_whitespace) || path.chars().any(char::is_control) {
        return Err(bad());
    }
    let (host, port) = if let Some(h) = authority.strip_prefix('[') {
        let (h, after) = h.split_once(']').ok_or_else(bad)?;
        let port = match after.strip_prefix(':') {
            Some(p) => p.parse().map_err(|_| bad())?,
            None if after.is_empty() => {
                if secure {
                    443
                } else {
                    80
                }
            }
            None => return Err(bad()),
        };
        (h.to_string(), port)
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), p.parse().map_err(|_| bad())?),
            None => (authority.to_string(), if secure { 443 } else { 80 }),
        }
    };
    if host.is_empty() {
        return Err(bad());
    }
    let local = host == "localhost" || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback());
    if !secure && !local {
        return Err(bad());
    }
    Ok(Url { secure, host, port, path: path.to_string() })
}

trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

fn tls() -> Result<Arc<rustls::ClientConfig>, FetchError> {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let provider = lumen_tls::provider();
    let mut config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| FetchError::Unreachable(e.to_string()))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

async fn open(u: &Url) -> Result<Box<dyn Stream>, FetchError> {
    let tcp = tokio::time::timeout(CONNECT, TcpStream::connect((u.host.as_str(), u.port)))
        .await
        .map_err(|_| FetchError::Unreachable("no answer".into()))?
        .map_err(|e| FetchError::Unreachable(e.to_string()))?;
    let _ = tcp.set_nodelay(true);
    if !u.secure {
        return Ok(Box::new(tcp));
    }
    let name =
        rustls::pki_types::ServerName::try_from(u.host.clone()).map_err(|_| FetchError::BadAddress(u.host.clone()))?;
    let s = tokio::time::timeout(CONNECT, tokio_rustls::TlsConnector::from(tls()?).connect(name, tcp))
        .await
        .map_err(|_| FetchError::Unreachable("no answer".into()))?
        .map_err(|e| FetchError::Unreachable(e.to_string()))?;
    Ok(Box::new(s))
}

struct Head {
    status: u16,
    length: Option<u64>,
    chunked: bool,
    location: Option<String>,
}

async fn stall<T>(f: impl std::future::Future<Output = std::io::Result<T>>) -> Result<T, FetchError> {
    match tokio::time::timeout(STALL, f).await {
        Err(_) => Err(FetchError::Stalled),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => Err(FetchError::CutShort),
        Ok(Err(e)) => Err(FetchError::Unreachable(e.to_string())),
        Ok(Ok(v)) => Ok(v),
    }
}

async fn head(r: &mut BufReader<Box<dyn Stream>>) -> Result<Head, FetchError> {
    let mut lines = Vec::new();
    let mut total = 0;
    loop {
        let mut line = String::new();
        let n = stall(r.read_line(&mut line)).await?;
        if n == 0 {
            return Err(FetchError::CutShort);
        }
        total += n;
        if total > HEAD_MOST {
            return Err(FetchError::Unreachable("an answer too big to read".into()));
        }
        let line = line.trim_end().to_string();
        if line.is_empty() {
            break;
        }
        lines.push(line);
    }
    let status = lines
        .first()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| FetchError::Unreachable("not an HTTP answer".into()))?;
    let mut h = Head { status, length: None, chunked: false, location: None };
    for l in &lines[1..] {
        let Some((k, v)) = l.split_once(':') else { continue };
        let v = v.trim();
        match k.trim().to_ascii_lowercase().as_str() {
            "content-length" => h.length = v.parse().ok(),
            "transfer-encoding" => h.chunked = v.to_ascii_lowercase().contains("chunked"),
            "location" => h.location = Some(v.to_string()),
            _ => {}
        }
    }
    Ok(h)
}

/// Where the body goes: memory, or a file with its digest worked out as it comes.
enum Sink {
    Mem(Vec<u8>),
    File { f: tokio::fs::File, hash: Box<ring::digest::Context> },
}

impl Sink {
    async fn put(&mut self, b: &[u8]) -> Result<(), FetchError> {
        match self {
            Sink::Mem(v) => {
                v.extend_from_slice(b);
                Ok(())
            }
            Sink::File { f, hash } => {
                hash.update(b);
                f.write_all(b).await.map_err(|e| FetchError::Disk(e.to_string()))
            }
        }
    }
}

async fn body(r: &mut BufReader<Box<dyn Stream>>, h: &Head, most: u64, out: &mut Sink) -> Result<u64, FetchError> {
    let mut got: u64 = 0;
    let mut buf = vec![0u8; 64 * 1024];
    if h.chunked {
        loop {
            let mut line = String::new();
            if stall(r.read_line(&mut line)).await? == 0 {
                return Err(FetchError::CutShort);
            }
            let size = u64::from_str_radix(line.trim().split(';').next().unwrap_or("").trim(), 16)
                .map_err(|_| FetchError::CutShort)?;
            if size == 0 {
                return Ok(got);
            }
            if got + size > most {
                return Err(FetchError::TooBig);
            }
            let mut left = size;
            while left > 0 {
                let want = left.min(buf.len() as u64) as usize;
                let n = stall(r.read(&mut buf[..want])).await?;
                if n == 0 {
                    return Err(FetchError::CutShort);
                }
                out.put(&buf[..n]).await?;
                left -= n as u64;
                got += n as u64;
            }
            let mut crlf = [0u8; 2];
            stall(r.read_exact(&mut crlf)).await?;
        }
    }
    if let Some(len) = h.length
        && len > most
    {
        return Err(FetchError::TooBig);
    }
    loop {
        let n = stall(r.read(&mut buf)).await?;
        if n == 0 {
            break;
        }
        got += n as u64;
        if got > most || h.length.is_some_and(|l| got > l) {
            return Err(FetchError::TooBig);
        }
        out.put(&buf[..n]).await?;
        if h.length == Some(got) {
            break;
        }
    }
    if h.length.is_some_and(|l| got < l) {
        return Err(FetchError::CutShort);
    }
    Ok(got)
}

async fn fetch(url: &str, most: u64, out: &mut Sink) -> Result<u64, FetchError> {
    let mut url = parse(url)?;
    for _ in 0..=REDIRECTS {
        let s = open(&url).await?;
        let mut r = BufReader::new(s);
        let host = if url.host.contains(':') { format!("[{}]", url.host) } else { url.host.clone() };
        let req = format!(
            "GET {} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: lumen-next-updater\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n",
            url.path
        );
        stall(r.get_mut().write_all(req.as_bytes())).await?;
        let h = head(&mut r).await?;
        if matches!(h.status, 301 | 302 | 303 | 307 | 308) {
            let to = h.location.ok_or(FetchError::Status(h.status))?;
            let next = if to.starts_with('/') {
                let scheme = if url.secure { "https" } else { "http" };
                format!("{scheme}://{host}:{}{to}", url.port)
            } else {
                to
            };
            let n = parse(&next)?;
            if url.secure && !n.secure {
                return Err(FetchError::BadAddress(next));
            }
            url = n;
            continue;
        }
        if h.status != 200 {
            return Err(FetchError::Status(h.status));
        }
        return body(&mut r, &h, most, out).await;
    }
    Err(FetchError::Unreachable("too many redirects".into()))
}

/// The whole file in memory, at most `most` bytes.
pub async fn get(url: &str, most: u64) -> Result<Vec<u8>, FetchError> {
    let mut m = Sink::Mem(Vec::new());
    fetch(url, most, &mut m).await?;
    match m {
        Sink::Mem(v) => Ok(v),
        Sink::File { .. } => unreachable!(),
    }
}

/// The file written to `path` (made new), at most `most` bytes; its size and SHA-256.
pub async fn get_to_file(url: &str, path: &Path, most: u64) -> Result<(u64, [u8; 32]), FetchError> {
    let f = tokio::fs::File::create(path).await.map_err(|e| FetchError::Disk(e.to_string()))?;
    let mut s = Sink::File { f, hash: Box::new(ring::digest::Context::new(&ring::digest::SHA256)) };
    let r = fetch(url, most, &mut s).await;
    let n = match r {
        Ok(n) => n,
        Err(e) => {
            drop(s);
            let _ = tokio::fs::remove_file(path).await;
            return Err(e);
        }
    };
    let Sink::File { mut f, hash } = s else { unreachable!() };
    f.flush().await.map_err(|e| FetchError::Disk(e.to_string()))?;
    f.sync_all().await.map_err(|e| FetchError::Disk(e.to_string()))?;
    let d: [u8; 32] = hash.finish().as_ref().try_into().expect("32 bytes");
    Ok((n, d))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use tokio::net::TcpListener;

    /// A stand-in server on 127.0.0.1: each request answered with `reply(path)` as raw bytes.
    pub async fn serve(reply: impl Fn(&str) -> Vec<u8> + Send + Sync + 'static) -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        let reply = Arc::new(reply);
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else { return };
                let reply = reply.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let n = s.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
                    let _ = s.write_all(&reply(&path)).await;
                    let _ = s.shutdown().await;
                });
            }
        });
        port
    }

    pub fn ok(body: &[u8]) -> Vec<u8> {
        let mut v = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len()).into_bytes();
        v.extend_from_slice(body);
        v
    }

    #[test]
    fn addresses() {
        assert!(parse("http://127.0.0.1:5/x").is_ok());
        assert!(parse("http://[::1]:5/x").is_ok());
        assert!(parse("http://localhost/x").is_ok());
        assert!(parse("http://example.com/x").is_err());
        assert!(parse("ftp://x/").is_err());
        assert!(parse("https://a@b/").is_err());
        let u = parse("https://lumen.example/u/release.json").unwrap();
        assert_eq!((u.port, u.path.as_str()), (443, "/u/release.json"));
    }

    #[tokio::test]
    async fn a_file_comes_whole_or_not_at_all() {
        let port = serve(|p| match p {
            "/whole" => ok(b"hello"),
            "/cut" => b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nonly some".to_vec(),
            "/chunked" => b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhello\r\n0\r\n\r\n".to_vec(),
            "/chunk-cut" => b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nhel".to_vec(),
            "/big" => ok(&[7u8; 2000]),
            "/moved" => b"HTTP/1.1 302 Found\r\nLocation: /whole\r\nContent-Length: 0\r\n\r\n".to_vec(),
            _ => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec(),
        })
        .await;
        let u = |p: &str| format!("http://127.0.0.1:{port}{p}");
        assert_eq!(get(&u("/whole"), 100).await.unwrap(), b"hello");
        assert_eq!(get(&u("/chunked"), 100).await.unwrap(), b"hello");
        assert_eq!(get(&u("/moved"), 100).await.unwrap(), b"hello");
        assert_eq!(get(&u("/cut"), 1000).await, Err(FetchError::CutShort));
        assert_eq!(get(&u("/chunk-cut"), 1000).await, Err(FetchError::CutShort));
        assert_eq!(get(&u("/big"), 1000).await, Err(FetchError::TooBig));
        assert_eq!(get(&u("/none"), 1000).await, Err(FetchError::Status(404)));
        let dir = std::env::temp_dir().join(format!("lumen-fetch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("x");
        let (n, d) = get_to_file(&u("/whole"), &f, 100).await.unwrap();
        assert_eq!((n, d), (5, crate::sha256(b"hello")));
        assert_eq!(get_to_file(&u("/cut"), &f, 1000).await, Err(FetchError::CutShort));
        assert!(!f.exists(), "a cut download leaves no file");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
