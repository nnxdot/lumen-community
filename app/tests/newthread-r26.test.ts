// Round 26 (lane newthread): her stars (Sam's 6), Devin's model never among the older ones (Sam's 7), and what the
// empty New thread's agent tile says (Sam's 24).
import { describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { groupModels } from '../src/lib/words-compose';
import { currentAndOlder } from '../src/lib/newthread/model-groups';
import { agentStarred, anyStars, modelStarred, tidyStars, toggleAgent, toggleModel } from '../src/lib/newthread/stars';
import { setStars, starsOf } from '../src/lib/newthread/stars.svelte';
import { tileFacts } from '../src/lib/newthread/empty-facts';
import { Settings } from '../src/lib/protocol/schema';
import type { Agent, Usage } from '../src/lib/protocol/types';

describe('her stars', () => {
  it('are kept trimmed, once each, in her order, and refused when an id cannot be one', () => {
    expect(tidyStars({ models: [{ agent: ' claude ', model: 'opus' }, { agent: 'claude', model: 'opus ' }], agents: ['devin', 'devin '] })).toEqual({ models: [{ agent: 'claude', model: 'opus' }], agents: ['devin'] });
    expect(tidyStars({ agents: [''] })).toBeNull();
    expect(tidyStars({ models: [{ agent: 'a', model: 'x\ny' }] })).toBeNull();
    expect(tidyStars({ agents: Array.from({ length: 101 }, (_, i) => `a${i}`) })).toBeNull();
    expect(tidyStars({})).toEqual({});
  });
  it('go on and off, a new one last', () => {
    let f = toggleModel(undefined, 'claude', 'opus');
    f = toggleModel(f, 'codex', 'sol');
    f = toggleAgent(f, 'devin');
    expect(f.models).toEqual([{ agent: 'claude', model: 'opus' }, { agent: 'codex', model: 'sol' }]);
    expect(modelStarred(f, 'codex', 'sol') && agentStarred(f, 'devin') && anyStars(f)).toBe(true);
    f = toggleModel(toggleModel(f, 'claude', 'opus'), 'codex', 'sol');
    f = toggleAgent(f, 'devin');
    expect(anyStars(f)).toBe(false);
  });
  it('are kept in her settings where the engine keeps them, and the settings still pass their check', async () => {
    const a = new App(new MockEngine(world('demo'), { still: true, speed: 0 }));
    await a.connect();
    flushSync();
    expect(a.has('favourites')).toBe(true);
    expect(anyStars(starsOf(a))).toBe(false);
    await setStars(a, toggleModel(starsOf(a), 'claude', 'claude-opus-5-5'));
    expect(a.settings?.favourites).toEqual({ models: [{ agent: 'claude', model: 'claude-opus-5-5' }] });
    const got = await a.engine.call('settings.get', {});
    expect(got.settings.favourites).toEqual({ models: [{ agent: 'claude', model: 'claude-opus-5-5' }] });
    const c = { strict: true, errors: [] as string[] };
    Settings(got.settings, 'settings', c);
    expect(c.errors).toEqual([]);
    await setStars(a, {});
    expect(a.settings?.favourites).toBeUndefined();
    a.dispose();
  });
});

describe("Devin's models (Sam's 7)", () => {
  // Devin lists SWE-2.1 beside SWE-2, and says it is on SWE-2 (`swe-2-high`).
  const devin = [
    { id: 'adaptive', name: 'Adaptive' },
    { id: 'claude-opus-5-5-medium', name: 'Claude Opus 5.5' },
    { id: 'claude-opus-5-medium', name: 'Claude Opus 5' },
    { id: 'swe-2-high', name: 'SWE-2' },
    { id: 'swe-2-1-medium', name: 'SWE-2.1' },
  ];
  it('read by their names alone, the model Devin is on was among the older ones (the cause)', () => {
    expect(groupModels(devin).older.map((m) => m.id)).toContain('swe-2-high');
  });
  it('the model the agent says it is on is current, in the engine order; the rest as before', () => {
    const g = currentAndOlder(devin, 'swe-2-high');
    expect(g.current.map((m) => m.id)).toEqual(['adaptive', 'claude-opus-5-5-medium', 'swe-2-high', 'swe-2-1-medium']);
    expect(g.older.map((m) => m.id)).toEqual(['claude-opus-5-medium']);
    expect(currentAndOlder(devin, 'claude-opus-5-5-medium')).toEqual(groupModels(devin));
    expect(currentAndOlder(devin)).toEqual(groupModels(devin));
  });
});

describe("the empty New thread's agent tile (Sam's 24)", () => {
  const now = Date.UTC(2026, 11, 6, 12);
  const agent = (id: string, over: Partial<Agent> = {}) => ({ id, name: id === 'claude' ? 'Claude Code' : id, installed: true, models: [], access: {}, can: [], ...over }) as unknown as Agent;
  const usage = (agentId: string, usedPct: number, over: Partial<Usage> = {}): Usage => ({ agentId, readable: true, windows: [{ name: 'week', usedPct, resetsAt: now + (7 * 60 + 56) * 60_000 }], ...over });
  it('says what is left and when it resets, low in red', () => {
    const f = tileFacts([usage('claude', 98)], agent('claude'), false, now);
    expect(f).toEqual({ line: '2% left this week · resets in 7h 56m', left: 2, low: true });
    expect(tileFacts([usage('claude', 40)], agent('claude'), false, now).low).toBe(false);
  });
  it('says what it can where there is no limit to read', () => {
    expect(tileFacts([{ agentId: 'x', readable: true, windows: [], noLimits: true }], agent('x'), false, now).line).toMatch(/no limits/);
    expect(tileFacts([], agent('codex', { apiKey: { name: 'OPENAI_API_KEY' } } as Partial<Agent>), false, now).line).toBe('Pays by use with an API key');
    expect(tileFacts([usage('claude', 10)], agent('claude'), true, now)).toEqual({ line: "Lumen can't read Claude Code's limits from here", left: null, low: false });
  });
});

describe("where each model comes from (Sam's 44)", () => {
  it('is said where an agent offers several providers, and found by the search', async () => {
    const { manyProviders } = await import('../src/lib/newthread/model-groups');
    const { matches } = await import('../src/lib/models-r12');
    const oc = [
      { id: 'openrouter/moonshotai/kimi-k3', name: 'Kimi K3', provider: 'OpenRouter' },
      { id: 'opencode-go/kimi-k3', name: 'Kimi K3', provider: 'OpenCode Go' },
    ];
    expect(manyProviders(oc)).toBe(true);
    expect(manyProviders([oc[0], { id: 'openrouter/x', name: 'X', provider: 'OpenRouter' }])).toBe(false);
    expect(manyProviders([{ id: 'claude-opus-5-5', name: 'Opus 5.5' }, { id: 'sonnet-5-5', name: 'Sonnet 5.5' }])).toBe(false);
    expect(manyProviders([{ id: 'zen/a', name: 'A' }, { id: 'go/b', name: 'B' }])).toBe(true);
    expect(matches(oc[0], 'openrouter')).toBe(true);
    expect(matches(oc[1], 'openrouter')).toBe(false);
  });
});

describe("another tab while New thread is open (Sam's 47)", () => {
  for (const layout of ['computer', 'fold', 'phone'] as const) {
    it(`leaves New thread for that tab's own view (${layout}), her words kept as a draft`, async () => {
      const store = new Map<string, string>();
      (globalThis as { localStorage?: Storage }).localStorage ??= { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, String(v)), removeItem: (k: string) => void store.delete(k), clear: () => store.clear(), key: () => null, length: 0 } as Storage;
      const { findDraft, syncDraft } = await import('../src/lib/state/drafts.svelte');
      const a = new App(new MockEngine(world('demo'), { still: true, speed: 0 }));
      if (layout !== 'computer') a.setLayout(layout);
      await a.connect();
      flushSync();
      for (const go of [() => a.setTab('changed'), () => a.setNav('threads'), () => a.setNav('schedules'), () => a.setFilter(null)]) {
        a.startNew();
        const key = a.newKey!;
        a.newThread!.text = 'Paged thread list';
        syncDraft(a);
        // The list already shows the selected thread (the case that kept New thread up).
        go();
        expect(a.newOpen).toBe(false);
        expect(findDraft(key)?.n.text).toBe('Paged thread list');
        a.openDraft(key);
        expect(a.newOpen && a.newThread?.text === 'Paged thread list').toBe(true);
        a.back();
      }
      a.dispose();
    });
  }
});
