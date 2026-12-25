<script lang="ts">
  // THREAD-08: the keys under a failure, where it stands: Install or Sign in for an agent that is not installed or
  // is signed out (until the install and sign-in flows are built they open Settings, Agents, on that agent), Retry
  // once back online or once the limit resets, Open thread, and Copy the error. `phone`: the two big keys of a
  // phone's page; `compact`: the card in the thread.
  import type { AgentEntry } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Kbd from '../../ui/Kbd.svelte';
  import { openAgentSettings } from '../../state/cards-req.svelte';
  import { KEY_ICON, W } from '../../words';
  import { WKR as WK } from '../../words-cards-req';

  let { id, e, phone = false, compact = false }: { id: string; e?: AgentEntry; phone?: boolean; compact?: boolean } = $props();
  const app = useApp();
  const kind = $derived(e?.failureKind);
  const name = $derived(app.agentName(e?.agentId ?? app.shells.get(id)?.agentId));
  const agentId = $derived(e?.agentId ?? app.shells.get(id)?.agentId ?? '');
  const fix = $derived(kind === 'not-installed' ? 'install' : kind === 'signed-out' ? 'signin' : null);
  const error = $derived(e?.failure ? [e.failure.message, ...(e.failure.log ?? [])].join('\n') : '');
  const open = () => (app.phone ? app.toThread(id) : app.openThread(id));
</script>

{#if phone}
  <div class="two">
    {#if fix}
      <button class="no plain k" onclick={() => app.retry(id)}><Icon name={KEY_ICON.retry} size={17} />{W.retry}</button>
      <button class="yes k" onclick={() => openAgentSettings(app, agentId, fix === 'install' ? 'install' : 'signIn')}><Icon name={fix === 'install' ? 'download' : 'log-in'} size={17} /><span class="ell">{fix === 'install' ? WK.install(name) : WK.signIn}</span></button>
    {:else}
      <button class="no plain k" onclick={open}><Icon name={KEY_ICON.open} size={17} />{W.openThread}</button>
      <button class="yes k" onclick={() => app.retry(id)}><Icon name={KEY_ICON.retry} size={17} />{W.retry}</button>
    {/if}
  </div>
{:else}
  <div class="keys" class:fixk={!compact}>
    {#if fix}
      <button class="btn pri k" data-tip={fix === 'install' ? WK.installTip(name) : WK.signInTip(name)} onclick={() => openAgentSettings(app, agentId, fix === 'install' ? 'install' : 'signIn')}><Icon name={fix === 'install' ? 'download' : 'log-in'} size={15} />{fix === 'install' ? WK.install(name) : WK.signIn}</button>
      <button class="btn out k" onclick={() => app.retry(id)}><Icon name={KEY_ICON.retry} size={15} />{W.retry} {#if app.layout === 'computer'}<Kbd k="Ctrl+Shift+Y" />{/if}</button>
    {:else}
      <button class="btn pri k" data-tip={kind === 'limit' ? WK.retryAfter : undefined} onclick={() => app.retry(id)}><Icon name={KEY_ICON.retry} size={15} />{W.retry} {#if app.layout === 'computer'}<Kbd k="Ctrl+Shift+Y" />{/if}</button>
    {/if}
    {#if !compact}<button class="btn out k" onclick={open}><Icon name={KEY_ICON.open} size={15} />{W.openThread}</button>{/if}
    {#if error && !compact}<button class="lk k" onclick={() => app.copy(error)}>{WK.copyError}</button>{/if}
  </div>
{/if}
