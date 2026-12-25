//! Who listens on a port (PREVIEW.md, "The judge", its second half): whether the program serving a page belongs to
//! the thread, where that can be known.
//!
//! A thread's processes are those in the process group of an agent the engine started in the thread's folder (an
//! agent starts in a group of its own, and what it starts stays in that group unless it leaves on purpose, even after
//! the agent has ended), and those in the session of one of the thread's terminals.
//!
//! - **Linux:** `/proc/net/tcp` and `tcp6` give the listening sockets' inodes; each candidate process's `fd` folder
//!   says which it holds.
//! - **A Mac:** `lsof` (always there, at `/usr/sbin/lsof`) names the processes listening on the port; each one's
//!   group and session are read with `getpgid` and `getsid`.
//! - **Windows and anything else:** not known. The judge then goes by the address alone.

/// What [`who_listens`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listen {
    /// One of the thread's processes listens on it.
    Thread,
    /// Something listens on it, and none of the thread's processes.
    Other,
    /// Nothing that can be seen listens on it.
    Nobody,
    /// This platform cannot tell.
    Unknown,
}

/// Who listens on `port`, given the thread's agents' process groups and its terminals' sessions. Blocking: call it
/// off the runtime's threads.
pub fn who_listens(port: u16, groups: &[i64], sessions: &[i64]) -> Listen {
    imp::who_listens(port, groups, sessions)
}

/// Whether any process is still in group `pgid`.
pub fn group_alive(pgid: i64) -> bool {
    imp::group_alive(pgid)
}

#[cfg(target_os = "linux")]
mod imp {
    use super::Listen;
    use std::collections::HashSet;

    fn listening_inodes(port: u16) -> Option<HashSet<u64>> {
        let mut out = HashSet::new();
        let mut read_any = false;
        for f in ["/proc/net/tcp", "/proc/net/tcp6"] {
            let Ok(text) = std::fs::read_to_string(f) else { continue };
            read_any = true;
            for line in text.lines().skip(1) {
                let cols: Vec<&str> = line.split_whitespace().collect();
                if cols.len() < 10 || cols[3] != "0A" {
                    continue;
                }
                let Some(p) = cols[1].rsplit(':').next().and_then(|h| u16::from_str_radix(h, 16).ok()) else {
                    continue;
                };
                if p == port
                    && let Ok(inode) = cols[9].parse::<u64>()
                {
                    out.insert(inode);
                }
            }
        }
        read_any.then_some(out)
    }

    /// The process group and session of `pid`, from `/proc/<pid>/stat` (fields 5 and 6, after the name).
    fn group_and_session(pid: &str) -> Option<(i64, i64)> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let after = &stat[stat.rfind(')')? + 1..];
        let f: Vec<&str> = after.split_whitespace().collect();
        Some((f.get(2)?.parse().ok()?, f.get(3)?.parse().ok()?))
    }

    pub fn who_listens(port: u16, groups: &[i64], sessions: &[i64]) -> Listen {
        let Some(inodes) = listening_inodes(port) else { return Listen::Unknown };
        if inodes.is_empty() {
            return Listen::Nobody;
        }
        let Ok(dir) = std::fs::read_dir("/proc") else { return Listen::Unknown };
        for e in dir.flatten() {
            let name = e.file_name();
            let Some(pid) = name.to_str().filter(|n| n.bytes().all(|b| b.is_ascii_digit())) else { continue };
            let Some((pg, sid)) = group_and_session(pid) else { continue };
            if !groups.contains(&pg) && !sessions.contains(&sid) {
                continue;
            }
            let Ok(fds) = std::fs::read_dir(format!("/proc/{pid}/fd")) else { continue };
            for fd in fds.flatten() {
                if let Ok(link) = std::fs::read_link(fd.path())
                    && let Some(s) = link.to_str()
                    && let Some(n) = s.strip_prefix("socket:[").and_then(|r| r.strip_suffix(']'))
                    && let Ok(inode) = n.parse::<u64>()
                    && inodes.contains(&inode)
                {
                    return Listen::Thread;
                }
            }
        }
        Listen::Other
    }

    pub fn group_alive(pgid: i64) -> bool {
        // SAFETY: kill with signal 0 only checks; a group that is gone returns an error.
        pgid > 0 && unsafe { libc::kill(-(pgid as libc::pid_t), 0) } == 0
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::Listen;

    pub fn who_listens(port: u16, groups: &[i64], sessions: &[i64]) -> Listen {
        let out = std::process::Command::new("/usr/sbin/lsof")
            .args(["-nP", &format!("-iTCP:{port}"), "-sTCP:LISTEN", "-Fp"])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output();
        let Ok(out) = out else { return Listen::Unknown };
        let text = String::from_utf8_lossy(&out.stdout);
        let pids: Vec<i64> = text.lines().filter_map(|l| l.strip_prefix('p')?.parse().ok()).collect();
        if pids.is_empty() {
            // lsof sees only this user's processes: something of another user's may still listen.
            return Listen::Nobody;
        }
        for pid in pids {
            // SAFETY: getpgid and getsid only read the process table; a pid that is gone returns -1.
            let (pg, sid) = unsafe { (libc::getpgid(pid as libc::pid_t), libc::getsid(pid as libc::pid_t)) };
            if (pg > 0 && groups.contains(&(pg as i64))) || (sid > 0 && sessions.contains(&(sid as i64))) {
                return Listen::Thread;
            }
        }
        Listen::Other
    }

    pub fn group_alive(pgid: i64) -> bool {
        // SAFETY: kill with signal 0 only checks; a group that is gone returns an error.
        pgid > 0 && unsafe { libc::kill(-(pgid as libc::pid_t), 0) } == 0
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod imp {
    use super::Listen;

    pub fn who_listens(_port: u16, _groups: &[i64], _sessions: &[i64]) -> Listen {
        Listen::Unknown
    }

    pub fn group_alive(_pgid: i64) -> bool {
        // Not known: kept until the list is full.
        true
    }
}
