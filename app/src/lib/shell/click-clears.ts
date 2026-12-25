// Round 12 (lane r12-shell): a click clears the text selected, as in any app. The app's chrome selects nothing
// (styles/select.css: `user-select: none` on the body, text only in what a person copies), and Chromium, which draws
// the window on Windows (WebView2), leaves a selection alone when the mouse goes down on what cannot be selected. So a
// click on a thread's empty space, the margins, a bar, the list, round the message box or in a pane kept the words
// selected (Sam's report, 2026-11-28: "in half the areas"). The chrome stays unselectable; this puts the click back.
//
// Only a click: a press and release of the main button within a few pixels, with no Shift (which extends). Left alone:
// a press in a field (the web view does its own there) and one on the selected words themselves (a drag of them starts
// there, and the web view collapses them on a click). On text that can be selected the web view has already cleared
// the selection by the release, so this does nothing there. A key that acts on the selection reads it on its press (Remember this,
// the right-click menu), before this runs on the release. Ctrl C copies until something is clicked.
const FIELD = 'input, textarea, select, [contenteditable=true], [contenteditable=""], .xterm';
/** How far a press may move and still be a click. */
const SLOP = 4;

/** Whether a point is on the selected words (not merely in a box that holds them). */
function onSelection(s: Selection, x: number, y: number): boolean {
  for (let i = 0; i < s.rangeCount; i++)
    for (const q of s.getRangeAt(i).getClientRects()) if (x >= q.left && x <= q.right && y >= q.top && y <= q.bottom) return true;
  return false;
}

export function installClickClears(): () => void {
  let at: { x: number; y: number; id: number } | null = null;
  const down = (e: PointerEvent) => {
    at = null;
    if (e.button !== 0 || e.shiftKey || e.pointerType === 'touch') return;
    const s = getSelection();
    if (!s || s.isCollapsed) return;
    const t = e.target instanceof Element ? e.target : null;
    if (!t || t.closest(FIELD) || onSelection(s, e.clientX, e.clientY)) return;
    at = { x: e.clientX, y: e.clientY, id: e.pointerId };
  };
  const up = (e: PointerEvent) => {
    const a = at;
    at = null;
    if (!a || e.pointerId !== a.id || Math.hypot(e.clientX - a.x, e.clientY - a.y) > SLOP) return;
    const s = getSelection();
    if (s && !s.isCollapsed) s.removeAllRanges();
  };
  const cancel = () => (at = null);
  addEventListener('pointerdown', down, true);
  addEventListener('pointerup', up, true);
  addEventListener('pointercancel', cancel, true);
  return () => {
    removeEventListener('pointerdown', down, true);
    removeEventListener('pointerup', up, true);
    removeEventListener('pointercancel', cancel, true);
  };
}
