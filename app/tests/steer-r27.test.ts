// r27-steer: Sam's 90 (Send now on a message with pictures) and 92 (no Demo agent in the real app).
import { describe, expect, it } from 'vitest';
import { isDemoAgent, keepsDemo, realAgents } from '../src/lib/state/demo-agent';
import { queuedJustNow } from '../src/lib/state/work.svelte';
import type { Agent, QueuedMessage } from '../src/lib/protocol/types';
import type { App } from '../src/lib/state/app.svelte';

const agent = (id: string): Agent => ({ id, name: id, installed: true, models: [] }) as unknown as Agent;
const on = (demo: boolean, ...features: string[]) => ({ demo, has: (f: string) => features.includes(f) });

describe('the Demo agent (92)', () => {
  it('is the scripted agent and its other instances only', () => {
    expect(['fake', 'fake~two', 'claude', 'fakeish', undefined].map(isDemoAgent)).toEqual([true, true, false, false, false]);
  });
  it('is never listed by the real app, whatever its engine or another computer says', () => {
    const list = [agent('claude'), agent('fake'), agent('codex'), agent('fake~two')];
    expect(realAgents(list, keepsDemo(on(false), true)).map((a) => a.id)).toEqual(['claude', 'codex']);
    // An engine started with the scripted agent by mistake says `fake-agent`: the app's own build still hides it.
    expect(keepsDemo(on(false, 'fake-agent'), true)).toBe(false);
  });
  it('stays for the phone’s Try the demo, the mock engine and the checkers’ engine in a browser', () => {
    expect(keepsDemo(on(true), true)).toBe(true);
    expect(keepsDemo(on(false, 'mock'), true)).toBe(true);
    expect(keepsDemo(on(false, 'fake-agent'), false)).toBe(true);
    const list = [agent('claude'), agent('fake')];
    expect(realAgents(list, true)).toBe(list);
  });
});

describe('the steer key with a picture (90)', () => {
  const q = (id: string, text: string, over: Partial<QueuedMessage> = {}): QueuedMessage => ({ id, at: 1, text, ...over }) as QueuedMessage;
  const app = (queue: QueuedMessage[]) => ({ detail: { id: 't1', queue } }) as unknown as App;
  it('takes the message it just queued: the newest with those words and its files, not one sent later', () => {
    const files = [{ id: 'a1' }] as QueuedMessage['attachments'];
    const queue = [q('u1', 'look', { attachments: files }), q('u2', 'look'), q('u3', 'look', { attachments: files, sendAt: 9 }), q('u4', 'look', { attachments: files })];
    expect(queuedJustNow(app(queue), 't1', 'look')).toBe('u4');
    expect(queuedJustNow(app(queue.slice(0, 3)), 't1', 'look')).toBe('u1');
    expect(queuedJustNow(app(queue), 't2', 'look')).toBeUndefined();
    expect(queuedJustNow(app(queue), 't1', 'other')).toBeUndefined();
  });
});
