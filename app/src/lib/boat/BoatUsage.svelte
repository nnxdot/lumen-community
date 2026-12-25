<script lang="ts">
  import { useApp } from '../state/context';
  import type { BoatState } from '../protocol/types-boat';
  import PercentRing from '../ui/PercentRing.svelte';
  import Icon from '../ui/Icon.svelte';
  import { WB, day, usd } from '../words-r26-boat';

  let { boat, role, onClose }: { boat?: BoatState | null; role?: 'menuitem'; onClose: () => void } = $props();
  const app = useApp();
  const plan = $derived(boat?.plan && boat.plan.hours > 0 ? boat.plan : undefined);
  const month = $derived(boat?.month);
  const wallet = $derived(boat?.walletDollars);
  const reset = $derived(plan?.resetsAt ?? month?.resetsAt);
  const pct = $derived(plan ? Math.max(0, Math.min(100, plan.remaining / plan.hours * 100)) : 0);
  const hours = new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 });
  let expanded = $state(false);
</script>

{#if plan || month || wallet !== undefined || app.has('addons')}
  <div class="bt-foot">
    {#if plan || month || wallet !== undefined}
      <button class="bt-usage k inset-row" {role} aria-expanded={expanded} onclick={() => expanded = !expanded}>
        {#if plan}
          <PercentRing {pct} label="Plan time left" />
          <span><b>Plan time left</b>{#if reset}<small>Resets {day(reset)}</small>{/if}</span>
        {:else if month}
          <span><b>{WB.usage}</b><small>{usd(month.used)}{#if month.of !== undefined} of {usd(month.of)}{/if}</small></span>
        {:else}
          <b>Boat usage</b>
        {/if}
        {#if wallet !== undefined}<span class="funds"><small>Wallet balance</small><b>{usd(wallet)}</b></span>{/if}
        <Icon name={expanded ? 'chevron-up' : 'chevron-down'} size={14} />
      </button>
      {#if expanded}
        <dl>
          {#if plan}
            <dt>Included time used</dt><dd>{hours.format(plan.hours - plan.remaining)} of {hours.format(plan.hours)} h</dd>
            <dt>Time left at default size</dt><dd>{hours.format(plan.remaining)} h</dd>
          {:else if reset}
            <dt>Resets</dt><dd>{day(reset)}</dd>
          {:else if !month}
            <dt>Plan usage unavailable</dt>
          {/if}
          {#if month}<dt>Value used this period</dt><dd>{usd(month.used)}</dd>{/if}
        </dl>
      {/if}
    {/if}
    {#if app.has('addons') && (expanded || (!month && !plan && wallet === undefined))}
      <button class="lk k bt-set" {role} onclick={() => (onClose(), app.openSettings('addons'))}>{WB.settings}</button>
    {/if}
  </div>
{/if}

<style>
  .bt-foot {
    background: color-mix(in srgb, var(--color-ask) 5%, var(--color-pop));
    border-top: 1px solid var(--color-rule);
    padding: 0 var(--bt-pad);
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .bt-usage.k { display: flex; align-items: center; gap: 9px; text-align: start; padding-block: 10px; min-height: 65px; white-space: normal; }
  .bt-usage > span { min-width: 0; }
  .bt-usage > span:nth-last-child(2) { margin-right: auto; }
  .bt-usage > span.funds { margin-right: 0; }
  small, dt { display: block; font-size: 11.5px; color: var(--color-m1); }
  .funds { margin-left: auto; text-align: end; }
  .funds b { font-size: 15px; }
  dl { display: grid; grid-template-columns: 1.2fr 1fr; gap: 5px; padding-bottom: 6px; }
  dd { text-align: end; }
  .bt-foot .bt-set.k { font-weight: 600; color: var(--color-m1); padding-block: 7px; }
  @container (max-width: 330px) { .bt-usage.k { gap: 5px; } }
</style>
