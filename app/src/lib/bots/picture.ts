// A bot's picture (an attachment the person picked) as a data: URL (the app's pages allow images from data: only),
// read from the engine in pieces once. At most 2 MB.
import type { App } from '../state/app.svelte';

const urls = new Map<string, Promise<string | null>>();

export function pictureOf(app: App, id: string): Promise<string | null> {
  let p = urls.get(id);
  if (!p) {
    p = (async () => {
      try {
        let bin = '';
        for (;;) {
          const r = await app.engine.call('attachment.read', { id, from: bin.length, limit: 256 * 1024 });
          if (r.total > 2 * 1024 * 1024) return null;
          if (!r.data) break;
          bin += atob(r.data);
          if (bin.length >= r.total) break;
        }
        const mime = bin.startsWith('\x89PNG') ? 'image/png' : bin.startsWith('GIF') ? 'image/gif' : bin.slice(8, 12) === 'WEBP' ? 'image/webp' : 'image/jpeg';
        return `data:${mime};base64,${btoa(bin)}`;
      } catch {
        return null;
      }
    })();
    urls.set(id, p);
  }
  return p;
}
