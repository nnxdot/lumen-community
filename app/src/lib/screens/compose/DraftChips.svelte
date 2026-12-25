<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { useApp } from '../../state/context';
  import { openAttached } from '../../media/attached';
  import { unattach, type Draft } from '../../state/work.svelte';
  import { WW, size } from '../../words-work';
  import Icon from '../../ui/Icon.svelte';
  import { syncImages } from './image-references';

  let { drafts, dkey, destination = "This chat", thread, ta, text, change, composing = false, reference }: {
    drafts: Draft[]; dkey: string; destination?: string; thread?: string; ta?: HTMLTextAreaElement;
    text: string; composing?: boolean; reference?: (name: string) => void; change: (value: string) => void;
  } = $props();
  const app = useApp();
  let showing = $state<string>();
  const selected = $derived(drafts.find(d => d.key === showing));
  function sync(removed?: Draft) {
    const { text: next, pos } = syncImages(drafts, text, ta?.selectionStart ?? text.length, removed);
    if (next === text) return;
    change(next);
    void tick().then(() => {
      if (ta && ta.value === next) ta.setSelectionRange(pos, pos);
    });
  }
  $effect(() => {
    // Native drops supply paths before the engine identifies their file types.
    for (const d of drafts) { void d.attachment; void d.error; }
    if (!composing) untrack(() => sync());
  });
  function remove(d: Draft) {
    sync(d);
    unattach(app, dkey, d.key);
  }
  function open(d: Draft) {
    if (d.attachment) void openAttached(app, drafts.flatMap(x => x.attachment ?? []), d.attachment, thread);
  }
</script>

<div class="atr" aria-label={WW.attachedN(drafts.length)}>
  {#each drafts as d (d.key)}
    {@const picture = d.attachment?.kind === 'image'}
    <span class="chip atd" class:bad={!!d.error} data-tip={d.error ?? `${d.name} · ${size(d.size)}`}>
      {#snippet file()}
        {#if d.thumb}<img alt="" src={d.thumb} />{:else}<Icon name="file" size={13} />{/if}
        <span class="ell">{d.name}</span>
        <span class="num">{d.error ? '' : d.attachment ? size(d.size) : `${Math.floor((d.sent / Math.max(1, d.size)) * 100)}%`}</span>
      {/snippet}
      {#if picture}
        <button class="draft-pic k" aria-label={WW.openPicture(d.name)} onclick={() => open(d)}>{@render file()}</button>
      {:else if d.attachment && reference}
        <button class="draft-pic k" style="cursor:pointer" aria-label={'Insert reference to ' + d.name} onclick={() => reference?.(d.name)}>{@render file()}</button>
      {:else}
        {@render file()}
      {/if}
      <button class="info k" aria-expanded={showing === d.key} aria-label={'File details for ' + d.name} onclick={() => showing = showing === d.key ? undefined : d.key}><Icon name="chevron-down" size={13} /></button>
      <button class="x k" aria-label={WW.removeAttachment(d.name)} onclick={() => remove(d)}><Icon name="x" size={13} /></button>
    </span>
  {/each}
  {#if selected}
    <div class="file-detail" role="status"><bdi>{selected.name}</bdi> · {size(selected.size)} · <bdi>{destination}</bdi>{#if selected.error} · {selected.error}{/if}</div>
  {/if}
</div>

<style>
  .file-detail { flex:1 0 100%; white-space:normal; overflow-wrap:anywhere; color:var(--color-m1); font-size:13px; }
  .info { display:inline-grid; place-items:center; flex:none; width:24px; height:100%; }
  :global(.ph) .atr .chip.atd { height:44px; }
  :global(.ph) .atr .chip.atd :is(.info,.x) { width:44px; height:44px; }
  :global(.ph) .atr .chip.atd .x::after { inset:0; }
  .draft-pic { display: inline-flex; align-items: center; gap: 6px; min-width: 0; height: 100%; cursor: zoom-in; }
  .draft-pic :global(img) { flex: none; }
  .draft-pic:focus-visible { outline: 2px solid var(--color-acc); border-radius: inherit; }
</style>
