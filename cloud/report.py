#!/usr/bin/env python3
# Lumen Next Cloud: a new machine says how its setting up goes (docs/CLOUD.md, "Seeing it set itself up").
#
# start.sh puts this beside it from the user data and runs it as root, once, before the set-up, with a folder of its
# own (given.json: the relay, her computer's host id and certificate fingerprint, and the report key, which is the
# SHA-256 of a label and the join code, so the code itself is not here). It reads what the set-up writes (setup.log,
# status) and what Lumen's engine says in the journal once it runs, works out each step (downloaded, checked,
# installed, started), and sends it with the last lines of the log to her computer: through the relay, inside TLS
# pinned to her computer's certificate, on the link path, as the join does. The relay sees sizes and times only.
#
# Nothing it sends carries a code, key or token: every line has its runs of 20 or more letters and digits taken out
# first, and her computer does the same again. It stops once her computer says the server is ready (or failed), after
# two hours, or when her computer doesn't know the key. Python 3's standard library only.
import base64, hashlib, json, os, re, socket, ssl, struct, subprocess, sys, time

DIR = sys.argv[1] if len(sys.argv) > 1 else '/var/lib/lumen-setup-report'
LAST = 2 * 3600
EVERY = float(os.environ.get('LUMEN_REPORT_EVERY', '10'))   # at most one report in this many seconds while something
                                                            # changes (a test's own number; the unit gives none)
QUIET = 60          # and one at least this often while nothing does
LINES = 40


def redact(line):
    line = ''.join(c for c in line if c.isprintable())
    return re.sub(r'[A-Za-z0-9]{20,}', '...', line).strip()[:300]


def b64url_dec(s):
    return base64.urlsafe_b64decode(s + '=' * (-len(s) % 4))


# ---------------------------------------------------------------------------------------------------------------
# What the set-up has done, from its log

def steps_and_log():
    try:
        log = open(os.path.join(DIR, 'setup.log'), errors='replace').read().splitlines()
    except OSError:
        log = []
    try:
        j = subprocess.run(['journalctl', '-o', 'cat', '--no-pager', '-n', '40', '_SYSTEMD_USER_UNIT=lumen-community-engine.service'],
                           capture_output=True, text=True, timeout=20).stdout.splitlines()
    except Exception:
        j = []
    try:
        status = open(os.path.join(DIR, 'status')).read().strip()
    except OSError:
        status = None
    now = time.time()
    seen = load_seen()
    found, script, engine = {}, None, None

    def mark(step, state='done', why=None):
        if step not in found:
            found[step] = {'state': state}
            if why:
                found[step]['why'] = why
    for line in log + j:
        m = re.match(r'lumen-step: (\w+) (done|failed)(?: (.*))?$', line)
        if m:                                           # a set-up script from version 2 says each step itself
            mark(m.group(1), m.group(2), m.group(3))
            continue
        m = re.search(r'set-up script \(version (\d+)\) is signed', line)
        if m:
            script = int(m.group(1))
        m = re.search(r'The engine \(build (\d+) for', line)
        if m:                                           # version 1: the engine downloaded and checked
            engine = int(m.group(1))
            mark('downloaded')
            mark('checked')
        if line.startswith("Lumen's engine is at "):
            mark('downloaded'); mark('checked'); mark('installed')
        if 'listening on 127.0.0.1' in line or line.strip() == 'It is started.':
            mark('downloaded'); mark('checked'); mark('installed'); mark('started')
        m = re.search(r'could not join its owner.s set: (.*)$', line)
        if m:
            mark('joined', 'failed', m.group(1))
    if status not in (None, '0'):
        # The set-up ended with an error: the first step not done failed, in its last words.
        why = next((l for l in reversed(log) if re.match(r'(lumen-cloud|lumen-server|curl|sh):', l)), None) or \
            (log[-1] if log else 'the set-up stopped')
        # A download's own error says more than the step's last words: both, the download's last.
        got = next((l for l in reversed(log[-12:]) if l.startswith('curl:')), None)
        if got and got != why:
            why = '%s (%s)' % (why, got)
        first = next((x for x in ('downloaded', 'checked', 'installed', 'started') if x not in found), None)
        w = why.lower()
        if 'signature' in w or 'signed by' in w or 'sha-256' in w or 'older than' in w or 'bytes, not' in w:
            first = 'checked'
        elif "couldn't download" in w or w.startswith('curl:') or 'not an https' in w:
            first = 'downloaded'
        if first:
            if first == 'checked':
                mark('downloaded')
            mark(first, 'failed', why)
    # Each step's time is when this reporter first saw it, on its own clock.
    out = {}
    for step, v in found.items():
        key = step + ':' + v['state']
        if key not in seen:
            seen[key] = now
        v['ago'] = round(now - seen[key], 1)
        out[step] = v
    save_seen(seen)
    lines = [redact(l) for l in (log + ['', '- Lumen engine -'] + j if j else log)][-LINES:]
    return out, [l for l in lines if l], script, engine


def load_seen():
    try:
        return json.load(open(os.path.join(DIR, 'seen.json')))
    except Exception:
        return {}


def save_seen(seen):
    p = os.path.join(DIR, 'seen.json')
    with open(p + '.new', 'w') as f:
        json.dump(seen, f)
    os.replace(p + '.new', p)


# ---------------------------------------------------------------------------------------------------------------
# A WebSocket (RFC 6455), as a client, over anything with send(bytes) and recv() -> bytes

class Ws:
    def __init__(self, raw_send, raw_recv):
        self.send_raw, self.recv_raw, self.buf = raw_send, raw_recv, b''

    def _need(self, n):
        while len(self.buf) < n:
            more = self.recv_raw()
            if not more:
                raise IOError('the connection closed')
            self.buf += more
        out, self.buf = self.buf[:n], self.buf[n:]
        return out

    def handshake(self, host, path):
        key = base64.b64encode(os.urandom(16)).decode()
        self.send_raw(('GET %s HTTP/1.1\r\nHost: %s\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n'
                       'Sec-WebSocket-Key: %s\r\nSec-WebSocket-Version: 13\r\n\r\n' % (path, host, key)).encode())
        head = b''
        while b'\r\n\r\n' not in head:
            more = self.recv_raw()
            if not more:
                raise IOError('no answer to the WebSocket handshake')
            head += more
            if len(head) > 16384:
                raise IOError('a strange answer to the WebSocket handshake')
        head, self.buf = head.split(b'\r\n\r\n', 1)
        first = head.split(b'\r\n', 1)[0].decode(errors='replace')
        if ' 101 ' not in first + ' ':
            raise IOError('the WebSocket was refused: ' + first)

    def send(self, data, op):
        n = len(data)
        head = bytes([0x80 | op])
        head += bytes([0x80 | n]) if n < 126 else (bytes([0x80 | 126]) + struct.pack('>H', n) if n < 65536
                                                    else bytes([0x80 | 127]) + struct.pack('>Q', n))
        mask = os.urandom(4)
        self.send_raw(head + mask + bytes(b ^ mask[i % 4] for i, b in enumerate(data)))

    def recv(self):
        """The next message: (opcode, bytes); answers pings; raises on close."""
        parts, op0 = [], None
        while True:
            b0, b1 = self._need(2)
            op, n = b0 & 0x0F, b1 & 0x7F
            if n == 126:
                n = struct.unpack('>H', self._need(2))[0]
            elif n == 127:
                n = struct.unpack('>Q', self._need(8))[0]
            mask = self._need(4) if b1 & 0x80 else None
            data = self._need(n)
            if mask:
                data = bytes(b ^ mask[i % 4] for i, b in enumerate(data))
            if op == 9:
                self.send(data, 10)
                continue
            if op == 10:
                continue
            if op == 8:
                code = struct.unpack('>H', data[:2])[0] if len(data) >= 2 else 1005
                reason = data[2:].decode(errors='replace') if len(data) > 2 else ''
                raise IOError('closed %d' % code + (': ' + reason if reason else ''))
            if op0 is None:
                op0 = op
            parts.append(data)
            if b0 & 0x80:
                return op0, b''.join(parts)


# ---------------------------------------------------------------------------------------------------------------
# One report: the relay, then TLS to her computer inside it, then the link path

def report(given, body):
    addr = given['relay']
    m = re.match(r'^(wss?)://([^/:]+)(?::(\d+))?/?$', addr) or re.match(r'^()([^/:]+)(?::(\d+))?$', addr)
    if not m:
        raise IOError('not a relay address')
    scheme, host, port = (m.group(1) or 'wss'), m.group(2), m.group(3)
    if scheme == 'ws' and host not in ('127.0.0.1', 'localhost'):
        raise IOError('plain ws only to this machine itself')
    port = int(port or (443 if scheme == 'wss' else 80))
    sock = connect(host, port)
    sock.settimeout(20)
    try:
        if scheme == 'wss':
            try:
                sock = ssl.create_default_context().wrap_socket(sock, server_hostname=host)
            except (ssl.SSLError, OSError) as e:
                raise IOError('TLS with the relay %s failed: %s' % (host, e))
        relay = Ws(sock.sendall, lambda: sock.recv(65536))
        try:
            relay.handshake(host if port in (80, 443) else '%s:%d' % (host, port), '/v1/device/' + given['hostId'])
        except (IOError, OSError) as e:
            raise IOError('the relay %s: %s' % (host, e))
        try:
            op, data = relay.recv()
        except IOError as e:
            raise IOError(relay_closed(str(e)))
        if op != 1 or json.loads(data).get('joined') is not True:
            raise IOError('the relay said: ' + data.decode(errors='replace')[:200])
        # TLS with her computer, its certificate checked by the fingerprint the user data carries.
        ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        ctx.check_hostname = False
        ctx.verify_mode = ssl.CERT_NONE
        ctx.minimum_version = ssl.TLSVersion.TLSv1_3
        inc, out = ssl.MemoryBIO(), ssl.MemoryBIO()
        tls = ctx.wrap_bio(inc, out, server_hostname='lumen-next')

        def flush():
            data = out.read()
            if data:
                relay.send(data, 2)

        def pull():
            op, data = relay.recv()
            if op != 2:
                raise IOError('text on a joined stream')
            inc.write(data)
        try:
            while True:
                try:
                    tls.do_handshake()
                    break
                except ssl.SSLWantReadError:
                    flush()
                    pull()
            flush()
        except (ssl.SSLError, IOError, OSError) as e:
            raise IOError('the relay joined it to your computer, but TLS with your computer failed: %s' % e)
        cert = tls.getpeercert(binary_form=True)
        if hashlib.sha256(cert).digest() != b64url_dec(given['fingerprint']):
            raise IOError('another computer answered there (its certificate is not the one in the user data)')

        def tls_send(b):
            tls.write(b)
            flush()

        def tls_recv():
            while True:
                try:
                    return tls.read(65536)
                except ssl.SSLWantReadError:
                    flush()
                    pull()
        link = Ws(tls_send, tls_recv)
        try:
            link.handshake('lumen-next', '/v1/link')
            link.send(json.dumps(body).encode(), 1)
            op, data = link.recv()
        except (ssl.SSLError, IOError, OSError) as e:
            raise IOError('your computer took the connection but not the report: %s' % e)
        return json.loads(data)
    finally:
        try:
            sock.close()
        except Exception:
            pass


def connect(host, port):
    """A TCP connection to the relay: its IPv4 addresses first, then IPv6, each with its own time, so one address
    that carries nothing (a new machine's IPv6, say) doesn't use every try."""
    try:
        infos = socket.getaddrinfo(host, port, 0, socket.SOCK_STREAM)
    except socket.gaierror as e:
        raise IOError("the relay's name %s can't be looked up here (DNS): %s" % (host, e))
    infos.sort(key=lambda i: i[0] == socket.AF_INET6)
    last = None
    for family, kind, proto, _, addr in infos:
        s = socket.socket(family, kind, proto)
        s.settimeout(8)
        try:
            s.connect(addr)
            return s
        except OSError as e:
            s.close()
            last = '%s: %s' % (addr[0], e)
    raise IOError("can't reach the relay %s on port %d (%s)" % (host, port, last or 'no address'))


CLOSES = {
    '4404': "your computer isn't on the relay now (it's off, asleep, or turned away there)",
    '4408': "your computer didn't take the connection the relay offered it in time",
    '4429': 'the relay says too many tries a minute',
    '4430': 'your computer has as many connections through the relay as it may',
    '4431': 'your computer has passed its bytes for the day at the relay',
}


def relay_closed(e):
    for code, words in CLOSES.items():
        if code in e:
            return 'the relay closed it (%s): %s' % (code, words)
    return 'the relay closed it before joining it to your computer: ' + e


def main():
    given = json.load(open(os.path.join(DIR, 'given.json')))
    began, last_sent, last_body, refused = time.time(), 0.0, None, 0
    trouble = None                                          # [since, tries, last why] while reports don't get through
    while time.time() - began < LAST:
        steps, log, script, engine = steps_and_log()
        body = {'t': 'cloud-report', 'v': 1, 'key': given['key'], 'steps': steps, 'log': log}
        if script:
            body['script'] = script
        if engine:
            body['engine'] = engine
        if not os.path.isdir(DIR):
            return                                          # its folder is gone: nothing to report to anyone
        now_body = json.dumps([{k: v['state'] for k, v in steps.items()}, log])
        same = now_body == last_body
        if (not same and time.time() - last_sent >= EVERY) or time.time() - last_sent >= QUIET:
            try:
                answer = report(given, body)
                last_sent = time.time()
                last_body = now_body
                note('sent: ' + json.dumps(answer))
                if trouble:
                    # Said in the log her computer is sent from now on, in its place among the set-up's lines.
                    said(trouble)
                    trouble = None
                    last_body = None
                if answer.get('t') == 'no':
                    refused += 1
                    last_sent = time.time() - QUIET + EVERY      # asked again soon: her list may not have been read yet
                    if refused >= 3:
                        note('her computer does not know this server; no more reports')
                        return
                else:
                    refused = 0
                    if answer.get('done'):
                        note('her computer says it is done; no more reports')
                        return
            except Exception as e:
                last_sent = time.time() - QUIET + EVERY      # try again in EVERY seconds
                why = redact(str(e))
                note('not sent: ' + why)
                trouble = [trouble[0] if trouble else time.time(), (trouble[1] if trouble else 0) + 1, why]
        time.sleep(2)


def said(trouble):
    since, tries, why = trouble
    mins = max(1, round((time.time() - since) / 60))
    line = ('lumen-report: reached your computer after %d minute%s and %d tr%s; until then: %s'
            % (mins, '' if mins == 1 else 's', tries, 'y' if tries == 1 else 'ies', why))
    try:
        with open(os.path.join(DIR, 'setup.log'), 'a') as f:
            f.write(redact(line) + '\n')
    except OSError:
        pass


def note(s):
    with open(os.path.join(DIR, 'report.log'), 'a') as f:
        f.write(time.strftime('%H:%M:%S ') + s + '\n')


if __name__ == '__main__':
    main()
