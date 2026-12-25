//! Idle costs, alone in their own process so no other test's work is counted.

mod common;

use std::time::Duration;

use common::*;
use lumen_relay_link::dial;

#[cfg(unix)]
fn cpu_time() -> Duration {
    // SAFETY: getrusage fills the struct it is given.
    let usage = unsafe {
        let mut u = std::mem::zeroed::<libc::rusage>();
        libc::getrusage(libc::RUSAGE_SELF, &mut u);
        u
    };
    let tv = |t: libc::timeval| Duration::new(t.tv_sec as u64, t.tv_usec as u32 * 1000);
    tv(usage.ru_utime) + tv(usage.ru_stime)
}

#[cfg(windows)]
fn cpu_time() -> Duration {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let z = || FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exited, mut kernel, mut user) = (z(), z(), z(), z());
    // SAFETY: the current process's pseudo handle and four FILETIMEs that outlive the call.
    let ok = unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) };
    assert!(ok != 0, "GetProcessTimes");
    // FILETIME counts 100 ns steps.
    let t =
        |f: FILETIME| Duration::from_nanos(((u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)) * 100);
    t(kernel) + t(user)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_timers_when_nothing_is_connected_and_no_cpu_when_idle() {
    let relay = TestRelay::start(|s| {
        s.device_connects_per_minute = 0;
        s.host_sockets_per_address = 0;
    })
    .await;
    let s = relay.stats.now();
    assert_eq!((s.connections, s.timers), (0, 0));

    let mut hosts = Vec::new();
    let mut streams = Vec::new();
    for _ in 0..30 {
        let (id, h) = echo_host(relay.relay()).await;
        streams.push(dial(&relay.relay(), &id).await.unwrap());
        hosts.push(h);
    }
    let s = relay.stats.now();
    assert_eq!((s.hosts, s.streams), (30, 30));
    // One timer for each control socket's silence and each stream's idle time; none of them wakes before its
    // deadline.
    assert_eq!(s.timers, 60);
    #[cfg(any(unix, windows))]
    {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let before = cpu_time();
        tokio::time::sleep(Duration::from_secs(3)).await;
        let used = cpu_time() - before;
        eprintln!("CPU in 3 s idle with 30 hosts and 30 streams (relay, hosts and devices together): {used:?}");
        assert!(used < Duration::from_millis(60), "{used:?}");
    }

    for h in hosts {
        h.abort();
    }
    drop(streams);
    wait_until("nothing connected", || relay.stats.now().connections == 0).await;
    let s = relay.stats.now();
    assert_eq!((s.hosts, s.streams, s.waiting, s.timers), (0, 0, 0, 0));
    assert_eq!(s.host_entries, 0, "nothing kept for hosts that used no bytes");
}
