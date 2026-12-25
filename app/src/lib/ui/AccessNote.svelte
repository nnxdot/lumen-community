<script lang="ts">
  // The note beside an access level for an agent that cannot be held to what the level means.
  // AGENTS-B.md: where the engine gives its own words for the level (feature `access-notes`: Muse, Antigravity),
  // those are shown. AGENTS-A.md: otherwise the words come from the agent's access table (Cursor at Auto-edit,
  // OpenCode at Auto: "Cursor runs commands without asking at this level."). With `card`, every such level of the
  // agent at once, for its card in Settings; `menu` is the foot of the composer's access menu.
  import type { Access, Agent } from '../protocol/types';
  import { heldNote, unaskedLevels } from '../agents-a';
  import { useApp } from '../state/context';
  import Icon from './Icon.svelte';
  import './access-note.css';

  let { agent, access, card = false, menu = false }: { agent: Agent | undefined; access?: Access; card?: boolean; menu?: boolean } = $props();
  const app = useApp();
  const told = $derived(!card && access && app.has('access-notes') ? agent?.accessNotes?.[access] : undefined);
  const note = $derived(told ? undefined : card ? (agent ? unaskedLevels(agent) : undefined) : heldNote(agent, access));
</script>

{#if told}
  <p class="anote" class:inmenu={menu} role="note" data-access-note={access}><Icon name="ban" size={13} /><span>{told}</span></p>
{:else if note}
  <p class="accnote" class:oncard={card} role="note"><Icon name="shield-alert" size={13} /><span>{note}</span></p>
{/if}

<style>
  .accnote {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    margin: 0;
    padding: 6px 10px 8px;
    max-width: 280px;
    font-size: 12px;
    line-height: 16px;
    color: var(--color-m1);
  }
  .accnote :global(svg) {
    flex: none;
    margin-top: 1px;
    color: var(--color-amberlab);
  }
  /* On an agent's card in Settings: under its head, as the card's own notes are (settings.css .snote). */
  .accnote.oncard {
    padding: 0 12px 10px;
    max-width: none;
    font-size: 12.5px;
  }
</style>
