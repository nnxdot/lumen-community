// Round 26, lane boat (Sam's 30): the built-in add-on Boat sandboxes, against the stand-in engine (mock/boat.ts),
// which answers as crates/lumen-engine/src/addons/boat/ does and never runs boat. The engine's own reading of boat
// and of the agents' steps is tested in Rust (boat/seen.rs, boat/read.rs, boat/mod.rs).
import { describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { boatWorld, handle } from '../src/lib/engine/mock/boat';
import { App } from '../src/lib/state/app.svelte';
import { boatOf } from '../src/lib/boat/store.svelte';
import { readBoat, BOAT_METHODS } from '../src/lib/protocol/schema-boat';
import { check } from '../src/lib/protocol/schema';
import { currentStep, displayCommand, progress } from '../src/lib/boat/activity';
import { cardLine, runLine, stoppedLine } from '../src/lib/boat/lines';
import { upFor, usd } from '../src/lib/words-r26-boat';
import { builtIn } from '../src/lib/addons-manage/builtin';
import type { BoatSandbox, BoatState } from '../src/lib/protocol/types-boat';

const DIR = join(__dirname, '../src/lib/boat');
const M = 60_000;
const until = async (f: () => boolean, ms = 3000) => {
  const t0 = Date.now();
  while (!f()) {
    if (Date.now() - t0 > ms) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 2));
  }
};
async function app(scene?: string, guest = false) {
  const w = world('demo');
  if (scene) boatWorld(w, scene);
  const a = new App(new MockEngine(w, { still: true, speed: 0, guest }));
  await a.connect();
  flushSync();
  return a;
}

describe('the state as the engine sends it', () => {
  it('reads what lumen-proto writes, and nothing that is not a state', () => {
    // The same object as lumen-proto/src/boat.rs's round-trip test.
    const v = {
      on: true, found: true, readAt: 5,
      sandboxes: [{ id: 'bx_23456789', name: 'import-test', state: 'running', running: true, size: 'default', vcpu: 4, memoryGb: 8, since: 1, stopsAt: 9, dollars: 0.01, desktop: true, threads: ['t1'] }],
      threads: { t1: 'bx_23456789' }, steps: { t1: { s1: 'bx_23456789' } }, opens: { t1: { s0: 'bx_23456789' } },
      month: { used: 4.12, of: 20 },
    };
    expect(check(BOAT_METHODS['addon.boat']!.reply, v, true)).toEqual([]);
    expect(readBoat(v)?.sandboxes[0].name).toBe('import-test');
    expect(readBoat({ on: true })).toBeNull();
    expect(readBoat('nope')).toBeNull();
    // A newer engine's field passes.
    expect(readBoat({ ...v, later: 1 })).not.toBeNull();
  });
});

describe('the words of a sandbox', () => {
  const now = 1_800_000_000_000;
  const run: BoatSandbox = { id: 'bx_23456789', name: 'import-test', state: 'running', running: true, vcpu: 4, memoryGb: 8, since: now - 12 * M, dollars: 0.01, stopsAt: now + 55 * M };
  it('says size, time and cost as the drawing does', () => {
    expect(cardLine(run, now)).toBe('4 vCPU · 8 GB · running 12m · $0.01 so far');
    expect(runLine(run, 'Run the import · Claude Code', now)).toBe('Run the import · Claude Code · 12m · $0.01 · stops by itself in 55m');
    expect(runLine({ ...run, since: now - 185 * M, dollars: undefined, stopsAt: undefined }, undefined, now)).toBe('No thread is using it · 3h 05m');
    const st: BoatSandbox = { ...run, state: 'archived', running: false, stoppedAt: now - 26 * 60 * M, keptUntil: Date.UTC(2026, 11, 20, 12) };
    expect(stoppedLine(st, now)).toBe('Stopped 1d ago · its disk is kept until 20 Dec');
    expect(stoppedLine({ ...st, state: 'archiving' }, now)).toBe('Stopping');
    expect([upFor(30_000), upFor(61 * M), upFor(50 * 60 * M)]).toEqual(['1m', '1h 01m', '2d 2h']);
    expect([usd(0.004), usd(4.125), usd(1204)]).toEqual(['<$0.01', '$4.13', '$1,204']);
  });
});

describe('the stand-in', () => {
  it('is off without a scene, and never answers a sandbox it does not have', async () => {
    const w = world('demo') as Parameters<typeof handle>[0]['w'];
    const x = { w, emit: () => {} };
    expect(handle(x, 'addon.boat', {})).toMatchObject({ on: false, found: false, sandboxes: [] });
    boatWorld(w, 'running');
    expect(() => handle(x, 'addon.boat.stop', { id: '; rm -rf ~' })).toThrow(/no sandbox/);
  });
  it('stops one and says the new state', async () => {
    const w = world('demo') as Parameters<typeof handle>[0]['w'];
    boatWorld(w, 'running');
    const said: unknown[] = [];
    handle({ w, emit: (_e: string, d: unknown) => said.push(d) } as never, 'addon.boat.stop', { id: 'bx_23456789' });
    await until(() => said.length > 0);
    const s = (said[0] as { data: BoatState }).data;
    expect(s.sandboxes.find((x) => x.id === 'bx_23456789')).toMatchObject({ running: false, state: 'archived' });
  });
});

describe('what the screens read', () => {
  it('puts the thread in its sandbox, marks the steps inside and the one that started it', async () => {
    const a = await app('running');
    const st = boatOf(a);
    const off = st.hold();
    await until(() => !!st.s);
    expect(st.shown).toBe(true);
    expect(st.forThread('t-boat')?.name).toBe('import-test');
    expect(st.stepIn('t-boat', 's-boat-3')?.id).toBe('bx_23456789');
    expect(st.stepIn('t-boat', 's-boat-1')).toBeUndefined();
    expect(st.openedAt('t-boat', 's-boat-1')?.name).toBe('import-test');
    expect([st.running.length, st.stopped.length]).toEqual([2, 1]);
    // Stop: the state that follows moves it to Stopped.
    await st.stop('bx_23456789');
    await until(() => st.running.length === 1);
    expect(st.forThread('t-boat')?.running).toBe(false);
    off();
  });
  it('reads the state once the connection is open, when a piece was on screen before it (the bottom bar key)', async () => {
    const w = world('demo');
    boatWorld(w, 'running');
    const a = new App(new MockEngine(w, { still: true, speed: 0 }));
    const st = boatOf(a);
    const off = st.hold();
    await a.connect();
    await until(() => st.shown);
    expect(st.forThread('t-boat')?.name).toBe('import-test');
    off();
  });
  it('shows nothing when the add-on is off, boat is missing, or the connection is a guest', async () => {
    for (const [scene, guest] of [['off', false], ['missing', false], [undefined, false], ['running', true]] as const) {
      const a = await app(scene, guest);
      const st = boatOf(a);
      const off = st.hold();
      await new Promise((r) => setTimeout(r, 20));
      expect(st.shown, `${scene} ${guest}`).toBe(false);
      expect(st.forThread('t-boat')).toBeUndefined();
      expect(st.running).toEqual([]);
      off();
    }
  });
});

describe('the pieces keep to the rules', () => {
  const sources = readdirSync(DIR).map((f) => [f, readFileSync(join(DIR, f), 'utf8')] as const);
  it('call only the boat methods, through the store', () => {
    for (const [f, s] of sources) {
      const calls = [...s.matchAll(/engine\.call\(\s*'([^']+)'/g)].map((m) => m[1]);
      expect(calls.every((c) => c.startsWith('addon.boat')), f).toBe(true);
      if (f !== 'store.svelte.ts') expect(calls, f).toEqual([]);
    }
  });
  it('offer Desktop only on the computer itself, and Stop only after asking', () => {
    const keys = readFileSync(join(DIR, 'BoatKeys.svelte'), 'utf8');
    expect(keys).toMatch(/\{#if !app\.client && sb\.desktop\}/);
    expect(keys).toMatch(/onclick=\{\(\) => ask\(true\)\}>[^\n]*\{WB\.stop\}/);
    expect(keys).toMatch(/bt-stopyes[^>]*onclick=\{stop\}/);
  });
  it('draw icons through Icon only, with no colour of their own', () => {
    for (const [f, s] of sources) {
      expect(s, f).not.toMatch(/<svg|#[0-9a-f]{3,8}\b(?![\w-])|rgb\(|hsl\(/i);
    }
  });
  it('know the built-in add-on by its id, its origin and its author', () => {
    expect(builtIn({ id: 'boat', origin: 'mine', author: 'Lumen' })).toBe(true);
    expect(builtIn({ id: 'boat', origin: 'imported', author: 'Lumen' })).toBe(false);
    expect(builtIn({ id: 'boat', origin: 'mine', author: 'Sam' })).toBe(false);
  });
});

describe('Boat sandbox activity', () => {
  it('reads explicit counts and percentages without inventing totals', () => {
    expect(progress('Imported 41,200 of 96,000 rows')?.percent).toBeCloseTo(42.9167);
    expect(progress('2/8 tests')).toEqual({ label: '2 / 8 tests', percent: 25 });
    expect(progress('Building (10.5%)')?.percent).toBe(10.5);
    for (const s of ['10/12/2026', '0 of 0 rows', '4 of 3 rows', '101%', 'No progress', '3/8', undefined]) {
      expect(progress(s)).toBeUndefined();
    }
  });
  it('only reads active mapped commands in the selected sandbox', () => {
    const w = world('demo') as Parameters<typeof handle>[0]['w'];
    boatWorld(w, 'running');
    const { entries } = w.threads[0];
    const s = w.boat!;
    const sb = s.sandboxes[0];
    const step = currentStep(entries, s.steps['t-boat'], sb)!;
    expect(displayCommand(step.command!)).toBe('npm run import -- --all');
    expect(currentStep(entries, s.steps['t-boat'], s.sandboxes[1])).toBeUndefined();
    step.state = 'ok';
    expect(currentStep(entries, s.steps['t-boat'], sb)).toBeUndefined();
  });
  it('gets just one live command without opening a thread and discards it on Stop', async () => {
    const a = await app('running');
    const st = boatOf(a);
    const off = st.hold();
    await until(() => st.shown);
    const id = st.running[0].id;
    expect(await st.activity(id, 't-boat')).toEqual({command: 'boat exec import-test -- npm run import -- --all', line: 'Imported 41,200 of 96,000 rows'});
    expect(await st.activity(st.running[1].id, 't-boat')).toEqual({});
    await st.stop(id);
    await until(() => st.running.length === 1);
    expect(await st.activity(id, 't-boat')).toEqual({});
    off();
  });
});
