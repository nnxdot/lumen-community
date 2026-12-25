<script lang="ts">
  // A diagram in a reply (THREAD-01): a Mermaid diagram read by Lumen's own readers (mermaid.ts, mermaid-more.ts), or
  // a chart's `graph`. Nothing of it runs and Mermaid itself is never loaded. Round 15, lane visuals (part 5), as
  // drawn (pass3/2-diagram): in the visual card, fitted to the column; zoom by the keys, Ctrl and the wheel, a pinch or
  // + and -; drag (or the arrow keys) to move it once it is larger than the card; Expand for the whole window; Source
  // shows what the agent wrote. A graph's boxes take their words' size, lines turn with round corners, a line's words
  // sit in a pill; where the flow starts is the accent's tint, where it ends green's. Sequence diagrams and Gantt
  // charts have their own drawings; a pie and a timeline are drawn as the chart kinds. One Lumen cannot read is its
  // source, with a line that says so.
  import { layout, type End, type GNode, type Graph } from './mermaid';
  import { readMermaid, type Read } from './mermaid-more';
  import VisualCard from './VisualCard.svelte';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import { WM } from '../media/words-media';
  import { parts } from './parts.svelte';

  import { untrack } from 'svelte';
  import { trace } from './inspect';
  import { selection } from './selections.svelte';
  let { thread, scope='', v = '', graph, open = false, title, caption, source }: { scope?:string; thread?: string; v?: string; graph?: Graph; open?: boolean; title?: string; caption?: string; source?: string } = $props();
  const app = useApp();
  const picks=untrack(()=>selection(app,thread,scope+'|'+(source??v)));
  const touch = $derived(app.layout !== 'computer');
  // Round 18 (lane thread): one still being written waits as "Drawing" and is read once, when it is whole: drawn line by
  // line it grew at each line that streamed in, and the reply around it jumped.
  const read = $derived<Read | null>(graph ? { kind: 'flowchart', graph } : open ? null : readMermaid(v));
  const edges=$derived(read&&'graph' in read?read.graph.edges:[]);
  const active=$derived(picks.selected!==null?trace(picks.selected,edges,picks.down):null);
  const summary=$derived.by(()=>{
    if(!active||!drawn)return '';
    const origin=drawn.nodes.find(n=>n.id===picks.selected);
    const others=drawn.nodes.filter(n=>active.has(n.id)&&n!==origin).map(n=>n.label);
    return origin?.label+(picks.down?' is used by ':' requires ')+(others.join(', ')||'no other steps');
  });
  const text = $derived(source ?? v);
  let showSource = $state(false);
  let full = $state(false);
  // Round 18 (lane open): its sequence and Gantt drawings and a chart kind's card, at once once loaded (parts.svelte.ts).

  // ---------- a graph's drawing ----------
  const ACROSS = 28,
    ALONG = 52,
    LINE = 17;
  function size(n: GNode) {
    if (n.shape === 'start' || n.shape === 'end') return { w: 22, h: 22 };
    const longest = Math.max(n.label.length * 7.6, ...(n.lines ?? []).map((l) => l.length * 6.9));
    const w = Math.max(n.shape === 'diamond' ? 140 : 110, Math.min(240, longest + (n.shape === 'diamond' ? 56 : 30)));
    const lines = Math.min(12, n.lines?.length ?? 0);
    const wraps = n.label.length * 7.6 > w - 28 ? 1 : 0;
    const h = lines ? 36 + LINE * lines : n.shape === 'diamond' ? 52 : 40 + wraps * 16;
    return { w, h };
  }
  // A flowchart written left to right that would be too small to read across the card is laid top to bottom when
  // that reads larger.
  const drawn = $derived.by(() => {
    const g = read && 'graph' in read ? read.graph : null;
    if (!g || !g.nodes.length) return null;
    const a = drawGraph(g);
    if (g.dir === 'LR' && (cw - 8) / a.width < 0.75) {
      const b = drawGraph({ ...g, dir: 'TD' });
      if (Math.min(1, (cw - 8) / b.width) > (cw - 8) / a.width + 0.1) return b;
    }
    return a;
  });
  function drawGraph(g: Graph) {
    const at = layout(g);
    const lr = g.dir === 'LR';
    // A left-to-right link needs room for its caption between the nodes.
    const spacing = lr ? Math.max(ALONG, ...g.edges.map(e => Math.min(196, (e.label?.length ?? 0) * 8 + 40))) : ALONG;
    const sz = new Map(g.nodes.map((n) => [n.id, size(n)]));
    const layers: string[][] = [];
    for (const n of g.nodes) {
      const p = at.get(n.id)!;
      (layers[p.layer] ??= []).push(n.id);
    }
    for (const l of layers) l?.sort((a, b) => at.get(a)!.slot - at.get(b)!.slot);
    const along = (id: string) => (lr ? sz.get(id)!.w : sz.get(id)!.h);
    const across = (id: string) => (lr ? sz.get(id)!.h : sz.get(id)!.w);
    const depth = layers.map((l) => Math.max(0, ...(l ?? []).map(along)));
    const breadth = layers.map((l) => (l ?? []).reduce((a, id) => a + across(id), 0) + ACROSS * Math.max(0, (l?.length ?? 1) - 1));
    const wide = Math.max(...breadth);
    const pos = new Map<string, { x: number; y: number; w: number; h: number }>();
    let a0 = 0;
    layers.forEach((l, k) => {
      let c = (wide - breadth[k]) / 2;
      for (const id of l ?? []) {
        const s = sz.get(id)!;
        const centreAlong = a0 + depth[k] / 2;
        const centreAcross = c + across(id) / 2;
        pos.set(id, lr ? { x: centreAlong, y: centreAcross, ...{ w: s.w, h: s.h } } : { x: centreAcross, y: centreAlong, w: s.w, h: s.h });
        c += across(id) + ACROSS;
      }
      a0 += depth[k] + spacing;
    });
    // Links that skip a layer travel outside the intervening nodes.
    // Reserve the opposite margin for return links, including their captions.
    const jump = (e: Graph['edges'][number]) => at.get(e.to)!.layer - at.get(e.from)!.layer;
    const tagWidth = (t?: string) => t ? Math.min(180, t.length * 8 + 24) : 0;
    const margin = (out: boolean) => Math.max(28, ...g.edges.map(e =>
      (out ? jump(e) > 1 : jump(e) <= 0) ? lr ? 38 : 24 + tagWidth(e.label) : 0));
    const before = margin(true), after = margin(false);
    const width = lr ? a0 - spacing + 56 : wide + before + after;
    const height = lr ? wide + before + after : a0 - spacing + 56;
    for (const p of pos.values()) {
      p.x += lr ? 28 : before;
      p.y += lr ? before : 28;
    }
    const reached = new Set(g.edges.map((e) => e.to));
    const leaves = new Set(g.nodes.map((n) => n.id).filter((id) => !g.edges.some((e) => e.from === id)));
    const nodes = g.nodes.map((n) => ({ ...n, ...pos.get(n.id)!, start: g.edges.length > 0 && !reached.has(n.id) && n.shape !== 'start', last: g.edges.length > 0 && leaves.has(n.id) && reached.has(n.id) && n.shape !== 'end' }));
    const R = 10;
    const occupied = [...pos.values()];
    const extra: typeof g.edges = [];
    const edges = g.edges.map((e) => {
      const A = pos.get(e.from)!,
        B = pos.get(e.to)!;
      const forward = lr ? B.x - B.w / 2 > A.x + A.w / 2 : B.y - B.h / 2 > A.y + A.h / 2;
      let d: string;
      let end: { x: number; y: number; dx: number; dy: number };
      let start: { x: number; y: number; dx: number; dy: number };
      let label: { x: number; y: number } = { x: (A.x + B.x) / 2, y: (A.y + B.y) / 2 };
      const skip = jump(e) > 1;
      if (forward && !skip) {
        const s = lr ? { x: A.x + A.w / 2, y: A.y } : { x: A.x, y: A.y + A.h / 2 };
        const t = lr ? { x: B.x - B.w / 2, y: B.y } : { x: B.x, y: B.y - B.h / 2 };
        const mid = lr ? (s.x + t.x) / 2 : (s.y + t.y) / 2;
        const off = lr ? t.y - s.y : t.x - s.x;
        const r = Math.min(R, Math.abs(off) / 2, Math.abs(lr ? t.x - s.x : t.y - s.y) / 2);
        const sg = Math.sign(off);
        if (Math.abs(off) < 1) d = `M${s.x} ${s.y} L${t.x} ${t.y}`;
        else if (lr) d = `M${s.x} ${s.y} H${mid - r} Q${mid} ${s.y} ${mid} ${s.y + sg * r} V${t.y - sg * r} Q${mid} ${t.y} ${mid + r} ${t.y} H${t.x}`;
        else d = `M${s.x} ${s.y} V${mid - r} Q${s.x} ${mid} ${s.x + sg * r} ${mid} H${t.x - sg * r} Q${t.x} ${mid} ${t.x} ${mid + r} V${t.y}`;
        end = lr ? { ...t, dx: 1, dy: 0 } : { ...t, dx: 0, dy: 1 };
        start = lr ? { ...s, dx: -1, dy: 0 } : { ...s, dx: 0, dy: -1 };
        label = Math.abs(off) < 1 ? { x: (s.x + t.x) / 2, y: (s.y + t.y) / 2 } : lr ? { x: mid, y: (s.y + t.y) / 2 } : { x: (s.x + t.x) / 2, y: mid };
        if (!lr && Math.abs(off) >= 1) label = { x: t.x, y: mid };
      } else {
        // Skipped layers on the left (above for LR), returns on the right.
        const sign = skip ? -1 : 1;
        if (lr) {
          const s = { x: A.x, y: A.y + sign * A.h / 2 },
            t = { x: B.x, y: B.y + sign * B.h / 2 };
          const low = skip ? before / 2 : height - after / 2;
          d = `M${s.x} ${s.y} V${low - sign * R} Q${s.x} ${low} ${s.x + Math.sign(t.x - s.x) * R} ${low} H${t.x - Math.sign(t.x - s.x) * R} Q${t.x} ${low} ${t.x} ${low - sign * R} V${t.y}`;
          end = { ...t, dx: 0, dy: -sign };
          start = { ...s, dx: 0, dy: -sign };
          label = { x: (s.x + t.x) / 2, y: low };
        } else {
          const s = { x: A.x + sign * A.w / 2, y: A.y },
            t = { x: B.x + sign * B.w / 2, y: B.y };
          const side = skip ? before / 2 : width - after / 2;
          d = `M${s.x} ${s.y} H${side - sign * R} Q${side} ${s.y} ${side} ${s.y + Math.sign(t.y - s.y) * R} V${t.y - Math.sign(t.y - s.y) * R} Q${side} ${t.y} ${side - sign * R} ${t.y} H${t.x}`;
          end = { ...t, dx: -sign, dy: 0 };
          start = { ...s, dx: -sign, dy: 0 };
          label = { x: side, y: (s.y + t.y) / 2 };
        }
      }
      const w = tagWidth(e.label);
      // A long link can run past other nodes. Try its middle, then the
      // clear stretches at either end, keeping the caption on its own link.
      const candidates = [label];
      if (forward && !skip) {
        candidates.push(...(lr
          ? [{ x: A.x + A.w / 2 + w / 2 + 5, y: A.y }, { x: B.x - B.w / 2 - w / 2 - 5, y: B.y }]
          : [{ x: A.x, y: A.y + A.h / 2 + 17 }, { x: B.x, y: B.y - B.h / 2 - 17 }]));
      }
      const spot = e.label && candidates.find(({ x, y }) =>
        x >= w / 2 && x + w / 2 <= width && y >= 11 && y + 11 <= height &&
        !occupied.some(r => Math.abs(x - r.x) < (r.w + w) / 2 + 3 && Math.abs(y - r.y) < r.h / 2 + 14));
      if (spot) occupied.push({ ...spot, w, h: 22 });
      else if (e.label) extra.push(e);
      return { from:e.from,to:e.to,d, dashed: !!e.dashed, head: mark(e.head ?? 'arrow', end), tail: mark(e.tail ?? 'none', start), label: spot ? { ...spot, w, text: e.label } : null };
    });
    const names = new Map(g.nodes.map((n) => [n.id, n.label]));
    const said = WM.diagramSteps(g.nodes.length) + ' ' + g.edges.map((e) => WM.edgeWords(names.get(e.from)!, names.get(e.to)!, e.label)).join('. ');
    return { width, height, nodes, edges, said, extra: extra.map(e => WM.edgeWords(names.get(e.from)!, names.get(e.to)!, e.label)), count: g.nodes.length };
  }
  /** A line's end: a filled arrow, a hollow triangle (a class it extends), a filled or hollow diamond, or nothing. */
  function mark(k: End, p: { x: number; y: number; dx: number; dy: number }): { d: string; hollow: boolean } | null {
    if (k === 'none') return null;
    const { x, y, dx, dy } = p;
    const nx = -dy,
      ny = dx;
    const pt = (a: number, b: number) => `${(x + dx * a + nx * b).toFixed(1)} ${(y + dy * a + ny * b).toFixed(1)}`;
    if (k === 'arrow') return { d: `M${pt(0, 0)} L${pt(-8, 4.5)} L${pt(-8, -4.5)} Z`, hollow: false };
    if (k === 'tri') return { d: `M${pt(0, 0)} L${pt(-11, 6)} L${pt(-11, -6)} Z`, hollow: true };
    return { d: `M${pt(0, 0)} L${pt(-7, 5)} L${pt(-14, 0)} L${pt(-7, -5)} Z`, hollow: k === 'odia' };
  }

  // ---------- fit, zoom and move ----------
  let cw = $state(600);
  let vh = $state(0);
  let zoom = $state<number | null>(null);
  let tx = $state(0),
    ty = $state(0);
  const dims = $derived(drawn ? { w: drawn.width, h: drawn.height } : null);
  const fit = $derived(dims ? Math.min(1, (cw - 8) / dims.w, full && vh ? (vh - 8) / dims.h : Infinity) : 1);
  /** Where it starts: fitted, but never so small its words can't be read (a very wide diagram then moves). */
  const READABLE = 0.4;
  const z = $derived(zoom ?? Math.max(fit, Math.min(1, READABLE)));
  const viewH = $derived(dims ? (full ? Math.max(200, vh) : Math.min(touch ? 480 : 560, Math.max(120, dims.h * z + 8))) : 0);
  // Fitted: as it starts and all of it in the card. Taller than the card, it moves by a drag even so.
  const fitted = $derived(zoom === null && fit >= READABLE && (!dims || full || dims.h * z + 8 <= viewH + 1));
  // On touch a finger scrolls the conversation until the diagram is zoomed (a pinch) or large.
  const moves = $derived(!fitted && (!touch || zoom !== null || full));
  const x0 = $derived(dims ? (fitted || zoom === null ? (cw - dims.w * z) / 2 : tx) : 0);
  const y0 = $derived(dims ? (fitted || zoom === null ? Math.max(4, (viewH - dims.h * z) / 2) : ty) : 0);
  function zoomTo(nz: number, cx = cw / 2, cy = viewH / 2) {
    if (!dims) return;
    const next = Math.max(Math.min(fit, 0.2), Math.min(4, nz));
    // Keep the point under (cx, cy) where it is.
    const px = (cx - x0) / z,
      py = (cy - y0) / z;
    tx = cx - px * next;
    ty = cy - py * next;
    zoom = Math.abs(next - fit) < 0.001 ? null : next;
  }
  const pts = new Map<number, { x: number; y: number }>();
  let pinch = 0;
  function down(e: PointerEvent) {
    if (e.button > 0 || (e.target as Element).closest('button')) return;
    pts.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pts.size === 2) {
      const [a, b] = [...pts.values()];
      pinch = Math.hypot(a.x - b.x, a.y - b.y);
    }
    if (moves || pts.size === 2 || e.pointerType === 'mouse') (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    const p = pts.get(e.pointerId);
    if (!p) return;
    const dx = e.clientX - p.x,
      dy = e.clientY - p.y;
    p.x = e.clientX;
    p.y = e.clientY;
    if (pts.size === 2) {
      const [a, b] = [...pts.values()];
      const d = Math.hypot(a.x - b.x, a.y - b.y);
      const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
      if (pinch) zoomTo(z * (d / pinch), (a.x + b.x) / 2 - box.left, (a.y + b.y) / 2 - box.top);
      pinch = d;
    } else if (moves) {
      const nx = x0 + dx,
        ny = y0 + dy;
      if (zoom === null) zoom = z;
      tx = nx;
      ty = ny;
    }
  }
  const up = (e: PointerEvent) => {
    pts.delete(e.pointerId);
    if (pts.size < 2) pinch = 0;
  };
  function wheel(e: WheelEvent) {
    // Only a trackpad's pinch or Ctrl and the wheel: a plain wheel scrolls the conversation.
    if (!e.ctrlKey && !e.metaKey) return;
    e.preventDefault();
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    zoomTo(z * Math.exp(-e.deltaY * 0.01), e.clientX - box.left, e.clientY - box.top);
  }
  function key(e: KeyboardEvent) {
    const step = 40;
    if (e.key === '+' || e.key === '=') zoomTo(z * 1.25);
    else if (e.key === '-') zoomTo(z / 1.25);
    else if (e.key === '0') zoom = null;
    else if (!fitted && e.key.startsWith('Arrow')) {
      const [dx, dy] = { ArrowLeft: [step, 0], ArrowRight: [-step, 0], ArrowUp: [0, step], ArrowDown: [0, -step] }[e.key] ?? [0, 0];
      const nx = x0 + dx,
        ny = y0 + dy;
      if (zoom === null) zoom = z;
      tx = nx;
      ty = ny;
    } else return;
    e.preventDefault();
  }
  const kindWords = $derived(read ? (WM.mermaidKinds[read.kind] ?? WM.diagram) : WM.diagram);
  const meta = $derived.by(() => {
    if (!read) return '';
    if (read.kind === 'sequence') return `${kindWords}, ${WM.participants(read.seq.actors.length)}, ${WM.messages(read.seq.rows.filter((r) => r.k === 'msg').length)}`;
    if (read.kind === 'gantt') return `${kindWords}, ${WM.tasks(read.gantt.tasks.length)}`;
    if ('graph' in read) return `${kindWords}, ${WM.nodesOf(read.kind, read.graph.nodes.filter((n) => n.shape !== 'start' && n.shape !== 'end').length)}`;
    return kindWords;
  });
  const heading = $derived(title || (read?.kind === 'gantt' ? read.gantt.title : undefined) || WM.diagram);
  const ic = $derived(touch ? 18 : 16);
</script>

{#if open && !graph}
  <div class="rvis rv-drawing" role="status"><span class="rv-dots" aria-hidden="true"><i></i><i></i><i></i></span>{WM.drawing}</div>
{:else if read && (read.kind === 'pie' || read.kind === 'timeline')}
  {#if parts.visual.want()}{@const V = parts.visual.c!}<V {scope} {thread} v={read.chart} />{/if}
{:else if read}
  <VisualCard icon="vz-diagram" kind="diagram" title={heading} {meta} {thread} selection={showSource?'':summary}
    vector={!!drawn&&!showSource} grid={drawn?{head:['From','To','Label'],rows:edges.map(e=>[e.from,e.to,e.label??''])}:undefined} bind:full flush={!showSource}>
    {#snippet keys()}
      <div class="vc-seg" role="group" aria-label={WM.diagramView}>
        <button aria-pressed={!showSource} onclick={() => (showSource = false)}>{WM.diagramView}</button>
        <button aria-pressed={showSource} onclick={() => (showSource = true)}>{WM.source}</button>
      </div>
      {#if drawn && !showSource}
        {#if !touch}
          <button class="vc-k" aria-label={WM.zoomOut} data-tip={WM.zoomOut} onclick={() => zoomTo(z / 1.25)}><Icon name="vz-zoom-out" size={ic} /></button>
          <span class="vc-pct" aria-live="polite">{Math.round(z * 100)}%</span>
          <button class="vc-k" aria-label={WM.zoomIn} data-tip={WM.zoomIn} onclick={() => zoomTo(z * 1.25)}><Icon name="vz-zoom-in" size={ic} /></button>
        {/if}
        <button class="vc-k" aria-label={WM.fitDiagram} data-tip={WM.fitDiagram} aria-pressed={fitted} onclick={() => (zoom = null)}><Icon name="vz-fit" size={ic} /></button>
      {/if}
    {/snippet}
    {#snippet children(big)}
      {#if showSource}
        <pre class="vdg-src"><code>{text}</code></pre>
      {:else if read.kind === 'sequence'}
        {#if parts.seq.want()}{@const S = parts.seq.c!}<S seq={read.seq} full={big} {touch} />{/if}
      {:else if read.kind === 'gantt'}
        {#if parts.gantt.want()}{@const G = parts.gantt.c!}<G gantt={read.gantt} full={big} {touch} />{/if}
      {:else if drawn}
        <!-- An application: its own keys zoom and move it (+, -, 0 and the arrows). -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
        <div
          class="vdgm"
          class:moving={moves}
          role="application"
          tabindex="0"
          aria-label="{heading}. {drawn.said}"
          bind:clientWidth={cw}
          bind:clientHeight={vh}
          style:height={big ? null : `${viewH}px`}
          onpointerdown={down}
          onpointermove={move}
          onpointerup={up}
          onpointercancel={up}
          onwheel={wheel}
          onkeydown={key}
        >
          <div class="vdg-in" style:width="{drawn.width}px" style:height="{drawn.height}px" style:transform="translate({x0}px, {y0}px) scale({z})">
            <svg width={drawn.width} height={drawn.height} viewBox="0 0 {drawn.width} {drawn.height}" aria-hidden="true">
              {#each drawn.nodes as n (n.id)}
                {#if n.shape === 'diamond'}<path class="vdg-dm" class:start={n.start} d="M{n.x} {n.y - n.h / 2} L{n.x + n.w / 2} {n.y} L{n.x} {n.y + n.h / 2} L{n.x - n.w / 2} {n.y} Z" stroke-linejoin="round" />{/if}
                {#if n.shape === 'start'}<circle class="vdg-st" cx={n.x} cy={n.y} r="8" />{/if}
                {#if n.shape === 'end'}<circle class="vdg-en" cx={n.x} cy={n.y} r="9" /><circle class="vdg-st" cx={n.x} cy={n.y} r="5" />{/if}
              {/each}
              {#each drawn.edges as e, i (i)}
                <g class:vc-dim={active&&!(active.has(e.from)&&active.has(e.to))}>
                <path class="vdg-w"  pathLength={e.dashed ? undefined : 1} class:dash={e.dashed} d={e.d} />
                {#if e.head}<path class="vdg-hd" class:hollow={e.head.hollow} d={e.head.d} />{/if}
                {#if e.tail}<path class="vdg-hd" class:hollow={e.tail.hollow} d={e.tail.d} />{/if}</g>
              {/each}
            </svg>
            {#each drawn.edges as e, i (i)}{#if e.label}<span class="vdg-el" title={e.label.text} style:max-width="{e.label.w}px" style:left="{e.label.x}px" style:top="{e.label.y}px">{e.label.text}</span>{/if}{/each}
            {#each drawn.nodes as n (n.id)}
              {#if n.shape !== 'start' && n.shape !== 'end'}
                <button aria-pressed={picks.selected===n.id} class:vc-path={active?.has(n.id)} onclick={()=>picks.selected=picks.selected===n.id?null:n.id} class="vdg-nd vdg-{n.shape}" class:start={n.start} class:last={n.last} class:rows={!!n.lines?.length} style:left="{n.x - n.w / 2}px" style:top="{n.y - n.h / 2}px" style:width="{n.w}px" style:height="{n.h}px">
                  <span class="vdg-t" title={n.label}>{n.label}</span>
                  {#if n.lines?.length}<span class="vdg-ls">{#each n.lines.slice(0, 12) as l, j (j)}<span>{l}</span>{/each}</span>{/if}
                </button>
              {/if}
            {/each}
          </div>
        </div>
      {/if}
    {/snippet}
    {#snippet foot()}
      {#if active&&!showSource}
        <div class="vc-tools">
          <button aria-pressed={!picks.down} onclick={()=>picks.down=false}>Requires</button>
          <button aria-pressed={picks.down} onclick={()=>picks.down=true}>Used by</button>
          <button onclick={()=>picks.selected=null}>Clear</button>
          <span aria-live="polite">{summary}</span>
        </div>
      {/if}
      {#if drawn && !showSource}{#each drawn.extra as text, i (i)}<span class="vc-note">{text}</span>{/each}{/if}
      {#if drawn && !showSource && !touch}<span>{WM.moveDiagram}</span>{/if}
      {#if caption}<span class="vc-cap">{caption}</span>{/if}
    {/snippet}
  </VisualCard>
{:else}
  <div class="rvis-off" role="note"><span class="rv-h">{WM.couldNot(WM.kinds.mermaid)}</span><span class="rd-w">{WM.unreadable}</span></div>
  <pre><code>{v}</code></pre>
{/if}
