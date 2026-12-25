// Lumen's own right-click menu (POLISH.md 64): what opens it. Only this is in the first script; the menu, what it
// offers and its dialogs load when it first opens (ContextHost.svelte, items.ts), and a finger's long press loads at
// the start on a device with a touch screen only (press.ts).
// A place a menu opens from carries `data-cx`: `t:<thread>`, `m:<entry>`, `p:<project>`, `h:<machine>`, `f:<path>`.
// It opens on a right-click at the pointer and on the Menu key and Shift F10 at the focused item. A text field and
// the terminal keep the web view's own menu; anywhere without `data-cx` nothing opens (guard.ts keeps the web view's
// away).
import { CtxMenu } from '../state/lazy.svelte';

export type Opening = { cx: string; el: HTMLElement; target: Element; x: number; y: number; touch: boolean; key: boolean; sel: string; back: HTMLElement | null };
// sheet: a finger's menu (a sheet on a touch screen) is open, so Android's Back closes it first (round 7); `close`
// is the host's way to close it.
export const ctx = $state<{ at: Opening | null; sheet: boolean }>({ at: null, sheet: false });
export const ctxSheet: { close: (() => void) | null } = { close: null };

/** The place under `t` that has a menu, if any: never in a field or the terminal, never inside a menu or a dialog. */
export function placeOf(t: unknown) {
  return t instanceof Element && !t.closest('input, textarea, select, [contenteditable], .xterm, [role=menu], [role=dialog], [role=alertdialog]') ? t.closest<HTMLElement>('[data-cx]') : null;
}
export function open(target: Element, el: HTMLElement, x: number, y: number, touch = false, key = false) {
  const s = getSelection();
  const a = document.activeElement;
  ctx.at = { cx: el.dataset.cx!, el, target, x, y, touch, key, sel: s && !s.isCollapsed && el.contains(s.anchorNode) ? s.toString().trim() : '', back: a instanceof HTMLElement && a !== document.body ? a : null };
  void CtxMenu.get();
}

export function installContext() {
  // Only suppress the duplicate event after a real Menu key, even during startup.
  let keyAt = -Infinity;
  const onMenu = (e: MouseEvent) => {
    const el = placeOf(e.target);
    // A finger's is press.ts's (which runs first); the event a key also raises, the menu it opened already has.
    if (e.defaultPrevented || !el || (e as PointerEvent).pointerType === 'touch') return;
    e.preventDefault();
    if (performance.now() - keyAt > 400) open(e.target as Element, el, e.clientX, e.clientY);
  };
  const onKey = (e: KeyboardEvent) => {
    const t = document.activeElement;
    const el = placeOf(t);
    if (e.defaultPrevented || !el || !(e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10'))) return;
    e.preventDefault();
    keyAt = performance.now();
    const r = el.getBoundingClientRect();
    open(t!, el, r.left + 16, r.top + Math.min(r.height, 36), false, true);
  };
  let off = () => {};
  if (navigator.maxTouchPoints > 0) void import('./press').then((m) => (off = m.installPress()));
  // Before the guard's (the window's bubble phase), which then sees a menu of Lumen's own as taken.
  document.addEventListener('contextmenu', onMenu);
  document.addEventListener('keydown', onKey);
  return () => {
    off();
    document.removeEventListener('contextmenu', onMenu);
    document.removeEventListener('keydown', onKey);
  };
}
