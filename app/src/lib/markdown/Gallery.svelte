<script lang="ts">
  // Round 15, lane visuals (part 6): a reply's pictures as one card, as drawn (pass3/4-gallery). One picture shows
  // whole; two side by side; more as one large and the rest as tiles, the last of five saying how many more. Each tile
  // opens the viewer at that picture with the reply's others beside it; Save all keeps each as the person names it.
  // A picture comes as before (media/Pic.svelte: through the engine, or from the web once allowed).
  import VisualCard from './VisualCard.svelte';
  import Pic from '../media/Pic.svelte';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import { isWeb, nameOf, show } from '../media/files';
  import { openViewer } from '../media/view.svelte';
  import { saveBlob } from '../media/actions';
  import { WM } from '../media/words-media';

  let { items, thread, title, caption, siblings }: { items: { src: string; alt: string }[]; thread?: string; title?: string; caption?: string; siblings?: { src: string; alt: string }[] } = $props();
  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  let full = $state(false);
  const SHOWN = $derived(full ? 12 : 5);
  const shown = $derived(items.slice(0, SHOWN));
  const more = $derived(items.length - shown.length);
  /** The folder the pictures share, when they do: said beside the count. */
  const folder = $derived.by(() => {
    const dirs = items.map((x) => x.src.replace(/\\/g, '/').split('/').slice(0, -1).join('/'));
    return dirs.length > 1 && dirs.every((d) => d === dirs[0]) && dirs[0] && !isWeb(items[0].src) ? dirs[0].split('/').slice(-2).join('/') : '';
  });
  const meta = $derived(items.length > 1 ? WM.pictures(items.length) + (folder ? ` in ${folder}` : '') : (items[0] ? nameOf(items[0].src) : ''));
  const local = $derived(items.filter((x) => !isWeb(x.src)));
  function openAt(k: number) {
    const list = (siblings ?? items).filter((x) => !isWeb(x.src));
    const at = Math.max(0, list.findIndex((x) => x.src === items[k].src));
    openViewer(app, list.map((x) => ({ key: `${thread}\n${x.src}`, name: nameOf(x.src), thread, load: () => show(app, thread, x.src) })), at);
  }
  let saving = $state(false);
  async function saveAll() {
    saving = true;
    let n = 0;
    for (const x of local) {
      try {
        const s = await show(app, thread, x.src);
        if (await saveBlob(app, s.name || nameOf(x.src), s.blob)) n++;
      } catch {
        /* one that would not read is passed by; the rest are saved */
      }
    }
    saving = false;
    if (n > 1) app.say(WM.savedAll(n));
  }
  const layout = $derived(shown.length <= 1 ? 'one' : shown.length === 2 ? 'two' : touch ? 'stack' : 'mosaic');
</script>

<VisualCard icon="vz-gallery" kind="gallery" title={title || (items.length > 1 ? WM.gallery : WM.picture)} {meta} bind:full>
  {#snippet keys()}
    {#if local.length > 1}<button class="vc-k" aria-label={WM.saveAll} data-tip={WM.saveAll} disabled={saving} onclick={saveAll}><Icon name="vz-save" size={touch ? 18 : 16} /></button>{/if}
  {/snippet}
  {#snippet children(big)}
    {#if !items.length}
      <span class="rpic-off"><span class="rp-w">{WM.why.missing}</span></span>
    {:else}
      <div class="vgl vgl-{layout}" class:big role="list" aria-label={meta}>
        {#each shown as x, k (x.src + k)}
          <div class="vgl-c" role="listitem">
            <Pic src={x.src} alt={x.alt} {thread} siblings={siblings ?? items} tile={layout !== 'one'} open={() => openAt(k)} />
            {#if layout !== 'one'}<span class="vgl-n" aria-hidden="true">{x.alt || nameOf(x.src)}</span>{/if}
            {#if k === shown.length - 1 && more > 0}<button class="vgl-more k" aria-label="{WM.moreP(more)}. {WM.openViewer}" onclick={() => openAt(k + 1)}>+{more}</button>{/if}
          </div>
        {/each}
      </div>
    {/if}
  {/snippet}
  {#snippet foot()}{#if caption}<span class="vc-cap">{caption}</span>{/if}{/snippet}
</VisualCard>
