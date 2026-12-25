<script lang="ts">
  // Round 15, lane visuals (part 5): a Mermaid Gantt chart, read by mermaid-more.ts and drawn here: each task a row
  // with its name, its bar from its start to its end on one time line across the card (done in the accent's pale
  // tone, active in the accent, critical in red, a milestone a diamond), its section's name above its first row, and
  // the dates along the top. Fits the card's width; many rows scroll inside it.
  import type { Gantt } from './mermaid-more';
  import { WM } from '../media/words-media';

  let { gantt, full = false, touch = false }: { gantt: Gantt; full?: boolean; touch?: boolean } = $props();
  let w = $state(600);
  const DAY = 86_400_000;
  const fmtDay = (t: number) => new Date(t).toLocaleDateString('en', { month: 'short', day: 'numeric', timeZone: 'UTC' });
  const d = $derived.by(() => {
    const ts = gantt.tasks;
    const lo = Math.min(...ts.map((t) => t.from)),
      hi = Math.max(...ts.map((t) => t.to));
    const span = Math.max(DAY, hi - lo);
    const left = touch ? 112 : 168;
    const plot = Math.max(1, w - left - 32);
    const x = (t: number) => left + ((t - lo) / span) * plot;
    const ROW = 30,
      TOP = 30,
      SEC = 26;
    const rows: { y: number; t: (typeof ts)[number]; section?: string }[] = [];
    let y = TOP;
    let last = '\u0000';
    for (const t of ts) {
      if (t.section !== last) {
        last = t.section;
        if (t.section) {
          rows.push({ y, t, section: t.section });
          y += SEC;
        }
      }
      rows.push({ y, t });
      y += ROW;
    }
    // Ticks: about one every 90 px, on whole days.
    const n = Math.max(1, Math.floor(plot / 90));
    const step = Math.max(DAY, Math.ceil(span / n / DAY) * DAY);
    const ticks: { x: number; t: string }[] = [];
    for (let t = Math.ceil(lo / DAY) * DAY; t <= hi + 1 && ticks.length < 40; t += step) ticks.push({ x: x(t), t: fmtDay(t) });
    const said = ts.map((t) => WM.taskWords(t.name, fmtDay(t.from), fmtDay(t.to))).join('. ');
    return { x, rows, ticks, height: y + 8, left, ROW, TOP, said };
  });
</script>

<div class="vgt" class:full role="img" aria-label="{WM.tasks(gantt.tasks.length)}. {d.said}">
  <div class="vgt-in" bind:clientWidth={w}>
  <svg width={w} height={d.height} viewBox="0 0 {w} {d.height}" aria-hidden="true">
    {#each d.ticks as k, i (i)}
      <line class="vgt-grid" x1={k.x} x2={k.x} y1={d.TOP - 6} y2={d.height - 4} />
      <text class="vgt-ax" x={k.x} y="16" text-anchor="middle">{k.t}</text>
    {/each}
    {#each d.rows as r, i (i)}
      {#if !r.section && r.t.tag === 'milestone'}
        {@const cx = d.x(r.t.from)}
        <path class="vgt-ms" d="M{cx} {r.y + 6} l9 9 l-9 9 l-9 -9 z" />
      {:else if !r.section}
        <rect class="vgt-bar {r.t.tag}" x={d.x(r.t.from)} y={r.y + 6} width={Math.max(6, d.x(r.t.to) - d.x(r.t.from))} height={d.ROW - 12} rx="6" />
      {/if}
    {/each}
  </svg>
  {#each d.rows as r, i (i)}{#if r.section}<span class="vgt-sec" title={r.section} style:top="{r.y}px">{r.section}</span>{:else}<span class="vgt-n" title={r.t.name} style:top="{r.y}px" style:width="{d.left - 12}px" style:height="{d.ROW}px">{r.t.name}</span>{/if}{/each}
  </div>
</div>
