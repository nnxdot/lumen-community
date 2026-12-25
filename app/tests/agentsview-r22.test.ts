// R22 (Agents per computer, the update key): the rules alone (src/lib/agents-there/rules.ts). What counts as an
// update, only what Lumen can update reaches the key (her rule), grouping by computer with this computer first,
// counting, offline computers left out, a failed update shown until it is tried again, and Update all's order.
import { describe, expect, it } from 'vitest';
import type * as P from '../src/lib/protocol/types';
import { cmpVersion, counts, lumenItem, newer, onWebsite, summaryOf, updatable, updateAllOrder, updatesOf, type AgentX } from '../src/lib/agents-there/rules';

const ASKS = { plan: 'asks', acceptEdits: 'asks', auto: 'asks', fullAccess: 'asks' } as const;
const ag = (id: string, x: Partial<AgentX> = {}): AgentX => ({ id, name: id[0].toUpperCase() + id.slice(1), mark: 'X', installed: true, version: '1.0.0', models: [], access: ASKS, ...x });
const M = (id: string, x: Partial<P.Machine> = {}): P.Machine => ({ id, name: id, os: 'mac', online: true, self: false, ...x });
const UP = (x: Partial<P.UpdateState> = {}): P.UpdateState => ({ setUp: true, carrier: 'app', version: '1.0.9', build: 9, auto: true, first: false, phase: 'idle', ...x });
const OFFER = { version: '1.1.0', build: 10, notes: '', size: 1 };
const noJob = () => undefined;

describe('versions', () => {
  it('compares by numbers, not by text', () => {
    expect(cmpVersion('2.1.10', '2.1.9')).toBeGreaterThan(0);
    expect(cmpVersion('0.66.1', '0.66.1')).toBe(0);
    expect(cmpVersion('1.0', '1.0.1')).toBeLessThan(0);
    expect(cmpVersion('3000.16.16', '3000.16.11 (Devin)')).toBeGreaterThan(0);
  });
  it('a newer version only for an installed agent with one, and never for another account of a program', () => {
    expect(newer(ag('claude', { version: '2.1.4', latest: '2.1.9' }))).toBe('2.1.9');
    expect(newer(ag('claude', { version: '2.1.9', latest: '2.1.9' }))).toBeUndefined();
    expect(newer(ag('claude', { version: '2.2.0', latest: '2.1.9' }))).toBeUndefined();
    expect(newer(ag('claude', { installed: false, version: undefined, latest: '2.1.9' }))).toBeUndefined();
    expect(newer(ag('claude~work', { base: 'claude', version: '2.1.4', latest: '2.1.9' }))).toBeUndefined();
    expect(newer(ag('codex'))).toBeUndefined();
  });
  it('Lumen can update it, or only its website can', () => {
    const can = ag('codex', { version: '0.64.0', latest: '0.66.1', canUpdate: true });
    const cant = ag('muse', { version: '1.4.2', latest: '1.5.0', canUpdate: false });
    const unsaid = ag('pi', { version: '1.0.0', latest: '1.1.0' });
    expect([updatable(can), onWebsite(can)]).toEqual([true, false]);
    expect([updatable(cant), onWebsite(cant)]).toEqual([false, true]);
    expect([updatable(unsaid), onWebsite(unsaid)]).toEqual([false, true]);
  });
});

describe('the update key', () => {
  const here = M('mac', { self: true, name: 'Mac mini' });
  const box = M('box', { os: 'linux', name: 'build-box' });
  const pc = M('pc', { os: 'windows', name: 'workpc' });
  const off = M('off', { online: false, name: 'old-imac' });
  const by: Record<string, { agents: P.Agent[]; update?: P.UpdateState | null; cached?: boolean }> = {
    mac: {
      agents: [
        ag('claude', { version: '2.1.4', latest: '2.1.9', canUpdate: true }),
        ag('claude~work', { base: 'claude', name: 'Claude Code 2', version: '2.1.4', latest: '2.1.9', canUpdate: true }),
        ag('claude~api', { base: 'claude', name: 'Claude Code API', version: '2.1.4', latest: '2.1.9', canUpdate: true }),
        ag('muse', { version: '1.4.2', latest: '1.5.0', canUpdate: false }),
        ag('acp:lumi', { bot: true, version: '1.0.0', latest: '1.1.0', canUpdate: true }),
      ],
      update: UP({ phase: 'ready', offer: OFFER }),
    },
    box: { agents: [ag('codex', { version: '0.64.0', latest: '0.66.1', canUpdate: true })], update: UP({ carrier: 'engine', version: '31', offer: { ...OFFER, version: '32' } }) },
    pc: { agents: [ag('opencode', { version: '2.2.6', latest: '2.2.6', canUpdate: true })], update: UP() },
    off: { agents: [ag('codex', { version: '0.1.0', latest: '0.66.1', canUpdate: true })], update: UP({ offer: OFFER }), cached: true },
  };

  it('groups by computer, this computer first, and leaves out computers with nothing and those offline', () => {
    const g = updatesOf([box, pc, off, here], by, noJob);
    expect(g.map((x) => x.machine.id)).toEqual(['mac', 'box']);
  });
  it('shows only what Lumen can update: no Muse (its website), no bot, one Claude Code for its three accounts', () => {
    const [mine] = updatesOf([here], by, noJob);
    expect(mine.items.map((i) => i.key)).toEqual(['mac:lumen', 'mac:claude']);
    expect(mine.items[1]).toMatchObject({ from: '2.1.4', to: '2.1.9', accounts: 3 });
    expect(mine.items[0]).toMatchObject({ kind: 'app', name: 'Lumen for Mac', from: '1.0.9', to: '1.1.0' });
  });
  it('a lone engine is Lumen Server; a computer whose Lumen is up to date says nothing of it', () => {
    expect(lumenItem(box, by.box.update)).toMatchObject({ kind: 'engine', name: 'Lumen Server', from: '31', to: '32' });
    expect(lumenItem(pc, by.pc.update)).toBeNull();
    expect(lumenItem(pc, UP({ setUp: false, offer: OFFER }))).toBeNull();
    expect(lumenItem(M('w', { os: 'windows' }), UP({ offer: OFFER }))?.name).toBe('Lumen for Windows');
  });
  it('counts, and a failed update is counted and offered again even before the newest is known', () => {
    const failed: P.AgentJob = { id: 'j1', agentId: 'codex', kind: 'update', state: 'failed', startedAt: 1, steps: [], words: "couldn't write to its folder" };
    const job = (m: string, a: string) => (m === 'box' && a === 'codex' ? failed : undefined);
    const g = updatesOf([here, box], by, job);
    expect(counts(g)).toEqual({ total: 4, failed: 1, machines: 2 });
    expect(g[1].items.find((i) => i.agentId === 'codex')).toMatchObject({ failed: "couldn't write to its folder", jobId: 'j1' });
    // A failed update of an agent Lumen can't update is never on the key.
    const museFailed = (m: string, a: string) => (a === 'muse' ? { ...failed, agentId: 'muse' } : undefined);
    expect(updatesOf([here], by, museFailed)[0].items.some((i) => i.agentId === 'muse')).toBe(false);
  });
  it('a running update shows as running and is not started again by Update all', () => {
    const running: P.AgentJob = { id: 'j2', agentId: 'claude', kind: 'update', state: 'working', startedAt: 1, steps: [] };
    const g = updatesOf([here, box], by, (m, a) => (m === 'mac' && a === 'claude' ? running : undefined));
    expect(g[0].items.find((i) => i.agentId === 'claude')).toMatchObject({ working: true });
    expect(updateAllOrder(g).some((i) => i.agentId === 'claude' && i.machineId === 'mac')).toBe(false);
  });
  it("Update all restarts this computer's Lumen last", () => {
    const order = updateAllOrder(updatesOf([here, box], by, noJob)).map((i) => i.key);
    expect(order[order.length - 1]).toBe('mac:lumen');
    expect(order).toContain('box:lumen');
  });
  it('a Lumen update that failed shows its words', () => {
    expect(lumenItem(here, UP({ phase: 'failed', error: 'the download was cut', offer: OFFER }))).toMatchObject({ failed: 'the download was cut' });
  });
});

describe("a computer's summary", () => {
  it('counts agents, updates and sign-ins, and folds the missing ones', () => {
    const s = summaryOf([
      ag('claude', { version: '2.1.4', latest: '2.1.9', canUpdate: true }),
      ag('cursor', { problem: 'not-signed-in' }),
      ag('antigravity', { installed: false, version: undefined }),
      ag('muse', { installed: false, problem: 'not-here' }),
      ag('fake'),
    ]);
    expect(s).toMatchObject({ agents: 2, updates: 1, signIn: 1 });
    expect(s.missing.map((a) => a.id)).toEqual(['antigravity']);
  });
});
