// Round 18 (lane makeit): each Google Fonts family in the font menu drawn in its own face. The engine fetches its
// preview (webfonts.rs, `theme.font` with `preview`: lane agyuse, only the glyphs of the family's name in its regular
// face, a few KB, kept in a small capped cache apart from the real fonts; the app never loads from the internet) as
// its row comes near view, three at a time; the row stays in the app's own face until its face is on the page. Only the
// regular faces are added, under a name of their own ("Lumen preview <family>"), so a preview never stands in for the
// whole family a theme later asks for (theme/webfonts.ts adds that, every weight, under the family's own name).
import { SvelteSet } from 'svelte/reactivity';
import type { App } from '../state/app.svelte';
import { SHIPPED, fontStack } from '../theme/compile';

/** The families whose preview face is on the page. */
export const faceReady = new SvelteSet<string>();
const tried = new Set<string>();
const queue: string[] = [];
let running = 0;
const AT_ONCE = 3;

const alias = (f: string) => `Lumen preview ${f}`;
const okName = (f: string) => /^[A-Za-z][A-Za-z0-9 ]{0,39}$/.test(f);

/** The CSS font-family a row of the font menu is drawn in: a shipped font's own stack, a Google family's preview face
 *  once it is here, otherwise the app's own face. */
export function rowFace(family: string): string | null {
  if (SHIPPED.includes(family)) return fontStack(family);
  return faceReady.has(family) ? `'${alias(family)}', var(--font-body)` : null;
}

function bytesOf(b64url: string): Uint8Array<ArrayBuffer> {
  const s = atob(b64url.replace(/-/g, '+').replace(/_/g, '/') + '==='.slice((b64url.length + 3) % 4));
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}

/** "400", "300 900" or "" all hold the regular weight. */
const holds400 = (w: string) => {
  const n = w.trim().split(/\s+/).map(Number);
  if (!w.trim()) return true;
  return n.length === 2 ? n[0] <= 400 && 400 <= n[1] : n[0] === 400;
};

async function one(app: App, family: string) {
  const r = await app.engine.call('theme.font', { family, preview: true });
  const faces = r.faces.filter((f) => (f.style || 'normal') === 'normal' && holds400(f.weight || '')).slice(0, 3);
  if (!faces.length) return;
  for (const f of faces) {
    const face = new FontFace(alias(family), bytesOf(f.data), { weight: '400', style: 'normal', ...(f.unicodeRange ? { unicodeRange: f.unicodeRange } : {}) });
    await face.load();
    document.fonts.add(face);
  }
  faceReady.add(family);
}

function pump(app: App) {
  while (running < AT_ONCE && queue.length) {
    const f = queue.shift()!;
    running++;
    void one(app, f)
      .catch(() => {})
      .finally(() => {
        running--;
        pump(app);
      });
  }
}

/** Ask for a family's preview face (once a page; one that can't be had keeps the app's face). */
export function wantFace(app: App | null, family: string) {
  if (!app || typeof FontFace === 'undefined' || SHIPPED.includes(family) || !okName(family) || tried.has(family)) return;
  if (!app.has('themes')) return;
  tried.add(family);
  queue.push(family);
  pump(app);
}

/** A row asks for its face when it comes within a screen's reach of view; the observer is gone with the list. */
export function nearView(root: HTMLElement | null, ask: (family: string) => void): IntersectionObserver | null {
  if (typeof IntersectionObserver === 'undefined') return null;
  const io = new IntersectionObserver(
    (es) => {
      for (const e of es) {
        if (!e.isIntersecting) continue;
        const f = (e.target as HTMLElement).dataset.fam;
        if (f) ask(f);
        io.unobserve(e.target);
      }
    },
    { root, rootMargin: '160px 0px' },
  );
  return io;
}
