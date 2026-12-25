<script lang="ts">
  import type { AgentEntry } from '../../protocol/types';
  import { W } from '../../words';

  let { e, cause }: { e?: AgentEntry; cause?: string } = $props();
  const failure = $derived(e?.failure);
  const message = $derived(failure && failure.message !== cause && !failure.log?.includes(failure.message) ? failure.message : undefined);
</script>

{#if failure && (message || failure.log?.length || failure.exitCode !== undefined)}
  <details class="failure-details">
    <summary class="k">Details</summary>
    <div class="log">
      {#if message}<div>{message}</div>{/if}
      {#if failure.exitCode !== undefined}<div>{W.exit(failure.exitCode)}</div>{/if}
      {#each failure.log ?? [] as line, i (i)}
        <div class:bad={/FAILED|error|エラー/i.test(line)}>{line || ' '}</div>
      {/each}
    </div>
  </details>
{/if}

<style>
  summary { padding:8px 12px; color:var(--color-m1); cursor:pointer; }
  :global(.ph) summary { min-height:44px; }
  .log { max-height:30dvh; overflow:auto; user-select:text; }
</style>
