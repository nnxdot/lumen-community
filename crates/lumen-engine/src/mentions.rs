//! PROTOCOL-2.md, "Mentioning a thread": a message may name another thread of this computer as
//! `@[its title](lumen:thread/<id>)`. The message is kept as written (the apps draw the mention as a chip that opens the
//! thread); the agent reads `@its title` where the mention was, and under the message what that thread carries: its
//! title, project and branch, its last answer and how many files it changed. At most [`MAX_THREADS`] threads, each at
//! most [`MAX_CHARS`] characters; a bot's thread, the thread itself and a thread this computer does not hold carry a
//! line saying so and nothing of it.

use crate::Engine;

/// Threads one message carries, at most; the rest stay as words.
pub const MAX_THREADS: usize = 5;
/// Characters of one thread's block, at most: an answer longer than fits is cut, with a note.
pub const MAX_CHARS: usize = 12_000;
/// A title, project or branch in a block's first line, at most.
const NAME_CHARS: usize = 300;

const OPEN: &str = "@[";
const LINK: &str = "](lumen:thread/";

/// One mention as written: its whole text, the title shown and the thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    pub start: usize,
    pub end: usize,
    pub title: String,
    pub thread_id: String,
}

/// The mentions in a message, in order. A title may hold any character but `]` and a line break; an id is letters,
/// digits, `-` and `_`.
pub fn find(text: &str) -> Vec<Mention> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = text[from..].find(OPEN) {
        let start = from + i;
        let after = start + OPEN.len();
        from = after;
        let Some(close) = text[after..].find(']') else { break };
        let title = &text[after..after + close];
        if title.is_empty() || title.contains('\n') || !text[after + close..].starts_with(LINK) {
            continue;
        }
        let id_at = after + close + LINK.len();
        let id_len = text[id_at..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(text.len() - id_at);
        if id_len == 0 || !text[id_at + id_len..].starts_with(')') {
            continue;
        }
        let end = id_at + id_len + 1;
        out.push(Mention { start, end, title: title.to_string(), thread_id: text[id_at..id_at + id_len].to_string() });
        from = end;
    }
    out
}

/// The message as the agent reads its words: each mention as `@its title`.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for m in find(text) {
        out.push_str(&text[at..m.start]);
        out.push('@');
        out.push_str(&m.title);
        at = m.end;
    }
    out.push_str(&text[at..]);
    out
}

/// What one mentioned thread carries, as the agent reads it.
#[derive(Debug, Clone, Default)]
pub struct Carried {
    pub title: String,
    pub project: Option<String>,
    pub branch: Option<String>,
    pub answer: Option<String>,
    pub files: u32,
    /// Why nothing of it is carried.
    pub unavailable: Option<&'static str>,
}

fn cut(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut t: String = s.chars().take(max.saturating_sub(1)).collect();
    t.push('…');
    t
}

/// The block for one thread: never more than [`MAX_CHARS`] characters.
pub fn block(c: &Carried) -> String {
    let mut head = format!("Context from another Lumen thread, \u{201c}{}\u{201d}", cut(&c.title, NAME_CHARS));
    if let Some(p) = &c.project {
        head.push_str(&format!(", in project \u{201c}{}\u{201d}", cut(p, NAME_CHARS)));
    }
    if let Some(b) = &c.branch {
        head.push_str(&format!(", on branch {}", cut(b, NAME_CHARS)));
    }
    head.push('.');
    if let Some(why) = c.unavailable {
        return format!("{head}\n{why}");
    }
    let files = match c.files {
        0 => String::new(),
        1 => "\nIt changed 1 file.".to_string(),
        n => format!("\nIt changed {n} files."),
    };
    let Some(answer) = c.answer.as_deref().map(str::trim).filter(|a| !a.is_empty()) else {
        return format!("{head}\nIt has no answer yet.{files}");
    };
    let intro = "\nIts last answer:\n";
    let note = "\n[The rest of the answer is left out.]";
    let room = MAX_CHARS.saturating_sub(head.chars().count() + intro.chars().count() + files.chars().count());
    let body = if answer.chars().count() <= room {
        answer.to_string()
    } else {
        let mut t: String = answer.chars().take(room.saturating_sub(note.chars().count())).collect();
        t.push_str(note);
        t
    };
    format!("{head}{intro}{body}{files}")
}

impl Engine {
    /// The message as its agent reads it (`text` as the person wrote it in thread `here`): the mentions as words,
    /// then what each mentioned thread carries. A message without mentions is returned as it is.
    pub(crate) async fn with_mentions(&self, here: &str, text: &str) -> String {
        let found = find(text);
        if found.is_empty() {
            return text.to_string();
        }
        let mut seen: Vec<String> = Vec::new();
        let mut blocks = Vec::new();
        for m in found {
            if seen.contains(&m.thread_id) || seen.len() >= MAX_THREADS {
                continue;
            }
            seen.push(m.thread_id.clone());
            let mut c = {
                let st = self.lock();
                match st.threads.get(&m.thread_id) {
                    None => Carried {
                        title: m.title.clone(),
                        unavailable: Some("It is not on this computer."),
                        ..Default::default()
                    },
                    Some(_) if st.bots.is_bot_thread(&m.thread_id) => Carried {
                        title: m.title.clone(),
                        unavailable: Some("It is a bot's chat, which is not carried."),
                        ..Default::default()
                    },
                    Some(t) => {
                        let s = &t.rec.shell;
                        Carried {
                            title: if s.title.trim().is_empty() { m.title.clone() } else { s.title.clone() },
                            project: s.project_id.as_ref().and_then(|p| st.projects.get(p)).map(|p| p.name.clone()),
                            branch: s.worktree.as_ref().map(|w| w.branch.clone()).or_else(|| s.branch.clone()),
                            files: s.change.as_ref().map_or(0, |c| c.files),
                            unavailable: (m.thread_id == here).then_some("It is this thread."),
                            ..Default::default()
                        }
                    }
                }
            };
            if c.unavailable.is_none() {
                c.answer = self.store.last_answer(&m.thread_id).await.ok().flatten();
            }
            blocks.push(block(&c));
        }
        format!("{}\n\n{}", plain(text), blocks.join("\n\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_mentions_and_leaves_the_rest() {
        let t = "See @[Fix relay retry](lumen:thread/t-ab_1) and @[x](lumen:thread/) and @[y]( and @[Two](lumen:thread/t-2).";
        let f = find(t);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].title, "Fix relay retry");
        assert_eq!(f[0].thread_id, "t-ab_1");
        assert_eq!(f[1].thread_id, "t-2");
        assert_eq!(plain(t), "See @Fix relay retry and @[x](lumen:thread/) and @[y]( and @Two.");
        assert_eq!(plain("no mention"), "no mention");
        assert!(find("@[a\nb](lumen:thread/t-1)").is_empty());
    }

    #[test]
    fn a_block_is_bounded() {
        let long = "word ".repeat(5_000);
        let b = block(&Carried { title: "T".into(), answer: Some(long), files: 3, ..Default::default() });
        assert!(b.chars().count() <= MAX_CHARS, "{}", b.chars().count());
        assert!(b.contains("[The rest of the answer is left out.]"));
        assert!(b.ends_with("It changed 3 files."));
        let none = block(&Carried { title: "T".into(), project: Some("relay".into()), ..Default::default() });
        assert_eq!(
            none,
            "Context from another Lumen thread, \u{201c}T\u{201d}, in project \u{201c}relay\u{201d}.\nIt has no answer yet."
        );
    }
}
