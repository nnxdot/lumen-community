//! Whole TLS 1.3 handshakes over 127.0.0.1 with the group checked on both ends (docs/CRYPTO.md, "Links"): ours with
//! ours, ours with an older build's classic-only config either way round, and ours with OpenSSL 3.5 through Node.

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    process::{Command, Stdio},
    sync::Arc,
};

use rustls::{
    ClientConfig, ClientConnection, DigitallySignedStruct, NamedGroup, ServerConfig, ServerConnection,
    SignatureScheme, StreamOwned,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::CryptoProvider,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime},
};

/// Takes any certificate: these tests are about the key exchange, and the engine's own pin is tested beside it.
#[derive(Debug)]
struct AnyCert(Arc<CryptoProvider>);

impl ServerCertVerifier for AnyCert {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.3 only".into()))
    }
    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(m, c, d, &self.0.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

struct Cert {
    der: Vec<u8>,
    key: Vec<u8>,
    cert_pem: String,
    key_pem: String,
}

/// PEM, for Node (rcgen's own is behind a feature the workspace leaves off).
fn pem(label: &str, der: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut b64 = String::new();
    for chunk in der.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            b64.push(if i <= chunk.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    let lines: Vec<&str> = b64.as_bytes().chunks(64).map(|l| std::str::from_utf8(l).unwrap()).collect();
    format!("-----BEGIN {label}-----
{}
-----END {label}-----
", lines.join("
"))
}

fn cert() -> Cert {
    let made = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    Cert {
        der: made.cert.der().to_vec(),
        key: made.signing_key.serialize_der(),
        cert_pem: pem("CERTIFICATE", made.cert.der()),
        key_pem: pem("PRIVATE KEY", &made.signing_key.serialize_der()),
    }
}

fn server_config(p: Arc<CryptoProvider>, c: &Cert) -> Arc<ServerConfig> {
    Arc::new(
        ServerConfig::builder_with_provider(p)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(c.der.clone())],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(c.key.clone())),
            )
            .unwrap(),
    )
}

fn client_config(p: Arc<CryptoProvider>) -> Arc<ClientConfig> {
    Arc::new(
        ClientConfig::builder_with_provider(p.clone())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AnyCert(p)))
            .with_no_client_auth(),
    )
}

/// One handshake and one byte each way. The group each end saw: (client, server).
fn handshake(client: Arc<CryptoProvider>, server: Arc<CryptoProvider>) -> (NamedGroup, NamedGroup) {
    let c = cert();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let sc = server_config(server, &c);
    let srv = std::thread::spawn(move || {
        let (tcp, _) = listener.accept().unwrap();
        let mut s = StreamOwned::new(ServerConnection::new(sc).unwrap(), tcp);
        let mut b = [0u8; 1];
        s.read_exact(&mut b).unwrap();
        s.write_all(&b).unwrap();
        s.flush().unwrap();
        s.conn.negotiated_key_exchange_group().unwrap().name()
    });
    let tcp = TcpStream::connect(addr).unwrap();
    let mut s =
        StreamOwned::new(ClientConnection::new(client_config(client), "localhost".try_into().unwrap()).unwrap(), tcp);
    s.write_all(b"x").unwrap();
    let mut b = [0u8; 1];
    s.read_exact(&mut b).unwrap();
    assert_eq!(&b, b"x");
    let mine = s.conn.negotiated_key_exchange_group().unwrap().name();
    (mine, srv.join().unwrap())
}

#[test]
fn ours_with_ours_is_hybrid() {
    let (c, s) = handshake(lumen_tls::provider(), lumen_tls::provider());
    assert_eq!(c, NamedGroup::X25519MLKEM768);
    assert_eq!(s, NamedGroup::X25519MLKEM768);
}

#[test]
fn ours_with_an_older_server_is_classic() {
    // An older build's engine or relay: ring's provider as it came. Our client's X25519 share is in the same first
    // message, so the older server picks it.
    let (c, s) = handshake(lumen_tls::provider(), lumen_tls::classic_provider());
    assert_eq!((c, s), (NamedGroup::X25519, NamedGroup::X25519));
}

#[test]
fn an_older_client_with_ours_is_classic() {
    let (c, s) = handshake(lumen_tls::classic_provider(), lumen_tls::provider());
    assert_eq!((c, s), (NamedGroup::X25519, NamedGroup::X25519));
}

/// A Node that speaks X25519MLKEM768 in TLS (OpenSSL 3.5 or newer): `LUMEN_PQ_NODE` if set, else `node`. None, with
/// the reason, when it cannot.
fn pq_node() -> Result<String, String> {
    let node = std::env::var("LUMEN_PQ_NODE").unwrap_or_else(|_| "node".into());
    let out = Command::new(&node)
        .args([
            "-e",
            "try{require('tls').createSecureContext({ecdhCurve:'X25519MLKEM768'});console.log('yes')}\
             catch(e){console.log('no OpenSSL '+process.versions.openssl)}",
        ])
        .output()
        .map_err(|e| format!("{node} did not start ({e})"))?;
    let said = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if said == "yes" { Ok(node) } else { Err(format!("{node}: {said}: it has no X25519MLKEM768")) }
}

#[test]
fn ours_with_openssl_through_node() {
    let node = match pq_node() {
        Ok(n) => n,
        Err(why) => {
            println!("SKIPPED ours_with_openssl_through_node: {why}. Set LUMEN_PQ_NODE to a Node 24.7+ (OpenSSL 3.5).");
            return;
        }
    };
    let c = cert();
    let dir = std::env::temp_dir().join(format!("lumen-tls-node-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("cert.pem"), &c.cert_pem).unwrap();
    std::fs::write(dir.join("key.pem"), &c.key_pem).unwrap();

    // 1. Node's TLS server offering the hybrid only; our client must agree on it.
    let script = r#"
const tls = require('tls'), fs = require('fs'), d = process.argv[1];
const s = tls.createServer({ cert: fs.readFileSync(d + '/cert.pem'), key: fs.readFileSync(d + '/key.pem'),
  minVersion: 'TLSv1.3', ecdhCurve: 'X25519MLKEM768' }, (c) => { c.on('data', (b) => { c.end(b); s.close(); }); });
s.listen(0, '127.0.0.1', () => console.log(s.address().port));
"#;
    let mut srv = Command::new(&node).args(["-e", script, dir.to_str().unwrap()]).stdout(Stdio::piped()).spawn().unwrap();
    let mut line = String::new();
    BufReader::new(srv.stdout.as_mut().unwrap()).read_line(&mut line).unwrap();
    let port: u16 = line.trim().parse().unwrap();
    let tcp = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut s = StreamOwned::new(
        ClientConnection::new(client_config(lumen_tls::provider()), "localhost".try_into().unwrap()).unwrap(),
        tcp,
    );
    s.write_all(b"pq").unwrap();
    let mut b = [0u8; 2];
    s.read_exact(&mut b).unwrap();
    assert_eq!(&b, b"pq");
    assert!(lumen_tls::is_pq(&s.conn), "the group was {}", lumen_tls::group_name(&s.conn));
    drop(s);
    let _ = srv.wait();

    // 2. Our server, and Node's TLS client offering the hybrid only.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let sc = server_config(lumen_tls::provider(), &c);
    let ours = std::thread::spawn(move || {
        let (tcp, _) = listener.accept().unwrap();
        let mut s = StreamOwned::new(ServerConnection::new(sc).unwrap(), tcp);
        let mut b = [0u8; 2];
        s.read_exact(&mut b).unwrap();
        s.write_all(&b).unwrap();
        s.flush().unwrap();
        lumen_tls::is_pq(&s.conn)
    });
    let client = r#"
const tls = require('tls'), port = +process.argv[1];
const c = tls.connect({ host: '127.0.0.1', port, rejectUnauthorized: false, minVersion: 'TLSv1.3',
  ecdhCurve: 'X25519MLKEM768' }, () => c.write('ok'));
c.on('data', (b) => { console.log(b.toString()); process.exit(0); });
c.on('error', (e) => { console.log('error ' + e.message); process.exit(1); });
"#;
    let out = Command::new(&node).args(["-e", client, &port.to_string()]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "ok", "{}", String::from_utf8_lossy(&out.stderr));
    assert!(ours.join().unwrap(), "our server did not agree on the hybrid with Node");
    let _ = std::fs::remove_dir_all(&dir);
}
