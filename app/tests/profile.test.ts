import { describe, expect, it } from 'vitest';
import { compile } from 'svelte/compiler';
import { readFileSync } from 'node:fs';
import { check } from '../src/lib/protocol/schema';
import { profileParams, profileReply } from '../src/lib/protocol/schema-account';
import { activityRange, blank, privateStats, sharing, summary, thumbnail } from '../src/lib/account/profile';

const days = Array<number>(364).fill(0);
days[0] = 5;
days[361] = 3;
days[362] = 2;
days[363] = 7;
const activity = { day: 20000, days, total: 17, agents: [{ name: 'codex', tokens: 17 }] };

describe('Pro profiles', () => {
  it('keeps the username quantifier literal in the compiled editor', () => {
    const source = readFileSync(new URL('../src/lib/account/Profile.svelte', import.meta.url), 'utf8');
    const result = compile(source, { filename: 'Profile.svelte' });
    expect(result.warnings).toEqual([]);
    expect(result.js.code).toContain('[a-z0-9_]{3,16}');
  });

  it('keeps a full UTC year window and recalculates ranges and current streaks', () => {
    const year = summary(activity, 52);
    expect(year.cells).toHaveLength(364);
    expect(year.total).toBe(17);
    expect(year.active).toBe(4);
    expect(year.streak).toBe(3);
    expect(year.cells[1].tone).toBe(0);
    expect(year.cells[363].tone).toBe(5);
    expect(summary(activity, 4).total).toBe(12);
    expect(summary({ ...activity, days: days.slice().reverse() }, 52).streak).toBe(1);
    expect(summary({ ...activity, days: days.map(() => 0) }, 52).streak).toBe(0);
  });

  it('labels the full published UTC window independently of the displayed heatmap', () => {
    const cells = summary(activity, 52).cells;
    expect(activityRange(activity)).toBe(`${cells[0].label} – ${cells[363].label} UTC`);
    expect(activityRange(activity)).not.toContain(summary(activity, 13).cells[0].label);
  });

  it('shares nothing by default and drops derived statistics with totals', () => {
    expect(privateStats()).toEqual({ total: false, daily: false, agents: false });
    expect(sharing({ total: false, agents: true, daily: true })).toEqual(privateStats());
    expect(sharing({ total: true, agents: true, daily: false, top: true })).not.toHaveProperty('top');
    expect(sharing({ total: true, agents: true, daily: true, top: true }).top).toBe(true);
    const publish = { since: 1, command: { op: 'publish', revision: 'r', ...privateStats() } };
    expect(check(profileParams, publish, true)).toEqual([]);
    expect(check(profileParams, { ...publish, outside: true }, true)).toEqual([]);
    for (const command of [
      { ...publish.command, stats: activity }, { op: 'list' }, { op: 'search' },
      { op: 'publish' }, { op: 'save', identity: blank(), link: 'mine' },
    ]) expect(check(profileParams, { since: 1, command }, true).length).toBeGreaterThan(0);
    const state = { pro: true, identity: blank(), revision: 'r', activity };
    expect(check(profileReply, state, true)).toEqual([]);
    expect(check(profileReply, { ...state, session: 'never' }, true).length).toBeGreaterThan(0);
  });

  it('declines unsupported avatar sources before decoding', async () => {
    await expect(thumbnail({ type: 'image/svg+xml' } as File)).rejects.toThrow();
    await expect(thumbnail({ type: 'image/jpeg', size: 9_000_000 } as File)).rejects.toThrow();
  });
});
