//! A relay costs nothing while nothing happens (PLAN.md: 0% CPU idle): with a relay set, the engine online there and
//! a device connected through it, the whole test process (relay, engine, device) uses next to no CPU for three
//! seconds; and with no relay set, no host connection is kept at all. A test binary of its own, so the process's CPU
//! time is this test's alone.

mod common;

use std::{net::SocketAddr, time::Duration};

use common::*;
use lumen_client::{Client, Options, PairLink, Route};
use lumen_proto::*;

#[cfg(unix)]
fn cpu_ms() -> f64 {
    let mut u: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut u) };
    let t = |v: libc::timeval| v.tv_sec as f64 * 1000.0 + v.tv_usec as f64 / 1000.0;
    t(u.ru_utime) + t(u.ru_stime)
}

#[cfg(windows)]
fn cpu_ms() -> f64 {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let z = || FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exited, mut kernel, mut user) = (z(), z(), z(), z());
    // SAFETY: the current process's pseudo handle and four FILETIMEs that outlive the call.
    let ok = unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) };
    assert!(ok != 0, "GetProcessTimes");
    let t = |f: FILETIME| ((u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)) as f64 / 10_000.0;
    t(kernel) + t(user)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_relay_connected_is_idle_when_nothing_happens() {
    let s = lumen_relay::Settings { listen: SocketAddr::from(([127, 0, 0, 1], 0)), quiet: true, ..Default::default() };
    let server = lumen_relay::Server::bind(s).await.unwrap();
    let relay = format!("ws://{}", server.local_addr().unwrap());
    let (stop, rx) = tokio::sync::oneshot::channel::<()>();
    let task = tokio::spawn(server.run(async {
        let _ = rx.await;
    }));

    let h = Harness::with(|c| {
        c.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
        c.remote_port = Some(0);
    })
    .await;
    let (local, _s, mut ev) = h.client().await;
    // The listener on, no relay: nothing kept for one.
    local.call::<RemoteSet>(RemoteSetParams { enabled: Some(true), relay: None }).await.unwrap();
    assert!(!h.engine().engine.relay_kept());
    local.call::<RemoteSet>(RemoteSetParams { enabled: None, relay: Some(relay) }).await.unwrap();
    ev.until(
        |e| matches!(e, Event::Remote(x) if x.remote.relay.as_ref().is_some_and(|r| r.reach == RelayReach::Online)),
    )
    .await;
    let st = local.call::<RemotePairStart>(Empty {}).await.unwrap();
    let mut link = PairLink::parse(&st.pairing.unwrap().link).unwrap();
    let dead = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap();
    link.addresses = vec![dead.to_string()];
    let dev = DeviceHello { name: "Fold".into(), os: DeviceOs::Android };
    let (d, _p, _snap, _rx) = Client::pair_with(link, dev, Options::default()).await.unwrap();
    assert_eq!(d.route(), Some(Route::Relay));
    assert!(!h.engine().engine.remote_timer_alive());
    tokio::time::sleep(Duration::from_millis(500)).await;
    #[cfg(any(unix, windows))]
    {
        let before = cpu_ms();
        tokio::time::sleep(Duration::from_secs(3)).await;
        let used = cpu_ms() - before;
        assert!(used < 30.0, "{used:.1} ms of CPU in 3 s idle");
        eprintln!("idle with a relay, the engine online there and a device through it: {used:.2} ms of CPU in 3 s");
    }
    d.close();
    let _ = stop.send(());
    let _ = task.await;
}
