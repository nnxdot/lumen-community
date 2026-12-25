<script lang="ts">
  // A state's tinted label (POLISH.md 1, noted 2026-11-24): Asks to run, Asks you, Ready for review, Failed, Running,
  // Working, Finished. The words are STATE_WORDS in words.ts, the same on every device; the tone gives the colour.
  // 11 px, weight 600, line height 17, padding 0 6, radius 5. A row puts it before the rest of its second line.
  // `lead` goes before the word (a thread's head puts the oil's dot before "Working", R4-THREAD.md); `cls` adds a class.
  import type { Snippet } from 'svelte';
  import { STATE_TONE, STATE_WORDS, type LabelKind } from '../words';
  // 77: Running and Working shimmer under Effects: Full (ui/Shim.svelte), paused off screen.
  import Shim from './Shim.svelte';

  let { kind, word, lead, cls = '' }: { kind: LabelKind; word?: string; lead?: Snippet; cls?: string } = $props();
</script>

<span class="stl {STATE_TONE[kind]} {cls}">{@render lead?.()}{#if kind === 'running' || kind === 'working'}<Shim text={word ?? STATE_WORDS[kind]} />{:else}{word ?? STATE_WORDS[kind]}{/if}</span>
