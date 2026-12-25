<script lang="ts">
  // Round 10 (lane r10-list; locked-2026-11-26/threads.png): the Threads place's filters as small chips: All,
  // Working, Waiting, then More, which holds Ready and Failed (five do not fit beside the project picker at the list's
  // 428 px). Each count is in its state's colour; a state with no threads keeps its chip, so the row never moves.
  // More shows the chosen one's name and count while Ready or Failed is chosen. A chip pressed again goes back to
  // All. Counts follow the project or machine chosen. Loaded when Threads first shows (places/lazy.svelte.ts), with
  // the chips' state rule (StateChips' stateOf), so neither is in the first script.
  import { DropdownMenu } from 'bits-ui';
  import { tick } from 'svelte';
  import { useApp } from '../state/context';
  import { stateOf } from '../screens/StateChips.svelte';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import Count from '../ui/Count.svelte';
  import { W, n0 } from '../words';
  import { WL } from '../words-lists';
  import { WPL } from './words-places';
  import type { ThreadState } from '../state/buckets';

  const app = useApp();
  app.stateOf = stateOf;
  // Round 23: the shells read through peekShells (one dependency, not one on each shell); the filter passes() reads
  // read here.
  const counts = $derived.by(() => {
    const all = app.all;
    void app.filter;
    return app.peekShells(() => tally(all));
  });
  function tally(all: string[]) {
    const n: Record<ThreadState | 'all', number> = { all: 0, working: 0, waiting: 0, ready: 0, failed: 0 };
    for (const id of all) {
      if (!app.passes(id)) continue;
      const s = app.shells.get(id)!;
      if (s.archived) continue;
      n.all++;
      const k = stateOf(s);
      if (k) n[k]++;
    }
    return n;
  }
  const ALL: [ThreadState, string][] = [
    ['working', WL.stWorking],
    ['waiting', WL.stWaiting],
    ['ready', WL.stReady],
    ['failed', WL.stFailed],
  ];
  // Two states beside All, the rest in More; when long counts leave the row too little room (the worst case, a
  // narrow list), Waiting goes into More too, so nothing ever runs under the project picker.
  let tight = $state(false);
  const MAIN = $derived(ALL.slice(0, tight ? 1 : 2));
  const MORE = $derived(ALL.slice(tight ? 1 : 2));
  let first: HTMLButtonElement | undefined = $state();
  let full = 0;
  function fit() {
    const row = first?.closest<HTMLElement>('.pl-chips');
    if (!row) return;
    if (!tight) {
      full = row.scrollWidth;
      if (full > row.clientWidth + 1) tight = true;
    } else if (row.clientWidth >= full) tight = false;
  }
  // Measured when the counts change and when the row's width does; nothing runs otherwise.
  $effect(() => {
    void counts.all;
    void counts.working;
    void counts.waiting;
    tight = false;
    void tick().then(fit);
  });
  $effect(() => {
    const row = first?.closest<HTMLElement>('.pl-chips');
    if (!row) return;
    const ro = new ResizeObserver(() => fit());
    ro.observe(row);
    return () => ro.disconnect();
  });
  const pick = (k: ThreadState | null) => (app.threadState = k && app.threadState === k ? null : k);
  const inMore = $derived(MORE.find(([k]) => k === app.threadState));
  let open = $state(false);
</script>

<button class="pl-chip k" bind:this={first} class:on={!app.threadState} aria-pressed={!app.threadState} onclick={() => pick(null)}>{W.all}{#if counts.all}<span class="pl-cn"><Count text={n0(counts.all)} /></span>{/if}</button>
{#each MAIN as [k, label] (k)}
  <button class="pl-chip k" class:on={app.threadState === k} aria-pressed={app.threadState === k} data-tip="{WL.byState} {label.toLowerCase()}" onclick={() => pick(k)}>{label}{#if counts[k]}<span class="pl-cn ct-{k}"><Count text={n0(counts[k])} /></span>{/if}</button>
{/each}
<Menu label={inMore ? `${WPL.more}: ${inMore[1]}` : WPL.more} cls="pl-chip k pl-morek{inMore ? ' on' : ''}" align="start" bind:open>
  {#snippet button()}{#if inMore}{inMore[1]}{#if counts[inMore[0]]}<span class="pl-cn ct-{inMore[0]}">{n0(counts[inMore[0]])}</span>{/if}{:else}{WPL.more}{/if}<Icon name="chevron-down" size={13} />{/snippet}
  {#each MORE as [k, label] (k)}
    <DropdownMenu.CheckboxItem class="pi" checked={app.threadState === k} onCheckedChange={() => pick(k)}>
      <span class="pl-ck">{#if app.threadState === k}<Icon name="check" size={14} />{/if}</span><span class="sp">{label}</span>{#if counts[k]}<span class="pl-cn ct-{k}">{n0(counts[k])}</span>{/if}
    </DropdownMenu.CheckboxItem>
  {/each}
</Menu>
