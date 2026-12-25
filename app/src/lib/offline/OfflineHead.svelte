<script lang="ts">
  // Round 26 (Sam's 33, drawing r26-notes/3-phone-offline.html): the line under a thread's title while its computer
  // is away (offline/reach.ts): "Offline" in amber in place of the thread's state, then the project and the agent, as
  // phone/BarState.svelte says them otherwise.
  import { useApp } from '../state/context';
  import StateLabel from '../ui/StateLabel.svelte';
  import { dot } from '../words';
  import { WC26 } from '../words-r26-composer';

  let { id }: { id: string } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const rest = $derived(dot(app.project(s?.projectId)?.name, s ? app.agentName(s.agentId) : undefined));
</script>

<small class="bst ell ofh" data-offline="head"><StateLabel kind="waiting" word={WC26.offline} />{#if rest}{' · '}<span class="bidi">{rest}</span>{/if}</small>
