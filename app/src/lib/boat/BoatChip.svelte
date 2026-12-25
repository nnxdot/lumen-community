<script lang="ts">
  // Round 26, lane boat (drawing 5-boat, "1. In the thread"): in a thread's head, the sandbox its agent is in: the
  // mark, its name and a dot for its state (green while it runs). Nothing when the add-on is off or the agent is in none.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { boatOf } from './store.svelte';
  import { WB, stateWord } from '../words-r26-boat';
  import './boat.css';

  let { threadId, compact = false }: { threadId: string | undefined; compact?: boolean } = $props();
  const app = useApp();
  const st = boatOf(app);
  $effect(() => st.hold());
  const sb = $derived(st.forThread(threadId));
</script>

{#if sb}
  {@const word = stateWord(sb.state, sb.running)}
  <span class="bt-chip" class:off={!sb.running} class:compact role="img" aria-label={WB.chip(sb.name, word)} data-tip={WB.chip(sb.name, word)} data-boat={sb.id}>
    <Icon name="boat" size={15} />
    {#if !compact}<span class="ell bidi">{sb.name}</span>{/if}
    <i class="bt-dot" class:off={!sb.running} aria-hidden="true"></i>
  </span>
{/if}
