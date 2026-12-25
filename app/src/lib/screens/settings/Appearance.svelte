<script lang="ts">
  // Settings → Appearance, a pane of its own (round 23, settings, lane look; r23-settings index.html "Appearance" and
  // polish.html 1 to 4). One card: Mode (Light, Dark, Match the system); the looks as cards with a mini Lumen in each
  // one's colours (theme/ThemesSection.svelte); Accent as swatches with a key, a switch and a link beside them in the
  // accent, recoloured live (polish 2); Motion as three small previews of the working ring (EffectsRow.svelte, polish
  // 3); Background as tiles of their own dots with Strength and Ink under the one picked (dots/BackgroundSection.svelte,
  // polish 3); the window's translucency where the shell has it (window/TranslucentRow.svelte). Then Text: Text size
  // and Code size as sliders with a live sample, and the Typeface (TextRows.svelte, polish 4). Every part is this
  // device's own, so it shows even when the engine's settings can't be read. Pictures from the web moved to Threads.
  import Icon from '../../ui/Icon.svelte';
  import { WS } from '../../words-settings';
  import { W9 } from './words-r9';
  import { WL } from './words-r23s-look';
  import { ACCENTS, accentNow, setAccent, type Accent } from '../../accent';
  import { THEMES, THEMES_BUILT, chooseTheme, themeNow, type Theme } from '../../theme';
  import { knownShell } from '../../shell/index';
  import { useApp } from '../../state/context';
  import { motionPrefs, toggleMotion } from '../../motion/preferences.svelte';
  import EffectsRow from './EffectsRow.svelte';
  import { thinkingDetails, thinkingLabel, thinkingHelp, toggleThinking } from '../steps/detail.svelte';
  import WorkMarkRow from './WorkMarkRow.svelte';
  import TextRows from './TextRows.svelte';
  import TranslucentRow from '../../window/TranslucentRow.svelte';
  import ThemesSection from '../../theme/ThemesSection.svelte';
  import { looks } from '../../theme/looks.svelte';
  import { ACCENT_TOKENS, accentOf } from '../../theme/accents';
  import './appearance-r23s.css';
  // R24-PETS.md: Composer pet, one row after Motion.
  import PetSection from '../../pets/PetSection.svelte';
  // The background's section where its file is (found by name, so this page builds with or without it).
  const backgrounds = import.meta.glob('../../**/BackgroundSection.svelte');
  const Background = Object.values(backgrounds)[0];

  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  let deviceAccent = $state<Accent>(accentNow());
  // Under Next the accent is this device's own; under any other look it is a tweak of that look (“My …”).
  const themed = $derived(looks.shownId !== 'lumen');
  // A look whose accent is none of the five (Phosphor's amber) ticks none and says it keeps its own.
  const accent = $derived<Accent | null>(themed ? accentOf(looks.shown.theme.modes.light) : deviceAccent);
  const accentName = $derived(accent ? WS.accents[accent] : WL.lookOwn);
  function pickAccent(a: Accent) {
    if (themed) {
      void looks.tweak((t) => {
        Object.assign(t.modes.light, ACCENT_TOKENS[a].light);
        Object.assign(t.modes.dark, ACCENT_TOKENS[a].dark);
      }).catch((e) => app.fail(e));
      return;
    }
    deviceAccent = a;
    void setAccent(a, knownShell ?? undefined);
  }
  let theme = $state<Theme>(themeNow());
  const built = (t: Theme) => THEMES_BUILT.includes(t);
  // Round 27 (item 80): the new mode grows out of the key that was pressed (its middle, as the arrows move it too).
  function pickTheme(t: Theme, key?: Element | null) {
    if (!built(t)) return;
    theme = t;
    const r = key?.getBoundingClientRect();
    void chooseTheme(t, knownShell ?? undefined, r ? { x: r.left + r.width / 2, y: r.top + r.height / 2 } : null);
  }
  // A radio group: the arrows move the choice, as a group of radios does.
  function arrows(e: KeyboardEvent, list: readonly string[], now: string, pick: (x: string) => void, can = (_: string) => true) {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const ok = list.filter(can);
    const next = ok[(ok.indexOf(now) + d + ok.length) % ok.length];
    pick(next);
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-v="${next}"]`)?.focus();
  }
</script>

<div class="card app-card apx" class:touch>
  <!-- Mode: one toggle, Light, Dark or Match the system, for whichever look is shown. -->
  <div class="srow throw">
    <span class="sl" id="ap-theme">{WL.mode}</span>
    {#if touch}<span class="accnow" aria-hidden="true">{W9.themesPhone[theme]}</span>{/if}
    <span class="seg3 thpics" data-find={WS.theme} role="radiogroup" aria-labelledby="ap-theme" tabindex="-1" onkeydown={(e) => arrows(e, THEMES, theme, (t) => pickTheme(t as Theme, (e.currentTarget as HTMLElement).querySelector(`[data-v="${t}"]`)), (t) => built(t as Theme))}>
      {#each THEMES as t (t)}
        <button class="k" class:on={theme === t} role="radio" data-v={t} tabindex={theme === t ? 0 : -1} aria-checked={theme === t} aria-disabled={!built(t)} onclick={(e) => pickTheme(t, e.currentTarget)}>{(touch ? W9.themesPhone : W9.themes)[t]}</button>
      {/each}
    </span>
  </div>
  <ThemesSection />

  <!-- Polish 2: the accent as swatches, and what it colours beside them (a key, a switch and a link), live. -->
  <div class="srow accrow ap-acc">
    <span class="sl" id="ap-acc">{W9.accent}<small>{accentName}</small></span>
    {#if touch}<span class="accnow" aria-hidden="true">{accentName}</span>{/if}
    <span class="ap-accctl">
      <span class="accs" role="radiogroup" aria-labelledby="ap-acc" tabindex="-1" onkeydown={(e) => arrows(e, ACCENTS, accent ?? ACCENTS[0], (a) => pickAccent(a as Accent))}>
        {#each ACCENTS as a (a)}
          <button class="ib k acc" class:on={accent === a} role="radio" data-v={a} tabindex={accent === a || (!accent && a === ACCENTS[0]) ? 0 : -1} aria-checked={accent === a} aria-label={WS.accents[a]} data-tip={WS.accents[a]} onclick={() => pickAccent(a)}>
            <span class="dotc" class:on={accent === a} style:background="var(--color-sw-{a})" style:--c="var(--color-sw-{a})">{#if accent === a}<Icon name="check" size={touch ? 16 : 12} />{/if}</span>
          </button>
        {/each}
      </span>
      <span class="ap-sample" aria-label={WL.accentSample} role="img">
        <span class="btn pri sm ap-skey" aria-hidden="true">{WL.sampleKey}</span>
        <span class="ap-sw" aria-hidden="true"><span></span></span>
        <span class="ap-slink" aria-hidden="true">{WL.sampleLink}</span>
      </span>
    </span>
  </div>
  <EffectsRow />
  <button class="fl sw k" role="switch" aria-checked={motionPrefs.stream} onclick={() => toggleMotion('stream')}>
    <span class="bx" class:on={motionPrefs.stream}>{#if motionPrefs.stream}<Icon name="check" size={10} />{/if}</span>
    <span class="swt"><b>Animate incoming replies</b><span>Ease new words into view as the agent writes.</span></span>
  </button>
  <WorkMarkRow />
  <button class="fl sw k" role="switch" aria-checked={thinkingDetails.on} onclick={toggleThinking}>
    <span class="bx" class:on={thinkingDetails.on}>{#if thinkingDetails.on}<Icon name="check" size={10} />{/if}</span>
    <span class="swt"><b>{thinkingLabel}</b><span>{thinkingHelp}</span></span>
  </button>
  <PetSection />
  {#if Background}{#await Background() then m}{@const B = (m as { default: import('svelte').Component }).default}<B />{/await}{/if}
  <TranslucentRow />
</div>

<TextRows />
