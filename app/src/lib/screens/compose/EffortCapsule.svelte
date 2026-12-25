<script lang="ts">
  // Round 27 (lane picker, Sam's 77 F, drawings r27-notes/11-effort-2.html F and 12-model-picker.html): effort in the
  // model picker is a capsule. It fills as effort rises, the chosen level written on the fill; the fill's end is flat
  // where it meets the knob. Drag the knob, press the capsule or a level's name under it; Auto (the model's own effort)
  // is a small key of its own above it. The levels are the model's own (three for Codex). One radio group, so the arrow
  // keys and a screen reader go through Auto and the levels as before (nav.ts `[data-seg]`).
  // Round 28 (lane themes, Sam's 107 E and 106; r28-notes/23-effort-motion.html E, 27-effort-themes.html): way E,
  // counter and clicks. The level's name rolls like a counter, the notches the fill passes flash one after another, and
  // a soft pill slides under the chosen level's name. Its colours are the theme's effort tokens (by default three
  // shades of the accent, theme/effort.ts), and the theme's fill motion plays inside the fill (sheen and drift in CSS,
  // grain, sparkle and pixels on a canvas, effort-fx.ts). Reduced motion or Effects off: it moves straight to the
  // level, the notches don't flash and the fill is still.
  import { onMount } from 'svelte';
  import { WK } from './words-keys';
  import { WSH } from './words-sheet';
  import { WPK } from '../../words-r27-picker';
  import { watchEffortRamp } from '../../theme/effort';
  import { CANVAS_MOTIONS, runFillMotion, type CanvasMotion } from './effort-fx';

  let {
    levels,
    effort,
    whose,
    onEffort,
  }: {
    levels: readonly string[];
    /** The chosen level; undefined is Auto. */
    effort: string | undefined;
    /** The model it is for, in its heading. */
    whose: string;
    /** '' chooses Auto. */
    onEffort: (e: string) => void;
  } = $props();
  /** While the knob is dragged: the level under it (shown, chosen when let go). */
  let dragAt = $state<number | null>(null);
  let cap: HTMLElement | null = $state(null);
  let cv: HTMLCanvasElement | null = $state(null);
  const chosen = $derived(effort ? levels.indexOf(effort) : -1);
  const at = $derived(dragAt ?? chosen);
  const n = $derived(levels.length);
  /** How far across the fill reaches: level k's knob stands at (k + 1) / n of the way between the two ends. */
  const f = $derived(at < 0 ? 0 : (at + 1) / n);
  /** The theme's fill motion (the root's data-look-fill-motion, theme/compile.ts). */
  let motion = $state('sheen');
  /** The notches flashing now, as the fill passes them. */
  let hit = $state<Record<number, boolean>>({});

  /** The level a point across the capsule falls in. */
  function levelAt(x: number): number {
    const r = cap?.getBoundingClientRect();
    if (!r || !n) return -1;
    const fr = (x - r.left - 13) / Math.max(1, r.width - 26);
    return Math.min(n - 1, Math.max(0, Math.round(fr * n) - 1));
  }
  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    cap?.setPointerCapture(e.pointerId);
    dragAt = levelAt(e.clientX);
  }
  function move(e: PointerEvent) {
    if (dragAt !== null) dragAt = levelAt(e.clientX);
  }
  function up() {
    if (dragAt === null) return;
    const i = dragAt;
    dragAt = null;
    if (i >= 0 && levels[i] !== effort) onEffort(levels[i]);
  }

  const quiet = () =>
    typeof document === 'undefined' ||
    document.documentElement.getAttribute('data-effects') === 'off' ||
    (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches);
  // The clicks: notch k stands at level k's place (k = 0 … n − 2); going from one level to another flashes the ones
  // between, one after another in the direction of travel (60 ms, then one each 70 ms, each lit 160 ms).
  const timers = new Set<ReturnType<typeof setTimeout>>();
  let was = -2;
  $effect(() => {
    const now = at;
    const before = was;
    was = now;
    if (before === -2 || before === now || quiet()) return;
    const lo = Math.min(now, before);
    const hi = Math.max(now, before);
    for (let k = Math.max(0, lo); k < hi && k < n - 1; k++) {
      const order = now > before ? k - lo : hi - 1 - k;
      const on = setTimeout(() => {
        timers.delete(on);
        hit = { ...hit, [k]: true };
        const off = setTimeout(() => {
          timers.delete(off);
          hit = { ...hit, [k]: false };
        }, 160);
        timers.add(off);
      }, 60 + order * 70);
      timers.add(on);
    }
  });

  // Size labels by their words. Only tighten the row if the current model and font need it.
  let ticks = $state<HTMLDivElement>();
  function position(row: HTMLDivElement, index: number) {
    const key = row.querySelectorAll('button')[Math.max(0, index)];
    if (!key) return;
    const x = key.offsetLeft;
    const width = key.offsetWidth;
    row.style.setProperty('--tick-x', x + 'px');
    row.style.setProperty('--tick-w', width + 'px');
    // If even wrapped words exceed the picker, reveal the choice without scrolling the page.
    if (x < row.scrollLeft) row.scrollLeft = x;
    else if (x + width > row.scrollLeft + row.clientWidth) row.scrollLeft = x + width - row.clientWidth;
  }
  function fitLabels() {
    const row = ticks;
    const last = row?.lastElementChild;
    if (!row || !(last instanceof HTMLButtonElement)) return;
    // The sliding highlight can extend past the last button during a theme or size change.
    const overflows = () => last.offsetLeft + last.offsetWidth > row.clientWidth;
    row.classList.remove('tight', 'wrap', 'variable');
    const keys = row.querySelectorAll('button');
    if (Array.from(keys).some(key => key.offsetWidth > Math.ceil(row.clientWidth / keys.length))) {
      row.classList.add('variable');
    }
    if (overflows()) row.classList.add('tight');
    if (overflows()) row.classList.add('wrap');
    position(row, at);
  }
  $effect(() => {
    if (ticks) position(ticks, at);
  });
  $effect(() => {
    if (!ticks || !levels.length) return;
    const observer = new ResizeObserver(fitLabels);
    observer.observe(ticks);
    for (const key of ticks.querySelectorAll('button')) observer.observe(key);
    return () => observer.disconnect();
  });

  onMount(() => {
    const read = () => (motion = document.documentElement.getAttribute('data-look-fill-motion') || 'sheen');
    read();
    const off = watchEffortRamp(() => {
      read();
      fx?.recolour();
      fitLabels();
    });
    return () => {
      off();
      timers.forEach(clearTimeout);
    };
  });
  // The canvas motions run while the capsule shows one.
  let fx: { stop(): void; recolour(): void } | null = null;
  $effect(() => {
    if (!cap || !cv || !CANVAS_MOTIONS.includes(motion)) return;
    const run = runFillMotion(cap, cv, motion as CanvasMotion, () => ({ lv: at < 0 ? -1 : n > 1 ? at / (n - 1) : 1, f }));
    fx = run;
    return () => {
      run.stop();
      if (fx === run) fx = null;
    };
  });
</script>

<div class="meff r27" data-effort>
  <div class="mseg mcap-g" role="radiogroup" aria-labelledby="mm-effort" data-seg>
    <div class="mer">
      <span class="pgh ell" id="mm-effort">{WK.effortFor(whose)}</span>
      <button class="msk mauto k" class:on={at < 0} data-mi data-auto role="radio" aria-checked={chosen < 0} aria-label={`${WSH.auto}: ${WSH.autoTip}`} data-tip={WSH.autoTip} onclick={() => effort && onEffort('')}>{WSH.auto}</button>
    </div>
    <!-- The capsule is for the pointer; the keyboard and a screen reader have the radios under it. -->
    <div
      class="mcap"
      class:auto={at < 0}
      class:drag={dragAt !== null}
      data-fill={motion}
      bind:this={cap}
      style:--f={f}
      style:--lv={at < 0 ? 0 : n > 1 ? at / (n - 1) : 1}
      aria-hidden="true"
      onpointerdown={down}
      onpointermove={move}
      onpointerup={up}
      onpointercancel={() => (dragAt = null)}
    >
      <span class="mcfill">
        {#if motion === 'sheen' || motion === 'drift'}
          {#key chosen}<i class={motion === 'sheen' ? 'mcsheen' : 'mcdrift'}></i>{/key}
        {:else if CANVAS_MOTIONS.includes(motion)}<canvas class="mcfx" class:px={motion === 'pixels'} bind:this={cv}></canvas>{/if}
      </span>
      {#each levels.slice(0, -1) as _, k (k)}<i class="mnotch" class:past={k < at} class:hit={hit[k]} style:--k={(k + 1) / n}></i>{/each}
      <b class="mcword"><span class="mroll" style:--at={Math.max(0, at)}>{#each levels as ef (ef)}<span>{WPK.level(ef)}</span>{/each}</span></b>
      <span class="mknob"></span>
    </div>
    <div class="mticks" bind:this={ticks}>
      <i class="mtsel" class:auto={at < 0}></i>
      {#each levels as ef, k (ef)}
        <button class="msk mtick k" class:on={k === at} data-mi role="radio" aria-checked={k === chosen} onclick={() => ef !== effort && onEffort(ef)}><span data-label={WPK.level(ef)}>{WPK.level(ef)}</span></button>
      {/each}
    </div>
  </div>
</div>
