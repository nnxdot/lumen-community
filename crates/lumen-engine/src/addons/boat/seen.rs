//! Which sandbox an agent's command uses (Sam's 30: "a visual that shows if an agent is using a sandbox"), read from
//! the command line of a step as the agent ran it. Nothing here runs anything.
//!
//! A command is split as a shell would split it (quotes and `\` kept, `&&`, `||`, `;`, `|` and new lines between
//! commands), `VAR=value`, `sudo`, `env`, `time`, `nohup` and `command` in front are passed over, and `bash -c "…"` (and
//! `sh`, `zsh`) is read inside. A command whose program is `boat` (by any path) and whose subcommand is one of these is
//! a use:
//! - `boat new` starts one: its name is `--name`'s, or its id comes in what it prints (`bx_…`).
//! - `boat resume <id>`, `boat fork <id>`, `boat desktop <id>`, `boat browser <id>` open one.
//! - `boat ssh <id>`, `boat exec <id>`, `boat prompt <id>`, and `boat scp` with `<id>:<path>` run inside one. With no id
//!   (`boat exec -- npm test`), boat uses `current`, the one this shell last made: Lumen takes the thread's last.
//!
//! What it misses: a sandbox used through the SDKs, the HTTP API, `ssh` with boat's own host and port, a script that
//! calls boat inside it (`./deploy.sh`), `boat run` (it makes and deletes its own), and the old `box` command.

/// What a command does with a sandbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    New,
    Open,
    Inside,
}

/// One use of a sandbox by one boat command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub verb: Verb,
    /// As the command names it: an id, a name, `current`; `None` for a `boat new` with no `--name`.
    pub sandbox: Option<String>,
}

/// The flags of boat's commands that take a value (so the value is not read as the sandbox).
const VALUE_FLAGS: &[&str] = &[
    "--type", "--name", "--from", "--env", "-e", "--environment", "--ttl", "--org", "--api-url", "--key-file", "--provider",
    "--model", "-L", "-R", "--profile", "--timeout", "--convo", "--hours", "-p", "--port", "--effort", "--file",
    "--setup-file", "--network", "--allow", "--inbound", "--allow-from", "--visibility", "--host", "--count", "--cwd",
    "-w", "--workdir", "--user", "-u", "-i", "--identity",
];
/// Flags that may come before the subcommand, with a value.
const GLOBAL_VALUE_FLAGS: &[&str] = &["--org", "--api-url", "--key-file"];
/// What may stand in front of a program without being it.
const PREFIXES: &[&str] = &["sudo", "env", "time", "nohup", "command", "exec", "noglob"];

/// A boat sandbox id: `bx_` and eight of boat's letters.
pub fn is_id(s: &str) -> bool {
    s.len() == 11 && s.starts_with("bx_") && s[3..].bytes().all(|c| matches!(c, b'2'..=b'9' | b'a'..=b'z'))
}

/// The first sandbox id in a line of what a command printed (`{"event":"ready","id":"bx_…"}`, or a table).
pub fn id_in(line: &str) -> Option<String> {
    let b = line.as_bytes();
    let mut i = 0;
    while let Some(at) = line[i..].find("bx_") {
        let s = i + at;
        let before_ok = s == 0 || !(b[s - 1].is_ascii_alphanumeric() || b[s - 1] == b'_');
        if before_ok && let Some(c) = line.get(s..s + 11) {
            let after_ok = b.get(s + 11).is_none_or(|x| !(x.is_ascii_alphanumeric() || *x == b'_'));
            if is_id(c) && after_ok {
                return Some(c.to_string());
            }
        }
        i = s + 3;
    }
    None
}

/// Splits a command line into commands, each its words, as a POSIX shell would read the quotes.
fn commands(line: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = vec![Vec::new()];
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = line.chars().peekable();
    let end_word = |out: &mut Vec<Vec<String>>, word: &mut String, in_word: &mut bool| {
        if *in_word {
            out.last_mut().expect("one").push(std::mem::take(word));
            *in_word = false;
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_word = true;
                for x in chars.by_ref() {
                    if x == '\'' {
                        break;
                    }
                    word.push(x);
                }
            }
            '"' => {
                in_word = true;
                while let Some(x) = chars.next() {
                    match x {
                        '"' => break,
                        '\\' => {
                            if let Some(&n) = chars.peek()
                                && matches!(n, '"' | '\\' | '$' | '`')
                            {
                                word.push(n);
                                chars.next();
                            } else {
                                word.push('\\');
                            }
                        }
                        _ => word.push(x),
                    }
                }
            }
            '\\' => {
                in_word = true;
                if let Some(n) = chars.next()
                    && n != '\n'
                {
                    word.push(n);
                }
            }
            ';' | '|' | '&' | '\n' | '(' | ')' => {
                end_word(&mut out, &mut word, &mut in_word);
                if !out.last().expect("one").is_empty() {
                    out.push(Vec::new());
                }
            }
            c if c.is_whitespace() => end_word(&mut out, &mut word, &mut in_word),
            c => {
                in_word = true;
                word.push(c);
            }
        }
    }
    end_word(&mut out, &mut word, &mut in_word);
    out.retain(|c| !c.is_empty());
    out
}

fn program_is(word: &str, name: &str) -> bool {
    let base = word.rsplit(['/', '\\']).next().unwrap_or(word);
    base == name || base.strip_suffix(".exe").is_some_and(|b| b == name)
}

/// Every use of a sandbox in a step's command, in its order.
pub fn uses(command: &str) -> Vec<Use> {
    let mut out = Vec::new();
    uses_in(command, &mut out, 0);
    out
}

fn uses_in(command: &str, out: &mut Vec<Use>, depth: u8) {
    if depth > 2 || !command.contains("boat") {
        return;
    }
    for words in commands(command) {
        let mut i = 0;
        while i < words.len() && (PREFIXES.contains(&words[i].as_str()) || is_assignment(&words[i]) || (i > 0 && words[i].starts_with('-') && PREFIXES.contains(&words[i - 1].as_str()))) {
            i += 1;
        }
        let Some(prog) = words.get(i) else { continue };
        if ["bash", "sh", "zsh"].iter().any(|s| program_is(prog, s)) {
            if let Some(c) = words.iter().skip(i + 1).position(|w| w.starts_with('-') && !w.starts_with("--") && w.contains('c')) {
                if let Some(inner) = words.get(i + 2 + c) {
                    uses_in(inner, out, depth + 1);
                }
            }
            continue;
        }
        if program_is(prog, "boat")
            && let Some(u) = one(&words[i + 1..])
        {
            out.push(u);
        }
    }
}

fn is_assignment(w: &str) -> bool {
    match w.split_once('=') {
        Some((k, _)) => !k.is_empty() && k.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') && !k.as_bytes()[0].is_ascii_digit(),
        None => false,
    }
}

/// The value of `--flag v` or `--flag=v`.
fn flag(args: &[String], name: &str) -> Option<String> {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--" {
            return None;
        }
        if a == name {
            return it.next().cloned();
        }
        if let Some(v) = a.strip_prefix(name).and_then(|r| r.strip_prefix('=')) {
            return Some(v.to_string());
        }
    }
    None
}

/// The sandbox a subcommand's arguments name: an id anywhere first, else the first word that isn't a flag or a flag's
/// value (before `--`); `current` when there is none, or the word is a prompt's text rather than a name.
fn named(args: &[String]) -> String {
    if let Some(id) = args.iter().take_while(|a| *a != "--").find(|a| is_id(a)) {
        return id.clone();
    }
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--" {
            break;
        }
        if a.starts_with('-') {
            i += if VALUE_FLAGS.contains(&a.as_str()) { 2 } else { 1 };
            continue;
        }
        let name_like = a.chars().count() <= 120 && !a.contains(char::is_whitespace) && !a.contains('/');
        return if name_like { a.clone() } else { "current".to_string() };
    }
    "current".to_string()
}

/// `boat scp` names its sandbox in `<id>:<path>`.
fn scp_named(args: &[String]) -> Option<String> {
    args.iter().filter(|a| !a.starts_with('-')).find_map(|a| {
        let (r, _) = a.split_once(':')?;
        let local = r.is_empty() || r.len() == 1 || r.starts_with(['.', '/', '~']);
        (!local && r.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))).then(|| r.to_string())
    })
}

fn one(args: &[String]) -> Option<Use> {
    let mut i = 0;
    while i < args.len() && args[i].starts_with('-') {
        let a = args[i].as_str();
        i += if GLOBAL_VALUE_FLAGS.contains(&a) { 2 } else { 1 };
    }
    let sub = args.get(i)?.as_str();
    let rest = &args[i + 1..];
    let u = |verb, sandbox| Some(Use { verb, sandbox });
    match sub {
        "new" | "create" => u(Verb::New, flag(rest, "--name").filter(|n| !n.trim().is_empty())),
        "resume" | "fork" | "desktop" | "browser" => u(Verb::Open, Some(named(rest))),
        "ssh" | "exec" | "prompt" => u(Verb::Inside, Some(named(rest))),
        "scp" => u(Verb::Inside, Some(scp_named(rest).unwrap_or_else(|| "current".into()))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_use(c: &str) -> Use {
        let u = uses(c);
        assert_eq!(u.len(), 1, "{c}: {u:?}");
        u[0].clone()
    }

    #[test]
    fn the_commands_that_start_open_or_run_inside() {
        assert_eq!(one_use("boat new --type default --name import-test --json"), Use { verb: Verb::New, sandbox: Some("import-test".into()) });
        assert_eq!(one_use("boat new --name=web"), Use { verb: Verb::New, sandbox: Some("web".into()) });
        assert_eq!(one_use("boat new --type small"), Use { verb: Verb::New, sandbox: None });
        assert_eq!(one_use("boat resume bx_f7k2q9hd --type large"), Use { verb: Verb::Open, sandbox: Some("bx_f7k2q9hd".into()) });
        assert_eq!(one_use("boat desktop import-test"), Use { verb: Verb::Open, sandbox: Some("import-test".into()) });
        assert_eq!(one_use("boat ssh bx_f7k2q9hd -- docker compose up -d db"), Use { verb: Verb::Inside, sandbox: Some("bx_f7k2q9hd".into()) });
        assert_eq!(one_use("boat exec import-test --timeout 600 -- npm run import -- --all"), Use { verb: Verb::Inside, sandbox: Some("import-test".into()) });
        assert_eq!(one_use("boat prompt bx_23456789 --provider claude \"fix the tests\""), Use { verb: Verb::Inside, sandbox: Some("bx_23456789".into()) });
        assert_eq!(one_use("boat scp -r ./dist import-test:app/dist"), Use { verb: Verb::Inside, sandbox: Some("import-test".into()) });
        assert_eq!(one_use("boat scp bx_23456789:out.log ./out.log"), Use { verb: Verb::Inside, sandbox: Some("bx_23456789".into()) });
    }

    #[test]
    fn no_id_is_current() {
        assert_eq!(one_use("boat exec -- npm test").sandbox.as_deref(), Some("current"));
        assert_eq!(one_use("boat prompt --provider codex \"make the build pass\"").sandbox.as_deref(), Some("current"));
        assert_eq!(one_use("boat ssh -L 3000:localhost:3000").sandbox.as_deref(), Some("current"));
    }

    #[test]
    fn found_inside_chains_wrappers_and_shells() {
        let u = uses("cd app && BOAT_ORG=work boat --org work exec web -- make test; echo done");
        assert_eq!(u, vec![Use { verb: Verb::Inside, sandbox: Some("web".into()) }]);
        assert_eq!(one_use("/Users/dev/.local/bin/boat ssh web").sandbox.as_deref(), Some("web"));
        assert_eq!(one_use("bash -lc 'boat exec web -- npm ci'").sandbox.as_deref(), Some("web"));
        assert_eq!(one_use("sudo -E boat desktop web").verb, Verb::Open);
        assert_eq!(uses("boat new --name a && boat exec a -- ls").len(), 2);
    }

    #[test]
    fn other_commands_are_no_use() {
        for c in ["boat list --json", "boat stop web", "boat delete web --yes", "boat limits", "echo boat ssh web", "git commit -m 'boat ssh web'", "rowboat ssh web", "boat", "npm run boat", "grep -r \"boat exec\" ."] {
            assert!(uses(c).is_empty(), "{c}");
        }
    }

    #[test]
    fn an_id_in_what_boat_printed() {
        assert_eq!(id_in(r#"{"event":"ready","id":"bx_f7k2q9hd","ip":"203.0.113.10"}"#).as_deref(), Some("bx_f7k2q9hd"));
        assert_eq!(id_in("created bx_23456789 (default)").as_deref(), Some("bx_23456789"));
        assert_eq!(id_in("bx_1234 and xbx_23456789 and bx_234567890"), None);
    }
}
