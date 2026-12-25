<script lang="ts">
  // Settings → Appearance → Working threads (round 25, lane fix; Sam: "let users pick 1 or the other (icon working
  // glow or the line one)"): the glow round a working row's picture, or a line under the row, never both. Glow by
  // default. A preference of this device (work-mark.svelte.ts), so it shows even when the engine's settings can't be
  // read. On a phone the chosen one's short name sits at the row's right, as Mode's does.
  import { WORK_MARKS, setWorkMark, workMark, type WorkMark } from '../../work-mark.svelte';
  import { useApp } from '../../state/context';
  import { WR25F } from '../../words-r25-fix';
  import './work-mark-r25.css';

  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  function arrows(e: KeyboardEvent) {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const next = WORK_MARKS[(WORK_MARKS.indexOf(workMark.chosen) + d + WORK_MARKS.length) % WORK_MARKS.length];
    setWorkMark(next);
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-v="${next}"]`)?.focus();
  }
  const pick = (m: WorkMark) => setWorkMark(m);
</script>

<div class="srow wmrow" class:touch>
  <span class="sl" id="ap-wm">{WR25F.title}{#if !touch}<small>{WR25F.help}</small>{/if}</span>
  {#if touch}<span class="accnow" aria-hidden="true">{WR25F.short[workMark.chosen]}</span>{/if}
  <span class="seg3 two" data-find={WR25F.title} role="radiogroup" aria-labelledby="ap-wm" tabindex="-1" onkeydown={arrows}>
    {#each WORK_MARKS as m (m)}
      {@const on = workMark.chosen === m}
      <button class="k" class:on role="radio" data-v={m} tabindex={on ? 0 : -1} aria-checked={on} onclick={() => pick(m)}>{WR25F.names[m]}</button>
    {/each}
  </span>
</div>
