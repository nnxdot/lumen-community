// The agent's own Preview tools (PANELS-34, docs/TOOLS.md), answered by her pane: the engine asks a pane that shows
// the thread's Preview, on one of her own devices, for its console or a picture of its page (`preview.ask`); the pane
// answers with what it shows (`preview.answer`). Only while the pane lives; nothing runs while nothing is asked.
import type { App } from '../state/app.svelte';
import type { PreviewAnswer } from '../protocol/types';
import type { PreviewCtl } from '../preview/preview.svelte';

type Ask = { threadId: string; askId: string; what: 'console' | 'screenshot' | 'look' };

/** Answers the engine's asks for this pane's thread; the returned function stops. */
export function answerAsks(app: App, ctl: PreviewCtl): () => void {
  return app.engine.listen((f) => {
    if (f.event !== 'preview.ask') return;
    const a = f.data as Ask;
    if (a.threadId === ctl.id) void answer(app, ctl, a);
  });
}

async function answer(app: App, ctl: PreviewCtl, a: Ask) {
  const p: PreviewAnswer = { askId: a.askId, ...(ctl.shown ? { url: ctl.shown } : {}) };
  if (ctl.state !== 'ok' || !ctl.loaded) {
    p.cannot = 'Preview shows no page now.';
  } else if (a.what === 'console') {
    // The lines since the page last loaded, oldest first.
    let from = ctl.log.length;
    while (from > 0 && ctl.log[from - 1].level !== 'mark') from--;
    p.console = ctl.log.slice(from).slice(-200).map((l) => `[${l.level}] ${l.text}`);
  } else if (a.what === 'screenshot') {
    const r = await ctl.picture();
    if (r.blob) p.png = await base64(r.blob);
    else p.cannot = r.why || 'The page could not be drawn.';
  }
  await app.engine.call('preview.answer', p).catch(() => {});
}

async function base64(b: Blob): Promise<string> {
  const bytes = new Uint8Array(await b.arrayBuffer());
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}
