// Round 9, lane inbox: inbox zero's "Done today" and its figure are one count; archive, folders and tags in the
// Threads list; several threads picked in the Inbox. Against the MockEngine, which behaves as lumen-engine's
// filing.rs (crates/lumen-engine/tests/filing.rs checks the engine itself).
import { describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { doneFigure, doneToday, today } from '../src/lib/state/day.svelte';
import { picked, pickKey, targets, togglePick, clearPicks } from '../src/lib/state/pick.svelte';
import { tagOf } from '../src/lib/filing/actions';

const until = async (f: () => boolean, ms = 3000) => {
  const t0 = Date.now();
  while (!f()) {
    if (Date.now() - t0 > ms) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 2));
  }
};
async function app() {
  const a = new App(new MockEngine(world('demo'), { still: true, speed: 0 }));
  await a.connect();
  flushSync();
  return a;
}
const settle = async (a: App, f: () => boolean) => {
  await until(() => {
    flushSync();
    return f();
  });
};
const idle = (a: App) => [...a.shells.values()].filter((s) => s.run !== 'working' && s.run !== 'waiting');

describe('inbox zero says one count', () => {
  it("lists the day's own done threads, and its figure is the list's length", async () => {
    const a = await app();
    // Everything the Inbox holds marked done, one of them a failure (the owner's fault: "1 failed" for a done thread).
    const failed = [...a.shells.values()].find((s) => s.attention.kind === 'failure');
    expect(failed).toBeTruthy();
    for (const id of [...a.need, ...a.changed]) await a.engine.threadUpdate({ id, done: true });
    await settle(a, () => !a.need.length && !a.changed.length);
    today.t = await a.engine.call('inbox.day', {});
    const rows = doneToday(a);
    expect(doneFigure(a)).toBe(rows.length);
    expect(today.t.done).toBe(rows.length);
    for (const id of rows) expect(a.shells.get(id)?.done).toBe(true);
    expect(rows).toContain(failed!.id);
    expect(today.t.failed).toBe(0);
    // An archived thread leaves the list and the figure together.
    const x = rows.find((id) => !['working', 'waiting'].includes(a.shells.get(id)!.run))!;
    await a.engine.threadUpdate({ id: x, archived: true });
    await settle(a, () => !!a.shells.get(x)?.archived);
    today.t = await a.engine.call('inbox.day', {});
    expect(doneToday(a)).not.toContain(x);
    expect(doneFigure(a)).toBe(today.t.done);
  });

  it('shows no figure for an engine that cannot name the threads', async () => {
    const a = await app();
    today.t = { start: 0, done: 8, failed: 1, working: 0 };
    expect(doneFigure(a)).toBeNull();
    expect(doneToday(a)).toEqual(a.done);
    today.t = null;
  });
});

describe('the Threads list files threads', () => {
  it('puts the archived last in a closed group, out of the Inbox, and brings them back', async () => {
    const a = await app();
    a.setNav('threads');
    const s = idle(a).find((x) => !x.pinned)!;
    await a.engine.threadUpdate({ id: s.id, archived: true });
    await settle(a, () => !!a.shells.get(s.id)?.archived);
    expect([...a.need, ...a.changed, ...a.done]).not.toContain(s.id);
    const head = a.threadRows().find((r) => r.type === 'head' && r.fold === 'arch');
    expect(head && head.type === 'head' && head.n).toBe(1);
    expect(a.listOrder()).not.toContain(s.id);
    a.flipped.add('arch');
    flushSync();
    expect(a.threadRows().at(-1)).toEqual({ type: 'row', id: s.id });
    expect(a.liveCount).toBe(a.all.length - 1);
    await a.engine.threadUpdate({ id: s.id, archived: false });
    await settle(a, () => !a.shells.get(s.id)?.archived);
    expect(a.threadRows().some((r) => r.type === 'head' && r.fold === 'arch')).toBe(false);
  });

  it("refuses to archive a thread whose agent waits on the person", async () => {
    const a = await app();
    const w = [...a.shells.values()].find((s) => s.run === 'waiting')!;
    await expect(a.engine.threadUpdate({ id: w.id, archived: true })).rejects.toMatchObject({ code: 'conflict' });
  });

  it("groups a project's threads by folder, folders first, and folds them", async () => {
    const a = await app();
    a.setNav('threads');
    const p = a.projects[0].id;
    const mine = idle(a).filter((s) => s.projectId === p && !s.pinned).slice(0, 2);
    expect(mine.length).toBe(2);
    await a.engine.threadUpdate({ id: mine[0].id, folder: ' Spike 10 ' });
    await a.engine.threadUpdate({ id: mine[1].id, folder: 'Spike 2' });
    await settle(a, () => a.shells.get(mine[0].id)?.folder === 'Spike 10' && a.shells.get(mine[1].id)?.folder === 'Spike 2');
    const rows = a.threadRows();
    const at = rows.findIndex((r) => r.type === 'head' && r.projectId === p && !r.fold);
    // Under the project's head: "Spike 2" before "Spike 10", each with its thread, then the rest.
    expect(rows[at + 1]).toMatchObject({ type: 'head', label: 'Spike 2', fold: `f:${p}:Spike 2`, open: true, n: 1 });
    expect(rows[at + 2]).toEqual({ type: 'row', id: mine[1].id });
    expect(rows[at + 3]).toMatchObject({ type: 'head', label: 'Spike 10' });
    a.flipped.add(`f:${p}:Spike 10`);
    flushSync();
    expect(a.listOrder()).not.toContain(mine[0].id);
    const r = await a.engine.call('folder.rename', { projectId: p, name: 'Spike 2', to: '' });
    expect(r.count).toBe(1);
    await settle(a, () => !a.shells.get(mine[1].id)?.folder);
    await expect(a.engine.threadUpdate({ id: [...a.shells.values()].find((s) => !s.projectId)?.id ?? 'none', folder: 'x' })).rejects.toBeTruthy();
  });

  it('keeps tags in one form and filters by them', async () => {
    expect(tagOf('  #Release Day ')).toBe('release-day');
    const a = await app();
    const s = idle(a)[0];
    await a.engine.threadUpdate({ id: s.id, tags: ['#Bug', 'bug', 'Release Day'] });
    await settle(a, () => !!a.shells.get(s.id)?.tags);
    expect(a.shells.get(s.id)?.tags).toEqual(['bug', 'release-day']);
    a.setFilter({ tag: 'bug' });
    flushSync();
    expect(a.listOrder()).toEqual([s.id]);
  });
});

describe('several picked in the Inbox', () => {
  it('picks by X and Shift J, acts in the list order, and lets go with Esc or another list', async () => {
    const a = await app();
    a.layout = 'computer';
    const o = a.listOrder();
    expect(o.length).toBeGreaterThan(3);
    a.select(o[0]);
    expect(pickKey(a, 'x', false)).toBe(true);
    expect(pickKey(a, 'ArrowDown', true)).toBe(true);
    expect(pickKey(a, 'ArrowDown', true)).toBe(true);
    expect([...picked].sort()).toEqual(o.slice(0, 3).sort());
    togglePick(a, o[1]);
    expect(targets(a)).toEqual([o[0], o[2]]);
    expect(pickKey(a, 'Escape', false)).toBe(true);
    expect(picked.size).toBe(0);
    togglePick(a, o[3]);
    expect(picked.size).toBe(2);
    a.setTab('done');
    expect(picked.size).toBe(0);
    clearPicks();
  });
});
