//! The Preview pane's forwarder on its own, for the checks (PREVIEW.md, "Checks"): what the app's shell does, as a
//! program a browser page can ask. It connects to an engine, as the computer itself (`--home <data folder>`, through
//! its `engine.json`) or as a paired phone (`--pair <link>`, the link's addresses as given), and serves on
//! 127.0.0.1:
//!
//! - `GET /open?thread=<id>` → `{"url", "origin", "check"}`: the thread's preview at a port of its own.
//! - `GET /close?thread=<id>` → `{}`.
//!
//! Each answer carries `Access-Control-Allow-Origin: *` (the check's page is another origin). It prints
//! `{"control": <port>}` once it listens, and ends when its standard input closes.

use std::path::PathBuf;

use lumen_client::{Client, Options, Target, preview::Previews, proto};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let client = if let Some(link) = arg("--pair") {
        let link = proto::link::PairLink::parse(&link).expect("a pairing link");
        let dev = proto::DeviceHello { name: "Check phone".into(), os: proto::DeviceOs::Android };
        let opts = Options { client_name: "lumen-preview-forward".into(), ..Options::default() };
        let (c, _p, _s, rx) = Client::pair_with(link, dev, opts).await.expect("pairs");
        drain(rx);
        c
    } else {
        let home = arg("--home").map(PathBuf::from);
        let opts =
            Options { home, target: Target::Local, client_name: "lumen-preview-forward".into(), ..Options::default() };
        let (c, _s, rx) = Client::connect(opts).await.expect("connects");
        drain(rx);
        c
    };
    let previews = Previews::new(client);
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.expect("bind");
    println!("{{\"control\":{}}}", listener.local_addr().unwrap().port());
    std::thread::spawn(|| {
        let mut buf = [0u8; 64];
        while matches!(std::io::Read::read(&mut std::io::stdin(), &mut buf), Ok(n) if n > 0) {}
        std::process::exit(0);
    });
    loop {
        let Ok((mut s, _)) = listener.accept().await else { continue };
        let p = previews.clone();
        tokio::spawn(async move {
            let mut buf = vec![0u8; 8192];
            let n = s.read(&mut buf).await.unwrap_or(0);
            let head = String::from_utf8_lossy(&buf[..n]).to_string();
            let target = head.split(' ').nth(1).unwrap_or("/").to_string();
            let (path, query) = target.split_once('?').unwrap_or((&target, ""));
            let thread = query.split('&').find_map(|kv| kv.strip_prefix("thread=")).unwrap_or("").to_string();
            let (status, body) = match path {
                "/open" => match p.open(&thread).await {
                    Ok(o) => (
                        "200 OK",
                        serde_json::json!({ "url": o.url, "origin": o.origin, "check": o.check }).to_string(),
                    ),
                    Err(e) => ("502 Bad Gateway", serde_json::json!({ "error": e.to_string() }).to_string()),
                },
                "/close" => {
                    p.close(&thread);
                    ("200 OK", "{}".to_string())
                }
                _ => ("404 Not Found", "{}".to_string()),
            };
            let out = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(out.as_bytes()).await;
        });
    }
}

/// The client's other events: nobody here reads them.
fn drain(mut rx: tokio::sync::mpsc::UnboundedReceiver<lumen_client::ClientEvent>) {
    tokio::spawn(async move { while rx.recv().await.is_some() {} });
}
