<script lang="ts">
  // What stands beside an agent's or a bot's name (ICONS.md): an agent's own mark at `size` (AgentIcon), or a bot's
  // round face at `face` (Face, with the oil's ring while it writes). The bot label is the caller's to add.
  import { useApp } from '../state/context';
  import AgentIcon from './AgentIcon.svelte';
  import Face, { type FaceSize } from './Face.svelte';

  let { agentId, size = 13, face = 'mini', live = false, seed = '' }: { agentId: string | undefined; size?: number; face?: FaceSize; live?: boolean; seed?: string } = $props();
  const app = useApp();
  const f = $derived(app.face(agentId));
</script>

{#if app.isBot(agentId)}<Face size={face} mark={f.mark} colour={f.colour} {live} {seed} />{:else}<AgentIcon {agentId} {size} />{/if}
