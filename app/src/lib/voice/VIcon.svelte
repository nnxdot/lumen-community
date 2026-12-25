<script lang="ts">
  // Voice's own icons (round 14, lane solar: Solar Bold Duotone, voice/icons-voice.ts made by tools/icons.mjs), kept
  // out of the app's first script as "v-" names; the app's own for any other name.
  import Icon from '../ui/Icon.svelte';
  import './icons-voice';
  const MINE = new Set(['mic-off', 'volume-2', 'volume-x', 'phone', 'hangup']);
  let { name, size = 16, class: cls = '' }: { name: string; size?: number; class?: string } = $props();
</script>

<Icon name={MINE.has(name) ? `v-${name}` : name} {size} class={cls} />
