<script lang="ts">
  // A 3D model a reply points to, or the points of a 3D chart (THREAD-17). Round 15, lane visuals (part 7), as drawn
  // (pass3/3-model): in the visual card, Lumen's own small WebGL viewer (gl.ts) draws glTF and GLB (gltf.ts), OBJ
  // with its materials, STL and PLY (model.ts), lit, each part in its colour, on a floor grid with a soft shadow;
  // a drag turns it, Shift and a drag (or two fingers) move it, Ctrl and the wheel or a pinch zoom it, and the arrow
  // keys, Shift and the arrows, + and - do the same; Turn by itself (never under reduced motion), Wire frame and Reset
  // are keys beside it; each part is a chip that shows or hides it. Where WebGL is missing or fails, today's 2D canvas
  // draws it, never a blank card. A 3D chart's points keep their series' colours. Nothing runs while it is still.
  import { onDestroy, onMount, tick } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import VisualCard from './VisualCard.svelte';
  import { DRAWN_KINDS, MODEL_LIMITS, draw, mtlOf, readParts, type Part, type View } from './model';
  import type { Look, Viewer } from './gl';
  import { nameOf, show, Unshown, type Shown } from '../media/files';
  import { can, openInApp, saveBlob } from '../media/actions';
  import type { Point } from './visual';
  import { WM } from '../media/words-media';

  let { path, points, thread, given, title, caption }: { path?: string; points?: Point[]; thread?: string; given?: Shown; title?: string; caption?: string } = $props();
  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  let parts = $state.raw<Part[] | null>(null);
  let dots = $state.raw<{ pos: Float32Array; inks: string[] } | null>(null);
  let why = $state<string | null>(null);
  let shown = $state.raw<Shown | null>(null);
  let canvas: HTMLCanvasElement | undefined = $state();
  let box: HTMLElement | undefined = $state();
  let w = $state(560);
  let hBox = $state(0);
  let full = $state(false);
  let gl = $state.raw<Viewer | null>(null);
  let noGl = $state(false);
  let wire = $state(false);
  let turning = $state(false);
  let touched = $state(false);
  let visible = $state<boolean[]>([]);
  const START: Look = { yaw: -0.6, pitch: 0.42, zoom: 1, panX: 0, panY: 0 };
  let look: Look = { ...START };
  let axes = $state<{ x: [number, number]; y: [number, number]; z: [number, number] } | null>(null);
  const H = $derived(full ? Math.max(240, hBox) : touch ? 280 : 320);
  const name = $derived(shown?.name || (path ? nameOf(path) : WM.model));
  const reduce = typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches;
  const ext = $derived(path?.split('.').pop()?.toLowerCase() ?? '');

  const dir = (p: string) => p.replace(/\\/g, '/').split('/').slice(0, -1).join('/');
  const beside = (rel: string) => (path ? (dir(path) ? dir(path) + '/' : '') + rel : rel);
  const bytesOf = async (rel: string) => {
    try {
      return new Uint8Array(await (await show(app, thread, beside(rel))).blob.arrayBuffer());
    } catch {
      return null;
    }
  };

  onMount(() => {
    if (points) {
      const ps = points.filter((p) => p.x !== undefined && p.y !== undefined);
      const series = [...new Set(ps.map((p) => p.series ?? ''))];
      dots = { pos: Float32Array.from(ps.flatMap((p) => [p.x!, p.y!, p.z ?? 0])), inks: ps.map((p) => `var(--color-ser${Math.min(series.indexOf(p.series ?? ''), 7) + 1})`) };
      return;
    }
    if (!path) return void (why = 'missing');
    const got = given ? Promise.resolve(given) : show(app, thread, path);
    got.then(
      async (s) => {
        shown = s;
        const e = (s.name || path!).split('.').pop()?.toLowerCase() ?? '';
        if (!DRAWN_KINDS.has(e)) return void (why = 'kind');
        const bytes = new Uint8Array(await s.blob.arrayBuffer());
        let G: typeof import('./gltf') | null = null;
        try {
          if (e === 'glb' || e === 'gltf') {
            G = await import('./gltf');
            parts = await G.readGltf(bytes, bytesOf);
          } else {
            let mtl: string | null = null;
            if (e === 'obj') {
              const lib = mtlOf(new TextDecoder().decode(bytes.subarray(0, 200_000)));
              const m = lib ? await bytesOf(lib) : null;
              mtl = m ? new TextDecoder().decode(m) : null;
            }
            parts = readParts(s.name || path!, bytes, mtl);
          }
          if (!parts?.length) (parts = null), (why = 'failed');
        } catch (err) {
          why = G && err instanceof G.Packed ? 'packed' : 'failed';
        }
      },
      (e) => (why = e instanceof Unshown ? e.why : 'failed'),
    );
  });

  /** A token's colour as numbers from 0 to 1, read as the page draws it. */
  function tone(v: string): [number, number, number] {
    if (!box) return [0.5, 0.5, 0.5];
    const p = document.createElement('i');
    p.style.color = v;
    p.hidden = true;
    box.appendChild(p);
    const m = /(\d+(?:\.\d+)?)[ ,]+(\d+(?:\.\d+)?)[ ,]+(\d+(?:\.\d+)?)/.exec(getComputedStyle(p).color);
    p.remove();
    return m ? [+m[1] / 255, +m[2] / 255, +m[3] / 255] : [0.5, 0.5, 0.5];
  }
  const dark = () => document.documentElement.dataset.theme === 'dark';
  async function start() {
    if (!canvas || !parts || gl || noGl) return;
    const { viewer } = await import('./gl');
    const ground = tone('var(--color-raise)');
    const m2 = tone('var(--color-m2)');
    const ink: [number, number, number] = [0, 1, 2].map((k) => m2[k] * 0.62 + ground[k] * 0.38) as [number, number, number];
    const v = viewer(canvas, parts, {
      ground,
      grid: [...tone('var(--color-m2)'), dark() ? 0.22 : 0.18],
      shadow: dark() ? 0.45 : 0.16,
      ink,
      accent: tone('var(--color-acc)'),
      edge: [...tone('var(--color-tx)'), 0.35],
    });
    if (!v) {
      noGl = true;
      await tick();
      paint();
      return;
    }
    gl = v;
    visible = parts.map(() => true);
    paint();
  }
  $effect(() => {
    if (parts && canvas && !gl && !noGl) void start();
  });

  /** The parts as one mesh, for the 2D canvas. */
  function merged(): { pos: Float32Array; tris: Uint32Array } | null {
    if (!parts) return null;
    if (parts.every((p) => p.pos === parts![0].pos)) {
      const tris = new Uint32Array(parts.reduce((a, p) => a + p.tris.length, 0));
      let o = 0;
      for (const p of parts) tris.set(p.tris, o), (o += p.tris.length);
      return { pos: parts[0].pos, tris };
    }
    const pos = new Float32Array(parts.reduce((a, p) => a + p.pos.length, 0));
    const tris = new Uint32Array(parts.reduce((a, p) => a + p.tris.length, 0));
    let po = 0,
      to = 0;
    for (const p of parts) {
      pos.set(p.pos, po);
      for (let i = 0; i < p.tris.length; i++) tris[to + i] = p.tris[i] + po / 3;
      po += p.pos.length;
      to += p.tris.length;
    }
    return { pos, tris };
  }
  let flat: ReturnType<typeof merged> = null;
  function paint() {
    if (!canvas) return;
    if (gl && !gl.lost()) {
      gl.draw(look, w, H, devicePixelRatio || 1, visible, wire);
      axes = gl.axes(look);
      return;
    }
    if (gl?.lost()) (gl = null), (noGl = true);
    const m = dots ?? (flat ??= merged());
    if (!m) return;
    const r = devicePixelRatio || 1;
    canvas.width = Math.round(w * r);
    canvas.height = Math.round(H * r);
    const g = canvas.getContext('2d');
    if (!g) return;
    g.setTransform(r, 0, 0, r, 0, 0);
    const v: View = { yaw: look.yaw, pitch: look.pitch, zoom: look.zoom };
    const acc = tone('var(--color-acc)').map((x) => Math.min(255, Math.round(x * 255) + 70)) as [number, number, number];
    const inks = dots ? dots.inks.map((x) => `rgb(${tone(x).map((c) => Math.round(c * 255)).join(',')})`) : undefined;
    draw(g, w, H, { ...m, ...(inks ? { inks } : {}) }, v, acc, `rgb(${tone('var(--color-raise)').map((c) => Math.round(c * 255)).join(',')})`);
  }
  $effect(() => {
    void w;
    void H;
    void dots;
    void wire;
    void visible;
    if (canvas && (gl || noGl || dots)) paint();
  });

  // ---------- turning by itself: a frame only while it turns ----------
  let frame = 0;
  function spin() {
    look.yaw += 0.006;
    paint();
    frame = requestAnimationFrame(spin);
  }
  function setTurning(on: boolean) {
    turning = on && !reduce;
    cancelAnimationFrame(frame);
    if (turning) frame = requestAnimationFrame(spin);
  }
  const still = () => {
    touched = true;
    if (turning) setTurning(false);
  };
  onDestroy(() => {
    cancelAnimationFrame(frame);
    gl?.dispose();
  });

  // ---------- pointer, wheel and keys ----------
  const pts = new Map<number, { x: number; y: number }>();
  let pinch = 0;
  let mid = { x: 0, y: 0 };
  function down(e: PointerEvent) {
    still();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    pts.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pts.size === 2) {
      const [a, b] = [...pts.values()];
      pinch = Math.hypot(a.x - b.x, a.y - b.y);
      mid = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
    }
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
      if (pinch) look.zoom = Math.max(0.3, Math.min(8, look.zoom * (d / pinch)));
      const m = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
      look.panX += ((m.x - mid.x) / H) * 2.2;
      look.panY -= ((m.y - mid.y) / H) * 2.2;
      pinch = d;
      mid = m;
    } else if (e.shiftKey || e.buttons === 2 || e.buttons === 4) {
      look.panX += (dx / H) * 2.2 / look.zoom;
      look.panY -= (dy / H) * 2.2 / look.zoom;
    } else {
      look.yaw += dx * 0.01;
      look.pitch = Math.max(-1.5, Math.min(1.5, look.pitch + dy * 0.01));
    }
    paint();
  }
  const up = (e: PointerEvent) => {
    pts.delete(e.pointerId);
    if (pts.size < 2) pinch = 0;
  };
  function wheel(e: WheelEvent) {
    // Only a trackpad's pinch (the wheel with Ctrl): a plain wheel scrolls the conversation.
    if (!e.ctrlKey && !e.metaKey) return;
    e.preventDefault();
    still();
    look.zoom = Math.max(0.3, Math.min(8, look.zoom * Math.exp(-e.deltaY * 0.01)));
    paint();
  }
  function key(e: KeyboardEvent) {
    const k = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (k && e.shiftKey) {
      look.panX += k[0] * 0.08;
      look.panY -= k[1] * 0.08;
    } else if (k) {
      look.yaw += k[0] * 0.15;
      look.pitch = Math.max(-1.5, Math.min(1.5, look.pitch + k[1] * 0.15));
    } else if (e.key === '+' || e.key === '=') look.zoom = Math.min(8, look.zoom * 1.25);
    else if (e.key === '-') look.zoom = Math.max(0.3, look.zoom / 1.25);
    else if (e.key === '0') look = { ...START };
    else return;
    e.preventDefault();
    still();
    paint();
  }
  const zoomBy = (k: number) => (still(), (look.zoom = Math.max(0.3, Math.min(8, look.zoom * k))), paint());
  const reset = () => (still(), (look = { ...START }), paint());
  const faces = $derived(gl?.faces ?? (parts ? parts.reduce((a, p) => a + p.tris.length / 3, 0) : 0));
  const c = $derived(shown ? can(app, shown, thread) : null);
  const meta = $derived(
    dots
      ? WM.points(dots.pos.length / 3)
      : [name, parts && parts.length > 1 ? WM.partsN(parts.length) : '', faces ? WM.modelFaces(faces) : ''].filter(Boolean).join(', '),
  );
  const colourOf = (p: Part, k: number) => (p.colour ? `rgb(${p.colour.slice(0, 3).map((x) => Math.round(Math.min(1, x) * 255)).join(',')})` : k % 2 && parts!.length > 1 ? 'var(--color-acc)' : 'var(--color-m2)');
  const ic = $derived(touch ? 18 : 16);
  const whyWords = $derived(why === 'kind' ? WM.modelKindNot : why === 'packed' ? WM.modelPacked : why === 'big' ? WM.modelBig : (WM.why[why ?? 'failed'] ?? WM.why.failed));
</script>

<VisualCard {path} icon="vz-model" kind="model" title={title || (dots ? WM.kinds.scatter3d.replace(/^./, (x) => x.toUpperCase()) : name)} meta={title || dots ? meta : meta.replace(name + ', ', '').replace(name, '')} bind:full flush>
  {#snippet keys()}
    {#if shown && c?.save}<button class="vc-k" aria-label={WM.save} data-tip={WM.saveFile} onclick={() => saveBlob(app, shown!.name || name, shown!.blob)}><Icon name="vz-save" size={ic} /></button>{/if}
    {#if shown && c?.open}<button class="vc-k" aria-label={WM.open} data-tip={WM.open} onclick={() => openInApp(app, shown!)}><Icon name="external-link" size={ic} /></button>{/if}
  {/snippet}
  {#snippet children(big)}
    <div class="vmd" class:big bind:this={box} bind:clientWidth={w} bind:clientHeight={hBox}>
      {#if parts || dots}
        <!-- An application: its own keys turn, move and zoom it (the arrows, Shift and the arrows, + and -, 0). -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
        <div class="vmd-c" tabindex="0" role="application" aria-label="{WM.model}, {name}. {touch ? WM.hint3dTouch : WM.hint3d}" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onwheel={wheel} onkeydown={key} oncontextmenu={(e) => e.preventDefault()}>
          <canvas bind:this={canvas} style:width="{w}px" style:height="{H}px"></canvas>
        </div>
        {#if axes}
          <svg class="vmd-ax" width="44" height="44" viewBox="-22 -22 44 44" aria-hidden="true">
            <line x1="0" y1="0" x2={axes.x[0] * 14} y2={axes.x[1] * 14} class="x" /><text x={axes.x[0] * 19} y={axes.x[1] * 19 + 3} class="x">x</text>
            <line x1="0" y1="0" x2={axes.y[0] * 14} y2={axes.y[1] * 14} class="y" /><text x={axes.y[0] * 19} y={axes.y[1] * 19 + 3} class="y">y</text>
            <line x1="0" y1="0" x2={axes.z[0] * 14} y2={axes.z[1] * 14} class="z" /><text x={axes.z[0] * 19} y={axes.z[1] * 19 + 3} class="z">z</text>
          </svg>
        {/if}
        <div class="vmd-tools">
          {#if !reduce && !dots}<button class="vc-k" aria-label={turning ? WM.stopTurning : WM.turnItself} data-tip={turning ? WM.stopTurning : WM.turnItself} aria-pressed={turning} onclick={() => setTurning(!turning)}><Icon name={turning ? 'vz-pause' : 'vz-play'} size={ic} /></button>{/if}
          <button class="vc-k" aria-label={WM.zoomIn} data-tip={WM.zoomIn} onclick={() => zoomBy(1.25)}><Icon name="vz-zoom-in" size={ic} /></button>
          <button class="vc-k" aria-label={WM.zoomOut} data-tip={WM.zoomOut} onclick={() => zoomBy(1 / 1.25)}><Icon name="vz-zoom-out" size={ic} /></button>
          {#if gl}<button class="vc-k" aria-label={WM.wire} data-tip={WM.wire} aria-pressed={wire} onclick={() => (still(), (wire = !wire))}><Icon name="vz-wire" size={ic} /></button>{/if}
          <button class="vc-k" aria-label={WM.resetView} data-tip={WM.resetView} onclick={reset}><Icon name="vz-reset" size={ic} /></button>
        </div>
        {#if !touched}<span class="vc-hint"><Icon name="vz-move" size={14} />{touch ? WM.hint3dTouch : WM.hint3d}</span>{/if}
      {:else if why}
        <div class="vc-off vmd-off" role="note"><span class="vc-ki"><Icon name="vz-alert" size={14} /></span>{whyWords}{#if c?.open}<button class="vc-lk" onclick={() => openInApp(app, shown!)}>{WM.open}</button>{/if}</div>
      {:else}
        <!-- Round 18 (lane open): while it loads it holds the drawing's own height, so the card doesn't grow when it comes. -->
        <div class="vc-wait vmd-off" role="status" aria-label={WM.loading} style:min-height={big ? null : `${H}px`}>{name}</div>
      {/if}
    </div>
  {/snippet}
  {#snippet foot()}
    {#if parts && parts.length > 1 && gl}
      {#each parts.slice(0, 16) as p, k (k)}
        <button class="vc-chip" aria-pressed={visible[k] !== false} aria-label={visible[k] === false ? WM.showPart(p.name) : WM.hidePart(p.name)} onclick={() => (visible = visible.map((x, i) => (i === k ? !x : x)))}><i class="vc-dot" style:background={colourOf(p, k)}></i>{p.name}</button>
      {/each}
      {#if parts.length > 16}<span class="vc-note">{WM.moreP(parts.length - 16)}</span>{/if}
    {/if}
    {#if noGl && !dots}<span class="vc-note">{WM.noGl}{#if faces > MODEL_LIMITS.drawn} {WM.firstOf(MODEL_LIMITS.drawn, faces)}{/if}</span>{/if}
    {#if caption}<span class="vc-cap">{caption}</span>{/if}
  {/snippet}
</VisualCard>
