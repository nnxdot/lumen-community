import { execFileSync } from 'node:child_process';
import { strict as assert } from 'node:assert';
import { expect, it } from 'vitest';
import { ThreadView } from '../src/lib/state/thread.svelte';
import type { AgentEntry, EventFrame, ThreadDetail, Entry } from '../src/lib/protocol/types';

const agent = (id = 'a'): AgentEntry => ({
  id,
  type: 'agent',
  at: 1,
  state: 'working',
  agentId: 'fake',
  steps: [],
  text: '📝',
});
const detail = (...entries: Entry[]) =>
  ({ shell: { id: 't' }, entries, pending: [], queue: [], more: true }) as unknown as ThreadDetail;
const native = (d: ThreadDetail, rev = 1) => ({ ...d, _thread: { count: d.entries.length, rev, from: 0, reuse: [] } });
const revision = (v: ThreadView) => (v as unknown as { revision: number }).revision;

it('falls back exactly once on revision gaps, then rebuilds indexes on open', () => {
  const v = new ThreadView({} as never, 't');
  v.load(native(detail(agent())));
  const text = {
    event: 'entry.text',
    seq: 1,
    data: { threadId: 't', entryId: 'a', append: 'x' },
    _thread: { from: 3, rev: 4, back: 0, start: 2 },
  } as const;
  v.onEvent(text);
  expect(revision(v)).toBe(0);
  v.onEvent({ ...text, data: { ...text.data, threadId: 'other' } });
  expect(v.lastAgent!.text).toBe('📝x');
  v.refresh(native(detail(agent()), 8));
  expect(revision(v)).toBe(8);
  v.onEvent({ ...text, _thread: { from: 8, rev: 9, back: 0, start: 2 } } as EventFrame);
  expect(revision(v)).toBe(9);
  expect(v.lastAgent!.text).toBe('📝x');
});

it('preserves identity on native snapshot, discards removed step fields and keeps first output', () => {
  const v = new ThreadView({} as never, 't');
  const step = { id: 's', kind: 'run', state: 'running', startedAt: 1 } as const;
  v.load(native(detail({ ...agent(), steps: [{ ...step }] })));
  const before = v.lastAgent!.steps[0];
  v.onEvent({
    event: 'step.output',
    seq: 1,
    data: { threadId: 't', entryId: 'a', stepId: 's', lines: ['one'] },
    _thread: { from: 1, rev: 2, slot: 0, back: 0, start: 0, trim: 0 },
  } as EventFrame);
  expect(before.output).toEqual(['one']);
  v.onEvent({
    event: 'entry',
    seq: 2,
    data: { threadId: 't', entry: { ...agent(), steps: [{ ...step, state: 'ok' }] } },
    _thread: { from: 2, rev: 3, back: 0, changed: { steps: [0], fields: [] } },
  } as EventFrame);
  expect(v.lastAgent!.steps[0]).toBe(before);
  expect(before.output).toBeUndefined();
  expect(before.state).toBe('ok');
});

it('keeps page, trimmed cache, stale draft and reconnect ordering consistent', async () => {
  const page = { entries: [agent('old'), agent('a')], more: true, _thread: { from: 1, rev: 2, take: [0], more: true } };
  const v = new ThreadView({ engine: { call: async () => page }, pendingDrafts: new Map() } as never, 't');
  v.load(native(detail(agent())));
  await v.loadOlder();
  expect(v.entries.map((e) => e.id)).toEqual(['old', 'a']);
  v.trim(1);
  const saved = v.composer.version;
  v.composer.edit('new', false, true);
  const d = {
    ...detail(agent(), agent('b')),
    draft: 'stale',
    _thread: { count: 2, rev: 3, from: 2, reuse: [0, null] },
  };
  const first = v.entries[0];
  v.refresh(d, saved);
  expect(v.entries[0]).toBe(first);
  expect(v.draft).toBe('new');
  expect(revision(v)).toBe(3);
  expect(v.entries.map((e) => e.id)).toEqual(['a', 'b']);
});

it('keeps the original plan position when a later snapshot omitted the offset', () => {
  const v = new ThreadView({} as never, 't');
  v.load(native(detail({ ...agent(), planAt: 1 })));
  v.refresh({ ...detail(agent()), _thread: { count: 1, rev: 2, from: 1, reuse: [0] } } as ThreadDetail);
  v.onEvent({
    event: 'plan',
    seq: 3,
    data: { threadId: 't', entryId: 'a', planAt: 12, plan: [] },
    _thread: { from: 2, rev: 3, back: 0, pin: true },
  } as EventFrame);
  expect(revision(v)).toBe(3);
  expect(v.lastAgent!.planAt).toBe(1);
});

// Optional cross-language soak, run with LUMEN_THREAD_REPLAY=<release example>.
const exe = process.env.LUMEN_THREAD_REPLAY;
it.runIf(!!exe)(
  'compares 100 independent seeded runs of 1,000 Rust edits with the fallback',
  () => {
    for (let seed = 1; seed <= 100; seed++) {
      let num = seed;
      const next = (n: number) => ((num = (Math.imul(1664525, num) + 1013904223) >>> 0) >>> 8) % n;
      const frames: unknown[] = [
        { id: 1, method: 'thread.open', params: { id: 't' } },
        { id: 1, ok: detail(agent()) },
      ];
      const step = (i: number) => ({ id: 's' + i, kind: 'run', state: 'running', startedAt: 2 });
      for (let seq = 1; seq <= 1000; seq++) {
        const i = next(42);
        const emit = (event: string, data: object) =>
          frames.push({ seq, event, data: { threadId: 't', entryId: 'a', ...data } });
        if (seq <= 42) {
          emit('step', { step: step(seq - 1) });
          continue;
        }
        // Consecutive full replies followed by partial edits must also agree
        // when steps change order, lose fields or receive more command output.
        if (seq % 200 < 3) {
          const steps = Array.from({ length: 42 }, (_, j) => step((Math.floor(seq / 200) + j) % 42));
          emit('entry', { entry: { ...agent(), text: 'Snapshot ' + seq, steps } });
          continue;
        }
        switch (next(10)) {
          case 0:
            emit('step', { step: { ...step(i), state: next(2) ? 'running' : 'ok', title: 'run ' + seq } });
            break;
          case 1:
            emit('step.output', { stepId: 's' + i, lines: Array(next(22)).fill(String(seq)) });
            break;
          case 2:
            emit('plan', { planAt: seq, plan: [{ text: 'test', state: 'doing' }] });
            break;
          case 3:
            emit('queue', { queue: next(2) ? [] : [{ id: 'later', text: 'later', at: seq }] });
            break;
          case 4:
            emit('pending', {
              pending: {
                id: 'q' + (i % 4),
                type: 'question',
                threadId: 't',
                at: seq,
                text: '?',
                choices: [],
                allowText: true,
              },
            });
            break;
          case 5:
            emit('pending.gone', { id: 'q' + (i % 4), outcome: 'answered' });
            break;
          case 6:
            emit('prompt.suggestion', { text: 'suggestion ' + seq });
            break;
          case 7:
            emit('commands', { commands: [] });
            break;
          default:
            emit('entry.text', { append: ['a', '👩🏽‍💻', '字', '\n'][next(4)] });
        }
      }
      const lines = execFileSync(exe!, {
        input: frames.map((x) => JSON.stringify(x)).join('\n') + '\n',
        encoding: 'utf8',
      })
        .trim()
        .split('\n');
      const a = new ThreadView({} as never, 't'),
        b = new ThreadView({} as never, 't');
      a.load(detail(agent()));
      b.load(JSON.parse(lines[1]).ok);
      const state = (v: ThreadView) => [v.entries, v.pending, v.queue, v.suggestion, v.commands];
      for (let i = 2; i < lines.length; i++) {
        const f = JSON.parse(lines[i]);
        b.onEvent(f);
        const expected = f.event === 'step' ? f._thread[1] : f._thread.rev;
        assert(expected && revision(b) === expected, 'fallback at ' + seed + '/' + i);
        a.onEvent(frames[i] as EventFrame);
        if ((i - 1) % 50 === 0) assert.deepEqual(state(b), state(a), 'divergence at ' + seed + '/' + i);
      }
      assert.equal(lines.length, 1002);
    }
  },
  120000,
);
