<script lang="ts">
  // REMOTE.md "How it shows" (round 9, CONNECT-06): while a phone shows what it had of its computer, one line says so,
  // with since when and Try again. In the list it stays at the top as the list scrolls; in a thread it sits under the
  // bar as the notice of a computer that can't be reached does (devices/Far.svelte, whose place and look it takes).
  // Round 26 (Sam's 33, drawing r26-notes/3-phone-offline.html): in a thread it is one line, "Showing what you had at
  // 12:16" with Retry, where it was four; the head says Offline (OfflineHead). It says the same for a thread on another
  // computer that can't be reached (offline/reach.ts), with Devices in place of Retry, so a phone and the Fold show one
  // line for either and Far's notice is not drawn over it.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import type { Away } from './away.svelte';
  import { WO } from '../words-offline';
  import { WC26 } from '../words-r26-composer';
  import { awayNow } from './reach';

  let { id, ask = false }: { id?: string; ask?: boolean } = $props();
  const app = useApp();
  const away = $derived(app.away as Away | null);
  const on = $derived(!!away?.offline);
  const reaching = $derived(app.status === 'connecting');
  const name = $derived(away?.nameOf(undefined) ?? app.machineName);
  const since = $derived(away?.since ? WO.since(away.since, app.minute) : '');
  const waiting = $derived(away ? away.outbox.waiting.length : 0);
  // The thread's computer, away from this screen.
  const a = $derived(id ? awayNow(app, id) : null);
  const notKept = $derived(!!id && !!away?.notKept.has(id));
  function room(el: HTMLElement) {
    const host = el.parentElement;
    const ro = new ResizeObserver(() => host?.style.setProperty('--far-h', `${el.offsetHeight}px`));
    ro.observe(el);
    return { destroy: () => (ro.disconnect(), host?.style.removeProperty('--far-h')) };
  }
  const words = $derived(!a ? '' : notKept ? WO.notKept(a.name) : a.reaching ? WC26.reaching(a.name) : WC26.showingAt(a.since, app.minute));
  // What a request's page adds: Deny waits, Allow only with all of the request on screen.
  const tip = $derived(a && ask ? WO.offlineAsk(a.name) : undefined);
</script>

{#if a && id}
  <div class="far-note offt off1" role="status" data-offline="thread" data-away={a.kind} use:room>
    <span class="o1i" aria-hidden="true"><Icon name="wifi-off" size={15} /></span>
    <span class="o1t ell" data-tip={tip}>{words}</span>
    {#if a.kind === 'phone' && !a.reaching}
      <button class="btn sm out k o1k" onclick={() => app.engine.reconnect?.()}><Icon name="refresh-cw" size={13} />{WC26.retry}</button>
    {:else if a.kind === 'far'}
      <button class="btn sm out k o1k" onclick={() => app.openSettings('devices')}><Icon name="smartphone" size={13} />{WC26.devices}</button>
    {/if}
  </div>
{:else if on && !id}
  <div class="offl" role="status" data-offline="list">
    <span class="fic" aria-hidden="true"><Icon name="wifi" size={15} /><i></i></span>
    <span class="ow2">
      <b>{reaching ? WO.reaching(name) : WO.offline}</b>
      <span class="osub">{reaching ? WO.reachingRest : since}{#if waiting}{reaching || since ? ' · ' : ''}{WO.toGo(waiting)}{/if}</span>
    </span>
    {#if !reaching}<button class="btn out k" aria-label={WO.tryAgain} data-tip={WO.tryAgain} onclick={() => app.engine.reconnect?.()}><Icon name="refresh-cw" size={14} /><span class="otx">{WO.tryAgain}</span></button>{/if}
  </div>
{/if}
