//! A lone engine as a service (docs/UPDATES.md, "A lone engine"): `lumen-engine install` copies the program into
//! the data folder's `bin/` (where it can replace itself without asking for more rights) and has the system start it
//! at sign-in and again whenever it ends with a failure or with [`crate::update::RESTART_CODE`]:
//!
//! - **Linux:** a systemd user unit, `~/.config/systemd/user/lumen-community-engine.service` (`Restart=on-failure`). A user
//!   service runs only while its user is signed in unless the user lingers: `loginctl enable-linger` is tried, and
//!   the command that needs an administrator is said when it fails.
//! - **A Mac:** a LaunchAgent, `~/Library/LaunchAgents/fyi.nnx.lumen.community.engine.plist` (`KeepAlive` on an unsuccessful
//!   exit).
//! - **Windows:** a scheduled task, `LumenCommunityEngine`, at sign-in and every five minutes with a second start ignored
//!   while one runs (Windows' own restart is for a task that fails to start, not for a program that ends). After an
//!   update the engine asks for its own task to run again a few seconds after it has gone.
//!
//! `install --print` writes the files' text and changes nothing. Nothing here runs at all unless asked.

use std::path::{Path, PathBuf};

pub const UNIT: &str = "lumen-community-engine.service";
pub const LABEL: &str = "fyi.nnx.lumen.community.engine";
pub const TASK: &str = "LumenCommunityEngine";

/// Where `install` puts the program: `<data folder>/bin/lumen-engine[.exe]`.
pub fn installed_program(home: &Path) -> PathBuf {
    home.join("bin").join(if cfg!(windows) { "lumen-engine.exe" } else { "lumen-engine" })
}

/// The systemd user unit.
pub fn systemd_unit(exe: &Path, home: &Path) -> String {
    format!(
        "[Unit]\n\
         Description=Lumen Next engine\n\
         After=network-online.target\n\
         Wants=network-online.target\n\
         \n\
         [Service]\n\
         Environment=LUMEN_COMMUNITY_HOME={home}\n\
         ExecStart=\"{exe}\" --service --home \"{home}\"\n\
         # A failure, or 75 after an update put a new build in place: start it again.\n\
         Restart=on-failure\n\
         RestartSec=3\n\
         # Its agents' keepers outlive a restart (PROTOCOL-2.md, \"Agents that outlive a restart\").\n\
         KillMode=process\n\
         StartLimitIntervalSec=0\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n",
        exe = exe.display(),
        home = home.display()
    )
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The LaunchAgent.
pub fn launch_agent(exe: &Path, home: &Path) -> String {
    let log = home.join("engine.log");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>{LABEL}</string>
  <key>ProgramArguments</key>
  <array><string>{exe}</string><string>--service</string><string>--home</string><string>{home}</string></array>
  <key>RunAtLoad</key><true/>
  <!-- Started again when it ends unsuccessfully: a failure, or 75 after an update put a new build in place. -->
  <key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>
  <key>ThrottleInterval</key><integer>3</integer>
  <key>ProcessType</key><string>Background</string>
  <key>StandardOutPath</key><string>{log}</string>
  <key>StandardErrorPath</key><string>{log}</string>
</dict>
</plist>
"#,
        exe = xml(&exe.display().to_string()),
        home = xml(&home.display().to_string()),
        log = xml(&log.display().to_string()),
    )
}

/// The scheduled task, in Task Scheduler's XML (UTF-16 when registered; written here as text).
pub fn scheduled_task(exe: &Path, home: &Path, user: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Lumen Next's engine. Started at sign-in, and again within five minutes if it stops.</Description></RegistrationInfo>
  <Triggers>
    <LogonTrigger><Enabled>true</Enabled><Repetition><Interval>PT5M</Interval><StopAtDurationEnd>false</StopAtDurationEnd></Repetition><UserId>{user}</UserId></LogonTrigger>
  </Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <RestartOnFailure><Interval>PT1M</Interval><Count>999</Count></RestartOnFailure>
    <Enabled>true</Enabled>
  </Settings>
  <Actions Context="Author"><Exec><Command>"{exe}"</Command><Arguments>--service --home "{home}"</Arguments><WorkingDirectory>{home}</WorkingDirectory></Exec></Actions>
</Task>
"#,
        exe = xml(&exe.display().to_string()),
        home = xml(&home.display().to_string()),
        user = xml(user),
    )
}

fn user_home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

fn unit_path() -> Option<PathBuf> {
    let h = user_home()?;
    if cfg!(target_os = "macos") {
        Some(h.join("Library/LaunchAgents").join(format!("{LABEL}.plist")))
    } else if cfg!(windows) {
        None
    } else {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| h.join(".config"));
        Some(base.join("systemd/user").join(UNIT))
    }
}

fn windows_user() -> String {
    let d = std::env::var("USERDOMAIN").unwrap_or_default();
    let u = std::env::var("USERNAME").unwrap_or_default();
    if d.is_empty() { u } else { format!("{d}\\{u}") }
}

/// What `install` would write, for `install --print`.
pub fn describe(home: &Path) -> String {
    let exe = installed_program(home);
    if cfg!(target_os = "macos") {
        format!("# {}\n{}", unit_path().map(|p| p.display().to_string()).unwrap_or_default(), launch_agent(&exe, home))
    } else if cfg!(windows) {
        format!("# the scheduled task {TASK}\n{}", scheduled_task(&exe, home, &windows_user()))
    } else {
        format!("# {}\n{}", unit_path().map(|p| p.display().to_string()).unwrap_or_default(), systemd_unit(&exe, home))
    }
}

fn run(cmd: &str, args: &[&str]) -> Result<(), String> {
    let mut c = std::process::Command::new(cmd);
    c.args(args).stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    match c.output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(format!("{cmd} {}: {}", args.join(" "), String::from_utf8_lossy(&o.stderr).trim())),
        Err(e) => Err(format!("{cmd}: {e}")),
    }
}

/// `lumen-engine install`: the program copied to `bin/`, the service written and started. Words for the person.
pub fn install(home: &Path, start: bool) -> Result<String, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = installed_program(home);
    std::fs::create_dir_all(exe.parent().expect("a folder")).map_err(|e| e.to_string())?;
    if me.canonicalize().ok() != exe.canonicalize().ok() {
        let tmp = lumen_update::swap::new_path(&exe);
        std::fs::copy(&me, &tmp).map_err(|e| format!("the program could not be copied: {e}"))?;
        lumen_update::swap::make_runnable(&tmp).map_err(|e| e.to_string())?;
        if exe.exists() {
            // A running copy can be renamed but not overwritten on Windows.
            let _ = std::fs::rename(&exe, lumen_update::swap::previous_path(&exe));
        }
        std::fs::rename(&tmp, &exe).map_err(|e| e.to_string())?;
    }
    let mut said = vec![format!("Lumen's engine is at {}.", exe.display())];
    if cfg!(windows) {
        let file = home.join("lumen-engine-task.xml");
        let text = scheduled_task(&exe, home, &windows_user());
        // Task Scheduler reads its XML as UTF-16 with a byte order mark.
        let mut bytes = vec![0xFF, 0xFE];
        for u in text.encode_utf16() {
            bytes.extend_from_slice(&u.to_le_bytes());
        }
        std::fs::write(&file, bytes).map_err(|e| e.to_string())?;
        run("schtasks", &["/Create", "/F", "/TN", TASK, "/XML", &file.display().to_string()])?;
        said.push(format!("It runs as the scheduled task {TASK}, at sign-in."));
        if start {
            run("schtasks", &["/Run", "/TN", TASK])?;
            said.push("It is started.".into());
        }
    } else {
        let path = unit_path().ok_or("no home folder")?;
        std::fs::create_dir_all(path.parent().expect("a folder")).map_err(|e| e.to_string())?;
        if cfg!(target_os = "macos") {
            std::fs::write(&path, launch_agent(&exe, home)).map_err(|e| e.to_string())?;
            said.push(format!("It runs as the LaunchAgent {LABEL}."));
            if start {
                let domain = format!("gui/{}", uid());
                let _ = run("launchctl", &["bootout", &format!("{domain}/{LABEL}")]);
                run("launchctl", &["bootstrap", &domain, &path.display().to_string()])?;
                said.push("It is started.".into());
            }
        } else {
            std::fs::write(&path, systemd_unit(&exe, home)).map_err(|e| e.to_string())?;
            said.push(format!("It runs as the systemd user service {UNIT}."));
            if start {
                run("systemctl", &["--user", "daemon-reload"])?;
                run("systemctl", &["--user", "enable", "--now", UNIT])?;
                said.push("It is started.".into());
                let user = std::env::var("USER").unwrap_or_default();
                if run("loginctl", &["enable-linger", &user]).is_err() {
                    said.push(format!(
                        "A user service runs only while you are signed in. To keep it running after you sign out, run: sudo loginctl enable-linger {user}"
                    ));
                }
            }
        }
    }
    Ok(said.join("\n"))
}

/// `lumen-engine uninstall`: the service stopped and taken away. The program and the data folder stay.
pub fn uninstall() -> Result<String, String> {
    if cfg!(windows) {
        let _ = run("schtasks", &["/End", "/TN", TASK]);
        run("schtasks", &["/Delete", "/F", "/TN", TASK])?;
        return Ok(format!("The scheduled task {TASK} is gone."));
    }
    let path = unit_path().ok_or("no home folder")?;
    if cfg!(target_os = "macos") {
        let _ = run("launchctl", &["bootout", &format!("gui/{}/{LABEL}", uid())]);
    } else {
        let _ = run("systemctl", &["--user", "disable", "--now", UNIT]);
    }
    let _ = std::fs::remove_file(&path);
    Ok(format!("{} is gone.", path.display()))
}

#[cfg(unix)]
fn uid() -> u32 {
    // SAFETY: getuid has no preconditions and cannot fail.
    unsafe { libc::getuid() }
}
#[cfg(not(unix))]
fn uid() -> u32 {
    0
}

/// After `lumen-engine update` put a build in place: the service manager restarts the engine, when the service
/// runs this very program. `Err` when no service runs it (the person restarts it).
pub fn restart(exe: &Path) -> Result<String, String> {
    let exe = exe.canonicalize().map_err(|e| e.to_string())?;
    let runs_it = |text: &str| text.contains(&exe.display().to_string());
    if cfg!(windows) {
        run("schtasks", &["/Query", "/TN", TASK])?;
        let _ = run("schtasks", &["/End", "/TN", TASK]);
        run("schtasks", &["/Run", "/TN", TASK])?;
        return Ok(format!("its scheduled task {TASK} was started again"));
    }
    let path = unit_path().ok_or("no home folder")?;
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    if !runs_it(&text) {
        return Err("the service runs another copy".into());
    }
    if cfg!(target_os = "macos") {
        run("launchctl", &["kickstart", "-k", &format!("gui/{}/{LABEL}", uid())])?;
        Ok(format!("the LaunchAgent {LABEL} was started again"))
    } else {
        run("systemctl", &["--user", "restart", UNIT])?;
        Ok(format!("the service {UNIT} was started again"))
    }
}

/// Windows has no service manager that starts a task again when its program ends by itself: a lone engine that
/// put a new build in place asks for its own task to run a few seconds after it has gone.
pub fn ask_windows_to_start_again() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("cmd")
            .args(["/C", &format!("ping -n 4 127.0.0.1 >NUL & schtasks /Run /TN {TASK}")])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(0x0800_0000 | 0x0000_0008) // CREATE_NO_WINDOW | DETACHED_PROCESS
            .spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_units_name_the_program_and_restart_it() {
        let exe = Path::new("/home/a b/LumenCommunity/bin/lumen-engine");
        let home = Path::new("/home/a b/LumenCommunity");
        let u = systemd_unit(exe, home);
        assert!(u.contains("ExecStart=\"/home/a b/LumenCommunity/bin/lumen-engine\" --service"));
        assert!(u.contains("Restart=on-failure"));
        let p = launch_agent(exe, home);
        assert!(p.contains("<key>SuccessfulExit</key><false/>") && p.contains("<string>--service</string>"));
        let t = scheduled_task(
            Path::new(r"C:\Users\m&e\LumenCommunity\bin\lumen-engine.exe"),
            Path::new(r"C:\Users\m&e\LumenCommunity"),
            "PC\\m&e",
        );
        assert!(t.contains("m&amp;e") && !t.contains("m&e"));
        assert!(t.contains("<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>"));
    }
}
