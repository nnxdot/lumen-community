// The picture viewer's state (THREAD-13): which pictures it holds and which one shows. Opened from a reply's picture
// and from a message's attached pictures; the viewer itself (Viewer.svelte, with its stylesheet) loads the first time
// one opens and is put on the page once, outside any thread, so a conversation that scrolls or redraws under it
// never closes it.
import { mount } from 'svelte';
import type { App } from '../state/app.svelte';
import type { Shown } from './files';
import mediaCss from './media.css?url';

export type Source = {
  key: string;
  name: string;
  /** Aborted when the viewer switches pictures or closes. */
  load: (signal: AbortSignal) => Promise<Shown>;
  /** The thread it belongs to: where Attach to message puts it, and whose computer Open in its app means. */
  thread?: string;
  size?: number;
};

export const viewer = $state<{ list: Source[]; at: number; app: App | null; markup: boolean }>({ list: [], at: 0, app: null, markup: false });

let placed: Promise<void> | null = null;
/** The apps that close the viewer when they go (round 18, fixa): it is on the page's body, so a picture left open
 *  would stay over the Connect screen, or over the app started again in its place. */
const watched = new WeakSet<App>();
export function openViewer(app: App, list: Source[], at = 0, markup = false) {
  if (!list.length) return;
  if (!watched.has(app)) {
    watched.add(app);
    app.whenGone(() => viewer.app === app && (closeViewer(), (viewer.app = null)));
  }
  viewer.app = app;
  viewer.list = list;
  viewer.at = Math.max(0, Math.min(at, list.length - 1));
  viewer.markup = markup;
  placed ??= Promise.all([import('./Viewer.svelte'), sheet()]).then(([m]) => {
    mount(m.default, { target: document.body });
  });
}
export function closeViewer() {
  viewer.list = [];
  viewer.markup = false;
}

let css: Promise<void> | null = null;
/** media.css, added once; what draws with it waits for it, so nothing shows unstyled. */
export function sheet() {
  css ??= new Promise<void>((ok) => {
    const l = document.createElement('link');
    l.rel = 'stylesheet';
    l.href = mediaCss;
    l.onload = l.onerror = () => ok();
    document.head.append(l);
  });
  return css;
}
