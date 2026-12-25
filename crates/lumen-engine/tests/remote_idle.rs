//! The remote listener costs nothing while nothing happens (PLAN.md: 0% CPU idle): with it on, a device connected
//! and no code waiting, the whole test process uses next to no CPU for three seconds, and no timer is held. A test
//! binary of its own, so the process's CPU time is this test's alone.

mod common;

use std::time::Duration;

use common::*;
use lumen_client::{Client, Options, PairLink};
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
    // FILETIME counts 100 ns steps.
    let t = |f: FILETIME| ((u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)) as f64 / 10_000.0;
    t(kernel) + t(user)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_listener_is_idle_when_nothing_happens() {
    let tmp = TempDir::new("remote-idle");
    let mut cfg = config(&tmp.path().join("home"), None);
    cfg.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    cfg.remote_port = Some(0);
    let h = Harness { tmp, running: Some(lumen_engine::start(cfg, Some(0)).await.unwrap()) };
    let (local, _s, _e) = h.client().await;
    let st = local.call::<RemotePairStart>(Empty {}).await.unwrap();
    let mut link = PairLink::parse(&st.pairing.unwrap().link).unwrap();
    link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
    let dev = DeviceHello { name: "Fold".into(), os: DeviceOs::Android };
    let (_d, _p, _snap, _rx) = Client::pair_with(link, dev, Options::default()).await.unwrap();
    // The code was used: its timer is gone.
    assert!(!h.engine().engine.remote_timer_alive());
    tokio::time::sleep(Duration::from_millis(500)).await;
    #[cfg(any(unix, windows))]
    {
        let before = cpu_ms();
        tokio::time::sleep(Duration::from_secs(3)).await;
        let used = cpu_ms() - before;
        // The engine, two clients and the test all live in this process; idle means a few ms at most.
        assert!(used < 30.0, "{used:.1} ms of CPU in 3 s idle");
        eprintln!("idle with the remote listener on and a device connected: {used:.2} ms of CPU in 3 s");
    }
}
