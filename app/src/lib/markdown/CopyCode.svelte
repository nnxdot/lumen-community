<script lang="ts">
  import { onDestroy } from 'svelte';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  let { text }: {text:string} = $props();
  const app = useApp();
  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout>;
  onDestroy(()=>clearTimeout(timer));
  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      clearTimeout(timer);
      copied=true;
      timer=setTimeout(()=>copied=false,1500);
    } catch {app.warn('Could not copy code');}
  }
</script>
<button type="button" class="copy39 k" class:copied aria-label={copied?'Copied':'Copy code'} onclick={copy}>
  <span class="copy-label"><Icon name="copy" size={15}/>Copy</span>
  <span class="copy-label success"><Icon name="check" size={15}/>Copied</span>
  <span class="sr" aria-live="polite">{copied?'Copied':''}</span>
</button>

<style>
  button.copy39.k { display:grid; }
  .copy-label { grid-area:1/1; display:flex; gap:5px; justify-content:center; align-items:center; }
  .success, .copied .copy-label:not(.success) { opacity:0; }
  .copied .success { opacity:1; }
  @media (prefers-reduced-motion:no-preference) {
    :global(:root:not([data-effects="off"])) .copy-label { transition:opacity 220ms ease; }
  }
</style>
