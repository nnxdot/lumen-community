// Voice's parts load one by one when something first shows one (round 9, lane voice; load.ts says from where): of
// voice only this and Slot.svelte are in the app's first script, and a thread or Settings loads only what it shows.
import type { Component } from 'svelte';

export type Part = 'dictate' | 'read' | 'reader' | 'callkey' | 'room' | 'sidebar' | 'entry' | 'settings' | 'botvoice';

class Parts {
  c = $state<Partial<Record<Part, Component<any>>>>({});
  private p = new Map<Part, Promise<void>>();
  get(part: Part) {
    let p = this.p.get(part);
    if (!p) {
      p = import('./load').then(({ LOAD, addSheet }) => Promise.all([LOAD[part](), addSheet()])).then(([m]) => {
        this.c[part] = m.default;
      });
      this.p.set(part, p);
    }
    return p;
  }
}
export const parts = new Parts();

/** A call is on (call.svelte.ts sets it): the app's frame shows the call's room only then, so nothing of voice loads
 *  at start. */
export const live = $state({ call: false });
