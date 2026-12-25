// What a thread's composer says while its computer can't be reached (polish10-computer p4). Round 9, lane offline
// (REMOTE.md "The outbox"): Send stays on, and what is sent waits and goes when the computer is back, so nothing is
// said under the box any more; the line under each waiting message says it (offline/Waiting.svelte). Kept as the
// composer's `off` for the places that pass it.
import type { App } from '../state/app.svelte';

export function farSend(_app: App, _id: string | undefined): string {
  return '';
}
