// Round 22 (lane usage, docs/reports/R22-USAGE.md): the Usage pop-up's blocks (U1). Tightest first, signed out before
// all; agents not read yet folded; round 23: no row for an agent with nothing to show (no limit, an API key); equal
// reset times said once; a group of models a run of its own; nothing from an agent this computer lacks.
import { describe, expect, it } from 'vitest';
import { u1 } from '../src/lib/usage-u1';
import { resetsLine, meterLabel } from '../src/lib/words-usage-view';
import type { Usage } from '../src/lib/protocol/types';

const now = new Date(2026, 11, 3, 12, 0).getTime();
const H = 3_600_000;
const ag = (over: Record<string, Partial<{ installed: boolean; plan: string; signedOut: boolean; apiKey: boolean }>>) => (id: string) =>
  over[id] ? { id, name: id.toUpperCase(), installed: true, ...over[id] } : undefined;

describe('u1', () => {
  it('orders blocks tightest first, signed out before all, and folds the rest', () => {
    const usage: Usage[] = [
      { agentId: 'codex', readable: true, readAt: now - 60_000, windows: [{ name: '5h', usedPct: 19, resetsAt: now + 3 * H }, { name: 'week', usedPct: 36, resetsAt: now + 100 * H }] },
      { agentId: 'claude', readable: true, readAt: now - 120_000, windows: [{ name: '5h', usedPct: 82, resetsAt: now + H }, { name: 'week', usedPct: 38, resetsAt: now + 90 * H }] },
      { agentId: 'claude~work', readable: false, windows: [] },
      { agentId: 'opencode', readable: false, windows: [] },
      { agentId: 'muse', readable: false, windows: [] },
      { agentId: 'api', readable: false, windows: [] },
      { agentId: 'acp', readable: true, windows: [], noLimits: true },
      { agentId: 'gone', readable: false, windows: [] },
    ];
    const v = u1(usage, ag({ codex: { plan: 'Plus' }, claude: { plan: 'Max' }, 'claude~work': { signedOut: true }, opencode: {}, muse: {}, api: { apiKey: true }, acp: {}, gone: { installed: false } }), now);
    expect(v.blocks.map((b) => `${b.kind}:${b.id}`)).toEqual(['out:claude~work', 'limits:claude', 'limits:codex']);
    expect(v.unused.map((a) => a.id)).toEqual(['opencode']);
    const c = v.blocks[1];
    expect(c.kind === 'limits' && c.left).toBe(18);
    expect(c.kind === 'limits' && c.acct).toBe('Max');
    expect(v.readAt).toBe(now - 60_000);
  });
  it('gives no row to an API-key account, Pi or an agent with no limit, nor folds them in (round 23)', () => {
    const usage: Usage[] = [
      { agentId: 'claude', readable: false, windows: [] },
      { agentId: 'pi', readable: false, windows: [], noLimits: true },
      { agentId: 'acp:goose', readable: true, windows: [], noLimits: true },
      { agentId: 'odd', readable: true, windows: [] },
    ];
    const v = u1(usage, ag({ claude: { apiKey: true }, pi: { apiKey: true }, 'acp:goose': {}, odd: {} }), now);
    expect(v.blocks).toEqual([]);
    expect(v.unused).toEqual([]);
  });
  it("shows an API-key account's limits where they were read (OpenCode Go on its key)", () => {
    const usage: Usage[] = [{ agentId: 'opencode', readable: true, readAt: now, windows: [{ name: '5h', usedPct: 62, resetsAt: now + 2 * H }, { name: 'week', usedPct: 20 }, { name: 'month', usedPct: 8 }] }];
    const v = u1(usage, ag({ opencode: { apiKey: true } }), now);
    expect(v.blocks.map((b) => b.kind === 'limits' && b.runs[0].meters.map((m) => m.label))).toEqual([['5 h', 'Week', 'Month']]);
    expect(v.blocks[0].kind === 'limits' && v.blocks[0].left).toBe(38);
  });
  it('keeps the engine order between equal figures', () => {
    const w = [{ name: '5h' as const, usedPct: 50 }];
    const v = u1([{ agentId: 'b', readable: true, windows: w }, { agentId: 'a', readable: true, windows: w }], ag({ a: {}, b: {} }), now);
    expect(v.blocks.map((b) => b.id)).toEqual(['b', 'a']);
  });
  it("shows nothing for the Demo agent unless it reported limits, nor for an agent this computer doesn't have", () => {
    const v = u1([{ agentId: 'fake', readable: false, windows: [] }, { agentId: 'x', readable: false, windows: [] }], ag({ fake: {}, x: { installed: false } }), now);
    expect(v.blocks).toEqual([]);
    expect(v.unused).toEqual([]);
  });
  it("makes each group of models a run, and says the groups' equal resets once", () => {
    const g = (group: string, models: string[]) => ({ group, model: group, groupModels: models });
    const usage: Usage[] = [
      {
        agentId: 'antigravity',
        readable: true,
        windows: [
          { name: '5h', usedPct: 0, resetsAt: now + 4 * H, ...g('Gemini models', ['a', 'b']) },
          { name: 'week', usedPct: 12, resetsAt: now + 50 * H, ...g('Gemini models', ['a', 'b']) },
          { name: '5h', usedPct: 0, resetsAt: now + 4 * H, ...g('Claude and GPT models', ['c']) },
          { name: 'week', usedPct: 50, resetsAt: now + 50 * H, ...g('Claude and GPT models', ['c']) },
        ],
      },
    ];
    const b = u1(usage, ag({ antigravity: {} }), now).blocks[0];
    if (b.kind !== 'limits') throw new Error(b.kind);
    expect(b.runs.map((r) => [r.group, r.models.length, r.meters.map((m) => m.label).join(' ')])).toEqual([
      ['Gemini models', 2, '5 h Week'],
      ['Claude and GPT models', 1, '5 h Week'],
    ]);
    expect(b.runs[0].resets).toBeNull();
    expect(b.runs[1].resets).toMatch(/^5 h resets in 4 h 00 m · week resets /);
    expect(b.left).toBe(50);
  });
});

describe('resetsLine', () => {
  it('says equal times once and a used-up window as out until', () => {
    const m = (name: '5h' | 'week', left: number, at: number, model?: string) => ({ w: { name, usedPct: 100 - left, resetsAt: at, ...(model ? { model } : {}) }, label: '', left });
    const line = resetsLine([m('5h', 18, now + 70 * 60_000), m('week', 62, now + 100 * H), m('week', 40, now + 100 * H + 20_000, 'opus')], now)!;
    expect(line.startsWith('5 h resets in 1 h 10 m · week and Opus reset ')).toBe(true);
    expect(resetsLine([m('5h', 0, now + 2 * H)], now)).toMatch(/^5 h out until /);
    expect(resetsLine([m('5h', 50, now - 1)], now)).toBeNull();
  });
  it('names a model window by its model', () => {
    expect(meterLabel({ name: 'week', usedPct: 0, model: 'opus' })).toBe('Opus');
    expect(meterLabel({ name: 'month', usedPct: 0 })).toBe('Month');
  });
});
