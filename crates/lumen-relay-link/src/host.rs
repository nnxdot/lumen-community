//! A host's side: hold the control socket, open each stream the relay asks for, hand it to the caller.

use std::{sync::Arc, time::Duration};

use futures_util::{SinkExt, StreamExt};
use tokio::{
    sync::{Notify, mpsc, watch},
    task::AbortHandle,
    time::{Instant, MissedTickBehavior},
};
use tokio_tungstenite::tungstenite::{Bytes, Message};

use crate::{
    Error, HostKey, Relay, RelayStream,
    conn::{Ws, close_error, next_text, wait_joined},
    device::JOIN_TIME,
    wire,
};

/// How a host keeps its control socket.
#[derive(Debug, Clone)]
pub struct HostOptions {
    /// How often the host pings the relay while connected. A relay that has not answered one ping by the next is
    /// taken as gone. Default 25 s.
    pub ping: Duration,
    /// The first pause before connecting again. Default 1 s.
    pub min_pause: Duration,
    /// The longest pause. Default 60 s.
    pub max_pause: Duration,
    /// How many joined streams may wait for `accept` before more are refused. Default 16.
    pub backlog: usize,
    /// JOIN.md: the account's relay ticket, for Lumen's own relay. None elsewhere.
    pub ticket: Option<String>,
}

impl Default for HostOptions {
    fn default() -> Self {
        HostOptions {
            ping: Duration::from_secs(25),
            min_pause: Duration::from_secs(1),
            max_pause: Duration::from_secs(60),
            backlog: 16,
            ticket: None,
        }
    }
}

/// Where a host's control socket stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostStatus {
    /// Connecting to the relay, or proving the key.
    Connecting,
    /// Accepted by the relay: devices can reach this host.
    Online,
    /// Not connected; trying again after the pause. `error` says why the last try ended.
    Waiting { error: Error, retry_in: Duration },
}

/// A host on a relay. It connects at once and stays connected, trying again with a pause growing from 1 s to 60 s,
/// until it is dropped. Each stream a device opens comes out of [`Host::accept`].
pub struct Host {
    host_id: String,
    incoming: mpsc::Receiver<RelayStream>,
    status: watch::Receiver<HostStatus>,
    wake: Arc<Notify>,
    task: AbortHandle,
}

impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Host({}, {:?})", self.host_id, *self.status.borrow())
    }
}

impl Host {
    /// Starts holding the control socket. Needs a Tokio runtime.
    pub fn start(relay: Relay, key: HostKey, opts: HostOptions) -> Host {
        let (tx, incoming) = mpsc::channel(opts.backlog.max(1));
        let (status_tx, status) = watch::channel(HostStatus::Connecting);
        let wake = Arc::new(Notify::new());
        let host_id = key.host_id().to_string();
        let task = tokio::spawn(run(relay, key, opts, tx, status_tx, wake.clone())).abort_handle();
        Host { host_id, incoming, status, wake, task }
    }

    /// The next stream a device opened, joined and ready for the server's side of TLS. None once the host has
    /// stopped.
    pub async fn accept(&mut self) -> Option<RelayStream> {
        self.incoming.recv().await
    }

    /// Where the control socket stands, as it changes.
    pub fn status(&self) -> watch::Receiver<HostStatus> {
        self.status.clone()
    }

    pub fn host_id(&self) -> &str {
        &self.host_id
    }

    /// Ends a pause at once and tries again (for a network that came back).
    pub fn retry_now(&self) {
        self.wake.notify_one();
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn run(
    relay: Relay,
    key: HostKey,
    opts: HostOptions,
    tx: mpsc::Sender<RelayStream>,
    status: watch::Sender<HostStatus>,
    wake: Arc<Notify>,
) {
    let mut pause = opts.min_pause;
    loop {
        status.send_replace(HostStatus::Connecting);
        let (accepted, error) = control(&relay, &key, &opts, &tx, &status).await;
        if accepted {
            pause = opts.min_pause;
        }
        if error == Error::Replaced {
            // Another engine with the same key holds the host id: do not take turns with it every second.
            pause = opts.max_pause;
        }
        status.send_replace(HostStatus::Waiting { error, retry_in: pause });
        tokio::select! {
            _ = tokio::time::sleep(pause) => {}
            _ = wake.notified() => {}
        }
        pause = (pause * 2).min(opts.max_pause);
    }
}

/// One control socket, from connecting to its end. Returns whether the relay accepted it, and why it ended.
async fn control(
    relay: &Relay,
    key: &HostKey,
    opts: &HostOptions,
    tx: &mpsc::Sender<RelayStream>,
    status: &watch::Sender<HostStatus>,
) -> (bool, Error) {
    let mut ws = match relay.open(wire::HOST_PATH).await {
        Ok(ws) => ws,
        Err(e) => return (false, e),
    };
    match tokio::time::timeout(Duration::from_secs(10), prove(&mut ws, key, &relay.name(), opts.ticket.as_deref())).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => return (false, e),
        Err(_) => return (false, Error::Timeout),
    }
    status.send_replace(HostStatus::Online);
    let mut tick = tokio::time::interval_at(Instant::now() + opts.ping, opts.ping);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut answered = true;
    loop {
        tokio::select! {
            msg = ws.next() => match msg {
                Some(Ok(Message::Text(t))) => {
                    answered = true;
                    if let Ok(wire::Open { open }) = serde_json::from_str::<wire::Open>(&t)
                        && wire::is_base32(&open, wire::STREAM_ID_LEN)
                    {
                        tokio::spawn(open_stream(relay.clone(), open, tx.clone()));
                    }
                }
                Some(Ok(Message::Close(frame))) => return (true, close_error(frame)),
                Some(Ok(_)) => answered = true,
                Some(Err(e)) => return (true, Error::Unreachable(e.to_string())),
                None => return (true, Error::Unreachable("the relay closed the connection".into())),
            },
            _ = tick.tick() => {
                if !answered {
                    return (true, Error::Timeout);
                }
                answered = false;
                if let Err(e) = ws.send(Message::Ping(Bytes::new())).await {
                    return (true, Error::Unreachable(e.to_string()));
                }
            }
        }
    }
}

async fn prove(ws: &mut Ws, key: &HostKey, relay_name: &str, ticket: Option<&str>) -> Result<(), Error> {
    let text = next_text(ws).await?;
    let challenge = serde_json::from_str::<wire::Challenge>(&text)
        .ok()
        .and_then(|c| wire::unb64(&c.challenge))
        .filter(|c| c.len() == wire::CHALLENGE_LEN)
        .ok_or_else(|| Error::Protocol("no challenge".into()))?;
    let mut proof = key.prove(&challenge, relay_name);
    proof.ticket = ticket.map(str::to_string);
    let proof = serde_json::to_string(&proof).expect("plain JSON");
    ws.send(Message::text(proof)).await.map_err(|e| Error::Unreachable(e.to_string()))?;
    let text = next_text(ws).await?;
    match serde_json::from_str::<wire::Accepted>(&text) {
        Ok(a) if a.host == key.host_id() => Ok(()),
        _ => Err(Error::Protocol("the relay did not accept the key as this host".into())),
    }
}

/// Opens the host's side of one stream and, once the relay joins it, hands it to `accept`.
async fn open_stream(relay: Relay, id: String, tx: mpsc::Sender<RelayStream>) {
    let Ok(mut ws) = relay.open(&format!("{}{id}", wire::HOST_STREAM_PATH)).await else { return };
    if let Ok(Ok(())) = tokio::time::timeout(JOIN_TIME, wait_joined(&mut ws)).await {
        // A full backlog refuses the stream: dropping it closes it, and the device sees the close.
        let _ = tx.try_send(RelayStream::new(ws));
    }
}
