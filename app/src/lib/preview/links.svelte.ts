// PANELS-23 and SHELL-38: a link in a thread's messages. With Open links in Lumen on (a setting of this device, on
// unless turned off), a link to a page on the agent's computer (http on localhost, 127.x.y.z, [::1] or 0.0.0.0, with a
// port) opens in that thread's Preview, beside the thread on a computer and as its page on a phone and the Fold. Its
// address is the person's choice, judged by the engine as an address typed in the bar is (`preview.set`); one it
// refuses is not taken and says why. Every other link opens in the browser, as before. Nothing here widens what the
// Preview shows: the judge is the engine's, and only its loopback rule is copied here to pick the links it would read.
// In the first script, small: the setting, the click, and the rule.
import type { App } from '../state/app.svelte';
import { openPreview } from './open.svelte';

const KEY = 'lumen-next.links';
function read(): boolean {
  try {
    return localStorage.getItem(KEY) !== 'browser';
  } catch {
    return true;
  }
}
export const links = $state({ inLumen: read() });
export function setLinksInLumen(on: boolean) {
  links.inLumen = on;
  try {
    localStorage.setItem(KEY, on ? 'lumen' : 'browser');
  } catch {
    /* kept for this session only */
  }
}

/** A page on the thread's own computer, as the engine's judge reads an address before it asks who serves it. */
export function isLocalPage(href: string): boolean {
  return /^http:\/\/(localhost|127\.\d{1,3}\.\d{1,3}\.\d{1,3}|\[::1\]|0\.0\.0\.0):\d{1,5}(?:[/?#]|$)/i.test(href);
}

/** Listens for a plain click on a link in a message; returns what undoes it. Runs before the shell's own (which
 *  sends links to the browser), at the window, and stops the click there when the Preview takes it. */
export function installLinks(app: App): () => void {
  const click = (e: MouseEvent) => {
    if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    if (!links.inLumen || !app.has('preview')) return;
    const a = (e.target as Element | null)?.closest?.('a[href]') as HTMLAnchorElement | null;
    // Round 16: a link inside the page (a path a reply names, `#…`) is never a page on the agent's computer.
    if (!a || a.getAttribute('href')?.startsWith('#') || !a.closest('[data-cx^="m:"]') || !isLocalPage(a.href)) return;
    // Round 28 (item 108): a link in a column of Side by Side is that column's thread's page.
    const id = a.closest('[data-col]')?.getAttribute('data-col') ?? app.detail?.id;
    if (!id) return;
    e.preventDefault();
    e.stopPropagation();
    void show(app, id, a.href);
  };
  window.addEventListener('click', click, true);
  return () => window.removeEventListener('click', click, true);
}

async function show(app: App, id: string, href: string) {
  try {
    await app.engine.call('preview.set', { threadId: id, url: href });
  } catch (e) {
    app.warn((e as Error)?.message || String(e));
    return;
  }
  openPreview(app, id);
}
