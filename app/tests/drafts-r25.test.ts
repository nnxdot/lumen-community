// Round 25 (lane draft): New thread as a thread, and a draft in the lists (state/drafts.svelte.ts). Made on its first
// words, gone when they are cleared, kept across a reload (this device only), several at once, and the thread it
// becomes on send, never two rows.
import { beforeEach, describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { drafts, draftTitle, findDraft, putDraft, reloadDrafts, sendingDraft, sentDraft, shownDrafts, syncDraft, unsentDraft } from '../src/lib/state/drafts.svelte';
import { startFresh } from '../src/lib/screens/compose/turn';
import { WT9 } from '../src/lib/screens/compose/words-turn';
import type { ThreadShell } from '../src/lib/protocol/types';

// The node test world has no storage: one in memory, the app's own key in it.
const store = new Map<string, string>();
(globalThis as { localStorage?: Storage }).localStorage = {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, String(v)),
  removeItem: (k: string) => void store.delete(k),
  clear: () => store.clear(),
  key: (i: number) => [...store.keys()][i] ?? null,
  get length() {
    return store.size;
  },
} as Storage;

async function app(layout: 'computer' | 'phone' = 'computer') {
  const a = new App(new MockEngine(world('demo'), { still: true, speed: 0 }));
  if (layout !== 'computer') a.setLayout(layout);
  await a.connect();
  flushSync();
  return a;
}
const until = async (f: () => boolean) => {
  for (let i = 0; i < 400 && !f(); i++) await new Promise((r) => setTimeout(r, 2));
};
/** New thread with these words, kept as the page keeps it (draft-box.svelte.ts). */
function type(a: App, text: string) {
  a.newThread!.text = text;
  syncDraft(a);
}

beforeEach(() => {
  store.clear();
  reloadDrafts();
});

describe('a draft', () => {
  it('is nothing until it has words, a row once it has, and gone again when they are cleared', async () => {
    const a = await app();
    a.startNew();
    expect(a.newOpen).toBe(true);
    expect(a.sheet).toBeNull();
    const key = a.newKey!;
    expect(key).toBeTruthy();
    expect(shownDrafts(a)).toEqual([]);
    type(a, 'Make the relay retry with jitter\nand cap it at 30 s');
    const rows = shownDrafts(a);
    expect(rows.map((d) => d.key)).toEqual([key]);
    expect(draftTitle(rows[0])).toBe('Make the relay retry with jitter');
    type(a, '   \n ');
    expect(findDraft(key)).toBeUndefined();
    expect(shownDrafts(a)).toEqual([]);
    // Still open, as state 1: empty, nothing in the lists.
    expect(a.newOpen).toBe(true);
    a.dispose();
  });

  it('stays with its words and choices when another thread opens, and comes back as it was', async () => {
    const a = await app();
    a.startNew();
    const key = a.newKey!;
    a.newThread = { ...a.newThread!, access: 'plan', worktree: true };
    type(a, 'Paged thread list');
    a.select('t-relay', 'thread');
    expect(a.newOpen).toBe(false);
    expect(findDraft(key)?.n.text).toBe('Paged thread list');
    // + again: a new one, empty; the first waits in the lists.
    a.startNew();
    expect(a.newKey).not.toBe(key);
    expect(a.newThread?.text).toBe('');
    expect(shownDrafts(a).map((d) => d.key)).toEqual([key]);
    // Closing the empty one leaves nothing.
    a.back();
    expect(a.newOpen).toBe(false);
    expect(shownDrafts(a).length).toBe(1);
    a.openDraft(key);
    expect(a.newOpen).toBe(true);
    expect(a.newKey).toBe(key);
    expect(a.newThread).toMatchObject({ text: 'Paged thread list', access: 'plan', worktree: true });
    a.dispose();
  });

  it('keeps several at once, newest first, and only a chosen project\'s under the list\'s picker', async () => {
    const a = await app();
    const keys: string[] = [];
    let t = 1000;
    for (const [w, p] of [['One', a.projects[0].id], ['Two', a.projects[1]?.id ?? a.projects[0].id], ['Three', a.projects[0].id]] as const) {
      a.startNew();
      a.pickProject(p);
      keys.push(a.newKey!);
      a.newThread!.text = w;
      putDraft(a.newKey!, a.newThread!, undefined, (t += 10));
    }
    expect(shownDrafts(a).map((d) => d.n.text)).toEqual(['Three', 'Two', 'One']);
    expect(shownDrafts(a, [a.projects[0].id]).map((d) => d.n.text)).toEqual(a.projects[1] ? ['Three', 'One'] : ['Three', 'Two', 'One']);
    a.dispose();
  });

  it('is kept with only a file in it, named for it', async () => {
    const a = await app();
    a.startNew();
    putDraft(a.newKey!, a.newThread!, [{ id: 'att-1', name: 'trace.log', mime: 'text/plain', size: 12, kind: 'file' }]);
    const d = findDraft(a.newKey)!;
    expect(d.atts?.map((x) => x.name)).toEqual(['trace.log']);
    expect(draftTitle(d)).toBe('');
    // The words go on changing; the file stays kept until the box says otherwise.
    type(a, '');
    expect(findDraft(a.newKey)?.atts?.length).toBe(1);
    putDraft(a.newKey!, a.newThread!, []);
    expect(findDraft(a.newKey)).toBeUndefined();
    a.dispose();
  });
});

describe('kept on this device', () => {
  it('comes back after a restart, and opens as it was', async () => {
    const a = await app();
    a.startNew();
    const key = a.newKey!;
    a.newThread = { ...a.newThread!, access: 'plan' };
    type(a, 'Undo copies the whole session');
    a.dispose();
    expect(store.get('lumen.newthread.drafts')).toContain('Undo copies the whole session');
    // A new run: the module reads storage again.
    reloadDrafts();
    const b = await app('phone');
    expect(b.newThread).toBeNull();
    expect(shownDrafts(b).map((d) => d.key)).toEqual([key]);
    b.openDraft(key);
    expect(b.newOpen).toBe(true);
    expect(b.depth).toBeGreaterThan(0);
    expect(b.newThread).toMatchObject({ text: 'Undo copies the whole session', access: 'plan' });
    b.dispose();
  });

  it('reads nothing it cannot trust, and works with no storage at all', () => {
    store.set('lumen.newthread.drafts', '{"not":"a list"}');
    reloadDrafts();
    expect(drafts.list).toEqual([]);
    store.set('lumen.newthread.drafts', '[{"key":"d1"},{"key":"d2","n":{"text":"ok","agentId":"claude","access":"plan"},"at":1}]');
    reloadDrafts();
    expect(drafts.list.map((d) => d.key)).toEqual(['d2']);
  });
});

describe('sent', () => {
  it('becomes the thread: made by the engine only now, and the draft gone from the lists', async () => {
    const a = await app();
    a.startNew();
    const key = a.newKey!;
    const before = a.shells.size;
    type(a, 'Make the relay retry with jitter');
    expect(a.shells.size).toBe(before);
    await a.create();
    expect(a.newThread).toBeNull();
    expect(a.newKey).toBeNull();
    expect(a.newOpen).toBe(false);
    // Until the thread's row is listed the draft's stays (it says Starting); then it gives way.
    await until(() => a.shells.has(a.sel!));
    expect(a.shells.has(a.sel!)).toBe(true);
    expect(shownDrafts(a)).toEqual([]);
    await Promise.resolve();
    expect(findDraft(key)).toBeUndefined();
    expect(store.get('lumen.newthread.drafts')).not.toContain('Make the relay retry');
    a.dispose();
  });

  it('never shows two rows: the draft gives way the moment its thread is listed, before or after the answer', async () => {
    const a = await app();
    a.startNew();
    const key = a.newKey!;
    type(a, 'Starts in a moment');
    sendingDraft(a, key);
    // On its way: the row stays (it says Starting).
    expect(shownDrafts(a).map((d) => d.key)).toEqual([key]);
    // The thread's row arrives before the engine's answer: the draft's goes at once.
    const any = [...a.shells.values()][0];
    const made: ThreadShell = { ...any, id: 't-new-r25', agentId: a.newThread!.agentId, projectId: a.newThread!.projectId, title: '' };
    a.shells.set(made.id, made);
    expect(shownDrafts(a)).toEqual([]);
    // Refused after all: a draft again.
    a.shells.delete(made.id);
    unsentDraft(key);
    expect(shownDrafts(a).map((d) => d.key)).toEqual([key]);
    // The answer before the row: the draft stays until the row is there.
    sendingDraft(a, key);
    sentDraft(a, key, 't-new-r25');
    expect(shownDrafts(a).map((d) => d.key)).toEqual([key]);
    a.shells.set(made.id, made);
    expect(shownDrafts(a)).toEqual([]);
    await Promise.resolve();
    expect(findDraft(key)).toBeUndefined();
    a.dispose();
  });

  it('a message sent in a new thread from another thread leaves the one being written alone', async () => {
    const a = await app();
    a.startNew();
    const key = a.newKey!;
    type(a, 'Still writing this one');
    const { sendInNew } = await import('../src/lib/screens/compose/turn');
    a.select('t-relay', 'thread');
    expect(await sendInNew(a, 't-relay', 'Try it in a new thread', [])).toBe(true);
    expect(a.newKey).toBe(key);
    expect(a.newThread?.text).toBe('Still writing this one');
    expect(findDraft(key)?.n.text).toBe('Still writing this one');
    a.dispose();
  });
});

describe('the recap', () => {
  it('opens New thread with the recap kept as a draft, its last line the one to type after', async () => {
    const a = await app();
    const id = [...a.shells.keys()][0];
    startFresh(a, id, true);
    expect(a.newOpen).toBe(true);
    expect(a.newThread?.text.endsWith(WT9.recap.next)).toBe(true);
    expect(WT9.recap.next).toBe('What to do now: ');
    expect(findDraft(a.newKey)?.n.text).toBe(a.newThread?.text);
    a.dispose();
  });
});

describe('a recap draft is named by its task', () => {
  const d = (text: string) => ({ n: { text } }) as unknown as Parameters<typeof draftTitle>[0];
  const rc = (typed: string) => `Picking up from the thread "Help pages".\n\nWhat it was for:\nWrite the help pages.\n\nWhat to do now: ${typed}`;
  it('by what she typed after its last line', () => expect(draftTitle(d(rc('Add the Windows pictures')))).toBe('Add the Windows pictures'));
  it('by the thread it picks up from before she typed', () => expect(draftTitle(d(rc('')))).toBe('After “Help pages”'));
  it('any other draft by its first line', () => expect(draftTitle(d('  Fix the relay\nmore'))).toBe('Fix the relay'));
});
