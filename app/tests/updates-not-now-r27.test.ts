// Round 27 (lane updates, Sam's 59): Not now. Every update listed is put off for an hour, until tomorrow at 9:00, for a
// week or skipped; it comes back when the time is up or something newer is out; a kept copy that is not one is none.
import { describe, expect, it } from 'vitest';
import { holds, putOffAll, readSnooze, sigOf, untilOf } from '../src/lib/agents-there/snooze';
import type { UpdItem } from '../src/lib/agents-there/rules';
import { WR27U, whenWords } from '../src/lib/words-r27-updates';

const lumen: UpdItem = { key: 'm1:lumen', machineId: 'm1', kind: 'app', name: 'Lumen', from: '0.1.0', to: '0.1.0', fromBuild: 17, toBuild: 18 };
const claude: UpdItem = { key: 'm1:claude', machineId: 'm1', kind: 'agent', agentId: 'claude', name: 'Claude Code', from: '2.1.4', to: '2.2.0' };
const now = new Date(2026, 11, 7, 22, 30).getTime();

describe('Not now', () => {
  it('ends when it says', () => {
    expect(untilOf('hour', now)).toBe(now + 3_600_000);
    expect(untilOf('week', now)).toBe(now + 7 * 86_400_000);
    expect(new Date(untilOf('tomorrow', now)!).toString()).toBe(new Date(2026, 11, 8, 9, 0).toString());
    expect(untilOf('skip', now)).toBeUndefined();
  });

  it('keeps the key away until the time is up', () => {
    const s = putOffAll('hour', [lumen, claude], now, 18);
    expect(s.build).toBe(18);
    expect(holds(s, [lumen, claude], now + 59 * 60_000)).toBe(true);
    expect(holds(s, [lumen, claude], now + 60 * 60_000)).toBe(false);
    // One of them done meanwhile: the rest still wait.
    expect(holds(s, [claude], now + 1000)).toBe(true);
    // Nothing left: nothing waits.
    expect(holds(s, [], now + 1000)).toBe(false);
  });

  it('brings the key back when a newer build or another update arrives', () => {
    const s = putOffAll('skip', [lumen, claude], now, 18);
    expect(holds(s, [lumen, claude], now + 400 * 86_400_000)).toBe(true);
    expect(holds(s, [{ ...lumen, toBuild: 19 }, claude], now + 1000)).toBe(false);
    expect(holds(s, [lumen, { ...claude, to: '2.3.0' }], now + 1000)).toBe(false);
    expect(holds(s, [lumen, claude, { ...claude, key: 'm2:codex', name: 'Codex' }], now + 1000)).toBe(false);
  });

  it('reads back only what it wrote', () => {
    const s = putOffAll('tomorrow', [lumen], now, 18);
    expect(readSnooze(JSON.parse(JSON.stringify(s)))).toEqual(s);
    expect(readSnooze(null)).toBeNull();
    expect(readSnooze({ for: 'forever', at: 1, seen: {} })).toBeNull();
    expect(readSnooze({ for: 'hour', at: 1, seen: {} })).toBeNull();
    expect(readSnooze({ for: 'skip', at: 1, seen: { a: sigOf(lumen), b: 3 } })).toEqual({ for: 'skip', at: 1, seen: { a: sigOf(lumen) } });
  });

  it('says it in plain words', () => {
    expect(whenWords(now + 3_600_000, now)).toBe('23:30');
    expect(whenWords(untilOf('tomorrow', now)!, now)).toBe('tomorrow, 9:00');
    expect(whenWords(untilOf('week', now)!, now)).toBe('Monday 14 December, 22:30');
    expect(WR27U.waitUntil(untilOf('tomorrow', now)!, now)).toBe('Updates wait until tomorrow, 9:00');
    expect(WR27U.skipped(18)).toBe('Build 18 is skipped');
    expect(WR27U.ready(['Lumen build 18', 'Claude Code 2.2.0'], 0)).toBe('Lumen build 18 and Claude Code 2.2.0 are ready.');
    expect(WR27U.ready(['Lumen build 18'], 0)).toBe('Lumen build 18 is ready.');
    expect(WR27U.ready(['Lumen build 18', 'Claude Code 2.2.0'], 3)).toBe('Lumen build 18, Claude Code 2.2.0 and 3 more are ready.');
    for (const w of [WR27U.notNow, WR27U.skipLine, ...Object.values(WR27U.choice)]) expect(w).not.toMatch(/[—–]/);
  });
});
