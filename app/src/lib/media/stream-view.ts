import type { App } from '../state/app.svelte';
import { openViewer } from './view.svelte';
import { nameOf, streamPicture, type Shown } from './files';

export function openStream(app: App, thread: string, path: string, recent: readonly string[], from?: Shown) {
  if (app.guest || !thread || !app.has('reply-files')) return;
  const paths = recent.includes(path) ? recent : [path];
  openViewer(app, paths.map(src => ({
    key: thread + '\n' + src, name: nameOf(src), thread,
    load: signal => {
      const initial = src === path ? from : undefined;
      from = undefined; // Release the preview reference when the viewer takes ownership.
      return streamPicture(app, thread, src, signal, false, initial);
    },
  })), paths.indexOf(path));
}
