//! Reaching an engine on another computer (docs/REMOTE.md): TLS 1.3 to the remote listener, trusting only the
//! certificate whose SHA-256 is the fingerprint the pairing link carried, and checking nothing else about it (no
//! host name, no dates, no chain). The handshake's signature is still checked against that certificate's key, so
//! a copy of the certificate alone gets nobody in.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
};
use tokio_rustls::{
    TlsConnector,
    rustls::{
        self, ClientConfig, DigitallySignedStruct, SignatureScheme,
        client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
        crypto::WebPkiSupportedAlgorithms,
        pki_types::{CertificateDer, ServerName, UnixTime},
    },
};
use tokio_tungstenite::{WebSocketStream, client_async};

use crate::Error;

/// Each address gets this long to answer.
pub const ADDRESS_TIME: Duration = Duration::from_secs(3);
/// And then this long for TLS and the WebSocket.
const HANDSHAKE_TIME: Duration = Duration::from_secs(5);

/// A stream the client can speak WebSocket over: plain TCP to this computer's engine, TLS to another's.
pub trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

pub type Socket = WebSocketStream<Box<dyn Io>>;

/// R20-PQ-IDS: a socket, and the 32 bytes its TLS session exports for [`crate::pq::REMOTE_EXPORTER_LABEL`]: what the
/// engine's and this device's ML-DSA proofs are over, so a proof made for one TLS session is good for no other.
pub struct Opened {
    pub ws: Socket,
    pub exporter: [u8; 32],
    /// CRYPTO.md "Links": its TLS agreed on the post-quantum hybrid.
    pub pq: bool,
}

pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    ring::digest::digest(&ring::digest::SHA256, bytes).as_ref().try_into().expect("32 bytes")
}

/// Accepts exactly one certificate, by its fingerprint.
#[derive(Debug)]
struct Pinned {
    fingerprint: [u8; 32],
    algorithms: WebPkiSupportedAlgorithms,
    mismatch: Arc<AtomicBool>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if sha256(end_entity.as_ref()) == self.fingerprint {
            Ok(ServerCertVerified::assertion())
        } else {
            self.mismatch.store(true, Ordering::SeqCst);
            Err(rustls::Error::InvalidCertificate(rustls::CertificateError::ApplicationVerificationFailure))
        }
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        // TLS 1.3 only: the config offers nothing else, so this is never reached.
        Err(rustls::Error::General("TLS 1.2 is not offered".into()))
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

fn connector(fingerprint: [u8; 32], mismatch: Arc<AtomicBool>) -> Result<TlsConnector, Error> {
    let provider = lumen_tls::provider();
    let algorithms = provider.signature_verification_algorithms;
    let config = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| Error::Connection(e.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Pinned { fingerprint, algorithms, mismatch }))
        .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(config)))
}

/// TCP keepalive, so a connection whose other end vanished (the computer slept, the phone left the network) is
/// found gone by the system rather than by a timer here.
pub(crate) fn tune(tcp: &TcpStream) {
    let _ = tcp.set_nodelay(true);
    let ka = socket2::TcpKeepalive::new().with_time(Duration::from_secs(30)).with_interval(Duration::from_secs(10));
    let _ = socket2::SockRef::from(tcp).set_tcp_keepalive(&ka);
}

/// Opens the WebSocket to one address (`host:port`), trusting only the certificate with this fingerprint. With
/// whether its TLS agreed on the post-quantum hybrid (CRYPTO.md "Links").
pub async fn open_one(address: &str, fingerprint: [u8; 32]) -> Result<(Socket, bool), Error> {
    let o = open_one_pq(address, fingerprint).await?;
    Ok((o.ws, o.pq))
}

/// [`open_one`], with the session's exported bytes (R20-PQ-IDS).
pub async fn open_one_pq(address: &str, fingerprint: [u8; 32]) -> Result<Opened, Error> {
    let tcp = tokio::time::timeout(ADDRESS_TIME, TcpStream::connect(address))
        .await
        .map_err(|_| Error::Connection(format!("{address}: no answer in 3 s")))?
        .map_err(|e| Error::Connection(format!("{address}: {e}")))?;
    tune(&tcp);
    handshake(address, tcp, fingerprint).await
}

/// TLS to the engine, trusting only its fingerprint, then the WebSocket, over any byte stream: a TCP connection or
/// a relay's stream. `name` says which in errors.
async fn handshake<S: Io + 'static>(name: &str, stream: S, fingerprint: [u8; 32]) -> Result<Opened, Error> {
    let mismatch = Arc::new(AtomicBool::new(false));
    let tls = connector(fingerprint, mismatch.clone())?;
    let go = async {
        // The name is not checked by anyone; it is only what TLS needs to say.
        let sni = ServerName::try_from("lumen-next").expect("a valid name");
        let stream = tls.connect(sni, stream).await.map_err(|e| {
            if mismatch.load(Ordering::SeqCst) {
                Error::WrongCertificate
            } else {
                Error::Connection(format!("{name}: TLS: {e}"))
            }
        })?;
        let exporter: [u8; 32] = stream
            .get_ref()
            .1
            .export_keying_material([0u8; 32], crate::pq::REMOTE_EXPORTER_LABEL, None)
            .map_err(|e| Error::Connection(format!("{name}: TLS: {e}")))?;
        let pq = lumen_tls::is_pq(stream.get_ref().1);
        lumen_tls::note(name, stream.get_ref().1);
        let boxed: Box<dyn Io> = Box::new(stream);
        let (ws, _) =
            client_async("wss://lumen-next/v1", boxed).await.map_err(|e| Error::Connection(format!("{name}: {e}")))?;
        Ok::<_, Error>(Opened { ws, exporter, pq })
    };
    tokio::time::timeout(HANDSHAKE_TIME, go)
        .await
        .map_err(|_| Error::Connection(format!("{name}: the handshake took too long")))?
}

/// Reaches the engine through its relay (RELAY.md): the relay joins this device to the computer's host connection,
/// then TLS runs end to end to the engine over that stream, with the same fingerprint check as on the network. The
/// relay sees only TLS records.
pub async fn open_relay(relay: &lumen_proto::link::LinkRelay, fingerprint: [u8; 32]) -> Result<Opened, Error> {
    let r = lumen_relay_link::Relay::parse(&relay.address).map_err(|e| Error::Connection(format!("the relay: {e}")))?;
    let stream = lumen_relay_link::dial(&r, &relay.host_id)
        .await
        .map_err(|e| Error::Connection(format!("the relay {}: {e}", relay.address)))?;
    handshake(&format!("the relay {}", relay.address), stream, fingerprint).await
}

/// Which way a connection went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// This computer's engine, on 127.0.0.1.
    Local,
    /// One of the link's addresses, on the network.
    Direct(String),
    /// Through the relay.
    Relay,
}

/// r24-tailscale (TAILSCALE.md): races the addresses as [`crate::routes::race`] does (all at once, a shared 500 ms
/// head start, 2.5 s each), the relay at once when none answered within the head start. Returns the socket, its
/// route (an address by its index; `None` through the relay) and whether it is post-quantum. When none answers, the
/// error says why: [`Error::WrongCertificate`] if any answered with another certificate (another computer is there
/// now), else the last one's error.
pub async fn open(
    addresses: &[String],
    relay: Option<&lumen_proto::link::LinkRelay>,
    fingerprint: [u8; 32],
) -> Result<(Opened, Option<usize>), Error> {
    open_in(addresses, relay, fingerprint, lumen_proto::RouteOrder::Fastest).await
}

/// [`open`] in an order: `fastest` races, `saved` tries each address in turn, waiting for each one's check.
pub async fn open_in(
    addresses: &[String],
    relay: Option<&lumen_proto::link::LinkRelay>,
    fingerprint: [u8; 32],
    order: lumen_proto::RouteOrder,
) -> Result<(Opened, Option<usize>), Error> {
    if addresses.is_empty() && relay.is_none() {
        return Err(Error::Connection("no addresses".into()));
    }
    let won = crate::routes::race(
        addresses.len(),
        |i| open_one_pq(&addresses[i], fingerprint),
        relay.map(|r| open_relay(r, fingerprint)),
        order,
        crate::routes::Timing::default(),
    )
    .await;
    match won {
        Ok(w) => Ok((w.conn, w.index)),
        Err(errs) => {
            let wrong = errs.iter().any(|(_, e)| matches!(e, Error::WrongCertificate));
            Err(if wrong {
                Error::WrongCertificate
            } else {
                errs.into_iter().last().map(|(_, e)| e).unwrap_or_else(|| Error::Connection("no addresses".into()))
            })
        }
    }
}

/// Whether one of the addresses answers now with the right certificate (TLS to the end, then let go): the way back
/// from the relay to the network. All are tried at once, each for 2.5 s at most.
pub async fn direct_answers(addresses: &[String], fingerprint: [u8; 32]) -> bool {
    let check = |i: usize| {
        let a = addresses[i].clone();
        async move {
            let tcp = TcpStream::connect(a.as_str()).await.map_err(|e| Error::Connection(e.to_string()))?;
            let mismatch = Arc::new(AtomicBool::new(false));
            let tls = connector(fingerprint, mismatch)?;
            let sni = ServerName::try_from("lumen-next").expect("a valid name");
            tls.connect(sni, tcp).await.map(|_| ()).map_err(|e| Error::Connection(e.to_string()))
        }
    };
    crate::routes::race(
        addresses.len(),
        check,
        None::<std::future::Ready<Result<(), Error>>>,
        lumen_proto::RouteOrder::Fastest,
        crate::routes::Timing::default(),
    )
    .await
    .is_ok()
}

