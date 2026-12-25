// Round 9, lane undo (docs/reports/R9-UNDO.md): Undo This Turn in the app. Which message a turn starts at, what the
// ask says goes and stays, the MockEngine's thread.undoTurn as PROTOCOL-2.md says (every reply and event passing the
// strict checks), keepAwake in the settings, and the words a restart leaves.
import { describe, expect, it } from 'vitest';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { EVENTS, METHODS, check } from '../src/lib/protocol/schema';
import type { Entry, EventFrame, Method, Params, Reply, UserEntry } from '../src/lib/protocol/types';
import { offer } from '../src/lib/undo/undo.svelte';
import { promptOf } from '../src/lib/undo/key.svelte';
import { WUA } from '../src/lib/undo/words-ask';
import { W } from '../src/lib/words';

const u = (id: string, at: number, over: Partial<UserEntry> = {}): Entry => ({ type: 'user', id, at, text: `said ${id}`, ...over });
const a = (id: string, at: number): Entry => ({ type: 'agent', id, at, agentId: 'claude', state: 'done', text: `answer ${id}`, steps: [] });

describe('the turn a message belongs to', () => {
  const es: Entry[] = [u('u1', 1, { checkpoint: 'c1' }), a('a1', 2), u('u2', 3, { checkpoint: 'c2' }), a('a2', 4), u('u3', 5), a('a3', 6)];
  it('is the message itself, or the last of the person\'s before a reply', () => {
    expect(promptOf(es, 'u2')?.id).toBe('u2');
    expect(promptOf(es, 'a2')?.id).toBe('u2');
    expect(promptOf(es, 'a1')?.id).toBe('u1');
    expect(promptOf(es, 'nope')).toBeUndefined();
  });
  it('the ask counts the turns after it and says what the files do', () => {
    expect(offer(es, es[2] as UserEntry)).toEqual({ later: 1, files: 'restored' });
    expect(offer(es, es[4] as UserEntry)).toEqual({ later: 0, files: 'none' });
    const moved: Entry[] = [...es.slice(0, 3), { type: 'notice', id: 'n', at: 3.5, notice: 'worktree-made', detail: 'lumen/x' }, ...es.slice(3)];
    expect(offer(moved, moved[2] as UserEntry).files).toBe('elsewhere');
  });
  it('words them', () => {
    expect(WUA.turnsGo(0, 'Codex')).toBe('This turn, from the conversation and from what Codex remembers.');
    expect(WUA.turnsGo(1, 'Codex')).toMatch(/^This turn and the one after it/);
    expect(WUA.turnsGo(4, 'Codex')).toMatch(/^This turn and the 4 after it/);
    expect(WUA.done(1, 'restored')).toBe('Turn undone, files and all.');
    expect(WUA.done(3, 'elsewhere')).toBe('3 turns undone. The files stay, because they were kept in another checkout.');
  });
});

describe('a restart\'s words', () => {
  it('say the agent carried on, or why it stopped', () => {
    expect(W.notice('engine-restarted', { agent: 'Claude Code', detail: 'carried-on' })).toBe("Lumen restarted, and Claude Code carried on. It can't use Lumen's own tools until your next message.");
    // Round 9, lane fix: a turn given a secret is not carried on, and says why.
    expect(W.notice('engine-restarted', { agent: 'Claude Code', detail: 'secret' })).toMatch(/gave Claude Code a secret.*Lumen stopped Claude Code\./);
    expect(W.notice('engine-restarted', { agent: 'Claude Code', detail: 'not-kept' })).toMatch(/cannot carry on through a restart yet/);
    expect(W.notice('engine-restarted', { agent: 'Claude Code', detail: 'inside' })).toMatch(/demo agent runs inside Lumen/);
    expect(W.notice('engine-restarted', { agent: 'Claude Code', detail: 'gone' })).toMatch(/had already stopped/);
    expect(W.notice('engine-restarted', { agent: 'Claude Code' })).toBe('The engine restarted, so the reply before this was cut short.');
  });
});

async function connected() {
  const e = new MockEngine(world('demo'), { still: true, speed: 0 });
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

describe('the MockEngine\'s Undo This Turn', () => {
  it('takes the turn out, keeps every message on an "(undone)" branch, puts the files and the prompt back', async () => {
    const { e, events, call } = await connected();
    const t = (e as unknown as { threads: Map<string, { entries: Entry[]; draft?: string }> }).threads.get('t-undo')!;
    t.entries.push(u('u-2', t.entries[0].at + 1, { checkpoint: 'cp-2', text: 'second ask' }), a('a-2', t.entries[0].at + 2));
    const before = t.entries.length;
    const r = await call('thread.undoTurn', { id: 't-undo', entryId: 'u-2' });
    expect(r.turns).toBe(1);
    expect(r.files).toBe('restored');
    expect(r.draft).toBe('second ask');
    const d = await call('thread.open', { id: 't-undo' });
    expect(d.entries.some((x) => x.id === 'u-2')).toBe(false);
    const last = d.entries.at(-1)!;
    expect(last.type === 'notice' && last.notice === 'turn-undone' && last.detail === r.branchId && last.restoreId === r.restore?.id).toBe(true);
    expect(d.draft).toBe('second ask');
    const b = await call('thread.open', { id: r.branchId });
    expect(b.entries.length).toBe(before);
    expect(b.shell.title.endsWith(' (undone)')).toBe(true);
    expect(b.shell.undoneAt).toBeTypeOf('number');
    expect(b.shell.forkedFrom).toEqual({ threadId: 't-undo', entryId: 'u-2' });
    for (const f of events) expect(check(EVENTS[f.event as keyof typeof EVENTS], f.data, true), f.event).toEqual([]);
    // A reply is not a turn's start; nothing of the person's left: not found.
    await expect(e.call('thread.undoTurn', { id: r.branchId, entryId: 'a-2' })).rejects.toMatchObject({ code: 'bad-request' });
  });
  it('keeps keepAwake off, and on as absent', async () => {
    const { call } = await connected();
    expect((await call('settings.set', { keepAwake: false })).settings.keepAwake).toBe(false);
    expect((await call('settings.set', { keepAwake: true })).settings.keepAwake).toBeUndefined();
  });
});
