import type { Os } from '../platform';

// Keep unmodified letters for menu typeahead. On macOS Option can change the
// resulting character, so identify that chord by the physical letter key.
export function menuChord(e: Pick<KeyboardEvent, 'code' | 'key' | 'altKey' | 'ctrlKey' | 'metaKey' | 'shiftKey' | 'repeat' | 'isComposing'>, os: Os) {
  if (e.repeat || e.isComposing || e.shiftKey) return;
  if (e.altKey && !e.ctrlKey && !e.metaKey) {
    const letter = os === 'mac' && e.code.startsWith('Key') ? e.code.slice(3) : e.key.toUpperCase();
    if (/^[RHSE]$/.test(letter)) return 'Alt+' + letter;
  }
  if (!e.altKey && e.key.toLowerCase() === 'c' && (os === 'mac' ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey)) {
    return os === 'mac' ? 'Meta+C' : 'Control+C';
  }
}

// Keep in sync with links.rs id_ok. A thread link grants no access.
export function threadLink(id: string) {
  return /^[A-Za-z0-9_-]{1,64}$/.test(id) ? 'lumen-community://thread/' + id : undefined;
}
