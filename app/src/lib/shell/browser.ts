// The shell's stand-in for a browser and the checkers. Set from the query:
//   ?shell=host (the default) or ?shell=client
//   &paired=0|1  (client: whether it starts paired; default 0)
//   &os=android  (the os it reports; a client defaults to android)
//   &reach=0     (client, paired: the computer does not answer until __lumen.shell.reach is set true)
//   &scan=<text> (what Scan the code reads; empty: the camera is closed; 'no-camera': no camera)
//   &notify=granted|denied (host: the shell's own settings and notices, NOTIFY.md; __lumen.shell.tap(id) taps one)
//   &push=on|off|not-built (client: the phone's "Notify me when Lumen is closed", PUSH.md; default not-built)
//   &stay=on|asked|unrestricted|no-notices, &stay-answer=yes|no (client: Android's Stay connected, always on since round 15, NOTIFY.md; absent: none);
//   __lumen.shell.tap(id, more) opens a place as a link or a notice would
//   &account=phone|notbuilt (client: the phone's own account, JOIN.md; phone-account.ts says how it behaves)
//   &material=on|off|system (host with &notify=: the window's material, round 12: on; the switch off; the system's
//   transparency off); __lumen.shell.systemMaterial(allows) is the system's transparency turned on or off
// Pairing takes a link of the form lumen-community://pair?v=1&a=…&f=…&c=…, the code decides what happens:
// a code starting with USED is code-used, WRONG wrong-computer, AWAY unreachable; anything else pairs with "Mac mini".
import type { LiveCardsPrefs, OpenMore, PhoneAccountShell, PushPhoneState, Shell, ShellError, ShellPrefs, StayShell, StayState } from './types';
import { StandInAccount } from './phone-account';

type Os = 'mac' | 'windows' | 'linux' | 'android' | 'ios';
const OSES: Os[] = ['mac', 'windows', 'linux', 'android', 'ios'];

/** What a pairing link carries, or null when it is not one (REMOTE.md, "Pairing"). */
export function readLink(link: string): { addresses: string[]; fingerprint: string; code: string } | null {
  const t = link.trim();
  const m = /^lumen-community:\/\/pair\?(.*)$/.exec(t);
  if (!m) return null;
  const q = new URLSearchParams(m[1]);
  const a = (q.get('a') ?? '').split(',').filter(Boolean);
  const f = q.get('f') ?? '';
  const c = q.get('c') ?? '';
  if (q.get('v') !== '1' || !a.length || a.length > 6 || !/^[A-Za-z0-9_-]{43}$/.test(f) || !/^[A-Z2-7]{26}$/.test(c)) return null;
  return { addresses: a, fingerprint: f, code: c };
}

export class BrowserShell implements Shell {
  kind: 'host' | 'client';
  os: Os;
  paired: { machineName: string } | null;
  /** The computer answers (the checkers set it). */
  reach: boolean;
  scanText: string | null;
  /** What each call was asked, for the checkers. */
  readonly calls: { method: string; arg?: string }[] = [];
  /** Called when the pairing is forgotten or made, so a page can follow (the stand-in's own hook). */
  onChange: (() => void) | null = null;

  constructor(search: URLSearchParams) {
    this.kind = search.get('shell') === 'client' ? 'client' : 'host';
    const os = search.get('os') as Os | null;
    this.os = os && OSES.includes(os) ? os : this.kind === 'client' ? 'android' : 'mac';
    this.paired = this.kind === 'client' && search.get('paired') === '1' ? { machineName: 'Mac mini' } : null;
    this.reach = search.get('reach') !== '0';
    this.scanText = search.has('scan') ? search.get('scan') : null;
    const n = search.get('notify');
    this.notify = n === 'granted' || n === 'denied' ? n : null;
    const pu = search.get('push');
    this.push = pu === 'on' || pu === 'off' ? pu : 'not-built';
    // LIVE.md (round 23): live=off, or live=all|none for what a locked screen shows (the checkers' pictures).
    const lv = search.get('live');
    if (lv === 'off') this.live = { on: false, lock: 'project' };
    else if (lv === 'all' || lv === 'none') this.live = { on: true, lock: lv };
    // Round 15: Stay connected is always on while paired. stay=on (running, battery use restricted, never asked),
    // asked (asked once, battery use still restricted), unrestricted, no-notices; stay-answer=yes|no is what
    // Android's battery question answers (no by default).
    const st = search.get('stay');
    if (this.kind === 'client' && st) {
      const yes = search.get('stay-answer') === 'yes';
      const s: StayState = { paired: this.paired !== null, running: this.paired !== null, unrestricted: st === 'unrestricted', notices: st !== 'no-notices', asked: st !== 'on' };
      this.stay = {
        state: async () => ({ ...s }),
        setup: async () => {
          this.calls.push({ method: 'setupStay' });
          s.asked = true;
          s.notices = true;
          if (yes) s.unrestricted = true;
          return { ...s };
        },
        openBattery: () => {
          this.calls.push({ method: 'openBattery' });
          if (yes) s.unrestricted = true;
        },
        openNotices: () => {
          this.calls.push({ method: 'openNotices' });
        },
      };
    }
    const ma = search.get('material');
    if (this.kind === 'host' && (ma === 'on' || ma === 'off' || ma === 'system')) {
      this.materialAllowed = ma !== 'system';
      this.shellPrefs = { ...this.shellPrefs, frosted: false, translucent: ma !== 'off', material: ma === 'on' ? 'on' : 'off' };
    }
    const ac = search.get('account');
    if (this.kind === 'client' && (ac === 'phone' || ac === 'notbuilt')) {
      this.account = new StandInAccount(ac === 'phone', search.has('still'), () => {
        this.paired = { machineName: 'Mac mini' };
      });
    }
    // The checkers reach the stand-in before an engine is connected (the Connect page) here.
    if (typeof window !== 'undefined') (window as unknown as { __lumenShell?: unknown }).__lumenShell = this;
    if (this.kind === 'client') this.signApproval = async (s: unknown) => (this.calls.push({ method: 'signApproval', arg: JSON.stringify(s) }), 'x'.repeat(86));
  }
  // JOIN.md: a client's own account and joining, and its signature on an approval.
  account?: PhoneAccountShell;
  signApproval?: (s: unknown) => Promise<string>;
  // PUSH.md: a client's push switch, kept here.
  push: PushPhoneState;
  stay?: StayShell;
  async pushState() {
    return this.kind === 'client' ? this.push : 'none';
  }
  // LIVE.md (round 23): a client's live cards, kept here.
  live: LiveCardsPrefs = { on: true, lock: 'project' };
  async liveCards() {
    return this.kind === 'client' ? { ...this.live } : null;
  }
  async setLiveCards(p: LiveCardsPrefs) {
    this.calls.push({ method: 'setLiveCards', arg: `${p.on}:${p.lock}` });
    if (this.kind === 'client') this.live = { ...p };
    return this.liveCards();
  }
  async setPush(on: boolean) {
    this.calls.push({ method: 'setPush', arg: String(on) });
    if (this.kind === 'client' && this.push !== 'not-built') this.push = on ? 'on' : 'off';
    return this.pushState();
  }
  async info() {
    this.calls.push({ method: 'info' });
    return { kind: this.kind, os: this.os, deviceName: this.kind === 'client' ? 'Pixel 9' : 'Mac mini', ...(this.paired ? { paired: { ...this.paired } } : {}) };
  }
  async pair(link: string) {
    this.calls.push({ method: 'pair', arg: link });
    await new Promise((r) => setTimeout(r, 400));
    const l = readLink(link);
    const no = (e: ShellError) => Promise.reject(e);
    if (!l) return no('bad-link');
    if (l.code.startsWith('USED')) return no('code-used');
    if (l.code.startsWith('WRONG')) return no('wrong-computer');
    if (l.code.startsWith('AWAY') || !this.reach) return no('unreachable');
    this.paired = { machineName: 'Mac mini' };
    return { machineName: 'Mac mini' };
  }
  async forget() {
    this.calls.push({ method: 'forget' });
    this.paired = null;
    // REMOTE.md: the offline copy and the outbox go with the pairing.
    void import('../offline/keep').then((m) => m.clearBrowserKeep('client'));
  }
  async scan() {
    this.calls.push({ method: 'scan' });
    if (this.scanText === 'no-camera') return Promise.reject<string | null>('no-camera' satisfies ShellError);
    return this.scanText || null;
  }
  async pickFolder() {
    this.calls.push({ method: 'pickFolder' });
    return null;
  }
  async saveFile(name: string, text: string, mime: string) {
    this.calls.push({ method: 'saveFile', arg: name });
    return download(name, text, mime);
  }
  /** Round 15: the checkers give a card origin of their own (`__lumenCardOrigin`, set before the page loads), served
   *  as the shell serves it (checks/r15visuals.mjs); a plain browser has none, and a card is drawn still. */
  cardOrigin(): string | null {
    const o = (globalThis as { __lumenCardOrigin?: unknown }).__lumenCardOrigin;
    return typeof o === 'string' && /^https?:\/\/(127\.0\.0\.1|localhost):\d+$/.test(o) ? o : null;
  }

  async openLink(url: string) {
    this.calls.push({ method: 'openLink', arg: url });
    openInBrowser(url);
  }
  readonly byPath = false;
  async pickFiles() {
    return [];
  }
  onFileDrop() {
    return () => {};
  }
  // NOTIFY.md: a host with &notify= has the shell's settings, kept here, and taps a notice by tap().
  notify: 'granted' | 'denied' | null;
  shellPrefs: ShellPrefs = { closeQuits: false, startAtLogin: false };
  viewingNow: string | null = null;
  private opens = new Set<(t: string | null, more?: OpenMore) => void>();
  viewing(threadId: string | null) {
    this.viewingNow = threadId;
  }
  onOpen(open: (t: string | null, more?: OpenMore) => void) {
    this.opens.add(open);
    return () => void this.opens.delete(open);
  }
  /** The checkers' way to tap a notice, or to open a place as a link would. */
  tap(threadId: string | null, more?: OpenMore) {
    for (const o of this.opens) o(threadId, more);
  }
  async prefs() {
    return this.kind === 'host' && this.notify ? { ...this.shellPrefs } : null;
  }
  async setPrefs(p: Partial<ShellPrefs>) {
    this.calls.push({ method: 'setPrefs', arg: JSON.stringify(p) });
    this.shellPrefs = { ...this.shellPrefs, ...p };
    if (p.translucent !== undefined && this.shellPrefs.material) this.shellPrefs.material = p.translucent && this.materialAllowed ? 'on' : 'off';
    return this.prefs();
  }
  // Round 12: the window's material, as the shell would put it (material.rs).
  materialAllowed = true;
  private materials = new Set<(on: boolean) => void>();
  onMaterial(f: (on: boolean) => void) {
    this.materials.add(f);
    return () => void this.materials.delete(f);
  }
  /** The checkers' way to turn the system's transparency on or off, as the shell then reports it. */
  systemMaterial(allows: boolean) {
    this.materialAllowed = allows;
    if (!this.shellPrefs.material) return;
    this.shellPrefs.material = allows && this.shellPrefs.translucent ? 'on' : 'off';
    for (const f of this.materials) f(this.shellPrefs.material === 'on');
  }
  async notifyState() {
    return this.notify ?? 'unknown';
  }
}

/** A browser's way to save a file: a download of it, named. */
export function download(name: string, text: string, mime: string) {
  const url = URL.createObjectURL(new Blob([text], { type: mime }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
  return true;
}
/** A browser's way to open a link: a new tab, with nothing of this page given to it. */
export function openInBrowser(url: string) {
  if (/^https?:\/\//i.test(url)) window.open(url, '_blank', 'noopener');
}
