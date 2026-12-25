<script lang="ts">
  // The toast on a phone and a Fold: one at a time, above the tab bar; it rises 8 px with a fade in 200 ms (the
  // stylesheet) and fades out in 150 ms. The dark ground and the tick when it reports something done (polish 28).
  // In a thread it stands 10 px above the message box, never on it (round 9, p12: aboveBox).
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { W } from '../words';
  import { aboveBox } from '../screens/compose/room';

  const app = useApp();
  const reduced = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  const fadeOut = (_n: Element) => ({ duration: reduced() ? 150 : 150, css: (t: number) => `opacity:${t}` });
</script>

{#if app.toast}
  {#key app.toast.n}
    <div class="toast" role="status" aria-live="polite" out:fadeOut use:aboveBox>
      {#if !app.toast.note}<span class="tk"><Icon name="check" size={15} /></span>{/if}
      <span class="ell">{app.toast.text}</span>
      {#if app.toast.undo}<button class="lk k" onclick={() => app.toast?.undo?.()}>{app.toast.act ?? W.undo}</button>{/if}
    </div>
  {/key}
{/if}
