<script lang="ts">
  // Round 26, lane boat (drawing 5-boat, "3. In the list"): in a list row's second line, the mark and the name of the
  // sandbox its agent is in. Nothing when the add-on is off or the agent is in none.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { boatOf } from './store.svelte';
  import { WB } from '../words-r26-boat';
  import './boat.css';

  let { threadId }: { threadId: string } = $props();
  const app = useApp();
  const st = boatOf(app);
  $effect(() => st.hold());
  const sb = $derived(st.forThread(threadId));
</script>

{#if sb}<span class="bt-rowm" class:off={!sb.running} data-boat={sb.id}><Icon name="boat" size={13} /><span class="ell bidi" aria-label={WB.inIt(sb.name)}>{sb.name}</span></span>{/if}
