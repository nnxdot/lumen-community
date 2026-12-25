// Round 9, lane windows: side chats, second opinions, Side by Side's columns and sharing a thread, against the
// MockEngine, which behaves as lumen-engine's side.rs (crates/lumen-engine/tests/side.rs checks the engine itself).
import { describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { opinionAgents, quoted, sidesOf } from '../src/lib/screens/side/side.svelte';
import { columnApp, endColumn } from '../src/lib/screens/side/columns';
import type * as P from '../src/lib/protocol/types';

const until = async (f: () => boolean, ms = 3000) => {
  const t0 = Date.now();
  while (!f()) {
    if (Date.now() - t0 > ms) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 2));
  }
};
async function app() {
  const m = new MockEngine(world('demo'), { still: true, speed: 0 });
  const a = new App(m);
  await a.connect();
  flushSync();
  return { a, m };
}
const T = 't-limits';

describe('a side chat', () => {
  it('is beside its thread, never in its lists, at Plan, and answers from the thread', async () => {
    const { a, m } = await app();
    await a.engine.threadOpen({ id: T });
    const before = (await a.engine.threadOpen({ id: T })).entries.length;
    const sides = sidesOf(a);
    const { side } = await a.engine.call('side.open', { threadId: T });
    expect(side.sideOf).toEqual({ threadId: T, kind: 'chat' });
    expect(side.access).toBe('plan');
    // The same one when asked again; never a row in the app's lists.
    expect((await a.engine.call('side.open', { threadId: T })).side.id).toBe(side.id);
    flushSync();
    expect(a.shells.has(side.id)).toBe(false);
    expect((await a.engine.sync()).threads.some((t) => t.sideOf)).toBe(false);
    const v = sides.hold(side.id);
    await until(() => v.loaded);
    await a.engine.threadSend({ id: side.id, text: 'What is left to do?' });
    await until(() => v.entries.some((e) => e.type === 'agent' && e.state === 'done'));
    const reply = v.entries.find((e): e is P.AgentEntry => e.type === 'agent')!;
    expect(reply.text).toMatch(/left/);
    // Its shell came as `side` and is kept by the app's own list of its thread's sides.
    await until(() => sides.shell(side.id)?.run === 'idle');
    expect((await a.engine.threadOpen({ id: T })).entries.length).toBe(before);
    sides.release(side.id);
    // R29 (138): titled with the first words asked in it.
    expect(sides.shell(side.id)?.title).toBe('What is left to do?');
    // Fresh: another, the old one kept (something was said in it); asked again, the newest.
    const fresh = (await a.engine.call('side.open', { threadId: T, fresh: true })).side;
    expect(fresh.id).not.toBe(side.id);
    await until(() => !!sides.shell(fresh.id));
    expect(sides.shell(side.id)).toBeTruthy();
    expect(sides.chatsOf(T).map((x) => x.id)).toEqual([fresh.id, side.id]);
    expect(sides.chatOf(T)?.id).toBe(fresh.id);
    expect((await a.engine.call('side.open', { threadId: T })).side.id).toBe(fresh.id);
    // A side chat has no side chats of its own.
    await expect(a.engine.call('side.open', { threadId: fresh.id })).rejects.toThrow();
    void m;
  });

  it('R29 (138): a thread keeps its newest five side chats; an empty one goes when another is made', async () => {
    const { a } = await app();
    const sides = sidesOf(a);
    await a.engine.threadOpen({ id: T });
    const ids: string[] = [];
    for (let i = 0; i < 6; i++) {
      const { side } = await a.engine.call('side.open', { threadId: T, fresh: true });
      await a.engine.threadSend({ id: side.id, text: `Question ${i}` });
      await until(() => sides.shell(side.id)?.run === 'idle' && sides.shell(side.id)?.title === `Question ${i}`);
      ids.push(side.id);
    }
    await until(() => sides.chatsOf(T).length === 5);
    expect(sides.chatsOf(T).map((x) => x.id)).toEqual(ids.slice(1).reverse());
    const empty = (await a.engine.call('side.open', { threadId: T, fresh: true })).side;
    await until(() => sides.chatsOf(T).length === 5 && sides.chatsOf(T)[0].id === empty.id);
    // Another new one in place of the empty one: it goes, and nothing with words in it does.
    const next = (await a.engine.call('side.open', { threadId: T, fresh: true })).side;
    await until(() => !sides.shell(empty.id));
    expect(sides.chatsOf(T).map((x) => x.id)).toEqual([next.id, ...ids.slice(2).reverse()]);
  });

  it('R29 (137): its agent changes as a thread\'s does', async () => {
    const { a } = await app();
    const sides = sidesOf(a);
    await a.engine.threadOpen({ id: T });
    const { side } = await a.engine.call('side.open', { threadId: T, fresh: true });
    expect(a.has('side-chats-kept')).toBe(true);
    const other = a.agents.find((x) => x.installed && !x.bot && x.id !== side.agentId)!;
    await a.engine.threadUpdate({ id: side.id, agentId: other.id });
    await until(() => sides.shell(side.id)?.agentId === other.id);
    const v = sides.hold(side.id);
    await until(() => v.entries.some((e) => e.type === 'notice' && e.notice === 'agent-changed'));
    sides.release(side.id);
  });

  it('quotes an answer for the thread, line by line', () => {
    expect(quoted('One.\n\nTwo.')).toBe('> One.\n>\n> Two.');
  });
});

describe('a second opinion', () => {
  it("reads the thread's last reply, from the first other agent ready, and shows under it", async () => {
    const { a } = await app();
    await a.engine.threadOpen({ id: T });
    const last = [...(await a.engine.threadOpen({ id: T })).entries].reverse().find((e) => e.type === 'agent')!;
    const others = opinionAgents(a, a.shells.get(T)?.agentId);
    expect(others.length).toBeGreaterThan(0);
    expect(others.every((x) => x.id !== a.shells.get(T)?.agentId && x.installed && !x.bot)).toBe(true);
    const { side } = await a.engine.call('side.opinion', { threadId: T });
    expect(side.sideOf).toEqual({ threadId: T, kind: 'opinion', entryId: last.id });
    expect(side.agentId).toBe(others[0].id);
    const sides = sidesOf(a);
    await until(() => sides.opinionsOf(T, last.id).length === 1);
    const v = sides.hold(side.id);
    await until(() => v.entries.some((e) => e.type === 'agent' && e.state === 'done'));
    expect((v.entries.find((e) => e.type === 'agent') as P.AgentEntry).text).toMatch(/^Mostly right/);
    await a.engine.call('side.remove', { id: side.id });
    await until(() => !sides.opinionsOf(T, last.id).length);
  });
});

describe("Side by Side's columns", () => {
  it('each show their own thread on the one engine, and closing one never closes what the window still shows', async () => {
    const { a, m } = await app();
    a.select(T, 'thread');
    await until(() => !!a.detail?.loaded);
    const opened = (m as unknown as { opened: Set<string> }).opened;
    const other = [...a.shells.values()].find((s) => s.id !== T && !s.sideOf)!.id;
    const c1 = columnApp(a, T);
    const c2 = columnApp(a, other);
    await until(() => !!c1.detail?.loaded && !!c2.detail?.loaded);
    expect(c1.detail?.id).toBe(T);
    expect(c2.detail?.id).toBe(other);
    expect(opened.has(T) && opened.has(other)).toBe(true);
    // The column showing the window's own thread goes: the window still has it open on the engine.
    endColumn(c1);
    await new Promise((r) => setTimeout(r, 5));
    expect(opened.has(T)).toBe(true);
    // The window moves on from T while the other column still shows its thread: that one stays open.
    a.select(other, 'thread');
    await until(() => a.detail?.id === other && !!a.detail.loaded);
    await new Promise((r) => setTimeout(r, 5));
    expect(opened.has(T)).toBe(false);
    a.select(T, 'thread');
    await until(() => a.detail?.id === T && !!a.detail.loaded);
    await new Promise((r) => setTimeout(r, 5));
    expect(opened.has(other)).toBe(true);
    endColumn(c2);
    await new Promise((r) => setTimeout(r, 5));
    expect(opened.has(other)).toBe(false);
    // A column's toast is the window's.
    const c3 = columnApp(a, other);
    c3.say('From a column');
    expect(a.toast?.text).toBe('From a column');
    endColumn(c3);
  });
});

describe('a gist', () => {
  it('is made once, then updated', async () => {
    const { a } = await app();
    const one = await a.engine.call('thread.gist', { id: T });
    expect(one.url).toMatch(/^https:\/\/gist\.github\.com\//);
    expect(one.public).toBe(false);
    const two = await a.engine.call('thread.gist', { id: T });
    expect(two.url).toBe(one.url);
    expect(two.updated).toBe(true);
  });
});
