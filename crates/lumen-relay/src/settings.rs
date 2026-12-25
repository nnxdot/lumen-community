//! The relay's settings: each limit in `docs/RELAY.md`, with its default, from the command line.

use std::{net::SocketAddr, path::PathBuf, time::Duration};

/// The relay's own port when none is given.
pub const DEFAULT_PORT: u16 = 47640;

#[derive(Debug, Clone)]
pub struct Settings {
    /// Where to listen. 127.0.0.1 behind a proxy that ends TLS.
    pub listen: SocketAddr,
    /// The relay's own TLS, when it is not behind a proxy: a certificate chain and its key, in PEM.
    pub tls_cert: Option<PathBuf>,
    pub tls_key: Option<PathBuf>,
    /// The header a proxy in front puts the client's address in (`X-Forwarded-For`, `CF-Connecting-IP`). Read only
    /// when set; its last entry is taken. Without it the socket's address is used.
    pub client_address_header: Option<String>,
    /// Streams per host at once, waiting or joined. Default 8.
    pub streams_per_host: usize,
    /// The largest frame, in bytes. Default 64 KiB.
    pub frame_max: usize,
    /// Bytes a second per host, both ways and all its streams together: a pace, not a cut. 0 is no limit.
    /// Default 4 MiB.
    pub host_bytes_per_second: u64,
    /// Bytes a day per host (24 hours from its first byte). 0 is no limit. Default 512 MiB.
    pub host_bytes_per_day: u64,
    /// New device connections a minute, per host id and per address. Default 20.
    pub device_connects_per_minute: u32,
    /// A stream with no bytes for this long is closed. Default 10 minutes.
    pub stream_idle: Duration,
    /// How often hosts ping. A control socket with nothing for two and a half of these (it missed two pings) is
    /// closed. Default 25 s.
    pub host_ping: Duration,
    /// How long a device waits for its host to open the stream. Default 10 s.
    pub open_wait: Duration,
    /// How long a new connection may take to send its request, finish TLS and prove a key. Default 10 s.
    pub handshake_time: Duration,
    /// Connections at once, of every kind. Over it the relay answers 503. Default 20,000.
    pub max_connections: usize,
    /// How long a stopping relay waits for its connections to close. Default 5 s.
    pub shutdown_grace: Duration,
    /// The names hosts reach this relay by (`relay.example`), which their proofs must be made for. Empty: the name
    /// in each request's `Host` header, which is what the host dialled when nothing in between rewrites it.
    pub names: Vec<String>,
    /// Control sockets held at once from one address (an IPv6 address counts by its /64). 0 is no limit. Default 16.
    pub host_sockets_per_address: usize,
    /// Log nothing.
    pub quiet: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            listen: SocketAddr::from(([127, 0, 0, 1], DEFAULT_PORT)),
            tls_cert: None,
            tls_key: None,
            client_address_header: None,
            streams_per_host: 8,
            frame_max: 64 * 1024,
            host_bytes_per_second: 4 << 20,
            host_bytes_per_day: 512 << 20,
            device_connects_per_minute: 20,
            stream_idle: Duration::from_secs(600),
            host_ping: Duration::from_secs(25),
            open_wait: Duration::from_secs(10),
            handshake_time: Duration::from_secs(10),
            max_connections: 20_000,
            shutdown_grace: Duration::from_secs(5),
            names: Vec::new(),
            host_sockets_per_address: 16,
            quiet: false,
        }
    }
}

impl Settings {
    /// How long a control socket may be silent: two pings missed, and half a ping's time for the network.
    pub fn control_silence(&self) -> Duration {
        self.host_ping * 5 / 2
    }
}

pub const HELP: &str = "lumen-relay: joins a device to its computer's Lumen Next engine and passes the bytes through.

Usage: lumen-relay [options]

  --listen <addr:port>                where to listen (default 127.0.0.1:47640)
  --tls-cert <file> --tls-key <file>  serve wss itself, from a PEM certificate chain and key
  --client-address-header <name>      read the client's address from this header a proxy sets
  --streams-per-host <n>              default 8
  --frame-max <bytes>                 default 65536
  --host-bytes-per-second <bytes>     default 4194304 (0: no limit)
  --host-bytes-per-day <bytes>        default 536870912 (0: no limit)
  --device-connects-per-minute <n>    default 20
  --stream-idle <seconds>             default 600
  --host-ping <seconds>               default 25
  --open-wait <seconds>               default 10
  --handshake-time <seconds>          default 10
  --max-connections <n>               default 20000
  --shutdown-grace <seconds>          default 5
  --name <host>                       a name hosts reach the relay by, which their proofs are made for;
                                      may be given more than once (default: each request's Host header)
  --host-sockets-per-address <n>      control sockets held at once from one address (default 16, 0: no limit)
  --quiet                             log nothing
  --help
";

/// Reads the command line. `Err` holds what to print.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Settings, String> {
    let mut s = Settings::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(v.to_string())),
            _ => (arg.clone(), None),
        };
        if name == "--help" || name == "-h" {
            return Err(HELP.to_string());
        }
        if name == "--quiet" {
            s.quiet = true;
            continue;
        }
        let value = match inline.or_else(|| args.next()) {
            Some(v) => v,
            None => return Err(format!("{name} needs a value\n\n{HELP}")),
        };
        let bad = || format!("{name}: not a value it takes: {value}");
        let num = || value.parse::<u64>().map_err(|_| bad());
        let secs = || num().map(Duration::from_secs);
        match name.as_str() {
            "--listen" => s.listen = value.parse().map_err(|_| bad())?,
            "--tls-cert" => s.tls_cert = Some(value.into()),
            "--tls-key" => s.tls_key = Some(value.into()),
            "--client-address-header" => s.client_address_header = Some(value),
            "--streams-per-host" => s.streams_per_host = num()? as usize,
            "--frame-max" => s.frame_max = num()? as usize,
            "--host-bytes-per-second" => s.host_bytes_per_second = num()?,
            "--host-bytes-per-day" => s.host_bytes_per_day = num()?,
            "--device-connects-per-minute" => s.device_connects_per_minute = num()? as u32,
            "--stream-idle" => s.stream_idle = secs()?,
            "--host-ping" => s.host_ping = secs()?,
            "--open-wait" => s.open_wait = secs()?,
            "--handshake-time" => s.handshake_time = secs()?,
            "--max-connections" => s.max_connections = num()? as usize,
            "--shutdown-grace" => s.shutdown_grace = secs()?,
            "--name" => s.names.extend(value.split(',').map(str::trim).filter(|n| !n.is_empty()).map(str::to_string)),
            "--host-sockets-per-address" => s.host_sockets_per_address = num()? as usize,
            _ => return Err(format!("unknown option {name}\n\n{HELP}")),
        }
    }
    if s.tls_cert.is_some() != s.tls_key.is_some() {
        return Err("--tls-cert and --tls-key go together".into());
    }
    if s.frame_max < 1024 {
        return Err("--frame-max must be at least 1024".into());
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_the_contracts() {
        let s = parse(Vec::<String>::new()).unwrap();
        assert_eq!(s.listen.to_string(), "127.0.0.1:47640");
        assert_eq!((s.streams_per_host, s.frame_max), (8, 65536));
        assert_eq!((s.host_bytes_per_second, s.host_bytes_per_day), (4 * 1024 * 1024, 512 * 1024 * 1024));
        assert_eq!(s.device_connects_per_minute, 20);
        assert_eq!(s.stream_idle, Duration::from_secs(600));
        assert_eq!(s.control_silence(), Duration::from_millis(62_500));
        assert_eq!(s.open_wait, Duration::from_secs(10));
        assert_eq!(s.host_sockets_per_address, 16);
        assert!(s.names.is_empty());
    }

    #[test]
    fn options_are_read_both_ways() {
        let args = ["--listen", "127.0.0.1:0", "--streams-per-host=3", "--quiet", "--stream-idle", "5"];
        let s = parse(args.iter().map(|a| a.to_string())).unwrap();
        assert_eq!((s.listen.port(), s.streams_per_host, s.quiet), (0, 3, true));
        assert_eq!(s.stream_idle, Duration::from_secs(5));
        assert!(parse(["--nope".to_string()]).is_err());
        assert!(parse(["--tls-cert".to_string(), "a".to_string()]).is_err());
    }
}
