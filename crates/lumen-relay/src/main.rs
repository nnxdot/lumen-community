use lumen_relay::{Server, settings};

fn main() {
    let settings = match settings::parse(std::env::args().skip(1)) {
        Ok(s) => s,
        Err(text) => {
            let help = text.starts_with("lumen-relay:");
            if help {
                print!("{text}");
            } else {
                eprintln!("{text}");
            }
            std::process::exit(if help { 0 } else { 2 });
        }
    };
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("a Tokio runtime");
    let code = runtime.block_on(async move {
        let server = match Server::bind(settings).await {
            Ok(s) => s,
            Err(e) => {
                eprintln!("lumen-relay: could not start: {e}");
                return 1;
            }
        };
        server.run(stop_signal()).await;
        0
    });
    std::process::exit(code);
}

/// Ctrl-C everywhere, and SIGTERM on Unix (what systemd sends).
async fn stop_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = term.recv() => {}
                }
            }
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
