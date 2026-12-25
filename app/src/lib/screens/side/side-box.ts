// Round 26 (lane composer, Sam's 20: "Subagent and Sidechat composers should be the same as the main thread ones"): a
// side chat's, a second opinion's and a helper's message box is the thread's own (screens/Composer.svelte), given the
// side thread's shell and conversation (side.svelte.ts), since a side thread is in no list and is never the thread on
// screen. What it sends goes through the same outbox as the thread's (app.out).
import type * as P from '../../protocol/types';
import type { App } from '../../state/app.svelte';
import type { ThreadView } from '../../state/thread.svelte';

export interface SideBox {
  shell: P.ThreadShell;
  view: ThreadView;
}

/** A side thread's message: its words, the files attached and the models and projects named. */
export async function sideSend(app: App, side: P.ThreadShell, text: string, attachments: string[], mentions: P.Mention[]): Promise<boolean> {
  const id = side.id;
  if (!text) return false;
  try {
    await app.out('thread.send', { id, text, ...(attachments.length ? { attachments } : {}), ...(mentions.length ? { mentions } : {}) }, id, text);
    return true;
  } catch (e) {
    app.fail(e);
    return false;
  }
}
