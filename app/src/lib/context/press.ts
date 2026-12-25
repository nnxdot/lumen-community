// Lumen's own menu by a finger (POLISH.md 64): held still for 500 ms on a row, a project or a link, it opens as a
// small sheet. Moving 8 px first is a swipe or a scroll, and nothing opens; a scroll ends the wait. A finger held on
// a message's text selects it, the system's way (guard.ts lets the web view do that). Loaded at the start only on a
// device with a touch screen (open.svelte.ts).
import { open, placeOf } from './open.svelte';

// Round 18 (lane thread; Sam: a tap on a message brought out its keys): a message held opens its menu, as a row does,
// a little sooner than the system's own long press (which would select a word) and with the message's words held
// unselectable until the finger lifts; a short tap does nothing. Its words are the system's to select once Select
// text was chosen from that menu (select.ts) or while words in it are selected (a finger moving the handles).
const isMsg = (el: HTMLElement) => el.dataset.cx!.startsWith('m:');
const heldText = (t: Element, el: HTMLElement) => {
  if (!isMsg(el) || t.closest('a[href], [data-pic]')) return false;
  if (el.dataset.selecting) return true;
  const s = getSelection();
  return !!s && !s.isCollapsed && !!s.anchorNode && el.contains(s.anchorNode);
};
const MSG_MS = 380;

export function installPress() {
  let press: { id: number; x: number; y: number; t: Element; el: HTMLElement; timer: ReturnType<typeof setTimeout> } | null = null;
  let held = -1e9;
  /** The message a finger holds: its words can't be selected until the finger lifts. */
  let hold: HTMLElement | null = null;
  const letGo = () => {
    const h = hold;
    hold = null;
    if (h) setTimeout(() => h.classList.remove('cx-held'), 0);
  };
  const drop = () => {
    if (press) clearTimeout(press.timer);
    press = null;
  };
  // After a long press opens the menu, the finger's lifting must neither press the row nor what lies under it.
  const swallow = (e: Event) => {
    removeEventListener('click', swallow, true);
    if (performance.now() - held < 1500) {
      e.preventDefault();
      e.stopPropagation();
    }
  };
  const fire = () => {
    const p = press;
    drop();
    if (!p || !p.el.isConnected) return;
    held = performance.now();
    addEventListener('click', swallow, true);
    if (isMsg(p.el)) {
      hold = p.el;
      hold.classList.add('cx-held');
      const s = getSelection();
      if (s && !s.isCollapsed && s.anchorNode && p.el.contains(s.anchorNode)) s.removeAllRanges();
    }
    // A row's swipe that has not yet begun lets go of the finger.
    p.t.dispatchEvent(new PointerEvent('pointercancel', { pointerId: p.id, bubbles: true, pointerType: 'touch' }));
    try {
      navigator.vibrate?.(8);
    } catch {
      /* no vibration */
    }
    open(p.t, p.el, p.x, p.y, true);
  };
  const onDown = (e: PointerEvent) => {
    drop();
    const el = placeOf(e.target);
    if (e.pointerType === 'mouse' || !e.isPrimary || !el || heldText(e.target as Element, el)) return;
    press = { id: e.pointerId, x: e.clientX, y: e.clientY, t: e.target as Element, el, timer: setTimeout(fire, isMsg(el) ? MSG_MS : 500) };
  };
  const onMove = (e: PointerEvent) => {
    if (press && e.pointerId === press.id && Math.hypot(e.clientX - press.x, e.clientY - press.y) > 8) drop();
  };
  const onEnd = (e: PointerEvent) => {
    if (press && e.pointerId === press.id) drop();
    if (e.isTrusted) letGo();
  };
  // The system's own long press (Android raises a contextmenu): ours opens then, once.
  const onMenu = (e: MouseEvent) => {
    const pt = (e as PointerEvent).pointerType;
    if (pt !== 'touch' && pt !== 'pen') return;
    const el = placeOf(e.target);
    if (!el || heldText(e.target as Element, el)) return;
    e.preventDefault();
    if (press) fire();
    // The system's long press may have picked a word before it asked: the menu is open, so the word is let go.
    const s = getSelection();
    if (isMsg(el) && performance.now() - held < 1500 && s && !s.isCollapsed && s.anchorNode && el.contains(s.anchorNode)) s.removeAllRanges();
  };
  const opts = { capture: true, passive: true };
  addEventListener('pointerdown', onDown, opts);
  addEventListener('pointermove', onMove, opts);
  addEventListener('pointerup', onEnd, opts);
  addEventListener('pointercancel', onEnd, opts);
  addEventListener('scroll', drop, opts);
  addEventListener('contextmenu', onMenu, true);
  return () => {
    drop();
    letGo();
    removeEventListener('pointerdown', onDown, opts);
    removeEventListener('pointermove', onMove, opts);
    removeEventListener('pointerup', onEnd, opts);
    removeEventListener('pointercancel', onEnd, opts);
    removeEventListener('scroll', drop, opts);
    removeEventListener('contextmenu', onMenu, true);
  };
}
