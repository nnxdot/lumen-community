<script lang="ts" module>
  import type { Access } from '../protocol/types';
  /** Each access level's icon and tone (POLISH.md 8 and 48): Plan blue with an eye, Auto-edit amber with a pencil,
   *  Auto green with a bolt, Full access red with an open lock. */
  export const ACCESS_LOOK: Record<Access, { icon: string; tone: 'plan' | 'edit' | 'auto' | 'full' }> = {
    plan: { icon: 'eye', tone: 'plan' },
    acceptEdits: { icon: 'pencil', tone: 'edit' },
    auto: { icon: 'zap', tone: 'auto' },
    fullAccess: { icon: 'lock-open', tone: 'full' },
  };
</script>

<script lang="ts">
  // An access level as a chip in its colour (8, 48): tinted at rest, filled with its colour when chosen (on). The
  // icon alone in its colour, for a menu row or the footer, is `plain`. Used by New thread, the composer, the footer
  // and Settings (the lanes that follow apply it there).
  import Icon from './Icon.svelte';
  import { accessName } from '../words';

  let { access, on = false, plain = false, size = 13 }: { access: Access; on?: boolean; plain?: boolean; size?: number } = $props();
  const look = $derived(ACCESS_LOOK[access] ?? ACCESS_LOOK.acceptEdits);
</script>

{#if plain}
  <span class="acl lv-{look.tone}"><Icon name={look.icon} {size} />{accessName(access)}</span>
{:else}
  <span class="acc-chip lv-{look.tone}" class:on><Icon name={look.icon} {size} />{accessName(access)}</span>
{/if}
