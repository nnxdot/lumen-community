// What round 9's Settings shows over the app, wherever it was asked from (About, the command menu, the start):
// What's New (SHELL-42) and Snake (SHELL-44). Drawn by R9Host.svelte, which start-r9.svelte.ts mounts once.
import { WHATS_NEW_EDITION } from './words-r9';

export const r9 = $state({ whatsNew: false, snake: false, licences: false });

const SEEN = 'lumen.whatsNew';
/** The edition of What's New this device has seen (0: none). */
export function whatsNewSeen(): number {
  try {
    return Number(localStorage.getItem(SEEN) ?? 0) || 0;
  } catch {
    return WHATS_NEW_EDITION;
  }
}
export function markWhatsNewSeen() {
  try {
    localStorage.setItem(SEEN, String(WHATS_NEW_EDITION));
  } catch {
    /* no storage: it may show once more */
  }
}
