// Lane r13-agents (docs/reports/R13-AGENTS.md): an agent's own environment values in the MockEngine as lumen-engine
// answers them, the editor's rules (names, secrets by their look, what is sent), Devin's and Pi's faces and marks.
import { describe, expect, it } from 'vitest';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { App } from '../src/lib/state/app.svelte';
import { world } from '../src/lib/engine/mock/sets';
import { goodKey, looksSecret, problemOf, rowsOf, valueLooksSecret, valuesOf } from '../src/lib/screens/settings/agent-env';
import { agentMarkFile, colourOf, onWhite } from '../src/lib/faces';
import { check } from '../src/lib/protocol/schema';
import { INSTANCES_METHODS } from '../src/lib/protocol/schema-instances';
import type { Agent, AgentEnvValue } from '../src/lib/protocol/types';

type Reply = { agentId: string; values: AgentEnvValue[]; store: string };

describe("an agent's own environment values", () => {
  it('keeps a secret without sending it back, and a key among them signs the agent in', async () => {
    const w = world('agents');
    const e = new MockEngine(w, { still: true, speed: 0 });
    await new App(e).connect();
    const pi = () => w.agents.find((a) => a.id === 'pi')!;
    expect(pi().apiKey).toEqual({ name: 'OPENROUTER_API_KEY', own: true });
    expect(pi().problem).toBeUndefined();
    const claude = () => w.agents.find((a) => a.id === 'claude')!;
    claude().problem = 'not-signed-in';
    const r = (await e.call('agent.envSet', { agentId: 'claude', values: [{ key: 'ANTHROPIC_API_KEY', value: 'sk-ant-made-up-0001', secret: true }, { key: 'HTTPS_PROXY', value: 'http://p:1' }] })) as Reply;
    expect(r.values[0]).toEqual({ key: 'ANTHROPIC_API_KEY', secret: true, set: true });
    expect(JSON.stringify(r)).not.toContain('sk-ant-made-up-0001');
    expect(check(INSTANCES_METHODS['agent.envSet']!.reply, r, true)).toEqual([]);
    expect(claude().apiKey).toEqual({ name: 'ANTHROPIC_API_KEY', own: true });
    expect(claude().problem).toBeUndefined();
    // A kept secret sent without its value stays; taken out, the agent is signed out again.
    await e.call('agent.envSet', { agentId: 'claude', values: [{ key: 'ANTHROPIC_API_KEY', secret: true }] });
    expect(claude().apiKey?.name).toBe('ANTHROPIC_API_KEY');
    await e.call('agent.envSet', { agentId: 'claude', values: [] });
    expect(claude().apiKey).toBeUndefined();
    expect(claude().problem).toBe('not-signed-in');
  });
  it('refuses a name that is not one, one of Lumen’s own, twice, and a new secret with no value', async () => {
    const e = new MockEngine(world('agents'), { still: true, speed: 0 });
    await new App(e).connect();
    for (const values of [[{ key: '1X', value: 'a' }], [{ key: 'LUMEN_NEXT_THREAD', value: 'a' }], [{ key: 'A', value: '1' }, { key: 'a', value: '2' }], [{ key: 'TOKEN', secret: true }]])
      await expect(e.call('agent.envSet', { agentId: 'codex', values })).rejects.toThrow();
    await expect(e.call('agent.env', { agentId: 'nobody' })).rejects.toThrow();
  });
  it('marks a secret by its name or its look, and sends what the rows say', () => {
    expect(looksSecret('OPENAI_API_KEY') && looksSecret('gh_token') && !looksSecret('HTTPS_PROXY')).toBe(true);
    expect(valueLooksSecret('sk-proj-abc') && valueLooksSecret('a1b2c3d4e5f6g7h8i9j0k1l2m3') && !valueLooksSecret('http://proxy:3128')).toBe(true);
    expect(goodKey('_A1') && !goodKey('A-B') && !goodKey('lumen_x')).toBe(true);
    const rows = rowsOf([{ key: 'K', secret: true, set: true }, { key: 'P', value: 'v' }]);
    rows.push({ key: '  ', value: 'x', secret: false, kept: false, touched: false });
    expect(valuesOf(rows)).toEqual([{ key: 'K', secret: true }, { key: 'P', value: 'v' }]);
    expect(problemOf(rows, { keyBad: 'bad', twice: 'twice' })).toBeNull();
    expect(problemOf([...rows, ...rowsOf([{ key: 'k', value: '' }])], { keyBad: 'bad', twice: 'twice' })).toBe('twice');
  });
});

describe('Devin and Pi', () => {
  it('each has its own mark and a colour white words hold on', () => {
    for (const id of ['devin', 'pi', 'pi~work']) {
      const a = { id, name: id } as Pick<Agent, 'id' | 'name'>;
      expect(agentMarkFile(a)).toBe(`/agents/${id.split('~')[0]}.svg`);
      expect(onWhite(colourOf(a))).toBeGreaterThanOrEqual(4.5);
    }
  });
  it('are listed as the engine lists them', () => {
    const w = world('agents');
    const devin = w.agents.find((a) => a.id === 'devin')!;
    const pi = w.agents.find((a) => a.id === 'pi')!;
    expect(devin.access.auto).toBe('reviewed');
    expect(pi.access).toEqual({ plan: 'asks', acceptEdits: 'asks', auto: 'unasked', fullAccess: 'unasked' });
    expect(pi.accessNotes?.auto).toMatch(/without asking/);
    expect(w.agents.find((a) => a.id === 'codex')!.apiKey).toEqual({ name: 'OPENAI_API_KEY' });
  });
});
