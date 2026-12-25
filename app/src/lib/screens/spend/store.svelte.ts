// Spend and budgets (PROTOCOL-2.md, round 9 lane spend): what the app holds of them. In the first script only for the
// `spend` event: a budget that passes 80% or its limit is said wherever the person is. The report and a thread's own
// figures are asked for when a screen shows them, and again when the engine says something was counted. Refresh while the report is visible for outside activity.
import type * as P from '../../protocol/types';
import type { Engine } from '../../engine/engine';

/** The place's name, in the sidebar and the phone's Machines page (the rest of the words load with the screens). */
export const SPENDING = 'Spending';
/** The thread menu's entry for its usage page. */
export const THREAD_USAGE = 'Usage of this thread';

export class Spend {
  /** This month, once a screen asked; null before. */
  report = $state.raw<P.SpendReport | null>(null);
  failed = $state(false);
  /** Each thread's own figures, once asked for (its usage page, the line over its message box). */
  readonly threads = new Map<string, P.ThreadSpend>();
  /** Bumped when what was counted changes, so what shows a figure asks again. */
  rev = $state(0);
  /** Screens showing the report (the Spending page, Settings' part): it is asked for again when something changes. */
  watching = 0;
  /** The budget being set: all agents (`{}`), a project's (`{ projectId }`), or which project (`{ pick: true }`). */
  edit = $state<{ projectId?: string; pick?: boolean } | null>(null);
  /** The thread whose usage page is open (PANELS-38), from its menu or the message box's gauge. */
  usageOf = $state<string | null>(null);
  private asked = 0;
  constructor(
    private engine: () => Engine,
    private say: (text: string) => void,
    private project: (id: string) => string | undefined,
  ) {}

  private refresh?: ReturnType<typeof setInterval>;
  watch() {
    if (++this.watching === 1) {
      void this.load();
      this.refresh = setInterval(() => {
        if (!document.hidden) void this.load();
      }, 60_000);
    }
    return () => {
      if (--this.watching === 0) clearInterval(this.refresh);
    };
  }
  async load() {
    const n = ++this.asked;
    try {
      const r = await this.engine().call('spend.get', {});
      if (n !== this.asked) return;
      this.report = r;
      this.failed = false;
    } catch {
      if (n === this.asked && !this.report) this.failed = true;
    }
  }
  async thread(id: string): Promise<P.ThreadSpend | undefined> {
    try {
      const t = await this.engine().call('spend.thread', { threadId: id });
      this.threads.set(id, t);
      return t;
    } catch {
      return this.threads.get(id);
    }
  }
  /** A budget in dollars, or (r11-more) in tokens when `tokens` is given; 0 takes it off. */
  async setBudget(projectId: string | undefined, usd: number, tokens?: number) {
    const r = await this.engine().call('spend.budget', { ...(projectId ? { projectId } : {}), usd, ...(tokens !== undefined ? { unit: 'tokens' as const, tokens } : {}) });
    if (this.report) this.report = { ...this.report, budgets: r.budgets };
    return r.budgets;
  }
  /** r29-spending (Sam's 132): counts the agents' use outside Lumen, or leaves it out (Settings → Spending). */
  async setOutside(on: boolean) {
    const r = this.report;
    if (r?.outside) this.report = { ...r, outside: { ...r.outside, on } };
    try {
      await this.engine().call('spend.outside', { on });
    } finally {
      void this.load();
    }
  }
  onEvent(d: P.SpendEvent) {
    // Its words load when one comes (crossed.ts), not with the first script.
    const c = d.crossed;
    if (c) void import('./crossed').then((m) => this.say(m.crossedWords(c, c.projectId ? this.project(c.projectId) : undefined)));
    if (d.threadId) this.threads.delete(d.threadId);
    this.rev++;
    if (this.watching > 0) void this.load();
  }
  /** After a sync: what is held may be old. */
  resynced() {
    this.threads.clear();
    this.rev++;
    if (this.watching > 0) void this.load();
  }
}
