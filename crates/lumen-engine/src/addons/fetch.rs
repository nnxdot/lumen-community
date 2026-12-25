//! `addon.fetch` (ADDONS.md §1.2, §1.5, §1.9): the only way an add-on reaches the network, for its screens and its
//! logic alike.
//!
//! - **https only**, port 443, to a host the add-on was granted (`net`), named, never an address; the name's
//!   addresses are looked up here and one that is this computer's, her network's or otherwise not on the internet
//!   (loopback, private, link-local, shared, unique-local, multicast, unspecified) is refused, and the connection goes
//!   to the address that was checked (a name that changes its answer in between reaches nothing new).
//! - **Secrets** are written `{{secret:NAME}}` in the address, a header or the body, and filled in here from what she
//!   set, only for names granted. What comes back has each value written back as `{{secret:NAME}}`, so a server that
//!   echoes a token gives a screen nothing. A refusal's words never carry a value.
//! - **Caps**: a body sent at most 2 MiB, an answer at most 4 MiB, 15 s in all, 30 requests a minute per add-on.
//!   Redirects are not followed: the answer is given as it came.
//! - A test points every fetch at a stand-in (`Config::addon_fetch_standin`, plain http on this computer) after all of
//!   the checks; nothing in an app sets it.

use std::{collections::BTreeMap, net::IpAddr, sync::Arc, time::Duration};

use lumen_proto::*;
use rustls::{ClientConfig, pki_types::ServerName};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
};
use tokio_rustls::TlsConnector;

use crate::{
    engine::Engine,
    util::{b64_decode, b64_encode},
};

const HEAD_MAX: usize = 32 * 1024;
const HEADERS_MOST: usize = 40;
const HEADER_BYTES: usize = 8 * 1024;
/// Headers an add-on never sets: the engine writes them, or they belong to the connection.
const OWN_HEADERS: &[&str] = &[
    "host", "content-length", "transfer-encoding", "connection", "keep-alive", "upgrade", "te", "trailer",
    "proxy-authorization", "proxy-connection", "expect",
];

/// An address that is not on the internet: this computer, her network, or no one's.
pub(crate) fn not_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            v.is_loopback()
                || v.is_private()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
                || v.is_multicast()
                || v.is_documentation()
                || o[0] == 0
                || (o[0] == 100 && (64..128).contains(&o[1])) // shared (carrier-grade NAT, Tailscale)
                || (o[0] == 192 && o[1] == 0 && o[2] == 0)
                || (o[0] == 198 && (o[1] == 18 || o[1] == 19))
                || o[0] >= 240
        }
        IpAddr::V6(v) => {
            if let Some(m) = v.to_ipv4_mapped() {
                return not_public(IpAddr::V4(m));
            }
            let s = v.segments();
            v.is_loopback()
                || v.is_unspecified()
                || v.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00 // unique local
                || (s[0] & 0xffc0) == 0xfe80 // link local
                || (s[0] & 0xffc0) == 0xfec0 // site local
                || s[0] == 0x2001 && s[1] == 0x0db8 // documentation
                || s[0] == 0x0064 && s[1] == 0xff9b // NAT64, which may reach a private address
        }
    }
}

/// `https://host[:443]/path?query` read: the host (lower case) and what follows it. Words for a refusal.
pub(crate) fn https_url(url: &str) -> Result<(String, String), String> {
    let rest = url.strip_prefix("https://").ok_or("only https:// addresses are fetched")?;
    let rest = rest.split('#').next().unwrap_or("");
    let (authority, path) = match rest.find(['/', '?']) {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if authority.contains('@') {
        return Err("an address with a name or password in it is not fetched".into());
    }
    let host = match authority.rsplit_once(':') {
        Some((h, "443")) => h,
        Some(_) => return Err("only port 443 is fetched".into()),
        None => authority,
    };
    let host = host.to_ascii_lowercase();
    if !net_host_ok(&host) || host.starts_with("*.") {
        return Err("the address must name a host on the internet (not an address, localhost or a .local name)".into());
    }
    if path.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("the address has a space or a line break in it".into());
    }
    let path = if path.starts_with('?') { format!("/{path}") } else { path.to_string() };
    Ok((host, path))
}

/// Fills `{{secret:NAME}}`: every name must be one granted and set. The names that were used.
fn fill(text: &[u8], secrets: &BTreeMap<String, String>, used: &mut Vec<String>) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    const OPEN: &[u8] = b"{{secret:";
    while i < text.len() {
        if text[i..].starts_with(OPEN) {
            let start = i + OPEN.len();
            if let Some(end) = text[start..].windows(2).position(|w| w == b"}}") {
                let name = String::from_utf8_lossy(&text[start..start + end]).into_owned();
                let Some(v) = secrets.get(&name) else {
                    return Err(format!("the secret {} is not set, or not granted to this add-on", crate::util::cap_chars(&name, 64)));
                };
                out.extend_from_slice(v.as_bytes());
                if !used.contains(&name) {
                    used.push(name);
                }
                i = start + end + 2;
                continue;
            }
        }
        out.push(text[i]);
        i += 1;
    }
    Ok(out)
}

/// Every secret's value in `b` written back as `{{secret:NAME}}`.
fn scrub(b: &[u8], secrets: &BTreeMap<String, String>) -> Vec<u8> {
    let mut out = b.to_vec();
    for (name, v) in secrets {
        let v = v.as_bytes();
        if v.len() < 4 {
            continue;
        }
        let mark = format!("{{{{secret:{name}}}}}");
        let mut next = Vec::with_capacity(out.len());
        let mut i = 0;
        while i < out.len() {
            if out[i..].starts_with(v) {
                next.extend_from_slice(mark.as_bytes());
                i += v.len();
            } else {
                next.push(out[i]);
                i += 1;
            }
        }
        out = next;
    }
    out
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

fn head_of(buf: &[u8]) -> Option<(usize, u16, Vec<(String, String)>)> {
    let mut headers = [httparse::EMPTY_HEADER; 96];
    let mut resp = httparse::Response::new(&mut headers);
    let len = match resp.parse(buf).ok()? {
        httparse::Status::Complete(len) => len,
        httparse::Status::Partial => return None,
    };
    let hs = resp
        .headers
        .iter()
        .map(|h| (h.name.to_ascii_lowercase(), String::from_utf8_lossy(h.value).trim().to_string()))
        .collect();
    Some((len, resp.code?, hs))
}

fn dechunk(mut b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let line_end = b.windows(2).position(|w| w == b"\r\n")?;
        let size = usize::from_str_radix(std::str::from_utf8(&b[..line_end]).ok()?.split(';').next()?.trim(), 16).ok()?;
        b = &b[line_end + 2..];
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

/// The answer whole: `None` while more is to come.
fn whole(buf: &[u8], head: bool) -> Option<(u16, Vec<(String, String)>, Vec<u8>)> {
    let (len, status, hs) = head_of(buf)?;
    let get = |n: &str| hs.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone());
    let body = &buf[len..];
    let body = if head || status == 204 || status == 304 || (100..200).contains(&status) {
        Vec::new()
    } else if get("transfer-encoding").is_some_and(|t| t.to_ascii_lowercase().contains("chunked")) {
        dechunk(body)?
    } else if let Some(n) = get("content-length").and_then(|v| v.parse::<usize>().ok()) {
        if body.len() < n {
            return None;
        }
        body[..n].to_vec()
    } else {
        return None;
    };
    Some((status, hs, body))
}

impl Engine {
    /// `addon.fetch`, for a screen (`addon.fetch`) and for logic's `lumen.fetch` (the logic lane calls this).
    pub async fn addon_fetch(&self, p: AddonFetchParams) -> Result<AddonFetchReply, String> {
        let a = self.addons.get(&p.id).ok_or_else(|| format!("no add-on {}", p.id))?;
        if !a.enabled {
            return Err(format!("{} is off", p.id));
        }
        let secrets = self.addons.secrets_for_fetch(&p.id);
        let mut used = Vec::new();
        // The address is checked before and after its secrets go in: a secret can't make it another host.
        https_url(&p.url)?;
        let url = String::from_utf8(fill(p.url.as_bytes(), &secrets, &mut used)?).map_err(|_| "the address is not text".to_string())?;
        let (host, path) = https_url(&url).map_err(|_| "the address is not one that can be fetched once its secrets are in".to_string())?;
        if !net_host_granted(&a.granted.net, &host) {
            return Err(format!("{host} is not a host this add-on may reach; it must be granted (net) on its page first"));
        }
        let method = p.method.to_ascii_uppercase();
        if !matches!(method.as_str(), "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS") {
            return Err("method is GET, POST, PUT, PATCH, DELETE, HEAD or OPTIONS".into());
        }
        if p.headers.len() > HEADERS_MOST {
            return Err(format!("at most {HEADERS_MOST} headers"));
        }
        let mut head_lines = String::new();
        for (k, v) in &p.headers {
            let name = k.trim();
            if name.is_empty() || !name.bytes().all(|c| c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c)) {
                return Err("a header's name is a plain word".into());
            }
            if OWN_HEADERS.contains(&name.to_ascii_lowercase().as_str()) {
                continue;
            }
            let v = fill(v.as_bytes(), &secrets, &mut used)?;
            if v.len() > HEADER_BYTES || v.iter().any(|c| *c == b'\r' || *c == b'\n' || *c == 0) {
                return Err(format!("the header {name} is too long or has a line break in it"));
            }
            head_lines.push_str(name);
            head_lines.push_str(": ");
            head_lines.push_str(&String::from_utf8_lossy(&v));
            head_lines.push_str("\r\n");
        }
        let body = match &p.body {
            Some(b) if !b.is_empty() => {
                if b.len() > ADDON_FETCH_BODY_BYTES / 3 * 4 + 8 {
                    return Err("a body sent is at most 2 MiB".into());
                }
                let raw = b64_decode(b).ok_or("the body is not base64")?;
                fill(&raw, &secrets, &mut used)?
            }
            _ => Vec::new(),
        };
        if body.len() > ADDON_FETCH_BODY_BYTES {
            return Err("a body sent is at most 2 MiB".into());
        }
        if !self.addons.fetch_turn(&p.id) {
            return Err(format!("an add-on fetches at most {ADDON_FETCH_PER_MINUTE} times a minute; try again in a little while"));
        }
        let req = {
            let mut r = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: lumen-addon\r\nConnection: close\r\n");
            if !p.headers.keys().any(|k| k.eq_ignore_ascii_case("accept")) {
                r.push_str("Accept: */*\r\n");
            }
            r.push_str(&head_lines);
            if !body.is_empty() || matches!(method.as_str(), "POST" | "PUT" | "PATCH") {
                r.push_str(&format!("Content-Length: {}\r\n", body.len()));
            }
            r.push_str("\r\n");
            let mut b = r.into_bytes();
            b.extend_from_slice(&body);
            b
        };
        let standin = self.addon_fetch_standin.clone();
        let fut = async {
            let mut io: Box<dyn Io> = match &standin {
                Some(addr) => Box::new(TcpStream::connect(addr.as_str()).await.map_err(|_| "the stand-in can't be reached".to_string())?),
                None => {
                    let addrs: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host.as_str(), 443))
                        .await
                        .map_err(|_| format!("{host} is not found"))?
                        .collect();
                    if addrs.is_empty() {
                        return Err(format!("{host} is not found"));
                    }
                    if addrs.iter().any(|a| not_public(a.ip())) {
                        return Err(format!("{host} names an address on this computer or her own network; an add-on reaches only the internet"));
                    }
                    let tcp = TcpStream::connect(addrs[0]).await.map_err(|_| format!("{host} can't be reached"))?;
                    let _ = tcp.set_nodelay(true);
                    let name = ServerName::try_from(host.clone()).map_err(|_| "not a host name".to_string())?;
                    let s = TlsConnector::from(tls()?).connect(name, tcp).await.map_err(|_| format!("{host}: the secure connection failed"))?;
                    Box::new(s)
                }
            };
            io.write_all(&req).await.map_err(|_| "the connection broke".to_string())?;
            io.flush().await.map_err(|_| "the connection broke".to_string())?;
            let mut buf = Vec::with_capacity(16 * 1024);
            let mut chunk = [0u8; 16 * 1024];
            loop {
                let n = match io.read(&mut chunk).await {
                    Ok(n) => n,
                    Err(_) if !buf.is_empty() => 0,
                    Err(_) => return Err("the connection broke".to_string()),
                };
                if n > 0 {
                    buf.extend_from_slice(&chunk[..n]);
                    if buf.len() > ADDON_FETCH_ANSWER_BYTES + HEAD_MAX {
                        return Err("the answer is over 4 MiB".to_string());
                    }
                }
                if let Some(w) = whole(&buf, method == "HEAD") {
                    return Ok(w);
                }
                if n == 0 {
                    // Closed: the rest of what came is the body.
                    let (len, status, hs) = head_of(&buf).ok_or("not an HTTP answer")?;
                    return Ok((status, hs, buf[len..].to_vec()));
                }
            }
        };
        let (status, hs, body) = tokio::time::timeout(Duration::from_secs(ADDON_FETCH_SECS), fut)
            .await
            .map_err(|_| format!("no answer in {ADDON_FETCH_SECS} s"))??;
        if body.len() > ADDON_FETCH_ANSWER_BYTES {
            return Err("the answer is over 4 MiB".into());
        }
        let mut headers: BTreeMap<String, String> = BTreeMap::new();
        for (k, v) in hs {
            if matches!(k.as_str(), "set-cookie" | "transfer-encoding" | "connection") {
                continue;
            }
            let v = String::from_utf8_lossy(&scrub(v.as_bytes(), &secrets)).into_owned();
            headers.entry(k).and_modify(|x| {
                x.push_str(", ");
                x.push_str(&v);
            }).or_insert(v);
        }
        Ok(AddonFetchReply { status, headers, body: b64_encode(&scrub(&body, &secrets)) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_that_are_not_the_internet() {
        for a in ["127.0.0.1", "10.1.2.3", "192.168.1.1", "172.16.0.1", "169.254.1.1", "100.100.1.1", "0.0.0.0", "::1", "fe80::1", "fd00::1", "::ffff:10.0.0.1", "64:ff9b::a00:1"] {
            assert!(not_public(a.parse().unwrap()), "{a}");
        }
        for a in ["1.1.1.1", "140.82.112.3", "2606:4700::1111"] {
            assert!(!not_public(a.parse().unwrap()), "{a}");
        }
    }

    #[test]
    fn urls() {
        assert_eq!(https_url("https://api.vercel.com/v6/x?y=1#f").unwrap(), ("api.vercel.com".into(), "/v6/x?y=1".into()));
        assert_eq!(https_url("https://API.vercel.com:443").unwrap(), ("api.vercel.com".into(), "/".into()));
        for bad in ["http://api.vercel.com/", "https://127.0.0.1/", "https://localhost/", "https://a:b@x.com/", "https://x.com:8443/", "https://printer.local/", "https://x.com/a b", "https://[::1]/"] {
            assert!(https_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn secrets_fill_and_scrub() {
        let s: BTreeMap<String, String> = [("T".to_string(), "tok-123456".to_string())].into();
        let mut used = vec![];
        assert_eq!(fill(b"Bearer {{secret:T}}", &s, &mut used).unwrap(), b"Bearer tok-123456");
        assert_eq!(used, vec!["T"]);
        let e = fill(b"{{secret:OTHER}}", &s, &mut used).unwrap_err();
        assert!(!e.contains("tok-123456"));
        assert_eq!(scrub(b"echo tok-123456!", &s), b"echo {{secret:T}}!");
    }
}
