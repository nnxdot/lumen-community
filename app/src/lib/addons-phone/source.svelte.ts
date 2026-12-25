// Round 19 (addons-phone): the add-ons this phone or Fold knows. Joined at merge to lane addons-screens' store
// (`addons/screens/live.svelte.ts`, `store.svelte.ts`: `addons.list` read on hello and on every `addons` event, bundles
// once per hash), so a phone keeps one list for its panes, cards, rows and share sheet.
import type { App } from '../state/app.svelte';
import { addons } from '../addons/screens/live.svelte';
import { filesOf as bundleOf, startAddons } from '../addons/screens/store.svelte';
import type { AddonInfo, ManifestPart } from './types';

/** What this device knows of her add-ons (read only; screens' store fills it). */
export const here = {
  get list(): AddonInfo[] {
    return addons.list;
  },
};

/** Starts following the engine's add-ons (once per app; the store's own guard). */
export function watchAddons(app: App) {
  startAddons(app);
}

/** The browser build's checker hooks, only with the MockEngine's add-on scenes (`?addons=…`); never in a real app,
 *  whose page has no such query. */
export function demoOn() {
  try {
    return new URLSearchParams(location.search).has('addons');
  } catch {
    return false;
  }
}

/** An add-on's files, read once per hash. */
export async function filesOf(app: App, a: AddonInfo): Promise<Record<string, string>> {
  try {
    return await bundleOf(app, a);
  } catch {
    return {};
  }
}

/** A file's text (UTF-8 from base64), or null. */
export function textOf(f: Record<string, string>, path: string): string | null {
  const b = f[path];
  if (typeof b !== 'string') return null;
  try {
    const bin = atob(b);
    const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
    return new TextDecoder().decode(bytes);
  } catch {
    return null;
  }
}

/** A part with every field: core's `AddonInfo.parts` carry them; the manifest is read only where one is missing. */
export async function manifestPart(app: App, a: AddonInfo, partId: string): Promise<ManifestPart | null> {
  const p = a.parts.find((x) => x.id === partId);
  if (p && (p.kind !== 'share' || p.prompt !== undefined) && (p.kind !== 'pane' || p.entry !== undefined)) return p;
  const t = textOf(await filesOf(app, a), 'addon.json');
  if (!t) return p ?? null;
  try {
    const m = JSON.parse(t) as { parts?: ManifestPart[] };
    return m.parts?.find((x) => x.id === partId) ?? p ?? null;
  } catch {
    return p ?? null;
  }
}
