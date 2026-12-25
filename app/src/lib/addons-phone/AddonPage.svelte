<script lang="ts">
  // Round 19 (addons-phone): an add-on's pane as a page on a phone, and as the Fold's right page (ADDONS.md §3.1,
  // §8). Lumen draws its head (back key, the pane's title, which add-on it is); the add-on draws only inside the frame.
  // Back closes it: the system's Back and its edge gesture (pane.svelte.ts holds Back), the back key, and a swipe to
  // the right on the head, which follows the finger and springs home short of a third of the width.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import AddonFrame from '../addons/screens/AddonFrame.svelte';
  import { partFields } from '../addons/screens/store.svelte';
  import type { AddonPartInfo } from '../addons/types';
  import { closeAddonPane, openAddonPane, pane } from './pane.svelte';
  import { here } from './source.svelte';
  import { offered } from './parts';
  import { WA } from './words';

  let { fold = false }: { fold?: boolean } = $props();
  const app = useApp();
  const dev = $derived(fold ? 'fold' : 'phone');
  const at = $derived(pane.at);
  // Only a pane this device still offers (active, enabled here, drawn for it; none for a guest, §1.6).
  const found = $derived(at ? offered(here.list, 'pane', dev, { guest: !!app.guest }).find((o) => o.addon.id === at.addonId && o.part.id === at.partId) : undefined);
  // The thread it belongs to: a thread pane's own, else the thread on screen.
  const tid = $derived(at?.threadId ?? app.pstack.at(-1)?.id ?? app.detail?.id ?? null);
  // Joined at merge: lane addons-screens' frame (its kit, lumen.js and bridge) draws the add-on's page.
  let part = $state.raw<AddonPartInfo | null>(null);
  let loadedFor = '';
  $effect(() => {
    const f = found;
    if (!f) return;
    const k = `${f.addon.id}/${f.part.id}@${f.addon.hash}`;
    if (k === loadedFor) return;
    loadedFor = k;
    part = null;
    void partFields(app, f.addon, f.part.id).then((q) => {
      if (loadedFor === k) part = q;
    });
  });

  // The head's swipe to the right.
  let head: HTMLElement | undefined = $state();
  let pageEl: HTMLElement | undefined = $state();
  let drag: { x0: number; y0: number; id: number; t0: number; lock: 'x' | 'no' | null } | null = null;
  let dx = 0;
  function down(e: PointerEvent) {
    if (e.button !== 0 || (e.target as Element).closest('button')) return;
    drag = { x0: e.clientX, y0: e.clientY, id: e.pointerId, t0: e.timeStamp, lock: null };
  }
  function move(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id || !pageEl) return;
    const x = e.clientX - drag.x0;
    const y = e.clientY - drag.y0;
    if (!drag.lock && Math.hypot(x, y) > 8) {
      drag.lock = Math.abs(x) > Math.abs(y) && x > 0 ? 'x' : 'no';
      if (drag.lock === 'x') head?.setPointerCapture(e.pointerId);
    }
    if (drag.lock !== 'x') return;
    dx = Math.max(0, x);
    pageEl.style.transform = `translateX(${dx}px)`;
  }
  function up(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id || !pageEl) return;
    const was = drag;
    drag = null;
    if (was.lock !== 'x') return;
    const w = pageEl.clientWidth || 1;
    const v = dx / Math.max(1, e.timeStamp - was.t0);
    const el = pageEl;
    if (dx > w / 3 || v > 0.5) {
      const done = () => closeAddonPane();
      if (matchMedia('(prefers-reduced-motion: reduce)').matches) return done();
      el.animate([{ transform: `translateX(${dx}px)` }, { transform: `translateX(${w}px)` }], { duration: 180, easing: 'cubic-bezier(.23,1,.32,1)' }).finished.then(done, done);
    } else {
      const from = dx;
      dx = 0;
      el.style.transform = '';
      if (!matchMedia('(prefers-reduced-motion: reduce)').matches) el.animate([{ transform: `translateX(${from}px)` }, { transform: 'none' }], { duration: 240, easing: 'cubic-bezier(.23,1,.32,1)' });
    }
  }
</script>

{#if at}
  <div class="adpage" bind:this={pageEl} data-addon-page={at.addonId} role="dialog" aria-modal="true" aria-label={found ? WA.pane(found.addon.name) : WA.panes}>
    <div class="pnav adnav">
      <div class="rowx" bind:this={head} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} role="presentation">
        <button class="rb k" aria-label={WA.back} onclick={() => closeAddonPane()}><Icon name="chevron-left" size={19} /></button>
        <span class="ttl adttl">
          <h1 class="ell bidi">{found?.part.title || found?.addon.name || WA.panes}</h1>
          {#if found}<span class="adby ell">{WA.fromAddon(found.addon.name)}</span>{/if}
        </span>
      </div>
    </div>
    <div class="adbody">
      {#if !found}
        <p class="adsay">{WA.notHere}</p>
      {:else if part === null}
        <p class="adsay" aria-live="polite">{WA.loading}</p>
      {:else}
        {#key found.addon.id + '/' + found.part.id}
          <AddonFrame addon={found.addon} {part} threadId={tid} fill onPane={(pid) => openAddonPane({ addonId: found.addon.id, partId: pid, threadId: at?.threadId ?? null })} />
        {/key}
      {/if}
    </div>
  </div>
{/if}

<style>
  /* Over the page's own nav row and message box (5 and 6), under a sheet's scrim (30), as GitHub's page. */
  .adpage {
    position: absolute;
    inset: 0;
    z-index: 8;
    display: flex;
    flex-direction: column;
    background: var(--color-g);
    touch-action: pan-y;
  }
  .adnav {
    position: relative;
    top: 0;
    padding-top: calc(6px + var(--sat, 0px));
    border-bottom: 1px solid var(--color-rule);
    touch-action: none;
  }
  /* Lumen's own back key, a finger's size on a phone and the Fold (the pane's head is Lumen's, not the add-on's). */
  .adnav :global(.rb) {
    min-width: 44px;
    min-height: 44px;
  }
  .adttl {
    display: flex;
    flex-direction: column;
    gap: 0;
  }
  .adttl h1 {
    font-size: 15px;
    line-height: 20px;
    margin: 0;
  }
  .adby {
    font-size: 12px;
    line-height: 16px;
    color: var(--color-m1);
  }
  .adbody {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .adsay {
    margin: 24px 20px;
    color: var(--color-m1);
    font-size: 15px;
  }
</style>
