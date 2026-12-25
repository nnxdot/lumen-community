// IMPORT.md (r14-import): what Settings → Import and its flow share for one engine: the sources it found, the import
// running or last ended (from `import.sources` and the `import` events), and the calls. One per app, made when the
// part first opens; it listens to the engine only while something on screen uses it.
import type { App } from '../state/app.svelte';
import type { ImportApp, ImportJob, ImportPlan, ImportSource } from '../protocol/types-import';

class ImportState {
  sources = $state.raw<ImportSource[]>([]);
  read = $state(false);
  failed = $state(false);
  job = $state.raw<ImportJob | null>(null);
  /** An import ended while this app watched: its result is shown. */
  said = $state(false);
  /** Round 23 settings (Import all): the sources still to import, one after another (the engine runs one at a time). */
  queue = $state.raw<ImportApp[]>([]);
  private looking: Promise<void> | null = null;
  private off: (() => void) | null = null;
  private users = 0;
  constructor(private app: App) {}

  /** Listens to the engine's `import` events while one part or flow is on screen. */
  hold(): () => void {
    if (this.users++ === 0) {
      this.off = this.app.engine.listen((f) => {
        if (f.event !== 'import') return;
        const j = (f.data as { job: ImportJob }).job;
        const ended = j.state === 'done' || j.state === 'stopped' || j.state === 'failed';
        const was = this.job;
        this.job = j;
        if (ended && (!was || was.id !== j.id || !was.endedAt)) {
          this.said = true;
          void this.look(true);
          // Import all: the next one, unless she stopped this one.
          if (j.state === 'stopped') this.queue = [];
          else this.next();
        }
      });
    }
    return () => {
      if (--this.users === 0) {
        this.off?.();
        this.off = null;
      }
    };
  }

  /** The sources as the engine finds them now (once at a time). */
  look(force = false): Promise<void> {
    if (this.looking && !force) return this.looking;
    let p: Promise<void> | null = null;
    p = (async () => {
      try {
        const r = await this.app.engine.call('import.sources', {});
        this.sources = r.sources;
        if (r.job && (!this.job || this.job.id !== r.job.id || r.job.done >= this.job.done)) this.job = r.job;
        this.failed = false;
      } catch {
        this.failed = !this.sources.length;
      } finally {
        this.read = true;
        if (this.looking === p) this.looking = null;
      }
    })();
    this.looking = p;
    return p;
  }

  plan(app: ImportApp): Promise<ImportPlan> {
    return this.app.engine.call('import.plan', { app });
  }

  async start(app: ImportApp): Promise<void> {
    try {
      const r = await this.app.engine.call('import.start', { app });
      this.job = r.job;
      this.said = false;
    } catch (e) {
      this.app.fail(e);
    }
  }

  /** Round 23 settings: Import all, each source with something new, one after another. */
  async all(apps: ImportApp[]): Promise<void> {
    if (!apps.length) return;
    this.queue = apps.slice(1);
    await this.start(apps[0]);
  }

  private next() {
    const [first, ...rest] = this.queue;
    this.queue = rest;
    if (first) void this.start(first);
  }

  async stop(): Promise<void> {
    this.queue = [];
    const j = this.job;
    if (!j) return;
    try {
      await this.app.engine.call('import.stop', { id: j.id });
    } catch (e) {
      this.app.fail(e);
    }
  }
}

const ALL = new WeakMap<App, ImportState>();

/** The app's import state; the caller holds it while it is on screen. */
export function importState(app: App): ImportState {
  let s = ALL.get(app);
  if (!s) ALL.set(app, (s = new ImportState(app)));
  $effect(() => s!.hold());
  return s;
}
