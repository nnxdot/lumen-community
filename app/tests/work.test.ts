// Round 2 (PROTOCOL-2.md): the MockEngine's new methods behave as the document says, every reply and event passes the
// protocol's strict checks, and the app's state pages a thread, keeps prompts and git states from events, and leaves
// out every part an engine does not name in its features.
import { describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { EVENTS, METHODS, check } from '../src/lib/protocol/schema';
import type { EventFrame, Method, Params, Reply } from '../src/lib/protocol/types';
import { App } from '../src/lib/state/app.svelte';
import { quickTimes } from '../src/lib/state/work.svelte';
import { size, when } from '../src/lib/words-work';

async function connected(data: Parameters<typeof world>[0] = 'demo', opts = {}) {
  const e = new MockEngine(world(data), { still: true, speed: 0, ...opts });
  const events: EventFrame[] = [];
  e.listen((f) => events.push(f));
  await e.hello({ token: 't', client: { name: 'test', version: '0' } });
  await e.sync();
  /** A call whose params and reply both pass the strict checks. */
  const call = async <M extends Method>(m: M, p: Params<M>): Promise<Reply<M>> => {
    expect(check(METHODS[m].params, p, true), `${m} params`).toEqual([]);
    const r = await e.call(m, p);
    expect(check(METHODS[m].reply, r, true), `${m} reply`).toEqual([]);
    return r;
  };
  return { e, events, call };
}
const until = async (f: () => boolean, ms = 3000) => {
  const t0 = Date.now();
  while (!f()) {
    if (Date.now() - t0 > ms) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 2));
  }
};
const b64 = (n: number) => Buffer.alloc(n, 65).toString('base64');

describe('round 2 in the MockEngine', () => {
  it('names its parts in features, and leaves them out on asking', async () => {
    const { e } = await connected();
    const h = await e.hello({ token: '', client: { name: 't', version: '0' } });
    for (const f of ['worktrees', 'git', 'pull-requests', 'checkpoints', 'forks', 'steer', 'attachments', 'send-later', 'prompts', 'search', 'paging', 'export']) expect(h.engine.features).toContain(f);
    const none = await connected('demo', { features: [] });
    const d = await none.e.threadOpen({ id: 't-undo' });
    expect(d.more).toBeUndefined();
    await expect(none.e.call('search', { query: 'x', limit: 5 })).rejects.toMatchObject({ code: 'bad-request' });
  });

  it('pages a long thread: the newest 200, then older pages before an entry', async () => {
    const { e, call } = await connected('big');
    const d = await e.threadOpen({ id: 't-long' });
    expect(d.entries.length).toBe(200);
    expect(d.more).toBe(true);
    const r = await call('thread.entries', { id: 't-long', before: d.entries[0].id, limit: 500 });
    expect(r.entries.length).toBe(500);
    expect(r.entries.at(-1)!.at).toBeLessThan(d.entries[0].at);
    await expect(e.call('thread.entries', { id: 't-long', before: d.entries[0].id, limit: 501 })).rejects.toMatchObject({ code: 'bad-request' });
  });

  it('pins, exports and searches', async () => {
    const { e, call, events } = await connected();
    await e.threadOpen({ id: 't-paged' });
    await e.threadUpdate({ id: 't-tray', pinned: true });
    await until(() => events.some((f) => f.event === 'shell' && f.data.thread.id === 't-tray' && f.data.thread.pinned === true));
    const x = await call('thread.export', { id: 't-undo' });
    expect(x.filename).toBe('undo-copies-the-whole-session.md');
    expect(x.markdown).toMatch(/^# Undo copies the whole session/);
    const s = await call('search', { query: 'placeholders of the same', limit: 10 });
    expect(s.hits[0]).toMatchObject({ threadId: 't-paged', entryId: 'a-p-1' });
    const f = await call('files.search', { threadId: 't-undo', query: 'usagem', limit: 5 });
    expect(f.paths[0]).toBe('src/usage/UsageMeter.kt');
  });

  it('keeps saved prompts and says so with an event', async () => {
    const { call, events } = await connected();
    const l = await call('prompts.list', {});
    expect(l.prompts.map((p) => p.name)).toEqual(['Review my changes', 'Write the tests', 'Say it plainly']);
    const put = await call('prompts.put', { name: 'Ship it', text: 'Commit and push.' });
    await call('prompts.remove', { id: 'sp-tests' });
    await until(() => events.filter((f) => f.event === 'prompts').length === 2);
    const last = events.filter((f) => f.event === 'prompts').at(-1)!;
    expect(check(EVENTS.prompts, last.data, true)).toEqual([]);
    expect(last.event === 'prompts' && last.data.prompts.map((p) => p.id)).toEqual(['sp-review', 'sp-plain', put.prompt.id]);
  });

  it('pins favorite prompts without changing their order or losing stars on edits', async () => {
    const { call } = await connected();
    const original = (await call('prompts.list', {})).prompts;
    const {id, name, text} = original[2];
    await call('prompts.put', { id, name, text, favorite: true });
    await call('prompts.put', { id, name, text: 'Edited' });
    expect((await call('prompts.list', {})).prompts[0]).toMatchObject({ id, favorite: true, text: 'Edited' });
    await call('prompts.put', { id, name, text, favorite: false });
    expect((await call('prompts.list', {})).prompts.map(p => p.id)).toEqual(original.map(p => p.id));
  });

  it('undoes to a checkpoint, then undoes the undo; refuses while working', async () => {
    const { e, call, events } = await connected();
    await e.threadOpen({ id: 't-limits' });
    const r = await call('thread.undo', { id: 't-limits', entryId: 'u-lim-1' });
    expect(r.restore).toMatchObject({ entryId: 'u-lim-1', checkpoint: 'cp-lim-1', undone: false });
    expect((await e.reviewGet({ threadId: 't-limits' })).files.length).toBe(0);
    await until(() => events.some((f) => f.event === 'entries.reset'));
    await call('thread.restore.undo', { id: 't-limits', restoreId: r.restore.id });
    expect((await e.reviewGet({ threadId: 't-limits' })).files.length).toBe(14);
    const d = await e.threadOpen({ id: 't-limits' });
    expect(d.restores?.[0]).toMatchObject({ id: r.restore.id, undone: true });
    await expect(e.call('thread.undo', { id: 't-paged' })).rejects.toMatchObject({ code: 'conflict' });
  });

  it('merges a worktree into the folder, or says what conflicts', async () => {
    const { e, call } = await connected();
    const m = await call('thread.merge', { id: 't-limits' });
    expect(m.summary).toMatch(/14 files changed/);
    const after = (await e.threadOpen({ id: 't-limits' })).shell;
    expect(after.worktree).toBeUndefined();
    const w = await connected('worst');
    await expect(w.e.call('thread.merge', { id: 't-limits' })).rejects.toMatchObject({ code: 'conflict', message: expect.stringMatching(/^CONFLICT \(content\)/) });
  });

  it("commits what is chosen, proposes a message, and passes on a hook's refusal", async () => {
    const { call } = await connected();
    const msg = await call('git.message', { threadId: 't-limits' });
    expect(msg.message).toMatch(/^Monthly limits in the meter\n\n- UsageMeter\.kt/);
    const c = await call('git.commit', { threadId: 't-limits', message: 'Monthly limits', paths: ['Docs/usage.md'] });
    expect(c.commit.subject).toBe('Monthly limits');
    const log = await call('git.log', { threadId: 't-limits', limit: 10 });
    expect(log.commits[0].short).toBe(c.commit.short);
    const w = await connected('worst');
    await expect(w.e.call('git.commit', { threadId: 't-limits', message: 'x' })).rejects.toMatchObject({ code: 'conflict', message: expect.stringMatching(/pre-commit hook/) });
  });

  it('pushes, opens a pull request, and needs gh for it', async () => {
    const { e, call, events } = await connected();
    await call('git.push', { threadId: 't-limits' });
    const g = await call('git.state', { threadId: 't-limits' });
    expect(g).toMatchObject({ branch: 'lumen/monthly-limits', upstream: 'origin/lumen/monthly-limits', gh: 'ready' });
    const pr = await call('pr.create', { threadId: 't-limits', title: 'Monthly limits', body: '', draft: true });
    expect(pr.pr).toMatchObject({ state: 'draft', checks: 'pending' });
    await until(() => events.some((f) => f.event === 'shell' && f.data.thread.id === 't-limits' && !!f.data.thread.pr));
    const w = await connected('worst');
    await expect(w.e.call('pr.create', { threadId: 't-tray', title: 'x', body: '' })).rejects.toMatchObject({ code: 'unavailable' });
    void e;
  });

  it('moves a thread to a worktree, at once or when its run ends; discards one', async () => {
    const { e, call } = await connected();
    await call('thread.isolate', { id: 't-tray', carry: true });
    expect((await e.threadOpen({ id: 't-tray' })).shell.worktree?.branch).toBe('lumen/tray-icon-on-a-pc-at-150');
    await call('thread.isolate', { id: 't-paged' });
    expect((await e.threadOpen({ id: 't-paged' })).shell.worktree).toBeUndefined();
    await e.threadStop({ id: 't-paged' });
    await until(() => !!(e as unknown as { threads: Map<string, { shell: { worktree?: unknown } }> }).threads.get('t-paged')!.shell.worktree);
    await call('thread.discard', { id: 't-tray' });
    expect((await e.threadOpen({ id: 't-tray' })).shell.worktree).toBeUndefined();
    const t = await call('thread.create', { projectId: 'p-lumen', agentId: 'claude', access: 'auto', text: 'On a branch', worktree: true });
    expect((await e.threadOpen({ id: t.threadId })).shell.worktree?.base).toBe('audit-fixes');
  });

  it('forks, edits and sends again, and tries again with another agent', async () => {
    const { e, call } = await connected();
    const f = await call('thread.fork', { id: 't-undo', entryId: 'u-un-1' });
    const fd = await e.threadOpen({ id: f.threadId });
    expect(fd.shell.forkedFrom).toEqual({ threadId: 't-undo', entryId: 'u-un-1' });
    expect(fd.entries.length).toBe(1);
    const r = await call('thread.editResend', { id: 't-undo', entryId: 'u-un-1', text: 'Start from the edited turn.' });
    const rd = await e.threadOpen({ id: r.threadId });
    expect(rd.entries.filter((x) => x.type === 'user').map((x) => (x as { text: string }).text)).toEqual(['Start from the edited turn.']);
    const w = await call('thread.retryWith', { id: 't-undo', agentId: 'codex' });
    expect((await e.threadOpen({ id: w.threadId })).shell.agentId).toBe('codex');
    await expect(e.call('thread.retryWith', { id: 't-undo', agentId: 'cursor' })).rejects.toMatchObject({ code: 'unavailable' });
  });

  // r27-steer (Sam's 97): every working agent is steered, one that can't be told mid-reply too (its reply ends quietly
  // and its session carries on with the words); before, that one's message was queued.
  it('steers every working agent; Send Later waits for its time', async () => {
    const { e, call } = await connected();
    await e.threadOpen({ id: 't-paged' });
    expect((await call('thread.steer', { id: 't-paged', text: 'Check the Fold' })).queued).toBe(false);
    expect((await call('thread.steer', { id: 't-lumi', text: 'And the phone' })).queued).toBe(false);
    const at = Date.now() + 3600e3;
    expect((await e.threadSend({ id: 't-undo', text: 'Later', at })).queued).toBe(true);
    const q = (await e.threadOpen({ id: 't-undo' })).queue[0];
    expect(q.sendAt).toBe(at);
    await call('thread.requeue', { id: 't-undo', queuedId: q.id, text: 'Later still', at: 0 });
    // A plain send waits in the queue; its Send now steers it in, whatever the agent.
    expect((await e.threadSend({ id: 't-lumi', text: 'And the tablet' })).queued).toBe(true);
    const lumi = (await e.threadOpen({ id: 't-lumi' })).queue.find((x) => x.text === 'And the tablet')!;
    const now = await call('thread.sendNow', { id: 't-lumi', queuedId: lumi.id });
    expect(now.queued).toBe(false);
  });

  it('takes attachments in pieces, with their limits', async () => {
    const { e, call } = await connected();
    const { id } = await call('attachment.begin', { name: 'a.png', mime: 'image/png', size: 300 * 1024 });
    await call('attachment.chunk', { id, seq: 0, data: b64(256 * 1024) });
    await expect(e.call('attachment.chunk', { id, seq: 0, data: b64(10) })).rejects.toMatchObject({ code: 'bad-request' });
    await expect(e.call('attachment.end', { id })).rejects.toMatchObject({ code: 'bad-request' });
    await call('attachment.chunk', { id, seq: 1, data: b64(44 * 1024) });
    const a = (await call('attachment.end', { id })).attachment;
    expect(a).toMatchObject({ kind: 'image', size: 300 * 1024 });
    const r = await call('attachment.read', { id, from: 0, limit: 1024 });
    expect(r.total).toBe(300 * 1024);
    await expect(e.call('attachment.begin', { name: 'b', mime: 'x', size: 21 * 1024 * 1024 })).rejects.toMatchObject({ code: 'bad-request' });
    await expect(e.call('attachment.chunk', { id: (await e.call('attachment.begin', { name: 'c', mime: 'x', size: 400000 })).id, seq: 0, data: b64(300 * 1024) })).rejects.toMatchObject({ code: 'bad-request' });
    await e.threadSend({ id: 't-undo', text: 'Look', attachments: [a.id] });
    const u = (await e.threadOpen({ id: 't-undo' })).entries.filter((x) => x.type === 'user').at(-1)!;
    expect(u.type === 'user' && u.attachments?.[0].id).toBe(a.id);
    await expect(e.threadSend({ id: 't-undo', text: 'Too many', attachments: Array(11).fill(a.id) })).rejects.toMatchObject({ code: 'bad-request' });
  });

  it('reads the agents: what they can do and how one signs in; sub-agents are steps with a parent', async () => {
    const { e } = await connected();
    const snap = await e.sync();
    expect(snap.agents.find((a) => a.id === 'cursor')).toMatchObject({ problem: 'not-signed-in', signIn: 'cursor-agent login' });
    expect(snap.agents.find((a) => a.id === 'claude')?.can).toContain('steer');
    const d = await e.threadOpen({ id: 't-paged' });
    const steps = (d.entries[1] as { steps: { kind: string; parent?: string; id: string }[] }).steps;
    expect(steps.filter((s) => s.parent === 's-p0').length).toBe(2);
    expect(steps.find((s) => s.id === 's-p0')?.kind).toBe('agent');
  });

  it('sends only events every check accepts', async () => {
    const { e, events, call } = await connected();
    await e.threadOpen({ id: 't-limits' });
    await call('thread.undo', { id: 't-limits', entryId: 'u-lim-1' });
    await call('git.commit', { threadId: 't-tray', message: 'x' }).catch(() => {});
    await call('git.push', { threadId: 't-limits' });
    await call('prompts.put', { name: 'n', text: 't' });
    await call('thread.merge', { id: 't-limits' });
    await until(() => events.some((f) => f.event === 'git'));
    for (const f of events) expect(check(EVENTS[f.event], f.data, true), f.event).toEqual([]);
  });
});

describe('round 2 in the app state', () => {
  it('pages the open thread and keeps the order', async () => {
    const a = new App(new MockEngine(world('big'), { still: true, speed: 0 }));
    await a.connect();
    a.select('t-long', 'thread');
    await until(() => !!a.detail?.loaded);
    expect(a.detail!.entries).toHaveLength(16);
    const first = a.detail!.entries[0].id;
    await a.detail!.loadOlder();
    flushSync();
    const v = a.detail!;
    expect(v.entries.length).toBe(80);
    expect(v.entries[64].id).toBe(first);
    expect(v.entries.every((x, i) => i === 0 || x.at >= v.entries[i - 1].at)).toBe(true);
  });

  it('keeps prompts and git states from events, and has() names the parts', async () => {
    const e = new MockEngine(world('demo'), { still: true, speed: 0 });
    const a = new App(e);
    await a.connect();
    expect(a.has('worktrees')).toBe(true);
    await e.call('prompts.put', { name: 'Ship it', text: 'Push it.' });
    await e.call('git.push', { threadId: 't-limits' });
    await until(() => !!a.prompts && a.git.has('p-lumen'));
    expect(a.prompts!.some((p) => p.name === 'Ship it')).toBe(true);
    const none = new App(new MockEngine(world('demo'), { still: true, speed: 0, features: [] }));
    await none.connect();
    expect(none.has('worktrees')).toBe(false);
  });
});

describe('round 2 in words', () => {
  it('says sizes and times plainly', () => {
    expect(size(312)).toBe('312 bytes');
    expect(size(48 * 1024)).toBe('48 KB');
    expect(size(3.4 * 1024 * 1024)).toBe('3.4 MB');
    expect(size(20 * 1024 * 1024)).toBe('20 MB');
    const now = new Date(2026, 10, 23, 10, 0).getTime();
    expect(when(new Date(2026, 10, 23, 18, 0).getTime(), now)).toBe('today at 18:00');
    expect(when(new Date(2026, 10, 24, 9, 0).getTime(), now)).toBe('tomorrow at 09:00');
    const q = quickTimes(now).map((x) => x.label);
    expect(q).toEqual(['In an hour', 'This evening at 18:00', 'Tomorrow at 09:00']);
    expect(quickTimes(new Date(2026, 10, 23, 19, 0).getTime()).map((x) => x.label)).toEqual(['In an hour', 'Tomorrow at 09:00']);
  });
});
