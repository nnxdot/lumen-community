import type { App } from '../state/app.svelte';
import type { CrashRecord } from '../protocol/types';
import { invoke } from '../shell/invoke';
import { appCrashes, onCrash } from '../screens/settings/health-crash';
import { codeSite } from './site.js';
import { context, empty, phoneKind, type Context, type Row, type Selection } from './report';

const KEY = 'lumen.analytics.v1';
type Consent = { since: number; build: number; panic: { at: number; site: number } | null };
type Source = 'app' | 'engine' | 'shell';
type Local = { since: number; through: Record<Source, number>; last: Context; from: number; build: number };
type Action = 'thread' | 'sent' | 'sendError' | 'waiting' | 'preview' | 'suggestion';

function restore({ since, build }: Consent): Local {
  try {
    const saved: Local = JSON.parse(localStorage.getItem(KEY) ?? 'null');
    if (saved?.since === since && saved.through && saved.last && Number.isSafeInteger(saved.build)
        && [saved.from, saved.through.app, saved.through.engine, saved.through.shell].every(Number.isSafeInteger)) return saved;
  } catch { /* private storage unavailable */ }
  return { since, build, last: empty, from: 0, through: { app: since, engine: since, shell: since } };
}

// One instance per main window. The persistent state is the last categorised
// selection and crash cursors. Usage counters never go to disk.
export class DeviceAnalytics {
  enabled = $state(false);
  busy = $state(false);
  error = $state('');
  private consent: Consent | null = null;
  private local?: Local;
  private rows = new Map<string, Row>();
  private stop?: () => void;
  private disposed = false;

  constructor(private app: App) {}

  async load() {
    this.consent = await invoke<Consent>('analytics_consent');
    this.enabled = this.consent.since > 0;
  }

  async toggle() {
    if (this.busy || this.disposed) return;
    this.busy = true;
    this.error = '';
    const enable = !this.enabled;
    this.pause();
    try {
      this.consent = await invoke<Consent>('analytics_consent', { enabled: enable });
      this.enabled = this.consent.since > 0;
      if (this.enabled !== enable) throw new Error();
      try { localStorage.removeItem(KEY); } catch { /* old cursors are bound to the old consent */ }
    } catch {
      this.error = enable ? 'Could not turn on reporting.' : 'Reporting paused. Try again to save this choice before closing Lumen.';
    } finally {
      this.busy = false;
    }
  }

  // Called after a real engine snapshot. Never start for guest connections.
  start() {
    const consent = this.consent;
    if (!consent?.since || this.local || this.disposed || this.app.guest || this.busy || this.error) return;
    const local = this.local = restore(consent);
    const previous = { ...local };
    const started = Date.now();
    const scan = (source: Source, notes: Pick<CrashRecord, 'at' | 'id' | 'place'>[]) => {
      if (this.local !== local) return;
      const after = Math.max(consent.since, local.through[source] || 0);
      for (const note of notes) {
        if (!(note.at > after && note.at <= Date.now()) || typeof note.id !== 'string') continue;
        const kind = source !== 'app' ? source : note.id.startsWith('ui-') ? 'ui' : phoneKind(note.id);
        const past = note.at < started;
        const state = past ? previous : local;
        const selection = state.from && note.at >= state.from ? state.last : empty;
        this.add(kind, selection, source === 'shell' ? consent.panic!.site : codeSite(note.place), state.build);
        local.through[source] = Math.max(local.through[source] || 0, note.at);
      }
      this.save();
    };
    local.build = consent.build;
    local.from = 0;
    local.last = empty;
    this.add('session', empty);
    this.observe();
    const crashes = () => scan('app', appCrashes());
    crashes();
    if (consent.panic) scan('shell', [{ at: consent.panic.at, id: '' }]);
    if (!this.app.client && this.app.has('health')) {
      void this.app.engine.call('health.get', {}).then(result => scan('engine', result.crashes)).catch(() => {});
    }
    const unsubscribe = onCrash(() => { crashes(); this.flush(); });
    // Send recovered crashes promptly, even if the app crashes again during startup.
    const first = setTimeout(this.flush, 2500);
    const timer = setInterval(this.flush, 120_000);
    const hide = () => { if (document.hidden) this.flush(); };
    document.addEventListener('visibilitychange', hide);
    window.addEventListener('pagehide', this.flush);
    this.stop = () => {
      clearTimeout(first);
      clearInterval(timer);
      unsubscribe();
      document.removeEventListener('visibilitychange', hide);
      window.removeEventListener('pagehide', this.flush);
    };
  }

  private save() {
    try { localStorage.setItem(KEY, JSON.stringify(this.local)); } catch { /* best effort */ }
  }

  private selection(thread?: Selection | null) {
    return context(thread, thread ? this.app.agent(thread.agentId) : undefined);
  }

  observe() {
    const local = this.local;
    if (!local) return;
    const app = this.app;
    const next = this.selection(app.newOpen ? app.newThread : app.sel ? app.shells.get(app.sel) : null);
    if (local.from && JSON.stringify(local.last) === JSON.stringify(next)) return;
    local.last = next;
    local.from = Date.now();
    this.save();
  }

  // Capture the context when a send starts, even if its thread changes before it completes.
  action(thread?: Selection | null) {
    const local = this.local;
    if (!local) return;
    const selection = this.selection(thread);
    return (kind: Action) => { if (this.local === local) this.add(kind, selection); };
  }

  private add(kind: string, selection: Context, site = 0, build = this.consent!.build) {
    const { agent, provider, model, access } = selection;
    const row = { kind, agent, provider, model, access, site, build, count: 1 };
    const key = JSON.stringify(row);
    const seen = this.rows.get(key);
    if (seen) seen.count = Math.min(100, seen.count + 1);
    else if (this.rows.size < 32) this.rows.set(key, row);
  }

  private flush = () => {
    if (!this.local || !this.rows.size || this.app.guest) return;
    const rows = [...this.rows.values()];
    this.rows.clear();
    void invoke('analytics_send', { consent: this.local.since, rows }).catch(() => {});
  };

  pause() {
    this.stop?.();
    this.stop = undefined;
    this.local = undefined;
    this.rows.clear();
  }

  dispose() {
    this.disposed = true;
    this.pause();
  }
}
