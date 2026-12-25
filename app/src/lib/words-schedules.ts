// The words of schedules (docs/SCHEDULES.md): a schedule's time in words, its runs, its dialog. Loaded with the
// Schedules screens, so a computer's first script does not carry them. The same rules as words.ts: plain words,
// sentence case, whole sentences, no dashes or brackets as punctuation, straight quotes, no emoji.
import type * as P from './protocol/types';
import { plural } from './words';

const hm = (t: number) => new Date(t).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
const DAY_NAMES = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
const DAY_SHORT = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
const pad = (n: number) => String(n).padStart(2, '0');
const list = (xs: string[]) => (xs.length < 2 ? xs.join('') : `${xs.slice(0, -1).join(', ')} and ${xs.at(-1)}`);
const nth = (n: number) => `${n}${n % 10 === 1 && n !== 11 ? 'st' : n % 10 === 2 && n !== 12 ? 'nd' : n % 10 === 3 && n !== 13 ? 'rd' : 'th'}`;

/** "today, 09:00", "tomorrow, 09:00", "Mon 30 Nov, 09:00". */
export function dayTime(t: number, now = Date.now()): string {
  const a = new Date(t),
    b = new Date(now);
  let d: string;
  if (a.toDateString() === b.toDateString()) d = 'today';
  else {
    b.setDate(b.getDate() + 1);
    d = a.toDateString() === b.toDateString() ? 'tomorrow' : a.toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', month: 'short' });
  }
  return `${d}, ${hm(t)}`;
}

/** The days of a weekly time: "every day", "every weekday", "on weekends", "every Monday", "on Mon, Wed and Fri". */
export function daysWords(days: number[] | undefined): string {
  const d = [...new Set(days ?? [])].sort();
  if (!d.length || d.length === 7) return 'Every day';
  if (d.join() === '1,2,3,4,5') return 'Every weekday';
  if (d.join() === '0,6') return 'On weekends';
  if (d.length === 1) return `Every ${DAY_NAMES[d[0]]}`;
  return `On ${list(d.map((x) => DAY_SHORT[x]))}`;
}

/** The days of a time inside a sentence: "on weekdays", "on weekends", "on Mondays", "on Mon, Wed and Fri". */
function onDays(days: number[]): string {
  const d = [...new Set(days)].sort();
  if (!d.length || d.length === 7) return 'every day';
  if (d.join() === '1,2,3,4,5') return 'on weekdays';
  if (d.join() === '0,6') return 'on weekends';
  if (d.length === 1) return `on ${DAY_NAMES[d[0]]}s`;
  return `on ${list(d.map((x) => DAY_SHORT[x]))}`;
}

/** A schedule's time in words: "Every weekday at 09:00", "Every 6 hours", "Once, Mon 30 Nov, 09:00". */
export function whenWords(w: P.ScheduleWhen, now = Date.now()): string {
  switch (w.kind) {
    case 'once':
      return `Once, ${dayTime(w.at, now)}`;
    case 'daily':
      return `${daysWords(w.days)} at ${w.time}`;
    case 'hours':
      return w.every === 1 ? 'Every hour' : `Every ${w.every} hours`;
    case 'cron':
      return cronWords(w.line) ?? `At the times of "${w.line}"`;
    // CHANNELS.md
    case 'hook':
      return 'When its webhook is called';
    case 'ci':
      return 'When CI fails';
  }
}

/** One cron field's values, or null for one that does not read (the engine says why). */
function values(f: string, lo: number, hi: number, names: string[] = []): number[] | null {
  const out = new Set<number>();
  const num = (x: string) => {
    const i = names.indexOf(x.toLowerCase());
    if (i >= 0) return lo + i;
    const n = /^\d+$/.test(x) ? Number(x) : NaN;
    return n >= lo && n <= hi ? n : NaN;
  };
  for (const item of f.split(',')) {
    const [range, st] = item.split('/');
    const step = st === undefined ? 1 : Number(st);
    if (!(step >= 1)) return null;
    let a: number, b: number;
    if (range === '*') [a, b] = [lo, hi];
    else if (range.includes('-')) [a, b] = range.split('-').map(num) as [number, number];
    else {
      a = num(range);
      b = step > 1 ? hi : a;
    }
    if (!Number.isFinite(a) || !Number.isFinite(b) || a > b) return null;
    for (let v = a; v <= b; v += step) out.add(v);
  }
  return [...out].sort((x, y) => x - y);
}
const stepOf = (f: string) => /^\*\/(\d+)$/.exec(f)?.[1];

/** A cron line in words where it has a plain shape; null otherwise (the dialog then shows the next times). */
export function cronWords(line: string): string | null {
  const f = line.trim().split(/\s+/);
  if (f.length !== 5) return null;
  const [mi, ho, dom, mo, dw] = f;
  const mins = values(mi, 0, 59);
  const hours = values(ho, 0, 23);
  const doms = values(dom, 1, 31);
  const months = values(mo, 1, 12, ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec']);
  const dows = values(dw, 0, 7, ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat']);
  if (!mins || !hours || !doms || !months || !dows) return null;
  const days = [...new Set(dows.map((d) => d % 7))].sort();
  const anyDay = dom === '*' && mo === '*';
  const dayPart = dw === '*' ? '' : `, ${onDays(days)}`;
  // Every minute, every n minutes (within some hours or not).
  if (mi === '*' && ho === '*' && anyDay && dw === '*') return 'Every minute';
  const ms = stepOf(mi);
  if (ms && ho === '*' && anyDay) return `Every ${ms} minutes${dayPart}`;
  if (ms && hours.length && anyDay && /^\d+-\d+$/.test(ho)) return `Every ${ms} minutes from ${pad(hours[0])}:00 to ${pad(hours.at(-1)!)}:59${dayPart}`;
  if (mins.length !== 1) return null;
  const m = mins[0];
  // Every hour, every n hours.
  const past = m === 0 ? 'on the hour' : `at ${plural(m, 'minute', 'minutes')} past`;
  const hs = ho === '*' ? '1' : stepOf(ho);
  if (hs && anyDay) return `${hs === '1' ? 'Every hour' : `Every ${hs} hours`} ${past}${dayPart}`;
  if (hours.length > 4) return null;
  const at = list(hours.map((h) => `${pad(h)}:${pad(m)}`));
  if (anyDay) return `${dw === '*' ? 'Every day' : daysWords(days)} at ${at}`;
  // A day of the month.
  if (dw === '*' && doms.length === 1 && dom !== '*') {
    const inMonths = mo === '*' ? 'every month' : list(months.map((x) => MONTHS[x - 1]));
    return `On the ${nth(doms[0])} of ${inMonths} at ${at}`;
  }
  return null;
}

/** How a run ended, in a few words. */
export function runWords(r: P.ScheduleRun): string {
  const n = r.count && r.count > 1 ? `, ${r.count} times` : '';
  switch (r.state) {
    case 'working':
      return 'Working';
    case 'done':
      return 'Done';
    case 'stopped':
      return r.why === 'restarted' ? 'Stopped when Lumen restarted' : 'Stopped';
    case 'failed':
      return r.why === 'cantStart' ? 'Could not start' : 'Failed';
    case 'skipped':
      return r.why === 'dayCap' ? `Skipped: enough runs today${n}` : `Skipped: the last run was still working${n}`;
    case 'missed':
      return `Missed: the computer was asleep or off${n}`;
  }
}
export const RUN_TONE: Record<P.ScheduleRunState, 'ok' | 'bad' | 'warn' | 'plain' | 'live'> = {
  working: 'live',
  done: 'ok',
  failed: 'bad',
  stopped: 'plain',
  skipped: 'warn',
  missed: 'warn',
};

export const WS = {
  title: 'Schedules',
  newSchedule: 'New schedule',
  editSchedule: 'Change schedule',
  empty: ['No schedules yet', 'A schedule starts an agent for you at the times you choose: every weekday at 09:00, every six hours, or once tomorrow. Each run is a thread of its own, in the lists like any other.'],
  pick: 'Choose a schedule to see its runs.',
  pausedAll: 'Every schedule is paused. Nothing runs until you resume them.',
  pauseAll: 'Pause all',
  resumeAll: 'Resume all',
  runNow: 'Run now',
  edit: 'Change',
  remove: 'Remove',
  removeTitle: (name: string) => `Remove "${name}"?`,
  removeText: 'Its threads stay in the lists. This cannot be undone.',
  on: 'On',
  off: 'Off',
  switchOn: (name: string) => `${name}: on`,
  next: (t: string) => `Next ${t}`,
  noNext: 'No next run',
  paused: 'Paused',
  last: 'Last run',
  never: 'Not run yet',
  runs: 'Runs',
  noRuns: 'No runs yet. Run now starts one.',
  openThread: 'Open its thread',
  started: 'Started',
  offWhy: {
    person: 'Switched off',
    failures: 'Switched itself off after three failed runs in a row. Change what failed, then switch it on.',
    done: 'Its time has passed',
  } as Record<'person' | 'failures' | 'done', string>,
  look: { failed: 'Its last run failed', paused: 'Switched itself off', missed: 'A run was missed' } as Record<'failed' | 'paused' | 'missed', string>,
  fromSchedule: (name: string) => `Started by the schedule "${name}"`,
  // the dialog
  name: 'Name',
  namePh: 'Nightly build',
  prompt: 'What it should do',
  promptPh: 'Check the nightly build and fix what failed',
  promptHint: 'Type @ for a file of the project, / for a saved prompt.',
  when: 'When',
  kinds: { daily: 'Days', hours: 'Every few hours', once: 'Once', cron: 'Cron' } as Record<P.ScheduleWhen['kind'], string>,
  at: 'At',
  days: 'On',
  everyHours: 'Every',
  hours: (n: number) => plural(n, 'hour', 'hours'),
  startingAt: 'Starting',
  onceAt: 'On',
  cronLine: 'Five fields: minute, hour, day of the month, month, day of the week',
  cronPh: '0 9 * * 1-5',
  nextTimes: 'Next runs',
  thread: 'Each run',
  threadNew: 'A new thread',
  threadNewHint: 'Titled with the name and the day',
  threadKeep: 'One thread',
  threadKeepHint: 'Every run continues the same thread',
  overlap: 'If the last run is still working',
  overlapSkip: 'Skip this one',
  overlapQueue: 'Run it after',
  catchUp: 'If the computer was asleep or off',
  catchUpOpts: [
    [0, 'Skip the run'],
    [60, 'Run within an hour'],
    [180, 'Within 3 hours'],
    [720, 'Within 12 hours'],
  ] as [number, string][],
  catchUpHint: 'A run missed by more than that is skipped and said so. Missed runs never pile up. At most one runs when the computer wakes.',
  dayMost: 'At most',
  perDay: 'runs a day',
  clockNote: "Times are by this computer's clock. On the night the clock goes forward, a time it skips runs after the jump. On the night it goes back, a time it repeats runs once.",
  asks: 'This waits for you when it wants to run a command. At this level the agent asks first, and its request comes to your Inbox.',
  create: 'Make schedule',
  save: 'Save',
  advanced: 'More',
  willRun: (words: string) => `Runs ${words.charAt(0).toLowerCase()}${words.slice(1)}.`,
  badWhen: 'Not a time Lumen can run it',
  limits: (n: number, most: number) => `${n} of ${most} schedules`,
  made: (name: string) => `"${name}" made`,
  removed: (name: string) => `"${name}" removed`,
  startedNow: (name: string) => `"${name}" started`,
  back: 'Back',
  effort: 'Effort',
  effortName: (e: string) => e.charAt(0).toUpperCase() + e.slice(1),
  worktreeWord: 'A worktree each run',
  worktreeEach: 'Each run works in a worktree and branch of its own',
  dayShort: DAY_SHORT,
  weekdays: 'Weekdays',
  everyDay: 'Every day',
  schedulesOn: (n: number) => plural(n, 'schedule', 'schedules'),
};
