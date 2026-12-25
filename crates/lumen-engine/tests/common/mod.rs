#![allow(dead_code)]
//! Shared by the engine's tests: a temp data folder, an engine on port 0 with the fake agent and
//! an empty agent search path (so no real agent can ever be found), and a client.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use lumen_client::{Client, ClientEvent, Options};
use lumen_engine::{Config, Running, proc::Search};
use lumen_proto::*;
use tokio::sync::mpsc::UnboundedReceiver;

/// Round 15, lane github: a stand-in for GitHub on loopback.
pub mod github;

pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> TempDir {
        let base = std::env::var_os("LUMEN_NEXT_TEST_TMP").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let p = base.join(format!("lumen-next-{tag}-{}-{}", std::process::id(), lumen_engine::util::random_chars(8)));
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn config(home: &Path, search: Option<OsString>) -> Config {
    Config {
        fake_agent: true,
        search: Search { path: Some(search.unwrap_or_default()), instance: None },
        // Round 16: the engine never starts a test's MCP server command by itself (tests/mcp_icons.rs turns it on).
        mcp_icons: false,
        // Round 18, lane warm: the other tests check a fresh start as before; `warm_r18.rs` turns keeping on.
        warm: false,
        // Round 23: naming a new thread is one more start of its agent; `naming_r23.rs` turns it on.
        naming: false,
        ..Config::new(home.to_path_buf())
    }
}

pub async fn engine_at(home: &Path) -> Running {
    lumen_engine::start(config(home, None), Some(0)).await.expect("engine starts")
}

pub struct Events(pub UnboundedReceiver<ClientEvent>);

impl Events {
    /// Collects engine events until `f` says stop; panics after 20 s.
    pub async fn until(&mut self, mut f: impl FnMut(&Event) -> bool) -> Vec<Event> {
        let mut seen = Vec::new();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        loop {
            let ev = tokio::time::timeout_at(deadline, self.0.recv())
                .await
                .unwrap_or_else(|_| {
                    if std::env::var_os("LUMEN_NEXT_TEST_EVENTS").is_some() {
                        panic!("timed out; saw {seen:#?}")
                    }
                    panic!("timed out; saw {:?}", seen.iter().map(Event::name).collect::<Vec<_>>())
                })
                .expect("events end");
            if let ClientEvent::Event { event, .. } = ev {
                let stop = f(&event);
                seen.push(event);
                if stop {
                    return seen;
                }
            }
        }
    }

    /// Any client event (including reconnects) until `f` says stop.
    pub async fn until_any(&mut self, mut f: impl FnMut(&ClientEvent) -> bool) -> Vec<ClientEvent> {
        let mut seen = Vec::new();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
        loop {
            let ev = tokio::time::timeout_at(deadline, self.0.recv()).await.expect("timed out").expect("events end");
            let stop = f(&ev);
            seen.push(ev);
            if stop {
                return seen;
            }
        }
    }

    /// What has arrived so far, without waiting.
    pub fn drain(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        while let Ok(ev) = self.0.try_recv() {
            if let ClientEvent::Event { event, .. } = ev {
                out.push(event);
            }
        }
        out
    }

    /// Waits until a thread's run ends (its shell is idle or failed), returns everything seen.
    pub async fn until_idle(&mut self, tid: &str) -> Vec<Event> {
        self.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && matches!(s.thread.run, RunState::Idle | RunState::Failed))).await
    }

    /// Waits until a run of this thread has ended: its shell says it works, then that it is idle again. (A shell that
    /// was idle before the run began, still in the stream, does not count.)
    pub async fn until_run_ends(&mut self, tid: &str) -> Vec<Event> {
        let mut seen = self
            .until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Working))
            .await;
        seen.extend(self.until_idle(tid).await);
        seen
    }

    pub async fn until_pending(&mut self, tid: &str) -> Pending {
        let evs = self.until(|e| matches!(e, Event::Pending(p) if p.thread_id == tid)).await;
        match evs.into_iter().last() {
            Some(Event::Pending(p)) => p.pending,
            _ => unreachable!(),
        }
    }
}

pub struct Harness {
    pub tmp: TempDir,
    pub running: Option<Running>,
}

impl Harness {
    pub async fn new() -> Harness {
        Self::with(|_| {}).await
    }

    /// An engine with its config changed first.
    pub async fn with(change: impl FnOnce(&mut Config)) -> Harness {
        let tmp = TempDir::new("e2e");
        let mut c = config(&tmp.path().join("home"), None);
        change(&mut c);
        let running = lumen_engine::start(c, Some(0)).await.expect("engine starts");
        Harness { tmp, running: Some(running) }
    }

    pub fn home(&self) -> PathBuf {
        self.tmp.path().join("home")
    }

    pub fn engine(&self) -> &Running {
        self.running.as_ref().unwrap()
    }

    /// A client that has seen the fake agent detected.
    pub async fn client(&self) -> (Client, Snapshot, Events) {
        let opts = Options { home: Some(self.home()), client_name: "test".into(), ..Options::default() };
        let (c, mut snap, rx) = Client::connect(opts).await.expect("client connects");
        let mut ev = Events(rx);
        let ready = |a: &[Agent]| a.iter().any(|a| a.id == "fake" && a.installed);
        if !ready(&snap.agents) {
            let evs = ev.until(|e| matches!(e, Event::Agents(a) if ready(&a.agents))).await;
            if let Some(Event::Agents(a)) = evs.last() {
                snap.agents = a.agents.clone();
            }
        }
        (c, snap, ev)
    }

    pub async fn shutdown(&mut self) {
        if let Some(r) = self.running.take() {
            r.shutdown().await;
        }
    }

    /// A folder made into a git repository with one commit.
    pub fn repo(&self, name: &str) -> PathBuf {
        let dir = self.tmp.path().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        // The engine's own git reads the system's config, and Git for Windows turns core.autocrlf on there: the tests
        // compare exact bytes, so this repository keeps line ends as written (checkpoints.rs tests autocrlf on).
        if cfg!(windows) {
            git(&dir, &["config", "core.autocrlf", "false"]);
        }
        std::fs::write(dir.join("README.md"), "# A project\n\nHello.\n").unwrap();
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "first"]);
        dir
    }
}

pub fn git(dir: &Path, args: &[&str]) {
    let st = Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status()
        .unwrap();
    assert!(st.success(), "git {args:?}");
}

/// Whether a process with this pid is running.
pub fn alive(pid: u64) -> bool {
    #[cfg(unix)]
    {
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    }
    #[cfg(windows)]
    {
        let system = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let out = Command::new(system.join("System32").join("tasklist.exe"))
            .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).contains(&format!("\"{pid}\""))
    }
}

/// Asserts that only this user can read the file: mode 0600 on Unix; on Windows an access list of one entry, this
/// user's, that is not inherited from the folder.
pub fn assert_private(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{}", path.display());
    }
    #[cfg(windows)]
    {
        let system = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let out = Command::new(system.join("System32").join("icacls.exe")).arg(path).output().unwrap();
        assert!(out.status.success(), "icacls {}", path.display());
        let text = String::from_utf8_lossy(&out.stdout).to_lowercase();
        // One line per entry: "<path> DOMAIN\user:(F)", then "DOMAIN\other:(I)(RX)" and so on.
        let entries: Vec<&str> = text.lines().filter(|l| l.contains(":(")).collect();
        let me = format!(
            "{}\\{}:",
            std::env::var("USERDOMAIN").unwrap_or_default(),
            std::env::var("USERNAME").unwrap_or_default()
        )
        .to_lowercase();
        assert!(
            entries.len() == 1 && entries[0].contains(&me) && !entries[0].contains("(i)"),
            "{}: {text}",
            path.display()
        );
    }
}

/// Waits up to 6 s for every pid to be gone.
pub async fn until_gone(pids: &[u64]) {
    let t0 = std::time::Instant::now();
    while pids.iter().any(|p| alive(*p)) {
        assert!(
            t0.elapsed() < Duration::from_secs(6),
            "still running: {:?}",
            pids.iter().filter(|p| alive(**p)).collect::<Vec<_>>()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

pub fn create(project: Option<&str>, access: Access, text: &str) -> ThreadCreateParams {
    ThreadCreateParams {
        project_id: project.map(str::to_string),
        agent_id: "fake".into(),
        model: None,
        effort: None,
        access,
        text: text.into(),
        worktree: None,
        base: None,
        attachments: None,
        mentions: None,
    }
}

pub fn shells<'a>(evs: &'a [Event], tid: &str) -> Vec<&'a ThreadShell> {
    evs.iter()
        .filter_map(|e| if let Event::Shell(s) = e { Some(&s.thread) } else { None })
        .filter(|s| s.id == tid)
        .collect()
}

/// r17-subagents: the last reply read whole across the parts it went on in after a sub-agent handed back (each part's
/// last version, in order): their texts one after another, their steps together, the last part's state and the rest.
#[allow(dead_code)]
pub fn whole_reply(evs: &[Event]) -> Option<AgentEntry> {
    let mut parts: Vec<AgentEntry> = Vec::new();
    for e in evs {
        if let Event::Entry(EntryEvent { entry: Entry::Agent(a), .. }) = e {
            match parts.iter_mut().find(|p| p.id == a.id) {
                Some(p) => *p = a.clone(),
                None => parts.push(a.clone()),
            }
        }
    }
    whole_of(parts)
}

/// [`whole_reply`] from a thread's entries as it opens.
#[allow(dead_code)]
pub fn whole_reply_in(entries: &[Entry]) -> Option<AgentEntry> {
    let mut parts = Vec::new();
    for e in entries {
        match e {
            Entry::Agent(a) => parts.push(a.clone()),
            Entry::User(_) => parts.clear(),
            _ => {}
        }
    }
    whole_of(parts)
}

fn whole_of(parts: Vec<AgentEntry>) -> Option<AgentEntry> {
    let last = parts.len().checked_sub(1)?;
    // The parts of the last reply: the last one and those before it that went on.
    let mut first = last;
    while first > 0 && parts[first - 1].goes_on {
        first -= 1;
    }
    let mut whole = parts[last].clone();
    whole.text = parts[first..=last].iter().map(|p| p.text.as_str()).collect();
    whole.steps = parts[first..=last].iter().flat_map(|p| p.steps.clone()).collect();
    Some(whole)
}

pub fn last_agent_entry(evs: &[Event]) -> Option<AgentEntry> {
    evs.iter().rev().find_map(|e| match e {
        Event::Entry(EntryEvent { entry: Entry::Agent(a), .. }) => Some(a.clone()),
        _ => None,
    })
}

/// A folder with the stand-in agent program installed under agents' names.
pub struct StandIn {
    pub dir: PathBuf,
}

impl StandIn {
    pub fn new(parent: &Path, names: &[&str]) -> StandIn {
        let dir = parent.join("agents bin");
        std::fs::create_dir_all(&dir).unwrap();
        let exe = PathBuf::from(env!("CARGO_BIN_EXE_lumen-standin"));
        for n in names {
            #[cfg(unix)]
            std::os::unix::fs::symlink(&exe, dir.join(n)).unwrap();
            #[cfg(windows)]
            std::fs::copy(&exe, dir.join(format!("{n}.exe"))).unwrap();
        }
        StandIn { dir }
    }

    pub fn script(&self, name: &str, script: serde_json::Value) {
        std::fs::write(self.dir.join(format!("{name}.script.json")), script.to_string()).unwrap();
        let _ = std::fs::remove_file(self.dir.join(format!("{name}.count")));
        let _ = std::fs::remove_file(self.dir.join(format!("{name}.log.jsonl")));
    }

    pub fn log(&self, name: &str) -> Vec<serde_json::Value> {
        std::fs::read_to_string(self.dir.join(format!("{name}.log.jsonl")))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect()
    }

    pub fn argv(&self, name: &str, start: usize) -> Vec<String> {
        self.log(name)
            .into_iter()
            .find(|e| e["start"] == start)
            .map(|e| e["argv"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect())
            .unwrap_or_default()
    }

    /// The pids of the processes the stand-in started with `{"spawn": ms}`.
    pub fn spawned(&self, name: &str) -> Vec<u64> {
        self.log(name).iter().filter_map(|e| e["spawned"].as_u64()).collect()
    }

    pub fn stdin(&self, name: &str) -> Vec<serde_json::Value> {
        self.log(name)
            .into_iter()
            .filter_map(|e| e["stdin"].as_str().and_then(|s| serde_json::from_str(s).ok()))
            .collect()
    }
}

impl Harness {
    /// An engine whose agent search path is the stand-in's folder.
    pub async fn with_agents(standin: &StandIn, tmp: TempDir) -> Harness {
        let cfg = config(&tmp.path().join("home"), Some(standin.dir.clone().into_os_string()));
        let running = lumen_engine::start(cfg, Some(0)).await.expect("engine starts");
        Harness { tmp, running: Some(running) }
    }

    /// A client that has seen `agent` detected.
    pub async fn client_for(&self, agent: &str) -> (Client, Snapshot, Events) {
        let (c, snap, mut ev) = self.client().await;
        let ready = |a: &[Agent]| a.iter().any(|x| x.id == agent && x.installed);
        let mut snap = snap;
        if !ready(&snap.agents) {
            let evs = ev.until(|e| matches!(e, Event::Agents(a) if ready(&a.agents))).await;
            if let Some(Event::Agents(a)) = evs.last() {
                snap.agents = a.agents.clone();
            }
        }
        (c, snap, ev)
    }
}

/// A member phone on the real paired transport. Keep test traffic on loopback.
pub async fn paired_android(local: &lumen_client::Client) -> (lumen_client::Client, Events) {
    let st = local.call::<lumen_proto::RemotePairStart>(lumen_proto::Empty {}).await.unwrap();
    let mut link = lumen_client::PairLink::parse(&st.pairing.unwrap().link).unwrap();
    link.addresses = vec![format!("127.0.0.1:{}", st.port.unwrap())];
    let device = lumen_proto::DeviceHello { name: "Test phone".into(), os: lumen_proto::DeviceOs::Android };
    let (phone, _, _, events) = lumen_client::Client::pair_with(link, device, Default::default()).await.unwrap();
    (phone, Events(events))
}

/// Run a provider's own driver through both turns. The helper is local to
/// the test engine so every driver receives the same completion.
pub async fn assert_helper_followup(h: &Harness, agent: &str) {
    let (c, _, _) = h.client_for(agent).await;
    let mut p = create(None, Access::Auto, "Check the result. @Fast say hi");
    p.agent_id = agent.into();
    p.mentions = Some(vec![Mention::model("fake", "fast", "Fast")]);
    let tid = c.create_thread(p).await.unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(25);
    loop {
        let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
        let entries = &d.entries;
        if let Some(Entry::Agent(last)) = entries.last() {
            assert_ne!(last.state, AgentEntryState::Failed, "{agent}: {:?}", last.failure);
            // A provider may write tools and final text in separate parts.
            let wake = entries.iter().rposition(|e| matches!(e, Entry::Notice(n) if n.notice == Notice::HelpersTold));
            if let Some(i) = wake
                && last.state == AgentEntryState::Done
                && !last.goes_on
            {
                let Entry::Notice(n) = &entries[i] else { unreachable!() };
                let reply = whole_reply_in(&entries[i + 1..]).unwrap();
                assert_eq!(last.agent_id, agent);
                assert!(!reply.text.trim().is_empty());
                let reports = n.helpers.as_deref().unwrap();
                assert_eq!(reports.len(), 1);
                assert_eq!(reports[0].outcome, HelperOutcome::Finished);
                let step = entries
                    .iter()
                    .filter_map(|e| match e {
                        Entry::Agent(a) => a.steps.iter().find(|s| s.thread == reports[0].thread_id),
                        _ => None,
                    })
                    .next()
                    .unwrap();
                assert_eq!(step.state, StepState::Ok);
                let pos = step.result_at.as_ref().unwrap();
                assert!(pos.at <= last.at && pos.entry_id.as_ref() != Some(&last.id));
                return;
            }
        }
        assert!(tokio::time::Instant::now() < deadline, "{agent}: {entries:?}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
