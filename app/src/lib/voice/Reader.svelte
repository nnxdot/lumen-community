<script lang="ts">
  // Read replies aloud (PLATFORM-22, Settings, General, Voice): each reply in the thread on screen is read as it
  // finishes, never one that had finished before the thread was opened. Off by default; nothing runs while off.
  import { useApp } from '../state/context';
  import { voice } from './voice.svelte';

  let { id }: { id: string } = $props();
  const app = useApp();
  const on = $derived(voice.prefs.read);
  // The replies already finished when the thread was opened, or when reading was turned on.
  let seen = new Set<string>();
  let primed = '';
  $effect(() => {
    if (!on) return void (primed = '');
    const d = app.detail;
    if (!d || d.id !== id || !d.loaded) return;
    const done = d.entries.filter((e) => e.type === 'agent' && e.state !== 'working');
    if (primed !== id) {
      primed = id;
      seen = new Set(done.map((e) => e.id));
      void voice.load();
      return;
    }
    for (const e of done) {
      if (seen.has(e.id)) continue;
      seen.add(e.id);
      if (e.type === 'agent' && e.state === 'done' && e.text.trim()) void voice.read(e.id, e.text);
    }
  });
</script>
