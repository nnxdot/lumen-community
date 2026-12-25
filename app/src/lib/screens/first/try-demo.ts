// The first open's Try the Demo agent: a thread with the Demo agent, in a folder of its own, to look around. Loaded
// with the first open, never in the first page.
import type { App } from '../../state/app.svelte';
import { WF } from '../../words-first';

// Round 26 (lane composer, Sam's 54): one press starts one demo thread, however fast it is pressed.
let starting = false;
export async function tryDemo(app: App) {
  if (starting) return;
  starting = true;
  try {
    const r = await app.engine.threadCreate({ agentId: 'fake', access: 'acceptEdits', text: WF.demoTryText });
    app.settingsTab = null;
    if (app.phone) {
      app.pstack = [];
      app.pushPage(r.threadId, 'thread');
    } else app.select(r.threadId, 'thread');
  } catch (e) {
    app.fail(e);
  } finally {
    starting = false;
  }
}
