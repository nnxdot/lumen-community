// Round 10, lane r10-thread (docs/reports/R10-THREAD.md): the request in the chat and the message box that answers it,
// on the stand-in engine (engine/mock), and the key caps' names on each computer.
import { describe, expect, it } from 'vitest';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import type { RequestPending } from '../src/lib/protocol/types';
import { App } from '../src/lib/state/app.svelte';
import { capWord } from '../src/lib/ui/keycap';
import { reachOf, setReach, freshReach, whatOf, wheresOf, reachesOf } from '../src/lib/screens/thread/req';
import { answerWithWords, waitingRequest } from '../src/lib/screens/thread/answer-box';
import { records, keep, notes } from '../src/lib/screens/thread/records.svelte';
import { KEY_GROUPS } from '../src/lib/screens/settings/words-r9';

const until = async (f: () => boolean, ms = 3000) => {
  const t = Date.now();
  while (!f()) {
    if (Date.now() - t > ms) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 5));
  }
};

async function opened(id = 't-relay', more?: (w: ReturnType<typeof world>) => void) {
  const w = world('demo');
  more?.(w);
  const e = new MockEngine(w, { still: true, speed: 0 });
  const a = new App(e);
  await a.connect();
  a.select(id);
  await until(() => a.detail?.id === id && !!a.detail.loaded);
  return { a, e };
}

describe('key caps', () => {
  it('name Return and Shift by their symbols on a Mac and by their words elsewhere, and the modifier as each computer does', () => {
    expect(capWord('mac', 'Enter')).toBe('↵');
    expect(capWord('mac', 'Shift')).toBe('⇧');
    expect(capWord('mac', '↵')).toBe('↵');
    expect(capWord('mac', 'Shift Enter')).toBe('⇧↵');
    expect(capWord('mac', 'Ctrl `')).toBe('Ctrl `');
    expect(capWord('mac', '⌘K')).toBe('⌘K');
    expect(capWord('windows', '⇧↵')).toBe('Shift Enter');
    expect(capWord('windows', '↵')).toBe('Enter');
    expect(capWord('linux', '⇧')).toBe('Shift');
    expect(capWord('windows', '⌘K')).toBe('Ctrl K');
    expect(capWord('linux', 'Esc')).toBe('Esc');
    expect(capWord('windows', 'A')).toBe('A');
  });
  it('the Keys page lists the Inbox\'s keys, the thread\'s and the one that opens it', () => {
    const all = KEY_GROUPS.flatMap((g) => g.rows.flatMap(([alts]) => alts.flat()));
    for (const k of ['↓', 'Ctrl', 'X', 'E', 'A', 'D', 'Y', '1–9', 'M', 'L', 'Enter', 'Shift', '/', '@', '↑', 'mod P', 'mod /', 'mod K', 'mod N', 'Esc']) expect(all, k).toContain(k);
  });
});

describe('a request in the chat', () => {
  const pd = (over: Partial<RequestPending> = {}): RequestPending => ({ type: 'request', id: 'r1', threadId: 't', at: 1, tool: 'run', scopes: ['once', 'thread', 'project'], ...over });
  it('shows what it asks for, and "in <folder>" with the file or address where the command is shown', () => {
    expect(whatOf(pd({ command: 'ls', cwd: '~/x' }))).toBe('ls');
    expect(wheresOf(pd({ command: 'ls', cwd: '~/x' }))).toEqual([{ k: 'cwd', v: '~/x' }]);
    expect(whatOf(pd({ tool: 'edit', path: 'a.py' }))).toBe('a.py');
    expect(wheresOf(pd({ tool: 'fetch', command: 'curl x', url: 'https://x' }))).toEqual([{ k: 'url', v: 'https://x' }]);
    expect(whatOf(pd({ tool: 'other', title: 'mcp__x' }))).toBe('mcp__x');
    expect(reachesOf(pd({ scopes: ['once'] }))).toEqual(['once']);
  });
  it('a reach chosen sets what Allow does and allows nothing; the next request starts again at This time', async () => {
    const { a, e } = await opened();
    const p = waitingRequest(a, 't-relay')!;
    expect(p?.type).toBe('request');
    freshReach(a, 't-relay', p);
    expect(reachOf(a, 't-relay', p)).toBe('once');
    setReach(a, 't-relay', p, 'thread');
    expect(reachOf(a, 't-relay', p)).toBe('thread');
    expect(e.calls.some((c) => c.method === 'pending.answer')).toBe(false);
    freshReach(a, 't-relay', { ...p, id: 'another' });
    expect(reachOf(a, 't-relay', p)).toBe('once');
  });
});

describe('the message box while a request waits (computer)', () => {
  it('sending words denies the request with them as its note, instead of queueing a message', async () => {
    const { a, e } = await opened();
    const p = waitingRequest(a, 't-relay')!;
    expect(p).toBeTruthy();
    const queued = a.detail!.queue.length;
    expect(await answerWithWords(a, 't-relay', p, '  Run only the RetryTests.  ')).toBe(true);
    const call = e.calls.filter((c) => c.method === 'pending.answer').at(-1)!.params as Record<string, unknown>;
    expect(call).toMatchObject({ id: p.id, decision: 'deny', note: 'Run only the RetryTests.' });
    expect(a.detail!.queue.length).toBe(queued);
    expect(a.answers.get('t-relay')?.pending?.id).toBe(p.id);
    expect(waitingRequest(a, 't-relay')).toBeUndefined();
    // Its record keeps the words.
    keep('t-relay', { pd: p, text: a.answers.get('t-relay')!.text, no: true });
    expect(records.get('t-relay')?.at(-1)?.note).toBe('Run only the RetryTests.');
  });
  it('an empty box sends nothing', async () => {
    const { a, e } = await opened();
    const p = waitingRequest(a, 't-relay')!;
    expect(await answerWithWords(a, 't-relay', p, '   ')).toBe(false);
    expect(e.calls.some((c) => c.method === 'pending.answer')).toBe(false);
    expect(notes.has(p.id)).toBe(false);
  });
  it('with two requests waiting, the words answer the oldest, the one the thread shows', async () => {
    const { a, e } = await opened('t-relay', (w) => {
      const t = w.threads.find((x) => x.shell.id === 't-relay')!;
      const first = t.pending[0] as RequestPending;
      t.pending.push({ ...first, id: 'pd-second', at: first.at + 1000, command: 'rm -rf build' });
    });
    expect(a.detail!.pending.length).toBe(2);
    const p = waitingRequest(a, 't-relay')!;
    expect(p.id).not.toBe('pd-second');
    await answerWithWords(a, 't-relay', p, 'Not that one.');
    const call = e.calls.filter((c) => c.method === 'pending.answer').at(-1)!.params as Record<string, unknown>;
    expect(call.id).toBe(p.id);
  });
  // Round 14 (r14-phone, Sam's 14): a phone's and a Fold's request lost its own field; the message box answers it there
  // too, so the rule is the same on every layout (the old test, "a phone keeps its own", is turned round).
  it('is the request\'s field on a phone and a Fold too, where the request has no field of its own', async () => {
    const { a } = await opened();
    a.setLayout('fold');
    expect(waitingRequest(a, 't-relay')?.type).toBe('request');
    a.setLayout('phone');
    expect(waitingRequest(a, 't-relay')?.type).toBe('request');
  });
});
