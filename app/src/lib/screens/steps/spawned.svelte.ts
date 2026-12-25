// r19-spawn: the helpers Lumen started for a thread's agent (`spawn_agent`) as a reply's card shows them: each one's
// side thread is held open while the card shows (its steps come as they happen), its shell read for its state, and its
// full view opened where a side chat opens. Nothing ticks: it follows the side thread's own events.
import { SvelteMap } from 'svelte/reactivity';
import type * as P from '../../protocol/types';
import type { ThreadView } from '../../state/thread.svelte';
import type { App } from '../../state/app.svelte';
import { showSide, sidesOf } from '../side/side.svelte';
import { WSP } from './words-spawn';

export function spawned(app: App, steps: () => readonly P.Step[]) {
  const sides = sidesOf(app);
  const ids = $derived([...new Set(steps().flatMap((s) => (s.kind === 'agent' && !s.parent && s.thread ? [s.thread] : [])))]);
  // Held while the card shows; let go when it goes or the helper leaves the reply.
  const views = new SvelteMap<string, ThreadView>();
  // On the set of ids alone (a new step changes the steps, not who is held).
  const key = $derived(ids.join(' '));
  $effect(() => {
    const held = key ? key.split(' ') : [];
    for (const id of held) views.set(id, sides.hold(id));
    return () =>
      held.forEach((id) => {
        sides.release(id);
        views.delete(id);
      });
  });
  const shell = (id: string) => sides.shell(id);
  return {
    /** Its steps, oldest first: every reply of its own in turn. */
    kids(id: string): P.Step[] {
      const v = views.get(id);
      return v ? v.entries.flatMap((e) => (e.type === 'agent' ? e.steps : [])) : [];
    },
    reply: (id: string) => views.get(id)?.lastAgent?.text,
    agent: (id: string) => shell(id)?.agentId,
    /** r24-reply: what the helper runs on, as its side thread says it (left out where it says none). */
    model: (id: string) => shell(id)?.model,
    effort: (id: string) => shell(id)?.effort,
    working: (id: string) => ['working', 'waiting'].includes(shell(id)?.run ?? ''),
    /** It waits for her: a request or a question. */
    waits: (id: string) => ['request', 'question'].includes(shell(id)?.attention.kind ?? ''),
    /** What it asks, in a few words. */
    asks(id: string): string {
      const a = shell(id)?.attention;
      if (!a) return '';
      if (a.kind === 'question') return a.detail ?? '';
      return a.detail ? WSP.asksRun(a.detail) : WSP.asks;
    },
    open(id: string) {
      // The card can be tapped before side.list or the first snapshot arrives.
      const owner = shell(id)?.sideOf?.threadId ?? app.detail?.id;
      if (owner) showSide(owner, id);
    },
    stop(id: string) {
      app.engine.call('thread.stop', { id }).catch((e: unknown) => app.fail(e));
    },
  };
}
