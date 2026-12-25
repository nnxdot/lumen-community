// Round 17 (lane compose, Sam: how to turn off the line under each reply): whether this device shows what each reply
// used ("2 in · 12 out · 69,232 from cache · $0.02", SpentLine.svelte). On unless turned off, kept in this device's
// storage as the other display settings are (screens/settings/prefs-r9.ts), never sent to the engine. Spending and
// usage pages are not touched by it.
const KEY = 'lumen.spent';

function read(): boolean {
  try {
    return localStorage.getItem(KEY) !== '0';
  } catch {
    return true;
  }
}

export const spentPref = $state({ on: read() });

export function setSpentShown(on: boolean) {
  spentPref.on = on;
  try {
    if (on) localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, '0');
  } catch {
    /* a page with no storage keeps it for this visit only */
  }
}
