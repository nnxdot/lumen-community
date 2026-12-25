// Round 26, lane thread (docs/reports/R26-THREAD.md): a thread that stays where it is (item 4), a group of one step
// (item 12), a long path (item 13) and the receipt line of an answered request (item 11), alone.
import { describe, expect, it } from 'vitest';
import type { RequestPending, Step } from '../src/lib/protocol/types';
import { groupOpen, liveStep, lone, replyParts } from '../src/lib/screens/steps/parts';
import { pathParts, readsWhole, wholeOf } from '../src/lib/screens/steps/path';
import { stepLine } from '../src/lib/screens/steps/stepline';
import { easeOut, FOLD_MS } from '../src/lib/screens/steps/fold';
import { afterScroll, barPress, pinShift, PIN_MS } from '../src/lib/ui/follow';
import { cutOf, receiptOf } from '../src/lib/screens/thread/receipt';
import { nextWords } from '../src/lib/screens/thread/next';
import { answerId, answersWaiting, waitingRecord } from '../src/lib/screens/thread/outwait';
import type { ReqRec } from '../src/lib/screens/thread/records.svelte';

const st = (id: string, kind: Step['kind'], textAt?: number, more: Partial<Step> = {}): Step => ({ id, kind, state: 'ok', startedAt: 1, ...(textAt !== undefined ? { textAt } : {}), ...more });

describe('item 4: nothing opens or folds by itself; her press holds its place', () => {
  it('a turn at work opens no group: the newest is folded too, and its running step is the live line', () => {
    const steps = [st('x', 'read', 2), st('y', 'edit', 4), st('z', 'run', 4, { state: 'running', command: 'npm test' })];
    const ps = replyParts('a.b.', steps)!;
    const groups = ps.filter((p) => p.k === 'steps');
    for (const g of groups) expect(groupOpen(g.key, () => undefined)).toBe(false);
    const last = groups.at(-1)!;
    expect(last.k === 'steps' && liveStep(last.steps)?.id).toBe('z');
    // Nothing runs: no live line.
    expect(liveStep([st('a', 'read'), st('b', 'edit')])).toBeUndefined();
  });

  it('her folds are what she chose, whatever the turn does', () => {
    const kept = new Map([['s:y', true]]);
    expect(groupOpen('s:y', (k) => kept.get(k))).toBe(true);
    kept.set('s:y', false);
    expect(groupOpen('s:y', (k) => kept.get(k))).toBe(false);
  });

  it('the pressed key goes back to where it was, to the pixel', () => {
    expect(pinShift(140, 173)).toBe(-33);
    expect(pinShift(173.3, 173)).toBe(0);
    expect(pinShift(210, 173)).toBe(37);
    expect(PIN_MS).toBeGreaterThan(FOLD_MS);
  });

  it('a pointer press is hers only on the scroll bar', () => {
    expect(barPress({ own: false, x: 300, width: 800 })).toBe(false);
    expect(barPress({ own: true, x: 795, width: 800 })).toBe(true);
    expect(barPress({ own: false, x: 805, width: 800 })).toBe(true);
    // A press that is not hers never leaves the end; a wheel of hers up does.
    expect(afterScroll({ atEnd: true, left: false }, { moved: -10, fromEnd: 10, hers: false, wasEndTop: true })).toEqual({ atEnd: true, left: false });
    expect(afterScroll({ atEnd: true, left: false }, { moved: -10, fromEnd: 10, hers: true, wasEndTop: true })).toEqual({ atEnd: false, left: true });
  });
});

describe('item 12: one step is its line; the fold moves evenly', () => {
  it('a group of one thought is that thought, not a fold over the same words', () => {
    const one = [st('t', 'think', 0, { ms: 2000 })];
    expect(lone(one)).toBe(true);
    expect(lone([st('t', 'think', 0), st('r', 'read', 0, { path: 'a.ts' })])).toBe(false);
  });

  it("the app's ease, from 0 to 1, always rising", () => {
    expect(easeOut(0)).toBe(0);
    expect(easeOut(1)).toBe(1);
    let was = 0;
    for (let t = 0.05; t < 1; t += 0.05) {
      const v = easeOut(t);
      expect(v).toBeGreaterThanOrEqual(was);
      was = v;
    }
    // Out: most of the way early.
    expect(easeOut(0.3)).toBeGreaterThan(0.6);
    expect(FOLD_MS).toBe(160);
  });
});

describe('item 13: a long path keeps its end', () => {
  it('her Windows path: the drive, then the folders nearest the file, then the file', () => {
    expect(pathParts('C:\\Users\\Koi\\AppData\\Roaming\\Lumen\\settings.json')).toEqual({ head: 'C:\\Users\\', mid: 'Koi\\AppData\\Roaming\\Lumen\\', base: 'settings.json' });
  });

  it('Unix, home and relative paths; a name alone is not cut', () => {
    expect(pathParts('/Users/dev/dev/app/src/lib/x.ts')).toEqual({ head: '/Users/', mid: 'dev/dev/app/src/lib/', base: 'x.ts' });
    expect(pathParts('~/notes/a.md')).toEqual({ head: '~/notes/', mid: '', base: 'a.md' });
    expect(pathParts('src/lib/ui/Path.svelte')).toEqual({ head: 'src/', mid: 'lib/ui/', base: 'Path.svelte' });
    expect(pathParts('\\\\server\\share\\docs\\x.txt')).toEqual({ head: '\\\\server\\share\\', mid: 'docs\\', base: 'x.txt' });
    expect(pathParts('README.md')).toBeNull();
    expect(pathParts('dir/')).toBeNull();
  });

  it('a read opens to its whole path; a command or search only once it is cut; reads to each whole path', () => {
    const r = st('r', 'read', 0, { path: 'C:\\Users\\Koi\\AppData\\Roaming\\Lumen\\x.json' });
    const wr = wholeOf(r, stepLine(r))!;
    expect(wr.path?.base).toBe('x.json');
    expect(wr.always).toBe(true);
    expect(wr.lines).toEqual(['C:\\Users\\Koi\\AppData\\Roaming\\Lumen\\x.json']);
    const c = st('c', 'run', 0, { command: 'npm test -- --run src/lib/very/long/path/that/goes/on.test.ts | tee out.log' });
    const wc = wholeOf(c, stepLine(c))!;
    expect(wc.path).toBeNull();
    expect(wc.always).toBe(false);
    expect(wc.mono).toBe(true);
    const s = st('s', 'search', 0, { title: 'used_pct|weekly_window' });
    expect(wholeOf(s, stepLine(s))?.text).toBe('used_pct|weekly_window');
    const t = st('t', 'think', 0, { ms: 3000 });
    expect(wholeOf(t, stepLine(t))).toBeNull();
    const rs = readsWhole([st('a', 'read', 0, { path: '/a/b/one.ts' }), st('b', 'read', 0, { path: 'C:\\x\\two.ts' })]);
    expect(rs).toMatchObject({ text: 'one.ts, two.ts', lines: ['/a/b/one.ts', 'C:\\x\\two.ts'], always: true });
  });
});

describe('item 11: the receipt line', () => {
  const pd = (more: Partial<RequestPending> = {}): RequestPending => ({ type: 'request', id: 'p1', at: 1, tool: 'run', command: 'python rename_all.py', scopes: ['once', 'thread', 'project'], ...more }) as RequestPending;
  const rec = (more: Partial<ReqRec> = {}): ReqRec => ({ pd: pd(), text: 'Allowed once. Antigravity carries on.', no: false, at: 1, ...more });

  it('allowed: the shield, "Allowed in <project>", how far it reaches', () => {
    expect(receiptOf(rec({ scope: 'once' }), { project: 'IDA' })).toMatchObject({ icon: 'shield-check', words: 'Allowed in IDA', tag: 'Once', cancel: false, sub: '' });
    // An Always says where in its words, and its tag only how long.
    expect(receiptOf(rec({ scope: 'thread' }), { project: 'IDA' })).toMatchObject({ words: 'Allowed', after: 'in this thread, this exact request only.', tag: 'Always' });
    expect(receiptOf(rec({ scope: 'project' }), { project: 'IDA' })).toMatchObject({ after: 'in IDA, this exact request only.', tag: 'Always' });
    expect(receiptOf(rec({ scope: 'computer' }), {}).tag).toBe('Always, that computer');
    expect(receiptOf(rec(), {}).words).toBe('Allowed');
    // Taken back with Undo: once.
    expect(receiptOf(rec({ scope: 'project', undone: true }), { project: 'IDA' }).tag).toBe('Once');
  });

  it('denied reads the same way in its own words; a plan in its answer\'s first words', () => {
    expect(receiptOf(rec({ no: true, text: 'Denied. Lumen told Codex not to.' }), { project: 'IDA' })).toMatchObject({ icon: 'ban', words: 'Denied', tag: '' });
    expect(receiptOf(rec({ pd: pd({ tool: 'plan' }), text: 'Sent back to keep planning. Codex goes on.' }), {})).toMatchObject({ icon: 'list-checks', words: 'Sent back to keep planning' });
  });

  it('waiting for an away computer: a clock, "Allowed once", where it goes, and Cancel while it was never tried', () => {
    const w = receiptOf(rec({ scope: 'once' }), { project: 'IDA', waits: { state: 'waiting', maybe: false, computer: 'DESKTOP-G9DMN3G' } });
    expect(w).toMatchObject({ icon: 'clock', words: 'Allowed once', tag: '', sub: 'Goes to DESKTOP-G9DMN3G when it is back, if it still asks the same.', cancel: true });
    expect(receiptOf(rec(), { waits: { state: 'waiting', maybe: true, computer: 'X' } }).cancel).toBe(false);
    expect(receiptOf(rec(), { waits: { state: 'sending', maybe: false, computer: 'X' } })).toMatchObject({ sub: 'Going to X now.', cancel: false });
    expect(receiptOf(rec({ no: true }), { waits: { state: 'waiting', maybe: false, computer: 'X' } }).words).toBe('Denied');
  });

  it('an Always says what it covered and where (RequestPending.always, lane helpers)', () => {
    const line = (x: ReturnType<typeof receiptOf>) => [x.words, x.obj?.whole, x.after, x.carries].filter(Boolean).join(' ');
    const run = receiptOf(rec({ scope: 'project', pd: pd({ command: 'npm test -- --run', always: 'npm test' }) }), { project: 'IDA', agent: 'Antigravity', what: 'npm test -- --run' });
    expect(line(run)).toBe('Allowed npm test commands in IDA. Antigravity carries on.');
    expect(run).toMatchObject({ icon: 'shield-check', tag: 'Always' });
    const ed = receiptOf(rec({ scope: 'thread', pd: pd({ tool: 'edit', command: undefined, path: '/Users/dev/IDA/src/a.ts', always: '/Users/dev/IDA/src' }) }), { project: 'IDA', what: '/Users/dev/IDA/src/a.ts' });
    expect(line(ed)).toBe('Allowed files in /Users/dev/IDA/src in this thread.');
    expect(ed.obj).toMatchObject({ head: '/Users/', tail: 'src', path: true });
    const site = receiptOf(rec({ scope: 'project', pd: pd({ tool: 'fetch', command: undefined, url: 'https://github.com/x', always: 'https://github.com' }) }), { project: 'IDA', what: 'https://github.com/x' });
    expect(line(site)).toBe('Allowed https://github.com in IDA.');
    const tool = receiptOf(rec({ scope: 'thread', pd: pd({ tool: 'other', command: undefined, title: 'mcp_ida_decompile 0x401000', always: 'mcp_ida_decompile' }) }), { what: 'mcp_ida_decompile 0x401000' });
    expect(line(tool)).toBe('Allowed mcp_ida_decompile in this thread.');
    const exact = receiptOf(rec({ scope: 'project', pd: pd({ command: 'rm -rf build' }) }), { project: 'IDA', what: 'rm -rf build' });
    expect(line(exact)).toBe('Allowed rm -rf build in IDA, this exact request only.');
    // Once reads as the drawing: "Allowed in IDA", what, "Once"; an Always taken back reads as once.
    expect(receiptOf(rec({ scope: 'once', pd: pd({ always: 'npm test' }) }), { project: 'IDA', what: 'npm test' })).toMatchObject({ words: 'Allowed in IDA', after: '', tag: 'Once' });
    expect(receiptOf(rec({ scope: 'project', undone: true, pd: pd({ always: 'npm test' }) }), { project: 'IDA' }).after).toBe('');
  });

  it('a long command or folder is cut in its middle, its whole kept', () => {
    const c = cutOf('npm test -- --run src/lib/very/long/path/that/goes/on.test.ts', false)!;
    expect(c.head + c.mid + c.tail).toBe(c.whole);
    expect(c.tail.length).toBeLessThanOrEqual(30);
    expect(c.mid.length).toBeGreaterThan(0);
    expect(cutOf('npm test', false)).toMatchObject({ mid: '', tail: 'npm test' });
    expect(cutOf('C:\\Users\\Koi\\AppData\\Roaming\\Lumen', true)).toMatchObject({ head: 'C:\\Users\\', mid: 'Koi\\AppData\\Roaming\\', tail: 'Lumen' });
    expect(cutOf('  ', false)).toBeNull();
  });

  it('the line above the box names the next thread: a request with what it asks, else what it is', () => {
    const ask = (a: string) => `${a} wants to run`;
    const need = (a: string, k: string) => `${a}'s ${k}`;
    expect(nextWords('Certael', { kind: 'request', tool: 'run', detail: 'npm test' }, ask, need)).toEqual({ lead: 'Certael wants to run', what: 'npm test' });
    expect(nextWords('Muse', { kind: 'question' }, ask, need)).toEqual({ lead: "Muse's question", what: '' });
  });

  it("an answer waiting in the outbox: read by the request's id, guarded, and its record where no answer made one", () => {
    const ws = [
      { sid: 's1', method: 'pending.answer', threadId: 't', state: 'waiting', params: { id: 'p1', decision: 'allow', scope: 'thread' }, what: 'npm test', made: 5 },
      { sid: 's2', method: 'thread.send', threadId: 't', state: 'waiting', text: 'hi' },
    ];
    const away = { waitingIn: () => ws as never };
    expect(answersWaiting(away, 't').map(answerId)).toEqual(['p1']);
    expect(answersWaiting(null, 't')).toEqual([]);
    expect(answersWaiting({}, 't')).toEqual([]);
    const w = answersWaiting(away, 't')[0]!;
    // The request as the thread still has it.
    expect(waitingRecord(w, [pd()])).toMatchObject({ pd: { id: 'p1', command: 'python rename_all.py' }, no: false, scope: 'thread', at: 5 });
    // Gone from the thread (a restart): what the outbox says it was.
    expect(waitingRecord(w, []).pd).toMatchObject({ id: 'p1', title: 'npm test' });
    expect(waitingRecord({ ...w, params: { id: 'p1', decision: 'deny' } }, []).no).toBe(true);
    // Refused, with its reason.
    expect(receiptOf(rec(), { waits: { state: 'refused', maybe: false, computer: 'X', why: 'It no longer asks.' } }).sub).toBe('Not sent. It no longer asks.');
  });
});
