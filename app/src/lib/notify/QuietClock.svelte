<script lang="ts">
  // Polish 12: the quiet hours on a bar of the whole day, shaded, a line at now, and a handle at each end. A handle is
  // dragged (snapping to 15 minutes) or moved with the keys (arrows 15 minutes, Page Up and Down an hour, Home and
  // End), as a slider is; `onmove` hears each step, with `done` once a drag is let go or a key has moved it. While the
  // quiet hours are off the shading is faint, and the handles still set the times the switch will turn on.
  import { TICKS, DAY, atFraction, clockWord, keyed, shaded, tickWord } from './quiet-clock';
  import { WRA } from '../screens/settings/words-r23s-alerts';
  import './quiet-clock.css';

  let { from, to, on, now, onmove }: { from: number; to: number; on: boolean; now: number; onmove: (from: number, to: number, done: boolean) => void } = $props();
  let bar: HTMLElement | undefined = $state();
  let drag = $state<'from' | 'to' | null>(null);
  const parts = $derived(shaded(from, to));
  const pct = (m: number) => `${(m / DAY) * 100}%`;
  const valueOf = (h: 'from' | 'to') => (h === 'from' ? from : to);
  function put(h: 'from' | 'to', m: number, done: boolean) {
    if (h === 'from') onmove(m, to, done);
    else onmove(from, m, done);
  }
  function at(e: PointerEvent) {
    const r = bar!.getBoundingClientRect();
    return atFraction((e.clientX - r.left) / Math.max(1, r.width));
  }
  function down(h: 'from' | 'to', e: PointerEvent) {
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    (e.currentTarget as HTMLElement).focus();
    drag = h;
  }
  function move(h: 'from' | 'to', e: PointerEvent) {
    if (drag !== h) return;
    const m = at(e);
    if (m !== valueOf(h)) put(h, m, false);
  }
  function up(h: 'from' | 'to', e: PointerEvent) {
    if (drag !== h) return;
    drag = null;
    put(h, at(e), true);
  }
  function key(h: 'from' | 'to', e: KeyboardEvent) {
    const m = keyed(valueOf(h), e.key);
    if (m === null) return;
    e.preventDefault();
    put(h, m, true);
  }
</script>

<div class="qclock" class:qoff={!on}>
  <div class="qbar" bind:this={bar} role="group" aria-label={WRA.clockLabel}>
    <span class="qfill" aria-hidden="true">
      {#each parts as p, i (i)}<i class="qsh" style:left="{p.left}%" style:width="{p.width}%"></i>{/each}
      <i class="qnowl" style:left={pct(now)} title={WRA.nowLabel(clockWord(now))}></i>
    </span>
    {#each ['from', 'to'] as const as h (h)}
      <span
        class="qh k"
        class:drag={drag === h}
        style:left={pct(valueOf(h))}
        role="slider"
        tabindex="0"
        aria-label={h === 'from' ? WRA.startLabel : WRA.endLabel}
        aria-valuemin={0}
        aria-valuemax={DAY - 1}
        aria-valuenow={valueOf(h)}
        aria-valuetext={clockWord(valueOf(h))}
        data-h={h}
        onpointerdown={(e) => down(h, e)}
        onpointermove={(e) => move(h, e)}
        onpointerup={(e) => up(h, e)}
        onpointercancel={() => (drag = null)}
        onkeydown={(e) => key(h, e)}
      ></span>
    {/each}
  </div>
  <div class="qticks num" aria-hidden="true">
    {#each TICKS as t, i (i)}<span>{tickWord(t)}</span>{/each}
  </div>
</div>
