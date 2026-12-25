//! The judge (PREVIEW.md, "The judge"): one strict reading of an address. What it takes is an `http` address on this
//! computer's own loopback, at a port that is not Lumen's; everything else is refused in words. Whether the port is
//! served by the thread's own processes is the second half, in [`super::ports`], asked only when the page is loaded.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use lumen_proto::PREVIEW_URL_MAX;

/// The ports that are never shown: Lumen's engine (47300), Lumen Next's local and remote listeners by default
/// (47610, 47611), the test relay (47640) and Lumen's own relay port (47970). The engine adds the ports it really
/// took.
pub const NEVER: &[u16] = &[47300, 47610, 47611, 47640, 47970];

/// How the address names this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Host {
    /// `localhost` (also written for `0.0.0.0`, which a server prints when it listens on every interface).
    Localhost,
    /// `127.x.y.z`.
    V4(Ipv4Addr),
    /// `[::1]`.
    V6,
}

/// An address the judge took.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub host: Host,
    pub port: u16,
    /// The path and query, starting with `/` (no fragment).
    pub path: String,
    /// The whole address as the judge writes it.
    pub url: String,
}

impl Address {
    pub fn host_port(&self) -> String {
        format!("{}:{}", self.host_name(), self.port)
    }
    pub fn host_name(&self) -> String {
        match self.host {
            Host::Localhost => "localhost".into(),
            Host::V4(ip) => ip.to_string(),
            Host::V6 => "[::1]".into(),
        }
    }
    /// `http://localhost:5173`.
    pub fn origin(&self) -> String {
        format!("http://{}", self.host_port())
    }
    /// Where to connect, in order.
    pub fn sockets(&self) -> Vec<SocketAddr> {
        match self.host {
            Host::Localhost => vec![
                SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), self.port),
                SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), self.port),
            ],
            Host::V4(ip) => vec![SocketAddr::new(IpAddr::V4(ip), self.port)],
            Host::V6 => vec![SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), self.port)],
        }
    }
    /// Whether `other` names the same server: the same port on any loopback name.
    pub fn same_server(&self, other: &Address) -> bool {
        self.port == other.port
    }
}

/// Reads an address strictly. `own` are the ports this engine took (its local and remote listeners). A bare
/// `localhost:5173` is read as `http://localhost:5173/`.
pub fn parse(raw: &str, own: &[u16]) -> Result<Address, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("There is no address.".into());
    }
    if raw.len() > PREVIEW_URL_MAX {
        return Err(format!("The address is longer than {PREVIEW_URL_MAX} characters."));
    }
    if raw.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("The address has a space or a control character in it.".into());
    }
    let (scheme, rest) = match raw.find("://") {
        Some(i) => (raw[..i].to_ascii_lowercase(), &raw[i + 3..]),
        None if raw.to_ascii_lowercase().starts_with("file:") => ("file".into(), ""),
        None => ("http".into(), raw),
    };
    match scheme.as_str() {
        "http" => {}
        "https" => {
            return Err(
                "The pane shows http pages only, and this one is https. Serve it over http to show it here.".into()
            );
        }
        "file" => return Err("A file is never shown in the pane: only a page a server on this computer serves.".into()),
        _ => return Err(format!("A {scheme} address is not shown in the pane: only http.")),
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    if authority.contains('@') {
        return Err("An address with a name or a password in it is not taken.".into());
    }
    let (host_text, port_text) = if let Some(r) = authority.strip_prefix('[') {
        let Some(close) = r.find(']') else { return Err("The address's host is not closed with ].".into()) };
        let after = &r[close + 1..];
        (&authority[..close + 2], after.strip_prefix(':'))
    } else {
        match authority.rfind(':') {
            Some(i) => (&authority[..i], Some(&authority[i + 1..])),
            None => (authority, None),
        }
    };
    let host_l = host_text.trim_end_matches('.').to_ascii_lowercase();
    let host = if host_l == "localhost" || host_l == "0.0.0.0" {
        Host::Localhost
    } else if host_l == "[::1]" || host_l == "[0:0:0:0:0:0:0:1]" {
        Host::V6
    } else if let Ok(ip) = host_l.parse::<Ipv4Addr>()
        && ip.is_loopback()
    {
        Host::V4(ip)
    } else if host_l.is_empty() {
        return Err("The address names no computer.".into());
    } else {
        return Err(format!(
            "Only this computer's own addresses are shown: localhost, 127.0.0.1 or [::1]. {host_text} is not one."
        ));
    };
    let port = match port_text {
        None => 80,
        Some(p) => match p.parse::<u16>() {
            Ok(n) if n > 0 && p.bytes().all(|b| b.is_ascii_digit()) => n,
            _ => return Err(format!("{p} is not a port.")),
        },
    };
    if NEVER.contains(&port) || own.contains(&port) {
        return Err(format!("Port {port} is Lumen's own, and it is never shown in the pane."));
    }
    let tail = tail.split('#').next().unwrap_or("");
    let path = if tail.is_empty() {
        "/".to_string()
    } else if tail.starts_with('?') {
        format!("/{tail}")
    } else {
        tail.to_string()
    };
    let host_name = match host {
        Host::Localhost => "localhost".to_string(),
        Host::V4(ip) => ip.to_string(),
        Host::V6 => "[::1]".to_string(),
    };
    let url = format!("http://{host_name}:{port}{path}");
    Ok(Address { host, port, path, url })
}

/// Where a redirect goes, read against the address it came from: `Ok(path)` when it stays on the same server (to be
/// followed inside the pane), `Err(words)` when it leaves.
pub fn redirect(from: &Address, location: &str, own: &[u16]) -> Result<String, String> {
    let loc = location.trim();
    if loc.starts_with('/') && !loc.starts_with("//") {
        return Ok(loc.to_string());
    }
    let abs = if let Some(r) = loc.strip_prefix("//") { format!("http://{r}") } else { loc.to_string() };
    if !abs.contains("://") {
        // A relative path: the browser reads it against the page; it stays on the server.
        return Ok(loc.to_string());
    }
    match parse(&abs, own) {
        Ok(to) if from.same_server(&to) => Ok(to.path),
        _ => Err(format!("The page sent the pane to {}, which is not this preview's server.", short(loc))),
    }
}

fn short(s: &str) -> String {
    if s.chars().count() <= 120 { s.to_string() } else { format!("{}…", s.chars().take(120).collect::<String>()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_loopback_http_with_a_port_and_writes_it_one_way() {
        let a = parse("http://localhost:5173/", &[]).unwrap();
        assert_eq!((a.port, a.path.as_str(), a.url.as_str()), (5173, "/", "http://localhost:5173/"));
        assert_eq!(parse("localhost:3000", &[]).unwrap().url, "http://localhost:3000/");
        assert_eq!(parse("HTTP://LocalHost:3000/a?b=1#c", &[]).unwrap().url, "http://localhost:3000/a?b=1");
        assert_eq!(parse("http://0.0.0.0:8000", &[]).unwrap().url, "http://localhost:8000/");
        assert_eq!(parse("http://127.0.0.1:8080/x", &[]).unwrap().host, Host::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(parse("http://[::1]:4321/", &[]).unwrap().host, Host::V6);
        assert_eq!(parse("http://localhost:9?q", &[]).unwrap().path, "/?q");
        assert_eq!(parse("http://localhost/", &[]).unwrap().port, 80);
    }

    #[test]
    fn refuses_everything_else_in_words() {
        for (raw, word) in [
            ("http://192.168.1.20:5173/", "Only this computer's own"),
            ("http://example.com:80/", "Only this computer's own"),
            ("http://localhost.evil.com:80/", "Only this computer's own"),
            ("https://localhost:5173/", "https"),
            ("file:///etc/passwd", "file"),
            ("file:/etc/passwd", "file"),
            ("ftp://localhost:21/", "ftp"),
            ("http://user:pw@localhost:5173/", "password"),
            ("http://localhost:47300/", "Lumen's own"),
            ("http://localhost:47610/", "Lumen's own"),
            ("http://localhost:0/", "not a port"),
            ("http://localhost:99999/", "not a port"),
            ("http://localhost:+80/", "not a port"),
            ("http://local host:80/", "space"),
            ("", "no address"),
        ] {
            let e = parse(raw, &[]).unwrap_err();
            assert!(e.contains(word), "{raw}: {e}");
        }
        assert!(parse("http://localhost:51234/", &[51234]).unwrap_err().contains("Lumen's own"));
    }

    #[test]
    fn a_redirect_stays_on_its_server_or_is_refused() {
        let from = parse("http://localhost:5173/", &[]).unwrap();
        assert_eq!(redirect(&from, "/login", &[]).unwrap(), "/login");
        assert_eq!(redirect(&from, "next", &[]).unwrap(), "next");
        assert_eq!(redirect(&from, "http://127.0.0.1:5173/a", &[]).unwrap(), "/a");
        assert!(redirect(&from, "https://example.com/", &[]).unwrap_err().contains("example.com"));
        assert!(redirect(&from, "//example.com/x", &[]).is_err());
        assert!(redirect(&from, "http://localhost:3000/", &[]).is_err());
        assert!(redirect(&from, "http://localhost:47610/", &[]).is_err());
    }
}
