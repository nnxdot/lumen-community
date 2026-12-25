<script lang="ts">
  // r24-tailscale (TAILSCALE.md): a computer's routes, under its card on Devices. Folded to one line ("Routes", how
  // many, the one in use); open, each route with its kind, in the order they are tried, with keys to move it up or
  // down, and to remove one she added; "Then the relay" last; "Add a route" (an address or a Tailscale name) and
  // "Always in this order" (her order rather than whichever answers first). Each change is `set.routes`.
  import './r24-tailscale.css';
  import { untrack } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import type { SetMember } from '../protocol/types';
  import { moved, withAdded, without } from './routes';
  import { WTS, routeLabel } from './words-r24-tailscale';

  let { member, initiallyOpen = false }: { member: SetMember; initiallyOpen?: boolean } = $props();
  const app = useApp();
  const routes = $derived(member.routes ?? []);
  const saved = $derived(member.routeOrder === 'saved');
  const inUse = (a: string) => member.route?.address === a;
  let open = $state(untrack(() => initiallyOpen));
  let text = $state('');
  let bad = $state(false);
  let busy = $state(false);
  async function save(list: string[], order = member.routeOrder) {
    if (!member.machine) return;
    busy = true;
    try {
      app.set = await app.engine.call('set.routes', { machineId: member.machine, routes: list, ...(order ? { order } : {}) });
    } catch (e) {
      app.fail(e);
    } finally {
      busy = false;
    }
  }
  async function add(e: SubmitEvent) {
    e.preventDefault();
    const list = withAdded(routes, text);
    bad = !list;
    if (!list) return;
    await save(list);
    text = '';
  }
</script>

{#if member.machine}
  <div class="d24pr" data-routes={routes.length}>
    <button class="lk k d24prt" aria-expanded={open} onclick={() => (open = !open)}>
      <span>{WTS.routes}</span><span class="d24n">{routes.length + 1}</span>
      {#if member.route && !open}<span class="d24now mono ell bidi">{routeLabel(member.route)}</span>{/if}
      <Icon name="chevron-down" size={13} />
    </button>
    {#if open}
      <p class="d24lead">{routes.length ? WTS.routesLead : WTS.noRoutes}</p>
      <ol class="d24list" aria-label={WTS.routesOf(member.name)}>
        {#each routes as r, i (r.address)}
          <li class="d24rt" class:use={inUse(r.address)}>
            <span class="d24k" data-kind={r.kind}>{WTS.kind[r.kind]}</span>
            <span class="mono ell bidi d24a" data-tip={r.address}>{routeLabel(r)}</span>
            {#if inUse(r.address)}<span class="d24use"><span class="dot"></span>{WTS.inUse}</span>{/if}
            <span class="d24keys">
              <button class="ib k" aria-label={WTS.moveUp(routeLabel(r))} data-tip={WTS.moveUp(routeLabel(r))} disabled={busy || i === 0} onclick={() => save(moved(routes, i, -1))}><Icon name="chevron-up" size={14} /></button>
              <button class="ib k" aria-label={WTS.moveDown(routeLabel(r))} data-tip={WTS.moveDown(routeLabel(r))} disabled={busy || i === routes.length - 1} onclick={() => save(moved(routes, i, 1))}><Icon name="chevron-down" size={14} /></button>
              {#if r.added}<button class="ib k" aria-label={WTS.removeRoute(routeLabel(r))} data-tip={WTS.removeRoute(routeLabel(r))} disabled={busy} onclick={() => save(without(routes, r.address))}><Icon name="x" size={14} /></button>{/if}
            </span>
          </li>
        {/each}
        <li class="d24rt d24relay" class:use={member.route?.kind === 'relay'}>
          <span class="d24k" data-kind="relay">{WTS.kind.relay}</span>
          <span class="ell d24a">{WTS.relayLast}</span>
          {#if member.route?.kind === 'relay'}<span class="d24use"><span class="dot"></span>{WTS.inUse}</span>{/if}
        </li>
      </ol>
      <form class="d24add" onsubmit={add}>
        <input class="field" aria-label={WTS.addLabel} placeholder={WTS.addPlaceholder} spellcheck="false" autocomplete="off" autocapitalize="off" bind:value={text} oninput={() => (bad = false)} aria-invalid={bad} />
        <button class="btn out sm k" type="submit" disabled={busy || !text.trim()}><Icon name="plus" size={14} />{WTS.add}</button>
      </form>
      {#if bad}<p class="d24bad" role="alert">{WTS.addBad}</p>{/if}
      <button class="fl sw k d24order" role="switch" aria-checked={saved} disabled={busy} onclick={() => save(routes.map((r) => r.address), saved ? 'fastest' : 'saved')}>
        <span class="swt"><b>{WTS.savedOrder}</b><span>{WTS.savedOrderLine}</span></span>
        <span class="bx" class:on={saved}>{#if saved}<Icon name="check" size={10} />{/if}</span>
      </button>
    {/if}
  </div>
{/if}
