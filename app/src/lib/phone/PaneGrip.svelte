<script lang="ts">
  import { posture } from './posture.svelte';
  import { paneSize } from './pane-size';

  const key = 'lumen.fold.split';
  function saved() {
    try {
      const n = Number(localStorage.getItem(key));
      if (n >= .32 && n <= .68) return n;
    } catch { /* private storage */ }
    return .5;
  }
  let width = $state(0);
  let fraction = $state(saved());
  // Leave separating screens, book mode and physical hinge gaps to installPosture.
  const locked = $derived(posture.kind !== 'flat' || (posture.fold?.orientation === 'vertical' && posture.fold.right > posture.fold.left));
  const size = $derived(locked ? null : paneSize(width, fraction));
  let drag: { id: number; start: number; left: number; moved: boolean } | null = null;
  $effect(() => {
    const root = document.documentElement;
    if (!size) { drag = null; return; }
    // Portalled menus and sheets need the same edge as the grid.
    root.style.setProperty('--pane-left', size.left + 'px');
    return () => root.style.removeProperty('--pane-left');
  });
  function save() {
    try { localStorage.setItem(key, String(fraction)); } catch { /* session only */ }
  }
  function set(left: number) {
    if (size) fraction = Math.min(size.max, Math.max(size.min, left)) / size.room;
  }
  function down(e: PointerEvent) {
    if (drag || !size || e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag = { id: e.pointerId, start: e.clientX, left: size.left, moved: false };
  }
  function move(e: PointerEvent) {
    if (!drag || drag.id !== e.pointerId) return;
    const dx = e.clientX - drag.start;
    if (!drag.moved && Math.abs(dx) < 5) return;
    drag.moved = true;
    set(drag.left + dx);
  }
  function finish(e: PointerEvent) {
    if (!drag || drag.id !== e.pointerId || !size) return;
    if (!drag.moved && e.type === 'pointerup') {
      // Tap cycles through more room for details, more for the list, then equal.
      if (size.left < Math.floor(size.room / 2)) set(size.max);
      else if (size.left > Math.ceil(size.room / 2)) fraction = .5;
      else set(size.min);
    }
    drag = null;
    save();
  }
  function keys(e: KeyboardEvent) {
    if (!size) return;
    if (e.key === 'ArrowLeft') set(size.left - 16);
    else if (e.key === 'ArrowRight') set(size.left + 16);
    else if (e.key === 'Home') set(size.min);
    else if (e.key === 'End') set(size.max);
    else if (e.key === 'Enter' || e.key === ' ') fraction = .5;
    else return;
    e.preventDefault();
    e.stopPropagation();
    save();
  }
</script>

<svelte:window bind:innerWidth={width} />
{#if size}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div class="pane-grip" role="separator" tabindex="0" aria-orientation="vertical"
    aria-label="Resize panes" title="Drag to resize or tap to switch pane widths"
    aria-valuemin={size.min} aria-valuemax={size.max} aria-valuenow={size.left}
    aria-valuetext={Math.round(100 * size.left / size.room) + '% left pane'}
    onpointerdown={down} onpointermove={move} onpointerup={finish} onpointercancel={finish}
    onlostpointercapture={finish} onkeydown={keys}></div>
{/if}

<style>
  .pane-grip {
    position: absolute;
    top: calc(50% - 32px);
    left: calc(var(--pane-left) - 12px);
    width: 44px;
    height: 64px;
    display: grid;
    place-items: center;
    touch-action: none;
    cursor: col-resize;
    z-index: 3;
  }
  .pane-grip::before {
    content: '';
    width: 5px;
    height: 36px;
    border-radius: var(--radius-6);
    background: var(--color-m2);
  }
  .pane-grip:is(:focus-visible,:active,:hover)::before { background: var(--color-acc); }
  .pane-grip:focus-visible { outline: 2px solid var(--color-acc); }
</style>
