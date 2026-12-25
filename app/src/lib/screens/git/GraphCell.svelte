<script lang="ts">
  // One row of a history's graph (PANELS-20): the lanes that pass it, join it and leave it, and its commit's dot. The
  // current branch's first-parent line in the accent, the others in grey (colour carries no other meaning here).
  import { lanePitch, pathsOf, type GraphRow } from './graph';

  let { row, lanes, h }: { row: GraphRow | undefined; lanes: number; h: number } = $props();
  const W = $derived(lanePitch(lanes));
  const X0 = 7;
  const width = $derived(X0 * 2 + (lanes - 1) * W);
  const paths = $derived(row ? pathsOf(row, W, h, X0) : []);
  const cx = $derived(X0 + (row?.col ?? 0) * W);
</script>

<svg class="gg" width={width} height={h} viewBox="0 0 {width} {h}" aria-hidden="true">
  {#each paths as p, i (i)}<path d={p.d} class:main={p.main} />{/each}
  {#if row}<circle cx={cx} cy={h / 2} r={Math.min(row.merge ? 3 : 4, Math.max(1.6, W * .45))} class:main={row.main} class:merge={row.merge} />{/if}
</svg>
