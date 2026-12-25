//! Round 16 (recover): the engine notices its own stall and recovers from it.
//!
//! An engine can stop answering while its process lives on: its runtime's two threads blocked by work that should
//! have gone to the blocking pool (a keystore that waits for a person, a disk that hangs), or its state's lock held
//! and never let go (a deadlock: round 9's `thread.sendNow` was one). Every device then waits for ever, and nothing
//! said why. The watchdog is a plain thread of its own, outside the runtime, so it runs when the runtime doesn't:
//!
//! - every few seconds it looks whether a beat the runtime makes has moved on, and whether the state's lock is free
//!   or has been held, by the same taker, since the last look (`Engine::lock` notes where each taker is);
//! - stalled that long ([`stall_after`], a minute), it says so in the log with what held it (`src/run.rs:412`), keeps a
//!   crash record and a word for Health's list at the next start, and ends the engine so it starts again: under the
//!   app or a service with 75 (the one that started it starts it again; the app's bridge starts any engine of its
//!   own that ends), alone by starting itself again.
//!
//! It is started only by the engine's own program (`main.rs`), never by a test's engine.

use std::{
    panic::Location,
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicPtr, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use crate::engine::Engine;

static TAKER: AtomicPtr<Location<'static>> = AtomicPtr::new(std::ptr::null_mut());
/// A count of takes: a lock seen held twice with the same count was held the whole time between.
static TAKES: AtomicU64 = AtomicU64::new(0);
static BEAT: AtomicU64 = AtomicU64::new(0);
static BASE: OnceLock<Instant> = OnceLock::new();

/// `Engine::lock` says who took the state's lock.
#[inline]
pub fn took(at: &'static Location<'static>) {
    TAKER.store(at as *const Location<'static> as *mut Location<'static>, Ordering::Relaxed);
    TAKES.fetch_add(1, Ordering::Relaxed);
}

/// Where the state's lock was last taken: while it is held, the one holding it.
pub fn holder() -> Option<String> {
    let p = TAKER.load(Ordering::Relaxed);
    if p.is_null() {
        return None;
    }
    // SAFETY: only `&'static Location` pointers are ever stored.
    let l: &'static Location<'static> = unsafe { &*p };
    let f = l.file().replace('\\', "/");
    let f = f.rfind("/src/").map(|i| f[i + 1..].to_string()).unwrap_or(f);
    Some(format!("{f}:{}", l.line()))
}

/// How long a stall lasts before the engine is started again: a minute (`LUMEN_NEXT_STALL_SECS`, 3 to 600, for the
/// checks).
pub fn stall_after() -> Duration {
    let s = std::env::var("LUMEN_NEXT_STALL_SECS").ok().and_then(|v| v.parse::<u64>().ok()).filter(|s| (3..=600).contains(s));
    Duration::from_secs(s.unwrap_or(60))
}

/// The checks' own way to stall an engine (`test.stall`): only with `LUMEN_NEXT_TEST_STALL=1` in its environment.
pub fn test_hooks() -> bool {
    std::env::var("LUMEN_NEXT_TEST_STALL").is_ok_and(|v| v == "1")
}

/// What the engine does when it has stalled.
pub enum Again {
    /// Under the app: end with this code; the app's bridge starts it again.
    Code(u8),
    /// Under a service: as after an update, the service manager is asked to start it again, then it ends with 75.
    Service,
    /// Alone: start this program again with the same arguments, then end.
    Program(PathBuf),
}

/// Starts the beat on the runtime and the watchdog's own thread.
pub fn start(engine: Arc<Engine>, again: Again) {
    BASE.get_or_init(Instant::now);
    let every = (stall_after() / 12).clamp(Duration::from_millis(250), Duration::from_secs(5));
    tokio::spawn(async move {
        loop {
            BEAT.fetch_add(1, Ordering::Relaxed);
            tokio::time::sleep(every).await;
        }
    });
    let home = engine.home.clone();
    let weak = Arc::downgrade(&engine);
    drop(engine);
    let _ = std::thread::Builder::new().name("lumen-watchdog".into()).stack_size(128 * 1024).spawn(move || {
        let need = (stall_after().as_millis() / every.as_millis()).max(2) as u32;
        let (mut beat, mut takes) = (BEAT.load(Ordering::Relaxed), u64::MAX);
        let (mut quiet, mut held) = (0u32, 0u32);
        loop {
            std::thread::sleep(every);
            let Some(engine) = weak.upgrade() else { return };
            // A look counts only once the runtime has had a whole interval: a computer that slept wakes with both
            // the runtime and this thread behind, and the next beat comes at once.
            let now = BEAT.load(Ordering::Relaxed);
            quiet = if now == beat { quiet + 1 } else { 0 };
            beat = now;
            let t = TAKES.load(Ordering::Relaxed);
            held = if !engine.state_free() && t == takes { held + 1 } else { 0 };
            takes = t;
            if quiet < need && held < need {
                continue;
            }
            let secs = (every * quiet.max(held)).as_secs();
            let what = if held >= need {
                format!("its state was held for {secs} s by {}", holder().unwrap_or_else(|| "something".into()))
            } else {
                format!("it did no work for {secs} s (its runtime was blocked)")
            };
            let words = format!("Lumen's engine stopped answering: {what}. It was started again by itself.");
            eprintln!("lumen-engine: the watchdog: {words}");
            let _ = crate::setup::crash::write(&home.join(crate::setup::crash::DIR), &format!("stalled: {what}"), holder());
            let _ = std::fs::write(
                home.join(crate::setup::recover::STALLED),
                serde_json::json!({ "words": words, "at": crate::util::now_ms() }).to_string(),
            );
            // engine.json says where an engine is: this one is going, and the next writes its own.
            crate::server::remove_engine_file(&home);
            match &again {
                Again::Code(c) => std::process::exit(i32::from(*c)),
                Again::Service => {
                    crate::service::ask_windows_to_start_again();
                    std::process::exit(i32::from(crate::update::RESTART_CODE));
                }
                Again::Program(p) => {
                    // The lock on the data folder goes with this process; the new one waits a moment for it.
                    let _ = std::process::Command::new(p).args(std::env::args_os().skip(1)).spawn();
                    std::process::exit(0);
                }
            }
        }
    });
}

/// `test.stall {how, ms}`: `line` waits on the request's own line; `lock` holds the state's lock; `runtime` blocks
/// every thread of the runtime. Each for `ms` (at most ten minutes).
pub(crate) async fn test_stall(engine: &Arc<Engine>, p: &serde_json::Value) -> Result<serde_json::Value, String> {
    let ms = p.get("ms").and_then(serde_json::Value::as_u64).unwrap_or(1000).min(600_000);
    match p.get("how").and_then(serde_json::Value::as_str).unwrap_or("line") {
        "line" => tokio::time::sleep(Duration::from_millis(ms)).await,
        "lock" => {
            let e = engine.clone();
            std::thread::spawn(move || {
                let _g = e.lock();
                std::thread::sleep(Duration::from_millis(ms));
            });
        }
        "runtime" => {
            for _ in 0..8 {
                tokio::spawn(async move { std::thread::sleep(Duration::from_millis(ms)) });
            }
        }
        other => return Err(format!("no stall {other}")),
    }
    Ok(serde_json::json!({}))
}
