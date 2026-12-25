// The arrow keys inside the composer's menus (the model's and the access level's, POLISH.md 62 and 63): ↑ ↓ move
// through the rows (and from a search field to its first row), Home and End go to the ends; ← → move through a
// segmented choice. Enter and Space press the row, as any button. Tab still walks the menu.
export function menuKeys(e: KeyboardEvent, root: HTMLElement | null | undefined) {
  if (!root || e.altKey || e.ctrlKey || e.metaKey) return;
  const t = e.target as HTMLElement;
  const seg = t.closest('[data-seg]');
  if (seg && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
    const keys = [...seg.querySelectorAll<HTMLElement>('button:not([disabled])')];
    const i = keys.indexOf(t);
    keys[(i + (e.key === 'ArrowRight' ? 1 : -1) + keys.length) % keys.length]?.focus();
    return e.preventDefault();
  }
  if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key)) return;
  if (t.matches('input') && (e.key === 'Home' || e.key === 'End')) return;
  const rows = [...root.querySelectorAll<HTMLElement>('[data-mi]')].filter((r) => r.getClientRects().length);
  if (!rows.length) return;
  e.preventDefault();
  const at = rows.indexOf(t.closest<HTMLElement>('[data-mi]') ?? t);
  const next = e.key === 'Home' ? 0 : e.key === 'End' ? rows.length - 1 : at < 0 ? (e.key === 'ArrowDown' ? 0 : rows.length - 1) : (at + (e.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length;
  rows[next].focus();
}

/** Where a menu's keyboard starts: the chosen row, else the first. */
export function focusChosen(root: HTMLElement | null | undefined) {
  const r = root?.querySelector<HTMLElement>('[data-first]') ?? root?.querySelector<HTMLElement>('[data-mi][aria-checked=true]') ?? root?.querySelector<HTMLElement>('[data-mi]');
  r?.focus({ preventScroll: false });
}
