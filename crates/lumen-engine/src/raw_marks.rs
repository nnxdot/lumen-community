//! Round 29 (Sam's 142): a model's own raw markers in the words of its reply. An OpenCode reply on MiniMax showed
//! "…properly.</mm:think>That output contains…" and ended "]<]minimax[>[<tool_call>": the end of the model's thinking and
//! the start of a tool call, which its provider should have turned into a thought and a tool call before the agent saw
//! them. Every agent's words pass `RunSink::text` (run.rs), and each piece of them (the words after the last step) is
//! looked at here when it is flushed:
//!
//! - text before a closing think marker (`</think>`, `</xx:think>`) at the start of a piece goes to the reply's
//!   thinking (`think_lead`);
//! - a raw tool-call marker at the end of a piece (`<tool_call>`, `<minimax:tool_call>`, `<|tool_calls_section_begin|>`,
//!   `]<]minimax[>` and the forms these models use) is dropped when the piece ends (`tool_tail`).
//!
//! Kept narrow: a reply that talks about such tags (in code, in quotes, or in the middle of a sentence) keeps them.

/// The thinking before a closing think marker at the start of a piece, and where the reply's own words begin after
/// it (past the marker and the blank space that follows it). `None` where the piece doesn't start so.
pub(crate) fn think_lead(piece: &str) -> Option<(String, usize)> {
    let (at, len) = first_close(piece)?;
    let before = &piece[..at];
    // Words about a tag keep it: in code, in quotes, or written apart from what comes before ("writes </think> when").
    if before.trim().is_empty() || before.contains('`') {
        return None;
    }
    let prev = before.chars().next_back()?;
    if prev == ' ' || prev == '\t' || matches!(prev, '"' | '\'' | '“' | '‘' | '(' | '[' | '<') {
        return None;
    }
    if piece[at + len..].starts_with(['"', '\'', '”', '’', '`', ')']) {
        return None;
    }
    // Its opening marker, where the model wrote one, is at the very start; one anywhere else is a pair in the words.
    let mut thought = before.trim_start();
    if let Some(n) = open_at_start(thought) {
        thought = &thought[n..];
    }
    if find_open(thought).is_some() {
        return None;
    }
    let thought = thought.trim();
    if thought.is_empty() {
        return None;
    }
    let rest = at + len;
    let ws = piece[rest..].len() - piece[rest..].trim_start().len();
    Some((thought.to_string(), rest + ws))
}

/// How much of a piece to keep when it ends with a raw tool-call marker (the words before it, without the blank space
/// between); `None` where it doesn't end with one.
pub(crate) fn tool_tail(piece: &str) -> Option<usize> {
    // Inside an open code block the words are code.
    if piece.matches("```").count() % 2 == 1 {
        return None;
    }
    let mut end = piece.trim_end().len();
    let mut start = None;
    loop {
        let t = &piece[..end];
        let n = tool_marker_len(t).or_else(|| group_len(t)).or_else(|| (start.is_some() && t.ends_with('[')).then_some(1));
        let Some(n) = n else { break };
        start = Some(end - n);
        end = piece[..end - n].trim_end().len();
    }
    let start = start?;
    // A marker written in code or quotes is words, and so is one set apart by a space at the end of a sentence ("the
    // tag is <tool_call>"): a raw one comes straight after the words or on a line of its own.
    if piece[..end].ends_with(['`', '"', '\'']) || piece[..start].ends_with([' ', '\t']) {
        return None;
    }
    Some(end)
}

/// A closing think marker: `</think>`, or with a model's own prefix (`</mm:think>`). Its byte place and length.
fn first_close(s: &str) -> Option<(usize, usize)> {
    let mut from = 0;
    while let Some(i) = s[from..].find("</") {
        let at = from + i;
        if let Some(len) = think_tag(&s[at + 2..]) {
            return Some((at, len + 2));
        }
        from = at + 2;
    }
    None
}

/// An opening think marker at the start (`<think>`, `<mm:think>`): its length.
fn open_at_start(s: &str) -> Option<usize> {
    s.strip_prefix('<').and_then(|r| think_tag(r)).map(|n| n + 1)
}

fn find_open(s: &str) -> Option<usize> {
    s.match_indices('<').find(|(i, _)| think_tag(&s[i + 1..]).is_some()).map(|(i, _)| i)
}

/// `think>` or `prefix:think>` (the prefix 1 to 16 letters, digits, `_` or `-`), ASCII case aside: its length.
fn think_tag(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && i < 17 && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'-') {
        i += 1;
    }
    let start = if i < b.len() && b[i] == b':' && (1..=16).contains(&i) { i + 1 } else { 0 };
    let rest = &s[start..];
    (rest.len() >= 6 && rest[..6].eq_ignore_ascii_case("think>")).then_some(start + 6)
}

/// A raw tool-call marker at the very end: `<tool_call>`, `<tool_calls>`, `<function_calls>`, `<minimax:tool_call>`,
/// `<|tool_call_begin|>`, `<|tool_calls_section_begin|>`, DeepSeek's `<｜tool▁calls▁begin｜>`. Its length.
fn tool_marker_len(t: &str) -> Option<usize> {
    if !t.ends_with('>') {
        return None;
    }
    let lt = t.rfind('<')?;
    let inner = &t[lt + 1..t.len() - 1];
    if inner.is_empty() || inner.chars().count() > 48 {
        return None;
    }
    let ok = inner.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '-' | '|' | '▁' | '｜'));
    let low = inner.to_ascii_lowercase().replace('▁', "_");
    let named = ["tool_call", "tool_calls", "function_call", "function_calls"].iter().any(|n| low.contains(n));
    (ok && named && !low.starts_with('/')).then_some(t.len() - lt)
}

/// MiniMax's `]<]minimax[>` (a name between `]<]` and `[>`) at the very end: its length.
fn group_len(t: &str) -> Option<usize> {
    let body = t.strip_suffix("[>")?;
    let open = body.rfind("]<]")?;
    let name = &body[open + 3..];
    (!name.is_empty() && name.len() <= 24 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b':'))
        .then_some(t.len() - open)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Her picture's words, as OpenCode on MiniMax M3.1 Flash gave them.
    const HERS: &str = "Let me investigate properly.</mm:think>That output contains strings like `activepart=0` and `boot.root_rw=y` — I need to verify where those came from. Let me check the file and search the FIP directly.]<]minimax[>[<tool_call>";

    fn clean(piece: &str) -> (Option<String>, String) {
        let (thought, rest) = match think_lead(piece) {
            Some((t, at)) => (Some(t), &piece[at..]),
            None => (None, piece),
        };
        let keep = tool_tail(rest).unwrap_or(rest.len());
        (thought, rest[..keep].to_string())
    }

    #[test]
    fn her_reply_is_a_thought_then_its_words_without_the_marker() {
        let (thought, words) = clean(HERS);
        assert_eq!(thought.as_deref(), Some("Let me investigate properly."));
        assert!(words.starts_with("That output contains strings like `activepart=0`"), "{words}");
        assert!(words.ends_with("search the FIP directly."), "{words}");
    }

    #[test]
    fn the_forms_these_models_use() {
        let p = "<think>Plan it first.</think>\n\nDone.";
        let (thought, at) = think_lead(p).unwrap();
        assert_eq!((thought.as_str(), &p[at..]), ("Plan it first.", "Done."));
        assert_eq!(think_lead("Look at it.\n</think>\nHere it is.").map(|x| x.0), Some("Look at it.".into()));
        assert_eq!(think_lead("Check.</THINK>Yes.").map(|x| x.0), Some("Check.".into()));
        for (piece, kept) in [
            ("Checking now.<tool_call>", "Checking now."),
            ("Checking now.<minimax:tool_call>", "Checking now."),
            ("Reading it.\n<|tool_calls_section_begin|>", "Reading it."),
            ("Reading it.<｜tool▁calls▁begin｜>", "Reading it."),
            ("Done.]<]minimax[>", "Done."),
            ("Done.]<]minimax[>[<tool_call>\n", "Done."),
            ("Next:\n<function_calls>", "Next:"),
        ] {
            assert_eq!(tool_tail(piece).map(|n| &piece[..n]), Some(kept), "{piece}");
        }
    }

    #[test]
    fn words_about_the_tags_keep_them() {
        for piece in [
            "Models such as DeepSeek write </think> when they stop thinking.",
            "Use `</think>` to close it.",
            "The tag \"</think>\" ends a thought.",
            "It ends at (</think>) here.",
            "</think> starts this line.",
            "First <think>a</think> then more.",
            "Nothing to see here.",
        ] {
            assert_eq!(think_lead(piece), None, "{piece}");
        }
        for piece in [
            "Write <tool_call> in the prompt to call a tool.",
            "The tag you want is <tool_call>",
            "The marker is `<tool_call>`",
            "Here is the tag:\n```\n<tool_call>",
            "The tag is \"<tool_call>\"",
            "Closing it: </tool_call>",
            "A plain <b>",
            "x[>",
        ] {
            assert_eq!(tool_tail(piece), None, "{piece}");
        }
    }
}
