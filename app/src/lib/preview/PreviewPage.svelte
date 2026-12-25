<script lang="ts">
  // A thread's preview on a phone and on the Fold's right page: a page of its own over the thread, Back to return.
  // The nav row has the thread's title, Reload and More; a line under it says whether the page is live and whose
  // server it is, with the console's key; the bar at the bottom has back, forward, the address without "http://"
  // (typed to change it) and open in the browser. More is a sheet: pick an element, a picture to the message, the
  // console, reload when the project's files change. The page is drawn at the phone's own width.
  import { onDestroy } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import PreviewBody from './PreviewBody.svelte';
  import PreviewConsole from './PreviewConsole.svelte';
  import { PreviewCtl } from './preview.svelte';
  // Round 26 (lane head, item 38): the address as the computer's bar draws it, with its dot; Back and Forward dim when
  // there is nowhere to go.
  import PvAddress from './PvAddress.svelte';
  import { pv, setAutoReload } from './pane.svelte';
  import { closePreviewPage } from './open.svelte';
  import { getShell } from '../shell/index';
  import { leave, scrimIn, sheet as sheetAction } from '../phone/gesture';
  import { WV } from '../words-preview';
  import { W } from '../words';

  let { id }: { id: string } = $props();
  let compare=$state(false), enabled=$state(false);
  const app = useApp();
  // svelte-ignore state_referenced_locally
  const ctl = new PreviewCtl(app, id);
  onDestroy(() => ctl.destroy());
  const s = $derived(app.shells.get(id));
  let last: string | undefined | null = null;
  $effect(() => {
    const u = s?.preview?.url;
    if (u === last) return;
    last = u;
    void ctl.open();
  });
  $effect(() => {
    void pv.auto;
    ctl.watch();
  });
  async function browser() {
    const u = ctl.browserUrl();
    if (u) await (await getShell()).openLink(u);
  }
  const live = $derived(ctl.state === 'ok');
  const line = $derived(live || ctl.state === 'demo' || (ctl.state === 'opening' && !!ctl.url));
  const machine = $derived(app.machine(s?.machineId)?.name);
  // The sheets of this page: More, and the console.
  let open = $state<'more' | 'console' | null>(null);
  let scrim: HTMLElement | undefined = $state();
  const after = (f: () => void) => {
    open = null;
    f();
  };
  const toolsTip = $derived(ctl.toolsWhy);
</script>

<div class="pnav pvnav">
  <div class="rowx">
    <button class="rb k" aria-label={WV.backToThread} onclick={() => closePreviewPage()}><Icon name="chevron-left" size={19} /></button>
    <span class="ttl">
      <h1 class="ell">{WV.preview}</h1>
      <small class="ell bidi" class:unt={!s?.title}>{s?.title || W.untitled}</small>
    </span>
    <button class="rb k" aria-label={WV.reload} onclick={() => ctl.reload()}><Icon name="refresh-cw" size={19} /></button>
    <button class="rb k" aria-label={WV.more} onclick={() => (open = 'more')}><Icon name="ellipsis" size={19} /></button>
  </div>
</div>
<div class="pvpage">
  {#if line}
    <div class="pvline">
      <span class="pvst" class:on={live && ctl.loaded}><i></i>{live && ctl.loaded ? WV.live : ctl.state === 'demo' ? WV.demo : WV.loadingShort}</span>
      {#if ctl.state !== 'demo'}<span class="pvwho ell">· {WV.whose(machine)}</span>{/if}
      <span class="sp"></span>
      {#if live}
        <button class="pvcon k" class:bad={ctl.errors > 0} aria-label={WV.consoleTip(ctl.errors)} onclick={() => (open = 'console')}>
          <Icon name="terminal" size={16} />{#if ctl.errors}<span class="num">{ctl.errors > 99 ? '99+' : ctl.errors}</span>{/if}
        </button>
      {/if}
    </div>
  {/if}
  {#if ctl.picking}
    <div class="pvhint" role="status"><Icon name="square-mouse-pointer" size={16} /><span>{WV.pickingTouch}</span><button class="btn sm out k" onclick={() => ctl.pick(false)}>{WV.stopPick}</button></div>
  {/if}
  {#if ctl.problem}<p class="pvprob" role="alert">{ctl.problem}</p>{/if}
  <PreviewBody {ctl} phone />
  <div class="pvpbar">
    <button class="rb k" aria-label={WV.back} disabled={!ctl.canBack} onclick={() => ctl.back()}><Icon name="arrow-left" size={19} /></button>
    <button class="rb k" aria-label={WV.forward} disabled={!ctl.canForward} onclick={() => ctl.forward()}><Icon name="arrow-right" size={19} /></button>
    <PvAddress {ctl} phone />
    <button class="rb k" aria-label={WV.openBrowser} disabled={!ctl.url} onclick={() => void browser()}><Icon name="external-link" size={19} /></button>
  </div>
</div>

{#snippet sheetFor(kind: 'more' | 'console')}
  <button class="pscrim" bind:this={scrim} aria-label={W.cancel} tabindex="-1" onclick={() => (open = null)} in:scrimIn out:leave={{ kind: 'scrim' }}></button>
  <div class="sheet pvsheet" role="dialog" aria-modal="true" aria-label={kind === 'more' ? WV.preview : WV.console} use:sheetAction={{ onClose: () => (open = null), scrim: () => scrim }} out:leave={{ kind: 'sheet' }}>
    <span class="grab" aria-hidden="true"></span>
    {#if kind === 'more'}
      <h5>{WV.preview}</h5>
      <div class="sb">
        <button class="mrow k" aria-disabled={!!toolsTip} onclick={() => after(() => ctl.pick(true))}><Icon name="square-mouse-pointer" size={15} /><span class="ell">{WV.pick}</span></button>
        {#if !app.guest}<button class="mrow k" onclick={()=>after(()=>{enabled=true;compare=true})}><Icon name="camera" size={16}/>Visual review</button>{/if}
        <button class="mrow k" aria-disabled={!!toolsTip} onclick={() => after(() => void ctl.shoot())}><Icon name="camera" size={15} /><span class="ell">{WV.shot}</span></button>
        {#if live}<button class="mrow k" onclick={() => after(() => (open = 'console'))}><Icon name="terminal" size={15} /><span class="ell">{WV.console}</span>{#if ctl.errors}<span class="pvcn num">{ctl.errors}</span>{/if}</button>{/if}
        {#if app.has('preview-watch')}
          <button class="mrow k pvauto" role="switch" aria-checked={pv.auto} onclick={() => setAutoReload(!pv.auto)}>
            <Icon name="refresh-cw" size={15} /><span class="pvat"><span class="ell">{WV.autoReload}</span><small>{WV.autoReloadHelp}</small></span>{#if pv.auto}<Icon name="check" size={15} />{/if}
          </button>
        {/if}
        <button class="mrow k" disabled={!ctl.url} onclick={() => after(() => void browser())}><Icon name="external-link" size={15} /><span class="ell">{WV.openBrowser}</span></button>
      </div>
      {#if toolsTip}<p class="pvsnote">{toolsTip}</p>{/if}
    {:else}
      <PreviewConsole {ctl} sheet onclose={() => (open = null)} />
    {/if}
  </div>
{/snippet}

<!-- Each sheet is its own: More and the console rise and leave on their own (one sheet's content never swaps). -->
{#if open === 'more'}{@render sheetFor('more')}{/if}
{#if open === 'console'}{@render sheetFor('console')}{/if}

{#if enabled}{#await import('./Compare.svelte') then M}<M.default {ctl} bind:open={compare}/>{/await}{/if}
