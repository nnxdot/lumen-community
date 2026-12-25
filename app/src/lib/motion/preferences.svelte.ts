// Per-device overrides. System reduced motion and Effects off always take precedence.
import { effects } from '../effects.svelte';

function saved(key: string, fallback: boolean) {
  try { return (localStorage.getItem('lumen.motion.' + key) ?? (fallback ? '1' : '0')) === '1'; }
  catch { return fallback; }
}
export const motionPrefs = $state({
  stream: saved('stream', true),
});
export function toggleMotion(key: keyof typeof motionPrefs) {
  motionPrefs[key] = !motionPrefs[key];
  try { localStorage.setItem('lumen.motion.' + key, motionPrefs[key] ? '1' : '0'); } catch { /* session only */ }
}

// Ignore initial paint and reused rows. Renaming should never shift another row or change the scroll anchor.
export function titleChange(node: HTMLElement, initial: [string, string | undefined]) {
  let [id, title] = initial;
  let active: Animation | undefined;
  return {
    update([nextId, next]: [string, string | undefined]) {
      if (nextId === id && next === title) return;
      active?.cancel();
      if (id === nextId && next && effects.moves && !document.hidden && node.animate) {
        active = node.animate([{ opacity: .35, transform: 'translateY(2px)' }, { opacity: 1, transform: 'none' }], { duration: 230, easing: 'ease-out' });
      }
      id = nextId;
      title = next;
    },
    destroy() { active?.cancel(); },
  };
}
