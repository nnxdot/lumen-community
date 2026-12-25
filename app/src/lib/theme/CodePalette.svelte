<script lang="ts">
  import { palette, chooseCodePalette } from './palette.svelte';
  import { MAX_THEME } from './vscode';
  import Icon from '../ui/Icon.svelte';
  let expanded = $state(false);
  let file = $state<HTMLInputElement>();
  let error = $state('');
  async function load() {
    if (!file) return;
    const f = file.files?.[0];
    if (!f) return;
    file.value = '';
    error = '';
    try {
      if (f.size > MAX_THEME) throw Error('Choose a theme under 2 MB.');
      chooseCodePalette(await f.text(), f.name);
    } catch (e) { error = String(e instanceof Error ? e.message : e); }
  }
</script>

<div class="code-colours">
  <button class="palette-key k" aria-expanded={expanded} onclick={() => expanded = !expanded}>
    <span>Editor and terminal colours</span>
    <span class="sample" aria-hidden="true">
      {#each [palette.current?.editor.kw ?? 'var(--color-acc)', palette.current?.editor.str ?? 'var(--color-m1)', palette.current?.terminal.foreground ?? 'var(--color-m2)'] as colour}
        <i style:background={colour}></i>
      {/each}
    </span>
    <span class="ell bidi">{palette.current?.name || 'Match Lumen'}</span>
    <Icon name={expanded ? 'chevron-up' : 'chevron-down'} size={13} />
  </button>
  {#if expanded}
    <div class="palette-tools">
      <input type="file" hidden bind:this={file} accept=".json,.jsonc" onchange={load} />
      <small>Use a VS Code colour theme on this device (.json or .jsonc).</small>
      {#if palette.current}
        <button class="lk k" onclick={() => { chooseCodePalette(); error = ''; }}>Restore Lumen colours</button>
      {/if}
      <button class="btn out sm k" onclick={() => file?.click()}>Import VS Code theme…</button>
      {#if error}<p role="alert">{error}</p>{/if}
    </div>
  {/if}
</div>
<style>
  .code-colours { border-top: 1px solid var(--color-line); }
  .palette-key, .palette-tools { display: flex; align-items: center; gap: 9px; padding: 12px 16px; width: 100%; text-align: start; }
  .palette-key:hover { background: var(--color-key-soft-hov); }
  .palette-key > :first-child { margin-right: auto; }
  .ell { min-width: 0; max-width: 38%; font-size: 13px; color: var(--color-m1); }
  .sample { display: flex; gap: 3px; }
  i { width: 8px; height: 13px; border-radius: var(--radius-3); box-shadow: inset 0 0 0 1px var(--color-line); }
  .palette-tools { flex-wrap: wrap; padding-top: 0; }
  small { flex: 1 1 180px; color: var(--color-m1); font-size: 12px; }
  p { flex-basis: 100%; }
</style>
