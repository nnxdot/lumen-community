// One preview on screen (PREVIEW.md): opens the forward, holds the judge's verdict, follows the page inside the frame
// through the pane's script, and does back, forward, reload and a new address. Made when the pane or page is shown
// and destroyed when it hides: then the forward closes and the frame is gone, so a hidden pane loads nothing.
//
// Its tools (PANELS-29 to 32), all through the page's own script (lumen-client's preview.js): what the page logs, the
// element picker, a picture of the page, and a reload when the project's files change (`preview.watch`), left out for a
// page that has a WebSocket of its own open, which reloads itself. What a tool makes goes to the thread's message as an
// attachment, by the composer's own way in (`attach`).
import type { App } from '../state/app.svelte';
import type * as P from '../protocol/types';
import { closeForward, openForward } from './host';
import { attach } from '../state/work.svelte';
import { pv } from './pane.svelte';
import { WV } from '../words-preview';
import { answerAsks } from '../tools/preview-asks';
import { canBack, canForward, freshHistory, stepHistory } from './history';

export type PvState = 'opening' | 'none' | 'down' | 'refused' | 'ok' | 'cannot' | 'lost' | 'demo';
export interface LogLine {
  n: number;
  level: 'log' | 'warn' | 'error' | 'mark';
  text: string;
}
interface Picked {
  selector: string;
  text?: string;
  size?: string;
  html: string;
  styles?: string;
  rect: number[];
  view: number[];
}

/** Lines the console keeps, the oldest dropped first. */
const LOG_KEEP = 500;

/** An address as the pane writes it: the host and the page, without "http://", and no lone "/" (pA, p6). */
export function shortAddress(url: string | undefined | null): string {
  if (!url) return '';
  const t = url.replace(/^https?:\/\//i, '');
  return t.endsWith('/') && t.indexOf('/') === t.length - 1 ? t.slice(0, -1) : t;
}

export class PreviewCtl {
  state = $state<PvState>('opening');
  reason = $state<string | undefined>();
  /** What the frame loads. */
  src = $state<string | null>(null);
  /** The thread's address as the judge wrote it, and the page's own path inside the frame. */
  url = $state<string | undefined>();
  path = $state<string | null>(null);
  revision = $state(0);
  loaded = $state(false);
  /** A word under the address when a typed one was refused. */
  problem = $state<string | null>(null);
  /** What the page logged, newest last; how many of them are errors. */
  log = $state<LogLine[]>([]);
  errors = $state(0);
  /** The page has a WebSocket of its own open: it reloads itself, so a change in the files does not reload it. */
  live = $state(false);
  /** The element picker is on in the page. */
  picking = $state(false);
  /** A picture is being taken. */
  shooting = $state(false);
  /** Round 26 (item 38): where the page has been since it was opened, for Back and Forward (history.ts). */
  hist = $state(freshHistory());
  origin = '';
  frame: HTMLIFrameElement | null = null;
  /** The page's script has spoken: back, forward and reload go to it, and the tools can be used. */
  heard = $state(false);
  private opened = false;
  private gone = false;
  private n = 0;
  private lines = 0;
  private shots = new Map<string, (r: { blob: Blob | null; why: string }) => void>();
  private watching = false;
  private offEvents: (() => void) | null = null;
  /** TOOLS.md: the agent's own Preview tools, answered by this pane. */
  private offAsks: () => void;
  private onMessage = (e: MessageEvent) => {
    if (!this.frame || e.source !== this.frame.contentWindow || e.origin !== this.origin) return;
    const d = (e.data as { lumenPreview?: Record<string, unknown> } | null)?.lumenPreview;
    if (!d || typeof d !== 'object') return;
    if (typeof d.href === 'string') {
      this.heard = true;
      this.path = d.href.slice(0, 2048);
      this.hist = stepHistory(this.hist, this.path);
    }
    if (Array.isArray(d.console)) this.took(d.console.slice(0, 200));
    if (typeof d.live === 'boolean') this.live = d.live;
    if (typeof d.picking === 'boolean') this.picking = d.picking;
    if (d.picked && typeof d.picked === 'object') void this.picked(d.picked as Picked);
    if (d.shot && typeof d.shot === 'object') {
      const s = d.shot as { id?: unknown; blob?: unknown; why?: unknown };
      const done = this.shots.get(String(s.id));
      if (done) {
        this.shots.delete(String(s.id));
        done({ blob: s.blob instanceof Blob && s.blob.type === 'image/png' ? s.blob : null, why: typeof s.why === 'string' ? s.why.slice(0, 300) : '' });
      }
    }
  };

  constructor(
    private app: App,
    readonly id: string,
  ) {
    addEventListener('message', this.onMessage);
    this.offAsks = answerAsks(app, this);
  }

  /** The address field's text: the thread's address with the page's own path. */
  get shown(): string {
    if (!this.url) return '';
    if (!this.path) return this.url;
    const m = /^(https?:\/\/[^/]+)/.exec(this.url);
    return m ? m[1] + this.path : this.url;
  }
  /** The same without "http://" (pA). */
  get short(): string {
    return shortAddress(this.shown);
  }

  async open() {
    const n = ++this.n;
    this.loaded = false;
    this.heard = false;
    this.path = null;
    this.hist = freshHistory();
    this.live = false;
    this.picking = false;
    const s = this.app.shells.get(this.id);
    this.url = s?.preview?.url;
    if (this.state !== 'ok') this.state = 'opening';
    let o;
    try {
      o = await openForward(this.id, this.app.has('mock'));
    } catch (e) {
      if (n !== this.n || this.gone) return;
      this.state = 'lost';
      this.reason = (e as Error)?.message;
      return;
    }
    if (n !== this.n || this.gone) return;
    this.opened = true;
    if (o === null) {
      this.state = this.url ? 'cannot' : 'none';
      return;
    }
    if ('demo' in o) {
      const k = await this.app.engine.call('preview.check', { threadId: this.id }).catch(() => null);
      if (n !== this.n || this.gone) return;
      this.reason = k?.reason;
      this.state = !k || k.state === 'none' ? 'none' : k.state === 'ok' ? 'demo' : k.state;
      return;
    }
    this.origin = o.origin;
    this.url = o.check.url ?? this.url;
    this.reason = o.check.reason;
    this.state = o.check.state === 'ok' ? 'ok' : o.check.state === 'none' ? 'none' : o.check.state;
    const again = this.state === 'ok' && this.src === o.url;
    this.src = this.state === 'ok' ? o.url : null;
    // The same address opened again: the frame is told to load it again.
    if (again && this.frame) this.frame.src = o.url;
    this.watch();
  }

  /** The frame has loaded a page: its script is told who the pane is, and the console marks the load. */
  frameLoaded() {
    this.revision++;
    this.loaded = true;
    this.picking = false;
    if (this.lines) this.took([{ level: 'mark', text: WV.reloaded }]);
    this.frame?.contentWindow?.postMessage({ lumenPreview: 'hello' }, this.origin || '*');
  }

  /** The person's address: judged by the engine, then shown. null clears it. */
  async setAddress(text: string | null) {
    this.problem = null;
    try {
      await this.app.engine.call('preview.set', { threadId: this.id, url: text && text.trim() ? text.trim() : null });
    } catch (e) {
      this.problem = (e as Error)?.message || WV.setFailed;
      return false;
    }
    await this.open();
    return true;
  }

  private tell(what: unknown) {
    this.frame?.contentWindow?.postMessage({ lumenPreview: what }, this.origin || '*');
  }
  /** Somewhere to go back or forward to (round 26: the keys are dim when there is not). */
  get canBack() {
    return this.state === 'ok' && this.heard && canBack(this.hist);
  }
  get canForward() {
    return this.state === 'ok' && this.heard && canForward(this.hist);
  }
  /** What the address's dot says (round 26): the page answers, it is on its way, or it does not answer. */
  get dot(): 'ok' | 'wait' | 'bad' | null {
    if (this.state === 'demo' || (this.state === 'ok' && this.loaded)) return 'ok';
    if (this.state === 'ok' || (this.state === 'opening' && this.url)) return 'wait';
    if (this.state === 'down' || this.state === 'refused' || this.state === 'lost' || this.state === 'cannot') return 'bad';
    return null;
  }
  back() {
    if (this.heard) this.tell('back');
  }
  forward() {
    if (this.heard) this.tell('forward');
  }
  reload() {
    if (this.state !== 'ok') return void this.open();
    this.loaded = false;
    if (this.heard) this.tell('reload');
    else if (this.frame && this.src) this.frame.src = this.src;
  }

  /** The browser's own window: on the computer the page lives on, its own address; elsewhere the forward's. */
  browserUrl(): string | null {
    if (!this.url) return null;
    if (!this.app.client) return this.shown;
    if (this.origin) return this.origin + (this.path ?? new URL(this.url).pathname);
    return null;
  }

  // ---------- the console (PANELS-30) ----------
  private took(raw: unknown[]) {
    const add: LogLine[] = [];
    for (const x of raw) {
      const r = x as { level?: unknown; text?: unknown };
      const level = r.level === 'error' || r.level === 'warn' || r.level === 'mark' ? r.level : 'log';
      add.push({ n: ++this.lines, level, text: String(r.text ?? '').slice(0, 2000) });
      if (level === 'error') this.errors++;
    }
    const all = this.log.concat(add);
    if (all.length > LOG_KEEP) {
      const cut = all.splice(0, all.length - LOG_KEEP);
      this.errors -= cut.filter((l) => l.level === 'error').length;
    }
    this.log = all;
  }
  clearLog() {
    this.log = [];
    this.errors = 0;
  }
  /** The errors and warnings logged since the page last loaded, as lines for the agent. */
  errorLines(): string[] {
    let from = this.log.length;
    while (from > 0 && this.log[from - 1].level !== 'mark') from--;
    return this.log
      .slice(from)
      .filter((l) => l.level === 'error' || l.level === 'warn')
      .slice(-30)
      .map((l) => `[${l.level}] ${l.text}`);
  }
  /** Send Errors to Agent: the errors go into the thread's message as a file. */
  sendErrors() {
    const lines = this.errorLines();
    if (!lines.length) return false;
    const f = new File([WV.errorsNote(this.short, lines)], `${WV.errorsFile}.md`, { type: 'text/markdown' });
    if (!this.give([f])) return false;
    this.app.say(WV.errorsDone);
    return true;
  }

  // ---------- the element picker and pictures (PANELS-29, 31) ----------
  /** Whether the tools can be used now, and the words when they cannot. */
  get toolsWhy(): string | null {
    if (!this.app.has('attachments')) return WV.noAttach;
    if (this.state !== 'ok' || !this.heard) return WV.noPage;
    return null;
  }
  pick(on = !this.picking) {
    if (on && this.toolsWhy) return void this.app.warn(this.toolsWhy);
    this.tell(on ? 'pick' : 'unpick');
    this.picking = on;
    if (on) this.frame?.focus();
  }
  /** A picture of the page as it is drawn now, or of a part of it (CSS pixels of the page's own window). */
  picture(rect?: number[]): Promise<{ blob: Blob | null; why: string }> {
    const id = Math.random().toString(36).slice(2, 10);
    return new Promise((ok) => {
      // A page whose script went (it navigated away mid-picture) never answers: the wait ends after 20 s.
      const t = setTimeout(() => this.shots.delete(id) && ok({ blob: null, why: '' }), 20_000);
      this.shots.set(id, (r) => {
        clearTimeout(t);
        ok(r);
      });
      this.tell({ shoot: { id, ...(rect ? { rect } : {}) } });
    });
  }
  async shoot() {
    const why = this.toolsWhy;
    if (why) return void this.app.warn(why);
    if (this.shooting) return;
    this.shooting = true;
    const r = await this.picture();
    this.shooting = false;
    if (!r.blob) return void this.app.warn(WV.shotFailed(r.why));
    if (this.give([new File([r.blob], `${WV.shotFile}.png`, { type: 'image/png' })])) this.app.say(WV.shotDone);
  }
  private async picked(p: Picked) {
    this.picking = false;
    if (typeof p.selector !== 'string' || typeof p.html !== 'string') return;
    const note = WV.pickedNote(this.short, {
      selector: p.selector.slice(0, 300),
      text: typeof p.text === 'string' ? p.text : undefined,
      size: typeof p.size === 'string' ? p.size : undefined,
      html: p.html.slice(0, 1600),
      styles: typeof p.styles === 'string' ? p.styles.slice(0, 800) : undefined,
    });
    const files = [new File([note], `${WV.pickedFile}.md`, { type: 'text/markdown' })];
    const crop = cropFor(p.rect, p.view);
    if (crop) {
      this.shooting = true;
      const r = await this.picture(crop);
      this.shooting = false;
      if (r.blob) files.unshift(new File([r.blob], `${WV.pickedFile}.png`, { type: 'image/png' }));
    }
    if (this.give(files)) this.app.say(WV.pickedDone);
  }
  /** Into the thread's message, by the composer's own way in. */
  private give(files: File[]) {
    if (this.gone) return false;
    if (!this.app.has('attachments')) {
      this.app.warn(WV.noAttach);
      return false;
    }
    attach(this.app, this.id, files);
    return true;
  }

  // ---------- reload when the project's files change (PANELS-32) ----------
  /** Watches the thread's folder while the page is shown and the switch is on; stops otherwise. */
  watch() {
    const want = !this.gone && pv.auto && this.state === 'ok' && this.app.has('preview-watch');
    if (want === this.watching) return;
    this.watching = want;
    if (want) {
      this.offEvents ??= this.app.engine.listen((f) => {
        if (f.event === 'preview.changed' && f.data.threadId === this.id) this.changed();
      });
    }
    void this.app.engine.call('preview.watch', { threadId: this.id, on: want }).catch(() => {
      if (want) this.watching = false;
    });
  }
  private changed() {
    if (!pv.auto || this.state !== 'ok' || this.live || !this.loaded || this.picking || this.shooting) return;
    this.reload();
  }

  destroy() {
    this.gone = true;
    removeEventListener('message', this.onMessage);
    if (this.watching) void this.app.engine.call('preview.watch', { threadId: this.id, on: false }).catch(() => {});
    this.watching = false;
    this.offEvents?.();
    this.offAsks();
    for (const done of this.shots.values()) done({ blob: null, why: '' });
    this.shots.clear();
    if (this.opened) closeForward(this.id);
  }
}

/** The element with a little room round it, inside the page's window (as the current Lumen crops it). */
export function cropFor(rect: unknown, view: unknown): number[] | null {
  if (!Array.isArray(rect) || rect.length !== 4 || !Array.isArray(view) || view.length !== 2) return null;
  const [x, y, w, h] = rect.map(Number);
  const [vw, vh] = view.map(Number);
  if (![x, y, w, h, vw, vh].every(Number.isFinite)) return null;
  const m = 8;
  const l = Math.max(0, x - m),
    t = Math.max(0, y - m);
  const r = Math.min(vw, x + w + m),
    b = Math.min(vh, y + h + m);
  return r - l > 4 && b - t > 4 ? [l, t, r - l, b - t] : null;
}

export function noticedOf(s: P.ThreadShell | undefined): string[] {
  return (s?.preview?.noticed ?? []).filter((u) => u !== s?.preview?.url).slice(0, 4);
}
