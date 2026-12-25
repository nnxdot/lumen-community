// Round 13 (Sam's 17): a pane of Side by Side whose App has not had its thread from the engine after PANE_WAIT says so,
// in place of an empty "Untitled thread" with "Message The agent" that looks like a thread. Should the thread come
// later, the pane shows it. Its one timer runs only while the pane waits.
import type { App } from '../../state/app.svelte';

export const PANE_WAIT = 10_000;

export function paneLate(col: App, id: string) {
  let late = $state(false);
  const ready = () => !!col.info && col.detail?.id === id && col.detail.loaded;
  $effect(() => {
    if (ready()) return void (late = false);
    const t = setTimeout(() => (late = true), PANE_WAIT);
    return () => clearTimeout(t);
  });
  return {
    get now() {
      return late && !ready();
    },
  };
}
