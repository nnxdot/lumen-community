//! A phone for the end-to-end checks (round 5, lane p6; `app/checks/e2e-r5p6.mjs`): pairs once with the pairing link
//! it is given, the way the phone's app does (TLS pinned to the link's fingerprint, the one-time code), on the
//! loopback address at the link's port, and prints `{"machineName": …, "deviceId": …}`. Nothing else: it never stays
//! connected, never calls a real service, and is never built into the app.
//!
//! `cargo run -p lumen-client --example pair_once -- '<lumen-community://pair?…>' '<device name>'`
use lumen_client::proto::{DeviceHello, DeviceOs};
use lumen_client::{Client, Options, PairLink};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let mut args = std::env::args().skip(1);
    let text = args.next().expect("a pairing link");
    let name = args.next().unwrap_or_else(|| "Check phone".into());
    let mut link = PairLink::parse(&text).expect("a pairing link");
    // The check's computer has one engine; its listener answers on every address, so the loopback one is used.
    let port = link.addresses.first().and_then(|a| a.rsplit(':').next()).expect("an address").to_string();
    link.addresses = vec![format!("127.0.0.1:{port}")];
    link.relay = None;
    let opts = Options { client_name: "pair-once".into(), ..Options::default() };
    match Client::pair_with(link, DeviceHello { name, os: DeviceOs::Android }, opts).await {
        Ok((c, paired, _snap, _rx)) => {
            println!("{}", serde_json::json!({ "machineName": paired.machine_name, "deviceId": paired.device_id }));
            c.close();
        }
        Err(e) => {
            eprintln!("pairing failed: {e}");
            std::process::exit(1);
        }
    }
}
