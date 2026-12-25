// Schedules (docs/SCHEDULES.md): what the app holds of them. In the first script only because the sidebar counts the
// ones that need a look; the screens, their words and their styles load when Schedules is first opened.
import type * as P from '../protocol/types';
import type { Engine } from '../engine/engine';

/** The place's name, in the sidebar and the phone's Machines page (the rest of the words load with the screens). */
export const SCHEDULES = 'Schedules';
/** A row's mark on a thread a schedule started, for a screen reader. */
export const FROM_SCHEDULE = 'Started by a schedule';

export class Scheds {
  /** null until the engine was asked. */
  list = $state.raw<P.Schedule[] | null>(null);
  paused = $state(false);
  /** The schedule chosen in the list (a computer's right side, a Fold's right page, a phone's page). */
  sel = $state<string | null>(null);
  /** The schedule being made (`{}`) or changed (`{ id }`). */
  edit = $state<{ id?: string } | null>(null);
  private asked = 0;
  constructor(private engine: () => Engine) {}
  /** The place opened: asked again, so it shows what is there now (a MockEngine makes its data set's then). */
  opened() {
    return this.load();
  }

  /** Asks the engine for every schedule (at each sync: events missed while away are not sent again). */
  async load() {
    const n = ++this.asked;
    try {
      const r = await this.engine().call('schedule.list', {});
      if (n !== this.asked) return;
      this.list = r.schedules;
      this.paused = r.paused;
    } catch {
      // An engine without them, or a connection that went: the next sync asks again.
    }
  }
  onEvent(f: P.EventFrame) {
    if (f.event === 'schedule') {
      const s = f.data.schedule;
      const l = this.list ?? [];
      const i = l.findIndex((x) => x.id === s.id);
      this.list = i < 0 ? [...l, s] : l.map((x, k) => (k === i ? s : x));
    } else if (f.event === 'schedule.gone') {
      this.list = (this.list ?? []).filter((x) => x.id !== f.data.id);
      if (this.sel === f.data.id) this.sel = null;
    } else if (f.event === 'schedules.paused') this.paused = f.data.paused;
  }
  /** Schedules worth the person's look: a run failed or was missed, or one switched itself off. */
  get looks() {
    return (this.list ?? []).filter((s) => !!s.look).length;
  }
  get(id: string | null | undefined) {
    return id ? (this.list ?? []).find((s) => s.id === id) : undefined;
  }
}
