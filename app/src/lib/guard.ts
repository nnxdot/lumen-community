// What the web view does of its own (the owner's fault 6, 2026-11-24: right-clicking Lumen's mark offered "Save image
// as" and a row offered Back, Refresh, Save as and Print). Until Lumen has a menu of its own:
// - the web view's menu opens only in a text field (cut, copy, paste), over text selected in what a person copies (a
//   message, code, a diff: copy), in the terminal, and on a phone when a finger holds text (it selects it there);
// - no picture or icon drags out of the window;
// - in the app's release build the web view's reload, print, find, save, back and inspector keys do nothing. In a
//   browser and in a debug build (served by Vite) they stay the browser's.
// All three are the page's own: WebView2 (Windows), WKWebView (macOS, iOS) and WebKitGTK (Linux) each leave a
// contextmenu, a dragstart or a keydown the page cancels alone, so no web view setting is needed.

/** Whether a person could select the text of `el`: the first user-select up its ancestors that is not auto decides
 *  (select.css says which). */
export function selectableAt(el: Element | null): boolean {
  for (let n = el; n; n = n.parentElement) {
    const s = getComputedStyle(n) as CSSStyleDeclaration & { webkitUserSelect?: string };
    const v = s.userSelect || s.webkitUserSelect;
    if (v === 'none') return false;
    if (v && v !== 'auto') return true;
  }
  return true;
}

const FIELD = 'input, textarea, select, [contenteditable=true], [contenteditable=""]';
const PICTURE = 'img, svg, canvas, picture, video';

/** Whether the web view's own menu may open for a right-click (or a held finger) on `target`. */
export function menuAllowed(target: Element | null, sel: Selection | null, touch: boolean): boolean {
  if (!target) return false;
  if (target.closest(FIELD)) return true;
  if (target.closest('.xterm')) return true;
  if (target.closest(PICTURE)) return false;
  if (!selectableAt(target)) return false;
  // A finger held on a message's text selects it (Android and iOS raise their own copy bar).
  if (touch) return true;
  return !!sel && !sel.isCollapsed && sel.toString().trim() !== '' && sel.containsNode(target, true);
}

type KeyLike = Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'metaKey' | 'shiftKey' | 'altKey'>;
/** A web view's own key: reload, print, find, save, view source, the inspector, back and forward. */
export function browserKey(e: KeyLike, mac: boolean): boolean {
  const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
  const mod = mac ? e.metaKey : e.ctrlKey;
  if (k === 'F5' || k === 'F12' || k === 'F3' || k === 'F7' || k === 'BrowserBack' || k === 'BrowserForward' || k === 'BrowserRefresh' || k === 'BrowserSearch') return true;
  if (e.altKey && !mod && (k === 'ArrowLeft' || k === 'ArrowRight')) return true;
  if (mac && e.metaKey && (k === '[' || k === ']')) return true;
  // (Not O: Ctrl O is the app's own Open, and a key cancelled here is one the app's keys leave alone.)
  if (mod && !e.altKey && ['r', 'p', 'f', 'g', 's', 'u', 'n', 'j'].includes(k)) return true;
  // The inspector and its console: Ctrl Shift I, J, C (⌥⌘I, J, C on a Mac).
  if (mod && (mac ? e.altKey : e.shiftKey) && ['i', 'j', 'c'].includes(k)) return true;
  if (mac && e.metaKey && e.altKey && k === 'u') return true;
  return false;
}

/** The app's release build: inside the Tauri shell, from the built files (a debug build runs on Vite's server). */
export const inReleaseApp = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window && !import.meta.env.DEV;

export function installGuard(): () => void {
  let touch = false;
  const onPointer = (e: PointerEvent) => (touch = e.pointerType === 'touch');
  // After the app's own handlers (the bubble phase on the window): a menu of Lumen's own, as the send key's, opens
  // first and cancels the event itself; one it left is then judged here.
  const onMenu = (e: MouseEvent) => {
    if (e.defaultPrevented) return;
    const t = e.target instanceof Element ? e.target : (e.target as Node | null)?.parentElement ?? null;
    const isTouch = touch || (e as PointerEvent).pointerType === 'touch';
    if (!menuAllowed(t, getSelection(), isTouch)) e.preventDefault();
  };
  const onDrag = (e: DragEvent) => {
    const t = e.target;
    // Selected text may be dragged; a picture, an icon, a key, a row or a link may not.
    if (t instanceof Element && (t.closest(PICTURE) || t.closest('.k, a, [draggable=true]') || !selectableAt(t))) e.preventDefault();
  };
  const release = inReleaseApp();
  const mac = typeof navigator !== 'undefined' && /mac|iphone|ipad/i.test(navigator.platform || navigator.userAgent);
  const onKey = (e: KeyboardEvent) => {
    if (release && browserKey(e, mac)) e.preventDefault();
  };
  addEventListener('pointerdown', onPointer, true);
  addEventListener('contextmenu', onMenu);
  addEventListener('dragstart', onDrag, true);
  // The capture phase on the window comes before the app's own keys, which still see the key (the app's Ctrl F, if it
  // ever has one, acts; the web view's does not).
  addEventListener('keydown', onKey, true);
  return () => {
    removeEventListener('pointerdown', onPointer, true);
    removeEventListener('contextmenu', onMenu);
    removeEventListener('dragstart', onDrag, true);
    removeEventListener('keydown', onKey, true);
  };
}
