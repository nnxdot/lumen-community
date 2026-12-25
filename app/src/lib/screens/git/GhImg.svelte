<script lang="ts">
  // Round 17 (github): a picture in a GitHub page's words (a README, a pull request, a comment). On GitHub's own hosts
  // the engine fetches it; anywhere else (a badge's site, any other) it is never loaded: its words, a link to it.
  import { untrack } from 'svelte';
  import Icon from '../../ui/Icon.svelte';
  import { useApp } from '../../state/context';
  import { openLink } from '../../state/link';
  import { ghImage, ghPicture } from './gh-img';
  import { whenNear } from './gh-near';

  let { src, alt = '', inline = false }: { src: string; alt?: string; inline?: boolean } = $props();
  const app = useApp();
  let url = $state<string | null>(null);
  let gone = $state(false);
  const host = $derived.by(() => {
    try {
      return new URL(src).host;
    } catch {
      return src;
    }
  });
  // Round 18: asked as it comes near the screen (a README or a long conversation may hold dozens, of megabytes each).
  let wait = $state<HTMLElement>();
  $effect(() => {
    const s = src;
    url = null;
    gone = !ghPicture(s);
    if (gone) return;
    let live = true;
    const get = () => void ghImage(app, s).then((u) => live && (u ? (url = u) : (gone = true)));
    // Its place, read untracked: it goes once the picture is drawn, and that must not ask again.
    const at = untrack(() => wait);
    const off = at ? whenNear(at, get) : (get(), () => {});
    return () => ((live = false), off());
  });
</script>

{#if url}
  <img class="ghimg" class:inl={inline} src={url} alt={alt || host} draggable="false" />
{:else if gone}
  <button class="ghimg-off lk k" class:inl={inline} data-tip={host} onclick={() => /^https?:\/\//i.test(src) && openLink(src)}><Icon name="image" size={13} /><span class="ell">{alt || host}</span></button>
{:else}
  <span bind:this={wait} class="ghimg-wait" class:inl={inline} aria-label={alt || host}></span>
{/if}
