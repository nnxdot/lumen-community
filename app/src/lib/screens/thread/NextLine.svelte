<script lang="ts">
  // Round 26 (item 11, drawing 1-notice-head.html, choice A): nothing floats over the thread. Once she answered here,
  // and only while another thread needs her, one line above the message box names it ("Certael wants to run npm
  // test") and opens it; the head's arrow is the way back to the inbox. Lane composer mounts it above the box
  // (docs/reports/R26-THREAD.md, "Needs from another lane"); phone/PNextPill.svelte draws it until then.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { W, kindWord } from '../../words';
  import { goNext } from '../../phone/actions';
  import { records } from './records.svelte';
  import { nextWords } from './next';
  import { WR26 } from '../../words-r26-thread';

  let { id }: { id: string } = $props();
  const app = useApp();
  const mine = $derived(app.detail?.id === id && app.detail.pending.length > 0);
  const answered = $derived(!!app.answers.get(id)?.next || !!records.get(id)?.length);
  const next = $derived(answered && !mine ? app.nextNeed(id) : undefined);
  const ns = $derived(next ? app.shells.get(next) : undefined);
  const w = $derived(ns ? nextWords(app.agentName(ns.agentId), ns.attention, (a, t) => W.askCard(a, t), (a, k) => WR26.nextNeeds(a, kindWord(k))) : null);
</script>

{#if next && w}
  <button class="nxl k" data-beam-skip aria-label={WR26.openNext(w.lead + (w.what ? ` ${w.what}` : ''))} onclick={() => goNext(app, next)}>
    <Icon name="inbox" size={15} /><span class="nxw"><span class="nxa">{w.lead}</span>{#if w.what}{' '}<span class="nxo mono bidi">{w.what}</span>{/if}</span><Icon name="chevron-right" size={15} />
  </button>
{/if}

<style>
  /* One line on the amber ground of what waits on her (the drawing's "next" line), as wide as the box, 36 px tall
     (44 to a finger). */
  .nxl {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    min-height: 36px;
    margin: 0 0 8px;
    padding: 0 10px 0 12px;
    border-radius: var(--radius-12);
    background: var(--color-amberbg);
    color: var(--color-amber);
    font-size: 13.5px;
    font-weight: 600;
    text-align: left;
  }
  /* On a computer the box is at most 640 px in the middle of the pane (styles/inbox.css `.comp`): the line as wide. */
  :global(.cwrap) .nxl {
    max-width: 640px;
    margin: 0 auto 8px;
  }
  .nxl:active {
    transform: none;
  }
  .nxw {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .nxo {
    font-weight: 500;
    font-size: 12.5px;
    color: var(--color-tx);
  }
  @media (pointer: coarse) {
    .nxl {
      min-height: 44px;
      font-size: 14px;
    }
  }
  @media (hover: hover) and (pointer: fine) {
    .nxl:hover .nxa {
      text-decoration: underline;
      text-underline-offset: 3px;
    }
  }
</style>
