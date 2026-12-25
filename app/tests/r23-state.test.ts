// Round 23, lane state (R23-PERF.md 5): the app's state on its hot paths does the same as before with less work.
// `same` agrees with what JSON.stringify said; lookups by id give what `find` gave; a reply's steps merged by id end
// as the reply the engine sent; the working count and the counts follow every shell; the clock for ages moves once a
// minute. Against the MockEngine (fake agents only, nothing leaves the machine).
import { describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { same } from '../src/lib/state/same';
import { byId, modelOf } from '../src/lib/state/lookup';
import type * as P from '../src/lib/protocol/types';

async function app(data: Parameters<typeof world>[0] = 'demo') {
  const a = new App(new MockEngine(world(data), { still: true, speed: 0 }));
  await a.connect();
  flushSync();
  return a;
}
const plain = <T>(v: T): T => JSON.parse(JSON.stringify(v));
type Ev = (f: P.EventFrame) => void;
const send = (a: App, event: string, data: unknown) => {
  const x = a as unknown as { onEvent: Ev; seq: number };
  x.onEvent({ event, seq: x.seq + 1, data } as P.EventFrame);
  flushSync();
};

describe('same', () => {
  const j = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
  const cases: [unknown, unknown][] = [
    [1, 1], [1, 2], ['a', 'a'], ['a', 'b'], [null, null], [null, undefined], [true, false], [0, '0'],
    [[], []], [[1, 2], [1, 2]], [[1, 2], [2, 1]], [[1], [1, 2]], [{}, {}], [{ a: 1 }, { a: 1 }], [{ a: 1 }, { a: 2 }],
    [{ a: 1 }, { a: 1, b: 2 }], [{ a: 1, b: undefined }, { a: 1 }], [{ a: [1, { b: 'x' }] }, { a: [1, { b: 'x' }] }],
    [{ a: [1, { b: 'x' }] }, { a: [1, { b: 'y' }] }], [[{ id: 's1', output: ['a', 'b'] }], [{ id: 's1', output: ['a', 'b'] }]],
    [[{ id: 's1', output: ['a', 'b'] }], [{ id: 's1', output: ['a', 'b', 'c'] }]], [{ a: {} }, { a: [] }], [{ a: 1 }, null],
  ];
  it('agrees with JSON.stringify on the engine’s JSON', () => {
    for (const [a, b] of cases) expect([a, b, same(a, b)]).toEqual([a, b, j(a, b)]);
  });
  it('takes fields in any order as the same (JSON.stringify did not)', () => {
    expect(same({ a: 1, b: 2 }, { b: 2, a: 1 })).toBe(true);
  });
});

describe('lookups by id', () => {
  it('give what find gave, the first of an id', () => {
    const list = [{ id: 'a', n: 1 }, { id: 'b', n: 2 }, { id: 'a', n: 3 }];
    const m = byId(list);
    for (const id of ['a', 'b', 'c']) expect(m.get(id)).toBe(list.find((x) => x.id === id));
  });
  it("an agent's model, and again after its list grew in place", () => {
    const agent = { id: 'x', models: [{ id: 'm1', name: 'One' }] } as unknown as P.Agent;
    expect(modelOf(agent, 'm1')?.name).toBe('One');
    expect(modelOf(agent, 'm2')).toBeUndefined();
    agent.models.push({ id: 'm2', name: 'Two' } as P.Model);
    expect(modelOf(agent, 'm2')?.name).toBe('Two');
    expect(modelOf(undefined, 'm1')).toBeUndefined();
  });
  it('the app names agents, projects, computers and models as before', async () => {
    const a = await app();
    for (const ag of a.agents) {
      expect(a.agent(ag.id)).toBe(a.agents.find((x) => x.id === ag.id));
      for (const m of ag.models.slice(0, 5)) expect(a.modelName(ag.id, m.id)).toBeTruthy();
    }
    for (const p of a.projects) expect(a.project(p.id)).toBe(p);
    for (const m of a.machines) expect(a.machine(m.id)).toBe(m);
    expect(a.agent(undefined)).toBeUndefined();
    expect(a.project('nope')).toBeUndefined();
    // A new list from the engine is the one looked up.
    const next = plain(a.agents);
    next[0].name = 'Renamed';
    send(a, 'agents', { agents: next });
    expect(a.agent(next[0].id)?.name).toBe('Renamed');
  });
});

describe('counts follow every shell', () => {
  it('working, needs you, unread, review and live are what a scan of the shells says', async () => {
    const a = await app('big');
    const scan = () => {
      let working = 0;
      for (const s of a.shells.values()) if (s.run === 'working') working++;
      let unread = 0;
      for (const id of [...a.need, ...a.changed]) if (a.shells.get(id)?.unread) unread++;
      let live = 0;
      for (const id of a.all) if (!a.shells.get(id)?.archived) live++;
      return { working, unread, live, review: a.changed.filter((id) => a.shells.get(id)?.attention.kind === 'review').length };
    };
    const ours = () => ({ working: a.working, unread: a.unreadCount, live: a.liveCount, review: a.reviewIds.length });
    expect(ours()).toEqual(scan());
    const ids = [...a.shells.keys()];
    let t = Date.now();
    for (let i = 0; i < 60; i++) {
      const s = plain(a.shells.get(ids[(i * 37) % ids.length])!);
      t += 1000;
      const kind = (['working', 'review', 'finished', 'request'] as const)[i % 4];
      send(a, 'shell', {
        thread: {
          ...s,
          updatedAt: t,
          unread: i % 3 === 0,
          archived: i % 7 === 0,
          run: kind === 'working' ? 'working' : 'idle',
          attention: kind === 'working' ? { kind, at: t, startedAt: t } : kind === 'review' ? { kind, at: t } : { kind: 'finished', at: t },
        },
      });
      expect(ours()).toEqual(scan());
    }
    send(a, 'shell.gone', { id: ids[0] });
    expect(ours()).toEqual(scan());
  });
});

describe('the Threads list follows its shells, its folds and its filter', () => {
  it('pinning, archiving, a fold opened and a project chosen each show at once', async () => {
    const a = await app('big');
    const rows = () => a.threadRows();
    const pinnedRows = () => {
      const r = rows();
      const i = r.findIndex((x) => x.id === 'h:pinned');
      if (i < 0) return [];
      const out: string[] = [];
      for (let k = i + 1; k < r.length && r[k].type === 'row'; k++) out.push(r[k].id);
      return out;
    };
    const was = pinnedRows();
    const id = [...a.all].reverse().find((x) => !a.shells.get(x)?.archived && !a.shells.get(x)?.pinned)!;
    const s = plain(a.shells.get(id)!);
    send(a, 'shell', { thread: { ...s, pinned: true } });
    expect(rows()[0].id).toBe('h:pinned');
    expect(pinnedRows()).toEqual(expect.arrayContaining([...was, id]));
    expect(pinnedRows().length).toBe(was.length + 1);
    send(a, 'shell', { thread: { ...s, pinned: false, archived: true } });
    const arch = rows().find((r) => r.id === 'h:arch');
    expect(arch).toBeTruthy();
    expect(rows().some((r) => r.type === 'row' && r.id === id)).toBe(false);
    a.flipped.add('arch');
    expect(rows().some((r) => r.type === 'row' && r.id === id)).toBe(true);
    a.flipped.delete('arch');
    const p = a.projects[0].id;
    a.filter = { projectId: p };
    const shown = rows().filter((r) => r.type === 'row').map((r) => r.id);
    expect(shown.length).toBeGreaterThan(0);
    for (const x of shown) expect(a.shells.get(x)?.projectId).toBe(p);
    a.filter = null;
    expect(rows().filter((r) => r.type === 'row').length).toBeGreaterThan(shown.length);
    a.dispose();
  });
});

describe("a reply's steps", () => {
  it('end as the engine sent them, whether merged step by step or by a step event', async () => {
    const a = await app();
    const id = [...a.shells.keys()][0];
    a.select(id, 'thread');
    for (let i = 0; i < 200 && !a.detail?.loaded; i++) await new Promise((r) => setTimeout(r, 5));
    const v = a.detail!;
    expect(v.loaded).toBe(true);
    const t = Date.now();
    const step = (i: number, extra: Partial<P.Step> = {}): P.Step => ({ id: 's' + i, kind: 'run', state: 'running', startedAt: t + i, command: 'npm test ' + i, output: ['a'], ...extra });
    const e: P.AgentEntry = { type: 'agent', id: 'e-r23t', at: t, agentId: 'claude', state: 'working', text: '', steps: [step(0), step(1), step(2)] };
    send(a, 'entry', { threadId: id, entry: plain(e) });
    const got = () => plain(v.entries.find((x) => x.id === 'e-r23t')) as P.AgentEntry;
    expect(got()).toEqual(e);
    // A step event on a known step and on a new one.
    send(a, 'step', { threadId: id, entryId: e.id, step: step(1, { state: 'ok', ms: 40 }) });
    send(a, 'step', { threadId: id, entryId: e.id, step: step(3) });
    send(a, 'step.output', { threadId: id, entryId: e.id, stepId: 's3', lines: ['b', 'c'] });
    expect(got().steps.map((s: P.Step) => [s.id, s.state, s.output?.length])).toEqual([['s0', 'running', 1], ['s1', 'ok', 1], ['s2', 'running', 1], ['s3', 'running', 3]]);
    // The whole reply again (a split or the end): steps changed, one lost a field, two more.
    const whole: P.AgentEntry = { ...e, state: 'done', text: 'Done.', steps: [step(0, { state: 'ok' }), { ...step(1, { state: 'ok', ms: 40 }), output: undefined }, step(2), step(3, { output: ['a', 'b', 'c'] }), step(4), step(5)] };
    send(a, 'entry', { threadId: id, entry: plain(whole) });
    expect(got()).toEqual(plain(whole));
    // Steps that are not the ones shown (another order): replaced whole, and step events find them after.
    const other: P.AgentEntry = { ...whole, steps: [step(9), step(8)] };
    send(a, 'entry', { threadId: id, entry: plain(other) });
    expect(got()).toEqual(plain(other));
    send(a, 'step', { threadId: id, entryId: e.id, step: step(8, { state: 'failed' }) });
    expect(got().steps.map((s: P.Step) => [s.id, s.state])).toEqual([['s9', 'running'], ['s8', 'failed']]);
    // Fewer steps than shown: replaced whole.
    send(a, 'entry', { threadId: id, entry: plain({ ...whole, steps: [step(9)] }) });
    expect(got().steps.map((s: P.Step) => s.id)).toEqual(['s9']);
    a.dispose();
  });
});

describe('the clock for ages', () => {
  it('moves with the second clock once a minute has passed, and on the clock being asked again', async () => {
    const a = await app();
    const t0 = a.minute;
    a.tickClock(t0 + 1000);
    expect(a.now).toBe(t0 + 1000);
    expect(a.minute).toBe(t0);
    a.tickClock(t0 + 59_000);
    expect(a.minute).toBe(t0);
    a.tickClock(t0 + 60_000);
    expect(a.minute).toBe(t0 + 60_000);
    // A clock put back moves it at once.
    a.tickClock(t0);
    expect(a.minute).toBe(t0);
    a.dispose();
  });
});
