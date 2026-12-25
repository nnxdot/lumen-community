<script lang="ts">
  // A thread's preview on a computer (pA, p6): a pane beside the thread, as wide as it was last left in this thread
  // (dragged by its quiet left edge and its grip, or with ← and → there). Round 26 (lane head, item 38; drawing
  // r26-notes/8-bars-usage.html): its bar is back and forward (dim when there is nowhere to go) and reload together;
  // the address as a field with its dot (PvAddress.svelte); the size switch (phone, tablet, the pane's width) and open
  // in the browser; More (the element picker and a picture to the message, copy the address, the thread list, reload
  // when the project's files change); and a plain close. A narrow pane folds into More the size switch first, then
  // open in the browser, then back and forward. Under the bar a line says whether the page is live, whose server it
  // is and the size it is drawn at; the console opens from it. Round 12: the thread list stays beside it at its width
  // (`pvAside` says a pane is open, list-side.svelte.ts). Loaded the first time a preview is opened.
  import { onDestroy } from 'svelte';
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import PreviewBody from './PreviewBody.svelte';
  import PreviewConsole from './PreviewConsole.svelte';
  import { PreviewCtl } from './preview.svelte';
  import { previewWidth, pv, setAutoReload, setPreviewSize, setPreviewWidth, showPreview, type PreviewSize } from './pane.svelte';
  import { pvAside } from './open.svelte';
  import { listLayout, listShown, listSide, listW, toggleList } from '../screens/list-side.svelte';
  import { getShell } from '../shell/index';
  import { dragRegion, windowKeysShown } from '../shell/window.svelte';
  import { WV } from '../words-preview';
  import { WH26 } from '../words-r26-head';
  import PvAddress from './PvAddress.svelte';
  import { paneMotionHere } from '../screens/bar/pane-motion.svelte';
  // Round 27 (item 83): which way it is moving, from its slot.
  const pm = paneMotionHere();

  let { id }: { id: string } = $props();
  let compare=$state(false), enabled=$state(false);
  const app = useApp();
  // svelte-ignore state_referenced_locally
  const ctl = new PreviewCtl(app, id);
  onDestroy(() => ctl.destroy());
  const s = $derived(app.shells.get(id));
  // A new address from the agent or another device: open it (what was being typed gives way, PvAddress.svelte).
  let last: string | undefined | null = null;
  $effect(() => {
    const u = s?.preview?.url;
    if (u === last) return;
    last = u;
    ctl.problem = null;
    void ctl.open();
  });
  // The switch for reloading on a change, turned here or on another pane.
  $effect(() => {
    void pv.auto;
    ctl.watch();
  });
  // A pane is open beside the thread: the list makes room for it, and folds only where nothing else fits (round 12).
  $effect(() => {
    pvAside.on = true;
    return () => {
      pvAside.on = false;
    };
  });

  let box: HTMLElement | undefined = $state();
  const LEAST = 320;
  // One width, remembered per thread on the device once the person sets it (round 12: the list no longer steps aside,
  // so there is no second width for it). Until then it is a share of the detail, following it as the list narrows,
  // folds or comes back and as the window changes; r11-bar.css caps it so the thread keeps 280 px.
  // svelte-ignore state_referenced_locally
  let mine = $state(previewWidth(id) ?? 0);
  const lay = $derived(listLayout(app));
  /** The detail's width: the window less the list where it stands beside the thread. */
  const beside = $derived(!listSide.hidden && !listSide.narrow);
  const room = $derived(listW.win - (beside ? lay.w : 0));
  // 46% beside the list, 54% of a window the list has left (pA's share, as before round 12).
  const w = $derived(mine || Math.max(LEAST, Math.round(room * (beside ? 0.46 : 0.54))));
  const clamp = (v: number) => Math.min(Math.max(LEAST, Math.round(room * 0.7)), Math.max(LEAST, v));
  const setW = (v: number) => (mine = v);
  // The detail keeps its conversation beside the pane: it is told the pane's width.
  $effect(() => {
    const det = box?.parentElement;
    if (!det) return;
    det.style.setProperty('--pvw', `${w}px`);
    return () => det.style.removeProperty('--pvw');
  });

  let drag: { x: number; w: number } | null = null;
  let dragging = $state(false);
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    drag = { x: e.clientX, w };
    dragging = true;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    e.preventDefault();
  }
  function move(e: PointerEvent) {
    if (drag) setW(clamp(drag.w + drag.x - e.clientX));
  }
  function keep() {
    setPreviewWidth(id, w);
  }
  function up() {
    if (!drag) return;
    drag = null;
    dragging = false;
    keep();
  }
  function gripKey(e: KeyboardEvent) {
    const d = e.key === 'ArrowLeft' ? 20 : e.key === 'ArrowRight' ? -20 : 0;
    if (!d) return;
    e.preventDefault();
    setW(clamp(w + d));
    keep();
  }

  async function browser() {
    const u = ctl.browserUrl();
    if (u) await (await getShell()).openLink(u);
  }
  function copy() {
    if (!ctl.shown) return;
    app.copy(ctl.shown);
  }
  // Round 26: the sizes as icons in the bar, as the drawing has them: phone, tablet (the phone's glyph laid on its
  // side, r26-head's preview.css), and the pane's own width as a computer.
  const SIZES: [PreviewSize, string, string][] = [
    ['phone', 'smartphone', WH26.phone],
    ['tablet', 'smartphone', WH26.tablet],
    ['fit', 'monitor', WH26.fit],
  ];
  const ok = $derived(ctl.state === 'ok' || ctl.state === 'demo');
  const live = $derived(ctl.state === 'ok');
  // The line under the bar shows while there is a page to show, or one on its way (p6 has none for a page that is
  // not there: the middle of the pane says so).
  const line = $derived(ok || (ctl.state === 'opening' && !!ctl.url));
  const machine = $derived(app.machine(s?.machineId)?.name);
  let dims = $state<[number, number]>([0, 0]);
  // What the bar holds by its width. Round 26: the size switch goes into More first (under 450), then open in the
  // browser (under 340), then back and forward (under 300); the picker and the picture stay in the bar only where it
  // is wide (620). Round 11: on Windows and Linux the bar keeps 154 px for the window's keys, so it is read without them.
  // The pane's drawn width can be under `w` in a window narrowed since (r11-bar.css caps it): the bar reads the less.
  const inset = windowKeysShown(app.os) && app.layout === 'computer' ? 154 : 0;
  let drawn = $state(0);
  const bar = $derived(Math.min(w, drawn || w) - inset);
  const roomy = $derived(bar >= 620);
  const sized = $derived(bar >= 450);
  const narrow = $derived(bar < 340);
  const tight = $derived(bar < 300);
  let consoleOpen = $state(false);
  const toolsTip = $derived(ctl.toolsWhy);
  // Esc in the app stops the picker (in the page, its own script does).
  function keydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && ctl.picking) {
      e.preventDefault();
      ctl.pick(false);
    }
  }
</script>

<svelte:window onkeydowncapture={keydown} />

<aside class="pvw" class:dragging data-pm={pm?.phase ?? undefined} bind:this={box} bind:clientWidth={drawn} aria-label={WV.preview}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="pvgrip"
    role="separator"
    aria-orientation="vertical"
    aria-label={WV.resize}
    aria-valuenow={w}
    aria-valuemin={LEAST}
    tabindex="0"
    data-tip={WV.resize}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    onkeydown={gripKey}
  ><span class="pvknob"></span></div>
  <div class="pvbar pv26" data-tauri-drag-region={dragRegion}>
    {#if !tight}
      <button class="ib k" aria-label={WV.back} data-tip={WV.back} disabled={!ctl.canBack} onclick={() => ctl.back()}><Icon name="arrow-left" /></button>
      <button class="ib k" aria-label={WV.forward} data-tip={WV.forward} disabled={!ctl.canForward} onclick={() => ctl.forward()}><Icon name="arrow-right" /></button>
    {/if}
    <button class="ib k" aria-label={WV.reload} data-tip={WV.reload} onclick={() => ctl.reload()}><Icon name="refresh-cw" /></button>
    <PvAddress {ctl} {tight} />
    {#if sized}
      <span class="seg3 pvsize pvsz" role="radiogroup" aria-label={WV.size}>
        {#each SIZES as [k, icon, word] (k)}
          <button class="k" class:on={pv.size === k} data-sz={k} role="radio" aria-checked={pv.size === k} aria-label={word} data-tip={word} onclick={() => setPreviewSize(k)}><Icon name={icon} size={15} /></button>
        {/each}
      </span>
    {/if}
    {#if roomy}
      <button class="ib k pvtool" class:on={ctl.picking} aria-label={WV.pick} aria-pressed={ctl.picking} data-tip={toolsTip ?? WV.pickTip} aria-disabled={!!toolsTip} onclick={() => ctl.pick()}><Icon name="square-mouse-pointer" /></button>
      <button class="ib k pvtool" aria-label={WV.shot} data-tip={toolsTip ?? WV.shotTip} aria-disabled={!!toolsTip} aria-busy={ctl.shooting} onclick={() => void ctl.shoot()}><Icon name="camera" /></button>
    {/if}
    {#if !narrow}<button class="ib k" aria-label={WV.openBrowser} data-tip={WV.openBrowser} disabled={!ctl.url} onclick={() => void browser()}><Icon name="external-link" /></button>{/if}
    <Menu label={WV.more} tip={WV.more} cls="ib k">
      {#snippet button()}<Icon name="ellipsis" />{/snippet}
      {#if tight}
        <DropdownMenu.Item class="pi" disabled={!ctl.canBack} onSelect={() => ctl.back()}><Icon name="arrow-left" />{WV.back}</DropdownMenu.Item>
        <DropdownMenu.Item class="pi" disabled={!ctl.canForward} onSelect={() => ctl.forward()}><Icon name="arrow-right" />{WV.forward}</DropdownMenu.Item>
      {/if}
      {#if !sized}
        {#each SIZES as [k, icon, word] (k)}
          <DropdownMenu.Item class="pi pvszi" data-sz={k} onSelect={() => setPreviewSize(k)}><Icon name={icon} />{word}<span class="sp"></span>{#if pv.size === k}<Icon name="check" />{/if}</DropdownMenu.Item>
        {/each}
      {/if}
      {#if !roomy}
        <DropdownMenu.Item class="pi" disabled={!!toolsTip} onSelect={() => ctl.pick()}><Icon name="square-mouse-pointer" />{WV.pick}</DropdownMenu.Item>
        <DropdownMenu.Item class="pi" disabled={!!toolsTip} onSelect={() => void ctl.shoot()}><Icon name="camera" />{WV.shot}</DropdownMenu.Item>
      {/if}
      {#if narrow}<DropdownMenu.Item class="pi" disabled={!ctl.url} onSelect={() => void browser()}><Icon name="external-link" />{WV.openBrowser}</DropdownMenu.Item>{/if}
      {#if !app.guest}
        <DropdownMenu.Item class="pi" onSelect={()=>{enabled=true;compare=true}}><Icon name="camera" />Visual review</DropdownMenu.Item>
        <DropdownMenu.Item class="pi" onSelect={()=>setPreviewSize('fold')}>Fold · 824 × 900</DropdownMenu.Item>
        <DropdownMenu.Item class="pi" onSelect={()=>setPreviewSize('desktop')}>Desktop · 1280 × 800</DropdownMenu.Item>
      {/if}
      <DropdownMenu.Item class="pi" disabled={!ctl.url} onSelect={copy}><Icon name="copy" />{WV.copyAddress}</DropdownMenu.Item>
      <DropdownMenu.Item class="pi" onSelect={() => toggleList(app)}><Icon name="panel-left" />{WV.showList}<span class="sp"></span>{#if listShown()}<Icon name="check" />{/if}</DropdownMenu.Item>
      {#if app.has('preview-watch')}
        <DropdownMenu.Item class="pi" onSelect={() => setAutoReload(!pv.auto)} title={WV.autoReloadHelp}><Icon name="refresh-cw" />{WV.autoReload}<span class="sp"></span>{#if pv.auto}<Icon name="check" />{/if}</DropdownMenu.Item>
      {/if}
    </Menu>
    <!-- A plain close (round 26); on Windows and Linux still the arrow to a bar, since the window's own Close sits
         beside it there and an X beside it is a trap (R13-DESK.md, 3). -->
    <button class="ib k pvclose" aria-label={WV.hide} data-tip={WV.hide} onclick={() => showPreview(id, false)}><Icon name={inset ? 'arrow-right-to-line' : 'x'} /></button>
  </div>
  {#if line}
    <div class="pvline">
      <span class="pvst" class:on={live && ctl.loaded}><i></i>{live && ctl.loaded ? WV.live : ctl.state === 'demo' ? WV.demo : WV.loadingShort}</span>
      {#if ctl.state !== 'demo'}<span class="pvwho ell">· {WV.whose(machine)}</span>{/if}
      <span class="sp"></span>
      {#if live}
        <button class="pvcon k" class:bad={ctl.errors > 0} aria-pressed={consoleOpen} aria-label={WV.consoleTip(ctl.errors)} data-tip={WV.consoleTip(ctl.errors)} onclick={() => (consoleOpen = !consoleOpen)}>
          <Icon name="terminal" size={14} />{#if ctl.errors}<span class="num">{ctl.errors > 99 ? '99+' : ctl.errors}</span>{/if}
        </button>
      {/if}
      {#if w >= 600 && dims[0]}<span class="pvdims num">{WV.dims(dims[0], dims[1])}</span>{/if}
    </div>
  {/if}
  {#if ctl.picking}
    <div class="pvhint" role="status"><Icon name="square-mouse-pointer" size={14} /><span class="ell">{WV.picking}</span><button class="btn sm out k" onclick={() => ctl.pick(false)}>{WV.stopPick}</button></div>
  {/if}
  {#if ctl.problem}<p class="pvprob" role="alert">{ctl.problem}</p>{/if}
  <PreviewBody {ctl} size={pv.size} bind:dims />
  {#if consoleOpen && live}<PreviewConsole {ctl} onclose={() => (consoleOpen = false)} />{/if}
</aside>

{#if enabled}{#await import('./Compare.svelte') then M}<M.default {ctl} bind:open={compare}/>{/await}{/if}
