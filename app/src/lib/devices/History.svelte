<script lang="ts">
  // The set's history (docs/JOIN.md, CONNECT-29): who added, removed and renamed what, newest first, from the list's
  // own signed statements; each removal says which computers of the set have heard it and which haven't yet
  // (CONNECT-62). Read when Devices opens and again when the set changes (its event); no timer.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import type { HistoryEntry } from '../protocol/types';
  import { age } from '../time';
  import { WJ } from '../words-join';
  import '../account/join.css';

  const app = useApp();
  const FIRST = 8;
  let entries = $state.raw<HistoryEntry[] | null>(null);
  let all = $state(false);
  // The set's state changes (a member came or went, or a computer said it heard a removal): read it again.
  $effect(() => {
    void app.set;
    void app.engine
      .call('set.history', {})
      .then((h) => (entries = h.entries))
      .catch(() => (entries = null));
  });
  const names = $derived(new Map((app.set?.members ?? []).map((m) => [m.id, m.name])));
  const shown = $derived(entries ? (all ? entries : entries.slice(0, FIRST)) : []);
  const icon = (e: HistoryEntry) => (e.kind === 'remove' ? 'circle-x' : e.kind === 'name' ? 'pencil' : e.member.kind === 'computer' ? 'laptop' : 'smartphone');
  function heard(e: HistoryEntry): { text: string; late: boolean } | null {
    if (!e.heard) return null;
    const n = e.heard.yes.length + e.heard.notYet.length;
    if (!e.heard.notYet.length) return { text: WJ.heardAll(n), late: false };
    const late = e.heard.notYet.map((id) => names.get(id) ?? id);
    return { text: `${WJ.heardSome(e.heard.yes.length, n)} · ${WJ.notYet(late)}`, late: true };
  }
</script>

{#if entries}
  <h4 class="hd">{WJ.history}</h4>
  <p class="snote out">{WJ.historyNote}</p>
  <div class="card jhist" data-history>
    {#each shown as e (e.id)}
      {@const h = heard(e)}
      <div class="hrow" data-kind={e.kind}>
        <Icon name={icon(e)} size={15} />
        <span class="hbody">
          <b class="bidi">{WJ.line(e)}</b>
          {#if h}<small class:notyet={h.late} data-heard>{h.text}</small>{/if}
        </span>
        <span class="hwhen">{age(e.at, app.minute)}</span>
      </div>
    {:else}
      <div class="hrow"><span class="hbody"><small>{WJ.none}</small></span></div>
    {/each}
    {#if !all && entries.length > FIRST}
      <div class="hmore"><button class="lk k" onclick={() => (all = true)}>{WJ.more(entries.length - FIRST)}</button></div>
    {/if}
  </div>
{/if}
