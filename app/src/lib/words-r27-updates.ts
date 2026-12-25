// Round 27, lane updates: the words of Not now (Sam's 59), the update key's foot (58, 63) and the Mac's update (67).
import { n0 } from './words';
import type { SnoozeFor } from './agents-there/snooze';

const clock = (t: number) => {
  const d = new Date(t);
  return `${d.getHours()}:${String(d.getMinutes()).padStart(2, '0')}`;
};
const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const sameDay = (a: number, b: number) => new Date(a).toDateString() === new Date(b).toDateString();

/** "21:40", "tomorrow, 9:00", "Monday 14 December, 9:00". */
export function whenWords(t: number, now: number): string {
  if (sameDay(t, now)) return clock(t);
  if (sameDay(t, now + 86_400_000)) return `tomorrow, ${clock(t)}`;
  const d = new Date(t);
  return `${DAYS[d.getDay()]} ${d.getDate()} ${MONTHS[d.getMonth()]}, ${clock(t)}`;
}

export const WR27U = {
  notNow: 'Not now',
  notNowTip: 'Put these updates off on this device',
  choice: {
    hour: 'For an hour',
    tomorrow: 'Until tomorrow',
    week: 'For a week',
    skip: 'Skip',
  } satisfies Record<SnoozeFor, string>,
  skipBuild: (b: number) => `Skip build ${n0(b)}`,
  skipThese: 'Skip these updates',
  build: (b: number) => `build ${n0(b)}`,
  /** The time a choice ends, beside it in the menu. */
  ends: (t: number) => clock(t),
  /** Said once a choice is made, and the head of Settings' card while they wait. */
  waitUntil: (until: number, now: number) => `Updates wait until ${whenWords(until, now)}`,
  skipped: (build?: number) => (build ? `Build ${n0(build)} is skipped` : 'These updates are skipped'),
  /** "Lumen build 18 and Claude Code 2.2.0 are ready." */
  ready: (names: string[], more: number) => {
    const all = more > 0 ? [...names, `${n0(more)} more`] : names;
    const list = all.length <= 1 ? (all[0] ?? '') : `${all.slice(0, -1).join(', ')} and ${all[all.length - 1]}`;
    return all.length === 1 && more === 0 ? `${list} is ready.` : `${list} are ready.`;
  },
  skipLine: 'The update key comes back when a newer one is out.',
  resume: 'Resume',
  resumeTip: 'Show the update key again now',
  /** Boat's count beside its mark in the foot. */
  boatCount: (n: number) => (n > 99 ? '99+' : n0(n)),
};
