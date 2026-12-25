// Round 23, lane health (docs/reports/R23S-HEALTH.md): the four pills (polish 14), the backups' last 14 days (15), the
// crash records grouped by cause (16) and a crash's stack kept as file names and lines only.
import { describe, expect, it } from 'vitest';
import type { BackupInfo, DidEntry, HealthRun } from '../src/lib/protocol/types';
import { backupDays, backupPill, checkPill, crashPill, crashSays, fixedPill, groupCrashes, type Crash } from '../src/lib/screens/settings/health-parts';
import { stackOf } from '../src/lib/screens/settings/health-crash';

const H = 3_600_000;
const D = 24 * H;
// Noon on a Friday, so a day back is always yesterday by the calendar.
const NOW = new Date(2026, 11, 4, 12, 0, 0).getTime();
const ago = () => '2 h ago';
const bk = (at: number, bytes = 4_000_000, why: BackupInfo['why'] = 'auto'): BackupInfo => ({ id: `b${at}${why}`, at, bytes, why, counts: { projects: 1, threads: 1, messages: 1 }, version: '0.1.0' });
const run = (...levels: HealthRun['checks'][number]['level'][]): HealthRun => ({ kind: 'look', at: NOW - 2 * H, checks: levels.map((level, i) => ({ id: `c${i}`, title: 't', words: 'w', level })) });

describe('the four pills (14)', () => {
  it('the check: never looked amber, all well green with when, something to look at amber, something wrong red', () => {
    expect(checkPill(null, ago)).toMatchObject({ tone: 'a', text: 'Not checked yet' });
    expect(checkPill(null, ago, NOW - 20 * H)).toMatchObject({ tone: 'g', text: 'Checked 2 h ago' });
    expect(checkPill(run('ok', 'ok', 'fixed'), ago)).toMatchObject({ tone: 'g', text: 'Checked 2 h ago' });
    expect(checkPill(run('ok', 'warn'), ago)).toMatchObject({ tone: 'a', text: 'One thing to look at' });
    expect(checkPill(run('fail', 'warn'), ago)).toMatchObject({ tone: 'r', text: '2 things wrong' });
  });
  it("fixed: this week's repairs, not what was recovered; what it couldn't fix amber; switched off amber", () => {
    const d = (at: number, outcome: DidEntry['outcome'], check = 'cache'): DidEntry => ({ id: `${at}${outcome}${check}`, at, check, outcome, words: 'w' });
    expect(fixedPill([d(NOW - D, 'done'), d(NOW - 2 * D, 'done'), d(NOW - 9 * D, 'done'), d(NOW - H, 'done', 'recovered')], true, NOW)).toMatchObject({ tone: 'g', text: 'Fixed 2 things this week' });
    expect(fixedPill([], true, NOW)).toMatchObject({ tone: 'g', text: 'Nothing to fix this week' });
    expect(fixedPill([d(NOW - D, 'couldnt')], true, NOW)).toMatchObject({ tone: 'a', text: 'One thing not fixed' });
    expect(fixedPill([], false, NOW)).toMatchObject({ tone: 'a', text: 'Repair by itself is off' });
  });
  it('backed up: today green, three days back amber, none or a fortnight red', () => {
    expect(backupPill([bk(NOW - 3 * H), bk(NOW - 30 * H)], NOW)).toMatchObject({ tone: 'g', text: 'Backed up today' });
    expect(backupPill([bk(NOW - 30 * H)], NOW)).toMatchObject({ tone: 'g', text: 'Backed up yesterday' });
    expect(backupPill([bk(NOW - 3 * D)], NOW)).toMatchObject({ tone: 'a', text: 'Backed up 3 days ago' });
    expect(backupPill([bk(NOW - 14 * D)], NOW).tone).toBe('r');
    expect(backupPill([], NOW)).toMatchObject({ tone: 'r', text: 'No backup yet' });
  });
  it('crashes: only when there are records; the last day red, the week amber, older green', () => {
    const c = (at: number): Crash => ({ id: String(at), at, words: 'x', version: '1' });
    expect(crashPill([], NOW)).toBeNull();
    expect(crashPill([c(NOW - H), c(NOW - 3 * D)], NOW)).toMatchObject({ tone: 'r', text: '2 crashes this week' });
    expect(crashPill([c(NOW - 3 * D)], NOW)).toMatchObject({ tone: 'a', text: 'One crash this week' });
    expect(crashPill([c(NOW - 20 * D)], NOW)).toMatchObject({ tone: 'g', text: 'No crash this week' });
  });
});

describe("the backups' last 14 days (15)", () => {
  const days = backupDays([bk(NOW - H, 5_000_000), bk(NOW - D, 3_000_000), bk(NOW - D - H, 4_000_000, 'hand'), bk(NOW - 10 * D, 3_000_000), bk(NOW - 30 * D)], NOW);
  it('fourteen days, oldest first, today last', () => {
    expect(days).toHaveLength(14);
    expect(days[13].today).toBe(true);
    expect(days[13].label).toBe('4');
    expect(days.filter((d) => d.today)).toHaveLength(1);
  });
  it("a day's bar is its largest backup, by hand amber, sized against the others", () => {
    expect(days[12].b?.bytes).toBe(4_000_000);
    expect(days[12].hand).toBe(true);
    expect(days[13].h).toBe(24);
    expect(days[3].h).toBe(6);
    expect(days[12].h).toBeGreaterThan(6);
    expect(days[12].h).toBeLessThan(24);
  });
  it('a day of the last week with none is a gap; an older one is "not kept", never said to be none made', () => {
    expect(days[11]).toMatchObject({ b: undefined, thinned: false });
    expect(days[5]).toMatchObject({ b: undefined, thinned: true });
    expect(days[3].thinned).toBe(false);
  });
  it('all the same size: each bar the same height', () => {
    const same = backupDays([bk(NOW - H), bk(NOW - D)], NOW);
    expect(same.filter((d) => d.b).map((d) => d.h)).toEqual([18, 18]);
  });
});

describe('crash records grouped by cause (16)', () => {
  const unwrap = 'called `Option::unwrap()` on a `None` value';
  const list: Crash[] = [
    { id: 'a', at: NOW - H, words: unwrap, place: 'src/run.rs:412', version: '0.1.0 (build 214)' },
    { id: 'b', at: NOW - D, words: unwrap, place: 'src/run.rs:412', version: '0.1.0 (build 213)' },
    { id: 'c', at: NOW - 2 * D, words: 'index out of bounds: the len is 3 but the index is 3', place: 'src/checkpoint.rs:88', version: '0.1.0 (build 213)' },
    { id: 'd', at: NOW - 3 * D, words: 'index out of bounds: the len is 5 but the index is 7', place: 'src/checkpoint.rs:88', version: '0.1.0 (build 213)' },
    { id: 'e', at: NOW - 4 * D, words: unwrap, place: 'src/run.rs:412', version: '0.1.0', app: true, stack: ['a.js:1'] },
  ];
  const g = groupCrashes(list);
  it('the same words (numbers aside) at the same place on the same side is one row, newest first', () => {
    expect(g).toHaveLength(3);
    expect(g[0]).toMatchObject({ app: false, place: 'src/run.rs:412', times: [NOW - H, NOW - D], versions: ['0.1.0 (build 214)', '0.1.0 (build 213)'] });
    expect(g[1].times).toEqual([NOW - 2 * D, NOW - 3 * D]);
    expect(g[2]).toMatchObject({ app: true, stack: ['a.js:1'] });
  });
  it('what happened is said in words, the error its own words kept for the details', () => {
    expect(g[0].says).toBe("The engine met something that wasn't there");
    expect(g[0].words).toBe(unwrap);
    expect(g[2].says).toBe("The app met something that wasn't there");
    expect(crashSays('Signal SIGABRT in libc.so!abort', true)).toBe('The app stopped in native code');
    expect(crashSays('there is no reactor running, must be called from the context of a Tokio 1.x runtime', true)).toBe('A background task started before it could run');
    expect(crashSays('something odd happened.', false)).toBe('Something odd happened');
  });
});

describe("a crash's stack (16)", () => {
  it('each frame as a file name and line, never a folder, an address or a name; the first 8', () => {
    const stack = [
      'TypeError: x is undefined',
      '    at draw (http://127.0.0.1:1420/assets/Health-abc123.js:12:34)',
      '    at http://127.0.0.1:1420/assets/Health-abc123.js:12:40',
      '    at run (/Users/someone/secret/app/index.js:7:1)',
      'flush@tauri://localhost/assets/index-9f.js:88:2',
    ].join('\n');
    expect(stackOf(stack)).toEqual(['Health-abc123.js:12', 'index.js:7', 'index-9f.js:88']);
    expect(stackOf('')).toBeUndefined();
    expect(stackOf('no frames here')).toBeUndefined();
    const long = Array.from({ length: 20 }, (_, i) => `at f (a${i}.js:${i + 1}:1)`).join('\n');
    expect(stackOf(long)).toHaveLength(8);
  });
});
