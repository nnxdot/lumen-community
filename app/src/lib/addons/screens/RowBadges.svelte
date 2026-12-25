<script lang="ts">
  // Round 19, lane addons-screens (ADDONS.md §3.1 badge): the short words an add-on's logic gives a thread, on its
  // Inbox row and its head; two at most, each named for its add-on. Only from add-ons shown on this device whose badge
  // part is active (never for a guest). Drawn from the badge events; nothing is asked here.
  import { useApp } from '../../state/context';
  import { addons, partsHere } from './live.svelte';
  import { WAS } from './words';
  import './badge.css';

  let { id }: { id: string } = $props();
  const app = useApp();
  const shown = $derived.by(() => {
    if (app.guest) return [];
    const keys = Object.keys(addons.badges);
    if (!keys.length) return [];
    const out: { k: string; text: string; tone: string; name: string }[] = [];
    const seen = new Set<string>();
    for (const { a } of partsHere(app, 'badge')) {
      if (seen.has(a.id)) continue;
      seen.add(a.id);
      const b = addons.badges[`${a.id}|${id}`];
      if (b) out.push({ k: a.id, text: b.text, tone: b.tone, name: a.name });
      if (out.length === 2) break;
    }
    return out;
  });
</script>

{#if shown.length}
  <span class="adbs">{#each shown as b (b.k)}<span class="adb t-{b.tone}" title={WAS.badge(b.name, b.text)} aria-label={WAS.badge(b.name, b.text)}>{b.text}</span>{/each}</span>
{/if}
