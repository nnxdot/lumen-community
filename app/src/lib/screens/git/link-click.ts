// PANELS-22, round 16 (lane ghlinks), in the first script: a click on a path a reply names (its own, path-open.ts), and
// a plain click (or Enter) on a link to GitHub anywhere Lumen
// draws one (a message, a step's output, a card, a GitHub page's own words) opens it in Lumen under Settings → General,
// GitHub links open: In Lumen (gh-links.svelte.ts says where). ⌘-click on a Mac, Ctrl-click elsewhere (or any key held)
// leaves it to the browser, as the link's menu's Open in browser does. Any other link is not touched.
import type { App } from '../../state/app.svelte';
import { ghInLumen, openGh } from './gh-links.svelte';

export function installGitLinks(app: App): () => void {
  const at = (e: Event) => {
    const a = (e.target as Element | null)?.closest?.('a[href]') as HTMLAnchorElement | null;
    const g = a ? ghInLumen(app, a.href) : null;
    return a && g ? { a, g } : null;
  };
  const click = (e: MouseEvent) => {
    // Round 16: a path a reply names (Markdown.svelte draws it only once the engine says it is there). Never left to
    // the page or the browser: what a click does is the path's own (screens/files/path-open.ts).
    const pa = (e.target as Element | null)?.closest?.('a[data-path]') as HTMLAnchorElement | null;
    if (pa) {
      const taken = e.defaultPrevented;
      e.preventDefault();
      e.stopPropagation();
      if (!taken && e.button === 0) void import('../files/path-open').then((m) => m.openPathLink(app, pa));
      return;
    }
    if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    const x = at(e);
    // Round 17: a README's link to one of its own headings is the page's own (RepoPage.svelte scrolls to it).
    if (!x || (x.a.hash && x.a.closest('.greadme'))) return;
    e.preventDefault();
    e.stopPropagation();
    openGh(app, x.g, x.a);
  };
  window.addEventListener('click', click, true);
  return () => {
    window.removeEventListener('click', click, true);
  };
}
