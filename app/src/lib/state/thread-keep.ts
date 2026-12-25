// Round 29 (lane phone, Sam's 141: "going to other pages and going back just shows a blank page for like 10 seconds
// on mobile"). Each visit to a thread made its view anew and drew nothing until the engine had sent the thread again
// (over the relay, a long thread took seconds). The last threads she left are kept here as they were drawn: going
// back shows one at once, and the engine's copy is merged over it when it comes (ThreadView.refresh), asking only for
// its newest entries.
import type { ThreadView } from './thread.svelte';

/** How many threads she left are kept. */
export const KEEP = 4;
/** A kept thread holds at most this many entries (its newest); older ones come again by paging, as on a first open. */
export const KEEP_ENTRIES = 96;
/** First paint and cached refresh ask for a short tail. Older entries load on approach. */
export const THREAD_TAIL = 16;

export class ThreadKeep {
  private views = new Map<string, ThreadView>();

  /** A view she left: kept, newest last, the oldest let go past KEEP. Only one that was drawn whole. */
  put(v: ThreadView) {
    if (!v.loaded || v.error) return;
    this.views.delete(v.id);
    // A tool-heavy reply can hold hundreds of steps. Keep a short working set without
    // walking every step or serializing the thread during a switch.
    let left = 1024 * 1024;
    let n = 0;
    for (let i = v.entries.length - 1; i >= 0 && n < KEEP_ENTRIES; i--) {
      const e = v.entries[i];
      if (e.type !== 'notice') left -= e.text.length * 2;
      if (e.type === 'agent') left -= e.steps.length * 1024;
      if (left < 0 && n >= THREAD_TAIL) break;
      n++;
    }
    v.trim(n);
    this.views.set(v.id, v);
    while (this.views.size > KEEP) this.views.delete(this.views.keys().next().value!);
  }

  /** The view kept for this thread, taken out (it is the one showing now), or undefined. */
  take(id: string): ThreadView | undefined {
    const v = this.views.get(id);
    if (v) this.views.delete(id);
    return v;
  }

  drop(id: string) {
    this.views.delete(id);
  }

  clear() {
    this.views.clear();
  }

  get size() {
    return this.views.size;
  }
}
