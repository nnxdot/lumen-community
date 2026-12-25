// A thread's terminals as the screen sees them (PROTOCOL-2.md, "A terminal in a thread"): the list, which one is
// showing, and the one connection between the showing terminal and the engine. Loaded with the terminal's screens.
//
// Only the terminal on screen is attached, so a hidden pane, another tab or another thread costs nothing: its output
// stays in the engine, which keeps the last 256 KB and gives it back on the next attach. What is drawn is acknowledged
// as xterm.js finishes drawing it, at least every 256 KB, so a page that falls behind is sent nothing more until it
// catches up (the engine then sends the kept output as a reset).
import type { App } from '../state/app.svelte';
import type * as P from '../protocol/types';
import { EngineError } from '../protocol/types';
import { WT } from '../words-terminal';
import { ranHere } from '../projects/asked';

/** UTF-16 units in one terminal.write: at most 48 KB of UTF-8, under the engine's 64 KB. */
const WRITE_UNITS = 16 * 1024;

/** What draws a terminal: xterm.js, behind the few calls the state needs. */
export interface Screen {
  reset(): void;
  write(data: string, drawn: () => void): void;
}

const ACK_EVERY = 256 * 1024;

export class Terms {
  list = $state<P.Terminal[]>([]);
  active = $state<string | null>(null);
  /** Why there is no terminal to show, in words. */
  problem = $state<string | null>(null);
  loaded = $state(false);

  private off: () => void;
  private screen: Screen | null = null;
  /** The terminal attached now, and the output's offset up to which it was given. */
  private attached: { id: string; from: number } | null = null;
  private drawn = 0;
  private acked = 0;
  private gone = false;
  private size = { cols: 80, rows: 24 };

  constructor(
    private app: App,
    readonly threadId: string,
    /** The thread's last terminal was closed (here or on another device). */
    private onEmpty?: () => void,
  ) {
    this.off = app.engine.listen((f) => this.onEvent(f));
  }

  private call<M extends P.Method>(m: M, p: P.Params<M>) {
    return this.app.engine.call(m, p);
  }

  private onEvent(f: P.EventFrame) {
    if (f.event === 'terminal') {
      const t = f.data.terminal;
      if (t.threadId !== this.threadId) return;
      const i = this.list.findIndex((x) => x.id === t.id);
      if (i >= 0) this.list[i] = t;
      else this.list.push(t);
      // PROJECTS.md: the script the Run key started here shows as it starts.
      if (i < 0 && t.script && ranHere.thread === this.threadId && this.loaded) {
        ranHere.thread = '';
        void this.pick(t.id);
      }
    } else if (f.event === 'terminal.gone') {
      if (f.data.threadId !== this.threadId) return;
      this.list = this.list.filter((x) => x.id !== f.data.id);
      if (!this.list.length) {
        this.active = null;
        this.attached = null;
        this.onEmpty?.();
        return;
      }
      if (this.active === f.data.id) {
        this.active = this.list.at(-1)?.id ?? null;
        this.attached = null;
        void this.show();
      }
    } else if (f.event === 'terminal.output') {
      if (f.data.threadId !== this.threadId) return;
      // While an open or an attach is answered, output waits: the reply says where it begins.
      if (this.waiting) return void (this.waiting.length < 256 && this.waiting.push(f.data));
      this.draw(f.data);
    }
  }

  private waiting: P.Events['terminal.output'][] | null = null;

  private draw(o: P.Events['terminal.output']) {
    const a = this.attached;
    if (!a || o.terminalId !== a.id || !this.screen) return;
    if (o.reset) this.screen.reset();
    else if (o.offset <= a.from) return;
    const offset = o.offset;
    this.screen.write(o.data, () => this.wasDrawn(a.id, offset));
  }

  /** Runs a request that attaches, holding output back until its reply has set where output begins. */
  private async holding<T>(f: () => Promise<T>): Promise<T> {
    this.waiting = [];
    try {
      return await f();
    } finally {
      const held = this.waiting ?? [];
      this.waiting = null;
      for (const o of held) this.draw(o);
    }
  }

  private wasDrawn(id: string, offset: number) {
    if (this.attached?.id !== id) return;
    this.drawn = Math.max(this.drawn, offset);
    if (this.drawn - this.acked >= ACK_EVERY) {
      this.acked = this.drawn;
      void this.call('terminal.ack', { id, offset: this.drawn }).catch(() => {});
    }
  }

  /** The thread's terminals; a first one starts when there is none. */
  async load(cols: number, rows: number) {
    this.size = { cols, rows };
    try {
      const r = await this.call('terminal.list', { threadId: this.threadId });
      if (this.gone) return;
      // Events that came meanwhile already hold the newest; the reply fills in the rest.
      for (const t of r.terminals) if (!this.list.some((x) => x.id === t.id)) this.list.push(t);
      this.list.sort((a, b) => a.startedAt - b.startedAt);
      this.loaded = true;
      const keep = this.active && this.list.some((x) => x.id === this.active) ? this.active : null;
      // PROJECTS.md: the Run key's script, when the pane opened for it.
      const ran = ranHere.thread === this.threadId ? (this.list.find((x) => x.id === ranHere.id) ?? [...this.list].reverse().find((x) => x.script)) : undefined;
      if (ran) ranHere.thread = '';
      const live = [...this.list].reverse().find((t) => !t.exit);
      this.active = ran?.id ?? keep ?? live?.id ?? this.list.at(-1)?.id ?? null;
      if (!this.active) await this.newTerminal();
      else await this.show();
    } catch (e) {
      this.problem = WT.cannot;
      this.loaded = true;
      void e;
    }
  }

  /** The screen that draws the terminal on show: attached to the engine while it lives. */
  setScreen(s: Screen | null) {
    this.screen = s;
    if (!s) void this.detach();
  }

  async newTerminal() {
    try {
      await this.detach();
      await this.holding(async () => {
        const r = await this.call('terminal.open', { threadId: this.threadId, ...this.size });
        if (this.gone) return void this.call('terminal.detach', { id: r.terminal.id }).catch(() => {});
        if (!this.list.some((x) => x.id === r.terminal.id)) this.list.push(r.terminal);
        this.problem = null;
        // terminal.open attached this connection: its output begins at 0, all of it still to come.
        this.active = r.terminal.id;
        this.screen?.reset();
        this.attached = { id: r.terminal.id, from: 0 };
        this.drawn = this.acked = 0;
      });
    } catch (e) {
      const full = e instanceof EngineError && e.code === 'conflict';
      if (full) this.app.warn(WT.full);
      else if (this.list.length) this.app.warn(WT.cannot);
      else this.problem = WT.cannot;
      if (!this.attached) void this.show();
    }
  }

  async pick(id: string) {
    if (id === this.active) return;
    await this.detach();
    this.active = id;
    await this.show();
  }

  /** Attaches the active terminal and draws what it kept. */
  private async show() {
    const id = this.active;
    if (!id || !this.screen || this.attached?.id === id) return;
    try {
      await this.holding(async () => {
        const r = await this.call('terminal.attach', { id });
        if (this.active !== id || this.gone) return void this.call('terminal.detach', { id }).catch(() => {});
        this.screen?.reset();
        this.attached = { id, from: r.offset };
        this.drawn = this.acked = r.offset;
        if (r.data) this.screen?.write(r.data, () => {});
        const i = this.list.findIndex((x) => x.id === id);
        if (i >= 0) this.list[i] = r.terminal;
        // Its size is the last one any device gave it: give it this screen's.
        if (!r.terminal.exit && (r.terminal.cols !== this.size.cols || r.terminal.rows !== this.size.rows)) void this.resize(this.size.cols, this.size.rows, true);
      });
    } catch {
      this.list = this.list.filter((x) => x.id !== id);
      this.active = this.list.at(-1)?.id ?? null;
    }
  }

  private async detach() {
    const a = this.attached;
    this.attached = null;
    if (a) await this.call('terminal.detach', { id: a.id }).catch(() => {});
  }

  write(data: string) {
    const id = this.attached?.id;
    const t = this.current;
    if (!id || !t || t.exit) return;
    // A paste larger than one write goes in pieces, in order, never between the two halves of a character.
    for (let i = 0; i < data.length; ) {
      let j = Math.min(data.length, i + WRITE_UNITS);
      if (j < data.length && /[\ud800-\udbff]/.test(data[j - 1])) j--;
      const piece = data.slice(i, j);
      i = j;
      void this.call('terminal.write', { id, data: piece }).catch((e) => {
        if (e instanceof EngineError && e.code === 'conflict') this.app.warn(WT.notTaking);
      });
    }
  }

  async resize(cols: number, rows: number, force = false) {
    this.size = { cols, rows };
    const t = this.current;
    if (!t || t.exit || (!force && t.cols === cols && t.rows === rows)) return;
    await this.call('terminal.resize', { id: t.id, cols, rows }).catch(() => {});
  }

  async clear() {
    const t = this.current;
    if (t) await this.call('terminal.clear', { id: t.id }).catch(() => {});
  }

  async close(id = this.active) {
    if (!id) return;
    await this.call('terminal.close', { id }).catch(() => {});
  }

  get current() {
    return this.list.find((x) => x.id === this.active);
  }

  /** "zsh", "zsh 2": each terminal's name among the thread's. */
  name(t: P.Terminal) {
    if (t.script) return t.script;
    const same = this.list.filter((x) => x.shell === t.shell);
    return WT.tab(t.shell || WT.terminal, same.length > 1 ? same.indexOf(t) + 1 : 1);
  }

  destroy() {
    this.gone = true;
    this.off();
    void this.detach();
  }
}
