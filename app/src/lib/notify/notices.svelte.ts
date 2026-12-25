// The UI's part of notifications (docs/NOTIFY.md): it tells the shell which thread is on screen, so no notice is
// shown for it, and opens the thread a tapped notice names. The shell words and shows the notices themselves.
import type { App } from '../state/app.svelte';
import type { OpenMore, Shell } from '../shell/types';

/** The thread the person is looking at, or null. */
export function onScreen(app: App): string | null {
  if (app.settingsTab) return null;
  if (app.phone) return app.pstack.at(-1)?.id ?? null;
  if (app.newOpen || app.view === 'devices') return null;
  return app.sel;
}

/** A tapped notice: its thread, or the Inbox. Round 24 (Sam, item 6): a request, a plan, a question or a failure opens
 *  as the full thread with what it asks at the end of the conversation and its keys there (phone/PPage.svelte), never
 *  a page of its own; a ready thread as this device chose (the thread by default). Round 9: or the place a link or
 *  another notice opened (places.ts). */
export function openFromNotice(app: App, threadId: string | null, more?: OpenMore) {
  // A place is loaded when first asked for (the first script carries none of it).
  if (more) return void import('./places').then((m) => opened(app, threadId, more, m.openPlace));
  opened(app, threadId);
}

function opened(app: App, threadId: string | null, more?: OpenMore, place?: (app: App, t: string | null, more: OpenMore) => boolean) {
  app.menu = false;
  app.sheet = null;
  // Whatever was on screen (Settings too) gives way to what the notice is about.
  app.settingsTab = null;
  if (more && place?.(app, threadId, more)) return;
  if (threadId && app.shells.has(threadId)) {
    if (app.phone) {
      app.pstack = [];
      app.pushPage(threadId, 'item');
    } else app.select(threadId, 'item');
    return;
  }
  if (app.phone) app.pstack = [];
  app.setNav('inbox');
}

export function installNotices(app: App, shell: Shell): () => void {
  const offOpen = shell.onOpen((t, more) => openFromNotice(app, t, more));
  let last: string | null | undefined;
  const stop = $effect.root(() => {
    $effect(() => {
      const t = onScreen(app);
      if (t === last) return;
      last = t;
      shell.viewing(t);
    });
  });
  return () => {
    offOpen();
    stop();
  };
}
