import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { applyAll, applyUpdate, load, refreshUpdates, there, verifyUpdate } from '../src/lib/agents-there/store.svelte';
import { confirmed, lumenItem, type UpdItem } from '../src/lib/agents-there/rules';
import { agentJobs, jobEnded, onAgentJob } from '../src/lib/state/agent-jobs.svelte';
import type { App } from '../src/lib/state/app.svelte';
import type { Agent, AgentJob, Machine, UpdateState } from '../src/lib/protocol/types';

const mac: Machine = { id: 'mac', name: 'Mac', self: true, online: true, os: 'mac' };
const pc = { ...mac, self: false, id: 'pc', name: 'PC' };
const update: UpdateState = { setUp: true, carrier: 'app', build: 21, version: '0.1.0', phase: 'idle', auto: false, first: false,
  offer: { build: 22, version: '0.1.0', size: 1, notes: '' } };
const provider: UpdItem = { key: 'pc:pi', kind: 'agent', agentId: 'pi', name: 'Pi', machineId: 'pc', to: '1.2.3' };
const job: AgentJob = { id: 'job', agentId: 'pi', kind: 'update', startedAt: 100, state: 'working', steps: [], machineId: 'pc' };
function client(call: ReturnType<typeof vi.fn>) {
  return { client: true, machines: [mac, pc], engine: { call, listen: vi.fn() }, warn: vi.fn(), has: () => false, fail: vi.fn() } as unknown as App;
}
beforeEach(() => { vi.useFakeTimers(); });
afterEach(() => { vi.useRealTimers(); agentJobs.clear(); jobEnded.on = null; });

it('a phone asks its primary computer to restart, and includes the ID only for a peer', async () => {
  const call = vi.fn().mockResolvedValue({ ...update, restartAsked: 1 });
  const app = client(call);
  await applyUpdate(app, lumenItem(mac, update)!);
  await applyUpdate(app, lumenItem(pc, { ...update, phase: 'failed', error: 'interrupted' })!);
  expect(call.mock.calls).toEqual([['update.set', { restart: true }], ['update.set', { machineId: 'pc', restart: true }]]);
  expect(lumenItem(pc, there(app).by.pc.update)?.working).toBe(true);
  expect(app.fail).not.toHaveBeenCalled();
});

it('waits for provider completion before peer and primary restarts, even if the job event was lost', async () => {
  const call = vi.fn(async (method: string) => {
    if (method === 'agent.update') return { job };
    if (method === 'agent.jobs') return { jobs: [{ ...job, state: 'done' }] };
    if (method === 'set.machine') return { agents: [] };
    return update;
  });
  const app = client(call);
  const groups = [{ machine: mac, items: [lumenItem(mac, update)!] }, { machine: pc, items: [lumenItem(pc, update)!, provider] }];
  const pending = applyAll(app, groups);
  await applyAll(app, groups);
  await vi.advanceTimersByTimeAsync(2900);
  expect(call.mock.calls).toEqual([['agent.update', { machineId: 'pc', agentId: 'pi' }]]);
  await vi.advanceTimersByTimeAsync(200);
  await pending;
  expect(call.mock.calls.filter(([m]) => m === 'update.set')).toEqual([
    ['update.set', { machineId: 'pc', restart: true }], ['update.set', { restart: true }],
  ]);
  expect(app.fail).not.toHaveBeenCalled();
});

it('does not regress a finished job when a delayed reply arrives', () => {
  onAgentJob({ ...job, state: 'done' });
  onAgentJob(job);
  expect(agentJobs.get('pc/pi')?.state).toBe('done');
});

it('repeats a remote read if a job ended during an earlier refresh', async () => {
  const call = vi.fn().mockResolvedValueOnce({ agents: [] }).mockResolvedValueOnce({ agents: [{ id: 'pi', version: '1.2.3' }] });
  const app = client(call);
  const pending = load(app, 'pc');
  onAgentJob({ ...job, state: 'done' });
  await pending;
  expect(there(app).by.pc.agents[0]?.version).toBe('1.2.3');
});

it('requires a live version or build before displaying success', () => {
  const agents = [{ id: 'pi', installed: true, version: '1.2.3' } as Agent];
  expect(confirmed(provider, { agents, cached: true })).toBe(false);
  expect(confirmed(provider, { agents: [] })).toBe(false);
  expect(confirmed(provider, { agents })).toBe(true);
  const item = lumenItem(pc, update)!;
  expect(confirmed(item, { agents, update })).toBe(false);
  expect(confirmed(item, { agents, update: { ...update, build: 22 } })).toBe(true);
});

it('treats a restart acknowledgement and disconnect as pending until the requested build is running', async () => {
  const call = vi.fn().mockResolvedValueOnce({...update, restartAsked: 1})
    .mockRejectedValueOnce(new Error('connection lost'))
    .mockResolvedValueOnce({...update, phase:'installing'})
    .mockResolvedValueOnce({...update, build:22, offer:undefined});
  const app = client(call);
  await applyUpdate(app, lumenItem(pc,update)!);
  await vi.advanceTimersByTimeAsync(2000);
  expect(there(app).verifying.pc.status).toContain('Waiting');
  await vi.advanceTimersByTimeAsync(4000);
  expect(there(app).verifying.pc.status).toBe('Running Build 22');
  expect(call.mock.calls.filter(([method])=>method==='update.set')).toHaveLength(1);
  expect(call.mock.calls.every(([,p])=>p.machineId==='pc')).toBe(true);
});

it('reports failed, rolled back and unreachable targets without sending a second restart', async () => {
  for (const [response, reason] of [
    [{...update,phase:'failed',error:'download failed'}, 'download failed'],
    [{...update,wentBack:{from:22,to:21,at:42}}, 'not confirmed'],
    [null, 'not confirmed'],
  ] as const) {
    const call = vi.fn().mockResolvedValueOnce({...update,restartAsked:1});
    if (response) call.mockResolvedValue(response);
    else call.mockRejectedValue(new Error('offline'));
    const app=client(call);
    await applyUpdate(app,lumenItem(pc,update)!);
    await vi.advanceTimersByTimeAsync(181000);
    expect(there(app).verifying.pc.status).toContain(reason);
    expect(call.mock.calls.filter(([method])=>method==='update.set')).toHaveLength(1);
  }
});

it('can recheck a timed-out restart without requesting another install', async () => {
  const call = vi.fn().mockResolvedValueOnce({ ...update, restartAsked: 1 }).mockRejectedValue(new Error('unreachable'));
  const app = client(call);
  await applyUpdate(app, lumenItem(pc, update)!);
  await vi.advanceTimersByTimeAsync(181000);
  expect(there(app).verifying.pc.timedOut).toBe(true);
  call.mockResolvedValue({ ...update, build: 22, offer: undefined });
  const retry = verifyUpdate(app, 'pc', 22);
  await vi.advanceTimersByTimeAsync(2000);
  await retry;
  expect(there(app).verifying.pc.status).toBe('Running Build 22');
  expect(there(app).verifying.pc.timedOut).toBeFalsy();
  expect(call.mock.calls.filter(([method]) => method === 'update.set')).toHaveLength(1);
});

it('reconciles a missed provider result on the correct peer after a phone reconnects', async () => {
  const call = vi.fn(async (method: string) => {
    if (method === 'agent.jobs') return { jobs: [{ ...job, machineId: undefined, state: 'done' }] };
    return { agents: [] };
  });
  const app = client(call);
  there(app);
  onAgentJob(job);
  refreshUpdates(app);
  await vi.advanceTimersByTimeAsync(0);
  expect(call).toHaveBeenCalledWith('agent.jobs', { machineId: 'pc' });
  expect(agentJobs.get('pc/pi')?.state).toBe('done');
  expect(call).not.toHaveBeenCalledWith('agent.update', expect.anything());
});

it('refreshes the expired offer and gives a specific reason without resending the install', async () => {
  const call = vi.fn().mockRejectedValueOnce(Object.assign(new Error('no update to install'), {code:'not-found'})).mockResolvedValue({ agents: [] });
  const app = client(call);
  await applyUpdate(app, lumenItem(pc, update)!);
  expect(app.warn).toHaveBeenCalledWith(expect.stringContaining('no longer available'));
  expect(call).toHaveBeenCalledWith('set.machine', {machineId:'pc'});
  expect(call.mock.calls.filter(([m]) => m === 'update.set')).toHaveLength(1);
});

it('a phone sends apply to its primary server and verifies even if restart cut off the reply', async () => {
  const call = vi.fn().mockRejectedValueOnce(new Error('disconnected')).mockResolvedValue({...update,carrier:'engine',build:22,offer:undefined});
  const app = client(call);
  await applyUpdate(app, lumenItem(mac,{...update,carrier:'engine'})!);
  await vi.advanceTimersByTimeAsync(2100);
  expect(call.mock.calls).toEqual([['update.apply',{}],['update.get',{}]]);
  expect(there(app).verifying.mac.status).toBe('Running Build 22');
  expect(app.warn).not.toHaveBeenCalled();
});
