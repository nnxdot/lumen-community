//! Keeping the computer awake while agents work (PROTOCOL-2.md, "Keeping the computer awake"; the current Lumen's
//! Keep Awake While Agents Work). While a run task lives (an agent works, or waits on the person) and the setting is
//! on, idle sleep is held off: a Mac's `caffeinate -i -w <this engine>`, Windows' `SetThreadExecutionState` on a
//! thread of its own, Linux's `systemd-inhibit` where it is installed. It is let go the moment no run is alive and when
//! the setting goes off; nothing runs while nothing works.

use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

/// The hold, as it is.
pub struct Awake {
    /// The setting (`keepAwake`, absent: on).
    on: AtomicBool,
    /// Really hold the computer awake (an engine run as a program); off in tests, which only see `held`.
    real: bool,
    hold: Mutex<Option<Hold>>,
}

/// What holds the computer awake while it lives.
struct Hold {
    #[cfg(not(windows))]
    child: Option<std::process::Child>,
    #[cfg(windows)]
    release: Option<std::sync::mpsc::Sender<()>>,
}

impl Drop for Hold {
    fn drop(&mut self) {
        #[cfg(not(windows))]
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        #[cfg(windows)]
        if let Some(tx) = self.release.take() {
            let _ = tx.send(());
        }
    }
}

impl Awake {
    pub fn new(real: bool, on: bool) -> Awake {
        Awake { on: AtomicBool::new(on), real, hold: Mutex::new(None) }
    }

    /// Whether the computer is held awake now.
    pub fn held(&self) -> bool {
        self.hold.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    /// The setting changed; `alive`: the run tasks alive now.
    pub fn set_on(&self, on: bool, alive: &AtomicUsize) {
        self.on.store(on, Ordering::SeqCst);
        self.follow(alive);
    }

    /// Holds or lets go, as the run tasks alive (`alive`, read under the hold's lock, so the last caller decides
    /// from the last count) and the setting say.
    pub fn follow(&self, alive: &AtomicUsize) {
        let mut h = self.hold.lock().unwrap_or_else(|e| e.into_inner());
        let want = alive.load(Ordering::SeqCst) > 0 && self.on.load(Ordering::SeqCst);
        match (want, h.is_some()) {
            (true, false) => *h = Some(if self.real { start() } else { empty() }),
            (false, true) => *h = None,
            _ => {}
        }
    }
}

#[cfg(not(windows))]
fn empty() -> Hold {
    Hold { child: None }
}
#[cfg(windows)]
fn empty() -> Hold {
    Hold { release: None }
}

/// A Mac: `caffeinate -i` (idle sleep), which also ends by itself if this engine ends (`-w`).
#[cfg(target_os = "macos")]
fn start() -> Hold {
    let pid = std::process::id().to_string();
    let child = std::process::Command::new("/usr/bin/caffeinate")
        .args(["-i", "-w", &pid])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| eprintln!("lumen-engine: keeping the computer awake: {e}"))
        .ok();
    Hold { child }
}

/// Linux: `systemd-inhibit` holding idle and sleep while a program of its own waits; nothing where it is not
/// installed (a computer without systemd).
#[cfg(all(unix, not(target_os = "macos")))]
fn start() -> Hold {
    let Some(inhibit) = crate::proc::Search::default().find("systemd-inhibit") else { return Hold { child: None } };
    let child = std::process::Command::new(inhibit)
        .args(["--what=idle:sleep", "--who=Lumen", "--why=An agent is working", "--mode=block", "sleep", "infinity"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok();
    Hold { child }
}

/// Windows: the system stays on while a thread of ours says so; it says so until it is told to let go.
#[cfg(windows)]
fn start() -> Hold {
    use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let _ = std::thread::Builder::new().name("lumen-awake".into()).spawn(move || {
        // SAFETY: a plain call with flags; it changes only this thread's execution state.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
        let _ = rx.recv();
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    });
    Hold { release: Some(tx) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_holds_only_while_working_and_on() {
        let a = Awake::new(false, true);
        let n = AtomicUsize::new(0);
        a.follow(&n);
        assert!(!a.held());
        n.store(1, Ordering::SeqCst);
        a.follow(&n);
        assert!(a.held());
        a.set_on(false, &n);
        assert!(!a.held(), "off lets go though an agent works");
        a.set_on(true, &n);
        assert!(a.held());
        n.store(0, Ordering::SeqCst);
        a.follow(&n);
        assert!(!a.held(), "nothing works: let go");
    }
}
