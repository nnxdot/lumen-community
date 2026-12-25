// Settings, Health in round 23 (lane health): what the four pills say (polish 14), the backups' last 14 days (15) and
// the crash records grouped by cause (16), from what Health already reads (`health.get`) and this app's own records.
// Nothing here calls the engine or keeps anything; Health.svelte draws it.
import type { BackupInfo, CrashRecord, DidEntry, HealthRun } from '../../protocol/types';
import { CRASH_SAYS, WR } from './words-r23s-health';

export type Tone = 'g' | 'a' | 'r';
export interface Pill {
  id: 'check' | 'fixed' | 'backups' | 'crashes';
  tone: Tone;
  text: string;
  icon: string;
}
/** A crash record as Health lists it: the engine's, or this app's (`app`), which may carry its stack. */
export type Crash = CrashRecord & { app?: boolean; stack?: string[] };

const H = 3_600_000;
const D = 24 * H;
const WEEK = 7 * D;

const startOfDay = (at: number) => {
  const d = new Date(at);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
};
/** Whole days between two moments, by the calendar here (today 0, yesterday 1). */
export const daysAgo = (at: number, now: number) => Math.round((startOfDay(now) - startOfDay(at)) / D);

/** The check: never looked is amber; something wrong red; something to look at amber; all well green. */
export function checkPill(run: HealthRun | null | undefined, ago: (at: number) => string, lastLook?: number): Pill {
  // The engine keeps when it last looked, not what it found, across a restart: the time alone, and what it couldn't fix
  // is in the fixed pill.
  if (!run) return lastLook ? { id: 'check', tone: 'g', text: WR.checkedAgo(ago(lastLook)), icon: 'circle-check' } : { id: 'check', tone: 'a', text: WR.notChecked, icon: 's9h-pulse' };
  const fail = run.checks.filter((c) => c.level === 'fail').length;
  const look = run.checks.filter((c) => c.level === 'warn' || c.level === 'couldnt').length;
  if (fail) return { id: 'check', tone: 'r', text: WR.wrong(fail + look), icon: 'circle-x' };
  if (look) return { id: 'check', tone: 'a', text: WR.toLook(look), icon: 's9h-alert' };
  return { id: 'check', tone: 'g', text: WR.checkedAgo(ago(run.at)), icon: 'circle-check' };
}

/** What Repair by itself did this week (what the engine recovered is not a repair and is left out). */
export function fixedPill(did: DidEntry[], selfRepair: boolean, now: number): Pill {
  const week = did.filter((d) => d.check !== 'recovered' && now - d.at <= WEEK);
  const left = week.filter((d) => d.outcome === 'couldnt').length;
  const done = week.filter((d) => d.outcome === 'done').length;
  if (left) return { id: 'fixed', tone: 'a', text: WR.notFixed(left), icon: 's9h-wrench' };
  if (!selfRepair) return { id: 'fixed', tone: 'a', text: WR.selfOff, icon: 's9h-wrench' };
  return { id: 'fixed', tone: 'g', text: done ? WR.fixedWeek(done) : WR.nothingToFix, icon: 's9h-wrench' };
}

/** The newest backup: within a day and a half green, within eight days amber, older or none red. */
export function backupPill(bks: BackupInfo[], now: number): Pill {
  const newest = bks.reduce<BackupInfo | null>((a, b) => (!a || b.at > a.at ? b : a), null);
  if (!newest) return { id: 'backups', tone: 'r', text: WR.noBackup, icon: 'archive' };
  const age = now - newest.at;
  const days = daysAgo(newest.at, now);
  const text = days <= 0 ? WR.backedToday : days === 1 ? WR.backedYesterday : WR.backedDays(days);
  return { id: 'backups', tone: age <= 36 * H ? 'g' : age <= 8 * D ? 'a' : 'r', text, icon: 'archive' };
}

/** Crashes, only when there are records: one in the last day red, in the week amber, older ones green. */
export function crashPill(crashes: Crash[], now: number): Pill | null {
  if (!crashes.length) return null;
  const week = crashes.filter((c) => now - c.at <= WEEK);
  if (!week.length) return { id: 'crashes', tone: 'g', text: WR.noCrashWeek, icon: 'circle-x' };
  return { id: 'crashes', tone: week.some((c) => now - c.at <= D) ? 'r' : 'a', text: WR.crashesWeek(week.length), icon: 'circle-x' };
}

// ---------- the backups' last 14 days (15) ----------

export interface BackupDay {
  /** The day's first moment, here. */
  at: number;
  /** The day of the month. */
  label: string;
  /** The day's largest backup, which its bar stands for. */
  b?: BackupInfo;
  /** One of the day's backups was made by hand. */
  hand: boolean;
  /** No backup, on a day older than the week the daily ones are kept: one may have been made and not kept. */
  thinned: boolean;
  today: boolean;
  /** The bar's height in pixels, 6 to 24, by the backup's size against the others shown. */
  h: number;
}

/** The daily backups are kept a week (the engine's `prune`): a day past that with none may have had one. */
const DAILY_KEPT = 7;

export function backupDays(bks: BackupInfo[], now: number, count = 14): BackupDay[] {
  const today = startOfDay(now);
  const days: BackupDay[] = [];
  for (let i = count - 1; i >= 0; i--) {
    const d = new Date(today);
    d.setDate(d.getDate() - i);
    const at = d.getTime();
    const next = new Date(at);
    next.setDate(next.getDate() + 1);
    const those = bks.filter((b) => b.at >= at && b.at < next.getTime());
    const b = those.reduce<BackupInfo | undefined>((a, x) => (!a || x.bytes > a.bytes ? x : a), undefined);
    days.push({ at, label: String(d.getDate()), b, hand: those.some((x) => x.why === 'hand'), thinned: !b && i >= DAILY_KEPT, today: i === 0, h: 0 });
  }
  const sizes = days.filter((x) => x.b).map((x) => x.b!.bytes);
  const lo = Math.min(...sizes);
  const hi = Math.max(...sizes);
  for (const x of days) if (x.b) x.h = hi > lo ? Math.round(6 + ((x.b.bytes - lo) / (hi - lo)) * 18) : 18;
  return days;
}

// ---------- crash records grouped by cause (16) ----------

export interface CrashGroup {
  key: string;
  app: boolean;
  /** What happened, in words. */
  says: string;
  /** The error's own words, as recorded. */
  words: string;
  place?: string;
  stack?: string[];
  /** Every time it happened, newest first. */
  times: number[];
  versions: string[];
}

/** The error's own words in Lumen's plain words, or its own with a capital when Lumen doesn't know it. */
export function crashSays(words: string, app: boolean, place?: string): string {
  const hay = `${words} ${place ?? ''}`;
  const hit = CRASH_SAYS.find(([re]) => re.test(hay));
  if (hit) return app ? hit[2] : hit[1];
  const w = words.trim().replace(/\.$/, '');
  return w ? w[0].toUpperCase() + w.slice(1) : '';
}

/** The same crash: the same side, the same words once numbers are set aside, and the same place in the code. */
const keyOf = (c: Crash) =>
  `${c.app ? 'app' : 'engine'}|${c.words
    .toLowerCase()
    .replace(/0x[0-9a-f]+|\d+/g, '#')
    .replace(/\s+/g, ' ')
    .trim()}|${c.place ?? ''}`;

export function groupCrashes(list: Crash[]): CrashGroup[] {
  const by = new Map<string, CrashGroup>();
  for (const c of [...list].sort((a, b) => b.at - a.at)) {
    const key = keyOf(c);
    const g = by.get(key);
    if (g) {
      g.times.push(c.at);
      if (c.version && !g.versions.includes(c.version)) g.versions.push(c.version);
      if (!g.stack && c.stack?.length) g.stack = c.stack;
      continue;
    }
    by.set(key, {
      key,
      app: !!c.app,
      says: crashSays(c.words, !!c.app, c.place),
      words: c.words,
      ...(c.place ? { place: c.place } : {}),
      ...(c.stack?.length ? { stack: c.stack } : {}),
      times: [c.at],
      versions: c.version ? [c.version] : [],
    });
  }
  return [...by.values()].sort((a, b) => b.times[0] - a.times[0]);
}
