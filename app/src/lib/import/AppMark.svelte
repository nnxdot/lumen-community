<script lang="ts">
  // The mark of an app an import reads (IMPORT.md): an agent's own mark for Claude Code, Codex, OpenCode and Pi (as
  // everywhere, through AgentIcon), Lumen's mark for old Lumen, and a plain icon for T3 Code, which has no mark here.
  import AgentIcon from '../ui/AgentIcon.svelte';
  import Icon from '../ui/Icon.svelte';
  import Mark from '../ui/Mark.svelte';
  import type { ImportApp } from '../protocol/types-import';

  let { app, size = 18 }: { app: ImportApp; size?: number } = $props();
</script>

<span class="impm" style:width="{size}px" style:height="{size}px" aria-hidden="true">
  {#if app === 'lumen'}<Mark size={size} />{:else if app === 't3code'}<Icon name="messages-square" size={size - 2} />{:else}<AgentIcon agentId={app} {size} />{/if}
</span>
