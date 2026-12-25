<script lang="ts">
  // Round 26, lane boat (drawing 5-boat): under the step that started or first opened a sandbox, its card: the mark, its
  // name, its size, how long it has run and what it has cost, with Desktop and Stop while it runs. boat streams a
  // desktop only as a live video stream (WebRTC), nothing cheap to draw here, so the card has no picture of it.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { boatOf } from './store.svelte';
  import BoatKeys from './BoatKeys.svelte';
  import BoatParts from './BoatParts.svelte';
  import { cardLine } from './lines';
  import './boat.css';

  let { threadId, stepId }: { threadId: string; stepId: string } = $props();
  const app = useApp();
  const st = boatOf(app);
  $effect(() => st.hold());
  const sb = $derived(st.openedAt(threadId, stepId));
  let asking = $state(false);
</script>

{#if sb}
  <div class="bt-card" class:off={!sb.running} class:asking role="group" aria-label={sb.name} data-boat={sb.id}>
    <span class="bt-cic" aria-hidden="true"><Icon name="boat" size={18} /></span>
    <span class="bt-cw">
      <b class="ell bidi">{sb.name}</b>
      <span class="bt-cm"><BoatParts line={cardLine(sb, app.minute)} /></span>
    </span>
    <BoatKeys {sb} onasking={(v) => (asking = v)} />
  </div>
{/if}
