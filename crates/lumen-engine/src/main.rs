//! `lumen-engine`: the Lumen Next engine as a program.

#[path = "preview_html.rs"]
mod preview_html;

use std::{path::PathBuf, process::ExitCode};

use lumen_engine::{Config, proc::Search};

const HELP: &str = "lumen-engine: the Lumen Next engine

Usage: lumen-engine [options]
       lumen-engine cli ...     the lumen command (docs/HEALTH.md); run by the name lumen it is that command
       lumen-engine update      look for an update now, and put it in place (docs/UPDATES.md)
       lumen-engine install     run this engine as a service that starts at sign-in [--print] [--no-start]
       lumen-engine uninstall   stop the service and take it away (the program and the data stay)
       lumen-engine code        show a pairing code for a phone (or a computer joining), with its QR picture, from
                                the engine running here: for a server nobody sits at (docs/CLOUD.md)
       lumen-engine cloud-join <file>   keep a cloud machine's join file for the engine, which joins its owner's
                                set by itself when it starts (what Cloud's set-up runs; docs/CLOUD.md)

  --home <folder>   data folder (default: LUMEN_COMMUNITY_HOME, or the platform's app data + LumenCommunity)
  --port <n>        port on 127.0.0.1 (default: LUMEN_COMMUNITY_PORT, or 47610, or any free port);
                    0 takes any free port
  --remote-port <n> the remote listener's port for other devices (default: LUMEN_COMMUNITY_REMOTE_PORT, or
                    the port it had last time, or 47611, or any free port); 0 takes any free port
  --remote-bind <ip> where the remote listener binds (default: LUMEN_COMMUNITY_REMOTE_BIND, or every
                    interface, 0.0.0.0); 127.0.0.1 keeps it on this computer (a relay still works)
  --fake-agent      turn on the scripted fake agent (also LUMEN_NEXT_FAKE=1, never for --parent-stdin or
                    --service, the app's and the service's engines); tests and checkers: every outside
                    service (fonts, icons, Discord, Telegram, Slack) is a stand-in on this computer
  --parent-stdin    stop cleanly when standard input closes: for an app that starts the engine
                    and holds its input, so the engine and its agents end with the app
  --test-clock      take the local-only method test.clock, which moves the engine's clock on (for
                    end-to-end checks; also LUMEN_NEXT_TEST_CLOCK=1). Never for an app
  join <link>       join the set of the computer that showed this code (Settings → Devices → Join
                    another computer's set, there), then go on as the engine (SET.md)
  --service         run by a service manager (install writes it): after an update the engine ends with
                    75, and the service starts the new build
  --self-check      start an engine in an empty folder on a free port, check it answers, and stop:
                    what an update runs before it trusts a new build
  --version         print the version
  --help            print this
";

pub(crate) fn main() -> ExitCode {
    let mut home: Option<PathBuf> = None;
    let mut port: Option<u16> = std::env::var("LUMEN_COMMUNITY_PORT").ok().and_then(|p| p.parse().ok());
    let fake_env = std::env::var("LUMEN_NEXT_FAKE").is_ok_and(|v| v == "1");
    let mut fake = false;
    let mut parent_stdin = false;
    let mut test_clock = std::env::var("LUMEN_NEXT_TEST_CLOCK").is_ok_and(|v| v == "1");
    let mut remote_bind: Option<std::net::IpAddr> =
        std::env::var("LUMEN_COMMUNITY_REMOTE_BIND").ok().and_then(|p| p.parse().ok());
    let mut remote_port: Option<u16> = std::env::var("LUMEN_COMMUNITY_REMOTE_PORT").ok().and_then(|p| p.parse().ok());
    let mut join: Option<String> = None;
    let mut service = false;
    let mut self_check = false;
    let all: Vec<String> = std::env::args().skip(1).collect();
    if all.first().map(String::as_str) == Some("preview-html") {
        return if preview_html::serve().is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }
    // PROTOCOL-2.md, "Agents that outlive a restart": this program as a keeper of one agent (the engine starts it).
    if all.first().map(String::as_str) == Some("keep") {
        let Some(dir) = all.get(1) else { return ExitCode::from(2) };
        return ExitCode::from(lumen_engine::keep::keeper_main(std::path::Path::new(dir)) as u8);
    }
    // r17-terms: MCP over stdio for Lumen's tools, for an agent that takes no MCP by address (tools/hand.rs).
    if all.first().map(String::as_str) == Some("mcp-stdio") {
        return ExitCode::from(lumen_engine::tools::hand::bridge_main() as u8);
    }
    // HEALTH.md: run by the name `lumen` (the link Settings, Health puts on PATH), or as `cli`, this is the command.
    let named = std::env::args_os()
        .next()
        .and_then(|a| PathBuf::from(a).file_stem().map(|s| s.to_string_lossy().to_lowercase()))
        .is_some_and(|s| s == "lumen");
    if named {
        return lumen_engine::cli::main(all);
    }
    if all.first().is_some_and(|a| a == "cli") {
        return lumen_engine::cli::main(all[1..].to_vec());
    }
    if let Some(cmd) =
        all.first().filter(|c| matches!(c.as_str(), "update" | "install" | "uninstall" | "code" | "cloud-join"))
    {
        return command(cmd, &all[1..]);
    }
    let mut args = all.into_iter();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--home" => home = args.next().map(PathBuf::from),
            "--port" => match args.next().and_then(|p| p.parse().ok()) {
                Some(p) => port = Some(p),
                None => {
                    eprintln!("--port needs a number");
                    return ExitCode::from(2);
                }
            },
            "--remote-port" => match args.next().and_then(|p| p.parse().ok()) {
                Some(p) => remote_port = Some(p),
                None => {
                    eprintln!("--remote-port needs a number");
                    return ExitCode::from(2);
                }
            },
            "join" | "--join" => match args.next() {
                Some(l) => join = Some(l),
                None => {
                    eprintln!("join needs the link the other computer shows");
                    return ExitCode::from(2);
                }
            },
            "--fake-agent" => fake = true,
            // Round 26 (Sam's 50: "remove demo agents from mobile and pc entirely from the full build"): the app no
            // longer has a Demo agent. An app from before still passes the switch: its engine is the app's, every
            // outside service real (round 18's reason) and no scripted agent.
            "--demo-agent" => {}
            "--service" => service = true,
            "--self-check" => self_check = true,
            "--parent-stdin" => parent_stdin = true,
            "--test-clock" => test_clock = true,
            "--remote-bind" => match args.next().and_then(|p| p.parse().ok()) {
                Some(ip) => remote_bind = Some(ip),
                None => {
                    eprintln!("--remote-bind needs an address");
                    return ExitCode::from(2);
                }
            },
            "--version" => {
                println!(
                    "lumen-engine {} (protocol {})",
                    lumen_update::version_words(env!("CARGO_PKG_VERSION"), lumen_update::BUILD),
                    lumen_proto::PROTOCOL
                );
                return ExitCode::SUCCESS;
            }
            "--help" | "-h" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown option {other}\n\n{HELP}");
                return ExitCode::from(2);
            }
        }
    }
    // r27-steer (Sam's 92: "the demo agent is still there as a provider"): the app's engine (`--parent-stdin`) and the
    // service's (`--service`) never have the scripted agent from the environment: a LUMEN_NEXT_FAKE=1 left in the
    // computer's environment (a shell, `launchctl setenv`) by a test or a checker would list the Demo agent in her app.
    // Only `--fake-agent` turns it on there; a bare engine (tests, checkers) still reads the variable.
    if fake_env && !(parent_stdin || service) {
        fake = true;
    }
    if self_check {
        return run_self_check();
    }
    let Some(home) = home.or_else(lumen_proto::data_dir) else {
        eprintln!("no data folder: set LUMEN_COMMUNITY_HOME or pass --home");
        return ExitCode::from(2);
    };
    // HEALTH.md: a panic leaves a crash record in the data folder.
    lumen_engine::setup::crash::hook(&home);
    // UPDATES.md, "The guard": a lone engine counts this start of a new build, or puts the build before back.
    let exe = std::env::current_exe().ok();
    if !parent_stdin && let Some(exe) = &exe {
        match lumen_engine::update::guard_at_start(&home, exe) {
            Ok(false) => {}
            Ok(true) => return start_again(exe, service),
            Err(e) => eprintln!("lumen-engine: {e}"),
        }
    }
    // A build made broken on purpose, for the guard's own test (never set for a release): it passes its self-check
    // and dies when it runs for real.
    if option_env!("LUMEN_TEST_BROKEN_BUILD").is_some() {
        eprintln!("lumen-engine: this build is broken on purpose (LUMEN_TEST_BROKEN_BUILD)");
        return ExitCode::from(1);
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(8)
        // Unoptimized account and pairing futures need additional stack in debug builds.
        .thread_stack_size(if cfg!(debug_assertions) { 8 << 20 } else { 1 << 20 })
        .enable_all()
        .build()
        .expect("the runtime");
    rt.block_on(async move {
        // The stop signals are taken before engine.json says the engine is there, so that a stop
        // sent the moment it appears is not lost.
        let stop = stop_signal(parent_stdin);
        let carrier = if parent_stdin { lumen_proto::UpdateCarrier::App } else { lumen_proto::UpdateCarrier::Engine };
        let updates = lumen_engine::update::Setup { service, ..lumen_engine::update::Setup::from_build(carrier) };
        let mut config = Config {
            fake_agent: fake,
            // Round 16: with the fake agent (the checkers' engine) no MCP server's command is started by the engine.
            mcp_icons: !fake,
            search: Search::from_env(),
            // r24-tailscale: the app's engine reads Tailscale; the checkers' (fake agent) does not.
            tailscale: lumen_engine::tailscale::Read::for_app(fake),
            remote_port,
            test_clock,
            updates,
            keep_awake: true,
            // r22-updates: the agents' newest versions from npm's registry (none for the checkers' fake agent).
            agent_registry: std::env::var("LUMEN_NEXT_NPM_REGISTRY")
                .ok()
                .filter(|v| !v.is_empty())
                .or_else(|| (!fake).then(|| lumen_engine::setup::updates::NPM.to_string())),
            // Kept agents need a keeper in a session of its own: a Mac and Linux.
            keeper: if cfg!(unix) { std::env::current_exe().ok() } else { None },
            ..Config::new(home)
        };
        if let Some(ip) = remote_bind {
            config.remote_bind = ip;
        }
        // PROJECTS.md: a server nobody is at has no app to choose where new projects go.
        config.projects_home_default = !parent_stdin;
        // PROJECTS.md: for end-to-end checks only, on an engine with the test clock: git settings for a clone (a
        // local bare repository standing in for a remote one), separated by ";".
        if test_clock && let Ok(v) = std::env::var("LUMEN_NEXT_CLONE_CONFIG") {
            config.clone_config = v.split(';').map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect();
        }
        // ADDONS.md (round 19's join): for end-to-end checks only, on an engine with the test clock: every add-on
        // fetch goes to this stand-in on this computer (plain http), after its host and grants are checked.
        if test_clock && let Ok(v) = std::env::var("LUMEN_NEXT_ADDON_FETCH_STANDIN") {
            config.addon_fetch_standin = Some(v);
        }
        // r17-terms: Lumen's tools over stdio, for an ACP agent that takes no MCP by address: this program itself.
        if let Ok(me) = std::env::current_exe() {
            lumen_engine::tools::hand::set_bridge(me);
        }
        let running = match lumen_engine::start(config, port).await {
            Ok(r) => r,
            Err(e) => {
                eprintln!("lumen-engine: {e}");
                return ExitCode::from(if e.kind() == std::io::ErrorKind::AddrInUse { 3 } else { 1 });
            }
        };
        println!(
            "lumen-engine {} listening on 127.0.0.1:{} ({})",
            env!("CARGO_PKG_VERSION"),
            running.port,
            running.home.display()
        );
        if let Some(link) = join {
            match running.engine.set_join(&link).await {
                Ok(()) => println!("lumen-engine: joined the set; this computer is linked with its computers"),
                Err(e) => eprintln!("lumen-engine: could not join: {e}"),
            }
        }
        let engine = running.engine.clone();
        // Round 16 (recover): an engine that stops answering is started again (watchdog.rs).
        lumen_engine::watchdog::start(
            engine.clone(),
            if service {
                lumen_engine::watchdog::Again::Service
            } else if parent_stdin {
                lumen_engine::watchdog::Again::Code(lumen_engine::update::RESTART_CODE)
            } else {
                match &exe {
                    Some(p) => lumen_engine::watchdog::Again::Program(p.clone()),
                    None => lumen_engine::watchdog::Again::Code(1),
                }
            },
        );
        // HEALTH.md: a restart asked for (a device's Restart, a Restore, a Reset).
        let mut asked = false;
        let restart = tokio::select! {
            _ = stop => false,
            _ = engine.updates().restart_wanted() => true,
            _ = engine.health_rt().restart_wanted() => {
                asked = true;
                false
            }
        };
        // Ending for a restart (its own update, `lumen-engine update` having the service restart it, the app
        // restarting to update), the agents it kept go on and the next start picks them up; a stop otherwise stops
        // them.
        if restart || RESTARTING.load(std::sync::atomic::Ordering::SeqCst) || lumen_engine::keep::take_restart_mark(&running.home) {
            engine.keep_agents();
        }
        running.shutdown().await;
        if asked {
            println!("lumen-engine: restarting, as asked");
            // Under the app or a service, the one that started it starts it again; alone, it starts itself.
            if service || parent_stdin {
                if service {
                    lumen_engine::service::ask_windows_to_start_again();
                }
                return ExitCode::from(lumen_engine::update::RESTART_CODE);
            }
            return match &exe {
                Some(exe) => start_again(exe, false),
                None => ExitCode::SUCCESS,
            };
        }
        if restart {
            println!("lumen-engine: a new build is in place; ending so the service starts it");
            lumen_engine::service::ask_windows_to_start_again();
            return ExitCode::from(lumen_engine::update::RESTART_CODE);
        }
        ExitCode::SUCCESS
    })
}

/// `update`, `install`, `uninstall`.
fn command(cmd: &str, rest: &[String]) -> ExitCode {
    let Some(home) = lumen_proto::data_dir() else {
        eprintln!("no data folder: set LUMEN_COMMUNITY_HOME");
        return ExitCode::from(2);
    };
    let said = match cmd {
        "update" => {
            let Ok(exe) = std::env::current_exe() else {
                eprintln!("this program does not know where it is");
                return ExitCode::from(1);
            };
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("the runtime");
            rt.block_on(lumen_engine::update::cli_update(home, exe))
        }
        "install" if rest.iter().any(|a| a == "--print") => Ok(lumen_engine::service::describe(&home)),
        "install" => lumen_engine::service::install(&home, !rest.iter().any(|a| a == "--no-start")),
        "code" => {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("the runtime");
            rt.block_on(pairing_code(home))
        }
        "cloud-join" => match rest.first() {
            Some(f) => lumen_engine::cloud::join::take_file(&home, std::path::Path::new(f)),
            None => Err("cloud-join needs the join file".into()),
        },
        _ => lumen_engine::service::uninstall(),
    };
    match said {
        Ok(s) => {
            println!("{s}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("lumen-engine {cmd}: {e}");
            ExitCode::from(1)
        }
    }
}

/// `lumen-engine code`: a pairing code from the engine running here, as Settings → Devices shows one: its link, its
/// QR picture drawn in the terminal and how long it works.
async fn pairing_code(home: PathBuf) -> Result<String, String> {
    let opts = lumen_client::Options {
        home: Some(home),
        client_name: "lumen-engine code".into(),
        reconnect: false,
        ..Default::default()
    };
    let (client, _, _) = lumen_client::Client::connect(opts)
        .await
        .map_err(|e| format!("the engine isn't running here, or can't be reached ({e}). Start it first: lumen-engine install"))?;
    let r: lumen_proto::RemoteState =
        client.call::<lumen_proto::RemotePairStart>(lumen_proto::Empty {}).await.map_err(|e| e.to_string())?;
    let p = r.pairing.ok_or("the engine gave no code")?;
    let minutes = ((p.expires_at - lumen_engine::util::now_ms()).max(0) + 59_999) / 60_000;
    Ok(format!(
        "{}\n{}\n\nOn a phone: Lumen → Scan the code (or paste the link).\nOn a computer: Settings → Devices → Join another computer's set.\nIt works once, for {minutes} minutes.",
        qr_text(&p.link),
        p.link
    ))
}

/// A QR picture in the terminal: two rows of modules a line, light modules drawn (for a dark terminal), with its
/// quiet zone.
fn qr_text(text: &str) -> String {
    let Ok(q) = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium) else { return String::new() };
    let n = q.size();
    let dark = |x: i32, y: i32| x >= 0 && y >= 0 && x < n && y < n && q.get_module(x, y);
    let mut out = String::new();
    let mut y = -2;
    while y < n + 2 {
        for x in -2..n + 2 {
            out.push(match (dark(x, y), dark(x, y + 1)) {
                (false, false) => '█',
                (false, true) => '▀',
                (true, false) => '▄',
                (true, true) => ' ',
            });
        }
        out.push('\n');
        y += 2;
    }
    out
}

/// `--self-check`: an engine in an empty folder of its own (LUMEN_COMMUNITY_HOME when the caller gives one, which the
/// update does), on a free port on 127.0.0.1, with nothing turned on; it must answer a connection, then it stops.
fn run_self_check() -> ExitCode {
    let home = std::env::var_os("LUMEN_COMMUNITY_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join(format!("lumen-self-check-{}", std::process::id())));
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("the runtime");
    let r = rt.block_on(async {
        // No agent is looked for: the search path is the empty folder itself.
        let config = Config {
            remote_bind: std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
            search: Search { path: Some(home.clone().into_os_string()), instance: None },
            ..Config::new(home.clone())
        };
        let running = lumen_engine::start(config, Some(0)).await.map_err(|e| e.to_string())?;
        let answered = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            tokio::net::TcpStream::connect(("127.0.0.1", running.port)),
        )
        .await;
        running.shutdown().await;
        match answered {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(e)) => Err(e.to_string()),
            Err(_) => Err("no answer in 10 s".to_string()),
        }
    });
    let _ = std::fs::remove_dir_all(&home);
    match r {
        Ok(()) => {
            println!("{}{}", lumen_update::swap::SELF_CHECK_OK, lumen_update::BUILD);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("lumen-engine self-check: failed: {e}");
            ExitCode::from(1)
        }
    }
}

/// The guard put the build before back: under a service, end so the manager starts it; otherwise start it here with
/// the same arguments.
fn start_again(exe: &std::path::Path, service: bool) -> ExitCode {
    if service {
        lumen_engine::service::ask_windows_to_start_again();
        return ExitCode::from(lumen_engine::update::RESTART_CODE);
    }
    match std::process::Command::new(exe).args(std::env::args_os().skip(1)).spawn() {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lumen-engine: the build before could not be started: {e}");
            ExitCode::from(1)
        }
    }
}

/// Ctrl-C everywhere; SIGTERM too on Unix (what a service manager sends); and with `--parent-stdin`, the end of
/// standard input (the app that started the engine closed it, or quit or died, which closes it too). All are
/// registered when this is called, not when the future is first polled.
/// The app that started this engine said, before it closed the engine's input, that it is restarting (to update).
static RESTARTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn stop_signal(parent_stdin: bool) -> impl std::future::Future<Output = ()> {
    #[cfg(unix)]
    let term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok();
    // A Ctrl-C handler that could not be set (a process with no console on Windows can meet this) must not read
    // as a Ctrl-C: it then waits for ever and the other ways to stop remain.
    let ctrl_c = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    let (eof_tx, eof_rx) = tokio::sync::oneshot::channel::<()>();
    if parent_stdin {
        // A plain thread blocked on a read: no polling, nothing runs until the input ends.
        std::thread::Builder::new()
            .name("parent-stdin".into())
            .stack_size(64 * 1024)
            .spawn(move || {
                use std::io::Read;
                let mut buf = [0u8; 256];
                let mut input = std::io::stdin().lock();
                loop {
                    match input.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        // "restart": the app is restarting, and its engine's agents are to go on.
                        Ok(n) if buf[..n].windows(7).any(|w| w == b"restart") => {
                            RESTARTING.store(true, std::sync::atomic::Ordering::SeqCst);
                        }
                        Ok(_) => {}
                    }
                }
                let _ = eof_tx.send(());
            })
            .expect("a thread for standard input");
    } else {
        std::mem::forget(eof_tx);
    }
    async move {
        let eof = async {
            let _ = eof_rx.await;
        };
        #[cfg(unix)]
        if let Some(mut term) = term {
            tokio::select! {
                _ = ctrl_c => {}
                _ = term.recv() => {}
                _ = eof => {}
            }
            return;
        }
        tokio::select! {
            _ = ctrl_c => {}
            _ = eof => {}
        }
    }
}
