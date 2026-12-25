// Round 17: a Google Fonts family a theme names ("Nunito"). The engine fetched it once from Google's own font service
// and keeps it; the app asks the engine for its faces (`theme.font`) and adds them to the page from their bytes, so
// nothing is ever loaded from the internet here. Each family is asked once a page; a family that can't be had falls
// back to the theme's stack (Figtree), and the theme still goes on.
import type { App } from '../state/app.svelte';
import type { Theme } from '../protocol/types-themes';
import { SHIPPED } from './compile';

const asked = new Map<string, Promise<void>>();

function bytesOf(b64url: string): Uint8Array<ArrayBuffer> {
  const s = atob(b64url.replace(/-/g, '+').replace(/_/g, '/') + '==='.slice((b64url.length + 3) % 4));
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}

async function load(app: App, family: string) {
  const r = await app.engine.call('theme.font', { family });
  for (const f of r.faces.slice(0, 16)) {
    const face = new FontFace(family, bytesOf(f.data), { weight: f.weight || '400', style: f.style || 'normal', ...(f.unicodeRange ? { unicodeRange: f.unicodeRange } : {}) });
    await face.load();
    document.fonts.add(face);
  }
}

/** The theme's fonts that Lumen does not ship, on the page (or given up on) within `most` ms. */
export async function webFonts(app: App | null, t: Theme, most = 4000): Promise<void> {
  if (!app || typeof FontFace === 'undefined') return;
  const want = [...new Set([t.fonts?.body, t.fonts?.mono, t.fonts?.title])].filter((f): f is string => !!f && !SHIPPED.includes(f));
  if (!want.length || !app.has('themes')) return;
  const all = Promise.all(
    want.map((f) => {
      let p = asked.get(f);
      if (!p) asked.set(f, (p = load(app, f).catch(() => asked.delete(f) as unknown as void)));
      return p;
    }),
  );
  await Promise.race([all, new Promise((r) => setTimeout(r, most))]);
}
