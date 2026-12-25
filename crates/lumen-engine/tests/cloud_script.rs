//! Cloud's scripts as a new machine runs them (docs/CLOUD.md): the user data the engine builds, its `start.sh`, and
//! the signed set-up `lumen-server.sh --cloud`, run for real with `sh`, Python 3, OpenSSL and curl against a folder
//! served on 127.0.0.1 and signed with a key made for the test. Everything the set-up would change on a machine is
//! under a folder of the test's (`LUMEN_SETUP_ROOT`), and every system command it calls (systemctl, apt-get, useradd,
//! ufw, nft…) is a stand-in on PATH that only writes down how it was called. Unix only; skipped, and said, where
//! python3, openssl or curl is missing.

#![cfg(unix)]

mod common;

use std::{
    collections::HashMap,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
};

use common::TempDir;
use lumen_proto::link::LinkRelay;
use lumen_update::key::PublicKey;
use ring::signature::{Ed25519KeyPair, KeyPair};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

struct Key {
    pair: Ed25519KeyPair,
    public: PublicKey,
}

impl Key {
    fn new() -> Key {
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let key: [u8; 32] = pair.public_key().as_ref().try_into().unwrap();
        Key { pair, public: PublicKey { id: [0x5a, 1, 2, 3, 4, 5, 6, 7], key } }
    }
    fn sign(&self, msg: &[u8]) -> String {
        format!("{}:{}", self.public.id_hex(), hex(self.pair.sign(msg).as_ref()))
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn sha(b: &[u8]) -> String {
    hex(&lumen_engine::remote::sha256(b))
}

fn setup_sig(k: &Key, script: &[u8], version: u32) -> String {
    k.sign(format!("lumen-next-cloud-setup/v1\n{}\n{version}\n", sha(script)).as_bytes())
}

fn have(cmd: &str) -> bool {
    Command::new("sh").arg("-c").arg(format!("command -v {cmd}")).output().is_ok_and(|o| o.status.success())
}

/// Whether an `openssl` can check an Ed25519 signature the way start.sh and lumen-server.sh do (`pkeyutl -rawin`).
/// A stock Ubuntu's OpenSSL 3 can; macOS's own `/usr/bin/openssl` is LibreSSL 3.3, which knows no Ed25519, and it
/// comes before Homebrew's on a Mac's usual PATH, so the scripts said every good signature "does not check out".
fn openssl_does_ed25519(openssl: &Path) -> bool {
    Command::new(openssl)
        .args(["genpkey", "-algorithm", "ed25519"])
        .output()
        .is_ok_and(|o| o.status.success() && o.stdout.starts_with(b"-----BEGIN PRIVATE KEY-----"))
}

/// The folder of the first `openssl` that does Ed25519: the PATH's own first, then Homebrew's and /usr/local's.
fn openssl_dir() -> Option<PathBuf> {
    let path = std::env::var("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .chain(["/opt/homebrew/bin", "/opt/homebrew/opt/openssl@3/bin", "/usr/local/bin"].map(PathBuf::from))
        .find(|d| d.join("openssl").is_file() && openssl_does_ed25519(&d.join("openssl")))
}

/// The PATH the scripts run with (after the stand-ins): an Ed25519-capable `openssl` first, as on the real machine.
fn search_path() -> String {
    let path = std::env::var("PATH").unwrap_or_default();
    match openssl_dir() {
        Some(d) => format!("{}:{path}", d.display()),
        None => path,
    }
}

/// Serves a folder's files (as the update base) on 127.0.0.1.
async fn serve(files: Arc<Mutex<HashMap<String, Vec<u8>>>>) -> String {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else { return };
            let files = files.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
                let body = files.lock().unwrap().get(path.trim_start_matches('/')).cloned();
                let reply = match body {
                    Some(b) => [
                        format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len())
                            .into_bytes(),
                        b,
                    ]
                    .concat(),
                    None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
                };
                let _ = s.write_all(&reply).await;
                let _ = s.shutdown().await;
            });
        }
    });
    format!("http://{addr}")
}

fn script(dir: &Path, name: &str, body: &str) {
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Stand-ins for every system command the set-up calls: each writes its name and arguments to `$LOG`.
fn stand_ins(dir: &Path, root: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    for c in ["systemctl", "ufw", "useradd", "passwd", "loginctl", "chown", "systemd-tmpfiles", "apt-get", "nft"] {
        script(dir, c, &format!("echo \"{c} $*\" >> \"$LOG\""));
    }
    // start.sh starts the reporter as a unit of its own: written down beside, so a refused set-up still calls nothing.
    script(dir, "systemd-run", "echo \"systemd-run $*\" >> \"$LOG.units\"");
    script(dir, "getent", &format!("echo \"lumen:x:4242:4242::{}/home/lumen:/bin/bash\"", root.display()));
    script(
        dir,
        "id",
        "case \"$*\" in \"-u lumen\") echo 4242 ;; \"-u\") echo 0 ;; \"-un\") echo lumen ;; lumen) exit 1 ;; *) echo 0 ;; esac",
    );
    script(
        dir,
        "runuser",
        "echo \"runuser $*\" >> \"$LOG\"; while [ \"$1\" != -- ]; do shift; done; shift; exec \"$@\"",
    );
}

/// The engine's stand-in: writes down how it was called, and takes the join file into its data folder.
const ENGINE: &str = "#!/bin/sh\necho \"engine $*\" >> \"$LOG\"\ncase \"$1\" in\n  cloud-join) mkdir -p \"$HOME/.local/share/LumenCommunity\"; cp \"$2\" \"$HOME/.local/share/LumenCommunity/cloud-join.json\"; rm -f \"$2\" ;;\nesac\n";

struct World {
    tmp: TempDir,
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    base: String,
    key: Key,
}

impl World {
    async fn new(tag: &str) -> World {
        let tmp = TempDir::new(tag);
        let files = Arc::new(Mutex::new(HashMap::new()));
        let base = serve(files.clone()).await;
        let key = Key::new();
        let w = World { tmp, files, base, key };
        w.publish_engine(ENGINE.as_bytes(), true);
        w.publish_script(include_bytes!("../../../cloud/lumen-server.sh"), None);
        w
    }

    fn put(&self, path: &str, b: &[u8]) {
        self.files.lock().unwrap().insert(path.into(), b.to_vec());
    }

    fn publish_engine(&self, engine: &[u8], good_sig: bool) {
        let plat = if std::env::consts::ARCH == "aarch64" { "linux-aarch64" } else { "linux-x86_64" };
        let msg = format!("lumen-next-update/v1\nengine\n{}\n{plat}\n7\n", sha(engine));
        let sig = if good_sig { self.key.sign(msg.as_bytes()) } else { Key::new().sign(msg.as_bytes()) };
        let rel = serde_json::json!({
            "kind": "lumen-next-release", "v": 1, "issued": 1795000000000u64,
            "stable": { "version": "0.1.0", "build": 7, "date": 1795000000000u64, "notes": "",
                "engine": { plat: { "url": format!("engine/7/lumen-engine-{plat}"), "sha256": sha(engine), "size": engine.len(), "sig": sig } } },
        })
        .to_string();
        self.put(&format!("engine/7/lumen-engine-{plat}"), engine);
        self.put("release.json", rel.as_bytes());
        let rsig = self.key.sign(format!("lumen-next-update/v1\nrelease\n{}\n", sha(rel.as_bytes())).as_bytes());
        self.put("release.json.sig", rsig.as_bytes());
    }

    fn publish_script(&self, body: &[u8], sig: Option<String>) {
        self.put("cloud/lumen-server.sh", body);
        // Signed at the version the script names (LUMEN_CLOUD_SETUP_VERSION), as cloud-sign.mjs does.
        let version = String::from_utf8_lossy(body)
            .lines()
            .find_map(|l| l.strip_prefix("LUMEN_CLOUD_SETUP_VERSION=").and_then(|v| v.trim().parse().ok()))
            .unwrap_or(1);
        let sig = sig.unwrap_or_else(|| setup_sig(&self.key, body, version));
        self.put("cloud/lumen-server.sh.sig", sig.as_bytes());
    }

    /// The user data the engine builds for a machine, written out as cloud-init would, and start.sh run as it would.
    fn boot(&self, min: u32) -> (std::process::Output, PathBuf, String) {
        self.boot_pinned(min, None)
    }

    /// The same, with the pins a round-20 app puts in setup.json: what it checked with all three signatures.
    fn boot_pinned(
        &self,
        min: u32,
        pins: Option<&lumen_engine::cloud::setup::Pins>,
    ) -> (std::process::Output, PathBuf, String) {
        let root = self.tmp.path().join(format!("root-{}", lumen_engine::util::random_chars(4)));
        let setup = root.join("root/lumen-setup");
        std::fs::create_dir_all(&setup).unwrap();
        std::fs::create_dir_all(root.join("home/lumen")).unwrap();
        let relay =
            LinkRelay { address: "ws://127.0.0.1:9".into(), host_id: "abcdefghijklmnopqrstuvwxyz234567".into() };
        let g = lumen_engine::cloud::userdata::Given {
            name: "lumen-test01",
            base: &self.base,
            keys: &lumen_update::Keys::classic(vec![self.key.public.clone()]),
            min,
            pins,
            fingerprint: &[9; 32],
            relay: &relay,
            code: "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        };
        std::fs::write(setup.join("setup.json"), lumen_engine::cloud::userdata::setup_json(&g)).unwrap();
        std::fs::write(setup.join("join.json"), lumen_engine::cloud::userdata::join_json(&g)).unwrap();
        std::fs::write(setup.join("start.sh"), lumen_engine::cloud::userdata::START).unwrap();
        std::fs::write(setup.join("report.py"), lumen_engine::cloud::userdata::REPORT).unwrap();
        let bin = root.join("stand-ins");
        stand_ins(&bin, &root);
        let log = root.join("calls.log");
        std::fs::write(&log, "").unwrap();
        let out = Command::new("sh")
            .arg(setup.join("start.sh"))
            .arg(&setup)
            .env("PATH", format!("{}:{}", bin.display(), search_path()))
            .env("LUMEN_SETUP_ROOT", &root)
            .env("LOG", &log)
            .env("HOME", root.join("root"))
            .output()
            .unwrap();
        let calls = std::fs::read_to_string(&log).unwrap_or_default();
        (out, root, calls)
    }
}

fn ready() -> bool {
    let ok = have("python3") && openssl_dir().is_some() && have("curl") && have("sha256sum");
    if !ok {
        eprintln!(
            "skipped: this computer lacks python3, an openssl that does Ed25519 (OpenSSL 3; macOS's LibreSSL doesn't), \
             curl or sha256sum (a stock Ubuntu 24.04 has them)"
        );
    }
    ok
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_machine_checks_the_set_up_and_the_engine_then_sets_itself_up() {
    if !ready() {
        return;
    }
    let w = World::new("cloud-script").await;
    let (out, root, calls) = tokio::task::block_in_place(|| w.boot(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "the set-up failed: {err}\n{}\n{calls}", String::from_utf8_lossy(&out.stdout));
    assert!(err.contains("is signed by key 5a01020304050607"), "{err}");
    // SSH off; nothing in; the metadata address for root alone.
    assert!(
        calls.contains("systemctl mask --now ssh.socket ssh.service"),
        "{calls}\n{}\n{err}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(calls.contains("ufw default deny incoming") && calls.contains("ufw --force enable"), "{calls}");
    assert!(calls.contains("systemctl enable --now lumen-metadata-guard.service"), "{calls}");
    let nft = std::fs::read_to_string(root.join("etc/lumen-metadata-guard.nft")).unwrap();
    assert!(nft.contains("169.254.169.254 meta skuid != 0 reject"));
    assert!(
        std::fs::read_to_string(root.join("etc/ssh/sshd_config.d/00-lumen.conf"))
            .unwrap()
            .contains("PasswordAuthentication no")
    );
    // The lumen user, lingering, no password.
    assert!(calls.contains("useradd --create-home --shell /bin/bash --user-group lumen"), "{calls}");
    assert!(calls.contains("passwd -l lumen") && calls.contains("loginctl enable-linger lumen"), "{calls}");
    // The restart helper and security updates that never restart by themselves.
    let helper = std::fs::read_to_string(root.join("usr/local/libexec/lumen-reboot")).unwrap();
    assert!(helper.contains("exec systemctl reboot") && helper.contains("900"));
    assert!(
        std::fs::read_to_string(root.join("etc/systemd/system/lumen-reboot.path"))
            .unwrap()
            .contains("PathExists=/run/lumen-reboot/request")
    );
    assert!(calls.contains("systemctl enable --now lumen-reboot.path lumen-reboot-watch.timer"), "{calls}");
    assert!(
        std::fs::read_to_string(root.join("etc/apt/apt.conf.d/52lumen"))
            .unwrap()
            .contains("Automatic-Reboot \"false\"")
    );
    assert!(calls.contains("apt-get -o DPkg::Lock::Timeout=600 install -y -q unattended-upgrades"), "{calls}");
    // The engine, as lumen: the join file handed to it, the listener on the machine itself, then the service.
    assert!(calls.contains("runuser -u lumen --"), "{calls}");
    let engine_calls: Vec<&str> = calls.lines().filter(|l| l.starts_with("engine ")).collect();
    assert_eq!(engine_calls.len(), 2, "{calls}");
    assert!(engine_calls[0].starts_with("engine cloud-join "));
    assert_eq!(engine_calls[1], "engine install");
    let joined = std::fs::read_to_string(root.join("home/lumen/.local/share/LumenCommunity/cloud-join.json")).unwrap();
    assert!(joined.contains("ABCDEFGHIJKLMNOPQRSTUVWXYZ"));
    let dropin = root.join("home/lumen/.config/systemd/user/lumen-community-engine.service.d/cloud.conf");
    assert!(std::fs::read_to_string(dropin).unwrap().contains("LUMEN_COMMUNITY_REMOTE_BIND=127.0.0.1"));
    // Nothing of the code is left where root put it, and the report names its steps with no secret.
    assert!(!root.join("root/lumen-setup").exists(), "the set-up's folder is gone");
    let report = std::fs::read_to_string(root.join("home/lumen/.local/share/LumenCommunity/cloud-setup.json")).unwrap();
    assert!(report.contains("\"done\"") && !report.contains("ABCDEFGHIJKLMNOPQRSTUVWXYZ"), "{report}");
    let leftovers: Vec<_> =
        std::fs::read_dir(root.join("home/lumen")).unwrap().flatten().map(|e| e.file_name()).collect();
    assert!(!leftovers.iter().any(|n| n.to_string_lossy().starts_with(".lumen-")), "{leftovers:?}");
    // Seeing it set itself up: the reporter started first as its own unit, with the report key and not the code; the
    // log holds what start.sh and the set-up said, and the status how it ended.
    let units = std::fs::read_to_string(root.join("calls.log.units")).unwrap_or_default();
    assert!(units.contains("--unit=lumen-setup-report") && units.contains("report.py"), "{units}");
    let rep = root.join("var/lib/lumen-setup-report");
    let given = std::fs::read_to_string(rep.join("given.json")).unwrap();
    let key = lumen_proto::link::b64url_encode(&lumen_engine::cloud::setup::report_key("ABCDEFGHIJKLMNOPQRSTUVWXYZ"));
    assert!(given.contains(&key) && !given.contains("ABCDEFGHIJKLMNOPQRSTUVWXYZ"), "{given}");
    assert!(rep.join("report.py").exists());
    let log = std::fs::read_to_string(rep.join("setup.log")).unwrap();
    assert!(log.contains("running the set-up") && log.contains("is signed by key") && log.contains("Set up."), "{log}");
    assert!(!log.contains("ABCDEFGHIJKLMNOPQRSTUVWXYZ"), "{log}");
    assert_eq!(std::fs::read_to_string(rep.join("status")).unwrap().trim(), "0");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_set_up_or_an_engine_that_doesnt_check_out_runs_nothing() {
    if !ready() {
        return;
    }
    let w = World::new("cloud-script-bad").await;
    let good = include_bytes!("../../../cloud/lumen-server.sh").to_vec();

    // One byte changed after signing: refused, nothing run.
    let mut changed = good.clone();
    changed.extend_from_slice(b"\necho surprise\n");
    w.publish_script(&changed, Some(setup_sig(&w.key, &good, 1)));
    let (out, root, calls) = tokio::task::block_in_place(|| w.boot(1));
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("does not check out"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(calls.is_empty(), "{calls}");
    // The reporter has its words and the status to tell her computer.
    let rep = root.join("var/lib/lumen-setup-report");
    assert!(std::fs::read_to_string(rep.join("setup.log")).unwrap().contains("does not check out"));
    assert_eq!(std::fs::read_to_string(rep.join("status")).unwrap().trim(), "1");

    // Signed by a key the app doesn't know: refused.
    w.publish_script(&good, Some(setup_sig(&Key::new(), &good, 1).replace("5a01020304050607", "0000000000000000")));
    let (out, _, calls) = tokio::task::block_in_place(|| w.boot(1));
    assert!(!out.status.success() && calls.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("a key this app does not know"));

    // An update's signature over the same bytes doesn't stand for the set-up's.
    let update_sig = w.key.sign(format!("lumen-next-update/v1\nengine\n{}\nlinux-x86_64\n1\n", sha(&good)).as_bytes());
    w.publish_script(&good, Some(update_sig));
    let (out, _, calls) = tokio::task::block_in_place(|| w.boot(1));
    assert!(!out.status.success() && calls.is_empty());

    // Older than the app takes: refused.
    w.publish_script(&good, None);
    let newest = lumen_engine::cloud::setup::setup_version(&good).unwrap();
    let (out, _, calls) = tokio::task::block_in_place(|| w.boot(newest + 1));
    assert!(!out.status.success() && calls.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("older than this app takes"));

    // A good set-up, but an engine signed by another key: the user is made, no engine runs, and it says so.
    w.publish_engine(ENGINE.as_bytes(), false);
    let (out, root, calls) = tokio::task::block_in_place(|| w.boot(1));
    assert!(!out.status.success());
    // The set-up's words go to cloud-init's log (start.sh's output) and to the reporter's.
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(said.contains("the engine's signature does not check out"), "{said}");
    let rep = root.join("var/lib/lumen-setup-report");
    assert!(std::fs::read_to_string(rep.join("setup.log")).unwrap().contains("the engine's signature does not check out"));
    assert_ne!(std::fs::read_to_string(rep.join("status")).unwrap().trim(), "0");
    assert!(!calls.lines().any(|l| l.starts_with("engine ")), "{calls}");
    assert!(!root.join("home/lumen/.local/share/LumenCommunity/cloud-join.json").exists());
}

/// Round 20 (docs/CRYPTO.md, "Releases"): a new machine's Python and OpenSSL check Ed25519 only, so the app, which
/// checked the set-up script and the engine with all three signatures, pins both in setup.json. The machine runs only
/// that script, and takes that engine without reading the list again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_machine_runs_only_what_the_app_pinned() {
    if !ready() {
        return;
    }
    if std::env::consts::ARCH != "x86_64" {
        eprintln!("skipped: the app pins the engine for linux-x86_64, the only machine Cloud offers");
        return;
    }
    let w = World::new("cloud-script-pins").await;
    let script = include_bytes!("../../../cloud/lumen-server.sh").to_vec();
    let rel: serde_json::Value = serde_json::from_slice(&w.files.lock().unwrap()["release.json"]).unwrap();
    let e = &rel["stable"]["engine"]["linux-x86_64"];
    let engine = lumen_update::release::Artifact {
        url: e["url"].as_str().unwrap().into(),
        sha256: e["sha256"].as_str().unwrap().into(),
        size: e["size"].as_u64().unwrap(),
        sig: e["sig"].as_str().unwrap().into(),
    };
    let pins = |script_sha256: String| lumen_engine::cloud::setup::Pins {
        script_sha256,
        engine: engine.clone(),
        engine_build: 7,
    };

    // A script other than the one the app checked (here: the pin names other bytes): start.sh runs nothing.
    let (out, _, calls) = tokio::task::block_in_place(|| w.boot_pinned(1, Some(&pins("0".repeat(64)))));
    assert!(!out.status.success() && calls.is_empty(), "{calls}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("not the one the app checked"));

    // The right script, and a list on the site that now names an engine that isn't there (what someone able to forge
    // Ed25519 alone could serve): the machine takes the pinned engine and never reads the list.
    let bad = serde_json::json!({ "kind": "lumen-next-release", "v": 1, "issued": 1795000000001u64,
        "stable": { "version": "0.1.0", "build": 8, "date": 1795000000000u64, "notes": "",
            "engine": { "linux-x86_64": { "url": "engine/8/missing", "sha256": "1".repeat(64), "size": 1, "sig": "00:00" } } } })
    .to_string();
    w.put("release.json", bad.as_bytes());
    let rsig = w.key.sign(format!("lumen-next-update/v1\nrelease\n{}\n", sha(bad.as_bytes())).as_bytes());
    w.put("release.json.sig", rsig.as_bytes());
    let (out, _, calls) = tokio::task::block_in_place(|| w.boot_pinned(1, Some(&pins(sha(&script)))));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}\n{}\n{calls}", String::from_utf8_lossy(&out.stdout));
    assert!(calls.lines().any(|l| l == "engine install"), "{calls}");
    // Without the pins (an app before round 20), the same machine reads the list, and the missing engine stops it.
    let (out, _, calls) = tokio::task::block_in_place(|| w.boot(1));
    assert!(!out.status.success());
    assert!(!calls.lines().any(|l| l.starts_with("engine ")), "{calls}");

    // A pinned engine whose bytes aren't the pin's: refused, nothing runs.
    let mut other = engine.clone();
    other.sha256 = "2".repeat(64);
    let p = lumen_engine::cloud::setup::Pins { script_sha256: sha(&script), engine: other, engine_build: 7 };
    let (out, _, calls) = tokio::task::block_in_place(|| w.boot_pinned(1, Some(&p)));
    assert!(!out.status.success());
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(said.contains("SHA-256"), "{said}");
    assert!(!calls.lines().any(|l| l.starts_with("engine ")), "{calls}");
}

// ---------------------------------------------------------------------------------------------------------------
// Round 22: a machine she already has (`--existing -`), run by the very line the app gives

/// The script as the owner publishes it (scripts/cloud-sign.mjs fills in the base and key), and an engine for
/// `linux-x86_64` (the machine's `uname` is a stand-in that says x86_64).
fn publish_filled(w: &World, engine: &[u8]) -> Vec<u8> {
    let body = String::from_utf8_lossy(include_bytes!("../../../cloud/lumen-server.sh"))
        .replace("LUMEN_BASE='@LUMEN_BASE@'", &format!("LUMEN_BASE='{}'", w.base))
        .replace("LUMEN_KEYS='@LUMEN_KEYS@'", &format!("LUMEN_KEYS='{}'", w.key.public.written()))
        .into_bytes();
    w.publish_script(&body, None);
    let plat = "linux-x86_64";
    let msg = format!("lumen-next-update/v1\nengine\n{}\n{plat}\n7\n", sha(engine));
    let rel = serde_json::json!({
        "kind": "lumen-next-release", "v": 1, "issued": 1795000000000u64,
        "stable": { "version": "0.1.0", "build": 7, "date": 1795000000000u64, "notes": "",
            "engine": { plat: { "url": format!("engine/7/lumen-engine-{plat}"), "sha256": sha(engine), "size": engine.len(), "sig": w.key.sign(msg.as_bytes()) } } },
    })
    .to_string();
    w.put(&format!("engine/7/lumen-engine-{plat}"), engine);
    w.put("release.json", rel.as_bytes());
    w.put("release.json.sig", w.key.sign(format!("lumen-next-update/v1\nrelease\n{}\n", sha(rel.as_bytes())).as_bytes()).as_bytes());
    body
}

/// Runs the pasted line, as she would in the machine's console, as root; what the system was asked to do.
fn paste(w: &World, line: &str) -> (std::process::Output, PathBuf, String) {
    let root = w.tmp.path().join(format!("existing-{}", lumen_engine::util::random_chars(4)));
    std::fs::create_dir_all(root.join("home/lumen")).unwrap();
    std::fs::create_dir_all(root.join("root")).unwrap();
    let bin = root.join("stand-ins");
    stand_ins(&bin, &root);
    script(&bin, "uname", "echo x86_64");
    let log = root.join("calls.log");
    std::fs::write(&log, "").unwrap();
    let out = Command::new("sh")
        .arg("-c")
        .arg(line)
        .env("PATH", format!("{}:{}", bin.display(), search_path()))
        .env("LUMEN_SETUP_ROOT", &root)
        .env("LOG", &log)
        .env("HOME", root.join("root"))
        .output()
        .unwrap();
    let calls = std::fs::read_to_string(&log).unwrap_or_default();
    (out, root, calls)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_existing_machine_gets_the_lumen_user_and_the_engine_and_nothing_of_its_own_changed() {
    if !ready() {
        return;
    }
    let w = World::new("cloud-existing-script").await;
    let body = publish_filled(&w, ENGINE.as_bytes());
    let relay = LinkRelay { address: "ws://127.0.0.1:9".into(), host_id: "abcdefghijklmnopqrstuvwxyz234567".into() };
    let code = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let g = lumen_engine::cloud::existing::given("web-1", &[9; 32], &relay, code, &sha(ENGINE.as_bytes()));
    let line = lumen_engine::cloud::existing::command(&w.base, &sha(&body), lumen_engine::cloud::existing::Run::Paste(&g)).unwrap();
    let (out, root, calls) = tokio::task::block_in_place(|| paste(&w, &line));
    let said = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "{said}\n{calls}");
    // The lumen user and the engine as its service, with the join file handed over.
    assert!(calls.contains("useradd --create-home --shell /bin/sh --user-group lumen"), "{calls}");
    assert!(calls.contains("loginctl enable-linger lumen") && calls.contains("runuser -u lumen --"), "{calls}");
    let engine_calls: Vec<&str> = calls.lines().filter(|l| l.starts_with("engine ")).collect();
    assert_eq!(engine_calls.len(), 2, "{calls}");
    assert!(engine_calls[0].starts_with("engine cloud-join ") && engine_calls[1] == "engine install");
    let joined = std::fs::read_to_string(root.join("home/lumen/.local/share/LumenCommunity/cloud-join.json")).unwrap();
    let j: serde_json::Value = serde_json::from_str(&joined).unwrap();
    assert_eq!((j["name"].as_str(), j["code"].as_str()), (Some("web-1"), Some(code)));
    assert!(j.get("engine").is_none(), "the join file holds the join alone");
    // The engine listens on the machine itself: reached through the relay, no port opened.
    let dropin = root.join("home/lumen/.config/systemd/user/lumen-community-engine.service.d/cloud.conf");
    assert!(std::fs::read_to_string(dropin).unwrap().contains("LUMEN_COMMUNITY_REMOTE_BIND=127.0.0.1"));
    // The steps, as the app reads them.
    for s in ["downloaded", "checked", "installed", "started"] {
        assert!(said.contains(&format!("lumen-step: {s} done")), "{s}: {said}");
    }
    // Nothing of the machine's own: no SSH, firewall, metadata block, packages, updates or restart helper.
    for never in ["systemctl mask", "ufw", "nft", "apt-get", "systemd-tmpfiles", "lumen-reboot", "lumen-metadata-guard"] {
        assert!(!calls.contains(never), "{never}: {calls}");
    }
    for path in ["etc/ssh", "etc/apt", "etc/systemd/system", "usr/local/libexec", "etc/lumen-metadata-guard.nft"] {
        assert!(!root.join(path).exists(), "{path}");
    }
    // Nothing of the code left behind outside the engine's own join file.
    let leftovers: Vec<_> = std::fs::read_dir(root.join("home/lumen")).unwrap().flatten().map(|e| e.file_name()).collect();
    assert!(!leftovers.iter().any(|n| n.to_string_lossy().starts_with(".lumen-")), "{leftovers:?}");
    assert!(std::fs::read_dir(root.join("root")).unwrap().next().is_none(), "root's folder for it is gone");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_existing_machine_runs_nothing_that_isnt_what_the_app_checked() {
    if !ready() {
        return;
    }
    let w = World::new("cloud-existing-refused").await;
    let body = publish_filled(&w, ENGINE.as_bytes());
    let relay = LinkRelay { address: "ws://127.0.0.1:9".into(), host_id: "abcdefghijklmnopqrstuvwxyz234567".into() };
    let run = |script_sha: &str, engine_sha: &str| {
        let g = lumen_engine::cloud::existing::given("web-1", &[9; 32], &relay, "ABCDEFGHIJKLMNOPQRSTUVWXYZ", engine_sha);
        let line =
            lumen_engine::cloud::existing::command(&w.base, script_sha, lumen_engine::cloud::existing::Run::Paste(&g)).unwrap();
        tokio::task::block_in_place(|| paste(&w, &line))
    };
    // A script other than the one checked: sha256sum stops the line before anything runs.
    let (out, _, calls) = run(&"0".repeat(64), &sha(ENGINE.as_bytes()));
    assert!(!out.status.success());
    assert!(calls.is_empty(), "{calls}");
    // The list names another engine than the one the app checked: nothing installed.
    let (out, _, calls) = run(&sha(&body), &"f".repeat(64));
    let said = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(!out.status.success());
    assert!(said.contains("another engine than the one the app checked"), "{said}");
    assert!(!calls.contains("engine install"), "{calls}");
    // An Arm machine: refused in words before anything.
    let g = lumen_engine::cloud::existing::given("web-1", &[9; 32], &relay, "ABCDEFGHIJKLMNOPQRSTUVWXYZ", &sha(ENGINE.as_bytes()));
    let line = lumen_engine::cloud::existing::command(&w.base, &sha(&body), lumen_engine::cloud::existing::Run::Paste(&g)).unwrap();
    let (out, _, calls) = tokio::task::block_in_place(|| {
        let r = paste(&w, "true");
        let bin = r.1.join("stand-ins");
        script(&bin, "uname", "echo aarch64");
        let log = r.1.join("calls.log");
        let out = Command::new("sh")
            .arg("-c")
            .arg(&line)
            .env("PATH", format!("{}:{}", bin.display(), search_path()))
            .env("LUMEN_SETUP_ROOT", &r.1)
            .env("LOG", &log)
            .env("HOME", r.1.join("root"))
            .output()
            .unwrap();
        (out, r.1.clone(), std::fs::read_to_string(&log).unwrap_or_default())
    });
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("x86 machines only"), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(!calls.contains("useradd"), "{calls}");
}
