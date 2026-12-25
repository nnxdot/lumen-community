// Round 20, lane readyview (docs/reports/R20-READYVIEW.md): what a thread that is ready for review opens to, as the
// device chose (Thread by default, Changes, Commits, Checks), and the fallback where the chosen tab is missing; on the
// stand-in engine (engine/mock) for the app's part.
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { READY_KEY, readyChoices, readyFrom, readyOpens, readyStore, readyStored } from '../src/lib/state/ready-opens';
import { readyPref, setReadyPref } from '../src/lib/state/ready-pref.svelte';

class Store {
  m = new Map<string, string>();
  getItem(k: string) {
    return this.m.get(k) ?? null;
  }
  setItem(k: string, v: string) {
    this.m.set(k, String(v));
  }
  removeItem(k: string) {
    this.m.delete(k);
  }
  clear() {
    this.m.clear();
  }
}
const g = globalThis as unknown as { localStorage?: Store };
let store: Store;
beforeEach(() => {
  store = new Store();
  g.localStorage = store;
});
afterEach(() => {
  delete g.localStorage;
});

const until = async (f: () => boolean, ms = 3000) => {
  const t = Date.now();
  while (!f()) {
    if (Date.now() - t > ms) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 5));
  }
};
type W = ReturnType<typeof world>;
const shellOf = (w: W, id: string) => w.threads.find((t) => t.shell.id === id)!.shell;
async function app(more?: (w: W) => void) {
  const w = world('demo');
  more?.(w);
  const a = new App(new MockEngine(w, { still: true, speed: 0 }));
  await a.connect();
  return a;
}

describe('the rule', () => {
  const all = { tabs: true, commits: true, checks: true };
  const none = { tabs: true, commits: false, checks: false };
  const phone = { tabs: false, commits: true, checks: true };
  it('opens the thread by default and each tab where it is', () => {
    expect(readyOpens('thread', all)).toBe('thread');
    expect(readyOpens('changes', all)).toBe('changes');
    expect(readyOpens('commits', all)).toBe('commits');
    expect(readyOpens('checks', all)).toBe('checks');
  });
  it('falls back to the thread where the chosen tab is missing, never to another tab', () => {
    expect(readyOpens('commits', none)).toBe('thread');
    expect(readyOpens('checks', none)).toBe('thread');
    expect(readyOpens('checks', { tabs: true, commits: true, checks: false })).toBe('thread');
    // A phone's and a Fold's review has no tabs: Commits and Checks open the thread there, Changes its files.
    expect(readyOpens('commits', phone)).toBe('thread');
    expect(readyOpens('checks', phone)).toBe('thread');
    expect(readyOpens('changes', phone)).toBe('changes');
    expect(readyOpens('changes', { tabs: false, commits: false, checks: false })).toBe('changes');
  });
  it('opens the changes when the review was asked for, whatever is chosen', () => {
    for (const c of ['thread', 'changes', 'commits', 'checks'] as const) {
      expect(readyOpens(c, all, true)).toBe('changes');
      expect(readyOpens(c, phone, true)).toBe('changes');
    }
  });
  it('offers all four on a computer, Thread and Changes elsewhere unless another is already chosen', () => {
    expect(readyChoices(true, 'thread')).toEqual(['thread', 'changes', 'commits', 'checks']);
    expect(readyChoices(false, 'thread')).toEqual(['thread', 'changes']);
    expect(readyChoices(false, 'changes')).toEqual(['thread', 'changes']);
    expect(readyChoices(false, 'checks')).toEqual(['thread', 'changes', 'commits', 'checks']);
  });
});

describe('the device keeps it', () => {
  it('as lumen.readyOpens, absent for Thread, and reads anything else as Thread', () => {
    expect(readyStored()).toBe('thread');
    readyStore('commits');
    expect(store.getItem(READY_KEY)).toBe('commits');
    expect(readyStored()).toBe('commits');
    readyStore('thread');
    expect(store.getItem(READY_KEY)).toBeNull();
    store.setItem(READY_KEY, 'diffs');
    expect(readyStored()).toBe('thread');
    for (const v of [null, 1, {}, 'CHANGES', '']) expect(readyFrom(v)).toBe('thread');
  });
  it('without storage, as Thread, and a choice is kept for the visit', () => {
    delete g.localStorage;
    expect(readyStored()).toBe('thread');
    expect(() => readyStore('checks')).not.toThrow();
    setReadyPref('changes');
    expect(readyPref.v).toBe('changes');
  });
  it('a new App reads it again (a restart after the storage changed)', async () => {
    setReadyPref('changes');
    store.clear();
    await app();
    expect(readyPref.v).toBe('thread');
  });
});

describe('a ready thread in the app', () => {
  it('on a computer: Thread by default, the chosen tab, the fallback, and Review the changes', async () => {
    const a = await app((w) => {
      shellOf(w, 't-limits').pr = { number: 412, url: 'https://github.com/example/lumen/pull/412', state: 'open', checks: 'pending' };
    });
    a.setLayout('computer');
    expect(a.shells.get('t-limits')?.attention.kind).toBe('review');
    a.select('t-limits');
    expect(a.readyOpens('t-limits')).toBe('thread');
    // Review the changes (the ready card in the conversation, the command menu): the review on its changes.
    a.toItem('t-limits');
    expect(a.view).toBe('item');
    expect(a.readyOpens('t-limits')).toBe('changes');
    // Chosen again from the list: the device's choice again.
    a.select('t-limits');
    expect(a.readyOpens('t-limits')).toBe('thread');
    for (const c of ['changes', 'commits', 'checks'] as const) {
      setReadyPref(c);
      expect(a.readyOpens('t-limits')).toBe(c);
    }
    // A thread that is not ready to review is not touched.
    expect(a.readyOpens('t-undo')).toBeNull();
  });
  it('Commits and Checks open the thread where the thread has no branch or pull request', async () => {
    const a = await app((w) => {
      const s = shellOf(w, 't-limits');
      delete s.worktree;
      delete s.pr;
      for (const p of w.projects) if (p.id === s.projectId) p.isGit = false;
    });
    a.setLayout('computer');
    setReadyPref('commits');
    expect(a.readyOpens('t-limits')).toBe('thread');
    setReadyPref('checks');
    expect(a.readyOpens('t-limits')).toBe('thread');
    setReadyPref('changes');
    expect(a.readyOpens('t-limits')).toBe('changes');
  });
  it('a thread marked done opens as any other', async () => {
    const a = await app((w) => {
      shellOf(w, 't-limits').done = true;
    });
    setReadyPref('changes');
    expect(a.readyOpens('t-limits')).toBeNull();
  });
  it('on a phone: the page is the thread by default; Review the changes makes it the review, and Back goes to the list', async () => {
    const a = await app();
    a.setLayout('phone');
    a.pstack = [];
    setReadyPref('thread');
    a.openRow('t-limits');
    expect(a.pstack).toEqual([{ id: 't-limits', view: 'item' }]);
    expect(a.readyOpens('t-limits', false)).toBe('thread');
    a.toItem('t-limits');
    expect(a.pstack).toEqual([{ id: 't-limits', view: 'item', review: true }]);
    // The review's own key to the thread, then back to the review: Back from the thread is the review.
    a.toThread('t-limits');
    expect(a.pstack.map((p) => p.view)).toEqual(['item', 'thread']);
    a.toItem('t-limits');
    expect(a.pstack).toEqual([{ id: 't-limits', view: 'item', review: true }]);
    a.popPage();
    expect(a.pstack).toEqual([]);
  });
  it('on a phone with Changes: the page is the review, and its key to the thread and back keep one page each', async () => {
    const a = await app();
    a.setLayout('phone');
    a.pstack = [];
    setReadyPref('changes');
    a.openRow('t-limits');
    expect(a.readyOpens('t-limits', false)).toBe('changes');
    a.toThread('t-limits');
    a.toItem('t-limits');
    expect(a.pstack).toEqual([{ id: 't-limits', view: 'item' }]);
    // Commits on a phone: no tab there, so the thread.
    setReadyPref('commits');
    expect(a.readyOpens('t-limits', false)).toBe('thread');
  });
  it('a notification opens the same as a row', async () => {
    const a = await app();
    const { openFromNotice } = await import('../src/lib/notify/notices.svelte');
    a.setLayout('computer');
    setReadyPref('thread');
    a.toItem('t-limits');
    openFromNotice(a, 't-limits');
    expect(a.sel).toBe('t-limits');
    expect(a.view).toBe('item');
    expect(a.readyOpens('t-limits')).toBe('thread');
    a.setLayout('phone');
    openFromNotice(a, 't-limits');
    expect(a.pstack).toEqual([{ id: 't-limits', view: 'item' }]);
  });
});
