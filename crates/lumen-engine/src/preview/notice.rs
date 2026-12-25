//! Noticing a page's address in what an agent's run prints (PREVIEW.md, "The address rule").
//!
//! - **Where:** a command's output lines, a tool's result (a step's `detail`), and a command that opens an address
//!   (`open`, `xdg-open`, `start`).
//! - **What:** `http://` or `https://`, then `localhost`, `127.x.y.z`, `[::1]` or `0.0.0.0`, then `:` and a port
//!   written out, then a path up to the first space or quote. Colour codes are taken out first (Vite prints the
//!   port in bold). The judge then reads it as it would any address; what it refuses is not noticed (an https one
//!   is, so the pane can say why it shows nothing).
//! - **Bounds:** only text that holds `://` and a loopback name is read at all; each piece at most its first 4 KB,
//!   and at most 256 KB a batch; at most 8 addresses a batch.

/// The most bytes of one piece of text read.
const PIECE: usize = 4096;
/// The most bytes read in one batch.
const BATCH: usize = 256 * 1024;
/// The most addresses taken from one batch.
const FOUND: usize = 8;

/// Whether `s` could hold an address at all: the cheap test made before anything else.
fn could(s: &str) -> bool {
    s.contains("://") && (s.contains("localhost") || s.contains("127.") || s.contains("[::1]") || s.contains("0.0.0.0"))
}

/// Takes colour and cursor codes out: ESC `[` … a final byte, and ESC `]` … BEL or ESC `\`.
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match it.peek() {
            Some('[') => {
                it.next();
                for d in it.by_ref() {
                    if ('@'..='~').contains(&d) {
                        break;
                    }
                }
            }
            Some(']') => {
                it.next();
                while let Some(d) = it.next() {
                    if d == '\u{7}' || (d == '\u{1b}' && it.peek() == Some(&'\\')) {
                        if d == '\u{1b}' {
                            it.next();
                        }
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The loopback addresses written with a port in `text`, in the order they appear, as written (the judge reads them
/// after).
pub fn scan(text: &str, out: &mut Vec<String>) {
    if !could(text) {
        return;
    }
    let mut cut = text.len().min(PIECE);
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let text = plain(&text[..cut]);
    let lower = text.to_ascii_lowercase();
    let mut at = 0;
    while let Some(i) = lower[at..].find("http") {
        let start = at + i;
        at = start + 4;
        let rest = &lower[start..];
        let after = if rest.starts_with("http://") {
            7
        } else if rest.starts_with("https://") {
            8
        } else {
            continue;
        };
        let host_rest = &rest[after..];
        let host_len =
            ["localhost", "[::1]", "0.0.0.0"].iter().find(|h| host_rest.starts_with(**h)).map(|h| h.len()).or_else(
                || {
                    // 127.x.y.z
                    let n = host_rest.bytes().take_while(|b| b.is_ascii_digit() || *b == b'.').count();
                    host_rest[..n].parse::<std::net::Ipv4Addr>().ok().filter(|ip| ip.is_loopback()).map(|_| n)
                },
            );
        let Some(host_len) = host_len else { continue };
        let after_host = &host_rest[host_len..];
        let Some(port_part) = after_host.strip_prefix(':') else { continue };
        let digits = port_part.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 || digits > 5 {
            continue;
        }
        let end = text[start..]
            .find(|c: char| c.is_whitespace() || "\"'<>`|\\^{}".contains(c))
            .map(|e| start + e)
            .unwrap_or(text.len());
        let found = text[start..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']']);
        out.push(found.to_string());
        at = end.max(at);
        if out.len() >= FOUND {
            return;
        }
    }
}

/// Every address in a batch of pieces of text, bounded as the module says.
pub fn scan_all<'a>(pieces: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out = Vec::new();
    let mut read = 0;
    for p in pieces {
        if read >= BATCH || out.len() >= FOUND {
            break;
        }
        read += p.len().min(PIECE);
        scan(p, &mut out);
    }
    out.truncate(FOUND);
    out
}

/// A command that opens an address in a browser: `open URL`, `xdg-open URL`, `start URL`, `cmd /c start URL`.
pub fn opens(command: &str) -> bool {
    let c = command.trim_start();
    ["open ", "xdg-open ", "start ", "cmd /c start ", "explorer "].iter().any(|p| c.starts_with(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(s: &str) -> Vec<String> {
        let mut v = Vec::new();
        scan(s, &mut v);
        v
    }

    #[test]
    fn finds_what_dev_servers_print() {
        assert_eq!(found("  ➜  Local:   http://localhost:\u{1b}[1m5173\u{1b}[22m/"), vec!["http://localhost:5173/"]);
        assert_eq!(
            found("ready - started server on 0.0.0.0:3000, url: http://localhost:3000"),
            vec!["http://localhost:3000"]
        );
        assert_eq!(found("Serving HTTP on :: port 8000 (http://[::1]:8000/) ..."), vec!["http://[::1]:8000/"]);
        assert_eq!(found("open http://127.0.0.1:8080/index.html."), vec!["http://127.0.0.1:8080/index.html"]);
        assert_eq!(found("see \"http://localhost:4000/a?b=1\" now"), vec!["http://localhost:4000/a?b=1"]);
        assert_eq!(
            found("a http://localhost:1/ and http://localhost:2/"),
            vec!["http://localhost:1/", "http://localhost:2/"]
        );
    }

    #[test]
    fn leaves_what_is_not_a_page_on_this_computer() {
        assert!(found("http://localhost/ has no port").is_empty());
        assert!(found("http://example.com:5173/").is_empty());
        assert!(found("http://192.168.1.20:5173/").is_empty());
        assert!(found("http://localhost.example.com:80").is_empty());
        assert!(found("localhost:5173 without a scheme").is_empty());
        assert!(found("http://localhost:123456/").is_empty());
        assert!(found("").is_empty());
    }

    #[test]
    fn is_bounded() {
        let long = format!("{}http://localhost:5173/", "x".repeat(PIECE));
        assert!(found(&long).is_empty(), "past the first 4 KB of a piece");
        let many = "http://localhost:5173/ ".repeat(50);
        assert_eq!(found(&many).len(), FOUND);
        let lines: Vec<String> = (0..2000).map(|i| format!("http://localhost:{}/", 1000 + i)).collect();
        assert_eq!(scan_all(lines.iter().map(String::as_str)).len(), FOUND);
    }

    #[test]
    fn knows_a_command_that_opens_a_page() {
        assert!(opens("open http://localhost:5173/"));
        assert!(opens("xdg-open http://localhost:5173/"));
        assert!(!opens("npm run dev"));
    }
}
