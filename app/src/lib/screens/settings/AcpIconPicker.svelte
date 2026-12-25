<script lang="ts">
  import { onDestroy } from 'svelte';
  import { useApp } from '../../state/context';
  import { iconFromFile } from '../../ui/acp-icons.svelte';
  let { icon, busy = false, reading = $bindable(false), onPick }: {
    icon: string; busy?: boolean; reading?: boolean; onPick: (url: string) => void;
  } = $props();
  const app = useApp();
  let input: HTMLInputElement;
  let alive = true;
  onDestroy(() => { alive = false; });
  async function chooseIcon() {
    const file = input.files?.[0];
    if (!file || reading || busy) return;
    input.value = '';
    reading = true;
    try {
      const next = await iconFromFile(file);
      if (alive) onPick(next);
    } catch {
      if (alive) app.warn('Choose a PNG, JPEG or WebP image up to 5 MB.');
    } finally {
      reading = false;
    }
  }
</script>

<div class="icon-picker">
  <input hidden bind:this={input} type="file" accept="image/png,image/jpeg,image/webp" onchange={chooseIcon} />
  {#if icon}<img src={icon} alt="Agent icon preview" width="32" height="32" />{/if}
  <button type="button" class="btn k" disabled={reading || busy} onclick={() => input.click()}>{reading ? 'Reading…' : icon ? 'Change icon' : 'Choose icon'}</button>
  {#if icon}<button type="button" class="btn quiet k" disabled={reading || busy} onclick={() => onPick('')}>Use default</button>{/if}
  <small class="dim">On this device</small>
</div>
<style>
  .icon-picker { display:flex; flex-wrap:wrap; min-width:0; align-items:center; gap:6px; }
  .icon-picker input { display:none; }
</style>
