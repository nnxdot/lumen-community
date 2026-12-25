// Round 26 (lane newthread, Sam's 6): where her stars are kept. With an engine that keeps them (feature
// `favourites`), in her settings there, so every device connected to that computer has the same stars, as it has the
// rest of her settings; with one that doesn't (an older engine), on this device only. A star shows at once and is
// taken back if the engine refuses it.
import type { App } from '../state/app.svelte';
import type { Favourites } from '../protocol/types';
import { setSettings } from '../state/settings';
import { tidyStars } from './stars';

const KEY = 'lumen.favourites';
function read(): Favourites | undefined {
  try {
    const v = typeof localStorage !== 'undefined' ? localStorage.getItem(KEY) : null;
    return v ? (tidyStars(JSON.parse(v)) ?? undefined) : undefined;
  } catch {
    return undefined;
  }
}
const here = $state<{ f: Favourites | undefined }>({ f: read() });

const kept = (app: App) => app.has('favourites') && !!app.settings;

export function starsOf(app: App): Favourites | undefined {
  return kept(app) ? app.settings!.favourites : here.f;
}

export async function setStars(app: App, next: Favourites) {
  const f = tidyStars(next);
  if (!f) return;
  if (!kept(app)) {
    here.f = f;
    try {
      localStorage.setItem(KEY, JSON.stringify(f));
    } catch {}
    return;
  }
  const before = app.settings!.favourites;
  app.settings = { ...app.settings!, favourites: f };
  if (!(await setSettings(app, { favourites: f })) && app.settings) app.settings = { ...app.settings, favourites: before };
}
