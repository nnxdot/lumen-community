// Round 27 (lane updates, Sam's 59: "I can't ignore the update for 24 hrs or like a day for example"; drawing
// r27-notes/3-foot-updates, approved): Not now in the updates pop-up puts every update it lists off, on this device:
// for an hour, until tomorrow at 9:00, for a week, or this build skipped. The rules, apart from any screen so they are
// tested alone; the device's own copy is in snooze.svelte.ts.
//
// What was put off is kept by each update's key and the version or build it goes to. The update key comes back when
// the time is up, or as soon as the list has an update that was not put off: a newer build or version of one that was,
// or another one. Skip keeps them off until then, with no time.
import type { UpdItem } from './rules';

export type SnoozeFor = 'hour' | 'tomorrow' | 'week' | 'skip';
export const SNOOZE_FOR: SnoozeFor[] = ['hour', 'tomorrow', 'week', 'skip'];

export interface Snooze {
  for: SnoozeFor;
  /** Unix ms; none for a skip (it lasts until something newer comes). */
  until?: number;
  /** When it was put off. */
  at: number;
  /** Each update put off: its key and what it went to. */
  seen: Record<string, string>;
  /** This computer's Lumen build that was offered, for "Skip build 18". */
  build?: number;
}

/** Tomorrow's morning: 9:00 on this device's clock. */
export const MORNING_HOUR = 9;

/** What an update goes to: a newer one is another update. */
export const sigOf = (i: Pick<UpdItem, 'to' | 'toBuild'>) => `${i.to ?? ''}|${i.toBuild ?? ''}`;

/** Until when, from `now`. */
export function untilOf(f: SnoozeFor, now: number): number | undefined {
  if (f === 'hour') return now + 3_600_000;
  if (f === 'week') return now + 7 * 86_400_000;
  if (f === 'skip') return undefined;
  const d = new Date(now);
  d.setDate(d.getDate() + 1);
  d.setHours(MORNING_HOUR, 0, 0, 0);
  return d.getTime();
}

/** Every update listed, put off as `f` from `now`. */
export function putOffAll(f: SnoozeFor, items: UpdItem[], now: number, build?: number): Snooze {
  const seen: Record<string, string> = {};
  for (const i of items) seen[i.key] = sigOf(i);
  const until = untilOf(f, now);
  return { for: f, at: now, seen, ...(until !== undefined ? { until } : {}), ...(build !== undefined ? { build } : {}) };
}

/** Whether `s` still holds at `now` for these updates: not over, and nothing listed that it did not put off. */
export function holds(s: Snooze | null | undefined, items: UpdItem[], now: number): s is Snooze {
  if (!s || !items.length) return false;
  if (s.until !== undefined && now >= s.until) return false;
  return items.every((i) => s.seen[i.key] === sigOf(i));
}

/** A kept copy read back: anything that is not a snooze is none. */
export function readSnooze(v: unknown): Snooze | null {
  if (!v || typeof v !== 'object') return null;
  const o = v as Record<string, unknown>;
  if (!SNOOZE_FOR.includes(o.for as SnoozeFor) || typeof o.at !== 'number' || !o.seen || typeof o.seen !== 'object') return null;
  if (o.until !== undefined && typeof o.until !== 'number') return null;
  if (o.for !== 'skip' && typeof o.until !== 'number') return null;
  const seen: Record<string, string> = {};
  for (const [k, x] of Object.entries(o.seen as Record<string, unknown>)) if (typeof x === 'string') seen[k] = x;
  return { for: o.for as SnoozeFor, at: o.at, seen, ...(typeof o.until === 'number' ? { until: o.until } : {}), ...(typeof o.build === 'number' ? { build: o.build } : {}) };
}
