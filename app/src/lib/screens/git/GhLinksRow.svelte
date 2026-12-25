<script lang="ts">
  // Round 16, lane ghlinks: Settings → General → Links, "GitHub links open: In Lumen / In the browser". This device's
  // own (as Open links in Lumen beside it), so it shows without the engine; In Lumen unless chosen otherwise. Drawn as
  // Effects' row is (its layout on a computer and on a finger).
  import PickRow from '../settings/PickRow.svelte';
  import { useApp } from '../../state/context';
  import { ghLinks, setGhLinks } from './gh-links.svelte';
  import { WGL } from './words-ghlinks';

  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  const how = $derived(touch ? 'touch' : app.os === 'mac' ? 'mac' : 'pc');
  const CHOICES = ['lumen', 'browser'] as const;
  const now = $derived(ghLinks.inLumen ? 'lumen' : 'browser');
  const name = (c: (typeof CHOICES)[number]) => (c === 'lumen' ? WGL.inLumen : WGL.inBrowser);
  function arrows(e: KeyboardEvent) {
    if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(e.key)) return;
    e.preventDefault();
    const next = now === 'lumen' ? 'browser' : 'lumen';
    setGhLinks(next === 'lumen');
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-v="${next}"]`)?.focus();
  }
</script>

{#if touch}
  <PickRow label={WGL.label} value={name(now)} options={CHOICES.map(id => ({id, label:name(id)}))} chosen={now} onPick={id => setGhLinks(id === 'lumen')} />
{:else}
<div class="srow fxrow ghlrow">
  <span class="sl" id="ap-ghl">{WGL.label}<small id="ap-ghl-does">{WGL.help(how)}</small></span>
  <span class="seg3" role="radiogroup" aria-labelledby="ap-ghl" aria-describedby="ap-ghl-does" tabindex="-1" onkeydown={arrows}>
    {#each CHOICES as c (c)}
      <button class="k" role="radio" data-v={c} tabindex={now === c ? 0 : -1} class:on={now === c} aria-checked={now === c} onclick={() => setGhLinks(c === 'lumen')}>{name(c)}</button>
    {/each}
  </span>
</div>
{/if}
