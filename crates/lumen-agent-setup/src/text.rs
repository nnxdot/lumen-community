//! What a terminal shows of a program's output, and what a sign-in's words ask of the person: the address to open,
//! the code to type there, and whether it waits for something typed back (AGENTSETUP.md, "Reading a sign-in").

/// What a terminal shows of `text`: escape sequences out (an OSC 8 link keeps its address, said once beside its
/// words), a line redrawn with carriage returns reduced to what is left on it, control characters out.
pub fn clean(text: &str) -> Vec<String> {
    let mut out = String::with_capacity(text.len());
    let b: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c != '\x1b' {
            out.push(c);
            i += 1;
            continue;
        }
        match b.get(i + 1) {
            // CSI: ESC [ params intermediates final. A cursor move counts as a gap.
            Some('[') => {
                let mut j = i + 2;
                while j < b.len() && !('@'..='~').contains(&b[j]) {
                    j += 1;
                }
                let fin = b.get(j).copied();
                if matches!(fin, Some('C') | Some('G') | Some('H') | Some('f')) {
                    out.push(' ');
                }
                i = j + 1;
            }
            // OSC: ESC ] ... BEL or ESC \. OSC 8 (a link) keeps its address.
            Some(']') => {
                let mut j = i + 2;
                let start = j;
                while j < b.len() && b[j] != '\x07' && !(b[j] == '\x1b' && b.get(j + 1) == Some(&'\\')) {
                    j += 1;
                }
                let body: String = b[start..j.min(b.len())].iter().collect();
                if let Some(rest) = body.strip_prefix("8;")
                    && let Some((_, url)) = rest.split_once(';')
                    && !url.is_empty()
                {
                    out.push(' ');
                    out.push_str(url);
                    out.push(' ');
                }
                i = if b.get(j) == Some(&'\x07') { j + 1 } else { j + 2 };
            }
            Some('(') | Some(')') => i += 3,
            Some(_) => i += 2,
            None => i += 1,
        }
    }
    out.replace("\r\n", "\n")
        .split('\n')
        .map(|line| {
            // What a carriage return redrew: the text after the last one that has text after it.
            let line = line.trim_end_matches('\r');
            let line = line.rsplit('\r').next().unwrap_or(line);
            line.chars().filter(|c| *c >= ' ' || *c == '\t').collect::<String>().trim_end().to_string()
        })
        .collect()
}

/// The first https address in `line` that is not this computer's own (a sign-in's page to open from anywhere).
pub fn link(line: &str) -> Option<String> {
    let mut rest = line;
    while let Some(i) = rest.find("https://") {
        let tail = &rest[i..];
        let end =
            tail.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '`')).unwrap_or(tail.len());
        let url = tail[..end].trim_end_matches(['.', ',', ';', ')', ']', ':']);
        let host = url["https://".len()..].split(['/', ':', '?', '#']).next().unwrap_or("");
        if host.contains('.') && !matches!(host, "localhost" | "127.0.0.1" | "0.0.0.0") && !host.starts_with("127.") {
            return Some(url.to_string());
        }
        rest = &tail[end.max(8)..];
    }
    None
}

/// A code to type at the page: groups of 3 to 8 capitals and digits joined by `-` (`WDJB-MJHT`, `ABC-123-XYZ`),
/// with at least one capital, on a line of its own or one that speaks of a code.
pub fn code(line: &str) -> Option<String> {
    let speaks = line.to_ascii_lowercase().contains("code");
    let words: Vec<&str> = line
        .split(|c: char| c.is_whitespace() || matches!(c, ':' | '"' | '\'' | '(' | ')' | ','))
        .filter(|w| !w.is_empty())
        .collect();
    let alone = words.len() == 1;
    for w in &words {
        let w = w.trim_end_matches('.');
        let groups: Vec<&str> = w.split('-').collect();
        let ok = groups.len() >= 2
            && groups
                .iter()
                .all(|g| (3..=8).contains(&g.len()) && g.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()))
            && w.chars().any(|c| c.is_ascii_uppercase());
        if ok && (speaks || alone) {
            return Some(w.to_string());
        }
    }
    None
}

/// The agent asks for something typed back: a code the page gave.
pub fn asks(line: &str) -> bool {
    let l = line.to_ascii_lowercase();
    l.contains("paste")
        || l.contains("authorization code")
        || l.contains("enter the code")
        || l.contains("enter code")
        || l.contains("code here")
}

/// `line` with every text the person typed taken out: it is never shown back, kept or logged.
pub fn scrub(line: &str, typed: &[String]) -> String {
    let mut s = line.to_string();
    for t in typed {
        if t.len() >= 4 {
            s = s.replace(t.as_str(), "••••");
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terminal_shows_what_is_left_of_each_line() {
        assert_eq!(clean("\x1b[1mBold\x1b[0m text\r\n"), ["Bold text", ""]);
        assert_eq!(clean("Working 10%\rWorking 100%\n"), ["Working 100%", ""]);
        assert_eq!(clean("\x1b]8;;https://a.example/x\x07here\x1b]8;;\x07"), [" https://a.example/x here"]);
        assert_eq!(clean("a\x1b[2Kb"), ["ab"]);
        assert_eq!(clean("\x1b[?25l\x1b(Bhi"), ["hi"]);
    }

    #[test]
    fn the_link_is_a_page_anywhere_and_never_this_computers_own() {
        assert_eq!(
            link("Open https://claude.ai/oauth/authorize?code=true&x=1 to sign in."),
            Some("https://claude.ai/oauth/authorize?code=true&x=1".into())
        );
        assert_eq!(
            link("listening on https://localhost:1455/cb then https://auth.openai.com/codex/device"),
            Some("https://auth.openai.com/codex/device".into())
        );
        assert_eq!(link("http://example.com"), None);
        assert_eq!(
            link("(https://cursor.com/loginDeepControl?x=1)"),
            Some("https://cursor.com/loginDeepControl?x=1".into())
        );
    }

    #[test]
    fn a_code_is_said_as_one() {
        assert_eq!(code("Enter this one-time code: WDJB-MJHT"), Some("WDJB-MJHT".into()));
        assert_eq!(code("   ABCD-1234  "), Some("ABCD-1234".into()));
        assert_eq!(code("Released 2026-11-25"), None);
        assert_eq!(code("see claude-code-2 for more"), None);
        assert_eq!(code("1234-5678"), None);
    }

    #[test]
    fn what_is_typed_is_never_shown_back() {
        assert!(asks("Paste code here if prompted >"));
        assert!(!asks("Opening the browser"));
        assert_eq!(scrub("> abcd1234xyz", &["abcd1234xyz".into()]), "> ••••");
    }
}
