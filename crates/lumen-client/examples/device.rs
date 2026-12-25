//! A device by hand (for measuring an engine with a device connected through its relay, and checking a link):
//!
//!   cargo run -p lumen-client --example device -- '<pairing link>' <seconds>
//!
//! Pairs with the link as a phone would (its addresses first, then its relay), prints the route it took, stays
//! connected and quiet for the seconds given, then leaves (device.leave) and exits.

use std::time::Duration;

use lumen_client::{Client, Options};
use lumen_proto::*;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dev = DeviceHello { name: "measuring device".into(), os: DeviceOs::Android };
    let (c, paired, _snap, _rx) = Client::pair(&args[0], dev, Options::default()).await.expect("paired");
    println!("paired with {} through {:?}", paired.machine_name, c.route());
    let secs: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(30);
    tokio::time::sleep(Duration::from_secs(secs)).await;
    println!("still connected: {} ({:?})", c.is_connected(), c.route());
    let _ = c.call::<DeviceLeave>(Empty {}).await;
    c.close();
}
