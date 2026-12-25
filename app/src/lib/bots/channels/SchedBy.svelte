<script lang="ts" module>
  // The bots' names, read once when a schedule first needs one (no store of the bots is loaded for it).
  const names = $state<Record<string, string>>({});
  let asked = false;
</script>

<script lang="ts">
  // Who made a schedule, or whose job each run is (PANELS-47, BOTS-16, docs/CHANNELS.md): a bot's name, or the thread
  // whose agent made it. Nothing for her own. `each`: the schedule's page, "Each run" as words. No stylesheet of its
  // own: it sits in the Schedules screens' own small text.
  import type { Schedule } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';

  let { s, each = false }: { s: Schedule; each?: boolean } = $props();
  const app = useApp();
  const botId = $derived(s.botId ?? (s.by === 'bot' ? s.byId : undefined));
  $effect(() => {
    if (botId && !names[botId] && !asked && app.has('bots')) {
      asked = true;
      void app.engine
        .call('bots.get', { peek: true })
        .then((r) => r.bots.forEach((b) => (names[b.id] = b.name)))
        .catch(() => {})
        .finally(() => (asked = false));
    }
  });
  const name = $derived((botId && names[botId]) || s.byName || (s.by === 'agent' ? 'a thread' : 'a bot'));
  const words = $derived(each ? `A job of ${name}, in its chat` : s.by === 'person' ? name : `by ${name}`);
</script>

{#if each || s.by !== 'person' || s.botId}
  <span class="chn-by" title={s.by === 'agent' ? `Made by the agent of “${s.byName ?? ''}”` : undefined}><Icon name={s.by === 'agent' ? 'message-square' : 'bot'} size={13} /> <span class="bidi">{words}</span></span>
{/if}
