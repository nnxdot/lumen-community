//! Round 17 (github): what makes the GitHub pane look like GitHub. `gh.image`: an avatar, or a picture a README, a
//! pull request or a comment shows, fetched by the engine from GitHub's own picture hosts only (no other host, no
//! token sent, at most 3 MiB, the kind read from the bytes), kept on disk under the engine's home, and handed to the
//! app as bytes: the app never reaches the internet for it. `gh.peek`: a GitHub link's state and title for its chip
//! in a message, each looked at once in five minutes, all of a message's in one call side by side.
//!
//! Tests point the fetch at a local stand-in (`LUMEN_GH_IMAGES_STANDIN=http://127.0.0.1:<port>`): the request goes
//! there as `/<host>/<path>`, plain http on loopback only.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use lumen_proto::*;
use rustls::{ClientConfig, pki_types::ServerName};
use serde_json::Value;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
};
use tokio_rustls::TlsConnector;

use crate::{
    engine::{ApiError, ApiResult, Engine},
    util::b64_encode,
};

/// The most a picture may be.
pub(crate) const IMAGE_MOST: usize = 3 * 1024 * 1024;
const HEAD_MOST: usize = 32 * 1024;
const TIME: Duration = Duration::from_secs(20);
const PEEK_KEEP: Duration = Duration::from_secs(300);
const PEEK_MOST: usize = 16;
/// The pictures kept on disk; past this many the oldest go.
const KEPT_MOST: usize = 2000;
/// Round 18: at most this many chips' `gh api` runs, and picture fetches, at once (a long page asked for hundreds
/// together, and each was a process or a connection on the computer); the same link or picture asked twice at once is
/// looked at once (`KeyLocks`).
const PEEKS_AT_ONCE: usize = 4;
const IMAGES_AT_ONCE: usize = 6;

/// One lock per key while it is asked: a second ask for the same waits for the first, then finds what it kept.
struct KeyLocks<K>(std::sync::Mutex<HashMap<K, Arc<tokio::sync::Mutex<()>>>>);

impl<K: std::hash::Hash + Eq + Clone> KeyLocks<K> {
    fn new() -> Self {
        Self(Default::default())
    }
    fn of(&self, key: &K) -> Arc<tokio::sync::Mutex<()>> {
        let mut m = self.0.lock().unwrap();
        m.retain(|_, v| Arc::strong_count(v) > 1);
        m.entry(key.clone()).or_default().clone()
    }
}

/// GitHub's own hosts for pictures. `github.com` only for an avatar (`/<login>.png`), a picture a repository holds
/// (`/<owner>/<repo>/raw/…`, `/<owner>/<repo>/blob/…?raw=true`) and an upload (`/user-attachments/assets/…`); each
/// sends on to one of the others.
fn host_ok(host: &str, path: &str) -> bool {
    match host {
        "avatars.githubusercontent.com"
        | "raw.githubusercontent.com"
        | "user-images.githubusercontent.com"
        | "private-user-images.githubusercontent.com"
        | "camo.githubusercontent.com"
        | "objects.githubusercontent.com"
        | "media.githubusercontent.com"
        | "github-production-user-asset-6210df.s3.amazonaws.com" => true,
        "github.com" => {
            let segs: Vec<&str> = path.trim_start_matches('/').split(['?', '#']).next().unwrap_or("").split('/').collect();
            (segs.len() == 1 && segs[0].ends_with(".png") && segs[0].len() > 4)
                || (segs.len() >= 4 && (segs[2] == "raw" || segs[2] == "blob"))
                || (segs.len() >= 3 && segs[0] == "user-attachments" && segs[1] == "assets")
        }
        _ => false,
    }
}

/// An address read: `https://<host>/<path>`, nothing else (no user, no port, no plain http).
pub(crate) fn image_url(url: &str) -> Option<(String, String)> {
    let rest = url.trim().strip_prefix("https://")?;
    if rest.len() > 2048 || rest.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let (host, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let host = host.to_ascii_lowercase();
    if host.contains(['@', ':']) || !host_ok(&host, path) {
        return None;
    }
    Some((host, path.to_string()))
}

/// The kind of picture the bytes are, or none.
pub(crate) fn sniff(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        let head = String::from_utf8_lossy(&b[..b.len().min(1024)]).to_ascii_lowercase();
        let t = head.trim_start_matches('\u{feff}').trim_start();
        // Drawn by the app as a picture (an <img>), where a picture's own scripts and loads never run.
        (t.starts_with("<svg") || (t.starts_with("<?xml") && head.contains("<svg"))).then_some("image/svg+xml")
    }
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

/// What a GET answered: its status, where it sends on to, and its body.
struct Got {
    status: u16,
    location: Option<String>,
    body: Vec<u8>,
}

/// One GET, no cookie, no token, no referrer. `standin`: the loopback address a test's stand-in listens on.
async fn get(standin: Option<&str>, host: &str, path: &str) -> Result<Got, String> {
    let (secure, at_host, port, path) = match standin {
        Some(s) => {
            let rest = s.strip_prefix("http://").ok_or("the stand-in is plain http on loopback")?;
            let (h, p) = rest.trim_end_matches('/').rsplit_once(':').ok_or("the stand-in names its port")?;
            if !matches!(h, "127.0.0.1" | "localhost") {
                return Err("the stand-in is plain http on loopback".into());
            }
            (false, h.to_string(), p.parse::<u16>().map_err(|_| "a port")?, format!("/{host}{path}"))
        }
        None => (true, host.to_string(), 443, path.to_string()),
    };
    let tcp = TcpStream::connect((at_host.as_str(), port)).await.map_err(|e| format!("can't be reached ({e})"))?;
    let _ = tcp.set_nodelay(true);
    let mut io: Box<dyn Io> = if secure {
        let name = ServerName::try_from(at_host.clone()).map_err(|_| format!("not a host name: {at_host}"))?;
        Box::new(TlsConnector::from(tls()?).connect(name, tcp).await.map_err(|e| format!("TLS: {e}"))?)
    } else {
        Box::new(tcp)
    };
    let head = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: lumen-next\r\nAccept: image/*\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n"
    );
    io.write_all(head.as_bytes()).await.map_err(|e| e.to_string())?;
    io.flush().await.map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(64 * 1024);
    let mut chunk = [0u8; 16 * 1024];
    loop {
        let n = match io.read(&mut chunk).await {
            Ok(n) => n,
            Err(x) if x.kind() == std::io::ErrorKind::UnexpectedEof && !buf.is_empty() => 0,
            Err(x) => return Err(format!("the connection broke ({x})")),
        };
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.len() > IMAGE_MOST + HEAD_MOST {
            return Err("a picture too big to show".into());
        }
    }
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut resp = httparse::Response::new(&mut headers);
    let len = match resp.parse(&buf).map_err(|e| e.to_string())? {
        httparse::Status::Complete(n) => n,
        httparse::Status::Partial => return Err("not an HTTP answer".into()),
    };
    let find = |name: &str| {
        resp.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .and_then(|h| std::str::from_utf8(h.value).ok())
            .map(|v| v.trim().to_string())
    };
    let chunked = find("transfer-encoding").is_some_and(|t| t.to_ascii_lowercase().contains("chunked"));
    let location = find("location");
    let status = resp.code.unwrap_or(0);
    let mut body = buf[len..].to_vec();
    if chunked {
        body = dechunk(&body).ok_or("a broken answer")?;
    } else if let Some(n) = find("content-length").and_then(|v| v.parse::<usize>().ok()) {
        body.truncate(n);
    }
    Ok(Got { status, location, body })
}

fn dechunk(mut b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let end = b.windows(2).position(|w| w == b"\r\n")?;
        let size = usize::from_str_radix(std::str::from_utf8(&b[..end]).ok()?.split(';').next()?.trim(), 16).ok()?;
        b = &b[end + 2..];
        if size == 0 {
            return Some(out);
        }
        if b.len() < size || out.len() + size > IMAGE_MOST {
            return None;
        }
        out.extend_from_slice(&b[..size]);
        b = b.get(size + 2..).unwrap_or(&[]);
    }
}

/// A picture fetched, following at most three redirects, each to one of GitHub's picture hosts.
pub(crate) async fn fetch(standin: Option<&str>, url: &str) -> Result<(&'static str, Vec<u8>), String> {
    let (mut host, mut path) = image_url(url).ok_or("not a picture on GitHub")?;
    for _ in 0..4 {
        let g = tokio::time::timeout(TIME, get(standin, &host, &path)).await.map_err(|_| "no answer in time".to_string())??;
        match g.status {
            200 => {
                if g.body.len() > IMAGE_MOST {
                    return Err("a picture too big to show".into());
                }
                let mime = sniff(&g.body).ok_or("not a picture")?;
                return Ok((mime, g.body));
            }
            301 | 302 | 303 | 307 | 308 => {
                let to = g.location.ok_or("sent on to nowhere")?;
                let to = if to.starts_with('/') { format!("https://{host}{to}") } else { to };
                (host, path) = image_url(&to).ok_or("sent on to a host that isn't GitHub's")?;
            }
            s => return Err(format!("GitHub answered {s}")),
        }
    }
    Err("sent on too many times".into())
}

/// The file a picture is kept in.
fn kept_at(dir: &std::path::Path, url: &str) -> PathBuf {
    let d = ring::digest::digest(&ring::digest::SHA256, url.as_bytes());
    let name: String = d.as_ref()[..16].iter().map(|b| format!("{b:02x}")).collect();
    dir.join(name)
}

/// The pictures kept: the oldest go past `KEPT_MOST`.
fn tidy(dir: &std::path::Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut all: Vec<(std::time::SystemTime, PathBuf)> =
        rd.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    if all.len() <= KEPT_MOST {
        return;
    }
    all.sort();
    for (_, p) in all.iter().take(all.len() - KEPT_MOST) {
        let _ = std::fs::remove_file(p);
    }
}

pub(crate) struct LookRt {
    peeks: std::sync::Mutex<HashMap<(String, Option<u64>), (Instant, GhPeek)>>,
    peek_turns: tokio::sync::Semaphore,
    image_turns: tokio::sync::Semaphore,
    peeking: KeyLocks<(String, Option<u64>)>,
    fetching: KeyLocks<String>,
}

impl Default for LookRt {
    fn default() -> Self {
        Self {
            peeks: Default::default(),
            peek_turns: tokio::sync::Semaphore::new(PEEKS_AT_ONCE),
            image_turns: tokio::sync::Semaphore::new(IMAGES_AT_ONCE),
            peeking: KeyLocks::new(),
            fetching: KeyLocks::new(),
        }
    }
}

impl LookRt {
    fn kept_peek(&self, key: &(String, Option<u64>)) -> Option<GhPeek> {
        self.peeks.lock().unwrap().get(key).filter(|(at, _)| at.elapsed() < PEEK_KEEP).map(|(_, x)| x.clone())
    }
}

async fn kept_image(file: &std::path::Path) -> Option<GhImageReply> {
    let b = tokio::fs::read(file).await.ok()?;
    let mime = sniff(&b)?;
    Some(GhImageReply { mime: mime.to_string(), data: b64_encode(&b) })
}

impl Engine {
    fn images_dir(&self) -> PathBuf {
        self.home.join("gh-images")
    }

    pub(crate) async fn gh_image(&self, p: GhImageParams) -> ApiResult<GhImageReply> {
        let url = p.url.trim().to_string();
        if image_url(&url).is_none() {
            return Err(ApiError::bad("only a picture on GitHub's own hosts"));
        }
        let dir = self.images_dir();
        let file = kept_at(&dir, &url);
        if let Some(x) = kept_image(&file).await {
            return Ok(x);
        }
        let one = self.look.fetching.of(&url);
        let _one = one.lock().await;
        if let Some(x) = kept_image(&file).await {
            return Ok(x);
        }
        let _turn = self.look.image_turns.acquire().await.map_err(|_| ApiError::new(ErrorCode::Unavailable, "the engine is stopping"))?;
        let standin = std::env::var("LUMEN_GH_IMAGES_STANDIN").ok().filter(|v| !v.is_empty());
        let (mime, bytes) =
            fetch(standin.as_deref(), &url).await.map_err(|e| ApiError::new(ErrorCode::Unavailable, e))?;
        let (d, f, b) = (dir.clone(), file.clone(), bytes.clone());
        let _ = tokio::task::spawn_blocking(move || {
            let _ = std::fs::create_dir_all(&d);
            let tmp = f.with_extension("part");
            if std::fs::write(&tmp, &b).is_ok() {
                let _ = std::fs::rename(&tmp, &f);
            }
            tidy(&d);
        })
        .await;
        Ok(GhImageReply { mime: mime.to_string(), data: b64_encode(&bytes) })
    }

    pub(crate) async fn gh_peek(&self, p: GhPeekParams) -> ApiResult<GhPeekReply> {
        if p.refs.len() > PEEK_MOST {
            return Err(ApiError::bad("at most 16"));
        }
        let mut repos = Vec::with_capacity(p.refs.len());
        for r in &p.refs {
            repos.push(crate::github::link_repo(&r.repo)?);
        }
        let looks = p.refs.iter().zip(repos).map(|(r, repo)| self.peek_one(repo, r.number));
        let items = futures_util::future::join_all(looks).await.into_iter().collect::<ApiResult<Vec<_>>>()?;
        Ok(GhPeekReply { items })
    }

    async fn peek_one(&self, repo: String, number: Option<u64>) -> ApiResult<GhPeek> {
        let key = (repo.to_ascii_lowercase(), number);
        if let Some(x) = self.look.kept_peek(&key) {
            return Ok(x);
        }
        let one = self.look.peeking.of(&key);
        let _one = one.lock().await;
        if let Some(x) = self.look.kept_peek(&key) {
            return Ok(x);
        }
        let _turn = self.look.peek_turns.acquire().await.map_err(|_| ApiError::new(ErrorCode::Unavailable, "the engine is stopping"))?;
        let api = match number {
            Some(n) => format!("repos/{repo}/issues/{n}"),
            None => format!("repos/{repo}"),
        };
        let none = GhPeek { repo: repo.clone(), number, kind: GhPeekKind::None, state: None, title: String::new() };
        let x = match self.gh_api(vec!["api".into(), api]).await {
            Ok(v) => peek_of(&repo, number, &v),
            // Signed out or gh missing: the caller hears it (nothing is kept).
            Err(e) if e.code == ErrorCode::Unavailable => return Err(e),
            Err(_) => none,
        };
        let mut m = self.look.peeks.lock().unwrap();
        m.retain(|_, (at, _)| at.elapsed() < PEEK_KEEP);
        m.insert(key, (Instant::now(), x.clone()));
        Ok(x)
    }
}

/// A peek from GitHub's REST answer for an issue (which a pull request is too) or a repository.
pub(crate) fn peek_of(repo: &str, number: Option<u64>, v: &Value) -> GhPeek {
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    match number {
        None => GhPeek {
            repo: v["full_name"].as_str().unwrap_or(repo).to_string(),
            number,
            kind: GhPeekKind::Repo,
            state: None,
            title: s(&v["description"]),
        },
        Some(_) => {
            let pr = v["pull_request"].is_object();
            let closed = v["state"].as_str() == Some("closed");
            let state = if pr && !v["pull_request"]["merged_at"].is_null() && v["pull_request"]["merged_at"].is_string() {
                PrState::Merged
            } else if closed {
                PrState::Closed
            } else if pr && v["draft"].as_bool() == Some(true) {
                PrState::Draft
            } else {
                PrState::Open
            };
            GhPeek {
                repo: repo.to_string(),
                number,
                kind: if pr { GhPeekKind::Pr } else { GhPeekKind::Issue },
                state: Some(state),
                title: s(&v["title"]),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_githubs_own_picture_hosts() {
        assert!(image_url("https://avatars.githubusercontent.com/zpao?s=64").is_some());
        assert!(image_url("https://raw.githubusercontent.com/BurntSushi/ripgrep/master/a.png").is_some());
        assert!(image_url("https://github.com/zpao.png").is_some());
        assert!(image_url("https://github.com/user-attachments/assets/1234-abcd").is_some());
        assert!(image_url("https://github.com/BurntSushi/ripgrep/raw/master/doc/x.png").is_some());
        for bad in [
            "http://avatars.githubusercontent.com/x",
            "https://img.shields.io/badge/x.svg",
            "https://avatars.githubusercontent.com.evil.example/x",
            "https://user@avatars.githubusercontent.com/x",
            "https://avatars.githubusercontent.com:8443/x",
            "https://github.com/settings",
            "https://github.com/facebook/react/issues/1",
            "https://github.com/a b.png",
            "file:///etc/passwd",
        ] {
            assert!(image_url(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_picture_is_read_from_its_bytes() {
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
        assert_eq!(sniff(&[0xff, 0xd8, 0xff, 0xe0]), Some("image/jpeg"));
        assert_eq!(sniff(b"GIF89a.."), Some("image/gif"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(sniff(b"<?xml version=\"1.0\"?><svg xmlns=\"x\"/>"), Some("image/svg+xml"));
        assert_eq!(sniff(b"<html><script>alert(1)</script>"), None);
        assert_eq!(sniff(b""), None);
    }

    #[test]
    fn a_peek_reads_an_issue_a_pull_request_and_a_repository() {
        let pr = serde_json::json!({"title": "React Hooks", "state": "closed", "pull_request": {"merged_at": "2018-10-29T00:00:00Z"}});
        let p = peek_of("facebook/react", Some(13968), &pr);
        assert_eq!((p.kind, p.state, p.title.as_str()), (GhPeekKind::Pr, Some(PrState::Merged), "React Hooks"));
        let closed = serde_json::json!({"title": "x", "state": "closed", "pull_request": {"merged_at": null}});
        assert_eq!(peek_of("a/b", Some(2), &closed).state, Some(PrState::Closed));
        let draft = serde_json::json!({"title": "x", "state": "open", "draft": true, "pull_request": {}});
        assert_eq!(peek_of("a/b", Some(3), &draft).state, Some(PrState::Draft));
        let issue = serde_json::json!({"title": "Bug", "state": "open"});
        let i = peek_of("a/b", Some(4), &issue);
        assert_eq!((i.kind, i.state), (GhPeekKind::Issue, Some(PrState::Open)));
        let repo = serde_json::json!({"full_name": "BurntSushi/ripgrep", "description": "fast"});
        let r = peek_of("burntsushi/ripgrep", None, &repo);
        assert_eq!((r.kind, r.repo.as_str(), r.title.as_str()), (GhPeekKind::Repo, "BurntSushi/ripgrep", "fast"));
    }
}
