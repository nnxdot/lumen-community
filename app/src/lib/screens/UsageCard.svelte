<script lang="ts">
  import TicketCount from './TicketCount.svelte';
  import { watchTickets } from '../state/usage.svelte';
  // The usage card (POLISH.md 65, board next-4.png): one line per agent with whichever of its limits is tightest and
  // which one it is ("34% week"), its bar in the meter's colours; an agent that has not run yet says so in words, with
  // no dash and no bar; an agent that reports no limit is not in the card. Pressed (or its "left" key, or the command
  // menu), it opens every window each agent reports. In the sidebar on a computer, on the Machines page of a phone and
  // a Fold.
  import { useApp } from '../state/context';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import Icon from '../ui/Icon.svelte';
  import Count from '../ui/Count.svelte';
  import { agentColour } from '../agent-colour';
  import { W, meterTone } from '../words';
  import { WU } from '../words-usage';
  import { tightest } from '../usage';
  import { usageRows, openUsage, usagePop } from '../state/usage.svelte';
  import UsageFilter from './UsageFilter.svelte';
  import AddonMeters from '../addons/screens/AddonMeters.svelte';
  import { partsHere } from '../addons/screens/live.svelte';

  const app = useApp();
  $effect(() => watchTickets(app));
  let key: HTMLButtonElement | undefined = $state();
  // Left or Used, the device's preference; the full view changes it.
  const shown = $derived(usagePop.shown);
  // The agents that are here: one this computer has (not the Demo agent's, unless it reported some), or one whose
  // limits were read; never one with nothing to show (`inUsage`, round 23).
  const accounts = $derived(usageRows(app));
  const rows = $derived(
    accounts.visible.map((u) => {
      const t = tightest(u);
      return { tickets: app.guest ? 0 : u.resetTickets?.count, id: u.agentId, name: app.agentName(u.agentId), t, tone: t ? meterTone(t.left) : null };
    }),
  );
  function open() {
    openUsage(app, key);
  }
</script>

{#if rows.length || accounts.allHidden || partsHere(app, 'usage').length}
  <!-- The whole card opens the full view for a pointer; its key is the way in for a keyboard and a screen reader. -->
  <div class="usage ucard" role="presentation" onclick={open}>
    <h5>
      {WU.card}
      <button class="ukey k" bind:this={key} aria-label={WU.open} data-tip={WU.open} aria-haspopup="dialog" aria-expanded={usagePop.open || app.sheet === 'usage'} onclick={(e) => { e.stopPropagation(); open(); }}>{shown === 'used' ? WU.used : WU.left}<Icon name="chevron-right" size={12} /></button>
    </h5>
    {#key shown}
    {#each rows as u (u.id)}
      {@const n = u.t && (shown === 'used' ? 100 - u.t.left : u.t.left)}
      <div class="u" class:first={!u.t} data-tip={u.t ? (u.t.window.group ? WU.groupTip(u.t.window) : u.t.window.model ? `${WU.short(u.t.window)} ${u.t.window.name}` : undefined) : u.tickets ? undefined : W.usageUnreadable}>
        <span class="un"><AgentIcon agentId={u.id} size={13} /><span class="ell">{u.name}</span>{#if u.tickets}<TicketCount count={u.tickets} />{/if}</span>
        {#if u.t}<span class="num mtx-{u.tone}"><Count text="{n}%" /><span class="uw">{WU.short(u.t.window)}</span></span><span class="bar"><b class="mt-{u.tone}" style:background-color={u.tone === "ok" ? agentColour(u.id) : undefined} style:width="{n}%"></b></span>{:else if !u.tickets}<span class="num nd">{WU.afterFirstRun}</span>{/if}
      </div>
    {/each}
    <AddonMeters mode="card" />
    {/key}
    <UsageFilter compact />
  </div>
{/if}
