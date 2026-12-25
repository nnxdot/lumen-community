<script lang="ts">
  // Round 14 (lane r14-thread, 25; drawing r14-major/p-ques.png): a question with one answer, answered with one click.
  // Each choice is a key of its own: pressed, or its number pressed (1 to 9, keys.ts), and the answer goes; there is no
  // radio and no Send answer. Skip at the right. The message box under the thread is the answer in her own words (its
  // placeholder says so, Composer.svelte), so there is no second field. The same on a computer, a phone and the Fold.
  import type { QuestionPending } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { skip } from '../cards/qstate.svelte';
  import { WK } from '../../words-cards';
  import { WC14 } from '../compose/words-r14';

  let { id, pd }: { id: string; pd: QuestionPending } = $props();
  const app = useApp();
  const name = $derived(app.agentName(app.shells.get(id)?.agentId));
  const touch = $derived(app.layout !== 'computer');
  const hint = $derived(!pd.choices.length ? (pd.allowText ? WC14.wordsBelow : '') : touch ? WC14.howTap(!!pd.allowText) : WC14.howClick(pd.choices.length, !!pd.allowText));
  /** The one being sent, so a second press of it, or of another, waits for the answer. */
  let going = $state<string | null>(null);
  async function choose(choiceId: string) {
    if (going || app.pendingOf(id)?.id !== pd.id || app.sel !== id) return;
    going = choiceId;
    try {
      await app.answer(choiceId);
    } finally {
      going = null;
    }
  }
</script>

<p class="r10q bidi">{pd.text}</p>
{#if pd.choices.length}
  <div class="r10qk" role="group" aria-label={pd.text}>
    {#each pd.choices as c, n (c.id)}
      <button class="r10qc k" class:going={going === c.id} aria-busy={going === c.id} aria-keyshortcuts={!touch && n < 9 ? 'Control+Shift+' + (n + 1) : undefined} aria-disabled={!!going && going !== c.id} onclick={() => choose(c.id)}>
        {#if !touch && n < 9}<span class="r10qn" aria-hidden="true">{n + 1}</span>{/if}
        <span class="r10ot"><b class="bidi">{c.title}</b>{#if c.detail}<small class="bidi">{c.detail}</small>{/if}</span>
        <Icon name="chevron-right" size={16} class="r10qa" />
      </button>
    {/each}
  </div>
{/if}
<div class="r10qh">
  <p>{hint}</p>
  <button class="r10skip k" disabled={!!going} data-tip={WK.skipTip(name)} onclick={() => skip(app, id, pd)}>{WK.skip}</button>
</div>
