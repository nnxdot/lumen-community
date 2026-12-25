// Round 22 (lane usage, docs/reports/R22-USAGE.md): pickers offer only the agents the chosen computer has. This
// computer's own list for itself; another computer's as `set.machine` answered (asked once); while it is not known,
// only the agent already chosen; never one not installed there or that can't run there. New thread moves to an agent
// the computer has. And a row's project icon with its status point.
import { describe, expect, it, beforeEach } from 'vitest';
import type { Agent, Machine } from '../src/lib/protocol/types';
import { agentsAnywhere, fallbackAgent, fitNewThread, forgetTheirs, offered, offeredOn, refreshModels } from '../src/lib/state/machine-agents.svelte';
import { projectFace } from '../src/lib/phone/row-mark';

const ag = (id: string, over: Partial<Agent> = {}): Agent => ({ id, name: id, mark: '', installed: true, models: [], access: {} as Agent['access'], ...over });
const tick = () => new Promise((r) => setTimeout(r, 0));

function fakeApp(own: Agent[], machines: Machine[], answers: Record<string, Agent[]>) {
  const calls: string[] = [];
  const app = {
    agents: own,
    machines,
    settings: { defaultAgent: 'claude' },
    newThread: null as null | { agentId: string; projectId?: string; machineId?: string; access: string; text: string; model?: string },
    machine: (id: string | undefined) => machines.find((m) => m.id === id),
    project: (id: string | undefined) => (id === 'p-far' ? { id, machineId: 'far' } : undefined),
    agent: (id: string | undefined) => own.find((a) => a.id === id),
    startsWith: () => ({}),
    engine: {
      call: async (method: string, p: { machineId: string }) => {
        calls.push(`${method}:${p.machineId}`);
        if (!answers[p.machineId]) throw new Error('offline');
        return { agents: answers[p.machineId] };
      },
    },
  };
  return { app: app as never as Parameters<typeof offeredOn>[0] & typeof app, calls };
}

const self: Machine = { id: 'me', name: 'Mac', os: 'mac', online: true, self: true };
const far: Machine = { id: 'far', name: 'workpc', os: 'windows', online: true, self: false };

beforeEach(() => forgetTheirs());

describe('offered', () => {
  it('keeps installed agents that can run there, and one needing a sign-in', () => {
    const list = [ag('claude'), ag('codex', { installed: false }), ag('muse', { problem: 'not-here' }), ag('cursor', { problem: 'not-signed-in' })];
    expect(offered(list).map((a) => a.id)).toEqual(['claude', 'cursor']);
  });
});

describe('offeredOn', () => {
  it("offers this computer's own agents for itself and for no computer", () => {
    const { app, calls } = fakeApp([ag('claude'), ag('pi', { installed: false })], [self, far], {});
    expect(offeredOn(app, undefined).map((a) => a.id)).toEqual(['claude']);
    expect(offeredOn(app, 'me').map((a) => a.id)).toEqual(['claude']);
    expect(calls).toEqual([]);
  });
  it("asks another computer once, offers only the chosen agent until it answers, then that computer's own", async () => {
    const { app, calls } = fakeApp([ag('claude'), ag('codex')], [self, far], { far: [ag('codex'), ag('muse'), ag('claude', { installed: false })] });
    expect(offeredOn(app, 'far', 'codex').map((a) => a.id)).toEqual(['codex']);
    expect(offeredOn(app, 'far').map((a) => a.id)).toEqual([]);
    await tick();
    await tick();
    expect(offeredOn(app, 'far').map((a) => a.id)).toEqual(['codex', 'muse']);
    expect(calls).toEqual(['set.machine:far']);
    expect(agentsAnywhere(app).map((a) => a.id)).toEqual(['claude', 'codex', 'muse']);
  });
  it('never asks an offline computer, and asks again after a failed ask', async () => {
    const off = { ...far, online: false };
    const { app, calls } = fakeApp([ag('claude')], [self, off], {});
    expect(offeredOn(app, 'far')).toEqual([]);
    expect(calls).toEqual([]);
    off.online = true;
    offeredOn(app, 'far');
    await tick();
    await tick();
    offeredOn(app, 'far');
    await tick();
    expect(calls).toEqual(['set.machine:far', 'set.machine:far']);
  });
});

describe('New thread keeps an agent its computer has', () => {
  it('falls back to her default there, else the first ready one', () => {
    expect(fallbackAgent([ag('codex'), ag('claude')], 'claude')?.id).toBe('claude');
    expect(fallbackAgent([ag('lumi', { bot: true }), ag('cursor', { problem: 'not-signed-in' }), ag('codex')], 'claude')?.id).toBe('codex');
    expect(fallbackAgent(null, 'claude')).toBeUndefined();
  });
  it("moves to one the project's computer has once that computer answered", async () => {
    const { app } = fakeApp([ag('claude'), ag('codex')], [self, far], { far: [ag('codex')] });
    app.newThread = { agentId: 'claude', projectId: 'p-far', access: 'acceptEdits', text: '', model: 'opus' };
    fitNewThread(app);
    expect(app.newThread.agentId).toBe('claude');
    await tick();
    await tick();
    fitNewThread(app);
    expect(app.newThread).toMatchObject({ agentId: 'codex', model: undefined });
  });
});

describe('projectFace', () => {
  it('shows the icon with a point only for the states that need her', () => {
    expect(projectFace(undefined, { icon: 'shield-alert', tone: 'amber' })).toBeNull();
    expect(projectFace('blob:x', { icon: 'shield-alert', tone: 'amber' })).toEqual({ src: 'blob:x', point: 'amber', ring: false });
    expect(projectFace('blob:x', { icon: 'circle-check', tone: 'grey' })?.point).toBeNull();
    expect(projectFace('blob:x', { icon: 'ring', tone: 'work' })).toEqual({ src: 'blob:x', point: null, ring: true });
    for (const t of ['ask', 'green', 'red']) expect(projectFace('u', { icon: 'x', tone: t })?.point).toBe(t);
  });
});

describe('live model picker', () => {
  it('updates an already loaded remote catalogue, keeps it offline and retries on reconnect', async () => {
    const machine = { ...far };
    const answers = { far: [ag('codex')] };
    const { app, calls } = fakeApp([ag('claude')], [self, machine], answers);
    offeredOn(app, 'far');
    await tick();
    answers.far = [ag('codex', { models: [{ id: 'new', name: 'New' }] })];
    const first = refreshModels(app, 'far', 'codex');
    expect(refreshModels(app, 'far', 'codex')).toBe(first);
    expect(await first).toBe(true);
    expect(offeredOn(app, 'far')[0].models[0].id).toBe('new');
    expect(offeredOn(app, undefined)[0].id).toBe('claude');
    machine.online = false;
    expect(await refreshModels(app, 'far', 'codex')).toBe(false);
    expect(offeredOn(app, 'far')[0].models[0].id).toBe('new');
    expect(calls).toHaveLength(2);
    machine.online = true;
    answers.far = [ag('codex', { models: [{ id: 'newer', name: 'Newer' }] })];
    await refreshModels(app, 'far', 'codex');
    expect(offeredOn(app, 'far')[0].models[0].id).toBe('newer');
  });

  it('throttles automatic local checks per provider and lets manual refresh bypass the delay', async () => {
    const { app, calls } = fakeApp([ag('codex'), ag('claude')], [self], { me: [ag('codex')] });
    for (const id of ['codex', 'codex', 'claude']) await refreshModels(app, undefined, id);
    expect(calls).toHaveLength(2);
    await refreshModels(app, undefined, 'codex', true);
    expect(calls).toHaveLength(3);
  });
});
