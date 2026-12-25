<script lang="ts">
  import { holdBack } from '../phone/back-stack.svelte';
  // Marking up a picture (THREAD-13; the current Lumen's Markup.kt): draw by hand, an arrow, a box or words on it in one
  // of six colours, Undo and Clear, then attach the result to the message being written or save it. What is drawn is
  // kept in the picture's own pixels and drawn again at its full size when it is done, so the result is as sharp as
  // the picture. Drawn only while the pointer moves: nothing runs while it is still.
  import { onMount } from 'svelte';
  import type { App } from '../state/app.svelte';
  import type { Shown } from './files';
  import Icon from '../ui/Icon.svelte';
  import MIcon from './MIcon.svelte';
  import { attachTo, loaded, saveBlob } from './actions';
  import { closeViewer } from './view.svelte';
  import { WM } from './words-media';

  let { app, shown, name, thread, canAttach, touch, onclose }: { app: App; shown: Shown; name: string; thread?: string; canAttach: boolean; touch: boolean; onclose: () => void } = $props();

  type Tool = 'draw' | 'arrow' | 'box' | 'text';
  type Mark = { tool: Tool; c: string; pts: [number, number][]; text?: string };
  const COLOURS = ['red', 'yellow', 'green', 'blue', 'black', 'white'];
  let tool = $state<Tool>('draw');
  let colour = $state('red');
  let marks = $state.raw<Mark[]>([]);
  let asking = $state(false);
  $effect(() => {
    if (touch) return holdBack(() => {
      if (asking) asking = false;
      else cancel();
    });
  });
  let typing = $state<{ x: number; y: number; px: number; py: number; v: string } | null>(null);
  let img: HTMLImageElement | null = null;
  let nw = $state(0),
    nh = $state(0);
  let stage: HTMLDivElement | undefined = $state();
  let canvas: HTMLCanvasElement | undefined = $state();
  let sw = $state(800),
    sh = $state(600);
  const k = $derived(nw ? Math.min(1, (sw - 32) / nw, (sh - 32) / nh) : 1);
  const dw = $derived(Math.round(nw * k)),
    dh = $derived(Math.round(nh * k));
  const lw = $derived(Math.max(3, Math.round(Math.max(nw, nh) / 220)));
  const fs = $derived(Math.max(18, Math.round(Math.max(nw, nh) / 26)));

  onMount(() => {
    void loaded(shown.url).then((i) => {
      img = i;
      nw = i.naturalWidth || 800;
      nh = i.naturalHeight || 600;
    });
  });
  const ink = (c: string) => getComputedStyle(document.documentElement).getPropertyValue(`--color-mk-${c}`).trim() || '#ff3b30';

  /** Draws the marks on `g` at scale `sc` (picture pixels to the canvas's). */
  function paint(g: CanvasRenderingContext2D, sc: number, list: Mark[]) {
    g.lineCap = 'round';
    g.lineJoin = 'round';
    for (const m of list) {
      const col = ink(m.c);
      g.strokeStyle = g.fillStyle = col;
      g.lineWidth = lw * sc;
      const p = m.pts.map(([x, y]) => [x * sc, y * sc]);
      if (m.tool === 'draw') {
        g.beginPath();
        p.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
        if (p.length === 1) g.lineTo(p[0][0] + 0.1, p[0][1]);
        g.stroke();
      } else if (m.tool === 'box' && p.length > 1) {
        const [a, b] = [p[0], p[p.length - 1]];
        g.strokeRect(Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.abs(b[0] - a[0]), Math.abs(b[1] - a[1]));
      } else if (m.tool === 'arrow' && p.length > 1) {
        const [a, b] = [p[0], p[p.length - 1]];
        const ang = Math.atan2(b[1] - a[1], b[0] - a[0]);
        const head = Math.max(lw * 4, 14 * sc);
        g.beginPath();
        g.moveTo(a[0], a[1]);
        g.lineTo(b[0] - Math.cos(ang) * head * 0.5, b[1] - Math.sin(ang) * head * 0.5);
        g.stroke();
        g.beginPath();
        g.moveTo(b[0], b[1]);
        g.lineTo(b[0] - head * Math.cos(ang - 0.45), b[1] - head * Math.sin(ang - 0.45));
        g.lineTo(b[0] - head * Math.cos(ang + 0.45), b[1] - head * Math.sin(ang + 0.45));
        g.closePath();
        g.fill();
      } else if (m.tool === 'text' && m.text) {
        g.font = `600 ${fs * sc}px Figtree, system-ui, sans-serif`;
        g.textBaseline = 'top';
        // A dark or light edge round the words, so they read on any picture.
        g.lineWidth = Math.max(2, fs * sc * 0.14);
        g.strokeStyle = m.c === 'white' || m.c === 'yellow' ? 'rgba(0,0,0,0.55)' : 'rgba(255,255,255,0.8)';
        g.strokeText(m.text, p[0][0], p[0][1]);
        g.fillText(m.text, p[0][0], p[0][1]);
      }
    }
  }
  function redraw(extra?: Mark) {
    if (!canvas || !dw) return;
    const r = devicePixelRatio || 1;
    if (canvas.width !== Math.round(dw * r)) canvas.width = Math.round(dw * r);
    if (canvas.height !== Math.round(dh * r)) canvas.height = Math.round(dh * r);
    const g = canvas.getContext('2d')!;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, canvas.width, canvas.height);
    paint(g, k * r, extra ? [...marks, extra] : marks);
  }
  $effect(() => {
    void dw;
    void dh;
    void marks;
    redraw();
  });

  let live: Mark | null = null;
  const at = (e: PointerEvent): [number, number] => {
    const r = canvas!.getBoundingClientRect();
    return [Math.max(0, Math.min(nw, (e.clientX - r.left) / k)), Math.max(0, Math.min(nh, (e.clientY - r.top) / k))];
  };
  function down(e: PointerEvent) {
    if (!canvas || e.button > 0) return;
    e.preventDefault();
    if (typing) commitText();
    if (tool === 'text') {
      const [x, y] = at(e);
      const sr = stage!.getBoundingClientRect();
      typing = { x, y, px: e.clientX - sr.left, py: e.clientY - sr.top - 2, v: '' };
      return;
    }
    canvas.setPointerCapture(e.pointerId);
    live = { tool, c: colour, pts: [at(e)] };
    redraw(live);
  }
  function move(e: PointerEvent) {
    if (!live) return;
    const p = at(e);
    if (live.tool === 'draw') live.pts.push(p);
    else live.pts = [live.pts[0], p];
    redraw(live);
  }
  function up() {
    if (!live) return;
    const m = live;
    live = null;
    if (m.tool === 'draw' || m.pts.length > 1) marks = [...marks, m];
  }
  function commitText() {
    const t = typing;
    typing = null;
    if (t && t.v.trim()) marks = [...marks, { tool: 'text', c: colour, pts: [[t.x, t.y]], text: t.v.trim() }];
  }
  function textKey(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      e.preventDefault();
      commitText();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      typing = null;
    }
  }
  function focus(n: HTMLInputElement) {
    n.focus();
  }

  /** The picture with its marks, at its full size, as a PNG. */
  async function result(): Promise<Blob> {
    const c = document.createElement('canvas');
    c.width = nw;
    c.height = nh;
    const g = c.getContext('2d')!;
    if (img) g.drawImage(img, 0, 0, nw, nh);
    paint(g, 1, marks);
    return new Promise((ok, no) => c.toBlob((b) => (b ? ok(b) : no(new Error('no png'))), 'image/png'));
  }
  async function attach() {
    if (typing) commitText();
    if (!thread) return;
    attachTo(app, thread, await result(), WM.markedName(name), WM.attachedMarked);
    closeViewer();
  }
  async function save() {
    if (typing) commitText();
    await saveBlob(app, WM.markedName(name), await result());
  }
  function cancel() {
    if (marks.length && !asking) asking = true;
    else onclose();
  }
  const TOOLS: [Tool, string, string][] = [
    ['draw', 'draw', WM.draw],
    ['arrow', 'arrow', WM.arrow],
    ['box', 'box', WM.box],
    ['text', 'type', WM.text],
  ];
</script>

{#snippet tools()}
  <div class="seg3 mut" role="radiogroup" aria-label={WM.markup}>
    {#each TOOLS as [t, icon, label] (t)}
      <button class="k" class:on={tool === t} role="radio" aria-checked={tool === t} aria-label={label} data-tip={label} onclick={() => (tool = t)}><MIcon name={icon} size={15} />{#if !touch}<span>{label}</span>{/if}</button>
    {/each}
  </div>
  <div class="muc" role="radiogroup" aria-label={WM.colour}>
    {#each COLOURS as c, i (c)}
      <button class="mu-sw k" role="radio" aria-checked={colour === c} aria-label={WM.colours[i]} data-tip={WM.colours[i]} style:background="var(--color-mk-{c})" onclick={() => (colour = c)}></button>
    {/each}
  </div>
  <button class="ib k" aria-label={WM.undo} data-tip={WM.undo} disabled={!marks.length} onclick={() => (marks = marks.slice(0, -1))}><Icon name="undo-2" /></button>
  <button class="ib k" aria-label={WM.clear} data-tip={WM.clear} disabled={!marks.length} onclick={() => (marks = [])}><MIcon name="trash" /></button>
{/snippet}

<div class="mvh mu">
  {#if asking}
    <span class="mua"><b>{WM.keepMarks}</b> {WM.keepMarksWhy}</span>
    <span class="sp"></span>
    <button class="btn out sm" onclick={() => (asking = false)}>{WM.keepDrawing}</button>
    <button class="btn out sm danger" onclick={onclose}>{WM.leave}</button>
  {:else}
    <button class="lk" onclick={cancel}>{WM.cancel}</button>
    {#if !touch}<span class="mut-t">{WM.markup}</span>{/if}
    {#if !touch}{@render tools()}{/if}
    <span class="sp"></span>
    <button class="btn out sm" onclick={save}><MIcon name="download" size={14} />{WM.save}</button>
    {#if canAttach}<button class="btn pri sm" onclick={attach}><Icon name="paperclip" size={14} />{touch ? WM.attachShort : WM.attach}</button>{/if}
  {/if}
</div>
<div class="mvb mub" bind:this={stage} bind:clientWidth={sw} bind:clientHeight={sh} role="presentation">
  {#if dw}
    <div class="mupic" style:width="{dw}px" style:height="{dh}px">
      <img src={shown.url} alt={name} draggable="false" />
      <canvas bind:this={canvas} style:width="{dw}px" style:height="{dh}px" class:mu-txt={tool === 'text'} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} aria-label={WM.markup}></canvas>
    </div>
  {/if}
  {#if typing}
    <input class="mutx" style:left="{typing.px}px" style:top="{typing.py}px" style:color="var(--color-mk-{colour})" placeholder={WM.typeHere} bind:value={typing.v} onkeydown={textKey} onblur={commitText} use:focus aria-label={WM.text} />
  {/if}
</div>
{#if touch}<div class="mvf mutools">{@render tools()}</div>{/if}
