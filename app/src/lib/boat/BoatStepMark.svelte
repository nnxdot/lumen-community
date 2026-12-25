<script lang="ts">
  // Round 26, lane boat (drawing 5-boat): after a step that ran inside a sandbox, its mark and its name.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { boatOf } from './store.svelte';
  import { WB } from '../words-r26-boat';
  import './boat.css';

  let { threadId, stepId }: { threadId: string; stepId: string } = $props();
  const app = useApp();
  const st = boatOf(app);
  $effect(() => st.hold());
  const sb = $derived(st.stepIn(threadId, stepId));
</script>

{#if sb}<span class="bt-in" data-boat={sb.id}><Icon name="boat" size={13} /><span class="ell bidi" aria-label={WB.inIt(sb.name)}>{sb.name}</span></span>{/if}
