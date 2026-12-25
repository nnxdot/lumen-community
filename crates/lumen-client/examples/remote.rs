//! The computer's side of pairing, by hand, through the local protocol (for checking a phone against a real engine):
//!
//!   cargo run -p lumen-client --example remote -- <data folder> pair      turns the listener on, prints the link
//!   cargo run -p lumen-client --example remote -- <data folder> state     prints remote.get
//!   cargo run -p lumen-client --example remote -- <data folder> thread <text>
//!       starts a thread with the fake agent, waits until it is idle, prints what the engine sent
//!   cargo run -p lumen-client --example remote -- <data folder> off|on    remote.set
//!   cargo run -p lumen-client --example remote -- <data folder> remove <device id>
//!   cargo run -p lumen-client --example remote -- <data folder> relay <address>   sets the relay ("" for none), turns
//!       the listener on, waits until the relay is reached, prints remote.get

use std::{path::PathBuf, time::Duration};

use lumen_client::{Client, ClientEvent, Options};
use lumen_proto::*;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let home = PathBuf::from(&args[0]);
    let opts = Options { home: Some(home), client_name: "remote-check".into(), ..Options::default() };
    let (c, _snap, mut rx) = Client::connect(opts).await.expect("an engine");
    match args[1].as_str() {
        "pair" => {
            let st = c.call::<RemotePairStart>(Empty {}).await.unwrap();
            println!("{}", st.pairing.unwrap().link);
        }
        "relay" => {
            let address = args.get(2).cloned().unwrap_or_default();
            c.call::<RemoteSet>(RemoteSetParams { enabled: Some(true), relay: Some(address.clone()) }).await.unwrap();
            for _ in 0..200 {
                let st = c.call::<RemoteGet>(Empty {}).await.unwrap();
                if address.is_empty() || st.relay.as_ref().is_some_and(|r| r.reach == RelayReach::Online) {
                    println!("{}", serde_json::to_string_pretty(&st).unwrap());
                    return;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            eprintln!("the relay was never reached");
            std::process::exit(1);
        }
        "state" => {
            let st = c.call::<RemoteGet>(Empty {}).await.unwrap();
            println!("{}", serde_json::to_string_pretty(&st).unwrap());
        }
        "remove" => {
            c.call::<DeviceRemove>(IdParams { id: args[2].clone() }).await.unwrap();
            println!("removed {}", args[2]);
        }
        "on" | "off" => {
            let st =
                c.call::<RemoteSet>(RemoteSetParams { enabled: Some(args[1] == "on"), relay: None }).await.unwrap();
            println!("{}", serde_json::to_string(&st).unwrap());
        }
        "thread" => {
            // The fake agent is found a moment after the engine starts.
            for _ in 0..50 {
                let agents = c.call::<Sync>(Empty {}).await.unwrap().agents;
                if agents.iter().any(|a| a.id == "fake" && a.installed) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            let tid = c
                .create_thread(ThreadCreateParams {
                    project_id: None,
                    agent_id: "fake".into(),
                    model: None,
                    effort: None,
                    access: Access::FullAccess,
                    text: args.get(2).cloned().unwrap_or_else(|| "command".into()),
                    worktree: None,
                    base: None,
                    attachments: None,
                    mentions: None,
                })
                .await
                .unwrap();
            println!("thread {tid}");
            c.open_thread(&tid).await.unwrap();
            let mut counts = std::collections::BTreeMap::<String, u32>::new();
            while let Some(ev) = rx.recv().await {
                if let ClientEvent::Event { event, .. } = ev {
                    *counts.entry(event.name().to_string()).or_default() += 1;
                    if let Event::Shell(s) = &event
                        && s.thread.id == tid
                        && s.thread.run == RunState::Idle
                    {
                        break;
                    }
                }
            }
            println!("events seen by this local client: {counts:?}");
        }
        other => eprintln!("unknown: {other}"),
    }
    c.close();
}
