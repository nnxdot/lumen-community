//! Engine idle CPU with two linked computers and nothing happening (SET.md): the keepalive's cost at the real timing
//! (a ping every 4 minutes), in a test binary of its own so no other test's timing or work is in it. Linux only (it
//! reads /proc).

mod common;

#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_linked_computers_idle() {
    use std::time::Duration;

    use common::*;
    use lumen_client::{Client, Options, PairLink};
    use lumen_proto::*;

    let tmp = TempDir::new("setidle");
    let mut engines = Vec::new();
    let mut locals = Vec::new();
    for name in ["Alpha", "Bravo"] {
        let home = tmp.path().join(name);
        let mut cfg = config(&home, None);
        cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
        cfg.remote_port = Some(0);
        engines.push(lumen_engine::start(cfg, Some(0)).await.unwrap());
        let opts = Options { home: Some(home), client_name: "test".into(), ..Options::default() };
        let (c, _s, _rx) = Client::connect(opts).await.unwrap();
        locals.push(c);
    }
    let st: RemoteState = locals[0].call::<RemotePairStart>(Empty {}).await.unwrap();
    let mut link = PairLink::parse(&st.pairing.unwrap().link).unwrap();
    link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
    let _: SetState = locals[1].call::<SetJoin>(SetJoinParams { link: link.to_link() }).await.unwrap();
    let b = engines[1].engine.set_me().unwrap().member_id;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while !matches!(engines[0].engine.set_linked(&b), Some(lumen_engine::set::LinkState::Direct)) {
        assert!(tokio::time::Instant::now() < deadline, "linked");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    // The apps' connections go, as an app in the background would; the link stays.
    for c in &locals {
        c.close();
    }
    tokio::time::sleep(Duration::from_secs(3)).await;
    fn cpu() -> f64 {
        let s = std::fs::read_to_string("/proc/self/stat").unwrap();
        let after = &s[s.rfind(')').unwrap() + 2..];
        let f: Vec<&str> = after.split(' ').collect();
        (f[11].parse::<f64>().unwrap() + f[12].parse::<f64>().unwrap()) / 100.0
    }
    let (t0, c0) = (std::time::Instant::now(), cpu());
    tokio::time::sleep(Duration::from_secs(20)).await;
    let (dt, dc) = (t0.elapsed().as_secs_f64(), cpu() - c0);
    println!(
        "IDLE: two linked engines in one process used {dc:.3} s of CPU in {dt:.1} s ({:.3}% of one CPU)",
        dc / dt * 100.0
    );
    assert!(matches!(engines[0].engine.set_linked(&b), Some(lumen_engine::set::LinkState::Direct)), "still linked");
    assert!(dc / dt < 0.005, "two idle linked engines use under 0.5% of a CPU");
    for e in engines {
        e.shutdown().await;
    }
}
