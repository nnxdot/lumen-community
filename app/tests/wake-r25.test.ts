// Round 25, lane wake (docs/reports/R25-WAKE.md): a helper's news told to the thread's agent by Lumen, drawn as a
// small Lumen line (wake/HelpersToldLine.svelte), and the thread that waits on its helpers after its turn ended
// (wake/HelpersWait.svelte). The engine's own behaviour is checked in crates/lumen-engine/tests/wake_r25.rs; here the
// words, the rule for the waiting line, the fixture's shape and the MockEngine's demo.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { App } from '../src/lib/state/app.svelte';
import { world } from '../src/lib/engine/mock/sets';
import { toldText, waitsOnHelpers } from '../src/lib/wake/wait';
import { NoticeEntry } from '../src/lib/protocol/schema';
import { WWK } from '../src/lib/words-r25-wake';
import { W } from '../src/lib/words';
import type * as P from '../src/lib/protocol/types';

const fixture = (): P.NoticeEntry => JSON.parse(fs.readFileSync(path.join(__dirname, '../../fixtures/protocol/entry.notice.helpers-told.json'), 'utf8'));
const shell = (x: Partial<P.ThreadShell>): P.ThreadShell => ({ id: 't1', run: 'idle', attention: { kind: 'finished', at: 1 }, ...x }) as P.ThreadShell;

describe('the helpers-told line', () => {
  it('names each helper and how it stood, then who was told', () => {
    expect(toldText(fixture(), 'Claude Code')).toBe('Gemini finished · Gemini 2 waits for you · Codex on workpc failed · told Claude Code');
  });
  it('names stopped helpers without claiming success or a pending question', () => {
    const e: P.NoticeEntry = { type: 'notice', id: 'n', at: 1, notice: 'helpers-told',
      helpers: [{ name: 'Gemini', outcome: 'stopped', threadId: 'helper', computer: 'desk' }] };
    const errors: string[] = [];
    NoticeEntry(e, 'notice', { strict: true, errors });
    expect(errors).toEqual([]);
    expect(toldText(e, 'Codex')).toBe('Gemini on desk stopped · told Codex');
  });
  it('one helper reads as a short line', () => {
    const e: P.NoticeEntry = { type: 'notice', id: 'n', at: 1, notice: 'helpers-told', helpers: [{ name: 'Gemini', outcome: 'finished' }] };
    expect(toldText(e, 'Claude Code')).toBe('Gemini finished · told Claude Code');
  });
  it("a notice without its helpers says the engine's own sentence, and an old app's notice words say it too", () => {
    const e: P.NoticeEntry = { type: 'notice', id: 'n', at: 1, notice: 'helpers-told', detail: 'Gemini finished. Lumen told Claude Code.' };
    expect(toldText(e, 'Claude Code')).toBe('Gemini finished. Lumen told Claude Code.');
    expect(toldText({ ...e, detail: undefined }, 'Codex')).toBe('told Codex');
    expect(W.notice('helpers-told', { detail: e.detail })).toBe('Gemini finished. Lumen told Claude Code.');
  });
  it('an outcome an engine adds later reads as finished, never blank', () => {
    expect(WWK.outcome('later' as P.HelperOutcome)).toBe('finished');
  });
});

describe('waiting on its helpers', () => {
  const waiting = shell({ run: 'idle', attention: { kind: 'working', at: 1, startedAt: 1 }, waitingOn: { agents: 2, since: 1 } });
  it('shows under the last reply while the thread is idle and its helpers work', () => {
    expect(waitsOnHelpers(waiting, 'a2', 'a2')?.agents).toBe(2);
    expect(WWK.waiting(2)).toBe('Waiting on 2 helpers');
    expect(WWK.waiting(1)).toBe('Waiting on its helper');
  });
  it('not under an older reply, not while a turn works, not once it is done', () => {
    expect(waitsOnHelpers(waiting, 'a2', 'a1')).toBeUndefined();
    expect(waitsOnHelpers({ ...waiting, run: 'working' }, 'a2', 'a2')).toBeUndefined();
    expect(waitsOnHelpers({ ...waiting, attention: { kind: 'finished', at: 2 } }, 'a2', 'a2')).toBeUndefined();
    expect(waitsOnHelpers({ ...waiting, waitingOn: { commands: 1, since: 1 } }, 'a2', 'a2')).toBeUndefined();
  });
});

describe('the MockEngine demo', () => {
  const connect = async (m: MockEngine) => {
    const a = new App(m);
    await a.connect();
    flushSync();
    return a;
  };
  const until = async (f: () => boolean | Promise<boolean>, ms = 3000) => {
    const t0 = Date.now();
    while (!(await f())) {
      if (Date.now() - t0 > ms) throw new Error('timed out');
      await new Promise((r) => setTimeout(r, 2));
    }
  };
  it('a helper that ends wakes the agent: waiting on it, then a Lumen notice and a turn of its own', async () => {
    const m = new MockEngine(world('demo'), { speed: 0 });
    const shells: P.ThreadShell[] = [];
    m.listen((f) => void (f.event === 'shell' && shells.push(structuredClone(f.data.thread))));
    await connect(m);
    const { threadId } = await m.call('thread.create', { agentId: 'claude', text: 'Ask a helper to check the change', access: 'fullAccess' } as P.Params<'thread.create'>);
    const entries = async () => (await m.call('thread.open', { id: threadId })).entries as P.Entry[];
    await until(async () => (await entries()).some((e) => e.type === 'notice' && e.notice === 'helpers-told') && (await entries()).at(-1)?.type === 'agent' && ((await entries()).at(-1) as P.AgentEntry).state === 'done');
    const es = await entries();
    // Her message, the reply, the notice, the reply to it; one message of hers.
    expect(es.filter((e) => e.type === 'user')).toHaveLength(1);
    const n = es.find((e): e is P.NoticeEntry => e.type === 'notice' && e.notice === 'helpers-told')!;
    expect(n.helpers?.[0]).toMatchObject({ name: 'Codex', outcome: 'finished' });
    expect(es.indexOf(n)).toBeGreaterThan(es.findIndex((e) => e.type === 'agent'));
    // Between the two, the thread waited on its helper, idle.
    expect(shells.some((s) => s.id === threadId && s.run === 'idle' && s.attention.kind === 'working' && s.waitingOn?.agents === 1)).toBe(true);
    const last = shells.filter((s) => s.id === threadId).at(-1)!;
    expect(last.waitingOn).toBeUndefined();
    expect(last.attention.kind).not.toBe('working');
    m.settleAll();
  });
  it('after her Stop there is no wake, even with the thread idle and its helper still working', async () => {
    const m = new MockEngine(world('demo'), { speed: 0.05 });
    const a = await connect(m);
    const { threadId } = await m.call('thread.create', { agentId: 'claude', text: 'Ask a helper to check the change', access: 'fullAccess' } as P.Params<'thread.create'>);
    const shellOf = () => a.shells.get(threadId)!;
    await until(() => !!shellOf()?.waitingOn);
    await m.call('thread.stop', { id: threadId });
    await until(() => !shellOf().waitingOn);
    expect(shellOf().attention.kind).not.toBe('working');
    await new Promise((r) => setTimeout(r, 400));
    const es = (await m.call('thread.open', { id: threadId })).entries as P.Entry[];
    expect(es.some((e) => e.type === 'notice' && e.notice === 'helpers-told')).toBe(false);
    m.settleAll();
  });
});
