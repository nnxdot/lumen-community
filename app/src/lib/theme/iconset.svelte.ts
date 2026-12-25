// Round 17: a theme's icon set (icons "set": an approved open-licence Iconify set, theme.rs ICON_SETS). The engine
// fetched it once, cleaned every glyph and checked it covers every icon Lumen draws; the app asks the engine for the
// glyphs (`theme.icons`) and Icon.svelte / MIcon.svelte draw them. Nothing is loaded from the internet. Each glyph is
// looked at again here (shapes only), and one that is not is drawn as the app's own icon.
import type { App } from '../state/app.svelte';
import type { Theme, ThemeGlyph } from '../protocol/types-themes';

export const iconSet = $state<{ on: boolean; key: string; icons: Record<string, ThemeGlyph> | null; credit: string }>({ on: false, key: '', icons: null, credit: '' });

// Drawn only while the page's look says so (a refused theme's set stays kept but unseen): one observer, events only.
if (typeof document !== 'undefined' && typeof MutationObserver !== 'undefined') {
  const root = document.documentElement;
  const read = () => (iconSet.on = root.getAttribute('data-look-icons') === 'set');
  read();
  new MutationObserver(read).observe(root, { attributes: true, attributeFilter: ['data-look-icons'] });
}

const SAFE = /^(?:\s*<(?:\/?(?:path|g|circle|rect|ellipse|line|polyline|polygon|defs|clipPath|mask|use|linearGradient|radialGradient|stop))(?:\s[^<>]*)?\/?>\s*)*$/;
const UNSAFE = /\son[a-z]+\s*=|javascript:|data:|https?:|\/\/|<script|foreignObject/i;
/** A glyph the engine gave, as safe to draw as the engine made it (a second guard). */
export const safeGlyph = (b: string) => b.length <= 8192 && SAFE.test(b) && !UNSAFE.test(b);

/** The glyph for a Lumen icon name while a set is on, or null (no set, not loaded, or a glyph refused here). */
export function setGlyph(name: string): ThemeGlyph | null {
  if (!iconSet.on) return null;
  const g = iconSet.icons?.[name];
  return g && safeGlyph(g.body) ? g : null;
}

let wantedSet = '';

/** The theme's set on hand before it is put on (at most `most` ms; the app's own icons stand in meanwhile). */
export async function loadIconSet(app: App | null, t: Theme, most = 4000): Promise<void> {
  const root = typeof document === 'undefined' ? null : document.documentElement;
  if (t.icons !== 'set' || !t.iconSet) {
    wantedSet = '';
    iconSet.key = '';
    iconSet.icons = null;
    return;
  }
  const key = JSON.stringify(t.iconSet);
  if (key === iconSet.key && iconSet.icons) return void (wantedSet = key);
  // Round 18: another theme's set is never drawn under this one. The set asked for last is the one that lands; one
  // that can't be had, or a theme put on before its set came, shows the app's own icons, never the set before.
  wantedSet = key;
  const drop = () => {
    if (wantedSet !== key) return;
    iconSet.key = '';
    iconSet.icons = null;
  };
  if (!app || !app.has('themes')) return drop();
  const got = app.engine.call('theme.icons', { iconSet: t.iconSet }).then(
    (r) => {
      if (wantedSet !== key) return;
      iconSet.key = key;
      iconSet.icons = r.icons;
      iconSet.credit = r.credit;
    },
    drop,
  );
  await Promise.race([got, new Promise((r) => setTimeout(r, most))]);
  if (wantedSet === key && iconSet.key !== key) {
    iconSet.key = '';
    iconSet.icons = null;
  }
  root?.setAttribute('data-look-set-ready', '');
}
