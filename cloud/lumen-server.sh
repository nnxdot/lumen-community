#!/bin/sh
# Lumen Next: a Lumen engine on a Linux machine, as a service that keeps working with no app (docs/CLOUD.md).
#
#   curl -fsSL <where Lumen is published>/cloud/lumen-server.sh | sh      as you: the one-line installer (CONNECT-10)
#   sh lumen-server.sh --uninstall                                          the service taken away (program and data stay)
#   sh lumen-server.sh --cloud <dir>                                        as root, once: a new cloud machine's set-up,
#                                                                           run by start.sh after it checked this file's
#                                                                           signature (CONNECT-48)
#   … | sh lumen-server.sh --existing -                                     as root, once: Lumen set up on a machine she
#                                                                           already has (round 22): the line the app gives
#                                                                           on standard input; nothing of the machine's
#                                                                           SSH, firewall, packages or updates is changed
#
# Whichever way, the engine it installs is checked before it runs: the signed release list (label "release") with the
# owner's keys, then the program's size, SHA-256 and signature (label "engine", its platform and build), as a lone
# engine's own update checks them (docs/UPDATES.md). Without Python 3, OpenSSL 3 and curl, nothing is installed.
# A new cloud machine (version 3 on) takes instead the engine its setup.json pins: the one the app checked with all
# three of the owner's signatures (Ed25519, ML-DSA-65, SLH-DSA-SHA2-128s; docs/CRYPTO.md, "Releases"), since this
# machine's own Python and OpenSSL check Ed25519 only; its size, SHA-256 and Ed25519 signature are checked here too.
#
# What every later version keeps (CLOUD.md): it reads --cloud <dir> with setup.json and join.json in it, keeps this
# line's number going up only, and stays signed under lumen-next-cloud-setup/v1.
LUMEN_CLOUD_SETUP_VERSION=4
set -eu
umask 022

# Filled in when the owner publishes it (scripts/cloud-sign.mjs); in --cloud mode, setup.json says the same.
LUMEN_BASE='@LUMEN_BASE@'
LUMEN_KEYS='@LUMEN_KEYS@'

# For tests only: every system path under this folder.
R=${LUMEN_SETUP_ROOT:-}

say() { printf '%s\n' "$*"; }
die() { printf 'lumen-server: %s\n' "$*" >&2; exit 1; }
need() { for c in "$@"; do command -v "$c" >/dev/null 2>&1 || die "$c is needed, and isn't on this machine"; done; }

# ---------------------------------------------------------------------------------------------------------------
# The signed engine

proto_for() {
  case "$1" in
    https://*) printf '=https' ;;
    http://127.0.0.1:*|http://localhost:*) printf '=http' ;;
    *) die "not an https address: $1" ;;
  esac
}

fetch() {
  curl -fsS --proto "$(proto_for "$LUMEN_BASE")" --proto-redir '=https' --max-time 300 --retry 6 --retry-delay 10 \
    --retry-all-errors -o "$2" "$1"
}

platform() {
  case "$(uname -m)" in
    x86_64|amd64) printf 'linux-x86_64' ;;
    aarch64|arm64) printf 'linux-aarch64' ;;
    *) die "this machine's processor ($(uname -m)) has no Lumen engine" ;;
  esac
}

# check <what> <file> <signature file> [<platform> <build>]: the owner's signature over the words, as UPDATES.md says.
check() {
  LUMEN_KEYS="$LUMEN_KEYS" python3 -I - "$@" <<'PY'
import base64, hashlib, os, subprocess, sys, tempfile
label, path, sigpath = sys.argv[1:4]
extra = ''.join(x + '\n' for x in sys.argv[4:6])
body = open(path, 'rb').read()
sig = open(sigpath).read().strip()
keys = {}
for k in os.environ.get('LUMEN_KEYS', '').split(','):
    if ':' in k:
        i, v = k.strip().split(':', 1)
        keys[i.lower()] = v
if ':' not in sig:
    sys.exit('lumen-server: the %s\'s signature is not <key id>:<signature>' % label)
kid, sighex = sig.split(':', 1)
key = keys.get(kid.lower())
if not key:
    sys.exit('lumen-server: the %s is signed by a key this copy does not know' % label)
key, raw = bytes.fromhex(key), bytes.fromhex(sighex)
if len(key) != 32 or len(raw) != 64:
    sys.exit('lumen-server: a key or signature of the wrong size')
msg = ('lumen-next-update/v1\n%s\n%s\n%s' % (label, hashlib.sha256(body).hexdigest(), extra)).encode()
pem = b'-----BEGIN PUBLIC KEY-----\n' + base64.b64encode(bytes.fromhex('302a300506032b6570032100') + key) + \
    b'\n-----END PUBLIC KEY-----\n'
with tempfile.TemporaryDirectory() as t:
    for n, d in (('k.pem', pem), ('m', msg), ('s', raw)):
        with open(os.path.join(t, n), 'wb') as f:
            f.write(d)
    r = subprocess.run(['openssl', 'pkeyutl', '-verify', '-pubin', '-inkey', os.path.join(t, 'k.pem'), '-rawin',
                        '-in', os.path.join(t, 'm'), '-sigfile', os.path.join(t, 's')], capture_output=True)
    if r.returncode != 0:
        sys.exit('lumen-server: the %s\'s signature does not check out' % label)
PY
}

# get_engine <folder>: the signed engine for this machine, checked, at <folder>/lumen-engine.
get_engine() {
  dir=$1
  plat=$(platform)
  base=${LUMEN_BASE%/}
  if [ -n "${LUMEN_ENGINE_PIN:-}" ]; then
    # The engine the app checked with all three signatures, named in setup.json: no list is read.
    printf '%s\n' "$LUMEN_ENGINE_PIN" > "$dir/pin.json"
    src="$dir/pin.json"
  else
    fetch "$base/release.json" "$dir/release.json"
    fetch "$base/release.json.sig" "$dir/release.json.sig"
    check release "$dir/release.json" "$dir/release.json.sig"
    src="$dir/release.json"
  fi
  python3 -I - "$src" "$plat" > "$dir/pick" <<'PY'
import json, sys, re
rel = json.load(open(sys.argv[1]))
if 'kind' not in rel and 'sha256' in rel:
    # setup.json's pin: one engine, for one platform and build.
    if rel.get('platform') != sys.argv[2]:
        sys.exit('lumen-server: the app chose an engine for %s, and this machine is %s' % (rel.get('platform'), sys.argv[2]))
    e, build = rel, int(rel['build'])
else:
    if rel.get('kind') != 'lumen-next-release':
        sys.exit('lumen-server: not a Lumen release list')
    stable = rel.get('stable') or {}
    e = (stable.get('engine') or {}).get(sys.argv[2])
    if not e:
        sys.exit('lumen-server: no engine for %s is published yet' % sys.argv[2])
    build = int(stable['build'])
url, sha, size, sig = e['url'], e['sha256'], int(e['size']), e['sig']
if not re.fullmatch(r'[A-Za-z0-9._/-]+', url) or '..' in url or url.startswith('/'):
    sys.exit('lumen-server: the list names the engine at a strange place')
if not re.fullmatch(r'[0-9a-f]{64}', sha):
    sys.exit('lumen-server: the list names no SHA-256 for the engine')
print(url); print(sha); print(size); print(sig); print(build)
PY
  url=$(sed -n 1p "$dir/pick"); sha=$(sed -n 2p "$dir/pick"); size=$(sed -n 3p "$dir/pick")
  build=$(sed -n 5p "$dir/pick")
  # A machine she already has (version 4): the app named the engine's SHA-256 after checking it with all three of the
  # owner's signatures; the signed list must name that one.
  if [ -n "${LUMEN_ENGINE_SHA:-}" ] && [ "$sha" != "$LUMEN_ENGINE_SHA" ]; then
    say "lumen-step: checked failed the list names another engine than the one the app checked"
    die "the release list names another engine than the one the app checked"
  fi
  sed -n 4p "$dir/pick" > "$dir/engine.sig"
  fetch "$base/$url" "$dir/lumen-engine"
  say "lumen-step: downloaded done"
  got=$(wc -c < "$dir/lumen-engine" | tr -d ' ')
  [ "$got" = "$size" ] || die "the engine came $got bytes, not the $size the list says"
  [ "$(sha256sum "$dir/lumen-engine" | cut -d' ' -f1)" = "$sha" ] || die "the engine's SHA-256 isn't the list's"
  check engine "$dir/lumen-engine" "$dir/engine.sig" "$plat" "$build"
  chmod 700 "$dir/lumen-engine"
  say "lumen-step: checked done"
  say "The engine (build $build for $plat) is signed by the owner's key."
}

# ---------------------------------------------------------------------------------------------------------------
# As a user: the one-line installer

data_dir() { printf '%s/LumenCommunity' "${XDG_DATA_HOME:-$HOME/.local/share}"; }

user_install() {
  cloud_join=${1:-}
  need python3 openssl curl sha256sum
  case "$LUMEN_BASE$LUMEN_KEYS" in *@*) die "this copy wasn't published: get it from where Lumen is published" ;; esac
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  get_engine "$work"
  if [ -n "$cloud_join" ]; then
    # A cloud machine: reached through the relay alone, its listener on this machine itself.
    mkdir -p "$HOME/.config/systemd/user/lumen-community-engine.service.d"
    printf '[Service]\nEnvironment=LUMEN_COMMUNITY_REMOTE_BIND=127.0.0.1\n' \
      > "$HOME/.config/systemd/user/lumen-community-engine.service.d/cloud.conf"
    "$work/lumen-engine" cloud-join "$cloud_join"
  fi
  "$work/lumen-engine" install
  say "lumen-step: installed done"
  [ -z "$cloud_join" ] || say "lumen-step: started done"
  if [ -z "$cloud_join" ]; then
    # A pairing code, once the engine is up.
    i=0
    while [ ! -f "$(data_dir)/engine.json" ] && [ $i -lt 30 ]; do sleep 1; i=$((i + 1)); done
    "$(data_dir)/bin/lumen-engine" code || say "Run $(data_dir)/bin/lumen-engine code for a pairing code."
  fi
}

user_uninstall() {
  if [ -x "$(data_dir)/bin/lumen-engine" ]; then
    "$(data_dir)/bin/lumen-engine" uninstall
  else
    say "Lumen's engine isn't installed for $(id -un)."
  fi
}

# ---------------------------------------------------------------------------------------------------------------
# As root, once: a new cloud machine

report() { # report <step> <ok|why>: what the set-up did, for the engine and her, with no secret in it
  [ -n "${REPORT:-}" ] || return 0
  python3 -I - "$REPORT" "$1" "$2" <<'PY' || true
import json, sys, os
p, step, how = sys.argv[1:4]
try:
    d = json.load(open(p))
except Exception:
    d = {'v': 1, 'steps': []}
d['steps'].append({'step': step, 'how': how})
open(p + '.new', 'w').write(json.dumps(d))
os.replace(p + '.new', p)
PY
}

soft() { # soft <step> <command…>: a step that may fail without stopping the set-up; said in the report
  step=$1; shift
  if "$@"; then report "$step" ok; else report "$step" "failed"; say "lumen-server: $step did not go in"; fi
}

reboot_helper() {
  mkdir -p "$R/usr/local/libexec" "$R/etc/systemd/system" "$R/etc/tmpfiles.d" "$R/var/lib/lumen-reboot"
  cat > "$R/usr/local/libexec/lumen-reboot" <<'EOF'
#!/bin/sh
# Lumen's restart helper (docs/CLOUD.md): a file named "request" in /run/lumen-reboot restarts this machine, at most
# once in 15 minutes. The file is removed without being read; nothing else is done.
set -eu
rm -f /run/lumen-reboot/request
stamp=/var/lib/lumen-reboot/last
now=$(date +%s)
if [ -f "$stamp" ] && [ $((now - $(cat "$stamp"))) -lt 900 ]; then exit 0; fi
echo "$now" > "$stamp"
exec systemctl reboot
EOF
  chmod 755 "$R/usr/local/libexec/lumen-reboot"
  printf 'd /run/lumen-reboot 0770 root lumen -\n' > "$R/etc/tmpfiles.d/lumen-reboot.conf"
  cat > "$R/etc/systemd/system/lumen-reboot.path" <<'EOF'
[Unit]
Description=Lumen's restart helper: watches for a request

[Path]
PathExists=/run/lumen-reboot/request
TriggerLimitIntervalSec=0

[Install]
WantedBy=multi-user.target
EOF
  cat > "$R/etc/systemd/system/lumen-reboot.service" <<'EOF'
[Unit]
Description=Lumen's restart helper
StartLimitIntervalSec=0

[Service]
Type=oneshot
ExecStart=/usr/local/libexec/lumen-reboot
EOF
  cat > "$R/etc/systemd/system/lumen-reboot-watch.service" <<'EOF'
[Unit]
Description=Lumen's restart helper kept watching

[Service]
Type=oneshot
ExecStart=/bin/sh -c 'systemctl reset-failed lumen-reboot.path lumen-reboot.service; systemctl start lumen-reboot.path'
EOF
  cat > "$R/etc/systemd/system/lumen-reboot-watch.timer" <<'EOF'
[Unit]
Description=Lumen's restart helper kept watching

[Timer]
OnBootSec=10min
OnUnitActiveSec=1h

[Install]
WantedBy=timers.target
EOF
  systemd-tmpfiles --create "$R/etc/tmpfiles.d/lumen-reboot.conf"
  systemctl daemon-reload
  systemctl enable --now lumen-reboot.path lumen-reboot-watch.timer
}

security_updates() {
  # A new machine's own first updates hold apt's lock for a while: wait for it (as old Lumen's set-up did), up to ten
  # minutes, rather than fail at once (version 2).
  DEBIAN_FRONTEND=noninteractive apt-get -o DPkg::Lock::Timeout=600 install -y -q unattended-upgrades
  mkdir -p "$R/etc/apt/apt.conf.d"
  printf 'APT::Periodic::Update-Package-Lists "1";\nAPT::Periodic::Unattended-Upgrade "1";\n' \
    > "$R/etc/apt/apt.conf.d/20auto-upgrades"
  # Never a restart by itself: Lumen's engine asks for one when nothing runs.
  printf 'Unattended-Upgrade::Automatic-Reboot "false";\n' > "$R/etc/apt/apt.conf.d/52lumen"
}

host_firewall() {
  ufw default deny incoming
  ufw default allow outgoing
  ufw --force enable
}

metadata_guard() {
  # The user data (with its one-time code, spent by now) is handed out by the provider's metadata address to anything
  # on the machine: from now on to root alone.
  mkdir -p "$R/etc/systemd/system"
  cat > "$R/etc/systemd/system/lumen-metadata-guard.service" <<'EOF'
[Unit]
Description=Lumen: the cloud's metadata address for root alone
After=network-pre.target

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/usr/sbin/nft -f /etc/lumen-metadata-guard.nft

[Install]
WantedBy=multi-user.target
EOF
  cat > "$R/etc/lumen-metadata-guard.nft" <<'EOF'
table inet lumen_metadata_guard
delete table inet lumen_metadata_guard
table inet lumen_metadata_guard {
  chain out {
    type filter hook output priority 0; policy accept;
    ip daddr 169.254.169.254 meta skuid != 0 reject
  }
}
EOF
  systemctl daemon-reload
  systemctl enable --now lumen-metadata-guard.service
}

cloud_setup() {
  dir=$1
  [ "$(id -u)" = 0 ] || [ -n "$R" ] || die "--cloud is a new machine's set-up, run as root"
  need python3 openssl curl sha256sum
  [ -f "$dir/setup.json" ] && [ -f "$dir/join.json" ] || die "$dir has no setup.json and join.json"
  LUMEN_BASE=$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["base"])' "$dir/setup.json")
  LUMEN_KEYS=$(python3 -I -c 'import json,sys; print(",".join(json.load(open(sys.argv[1]))["keys"]))' "$dir/setup.json")
  # The engine the app checked with all three signatures (an app before round 20 names none: the list is read).
  LUMEN_ENGINE_PIN=$(python3 -I -c 'import json,sys; p=(json.load(open(sys.argv[1])).get("pins") or {}).get("engine"); print(json.dumps(p) if p else "")' "$dir/setup.json")
  proto_for "$LUMEN_BASE" >/dev/null

  # 1. SSH stays off; nothing comes in; the metadata address for root alone.
  systemctl mask --now ssh.socket ssh.service || true
  mkdir -p "$R/etc/ssh/sshd_config.d"
  printf 'PasswordAuthentication no\nPermitRootLogin no\n' > "$R/etc/ssh/sshd_config.d/00-lumen.conf"
  # Said in the report once it has a place (step 2); version 1 lost these two.
  if host_firewall; then fw=ok; else fw=failed; say "lumen-server: firewall did not go in"; fi
  if metadata_guard; then mg=ok; else mg=failed; say "lumen-server: metadata-guard did not go in"; fi

  # 2. The lumen user: no password, no sudo, lingering, so its service runs at boot with nobody signed in.
  id lumen >/dev/null 2>&1 || useradd --create-home --shell /bin/bash --user-group lumen
  passwd -l lumen >/dev/null
  loginctl enable-linger lumen
  home=$(getent passwd lumen | cut -d: -f6)
  [ -n "$home" ] || die "the lumen user has no home folder"
  REPORT="$home/.local/share/LumenCommunity/cloud-setup.json"
  mkdir -p "$home/.local/share/LumenCommunity"
  chown lumen:lumen "$home/.local" "$home/.local/share" "$home/.local/share/LumenCommunity"
  report firewall "$fw"
  report metadata-guard "$mg"
  report user ok

  # 3. The restart helper and security updates (unattended-upgrades never restarts by itself).
  soft restart-helper reboot_helper
  soft security-updates security_updates

  # 4. The engine, as lumen, with the join file handed to it (it moves into the engine's data folder).
  uid=$(id -u lumen)
  # Its user manager starts once lingering is on: wait for its bus (a test's root has none).
  i=0
  while [ -z "$R" ] && [ ! -S "/run/user/$uid/bus" ] && [ $i -lt 60 ]; do sleep 1; i=$((i + 1)); done
  give=$(mktemp "$home/.lumen-join.XXXXXX")
  cp "$dir/join.json" "$give"
  chown lumen:lumen "$give"
  chmod 600 "$give"
  rm -f "$dir/join.json"
  cp "$0" "$home/.lumen-server.sh"
  chown lumen:lumen "$home/.lumen-server.sh" "$REPORT" 2>/dev/null || true
  if runuser -u lumen -- env HOME="$home" XDG_RUNTIME_DIR="/run/user/$uid" \
      DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$uid/bus" LUMEN_BASE_GIVEN="$LUMEN_BASE" \
      LUMEN_KEYS_GIVEN="$LUMEN_KEYS" LUMEN_ENGINE_PIN_GIVEN="$LUMEN_ENGINE_PIN" LUMEN_SETUP_ROOT="$R" \
      sh "$home/.lumen-server.sh" --as-lumen "$give"; then
    report engine ok
  else
    rm -f "$give"
    report engine failed
    die "the engine could not be installed"
  fi
  rm -f "$home/.lumen-server.sh"
  rm -rf "$dir"
  report done ok
  chown lumen:lumen "$REPORT" 2>/dev/null || true
  say "Set up. The engine joins its owner's devices by itself."
}

# ---------------------------------------------------------------------------------------------------------------
# As root, once: a machine she already has (round 22)

existing_setup() {
  # What the app gave, on standard input: one line, base64url of
  # {"v":1, "name", "fingerprint", "relay": {"address", "hostId"}, "code", "engine": "<SHA-256>"}.
  [ "$(id -u)" = 0 ] || [ -n "$R" ] || die "run it as root (or with sudo)"
  need python3 openssl curl sha256sum
  case "$LUMEN_BASE$LUMEN_KEYS" in *@*) die "this copy wasn't published: get it from where Lumen is published" ;; esac
  command -v systemctl >/dev/null 2>&1 && command -v loginctl >/dev/null 2>&1 \
    || die "Lumen runs as a systemd service, and this machine has no systemd"
  [ "$(platform)" = linux-x86_64 ] || die "Lumen sets up x86 machines only, and this one is $(uname -m)"
  dir=$(mktemp -d "$R/root/lumen-setup.XXXXXX" 2>/dev/null || mktemp -d)
  chmod 700 "$dir"
  IFS= read -r given || [ -n "${given:-}" ] || die "nothing came on standard input"
  python3 -I - "$given" "$dir/join.json" "$dir/engine" <<'PY' || die "what came on standard input isn't the app's"
import base64, json, re, sys
raw = sys.argv[1].strip()
j = json.loads(base64.urlsafe_b64decode(raw + '=' * (-len(raw) % 4)))
if j.get('v') != 1 or not re.fullmatch(r'[0-9a-f]{64}', j.get('engine', '')):
    sys.exit(1)
for k in ('name', 'fingerprint', 'code'):
    if not isinstance(j.get(k), str) or not j[k]:
        sys.exit(1)
join = {'v': 1, 'name': j['name'], 'fingerprint': j['fingerprint'], 'relay': j['relay'], 'code': j['code']}
open(sys.argv[2], 'w').write(json.dumps(join))
open(sys.argv[3], 'w').write(j['engine'])
PY
  LUMEN_ENGINE_SHA=$(cat "$dir/engine")
  # Nothing of the machine's own is changed: its SSH, firewall, packages, updates and restarts stay as they are. Only
  # the lumen user (made if missing; no password, no sudo) with lingering, and the engine as its service.
  id lumen >/dev/null 2>&1 || useradd --create-home --shell /bin/sh --user-group lumen || die "the lumen user couldn't be made"
  passwd -l lumen >/dev/null 2>&1 || true
  loginctl enable-linger lumen || die "lingering couldn't be turned on for lumen"
  home=$(getent passwd lumen | cut -d: -f6)
  [ -n "$home" ] && [ -d "$home" ] || die "the lumen user has no home folder"
  uid=$(id -u lumen)
  i=0
  while [ -z "$R" ] && [ ! -S "/run/user/$uid/bus" ] && [ $i -lt 60 ]; do sleep 1; i=$((i + 1)); done
  give=$(mktemp "$home/.lumen-join.XXXXXX")
  cp "$dir/join.json" "$give"
  chown lumen:lumen "$give"
  chmod 600 "$give"
  cp "$0" "$home/.lumen-server.sh"
  chown lumen:lumen "$home/.lumen-server.sh"
  rm -rf "$dir"
  if runuser -u lumen -- env HOME="$home" XDG_RUNTIME_DIR="/run/user/$uid" \
      DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$uid/bus" LUMEN_BASE_GIVEN="$LUMEN_BASE" \
      LUMEN_KEYS_GIVEN="$LUMEN_KEYS" LUMEN_ENGINE_SHA="$LUMEN_ENGINE_SHA" LUMEN_SETUP_ROOT="$R" \
      sh "$home/.lumen-server.sh" --as-lumen "$give"; then
    rm -f "$home/.lumen-server.sh"
    say "Set up. The engine joins its owner's devices by itself."
  else
    rm -f "$give" "$home/.lumen-server.sh"
    say "lumen-step: installed failed the engine could not be installed"
    die "the engine could not be installed"
  fi
}

case "${1:-}" in
  --cloud) shift; cloud_setup "${1:?--cloud needs the folder start.sh was given}" ;;
  --as-lumen)
    # The set-up's own step, as the lumen user: the base and keys setup.json gave.
    shift
    LUMEN_BASE=$LUMEN_BASE_GIVEN
    LUMEN_KEYS=$LUMEN_KEYS_GIVEN
    LUMEN_ENGINE_PIN=${LUMEN_ENGINE_PIN_GIVEN:-}
    user_install "${1:?}"
    ;;
  --existing)
    shift
    [ "${1:-}" = - ] || die "--existing reads what the app gave on standard input: --existing -"
    existing_setup
    ;;
  --uninstall) user_uninstall ;;
  "") user_install ;;
  *) die "unknown option $1 (none, --uninstall, --cloud <dir>, or --existing -)" ;;
esac
