#!/bin/sh
# Lumen Next Cloud: the first thing a new cloud machine runs (docs/CLOUD.md, "The start-up script").
#
# The Lumen app put this file in the machine's user data with two more beside it, both readable by root only:
#   setup.json  {"v":1, "name", "base", "keys": ["<key id>:<key>", ...], "min"}   where Lumen is published, the owner's
#               public keys this app was built with, and the oldest set-up script it takes
#   join.json   {"v":1, "name", "fingerprint", "relay": {"address", "hostId"}, "code"}   how to join her set, once
#
# It downloads the set-up script and its signature, checks the signature with those keys under Cloud's own label,
# refuses a script older than "min", and only then runs it. Nothing else runs; with Python 3, OpenSSL 3 or curl
# missing, nothing does.
#
# Before anything, it starts report.py (beside it in the user data) as a unit of its own: it tells her computer each
# step and the last lines of the set-up's log (docs/CLOUD.md, "Seeing it set itself up"), through the relay and end to
# end to her computer, as the join goes. What it says goes to /var/lib/lumen-setup-report/setup.log too (root only),
# and how the set-up ended to its status file.
#
# The signature: Ed25519 over "lumen-next-cloud-setup/v1\n<SHA-256 of the script, hex>\n<its version>\n", written
# "<key id>:<signature>" in hex.
set -eu
umask 077
dir=${1:-/root/lumen-setup}
# The reporter's folder (a test's under LUMEN_SETUP_ROOT). Outside $dir: the set-up removes $dir when it ends.
rep=${LUMEN_SETUP_ROOT:-}/var/lib/lumen-setup-report
mkdir -p "$rep"
setup_log=$rep/setup.log
log() { printf 'lumen-cloud: %s\n' "$*" >&2; printf 'lumen-cloud: %s\n' "$*" >> "$setup_log"; }
trap 'rc=$?; [ -f "$rep/status" ] || echo "$rc" > "$rep/status"' EXIT

for c in python3 openssl curl; do
  command -v "$c" >/dev/null 2>&1 || { log "$c is not on this machine, so nothing is set up"; exit 1; }
done

# The reporter: the relay, her computer's host id and certificate, and the key it reports with (the SHA-256 of a label
# and the join code; the code stays in join.json).
python3 -I - "$dir/join.json" "$rep/given.json" <<'PY'
import base64, hashlib, json, sys
j = json.load(open(sys.argv[1]))
k = hashlib.sha256(b'lumen-next-cloud-report/v1\n' + j['code'].strip().upper().encode()).digest()
g = {'relay': j['relay']['address'], 'hostId': j['relay']['hostId'], 'fingerprint': j['fingerprint'],
     'key': base64.urlsafe_b64encode(k).decode().rstrip('='), 'name': j['name']}
open(sys.argv[2], 'w').write(json.dumps(g))
PY
if [ -f "$dir/report.py" ]; then
  cp "$dir/report.py" "$rep/report.py"
  systemd-run --unit=lumen-setup-report --collect -p RuntimeMaxSec=7200 /usr/bin/python3 -I "$rep/report.py" "$rep" \
      >/dev/null 2>&1 \
    || (nohup python3 -I "$rep/report.py" "$rep" >/dev/null 2>&1 &) \
    || log "the reporter didn't start; her computer hears only when it joins"
fi
log "starting the set-up"

base=$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["base"])' "$dir/setup.json")
case "$base" in
  https://*) proto='=https' ;;
  # Plain http only to this machine itself: a test's stand-in.
  http://127.0.0.1:*|http://localhost:*) proto='=http' ;;
  *) log "not an https address: $base"; exit 1 ;;
esac
base=${base%/}

fetch() {
  log "downloading $1"
  curl -fsS --proto "$proto" --proto-redir '=https' --max-time 120 --retry 6 --retry-delay 10 --retry-all-errors \
    -o "$2" "$1" 2>> "$setup_log" || { log "couldn't download $1"; exit 1; }
}

work=$(mktemp -d "$dir/fetch.XXXXXX")
fetch "$base/cloud/lumen-server.sh" "$work/lumen-server.sh"
fetch "$base/cloud/lumen-server.sh.sig" "$work/lumen-server.sh.sig"

python3 -I - "$dir/setup.json" "$work/lumen-server.sh" "$work/lumen-server.sh.sig" 2>> "$setup_log" <<'PY' \
  || { tail -n 1 "$setup_log" >&2; exit 1; }
import base64, hashlib, json, re, subprocess, sys, tempfile, os
setup, script, sigfile = sys.argv[1:4]
cfg = json.load(open(setup))
body = open(script, 'rb').read()
m = re.search(rb'^LUMEN_CLOUD_SETUP_VERSION=([0-9]+)$', body, re.M)
if not m:
    sys.exit('lumen-cloud: the set-up script names no version')
version = int(m.group(1))
if version < int(cfg['min']):
    sys.exit('lumen-cloud: the set-up script is version %d, older than this app takes (%d)' % (version, cfg['min']))
sig = open(sigfile).read().strip()
if ':' not in sig:
    sys.exit('lumen-cloud: the signature is not <key id>:<signature>')
kid, sighex = sig.split(':', 1)
keys = dict(k.split(':', 1) for k in cfg['keys'] if ':' in k)
if kid.lower() not in {k.lower() for k in keys}:
    sys.exit('lumen-cloud: the set-up script is signed by a key this app does not know')
key = bytes.fromhex([v for k, v in keys.items() if k.lower() == kid.lower()][0])
raw = bytes.fromhex(sighex)
if len(key) != 32 or len(raw) != 64:
    sys.exit('lumen-cloud: a key or signature of the wrong size')
msg = b'lumen-next-cloud-setup/v1\n' + hashlib.sha256(body).hexdigest().encode() + b'\n' + str(version).encode() + b'\n'
# The key as OpenSSL reads it: Ed25519's SubjectPublicKeyInfo.
der = bytes.fromhex('302a300506032b6570032100') + key
pem = b'-----BEGIN PUBLIC KEY-----\n' + base64.b64encode(der) + b'\n-----END PUBLIC KEY-----\n'
with tempfile.TemporaryDirectory() as t:
    for name, data in (('k.pem', pem), ('m', msg), ('s', raw)):
        with open(os.path.join(t, name), 'wb') as f:
            f.write(data)
    r = subprocess.run(['openssl', 'pkeyutl', '-verify', '-pubin', '-inkey', os.path.join(t, 'k.pem'), '-rawin',
                        '-in', os.path.join(t, 'm'), '-sigfile', os.path.join(t, 's')], capture_output=True)
    if r.returncode != 0:
        sys.exit('lumen-cloud: the set-up script\'s signature does not check out, so it is not run')
# The app checked the script with all three of the owner's signatures (Ed25519 and two post-quantum ones this
# machine's OpenSSL may not know) and names its SHA-256: only that script runs (docs/CRYPTO.md, "Releases").
pin = (cfg.get('pins') or {}).get('script')
if pin and hashlib.sha256(body).hexdigest() != pin:
    sys.exit('lumen-cloud: the set-up script is not the one the app checked, so it is not run')
print('lumen-cloud: the set-up script (version %d) is signed by key %s' % (version, kid), file=sys.stderr)
PY

tail -n 1 "$setup_log" >&2
log "running the set-up"
# As a child, so how it ends is known; what it says goes to the log and to cloud-init's.
{ rc=0; sh "$work/lumen-server.sh" --cloud "$dir" 2>&1 || rc=$?; echo "$rc" > "$rep/status"; } | tee -a "$setup_log"
exit "$(cat "$rep/status")"
