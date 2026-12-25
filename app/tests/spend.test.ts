// Spend and budgets (PROTOCOL-2.md, round 9 lane spend): amounts as typed, money and tokens in words, a crossing's
// words, and the MockEngine's ledger as lumen-engine answers it (the report, budgets, the refusal, a thread's own).
import { describe, expect, it } from 'vitest';
import { App } from '../src/lib/state/app.svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { parseDollars } from '../src/lib/screens/spend/amount';
import { tok, usd } from '../src/lib/screens/spend/words-spend';
import { crossedWords } from '../src/lib/screens/spend/crossed';
import { check } from '../src/lib/protocol/schema';
import { SPEND_EVENTS, SPEND_METHODS } from '../src/lib/protocol/schema-spend';

const tick = () => new Promise((r) => setTimeout(r, 0));

describe('an amount of dollars as typed', () => {
  it('reads what a person writes, and says what it cannot', () => {
    expect(parseDollars('')).toEqual({ kind: 'empty' });
    expect(parseDollars('  ')).toEqual({ kind: 'empty' });
    expect(parseDollars('0')).toEqual({ kind: 'empty' });
    expect(parseDollars('50')).toEqual({ kind: 'ok', usd: 50 });
    expect(parseDollars('$50')).toEqual({ kind: 'ok', usd: 50 });
    expect(parseDollars('$ 49.999')).toEqual({ kind: 'ok', usd: 50 });
    expect(parseDollars('1,250.50')).toEqual({ kind: 'ok', usd: 1250.5 });
    expect(parseDollars('12,5')).toEqual({ kind: 'ok', usd: 12.5 });
    expect(parseDollars('.75')).toEqual({ kind: 'ok', usd: 0.75 });
    expect(parseDollars('40 dollars')).toEqual({ kind: 'ok', usd: 40 });
    expect(parseDollars('fifty')).toEqual({ kind: 'bad' });
    expect(parseDollars('-5')).toEqual({ kind: 'bad' });
    expect(parseDollars('1.2.3')).toEqual({ kind: 'bad' });
    expect(parseDollars('2000000')).toEqual({ kind: 'big' });
  });
});

describe('money and tokens in words', () => {
  it('says cents, a tenth of a cent, and less', () => {
    expect(usd(0)).toBe('$0.00');
    expect(usd(0.0004)).toBe('under $0.01');
    expect(usd(0.004)).toBe('$0.004');
    expect(usd(1.5)).toBe('$1.50');
    expect(usd(1234.5)).toBe('$1,234.50');
    expect(usd(12345.6)).toBe('$12,346');
  });
  it('says tokens short', () => {
    expect([tok(940), tok(12_400), tok(1_400_000), tok(31_000_000), tok(1_010_000_000)]).toEqual(['940', '12k', '1.4M', '31M', '1B']);
  });
  it("says a crossing once, in the budget's words", () => {
    expect(crossedWords({ level: 'warn', spent: 41.1, usd: 50 })).toBe("All agents have used 82% of this month's budget: $41.10 of $50.00.");
    expect(crossedWords({ projectId: 'p', level: 'over', spent: 20.5, usd: 20 }, 'lumen')).toMatch(/^lumen's agents have spent this month's budget: \$20.50 of \$20.00\. New turns wait/);
  });
});

describe("the MockEngine's ledger", () => {
  it('answers as the engine: the report, a thread, budgets, the refusal and the event', async () => {
    const e = new MockEngine(world('demo'), { still: true, speed: 0 });
    const app = new App(e);
    const frames: { event: string; data: unknown }[] = [];
    e.listen((f) => frames.push(f));
    await app.connect();
    expect(app.has('spend')).toBe(true);
    const r = await e.call('spend.get', {});
    expect(check(SPEND_METHODS['spend.get']!.reply, r, true)).toEqual([]);
    const today = new Date().getDate();
    expect(r.days.length).toBe(today);
    expect(r.month.replies).toBeGreaterThan(0);
    // Codex says tokens and no money: counted, never priced.
    const codex = r.agents.find((a) => a.key === 'codex');
    expect(codex && codex.usd === 0 && codex.priced === 0 && codex.replies > 0).toBe(true);
    expect(r.month.usd).toBeCloseTo(r.agents.reduce((n, a) => n + a.usd, 0), 6);
    // A thread's own.
    const id = r.threads[0].key;
    const t = await e.call('spend.thread', { threadId: id });
    expect(check(SPEND_METHODS['spend.thread']!.reply, t, true)).toEqual([]);
    expect(t.all.usd).toBeGreaterThan(0);
    // A budget under what is spent: the report says over, the thread says why, a send is refused in words.
    await expect(e.call('spend.budget', { usd: -1 })).rejects.toThrow();
    await expect(e.call('spend.budget', { projectId: 'p-nope', usd: 5 })).rejects.toThrow();
    const b = await e.call('spend.budget', { usd: 1 });
    expect(b.budgets[0]).toMatchObject({ usd: 1, level: 'over' });
    await tick();
    expect(frames.some((f) => f.event === 'spend' && check(SPEND_EVENTS.spend!, f.data, true).length === 0)).toBe(true);
    expect((await e.call('spend.thread', { threadId: id })).stop).toMatch(/^Not started: .*monthly budget for all agents \(\$1\.00\)\. Raise it/);
    const idle = [...app.shells.values()].find((s) => s.run === 'idle' || s.run === 'failed')!;
    await expect(e.call('thread.send', { id: idle.id, text: 'go on' })).rejects.toThrow(/^Not started/);
    await expect(e.call('thread.create', { agentId: 'claude', access: 'plan', text: 'hello' })).rejects.toThrow(/^Not started/);
    // Taken off: turns go again.
    await e.call('spend.budget', { usd: 0 });
    expect((await e.call('spend.get', {})).budgets.some((x) => !x.projectId)).toBe(false);
    expect((await e.call('spend.thread', { threadId: id })).stop).toBeUndefined();
    // The app's store follows the event.
    await app.spend.load();
    const rev = app.spend.rev;
    await app.spend.setBudget(undefined, 9);
    await tick();
    expect(app.spend.rev).toBeGreaterThan(rev);
    expect(app.spend.report?.budgets[0].usd).toBe(9);
    app.dispose();
  });
});
