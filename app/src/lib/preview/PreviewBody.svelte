<script lang="ts">
  // The page, or why there is none, in words (p6: a page that is not there says so in the middle, with Try again and
  // Show it for the servers the agent started). The frame is another origin (the forward's, on this device's
  // loopback): sandboxed without top navigation or pop-ups, so it can reach neither the app nor its window. Phone and
  // Tablet draw the page in a frame of that size (390 by 844, 820 by 1180), scaled down to fit the pane (pA).
  import type { PreviewCtl } from './preview.svelte';
  import { noticedOf, shortAddress } from './preview.svelte';
  import type { PreviewSize } from './pane.svelte';
  import { DEMO_PAGE } from './host';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { thumbnail } from './recent.svelte';
  import { WV } from '../words-preview';

  let {
    ctl,
    size = 'fit',
    phone = false,
    dims = $bindable<[number, number]>([0, 0]),
  }: { ctl: PreviewCtl; size?: PreviewSize; phone?: boolean; dims?: [number, number] } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(ctl.id));
  const noticed = $derived(noticedOf(s));

  $effect(() => {
    const url = ctl.shown;
    if (!url || !ctl.loaded || ctl.state !== 'ok' || !ctl.heard || ctl.picking || ctl.shooting) return;
    const timer = setTimeout(() => void thumbnail(app, ctl, url), 700);
    return () => clearTimeout(timer);
  });

  let box: HTMLElement | undefined = $state();
  let bw = $state(0);
  let bh = $state(0);
  $effect(() => {
    if (!box) return;
    const ro = new ResizeObserver(([e]) => {
      bw = e.contentRect.width;
      bh = e.contentRect.height;
    });
    ro.observe(box);
    return () => ro.disconnect();
  });
  const SIZES = { phone: [390, 844], tablet: [820, 1180], fold:[824,900], desktop:[1280,800] } as const;
  const want = $derived(phone || size === 'fit' ? null : SIZES[size]);
  // A device's frame: the page, its bezel round it, and room round the frame.
  const BEZEL = 10;
  const ROOM = 16;
  const scale = $derived(want && bw && bh ? Math.min(1, (bw - 2 * ROOM) / (want[0] + 2 * BEZEL), (bh - 2 * ROOM) / (want[1] + 2 * BEZEL)) : 1);
  $effect(() => {
    dims = want ? [want[0], want[1]] : [bw, bh];
  });
  const page = $derived(ctl.state === 'ok' && !!ctl.src);
  const host = $derived(shortAddress(ctl.url).replace(/\/.*$/, ''));
</script>

<div class="pvbody" class:sized={!!want} class:ph={phone} class:picking={ctl.picking} bind:this={box}>
  {#if page || ctl.state === 'demo'}
    <!-- One frame whatever the size, so choosing Phone or Fit never loads the page again. -->
    <div
      class="pvdev"
      class:dev={!!want}
      class:tab={size === 'tablet'}
      style:width={want ? `${want[0] + 2 * BEZEL}px` : null}
      style:height={want ? `${want[1] + 2 * BEZEL}px` : null}
      style:transform={want ? `translate(-50%, -50%)${scale < 1 ? ` scale(${scale})` : ''}` : null}
    >
      <div class="pvstage">
        {#if page}
          <iframe
            bind:this={ctl.frame}
            src={ctl.src}
            title={WV.preview}
            sandbox="allow-scripts allow-same-origin allow-forms allow-modals allow-downloads"
            referrerpolicy="no-referrer"
            allow=""
            onload={() => ctl.frameLoaded()}
          ></iframe>
        {:else}
          <iframe srcdoc={DEMO_PAGE} title={WV.preview} sandbox=""></iframe>
        {/if}
      </div>
    </div>
    {#if page && !ctl.loaded}<p class="pvload" role="status">{WV.loading}</p>{/if}
    {#if ctl.shooting}<p class="pvload" role="status">{WV.shooting}</p>{/if}
  {:else if ctl.state !== 'opening'}
    <div class="pvstate" role="status">
      <span class="pvmark" class:bad={ctl.state === 'refused' || ctl.state === 'lost'}><Icon name="globe" size={20} /><i></i></span>
      {#if ctl.state === 'none'}
        <h3>{WV.nothing}</h3>
        <p>{WV.nothingWhy}</p>
        <p>Localhost runs on {app.machine(s?.machineId)?.name || app.machineName || 'the connected computer'}.</p>
        <button class="btn out k" onclick={() => box?.parentElement?.querySelector<HTMLInputElement>('.pvurl')?.focus()}>Enter address</button>
      {:else if ctl.state === 'down'}
        <h3>{host ? WV.downAt(host) : WV.down}</h3>
        <p>{WV.downHelp}</p>
        <button class="btn out k" onclick={() => void ctl.open()}><Icon name="refresh-cw" size={15} />{WV.tryAgain}</button>
      {:else if ctl.state === 'refused'}
        <h3>{WV.refused}</h3>
        <p>{ctl.reason}</p>
        <button class="btn out k" onclick={() => void ctl.setAddress(null)}>{WV.clear}</button>
      {:else if ctl.state === 'cannot'}
        <h3>{WV.cannot}</h3>
        <p>{WV.cannotWhy}</p>
      {:else if ctl.state === 'lost'}
        <h3>{WV.lost}</h3>
        <p>{WV.lostWhy}</p>
        <button class="btn out k" onclick={() => void ctl.open()}><Icon name="refresh-cw" size={15} />{WV.tryAgain}</button>
      {/if}
      {#if noticed.length && (ctl.state === 'none' || ctl.state === 'down' || ctl.state === 'refused')}
        <div class="pvnot">
          <p class="pvnoth">{noticed.length === 1 ? WV.noticedOne : WV.noticedMany}</p>
          {#each noticed as u (u)}
            <div class="pvaddr">
              <Icon name="globe" size={15} />
              <span class="ell">{shortAddress(u)}</span>
              <button class="btn sm pri k" aria-label={WV.show(shortAddress(u))} onclick={() => void ctl.setAddress(u)}>{WV.showIt}</button>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</div>
