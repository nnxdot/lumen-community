// Round 5, lane p4 (docs/reports/R5-P4.md): usage with every window (65), through the client: the windows the engine
// sends cross into the app as they are (a model's own week, when they were read, an agent with no limit), the tightest
// of them is the one figure beside an agent, and the full view's times are worded from them. And the rows that move
// in a list (74): which rows moved.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { EVENTS, Usage, check } from '../src/lib/protocol/schema';
import { hasUsage, leftOf, tightest, usageKind, windowsOf } from '../src/lib/usage';
import { WU } from '../src/lib/words-usage';
import { WUV } from '../src/lib/words-usage-view';
import { movedKeys } from '../src/lib/motion/arrivals.svelte';
import type { Usage as U } from '../src/lib/protocol/types';

const DIR = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../fixtures/protocol');
const read = (f: string) => JSON.parse(fs.readFileSync(path.join(DIR, f), 'utf8'));

describe('usage through the client', () => {
  it('reads the engine\'s usage with a model\'s week, when it was read, and an agent that reports no limit', () => {
    const u = read('usage.json') as U;
    expect(check(Usage, u, true)).toEqual([]);
    expect(u.windows.map((w) => [w.name, w.model ?? null])).toEqual([['5h', null], ['week', null], ['week', 'opus']]);
    expect(typeof u.readAt).toBe('number');
    const none = read('usage.no-limits.json') as U;
    expect(check(Usage, none, true)).toEqual([]);
    expect(usageKind(none)).toBe('none');
    expect(usageKind(read('usage.unreadable.json'))).toBe('first-run');
    // An engine from before round 5 sends neither field, and a newer one may name a window this app does not know.
    expect(check(Usage, { agentId: 'claude', readable: true, windows: [{ name: '5h', usedPct: 3 }] }, true)).toEqual([]);
    const tol = read('tolerant/usage.json') as U;
    expect(check(Usage, tol, false)).toEqual([]);
    expect(windowsOf(tol)).toEqual([]);
    expect(usageKind(tol)).toBe('none');
  });

  it('the MockEngine sends every case once: three windows, two, a month, no limit, not yet run', async () => {
    const e = new MockEngine(world('demo'), { still: true, speed: 0 });
    const got: unknown[] = [];
    e.listen((f) => f.event === 'usage' && got.push(f));
    await e.hello({ token: 't', client: { name: 'test', version: '0' } });
    const snap = await e.sync();
    const by = (id: string) => snap.usage.find((x) => x.agentId === id)!;
    expect(windowsOf(by('claude')).length).toBe(3);
    expect(windowsOf(by('codex')).length).toBe(2);
    expect(windowsOf(by('cursor')).map((w) => w.name)).toEqual(['month']);
    expect(usageKind(by('opencode'))).toBe('none');
    expect(usageKind(by('muse'))).toBe('none');
    for (const u of snap.usage) expect(check(Usage, u, true)).toEqual([]);
    await e.call('usage.refresh', {});
    await new Promise((r) => setTimeout(r, 5));
    expect(got.length).toBe(1);
    expect(check(EVENTS.usage, (got[0] as { data: unknown }).data, true)).toEqual([]);
  });

  it('the tightest limit is the window with the least left, a model\'s week included; the shorter on a tie', () => {
    const u: U = { agentId: 'claude', readable: true, windows: [{ name: '5h', usedPct: 38 }, { name: 'week', usedPct: 66 }, { name: 'week', usedPct: 82, model: 'opus' }] };
    expect(tightest(u)).toMatchObject({ left: 18, window: { model: 'opus' } });
    expect(WU.short(tightest(u)!.window)).toBe('Opus');
    expect(WU.short({ name: '5h', usedPct: 1 })).toBe('5 h');
    expect(tightest({ ...u, windows: [{ name: '5h', usedPct: 50 }, { name: 'week', usedPct: 50 }] })?.window.name).toBe('5h');
    expect(tightest({ ...u, readable: false })).toBeNull();
    expect(tightest(undefined)).toBeNull();
    expect(leftOf({ name: 'week', usedPct: 100.4 })).toBe(0);
    expect(leftOf({ name: 'week', usedPct: -0.4 })).toBe(100);
    expect(WUV.long({ name: 'week', usedPct: 1, model: 'opus' })).toBe('Week, Opus');
    expect(WUV.long({ name: '5h', usedPct: 1 })).toBe('5 hours');
  });

  it('words when a window resets and when the figures were read, from the time it is drawn', () => {
    const now = new Date(2026, 10, 24, 17, 30).getTime();
    expect(WUV.resets(now + (2 * 60 + 10) * 60_000, now)).toMatch(/^resets in 2 h 10 m, at \d{1,2}:40/);
    expect(WUV.resets(now + 40 * 60_000, now)).toMatch(/^resets in 40 m, at /);
    expect(WUV.resets(new Date(2026, 10, 26, 9, 0).getTime(), now)).toMatch(/^resets Thursday \d{1,2}:00/);
    expect(WUV.resets(new Date(2026, 11, 1).getTime(), now)).toMatch(/^resets 1 December$|^resets December 1$/);
    expect(WUV.resets(new Date(2026, 10, 28).getTime(), now)).toMatch(/^resets 28 November$|^resets November 28$/);
    expect(WUV.resets(now - 1, now)).toBeNull();
    expect(WUV.resets(undefined, now)).toBeNull();
    expect(WUV.read(now - 20_000, now)).toBe('Read just now');
    expect(WUV.read(now - 2 * 60_000, now)).toBe('Read 2 minutes ago');
    expect(WUV.read(now - 60 * 60_000, now)).toBe('Read 1 hour ago');
    expect(WUV.read(undefined, now)).toBeNull();
  });
});

describe('rows that move in a list (74)', () => {
  it('a row that moves past others is the one that moved; rows shifted by an arrival did not', () => {
    expect(movedKeys(['a', 'b', 'c', 'd'], ['a', 'b', 'c', 'd'])).toEqual([]);
    expect(movedKeys(['a', 'b', 'c', 'd'], ['n', 'a', 'b', 'c', 'd'])).toEqual([]);
    expect(movedKeys(['a', 'b', 'c', 'd'], ['d', 'a', 'b', 'c'])).toEqual(['d']);
    expect(movedKeys(['a', 'b', 'c', 'd'], ['a', 'c', 'd'])).toEqual([]);
    expect(movedKeys(['a', 'b', 'c', 'd', 'e'], ['b', 'a', 'd', 'c', 'e']).length).toBe(2);
  });
});

it('keeps reported limits visible even when every window resets to 100% left', () => {
  const empty: U = { agentId: 'codex', readable: true, windows: [{ name: '5h', usedPct: 0 }] };
  expect(hasUsage(empty)).toBe(true);
  expect(hasUsage({ ...empty, windows: [{name:'week',usedPct:0},{name:'month',usedPct:0}] })).toBe(true);
  expect(hasUsage({ ...empty, readable:false })).toBe(false);
  const active: U = { ...empty, windows: [...empty.windows, { name: 'week', usedPct: 0.1 }] };
  expect(hasUsage(active)).toBe(true);
  expect(hasUsage({ ...active, readable: false })).toBe(false);
  expect(hasUsage({ ...empty, windows: [] })).toBe(false);
});
