<script lang="ts">
  import type { Usage } from '../protocol/types';
  import { useApp } from '../state/context';
  import TicketCount from './TicketCount.svelte';
  import { resetAttempt, clearAttempt } from './compose/reset';

  let { usage, inline = false }: { usage: Usage; inline?: boolean } = $props();
  const app = useApp();
  let pending = $state(false);
  let confirmation = $state('');
  const tickets = $derived(usage.resetTickets);
  const identity = $derived(JSON.stringify([app.info?.machineId, usage.agentId, tickets?.revision]));
  const checking = $derived(!!tickets && confirmation === identity);
  const name = $derived(app.agentName(usage.agentId));
  async function redeem() {
    if (pending || !checking || !tickets || app.guest || app.status !== 'open') return;
    const key = identity;
    pending = true;
    try {
      await app.engine.call('usage.reset', { agentId: usage.agentId, revision: tickets.revision, idempotencyKey: resetAttempt(app, key) });
      clearAttempt(app, key);
      if (confirmation === key) confirmation = '';
      app.say(name + ' confirmed the reset.');
    } catch (e) {
      app.fail(e);
    } finally {
      pending = false;
    }
  }
</script>

{#if tickets?.count && !app.guest}
  <div class="reset-row" class:inline>
    {#if checking}
      <span class="reset-copy">Use 1 {name} reset ticket? {name} chooses the eligible limit. You’ll have {tickets.count - 1} left.</span>
      <button type="button" class="k" disabled={pending} onclick={() => confirmation = ''}>Cancel</button>
      <button type="button" class="k confirm" disabled={pending || app.status !== 'open'} onclick={redeem}>{pending ? 'Resetting…' : 'Reset now'}</button>
    {:else}
      <TicketCount count={tickets.count} />
      <span>{inline ? name + ' limit reached' : tickets.count === 1 ? 'Reset ticket' : 'Reset tickets'}</span>
      <button type="button" class="k action" disabled={pending || app.status !== 'open'} onclick={() => confirmation = identity}>Use a ticket</button>
    {/if}
  </div>
{/if}

<style>
  .reset-row { display:flex; align-items:center; gap:6px; flex-wrap:wrap; padding:5px 0 0 24px; color:var(--m1); font-size:13px; }
  .inline { padding:4px 8px; flex:none; }
  .reset-copy { flex-basis:100%; line-height:1.45; }
  button { font-size:inherit; font-weight:600; padding:5px 9px; border-radius:var(--radius-pill); min-height:30px; margin-inline-start:auto; }
  button:hover { background:var(--color-hov); }
  button:disabled { opacity:.6; }
  .action { color:var(--color-acc-tx); }
  button.confirm { background:var(--color-acc); color:var(--color-acc-on); margin-inline-start:0; padding-inline:14px; }
  :global(.ph) button, :global(.insheet) button { min-height:44px; }
</style>
