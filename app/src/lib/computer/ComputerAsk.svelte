<script lang="ts">
  // r27-computer (item 76, drawing 14 "It asks first"): a request to use an app, in its thread. Which app, on which
  // computer, at which level (the caller's own, or what she set), what the agent says it will do, and whether it asks
  // for more than its level gives or she set Always ask. Deny, and Allow once with its arrow: once (this look and these
  // clicks), for this thread, or always for the app on this computer. `big`: a phone's two big keys, no arrow.
  // Mounted by the thread's request slot (ReqBlock) and the phone's request sheet: see the lane's report.
  import { DropdownMenu } from 'bits-ui';
  import type { RequestPending, Scope } from '../protocol/types';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { WCU } from './words-r27-computer';
  import ApprovalContext from '../screens/thread/ApprovalContext.svelte';
  import './computer.css';

  let { id, pd, big = false }: { id: string; pd: RequestPending; big?: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const c = $derived(pd.computer);
  const who = $derived(c?.bot ?? app.agentName(s?.agentId));
  const scopes = $derived((pd.scopes ?? ['once']).filter((x): x is Scope => x === 'once' || x === 'thread' || x === 'computer'));
  // At Auto the engine asks once for each app in a thread, so Allow once covers the app until the thread ends.
  const onceCovers = $derived(c?.level === 'auto' && !c.alwaysAsk && !c.more);
  const words = (x: Scope): [string, string] =>
    x === 'thread' ? [WCU.allowThread, WCU.scopeThread(c?.app ?? '')] : x === 'computer' ? [WCU.allowAlways(c?.app ?? ''), WCU.scopeAlways(c?.computer ?? '')] : [WCU.allowOnce, onceCovers ? WCU.scopeThread(c?.app ?? '') : WCU.scopeOnce(c?.app ?? '')];
  let open = $state(false);
  let split: HTMLElement | undefined = $state();
</script>

{#if c}
  <div class="curq" class:big role="group" aria-label={WCU.useApp(c.app)} data-level={c.level}>
    <div class="curqh">
      <span class="cuappi" aria-hidden="true"><Icon name="app-window" size={18} /></span>
      <span class="cuht"><b class="bidi">{WCU.useApp(c.app)}</b><small class="bidi">{WCU.onComputer(c.computer)}</small></span>
      {#if !big}<span class="culvl">{WCU.level(c.level)}</span>{/if}
    </div>
    {#if c.why || pd.reason}<p class="cuwhy bidi">{c.why ?? pd.reason}</p>{/if}
    {#if c.more}<p class="cumore"><Icon name="shield-alert" size={14} />{WCU.wantsMore(who, WCU.level(c.level))}</p>{:else if c.alwaysAsk}<p class="cumore"><Icon name="shield-alert" size={14} />{WCU.alwaysAskSet}</p>{/if}
    <ApprovalContext {pd} shell={s} targetShown />
    <div class="curqk">
      {#if big}
        <button class="btn pri k" onclick={() => app.allow('once')}>{WCU.allowOnce}</button>
      {:else}
        <span class="cuallow" bind:this={split}>
          <button class="btn pri k" onclick={() => app.allow('once')}>{WCU.allowOnce}</button>
          {#if scopes.length > 1}
            <DropdownMenu.Root bind:open>
              <DropdownMenu.Trigger class="btn pri k cuarrow" aria-label={WCU.moreWays} data-tip={open ? undefined : WCU.moreWays}><Icon name="chevron-down" size={14} /></DropdownMenu.Trigger>
              <DropdownMenu.Portal>
                <DropdownMenu.Content class="pop r10menu cumenu" side="bottom" align="end" sideOffset={6} collisionPadding={8} customAnchor={split ?? null} loop>
                  {#each scopes as x (x)}
                    {@const [b, sub] = words(x)}
                    <DropdownMenu.Item class="pi tall" onSelect={() => app.allow(x)}><span class="cuscope pi2"><b>{b}</b><small>{sub}</small></span></DropdownMenu.Item>
                  {/each}
                </DropdownMenu.Content>
              </DropdownMenu.Portal>
            </DropdownMenu.Root>
          {/if}
        </span>
      {/if}
      <span class="sp"></span>
      <button class="btn out k cudeny" onclick={() => app.deny()}>{WCU.deny}</button>
    </div>
  </div>
{/if}

<style>
  .cuht { overflow-wrap:anywhere; }
</style>
