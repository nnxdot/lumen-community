<script lang="ts">
  import Icon from '../../../ui/Icon.svelte';
  import { dragRegion } from '../../../shell/window.svelte';
  import { choices, providers, type Provider } from './model';
  import Browse from './Browse.svelte';
  import './connectors.css';

  let { back }: { back: () => void } = $props();
  let provider = $state<Provider>('gitlab');
</script>

<div class="ghbar" data-tauri-drag-region={dragRegion}>
  <button class="ib k" aria-label="Back to Review" onclick={back}><Icon name="arrow-left" /></button>
  <b class="ghtitle">Review / Connectors</b>
</div>
<div class="ghscroll">
  <div class="review-connectors">
    <div class="seg2 rc-services" role="group" aria-label="Service">
      {#each choices as id (id)}
        <button class="k" class:on={provider === id} aria-pressed={provider === id} onclick={() => (provider = id)}>{providers[id].name}</button>
      {/each}
    </div>
    {#key provider}
      <Browse {provider} />
    {/key}
  </div>
</div>
