// r20-mentions: "@" finds models (by their shown name and short forms) and projects (by name), puts them in as words,
// and sends them as data; the rule for a message that begins with a model; the chips' words (mention-kinds.ts).
import { describe, expect, it } from 'vitest';
import type { App } from '../src/lib/state/app.svelte';
import type { Agent, Mention, Model, Project } from '../src/lib/protocol/types';
import { chipWords, clearKinds, forHelpersOnly, kindParts, kindPut, mentionsIn, modelItems, modelRank, projectItems, projectRank } from '../src/lib/newthread/mention-kinds';

const m = (id: string, name = ''): Model => ({ id, name }) as Model;
const OPUS = m('claude-opus-5-5', 'Opus 5.5');
const SONNET = m('claude-sonnet-5-5', 'Sonnet 5.5');
const GPT = m('gpt-6.2', 'GPT-6.2');
const FLASH = m('google/gemini-3-flash', 'Gemini 3 Flash');
const PRO = m('google/gemini-3-pro', 'Gemini 3 Pro');

const agents = [
  { id: 'claude', name: 'Claude Code', installed: true, models: [OPUS, SONNET] },
  { id: 'codex', name: 'Codex', installed: true, models: [GPT] },
  { id: 'opencode', name: 'OpenCode', installed: true, models: [FLASH, PRO, m('anthropic/claude-opus-5-5', 'Opus 5.5')] },
  { id: 'cursor', name: 'Cursor', installed: false, models: [m('cursor-opus', 'Opus 5.5')] },
  { id: 'lumi', name: 'Lumi', installed: true, models: [m('lumi-model', 'Opus lumi')] },
] as unknown as Agent[];
const projects = [
  { id: 'p1', name: 'lumen', machineId: 'pc', order: 0 },
  { id: 'p2', name: 'DEMOServer', machineId: 'pc', order: 1 },
  { id: 'p3', name: 'demo-site', machineId: 'mac', order: 2 },
] as unknown as Project[];
const machines = [
  { id: 'pc', name: 'workpc', self: true },
  { id: 'mac', name: 'mini mac', self: false },
];
const app = {
  has: (f: string) => f === 'mentions-typed',
  agents,
  isBot: (id: string) => id === 'lumi',
  shells: new Map([['t1', { id: 't1', agentId: 'claude', projectId: 'p1', machineId: 'pc' }]]),
  newThread: null,
  projects,
  machines,
  machine: (id?: string) => machines.find((x) => x.id === id),
  project: (id?: string) => projects.find((x) => x.id === id),
} as unknown as App;

describe('finding a model', () => {
  it('by its shown name and its short forms', () => {
    expect(modelRank('opus', OPUS, 'Claude Code')).toBe(0);
    expect(modelRank('Opus 5.5', OPUS)).toBe(0);
    expect(modelRank('gpt-6.2', GPT, 'Codex')).toBe(0);
    expect(modelRank('gpt6.2', GPT)).toBe(0);
    expect(modelRank('gemini flash', FLASH, 'OpenCode')).toBeGreaterThanOrEqual(0);
    expect(modelRank('gemini flash', PRO, 'OpenCode')).toBe(-1);
    expect(modelRank('flash', FLASH)).toBe(1);
    expect(modelRank('anthropic', OPUS)).toBe(2);
    expect(modelRank('codex', GPT, 'Codex')).toBe(2);
    expect(modelRank('opus check', OPUS)).toBe(-1);
  });
  it('lists every agent she has, never a bot or one not installed; the thread own agent first', () => {
    const items = modelItems(app, 't1', 'opus');
    expect(items.map((i) => [i.label, i.detail])).toEqual([
      ['Opus 5.5', 'Claude Code'],
      ['Opus 5.5', 'OpenCode · anthropic'],
    ]);
    expect(items.every((i) => i.kind === 'model')).toBe(true);
    expect(modelItems(app, 't1', 'gemini flash').map((i) => i.label)).toEqual(['Gemini 3 Flash']);
    expect(modelItems(app, 't1', '').map((i) => i.detail)).toEqual(['Claude Code', 'Claude Code']);
    expect(modelItems({ ...app, has: () => false } as unknown as App, 't1', 'opus')).toEqual([]);
  });
});

describe('finding a project', () => {
  it('by name, on every computer, never the thread own', () => {
    expect(projectRank('demo', 'DEMOServer')).toBe(0);
    expect(projectRank('server', 'DEMOServer')).toBe(1);
    expect(projectRank('zzz', 'DEMOServer')).toBe(-1);
    const items = projectItems(app, 't1', 'demo');
    expect(items.map((i) => [i.label, i.detail])).toEqual([
      ['DEMOServer', 'Project'],
      ['demo-site', 'On mini mac'],
    ]);
    expect(projectItems(app, 't1', 'lumen')).toEqual([]);
  });
});

describe('what a box sends', () => {
  it('puts the name in as words and sends the ones still there, in order, as data', () => {
    clearKinds('t1');
    expect(kindPut('t1', { key: 'm:claude\u0000claude-opus-5-5', label: 'Opus 5.5', kind: 'model' })).toBe('@Opus 5.5 ');
    expect(kindPut('t1', { key: 'p:p2', label: 'DEMOServer', kind: 'project' })).toBe('@DEMOServer ');
    expect(mentionsIn('t1', 'do it like @DEMOServer, @Opus 5.5 check')).toEqual([
      { kind: 'project', projectId: 'p2', label: 'DEMOServer' },
      { kind: 'model', agentId: 'claude', model: 'claude-opus-5-5', label: 'Opus 5.5' },
    ]);
    expect(mentionsIn('t1', 'the words were edited away')).toEqual([]);
    expect(mentionsIn('other', '@Opus 5.5 hi')).toEqual([]);
    clearKinds('t1');
    expect(mentionsIn('t1', '@Opus 5.5 hi')).toEqual([]);
  });
  it('the rule: only a message that begins with model mentions is for the helpers alone', () => {
    const ms: Mention[] = [{ kind: 'model', agentId: 'claude', model: 'claude-opus-5-5', label: 'Opus 5.5' }];
    expect(forHelpersOnly('@Opus 5.5 check the tests', ms)).toBe(true);
    expect(forHelpersOnly('Fix the login. @Opus 5.5 check the tests', ms)).toBe(false);
    expect(forHelpersOnly('like @DEMOServer', [{ kind: 'project', projectId: 'p2', label: 'DEMOServer' }])).toBe(false);
  });
});

describe('the chips', () => {
  it('say what each does, and a project on another computer honestly', () => {
    expect(chipWords(app, 't1', { kind: 'model', agentId: 'claude', model: 'x', label: 'Opus 5.5' })).toBe('Asks Opus 5.5 as a helper');
    expect(chipWords(app, 't1', { kind: 'project', projectId: 'p2', label: 'DEMOServer' })).toBe('Lets the agent read DEMOServer');
    expect(chipWords(app, 't1', { kind: 'project', projectId: 'p3', label: 'demo-site' })).toBe("On mini mac, can't be read from here");
    expect(chipWords(app, 't1', { kind: 'project', projectId: 'p3', label: 'demo-site', reach: 'away' })).toBe("On mini mac, can't be read from here");
    expect(chipWords(app, 't1', { kind: 'project', projectId: 'p9', label: 'Lost', reach: 'gone' })).toBe('No project called Lost now');
  });
  it('find each mention in the words, once, in order', () => {
    const ms: Mention[] = [
      { kind: 'project', projectId: 'p2', label: 'DEMOServer' },
      { kind: 'model', agentId: 'claude', model: 'x', label: 'Opus 5.5' },
    ];
    const ps = kindParts('@Opus 5.5 do it like @DEMOServer.', ms);
    expect(ps.map((p) => [p.text, p.mention?.kind])).toEqual([
      ['@Opus 5.5', 'model'],
      [' do it like ', undefined],
      ['@DEMOServer', 'project'],
      ['.', undefined],
    ]);
    expect(kindParts('plain', undefined)).toEqual([{ text: 'plain' }]);
  });
});

it('retains both destinations of identical model names in either order', () => {
  const models = ['openrouter', 'vercel-ai-pass', 'opencode'].map(provider => ({id: provider + '/demo', name: 'Shared', provider}));
  const here = {...app, agents: [{ ...agents[2], models }]} as unknown as App;
  const items = modelItems(here, 't1', 'Shared');
  expect(items.map(i => i.detail)).toEqual(['OpenCode · OpenRouter','OpenCode · Vercel AI Pass','OpenCode']);
  for (const order of [items, [...items].reverse()]) {
    const draft = order.map(i => kindPut('routes', i)).join('');
    expect(mentionsIn('routes', draft).map(m => m.model)).toEqual(order.map(i => i.key.split('\u0000')[1]));
    clearKinds('routes');
  }
});
