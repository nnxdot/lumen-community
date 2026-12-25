<script lang="ts">
  // What a message carries: pictures as small pictures that open large, files with their name and size. A picture's
  // bytes are read from the engine in pieces when it first shows.
  import type { Attachment } from '../protocol/types';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { work } from '../state/work.svelte';
  import { WW, size } from '../words-work';
  import { openAttached, saveAttached, canSaveFiles } from '../media/attached';
  import { WM } from '../media/words-media';
  import { scrollerOf } from '../media/near';

  let { list, gallery = list, inline = false }: { list: Attachment[]; gallery?: Attachment[]; inline?: boolean } = $props();
  const app = useApp();
  const wk = work(app);
  // A file attached to a message is saved as a copy where this device can save one (round 9, THREAD-13).
  const savable = canSaveFiles();
  function pic(node: HTMLImageElement, a: Attachment) {
    let alive = true;
    // Read only once the picture is near the screen.
    const io = new IntersectionObserver((es) => {
      if (!es.some((x) => x.isIntersecting)) return;
      io.disconnect();
      wk.picture(a).then((u) => alive && (node.src = u), () => node.classList.add('gone'));
    }, { root: scrollerOf(node), rootMargin: '200px' });
    io.observe(node);
    return { destroy: () => ((alive = false), io.disconnect()) };
  }
</script>

<span class={inline ? "inline-pic" : "atl"}>
  {#each list as a (a.id)}
    {#if a.kind === 'image'}
      <button class={inline ? "picture k" : "atp k"} data-attachment={a.id} data-name={a.name} aria-label={WW.openPicture(a.name)} data-tip="{a.name} · {size(a.size)}" onclick={() => openAttached(app, gallery, a)}><img alt="" use:pic={a} />{#if inline}<span class="ell bidi">{a.name}</span>{/if}</button>
    {:else}
      {#if savable}
        <button class="chip atf k" data-attachment={a.id} data-name={a.name} data-tip="{a.name} · {WM.saveFile}" aria-label="{WM.saveFile} {a.name}" onclick={() => saveAttached(app, a)}><Icon name="file" size={13} /><span class="ell">{a.name}</span><span class="num">{size(a.size)}</span></button>
      {:else}
        <span class="chip atf" data-attachment={a.id} data-name={a.name} data-tip={a.name}><Icon name="file" size={13} /><span class="ell">{a.name}</span><span class="num">{size(a.size)}</span></span>
      {/if}
    {/if}
  {/each}
</span>

<style>
  .inline-pic { display: inline-flex; vertical-align: middle; max-width: min(100%, 15em); }
  .picture { min-width: 0; display: flex; align-items: center; gap: 7px; padding: 3px 9px 3px 3px; margin-block: 2px;
    border-radius: var(--radius-10); background: color-mix(in srgb, currentColor 7%, transparent); box-shadow: inset 0 0 0 1px color-mix(in srgb, currentColor 10%, transparent); cursor: zoom-in; }
  .picture:hover { background: color-mix(in srgb, currentColor 13%, transparent); }
  .picture img { width: 34px; height: 30px; flex: none; border-radius: var(--radius-7); object-fit: cover; }
  .picture .ell { font-size: .92em; font-weight: 550; }
</style>
