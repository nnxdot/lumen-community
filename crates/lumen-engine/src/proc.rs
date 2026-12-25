//! Finding, starting and stopping agent programs on every platform.
//!
//! - A program is looked up on the search path (with `PATHEXT` on Windows, so npm's `claude.cmd`
//!   is found), then in a few places installers use.
//! - A child starts in a process group of its own (Unix) or a new process group with no console
//!   window (Windows), with its standard streams piped.
//! - Stopping ends the whole tree: the group on Unix, a Job Object on Windows (`taskkill /T` if Windows gave none).

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use tokio::process::{Child, Command};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// Where programs are looked for. `path` replaces the system's search path when set (tests use
/// it so that no real agent can ever be found).
#[derive(Debug, Clone, Default)]
pub struct Search {
    pub path: Option<OsString>,
    /// r11-more (`agents/instance.rs`): another instance of an agent: its own program and config folder.
    pub instance: Option<std::sync::Arc<InstanceRun>>,
}

/// What another instance of an agent runs with: its own program (where it has one) for its agent's program names,
/// and its config folder in its agent's variables, added to everything its agent starts.
#[derive(Debug, Clone, PartialEq)]
pub struct InstanceRun {
    pub base: String,
    pub id: String,
    pub program: Option<PathBuf>,
    pub env: Vec<(String, String)>,
    /// r13-agents (`agent_env.rs`): the agent's own environment values, first, so its config folder's variables win.
    pub own: Vec<(String, String)>,
}

impl Search {
    /// From `LUMEN_NEXT_AGENT_PATH`, when it is set.
    pub fn from_env() -> Search {
        Search { path: std::env::var_os("LUMEN_NEXT_AGENT_PATH"), instance: None }
    }

    /// The same search for another instance of an agent. Its own values, given before (`with_own`), stay.
    pub fn for_instance(&self, run: std::sync::Arc<InstanceRun>) -> Search {
        let run = match &self.instance {
            Some(was) if was.id == run.id && !was.own.is_empty() && run.own.is_empty() => {
                std::sync::Arc::new(InstanceRun { own: was.own.clone(), ..(*run).clone() })
            }
            _ => run,
        };
        Search { path: self.path.clone(), instance: Some(run) }
    }

    /// r13-agents: the same search with an agent's own environment values, `(key, value, secret)`, for every program
    /// it starts (an agent's first instance is given them as an instance of itself with no folder or program).
    pub fn with_own(&self, agent: &str, own: Vec<(String, String, bool)>) -> Search {
        if own.is_empty() {
            return self.clone();
        }
        let own: Vec<(String, String)> = own.into_iter().map(|(k, v, _)| (k, v)).collect();
        let run = match &self.instance {
            Some(i) => InstanceRun { own, ..(**i).clone() },
            None => InstanceRun {
                base: lumen_proto::base_of(agent).to_string(),
                id: agent.to_string(),
                program: None,
                env: vec![],
                own,
            },
        };
        Search { path: self.path.clone(), instance: Some(std::sync::Arc::new(run)) }
    }

    /// The variables an instance's programs start with: the agent's own values, then an instance's config folder
    /// (none for an agent's first instance with no values).
    pub fn instance_env(&self) -> Vec<(String, Option<String>)> {
        self.instance
            .as_ref()
            .map(|i| i.own.iter().chain(&i.env).map(|(k, v)| (k.clone(), Some(v.clone()))).collect())
            .unwrap_or_default()
    }

    pub fn find(&self, name: &str) -> Option<PathBuf> {
        // r11-more: an instance with a program of its own runs that one for its agent's program names.
        if let Some(i) = &self.instance
            && let Some(p) = &i.program
            && crate::setup::plans::programs(&i.base).contains(&name)
        {
            return program_at(p);
        }
        // AGENTS-36 (AGENTSETUP.md): a program whose path the person chose is that one, while it is there.
        if let Some(p) = chosen(name) {
            return program_at(&p);
        }
        for dir in self.looked_in() {
            for candidate in candidates(&dir, name) {
                if is_program(&candidate) {
                    return Some(candidate);
                }
            }
        }
        None
    }

    /// The folders `find` looks in, in its order, each once (r16-devin: what a row says it looked in while an agent
    /// is not found).
    pub fn looked_in(&self) -> Vec<PathBuf> {
        let forced = self.path.is_some();
        let path = self.path.clone().or_else(|| std::env::var_os("PATH")).unwrap_or_default();
        let mut dirs: Vec<PathBuf> = Vec::new();
        let mut add = |d: PathBuf| {
            if !d.as_os_str().is_empty() && !dirs.contains(&d) {
                dirs.push(d);
            }
        };
        std::env::split_paths(&path).for_each(&mut add);
        if !forced {
            known_dirs().into_iter().for_each(&mut add);
            // An installer that has just run (Cursor's, for one) adds its folder to the PATH in the registry, which
            // this process's own PATH does not see until Lumen starts again: look there too.
            saved_path_dirs().into_iter().for_each(&mut add);
        }
        dirs
    }
}

/// AGENTS-36 (AGENTSETUP.md): programs whose path the person chose, by program name. One list for the process, as
/// one engine runs in it; `setup` fills it from `agent-paths.json` in the data folder.
static CHOSEN: std::sync::RwLock<Vec<(String, PathBuf)>> = std::sync::RwLock::new(Vec::new());

/// The path chosen for a program, when one is.
pub fn chosen(name: &str) -> Option<PathBuf> {
    CHOSEN.read().unwrap_or_else(|p| p.into_inner()).iter().find(|(n, _)| n == name).map(|(_, p)| p.clone())
}

/// Sets (or, with `None`, forgets) the path chosen for a program.
pub fn choose(name: &str, path: Option<PathBuf>) {
    let mut c = CHOSEN.write().unwrap_or_else(|p| p.into_inner());
    c.retain(|(n, _)| n != name);
    if let Some(p) = path {
        c.push((name.to_string(), p));
    }
}

/// A program named by its full path, as Windows itself would read it: with no extension, the
/// runnable extensions are tried in `PATHEXT`'s order (`C:\tools\goose` finds `goose.exe` or
/// `goose.cmd`). Elsewhere the path is taken as it is.
pub fn program_at(path: &Path) -> Option<PathBuf> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str())) else {
        return is_program(path).then(|| path.to_path_buf());
    };
    candidates(dir, name).into_iter().find(|c| is_program(c))
}

/// The extensions Windows can start a program from: `PATHEXT`'s order, but only those this engine can run
/// (an `.exe`, an npm `.cmd` shim, a `.bat`), never a bare name: npm puts a shell script called `claude` beside
/// `claude.cmd`, and a script, `.ps1`, `.js` or `.py` is not a Windows program.
const WINDOWS_RUNNABLE: &[&str] = &[".exe", ".cmd", ".bat", ".com"];

fn candidates(dir: &Path, name: &str) -> Vec<PathBuf> {
    if cfg!(windows) {
        if Path::new(name).extension().is_some() {
            return vec![dir.join(name)];
        }
        let exts = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
        let mut order: Vec<String> = exts
            .split(';')
            .map(|e| e.trim().to_ascii_lowercase())
            .filter(|e| WINDOWS_RUNNABLE.contains(&e.as_str()))
            .collect();
        for e in WINDOWS_RUNNABLE {
            if !order.iter().any(|o| o == e) {
                order.push(e.to_string());
            }
        }
        order.into_iter().map(|e| dir.join(format!("{name}{e}"))).collect()
    } else {
        vec![dir.join(name)]
    }
}

fn is_program(p: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(p) else { return false };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Places installers put agent CLIs that a GUI app's search path often lacks.
pub(crate) fn known_dirs() -> Vec<PathBuf> {
    known_dirs_with(&|k| std::env::var_os(k), cfg!(windows))
}

/// [`known_dirs`] for a set of variables and a system, so that every system's list is tested on any one.
fn known_dirs_with(var: &dyn Fn(&str) -> Option<OsString>, windows: bool) -> Vec<PathBuf> {
    let home = var(if windows { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let mut out = Vec::new();
    if let Some(h) = &home {
        out.push(h.join(".claude").join("local"));
        // Claude Code's own installer on every system (`%USERPROFILE%\.local\bin\claude.exe` on a PC), Antigravity's
        // and Cursor's on a Mac and Linux.
        out.push(h.join(".local").join("bin"));
        out.push(h.join(".npm-global").join("bin"));
        out.push(h.join(".bun").join("bin"));
        out.push(h.join(".volta").join("bin"));
        // OpenCode's own installer, on a Mac and a PC alike (AGENTS-A.md).
        out.push(h.join(".opencode").join("bin"));
    }
    if !windows {
        // r16-devin: Devin's own installer (`cli.devin.ai/install.sh`) links `~/.local/bin/devin` to
        // `$XDG_DATA_HOME/devin/cli/_versions/current/bin/devin` (`~/.local/share` when unset); the folder it links
        // to is looked in too, for when the link was taken out.
        let data = var("XDG_DATA_HOME").map(PathBuf::from).filter(|d| d.is_absolute()).or_else(|| home.as_ref().map(|h| h.join(".local").join("share")));
        if let Some(d) = data {
            out.push(d.join("devin").join("cli").join("_versions").join("current").join("bin"));
        }
    }
    if windows {
        if let Some(a) = var("APPDATA") {
            out.push(PathBuf::from(a).join("npm"));
        }
        if let Some(l) = var("LOCALAPPDATA") {
            let l = PathBuf::from(&l);
            out.push(l.join("Programs").join("claude"));
            // Cursor's own installer (`irm 'https://cursor.com/install?win32=true' | iex`) puts `cursor-agent.cmd`
            // and `agent.cmd` in `%LOCALAPPDATA%\cursor-agent`; the folder under Programs is kept for older ones.
            out.push(l.join("cursor-agent"));
            out.push(l.join("Programs").join("cursor-agent"));
            // Antigravity's own installer (AGENTS-B.md, `antigravity.google/cli/install.ps1`).
            out.push(l.join("agy").join("bin"));
            // Muse's own installer (`dev.meta.ai/install.ps1`): `muse.cmd` in `%LOCALAPPDATA%\Programs\muse`.
            out.push(l.join("Programs").join("muse"));
            // What WinGet installs (`winget install Anthropic.ClaudeCode`) is linked here.
            out.push(l.join("Microsoft").join("WinGet").join("Links"));
            // r16-devin: Devin's own installer (`static.devin.ai/cli/setup.ps1`) copies `devin.exe` to
            // `%LOCALAPPDATA%\devin\cli\bin` and adds that folder to the user's PATH.
            out.push(l.join("devin").join("cli").join("bin"));
        }
    } else {
        out.push(PathBuf::from("/opt/homebrew/bin"));
        out.push(PathBuf::from("/usr/local/bin"));
    }
    out
}

/// The folders on the search path as Windows has saved it now (the machine's, then the user's, from the registry,
/// `%VAR%` expanded), without changing this process's own PATH. Empty on other systems.
pub(crate) fn saved_path_dirs() -> Vec<PathBuf> {
    let (machine, user) = crate::setup::path::windows::saved_paths();
    saved_dirs(machine.as_deref(), user.as_deref(), &|k| std::env::var_os(k))
}

fn saved_dirs(machine: Option<&str>, user: Option<&str>, var: &dyn Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for part in machine.into_iter().chain(user).flat_map(|p| p.split(';')) {
        let e = expand_vars(part.trim().trim_matches('"'), var);
        if e.is_empty() || e.contains('%') {
            continue;
        }
        let d = PathBuf::from(e);
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

/// `%NAME%` replaced by the variable's value, as Windows expands a saved PATH; a name with no value is left as it is.
fn expand_vars(s: &str, var: &dyn Fn(&str) -> Option<OsString>) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('%') {
            Some(j) if j > 0 => {
                let name = &after[..j];
                match var(name) {
                    Some(v) => out.push_str(&v.to_string_lossy()),
                    None => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[j + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// A command for `program` that starts with no console window and in a group of its own.
pub fn command(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    cmd.kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    cmd
}

/// What ends a child's whole tree besides the child itself.
///
/// On Windows it is a Job Object the child is put in as soon as it has started. Ending the job ends every process
/// in it, also one whose parent has already gone (which `taskkill /T` cannot find), and closing it ends them too: when
/// the [`Tree`] is dropped, and when the engine itself ends, even by force. Elsewhere the child's process group does
/// this, and a [`Tree`] holds nothing. [`Tree::release`] lets what is left in it go on, as a process group's members
/// do on a Mac once its leader has ended.
#[derive(Default)]
pub struct Tree {
    #[cfg(windows)]
    job: Option<win::Job>,
}

impl Tree {
    /// The child ended by itself: what it started and left running (a dev server) goes on after the tree is dropped,
    /// as it does on a Mac or Linux. A stop ends it all first ([`kill_tree`]).
    pub fn release(&self) {
        #[cfg(windows)]
        if let Some(job) = &self.job {
            job.release();
        }
    }
}

/// Starts `program` with piped standard streams in `cwd`.
pub fn spawn(
    program: &Path,
    args: &[String],
    cwd: &Path,
    env: &[(String, Option<String>)],
) -> std::io::Result<(Child, Tree)> {
    spawn_with_stdio(program, args, cwd, env, [Stdio::piped(), Stdio::piped(), Stdio::piped()])
}

pub(crate) fn spawn_with_stdio(
    program: &Path,
    args: &[String],
    cwd: &Path,
    env: &[(String, Option<String>)],
    [stdin, stdout, stderr]: [Stdio; 3],
) -> std::io::Result<(Child, Tree)> {
    let mut cmd = command(program);
    cmd.args(args).current_dir(cwd).stdin(stdin).stdout(stdout).stderr(stderr);
    for (k, v) in env {
        match v {
            Some(v) => cmd.env(k, v),
            None => cmd.env_remove(k),
        };
    }
    let child = cmd.spawn()?;
    #[cfg(windows)]
    let tree = Tree { job: child.raw_handle().and_then(win::Job::holding) };
    #[cfg(not(windows))]
    let tree = Tree::default();
    Ok((child, tree))
}

/// Runs `program args` and returns its standard output, or `None` if it fails or takes longer
/// than `timeout`. For `--version`.
pub async fn output(program: &Path, args: &[&str], timeout: Duration) -> Option<String> {
    let mut cmd = command(program);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let out = tokio::time::timeout(timeout, cmd.output()).await.ok()?.ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Asks the child's whole tree to stop, then ends it. `grace` is how long it may take.
pub async fn kill_tree(child: &mut Child, tree: &Tree, grace: Duration) {
    #[cfg(windows)]
    if let Some(job) = &tree.job {
        // Every process the child started ends with it, whether the child is still running or not.
        let _ = grace;
        job.terminate();
        let _ = tokio::time::timeout(Duration::from_secs(10), child.wait()).await;
        return;
    }
    #[cfg(not(windows))]
    let _ = tree;
    let Some(pid) = child.id() else {
        let _ = child.wait().await;
        return;
    };
    #[cfg(unix)]
    {
        signal_group(pid, libc::SIGTERM);
        if tokio::time::timeout(grace, child.wait()).await.is_err() {
            signal_group(pid, libc::SIGKILL);
            let _ = child.kill().await;
        } else {
            // The leader is gone; anything it left in the group goes too.
            signal_group(pid, libc::SIGKILL);
        }
    }
    #[cfg(windows)]
    {
        let _ = grace;
        // By its full path: a GUI app's search path may lack System32, and the folder an agent runs in must
        // never supply a program called taskkill.
        let system = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let mut tk = Command::new(system.join("System32").join("taskkill.exe"));
        tk.args(["/T", "/F", "/PID", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);
        let _ = tokio::time::timeout(Duration::from_secs(10), tk.status()).await;
        let _ = child.kill().await;
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = grace;
        let _ = child.kill().await;
    }
}

/// Sends an interrupt to the child's group (Unix), the gentle first step of a stop.
pub fn interrupt(child: &Child) {
    #[cfg(unix)]
    if let Some(pid) = child.id() {
        signal_group(pid, libc::SIGINT);
    }
    #[cfg(not(unix))]
    let _ = child;
}

#[cfg(windows)]
pub(crate) mod win {
    use std::os::windows::io::RawHandle;

    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_BREAKAWAY_OK,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
        },
    };

    /// A Job Object of our own: its processes end when it is terminated or its last handle closes.
    pub struct Job(HANDLE);

    // SAFETY: a job handle is a kernel handle; any thread may use or close it.
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}

    impl Job {
        /// A new job holding `process` (and, from then on, everything it starts). `None` if Windows refuses, for
        /// example in a job that allows no nested job; the caller then falls back to `taskkill /T`.
        ///
        /// A program that asks to leave the job (`CREATE_BREAKAWAY_FROM_JOB`) may: refusing would make its start
        /// fail, and such a program means to outlive whatever started it.
        pub fn holding(process: RawHandle) -> Option<Job> {
            // SAFETY: plain Win32 calls on a handle we own (the job) and one tokio holds open for the child's life
            // (the process); the limit structure is zeroed, which is its documented empty value, and passed with
            // its own size.
            unsafe {
                let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if h.is_null() {
                    return None;
                }
                let job = Job(h);
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags =
                    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
                let set = SetInformationJobObject(
                    h,
                    JobObjectExtendedLimitInformation,
                    (&raw const info).cast(),
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                if set == 0 || AssignProcessToJobObject(h, process as HANDLE) == 0 {
                    return None;
                }
                Some(job)
            }
        }

        /// Its processes no longer end when its last handle closes (they still end on [`Job::terminate`]).
        pub fn release(&self) {
            // SAFETY: as in `holding`: the handle is ours, the zeroed structure is the documented empty value.
            unsafe {
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_BREAKAWAY_OK;
                SetInformationJobObject(
                    self.0,
                    JobObjectExtendedLimitInformation,
                    (&raw const info).cast(),
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
            }
        }

        /// Ends every process in the job.
        pub fn terminate(&self) {
            // SAFETY: the handle is ours and open until drop.
            unsafe {
                TerminateJobObject(self.0, 1);
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: the handle is ours and closed once; with KILL_ON_JOB_CLOSE this ends what is left in it.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[cfg(unix)]
pub(crate) fn signal_group(pid: u32, sig: libc::c_int) {
    // SAFETY: killpg has no memory effects; a wrong or finished group only returns an error.
    unsafe {
        libc::killpg(pid as libc::pid_t, sig);
    }
}

/// A signal to one process (a keeper's agent, by its pid).
#[cfg(unix)]
pub(crate) fn signal_pid(pid: u32, sig: libc::c_int) {
    // SAFETY: kill has no memory effects; a finished process only returns an error.
    unsafe {
        libc::kill(pid as libc::pid_t, sig);
    }
}

/// How to start a program found on the search path. An npm shim on Windows (`claude.cmd`) is
/// opened and its target started directly (node and the script, or the `.exe`), so that no
/// argument goes through `cmd.exe`, which would read `%`, `^`, `&` and quotes in it again.
pub fn launch(program: &Path) -> (PathBuf, Vec<String>) {
    let ext = program.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if (ext == "cmd" || ext == "bat")
        && let Ok(text) = std::fs::read_to_string(program)
        && let Some(target) = shim_target(&text)
    {
        let dir = program.parent().unwrap_or(Path::new("."));
        let target = dir.join(target.replace('\\', std::path::MAIN_SEPARATOR_STR));
        let text_ext = target.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if text_ext == "exe" {
            return (target, vec![]);
        }
        // A shim that hands its arguments to a PowerShell script (Muse's `muse.cmd`, and Cursor's launchers) runs
        // it with Windows PowerShell by its full path, as the shim itself does; node can't read a `.ps1`.
        if text_ext == "ps1" {
            // r17-realagents (M1): through `powershell -File` an argument's inner quotes are lost (Muse 1.4.14 on her
            // PC: `-c mcpServers.lumen: refusing run: not valid JSON`). The program the script starts, where it sits
            // beside the shim (`muse-bin-<version>.exe` in `%LOCALAPPDATA%\Programs\muse`), is run directly.
            if let Some(real) = program_beside(dir, program) {
                return (real, vec![]);
            }
            let system =
                std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
            let ps = system.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
            let args = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"].map(String::from).to_vec();
            return (ps, args.into_iter().chain([target.to_string_lossy().into_owned()]).collect());
        }
        // A target that is neither a program nor a script node runs (a `.cmd` calling another): the shim itself.
        if !text_ext.is_empty() && !matches!(text_ext.as_str(), "js" | "cjs" | "mjs") {
            return (program.to_path_buf(), vec![]);
        }
        let node = dir.join("node.exe");
        let node =
            if node.is_file() { node } else { Search::default().find("node").unwrap_or_else(|| PathBuf::from("node")) };
        return (node, vec![target.to_string_lossy().into_owned()]);
    }
    (program.to_path_buf(), vec![])
}

/// r17-realagents: the program a PowerShell launcher starts, found beside its shim without reading it: `<name>.exe`,
/// else the newest `<name>-bin-<version>.exe` (by its version's numbers).
pub fn program_beside(dir: &Path, shim: &Path) -> Option<PathBuf> {
    let stem = shim.file_stem()?.to_string_lossy().to_ascii_lowercase();
    let plain = dir.join(format!("{stem}.exe"));
    if plain.is_file() {
        return Some(plain);
    }
    let prefix = format!("{stem}-bin-");
    let numbers = |v: &str| -> Vec<u64> {
        v.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect()
    };
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            let version = name.strip_prefix(&prefix)?.strip_suffix(".exe")?.to_string();
            e.path().is_file().then(|| (numbers(&version), e.path()))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, p)| p)
}

/// The script an npm `.cmd` shim runs: the last `"%dp0%\…" %*` in it.
pub fn shim_target(text: &str) -> Option<String> {
    let mut found = None;
    let mut rest = text;
    while let Some(i) = rest.find("dp0") {
        let after = &rest[i + 3..];
        rest = after;
        let after = after.strip_prefix('%').unwrap_or(after);
        let Some(end) = after.find('"') else { break };
        let target = after[..end].trim_start_matches(['\\', '/']);
        if after[end + 1..].trim_start().starts_with("%*") && !target.is_empty() {
            found = Some(target.to_string());
        }
    }
    found
}

/// A path as text for an agent or the UI: on Windows without the `\\?\` prefix that
/// `canonicalize` adds.
pub fn display_path(p: &Path) -> String {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        s.into_owned()
    }
}

/// r17-realturns (F1): `std::fs::canonicalize` as Lumen uses it, the whole path followed through its links, without
/// the `\\?\` Windows puts before it (so a path that leaves the engine, or is compared with one that does, is the
/// one she knows). Only a drive's or a share's path loses it; one that would mean something else without it (a
/// volume's own name) keeps it. Rust's own file calls take a long plain path as they take a verbatim one.
pub fn real_path(p: impl AsRef<Path>) -> std::io::Result<PathBuf> {
    let c = std::fs::canonicalize(p)?;
    Ok(plain_real(c))
}

fn plain_real(c: PathBuf) -> PathBuf {
    let s = c.to_string_lossy();
    let drive = s.strip_prefix(r"\\?\").is_some_and(|r| {
        let b = r.as_bytes();
        b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
    });
    if drive || s.starts_with(r"\\?\UNC\") { PathBuf::from(display_path(&c)) } else { c }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_paths_are_plain() {
        assert_eq!(plain_real(PathBuf::from(r"\\?\B:\Development\realrun\project")), PathBuf::from(r"B:\Development\realrun\project"));
        assert_eq!(plain_real(PathBuf::from(r"\\?\UNC\cake\share\a")), PathBuf::from(r"\\cake\share\a"));
        let vol = r"\\?\Volume{0b1c}\a";
        assert_eq!(plain_real(PathBuf::from(vol)), PathBuf::from(vol));
        assert_eq!(plain_real(PathBuf::from("/home/u/p")), PathBuf::from("/home/u/p"));
        let here = std::env::current_dir().unwrap();
        assert!(!real_path(&here).unwrap().to_string_lossy().starts_with(r"\\?\"));
    }

    #[test]
    fn verbatim_prefixes_are_dropped() {
        assert_eq!(display_path(Path::new(r"\\?\C:\Users\dev\My Code")), r"C:\Users\dev\My Code");
        assert_eq!(display_path(Path::new(r"\\?\UNC\server\share")), r"\\server\share");
        assert_eq!(display_path(Path::new("/Users/dev/a b")), "/Users/dev/a b");
    }

    #[test]
    fn npm_shims_are_read() {
        let cmd = r#"@ECHO off
GOTO start
:find_dp0
SET dp0=%~dp0
EXIT /b
:start
SETLOCAL
CALL :find_dp0
IF EXIST "%dp0%\node.exe" (
  SET "_prog=%dp0%\node.exe"
) ELSE (
  SET "_prog=node"
  SET PATHEXT=%PATHEXT:;.JS;=;%
)
endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & "%_prog%"  "%dp0%\node_modules\@anthropic-ai\claude-code\cli.js" %*
"#;
        assert_eq!(shim_target(cmd).as_deref(), Some(r"node_modules\@anthropic-ai\claude-code\cli.js"));
        assert_eq!(shim_target(r#""%~dp0\codex.exe" %*"#).as_deref(), Some("codex.exe"));
        assert_eq!(shim_target("echo hi"), None);
    }

    fn vars(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + use<> {
        let pairs: Vec<(String, String)> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        move |k: &str| pairs.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| OsString::from(v))
    }

    #[test]
    fn a_pc_looks_where_each_installer_puts_its_agent() {
        let v = vars(&[
            ("USERPROFILE", "/made/up/home"),
            ("APPDATA", "/made/up/roaming"),
            ("LOCALAPPDATA", "/made/up/local"),
        ]);
        let dirs = known_dirs_with(&v, true);
        let has = |p: &str| dirs.iter().any(|d| d == Path::new(p));
        // Cursor's own installer, where Sam's PC had it, and the older place.
        assert!(has("/made/up/local/cursor-agent"), "{dirs:?}");
        assert!(has("/made/up/local/Programs/cursor-agent"));
        // Claude Code's (`%USERPROFILE%\.local\bin`), npm's (Codex, OpenCode), Antigravity's, Muse's, WinGet's.
        assert!(has("/made/up/home/.local/bin"));
        assert!(has("/made/up/roaming/npm"));
        assert!(has("/made/up/local/agy/bin"));
        assert!(has("/made/up/local/Programs/muse"));
        assert!(has("/made/up/local/Microsoft/WinGet/Links"));
        assert!(!has("/opt/homebrew/bin"));
        let mac = known_dirs_with(&vars(&[("HOME", "/made/up/home")]), false);
        assert!(mac.iter().any(|d| d == Path::new("/made/up/home/.local/bin")));
        assert!(mac.iter().any(|d| d == Path::new("/opt/homebrew/bin")));
        assert!(!mac.iter().any(|d| d.ends_with("cursor-agent")));
    }

    #[test]
    fn devin_is_looked_for_wherever_its_installers_put_it() {
        // Its own installer on a PC: `%LOCALAPPDATA%\devin\cli\bin\devin.exe` (setup.ps1).
        let pc = known_dirs_with(&vars(&[("USERPROFILE", "/u"), ("LOCALAPPDATA", "/u/local")]), true);
        assert!(pc.iter().any(|d| d == Path::new("/u/local/devin/cli/bin")), "{pc:?}");
        // On a Mac and Linux: the link `~/.local/bin/devin`, the folder it links to, and Homebrew's (its cask).
        let mac = known_dirs_with(&vars(&[("HOME", "/u")]), false);
        for want in ["/u/.local/bin", "/u/.local/share/devin/cli/_versions/current/bin", "/opt/homebrew/bin", "/usr/local/bin"] {
            assert!(mac.iter().any(|d| d == Path::new(want)), "{want}: {mac:?}");
        }
        let xdg = known_dirs_with(&vars(&[("HOME", "/u"), ("XDG_DATA_HOME", "/data")]), false);
        assert!(xdg.iter().any(|d| d == Path::new("/data/devin/cli/_versions/current/bin")), "{xdg:?}");
        let relative = known_dirs_with(&vars(&[("HOME", "/u"), ("XDG_DATA_HOME", "rel")]), false);
        assert!(relative.iter().any(|d| d == Path::new("/u/.local/share/devin/cli/_versions/current/bin")));
    }

    #[test]
    fn a_forced_search_looks_only_on_its_own_path_each_folder_once() {
        let s = Search { path: Some(std::env::join_paths(["/a", "/b", "/a"]).unwrap()), instance: None };
        assert_eq!(s.looked_in(), [PathBuf::from("/a"), PathBuf::from("/b")]);
    }

    #[test]
    fn a_saved_path_is_read_with_its_variables() {
        let v = vars(&[("LOCALAPPDATA", r"C:\Users\dev\AppData\Local"), ("SystemRoot", r"C:\Windows")]);
        assert_eq!(expand_vars(r"%LOCALAPPDATA%\cursor-agent", &v), r"C:\Users\dev\AppData\Local\cursor-agent");
        assert_eq!(expand_vars(r"%localappdata%\x", &v), r"C:\Users\dev\AppData\Local\x");
        assert_eq!(expand_vars(r"%NOPE%\x", &v), r"%NOPE%\x");
        assert_eq!(expand_vars("100%", &v), "100%");
        assert_eq!(expand_vars("%%", &v), "%%");
        let machine = r"%SystemRoot%\system32;%SystemRoot%;C:\Program Files\Git\cmd;;";
        let user = r#"%LOCALAPPDATA%\cursor-agent;%USERPROFILE%\.local\bin;%SystemRoot%;"C:\Quoted Dir""#;
        let dirs = saved_dirs(Some(machine), Some(user), &v);
        let shown: Vec<String> = dirs.iter().map(|d| d.to_string_lossy().into_owned()).collect();
        assert_eq!(
            shown,
            vec![
                r"C:\Windows\system32",
                r"C:\Windows",
                r"C:\Program Files\Git\cmd",
                r"C:\Users\dev\AppData\Local\cursor-agent",
                r"C:\Quoted Dir",
            ],
            "the machine's first, each once, none still holding a %name% that has no value"
        );
        assert!(saved_dirs(None, None, &v).is_empty());
    }

    #[test]
    fn an_agent_on_the_saved_path_is_found_once_the_installer_put_it_there() {
        // A made-up home with Cursor's folder in it, named only by the saved PATH: what the registry gives after
        // Cursor's installer ran, which this process's own PATH lacks.
        let root = std::env::temp_dir().join(format!("lumen-saved-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("local").join("cursor-agent");
        std::fs::create_dir_all(&folder).unwrap();
        let name = if cfg!(windows) { "cursor-agent.cmd" } else { "cursor-agent" };
        std::fs::write(folder.join(name), "made up").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(folder.join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let v = vars(&[("LOCALAPPDATA", root.join("local").to_str().unwrap())]);
        let dirs = saved_dirs(None, Some("%LOCALAPPDATA%/cursor-agent"), &v);
        let found = dirs.iter().flat_map(|d| candidates(d, "cursor-agent")).find(|c| is_program(c));
        assert_eq!(found, Some(folder.join(name)));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_shim_that_runs_a_powershell_script_starts_powershell() {
        let root = std::env::temp_dir().join(format!("lumen-ps-shim-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        // Muse's own shim, as its installer writes it.
        let shim = root.join("muse.cmd");
        std::fs::write(
            &shim,
            "@echo off\r\nsetlocal\r\n\"%SystemRoot%\\System32\\WindowsPowerShell\\v1.0\\powershell.exe\" -NoProfile -ExecutionPolicy Bypass -File \"%~dp0.muse-launcher.ps1\" %*\r\nexit /b %ERRORLEVEL%\r\n",
        )
        .unwrap();
        let (exe, pre) = launch(&shim);
        assert!(exe.ends_with("powershell.exe"), "{exe:?}");
        assert_eq!(&pre[..4], &["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]);
        assert!(pre[4].ends_with(".muse-launcher.ps1"), "{pre:?}");
        // r17-realagents (M1): the program beside it, where there is one, is run directly, the newest version.
        std::fs::write(root.join("muse-bin-1.4.9.exe"), "").unwrap();
        std::fs::write(root.join("muse-bin-1.4.14-R7309.1.exe"), "").unwrap();
        let (exe, pre) = launch(&shim);
        assert!(exe.ends_with("muse-bin-1.4.14-R7309.1.exe") && pre.is_empty(), "{exe:?} {pre:?}");
        // A shim that calls another `.cmd` is started as it is.
        let other = root.join("other.cmd");
        std::fs::write(&other, "@echo off\r\n\"%~dp0\\inner.cmd\" %*\r\n").unwrap();
        assert_eq!(launch(&other), (other.clone(), vec![]));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_forced_search_path_finds_only_what_is_in_it() {
        let s = Search { path: Some(OsString::from("")), instance: None };
        assert!(s.find("sh").is_none());
    }
}
