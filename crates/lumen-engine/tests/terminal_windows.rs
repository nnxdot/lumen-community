//! Terminals in a thread on Windows, through the client: ConPTY with `cmd.exe` by its full path in place of the
//! person's shell (no profile read). Harmless commands only (`echo`, `cd`, `mode`, and a PowerShell that prints its
//! own process id and sleeps), in temporary folders.
#![cfg(windows)]

mod common;

use std::path::PathBuf;

use common::*;
use lumen_client::Client;
use lumen_proto::*;

static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn system32() -> PathBuf {
    std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("System32")
}

async fn harness() -> Harness {
    let cmd = system32().join("cmd.exe").to_string_lossy().into_owned();
    Harness::with(move |c| c.terminal_shell = Some(vec![cmd, "/Q".into()])).await
}

async fn open(c: &Client, tid: &str, cols: u16, rows: u16) -> Terminal {
    c.call::<TerminalOpen>(TerminalOpenParams { thread_id: tid.into(), cols, rows }).await.expect("opens").terminal
}

async fn write(c: &Client, id: &str, data: &str) {
    c.call::<TerminalWrite>(TerminalWriteParams { id: id.into(), data: data.into() }).await.expect("writes");
}

/// What a terminal showed, without its escape sequences, until `found` says it has what it needs.
async fn output_until(ev: &mut Events, id: &str, mut found: impl FnMut(&str) -> bool) -> String {
    let mut raw = String::new();
    let mut text = String::new();
    ev.until(|e| {
        if let Event::TerminalOutput(o) = e
            && o.terminal_id == id
        {
            if o.reset {
                raw.clear();
            }
            raw.push_str(&o.data);
            text = plain(&raw);
        }
        found(&text)
    })
    .await;
    text
}

/// Text without CSI and OSC sequences.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('[') => {
                for c in it.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            Some(']') => {
                for c in it.by_ref() {
                    if c == '\x07' {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The number printed right after `marker`, once it is followed by something that is not a digit.
fn number_after(text: &str, marker: &str) -> Option<u64> {
    let i = text.find(marker)? + marker.len();
    let digits: String = text[i..].chars().take_while(char::is_ascii_digit).collect();
    let more = text[i + digits.len()..].chars().next()?;
    (!digits.is_empty() && !more.is_ascii_digit()).then(|| digits.parse().ok()).flatten()
}

/// A PowerShell in the terminal that prints its process id after `marker` and sleeps.
fn sleeper(marker: &str, secs: u32) -> String {
    let ps = system32().join(r"WindowsPowerShell\v1.0\powershell.exe");
    format!("\"{}\" -NoProfile -Command \"'{marker}' + $PID; Start-Sleep {secs}\"\r", ps.display())
}

#[tokio::test]
async fn a_console_shows_its_shell_runs_commands_in_the_threads_folder_and_resizes() {
    let _one = SERIAL.lock().await;
    let mut h = harness().await;
    let (c, _, mut ev) = h.client().await;
    let repo = h.repo("proj");
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c.create_thread(create(Some(&p.id), Access::Plan, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let t = open(&c, &tid, 100, 30).await;
    assert_eq!(t.shell, "cmd");

    // ConPTY first asks where the cursor is and shows nothing until it is told: the engine answers, and the
    // question never reaches a viewer.
    let mut raw_seen = String::new();
    let shown = output_until(&mut ev, &t.id, |s| s.contains('>')).await;
    assert!(shown.contains('>'), "{shown:?}");
    write(&c, &t.id, "echo A%OS%B\r").await;
    output_until(&mut ev, &t.id, |s| s.contains("AWindows_NTB")).await;
    write(&c, &t.id, "echo D%CD%D\r").await;
    let want = format!("D{}D", repo.display());
    let text = output_until(&mut ev, &t.id, |s| s.to_lowercase().contains(&want.to_lowercase())).await;
    assert!(text.to_lowercase().contains(&want.to_lowercase()), "{text:?}");
    let a = c.call::<TerminalAttach>(IdParams { id: t.id.clone() }).await.unwrap();
    raw_seen.push_str(&a.data);
    assert!(!raw_seen.contains("\x1b[6n"), "{raw_seen:?}");

    write(&c, &t.id, "cd ..\r").await;
    write(&c, &t.id, "echo E%CD%E\r").await;
    let up = format!("E{}E", repo.parent().unwrap().display());
    output_until(&mut ev, &t.id, |s| s.to_lowercase().contains(&up.to_lowercase())).await;

    write(&c, &t.id, "mode con\r").await;
    output_until(&mut ev, &t.id, |s| s.contains("Columns:") && s.contains("100")).await;
    c.call::<TerminalResize>(TerminalResizeParams { id: t.id.clone(), cols: 72, rows: 20 }).await.unwrap();
    ev.until(
        |e| matches!(e, Event::Terminal(x) if x.terminal.id == t.id && x.terminal.cols == 72 && x.terminal.rows == 20),
    )
    .await;
    write(&c, &t.id, "cls & mode con\r").await;
    output_until(&mut ev, &t.id, |s| {
        let after = s.rsplit("mode con").next().unwrap_or("");
        after.contains("Columns:") && after.split_whitespace().any(|w| w == "72")
    })
    .await;
    h.shutdown().await;
}

#[tokio::test]
async fn closing_deleting_the_thread_or_stopping_the_engine_ends_the_shell_and_what_it_started() {
    let _one = SERIAL.lock().await;
    let mut h = harness().await;
    let (c, _, mut ev) = h.client().await;
    let a = c.create_thread(create(None, Access::Plan, "one")).await.unwrap();
    let b = c.create_thread(create(None, Access::Plan, "two")).await.unwrap();
    let d = c.create_thread(create(None, Access::Plan, "three")).await.unwrap();
    c.open_thread(&a).await.unwrap();

    let mut pids = vec![];
    let mut terms = vec![];
    for (tid, marker) in [(&a, "PA"), (&b, "PB"), (&d, "PD")] {
        let t = open(&c, tid, 80, 24).await;
        output_until(&mut ev, &t.id, |s| s.contains('>')).await;
        write(&c, &t.id, &sleeper(marker, 1000)).await;
        let mut pid = None;
        // The marker after the quote in the echoed command line is followed by "' + $PID", never digits.
        output_until(&mut ev, &t.id, |s| {
            pid = s.match_indices(marker).find_map(|(i, _)| number_after(&s[i..], marker));
            pid.is_some()
        })
        .await;
        pids.push(pid.unwrap());
        terms.push(t);
    }
    assert!(pids.iter().all(|p| alive(*p)), "{pids:?}");

    // terminal.close
    c.call::<TerminalClose>(IdParams { id: terms[0].id.clone() }).await.unwrap();
    ev.until(|e| matches!(e, Event::TerminalGone(g) if g.id == terms[0].id)).await;
    until_gone(&pids[..1]).await;
    assert!(alive(pids[1]) && alive(pids[2]));

    // thread.delete
    c.call::<ThreadDelete>(IdParams { id: b.clone() }).await.unwrap();
    until_gone(&pids[1..2]).await;
    assert!(alive(pids[2]));
    assert!(c.call::<TerminalAttach>(IdParams { id: terms[1].id.clone() }).await.is_err());

    // The engine stops.
    h.shutdown().await;
    until_gone(&pids[2..]).await;
}

#[tokio::test]
async fn ctrl_c_stops_a_command_even_when_the_engine_was_started_ignoring_it() {
    let _one = SERIAL.lock().await;
    // As a start in a new process group leaves it: Ctrl+C ignored, and passed on to every program started after.
    // SAFETY: no handler is passed; this only sets the process's flag.
    unsafe {
        windows_sys::Win32::System::Console::SetConsoleCtrlHandler(None, 1);
    }
    let mut h = harness().await;
    let (c, _, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let t = open(&c, &tid, 100, 30).await;
    output_until(&mut ev, &t.id, |s| s.contains('>')).await;
    write(&c, &t.id, "ping -t 127.0.0.1\r").await;
    output_until(&mut ev, &t.id, |s| s.matches("127.0.0.1: bytes=").count() >= 2).await;
    write(&c, &t.id, "\x03").await;
    // Typed while ping runs, this line would wait; it runs only once ping has stopped.
    write(&c, &t.id, "echo A%OS%B\r").await;
    output_until(&mut ev, &t.id, |s| s.contains("AWindows_NTB")).await;
    h.shutdown().await;
}
