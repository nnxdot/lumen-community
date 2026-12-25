<script lang="ts">
  import { useApp } from '../../state/context';
  import './addons.css';
  import { partsHere } from './live.svelte';
  let {
    location,
    snapshot = {},
  }: {
    location: 'sidebar' | 'machine' | 'review';
    snapshot?: object;
  } = $props();
  const app = useApp();
  const widgets = $derived(partsHere(app, 'card').filter(({ p }) => p.id === location + '-widget'));
  let selected = $state(''),
    text = $state('');
  const load = async (a: import('./contract').AddonInfo, id: string) => {
    const [frame, store] = await Promise.all([import('./AddonFrame.svelte'), import('./store.svelte')]);
    return { Frame: frame.default, part: await store.partFields(app, a, id) };
  };
  const action = $derived(
    location === 'machine' ? 'Share resource readings' : location === 'review' ? 'Share file counts' : 'Open widget',
  );
</script>

{#if widgets.length}
  <div class="addon-widgets">
    {#each widgets as { a, p } (a.id + a.hash)}
      {@const key = a.id + a.hash}
      <button
        class="k"
        aria-expanded={selected === key}
        onclick={() => {
          if (selected === key) {
            selected = '';
            text = '';
            return;
          }
          text = JSON.stringify(snapshot);
          selected = key;
        }}>{a.name} · {selected === key ? 'Close' : action}</button
      >
      {#if selected === key}
        {#await load(a, p.id) then view}
          {#if view.part}<view.Frame addon={a} part={view.part} block={{ text }} />{/if}
        {:catch}
          <p>Could not open this widget.</p>
        {/await}
      {/if}
    {/each}
  </div>
{/if}

<style>
  .addon-widgets {
    max-height: 34vh;
    flex: none;
    overflow: auto;
    padding: 4px 8px;
  }
  button {
    display: block;
    width: 100%;
    color: var(--color-acc-tx);
    background: var(--s1);
    border-radius: var(--radius-12);
    padding: 10px;
    font-size: 12px;
    text-align: left;
    overflow-wrap: anywhere;
  }
</style>
