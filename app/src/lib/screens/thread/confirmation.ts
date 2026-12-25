import type { App } from '../../state/app.svelte';

// Check the result itself after the virtual list has laid it out. A mounted thread
// can be scrolled back, behind a dialog, or covered by a mobile keyboard.
export function resultVisible(row: HTMLElement) {
  const r = row.getBoundingClientRect();
  const x = (r.left + r.right) / 2;
  const y = (r.top + r.bottom) / 2;
  if (!r.width || !r.height || x < 0 || y < 0 || x >= innerWidth || y >= innerHeight) return false;
  const hit = document.elementFromPoint(x, y);
  return !!hit && row.contains(hit);
}

export function confirmResult(app: App, thread: string, result: string, text: string) {
  if (typeof document === 'undefined' || typeof requestAnimationFrame === 'undefined') {
    if (result === 'merge' || (app.layout === 'computer' && app.chat !== thread)) app.say(text);
    return;
  }
  const before = app.toast;
  requestAnimationFrame(() => requestAnimationFrame(() => {
    // A newer message, especially a failure or Undo, takes precedence.
    if (app.toast !== before || before?.undo || before?.note) return;
    for (const row of document.querySelectorAll<HTMLElement>('[data-confirmation]')) {
      if (row.dataset.thread === thread && row.dataset.confirmation === result && resultVisible(row)) return;
    }
    app.say(text);
  }));
}
