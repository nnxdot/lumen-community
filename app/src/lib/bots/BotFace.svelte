<script lang="ts">
  import Blot from '../ui/Blot.svelte';
  import type { Bot } from '../protocol/types';
  import { useApp } from '../state/context';
  import Face, { type FaceSize } from '../ui/Face.svelte';
  import { pictureOf } from './picture';

  // Round 13: `px`, a big face at another size (the head's 36 px on a phone and the Fold, New bot's 52 and 88).
  let { bot, size = 'conv', live = false, px: want }: { bot: Pick<Bot, 'id' | 'face'>; size?: FaceSize | 'big'; live?: boolean; px?: number } = $props();
  const app = useApp();
  let url = $state<string | null>(null);
  $effect(() => {
    const p = bot.face.picture;
    url = null;
    let active = true;
    if (p) void pictureOf(app,p).then(u => { if (active) url=u; });
    return () => { active=false; };
  });
  const px = $derived(want ?? (size === 'big' ? 56 : size === 'row' ? 27 : size === 'conv' ? 19 : size === 'fl' ? 17 : size === 'machine' ? 15 : 20));
</script>

{#if url}
  <img class="bface" class:big={size === 'big'} src={url} alt="" width={px} height={px} style:width="{px}px" style:height="{px}px" />
{:else if size === 'big'}
  <span class="bface big" style:width="{px}px" style:height="{px}px" aria-hidden="true">
    <Blot blot={bot.face.blot} color={bot.face.color} mark={bot.face.initials} animate={px>=46}/>
  </span>
{:else}
  <Face blot={bot.face.blot} size={size} mark={bot.face.initials} colour={bot.face.color} {live} seed={bot.id} />
{/if}
