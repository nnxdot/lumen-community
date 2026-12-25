// The Shell inside the Tauri app (REMOTE.md, "The seam between the UI and the shell"). Picked by ./index.ts when the
// page runs in Tauri.
// - info, pair and forget are the shell's own commands (src-tauri/src/lib.rs). pair rejects with a ShellError.
// - scan uses Tauri's barcode-scanner plugin on a phone: the camera, full screen, reading one QR code. Closing it
//   (Back) resolves null; no camera, or the camera refused, rejects with 'no-camera'. A computer has no scanner: null.
//   While the camera is open, the system's Back cancels the scan (MainActivity.kt calls window.__lumenCancelScan)
//   instead of closing the app. An iPhone or iPad has no Back: there the camera is under a see-through page with a
//   line and Cancel (scanOverlay).
// - pickFolder is the system's folder picker on a computer; a phone resolves null.
// - saveFile: on a computer the shell's own command opens the system's save dialog and writes the file there (the
//   page never names a path, and has no permission to write one); on Android, MainActivity.kt's LumenAndroid opens
//   Android's document picker (Create) and writes it, then answers through window.__lumenSaved.
// - openLink: the opener plugin, http and https only (the capabilities allow nothing else).
// - pickFiles and onFileDrop, on a computer: the dialog plugin's picker and the window's own drop event, which give
//   paths; the UI sends those to the engine (attachment.fromPath), so a file's bytes never cross into the page. A
//   phone has neither (byPath false): the page's file input and drop are used there.
// - viewing, onOpen, prefs, setPrefs, notifyState (NOTIFY.md): the shell's own commands; onOpen listens for the
//   shell's lumen://open event and takes the thread with shell_take_open, also once when it starts listening (a
//   notice may have opened the app).
import { invoke } from '@tauri-apps/api/core';
import { androidPictures } from './pictures';
import { iPadWebView } from '../platform';
import type { LiveCardsPrefs, OpenMore, PhoneAccount, PhoneAccountShell, PushPhoneState, PreviewOpened, Shell, ShellError, ShellPrefs, StayShell, StayState } from './types';

type Info = Awaited<ReturnType<Shell['info']>>;

const ERRORS: ShellError[] = ['bad-link', 'unreachable', 'wrong-computer', 'code-used', 'no-camera'];
const asShellError = (e: unknown): ShellError => (ERRORS.includes(e as ShellError) ? (e as ShellError) : 'unreachable');

let infoOnce: Promise<Info> | null = null;
const info = () => (infoOnce ??= invoke<Info>('shell_info'));

/** Android's side, from MainActivity.kt: present only in the Android app. */
type Android = { saveText(name: string, mime: string, text: string): void; stayState?(): string; setupStay?(): void; openBattery?(): void; openNotices?(): void };
const android = () => (window as unknown as { LumenAndroid?: Android }).LumenAndroid;
/** Mobile builds have no computer-only plugins; a computer's app is a host. An iPad's web view says "Macintosh". */
const computer = !/Android|iPhone|iPad/i.test(navigator.userAgent) && !iPadWebView();

const pushWord = (s: string): PushPhoneState => (s === 'on' || s === 'off' || s === 'not-built' ? s : 'none');
/** LIVE.md: the shell's live cards' settings, or null for anything else (a computer answers null). */
const liveWord = (v: unknown): LiveCardsPrefs | null => {
  if (!v || typeof v !== 'object') return null;
  const o = v as { on?: unknown; lock?: unknown };
  const lock = o.lock === 'all' || o.lock === 'none' ? o.lock : 'project';
  return typeof o.on === 'boolean' ? { on: o.on, lock } : null;
};

/** What shell_take_open gave, as the UI's place (NOTIFY.md, "Links"); anything else is dropped. */
type Taken = { open: boolean; bot?: string; thread?: string | null; place?: string; project?: string; link?: string; tab?: string; agent?: string; reply?: boolean };
function placeOf(r: Taken): OpenMore | undefined {
  const s = (v: unknown) => (typeof v === 'string' && v.length <= 2048 ? v : undefined);
  switch (r.place) {
    case 'bot': return s(r.bot) ? {place:'bot', bot:r.bot} : undefined;
    case 'thread':
    case 'inbox':
      return { place: r.place };
    case 'new':
      return { place: 'new', ...(s(r.project) ? { project: s(r.project) } : {}) };
    case 'prompt':
      return s(r.link)?.startsWith('lumen-community://prompt?d=') ? { place: 'prompt', link: s(r.link) } : undefined;
    case 'pair':
      return s(r.link)?.startsWith('lumen-community://pair?') ? { place: 'pair', link: s(r.link) } : undefined;
    case 'settings':
      return r.tab === 'account' || r.tab === 'agents' ? { place: 'settings', tab: r.tab, ...(s(r.agent) ? { agent: s(r.agent) } : {}) } : undefined;
    // Round 19 (addons-phone): text shared to Lumen from another app; the page takes it with shell_take_share.
    case 'share':
      return { place: 'share' };
    default:
      return r.reply ? { reply: true } : undefined;
  }
}

/** iOS's scan: the page goes see-through (the camera is under it) and shows one line and Cancel; returns the undo. */
async function scanOverlay(cancel: () => void): Promise<() => void> {
  const { WP } = await import('../words-phone');
  const root = document.documentElement;
  const style = document.createElement('style');
  style.textContent = `html.lumen-scanning,html.lumen-scanning body{background:transparent!important}
html.lumen-scanning body>*:not(.lumen-scan){visibility:hidden!important}
.lumen-scan{position:fixed;inset:0;z-index:2147483647;display:flex;flex-direction:column;justify-content:space-between;align-items:center;
padding:calc(env(safe-area-inset-top,0px) + 24px) 16px calc(env(safe-area-inset-bottom,0px) + 24px);pointer-events:none;
font:500 15px/1.4 system-ui,-apple-system,sans-serif;color:#fff}
.lumen-scan p{margin:0;padding:8px 14px;border-radius:12px;background:rgba(0,0,0,.6);text-align:center}
.lumen-scan button{pointer-events:auto;min-width:120px;min-height:44px;padding:0 20px;border:0;border-radius:22px;
background:rgba(0,0,0,.6);color:#fff;font:inherit}`;
  const over = document.createElement('div');
  over.className = 'lumen-scan';
  const line = document.createElement('p');
  line.textContent = WP.scanAim;
  const key = document.createElement('button');
  key.type = 'button';
  key.textContent = WP.scanCancel;
  key.addEventListener('click', cancel);
  over.append(line, key);
  document.head.append(style);
  document.body.append(over);
  root.classList.add('lumen-scanning');
  return () => {
    root.classList.remove('lumen-scanning');
    over.remove();
    style.remove();
  };
}

/** Stay connected, from MainActivity.kt's LumenAndroid (Stay.kt); round 15: always on while paired. */
function stayShell(): StayShell | undefined {
  const a = android();
  if (!a?.stayState) return undefined;
  const read = (s: unknown): StayState => {
    try {
      const o = (typeof s === 'string' ? JSON.parse(s) : s) as Partial<StayState>;
      return { paired: !!o.paired, running: !!o.running, unrestricted: !!o.unrestricted, notices: o.notices !== false, asked: !!o.asked };
    } catch {
      return { paired: false, running: false, unrestricted: false, notices: true, asked: false };
    }
  };
  return {
    state: async () => read(a.stayState!()),
    // The questions are Android's own; MainActivity says how it stands after the last through window.__lumenStay.
    setup: () =>
      new Promise<StayState>((done) => {
        const w = window as unknown as { __lumenStay?: (s: unknown) => void };
        if (!a.setupStay) return done(read(a.stayState!()));
        w.__lumenStay = (s) => {
          w.__lumenStay = undefined;
          done(read(s));
        };
        a.setupStay();
      }),
    openBattery: () => a.openBattery?.(),
    openNotices: () => a.openNotices?.(),
  };
}

/** JOIN.md: a phone's own account and its joining, from the shell's commands (src-tauri/src/phone_account.rs). */
const account: PhoneAccountShell = {
  get: () => invoke<PhoneAccount>('phone_account_get'),
  signin: () => invoke<PhoneAccount>('phone_account_signin'),
  cancel: () => invoke<PhoneAccount>('phone_account_cancel'),
  signout: () => invoke<PhoneAccount>('phone_account_signout'),
  join: () => invoke<PhoneAccount>('phone_join'),
  async confirm(digits: string) {
    try {
      return await invoke<{ machineName: string }>('phone_join_confirm', { digits });
    } finally {
      infoOnce = null;
    }
  },
  joinCancel: () => invoke<PhoneAccount>('phone_join_cancel'),
  onChange(f) {
    let stop: (() => void) | null = null;
    let gone = false;
    void import('@tauri-apps/api/event').then(async ({ listen }) => {
      const u = await listen<PhoneAccount>('phone-account', (e) => f(e.payload));
      if (gone) u();
      else stop = u;
    });
    return () => {
      gone = true;
      stop?.();
    };
  },
};

// Use one native event for all open panes. Once a row accepts a drop, no composer
// (including the newly selected one) should get the same paths a second time.
type DropReceiver = { drop(paths: string[]): void; over(on: boolean): void };
type ListReceiver = (target: Element | null, paths?: string[]) => boolean;
const composers = new Set<DropReceiver>();
const lists = new Set<ListReceiver>();
let nativeStop: (() => void) | undefined;
function listenDrops<T extends DropReceiver | ListReceiver>(set: Set<T>, receiver: T) {
  if (!computer) return () => {};
  set.add(receiver);
  if (!nativeStop) {
    let remove: (() => void) | undefined;
    const stop = () => remove?.();
    nativeStop = stop;
    void import('@tauri-apps/api/webview').then(async ({ getCurrentWebview }) => {
      const un = await getCurrentWebview().onDragDropEvent(({ payload: p }) => {
        if (nativeStop !== stop) return;
        const point = p.type === 'leave' ? null : p.position;
        const scale = window.devicePixelRatio || 1;
        const target = point ? document.elementFromPoint(point.x / scale, point.y / scale) : null;
        const files = p.type === 'drop' ? p.paths : undefined;
        let handled = false;
        for (const list of lists) if (list(target, files)) handled = true;
        for (const box of composers) {
          box.over(!handled && (p.type === 'enter' || p.type === 'over'));
          if (!handled && files?.length) box.drop(files);
        }
      });
      if (nativeStop !== stop) un();
      else remove = un;
    });
  }
  return () => {
    set.delete(receiver);
    if (!composers.size && !lists.size) {
      nativeStop?.();
      nativeStop = undefined;
    }
  };
}

export const shell: Shell = {
  ...(computer ? {} : {
        account,
        signApproval: (statement: unknown) => invoke<string>('phone_sign_approval', { statement }),
        signApprovalPq: (statement: unknown) => invoke<string | null>('phone_sign_approval_pq', { statement }),
      }),
  async info() {
    // Asked again each time: pairing and forgetting change it.
    infoOnce = null;
    return info();
  },

  async pair(link: string) {
    try {
      return await invoke<{ machineName: string }>('shell_pair', { link });
    } catch (e) {
      throw asShellError(e);
    } finally {
      infoOnce = null;
    }
  },

  async forget() {
    await invoke('shell_forget');
    infoOnce = null;
  },

  // REMOTE.md (round 9): the offline copy and the outbox (src-tauri/src/keep.rs).
  keepRead: (name) => invoke<string | null>('shell_keep_read', { name }).catch(() => null),
  keepWrite: (name, text) => invoke<boolean>('shell_keep_write', { name, text }).catch(() => false),
  keepClear: () => invoke<void>('shell_keep_clear').catch(() => {}),

  async scan() {
    if ((await info()).kind !== 'client') return null;
    // Loaded only when the camera is first wanted.
    const bs = await import('@tauri-apps/plugin-barcode-scanner');
    let state = await bs.checkPermissions().catch(() => 'denied' as const);
    if (state !== 'granted') state = await bs.requestPermissions().catch(() => 'denied' as const);
    if (state !== 'granted') throw 'no-camera' as ShellError;
    // The scanner's camera view has no Back of its own. MainActivity.kt catches Back while it is open and calls
    // this, which cancels the scan; the promise then resolves null.
    let cancelled = false;
    const w = window as unknown as { __lumenCancelScan?: () => void };
    w.__lumenCancelScan = () => {
      cancelled = true;
      void bs.cancel().catch(() => {});
    };
    // An iPhone or iPad has no Back either, and the plugin's camera over the page has no key to close it: there the
    // camera goes under a see-through page that shows only a line and Cancel (round 21, lane ios).
    const ios = !android();
    const over = ios ? await scanOverlay(() => w.__lumenCancelScan?.()) : null;
    try {
      const r = await bs.scan({ formats: [bs.Format.QRCode], windowed: ios });
      return cancelled ? null : (r?.content ?? null);
    } catch (e) {
      // Closed by the person (Back) reads as nothing read; a missing camera as no-camera.
      const m = String((e as Error)?.message ?? e).toLowerCase();
      if (!cancelled && m.includes('camera') && !m.includes('cancel')) throw 'no-camera' as ShellError;
      return null;
    } finally {
      delete w.__lumenCancelScan;
      over?.();
    }
  },

  async pickFolder() {
    if ((await info()).kind !== 'host') return null;
    const r = await invoke<string | string[] | null>('plugin:dialog|open', { options: { directory: true, multiple: false } });
    return Array.isArray(r) ? (r[0] ?? null) : r;
  },

  async saveFile(name: string, text: string, mime: string) {
    const a = android();
    if (a) {
      // One save at a time: Android's picker is the whole screen.
      const w = window as unknown as { __lumenSaved?: (ok: boolean) => void };
      w.__lumenSaved?.(false);
      return new Promise<boolean>((resolve) => {
        w.__lumenSaved = (ok) => {
          delete w.__lumenSaved;
          resolve(!!ok);
        };
        a.saveText(name, mime, text);
      });
    }
    if (!computer) return false;
    return invoke<boolean>('shell_save_text', { name, text });
  },

  async openLink(url: string) {
    // Round 15, lane visuals (part 9): on Android a place opens in the maps app by a `geo:` link of numbers alone.
    const geo = !computer && /^geo:-?\d{1,3}(\.\d+)?,-?\d{1,3}(\.\d+)?\?q=-?\d{1,3}(\.\d+)?,-?\d{1,3}(\.\d+)?(\([^()]*\))?$/.test(url);
    if (!/^https?:\/\//i.test(url) && !geo) return;
    // Round 26 (Sam's 45): GitHub's device page in a browser tab over the app (Android's Custom Tab), never GitHub's
    // own app, which takes github.com links and has no page to type the code in. Lumen stays under it, so Back comes
    // home and the app is not stopped while she types the code.
    const tab = !computer && /^https:\/\/github\.com\/login\/device(\?|$)/.test(url);
    await invoke('plugin:opener|open_url', tab ? { url, with: 'inAppBrowser' } : { url });
  },

  // Round 9 (lane reply): a picture saved and opened, on a computer only (the bytes as the request's own body).
  ...(computer
    ? {
        saveBytes: (name: string, data: Uint8Array) => invoke<boolean>('shell_save_bytes', data, { headers: { 'x-name': encodeURIComponent(name) } }),
        openPicture: (path: string) => invoke<boolean>('shell_open_picture', { path }),
      }
    : androidPictures()),

  byPath: computer,

  async pickFiles() {
    if (!computer) return [];
    const r = await invoke<string | string[] | null>('plugin:dialog|open', { options: { directory: false, multiple: true } });
    return r === null ? [] : Array.isArray(r) ? r : [r];
  },

  viewing(threadId: string | null) {
    void invoke('shell_viewing', { thread: threadId }).catch(() => {});
  },

  onOpen(open: (threadId: string | null, more?: OpenMore) => void) {
    let stopped = false;
    let un: (() => void) | null = null;
    const take = async () => {
      const r = await invoke<Taken>('shell_take_open').catch((): Taken => ({ open: false }));
      if (!r.open || stopped) return;
      const more = placeOf(r);
      if (r.place && !more) return;
      open(typeof r.thread === 'string' ? r.thread : null, more);
    };
    void import('@tauri-apps/api/event').then(async ({ listen }) => {
      const u = await listen('lumen://open', () => void take());
      if (stopped) u();
      else un = u;
      void take();
    });
    return () => {
      stopped = true;
      un?.();
    };
  },

  async prefs() {
    return invoke<ShellPrefs | null>('shell_prefs');
  },

  async setPrefs(p: Partial<ShellPrefs>) {
    return invoke<ShellPrefs | null>('shell_set_prefs', { closeQuits: p.closeQuits, startAtLogin: p.startAtLogin, accent: p.accent, effects: p.effects, theme: p.theme, translucent: p.translucent, frosted: p.frosted, ground: p.ground });
  },

  // Round 12: the shell's word when the window's material goes on or off (src-tauri/src/material.rs).
  onMaterial(f: (on: boolean) => void) {
    let un: (() => void) | null = null;
    let stopped = false;
    void import('@tauri-apps/api/event').then(async ({ listen }) => {
      const u = await listen<string>('lumen://material', (e) => f(e.payload === 'on'));
      if (stopped) u();
      else un = u;
    });
    return () => {
      stopped = true;
      un?.();
    };
  },

  async notifyState() {
    const s = await invoke<string>('shell_notify_state').catch(() => 'unknown');
    return s === 'granted' || s === 'denied' ? s : 'unknown';
  },

  // NOTIFY.md, round 9: Stay connected on Android.
  get stay() {
    return stayShell();
  },

  // PUSH.md: the phone's push switch, kept by the shell beside the pairing.
  async pushState() {
    return pushWord(await invoke<string>('shell_push_state').catch(() => 'none'));
  },
  async setPush(on: boolean) {
    return pushWord(await invoke<string>('shell_set_push', { on }).catch(() => 'none'));
  },
  // LIVE.md (round 23): live cards, kept by the shell beside the pairing (null on a computer).
  async liveCards() {
    return liveWord(await invoke<unknown>('shell_live_cards').catch(() => null));
  },
  async setLiveCards(p: LiveCardsPrefs) {
    return liveWord(await invoke<unknown>('shell_set_live_cards', { on: p.on, lock: p.lock }).catch(() => null));
  },

  onListDrop: (handle) => listenDrops(lists, handle),
  onFileDrop: (drop, over) => listenDrops(composers, { drop, over }),
  // PREVIEW.md: the forward runs in the shell (src-tauri/src/preview.rs).
  previewOpen(threadId: string) {
    return invoke<PreviewOpened>('preview_open', { thread: threadId });
  },
  previewClose(threadId: string) {
    void invoke('preview_close', { thread: threadId }).catch(() => {});
  },
  // Round 15, lane visuals: the shell's own origin for HTML cards (card.rs). Windows' and Android's webviews reach a
  // custom scheme as http://<scheme>.localhost; a Mac's, Linux's and iOS's by the scheme itself.
  cardOrigin() {
    return /Windows|Android/i.test(navigator.userAgent) ? 'http://lumen-card.localhost' : 'lumen-card://localhost';
  },
};
