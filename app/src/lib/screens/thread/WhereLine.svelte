<script lang="ts">
  import { fields } from './fields.svelte';
  // Round 10 (lane r10-thread): the head of a thread's "…" menu on a computer: the computer it runs on and its branch,
  // which the request screen's agent line used to show and the bar has no room for. Words only; nothing to press.
  import { useApp } from '../../state/context';
  import { W, dot } from '../../words';

  let { id }: { id: string } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const m = $derived(app.machine(s?.machineId));
  const line = $derived(s ? dot(
    fields.agent ? app.agentName(s.agentId) : undefined,
    fields.model ? app.modelName(s.agentId, s.model) : undefined,
    fields.model ? s.effort : undefined,
    fields.tags ? s.tags?.map(t => '#' + t).join(' ') : undefined,
    fields.machine && m ? (m.self ? `${m.name}, ${W.sameNetwork}` : m.name) : undefined, fields.branch ? s.worktree?.branch ?? s.branch : undefined) : '');
</script>

{#if line}<div class="mh r10where bidi">{line}</div>{/if}
