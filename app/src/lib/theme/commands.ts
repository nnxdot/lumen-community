// THEMES.md: the light and dark looks as commands (the command menu's "Dark look" / "Light look", and Back to Next's
// look when another theme is shown), and the computer's key for them: ⌘ Shift L on a Mac, Ctrl Shift L elsewhere.
import type { App } from '../state/app.svelte';
import { chooseTheme, darkFor, themeNow } from '../theme';
import { knownShell } from '../shell/index';
import { lookNow } from './look';
import { WT } from './words';

/** Flips the look between light and dark (from Match the system, to the opposite of what shows now). */
export function flipLook() {
  return chooseTheme(darkFor(themeNow()) ? 'light' : 'dark', knownShell ?? undefined);
}

export function lookCommands(app: App) {
  const dark = darkFor(themeNow());
  const mod = app.os === 'mac' ? '⌘' : 'Ctrl';
  const out: { group: string; label: string; icon: string; key?: string; run: () => unknown }[] = [
    { group: WT.theme, label: dark ? WT.lightLook : WT.darkLook, icon: dark ? 'sun' : 'moon', ...(app.layout === 'computer' ? { key: WT.keyHint(mod) } : {}), run: flipLook },
  ];
  if (lookNow().id !== 'lumen') out.push({ group: WT.theme, label: WT.reset, icon: 'rotate-ccw', run: () => import('./looks.svelte').then((m) => m.looks.reset()) });
  return out;
}

/** The computer's key. Returns the stop. */
export function installLookKeys(app: App) {
  const onKey = (e: KeyboardEvent) => {
    if (app.layout !== 'computer' || e.altKey || !e.shiftKey || e.code !== 'KeyL') return;
    if (!(app.os === 'mac' ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey)) return;
    e.preventDefault();
    void flipLook();
  };
  window.addEventListener('keydown', onKey);
  return () => window.removeEventListener('keydown', onKey);
}
