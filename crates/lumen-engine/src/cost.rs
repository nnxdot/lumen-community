//! `engine.cost` (round 5, lane p6; PROTOCOL-2.md "What a process costs"): what a process on this computer has spent so
//! far, for About's live line. Read only when asked: no timer, nothing kept between asks. The CPU time is the
//! process's own user and system time since it started; the caller works out a share from two readings. Memory is what
//! the process holds in RAM now (its resident set; Windows' working set).

use lumen_proto::Cost;

/// The process `pid`'s cost now, or `None` where it cannot be read (gone, or not this user's on Windows).
pub fn read(pid: u32) -> Option<Cost> {
    imp::read(pid)
}

#[cfg(target_os = "linux")]
mod imp {
    use lumen_proto::Cost;

    pub fn read(pid: u32) -> Option<Cost> {
        // /proc/<pid>/stat: the second field is the name in parentheses (it may hold spaces), so the fields are
        // counted from the last ')'. utime and stime are the 14th and 15th fields, in clock ticks.
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let rest = &stat[stat.rfind(')')? + 2..];
        let f: Vec<&str> = rest.split_whitespace().collect();
        let (ut, st): (u64, u64) = (f.get(11)?.parse().ok()?, f.get(12)?.parse().ok()?);
        // SAFETY: sysconf only reads a system constant.
        let (tick, page) = unsafe { (libc::sysconf(libc::_SC_CLK_TCK), libc::sysconf(libc::_SC_PAGESIZE)) };
        if tick <= 0 || page <= 0 {
            return None;
        }
        let statm = std::fs::read_to_string(format!("/proc/{pid}/statm")).ok()?;
        let resident: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
        Some(Cost { cpu_ms: (ut + st) * 1000 / tick as u64, mem_bytes: resident * page as u64 })
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use lumen_proto::Cost;

    pub fn read(pid: u32) -> Option<Cost> {
        // SAFETY: proc_pidinfo fills a zeroed proc_taskinfo of its own size, and mach_timebase_info a zeroed pair;
        // both only read the process table.
        unsafe {
            let mut ti: libc::proc_taskinfo = std::mem::zeroed();
            let size = std::mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
            let n = libc::proc_pidinfo(pid as libc::c_int, libc::PROC_PIDTASKINFO, 0, (&raw mut ti).cast(), size);
            if n != size {
                return None;
            }
            // The times are in Mach's own units: nanoseconds on Intel, ticks on Apple silicon.
            #[allow(deprecated)]
            let mut tb: libc::mach_timebase_info = std::mem::zeroed();
            #[allow(deprecated)]
            let ok = libc::mach_timebase_info(&raw mut tb) == 0 && tb.denom != 0;
            let (numer, denom) = if ok { (tb.numer as u128, tb.denom as u128) } else { (1, 1) };
            let ns = (ti.pti_total_user as u128 + ti.pti_total_system as u128) * numer / denom;
            Some(Cost { cpu_ms: (ns / 1_000_000) as u64, mem_bytes: ti.pti_resident_size })
        }
    }
}

#[cfg(windows)]
mod imp {
    use lumen_proto::Cost;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, FILETIME},
        System::{
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    };

    pub fn read(pid: u32) -> Option<Cost> {
        // SAFETY: plain Win32 calls on a handle opened here, read-only, and closed before returning; the structures
        // are zeroed and passed with their own sizes.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let z = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
            let (mut c, mut e, mut k, mut u) = (z, z, z, z);
            let times = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) != 0;
            let mut m: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            m.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            let mem = K32GetProcessMemoryInfo(h, &mut m, m.cb) != 0;
            CloseHandle(h);
            if !times || !mem {
                return None;
            }
            // FILETIME counts 100 ns.
            let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
            Some(Cost { cpu_ms: (t(k) + t(u)) / 10_000, mem_bytes: m.WorkingSetSize as u64 })
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod imp {
    pub fn read(_pid: u32) -> Option<lumen_proto::Cost> {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn this_process_has_a_cost() {
        let a = super::read(std::process::id()).expect("this process can be read");
        assert!(a.mem_bytes > 1024 * 1024, "{a:?}");
        // Some work, then the time spent can only have grown.
        let mut x = 0u64;
        for i in 0..20_000_000u64 {
            x = x.wrapping_add(i * i);
        }
        std::hint::black_box(x);
        let b = super::read(std::process::id()).unwrap();
        assert!(b.cpu_ms >= a.cpu_ms, "{a:?} {b:?}");
    }

    #[test]
    fn a_process_that_is_not_there_has_none() {
        assert!(super::read(u32::MAX - 7).is_none());
    }
}
