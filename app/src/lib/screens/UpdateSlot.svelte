<script lang="ts">
  // UPDATES.md: the sidebar's place for the update line. Only this and the small store are in the first script; the
  // line itself, its words and the restart question load when there is something to say.
  import { useApp } from '../state/context';
  import { ups } from '../state/updates.svelte';

  const app = useApp();
  const st = $derived(app.has('updates') ? ups(app) : null);
  const s = $derived(st?.s ?? null);
  // R22: a plain ready offer is the update key's now (agents-there/UpdateKey.svelte, on a computer's list foot); the
  // line keeps what only it says (went back, what changed, the restart question and the wait), and the offer on a Fold.
  let { mode }: { mode: 'fold' | 'combined' | 'notice' } = $props();
  const show = $derived(!!s && ((mode === 'fold' && s.setUp && s.carrier === 'app' && s.phase === 'ready' && !!s.offer) || !!s.wentBack || !!s.changed || st!.asking || st!.waiting));
</script>

{#if show}{#await import('./UpdateLine.svelte') then M}<M.default {mode} />{/await}{/if}
