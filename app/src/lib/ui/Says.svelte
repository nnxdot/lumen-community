<script lang="ts">
  // The agent's own words on a request, a question or a failure, read as the agent speaking (POLISH.md 42): a quote on
  // the pale purple with its 3 px left edge, headed by the agent's mark (a bot's face) and "Codex says".
  import { useApp } from '../state/context';
  import AgentPic from './AgentPic.svelte';
  import { WR } from '../words';

  let { agentId, text, marks = true }: { agentId: string | undefined; text: string; marks?: boolean } = $props();
  const app = useApp();
</script>

<div class="says">
  <div class="says-h"><AgentPic {agentId} size={14} face="mini" />{WR.says(app.agentName(agentId))}</div>
  <p class="says-t">{marks ? `"${text}"` : text}</p>
</div>
