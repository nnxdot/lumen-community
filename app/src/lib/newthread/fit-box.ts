// Round 26 (lane newthread, Sam's 22: "New thread doesn't properly handle resizes, it keeps changing sizes randomly").
// The box grows with her words to its limit and never with the window: the composer sets the field's height from its
// words as she types (Composer.svelte `grow`), so a window made narrower or wider left the height the old width gave
// (a box too tall, or its words scrolling). Here the height is set again whenever the field's width changes.
export function fitBox(node: HTMLElement) {
  if (typeof ResizeObserver === 'undefined') return;
  let w = -1;
  const ro = new ResizeObserver(() => {
    const ta = node.querySelector<HTMLTextAreaElement>('.comp textarea');
    if (!ta || ta.clientWidth === w) return;
    w = ta.clientWidth;
    // Only a field whose height its words set (an empty one keeps its rows).
    if (!ta.style.height) return;
    ta.style.height = 'auto';
    ta.style.height = `${ta.scrollHeight}px`;
  });
  const watch = () => {
    ro.disconnect();
    const ta = node.querySelector<HTMLTextAreaElement>('.comp textarea');
    if (ta) ro.observe(ta);
  };
  watch();
  // The box is made again for each New thread (its {#key}): the new field is watched.
  const mo = new MutationObserver(watch);
  mo.observe(node, { childList: true });
  return {
    destroy() {
      ro.disconnect();
      mo.disconnect();
    },
  };
}

/** Round 26 (Sam's 24): a tile of the empty page opens the box's own key for what it names. */
export function openChip(root: HTMLElement | undefined, key: 'project' | 'where' | 'agent') {
  const sel = { project: '.ntc .ntpj', where: '.ntc .ntwh', agent: '.comp .agm' }[key];
  const k = root?.querySelector<HTMLElement>(sel);
  if (!k) return;
  k.focus({ preventScroll: true });
  // The agent's key opens a pop-up on a press; the project's and the computer's are menus, opened from the keyboard.
  if (key === 'agent') k.click();
  else k.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true, cancelable: true }));
}
