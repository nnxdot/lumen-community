<script lang="ts">
  // r17-steer: the small mark under a message the working agent took into its reply (Send now, the steer key):
  // "Steered in" with the time it took it. Its place in the conversation is where it went into the reply.
  import Icon from '../ui/Icon.svelte';
  import { WST } from '../words-steer';

  let { at, agent, unread = false }: { at: number; agent: string; unread?: boolean } = $props();
</script>

{#if unread}
  <div class="steered" role="note" data-tip={WST.unreadTip(agent)}><Icon name="clock" size={12} />{WST.unread(agent)}</div>
{:else}
  <div class="steered" role="note" aria-label={WST.steeredLabel(agent, at)} data-tip={WST.steeredTip(agent, at)}><Icon name="send" size={12} />{WST.steered}</div>
{/if}

<style>
  .steered {
    /* Match the queue controls plus the dashed bubble border they replace.
       Send now can swap the two rows without shifting the conversation. */
    margin-top: 6px;
    min-height: 30px;
    display: inline-flex;
    align-items: center;
    align-self: flex-end;
    gap: 4px;
    font-size: 12px;
    line-height: 16px;
    color: var(--color-m2);
  }
  :global(.ph) .steered {
    margin-top: 8px;
    min-height: 32px;
  }
</style>
