// Settings (docs/SETTINGS.md): the MockEngine's settings and ACP methods behave as lumen-engine's do and pass the
// protocol's strict checks; the app keeps the settings from the snapshot and the event, New thread starts with them,
// and the first open shows what to do until there is a project and a thread.
import { describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { EVENTS, METHODS, check } from '../src/lib/protocol/schema';
import type { EventFrame, Method, Params, Reply } from '../src/lib/protocol/types';
import { App } from '../src/lib/state/app.svelte';
import { acpId, details, splitArgs } from '../src/lib/state/settings';
import { tryDemo } from '../src/lib/screens/first/try-demo';

async function connected(data: Parameters<typeof world>[0] = 'demo', opts = {}) {
  const e = new MockEngine(world(data), { still: true, speed: 0, ...opts });
  const events: EventFrame[] = [];
  e.listen((f) => events.push(f));
  await e.hello({ token: 't', client: { name: 'test', version: '0' } });
  await e.sync();
  const call = async <M extends Method>(m: M, p: Params<M>): Promise<Reply<M>> => {
    expect(check(METHODS[m].params, p, true), `${m} params`).toEqual([]);
    const r = await e.call(m, p);
    expect(check(METHODS[m].reply, r, true), `${m} reply`).toEqual([]);
    return r;
  };
  return { e, events, call };
}
const tick = () => new Promise((r) => setTimeout(r, 5));

describe('settings in the MockEngine', () => {
  it('starts on the defaults, in the snapshot and from settings.get', async () => {
    const { e, call } = await connected();
    const snap = await e.sync();
    expect(snap.settings).toEqual({ defaultModels: {}, defaultEfforts: {}, defaultAccess: 'acceptEdits', defaultWorktree: false });
    const g = await call('settings.get', {});
    expect(g.settings).toEqual(snap.settings);
    expect(g.about.dataDir).toBeTruthy();
    expect(g.acp).toEqual([]);
    const none = await connected('demo', { features: [] });
    expect((await none.e.sync()).settings).toBeUndefined();
    await expect(none.e.call('settings.get', {})).rejects.toMatchObject({ code: 'bad-request' });
  });

  it('sets, merges and clears; one wrong field changes nothing; events follow', async () => {
    const { events, call } = await connected();
    const r = await call('settings.set', { defaultAgent: 'codex', defaultModels: { codex: 'gpt-5-6-mini' }, defaultAccess: 'auto', defaultWorktree: true, machineName: "  Sam's PC " });
    expect(r.settings).toMatchObject({ defaultAgent: 'codex', defaultModels: { codex: 'gpt-5-6-mini' }, defaultAccess: 'auto', defaultWorktree: true, machineName: "Sam's PC" });
    await tick();
    const seen = events.map((f) => f.event);
    expect(seen).toContain('settings');
    expect(seen).toContain('machines');
    for (const f of events) expect(check(EVENTS[f.event], f.data, true), f.event).toEqual([]);
    const r2 = await call('settings.set', { defaultModels: { claude: 'opus-5-5', codex: '' }, machineName: '' });
    expect(r2.settings.defaultModels).toEqual({ claude: 'opus-5-5' });
    expect(r2.settings.machineName).toBeUndefined();
    const before = r2.settings;
    const { e } = await connected();
    void e;
    await expect(call('settings.set', { defaultWorktree: false, defaultAgent: 'nobody' })).rejects.toMatchObject({ code: 'bad-request' });
    await expect(call('settings.set', { defaultWorktree: false, machineName: 'x'.repeat(65) })).rejects.toMatchObject({ code: 'bad-request' });
    expect((await call('settings.get', {})).settings).toEqual(before);
  });

  it('a phone may not make Full access the default, rename the computer or touch ACP agents', async () => {
    const { call } = await connected('demo', { client: true });
    const g = await call('settings.get', {});
    expect(g.about.dataDir).toBeUndefined();
    expect(g.acp).toBeUndefined();
    await call('settings.set', { defaultAccess: 'auto' });
    await expect(call('settings.set', { defaultAccess: 'fullAccess' })).rejects.toMatchObject({ code: 'unauthorized' });
    await expect(call('settings.set', { machineName: 'Phone' })).rejects.toMatchObject({ code: 'unauthorized' });
    await expect(call('acp.put', { id: 'x', command: 'x' })).rejects.toMatchObject({ code: 'unauthorized' });
  });

  it('adds, lists, replaces and removes ACP agents, never sending an environment back', async () => {
    const { e, call } = await connected('fresh');
    const r = await call('acp.put', { id: 'goose', name: 'Goose', command: 'goose', arguments: ['acp'], env: { GOOSE_KEY: 'secret' } });
    expect(r.agent).toMatchObject({ id: 'acp:goose', name: 'Goose', installed: true });
    const snap = await e.sync();
    expect(snap.agents.map((a) => a.id)).toEqual(['claude', 'codex', 'acp:goose', 'fake']);
    const g = await call('settings.get', {});
    expect(g.acp).toEqual([{ id: 'goose', name: 'Goose', command: 'goose', arguments: ['acp'], env: ['GOOSE_KEY'] }]);
    expect(JSON.stringify(g)).not.toContain('secret');
    await call('settings.set', { defaultAgent: 'acp:goose' });
    await call('acp.remove', { id: 'goose' });
    expect((await call('settings.get', {})).settings.defaultAgent).toBeUndefined();
    await expect(call('acp.remove', { id: 'goose' })).rejects.toMatchObject({ code: 'not-found' });
    await expect(call('acp.put', { id: 'bad id!', command: 'x' })).rejects.toMatchObject({ code: 'bad-request' });
  });
});

describe('settings in the app', () => {
  it('keeps them from the snapshot and the event, and New thread starts with them', async () => {
    const e = new MockEngine(world('demo'), { still: true, speed: 0 });
    const app = new App(e);
    await app.connect();
    expect(app.settings?.defaultAccess).toBe('acceptEdits');
    await e.call('settings.set', { defaultAgent: 'codex', defaultModels: { codex: 'gpt-5-6-mini' }, defaultEfforts: { codex: 'high' }, defaultAccess: 'plan', defaultWorktree: true });
    await tick();
    flushSync();
    expect(app.settings?.defaultAgent).toBe('codex');
    app.setFilter({ projectId: app.projects.find((p) => p.isGit)!.id });
    app.startNew();
    expect(app.newThread).toMatchObject({ agentId: 'codex', model: 'gpt-5-6-mini', effort: 'high', access: 'plan', worktree: true });
    // A project that is not a repository: no worktree.
    const plain = app.projects.find((p) => !p.isGit);
    if (plain) {
      app.pickProject(plain.id);
      expect(app.newThread?.worktree).toBe(false);
    }
    // An agent that is not ready as the default: the first that is.
    await e.call('settings.set', { defaultAgent: 'cursor' });
    await tick();
    app.startNew();
    expect(app.newThread?.agentId).toBe('claude');
    app.dispose();
  });

  it('opens Settings on a part and Back closes it; selecting a thread closes it', async () => {
    const e = new MockEngine(world('demo'), { still: true, speed: 0 });
    const app = new App(e);
    await app.connect();
    app.openSettings('agents');
    expect(app.settingsTab).toBe('agents');
    app.back();
    expect(app.settingsTab).toBeNull();
    app.openSettings();
    app.select(app.all[0]);
    expect(app.settingsTab).toBeNull();
    app.dispose();
  });

  it('shows the first steps until there is a project and a thread', async () => {
    const e = new MockEngine(world('fresh'), { still: true, speed: 0 });
    const app = new App(e);
    await app.connect();
    expect(app.firstRun).toBe(true);
    await tryDemo(app);
    await tick();
    flushSync();
    expect(app.all.length).toBe(1);
    expect(app.firstRun).toBe(true);
    await app.addProject('/Users/you/Developer/lumen');
    await tick();
    flushSync();
    expect(app.projects.length).toBe(1);
    expect(app.firstRun).toBe(false);
    app.dispose();
  });
});

describe('settings helpers', () => {
  it('splits arguments and makes ACP ids', () => {
    expect(splitArgs('acp --model "big one" \'x y\'')).toEqual(['acp', '--model', 'big one', 'x y']);
    expect(splitArgs('   ')).toEqual([]);
    expect(acpId('Goose', [])).toBe('goose');
    expect(acpId('Goose', ['goose'])).toBe('goose-2');
    expect(acpId('🦊 Fox Agent', [])).toBe('fox-agent');
    expect(acpId('!!!', [])).toBe('agent');
  });

  it('words the details for a report without paths or names', async () => {
    const e = new MockEngine(world('demo'), { still: true, speed: 0 });
    const app = new App(e);
    await app.connect();
    const g = await e.call('settings.get', {});
    const text = details(app, g);
    expect(text).toContain('Lumen Next');
    expect(text).toContain('Claude Code');
    for (const p of app.projects) expect(text).not.toContain(p.path);
    for (const p of app.projects) expect(text).not.toContain(p.name);
    expect(text).not.toContain(g.about.dataDir!);
    app.dispose();
  });
});
