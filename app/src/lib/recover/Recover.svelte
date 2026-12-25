<script module lang="ts">
  // Round 16 (recover): an error boundary for one part of the app (a Settings page, a pane, a card). A part that throws
  // while it draws, or in one of its effects, shows a small notice in its own place, "This part didn't load", with
  // Try again (that part alone is drawn again) and Copy details; the rest of the app goes on. Before, one such error
  // with no boundary above it stopped the whole page from updating.
  declare const __LUMEN_TAURI__: boolean;
  const TAURI_BUILD = typeof __LUMEN_TAURI__ !== 'undefined' && __LUMEN_TAURI__;

  /** The checks break a part on purpose (`window.__lumenBreak`, a Set of part names); never in the app's own build. */
  function broken(name: string): boolean {
    if (TAURI_BUILD || typeof window === 'undefined') return false;
    const b = (window as unknown as { __lumenBreak?: Set<string> }).__lumenBreak;
    return !!b && (b.has(name) || b.has('*'));
  }
  function breakNow(name: string): never {
    throw new Error(`a part broken on purpose: ${name}`);
  }
</script>

<script lang="ts">
  import './recover.css';
  import type { Snippet } from 'svelte';
  import { noteRecovered } from './log';
  import { inTauri } from '../engine/in-tauri';
  import { invoke } from '../shell/invoke';
  import { W } from '../words';

  // `fill`: the part fills its place (the conversation, a pane): the notice is centred in that room, so what is beside
  // it (the message box under the conversation) stays where it was.
  let { name, children, small = false, fill = false }: { name: string; children: Snippet; small?: boolean; fill?: boolean } = $props();

  const why = (e: unknown) => String((e as Error)?.message ?? e).split('\n')[0].slice(0, 200) || 'an error with no words';
  // Lane join: the notice and its words are a module of their own (RecoverNotice.svelte), loaded when a part first
  // fails, so they stay out of a computer's first script. Its sentence for Health is the same as before.
  const notice = () => import('./RecoverNotice.svelte');
  function onerror(e: unknown) {
    // To the shell's log, as PaneFailed.svelte's `noteFailed` does (not imported: it brings the side chat's words into
    // a computer's first script).
    if (inTauri()) void invoke('ui_log', { line: `a part failed (${name}): ${String((e as Error)?.stack ?? e)}`.slice(0, 2000) }).catch(() => {});
    void import('./words-recover').then(({ WRC }) => noteRecovered(WRC.partDidnt(name, why(e))), () => noteRecovered(name));
  }
</script>

<svelte:boundary {onerror}>
  {#if broken(name)}{breakNow(name)}{/if}
  {@render children()}
  {#snippet failed(error, reset)}
    {#if fill}<div class="rcvfill">{@render shown(error, reset)}</div>{:else}{@render shown(error, reset)}{/if}
  {/snippet}
</svelte:boundary>

{#snippet shown(error: unknown, reset: () => void)}
  {#await notice() then m}
    <m.default {name} {error} {reset} {small} />
  {:catch}
    <!-- The notice's own module didn't load: still a way to draw the part again. -->
    <div class="rcv small" role="alert" data-part={name}><button class="btn out k" onclick={() => reset()}>{W.retry}</button></div>
  {/await}
{/snippet}
