<script lang="ts">
  // Round 26 (lane inbox, Sam's 31; drawing r26-notes/2-inbox.html, B): a group's head in the Inbox, on a computer, a
  // phone and the Fold. Its word and its count, then the hairline to the edge. Done folds: its chevron turns, and a
  // press (or Enter) opens and closes it.
  // Round 27 (lane lists, Sam's 75; drawing r27-notes/8-inbox-no-changed.html, A, with no Mark read at all): the changed
  // threads keep their place, after Working and before Done, under no heading: only a little space where it was. A
  // thread she hasn't read keeps its blue dot, so the dot is what says it changed.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { n0 } from '../words';
  import { WR26 } from '../words-r26-inbox';
  import { DONE_FOLD, type Group } from './groups';
  import './groups.css';
  import './grouping.css';

  let { g, n, open, phone = false }: { g: Group; n: number; open: boolean; phone?: boolean } = $props();
  const app = useApp();
  const fold = () => (app.flipped.has(DONE_FOLD) ? app.flipped.delete(DONE_FOLD) : app.flipped.add(DONE_FOLD));
</script>

{#if g === 'done'}
  <button class="gh fold k r26g" class:shut={!open} data-g={g} aria-expanded={open} aria-label="{open ? WR26.hideDone : WR26.showDone}, {n0(n)}" onclick={fold}>
    <!-- The word first, so a look that styles a head's first word (Phosphor's capitals) styles this one too; the
         chevron last, at the head's right end as every fold's is (Sam's 122, groups.css). -->
    <span class="ell">{WR26.group.done}</span><span class="gn">{n0(n)}</span><Icon name="chevron-down" size={phone ? 15 : 14} class="fch" />
  </button>
{:else if g === 'changed'}
  <div class="r27gap" data-g={g} aria-hidden="true"></div>
{:else}
  <div class="gh r26g" data-g={g} role="heading" aria-level="3">
    <span class="ell">{WR26.group[g]}</span><span class="gn">{n0(n)}</span>
  </div>
{/if}
