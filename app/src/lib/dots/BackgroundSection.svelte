<script lang="ts">
  // Settings → Appearance → Background (round 16, lane background; the drawings r15-dither/4-picker.png and
  // 8-veil-picker.png): the pictures as small live thumbnails in the theme's inks (None, Dunes, Glow, Tide, Lake and
  // Your picture), Strength (Quiet, Clear), Ink (five of the theme's tokens) and one line on why text stays readable.
  // A preference of this device only, like the theme and the accent; Your picture is kept in this browser's storage and
  // never leaves it. Placed in Appearance with one line.
  // Round 23, settings, lane look (polish 3): the pictures are tiles of their own dots; Style, Strength and Ink show
  // only once a background is picked, in a band under the tiles.
  import { onDestroy, onMount } from 'svelte';
  import { useApp } from '../state/context';
  import { INKS, SCENES, STRENGTHS, isPicture, readDots, type DotsPrefs, type Ink, type Scene, type Strength, type Style } from './prefs';
  import Icon from '../ui/Icon.svelte';
  // The painter (and its stylesheet) loads when this opens, not with Settings' own code, so a Settings fetched ahead
  // while the app is idle carries none of it.
  type Painter = typeof import('./paint');
  let painter: Painter | null = null;
  const paint = (): Promise<Painter> => import('./paint').then((m) => (painter = m));
  import { forgetOwn, keepOwn, loadOwn } from './store';
  import { WBG } from './words';
  import { WL } from '../screens/settings/words-r23s-look';
  import { WR26S } from '../words-r26-settings';

  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  let p = $state<DotsPrefs>(readDots());
  let hasOwn = $state(false);
  let refused = $state('');
  let file: HTMLInputElement | undefined = $state();
  const canvases: Record<string, HTMLCanvasElement | undefined> = $state({});
  const drawn: Record<string, boolean> = $state({});
  // Round 26 (Sam's 29): the picture's effects as tiles of the picture itself, each in its treatment.
  const fx: Record<string, HTMLCanvasElement | undefined> = $state({});
  const fxDrawn: Record<string, boolean> = $state({});
  /** The effects in the order the row shows them: Lake's see-through wash first, then the dots of each scene. */
  const EFFECTS: readonly Style[] = ['translucent', 'lake', 'dunes', 'glow', 'tide'];

  function set(next: Partial<DotsPrefs>, fresh = false) {
    p = { ...p, ...next };
    const now = p;
    void paint().then((m) => m.chooseDots(now, fresh));
  }
  async function paintThumbs() {
    const now = p;
    const m = painter ?? (await paint());
    for (const s of SCENES) {
      const c = canvases[s];
      if (c && s !== 'none') drawn[s] = await m.thumb(c, s, now);
    }
    if (!isPicture(now.scene)) return;
    for (const y of EFFECTS) {
      const c = fx[y];
      if (c) fxDrawn[y] = await m.thumb(c, now.scene, { ...now, style: y });
    }
  }
  // The thumbnails follow the theme and the ink as they change (a MutationObserver on the root; nothing at rest).
  let off = () => {};
  onMount(() => {
    void loadOwn().then((b) => (hasOwn = !!b)).then(paintThumbs);
    let gone = false;
    void paint().then((m) => {
      if (!gone) off = m.watchColours(() => void paintThumbs());
    });
    return () => (gone = true);
  });
  onDestroy(() => off());
  $effect(() => {
    void p.ink;
    void p.style;
    void p.scene;
    void paintThumbs();
  });

  /** Round 26 (Sam's 29: "Lake is supposed to be transparent ish bg"): a picture picked from a scene of dots, or from
   *  none, starts as Lake's see-through wash; one already on a picture keeps its effect. A choice kept from before
   *  (Lake as dots) is read as it was, so it looks the same. */
  const start = (s: Scene): Partial<DotsPrefs> => (isPicture(s) && !isPicture(p.scene) && p.style === 'lake' ? { scene: s, style: 'translucent' } : { scene: s });
  function pick(s: Scene) {
    refused = '';
    if (s === 'own' && !hasOwn) return file?.click();
    set(start(s));
  }
  async function picked(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    (e.currentTarget as HTMLInputElement).value = '';
    if (!f) return;
    try {
      await keepOwn(f);
      hasOwn = true;
      refused = '';
      set(start('own'), true);
      await paintThumbs();
    } catch {
      refused = WBG.notPicture;
    }
  }
  async function removeOwn() {
    await forgetOwn();
    hasOwn = false;
    drawn.own = false;
    if (p.scene === 'own') set({ scene: 'none' });
  }
  // A radio group: the arrows move the choice, as in Appearance's other rows.
  function arrows(e: KeyboardEvent, list: readonly string[], now: string, go: (x: string) => void) {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const ok = list.filter((x) => x !== 'own' || hasOwn);
    const next = ok[(ok.indexOf(now) + d + ok.length) % ok.length];
    go(next);
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-v="${next}"]`)?.focus();
  }
</script>

<!-- Round 17 (Sam's picture 01: a card on a card): rows of the Appearance card it sits in, each with its hairline, as
     Settings' other groups; no card of its own. -->
<div class="bgsec" class:touch>
  <div class="srow bgpick">
  <span class="sl" id="ap-bg">{WBG.head}<small>{WL.bgHelp}</small></span>
  <div class="bgpics" role="radiogroup" aria-labelledby="ap-bg" tabindex="-1" onkeydown={(e) => arrows(e, SCENES, p.scene, (s) => pick(s as Scene))}>
    {#each SCENES as s (s)}
      {@const on = p.scene === s}
      <button class="bgt k" class:on role="radio" data-v={s} aria-checked={on} tabindex={on ? 0 : -1} onclick={() => pick(s)}>
        <!-- Round 26 (Sam's 29, "that + hanging low"): the tile's own class for an undrawn one (bgnil), not `empty`,
             which the lists' empty page styles with 28 px of padding (styles/inbox.css) and pushed the plus down. -->
        <span class="bgim" class:bgnil={s === 'none' || !drawn[s]} aria-hidden="true">
          {#if s !== 'none'}<canvas width={isPicture(s) && p.style === 'translucent' ? 124 : 32} height={isPicture(s) && p.style === 'translucent' ? 88 : 22} bind:this={canvases[s]} class:hide={!drawn[s]} class:soft={isPicture(s) && p.style === 'translucent'}></canvas>{/if}
          {#if s === 'none'}<span class="bgdash"></span>{:else if s === 'own' && !hasOwn}<span class="bgplus"><Icon name="plus" size={18} /></span>{/if}
        </span>
        <span class="bgn">{WBG.scenes[s]}</span>
      </button>
    {/each}
  </div>
  <input class="sr" type="file" accept="image/*" tabindex="-1" aria-hidden="true" bind:this={file} onchange={picked} />
  {#if refused}<p class="bgnote bgwarn" role="alert">{refused}</p>{/if}
  {#if hasOwn}
    <div class="bgown">
      <button class="btn out sm k" onclick={() => file?.click()}>{WBG.another}</button>
      <button class="btn out sm k" onclick={removeOwn}>{WBG.remove}</button>
      <span class="bgnote">{WBG.own}</span>
    </div>
  {/if}
  </div>

  {#if p.scene !== 'none'}
  <div class="bgunder">
    {#if isPicture(p.scene)}
      <!-- Round 26 (Sam's 29: "i should be able to apply the effects next to my picture to the picture"): the effect
           as tiles of the picture itself: Lake's see-through wash, plain dots, and the dots of Dunes, Glow and Tide. -->
      <div class="srow bgrow bgfxrow">
        <span class="sl" id="ap-bgy">{WR26S.effect}<small>{WR26S.effectHelp}</small></span>
        <div class="bgpics bgfx" role="radiogroup" aria-labelledby="ap-bgy" tabindex="-1" onkeydown={(e) => arrows(e, EFFECTS, p.style, (s) => set({ style: s as Style }))}>
          {#each EFFECTS as y (y)}
            {@const on = p.style === y}
            <button class="bgt k" class:on role="radio" data-v={y} aria-checked={on} tabindex={on ? 0 : -1} data-tip={WR26S.effectDoes[y]} onclick={() => set({ style: y })}>
              <span class="bgim" class:bgnil={!fxDrawn[y]} aria-hidden="true"><canvas width={y === 'translucent' ? 124 : 32} height={y === 'translucent' ? 88 : 22} bind:this={fx[y]} class:hide={!fxDrawn[y]} class:soft={y === 'translucent'}></canvas></span>
              <span class="bgn">{WR26S.effects[y]}</span>
            </button>
          {/each}
        </div>
      </div>
    {/if}

    <div class="srow bgrow">
      <span class="sl" id="ap-bgs">{WBG.strength}</span>
      <span class="seg3" role="radiogroup" aria-labelledby="ap-bgs" tabindex="-1" onkeydown={(e) => arrows(e, STRENGTHS, p.strength, (s) => set({ strength: s as Strength }))}>
        {#each STRENGTHS as s (s)}
          <button class="k" class:on={p.strength === s} role="radio" data-v={s} aria-checked={p.strength === s} tabindex={p.strength === s ? 0 : -1} data-tip={WBG.strengthDoes[s]} onclick={() => set({ strength: s })}>{WBG.strengths[s]}</button>
        {/each}
      </span>
    </div>
    {#if !(isPicture(p.scene) && p.style === 'translucent')}
    <div class="srow bgrow">
      <span class="sl" id="ap-bgi">{WBG.ink}</span>
      <span class="bginks" role="radiogroup" aria-labelledby="ap-bgi" tabindex="-1" onkeydown={(e) => arrows(e, INKS, p.ink, (s) => set({ ink: s as Ink }))}>
        {#each INKS as i (i)}
          <button class="bgink k" class:on={p.ink === i} role="radio" data-v={i} aria-checked={p.ink === i} aria-label={WBG.inks[i]} data-tip={WBG.inks[i]} tabindex={p.ink === i ? 0 : -1} onclick={() => set({ ink: i })}>
            <span class="sw" style:background={i === 'tx' ? 'color-mix(in srgb, var(--color-tx) 50%, var(--color-ground-detail))' : `var(--color-${i})`}></span>
          </button>
        {/each}
      </span>
    </div>
    {/if}
    <!-- The row's help says why text stays readable; this line only for what differs: a translucent picture, and Lake's credit. -->
    {#if (isPicture(p.scene) && p.style === 'translucent') || p.scene === 'lake'}
      <p class="bgnote bgline">{isPicture(p.scene) && p.style === 'translucent' ? WBG.translucentLine + (p.scene === 'lake' ? ' ' : '') : ''}{#if p.scene === 'lake'}{WBG.lake}{/if}</p>
    {/if}
  </div>
  {/if}
</div>

<style>
  /* Rows of the card around it: the first carries the hairline above it too (it follows the card's other rows). */
  .bgsec > .srow.bgpick {
    border-top: 1px solid var(--color-rule);
    grid-template-columns: minmax(0, 1fr);
    align-items: start;
  }
  .bgpics {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 2px 0 0;
  }
  /* The effect's tiles under their label, as the pictures' are. */
  .bgunder > .srow.bgfxrow {
    grid-template-columns: minmax(0, 1fr);
    align-items: start;
  }
  .bgt {
    all: unset;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    width: auto;
    min-width: 68px;
    padding: 3px 0 2px;
    border-radius: calc(10px * var(--radius-scale, 1));
    font-size: 11.5px;
    line-height: 1.25;
    text-align: center;
    color: var(--color-m1);
    cursor: pointer;
  }
  .bgt.on {
    color: var(--color-tx);
    font-weight: 600;
  }
  .bgim {
    position: relative;
    width: 62px;
    height: 44px;
    border-radius: calc(10px * var(--radius-scale, 1));
    overflow: hidden;
    display: grid;
    place-items: center;
    background: var(--color-ground-detail);
    box-shadow: inset 0 0 0 1px var(--color-rule);
  }
  .bgt.on .bgim {
    outline: 2px solid var(--color-acc);
    outline-offset: 2px;
  }
  .bgim canvas {
    width: 100%;
    height: 100%;
    image-rendering: pixelated;
  }
  .bgim canvas.hide {
    display: none;
  }
  /* A picture seen through is drawn smooth, as it shows behind the app; dots stay in their cells. */
  .bgim canvas.soft {
    image-rendering: auto;
  }
  /* Every tile's label on one line, so "Your picture" is as tall as the others in every look's font. */
  .bgn {
    white-space: nowrap;
  }
  .bgdash {
    width: 14px;
    height: 2px;
    border-radius: 1px;
    background: var(--color-m2);
  }
  .bgplus {
    display: grid;
    place-items: center;
    color: var(--color-m1);
  }
  .bgown {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .bginks {
    display: flex;
    gap: 6px;
    justify-self: end;
  }
  .bgink {
    all: unset;
    box-sizing: border-box;
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    cursor: pointer;
  }
  .bgink .sw {
    width: 20px;
    height: 20px;
    border-radius: calc(10px * var(--radius-scale, 1));
  }
  .bgink.on .sw {
    outline: 2px solid var(--color-tx);
    outline-offset: 2px;
  }
  .bgnote {
    margin: 0;
    font-size: 12px;
    color: var(--color-m1);
  }
  .bgwarn {
    color: var(--color-red);
  }
  .bgline {
    padding: 10px 14px 12px;
    border-top: 1px solid var(--color-rule);
  }
  /* The band under the tiles: the picked background's own settings, on the card's quieter ground. */
  .bgunder {
    background: var(--color-g);
    border-top: 1px solid var(--color-rule);
  }
  .bgunder > .srow:first-child {
    border-top: 0;
  }
  .touch .bgpics {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px 8px;
  }
  .touch .bgt {
    width: auto;
    min-height: 44px;
    font-size: 13px;
  }
  .touch .bgim {
    width: 100%;
    height: 56px;
  }
  .touch .bgink {
    width: 44px;
    height: 44px;
  }
  .touch .bgink .sw {
    width: 26px;
    height: 26px;
    border-radius: calc(13px * var(--radius-scale, 1));
  }
  .touch .bgrow {
    grid-template-columns: minmax(0, 1fr);
  }
  .touch .bgrow .seg3 {
    justify-self: stretch;
    display: grid;
    grid-template-columns: 1fr 1fr;
  }
  .touch .bginks {
    justify-self: start;
    gap: 4px;
  }
</style>
