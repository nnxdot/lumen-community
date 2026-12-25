//! Every sentence the shell itself shows: notifications, the tray's menu, the window's title and the messages it
//! raises. Plain words, whole sentences (UI-RULES.md section 12). The UI's own words are in `src/lib/words*.ts`.

#![cfg_attr(mobile, allow(dead_code))]

use lumen_proto::{Alert, AlertKind, RequestTool};

pub const APP: &str = "Lumen Next";

/// A thread's title, or the words for one without.
pub fn title(t: &str) -> String {
    let t = t.trim();
    if t.is_empty() { "Untitled thread".into() } else { t.to_string() }
}

/// A notice for one alert: its title and its body. The body names the thread, then gives the whole command, path,
/// question or failing line.
pub fn notice(a: &Alert, agent: &str) -> (String, String) {
    let thread = title(&a.title);
    // ADDONS.md §1.4: an add-on's request is never said to be the agent's.
    let by = a.addon.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(|n| format!("The add-on {n}"));
    let agent = by.as_deref().unwrap_or(agent);
    let head = match a.kind {
        AlertKind::Request => match a.tool.unwrap_or(RequestTool::Other) {
            RequestTool::Run => format!("{agent} wants to run a command"),
            RequestTool::Edit => format!("{agent} wants to edit a file"),
            RequestTool::Write => format!("{agent} wants to write a file"),
            RequestTool::Read => format!("{agent} wants to read a file"),
            RequestTool::Fetch => format!("{agent} wants to open a web address"),
            _ => match a.detail.as_deref() {
                Some(tool) if !tool.is_empty() => format!("{agent} wants to use {tool}"),
                _ => format!("{agent} is waiting for you"),
            },
        },
        AlertKind::Question => format!("{agent} has a question"),
        AlertKind::Failure => format!("{agent} failed"),
        AlertKind::Review => match a.files {
            Some(1) => format!("{agent} changed a file for you to review"),
            Some(n) if n > 1 => format!("{agent} changed {n} files for you to review"),
            _ => format!("{agent} has changes for you to review"),
        },
        AlertKind::Finished => format!("{agent} replied"),
        AlertKind::Limit => match a.pct {
            Some(p) => format!("{agent} has used {p}% of its limit"),
            None => format!("{agent} is near its limit"),
        },
        // TOOLS.md: an agent's `notify_user`; its words are the body.
        AlertKind::Note => format!("{agent} has a note for you"),
        AlertKind::Unknown => format!("{agent} needs you"),
    };
    // BOTS.md: a bot that watches says it, by its name.
    let head = match a.bot_name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
        Some(bot) => format!("{bot}: {head}"),
        None => head,
    };
    let what = match a.kind {
        AlertKind::Request => a.command.clone().or_else(|| a.path.clone()).or_else(|| a.url.clone()),
        AlertKind::Failure => match (&a.detail, a.exit_code) {
            (Some(d), Some(c)) => Some(format!("{d}\nExit code {c}.")),
            (Some(d), None) => Some(d.clone()),
            (None, Some(c)) => Some(format!("It stopped with exit code {c}.")),
            (None, None) => None,
        },
        _ => a.detail.clone(),
    };
    // A finished or reviewed turn leads with what the agent said at its end, so the collapsed notice is the answer;
    // the thread's title (made from the person's first message) comes second (Sam, 2026-12-04).
    let answer_first = matches!(a.kind, AlertKind::Finished | AlertKind::Review | AlertKind::Note);
    let body = match what {
        Some(w) if !w.trim().is_empty() && answer_first => format!("{w}\n{thread}"),
        Some(w) if !w.trim().is_empty() => format!("{thread}\n{w}"),
        _ => thread,
    };
    (head, body)
}

/// One notice for several alerts at once.
pub fn grouped(titles: &[String]) -> (String, String) {
    let head = format!("{} threads need you", titles.len());
    let mut body: Vec<String> = titles.iter().take(4).map(|t| title(t)).collect();
    if titles.len() > 4 {
        body.push(format!("and {} more", titles.len() - 4));
    }
    (head, body.join("\n"))
}

/// A notice as a locked phone's screen shows it: what kind of thing waits, with no thread's title, no command, path,
/// address, question or failing line, and no agent's or bot's name. The detail is shown only once it is unlocked.
pub fn notice_locked(a: &Alert) -> (String, String) {
    let body = match a.kind {
        AlertKind::Request => "An agent is waiting for you to allow something.",
        AlertKind::Question => "An agent has a question for you.",
        AlertKind::Failure => "A thread stopped with a problem.",
        AlertKind::Review => "Changes are ready for you to review.",
        AlertKind::Finished => "A thread has a reply.",
        AlertKind::Limit => "An agent is near its limit.",
        AlertKind::Note => "An agent has a note for you.",
        AlertKind::Unknown => "A thread needs you.",
    };
    (APP.into(), format!("{body} Unlock to see it."))
}

/// [`grouped`] as a locked phone's screen shows it: how many, and nothing of what.
pub fn grouped_locked(n: usize) -> (String, String) {
    (APP.into(), format!("{n} threads need you. Unlock to see them."))
}

pub const ALLOW_ONCE: &str = "Allow once";
pub const DENY: &str = "Deny";

// The tray's menu.
pub const NEEDS_YOU: &str = "Needs you";
pub const NOTHING_NEEDS_YOU: &str = "Nothing needs you";
pub const OPEN: &str = "Open Lumen Next";
pub const PAUSE: &str = "Pause notifications";
pub const QUIT: &str = "Quit Lumen Next";

pub fn and_more(n: usize) -> String {
    format!("and {n} more in the Inbox")
}

/// "No agents are working", "1 agent is working", "3 agents are working".
pub fn working(n: usize) -> String {
    match n {
        0 => "No agents are working".into(),
        1 => "1 agent is working".into(),
        n => format!("{n} agents are working"),
    }
}

/// The tray's tooltip.
pub fn tooltip(needs: usize, at_work: usize) -> String {
    match (needs, at_work) {
        (0, 0) => APP.into(),
        (0, w) => format!("{APP}: {}", working(w).to_lowercase()),
        (1, _) => format!("{APP}: 1 thread needs you"),
        (n, _) => format!("{APP}: {n} threads need you"),
    }
}

/// The window's title, with the count that needs you.
pub fn window_title(needs: usize) -> String {
    if needs == 0 { APP.into() } else { format!("{APP} ({needs})") }
}

// The first time the window is closed and Lumen Next keeps running.
pub fn still_running_title() -> &'static str {
    "Lumen Next is still running"
}

#[cfg_attr(target_os = "linux", allow(dead_code))]
pub fn still_running(mac: bool) -> String {
    let place = if mac { "menu bar" } else { "tray, by the clock" };
    format!(
        "Your agents keep working with the window closed, and Lumen Next tells you when one needs you. Open it again \
         or quit it from its icon in the {place}. To quit when the window closes instead, change it in Settings."
    )
}

/// On Linux: the icon is in the panel where the desktop shows tray icons; where it shows none (a plain GNOME), there
/// is no icon, and the way back is the app itself.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn still_running_linux(tray: bool) -> String {
    if tray {
        "Your agents keep working with the window closed, and Lumen Next tells you when one needs you. Open it again \
         or quit it from its icon in the panel. To quit when the window closes instead, change it in Settings."
            .into()
    } else {
        "Your agents keep working with the window closed, and Lumen Next tells you when one needs you. This desktop \
         shows no tray icons, so open Lumen Next again from your apps to come back or to quit. To quit when the \
         window closes instead, change it in Settings."
            .into()
    }
}

pub const GOT_IT: &str = "OK";

// Quit while agents work.
pub fn quit_title(n: usize) -> String {
    if n == 1 { "An agent is working".into() } else { format!("{n} agents are working") }
}

pub fn quit_body(n: usize) -> String {
    if n == 1 {
        "Quitting Lumen Next stops it. What it has done so far is kept.".into()
    } else {
        "Quitting Lumen Next stops them. What they have done so far is kept.".into()
    }
}

pub const QUIT_ANYWAY: &str = "Quit";
pub const CANCEL: &str = "Cancel";

#[cfg(test)]
mod tests {
    use super::*;

    fn alert(kind: AlertKind) -> Alert {
        Alert {
            id: "al-1".into(),
            thread_id: "t-1".into(),
            kind,
            at: 0,
            title: "Fix the upload".into(),
            agent_id: "claude".into(),
            project_id: None,
            pending_id: None,
            tool: None,
            command: None,
            cwd: None,
            path: None,
            url: None,
            detail: None,
            exit_code: None,
            files: None,
            bot_id: None,
            bot_name: None,
            pct: None,
            addon: None,
        }
    }

    #[test]
    fn a_request_says_the_whole_command() {
        let long = format!("npm run build -- {}", "x".repeat(3000));
        let a = Alert { tool: Some(RequestTool::Run), command: Some(long.clone()), ..alert(AlertKind::Request) };
        let (t, b) = notice(&a, "Claude Code");
        assert_eq!(t, "Claude Code wants to run a command");
        assert_eq!(b, format!("Fix the upload\n{long}"));
    }

    #[test]
    fn each_kind_reads_plainly() {
        let q = Alert { detail: Some("Which one?".into()), title: "".into(), ..alert(AlertKind::Question) };
        assert_eq!(notice(&q, "Codex"), ("Codex has a question".into(), "Untitled thread\nWhich one?".into()));
        let f = Alert { detail: Some("Error: no vite".into()), exit_code: Some(1), ..alert(AlertKind::Failure) };
        assert_eq!(notice(&f, "Codex").1, "Fix the upload\nError: no vite\nExit code 1.");
        let r = Alert { files: Some(3), ..alert(AlertKind::Review) };
        assert_eq!(notice(&r, "Demo agent").0, "Demo agent changed 3 files for you to review");
        // a finished turn leads with what the agent said, the thread's title second (Sam, 2026-12-04)
        let r = Alert { files: Some(45), detail: Some("It is feasible.".into()), ..alert(AlertKind::Review) };
        assert_eq!(notice(&r, "Claude Code").1, "It is feasible.\nFix the upload");
        let d = Alert { detail: Some("The tests pass.".into()), ..alert(AlertKind::Finished) };
        assert_eq!(notice(&d, "Codex").1, "The tests pass.\nFix the upload");
        // Round 28 (Sam's 123): a turn that ended is "replied", never taken for Done.
        assert_eq!(notice(&d, "Codex").0, "Codex replied");
        let other =
            Alert { tool: Some(RequestTool::Other), detail: Some("mcp.search".into()), ..alert(AlertKind::Request) };
        assert_eq!(notice(&other, "Claude Code").0, "Claude Code wants to use mcp.search");
    }

    /// Polish: a locked phone shows no thread's title, no command and no name, whatever the alert carries.
    #[test]
    fn a_locked_screen_shows_nothing_of_the_thread() {
        let secret = "Fix the upload";
        for kind in [
            AlertKind::Request,
            AlertKind::Question,
            AlertKind::Failure,
            AlertKind::Review,
            AlertKind::Finished,
            AlertKind::Limit,
            AlertKind::Unknown,
        ] {
            let a = Alert {
                tool: Some(RequestTool::Run),
                command: Some("rm -rf ~/secret-project".into()),
                path: Some("src/secret.rs".into()),
                url: Some("https://secret.example".into()),
                detail: Some("Which secret?".into()),
                bot_name: Some("Lumi".into()),
                ..alert(kind)
            };
            let (t, b) = notice_locked(&a);
            for w in [secret, "secret", "Lumi", "Claude", "claude"] {
                assert!(!t.contains(w) && !b.contains(w), "{kind:?}: {t} / {b}");
            }
            assert_eq!(t, APP);
            assert!(b.ends_with("Unlock to see it."), "{b}");
        }
        let (t, b) = grouped_locked(3);
        assert_eq!((t.as_str(), b.as_str()), (APP, "3 threads need you. Unlock to see them."));
    }

    #[test]
    fn counts() {
        assert_eq!(working(0), "No agents are working");
        assert_eq!(working(1), "1 agent is working");
        assert_eq!(working(4), "4 agents are working");
        assert_eq!(window_title(0), "Lumen Next");
        assert_eq!(window_title(3), "Lumen Next (3)");
        let titles: Vec<String> = (1..=6).map(|i| format!("T{i}")).collect();
        assert_eq!(grouped(&titles), ("6 threads need you".into(), "T1\nT2\nT3\nT4\nand 2 more".into()));
    }
}
