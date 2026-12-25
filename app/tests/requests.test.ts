// Lane D (R4-REQUESTS.md): the word diff of a changed line (31), the pairing of removed and added lines, the steps'
// totals (46), how far a scope reaches (29), the file badges (14), and the review's time worked from the MockEngine (27).
import { describe, expect, it } from 'vitest';
import { MAX_CELLS, MAX_CHARS, pairLines, wordDiff, type Seg } from '../src/lib/screens/wordDiff';
import { KEY_ICON, SCOPE_REACH, stepTotals } from '../src/lib/words';
import { FILE_STATUS } from '../src/lib/words-review';
import type { Step } from '../src/lib/protocol/types';
import { ICONS } from '../src/lib/ui/icons';
// Round 14, lane solar: the icons the first screen doesn't draw are in their own table, loaded once the app is idle.
import '../src/lib/ui/icons-more';

const marked = (s: Seg[]) => s.filter((x) => x.m).map((x) => x.t);
const whole = (s: Seg[]) => s.map((x) => x.t).join('');

describe('wordDiff (31)', () => {
  it('marks the words that changed on both lines, and keeps each line whole', () => {
    const a = '    Bar(fraction = left, label = "${window.name} left")';
    const b = '    Bar(fraction = left, label = window.label(LeftOrUsed.current))';
    const w = wordDiff(a, b)!;
    expect(whole(w[0])).toBe(a);
    expect(whole(w[1])).toBe(b);
    expect(marked(w[0]).join('')).toContain('name');
    expect(marked(w[1]).join('')).toContain('LeftOrUsed');
    expect(marked(w[0]).join('')).not.toContain('fraction');
  });
  it('is a real diff, not a shared start and end: a change in the middle and one at the end', () => {
    const w = wordDiff('let a = one(x) + two(y);', 'let a = ONE(x) + two(z);')!;
    expect(marked(w[0])).toEqual(['one', 'y']);
    expect(marked(w[1])).toEqual(['ONE', 'z']);
  });
  it('a word moved: the words around it stay unmarked', () => {
    const w = wordDiff('alpha beta gamma delta', 'alpha gamma delta beta')!;
    expect(marked(w[0]).join('').trim()).toBe('beta');
    expect(marked(w[1]).join('').trim()).toBe('beta');
  });
  it('never marks a change of indentation alone', () => {
    expect(wordDiff('    val x = 1', '        val x = 1')).toBeNull();
    const w = wordDiff('  if (a) {', '    if (b) {')!;
    expect(marked(w[0])).toEqual(['a']);
    expect(marked(w[1])).toEqual(['b']);
  });
  it('joins a phrase across a dot: row.name, not row and name', () => {
    const w = wordDiff('val rowName = row.name()', 'val itemWindow = item.window(item)')!;
    expect(marked(w[0])).toContain('row.name');
  });
  it('marks nothing when the lines share too little, are the same, or are too long', () => {
    expect(wordDiff('import x from y', 'return 42;')).toBeNull();
    expect(wordDiff('same', 'same')).toBeNull();
    expect(wordDiff('a '.repeat(MAX_CHARS), 'b '.repeat(10))).toBeNull();
    // Many short tokens: past the table's cap, no marks (and no slow line).
    const many = Array.from({ length: 300 }, (_, i) => `t${i}`).join(' ');
    expect(many.length).toBeLessThan(MAX_CHARS * 4);
    expect(wordDiff(many.slice(0, MAX_CHARS), many.slice(1, MAX_CHARS))).toBeNull();
    expect(MAX_CELLS).toBe(40_000);
  });
  it('reads letters of any script as words', () => {
    const w = wordDiff('Привет мир сегодня', 'Привет всем сегодня')!;
    expect(marked(w[0])).toEqual(['мир']);
    expect(marked(w[1])).toEqual(['всем']);
  });
  it('stays quick on the longest line it compares', () => {
    const a = 'x'.repeat(10) + ' '.repeat(1) + Array.from({ length: 90 }, (_, i) => `w${i}`).join(' ');
    const b = a.replace('w45', 'W45');
    const t = performance.now();
    for (let i = 0; i < 50; i++) wordDiff(a, b);
    expect((performance.now() - t) / 50).toBeLessThan(20);
  });
});

describe('pairLines (31)', () => {
  it('pairs a run of removed lines with the run of added lines after it, first with first', () => {
    const p = pairLines(['hunk', 'context', 'del', 'del', 'add', 'add', 'add', 'context', 'del', 'context', 'add']);
    expect([...p]).toEqual([
      [2, 4],
      [3, 5],
    ]);
  });
});

describe('stepTotals (46)', () => {
  const step = (x: Partial<Step>): Step => ({ id: String(Math.random()), kind: 'read', state: 'ok', startedAt: 0, ...x });
  it('counts the steps, sums the top-level time and the lines', () => {
    const t = stepTotals([step({ ms: 400 }), step({ ms: 1800, add: 31, del: 9 }), step({ ms: 1100, add: 15 }), step({ ms: 999, parent: 'x' })]);
    expect(t).toEqual({ count: '4 steps', ms: 3300, add: 46, del: 9 });
  });
  it('says nothing for no steps, and no time when none was timed', () => {
    expect(stepTotals([])).toBeNull();
    expect(stepTotals([step({})])).toEqual({ count: '1 step', ms: undefined, add: 0, del: 0 });
  });
});

describe('the keys, the reach and the badges (14, 29, 47)', () => {
  it('every key icon and badge exists', () => {
    for (const n of Object.values(KEY_ICON)) expect(ICONS[n], n).toBeTruthy();
    for (const n of ['align-left', 'file-diff', 'git-commit-horizontal', 'circle-check', 'message-square', 'ban', 'check']) expect(ICONS[n], n).toBeTruthy();
    expect(SCOPE_REACH).toEqual({ once: 1, thread: 2, project: 3, computer: 3, read: 1 }); // round 22 added computer and read
    expect(Object.values(FILE_STATUS).map((x) => x[0]).join('')).toBe('AMDR');
  });
});

describe('the time worked on a review (27)', () => {
  it('the MockEngine sums its replies\' time, as the engine does', async () => {
    const { MockEngine } = await import('../src/lib/engine/mock/MockEngine');
    const { world } = await import('../src/lib/engine/mock/sets');
    const m = new MockEngine(world('demo'), { still: true, speed: 0 });
    await m.hello({ token: 't', client: { name: 'test', version: '0' } });
    const r = await m.reviewGet({ threadId: 't-limits' });
    expect(r.workedMs).toBe(6 * 60_000 + 41_000);
  });
});
