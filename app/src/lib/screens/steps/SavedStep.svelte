<script lang="ts">
  import type { Step } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import { W } from '../../words';
  import { thinkingOf, thoughtParas } from './thought';

  let { tid, entry, step }: { tid: string; entry: string; step: Step } = $props();
  const app = useApp();
  let attempt = $state(0);
  // This component only exists while the detail is open. A replacement
  // request supersedes an old one, including on a change of conversation.
  const pending = $derived.by(() => {
    void attempt;
    return app.engine.call('thread.step', { id: tid, entryId: entry, stepId: step.id });
  });
</script>

{#await pending}
  <span role="status">Loading…</span>
{:then full}
  {#if full.kind === 'think'}
    {#each thoughtParas(thinkingOf(full)) as q, k (k)}<p class:tht={q.title}>{q.v}</p>{/each}
  {:else}
    {full.output?.join('\n')}
  {/if}
{:catch}
  <span>Couldn’t load step details.</span>
  <button class="lk k" onclick={() => attempt++}>{W.retry}</button>
{/await}
