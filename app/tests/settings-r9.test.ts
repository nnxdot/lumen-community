// Round 9, lane settings (docs/reports/R9-SETTINGS.md): the rules under the screens, apart from any page. Plan limit
// alerts (SHELL-18), Hide personal info's masks (SHELL-35), Snake (SHELL-44), what an agent can't do said as it
// means (p10), the text in threads' kept choice (PLATFORM-37), the licences' list (SHELL-43) and the keys (p14).
import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { check, STEPS } from '../src/lib/screens/settings/limit-alerts';
import { mask } from '../src/lib/screens/settings/privacy-mask';
import { SnakeGame, presses } from '../src/lib/screens/settings/snake-game';
import { KEY_GROUPS, W9, WHATS_NEW } from '../src/lib/screens/settings/words-r9';
import type { Usage } from '../src/lib/protocol/types';

const H = 3_600_000;
const u = (pct: number, resetsAt?: number, extra: Partial<Usage['windows'][number]> = {}): Usage[] => [{ agentId: 'claude', readable: true, windows: [{ name: '5h', usedPct: pct, ...(resetsAt ? { resetsAt } : {}), ...extra }] }];

describe('plan limit alerts', () => {
  const now = 1_000 * H;
  it('says 80% once, then 95% once, in one window', () => {
    let told = {};
    const a = check(told, u(79, now + 2 * H), now, true);
    expect(a.say).toEqual([]);
    told = a.keep;
    const b = check(told, u(81, now + 2 * H), now, true);
    expect(b.say.map((x) => x.usedPct)).toEqual([81]);
    const c = check(b.keep, u(85, now + 2 * H), now, true);
    expect(c.say).toEqual([]);
    const d = check(c.keep, u(96, now + 2 * H), now, true);
    expect(d.say.map((x) => x.usedPct)).toEqual([96]);
    expect(check(d.keep, u(99, now + 2 * H), now, true).say).toEqual([]);
    expect(STEPS).toEqual([80, 95]);
  });
  it('a straight jump past 95% says it once, at 95%', () => {
    const a = check({}, u(97, now + H), now, true);
    expect(a.say.length).toBe(1);
    expect(Object.values(a.keep)[0]).toMatchObject({ step: 1 });
  });
  it('a new window (a reset time further on) is told afresh; a reset a few minutes off is the same window', () => {
    const a = check({}, u(85, now + H), now, true);
    expect(check(a.keep, u(85, now + H + 10 * 60_000), now, true).say).toEqual([]);
    expect(check(a.keep, u(85, now + 6 * H), now, true).say.length).toBe(1);
  });
  it('off: nothing is said, but what is passed is noted, so turning it on says nothing already gone by', () => {
    const a = check({}, u(90, now + H), now, false);
    expect(a.say).toEqual([]);
    expect(check(a.keep, u(91, now + H), now, true).say).toEqual([]);
  });
  it('a window past its reset is forgotten; an unreadable agent and its model windows are kept apart', () => {
    const a = check({}, u(90, now + H), now, true);
    expect(Object.keys(check(a.keep, u(90, now - 1), now, true).keep)).toEqual([]);
    const m = check(a.keep, u(90, now + H, { model: 'opus' }), now, true);
    expect(m.say[0]?.model).toBe('opus');
    expect(check({}, [{ agentId: 'x', readable: false, windows: [{ name: '5h', usedPct: 99 }] }], now, true).say).toEqual([]);
  });
});

describe('Hide personal info', () => {
  it('masks a home folder, keeping the rest of the path', () => {
    expect(mask('/Users/dev/Developer/lumen/src')).toBe('~/Developer/lumen/src');
    expect(mask('cd /home/sam/app && ls')).toBe('cd ~/app && ls');
    expect(mask('C:\\Users\\Sam\\code')).toBe('~\\code');
  });
  it('masks email addresses, keys and tokens', () => {
    expect(mask('mail me at sam.lee+x@example.co.uk')).toBe('mail me at •••@•••');
    expect(mask('token ghp_ABCDEFGHIJKLMNOPQRSTUV123456')).toBe('token ••••••••');
    expect(mask('key sk-proj_ABCDEFGHIJKLMN')).toBe('key ••••••••');
    expect(mask('AKIAABCDEFGHIJKLMNOP')).toBe('••••••••');
    expect(mask('xoxb-1234567890-abcdef')).toBe('••••••••');
    expect(mask('secret=AbC123dEf456GhI789jKl012MnO345pQr678StU9')).toBe('secret=••••••••');
  });
  it('leaves a long path and ordinary words alone', () => {
    const p = 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/ui/usage/UsageMeter.kt';
    expect(mask(p)).toBe(p);
    expect(mask('Fix relay retry backoff')).toBe('Fix relay retry backoff');
  });
});

describe('Snake', () => {
  it('moves, eats and grows, and ends at the wall', () => {
    let r = 0;
    const g = new SnakeGame(8, 8, () => 0);
    expect(g.body.length).toBe(3);
    // The food is at the first free cell, (0, 0): turn up and left to it.
    expect(g.food).toEqual([0, 0]);
    g.turn('up');
    for (let i = 0; i < 4; i++) g.step();
    g.turn('left');
    while (!g.over && g.score === 0 && r++ < 20) g.step();
    expect(g.score).toBe(1);
    expect(g.body.length).toBe(4);
    while (!g.over && r++ < 40) g.step();
    expect(g.over).toBe(true);
  });
  it('cannot turn straight back into itself, and is quicker as it grows, never under 75 ms', () => {
    const g = new SnakeGame();
    g.turn('left');
    g.step();
    expect(g.over).toBe(false);
    expect(g.pace).toBe(170);
    (g as unknown as { score: number }).score = 40;
    expect(g.pace).toBe(75);
  });
  it('opens on the seventh quick press only', () => {
    const p = presses();
    const at = [0, 100, 200, 300, 400, 500];
    expect(at.map((t) => p(t)).some(Boolean)).toBe(false);
    expect(p(600)).toBe(true);
    const q = presses();
    [0, 100, 200, 300, 400, 500].forEach((t) => q(t));
    expect(q(5000)).toBe(false);
  });
});

describe("Settings' words", () => {
  it("p10: what an agent can't do through Lumen, said as what it means", () => {
    expect(W9.cant(['images', 'files', 'fork', 'effort'])).toBe("Through Lumen it can't be told anything while it works.");
    expect(W9.cant(['files', 'effort'])).toBe("Through Lumen it can't be told anything while it works, see pictures as pictures or fork its own session.");
    expect(W9.cant(['steer', 'images', 'files', 'fork', 'effort'])).toBe('');
  });
  it('p11: the system in words', () => {
    expect(W9.systemIs('macOS', 'aarch64')).toBe('macOS on Apple silicon');
    expect(W9.systemIs('Windows', 'x86_64')).toBe('Windows on x64');
    expect(W9.systemIs('Linux', 'aarch64')).toBe('Linux on Arm');
  });
  it('p14: every key the app has, grouped, Ctrl T beside Ctrl K, the terminal and New thread among them', () => {
    const all = KEY_GROUPS.flatMap((g) => g.rows.flatMap(([alts]) => alts.flat()));
    for (const k of ['↓', '↑', 'Enter', 'mod O', 'E', 'A', 'D', 'Y', 'Shift', '/', '@', 'mod K', 'mod T', 'mod N', 'Ctrl', '`', 'Esc']) expect(all, k).toContain(k);
    expect(KEY_GROUPS.map((g) => g.id)).toEqual(['list', 'request', 'box', 'any']);
  });
  it("What's New has an icon, a title and one sentence for each line", () => {
    expect(WHATS_NEW.length).toBeGreaterThan(2);
    for (const x of WHATS_NEW) expect(x.text.endsWith('.') && x.title.length > 2 && x.icon.length > 2).toBe(true);
  });
});

describe('the licences', () => {
  it('lists the fonts, the app\'s libraries and the engine\'s, each with a licence', () => {
    const list = JSON.parse(readFileSync(new URL('../src/lib/screens/settings/licence-list.json', import.meta.url), 'utf8')) as { groups: { id: string; items: { n: string; l: string }[] }[] };
    expect(list.groups.map((g) => g.id)).toEqual(['fonts', 'app', 'rust']);
    const names = list.groups.flatMap((g) => g.items.map((x) => x.n));
    for (const n of ['Figtree', 'JetBrains Mono', 'svelte', 'bits-ui', 'serde', 'tokio']) expect(names, n).toContain(n);
    for (const g of list.groups) for (const x of g.items) expect(x.l, x.n).toBeTruthy();
  });
});
