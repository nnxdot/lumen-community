<script lang="ts">
  // A chart in a reply (THREAD-01; the current Lumen's Visuals.kt and Charts.kt): bars, lines, areas, a pie, figures,
  // a table, a checklist, a timeline, progress, places, a picture, a diagram, a 3D model or chart, an HTML card. Drawn
  // here as elements and SVG from the numbers visual.ts read; a series keeps its colour in every chart. One still
  // being written shows "Drawing"; one that cannot be drawn says why, with its source a key away.
  // Round 15, lane visuals: every kind sits in one card (VisualCard.svelte), as drawn; a chart has its pointer's
  // readout (Chart.svelte), a Table view of the same data and Copy; a place opens in the system's maps app.
  import { colourOf, fmt, problem, readVisual, rowsOf, tsv, type Point, type Spec } from './visual';
  import { graphOf } from './mermaid';
  import InteractiveCard from './InteractiveCard.svelte';
  import VisualCard from './VisualCard.svelte';
  import Chart from './Chart.svelte';
  import Diagram from './Diagram.svelte';
  import Gallery from './Gallery.svelte';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import { openPlace } from './maps';
  import { WM } from '../media/words-media';
  import { untrack } from 'svelte';
  import { metric, ordered, percent, shares } from './inspect';
  import { selection } from './selections.svelte';
  import { parts } from './parts.svelte';

  let { v, thread, scope='', open = false }: { scope?:string; v: string; thread?: string; open?: boolean } = $props();
  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  const spec = $derived(readVisual(v));
  const why = $derived(spec ? problem(spec) : null);
  let source = $state(false);
  let asTable = $state(false);
  let full = $state(false);
  // Round 18 (lane open): a 3D model's and an HTML card's parts, at once once loaded (parts.svelte.ts).

  const seriesOf = (s: Spec) => [...new Set(s.points.map((p) => p.series ?? s.title ?? ''))];
  const value = (s: Spec, p: Point) => p.display ?? fmt(p.value) + (s.unit ? ' ' + s.unit : '');
  const xyKinds = new Set(['bar', 'line', 'area']);
  const ICON: Record<string, string> = { map: 'vz-map', table:'layout-grid', checklist:'list-checks', timeline:'clock', progress:'hourglass', metrics:'hash', line:'arrow-up-right', area:'layers', pie:'circle-dashed' };
  const series = $derived(spec ? seriesOf(spec) : []);
  const legend = $derived(spec && xyKinds.has(spec.kind) && (series.length > 1 || spec.points.some((p) => p.series)) ? series : []);
  const tableable = $derived(!!spec && ['bar', 'line', 'area', 'pie', 'metrics', 'progress'].includes(spec.kind));
  const meta = $derived.by(() => {
    if (!spec) return '';
    if (spec.kind === 'map') return WM.places(places?.length ?? 0);
    // A unit of a letter or two says nothing the values don't.
    return spec.unit && spec.unit.length > 3 ? spec.unit : '';
  });
  async function copy() {
    if (!spec) return;
    try {
      await navigator.clipboard.writeText(tsv(table??grid!));
      app.say(WM.copiedData);
    } catch {
      app.say(WM.notCopiedData);
    }
  }

  // A pie: a ring of each share, its legend beside it.
  const pie = $derived.by(() => {
    const s = spec;
    if (!s || s.kind !== 'pie') return null;
    const pts = s.points.filter((p) => p.value > 0);
    const sum = pts.reduce((a, p) => a + p.value, 0) || 1;
    const rounded=shares(pts.map(p=>p.value));
    let at = 0;
    return pts.map((p, k) => {
      const a0 = (at / sum) * Math.PI * 2,
        a1 = ((at + p.value) / sum) * Math.PI * 2;
      at += p.value;
      const r = 60,
        ri = 36,
        big = a1 - a0 > Math.PI ? 1 : 0;
      const pt = (a: number, rr: number) => `${(70 + rr * Math.sin(a)).toFixed(2)} ${(70 - rr * Math.cos(a)).toFixed(2)}`;
      const d = pts.length === 1 ? `M70 10 A60 60 0 1 1 69.99 10 Z M70 34 A36 36 0 1 0 70.01 34 Z` : `M${pt(a0, r)} A${r} ${r} 0 ${big} 1 ${pt(a1, r)} L${pt(a1, ri)} A${ri} ${ri} 0 ${big} 0 ${pt(a0, ri)} Z`;
      return { d, c: `var(--color-ser${Math.min(k, 7) + 1})`, label: p.label, share: rounded[k], tip: `${p.label}: ${value(s, p)}` };
    });
  });

  // Places: pins at their real places relative to each other, on a plain plate (no map is fetched).
  let plateWidth = $state(0);
  const places = $derived.by(() => {
    const s = spec;
    if (!s || s.kind !== 'map') return null;
    const ps = s.points.filter((p) => p.lat !== undefined && p.lon !== undefined);
    const lats = ps.map((p) => p.lat!),
      lons = ps.map((p) => p.lon!);
    const north = Math.max(...lats), west = Math.min(...lons);
    const ls = north - Math.min(...lats), os = Math.max(...lons) - west;
    const pins = ps.map((p) => ({
      ...p,
      fx: !os ? 50 : 10 + (80 * (p.lon! - west)) / os,
      fy: !ls ? 50 : 14 + (72 * (north - p.lat!)) / ls,
    }));
    // Keep the coordinates exact. Only draw names in clear space, with the
    // complete list below the plate even when several pins coincide.
    const occupied = pins.map(p => ({ x: p.fx * plateWidth / 100, y: p.fy * 1.48, half: 7 }));
    return pins.map(p => {
      const x = p.fx * plateWidth / 100, y = p.fy * 1.48;
      const half = Math.min(plateWidth * 0.2, (p.label.length * 9 + 16) / 2);
      const side = p.label && [x > plateWidth / 2 ? -1 : 1, x > plateWidth / 2 ? 1 : -1].find(sign => {
        const centre = x + sign * (10 + half);
        if (centre - half < 1 || centre + half > plateWidth - 1) return false;
        if (occupied.some(o => Math.abs(o.y - y) < 22 && Math.abs(o.x - centre) < o.half + half + 2)) return false;
        occupied.push({ x: centre, y, half });
        return true;
      });
      return { ...p, side, width: half * 2 };
    });
  });
  const coord = (n: number) => (Math.round(n * 100) / 100).toString();
  const picks=untrack(()=>selection(app,thread,scope+'|'+v));
  let relative=$state(false);
  const selected=$derived(picks.selected);
  const checked=(p:Point)=>!!p.done!==picks.checks.includes(p.id);
  const grid=$derived.by(()=>{
    if(!spec||spec.interactive||spec.kind==='graph')return;
    const points=spec.points;
    if(spec.kind==='checklist')return {head:['Task','Agent','Personal'],rows:points.map(p=>[p.label,String(!!p.done),String(checked(p))])};
    if(spec.kind==='timeline')return {head:['Event','Detail'],rows:points.map(p=>[p.label,p.detail??''])};
    if(spec.kind==='map')return {head:['Place','Latitude','Longitude'],rows:points.map(p=>[p.label,String(p.lat??''),String(p.lon??'')])};
    if(spec.kind==='metrics')return {head:['Metric',spec.unit||'Value','Previous','Change'],rows:points.map(p=>[p.label,p.display??String(p.value),String(p.previous??''),metric(p).label??''])};
    if(series.length>40)return {head:['Label','Series',spec.unit||'Value'],rows:points.map(p=>[p.label,p.series??'',p.display??String(p.value)])};
    return rowsOf(spec);
  });
  const table=$derived(grid&&(asTable||spec?.kind==='table')?ordered(grid,picks.sort,picks.dir,picks.changes):null);
  function sort(k:number){
    picks.dir=picks.sort===k?-picks.dir:k===0?1:-1;
    picks.sort=k;
    picks.row=-1;
  }
  const base=$derived(new Map(spec?.points.filter(p=>p.label===picks.base).map(p=>[p.series,p])));
  function difference(p:Point){
    const a=base.get(p.series);
    if(!a||a.display||p.display||p.label===picks.base)return '';
    const d=p.value-a.value;
    return 'From '+a.label+' ('+value(spec!,a)+') · '+(d>0?'+':'')+fmt(d,5)+(spec?.unit?' '+spec.unit:'')+(a.value?' · '+percent(d,Math.abs(a.value)):'');
  }
  const subset=$derived(selected===null?[]:spec?.points.filter(p=>p.label===selected)??[]);
  const inspect=(label:string)=>{picks.selected=selected===label?null:label;};
  const quote=$derived.by(()=>{
    if(!spec)return '';
    if(table)return table.rows[picks.row]?.map((x,i)=>(table.head[i]?table.head[i]+' = ':'')+x).join(', ')??'';
    if(spec.kind==='checklist')return 'Personal checklist · '+spec.points.filter(p=>!picks.remaining||!checked(p)).map(p=>(checked(p)?'✓ ':'○ ')+p.label).join(', ');
    return subset.length?selected+' · '+subset.map(p=>[p.series,spec.kind==='timeline'?p.detail:spec.kind==='map'?p.lat+', '+p.lon:value(spec!,p),difference(p),spec.kind==='metrics'?metric(p).label:''].filter(Boolean).join(' ')).join(', '):'';
  });
  function related(id: string) {
    const from = thread && app.shells.get(thread);
    const to = app.shells.get(id);
    return !app.guest && from && to && from.projectId && from.projectId === to.projectId && from.machineId === to.machineId ? to : null;
  }
  async function showFile(path: string) {
    if (!thread || app.guest || !app.shells.get(thread)?.projectId || !app.has('files-panel')) return;
    full = false;
    (await import('../screens/files/open.svelte')).openFiles(app, thread, path);
  }
  const titleOf = (s: Spec) => s.title || (WM.kinds[s.kind] ?? WM.chart).replace(/^./, (c) => c.toUpperCase());
</script>

{#if !spec && open}
  <div class="rvis rv-drawing" role="status"><span class="rv-dots" aria-hidden="true"><i></i><i></i><i></i></span>{WM.drawing}</div>
{:else if !spec || why}
  <VisualCard icon="vz-alert" kind="off" title={WM.couldNot(spec ? WM.kinds[spec.kind] ?? WM.kinds.bar : WM.visual)} expand={false}>
    {#snippet keys()}<div class="vc-seg" role="group" aria-label={WM.source}><button aria-pressed={source} onclick={() => (source = !source)}>{source ? WM.hideSource : WM.source}</button></div>{/snippet}
    {#snippet children()}
      <div class="vc-off" role="note">{!spec ? WM.invalidVisual : why === 'places' ? WM.noPlaces : WM.nothing}</div>
      {#if source}<pre><code>{v}</code></pre>{/if}
    {/snippet}
  </VisualCard>
{:else if spec.interactive}
  {#key [v, thread].join('\u0000')}
    <InteractiveCard {picks} data={spec.interactive} title={titleOf(spec)} unit={spec.unit} caption={spec.caption} {thread} {showFile} bind:full />
  {/key}
{:else if spec.kind === 'graph'}
  <Diagram {thread} {scope} graph={graphOf(spec.nodes, spec.edges, spec.direction)} title={spec.title} caption={spec.caption} source={v} />
{:else if spec.kind === 'model' || spec.kind === 'scatter3d'}
  {#if parts.model.want()}{@const M = parts.model.c!}<M path={spec.kind === 'model' ? spec.path : undefined} points={spec.kind === 'scatter3d' ? spec.points : undefined} {thread} title={spec.title} caption={spec.caption} />{/if}
{:else if spec.kind === 'html'}
  {#if parts.card.want()}{@const C = parts.card.c!}<C html={spec.html} path={spec.path} height={spec.height} {thread} title={spec.title} />{/if}
{:else if spec.kind === 'image'}
  <Gallery items={spec.path ? [{ src: spec.path, alt: spec.title ?? '' }] : []} {thread} title={spec.title} caption={spec.caption} />
{:else}
  <VisualCard icon={ICON[spec.kind] ?? 'vz-chart'} kind={spec.kind} title={titleOf(spec)} {meta} bind:full {thread} selection={quote} grid={table??grid} vector={!table&&(xyKinds.has(spec.kind)||!!pie)}>
    {#snippet keys()}
      {#if tableable}
        <div class="vc-seg" role="group" aria-label={WM.chart}>
          <button aria-pressed={!asTable} onclick={() => (asTable = false)}>{WM.chart}</button>
          <button aria-pressed={asTable} onclick={() => (asTable = true)}>{WM.table}</button>
        </div>
      {/if}
    {/snippet}
    {#snippet more()}
      {#if spec.kind !== 'map'}<button class="vc-k" aria-label={WM.copyData} data-tip={WM.copyData} onclick={copy}><Icon name="vz-copy" size={touch ? 18 : 16} /></button>{/if}
    {/snippet}
    {#snippet children(big)}
      <div class="rvis k-{spec.kind}">
        {#if table}
          {@const n = Math.max(table.head.length, ...table.rows.map((r) => r.length))}
          {#if grid?.head.length===3&&ordered(grid,-1,1,true).head.length===4}
            <button class="vc-action" aria-pressed={picks.changes} onclick={()=>{picks.changes=!picks.changes;picks.row=picks.sort=-1;}}>Change · {grid.head[2]} − {grid.head[1]}</button>
          {/if}
          <div class="mdt"  role="region" aria-label={spec.title ?? WM.kinds.table} tabindex="-1">
            <table>
              {#if table.head.length}<thead><tr>{#each Array(n) as _, k (k)}<th aria-sort={picks.sort===k?(picks.dir===1?'ascending':'descending'):undefined}><button class="drill" onclick={()=>sort(k)}>{table.head[k]||'Label'} {picks.sort===k?(picks.dir>0?'↑':'↓'):'↕'}</button></th>{/each}</tr></thead>{/if}
              <tbody>{#each table.rows as r, j (j)}<tr>{#each Array(n) as _, k (k)}<td class:rv-r={/^[-+−$€£%0-9.,: ]+$/.test(r[k] ?? '')}>{#if k===0}<button class="drill" aria-pressed={picks.row===j} onclick={()=>picks.row=picks.row===j?-1:j}>{r[k]||'Row '+(j+1)}</button>{:else}{r[k]??''}{/if}</td>{/each}</tr>{/each}</tbody>
            </table>
          </div>
        {:else if xyKinds.has(spec.kind)}
                {#if picks.base!==null}<button class="vc-action" onclick={()=>picks.base=null}>Baseline · {picks.base} ×</button>{/if}
          <Chart {selected} base={picks.base} {spec} full={big} {touch} {inspect} />
        {:else if pie}
          {@const focus=pie.find(p=>p.label===selected)}
          <div class="rv-pie">
            <svg width={big ? 220 : 140} height={big ? 220 : 140} viewBox="0 0 140 140" role="group" aria-label={pie.map((p) => `${p.label}: ${p.share}%`).join(', ')}>
              {#each pie as p, i (i)}<path class="sector" d={p.d} fill={p.c} fill-rule="evenodd" role="button" tabindex="0" aria-label={p.tip}
                aria-pressed={selected === p.label} onclick={() => inspect(p.label)}
                onkeydown={e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); inspect(p.label); } }}>
                <title>{p.tip}</title></path>{/each}

              <text x="70" y="68" text-anchor="middle" fill="var(--color-tx)" font-size="15" font-weight="600">{focus?focus.share+'%':'100%'}</text>
              <text x="70" y="83" text-anchor="middle" fill="var(--color-m1)" font-size="10">{focus?'Selected':'Total'}</text>
            </svg>
            <div class="rv-leg rv-col">{#each pie as p, i (i)}<span><i style:background={p.c}></i><button class="rv-n drill" aria-pressed={selected === p.label} onclick={() => inspect(p.label)}>{p.label}</button><span class="num">{p.tip.slice(p.label.length+2)} · {p.share}%</span></span>{/each}</div>
          </div>
        {:else if spec.kind === 'metrics'}
          {#if spec.points.some(p=>p.previous)}
            <div class="vc-seg"><button aria-pressed={!relative} onclick={()=>relative=false}>Values</button><button aria-pressed={relative} onclick={()=>relative=true}>% of previous</button></div>
          {/if}
          <div class="rv-mets">
            {#each spec.points as p (p.id)}
              {@const change=metric(p)}
              <div class="rv-met"><button class="rv-ml drill" aria-pressed={selected === p.label} onclick={() => inspect(p.label)}>{p.label}</button><span class="rv-mv">{relative&&p.previous?percent(p.value,p.previous):value(spec,p)}</span> {#if change.label}<span class="rv-dl" class:rv-down={change.tone<0} class:neutral={!change.tone}>{change.label}{p.previous!==undefined&&spec.unit?' '+spec.unit:''}{change.tone>0?' better':change.tone<0?' worse':''}</span>{/if}
                {#if p.previous!==undefined}
                  <small>From {fmt(p.previous)} {spec.unit??''} {p.previous?' · '+percent(p.value-p.previous,Math.abs(p.previous)):''}</small>
                  {#if p.previous>0&&p.value>=0}
                    {@const limit=Math.max(p.previous,p.value)}
                    <div class="vc-meter" aria-hidden="true"><i style:width={p.previous/limit*100+'%'}></i><i style:width={p.value/limit*100+'%'}></i></div>
                  {/if}
                {/if}</div>
            {/each}
          </div>
        {:else if spec.kind === 'checklist'}
          <div class="vc-tools">
            <b>{spec.points.filter(checked).length} / {spec.points.length} checked</b>
            <button aria-pressed={picks.remaining} onclick={()=>picks.remaining=!picks.remaining}>Remaining only</button>
            {#if picks.checks.length}<button onclick={()=>{picks.checks=[];picks.remaining=false;}}>Restore original</button>{/if}
          </div>
          <ul class="rv-chk">
            {#each spec.points as p (p.id)}
              {#if !picks.remaining||!checked(p)}
                <li class:rv-done={checked(p)}><label><input type="checkbox" checked={checked(p)} onchange={()=>picks.checks=picks.checks.includes(p.id)?picks.checks.filter(i=>i!==p.id):[...picks.checks,p.id]}/>
                  <span class="rv-t">{p.label}{#if p.detail}<span class="rv-d">{p.detail}</span>{/if}</span>
                  {#if picks.checks.includes(p.id)}<small>Personal</small>{/if}
                </label></li>
              {/if}
            {/each}
          </ul>
        {:else if spec.kind === 'timeline'}
          <ol class="rv-tl">
            {#each spec.points as p (p.id)}<li><button class="rv-t drill" aria-pressed={p.label===selected} onclick={()=>inspect(p.label)}>{p.label}</button>{#if p.detail}<span class="rv-d">{p.detail}</span>{/if}</li>{/each}
          </ol>
        {:else if spec.kind === 'progress'}
          <div class="rv-prog">
            {#each spec.points as p (p.id)}
              {@const f = Math.max(0, Math.min(1, p.value > 1 ? p.value / 100 : p.value))}
              <div class="rv-pr"><button class="rv-t drill" aria-pressed={p.label===selected} onclick={()=>inspect(p.label)}>{p.label}</button><span class="num">{Math.round(f * 100)}%</span><span class="rv-bar" role="progressbar" aria-valuenow={Math.round(f * 100)} aria-valuemin="0" aria-valuemax="100" aria-label={p.label}><i style:transform="scaleX({f})"></i></span></div>
            {/each}
          </div>
        {:else if places}
          <div class="rv-plate" bind:clientWidth={plateWidth} role="img" aria-label={places.map((p) => p.label).join(', ')}>
            {#each places as p (p.id)}<span class="rv-pin" class:rv-end={p.side === -1} style:left="{p.fx}%" style:top="{p.fy}%"><i></i>{#if p.side}<b style:max-width={p.width + 'px'}>{p.label}</b>{/if}</span>{/each}
          </div>
          <ul class="rv-pls">
            {#each places as p (p.id)}
              {@const name = p.label || `${coord(p.lat!)}, ${coord(p.lon!)}`}
              <li>
                <span class="rv-t">{name}</span><span class="num">{coord(p.lat!)}, {coord(p.lon!)}</span>{#if p.detail}<span class="rv-d">{p.detail}</span>{/if}
                <button class="vc-k rv-go" aria-label={WM.openInMaps(name)} data-tip={WM.openMaps} onclick={() => openPlace(app, p.lat!, p.lon!, p.label)}><Icon name="vz-open" size={touch ? 18 : 16} /></button>
              </li>
            {/each}
          </ul>
        {/if}
        {#if !table && subset.length}
          <section class="slice" aria-label="Selected results" aria-live="polite">
            <header><b>{selected}</b> {#if xyKinds.has(spec.kind)&&picks.base!==selected}<button class="drill" onclick={()=>picks.base=selected}>Pin baseline</button>{/if}<button class="drill" onclick={() => picks.selected = null}>Clear</button></header>
            {#each subset as p (p.id)}
              {@const target = p.threadId ? related(p.threadId) : null}
              <div>
                {#if spec.kind!=='timeline'}<strong>{p.series} {spec.kind==='map'?p.lat+', '+p.lon:value(spec,p)}</strong>{/if}
                {#if difference(p)}<span>{difference(p)}</span>{/if}
                {#if p.detail}<span>{p.detail}</span>{/if}
                {#if target}<button class="drill" onclick={() => { if (related(target.id)) { full = false; app.toThread(target.id); } }}>Open thread · {target.title || target.id}</button>{/if}
                {#if p.file && thread && !app.guest && app.shells.get(thread)?.projectId && app.has('files-panel')}
                  <button class="drill" onclick={() => p.file && showFile(p.file)}>Open file · {p.file}</button>
                {/if}
              </div>
            {/each}
          </section>
        {/if}
      </div>
    {/snippet}
    {#snippet foot()}
      {#if legend.length && !table}<span class="vc-leg">{#each legend as n, k (k)}<span><i class="vc-dot" style:background={colourOf(k, legend.length)}></i>{n}</span>{/each}</span>{/if}
      {#if spec.total > spec.points.length}<span class="vc-note">{WM.firstOf(spec.points.length, spec.total)}</span>{/if}
      {#if spec.caption}<span class="vc-cap">{spec.caption}</span>{/if}
    {/snippet}
  </VisualCard>
{/if}

<style>
  .sector { cursor: pointer; }
  .sector:hover, .sector:focus-visible, .sector[aria-pressed=true] { stroke: var(--color-tx); stroke-width: 2px; }
  .slice { margin-top: 8px; padding: 10px 14px; background: var(--s1); border-radius: var(--radius-12); overflow: auto; max-height: 200px; }
  .slice header, .slice div { display: flex; align-items: baseline; flex-wrap: wrap; gap: 5px 12px; overflow-wrap: anywhere; }
  .slice header { justify-content: space-between; }
  .drill { cursor: pointer; color: inherit; font: inherit; text-align: start; overflow-wrap: anywhere; }
  .drill:hover, .drill[aria-pressed=true], .slice .drill { text-decoration: underline; text-underline-offset: 3px; }
</style>
