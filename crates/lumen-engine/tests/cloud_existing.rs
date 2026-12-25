//! Round 22, Cloud: her existing machines (docs/CLOUD.md, "Her own machines"). Against a local stand-in for Hetzner's,
//! DigitalOcean's and Azure's APIs on 127.0.0.1 (lists longer than a page), a fake SSH behind the engine's trait (no
//! real connection is ever made), a local relay, and a second engine as "the machine", started with what the set-up
//! line gave it. No real provider, SSH, relay or machine is reached.

mod common;

use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use common::*;
use lumen_client::{Client, Options};
use lumen_engine::cloud::ssh::{Ended, Fut, HostKey, Ssh, Target};
use lumen_proto::*;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

const HZ: &str = "hz-test-token-0123456789abcdef";
const DO: &str = "do-test-token-0123456789abcdef";
const SUB: &str = "11111111-2222-3333-4444-555555555555";
const TENANT: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";

static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn keystore_standin() -> tokio::sync::MutexGuard<'static, ()> {
    let turn = TURN.lock().await;
    // SAFETY: set before any engine starts; the stand-in keystore is this process's memory alone.
    unsafe { std::env::set_var("LUMEN_KEYSTORE_STANDIN", "memory") };
    for p in ["hetzner", "digitalocean", "azure"] {
        lumen_engine::tools::keystore::delete_in(lumen_engine::cloud::KEYSTORE, p);
    }
    turn
}

// ---------------------------------------------------------------------------------------------------------------
// The providers' stand-in

#[derive(Debug, Clone)]
struct Call {
    method: String,
    path: String,
    body: Value,
}

#[derive(Default)]
struct World {
    calls: Vec<Call>,
    servers: Vec<Value>,
    droplets: Vec<Value>,
    vms: Vec<Value>,
    /// What Azure's Run Command says when it ends; the script it was given.
    run_said: String,
    run_scripts: Vec<String>,
}

struct Providers {
    addr: SocketAddr,
    world: Arc<Mutex<World>>,
}

fn hz_server(id: u64, name: &str, flavor: Option<&str>, arch: &str, labels: Value) -> Value {
    json!({
        "id": id, "name": name, "status": "running", "created": "2026-10-01T10:00:00+00:00",
        "public_net": { "ipv4": { "ip": format!("203.0.113.{}", id % 250) }, "ipv6": { "ip": "2001:db8:1::/64" } },
        "server_type": { "name": if arch == "arm" { "cax21" } else { "cx22" }, "cores": 2, "memory": 4.0, "architecture": arch,
            "prices": [ { "location": "fsn1", "price_monthly": { "net": "3.8571", "gross": "4.5900" } },
                        { "location": "hel1", "price_monthly": { "net": "3.8571", "gross": "4.5900" } } ] },
        "datacenter": { "location": { "name": "fsn1", "city": "Falkenstein", "country": "DE" } },
        "image": match flavor { Some(f) => json!({ "os_flavor": f, "description": format!("{} 24.04", f) }), None => Value::Null },
        "labels": labels,
    })
}

fn do_droplet(id: u64, name: &str, tags: Vec<&str>) -> Value {
    json!({
        "id": id, "name": name, "status": "active", "created_at": "2026-09-01T10:00:00Z", "vcpus": 1, "memory": 2048,
        "size_slug": "s-1vcpu-2gb", "size": { "price_monthly": 12.0 }, "region": { "slug": "ams3", "name": "Amsterdam 3" },
        "image": { "distribution": "Ubuntu", "name": "24.04 (LTS) x64" },
        "networks": { "v4": [ { "ip_address": "10.0.0.5", "type": "private" }, { "ip_address": format!("198.51.100.{}", id % 250), "type": "public" } ] },
        "tags": tags,
    })
}

fn vm(group: &str, name: &str, os: &str) -> Value {
    json!({
        "id": format!("/subscriptions/{SUB}/resourceGroups/{group}/providers/Microsoft.Compute/virtualMachines/{name}"),
        "name": name, "location": "westeurope",
        "properties": { "hardwareProfile": { "vmSize": "Standard_B2s" },
            "storageProfile": { "osDisk": { "osType": os }, "imageReference": { "offer": "ubuntu-24_04-lts", "sku": "server" } },
            "networkProfile": { "networkInterfaces": [ { "id": format!("/subscriptions/{SUB}/resourceGroups/{group}/providers/Microsoft.Network/networkInterfaces/{name}-nic") } ] } },
    })
}

impl Providers {
    async fn start() -> Providers {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let world = Arc::new(Mutex::new(World::default()));
        {
            let mut w = world.lock().unwrap();
            // Hetzner: 61 servers (two pages): hers, an Arm one, one with no image, and one of Lumen's.
            w.servers.push(hz_server(1001, "web-1", Some("ubuntu"), "x86", json!({})));
            w.servers.push(hz_server(1002, "arm-box", Some("debian"), "arm", json!({})));
            w.servers.push(hz_server(1003, "lumen-ab12cd", Some("ubuntu"), "x86", json!({ "made-by": "lumen-next" })));
            for i in 0..58 {
                w.servers.push(hz_server(2000 + i, &format!("node-{i:02}"), Some("ubuntu"), "x86", json!({})));
            }
            // DigitalOcean: 203 droplets (two pages of 200), one of Lumen's.
            w.droplets.push(do_droplet(5001, "blog", vec![]));
            w.droplets.push(do_droplet(5002, "lumen-qq7r3t", vec!["lumen-next-cloud"]));
            for i in 0..201 {
                w.droplets.push(do_droplet(6000 + i, &format!("drop-{i:03}"), vec!["prod"]));
            }
            // Azure: a Linux machine and a Windows one, in groups of hers.
            w.vms.push(vm("rg-web", "az-web", "Linux"));
            w.vms.push(vm("rg-win", "az-win", "Windows"));
            w.run_said = "Enable succeeded: \n[stdout]\nlumen-step: downloaded done\nlumen-step: checked done\nlumen-step: installed done\nlumen-step: started done\nSet up. The engine joins its owner's devices by itself.\n[stderr]\n".into();
        }
        let w = world.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else { return };
                let w = w.clone();
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 8192];
                    let (method, path, auth, body) = loop {
                        let Ok(n) = s.read(&mut chunk).await else { return };
                        if n == 0 {
                            return;
                        }
                        buf.extend_from_slice(&chunk[..n]);
                        let mut h = [httparse::EMPTY_HEADER; 32];
                        let mut r = httparse::Request::new(&mut h);
                        if let Ok(httparse::Status::Complete(len)) = r.parse(&buf) {
                            let get = |k: &str| {
                                r.headers
                                    .iter()
                                    .find(|x| x.name.eq_ignore_ascii_case(k))
                                    .map(|x| String::from_utf8_lossy(x.value).to_string())
                            };
                            let cl: usize = get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
                            if buf.len() >= len + cl {
                                let raw = &buf[len..len + cl];
                                let body = serde_json::from_slice(raw).unwrap_or_else(|_| {
                                    if raw.is_empty() { Value::Null } else { Value::String(String::from_utf8_lossy(raw).into()) }
                                });
                                break (r.method.unwrap().to_string(), r.path.unwrap().to_string(), get("authorization").unwrap_or_default(), body);
                            }
                        }
                    };
                    let (status, v, location) = answer(&w, &method, &path, &auth, body, addr);
                    let text = if v.is_null() { String::new() } else { v.to_string() };
                    let loc = location.map(|l| format!("Location: {l}\r\n")).unwrap_or_default();
                    let head = format!(
                        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n{loc}Content-Length: {}\r\nConnection: close\r\n\r\n",
                        text.len()
                    );
                    let _ = s.write_all(head.as_bytes()).await;
                    let _ = s.write_all(text.as_bytes()).await;
                    let _ = s.shutdown().await;
                });
            }
        });
        Providers { addr, world }
    }

    fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Every call that wasn't a read.
    fn writes(&self) -> Vec<Call> {
        self.world.lock().unwrap().calls.iter().filter(|c| c.method != "GET").cloned().collect()
    }
}

fn page<'a>(all: &'a [Value], q: &HashMap<&str, &str>, per_default: usize) -> (&'a [Value], bool) {
    let per: usize = q.get("per_page").and_then(|v| v.parse().ok()).unwrap_or(per_default);
    let page: usize = q.get("page").and_then(|v| v.parse().ok()).unwrap_or(1).max(1);
    let from = ((page - 1) * per).min(all.len());
    let to = (from + per).min(all.len());
    (&all[from..to], to < all.len())
}

fn answer(w: &Mutex<World>, method: &str, full: &str, auth: &str, body: Value, addr: SocketAddr) -> (u16, Value, Option<String>) {
    let mut w = w.lock().unwrap();
    w.calls.push(Call { method: method.into(), path: full.into(), body: body.clone() });
    let (path, query) = full.split_once('?').unwrap_or((full, ""));
    let q: HashMap<&str, &str> = query.split('&').filter_map(|p| p.split_once('=')).collect();
    let none = (404, json!({ "error": { "message": "not found" }, "message": "not found" }), None);
    if let Some(p) = path.strip_prefix("/hetzner/v1") {
        if auth != format!("Bearer {HZ}") {
            return (401, json!({ "error": { "message": "unable to authenticate" } }), None);
        }
        return match (method, p) {
            ("GET", "/pricing") => (200, json!({ "pricing": { "currency": "EUR" } }), None),
            ("GET", "/servers") => {
                let all: Vec<Value> = match q.get("label_selector") {
                    Some(_) => w.servers.iter().filter(|s| s["labels"]["made-by"] == "lumen-next").cloned().collect(),
                    None => w.servers.clone(),
                };
                let (items, more) = page(&all, &q, 25);
                let next = if more { json!(q.get("page").and_then(|v| v.parse::<u64>().ok()).unwrap_or(1) + 1) } else { Value::Null };
                (200, json!({ "servers": items, "meta": { "pagination": { "next_page": next } } }), None)
            }
            ("POST", p) if p.ends_with("/actions/poweroff") || p.ends_with("/actions/poweron") => {
                (201, json!({ "action": { "id": 1, "status": "running" } }), None)
            }
            ("GET", p) if p.starts_with("/servers/") => {
                let id = &p[9..];
                match w.servers.iter().find(|s| s["id"].to_string() == id) {
                    Some(s) => (200, json!({ "server": s }), None),
                    None => none,
                }
            }
            _ => none,
        };
    }
    if let Some(p) = path.strip_prefix("/digitalocean/v2") {
        if auth != format!("Bearer {DO}") {
            return (401, json!({ "id": "unauthorized", "message": "Unable to authenticate you" }), None);
        }
        return match (method, p) {
            ("GET", "/droplets") => {
                let all: Vec<Value> = match q.get("tag_name") {
                    Some(t) => w.droplets.iter().filter(|d| d["tags"].as_array().unwrap().iter().any(|x| x == t)).cloned().collect(),
                    None => w.droplets.clone(),
                };
                let (items, more) = page(&all, &q, 20);
                let next = if more { json!("https://api.digitalocean.com/v2/droplets?page=2") } else { Value::Null };
                (200, json!({ "droplets": items, "links": { "pages": { "next": next } }, "meta": { "total": all.len() } }), None)
            }
            _ => none,
        };
    }
    if let Some(p) = path.strip_prefix("/azure/login") {
        if method == "POST" && p.ends_with("/oauth2/v2.0/token") {
            return (200, json!({ "token_type": "Bearer", "access_token": "az-access", "refresh_token": "az-refresh-2",
                "scope": "https://management.azure.com/user_impersonation" }), None);
        }
        return none;
    }
    if let Some(p) = path.strip_prefix("/azure/arm") {
        if auth != "Bearer az-access" {
            return (401, json!({ "error": { "message": "no" } }), None);
        }
        let sub = format!("/subscriptions/{SUB}");
        if method == "GET" && p == sub {
            return (200, json!({ "subscriptionId": SUB, "state": "Enabled" }), None);
        }
        if method == "GET" && p == format!("{sub}/resourcegroups") {
            return (200, json!({ "value": [] }), None);
        }
        if method == "GET" && p == format!("{sub}/providers/Microsoft.Compute/virtualMachines") {
            let status = q.get("statusOnly") == Some(&"true");
            let v: Vec<Value> = w
                .vms
                .iter()
                .map(|v| {
                    if status {
                        json!({ "id": v["id"], "name": v["name"], "properties": { "instanceView": { "statuses": [
                            { "code": "ProvisioningState/succeeded" }, { "code": "PowerState/running" } ] } } })
                    } else {
                        v.clone()
                    }
                })
                .collect();
            return (200, json!({ "value": v }), None);
        }
        if method == "POST" && p.ends_with("/runCommand") {
            let script = body["script"][0].as_str().unwrap_or("").to_string();
            assert_eq!(body["commandId"], "RunShellScript");
            w.run_scripts.push(script);
            return (202, Value::Null, Some(format!("http://{addr}/azure/arm{sub}/providers/Microsoft.Compute/locations/westeurope/operations/op1")));
        }
        if method == "GET" && p.ends_with("/operations/op1") {
            let said = w.run_said.clone();
            return (200, json!({ "value": [ { "code": "ProvisioningState/succeeded", "message": said } ] }), None);
        }
        return none;
    }
    none
}

// ---------------------------------------------------------------------------------------------------------------
// A fake SSH: what it was asked, and what it says back

#[derive(Debug, Default)]
struct FakeSsh {
    key: Mutex<Option<HostKey>>,
    known: Mutex<bool>,
    runs: Mutex<Vec<(String, u16, String, String, String)>>,
    /// What the machine says, and how it ends.
    say: Mutex<(Vec<String>, i32)>,
    scans: Mutex<u32>,
}

fn host_key(seed: u8) -> HostKey {
    let mut blob = Vec::new();
    for part in [b"ssh-ed25519".as_slice(), &[seed; 32]] {
        blob.extend_from_slice(&(part.len() as u32).to_be_bytes());
        blob.extend_from_slice(part);
    }
    HostKey { algo: "ssh-ed25519".into(), key: lumen_engine::cloud::userdata::base64(&blob) }
}

impl Ssh for FakeSsh {
    fn host_keys<'a>(&'a self, _: &'a str, _: u16) -> Fut<'a, Result<Vec<HostKey>, String>> {
        Box::pin(async move {
            *self.scans.lock().unwrap() += 1;
            Ok(vec![self.key.lock().unwrap().clone().unwrap()])
        })
    }
    fn known<'a>(&'a self, _: &'a str, _: u16, _: &'a HostKey) -> Fut<'a, bool> {
        Box::pin(async move { *self.known.lock().unwrap() })
    }
    fn run<'a>(&'a self, t: &'a Target, command: &'a str, input: &'a str, line: Box<dyn Fn(String) + Send + std::marker::Sync>) -> Fut<'a, Ended> {
        Box::pin(async move {
            self.runs.lock().unwrap().push((t.address.clone(), t.port, t.user.clone(), command.to_string(), input.to_string()));
            let (lines, rc) = self.say.lock().unwrap().clone();
            for l in lines {
                line(l);
            }
            Ok(rc)
        })
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Her computer, the relay, the site and "the machine"

struct TestRelay {
    addr: SocketAddr,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
}

impl TestRelay {
    async fn start() -> TestRelay {
        let s = lumen_relay::Settings {
            listen: SocketAddr::from(([127, 0, 0, 1], 0)),
            quiet: true,
            shutdown_grace: Duration::from_millis(300),
            ..Default::default()
        };
        let server = lumen_relay::Server::bind(s).await.expect("the relay binds");
        let addr = server.local_addr().unwrap();
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(server.run(async {
            let _ = rx.await;
        }));
        TestRelay { addr, stop: Some(tx) }
    }
}

impl Drop for TestRelay {
    fn drop(&mut self) {
        if let Some(t) = self.stop.take() {
            let _ = t.send(());
        }
    }
}

struct TestKey {
    pair: ring::signature::Ed25519KeyPair,
    public: lumen_update::key::PublicKey,
}

impl TestKey {
    fn new() -> TestKey {
        use ring::signature::KeyPair;
        let pkcs8 = ring::signature::Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new()).unwrap();
        let pair = ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let key: [u8; 32] = pair.public_key().as_ref().try_into().unwrap();
        TestKey { pair, public: lumen_update::key::PublicKey { id: [0x5c, 1, 2, 3, 4, 5, 6, 7], key } }
    }
    fn sign(&self, msg: &[u8]) -> String {
        let h: String = self.pair.sign(msg).as_ref().iter().map(|b| format!("{b:02x}")).collect();
        format!("{}:{h}", self.public.id_hex())
    }
}

fn sha_hex(b: &[u8]) -> String {
    lumen_engine::remote::sha256(b).iter().map(|x| format!("{x:02x}")).collect()
}

const SCRIPT: &[u8] = include_bytes!("../../../cloud/lumen-server.sh");

/// The site: the set-up script (this checkout's, version 4) and a release list, signed by `k`.
fn site(k: &TestKey) -> String {
    let version = lumen_engine::cloud::setup::setup_version(SCRIPT).unwrap();
    let script_sig = k.sign(format!("lumen-next-cloud-setup/v1\n{}\n{version}\n", sha_hex(SCRIPT)).as_bytes());
    let plat = "linux-x86_64";
    let rel = json!({ "kind": "lumen-next-release", "v": 1, "issued": 1795000000000u64,
        "stable": { "version": "0.1.0", "build": 1, "date": 1795000000000u64, "notes": "",
            "engine": { plat: { "url": format!("engine/1/lumen-engine-{plat}"), "sha256": "e".repeat(64), "size": 1,
                "sig": k.sign(format!("lumen-next-update/v1\nengine\n{}\n{plat}\n1\n", "e".repeat(64)).as_bytes()) } } } })
    .to_string()
    .into_bytes();
    let rel_sig = k.sign(format!("lumen-next-update/v1\nrelease\n{}\n", sha_hex(&rel)).as_bytes());
    let files: Arc<HashMap<String, Vec<u8>>> = Arc::new(HashMap::from([
        ("cloud/lumen-server.sh".to_string(), SCRIPT.to_vec()),
        ("cloud/lumen-server.sh.sig".to_string(), script_sig.into_bytes()),
        ("release.json".to_string(), rel),
        ("release.json.sig".to_string(), rel_sig.into_bytes()),
    ]));
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    l.set_nonblocking(true).unwrap();
    let addr = l.local_addr().unwrap();
    let l = TcpListener::from_std(l).unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            let files = files.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = head.split_whitespace().nth(1).unwrap_or("/").trim_start_matches('/').to_string();
                let reply = match files.get(&path) {
                    Some(b) => [format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len()).into_bytes(), b.clone()].concat(),
                    None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
                };
                let _ = s.write_all(&reply).await;
                let _ = s.shutdown().await;
            });
        }
    });
    format!("http://{addr}")
}

fn her_cfg(home: &std::path::Path, standin: &str, ssh: Option<Arc<FakeSsh>>) -> lumen_engine::Config {
    let mut c = config(home, None);
    c.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    c.remote_port = Some(0);
    c.cloud_standin = Some(standin.to_string());
    c.cloud_ssh = ssh.map(|s| s as Arc<dyn Ssh>);
    c.lumen_service = None;
    let k = TestKey::new();
    c.updates = lumen_engine::update::Setup {
        keys: lumen_update::Keys::classic(vec![k.public.clone()]),
        base: Some(site(&k)),
        carrier: UpdateCarrier::App,
        exe: None,
        service: false,
    };
    c
}

fn machine_cfg(home: &std::path::Path) -> lumen_engine::Config {
    let mut c = config(home, None);
    c.remote_bind = std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);
    c.remote_port = Some(0);
    c.lumen_service = None;
    c
}

async fn client(home: &std::path::Path) -> (Client, Events) {
    let opts = Options { home: Some(home.to_path_buf()), client_name: "test".into(), ..Options::default() };
    let (c, _snap, rx) = Client::connect(opts).await.expect("client connects");
    (c, Events(rx))
}

async fn until(what: &str, secs: u64, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(secs);
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timed out waiting for: {what}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn wait_cloud(c: &Client, what: &str, f: impl Fn(&CloudState) -> bool) -> CloudState {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(40);
    loop {
        let s: CloudState = c.call::<CloudGet>(Empty {}).await.unwrap();
        if f(&s) {
            return s;
        }
        assert!(tokio::time::Instant::now() < deadline, "timed out waiting for: {what}: {s:?}");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}

async fn relay_on(c: &Client, relay: &TestRelay) {
    let _: RemoteState = c
        .call::<RemoteSet>(RemoteSetParams { enabled: Some(true), relay: Some(format!("ws://{}", relay.addr)) })
        .await
        .unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        let r: RemoteState = c.call::<RemoteGet>(Empty {}).await.unwrap();
        if r.relay.as_ref().is_some_and(|x| x.reach == RelayReach::Online) {
            return;
        }
        assert!(tokio::time::Instant::now() < deadline, "the relay: {r:?}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// What the line gives the machine on standard input, read back as its set-up does.
fn given_of(g: &str) -> Value {
    serde_json::from_slice(&lumen_proto::link::b64url_decode(g.trim()).expect("base64url")).expect("JSON")
}

/// The machine: an engine whose set-up handed it the join file made from the given line.
async fn machine_from(dir: &std::path::Path, g: &Value) -> lumen_engine::Running {
    std::fs::create_dir_all(dir).unwrap();
    let join = json!({ "v": 1, "name": g["name"], "fingerprint": g["fingerprint"], "relay": g["relay"], "code": g["code"] });
    let given = dir.join("given.json");
    std::fs::write(&given, join.to_string()).unwrap();
    lumen_engine::cloud::join::take_file(dir, &given).unwrap();
    lumen_engine::start(machine_cfg(dir), Some(0)).await.unwrap()
}

/// The given line in a pasted command: between `echo ` and ` |`.
fn given_in_command(cmd: &str) -> String {
    let at = cmd.find("&& echo ").unwrap();
    let rest = &cmd[at..];
    let rest = &rest[rest.find(" - && echo ").map(|i| i + 11).unwrap_or(8)..];
    rest.split(' ').next().unwrap().trim_end_matches('\'').to_string()
}

// ---------------------------------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_machine_in_her_accounts_is_listed_every_page_beside_lumens_own() {
    let _turn = keystore_standin().await;
    let p = Providers::start().await;
    let tmp = TempDir::new("cloud-existing-list");
    let home = tmp.path().join("her");
    let running = lumen_engine::start(her_cfg(&home, &p.url(), None), Some(0)).await.unwrap();
    let (c, _ev) = client(&home).await;
    c.call::<CloudToken>(CloudTokenParams { provider: CloudProvider::Hetzner, token: HZ.into() }).await.unwrap();
    c.call::<CloudToken>(CloudTokenParams { provider: CloudProvider::Digitalocean, token: DO.into() }).await.unwrap();
    let _ = c.call::<CloudRefresh>(Empty {}).await.unwrap();
    let s = wait_cloud(&c, "both lists read", |s| s.machines.len() >= 2 + 59 + 202 - 1).await;
    // Every page: Hetzner 61 less Lumen's one; DigitalOcean 203 less Lumen's one.
    let hz: Vec<&CloudMachine> = s.machines.iter().filter(|m| m.provider == CloudProvider::Hetzner).collect();
    let dz: Vec<&CloudMachine> = s.machines.iter().filter(|m| m.provider == CloudProvider::Digitalocean).collect();
    assert_eq!(hz.len(), 60, "every page of Hetzner's");
    assert_eq!(dz.len(), 202, "every page of DigitalOcean's");
    // Lumen's own are not among hers: they are Lumen's (labelled or tagged, with no record here).
    assert!(!s.machines.iter().any(|m| m.name.starts_with("lumen-")));
    assert_eq!(s.others.len(), 2, "{:?}", s.others);
    // What each shows: place, size, price, power, system, address, and the ways open.
    let web = hz.iter().find(|m| m.name == "web-1").unwrap();
    assert_eq!(web.place.as_deref(), Some("Falkenstein, DE"));
    assert_eq!(web.size.as_deref(), Some("cx22"));
    assert_eq!(web.monthly.as_ref().map(|m| (m.amount, m.currency.as_str())), Some((4.59, "EUR")));
    assert_eq!(web.power, Some(CloudPower::On));
    assert_eq!(web.os, Some(CloudOs::Linux));
    assert_eq!(web.address.as_deref(), Some("203.0.113.1"));
    assert_eq!(web.ways, vec![CloudWay::Ssh, CloudWay::Command]);
    assert!(web.member.is_none(), "not set up");
    let arm = hz.iter().find(|m| m.name == "arm-box").unwrap();
    assert!(arm.ways.is_empty() && arm.why.as_deref().unwrap().contains("x86"), "{arm:?}");
    let blog = dz.iter().find(|m| m.name == "blog").unwrap();
    assert_eq!(blog.monthly.as_ref().unwrap().amount, 12.0);
    assert_eq!(blog.address.as_deref(), Some("198.51.100.1"), "the public address, not the private one");
    assert!(blog.console.as_deref().unwrap().contains("/droplets/5001/"));
    // Only reads were sent.
    assert!(p.writes().is_empty(), "{:?}", p.writes());
    // Refresh again at once: no second listing within five seconds.
    let before = p.world.lock().unwrap().calls.len();
    let _ = c.call::<CloudRefresh>(Empty {}).await.unwrap();
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(p.world.lock().unwrap().calls.len(), before);
    running.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_pasted_command_checks_the_script_carries_a_one_time_code_and_the_machine_joins() {
    let _turn = keystore_standin().await;
    lumen_engine::set::link::set_test_timing(2_000, 100, 1_000);
    let p = Providers::start().await;
    let relay = TestRelay::start().await;
    let tmp = TempDir::new("cloud-existing-command");
    let home = tmp.path().join("her");
    let running = lumen_engine::start(her_cfg(&home, &p.url(), None), Some(0)).await.unwrap();
    let (c, _ev) = client(&home).await;
    c.call::<CloudToken>(CloudTokenParams { provider: CloudProvider::Hetzner, token: HZ.into() }).await.unwrap();
    let set_up = |way: CloudWay, id: &str| CloudSetUpParams {
        provider: CloudProvider::Hetzner,
        provider_id: id.into(),
        way,
        user: None,
        address: None,
        port: None,
        host_key: None,
    };
    // No relay: nothing is given.
    let no = c.call::<CloudSetUp>(set_up(CloudWay::Command, "1001")).await.unwrap_err();
    assert!(format!("{no:?}").contains("through a relay"), "{no:?}");
    relay_on(&c, &relay).await;
    // Not hers to set up: Lumen's own, an Arm machine, a machine not in the account, Azure's Run Command.
    assert!(format!("{:?}", c.call::<CloudSetUp>(set_up(CloudWay::Command, "1003")).await.unwrap_err()).contains("Lumen made"));
    assert!(format!("{:?}", c.call::<CloudSetUp>(set_up(CloudWay::Command, "1002")).await.unwrap_err()).contains("x86"));
    assert!(c.call::<CloudSetUp>(set_up(CloudWay::Command, "99")).await.is_err());
    assert!(c.call::<CloudSetUp>(set_up(CloudWay::RunCommand, "1001")).await.is_err());

    let first = c.call::<CloudSetUp>(set_up(CloudWay::Command, "1001")).await.unwrap();
    let cmd1 = first.command.clone().unwrap();
    assert!(first.server.existing && first.server.way == Some(CloudWay::Command));
    assert_eq!(first.server.stage, CloudStage::SettingUp);
    assert_eq!(first.server.name, "web-1", "named as the machine is");
    // A day, not two hours.
    let ends = first.until.unwrap();
    assert!(ends - first.server.asked_at >= 23 * 3600 * 1000, "{ends}");
    // The command: the published script, refused unless it is the one this app checked, then run with --existing.
    let base = her_cfg(&tmp.path().join("x"), &p.url(), None).updates.base.unwrap();
    assert!(cmd1.contains("/cloud/lumen-server.sh\""), "{cmd1}");
    assert!(cmd1.contains(&format!("echo \"{}  $f\" | sha256sum -c --quiet -", sha_hex(SCRIPT))), "{cmd1}");
    assert!(cmd1.contains("sh \"$f\" --existing -"), "{cmd1}");
    assert!(!cmd1.contains(&base) || cmd1.contains("http://127.0.0.1:"));
    let g1 = given_of(&given_in_command(&cmd1));
    assert_eq!(g1["name"], "web-1");
    assert_eq!(g1["engine"], "e".repeat(64), "the engine this app checked");
    assert_eq!(g1["relay"]["address"], format!("ws://{}", relay.addr));
    let code1 = g1["code"].as_str().unwrap().to_string();
    // The code is kept as its hash only.
    let kept = std::fs::read_to_string(home.join("cloud.json")).unwrap();
    assert!(kept.contains("codeHash") && !kept.contains(&code1));

    // A second command voids the first: one record for the machine, with a new code.
    let second = c.call::<CloudSetUp>(set_up(CloudWay::Command, "1001")).await.unwrap();
    let g2 = given_of(&given_in_command(second.command.as_deref().unwrap()));
    assert_ne!(g2["code"], g1["code"]);
    let s: CloudState = c.call::<CloudGet>(Empty {}).await.unwrap();
    assert_eq!(s.servers.iter().filter(|x| x.name == "web-1").count(), 1);
    assert!(!s.machines.iter().any(|m| m.provider_id == "1001"), "listed once: as being set up");
    // The first code joins nothing.
    let stale = tmp.path().join("stale");
    let m0 = machine_from(&stale, &g1).await;
    until("the stale code refused", 25, || !stale.join("cloud-join.json").exists()).await;
    let s: CloudState = c.call::<CloudGet>(Empty {}).await.unwrap();
    assert_eq!(s.servers[0].stage, CloudStage::SettingUp);
    m0.shutdown().await;

    // The real one joins with the new code, once.
    let mhome = tmp.path().join("machine");
    let m = machine_from(&mhome, &g2).await;
    let s = wait_cloud(&c, "joined", |s| s.servers.iter().any(|x| x.stage == CloudStage::Joined)).await;
    let srv = s.servers.iter().find(|x| x.name == "web-1").unwrap().clone();
    let member = srv.member.clone().unwrap();
    let set: SetState = c.call::<SetGet>(Empty {}).await.unwrap();
    assert_eq!(set.members.iter().find(|x| x.id == member).unwrap().name, "web-1");
    let again = tmp.path().join("again");
    let m2 = machine_from(&again, &g2).await;
    until("the spent code refused", 25, || !again.join("cloud-join.json").exists()).await;
    m2.shutdown().await;

    // Lumen never deletes or remakes a machine it didn't make; Forget only takes it off this list.
    let del = c.call::<CloudDelete>(CloudDeleteParams { id: Some(srv.id.clone()), provider: None, provider_id: None }).await;
    assert!(format!("{:?}", del.unwrap_err()).contains("never deletes"));
    assert!(c.call::<CloudRetry>(IdParams { id: srv.id.clone() }).await.is_err());
    // Nothing but reads reached the provider: no firewall, no delete, no rebuild.
    assert!(p.writes().is_empty(), "{:?}", p.writes());
    // Switch Off is one call (the app asks first).
    c.call::<CloudPowerSet>(CloudPowerParams { id: srv.id.clone(), on: false }).await.unwrap();
    let w = p.writes();
    assert_eq!(w.len(), 1);
    assert!(w[0].path.ends_with("/servers/1001/actions/poweroff"), "{:?}", w[0]);
    let s = c.call::<CloudForget>(IdParams { id: srv.id.clone() }).await.unwrap();
    assert!(!s.servers.iter().any(|x| x.id == srv.id));
    assert!(!p.writes().iter().any(|c| c.method == "DELETE"));
    m.shutdown().await;
    running.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ssh_reads_the_host_key_first_and_runs_only_with_the_key_she_accepted() {
    let _turn = keystore_standin().await;
    lumen_engine::set::link::set_test_timing(2_000, 100, 1_000);
    let p = Providers::start().await;
    let relay = TestRelay::start().await;
    let tmp = TempDir::new("cloud-existing-ssh");
    let home = tmp.path().join("her");
    let fake = Arc::new(FakeSsh::default());
    *fake.key.lock().unwrap() = Some(host_key(7));
    let running = lumen_engine::start(her_cfg(&home, &p.url(), Some(fake.clone())), Some(0)).await.unwrap();
    let (c, _ev) = client(&home).await;
    c.call::<CloudToken>(CloudTokenParams { provider: CloudProvider::Digitalocean, token: DO.into() }).await.unwrap();
    relay_on(&c, &relay).await;

    // The host key, before anything is sent.
    let hk = c
        .call::<CloudHostKeyGet>(CloudHostKeyParams { provider: CloudProvider::Digitalocean, provider_id: "5001".into(), address: None, port: None })
        .await
        .unwrap();
    assert_eq!(hk.kind, "ED25519");
    assert_eq!(hk.fingerprint, host_key(7).fingerprint());
    assert!(hk.fingerprint.starts_with("SHA256:"));
    assert!(!hk.known);
    assert_eq!((hk.address.as_str(), hk.port), ("198.51.100.1", 22));
    assert!(fake.runs.lock().unwrap().is_empty(), "nothing run to read a key");

    let ssh_up = |user: &str, key: Option<String>| CloudSetUpParams {
        provider: CloudProvider::Digitalocean,
        provider_id: "5001".into(),
        way: CloudWay::Ssh,
        user: Some(user.into()),
        address: None,
        port: None,
        host_key: key,
    };
    // Not asked (no key accepted): refused. A user name SSH would read as an option: refused.
    assert!(c.call::<CloudSetUp>(ssh_up("root", None)).await.is_err());
    assert!(c.call::<CloudSetUp>(ssh_up("-oProxyCommand=x", Some(hk.fingerprint.clone()))).await.is_err());
    // The key changed since she accepted it: nothing is sent.
    let r = c.call::<CloudSetUp>(ssh_up("root", Some(host_key(9).fingerprint()))).await.unwrap();
    assert!(r.command.is_none(), "an SSH set-up shows no code");
    let s = wait_cloud(&c, "refused for the key", |s| s.servers.iter().any(|x| x.stage == CloudStage::Failed)).await;
    assert!(s.servers[0].problem.as_deref().unwrap().contains("isn't the one you accepted"), "{s:?}");
    assert!(fake.runs.lock().unwrap().is_empty());

    // A user whose sudo asks a password: in words.
    *fake.say.lock().unwrap() = (vec!["sudo: a password is required".into()], 1);
    c.call::<CloudSetUp>(ssh_up("sam", Some(hk.fingerprint.clone()))).await.unwrap();
    let s = wait_cloud(&c, "sudo refused", |s| {
        s.servers.iter().any(|x| x.stage == CloudStage::Failed && x.problem.as_deref().is_some_and(|w| w.contains("password")))
    })
    .await;
    assert!(s.servers[0].problem.as_deref().unwrap().contains("Sign in as root"));
    {
        let runs = fake.runs.lock().unwrap();
        let (addr, port, user, cmd, input) = &runs[0];
        assert_eq!((addr.as_str(), *port, user.as_str()), ("198.51.100.1", 22, "sam"));
        assert!(cmd.starts_with("sh -c '") && cmd.contains("sudo -n sh \"$f\" --existing -"), "{cmd}");
        // The code never in the command line: on standard input alone.
        let g = given_of(input);
        assert!(!cmd.contains(g["code"].as_str().unwrap()));
    }

    // As root, with the steps said as they come; then the machine joins.
    *fake.say.lock().unwrap() = (
        vec![
            "lumen-step: downloaded done".into(),
            "lumen-step: checked done".into(),
            "lumen-step: installed done".into(),
            "lumen-step: started done".into(),
            "Set up. The engine joins its owner's devices by itself.".into(),
        ],
        0,
    );
    c.call::<CloudSetUp>(ssh_up("root", Some(hk.fingerprint.clone()))).await.unwrap();
    let s = wait_cloud(&c, "steps said", |s| {
        s.servers.iter().any(|x| {
            x.setup.as_ref().is_some_and(|z| z.steps.iter().any(|t| t.id == CloudStepId::Started && t.state == CloudStepState::Done))
        })
    })
    .await;
    let srv = &s.servers[0];
    assert!(srv.existing && srv.way == Some(CloudWay::Ssh));
    assert!(srv.setup.as_ref().unwrap().log.iter().any(|l| l.contains("Set up.")));
    let (cmd, input) = {
        let runs = fake.runs.lock().unwrap();
        let r = runs.last().unwrap();
        (r.3.clone(), r.4.clone())
    };
    assert!(cmd.starts_with("sh -c '") && !cmd.contains("sudo") && cmd.contains(" sh \"$f\" --existing -"), "{cmd}");
    let m = machine_from(&tmp.path().join("machine"), &given_of(&input)).await;
    let s = wait_cloud(&c, "joined", |s| s.servers.iter().any(|x| x.stage == CloudStage::Joined)).await;
    assert_eq!(s.servers[0].name, "blog");
    // Only reads at the provider, ever.
    assert!(p.writes().is_empty(), "{:?}", p.writes());
    // No SSH key or password anywhere in her data folder (the fake had none to give; the host key is no secret).
    for e in std::fs::read_dir(&home).unwrap().flatten() {
        let t = String::from_utf8_lossy(&std::fs::read(e.path()).unwrap_or_default()).to_string();
        assert!(!t.contains("PRIVATE KEY"), "{}", e.path().display());
    }
    m.shutdown().await;
    running.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn azure_lists_every_vm_refuses_windows_and_runs_the_line_through_run_command() {
    let _turn = keystore_standin().await;
    let p = Providers::start().await;
    let relay = TestRelay::start().await;
    let tmp = TempDir::new("cloud-existing-azure");
    let home = tmp.path().join("her");
    // A sign-in kept as Azure's (as `cloud.signIn` keeps it), in the stand-in keystore.
    let cred = json!({ "refresh": "az-refresh-1", "tenant": TENANT, "subscription": SUB, "subscriptionName": "Pay-As-You-Go" });
    lumen_engine::tools::keystore::put_in(lumen_engine::cloud::KEYSTORE, "azure", &cred.to_string()).unwrap();
    let running = lumen_engine::start(her_cfg(&home, &p.url(), None), Some(0)).await.unwrap();
    let (c, _ev) = client(&home).await;
    relay_on(&c, &relay).await;
    let _ = c.call::<CloudRefresh>(Empty {}).await.unwrap();
    let s = wait_cloud(&c, "Azure's machines", |s| s.machines.iter().filter(|m| m.provider == CloudProvider::Azure).count() == 2).await;
    let web = s.machines.iter().find(|m| m.name == "az-web").unwrap();
    assert_eq!(web.ways.first(), Some(&CloudWay::RunCommand), "Run Command first");
    assert!(web.ways.contains(&CloudWay::Command));
    assert_eq!(web.power, Some(CloudPower::On));
    assert!(web.console.as_deref().unwrap().starts_with("https://portal.azure.com/#resource/subscriptions/"));
    let win = s.machines.iter().find(|m| m.name == "az-win").unwrap();
    assert!(win.ways.is_empty() && win.why.as_deref().unwrap().contains("Windows"));
    let up = |id: &str| CloudSetUpParams {
        provider: CloudProvider::Azure,
        provider_id: id.into(),
        way: CloudWay::RunCommand,
        user: None,
        address: None,
        port: None,
        host_key: None,
    };
    let no = c.call::<CloudSetUp>(up(&win.provider_id)).await.unwrap_err();
    assert!(format!("{no:?}").contains("Linux machines only"), "{no:?}");
    c.call::<CloudSetUp>(up(&web.provider_id)).await.unwrap();
    let s = wait_cloud(&c, "Run Command's steps", |s| {
        s.servers.iter().any(|x| {
            x.setup.as_ref().is_some_and(|z| z.steps.iter().any(|t| t.id == CloudStepId::Started && t.state == CloudStepState::Done))
        })
    })
    .await;
    assert_eq!(s.servers[0].way, Some(CloudWay::RunCommand));
    let script = p.world.lock().unwrap().run_scripts[0].clone();
    assert!(script.contains("sha256sum -c --quiet -") && script.contains("--existing -"), "{script}");
    let g = given_of(&given_in_command(&script));
    assert_eq!(g["name"], "az-web");
    // Only the Run Command was asked of Azure: no network security group, no delete.
    let w = p.writes();
    assert!(w.iter().all(|c| c.path.contains("/runCommand") || c.path.contains("/oauth2/")), "{w:?}");
    assert!(w.iter().any(|c| c.path.contains("/runCommand")) && !w.iter().any(|c| c.method == "DELETE" || c.method == "PUT"));
    let _ = w.iter().map(|c| &c.body).count();
    running.shutdown().await;
}
