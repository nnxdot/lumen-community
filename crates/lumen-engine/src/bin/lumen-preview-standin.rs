//! A stand-in dev server for the Preview pane's tests and checks (PREVIEW.md): HTTP/1.1 and a WebSocket on
//! 127.0.0.1, any free port. It writes its port to the file named by `--port-file` (and prints it), and serves:
//!
//! | Path | Answer |
//! | --- | --- |
//! | `/` | a page that counts its loads and opens a WebSocket to `/ws`, showing what it hears |
//! | `/page2` | a second page, for back and forward |
//! | `/count` | how many times `/` was loaded |
//! | `/hello` | `hello from the stand-in` |
//! | `/big?n=N` | N bytes of `x`, with a length |
//! | `/chunked?n=N` | N bytes of `y`, chunked |
//! | `/echo` | the request's body back |
//! | `/headers` | the request's head back, as text |
//! | `/redirect-in` | 302 to `http://localhost:<port>/hello` |
//! | `/redirect-out` | 302 to `https://example.com/` |
//! | `/push` | sends `pushed <n>` on every open WebSocket |
//! | `/pricing` | a page with no WebSocket of its own, a stylesheet, a picture and a few lines in its console: an error, a warning and a log line; it counts its loads in `#n` |
//! | `/site.css`, `/mark.svg` | the pricing page's stylesheet and picture |
//! | `/ws` | a WebSocket: says `hello`, then answers each message `m` with `echo: m` |
//!
//! It never reaches anything itself. It ends when its standard input closes, when killed, or after an hour.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

use futures_util::{SinkExt, StreamExt};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::mpsc,
};
use tokio_tungstenite::tungstenite::Message;

struct World {
    port: u16,
    loads: AtomicU64,
    pricing: AtomicU64,
    pushes: AtomicU64,
    sockets: Mutex<Vec<mpsc::UnboundedSender<String>>>,
}

const PAGE: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>Stand-in page</title>
<style>body{font:16px system-ui;margin:24px;color:#1c1c1b}h1{font-size:22px}</style></head>
<body><h1 id="t">Stand-in page</h1><p id="n">load LOADS</p><p id="ws">ws: waiting</p><p><a id="next" href="/page2">Page two</a></p>
<script>
const s = new WebSocket('ws://' + location.host + '/ws');
s.onmessage = (e) => { document.getElementById('ws').textContent = 'ws: ' + e.data; };
s.onopen = () => s.send('ping');
</script></body></html>"#;

const PRICING: &str = r#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Pricing</title>
<link rel="stylesheet" href="/site.css"></head>
<body><header><img src="/mark.svg" alt="" width="22" height="22"><b>Lumen</b><span class="menu"></span></header>
<main><h1 id="t">Simple pricing</h1><p class="lede">Run your agents on your own computers. Pay for the relay only when you use it.</p>
<div class="switch"><button>Monthly</button><button class="on">Yearly <em>-20%</em></button></div>
<section class="plans">
<div class="plan"><div><b>Free</b><small>Your computers, same network</small></div><strong>$0</strong></div>
<div class="plan pro"><div><b>Pro</b><small>The relay, phones, bots</small></div><strong>$8 <small>/ month</small></strong></div>
<div class="plan"><div><b>Team</b><small>Shared projects, 5 seats</small></div><strong>$29 <small>/ month</small></strong></div>
</section>
<button id="buy" class="buy">Start with Pro</button><p class="fine">Cancel any time. No card for Free.</p>
<h2>Questions</h2><details><summary>Does the relay see my code?</summary><p>No. It carries sealed boxes.</p></details>
<details><summary>Can I use my own server?</summary><p>Yes.</p></details>
<p id="n" class="fine">load LOADS</p></main>
<script>
console.log('pricing ready');
console.warn('The yearly price is rounded to a whole dollar.');
fetch('/api/plans').then((r) => { if (!r.ok) console.error('Could not load the plans: GET /api/plans answered ' + r.status); });
</script></body></html>"#;

const SITE_CSS: &str = r#"*{box-sizing:border-box}body{margin:0;font:15px/1.5 system-ui,sans-serif;color:#1c1c1b;background:#fff}
header{display:flex;align-items:center;gap:8px;padding:14px 20px;border-bottom:1px solid #ededeb}header b{font-size:16px}header .menu{margin-left:auto;width:18px;height:2px;background:#1c1c1b;box-shadow:0 5px 0 #1c1c1b,0 -5px 0 #1c1c1b}
main{max-width:560px;margin:0 auto;padding:26px 20px 40px}h1{font-size:28px;margin:0 0 8px;text-align:center}.lede{color:#595956;text-align:center;margin:0 0 18px}
.switch{display:flex;width:max-content;margin:0 auto 18px;padding:3px;border-radius:10px;background:#ececea}.switch button{border:0;background:none;font:inherit;font-size:13px;padding:5px 12px;border-radius:8px}.switch .on{background:#fff;font-weight:600}.switch em{color:#0f6b5f;font-style:normal}
.plans{display:flex;flex-direction:column;gap:10px}.plan{display:flex;align-items:center;justify-content:space-between;padding:14px 16px;border:1px solid #e2e2df;border-radius:12px}.plan b{display:block}.plan small{color:#595956;font-size:12.5px}.plan strong{font-size:20px}
.plan.pro{background:#0f6b5f;color:#fff;border-color:#0f6b5f}.plan.pro small{color:#d9ece8}.buy{display:block;width:100%;margin:16px 0 6px;height:44px;border:0;border-radius:22px;background:#1d1d1c;color:#fff;font:600 15px system-ui}
.fine{text-align:center;color:#686863;font-size:12.5px;margin:6px 0}h2{font-size:16px;margin:26px 0 6px}details{border-top:1px solid #ededeb;padding:10px 0}summary{cursor:pointer}"#;

const MARK_SVG: &str = include_str!("../../../../app/static/favicon.svg");

const PAGE2: &str = r#"<!doctype html><html><head><meta charset="utf-8"><title>Page two</title></head>
<body><h1 id="t">Page two</h1><p><a href="/">Back to the first</a></p></body></html>"#;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let want: u16 = arg("--port").and_then(|p| p.parse().ok()).unwrap_or(0);
    let listener = TcpListener::bind(("127.0.0.1", want)).await.expect("bind");
    let port = listener.local_addr().expect("addr").port();
    if let Some(f) = arg("--port-file") {
        let tmp = format!("{f}.tmp");
        std::fs::write(&tmp, port.to_string()).expect("port file");
        std::fs::rename(&tmp, &f).expect("port file");
    }
    println!("listening {port}");
    let world = Arc::new(World {
        port,
        loads: AtomicU64::new(0),
        pricing: AtomicU64::new(0),
        pushes: AtomicU64::new(0),
        sockets: Mutex::new(vec![]),
    });
    if std::env::var_os("LUMEN_STANDIN_KEEP").is_none() {
        std::thread::spawn(|| {
            let mut buf = [0u8; 64];
            while matches!(std::io::Read::read(&mut std::io::stdin(), &mut buf), Ok(n) if n > 0) {}
            std::process::exit(0);
        });
    }
    tokio::spawn(async {
        tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
        std::process::exit(0);
    });
    loop {
        let Ok((s, _)) = listener.accept().await else { continue };
        let w = world.clone();
        tokio::spawn(async move { serve(w, s).await });
    }
}

fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).position(|w| w == n)
}

async fn serve(w: Arc<World>, mut s: TcpStream) {
    // The head, peeked first: a WebSocket's handshake is left for the library to read.
    let mut peek = vec![0u8; 16 * 1024];
    let head_len = loop {
        let n = match s.peek(&mut peek).await {
            Ok(0) | Err(_) => return,
            Ok(n) => n,
        };
        if let Some(i) = find(&peek[..n], b"\r\n\r\n") {
            break i + 4;
        }
        if n == peek.len() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    };
    let head = String::from_utf8_lossy(&peek[..head_len]).to_string();
    if head.to_ascii_lowercase().contains("upgrade: websocket") {
        return websocket(w, s).await;
    }
    let mut taken = vec![0u8; head_len];
    if s.read_exact(&mut taken).await.is_err() {
        return;
    }
    let first = head.lines().next().unwrap_or("").to_string();
    let mut parts = first.split(' ');
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let n: usize = query.strip_prefix("n=").and_then(|v| v.parse().ok()).unwrap_or(0);
    let len: usize = head
        .lines()
        .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap_or(0)))
        .unwrap_or(0);
    let mut body = vec![0u8; len];
    if len > 0 && s.read_exact(&mut body).await.is_err() {
        return;
    }
    let reply = |status: &str, ctype: &str, extra: &str, b: Vec<u8>| {
        let mut out = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n",
            b.len()
        )
        .into_bytes();
        if method != "HEAD" {
            out.extend(b);
        }
        out
    };
    let out = match path {
        "/" => {
            let n = w.loads.fetch_add(1, Ordering::SeqCst) + 1;
            reply(
                "200 OK",
                "text/html; charset=utf-8",
                "X-Frame-Options: DENY\r\n",
                PAGE.replace("LOADS", &n.to_string()).into_bytes(),
            )
        }
        "/page2" => reply("200 OK", "text/html; charset=utf-8", "", PAGE2.as_bytes().to_vec()),
        "/pricing" => {
            let n = w.pricing.fetch_add(1, Ordering::SeqCst) + 1;
            reply("200 OK", "text/html; charset=utf-8", "", PRICING.replace("LOADS", &n.to_string()).into_bytes())
        }
        "/site.css" => reply("200 OK", "text/css", "", SITE_CSS.as_bytes().to_vec()),
        "/mark.svg" => reply("200 OK", "image/svg+xml", "", MARK_SVG.as_bytes().to_vec()),
        "/count" => reply("200 OK", "text/plain", "", w.loads.load(Ordering::SeqCst).to_string().into_bytes()),
        "/hello" => reply("200 OK", "text/plain", "", b"hello from the stand-in".to_vec()),
        "/big" => reply("200 OK", "application/octet-stream", "", vec![b'x'; n]),
        "/echo" => reply("200 OK", "application/octet-stream", "", body),
        "/headers" => reply("200 OK", "text/plain", "", head.clone().into_bytes()),
        "/redirect-in" => {
            reply("302 Found", "text/plain", &format!("Location: http://localhost:{}/hello\r\n", w.port), vec![])
        }
        "/redirect-out" => reply("302 Found", "text/plain", "Location: https://example.com/\r\n", vec![]),
        "/push" => {
            let k = w.pushes.fetch_add(1, Ordering::SeqCst) + 1;
            let mut socks = w.sockets.lock().unwrap();
            socks.retain(|t| t.send(format!("pushed {k}")).is_ok());
            reply("200 OK", "text/plain", "", format!("{} sockets", socks.len()).into_bytes())
        }
        "/chunked" => {
            let mut out = b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n".to_vec();
            let mut left = n;
            while left > 0 {
                let k = left.min(100_000);
                out.extend(format!("{k:x}\r\n").into_bytes());
                out.extend(vec![b'y'; k]);
                out.extend(b"\r\n");
                left -= k;
            }
            out.extend(b"0\r\n\r\n");
            out
        }
        _ => reply("404 Not Found", "text/plain", "", b"not here".to_vec()),
    };
    let _ = s.write_all(&out).await;
    let _ = s.shutdown().await;
}

async fn websocket(w: Arc<World>, s: TcpStream) {
    let Ok(ws) = tokio_tungstenite::accept_async(s).await else { return };
    let (mut sink, mut stream) = ws.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    w.sockets.lock().unwrap().push(tx.clone());
    let _ = tx.send("hello".into());
    let writer = tokio::spawn(async move {
        while let Some(m) = rx.recv().await {
            if sink.send(Message::Text(m.into())).await.is_err() {
                break;
            }
        }
    });
    while let Some(Ok(m)) = stream.next().await {
        match m {
            Message::Text(t) => {
                let _ = tx.send(format!("echo: {t}"));
            }
            Message::Close(_) => break,
            _ => {}
        }
    }
    drop(tx);
    writer.abort();
}
