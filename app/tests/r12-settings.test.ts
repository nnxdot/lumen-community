// Lane r12-settings (docs/reports/R12-SETTINGS.md): a model by its own name, by its maker, inside Subscription, Paid
// API and Free; a new instance checking until its own look ends; Spending's last 24 hours, 30 and 90 days and its
// graphs' series in the MockEngine as lumen-engine answers them.
import { describe, expect, it } from 'vitest';
import type { Model } from '../src/lib/protocol/types';
import { makerOf, matches, modelChoice, modelName, organise, repeated, tidyId } from '../src/lib/models-r12';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { App } from '../src/lib/state/app.svelte';
import { world } from '../src/lib/engine/mock/sets';
import { check } from '../src/lib/protocol/schema';
import { SPEND_METHODS } from '../src/lib/protocol/schema-spend';

const m = (id: string, name = id, extra: Partial<Model> = {}): Model => ({ id, name, ...extra });

describe('a model by its own name', () => {
  it("uses the agent's name, and tidies an id only where there is none", () => {
    expect(modelName(m('opencode-go/deepseek-v4-pro', 'DeepSeek V4 Pro', { provider: 'OpenCode Go' }))).toBe('DeepSeek V4 Pro');
    expect(modelName(m('anthropic/claude-haiku-5-5'))).toBe('Claude Haiku 5.5');
    expect(modelName(m('zai/glm-5.3-flash', 'glm-5.3-flash'))).toBe('GLM-5.3 Flash') // round 18: GLM's number joins its name, as Z.ai writes it;
    expect(tidyId('openai/gpt-5-6-sol')).toBe('GPT-5.6 Sol');
    // Round 18 (Sam's 02): Claude's own ids by family and version, as Claude Code names them.
    expect(tidyId('claude-opus-4-1-20250805')).toBe('Opus 4.1');
    expect(tidyId('qwen/qwen3-coder-30b')).toBe('Qwen3 Coder 30B');
    expect(tidyId('openrouter/x:free')).toBe('X');
  });
  it('never shows provider/model or id · provider', () => {
    const one = m('openrouter/kimi-k3', 'Kimi K3', { provider: 'OpenRouter' });
    expect(modelChoice(one, [one])).toBe('Kimi K3');
    const two = m('opencode-go/kimi-k3', 'Kimi K3', { provider: 'OpenCode Go' });
    expect(repeated([one, two]).has('kimi k3')).toBe(true);
    expect(modelChoice(one, [one, two])).toBe('Kimi K3 · OpenRouter');
  });
});

describe('by maker, inside how it is paid for', () => {
  const all = [
    m('opencode-go/kimi-k3', 'Kimi K3', { provider: 'OpenCode Go', paid: 'plan' }),
    m('anthropic/claude-opus-5-5', 'Claude Opus 5.5', { provider: 'Anthropic', paid: 'api' }),
    m('openai/gpt-6-sol', 'GPT-6 Sol', { provider: 'OpenAI', paid: 'api' }),
    m('openrouter/deepseek-v4-pro', 'DeepSeek V4 Pro', { provider: 'OpenRouter', paid: 'api' }),
    m('opencode/tidepool-alpha-free', 'Tidepool Alpha Free', { provider: 'OpenCode', paid: 'free' }),
  ];
  it('names makers from the model itself, Other where it says none', () => {
    expect(all.map(makerOf)).toEqual(['Moonshot', 'Anthropic', 'OpenAI', 'DeepSeek', 'Other']);
  });
  it('keeps Subscription, Paid API and Free on top, makers under them in the fixed order', () => {
    const s = organise({ id: 'opencode' }, all, all);
    expect(s.map((x) => x.paid)).toEqual(['plan', 'api', 'free']);
    expect(s[1].groups.map((g) => g.maker)).toEqual(['Anthropic', 'OpenAI', 'DeepSeek']);
  });
  it("one maker needs no heading (Claude Code's short list)", () => {
    const cc = [m('opus-5-5', 'Opus 5.5'), m('sonnet-5-5', 'Sonnet 5.5')];
    const s = organise({ id: 'claude' }, cc, cc);
    expect(s).toHaveLength(1);
    expect(s[0].groups).toEqual([{ models: cc }]);
  });
  it('Find searches names, makers, providers and ids', () => {
    expect(all.filter((x) => matches(x, 'anthropic')).length).toBe(1);
    expect(all.filter((x) => matches(x, 'deepseek pro')).length).toBe(1);
    expect(all.filter((x) => matches(x, 'openrouter')).length).toBe(1);
    expect(all.filter((x) => matches(x, 'gpt-6')).length).toBe(1);
  });
});

describe('a new instance', () => {
  it("is Checking… until its own look ends, never its base's sign-in or plan", async () => {
    const e = new MockEngine(world('demo'), { still: true, speed: 0 });
    await new App(e).connect();
    const r = (await e.call('instance.put', { base: 'claude', name: 'Claude Code 2' })) as { agent: { checking?: boolean; problem?: string; plan?: string } };
    expect(r.agent.checking).toBe(true);
    expect(r.agent.problem).toBeUndefined();
    expect(r.agent.plan).toBeUndefined();
    await new Promise((res) => setTimeout(res, 700));
    const a = (e as unknown as { w: { agents: { id: string; checking?: boolean; problem?: string; plan?: string }[] } }).w.agents.find((x) => x.id === 'claude~2');
    expect(a?.checking).toBeUndefined();
    expect(a?.problem).toBe('not-signed-in');
    expect(a?.plan).toBeUndefined();
  });
});

describe("Spending's last days", () => {
  it('counts the last 24 hours, 30 and 90 days and sends 30 days by project and by agent', async () => {
    const e = new MockEngine(world('demo'), { still: true, speed: 0 });
    await new App(e).connect();
    const r = (await e.call('spend.get', {})) as import('../src/lib/protocol/types').SpendReport;
    expect(check(SPEND_METHODS['spend.get']!.reply, r, true)).toEqual([]);
    expect(r.recent && r.trend).toBeTruthy();
    const { day, days30, days90 } = r.recent!;
    expect(days90.replies).toBeGreaterThanOrEqual(days30.replies);
    expect(days30.replies).toBeGreaterThanOrEqual(day.replies);
    expect(days90.replies).toBeGreaterThan(0);
    expect(r.trend!.days).toBe(30);
    for (const s of [...r.trend!.projects, ...r.trend!.agents]) {
      expect(s.usd).toHaveLength(30);
      expect(s.tokens).toHaveLength(30);
    }
    expect(r.trend!.agents.length).toBeLessThanOrEqual(7);
  });
});
