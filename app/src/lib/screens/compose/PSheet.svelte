<script lang="ts">
  // A sheet of this lane's own on a phone and the Fold's page (round 9, p10: a queued message's "more" keys), drawn as
  // the phone's own sheets are (phone/Sheets.svelte): the scrim, the grab, a title and rows of 50 px; it rises, is
  // dragged down to close, and leaves the way it came (phone/gesture.ts). It is moved to the phone's page (its `.ph`
  // root) so it covers the page and not only the row that opened it. Esc closes it; focus goes to its first row.
  import type { Snippet } from 'svelte';
  import { tick } from 'svelte';
  import { leave, scrimIn, sheet as sheetAction } from '../../phone/gesture';
  import { W } from '../../words';

  let { title, from, onClose, children }: { title: string; from: HTMLElement | undefined; onClose: () => void; children: Snippet } = $props();
  let scrim: HTMLElement | undefined = $state();
  let box: HTMLElement | undefined = $state();

  /** Moves the node to the page it belongs to: the phone's root, or the Fold's right page. */
  function portal(node: HTMLElement) {
    const to = from?.closest('.ph') ?? document.querySelector('.ph');
    to?.appendChild(node);
    // Round 13 (6): Svelte takes a block's nodes away by walking its range where it was drawn, so a node moved out
    // of that range stayed behind when a block round the sheet closed (the thread's usage from the Context gauge:
    // closed, yet on screen and inert over the page). It goes with the sheet, after its exit.
    return { destroy: () => node.remove() };
  }
  $effect(() => {
    void tick().then(() => box?.querySelector<HTMLElement>('button.mrow')?.focus({ preventScroll: true }));
  });
  function onKey(e: KeyboardEvent) {
    if (e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    onClose();
  }
</script>

<svelte:window onkeydowncapture={onKey} />

<div class="tsheet" style="display: contents" use:portal>
  <button class="pscrim" bind:this={scrim} aria-label={W.cancel} tabindex="-1" onclick={onClose} in:scrimIn|global out:leave|global={{ kind: 'scrim' }}></button>
  <div class="sheet" role="dialog" aria-modal="true" aria-label={title} bind:this={box} use:sheetAction={{ onClose, scrim: () => scrim }} out:leave|global={{ kind: 'sheet' }}>
    <span class="grab" aria-hidden="true"></span>
    <h5 class="ell">{title}</h5>
    <div class="sb">{@render children()}</div>
  </div>
</div>
