//! Run this test binary as the agent, with no accounts or provider programs.
mod common;
use lumen_client::{Client, Options, PairLink, Target};
use lumen_engine::agents::child::AgentChild;
use lumen_proto::{DeviceHello, DeviceOs, Empty, RemotePairStart};
use std::{io::BufRead, time::Duration};
use tokio::{
    net::{TcpListener, TcpStream},
    time::timeout,
};

#[test]
#[ignore = "fixture launched by quiet_agents_leave_workers_free"]
fn pipe_peer() {
    if std::env::var_os("LUMEN_PIPE_PEER").is_none() {
        return;
    }
    eprintln!("diagnostic");
    println!("READY");
    for line in std::io::stdin().lock().lines() {
        println!("echo {}", line.unwrap());
    }
    println!("EOF");
}

async fn expect(child: &mut AgentChild, wanted: &str) {
    while let Some(line) = child.next_line().await {
        if line == wanted {
            return;
        }
    }
    panic!("missing {} bytes of reply: {:?}", wanted.len(), child.stderr_lines(5));
}

async fn peer() -> AgentChild {
    let mut child = AgentChild::start(
        &std::env::current_exe().unwrap(),
        &["--ignored".into(), "--exact".into(), "pipe_peer".into(), "--nocapture".into()],
        &std::env::current_dir().unwrap(),
        &[("LUMEN_PIPE_PEER".into(), Some("1".into()))],
    )
    .await
    .unwrap();
    expect(&mut child, "READY").await;
    child
}

// Pair and reconnect over Lumen's real remote listener, on the same
// runtime as the waiting processes. Use only a temporary loopback engine.
async fn phone_reconnect() {
    let mut engine = common::Harness::with(|cfg| {
        cfg.remote_bind = std::net::Ipv4Addr::LOCALHOST.into();
        cfg.remote_port = Some(0);
    })
    .await;
    let (local, _, _events) = engine.client().await;
    let state = local.call::<RemotePairStart>(Empty {}).await.unwrap();
    let mut link = PairLink::parse(&state.pairing.unwrap().link).unwrap();
    link.addresses = vec![format!("127.0.0.1:{}", state.port.unwrap())];
    let phone = DeviceHello { name: "Test phone".into(), os: DeviceOs::Android };
    let (first, paired, snapshot, _events) = Client::pair_with(link, phone, Options::default()).await.unwrap();
    first.close();
    let options = Options { target: Target::Remote(paired.target), ..Options::default() };
    let (again, synced, _events) = Client::connect(options).await.unwrap();
    assert_eq!(synced.machines[0].id, snapshot.machines[0].id);
    again.close();
    local.close();
    engine.shutdown().await;
}

#[test]
fn quiet_agents_leave_workers_free() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(8)
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let mut peers = Vec::new();
        for _ in 0..42 {
            let child = timeout(Duration::from_secs(10), peer()).await.expect("agent startup stalled");
            let input = child.input();
            let task = tokio::spawn(async move {
                let mut child = child;
                expect(&mut child, "echo resume").await;
                expect(&mut child, "EOF").await;
                assert_eq!(child.finish().await, Some(0));
                assert_eq!(child.stderr_lines(1), ["diagnostic"]);
            });
            peers.push((input, task));
        }
        timeout(Duration::from_secs(10), async {
            tokio::task::spawn_blocking(|| ()).await.unwrap();
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let _pair = tokio::try_join!(TcpStream::connect(("localhost", port)), listener.accept()).unwrap();
            let mut extra = peer().await;
            let data = "x".repeat(256 * 1024);
            extra.send(data.clone());
            extra.close_input();
            expect(&mut extra, &format!("echo {data}")).await;
            expect(&mut extra, "EOF").await;
            assert_eq!(extra.finish().await, Some(0));
        })
        .await
        .expect("pool, DNS, connection or extra launch stalled");
        timeout(Duration::from_secs(30), phone_reconnect()).await.expect("phone reconnect stalled");
        for (input, _) in &peers {
            input.send("resume".into());
            input.close();
        }
        timeout(Duration::from_secs(15), async {
            for (_, task) in peers {
                task.await.unwrap();
            }
        })
        .await
        .expect("agents did not exit");
    });
}
