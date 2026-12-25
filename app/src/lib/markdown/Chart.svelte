<script lang="ts">
  // Round 15, lane visuals (part 4): bars, lines and areas, as drawn (pass3/1-chart). The axis on the left, round
  // dashes of the grid, bars with round tops grouped by their label (stacked past four series, or when the chart says
  // `stacked`), two series in the accent's two tones (Solar's duotone), more in the series colours. A pointer over a
  // label (or the arrow keys, Home and End, once it has the focus) shows each series' value there and the change
  // between two; a screen reader hears the same words. Nothing runs while it is still.
  import { colourOf, fmt, ticks, type Point, type Spec } from './visual';
  import { WM } from '../media/words-media';

  let { spec, full = false, touch = false, inspect, selected, base }: { selected?:string|null; base?:string|null; inspect?: (label: string) => void; spec: Spec; full?: boolean; touch?: boolean } = $props();
  let w = $state(560);
  let hBox = $state(0);
  let at = $state<number | null>(null);
  let px = $state(0);

  const series = $derived([...new Set(spec.points.map((p) => p.series ?? spec.title ?? ''))]);
  const value = (p: Point) => p.display ?? fmt(p.value) + (spec.unit ? (spec.unit === '%' ? '%' : ' ' + spec.unit) : '');
  // Keep the scale legible even for sub-cent ticks and very large values.
  const scaleWord = (v: number) => v && (Math.abs(v) >= 1e6 || Math.abs(v) < 0.01)
    ? Number(v.toPrecision(3)).toExponential() : fmt(v, 3);
  // Large, it takes the card's height.
  const H = $derived(full ? Math.max(300, hBox - 8) : touch ? 230 : 250);

  const g = $derived.by(() => {
    const s = spec;
    const labels = [...new Set(s.points.map((p) => p.label))];
    const n = series.length;
    const bar = s.kind === 'bar';
    const stacked = bar && (s.stacked || n > 4);
    const index = new Map<string, Map<string, Point>>();
    for (const p of s.points) {
      const row = index.get(p.label) ?? new Map<string, Point>();
      const name = p.series ?? s.title ?? '';
      if (!row.has(name)) row.set(name, p);
      index.set(p.label, row);
    }
    const at = (l: string, name: string) => index.get(l)?.get(name);
    const byLabel = labels.map((l) => series.map((name) => at(l, name)));
    const sums = byLabel.map((row) => [row.reduce((a, p) => a + Math.max(p?.value ?? 0, 0), 0), row.reduce((a, p) => a + Math.min(p?.value ?? 0, 0), 0)]);
    const vals = s.points.map((p) => p.value);
    const hi = stacked ? Math.max(0, ...sums.map((x) => x[0])) : Math.max(0, ...vals);
    const lo = stacked ? Math.min(0, ...sums.map((x) => x[1])) : Math.min(0, ...vals);
    const marks = ticks(lo, hi);
    const axis = Math.max(30, ...marks.map((m) => scaleWord(m).length * 9 + 10));
    const plot = Math.max(1, w - axis - 2);
    const slot = plot / Math.max(1, labels.length);
    // Wordy comparisons are easier to scan as a list. Negative, grouped and
    // stacked values retain their shared zero line and series alignment.
    const long = labels.some(l => l.length * 7 + 10 > slot);
    const horizontal = bar && !stacked && n === 1 && lo >= 0 && labels.length <= 20 && long;
    const every = long ? Math.max(1, Math.ceil(84 / slot)) : 1;
    const top = 22, bottom = H - (long ? 62 : 42) - (bar && lo < 0 ? 14 : 0);
    const y = (v: number) => top + (bottom - top) * (1 - (v - marks[0]) / (marks[marks.length - 1] - marks[0] || 1));
    const cx = (k: number) => axis + slot * (k + 0.5);
    const gap = slot > 30 ? 4 : 0;
    const groups = bar && !stacked ? n : 1;
    const bw = Math.max(1, Math.min(bar && !stacked ? (touch ? 22 : 30) : 34, ((slot * 0.62) - gap * (groups - 1)) / groups));
    const round = (x: number, t: number, b: number) => {
      const r = Math.min(7, bw / 2, Math.abs(t - b));
      return t <= b ? `M${x} ${b} V${t + r} Q${x} ${t} ${x + r} ${t} H${x + bw - r} Q${x + bw} ${t} ${x + bw} ${t + r} V${b} Z` : `M${x} ${b} V${t - r} Q${x} ${t} ${x + r} ${t} H${x + bw - r} Q${x + bw} ${t} ${x + bw} ${t - r} V${b} Z`;
    };
    const zero = y(Math.max(lo, Math.min(0, hi)));
    const bars: { d: string; c: string; key: string }[] = [];
    const labelsOver: { x: number; y: number; t: string; strong: boolean }[] = [];
    if (bar && !horizontal)
      byLabel.forEach((row, k) => {
        if (stacked) {
          let up = 0,
            down = 0;
          row.forEach((p, j) => {
            if (!p) return;
            const from = p.value >= 0 ? up : down;
            const to = from + p.value;
            if (p.value >= 0) up = to;
            else down = to;
            const x = cx(k) - bw / 2;
            const t = Math.min(y(from), y(to)),
              b = Math.max(y(from), y(to));
            bars.push({ d: `M${x} ${t} h${bw} V${b} h${-bw} Z`, c: colourOf(j, n), key: `${k}-${j}` });
          });
        } else {
          const width = groups * bw + (groups - 1) * gap;
          row.forEach((p, j) => {
            if (!p) return;
            const x = cx(k) - width / 2 + j * (bw + gap);
            bars.push({ d: round(x, y(p.value), zero), c: colourOf(j, n), key: `${k}-${j}` });
            if (labels.length <= 8 && n <= 3 && (n === 1 ? slot : bw + gap) >= scaleWord(p.value).length * 9 + 6) labelsOver.push({ x: x + bw / 2, y: p.value >= 0 ? y(p.value) - 6 : y(p.value) + 14, t: scaleWord(p.value), strong: j === n - 1 });
          });
        }
      });
    const lines = bar
      ? []
      : series.map((name, j) => {
          const pts = labels
            .map((l, k) => {
              const p = at(l, name);
              return p ? { x: cx(k), y: y(p.value) } : null;
            })
            .filter((p): p is { x: number; y: number } => !!p);
          const d = pts.map((p, i) => (i ? 'L' : 'M') + p.x.toFixed(1) + ' ' + p.y.toFixed(1)).join(' ');
          const area = s.kind === 'area' && pts.length ? `${d} L${pts[pts.length - 1].x.toFixed(1)} ${zero} L${pts[0].x.toFixed(1)} ${zero} Z` : '';
          return { d, area, c: colourOf(j, n), dots: pts.length <= 40 ? pts : [] };
        });
    return {
      labels,
      byLabel,
      axis,
      plot,
      top,
      bottom,
      slot,
      cx,
      marks: marks.map((m) => ({ y: y(m), t: scaleWord(m), zero: m === 0 })),
      horizontal, long, max: marks[marks.length - 1] || 1,
      // Disjoint cells bound even an unbroken word. Put each tick at its
      // actual data position, clamping the two edge labels inside the plot.
      lab: labels.flatMap((l, k) => {
        if (k % every) return [];
        const width = Math.min(plot, slot * every);
        const x = cx(k);
        return [{ l, x, left: Math.max(axis, x - width / 2), right: Math.min(w, x + width / 2) }];
      }),
      bars,
      labelsOver,
      lines,
      ys: byLabel.map((row) => row.map((p) => (p ? y(p.value) : null))),
    };
  });

  /** What the pointer or the keys point at, in words. */
  const read = $derived.by(() => {
    if (at === null || !g.byLabel[at]) return null;
    const row = g.byLabel[at];
    const rows = series.map((name, j) => ({ name: name || spec.title || '', c: colourOf(j, series.length), v: row[j] ? value(row[j]!) : '—' }));
    let change: { t: string; down: boolean } | null = null;
    if (series.length === 2 && row[0] && row[1] && row[0].value !== 0) {
      const pct = Math.round(((row[1].value - row[0].value) / Math.abs(row[0].value)) * 100);
      change = { t: pct === 0 ? WM.same : pct > 0 ? WM.higher(pct) : WM.lower(-pct), down: pct < 0 };
    }
    const said = `${g.labels[at]}: ${rows.map((r) => (series.length > 1 ? `${r.name} ${r.v}` : r.v)).join(', ')}${change ? '. ' + change.t : ''}`;
    return { label: g.labels[at], rows, change, said };
  });
  function point(e: PointerEvent) {
    if (g.horizontal) {
      const row = (e.target as Element).closest<HTMLElement>('[data-row]');
      at = row ? Number(row.dataset.row) : null;
      return;
    }
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const x = e.clientX - box.left;
    const k = Math.floor((x - g.axis) / g.slot);
    at = k >= 0 && k < g.labels.length ? k : null;
    px = x;
  }
  function key(e: KeyboardEvent) {
    if ((e.key === 'Enter' || e.key === ' ') && at !== null && inspect) {
      e.preventDefault();
      inspect(g.labels[at]);
      return;
    }
    const last = g.labels.length - 1;
    const now = at ?? -1;
    const direction = g.horizontal && e.key === 'ArrowDown' ? 'ArrowRight' : g.horizontal && e.key === 'ArrowUp' ? 'ArrowLeft' : e.key;
    const next = { ArrowRight: Math.min(last, now + 1), ArrowLeft: Math.max(0, now < 0 ? 0 : now - 1), Home: 0, End: last }[direction];
    if (next === undefined) {
      if (e.key === 'Escape' && at !== null) (at = null), e.stopPropagation();
      return;
    }
    e.preventDefault();
    at = next;
    px = g.cx(next);
  }
  let popWidth = $state(180);
  const popLeft = $derived(Math.max(4, Math.min(w - popWidth - 4, px + 16)));
  // Every value at once, for a screen reader (as the chart said before it had a readout): the first 60.
  const sid = `vch-${Math.random().toString(36).slice(2, 9)}`;
  const summary = $derived(spec.points.slice(0, 60).map((p) => `${p.label}: ${value(p)}`).join(', ') + (spec.points.length > 60 ? `, ${WM.moreP(spec.points.length - 60)}` : ''));
</script>

<div class="vch" class:big={full && !g.horizontal} bind:clientWidth={w} bind:clientHeight={hBox}>
  <!-- An application: the arrow keys move along the labels, which a list of SVG marks does not know. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events -->
  <div class="vch-plot" role="application" tabindex="0" aria-label="{spec.title ?? WM.chart}. {WM.readoutHint} Press Enter to inspect the selected results." aria-describedby={sid} onpointermove={point} onpointerdown={point} onclick={() => { if (at !== null) inspect?.(g.labels[at]); }} onpointerleave={(e) => e.pointerType === 'mouse' && (at = null)} onkeydown={key} onblur={() => (at = null)}>
    {#if g.horizontal}
      <div class="vch-rows">
        {#each g.byLabel as row, i (i)}
          {@const p = row[0]!}
          <div class="vch-row" class:active={at === i||g.labels[i]===selected||g.labels[i]===base} data-row={i}>
            <span class="vch-row-name">{p.label}</span>
            <b class="vch-row-value">{value(p)}</b>
            <span class="vch-track"><i style:width={100 * p.value / g.max + '%'}></i></span>
          </div>
        {/each}
      </div>
    {:else}
      <svg width={w} height={H} viewBox="0 0 {w} {H}" aria-hidden="true">
        {#if at !== null}<rect class="vch-band" x={g.cx(at) - g.slot / 2 + Math.min(6, g.slot / 8)} y={g.top - 12} width={Math.max(1, g.slot - Math.min(12, g.slot / 4))} height={g.bottom - g.top + 12} rx={Math.min(12, g.slot / 4)} />{/if}
        {#each [base,selected] as name,j (j)}
          {@const ix=name===null||name===undefined?-1:g.labels.indexOf(name)}
          {#if ix>=0}<rect fill="var(--color-acc)" opacity={j===0?0.1:0.16} x={g.cx(ix)-g.slot/2} y={g.top} width={g.slot} height={g.bottom-g.top} />{/if}
        {/each}
        {#each g.marks as m, i (i)}
          <line class="vch-grid" class:zero={m.zero} x1={g.axis} x2={w} y1={m.y + 0.5} y2={m.y + 0.5} />
          <text class="vch-ax" x={g.axis - 8} y={m.y + 4} text-anchor="end">{m.t}</text>
        {/each}
        {#each g.bars as b (b.key)}<path d={b.d} fill={b.c} />{/each}
        {#each g.labelsOver as t, i (i)}<text class="vch-v" class:strong={t.strong} x={t.x} y={t.y} text-anchor="middle">{t.t}</text>{/each}
        {#each g.lines as l, i (i)}
          {#if l.area}<path class="vch-area" d={l.area} fill={l.c} />{/if}
          <path class="vch-ln" d={l.d} stroke={l.c} />
          {#each l.dots as p, j (j)}<circle cx={p.x} cy={p.y} r="3" fill={l.c} />{/each}
        {/each}
        {#if at !== null && g.lines.length}
          <line class="vch-guide" x1={g.cx(at)} x2={g.cx(at)} y1={g.top - 6} y2={g.bottom} />
          {#each g.ys[at] ?? [] as yy, j (j)}{#if yy !== null}<circle class="vch-on" cx={g.cx(at)} cy={yy} r="4.5" fill={colourOf(j, series.length)} />{/if}{/each}
        {/if}
        {#each g.lab as l, i (i)}<line class="vch-grid" x1={l.x} x2={l.x} y1={g.bottom} y2={g.bottom + 4} />{/each}
      </svg>
      {#each g.lab as l, i (i)}
        <span class="vch-ax vch-lab" class:long={g.long} aria-hidden="true"
          style:left={l.left + 'px'} style:width={l.right - l.left + 'px'} style:top={H - (g.long ? 52 : 32) + 'px'}>{l.l}</span>
      {/each}
    {/if}
    {#if read && !g.horizontal}
      <div class="vc-pop" bind:offsetWidth={popWidth} style:left="{popLeft}px" style:top="{touch ? 4 : 10}px" aria-hidden="true">
        <div class="vc-ph">{read.label}</div>
        {#each read.rows as r, i (i)}<div class="vc-pr"><i class="vc-dot" style:background={r.c}></i>{#if series.length > 1}{r.name}{/if}<b>{r.v}</b></div>{/each}
        {#if read.change}<div class="vc-pg" class:down={read.change.down}>{read.change.t}</div>{/if}
      </div>
    {/if}
    <span class="vc-sr" id={sid}>{summary}</span>
    <span class="vc-sr" aria-live="polite">{read?.said ?? ''}</span>
  </div>
</div>
