// GITHUB.md (round 9, lane github): the history's graph, how a GitHub link and a remote are read, and the MockEngine's
// branches, stashes, history, conflicts and GitHub methods, each reply passing the protocol's strict checks.
import { describe, expect, it } from 'vitest';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { check } from '../src/lib/protocol/schema';
import { GITHUB_METHODS } from '../src/lib/protocol/schema-github';
import type { Method } from '../src/lib/protocol/types';
import { layout, lanePitch, pathsOf } from '../src/lib/screens/git/graph';
import { readLink, repoOfRemote } from '../src/lib/screens/git/links';
import { WG } from '../src/lib/screens/git/words-git';

async function connected() {
  const e = new MockEngine(world('demo'), { still: true, speed: 0 });
  await e.hello({ token: 't', client: { name: 'test', version: '0' } });
  await e.sync();
  await e.call('git.state', { projectId: 'p-lumen' });
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const call = async (m: Method, p: any): Promise<any> => {
    const spec = GITHUB_METHODS[m]!;
    expect(check(spec.params, p, true), `${m} params`).toEqual([]);
    const r = await e.call(m, p as never);
    expect(check(spec.reply, r, true), `${m} reply`).toEqual([]);
    return r;
  };
  return { e, call };
}

describe("a history's graph", () => {
  it('keeps a wide branch fan and all its commit dots inside the history gutter', () => {
    for (const count of [1, 6, 7, 20, 90]) {
      const tips = Array.from({length:count}, (_,i)=>'tip-'+i);
      const rows = layout([{id:'head',parents:tips}, ...tips.map(id=>({id,parents:[]}))], 'head');
      const w = lanePitch(Math.max(...rows.map(r=>r.width)));
      expect(w).toBeGreaterThan(0);
      if (count<=6) expect(w).toBe(12);
      expect(rows.at(-1)?.col).toBe(count-1);
      for(const r of rows) {
        expect(r.col*w).toBeLessThanOrEqual(60.0001);
        for (const s of r.segs) expect(Math.max(s.from,s.to)*w).toBeLessThanOrEqual(60.0001);
      }
    }
  });
  it('keeps the first parent in its lane, opens a lane for a merge, and joins it again', () => {
    // d merges c (on a side line) into b; c and b both come from a.
    const rows = layout(
      [
        { id: 'd', parents: ['b', 'c'] },
        { id: 'c', parents: ['a'] },
        { id: 'b', parents: ['a'] },
        { id: 'a', parents: [] },
      ],
      'd',
    );
    expect(rows.map((r) => r.col)).toEqual([0, 1, 0, 0]);
    expect(rows[0].merge && rows[0].main).toBe(true);
    expect(rows[1].main).toBe(false);
    expect(rows[2].main && rows[3].main).toBe(true);
    // The side line joins the first lane at a.
    expect(rows[3].segs.some((s) => s.from === 1 && s.to === 0 && s.half === 'top')).toBe(true);
    // A row with nothing after it draws no line below its dot.
    expect(rows[3].segs.some((s) => s.half === 'bottom')).toBe(false);
    expect(pathsOf(rows[0], 12, 52, 7).length).toBe(rows[0].segs.length);
  });

  it('gives two branch tips their own lanes', () => {
    const rows = layout([
      { id: 'x', parents: ['m'] },
      { id: 'y', parents: ['m'] },
      { id: 'm', parents: [] },
    ]);
    expect(rows.map((r) => r.col)).toEqual([0, 1, 0]);
    expect(rows[1].width).toBe(2);
  });
});

describe('GitHub links and remotes', () => {
  it('reads a pull request, an issue and a commit, and nothing else', () => {
    expect(readLink('https://github.com/acme/lumen/pull/12')).toEqual({ repo: 'acme/lumen', tab: 'prs', item: { k: 'pr', n: 12 } });
    expect(readLink('https://github.com/acme/lumen/pull/12/files#diff-1')?.item).toEqual({ k: 'pr', n: 12 });
    expect(readLink('https://github.com/acme/lumen/issues/3')?.item).toEqual({ k: 'issue', n: 3 });
    expect(readLink('https://github.com/acme/lumen/commit/ABCDEF1')?.item).toEqual({ k: 'commit', id: 'abcdef1' });
    expect(readLink('https://github.com/acme/lumen')).toBeNull();
    expect(readLink('https://gitlab.com/acme/lumen/pull/12')).toBeNull();
    expect(readLink('http://github.com/acme/lumen/pull/12')).toBeNull();
  });
  it("reads owner/name from a remote's address on GitHub", () => {
    expect(repoOfRemote('git@github.com:example/lumen.git')).toBe('example/lumen');
    expect(repoOfRemote('https://github.com/example/lumen')).toBe('example/lumen');
    expect(repoOfRemote('ssh://git@github.com/example/lumen.git')).toBe('example/lumen');
    expect(repoOfRemote('git@gitlab.com:example/lumen.git')).toBeNull();
    expect(repoOfRemote(undefined)).toBeNull();
  });
  it('words a count short in a row', () => {
    expect([WG.short(41), WG.short(1200), WG.short(34000)]).toEqual(['41', '1.2k', '34k']);
  });
});

describe('the MockEngine as the engine', () => {
  it('lists branches, switches and makes one, and refuses a name git would not take', async () => {
    const { call } = await connected();
    const r = await call('git.branchList', { projectId: 'p-site' });
    expect(r.branches[0].current).toBe(true);
    await call('git.switch', { projectId: 'p-site', branch: 'origin/redfox/windows-paths' });
    const after = await call('git.branchList', { projectId: 'p-site' });
    expect(after.branches.find((b: { current: boolean }) => b.current).name).toBe('redfox/windows-paths');
    await expect(call('git.switch', { projectId: 'p-site', branch: 'a b', create: true })).rejects.toThrow(/not a branch/);
    // A thread at work in the folder: refused in words.
    await expect(call('git.switch', { projectId: 'p-lumen', branch: 'main' })).rejects.toThrow(/working in this folder/);
  });
  it('names stashes by their commit; a stash gone is not found', async () => {
    const { call } = await connected();
    const { stashes } = await call('git.stashes', { projectId: 'p-site' });
    const [a, b] = stashes;
    const r = await call('git.stash', { projectId: 'p-site', action: 'drop', id: a.id });
    expect(r.stashes.map((s: { id: string; index: number }) => [s.id, s.index])).toEqual([[b.id, 0]]);
    await expect(call('git.stash', { projectId: 'p-site', action: 'apply', id: a.id })).rejects.toThrow(/gone/);
  });
  it("pages the history and opens a commit's page", async () => {
    const { call } = await connected();
    const h = await call('git.history', { projectId: 'p-lumen', limit: 10, all: true });
    expect(h.commits.length).toBe(10);
    expect(h.more).toBe(true);
    const page = await call('git.show', { projectId: 'p-lumen', id: h.commits[0].short });
    expect(page.commit.files.every((f: { add: number; del: number }) => f.add >= 0 && f.del >= 0)).toBe(true);
    await call('git.showFile', { projectId: 'p-lumen', id: h.commits[0].id, path: page.commit.files[0].path });
  });
  it("reads a pull request's page, refuses approving one's own, and merges", async () => {
    const { call, e } = await connected();
    const list = await call('gh.prs', { projectId: 'p-lumen', state: 'open', limit: 50 });
    expect(list.repo).toBe('example/lumen');
    const mine = await call('gh.pr', { projectId: 'p-lumen', number: 411 });
    expect(mine.pr.mine).toBe(true);
    await expect(call('gh.prAct', { projectId: 'p-lumen', number: 411, action: 'approve' })).rejects.toThrow(/own pull request/);
    await expect(call('gh.prAct', { projectId: 'p-lumen', number: 409, action: 'merge' })).rejects.toThrow(/not mergeable/);
    await call('gh.prAct', { projectId: 'p-lumen', number: 411, action: 'merge', method: 'squash' });
    const t = await e.call('thread.open', { id: 't-undo' });
    expect(t.shell.pr?.state).toBe('merged');
  });
  it('says gh is signed out where it is, and signs in with a code', async () => {
    const { call } = await connected();
    await call('git.state', { projectId: 'p-relay' } as never).catch(() => {});
    await expect(call('gh.prs', { projectId: 'p-relay', state: 'open', limit: 5 })).rejects.toThrow(/not signed in/);
    const s = await call('gh.signIn', {});
    expect(s.signIn.code).toMatch(/^[A-Z0-9]{4}-[A-Z0-9]{4}$/);
    expect(s.signIn.url).toBe('https://github.com/login/device');
  });
  it('resolves a conflict by its picks, then commits the merge', async () => {
    const { call } = await connected();
    const c = await call('git.conflicts', { projectId: 'p-relay' });
    expect(c.op).toBe('merge');
    await expect(call('git.mergeEnd', { projectId: 'p-relay', end: 'continue' })).rejects.toThrow(/still have conflicts/);
    for (const f of c.files) await call('git.resolve', { projectId: 'p-relay', path: f.path, seen: f.seen, ...(f.conflicts ? { picks: Array(f.conflicts).fill('ours') } : { side: 'theirs' }) });
    await call('git.mergeEnd', { projectId: 'p-relay', end: 'continue' });
    expect((await call('git.conflicts', { projectId: 'p-relay' })).op).toBeUndefined();
  });
});
