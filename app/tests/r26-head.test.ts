// Round 26, lane head (docs/reports/R26-HEAD.md): the Preview's history for Back and Forward and its address's parts
// (item 38), the thread's tool switch naming its open pane and the Files key's count (item 36), and the open Fold's
// and a tablet's list hidden by the head's key with Back bringing it back (item 32).
import { describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { addressParts, canBack, canForward, freshHistory, stepHistory } from '../src/lib/preview/history';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { toolsOf } from '../src/lib/screens/bar/tools.svelte';
import { showPreview } from '../src/lib/preview/pane.svelte';
import { foldList, holdFoldBack, setFoldList, toggleFoldList } from '../src/lib/phone/fold-list.svelte';
import { backHeld } from '../src/lib/phone/back-stack.svelte';

describe('the Preview bar (38)', () => {
  it('goes back and forward only where the page has been', () => {
    let h = freshHistory();
    expect(canBack(h)).toBe(false);
    expect(canForward(h)).toBe(false);
    h = stepHistory(h, '/');
    expect(canBack(h)).toBe(false);
    h = stepHistory(h, '/checkout');
    h = stepHistory(h, '/checkout/pay');
    expect(canBack(h)).toBe(true);
    expect(canForward(h)).toBe(false);
    // Back: the address before; Forward: the one after.
    h = stepHistory(h, '/checkout');
    expect(h.at).toBe(1);
    expect(canForward(h)).toBe(true);
    h = stepHistory(h, '/checkout/pay');
    expect(h.at).toBe(2);
    // A reload says the same address and changes nothing.
    expect(stepHistory(h, '/checkout/pay')).toBe(h);
    // A new page after going back drops what was ahead.
    h = stepHistory(stepHistory(h, '/checkout'), '/help');
    expect(h.list).toEqual(['/', '/checkout', '/help']);
    expect(canForward(h)).toBe(false);
  });
  it('keeps at most a hundred addresses', () => {
    let h = freshHistory();
    for (let i = 0; i < 130; i++) h = stepHistory(h, `/p${i}`);
    expect(h.list.length).toBe(100);
    expect(h.list[0]).toBe('/p30');
    expect(h.at).toBe(99);
  });
  it('draws the address as host, a quieter port and the path', () => {
    expect(addressParts('localhost:5173/checkout')).toEqual({ host: 'localhost', port: ':5173', path: '/checkout' });
    expect(addressParts('example.dev')).toEqual({ host: 'example.dev', port: '', path: '' });
    expect(addressParts('127.0.0.1:8080?x=1')).toEqual({ host: '127.0.0.1', port: ':8080', path: '?x=1' });
    expect(addressParts('')).toBeNull();
    expect(addressParts('not an address')).toBeNull();
  });
});

describe('the tool switch (36)', () => {
  it('names each pane, says the open one, and puts the changed files on the Files key', async () => {
    const app = new App(new MockEngine(world('demo')), new URLSearchParams(), { client: false });
    await app.connect();
    app.setLayout('computer');
    const s = [...app.shells.values()].find((t) => (t.change?.files ?? 0) > 0) ?? [...app.shells.values()][0];
    s.change = { files: 3, add: 10, del: 2 };
    showPreview(s.id, true);
    flushSync();
    const tools = toolsOf(app, s.id, false);
    const files = tools.find((t) => t.id === 'files');
    const pv = tools.find((t) => t.id === 'preview');
    if (app.has('files-panel')) {
      expect(files?.name).toBe('Files');
      expect(files?.count).toBe(3);
      expect(files?.tip).toContain('3 files changed');
    }
    if (app.has('preview')) {
      expect(pv?.on).toBe(true);
      expect(pv?.name).toBe('Preview');
    }
    expect(tools.filter((t) => t.on).length).toBeLessThanOrEqual(1);
    s.change = undefined;
    expect(toolsOf(app, s.id, false).find((t) => t.id === 'files')?.count).toBeUndefined();
    showPreview(s.id, false);
    // A phone and a Fold have no bar keys (their ⋯ holds the panes).
    app.setLayout('fold');
    expect(toolsOf(app, s.id, false)).toEqual([]);
  });
});

describe("the Fold's and a tablet's list (32)", () => {
  it('hides and shows with the key, kept on the device, and Back brings it back first', async () => {
    setFoldList(false);
    toggleFoldList();
    expect(foldList.hidden).toBe(true);
    const app = new App(new MockEngine(world('demo')), new URLSearchParams(), { client: false });
    await app.connect();
    app.setLayout('fold');
    flushSync();
    const before = app.depth;
    holdFoldBack(true);
    holdFoldBack(true);
    expect(backHeld.n).toBe(1);
    expect(app.depth).toBe(before + 1);
    app.back();
    expect(foldList.hidden).toBe(false);
    holdFoldBack(false);
    expect(backHeld.n).toBe(0);
    expect(app.depth).toBe(before);
  });
});
