//! Terminals in a thread, through the client: harmless commands only (`echo`, `printf`, `stty`, `seq`, `sleep`), in
//! temporary folders, with a plain `sh` (no profile read) in place of the person's shell.
#![cfg(unix)]

mod common;

use std::time::{Duration, Instant};

use common::*;
use lumen_client::{Client, Error};
use lumen_proto::*;

/// One test at a time in this file, so the CPU and timing measures see only their own terminal.
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn harness() -> Harness {
    Harness::with(|c| c.terminal_shell = Some(vec!["/bin/sh".into()])).await
}

async fn open(c: &Client, tid: &str, cols: u16, rows: u16) -> Terminal {
    c.call::<TerminalOpen>(TerminalOpenParams { thread_id: tid.into(), cols, rows }).await.expect("opens").terminal
}

async fn write(c: &Client, id: &str, data: &str) {
    c.call::<TerminalWrite>(TerminalWriteParams { id: id.into(), data: data.into() }).await.expect("writes");
}

/// Output of one terminal until `needle` is in it (what came before included); panics after 20 s.
async fn output_until(ev: &mut Events, id: &str, needle: &str) -> (String, Vec<TerminalOutputEvent>) {
    let mut text = String::new();
    let mut seen = vec![];
    ev.until(|e| {
        if let Event::TerminalOutput(o) = e
            && o.terminal_id == id
        {
            if o.reset {
                text.clear();
            }
            text.push_str(&o.data);
            seen.push(o.clone());
        }
        text.contains(needle)
    })
    .await;
    (text, seen)
}

/// The pid a command prints on a line of its own after a marker: `printf 'PID%s\n' $!` gives "PID1234". The line may
/// begin with the shell's prompt ("$ PID1234"): a command typed before the shell drew its first prompt is echoed by
/// the terminal first, and the prompt comes after it (Ubuntu's /bin/sh, dash, starts slower than the test types).
async fn pid_line(ev: &mut Events, id: &str, marker: &str) -> u64 {
    let mut text = String::new();
    let mut pid = None;
    ev.until(|e| {
        if let Event::TerminalOutput(o) = e
            && o.terminal_id == id
        {
            text.push_str(&o.data);
            // Only where the marker begins a line or follows the prompt's space, never in the command's own echo
            // (`'PID%s`).
            for (i, _) in text.match_indices(marker) {
                if !(text[..i].ends_with('\n') || text[..i].ends_with("$ ") || text[..i].ends_with("# ")) {
                    continue;
                }
                let rest = &text[i + marker.len()..];
                let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                if !digits.is_empty() && rest[digits.len()..].starts_with('\r') {
                    pid = digits.parse().ok();
                    break;
                }
            }
        }
        pid.is_some()
    })
    .await;
    pid.unwrap()
}

#[tokio::test]
async fn a_terminal_runs_in_the_threads_folder_echoes_resizes_and_keeps_its_output() {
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

    let t = open(&c, &tid, 100, 40).await;
    assert_eq!(t.thread_id, tid);
    assert_eq!(t.shell, "sh");
    assert_eq!((t.cols, t.rows), (100, 40));
    assert_eq!(std::fs::canonicalize(&t.cwd).unwrap(), std::fs::canonicalize(&repo).unwrap());
    assert!(t.exit.is_none());

    // The command's output, not its echo: the echo of the line reads A%sB.
    write(&c, &t.id, "printf 'A%sB\\n' echoed\r").await;
    let (text, _) = output_until(&mut ev, &t.id, "AechoedB").await;
    assert!(text.contains("AechoedB\r\n"), "{text:?}");

    // Where it runs, as the shell sees it.
    write(&c, &t.id, "printf 'D%sD\\n' \"$(pwd -P)\"\r").await;
    let want = format!("D{}D", std::fs::canonicalize(&repo).unwrap().display());
    output_until(&mut ev, &t.id, &want).await;

    // Its size, then a resize that the shell sees and the thread's connections are told of.
    write(&c, &t.id, "printf 'S%sS\\n' \"$(stty size)\"\r").await;
    output_until(&mut ev, &t.id, "S40 100S").await;
    c.call::<TerminalResize>(TerminalResizeParams { id: t.id.clone(), cols: 72, rows: 20 }).await.unwrap();
    ev.until(
        |e| matches!(e, Event::Terminal(x) if x.terminal.id == t.id && x.terminal.cols == 72 && x.terminal.rows == 20),
    )
    .await;
    write(&c, &t.id, "printf 'S%sS\\n' \"$(stty size)\"\r").await;
    output_until(&mut ev, &t.id, "S20 72S").await;
    let bad = c.call::<TerminalResize>(TerminalResizeParams { id: t.id.clone(), cols: 0, rows: 20 }).await;
    assert!(matches!(bad, Err(Error::Api { code: ErrorCode::BadRequest, .. })));

    // A second client attaches later and is given what was kept, then the output from there on.
    let (c2, _, mut ev2) = h.client().await;
    let a = c2.call::<TerminalAttach>(IdParams { id: t.id.clone() }).await.unwrap();
    assert!(a.data.contains("AechoedB"), "{:?}", a.data);
    assert!(a.data.contains("S20 72S"));
    assert_eq!(a.offset as usize, a.data.len(), "nothing was cut yet");
    write(&c2, &t.id, "printf 'B%sB\\n' second\r").await;
    let (_, seen) = output_until(&mut ev2, &t.id, "BsecondB").await;
    assert!(seen[0].offset > a.offset, "the events carry on after the kept output");
    output_until(&mut ev, &t.id, "BsecondB").await;

    // Listed for the thread, and gone when closed.
    let list = c.call::<TerminalList>(ThreadIdParams { thread_id: tid.clone() }).await.unwrap();
    assert_eq!(list.terminals.iter().map(|x| &x.id).collect::<Vec<_>>(), vec![&t.id]);
    c.call::<TerminalClose>(IdParams { id: t.id.clone() }).await.unwrap();
    ev.until(|e| matches!(e, Event::TerminalGone(g) if g.id == t.id)).await;
    let list = c.call::<TerminalList>(ThreadIdParams { thread_id: tid.clone() }).await.unwrap();
    assert!(list.terminals.is_empty());
    let gone = c.call::<TerminalWrite>(TerminalWriteParams { id: t.id.clone(), data: "x".into() }).await;
    assert!(matches!(gone, Err(Error::Api { code: ErrorCode::NotFound, .. })));
    h.shutdown().await;
}

#[tokio::test]
async fn a_flood_comes_in_batches_at_most_about_30_a_second_and_the_kept_output_is_capped() {
    let _one = SERIAL.lock().await;
    let mut h = harness().await;
    let (c, _, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "hello")).await.unwrap();
    let t = open(&c, &tid, 120, 30).await;
    // About 4.6 MB of output, acknowledged as it is drawn (as the app does): more than the kept output and more
    // than one connection's window.
    let t0 = Instant::now();
    write(&c, &t.id, "seq 1 600000; printf 'E%sE\\n' nd\r").await;
    let mut text = String::new();
    let mut seen: Vec<TerminalOutputEvent> = vec![];
    let mut acked = 0u64;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    while !text.contains("EndE") {
        let e = tokio::time::timeout_at(deadline, ev.0.recv()).await.expect("the flood ends").expect("events");
        if let lumen_client::ClientEvent::Event { event: Event::TerminalOutput(o), .. } = e {
            assert!(!o.reset, "an acknowledging client never falls behind");
            // Only the end is looked at, so the test itself stays light.
            text.push_str(&o.data);
            if text.len() > 64 * 1024 {
                text.drain(..text.len() - 1024);
            }
            if o.offset - acked > 256 * 1024 {
                acked = o.offset;
                c.call::<TerminalAck>(TerminalAckParams { id: t.id.clone(), offset: acked }).await.unwrap();
            }
            seen.push(o);
        }
    }
    let took = t0.elapsed().as_secs_f64();
    assert!(text.contains("\r\n599999\r\n600000\r\n"), "every line came");
    assert!(seen.iter().all(|o| o.data.len() <= 128 * 1024 + 16 * 1024 + 4), "a batch is at most 128 KB and a read");
    // Batches are at least 33 ms apart, so at most about 30 a second (one more for the first).
    let rate = seen.len() as f64 / took;
    assert!(seen.len() as f64 <= took * 31.0 + 2.0, "{} batches in {took:.2} s ({rate:.1}/s)", seen.len());
    eprintln!(
        "flood: {} bytes in {} batches over {took:.2} s ({rate:.1} a second, {:.1} MB/s)",
        seen.last().unwrap().offset,
        seen.len(),
        seen.last().unwrap().offset as f64 / took / 1e6
    );
    let a = c.call::<TerminalAttach>(IdParams { id: t.id.clone() }).await.unwrap();
    assert!(a.data.len() <= TERMINAL_SCROLLBACK);
    assert!(a.data.len() > TERMINAL_SCROLLBACK / 2);
    assert!(a.data.contains("600000"));
    assert!(a.offset > 4_500_000);
    // Still answers at once after the flood.
    write(&c, &t.id, "printf 'A%sA\\n' fter\r").await;
    output_until(&mut ev, &t.id, "AfterA").await;
    h.shutdown().await;
}

#[tokio::test]
async fn a_client_that_falls_behind_is_sent_nothing_more_until_it_acknowledges_then_the_kept_output() {
    let _one = SERIAL.lock().await;
    let mut h = harness().await;
    let (c, _, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "hello")).await.unwrap();
    let t = open(&c, &tid, 120, 30).await;
    // About 5.4 MB, never acknowledged.
    write(&c, &t.id, "seq 1 800000; printf 'E%sE\\n' nd\r").await;
    // The window fills: the engine stops sending this connection anything more.
    let mut got = 0u64;
    let mut last = 0u64;
    ev.until(|e| {
        if let Event::TerminalOutput(o) = e {
            got += o.data.len() as u64;
            last = o.offset;
        }
        got >= TERMINAL_WINDOW - 128 * 1024
    })
    .await;
    // Wait for the shell to finish; nothing past the window arrives meanwhile.
    tokio::time::sleep(Duration::from_secs(4)).await;
    for e in ev.drain() {
        if let Event::TerminalOutput(o) = e {
            got += o.data.len() as u64;
            last = o.offset;
        }
    }
    assert!(got <= TERMINAL_WINDOW + 160 * 1024, "sent {got} unacknowledged");
    // Acknowledged: the kept output, as a reset.
    c.call::<TerminalAck>(TerminalAckParams { id: t.id.clone(), offset: last }).await.unwrap();
    let evs = ev.until(|e| matches!(e, Event::TerminalOutput(o) if o.reset)).await;
    let Some(Event::TerminalOutput(reset)) = evs.last() else { unreachable!() };
    assert!(reset.data.len() <= TERMINAL_SCROLLBACK);
    assert!(reset.offset > 5_000_000, "{}", reset.offset);
    // And from there on, as usual.
    write(&c, &t.id, "printf 'A%sA\\n' gain\r").await;
    output_until(&mut ev, &t.id, "AgainA").await;
    h.shutdown().await;
}

#[tokio::test]
async fn closing_while_a_command_runs_ends_the_shell_and_everything_it_started() {
    let _one = SERIAL.lock().await;
    let mut h = harness().await;
    let (c, _, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let t = open(&c, &tid, 80, 24).await;
    // A job in the background that ignores hangups, then one in the foreground.
    write(&c, &t.id, "trap '' HUP; sleep 1001 & printf 'BG%s\\n' $!\r").await;
    let bg = pid_line(&mut ev, &t.id, "BG").await;
    write(&c, &t.id, "sh -c 'printf \"FG%s\\n\" $$; exec sleep 1002'\r").await;
    let fg = pid_line(&mut ev, &t.id, "FG").await;
    assert!(alive(bg) && alive(fg));
    c.call::<TerminalClose>(IdParams { id: t.id.clone() }).await.unwrap();
    ev.until(|e| matches!(e, Event::TerminalGone(g) if g.id == t.id)).await;
    until_gone(&[bg, fg]).await;
    h.shutdown().await;
}

#[tokio::test]
async fn a_shell_that_exits_stays_listed_with_its_code_and_a_thread_has_at_most_four() {
    let _one = SERIAL.lock().await;
    let mut h = harness().await;
    let (c, _, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let first = open(&c, &tid, 80, 24).await;
    write(&c, &first.id, "exit 3\r").await;
    let evs =
        ev.until(|e| matches!(e, Event::Terminal(x) if x.terminal.id == first.id && x.terminal.exit.is_some())).await;
    let Some(Event::Terminal(x)) = evs.last() else { unreachable!() };
    assert_eq!(x.terminal.exit.as_ref().unwrap().code, Some(3));
    let ended = c.call::<TerminalWrite>(TerminalWriteParams { id: first.id.clone(), data: "x".into() }).await;
    assert!(matches!(ended, Err(Error::Api { code: ErrorCode::Conflict, .. })));
    // Its output can still be read.
    let a = c.call::<TerminalAttach>(IdParams { id: first.id.clone() }).await.unwrap();
    assert!(a.data.contains("exit 3"));

    let mut running = vec![];
    for _ in 0..3 {
        running.push(open(&c, &tid, 80, 24).await);
    }
    // Four in the thread: a fifth takes the place of the one that ended.
    let fifth = open(&c, &tid, 80, 24).await;
    ev.until(|e| matches!(e, Event::TerminalGone(g) if g.id == first.id)).await;
    running.push(fifth);
    let sixth = c.call::<TerminalOpen>(TerminalOpenParams { thread_id: tid.clone(), cols: 80, rows: 24 }).await;
    assert!(matches!(sixth, Err(Error::Api { code: ErrorCode::Conflict, .. })), "{sixth:?}");
    let list = c.call::<TerminalList>(ThreadIdParams { thread_id: tid.clone() }).await.unwrap();
    assert_eq!(list.terminals.len(), 4);

    let none = c.call::<TerminalOpen>(TerminalOpenParams { thread_id: "t-nope".into(), cols: 80, rows: 24 }).await;
    assert!(matches!(none, Err(Error::Api { code: ErrorCode::NotFound, .. })));
    let big =
        c.call::<TerminalWrite>(TerminalWriteParams { id: running[0].id.clone(), data: "x".repeat(70_000) }).await;
    assert!(matches!(big, Err(Error::Api { code: ErrorCode::BadRequest, .. })));
    h.shutdown().await;
}

#[tokio::test]
async fn deleting_the_thread_or_stopping_the_engine_ends_its_terminals() {
    let _one = SERIAL.lock().await;
    let mut h = harness().await;
    let (c, _, mut ev) = h.client().await;
    let a = c.create_thread(create(None, Access::Plan, "one")).await.unwrap();
    let b = c.create_thread(create(None, Access::Plan, "two")).await.unwrap();
    let ta = open(&c, &a, 80, 24).await;
    let tb = open(&c, &b, 80, 24).await;
    // The thread without a project gets a folder of its own.
    assert!(std::path::Path::new(&ta.cwd).is_dir());
    write(&c, &ta.id, "sleep 1003 & printf 'BG%s\\n' $!\r").await;
    let pa = pid_line(&mut ev, &ta.id, "BG").await;
    write(&c, &tb.id, "sleep 1004 & printf 'BG%s\\n' $!\r").await;
    let pb = pid_line(&mut ev, &tb.id, "BG").await;
    assert!(alive(pa) && alive(pb));

    c.call::<ThreadDelete>(IdParams { id: a.clone() }).await.unwrap();
    until_gone(&[pa]).await;
    assert!(alive(pb));
    let gone = c.call::<TerminalAttach>(IdParams { id: ta.id.clone() }).await;
    assert!(gone.is_err());

    let t0 = Instant::now();
    h.shutdown().await;
    assert!(t0.elapsed() < Duration::from_secs(8));
    until_gone(&[pb]).await;
}

#[tokio::test]
async fn nothing_runs_for_a_terminal_that_is_quiet() {
    let _one = SERIAL.lock().await;
    let mut h = harness().await;
    let (c, _, mut ev) = h.client().await;
    let tid = c.create_thread(create(None, Access::Plan, "hello")).await.unwrap();
    let t = open(&c, &tid, 80, 24).await;
    write(&c, &t.id, "printf 'R%sR\\n' eady\r").await;
    output_until(&mut ev, &t.id, "ReadyR").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    ev.drain();
    // Two seconds of a quiet terminal: no event, and the engine's process spends next to nothing.
    let cpu0 = cpu_ms();
    tokio::time::sleep(Duration::from_secs(2)).await;
    let spent = cpu_ms() - cpu0;
    assert!(ev.drain().is_empty());
    eprintln!("a quiet terminal: {spent:.2} ms of CPU in 2 s (the whole test process)");
    assert!(spent < 20.0, "{spent} ms");
    h.shutdown().await;
}

fn cpu_ms() -> f64 {
    // SAFETY: getrusage writes only into the zeroed structure we give it.
    let u = unsafe {
        let mut u: libc::rusage = std::mem::zeroed();
        libc::getrusage(libc::RUSAGE_SELF, &mut u);
        u
    };
    let t = |v: libc::timeval| v.tv_sec as f64 * 1000.0 + v.tv_usec as f64 / 1000.0;
    t(u.ru_utime) + t(u.ru_stime)
}
