<script lang="ts">
  // Settings → General → Ready for review (round 20, lane readyview): what a thread that is ready for review opens
  // to on this device, Thread (the default), Changes, Commits or Checks (ready-opens.ts). This device's own, so it shows
  // without the engine. Drawn with General's own row (PickRow: a menu on a computer, a row that opens a sheet on a
  // phone and the Fold), its one line of help what the choice does. Commits and Checks are offered only on a computer,
  // where the review has those tabs.
  import { useApp } from '../../state/context';
  import PickRow, { type Pick } from './PickRow.svelte';
  import { readyChoices, type ReadyOpens } from '../../state/ready-opens';
  import { readyPref, setReadyPref } from '../../state/ready-pref.svelte';
  import { WRV } from './words-readyview';
  import { WSH } from './words-r23s-shell';

  /** Round 23 (Threads): a row of "Around a thread"'s card, no heading or card of its own. */
  let { bare = false }: { bare?: boolean } = $props();

  const app = useApp();
  const chosen = $derived(readyPref.v);
  const options = $derived<Pick[]>(readyChoices(app.layout === 'computer', chosen).map((v) => ({ id: v, label: WRV.choice[v], sub: WRV.what[v] })));
  const help = $derived(app.layout === 'computer' || (chosen !== 'commits' && chosen !== 'checks') ? WRV.help[chosen] : WRV.onlyComputer);
</script>

{#if bare}
  <PickRow label={WSH.readyLabel} {help} value={WRV.choice[chosen]} options={options} chosen={chosen} onPick={(v) => setReadyPref(v as ReadyOpens)} />
{:else}
  <h4 class="hd">{WRV.head}</h4>
  <div class="card">
    <PickRow label={app.layout === 'computer' ? WRV.label : WRV.labelShort} {help} value={WRV.choice[chosen]} options={options} chosen={chosen} onPick={(v) => setReadyPref(v as ReadyOpens)} />
  </div>
{/if}
