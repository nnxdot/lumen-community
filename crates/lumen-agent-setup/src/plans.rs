//! What installs, updates and signs in each agent, by system (`docs/AGENTSETUP.md`, "The tables"). Each agent's own
//! way, as the current Lumen runs it (`Server/lumen-server.py` AgentAccess.INSTALLS and METHODS, and the apps'
//! `AgentSetup.kt`): the vendor's install script on a Mac and Linux, its PowerShell line on a PC, npm only where the
//! vendor offers nothing else, Homebrew for Codex on a Mac that has it. As this computer's user, never with sudo.
//! Pure: what is found on this computer comes in as [`Have`], so every system's table is tested on any one.

use lumen_proto::AgentWay;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Mac,
    Windows,
    Linux,
}

impl Os {
    pub fn here() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Mac
        } else {
            Os::Linux
        }
    }
}

/// The helpers found on this computer.
#[derive(Debug, Clone, Copy, Default)]
pub struct Have {
    pub npm: bool,
    pub brew: bool,
    pub bash: bool,
    pub curl: bool,
    pub powershell: bool,
    /// r22-updates: Windows' package manager (Antigravity's CLI from winget is updated by winget).
    pub winget: bool,
}

/// The program a command starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prog {
    /// A helper found by name (`bash`, `npm`, `brew`, `powershell`).
    Named(&'static str),
    /// The agent's own program, where Lumen found it.
    Agent,
}

/// One command a job runs: its title as a step, the program and its arguments, and the line the person sees (the
/// vendor's own line, which the arguments run exactly).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cmd {
    pub title: String,
    pub prog: Prog,
    pub args: Vec<String>,
    pub shown: String,
    /// Variables the command starts with (`NO_OPEN_BROWSER` for Cursor's sign-in from a phone).
    pub env: Vec<(&'static str, &'static str)>,
}

/// A way to install, update or sign in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Way {
    pub id: &'static str,
    pub label: String,
    pub detail: Option<String>,
    pub cmds: Vec<Cmd>,
    /// install: what the vendor's installer puts in the home folder, taken out again when the install fails or is
    /// stopped and it was not there before.
    pub leaves: Vec<&'static str>,
    /// install with npm: the package taken out again when the install fails or is stopped.
    pub npm: Option<&'static str>,
}

impl Way {
    pub fn shown(&self) -> AgentWay {
        AgentWay {
            id: self.id.to_string(),
            label: self.label.clone(),
            detail: self.detail.clone(),
            commands: self.cmds.iter().map(|c| c.shown.clone()).collect(),
        }
    }
}

/// The agents these tables know, in the order they are listed.
pub const AGENTS: &[&str] = &["claude", "codex", "cursor", "opencode", "antigravity", "muse", "devin", "pi"];

/// The program names an agent is found by (the first is the one a chosen path stands for).
pub fn programs(id: &str) -> &'static [&'static str] {
    match id {
        "claude" => &["claude"],
        "codex" => &["codex"],
        "cursor" => &["cursor-agent", "agent"],
        "opencode" => &["opencode"],
        "antigravity" => &["agy"],
        "muse" => &["muse"],
        "devin" => &["devin"],
        "pi" => &["pi"],
        _ => &[],
    }
}

/// The agent's own page.
pub fn site(id: &str) -> &'static str {
    match id {
        "claude" => "https://code.claude.com/docs",
        "codex" => "https://developers.openai.com/codex",
        "cursor" => "https://cursor.com/cli",
        "opencode" => "https://opencode.ai",
        "antigravity" => "https://antigravity.google",
        "muse" => "https://dev.meta.ai",
        // r16-devin: its docs (Sam: "https://docs.devin.ai/"), the CLI's own page there.
        "devin" => "https://docs.devin.ai/cli",
        "pi" => "https://pi.dev",
        _ => "https://agentclientprotocol.com",
    }
}

fn name(id: &str) -> &'static str {
    match id {
        "claude" => "Claude Code",
        "codex" => "Codex",
        "cursor" => "Cursor",
        "opencode" => "OpenCode",
        "antigravity" => "Antigravity",
        "muse" => "Muse",
        "devin" => "Devin",
        "pi" => "Pi",
        _ => "This agent",
    }
}

/// The vendor's install script for a Mac and Linux: its own line, run by bash with `pipefail` so a download that
/// fails is a failure (bash reading nothing would end well).
fn script(id: &str, line: &str) -> Cmd {
    Cmd {
        title: format!("Download and run {}'s installer", name(id)),
        prog: Prog::Named("bash"),
        args: vec!["-c".into(), format!("set -o pipefail; {line}")],
        shown: line.to_string(),
        env: vec![],
    }
}

fn powershell(id: &str, line: &str) -> Cmd {
    Cmd {
        title: format!("Download and run {}'s installer", name(id)),
        prog: Prog::Named("powershell"),
        args: ["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", line].map(String::from).to_vec(),
        shown: line.to_string(),
        env: vec![],
    }
}

/// `npm install -g`: into `~/.npm-global` on Linux, where no sudo is needed and Lumen looks (as the current Lumen's
/// server does); npm's own global folder elsewhere.
fn npm(os: Os, package: &str, title: String) -> Cmd {
    let mut args = vec!["install".to_string(), "-g".to_string()];
    let mut shown = "npm install -g".to_string();
    if os == Os::Linux {
        args.push("--prefix".into());
        args.push("~/.npm-global".into());
        shown.push_str(" --prefix ~/.npm-global");
    }
    args.push(package.to_string());
    shown.push(' ');
    shown.push_str(package);
    Cmd { title, prog: Prog::Named("npm"), args, shown, env: vec![] }
}

fn npm_uninstall(os: Os, package: &str) -> Cmd {
    let mut c = npm(os, package, String::new());
    c.args[0] = "uninstall".into();
    c.shown = c.shown.replacen("install", "uninstall", 1);
    c.title = "Take out what it left".into();
    c
}

/// What `npm_uninstall` runs, for an install with npm that did not finish.
pub fn npm_undo(os: Os, package: &str) -> Cmd {
    npm_uninstall(os, package)
}

fn brew(args: &[&str], title: &str) -> Cmd {
    Cmd {
        title: title.to_string(),
        prog: Prog::Named("brew"),
        args: args.iter().map(|a| a.to_string()).collect(),
        shown: format!("brew {}", args.join(" ")),
        env: vec![],
    }
}

fn own(id: &str, program: &str, args: &[&str], title: String) -> Cmd {
    let _ = id;
    Cmd {
        title,
        prog: Prog::Agent,
        args: args.iter().map(|a| a.to_string()).collect(),
        shown: std::iter::once(program).chain(args.iter().copied()).collect::<Vec<_>>().join(" "),
        env: vec![],
    }
}

fn way(id: &'static str, label: String, cmds: Vec<Cmd>) -> Way {
    Way { id, label, detail: None, cmds, leaves: vec![], npm: None }
}

/// How the agent is installed here, or why it can't be.
pub fn install(id: &str, os: Os, have: Have, machine: &str) -> Result<Way, String> {
    let n = name(id);
    let needs_node = || {
        format!(
            "{n} installs with npm, which comes with Node.js, and Node.js isn't on {machine}. Install Node.js from nodejs.org, then try again."
        )
    };
    let with_npm = |package: &'static str| -> Result<Way, String> {
        let title = format!("Install {n} with npm");
        let mut cmds = vec![];
        if !have.npm {
            if os == Os::Mac && have.brew {
                cmds.push(brew(&["install", "node"], "Install Node.js with Homebrew"));
            } else {
                return Err(needs_node());
            }
        }
        cmds.push(npm(os, package, title));
        Ok(Way { npm: Some(package), ..way("npm", format!("{n}'s npm package"), cmds) })
    };
    let with_script = |line: &str, leaves: Vec<&'static str>| -> Result<Way, String> {
        if !have.bash || !have.curl {
            return Err(format!(
                "{n}'s installer needs bash and curl, and {machine} lacks {}.",
                if have.bash { "curl" } else { "bash" }
            ));
        }
        Ok(Way { leaves, ..way("script", format!("{n}'s own installer"), vec![script(id, line)]) })
    };
    let with_ps = |line: &str| -> Result<Way, String> {
        if !have.powershell {
            return Err(format!("{n}'s installer runs in PowerShell, which Lumen can't find on {machine}."));
        }
        Ok(way("script", format!("{n}'s own installer"), vec![powershell(id, line)]))
    };
    match (id, os) {
        ("claude", Os::Windows) => with_ps("irm https://claude.ai/install.ps1 | iex"),
        ("claude", _) if have.bash && have.curl => with_script(
            "curl -fsSL https://claude.ai/install.sh | bash",
            vec![".local/bin/claude", ".local/share/claude"],
        ),
        ("claude", _) => with_npm("@anthropic-ai/claude-code"),
        ("codex", Os::Mac) if have.brew => Ok(way(
            "brew",
            "Codex from Homebrew".into(),
            vec![brew(&["install", "--cask", "codex"], "Install Codex with Homebrew")],
        )),
        ("codex", _) => with_npm("@openai/codex"),
        ("cursor", Os::Windows) => with_ps("irm 'https://cursor.com/install?win32=true' | iex"),
        ("cursor", _) => with_script(
            "curl https://cursor.com/install -fsS | bash",
            vec![".local/bin/cursor-agent", ".local/bin/agent", ".local/share/cursor-agent"],
        ),
        ("opencode", Os::Windows) => with_npm("opencode-ai"),
        ("opencode", _) => with_script("curl -fsSL https://opencode.ai/v2/install | bash", vec![".opencode"]),
        // r22-updates: each vendor's own PowerShell line (antigravity.google/docs/getting-started, the CLI tab;
        // dev.meta.ai/docs/muse-code). Antigravity's puts `agy` in `%LOCALAPPDATA%\agy\bin`.
        ("antigravity", Os::Windows) => with_ps("irm https://antigravity.google/cli/install.ps1 | iex"),
        ("muse", Os::Windows) => with_ps("irm https://dev.meta.ai/install.ps1 | iex"),
        ("antigravity", _) => {
            with_script("curl -fsSL https://antigravity.google/cli/install.sh | bash", vec![".local/bin/agy"])
        }
        ("muse", _) => with_script("curl -fsSL https://dev.meta.ai/install.sh | bash", vec![".local/bin/muse"]),
        // r13-agents: Devin's own lines (its troubleshooting page), Pi's (pi.dev): each pins and updates itself.
        ("devin", Os::Windows) => with_ps("irm https://static.devin.ai/cli/setup.ps1 | iex"),
        // r16-devin: the link in `~/.local/bin` and the versions under `~/.local/share/devin` (its install.sh).
        ("devin", _) => with_script(
            "curl -fsSL https://cli.devin.ai/install.sh | bash",
            vec![".local/bin/devin", ".local/share/devin"],
        ),
        ("pi", Os::Windows) => with_ps("irm https://pi.dev/install.ps1 | iex"),
        ("pi", _) => with_script("curl -fsSL https://pi.dev/install.sh | sh", vec![]),
        _ => Err(format!("{n} isn't one Lumen can install. Install it from its own page, then Check again.")),
    }
}

/// r16-devin: every way the agent is installed here, the one [`install`] gives first. Devin on a Mac that has Homebrew
/// also has its cask (`brew install --cask devin-cli`, its docs), second: its own installer is the one its docs give
/// first and the one `devin update` keeps up to date. Where its own can't run here, Homebrew is its one way.
pub fn install_ways(id: &str, os: Os, have: Have, machine: &str) -> Result<Vec<Way>, String> {
    let first = install(id, os, have, machine);
    if !(id == "devin" && os == Os::Mac && have.brew) {
        return first.map(|w| vec![w]);
    }
    let brew = way(
        "brew",
        "Devin from Homebrew".into(),
        vec![brew(&["install", "--cask", "devin-cli"], "Install Devin with Homebrew")],
    );
    Ok(first.into_iter().chain([brew]).collect())
}

/// AGENTS-29: uv, which an ACP agent started with `uvx` (or `uv`) needs, by Astral's own installer, into
/// `~/.local/bin` (where Lumen looks), leaving the person's shell files alone (`UV_NO_MODIFY_PATH`).
pub fn uv(os: Os, have: Have, machine: &str) -> Result<Way, String> {
    let mut w = match os {
        Os::Windows if have.powershell => way(
            "script",
            "uv's own installer".into(),
            vec![Cmd {
                title: "Download and run uv's installer".into(),
                ..powershell("uv", "irm https://astral.sh/uv/install.ps1 | iex")
            }],
        ),
        Os::Windows => return Err(format!("uv's installer runs in PowerShell, which Lumen can't find on {machine}.")),
        _ if have.bash && have.curl => Way {
            leaves: vec![".local/bin/uv", ".local/bin/uvx"],
            ..way(
                "script",
                "uv's own installer".into(),
                vec![Cmd {
                    title: "Download and run uv's installer".into(),
                    ..script("uv", "curl -LsSf https://astral.sh/uv/install.sh | sh")
                }],
            )
        },
        _ => {
            return Err(format!(
                "uv's installer needs bash and curl, and {machine} lacks {}.",
                if have.bash { "curl" } else { "bash" }
            ));
        }
    };
    for c in &mut w.cmds {
        c.env.push(("UV_NO_MODIFY_PATH", "1"));
    }
    Ok(w)
}

/// Whether an ACP agent's command is uv's.
pub fn needs_uv(command: &str) -> bool {
    // By hand, not by `Path`: a Windows path is read the same on any system.
    let name = command.rsplit(['/', '\\']).next().unwrap_or(command).to_ascii_lowercase();
    let name = name.strip_suffix(".exe").or_else(|| name.strip_suffix(".cmd")).unwrap_or(&name);
    matches!(name, "uv" | "uvx")
}

/// How the agent is updated here: its own updater where it has one; else its installer again, which puts in the
/// newest. `found`: where its program is now (Codex from Homebrew is updated by Homebrew).
pub fn update(id: &str, os: Os, have: Have, found: &str, machine: &str) -> Result<Way, String> {
    update_at(id, os, have, found, found, machine)
}

/// A path read the same on any system: `/` for `\`, small letters.
fn norm(p: &str) -> String {
    p.replace('\\', "/").to_ascii_lowercase()
}

/// r22-updates: [`update`] by where the program was found (`found`, as Lumen found it) and where that really is
/// (`real`, past its links: an npm package's program is a link into `node_modules`). Each agent's way is picked by
/// how it was installed, as Codex's Homebrew is: Pi's own installer (its `pi-node` folder) by that installer again,
/// since `pi update` refuses one; Pi from npm by npm; Antigravity from winget by winget. A copy put there by a
/// manager Lumen doesn't run (Homebrew for Antigravity or Muse, Chocolatey, Nix) can't be updated from Lumen, so the
/// update key never lists it, rather than an installer putting a second copy beside it.
pub fn update_at(id: &str, os: Os, have: Have, found: &str, real: &str, machine: &str) -> Result<Way, String> {
    let n = name(id);
    let title = format!("Update {n}");
    let at = format!("{}\n{}", norm(found), norm(real));
    let brewed = at.contains("homebrew") || at.contains("caskroom") || found.starts_with("/usr/local/bin") && have.brew;
    let nix = at.contains("/nix/store/") || at.contains("/.nix-profile/");
    let choco = at.contains("/chocolatey/");
    let npm_put = at.contains("/node_modules/") || at.contains("/appdata/roaming/npm/") || at.contains("/.npm-global/");
    // Its installer again, which puts in the newest.
    let again = || {
        install(id, os, have, machine).map(|mut w| {
            w.label = format!("{n}'s installer again, which puts in the newest");
            w.leaves.clear();
            w.npm = None;
            for c in &mut w.cmds {
                c.title = format!("Run {n}'s installer again");
            }
            w
        })
    };
    let elsewhere = |from: &str| {
        Err(format!("{n} on {machine} came from {from}, which Lumen doesn't run: update it there, then Check again."))
    };
    match id {
        "claude" => Ok(way("own", format!("{n}'s own updater"), vec![own(id, "claude", &["update"], title)])),
        "codex" if brewed && !npm_put => {
            Ok(way("brew", "Homebrew".into(), vec![brew(&["upgrade", "--cask", "codex"], &title)]))
        }
        "codex" if have.npm => Ok(way("npm", "npm".into(), vec![npm(os, "@openai/codex@latest", title)])),
        "codex" => Err(format!("Codex updates with npm, and npm isn't on {machine}.")),
        "cursor" => Ok(way("own", format!("{n}'s own updater"), vec![own(id, "cursor-agent", &["update"], title)])),
        "opencode" => Ok(way("own", format!("{n}'s own updater"), vec![own(id, "opencode", &["upgrade"], title)])),
        // r16-devin: one from Homebrew's cask is updated by Homebrew (as Codex is); its own installer's by itself.
        "devin" if brewed => {
            Ok(way("brew", "Homebrew".into(), vec![brew(&["upgrade", "--cask", "devin-cli"], &title)]))
        }
        "devin" => Ok(way("own", format!("{n}'s own updater"), vec![own(id, "devin", &["update"], title)])),
        // r22-updates: docs.pi.dev/latest/quickstart: "pi update cannot update a Nix installation".
        "pi" if nix => Err(format!("Pi from Nix updates with nix profile upgrade pi, on {machine}.")),
        // Pi's own installer keeps it in a `pi-node` folder (`%LOCALAPPDATA%\pi-node\current\…` on a PC), and
        // `pi update` refuses such a copy: its installer again puts in the newest.
        "pi" if at.contains("pi-node") => again(),
        "pi" if npm_put && have.npm => {
            // The npm line its quickstart gives, `--ignore-scripts` and all.
            let mut c = npm(os, "@earendil-works/pi-coding-agent@latest", title);
            let i = c.args.len() - 1;
            c.args.insert(i, "--ignore-scripts".into());
            c.shown = c.shown.replacen(" @earendil-works", " --ignore-scripts @earendil-works", 1);
            Ok(way("npm", "npm".into(), vec![c]))
        }
        "pi" if npm_put => Err(format!("Pi was installed with npm, and npm isn't on {machine}.")),
        "pi" => Ok(way("own", format!("{n}'s own updater"), vec![own(id, "pi", &["update"], title)])),
        "antigravity" | "muse" if nix => elsewhere("Nix"),
        "antigravity" | "muse" if choco => elsewhere("Chocolatey"),
        "antigravity" | "muse" if brewed => elsewhere("Homebrew"),
        // r22-updates: Antigravity's CLI from winget (`Google.AntigravityCLI`; not `Google.Antigravity`, the desktop
        // app) is updated by winget, which keeps it under `%LOCALAPPDATA%\Microsoft\WinGet`. It has no updater of its
        // own in its docs (no `agy update`), so any other copy takes its installer again, which installs or upgrades.
        "antigravity" if at.contains("/winget/") && have.winget => {
            let args = [
                "upgrade",
                "--id",
                "Google.AntigravityCLI",
                "--exact",
                "--silent",
                "--disable-interactivity",
                "--accept-source-agreements",
                "--accept-package-agreements",
            ];
            Ok(way(
                "winget",
                "winget".into(),
                vec![Cmd {
                    title,
                    prog: Prog::Named("winget"),
                    args: args.iter().map(|a| a.to_string()).collect(),
                    shown: format!("winget {}", args.join(" ")),
                    env: vec![],
                }],
            ))
        }
        "antigravity" if at.contains("/winget/") => {
            Err(format!("Antigravity on {machine} came from winget, and Lumen can't find winget there."))
        }
        // Muse's docs give no updater of its own: its installer again puts in the newest.
        "antigravity" | "muse" => again(),
        _ => Err(format!("{n} isn't one Lumen can update.")),
    }
}

/// r22-updates: a way to update in the words `Agent.updateWay` gives.
pub fn way_words(way: &str) -> &'static str {
    match way {
        "own" => "its own updater",
        "npm" => "npm",
        "brew" => "Homebrew",
        "winget" => "winget",
        _ => "its installer again",
    }
}

/// The ways an agent signs in through Lumen, the person's plan first, or why it can't. `here`: the person asking
/// is at this computer (its own app), so a sign-in that opens the browser opens it where they are.
pub fn sign_in(id: &str, here: bool, machine: &str) -> Result<Vec<Way>, String> {
    let n = name(id);
    let title = |w: &str| format!("Sign in to {n} with {w}");
    match id {
        // `claude auth login --help`: --claudeai for a Claude plan, --console for the Anthropic Console. It prints the
        // address and, with no browser to come back to, asks for the code the page gives.
        "claude" => Ok(vec![
            Way {
                detail: Some("Pro or Max, with your Claude account.".into()),
                ..way(
                    "plan",
                    "Your Claude plan".into(),
                    vec![own(id, "claude", &["auth", "login", "--claudeai"], title("your Claude plan"))],
                )
            },
            Way {
                detail: Some("Billed by use, to that account.".into()),
                ..way(
                    "console",
                    "An Anthropic Console account".into(),
                    vec![own(id, "claude", &["auth", "login", "--console"], title("the Anthropic Console"))],
                )
            },
        ]),
        // developers.openai.com/codex/auth: at the computer the browser opens and comes back by itself; elsewhere a
        // device code, which ChatGPT's security settings must allow.
        "codex" if here => Ok(vec![Way {
            detail: Some("Your browser opens on this computer.".into()),
            ..way("plan", "Your ChatGPT plan".into(), vec![own(id, "codex", &["login"], title("your ChatGPT plan"))])
        }]),
        "codex" => Ok(vec![Way {
            detail: Some("With a code. Device code sign-in must be on in ChatGPT's security settings.".into()),
            ..way(
                "plan",
                "Your ChatGPT plan".into(),
                vec![own(id, "codex", &["login", "--device-auth"], title("your ChatGPT plan"))],
            )
        }]),
        // cursor.com/docs/cli/reference/authentication: NO_OPEN_BROWSER prints the address instead of opening one.
        "cursor" => {
            let mut c = own(id, "cursor-agent", &["login"], title("your Cursor account"));
            if !here {
                c.env.push(("NO_OPEN_BROWSER", "1"));
            }
            Ok(vec![Way {
                detail: Some("Your Cursor plan.".into()),
                ..way("plan", "Your Cursor account".into(), vec![c])
            }])
        }
        // `muse login --help`: "approve a code in your browser".
        "muse" => Ok(vec![Way {
            detail: Some("Your Muse plan, with a code.".into()),
            ..way("plan", "Your Meta account".into(), vec![own(id, "muse", &["login"], title("your Meta account"))])
        }]),
        // r13-agents: `devin auth login` opens the browser at the computer; elsewhere it takes a token pasted
        // (`--force-manual-token-flow`, its reference).
        "devin" => Ok(vec![Way {
            detail: Some(
                if here { "Your browser opens on this computer." } else { "With a token from its page, pasted here." }
                    .into(),
            ),
            ..way(
                "plan",
                "Your Devin account".into(),
                vec![if here {
                    own(id, "devin", &["auth", "login"], title("your Devin account"))
                } else {
                    own(id, "devin", &["auth", "login", "--force-manual-token-flow"], title("your Devin account"))
                }],
            )
        }]),
        "pi" => Err(format!(
            "Pi signs in to each provider on its own: run pi auth login and choose one, or set its key in Pi's environment values, on {machine}, then Check again."
        )),
        "opencode" => Err(format!(
            "OpenCode signs in through its own list of providers, which needs its own screen: run opencode auth login in a terminal on {machine}, then Check again."
        )),
        "antigravity" => Err(format!(
            "Antigravity signs in inside its own screen: run agy in a terminal on {machine} and follow it, then Check again."
        )),
        _ => Err(format!("{n} signs in its own way: see its page, then Check again.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Have = Have { npm: true, brew: true, bash: true, curl: true, powershell: true, winget: true };
    const BARE: Have = Have { npm: false, brew: false, bash: true, curl: true, powershell: true, winget: false };

    #[test]
    fn every_agent_installs_its_own_way_on_a_mac_and_linux() {
        for os in [Os::Mac, Os::Linux] {
            for id in AGENTS {
                let w = install(id, os, ALL, "Mac mini").unwrap_or_else(|e| panic!("{id} {os:?}: {e}"));
                assert!(!w.cmds.is_empty(), "{id}");
                for c in &w.cmds {
                    assert!(!c.shown.contains("sudo"), "{id}: {}", c.shown);
                }
            }
        }
        let c = &install("claude", Os::Mac, ALL, "m").unwrap().cmds[0];
        assert_eq!(c.shown, "curl -fsSL https://claude.ai/install.sh | bash");
        assert_eq!(c.args, ["-c", "set -o pipefail; curl -fsSL https://claude.ai/install.sh | bash"]);
        assert_eq!(install("codex", Os::Mac, ALL, "m").unwrap().cmds[0].shown, "brew install --cask codex");
        assert_eq!(
            install("codex", Os::Linux, ALL, "m").unwrap().cmds[0].shown,
            "npm install -g --prefix ~/.npm-global @openai/codex"
        );
        assert_eq!(
            install("opencode", Os::Linux, ALL, "m").unwrap().cmds[0].shown,
            "curl -fsSL https://opencode.ai/v2/install | bash"
        );
    }

    #[test]
    fn a_pc_runs_the_vendors_powershell_line_or_npm() {
        assert_eq!(
            install("claude", Os::Windows, ALL, "PC").unwrap().cmds[0].shown,
            "irm https://claude.ai/install.ps1 | iex"
        );
        assert_eq!(
            install("cursor", Os::Windows, ALL, "PC").unwrap().cmds[0].shown,
            "irm 'https://cursor.com/install?win32=true' | iex"
        );
        assert_eq!(install("codex", Os::Windows, ALL, "PC").unwrap().cmds[0].shown, "npm install -g @openai/codex");
        assert_eq!(install("opencode", Os::Windows, ALL, "PC").unwrap().cmds[0].shown, "npm install -g opencode-ai");
        assert_eq!(
            install("muse", Os::Windows, ALL, "PC").unwrap().cmds[0].shown,
            "irm https://dev.meta.ai/install.ps1 | iex"
        );
        assert_eq!(
            install("antigravity", Os::Windows, ALL, "PC").unwrap().cmds[0].shown,
            "irm https://antigravity.google/cli/install.ps1 | iex"
        );
    }

    #[test]
    fn without_node_npm_agents_say_why_and_a_mac_with_homebrew_gets_node_first() {
        let e = install("codex", Os::Linux, BARE, "build-box").unwrap_err();
        assert!(e.contains("Node.js isn't on build-box"), "{e}");
        let w = install("codex", Os::Mac, Have { npm: false, brew: false, ..ALL }, "m");
        assert!(w.is_err());
        let w = install("opencode", Os::Windows, Have { npm: false, ..ALL }, "PC").unwrap_err();
        assert!(w.contains("Node.js"), "{w}");
        let w = install("claude", Os::Linux, Have { bash: false, ..ALL }, "m").unwrap();
        assert_eq!(w.npm, Some("@anthropic-ai/claude-code"));
    }

    #[test]
    fn uv_comes_from_astrals_own_installer_and_leaves_the_shell_files_alone() {
        let w = uv(Os::Linux, ALL, "m").unwrap();
        assert_eq!(w.cmds[0].shown, "curl -LsSf https://astral.sh/uv/install.sh | sh");
        assert_eq!(w.cmds[0].env, [("UV_NO_MODIFY_PATH", "1")]);
        assert_eq!(w.leaves, [".local/bin/uv", ".local/bin/uvx"]);
        assert_eq!(uv(Os::Windows, ALL, "PC").unwrap().cmds[0].shown, "irm https://astral.sh/uv/install.ps1 | iex");
        assert!(needs_uv("uvx") && needs_uv("/opt/bin/uv") && needs_uv(r"C:\tools\uvx.exe") && !needs_uv("goose"));
    }

    #[test]
    fn updates_use_the_agents_own_updater() {
        assert_eq!(
            update("claude", Os::Mac, ALL, "/Users/x/.local/bin/claude", "m").unwrap().cmds[0].shown,
            "claude update"
        );
        assert_eq!(
            update("codex", Os::Mac, ALL, "/opt/homebrew/bin/codex", "m").unwrap().cmds[0].shown,
            "brew upgrade --cask codex"
        );
        assert_eq!(
            update("codex", Os::Linux, ALL, "/home/x/.npm-global/bin/codex", "m").unwrap().cmds[0].shown,
            "npm install -g --prefix ~/.npm-global @openai/codex@latest"
        );
        assert_eq!(update("opencode", Os::Linux, ALL, "x", "m").unwrap().cmds[0].shown, "opencode upgrade");
        let w = update("muse", Os::Linux, ALL, "x", "m").unwrap();
        assert!(w.leaves.is_empty(), "an update never takes out what was there");
        let w = update("muse", Os::Windows, ALL, r"C:\Users\x\.local\bin\muse.exe", "PC").unwrap();
        assert_eq!(w.cmds[0].shown, "irm https://dev.meta.ai/install.ps1 | iex");
    }

    #[test]
    fn sign_ins_are_the_agents_own_and_say_why_where_lumen_cant() {
        let c = &sign_in("claude", false, "m").unwrap()[0].cmds[0];
        assert_eq!(c.shown, "claude auth login --claudeai");
        assert_eq!(sign_in("codex", false, "m").unwrap()[0].cmds[0].shown, "codex login --device-auth");
        assert_eq!(sign_in("codex", true, "m").unwrap()[0].cmds[0].shown, "codex login");
        assert_eq!(sign_in("cursor", false, "m").unwrap()[0].cmds[0].env, [("NO_OPEN_BROWSER", "1")]);
        assert!(sign_in("cursor", true, "m").unwrap()[0].cmds[0].env.is_empty());
        assert!(sign_in("opencode", false, "build-box").unwrap_err().contains("on build-box"));
        assert!(sign_in("antigravity", true, "m").is_err());
    }

    #[test]
    fn devin_and_pi_install_update_and_sign_in_their_own_way() {
        assert_eq!(
            install("devin", Os::Mac, ALL, "m").unwrap().cmds[0].shown,
            "curl -fsSL https://cli.devin.ai/install.sh | bash"
        );
        assert_eq!(
            install("devin", Os::Windows, ALL, "PC").unwrap().cmds[0].shown,
            "irm https://static.devin.ai/cli/setup.ps1 | iex"
        );
        assert_eq!(
            install("pi", Os::Linux, ALL, "m").unwrap().cmds[0].shown,
            "curl -fsSL https://pi.dev/install.sh | sh"
        );
        assert_eq!(
            install("pi", Os::Windows, ALL, "PC").unwrap().cmds[0].shown,
            "irm https://pi.dev/install.ps1 | iex"
        );
        assert_eq!(update("devin", Os::Mac, ALL, "x", "m").unwrap().cmds[0].shown, "devin update");
        assert_eq!(update("pi", Os::Mac, ALL, "x", "m").unwrap().cmds[0].shown, "pi update");
        assert_eq!(sign_in("devin", true, "m").unwrap()[0].cmds[0].shown, "devin auth login");
        assert_eq!(
            sign_in("devin", false, "m").unwrap()[0].cmds[0].shown,
            "devin auth login --force-manual-token-flow"
        );
        assert!(sign_in("pi", true, "build-box").unwrap_err().contains("on build-box"));
        assert_eq!((programs("devin"), programs("pi")), (&["devin"][..], &["pi"][..]));
    }

    #[test]
    fn devin_has_homebrew_as_a_second_way_on_a_mac_that_has_it() {
        let ids = |ws: Vec<Way>| ws.iter().map(|w| (w.id, w.cmds[0].shown.clone())).collect::<Vec<_>>();
        assert_eq!(
            ids(install_ways("devin", Os::Mac, ALL, "m").unwrap()),
            [
                ("script", "curl -fsSL https://cli.devin.ai/install.sh | bash".to_string()),
                ("brew", "brew install --cask devin-cli".to_string())
            ]
        );
        let w = &install_ways("devin", Os::Mac, ALL, "m").unwrap()[0];
        assert_eq!(w.leaves, [".local/bin/devin", ".local/share/devin"]);
        assert_eq!(install_ways("devin", Os::Mac, Have { brew: false, ..ALL }, "m").unwrap().len(), 1);
        assert_eq!(install_ways("devin", Os::Linux, ALL, "m").unwrap().len(), 1, "a cask is a Mac's alone");
        assert_eq!(
            ids(install_ways("devin", Os::Windows, ALL, "PC").unwrap()),
            [("script", "irm https://static.devin.ai/cli/setup.ps1 | iex".to_string())]
        );
        // Without curl its own installer can't run, and Homebrew is its one way.
        assert_eq!(ids(install_ways("devin", Os::Mac, Have { curl: false, ..ALL }, "m").unwrap())[0].0, "brew");
        assert!(install_ways("devin", Os::Linux, Have { curl: false, ..ALL }, "m").is_err());
        assert_eq!(install_ways("claude", Os::Mac, ALL, "m").unwrap().len(), 1);
        assert_eq!(
            update("devin", Os::Mac, ALL, "/opt/homebrew/bin/devin", "m").unwrap().cmds[0].shown,
            "brew upgrade --cask devin-cli"
        );
        assert_eq!(
            update("devin", Os::Mac, ALL, "/Users/x/.local/bin/devin", "m").unwrap().cmds[0].shown,
            "devin update"
        );
        assert_eq!(site("devin"), "https://docs.devin.ai/cli");
    }

    /// r22-updates: each way picked by where the program was found.
    #[test]
    fn pi_updates_by_how_it_was_installed() {
        let pc = |found: &str, real: &str| update_at("pi", Os::Windows, ALL, found, real, "PC");
        // Pi's own installer on a PC: `pi update` refuses that copy, so its installer runs again.
        let f = r"C:\Users\dev\AppData\Local\pi-node\current\bin\pi.cmd";
        let w = pc(f, f).unwrap();
        assert_eq!((w.id, w.cmds[0].shown.as_str()), ("script", "irm https://pi.dev/install.ps1 | iex"));
        assert!(w.leaves.is_empty() && w.npm.is_none());
        assert_eq!(way_words(w.id), "its installer again");
        // The same on a Mac and Linux.
        let f = "/Users/dev/.local/share/pi-node/current/bin/pi";
        assert_eq!(
            update_at("pi", Os::Mac, ALL, f, f, "m").unwrap().cmds[0].shown,
            "curl -fsSL https://pi.dev/install.sh | sh"
        );
        // npm's global folder on a PC (its shim), and a link into node_modules on a Mac.
        let f = r"C:\Users\dev\AppData\Roaming\npm\pi.cmd";
        let w = pc(f, f).unwrap();
        assert_eq!(w.cmds[0].shown, "npm install -g --ignore-scripts @earendil-works/pi-coding-agent@latest");
        assert_eq!(w.cmds[0].args, ["install", "-g", "--ignore-scripts", "@earendil-works/pi-coding-agent@latest"]);
        assert_eq!(way_words(w.id), "npm");
        let w = update_at(
            "pi",
            Os::Mac,
            ALL,
            "/opt/homebrew/bin/pi",
            "/opt/homebrew/lib/node_modules/@earendil-works/pi-coding-agent/dist/cli.js",
            "m",
        )
        .unwrap();
        assert_eq!(w.id, "npm");
        let codex = update_at(
            "codex",
            Os::Mac,
            ALL,
            "/opt/homebrew/bin/codex",
            "/opt/homebrew/lib/node_modules/@openai/codex/bin/codex.js",
            "m",
        )
        .unwrap();
        assert_eq!(codex.id, "npm");
        assert!(
            update_at("pi", Os::Mac, Have { npm: false, ..ALL }, "/x/bin/pi", "/x/lib/node_modules/p/cli.js", "m")
                .is_err()
        );
        // Anything else: its own updater; Nix: not from Lumen.
        assert_eq!(
            update_at("pi", Os::Linux, ALL, "/home/dev/bin/pi", "/home/dev/bin/pi", "m").unwrap().cmds[0].shown,
            "pi update"
        );
        let e = update_at("pi", Os::Linux, ALL, "/home/dev/.nix-profile/bin/pi", "/nix/store/abc-pi/bin/pi", "box")
            .unwrap_err();
        assert!(e.contains("nix profile upgrade pi") && e.contains("box"), "{e}");
    }

    #[test]
    fn antigravity_and_muse_update_on_every_system() {
        // Antigravity's installer on a PC puts agy in %LOCALAPPDATA%\agy\bin: its installer again.
        let f = r"C:\Users\dev\AppData\Local\agy\bin\agy.exe";
        let w = update_at("antigravity", Os::Windows, ALL, f, f, "PC").unwrap();
        assert_eq!(w.cmds[0].shown, "irm https://antigravity.google/cli/install.ps1 | iex");
        assert_eq!(w.cmds[0].title, "Run Antigravity's installer again");
        // From winget: winget, by the CLI's own id (never the desktop app's Google.Antigravity).
        let f = r"C:\Users\dev\AppData\Local\Microsoft\WinGet\Links\agy.exe";
        let w = update_at("antigravity", Os::Windows, ALL, f, f, "PC").unwrap();
        assert_eq!(w.id, "winget");
        assert_eq!(w.cmds[0].prog, Prog::Named("winget"));
        assert!(
            w.cmds[0].shown.starts_with("winget upgrade --id Google.AntigravityCLI --exact"),
            "{}",
            w.cmds[0].shown
        );
        assert!(!w.cmds[0].args.iter().any(|a| a == "Google.Antigravity"));
        assert_eq!(way_words(w.id), "winget");
        assert!(update_at("antigravity", Os::Windows, Have { winget: false, ..ALL }, f, f, "PC").is_err());
        // On a Mac and Linux: its installer again.
        let f = "/Users/dev/.local/bin/agy";
        assert_eq!(
            update_at("antigravity", Os::Mac, ALL, f, f, "m").unwrap().cmds[0].shown,
            "curl -fsSL https://antigravity.google/cli/install.sh | bash"
        );
        // Muse on a PC and a Mac.
        let f = r"C:\Users\dev\.local\bin\muse.exe";
        assert_eq!(
            update_at("muse", Os::Windows, ALL, f, f, "PC").unwrap().cmds[0].shown,
            "irm https://dev.meta.ai/install.ps1 | iex"
        );
        assert_eq!(
            update("muse", Os::Mac, ALL, "/Users/dev/.local/bin/muse", "m").unwrap().cmds[0].shown,
            "curl -fsSL https://dev.meta.ai/install.sh | bash"
        );
        // Copies another manager put there are never given a second copy beside them.
        let f = r"C:\ProgramData\chocolatey\bin\agy.exe";
        assert!(update_at("antigravity", Os::Windows, ALL, f, f, "PC").unwrap_err().contains("Chocolatey"));
        assert!(update("muse", Os::Mac, ALL, "/opt/homebrew/bin/muse", "m").unwrap_err().contains("Homebrew"));
        // Without PowerShell, a PC can't run either installer.
        let f = r"C:\Users\dev\.local\bin\muse.exe";
        assert!(update_at("muse", Os::Windows, Have { powershell: false, ..ALL }, f, f, "PC").is_err());
    }

    #[test]
    fn every_known_agent_has_a_way_in_words_or_says_why_not() {
        for id in AGENTS {
            for os in [Os::Mac, Os::Windows, Os::Linux] {
                let f = if os == Os::Windows { r"C:\Users\dev\.local\bin\x.exe" } else { "/home/dev/.local/bin/x" };
                match update(id, os, ALL, f, "m") {
                    Ok(w) => assert!(!way_words(w.id).is_empty() && !w.cmds.is_empty(), "{id} {os:?}"),
                    Err(e) => panic!("{id} {os:?}: {e}"),
                }
            }
        }
        assert!(update("goose", Os::Mac, ALL, "/x", "m").is_err());
    }
}
