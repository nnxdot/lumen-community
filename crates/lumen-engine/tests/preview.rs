//! The Preview pane (PREVIEW.md), through the client: the address rule with the fake agent, the judge's refusals,
//! and the forward to a paired device over its own connection, against a stand-in dev server
//! (`lumen-preview-standin`, on 127.0.0.1 at a free port) started in the thread's own terminal (a plain `/bin/sh`).
#![cfg(unix)]

mod common;

use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use common::*;
use futures_util::{SinkExt, StreamExt};
use lumen_client::{Client, Error, Options, preview::Previews};
use lumen_proto::{link::PairLink, *};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use tokio_tungstenite::tungstenite::Message;

const STANDIN: &str = env!("CARGO_BIN_EXE_lumen-preview-standin");

/// One test at a time in this file: the idle measure sees only its own engine.
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn engine(tmp: &TempDir) -> lumen_engine::Running {
    let mut cfg = config(&tmp.path().join("home"), None);
    cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    cfg.remote_port = Some(0);
    cfg.terminal_shell = Some(vec!["/bin/sh".into()]);
    lumen_engine::start(cfg, Some(0)).await.expect("engine starts")
}

async fn harness() -> Harness {
    let tmp = TempDir::new("preview");
    let running = engine(&tmp).await;
    Harness { tmp, running: Some(running) }
}

fn shell_of(evs: &[Event], tid: &str) -> Option<ThreadShell> {
    shells(evs, tid).last().map(|s| (*s).clone())
}

/// Sends a message to the fake agent and waits until its run has ended with the thread's preview as `f` wants.
async fn serve(
    c: &Client,
    ev: &mut Events,
    tid: &str,
    text: &str,
    f: impl Fn(&ThreadPreview) -> bool,
) -> ThreadPreview {
    c.send(tid, text).await.unwrap();
    let mut working = false;
    let evs = ev
        .until(|e| {
            let Event::Shell(s) = e else { return false };
            if s.thread.id != tid {
                return false;
            }
            if s.thread.run == RunState::Working {
                working = true;
            }
            working && s.thread.run == RunState::Idle && s.thread.preview.as_ref().is_some_and(&f)
        })
        .await;
    shell_of(&evs, tid).and_then(|s| s.preview).unwrap()
}

async fn set(c: &Client, tid: &str, url: Option<&str>) -> Result<ThreadPreview, Error> {
    c.call::<PreviewSet>(PreviewSetParams { thread_id: tid.into(), url: url.map(str::to_string) })
        .await
        .map(|r| r.preview)
}

async fn check(c: &Client, tid: &str) -> PreviewCheck {
    c.call::<PreviewCheckNow>(ThreadIdParams { thread_id: tid.into() }).await.unwrap()
}

fn words(r: Result<ThreadPreview, Error>) -> String {
    match r {
        Err(Error::Api { code: ErrorCode::BadRequest, message }) => message,
        other => panic!("expected a refusal in words, got {other:?}"),
    }
}

async fn wait_file(p: &Path) -> String {
    let t0 = Instant::now();
    loop {
        if let Ok(s) = std::fs::read_to_string(p)
            && !s.is_empty()
        {
            return s;
        }
        assert!(t0.elapsed() < Duration::from_secs(20), "{} never came", p.display());
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// A project, a thread in it at Full access, and the thread open.
async fn thread(h: &Harness, c: &Client) -> (String, PathBuf) {
    let repo = h.repo("site");
    let p = c
        .call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None })
        .await
        .unwrap()
        .project;
    let tid = c.create_thread(create(Some(&p.id), Access::FullAccess, "hello")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    (tid, repo)
}

/// The stand-in dev server, started in the thread's own terminal: its port.
async fn serve_in_terminal(c: &Client, tid: &str, dir: &Path) -> (u16, Id) {
    let t = c
        .call::<TerminalOpen>(TerminalOpenParams { thread_id: tid.into(), cols: 100, rows: 30 })
        .await
        .unwrap()
        .terminal;
    let file = dir.join(format!("port-{}", t.id));
    let line = format!("LUMEN_STANDIN_KEEP=1 exec {STANDIN} --port-file {} </dev/null\r", file.display());
    c.call::<TerminalWrite>(TerminalWriteParams { id: t.id.clone(), data: line }).await.unwrap();
    (wait_file(&file).await.trim().parse().unwrap(), t.id)
}

/// A paired device's client, through the remote listener on loopback.
async fn device(local: &Client) -> (Client, Events) {
    let st = local.call::<RemotePairStart>(Empty {}).await.unwrap();
    let mut link = PairLink::parse(&st.pairing.as_ref().expect("a code waits").link).unwrap();
    link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
    let dev = DeviceHello { name: "Sam's Fold".into(), os: DeviceOs::Android };
    let opts = Options { client_name: "phone".into(), ..Options::default() };
    let (c, _p, _s, rx) = Client::pair_with(link, dev, opts).await.unwrap();
    (c, Events(rx))
}

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

async fn next(ws: &mut Ws) -> String {
    loop {
        match tokio::time::timeout(Duration::from_secs(10), ws.next()).await.expect("a message") {
            Some(Ok(Message::Text(t))) => return t.to_string(),
            Some(Ok(_)) => continue,
            other => panic!("{other:?}"),
        }
    }
}

/// One HTTP/1.1 request to the forwarder, `Connection: close`: status, head and body (chunks joined).
async fn http(port: u16, method: &str, path: &str, extra: &str, body: &[u8]) -> (u16, String, Vec<u8>) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n{extra}Content-Length: {}\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes()).await.unwrap();
    s.write_all(body).await.unwrap();
    let mut all = Vec::new();
    tokio::time::timeout(Duration::from_secs(60), s.read_to_end(&mut all)).await.expect("an answer").unwrap();
    let end = all.windows(4).position(|w| w == b"\r\n\r\n").expect("a head");
    let head = String::from_utf8_lossy(&all[..end]).to_string();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    let mut body = all[end + 4..].to_vec();
    if head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        let mut out = Vec::new();
        let mut at = 0;
        loop {
            let nl = body[at..].windows(2).position(|w| w == b"\r\n").unwrap() + at;
            let n = usize::from_str_radix(std::str::from_utf8(&body[at..nl]).unwrap(), 16).unwrap();
            if n == 0 {
                break;
            }
            out.extend_from_slice(&body[nl + 2..nl + 2 + n]);
            at = nl + 2 + n + 2;
        }
        body = out;
    }
    (status, head, body)
}

#[tokio::test]
async fn the_address_rule_notices_the_newest_and_the_person_chooses() {
    let _one = SERIAL.lock().await;
    let mut h = harness().await;
    let (c, _, mut ev) = h.client().await;
    let (tid, _) = thread(&h, &c).await;

    // The fake agent's `npm run dev` prints Vite's line, its port in bold.
    let p = serve(&c, &mut ev, &tid, "serve 41001", |p| p.url.is_some()).await;
    assert_eq!((p.url.as_deref(), p.by), (Some("http://localhost:41001/"), PreviewBy::Agent));
    let p = serve(&c, &mut ev, &tid, "serve 41002", |p| p.url.as_deref() == Some("http://localhost:41002/")).await;
    assert_eq!(p.noticed, vec!["http://localhost:41002/", "http://localhost:41001/"]);

    // The person's choice holds; what the agent prints after it is only noticed.
    let p = set(&c, &tid, Some("localhost:3000/app")).await.unwrap();
    assert_eq!((p.url.as_deref(), p.by), (Some("http://localhost:3000/app"), PreviewBy::Person));
    let p = serve(&c, &mut ev, &tid, "serve 41003", |p| {
        p.noticed.first().map(String::as_str) == Some("http://localhost:41003/")
    })
    .await;
    assert_eq!(p.url.as_deref(), Some("http://localhost:3000/app"));
    let p = set(&c, &tid, None).await.unwrap();
    assert_eq!((p.url, p.by, p.noticed.len()), (None, PreviewBy::Person, 3));
    assert_eq!(check(&c, &tid).await.state, PreviewState::Nothing);
    let check_saved = |url: &str| serde_json::json!({"threadId": tid, "url": url});
    let old = "http://localhost:41001/";
    let reply = c.call_value("preview.check", check_saved(old)).await.unwrap();
    assert_eq!(reply["url"], old);
    assert!(c.call_value("preview.check", check_saved("http://localhost:41009/")).await.is_err());
    assert_eq!(check(&c, &tid).await.state, PreviewState::Nothing);

    // Refused in words.
    let own = h.engine().port;
    assert!(words(set(&c, &tid, Some(&format!("http://localhost:{own}/"))).await).contains("Lumen's own"));
    assert!(words(set(&c, &tid, Some("http://192.168.1.20:5173/")).await).contains("this computer's own"));
    assert!(words(set(&c, &tid, Some("file:///etc/passwd")).await).contains("file"));
    assert!(words(set(&c, &tid, Some("https://localhost:5173/")).await).contains("https"));

    // Kept with the thread across a restart.
    set(&c, &tid, Some("http://127.0.0.1:41009/x")).await.unwrap();
    c.close();
    h.engine().engine.flush().await;
    let tmp = h.tmp.0.clone();
    h.shutdown().await;
    let again = lumen_engine::start(config(&tmp.join("home"), None), Some(0)).await.unwrap();
    let h2 = Harness { tmp: TempDir(tmp), running: Some(again) };
    let (c2, snap, _) = h2.client().await;
    let s = snap.threads.iter().find(|t| t.id == tid).unwrap();
    assert_eq!(s.preview.as_ref().and_then(|p| p.url.as_deref()), Some("http://127.0.0.1:41009/x"));
    c2.close();
    let mut h2 = h2;
    h2.shutdown().await;
}

#[tokio::test]
async fn the_judge_refuses_in_words_and_the_forward_carries_the_page_to_a_device() {
    let _one = SERIAL.lock().await;
    let mut h = harness().await;
    let (c, _, _ev) = h.client().await;
    let (tid, _) = thread(&h, &c).await;
    let dir = h.tmp.path().to_path_buf();

    // Nothing yet, then nothing answering.
    assert_eq!(check(&c, &tid).await.state, PreviewState::Nothing);
    set(&c, &tid, Some("http://localhost:1/")).await.unwrap();
    let k = check(&c, &tid).await;
    assert_eq!(k.state, PreviewState::Down);
    assert!(k.reason.unwrap().contains("not answering"));

    // Round 17 (lane compose): a server that answers and then stops reads as down at once, so the thread's note can
    // say Stopped (preview/note-live.svelte.ts): a stand-in listener on loopback, then dropped.
    let standin = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = standin.local_addr().unwrap().port();
    set(&c, &tid, Some(&format!("http://127.0.0.1:{port}/"))).await.unwrap();
    let up = check(&c, &tid).await;
    assert_ne!(up.state, PreviewState::Down, "{up:?}");
    drop(standin);
    let gone = check(&c, &tid).await;
    assert_eq!(gone.state, PreviewState::Down, "{gone:?}");
    set(&c, &tid, Some("http://localhost:1/")).await.unwrap();

    // A server the thread did not start is refused.
    let other_file = dir.join("other-port");
    let mut other = std::process::Command::new(STANDIN)
        .args(["--port-file", other_file.to_str().unwrap()])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let other_port: u16 = wait_file(&other_file).await.trim().parse().unwrap();
    set(&c, &tid, Some(&format!("http://localhost:{other_port}/"))).await.unwrap();
    let k = check(&c, &tid).await;
    assert_eq!(k.state, PreviewState::Refused, "{k:?}");
    assert!(k.reason.unwrap().contains("did not start"));

    // The thread's own, started in its terminal, is taken.
    let (port, term) = serve_in_terminal(&c, &tid, &dir).await;
    set(&c, &tid, Some(&format!("http://localhost:{port}/"))).await.unwrap();
    assert_eq!(check(&c, &tid).await.state, PreviewState::Ok);

    // A paired device's forward: its own port, its own origin.
    let (d, _dev_ev) = device(&c).await;
    let pv = Previews::new(d.clone());
    let opened = pv.open(&tid).await.unwrap();
    assert_eq!(opened.check.state, PreviewState::Ok);
    let fport = pv.ports()[0];
    assert_eq!(opened.url, format!("http://127.0.0.1:{fport}/"));

    let (st, _, body) = http(fport, "GET", "/hello", "", b"").await;
    assert_eq!((st, body.as_slice()), (200, &b"hello from the stand-in"[..]));
    // The page, with the pane's script and without the server's X-Frame-Options.
    let (st, head, body) = http(fport, "GET", "/", "", b"").await;
    let page = String::from_utf8(body).unwrap();
    assert_eq!(st, 200);
    assert!(page.contains("<script src=\"/__lumen_preview.js\"></script>"), "{page}");
    assert!(page.contains("Stand-in page"));
    assert!(!head.to_ascii_lowercase().contains("x-frame-options"), "{head}");
    // The page's own origin is the server's to the server.
    let (_, _, body) = http(fport, "GET", "/headers", &format!("Origin: http://127.0.0.1:{fport}\r\n"), b"").await;
    let seen = String::from_utf8(body).unwrap();
    assert!(seen.contains(&format!("Origin: http://localhost:{port}")), "{seen}");
    assert!(seen.contains(&format!("Host: localhost:{port}")), "{seen}");
    // A redirect on the server is followed in the pane; one off it is refused.
    let (st, head, _) = http(fport, "GET", "/redirect-in", "", b"").await;
    assert_eq!(st, 302);
    assert!(head.contains("Location: /hello"), "{head}");
    let (st, _, body) = http(fport, "GET", "/redirect-out", "", b"").await;
    let words = String::from_utf8(body).unwrap();
    assert_eq!(st, 502);
    assert!(words.contains("example.com") && words.contains("not this preview"), "{words}");
    // Answers bigger than a reply come in parts; one bigger than 32 MB is refused.
    let (st, _, body) = http(fport, "GET", "/big?n=3000000", "", b"").await;
    assert_eq!((st, body.len()), (200, 3_000_000));
    assert!(body.iter().all(|b| *b == b'x'));
    let (st, _, body) = http(fport, "GET", "/chunked?n=1500000", "", b"").await;
    assert_eq!((st, body.len()), (200, 1_500_000));
    let (st, _, body) = http(fport, "GET", "/big?n=40000000", "", b"").await;
    assert_eq!(st, 502);
    assert!(String::from_utf8(body).unwrap().contains("larger than 32 MB"));
    // A body goes the other way.
    let sent: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
    let (st, _, body) = http(fport, "POST", "/echo", "", &sent).await;
    assert_eq!((st, body == sent), (200, true));

    // A WebSocket, both ways, and a message the server sends by itself.
    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{fport}/ws")).await.unwrap();
    assert_eq!(next(&mut ws).await, "hello");
    ws.send(Message::Text("ping".into())).await.unwrap();
    assert_eq!(next(&mut ws).await, "echo: ping");
    let (st, _, _) = http(fport, "GET", "/push", "", b"").await;
    assert_eq!(st, 200);
    assert_eq!(next(&mut ws).await, "pushed 1");

    // The judge, through the forward too: the address moved to the engine's own port is refused at once.
    let own = h.engine().port;
    assert!(set(&c, &tid, Some(&format!("http://localhost:{own}/"))).await.is_err());
    set(&c, &tid, Some(&format!("http://localhost:{other_port}/"))).await.unwrap();
    let (st, _, body) = http(fport, "GET", "/hello", "", b"").await;
    assert_eq!(st, 502);
    assert!(String::from_utf8(body).unwrap().contains("did not start"));
    set(&c, &tid, Some(&format!("http://localhost:{port}/"))).await.unwrap();
    let (st, _, _) = http(fport, "GET", "/hello", "", b"").await;
    assert_eq!(st, 200);

    // Idle with the pane open and its WebSocket up: no work at all.
    let cpu = || {
        let mut u: libc::rusage = unsafe { std::mem::zeroed() };
        // SAFETY: getrusage writes only into `u`.
        unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) };
        u.ru_utime.tv_sec as f64 * 1e3
            + u.ru_utime.tv_usec as f64 / 1e3
            + u.ru_stime.tv_sec as f64 * 1e3
            + u.ru_stime.tv_usec as f64 / 1e3
    };
    tokio::time::sleep(Duration::from_millis(300)).await;
    let before = cpu();
    tokio::time::sleep(Duration::from_secs(2)).await;
    let spent = cpu() - before;
    eprintln!("preview idle: {spent:.2} ms of CPU in 2 s for the whole test process");
    assert!(spent < 20.0, "{spent} ms");

    // Closing the pane closes its port, and the engine's socket ends.
    drop(ws);
    pv.close(&tid);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(TcpStream::connect(("127.0.0.1", fport)).await.is_err());

    let _ = c.call::<TerminalClose>(IdParams { id: term }).await;
    let _ = other.kill();
    let _ = other.wait();
    d.close();
    c.close();
    h.shutdown().await;
}

/// Round 11: closing a preview from a thread with no Tokio runtime, as Tauri runs a command that is not async (on the
/// app's main thread). It used to panic there ("there is no reactor running"), which took the whole app down. Each
/// close must still reach the engine: twelve opens on one connection pass its limit of eight only if each close's
/// forward is gone.
#[tokio::test]
async fn a_preview_closes_from_a_thread_with_no_runtime() {
    let _one = SERIAL.lock().await;
    let mut h = harness().await;
    let (c, _, _ev) = h.client().await;
    let (tid, _) = thread(&h, &c).await;
    let pv = Previews::new(c.clone());
    for round in 0..12 {
        let start = Instant::now();
        loop {
            match pv.open(&tid).await {
                Ok(_) => break,
                Err(Error::Api { code: ErrorCode::Conflict, .. }) if start.elapsed() < Duration::from_secs(5) => {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                Err(e) => panic!("open {round}: the closes before did not reach the engine: {e}"),
            }
        }
        assert_eq!(pv.ports().len(), 1);
        let (p, t) = (pv.clone(), tid.clone());
        let closed = std::thread::spawn(move || {
            assert!(tokio::runtime::Handle::try_current().is_err(), "a plain thread has no runtime");
            p.close(&t)
        })
        .join();
        assert!(closed.is_ok(), "closing a preview from a thread with no runtime panicked (round {round})");
        assert!(pv.ports().is_empty());
    }
    c.close();
    h.shutdown().await;
}
