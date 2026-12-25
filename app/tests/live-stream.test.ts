import { afterEach, describe, expect, it, vi } from 'vitest';
import { TauriEngine } from '../src/lib/engine/tauri';
import { STOPPED_ANSWERING } from '../src/lib/engine/limits';

type Channel = { onmessage: (m: unknown) => void };
const native = vi.hoisted(() => ({
  acks: [] as number[], channels: [] as Channel[], calls: [] as string[], recover: [] as boolean[], block: false, reply: false, skipStatus: false,
}));
const recovered = vi.hoisted(() => vi.fn());
vi.mock('../src/lib/recover/log', () => ({ noteRecovered: recovered }));
vi.mock('../src/lib/shell', () => ({ noteEvent() {} }));
vi.mock('@tauri-apps/api/core', () => ({
  Channel: class {},
  invoke(cmd: string, p: { token: number; channel: Channel; recover: boolean; method: string; id: number }) {
    if (cmd === 'engine_ack') native.acks.push(p.token);
    if (cmd === 'engine_listen') {
      native.channels.push(p.channel);
      native.recover.push(p.recover);
      if (!native.skipStatus) p.channel.onmessage({ status: p.recover ? 'connecting' : 'open' });
    }
    if (cmd === 'engine_request') {
      native.calls.push(p.method);
      if (native.block) return new Promise(() => {});
      if (native.reply) native.channels.at(-1)!.onmessage({id: p.id, ok: {}});
    }
  }
}));
let engine: TauriEngine;
async function start() {
  vi.useFakeTimers();
  engine = new TauriEngine();
  const statuses: string[] = [];
  engine.onStatus(s => statuses.push(s));
  await vi.dynamicImportSettled();
  expect(statuses).toEqual(['open']);
  return statuses;
}
afterEach(() => {
  engine?.close();
  vi.useRealTimers();
  recovered.mockClear();
  native.acks.length = native.channels.length = native.calls.length = native.recover.length = 0;
  native.block = native.reply = native.skipStatus = false;
  vi.unstubAllGlobals();
});
describe('native live stream', () => {
  it('recovers a silent connection with no pending calls and ignores late frames from the previous channel', async () => {
    const seen = await start();
    const listener = vi.fn();
    engine.listen(listener);
    for (let i = 0; i < 3; i++) {
      const old = native.channels.at(-1)!;
      await vi.advanceTimersByTimeAsync(24_000);
      await vi.dynamicImportSettled();
      expect(native.channels.length).toBe(i+2);
      old.onmessage({status:'open'});
      old.onmessage({event:'shell',seq:123});
      expect(listener).not.toHaveBeenCalled();
      expect(seen.at(-1)).toBe('connecting');
      native.channels.at(-1)!.onmessage({status:'open'});
      expect(seen.slice(-3)).toEqual(['closed','connecting','open']);
    }
    await vi.dynamicImportSettled();
    expect(recovered).toHaveBeenCalledTimes(3);
    expect(recovered.mock.calls[0][0]).toContain('two unanswered checks');
    expect(native.recover).toEqual([false,true,true,true]);
    expect(native.calls).toEqual(Array(6).fill('engine.ping'));
  });
  it('does not leave the send pending or replay it when the IPC invocation itself hangs', async () => {
    await start();
    native.block = true;
    const failed = expect(engine.call('thread.send', {id:'test',text:'once'})).rejects.toThrow(STOPPED_ANSWERING);
    await vi.advanceTimersByTimeAsync(11_000);
    await failed;
    native.block = false;
    native.reply = true;
    native.channels.at(-1)!.onmessage({status:'open'});
    await vi.advanceTimersByTimeAsync(70_000);
    expect(native.calls.filter(m => m === 'thread.send')).toHaveLength(1);
    expect(native.channels).toHaveLength(2);
  });
  it('skips background checks, trusts incoming activity, and cleans up on close', async () => {
    const page = Object.assign(new EventTarget(), {hidden:true});
    vi.stubGlobal('document',page);
    await start();
    await vi.advanceTimersByTimeAsync(80_000);
    expect(native.calls).toEqual([]);
    page.hidden = false;
    page.dispatchEvent(new Event('visibilitychange'));
    await vi.advanceTimersByTimeAsync(4000);
    native.channels[0].onmessage({event:'shell',seq:5});
    await vi.advanceTimersByTimeAsync(4200);
    expect(native.channels).toHaveLength(1);
    engine.close();
    expect(vi.getTimerCount()).toBe(0);
  });
  it('never revives a removed phone from a stale heartbeat', async () => {
    const seen = await start();
    await vi.advanceTimersByTimeAsync(13_000);
    native.channels[0].onmessage({status:'removed'});
    await vi.advanceTimersByTimeAsync(90_000);
    expect(seen).toEqual(['open','removed']);
    expect(native.channels).toHaveLength(1);
  });
});

it('does not dispatch an old send after an unsuccessful first connection', async () => {
  vi.useFakeTimers();
  engine = new TauriEngine();
  const sent = engine.call('thread.send', {id:'test',text:'once'});
  const failure = expect(sent).rejects.toThrow('disconnected');
  engine.close();
  await failure;
  await vi.dynamicImportSettled();
  expect(native.calls).toHaveLength(0);
});

it('rebinds if the first open was lost without sending an expired request or cutting the healthy socket', async () => {
  vi.useFakeTimers();
  native.skipStatus = true;
  engine = new TauriEngine();
  const seen: string[] = [];
  engine.onStatus(s => seen.push(s));
  const failure = expect(engine.call('thread.send', { id: 'test', text: 'once' })).rejects.toThrow(STOPPED_ANSWERING);
  await vi.dynamicImportSettled();
  native.skipStatus = false;
  await vi.advanceTimersByTimeAsync(36_000);
  await vi.dynamicImportSettled();
  await failure;
  expect(seen).toEqual(['open']);
  expect(native.recover).toEqual([false, false]);
  expect(native.calls).toEqual([]);
});

it('acknowledges native delivery and resyncs a stalled receiver without replaying writes', async () => {
  const seen = await start();
  const old = native.channels[0];
  old.onmessage({bridgeAck: 17});
  const pending = expect(engine.call('thread.send', {id: 'test', text: 'one'})).rejects.toThrow('disconnected');
  await vi.dynamicImportSettled();
  old.onmessage({bridgeResync: true});
  await pending;
  await vi.dynamicImportSettled();
  old.onmessage({bridgeAck: 19});
  old.onmessage({bridgeResync: true});
  native.channels[1].onmessage({status: 'open'});
  await vi.dynamicImportSettled();
  expect(native.acks).toEqual([17]);
  expect(native.recover).toEqual([false, true]);
  expect(seen).toEqual(['open', 'closed', 'connecting', 'open']);
  expect(native.calls).toEqual(['thread.send']);
});
