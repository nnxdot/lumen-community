// Round 26, lane boat (Sam's 30): what the built-in add-on Boat sandboxes knows, for one engine: the state the engine
// sends whole (`addon.boat`, then the add-on's `addon.say` whenever it changes), read only while something on screen
// shows it. Every piece in boat/ draws nothing unless `shown`: the add-on on (and not off on this device), and the
// connection the owner's (a guest has none of it, ADDONS.md §1.6). Nothing here runs boat: the engine does, on the
// computer.
import type { App } from '../state/app.svelte';
import type { BoatSandbox, BoatState } from '../protocol/types-boat';
import { BOAT_ADDON_ID, BOAT_SAY_PART } from '../protocol/types-boat';
import { readBoat } from '../protocol/schema-boat';

export class BoatStore {
  s = $state.raw<BoatState | null>(null);
  /** This device's id as the engine named it in `addon.boat`'s reply (none on the computer itself). */
  device: string | null = null;
  private off: (() => void) | null = null;
  private users = 0;
  constructor(private app: App) {}

  /** Listens while a piece of it is on screen, and reads the state each time the connection is open: the bottom bar's
   *  key is there before the engine's hello, and a reconnect may bring a new engine. */
  hold(): () => void {
    if (this.users++ === 0) {
      const offEvents = this.app.engine.listen((f) => {
        const ev = f.event as string;
        if (ev === 'addons') this.readSoon();
        if (ev !== 'addon.say') return;
        const d = f.data as { addonId?: string; partId?: string; data?: unknown };
        if (d.addonId !== BOAT_ADDON_ID || d.partId !== BOAT_SAY_PART) return;
        const s = readBoat(d.data);
        if (s) this.s = s;
      });
      const offStatus = this.app.engine.onStatus((s) => s === 'open' && this.readSoon());
      this.off = () => {
        offEvents();
        offStatus();
        clearTimeout(this.again);
      };
      this.readSoon();
    }
    return () => {
      if (--this.users === 0) {
        this.off?.();
        this.off = null;
      }
    };
  }

  private again: ReturnType<typeof setTimeout> | undefined;
  /** Reads once the app's connection is open (its hello and sync done), looking again shortly until it is. */
  private readSoon() {
    clearTimeout(this.again);
    if (!this.users) return;
    if (this.app.status !== 'open') this.again = setTimeout(() => this.readSoon(), 400);
    else if (!this.app.guest) void this.read();
  }

  async read() {
    try {
      const s = readBoat(await this.app.engine.call('addon.boat', {}));
      if (s) {
        this.device = s.device ?? null;
        this.s = s;
      }
    } catch {
      // An engine before round 26, or one that refuses (a guest): nothing to show.
      this.s = null;
    }
  }

  /** The add-on shows here: on, not off on this device, the owner's connection. */
  get shown(): boolean {
    const s = this.s;
    return !!s && s.on && !this.app.guest && !(this.device && s.off?.includes(this.device));
  }

  /** A sandbox by its id or its name; one boat hasn't listed yet is drawn by the name the agent gave it. */
  sandbox(ref: string | undefined): BoatSandbox | undefined {
    if (!ref || !this.s) return undefined;
    return this.s.sandboxes.find((x) => x.id === ref || x.name === ref) ?? { id: ref, name: ref, state: 'init', running: false };
  }
  /** The sandbox a thread's agent is in now. */
  forThread(threadId: string | undefined) {
    return this.shown && threadId ? this.sandbox(this.s!.threads[threadId]) : undefined;
  }
  /** The sandbox a step ran inside. */
  stepIn(threadId: string, stepId: string) {
    return this.shown ? this.sandbox(this.s!.steps[threadId]?.[stepId]) : undefined;
  }
  /** The sandbox a step started or first opened (its card goes under it). */
  openedAt(threadId: string, stepId: string) {
    return this.shown ? this.sandbox(this.s!.opens[threadId]?.[stepId]) : undefined;
  }
  get running() {
    return this.shown ? this.s!.sandboxes.filter((x) => x.running) : [];
  }
  get stopped() {
    return this.shown ? this.s!.sandboxes.filter((x) => !x.running) : [];
  }

  async desktop(id: string) {
    await this.app.engine.call('addon.boat.desktop', { id });
  }
  activity(id: string, threadId: string) {
    return this.app.engine.call('addon.boat.activity', { id, threadId });
  }
  async stop(id: string) {
    await this.app.engine.call('addon.boat.stop', { id });
  }
}

const stores = new WeakMap<App, BoatStore>();
export function boatOf(app: App): BoatStore {
  let s = stores.get(app);
  if (!s) stores.set(app, (s = new BoatStore(app)));
  return s;
}
