// Round 26 (lane pop, Sam's 21: "While dragging from the top don't close the Settings popup"). On a computer a
// dialog's scrim covers the whole window, its top too, where the window's bars are and where the window is dragged
// from (`data-tauri-drag-region`; on Windows and Linux the app's bars are the window's only title bar). A press there
// landed on the scrim, which Bits UI counts as a press outside the dialog, so trying to move the window closed
// Settings (and any dialog). Now a press on a scrim within the bars' 46 px is the window's: it never reaches Bits UI's
// outside-press watch (stopped here, on the window, before the document hears it), and in the app it drags the
// window (a double press maximises it), as the bar under the scrim would. The window's own keys stay above Settings'
// scrim (settings.css) and are kept out of its outside press (SettingsDialog.svelte).
import { inTauri } from '../engine/in-tauri';

/** The height of the window's bars, where it is dragged from. */
export const BAND = 46;

let started = false;

/** Whether a press at (`y`) on `target` is the window's: on a dialog's scrim, within the bars' band, on a computer. */
export function windowPress(target: EventTarget | null, y: number, layout: string | undefined): boolean {
  return y < BAND && layout === undefined && !!(target as Element | null)?.matches?.('.scrim');
}

/** Starts listening (once). */
export function installWindowBand() {
  if (started || typeof window === 'undefined') return;
  started = true;
  const ours = (e: MouseEvent) => e.button === 0 && windowPress(e.target, e.clientY, document.body.dataset.layout);
  window.addEventListener('pointerdown', (e) => ours(e) && e.stopPropagation(), true);
  window.addEventListener(
    'mousedown',
    (e) => {
      if (!ours(e) || !inTauri() || (e.detail !== 1 && e.detail !== 2)) return;
      e.preventDefault();
      void import('@tauri-apps/api/window').then((m) => {
        const w = m.getCurrentWindow();
        return e.detail === 2 ? w.toggleMaximize() : w.startDragging();
      });
    },
    true,
  );
}
