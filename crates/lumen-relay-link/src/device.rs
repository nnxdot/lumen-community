//! A device's side: dial a host id through a relay.

use std::time::Duration;

use crate::{Error, Relay, RelayStream, conn::wait_joined, wire};

/// How long a device waits for the relay to join it to the host, after the WebSocket is open. The relay waits up to
/// 10 s for the host, so this is that and a margin.
pub const JOIN_TIME: Duration = Duration::from_secs(15);

/// Reaches the host with this id through the relay. On success the stream is joined to the host's engine: the
/// caller does its TLS handshake over it, as on the local network.
///
/// The relay's refusals come back as their own errors: [`Error::HostNotThere`], [`Error::HostNoAnswer`],
/// [`Error::TooManyConnects`], [`Error::TooManyStreams`], [`Error::DayLimit`], [`Error::RelayFull`].
pub async fn dial(relay: &Relay, host_id: &str) -> Result<RelayStream, Error> {
    let host_id = host_id.to_ascii_lowercase();
    if !wire::is_base32(&host_id, wire::HOST_ID_LEN) {
        return Err(Error::BadAddress(format!("not a host id: {host_id}")));
    }
    let mut ws = relay.open(&format!("{}{host_id}", wire::DEVICE_PATH)).await?;
    tokio::time::timeout(JOIN_TIME, wait_joined(&mut ws)).await.map_err(|_| Error::Timeout)??;
    Ok(RelayStream::new(ws))
}
