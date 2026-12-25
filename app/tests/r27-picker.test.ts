// Round 27 (lane picker, items 71, 73 and 81): the model picker's held choice (src/lib/screens/compose/pick.ts):
// an agent pressed is its default model and effort, the thread is told once when the picker closes, and the search
// looks through every agent's models (and the favourites) with each found model's agent.
import { describe, expect, it } from 'vitest';
import type { Agent } from '../src/lib/protocol/types';
import { commitPick, heldWords, pressAgent, pressModel, samePick, searchAll, searchFav, sourceOf } from '../src/lib/screens/compose/pick';
import { WPK } from '../src/lib/words-r27-picker';

const claude = {
  id: 'claude',
  name: 'Claude Code',
  defaultModel: 'opus-5-5',
  efforts: ['low', 'medium', 'high', 'xhigh', 'max'],
  models: [
    { id: 'opus-5-5', name: 'Opus 5.5' },
    { id: 'sonnet-5-5', name: 'Sonnet 5.5' },
    { id: 'haiku-5-5', name: 'Haiku 5.5', efforts: ['low', 'high'] },
  ],
} as unknown as Agent;
const codex = { id: 'codex', name: 'Codex', defaultModel: 'gpt-5-6-sol', efforts: ['low', 'medium', 'high'], models: [{ id: 'gpt-5-6-sol', name: 'GPT-5.6 Sol' }, { id: 'gpt-5-6-mini', name: 'GPT-5.6 Mini' }] } as unknown as Agent;
const opencode = {
  id: 'opencode',
  name: 'OpenCode',
  defaultModel: 'anthropic/claude-opus-5-5',
  models: [
    { id: 'openrouter/anthropic/claude-opus-5-5', name: 'Claude Opus 5.5', provider: 'OpenRouter' },
    { id: 'anthropic/claude-opus-5-5', name: 'Claude Opus 5.5', provider: 'Anthropic' },
    { id: 'openai/gpt-5-6', name: 'GPT-5.6', provider: 'OpenAI' },
  ],
} as unknown as Agent;
const AGENTS = [claude, codex, opencode];

function appWith(defaults: { models?: Record<string, string>; efforts?: Record<string, string> } = {}) {
  const calls: string[] = [];
  return {
    calls,
    agent: (id?: string) => AGENTS.find((a) => a.id === id),
    agentName: (id?: string) => AGENTS.find((a) => a.id === id)?.name ?? 'The agent',
    modelName: (a: string, m?: string) => (m ? AGENTS.find((x) => x.id === a)?.models.find((x) => x.id === m)?.name : undefined),
    startsWith(id: string) {
      const model = defaults.models?.[id] ?? AGENTS.find((a) => a.id === id)?.defaultModel;
      const effort = defaults.efforts?.[id];
      return { ...(model ? { model } : {}), ...(effort ? { effort } : {}) };
    },
    setAgent: async (_: string, a: string) => void calls.push(`agent ${a}`),
    setModel: async (_: string, m: string, e?: string) => void calls.push(`model ${m}${e !== undefined ? ` effort '${e}'` : ''}`),
    setEffort: async (_: string, e: string) => void calls.push(`effort '${e}'`),
  };
}

describe('pressAgent: no "pick a model"', () => {
  it("picks the agent's default model at once, with Auto where Settings names no effort", () => {
    expect(pressAgent(appWith(), 'codex')).toEqual({ agentId: 'codex', model: 'gpt-5-6-sol' });
  });
  it("takes Settings' model and effort for that agent where it has them", () => {
    expect(pressAgent(appWith({ models: { claude: 'sonnet-5-5' }, efforts: { claude: 'high' } }), 'claude')).toEqual({ agentId: 'claude', model: 'sonnet-5-5', effort: 'high' });
  });
  it("leaves out a Settings effort the default model doesn't have", () => {
    expect(pressAgent(appWith({ models: { claude: 'haiku-5-5' }, efforts: { claude: 'max' } }), 'claude')).toEqual({ agentId: 'claude', model: 'haiku-5-5' });
  });
  it('gives the thread its own choice back when its own agent is pressed again', () => {
    const thread = { agentId: 'claude', model: 'sonnet-5-5', effort: 'low' };
    expect(pressAgent(appWith(), 'claude', thread)).toEqual(thread);
  });
});

it('finds and selects a custom ACP model after its first session publishes the list', async () => {
  const app = appWith({ efforts: { 'acp:workbuddy': 'high' } });
  const agent = {
    id: 'acp:workbuddy', name: 'WorkBuddy', defaultModel: 'wb-3', can: ['effort'], efforts: ['low', 'high'],
    models: Array.from({ length: 26 }, (_, i) => ({ id: 'wb-' + i, name: 'Choice ' + i })),
  } as unknown as Agent;
  const hits = searchAll([...AGENTS, agent], 'workbuddy choice 25');
  expect(hits.map(x => x.m.id)).toEqual(['wb-25']);
  const from = pressAgent(app, agent.id, undefined, agent);
  expect(from).toEqual({ agentId: agent.id, model: 'wb-3', effort: 'high' });
  const held = pressModel(agent, from, hits[0].m.id);
  await commitPick(app, 't', { agentId: 'claude' }, held);
  expect(app.calls).toEqual(['agent acp:workbuddy', "model wb-25 effort 'high'"]);
});

describe('pressModel', () => {
  it('keeps the effort where the new model has it, else takes its nearest', () => {
    expect(pressModel(claude, { agentId: 'claude', model: 'opus-5-5', effort: 'high' }, 'sonnet-5-5')).toEqual({ agentId: 'claude', model: 'sonnet-5-5', effort: 'high' });
    expect(pressModel(claude, { agentId: 'claude', model: 'opus-5-5', effort: 'max' }, 'haiku-5-5')).toEqual({ agentId: 'claude', model: 'haiku-5-5', effort: 'high' });
    expect(pressModel(claude, { agentId: 'claude', model: 'opus-5-5' }, 'haiku-5-5')).toEqual({ agentId: 'claude', model: 'haiku-5-5' });
  });
});

describe('samePick', () => {
  it("counts an unnamed model as the agent's default", () => {
    expect(samePick({ agentId: 'claude' }, { agentId: 'claude', model: 'opus-5-5' }, claude)).toBe(true);
    expect(samePick({ agentId: 'claude' }, { agentId: 'claude', model: 'opus-5-5', effort: 'high' }, claude)).toBe(false);
    expect(samePick({ agentId: 'claude' }, { agentId: 'codex', model: 'gpt-5-6-sol' }, codex)).toBe(false);
  });
});

describe('commitPick: the thread is told once, when the picker closes', () => {
  it('keeps the old provider untouched when an active goal refuses the switch', async () => {
    const calls: string[] = [];
    const app = {
      setAgent: async () => false,
      setModel: async () => calls.push('model'),
      setEffort: async () => calls.push('effort'),
    };
    await commitPick(app, 'thread', { agentId: 'codex' }, { agentId: 'claude', model: 'opus', effort: 'high' });
    expect(calls).toEqual([]);
  });
  it('another agent: the agent, then its model and effort right after (one switch line)', async () => {
    const app = appWith();
    await commitPick(app, 't1', { agentId: 'opencode' }, { agentId: 'codex', model: 'gpt-5-6-sol', effort: 'high' });
    expect(app.calls).toEqual(['agent codex', "model gpt-5-6-sol effort 'high'"]);
  });
  it('another agent left on its default with Auto: its model only', async () => {
    const app = appWith();
    await commitPick(app, 't1', { agentId: 'opencode' }, { agentId: 'claude', model: 'opus-5-5' });
    expect(app.calls).toEqual(['agent claude', 'model opus-5-5']);
  });
  it("the same agent: the model with its effort where both changed, the effort alone where only it did", async () => {
    const a = appWith();
    await commitPick(a, 't1', { agentId: 'claude', model: 'opus-5-5', effort: 'high' }, { agentId: 'claude', model: 'sonnet-5-5' });
    expect(a.calls).toEqual(["model sonnet-5-5 effort ''"]);
    const b = appWith();
    await commitPick(b, 't1', { agentId: 'claude', model: 'opus-5-5' }, { agentId: 'claude', model: 'opus-5-5', effort: 'max' });
    expect(b.calls).toEqual(["effort 'max'"]);
    const c = appWith();
    await commitPick(c, 't1', { agentId: 'claude', model: 'opus-5-5', effort: 'low' }, { agentId: 'claude', model: 'sonnet-5-5', effort: 'low' });
    expect(c.calls).toEqual(['model sonnet-5-5']);
  });
  it('nothing where nothing changed', async () => {
    const app = appWith();
    await commitPick(app, 't1', { agentId: 'claude', effort: 'low' }, { agentId: 'claude', effort: 'low' });
    expect(app.calls).toEqual([]);
  });
});

describe('the search (71)', () => {
  it("looks through every agent's models, by name, maker, source or agent", () => {
    expect(searchAll(AGENTS, 'opus').map((h) => `${h.a.id}:${h.m.id}`)).toEqual(['claude:opus-5-5', 'opencode:openrouter/anthropic/claude-opus-5-5', 'opencode:anthropic/claude-opus-5-5']);
    expect(searchAll(AGENTS, 'opus openrouter').map((h) => h.m.id)).toEqual(['openrouter/anthropic/claude-opus-5-5']);
    expect(searchAll(AGENTS, 'codex mini').map((h) => h.m.id)).toEqual(['gpt-5-6-mini']);
    expect(searchAll(AGENTS, '  ')).toEqual([]);
  });
  it('in Favourites looks through the favourites only, starred agents by name', () => {
    const favs = [{ a: claude, m: claude.models[0] }, { a: opencode, m: opencode.models[1] }, { a: codex, m: codex.models[0] }];
    const r = searchFav(favs, [codex, opencode], 'opus');
    expect(r.models.map((h) => h.a.id)).toEqual(['claude', 'opencode']);
    expect(r.agents).toEqual([]);
    expect(searchFav(favs, [codex, opencode], 'open').agents.map((a) => a.id)).toEqual(['opencode']);
  });
  it('says where a model comes from only where its agent has several sources', () => {
    expect(sourceOf(opencode, opencode.models[0])).toBe('OpenRouter');
    expect(sourceOf(claude, claude.models[0])).toBe('');
  });
  it('words for what it found', () => {
    expect([WPK.found(0), WPK.found(1), WPK.found(3)]).toEqual(['No model matches', '1 model matches', '3 models match']);
    expect(WPK.favFound(3)).toBe('3 of your favourites match');
    expect(WPK.level('xhigh')).toBe('Extra high');
    expect(WPK.level('high')).toBe('High');
  });
});

describe("the key's words while the picker holds another agent", () => {
  it('names the held agent, its model, its effort and its source', () => {
    const app = appWith();
    const name = (e: string) => e[0].toUpperCase() + e.slice(1);
    expect(heldWords(app, { agentId: 'codex', model: 'gpt-5-6-sol', effort: 'high' }, name, true)).toEqual({ agentId: 'codex', name: 'Codex', model: 'GPT-5.6 Sol', effortWord: 'High', prov: '' });
    expect(heldWords(app, { agentId: 'opencode', model: 'anthropic/claude-opus-5-5' }, name, true).prov).toBe('Anthropic');
  });
});
