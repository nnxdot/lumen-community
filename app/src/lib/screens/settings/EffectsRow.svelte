<script lang="ts">
  // Settings → Appearance → Motion (POLISH.md 79; round 23, settings, lane look, polish 3): Off, Calm or Full as three
  // small previews, each the working ring moving as it would at that setting (still under Off, and still for all three
  // while the system asks for reduced motion), with one line of help: what the chosen one does. On a phone the chosen
  // one's name sits at the row's right and the previews take the card's width under it. A preference of this device,
  // so it shows even when the engine's settings can't be read.
  import { EFFECTS, effects, setEffects, type Effects } from '../../effects.svelte';
  import { knownShell } from '../../shell/index';
  import { useApp } from '../../state/context';
  import { WE } from './words-effects-settings';
  import { WL } from './words-r23s-look';

  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  function pick(e: Effects) {
    void setEffects(e, knownShell ?? undefined);
  }
  // A radio group: the arrows move the choice, as in the accent's and the mode's rows.
  function arrows(e: KeyboardEvent) {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const next = EFFECTS[(EFFECTS.indexOf(effects.chosen) + d + EFFECTS.length) % EFFECTS.length];
    pick(next);
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-v="${next}"]`)?.focus();
  }
  const does = $derived(effects.reduce ? WL.motionReduced : WE.does[effects.chosen]);
</script>

<div class="srow fxrow ap-fx">
  <span class="sl" id="ap-fx">{WL.motion}{#if !touch}<small id="ap-fx-does">{does}</small>{/if}</span>
  {#if touch}<span class="accnow" aria-hidden="true">{WE.names[effects.chosen]}</span>{/if}
  <span class="ap-tiles" class:still={effects.reduce} role="radiogroup" aria-labelledby="ap-fx" aria-describedby="ap-fx-does" tabindex="-1" onkeydown={arrows}>
    {#each EFFECTS as e (e)}
      {@const on = effects.chosen === e}
      <button class="ap-tile k" class:on role="radio" data-v={e} tabindex={on ? 0 : -1} aria-checked={on} data-tip={WE.does[e]} onclick={() => pick(e)}>
        <span class="ap-tim" aria-hidden="true"><span class="ap-ring {e}"></span></span>
        <span class="ap-tn">{WE.names[e]}</span>
      </button>
    {/each}
  </span>
  {#if touch}<p class="fxdoes" id="ap-fx-does">{does}</p>{/if}
</div>
