// The phone's and pairing's state against the MockEngine: REMOTE.md's methods and event, a phone's connection, the
// link a code carries, the status words a transport may use, and the phone's pages, sheets and Back.
import { describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { readStatus } from '../src/lib/engine/engine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { readLink, BrowserShell } from '../src/lib/shell/browser';
import { EngineError, type EventFrame } from '../src/lib/protocol/types';
import { check, METHODS, OBJECTS } from '../src/lib/protocol/schema';
import { WP } from '../src/lib/words-phone';

const until = async (f: () => boolean, ms = 3000) => {
  const t0 = Date.now();
  while (!f()) {
    if (Date.now() - t0 > ms) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 2));
  }
};
async function hello(m: MockEngine) {
  await m.hello({ token: '', client: { name: 't', version: '0' } });
  await m.sync();
}
const LINK = 'lumen-community://pair?v=1&a=192.168.1.20:47611,mac-mini.local:47611&f=' + 'A'.repeat(43) + '&c=K7Q2MZ4XWA3PB6RJ5TN2LC7YDE';

describe('the remote methods on the MockEngine', () => {
  it('starts a code (turning the listener on), shows it in the state and the event, and cancels it', async () => {
    const w = world('empty');
    const m = new MockEngine(w, { still: true, speed: 0 });
    const ev: EventFrame[] = [];
    m.listen((f) => ev.push(f));
    await hello(m);
    expect((await m.remoteGet()).enabled).toBe(false);
    const r = await m.remotePairStart();
    expect(check(OBJECTS.RemoteState, r, true)).toEqual([]);
    expect(r.enabled).toBe(true);
    expect(readLink(r.pairing!.link)).not.toBeNull();
    expect(r.pairing!.expiresAt - Date.now()).toBeGreaterThan(9 * 60_000);
    await until(() => ev.some((f) => f.event === 'remote'));
    const c = await m.remotePairCancel();
    expect(c.pairing).toBeUndefined();
    m.close();
  });
  it('pairs once with the code that shows, renames and removes the device', async () => {
    const m = new MockEngine(world('demo'), { still: true, speed: 0 });
    await hello(m);
    const r = await m.remotePairStart();
    const code = readLink(r.pairing!.link)!.code;
    const p = await m.call('pair', { code, device: { name: 'Pixel 9a', os: 'android' }, client: { name: 't', version: '0' } });
    expect(check(METHODS.pair.reply, p, true)).toEqual([]);
    await expect(m.call('pair', { code, device: { name: 'Again', os: 'android' }, client: { name: 't', version: '0' } })).rejects.toMatchObject({ code: 'unauthorized' });
    let s = await m.remoteGet();
    expect(s.devices.map((d) => d.name)).toContain('Pixel 9a');
    await m.deviceUpdate({ id: p.deviceId, name: 'Work phone' });
    s = await m.remoteGet();
    expect(s.devices.find((d) => d.id === p.deviceId)?.name).toBe('Work phone');
    await m.deviceRemove({ id: p.deviceId });
    expect((await m.remoteGet()).devices.some((d) => d.id === p.deviceId)).toBe(false);
    m.close();
  });
  it('turning the listener off drops every device and the code, and keeps them paired', async () => {
    const m = new MockEngine(world('demo'), { still: true, speed: 0 });
    await hello(m);
    await m.remotePairStart();
    const off = await m.remoteSet({ enabled: false });
    expect(off.enabled).toBe(false);
    expect(off.addresses).toEqual([]);
    expect(off.port).toBeUndefined();
    expect(off.pairing).toBeUndefined();
    expect(off.devices.length).toBe(2);
    expect(off.devices.every((d) => !d.online)).toBe(true);
    m.close();
  });
  it('refuses the local-only methods on a phone connection', async () => {
    const m = new MockEngine(world('demo'), { still: true, speed: 0, client: true });
    await hello(m);
    for (const f of [() => m.remoteGet(), () => m.remotePairStart(), () => m.remoteSet({ enabled: true }), () => m.deviceRemove({ id: 'd-fold' })]) await expect(f()).rejects.toBeInstanceOf(EngineError);
    m.close();
  });
  it('a computer that does not answer says unreachable, and Try again reaches it once it answers', async () => {
    const m = new MockEngine(world('demo'), { still: true, speed: 0, client: true, unreachable: true });
    const seen: string[] = [];
    m.onStatus((s) => seen.push(s));
    await expect(m.sync()).rejects.toBeInstanceOf(EngineError);
    m.reachable = true;
    m.reconnect();
    await until(() => seen.at(-1) === 'open');
    expect(seen).toEqual(['unreachable', 'connecting', 'open']);
    m.close();
  });
});

describe('what a phone reads', () => {
  it('reads a pairing link, and refuses one that is not', () => {
    expect(readLink(LINK)).toEqual({ addresses: ['192.168.1.20:47611', 'mac-mini.local:47611'], fingerprint: 'A'.repeat(43), code: 'K7Q2MZ4XWA3PB6RJ5TN2LC7YDE' });
    for (const bad of ['https://x/pair', 'lumen-community://pair?v=2&a=x:1&f=' + 'A'.repeat(43) + '&c=K7Q2MZ4XWA3PB6RJ5TN2LC7YDE', LINK.replace('&f=', '&f=x'), LINK.replace(/c=.*/, 'c=short'), LINK.replace('a=', 'a=1:1,2:2,3:3,4:4,5:5,6:6,')]) expect(readLink(bad)).toBeNull();
  });
  it("reads a transport's status in every form REMOTE.md's words allow", () => {
    expect(readStatus('connected')).toBe('open');
    expect(readStatus({ paired: false })).toBe('unpaired');
    expect(readStatus('paired: false')).toBe('unpaired');
    expect(readStatus({ status: 'unreachable' })).toBe('unreachable');
    expect(readStatus({ removed: true })).toBe('removed');
    expect(readStatus('something new')).toBe('closed');
  });
  it('words an age as a time ago or a date', () => {
    expect(WP.lastSeen('now')).toBe('Last seen just now');
    expect(WP.lastSeen('6m')).toBe('Last seen 6m ago');
    expect(WP.pairedAgo('19 Oct')).toBe('paired on 19 Oct');
  });
  it("the browser stand-in pairs, and words each failure from a link's code", async () => {
    const s = new BrowserShell(new URLSearchParams('shell=client'));
    expect((await s.info()).kind).toBe('client');
    await expect(s.pair('nonsense')).rejects.toBe('bad-link');
    await expect(s.pair(LINK.replace(/c=.*/, 'c=USED' + 'A'.repeat(22)))).rejects.toBe('code-used');
    await expect(s.pair(LINK.replace(/c=.*/, 'c=WRONG' + 'A'.repeat(21)))).rejects.toBe('wrong-computer');
    expect(await s.pair(LINK)).toEqual({ machineName: 'Mac mini' });
    expect((await s.info()).paired).toEqual({ machineName: 'Mac mini' });
    await s.forget();
    expect((await s.info()).paired).toBeUndefined();
  });
});

describe("the phone's pages and sheets", () => {
  async function phone() {
    const a = new App(new MockEngine(world('demo'), { still: true, speed: 0 }));
    a.setLayout('phone');
    await a.connect();
    flushSync();
    return a;
  }
  it('selects nothing by itself, so nothing is marked read', async () => {
    const a = await phone();
    expect(a.sel).toBeNull();
    expect((a.engine as MockEngine).calls.filter((c) => c.method === 'thread.open')).toEqual([]);
    a.dispose();
  });
  it('pushes an item, then its thread; Back pops a sheet first, then a page, then closes the thread on the engine', async () => {
    const a = await phone();
    a.openRow('t-relay');
    a.toThread('t-relay');
    // The engine is asked for a thread once the task that chose it is done (round 7): opened, then closed by Back.
    await until(() => (a.engine as MockEngine).calls.some((c) => c.method === 'thread.open'));
    a.openSheet('tmore');
    expect(a.depth).toBe(3);
    a.back();
    expect(a.sheet).toBeNull();
    a.back();
    expect(a.pstack.map((x) => x.view)).toEqual(['item']);
    a.back();
    expect(a.pstack).toEqual([]);
    expect(a.sel).toBeNull();
    await until(() => (a.engine as MockEngine).calls.some((c) => c.method === 'thread.close'));
    a.dispose();
  });
  it('keeps the open page when a phone opens into a Fold, and the selection when it folds again', async () => {
    const a = await phone();
    a.openRow('t-later');
    a.setLayout('fold');
    expect(a.sel).toBe('t-later');
    expect(a.pstack).toEqual([]);
    a.setLayout('phone');
    expect(a.pstack).toEqual([{ id: 't-later', view: 'item' }]);
    a.dispose();
  });
  it('New thread is a page on a phone and a Fold and in the thread pane on a computer (round 25, lane draft)', async () => {
    const a = await phone();
    a.startNew();
    expect(a.newOpen).toBe(true);
    expect(a.sheet).toBe(null);
    expect(a.view).toBe('item');
    a.newThread!.text = 'Carry on';
    // Open as a page, it stays open in the thread pane when the layout becomes a computer's, with what was typed.
    a.setLayout('computer');
    expect(a.sheet).toBe(null);
    expect(a.newOpen).toBe(true);
    expect(a.view).toBe('item');
    // Back leaves it; what was typed stays, and is kept as a draft when the next New thread starts afresh.
    a.back();
    expect(a.newOpen).toBe(false);
    expect(a.newThread?.text).toBe('Carry on');
    const key = a.newKey;
    a.startNew();
    expect(a.newOpen).toBe(true);
    expect(a.newThread?.text).toBe('');
    a.openDraft(key!);
    expect(a.newThread?.text).toBe('Carry on');
    expect(a.view).toBe('item');
    a.dispose();
  });
});
