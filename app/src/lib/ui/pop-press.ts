// Round 26 (lane pop, Sam's 46: "right click menu on the devices popup appears but the actual thing closses"). A
// press that closes a small pop-up (places/Pop.svelte) is one outside it, its key and whatever was opened from inside
// it: a device's or a project's own menu (context/ContextHost.svelte) is drawn on the page's body, outside the pop-up,
// so a press on one of its items counted as a press outside and took the pop-up away under the menu. A layer above it
// (a menu, a dialog or a sheet, and their scrims) is not outside it; a press past both closes the menu (Bits UI's) and
// the pop-up (this).

/** What is drawn above a pop-up and was opened from it: menus, dialogs, a finger's sheet and their scrims. */
export const ABOVE = '.pop, [role=menu], [role=dialog], [role=alertdialog], .scrim, .cxscrim';

/** Whether a press on `t` is outside the pop-up `box` that the key `anchor` opened. */
export function pressOutside(t: EventTarget | null, box: Element, anchor: Element): boolean {
  const n = t as Node | null;
  if (typeof n?.nodeType !== 'number' || box.contains(n) || anchor.contains(n)) return false;
  const el = n.nodeType === 1 ? (n as Element) : n.parentElement;
  return !el?.closest(ABOVE);
}
