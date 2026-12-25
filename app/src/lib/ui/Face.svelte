<script lang="ts" module>
  // Sizes from UI-RULES.md section 6 (row, who, conversation) and the prototype (chip, list in inbox zero).
  const SIZES = {
    row: { box: 34, face: 27, font: 11 },
    conv: { box: 24, face: 19, font: 9 },
    who: { box: 20, face: 20, font: 9 },
    fl: { box: 22, face: 17, font: 7.5 },
    mini: { box: 18, face: 18, font: 8 },
    /** A bot at work on a machine in the sidebar (polish 18), beside the agents' 15 px marks. */
    machine: { box: 15, face: 15, font: 6.5 },
  } as const;
  export type FaceSize = keyof typeof SIZES;
  const BADGE: Record<string, string> = { request: 'shield-alert', question: 'message-square', review: 'git-pull-request', failure: 'circle-x', finished: 'circle-check', done: 'circle-check' };
</script>

<script lang="ts">
  import Blot from './Blot.svelte';
  import Comet from './Comet.svelte';
  import Icon from './Icon.svelte';
  import './face.css';

  let { blot, mark: _mark = '', colour, size = 'row', live = false, badge, seed: _seed = '', ringOut = false }: { blot?: string; mark?: string; colour: string; size?: FaceSize; live?: boolean; badge?: string; seed?: string; ringOut?: boolean } = $props();
  const s = $derived(SIZES[size]);
  const inset = $derived((s.box - s.face) / 2);
</script>

{#if size === 'row'}
  <span class="av" aria-hidden="true">
    {#if live || ringOut}<Comet {live} colour="var(--color-bot)" out={!live} />{/if}
    <span class="f" data-mark={_mark}><Blot {blot} color={colour} mark={_mark} /></span>
    {#if !live && badge && BADGE[badge]}<span class="bd {badge}"><Icon name={BADGE[badge]} size={13} /></span>{/if}
  </span>
{:else if live || size === 'conv' || size === 'fl'}
  <span class="fr" style:width="{s.box}px" style:height="{s.box}px" aria-hidden="true">
    {#if live}<Comet live colour="var(--color-bot)" />{/if}
    <span class="fa" data-mark={_mark} style:inset="{inset}px" style:width="{s.face}px" style:height="{s.face}px" style:font-size="{s.font}px"><Blot {blot} color={colour} mark={_mark} /></span>
  </span>
{:else}
  <span class="fa" data-mark={_mark} style:width="{s.face}px" style:height="{s.face}px" style:font-size="{s.font}px" aria-hidden="true"><Blot {blot} color={colour} mark={_mark} /></span>
{/if}
