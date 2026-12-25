import { waitOnClock } from './mock-time';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import type { EventFrame } from '../src/lib/protocol/types';

async function openLong(client: boolean) {
  const data = world('demo');
  const t = data.threads[0];
  const id = t.shell.id;
  t.entries = Array.from({length: 600}, (_, i) => ({type: 'user' as const, id: 'u' + i, at: i, text: String(i)}));
  t.pending = [];
  t.shell.run = 'idle';
  const m = new MockEngine(data, { still: true, speed: 0, client });
  const app = new App(m, new URLSearchParams(), { demo: true, client });
  app.layout = 'phone';
  await app.connect();
  app.layout = client ? 'phone' : 'computer';
  app.sel = id;
  await app.showSelected();
  const v = app.detail!;
  expect(v.loaded).toBe(true);
  return {app, m, t, id, v};
}

describe.each([false, true])('long conversation recovery, phone=%s', client => {
  beforeEach(() => { vi.useFakeTimers(); });
  afterEach(() => { vi.useRealTimers(); });

  it('keeps live sends, streaming text, steps and drafts while refreshing old pages', async () => {
    const {app, m, id, v} = await openLong(client);
    try {
      const original = m.call.bind(m);
      let fired = false;
      vi.spyOn(m, 'call').mockImplementation(async (method, params) => {
        if (method === 'thread.entries' && !fired) {
          fired = true;
          v.composer.edit('my next message');
          const event = (event: string, data: object) => v.onEvent({ event, seq: 42, data: {threadId: id, ...data} } as EventFrame);
          event('entry', {entry: {type:'user',id:'sent',at:601,text:'sent'}});
          event('entry', {entry: {type:'agent',id:'live',agentId:'fake',state:'working',at:602,text:'',steps:[]}});
          event('entry.text',{entryId:'live',append:'streaming'});
          event('step',{entryId:'live',step:{id:'cmd',kind:'run',state:'running',command:'hello'}});
          event('queue',{queue:[{id:'q',at:603,text:'queued'}]});
        }
        return original(method, params);
      });
      await app.showSelected(true, 600);
      expect(fired).toBe(true);
      expect(v.entries).toHaveLength(602);
      expect(v.entries[0].id).toBe('u0');
      expect(v.entries.at(-2)?.id).toBe('sent');
      expect(v.lastAgent?.text).toBe('streaming');
      expect(v.lastAgent?.steps[0].id).toBe('cmd');
      expect(v.queue[0].text).toBe('queued');
      expect(v.draft).toBe('my next message');
      expect(v.more).toBe(false);
      v.onEvent({event:'entry.text',seq:43,data:{threadId:id,entryId:'live',append:' again'}});
      expect(v.lastAgent?.text).toBe('streaming again');
    } finally {app.dispose();}
  });

  it('recovers an acknowledged message after losing the subscription without sending twice', async () => {
    const {app, m, id, v} = await openLong(client);
    try {
      await m.threadClose({id});
      const sent = await app.send(id,'read me once');
      expect(sent).toBe(true);
      await waitOnClock(() => expect(v.entries.filter(e => e.type === 'user' && e.text === 'read me once')).toHaveLength(1), {timeout: 3000});
      expect(m.calls.filter(x => x.method === 'thread.send')).toHaveLength(1);
    } finally {app.dispose();}
  });

  it('catches work started elsewhere when only the shell is still subscribed', async () => {
    const {app, m, id, v} = await openLong(client);
    try {
      await m.threadClose({id});
      await m.threadSend({id,text:'from the other device'});
      await waitOnClock(() => expect(v.entries.some(e => e.type === 'user' && e.text === 'from the other device')).toBe(true), {timeout: 3000});
    } finally {app.dispose();}
  });

  it('recovers work that starts and ends before the subscription check', async () => {
    const {app, m, id, v} = await openLong(client);
    try {
      await m.threadClose({id});
      await m.threadSend({id,text:'brief work'});
      await m.threadStop({id});
      expect(app.shells.get(id)?.run).toBe('idle');
      await waitOnClock(() => expect(v.entries.some(e => e.type === 'user' && e.text === 'brief work')).toBe(true), {timeout: 3000});
    } finally {app.dispose();}
  });

  it('avoids a second open when a brief turn arrived normally', async () => {
    const {app, m, id, v} = await openLong(client);
    try {
      const open = vi.spyOn(m, 'threadOpen');
      await m.threadSend({id,text:'brief work'});
      await m.threadStop({id});
      await vi.advanceTimersByTimeAsync(1000);
      expect(v.entries.some(e => e.type === 'user' && e.text === 'brief work')).toBe(true);
      expect(open).not.toHaveBeenCalled();
    } finally {app.dispose();}
  });

  it('keeps the new tail usable when an older page cannot be fetched', async () => {
    const {app, m, t, id, v} = await openLong(client);
    try {
      await v.loadOlder();
      await m.threadClose({id});
      t.entries.push({type:'user',id:'on-server',at:601,text:'new in snapshot'});
      const read = vi.spyOn(m, 'call').mockRejectedValueOnce(new Error('earlier page unavailable'));
      vi.spyOn(app, 'fail').mockImplementation(() => {});
      await app.showSelected(true, 80);
      expect(read).toHaveBeenCalledWith('thread.entries', expect.anything());
      expect(v.olderFailed).toBe(true);
      expect(v.older).toBe(false);
      expect(v.entries.at(-1)?.id).toBe('on-server');
      expect(await app.send(id,'still here')).toBe(true);
      await waitOnClock(() => expect(v.entries.some(e => e.type === 'user' && e.text === 'still here')).toBe(true));
    } finally {app.dispose();}
  });

  it('resubscribes after a cached open fails, preserving the draft', async () => {
    const {app, m, id, v, t} = await openLong(client);
    try {
      v.composer.edit('unsent');
      app.select(null);
      await waitOnClock(() => expect(app.detail).toBeNull());
      t.entries.push({type:'user', id:'while-away', at:603, text:'new when back'});
      const open = vi.spyOn(m, 'threadOpen').mockRejectedValueOnce(new Error('temporary interruption'));
      app.select(id, 'thread');
      expect(app.detail).toBe(v);
      await waitOnClock(() => expect(v.entries.at(-1)?.id).toBe('while-away'), {timeout: 3000});
      expect(open).toHaveBeenCalledTimes(2);
      expect(v.draft).toBe('unsent');
      expect(v.opened).toBe(true);
    } finally {app.dispose();}
  });

  it('coalesces a burst of orphaned deltas into one tail read', async () => {
    const {app, m, id, v} = await openLong(client);
    try {
      const open = vi.spyOn(m,'threadOpen');
      for(let n=0;n<100;n++) v.onEvent({event:'entry.text',seq:500+n,data:{threadId:id,entryId:'lost',append:'x'}});
      await waitOnClock(() => expect(open).toHaveBeenCalledTimes(1));
      expect(v.entries.at(-1)?.id).toBe('u599');
    } finally {app.dispose();}
  });
});
