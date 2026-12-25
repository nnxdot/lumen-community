// Round 23 settings (polish 19): a project's activity from the threads the app already has, no call to the engine:
// how many of its threads work right now, and a small line of its last two weeks (each day, the threads of it that
// were started or last moved that day).
import type { ThreadShell } from '../../protocol/types';

export const DAYS = 14;
const DAY = 86_400_000;

/** Its threads working now (a reply running; not one waiting on her). */
export function workingIn(projectId: string, shells: Iterable<ThreadShell>): number {
  let n = 0;
  for (const s of shells) if (s.projectId === projectId && s.run === 'working' && !s.archived) n++;
  return n;
}

/** The last fourteen days, oldest first, today last: each day's count of its threads started or moved that day (a
 *  thread counts once a day). Days are the device's own (midnight to midnight). */
export function lastTwoWeeks(projectId: string, shells: Iterable<ThreadShell>, now: number): number[] {
  const today = new Date(now);
  today.setHours(0, 0, 0, 0);
  const start = today.getTime() - (DAYS - 1) * DAY;
  const out = new Array<number>(DAYS).fill(0);
  const dayOf = (t: number) => {
    if (!(t >= start) || t > now + DAY) return -1;
    const d = new Date(t);
    d.setHours(0, 0, 0, 0);
    return Math.round((d.getTime() - start) / DAY);
  };
  for (const s of shells) {
    if (s.projectId !== projectId) continue;
    const a = dayOf(s.createdAt);
    const b = dayOf(s.updatedAt);
    if (a >= 0 && a < DAYS) out[a]++;
    if (b >= 0 && b < DAYS && b !== a) out[b]++;
  }
  return out;
}

/** The line's points in a box `w` by `h` with `pad` above and below: a flat line along the bottom for none. */
export function sparkPoints(days: number[], w: number, h: number, pad = 2): string {
  const top = Math.max(1, ...days);
  const step = days.length > 1 ? w / (days.length - 1) : 0;
  return days.map((n, i) => `${+(i * step).toFixed(1)},${+(h - pad - (n / top) * (h - 2 * pad)).toFixed(1)}`).join(' ');
}
