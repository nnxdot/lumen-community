<script lang="ts">
  // Round 17 (github): a GitHub account's avatar, through the engine (gh-img.ts); its letter until it arrives, and
  // where it can't. `square`: an organisation's or a repository owner's logo, as GitHub draws them.
  import { useApp } from '../../state/context';
  import { avatarUrl, ghImage } from './gh-img';
  import { whenNear } from './gh-near';

  let { login, size = 20, square = false }: { login: string; size?: number; square?: boolean } = $props();
  const app = useApp();
  let src = $state<string | null>(null);
  let face = $state<HTMLElement>();
  // Round 18: asked as it comes near the screen (a long conversation has hundreds).
  $effect(() => {
    const l = login;
    src = null;
    if (!l || l === 'ghost' || !face) return;
    let live = true;
    const off = whenNear(face, () => void ghImage(app, avatarUrl(l, size)).then((u) => live && (src = u)));
    return () => ((live = false), off());
  });
</script>

<span bind:this={face} class="gface gav" class:sq={square} style:width="{size}px" style:height="{size}px" style:font-size="{Math.round(size * 0.5)}px" aria-hidden="true">{#if src}<img {src} alt="" draggable="false" />{:else}{login.slice(0, 1).toUpperCase()}{/if}</span>
