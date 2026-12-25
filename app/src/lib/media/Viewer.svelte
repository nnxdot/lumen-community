<script lang="ts">
  import { holdBack } from '../phone/back-stack.svelte';
  // The picture viewer (THREAD-13; the current Lumen's PictureViewer.kt and PictureZoom.kt). A picture from a reply or
  // a message, large, with the others of its message a key away. Zoom with the wheel or a pinch, by the keys (+, -,
  // 0) or its own keys; a double click or a double tap goes between fitting and its actual size; dragged when larger
  // than the window. What can be done with it is along its top on a computer and along its foot on a phone and the
  // Fold: copy, save, open in its app, share, attach to the message, mark up. Nothing a key causes moves: a zoom by a
  // key or a click is at once; only a finger's pinch and drag follow the finger. Nothing runs while it is still.
  import { Dialog } from 'bits-ui';
  import Icon from '../ui/Icon.svelte';
  import MIcon from './MIcon.svelte';
  import Markup from './Markup.svelte';
  import { closeViewer, viewer } from './view.svelte';
  import { Unshown, type Shown } from './files';
  import { attachTo, can, copyPicture, openInApp, saveBlob, sharePicture } from './actions';
  import { WM } from './words-media';

  const app = $derived(viewer.app!);
  const src = $derived(viewer.list[viewer.at]);
  const touch = $derived(app?.layout !== 'computer');
  let shown = $state.raw<Shown | null>(null);
  let why = $state<string | null>(null);
  $effect(() => {
    if (touch && src && !(viewer.markup && shown)) return holdBack(closeViewer);
  });
  $effect(() => {
    const s = src;
    shown = null;
    why = null;
    nw = nh = 0;
    reset();
    if (!s) return;
    const request = new AbortController();
    s.load(request.signal).then(
      (x) => { if (!request.signal.aborted) shown = x; },
      (e) => { if (!request.signal.aborted) why = e instanceof Unshown ? e.why : 'failed'; },
    );
    return () => request.abort();
  });
  const c = $derived(app && shown ? can(app, shown, src?.thread) : null);

  // ---------- zoom ----------
  let sw = $state(800),
    sh = $state(600);
  let nw = $state(0),
    nh = $state(0);
  let z = $state<number | null>(null);
  let tx = $state(0),
    ty = $state(0);
  const fit = $derived(nw && nh ? Math.min(1, (sw - 32) / nw, (sh - 32) / nh) : 1);
  const s = $derived(z ?? fit);
  const MAX = 8;
  const minZ = $derived(Math.min(fit, 1) * 0.5);
  function reset() {
    z = null;
    tx = ty = 0;
  }
  function clamp() {
    const mx = Math.max(0, (nw * s - sw) / 2 + 24),
      my = Math.max(0, (nh * s - sh) / 2 + 24);
    tx = Math.max(-mx, Math.min(mx, tx));
    ty = Math.max(-my, Math.min(my, ty));
  }
  /** To scale `to`, keeping the point (px, py) from the stage's middle where it is. */
  function zoomTo(to: number, px = 0, py = 0) {
    const n = Math.max(minZ, Math.min(MAX, to));
    const k = n / s;
    tx = px - (px - tx) * k;
    ty = py - (py - ty) * k;
    z = Math.abs(n - fit) < 0.001 ? null : n;
    if (z === null) tx = ty = 0;
    clamp();
  }
  const step = (dir: number) => zoomTo(dir > 0 ? s * 1.25 : s / 1.25);
  function toggle(px = 0, py = 0) {
    if (z !== null) reset();
    else zoomTo(fit < 1 ? 1 : 2, px, py);
  }
  let stage: HTMLDivElement | undefined = $state();
  const local = (e: { clientX: number; clientY: number }) => {
    const r = stage!.getBoundingClientRect();
    return [e.clientX - r.left - r.width / 2, e.clientY - r.top - r.height / 2];
  };
  function onWheel(e: WheelEvent) {
    if (!shown || !nw) return;
    e.preventDefault();
    const [px, py] = local(e);
    zoomTo(s * Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.0015)), px, py);
  }
  // A drag pans; two fingers pinch.
  const pts = new Map<number, { x: number; y: number }>();
  let pinch: { d: number; s: number } | null = null;
  let lastTap = 0;
  // A finger's double tap is this file's own (below); the browser's dblclick that follows it is not taken again.
  let lastKind = 'mouse';
  // Round 27 (Sam's 95): a press on the stage's own keys (the previous and next arrows) is the key's. The stage took it
  // (its pointer capture made the click land on the stage, not the arrow), so an arrow never moved and two presses
  // zoomed.
  const onKeyOf = (e: Event) => !!(e.target as Element | null)?.closest?.('button');
  // A finger's swipe across a picture that is not zoomed goes to the next or the previous one.
  let swipe: { x: number; y: number; id: number } | null = null;
  const go = (d: number) => {
    const to = viewer.at + d;
    if (to >= 0 && to < viewer.list.length) viewer.at = to;
  };
  function dbl(e: MouseEvent) {
    if (lastKind !== 'mouse' || onKeyOf(e)) return;
    const [px, py] = local(e);
    toggle(px, py);
  }
  function down(e: PointerEvent) {
    lastKind = e.pointerType;
    if (onKeyOf(e)) return;
    swipe = e.pointerType !== 'mouse' && pts.size === 0 && z === null && viewer.list.length > 1 ? { x: e.clientX, y: e.clientY, id: e.pointerId } : null;
    if (!shown || e.button > 0) return;
    stage!.setPointerCapture(e.pointerId);
    pts.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pts.size === 2) {
      const [a, b] = [...pts.values()];
      pinch = { d: Math.hypot(a.x - b.x, a.y - b.y), s };
      swipe = null;
    }
    if (e.pointerType !== 'mouse' && pts.size === 1) {
      const now = performance.now();
      if (now - lastTap < 300) {
        const [px, py] = local(e);
        toggle(px, py);
        lastTap = 0;
      } else lastTap = now;
    }
  }
  function move(e: PointerEvent) {
    const p = pts.get(e.pointerId);
    if (!p) return;
    const dx = e.clientX - p.x,
      dy = e.clientY - p.y;
    p.x = e.clientX;
    p.y = e.clientY;
    if (pts.size === 2 && pinch) {
      const [a, b] = [...pts.values()];
      const mid = local({ clientX: (a.x + b.x) / 2, clientY: (a.y + b.y) / 2 });
      zoomTo((pinch.s * Math.hypot(a.x - b.x, a.y - b.y)) / pinch.d, mid[0], mid[1]);
    } else if (pts.size === 1 && z !== null) {
      tx += dx;
      ty += dy;
      clamp();
    }
  }
  function up(e: PointerEvent) {
    pts.delete(e.pointerId);
    if (pts.size < 2) pinch = null;
    if (swipe && swipe.id === e.pointerId && e.type === 'pointerup' && z === null) {
      const dx = e.clientX - swipe.x,
        dy = e.clientY - swipe.y;
      if (Math.abs(dx) > 56 && Math.abs(dx) > Math.abs(dy) * 1.5) {
        go(dx < 0 ? 1 : -1);
        lastTap = 0;
      }
    }
    if (swipe?.id === e.pointerId) swipe = null;
  }
  function onKey(e: KeyboardEvent) {
    if (viewer.markup || (e.target as HTMLElement)?.closest?.('input, textarea')) return;
    if (e.key === '+' || e.key === '=') step(1);
    else if (e.key === '-') step(-1);
    else if (e.key === '0') reset();
    else if (e.key === 'ArrowRight' && viewer.at < viewer.list.length - 1) go(1);
    else if (e.key === 'ArrowLeft' && viewer.at > 0) go(-1);
    else return;
    e.preventDefault();
  }
  const pct = $derived(Math.round(s * 100));
  function attach() {
    if (!shown || !src?.thread) return;
    attachTo(app, src.thread, shown.blob, shown.name || src.name);
    closeViewer();
  }
</script>

{#if viewer.list.length && app && src}
  <Dialog.Root open onOpenChange={(o) => !o && closeViewer()}>
    <Dialog.Portal>
      <Dialog.Overlay class="scrim mvscrim" />
      <Dialog.Content class="mview picv{touch ? ' touch' : ''}" aria-describedby={undefined} onkeydown={onKey}>
        {#if viewer.markup && shown}
          <Markup {app} {shown} name={shown.name || src.name} thread={src.thread} canAttach={!!c?.attach} {touch} onclose={() => (viewer.markup = false)} />
        {:else}
          <div class="mvh">
            {#if touch}<Dialog.Close class="ib k mvx" aria-label={WM.close}><Icon name="x" /></Dialog.Close>{/if}
            <Dialog.Title level={2} class="ell bidi">{shown?.name || src.name}</Dialog.Title>
            {#if viewer.list.length > 1}<span class="num mvn">{WM.nOfM(viewer.at + 1, viewer.list.length)}</span>{/if}
            {#if nw && !touch}<span class="num mvn">{nw} × {nh}</span>{/if}
            <span class="sp"></span>
            {#if !touch && shown}
              <div class="mvz" role="group" aria-label={WM.zoomed(pct)}>
                <button class="ib k" aria-label={WM.zoomOut} data-tip="{WM.zoomOut} (-)" onclick={() => step(-1)} disabled={s <= minZ + 0.001}><MIcon name="zoom-out" /></button>
                <button class="lk num mvp" data-tip={z === null ? WM.actual : WM.fit} onclick={() => toggle()}>{WM.zoomed(pct)}</button>
                <button class="ib k" aria-label={WM.zoomIn} data-tip="{WM.zoomIn} (+)" onclick={() => step(1)} disabled={s >= MAX - 0.001}><MIcon name="zoom-in" /></button>
              </div>
              <span class="mvsep" aria-hidden="true"></span>
              {#if c?.copy}<button class="ib k" aria-label={WM.copyPicture} data-tip={WM.copyPicture} onclick={() => copyPicture(app, shown!)}><Icon name="copy" /></button>{/if}
              {#if c?.save}<button class="ib k" aria-label={WM.savePicture} data-tip={WM.savePicture} onclick={() => saveBlob(app, shown!.name || src.name, shown!.blob)}><MIcon name="download" /></button>{/if}
              {#if c?.open}<button class="ib k" aria-label={WM.open} data-tip={WM.open} onclick={() => openInApp(app, shown!)}><Icon name="external-link" /></button>{/if}
              {#if c?.share}<button class="ib k" aria-label={WM.share} data-tip={WM.share} onclick={() => sharePicture(shown!)}><MIcon name="share" /></button>{/if}
              {#if c?.markup}<button class="ib k" aria-label={WM.markUp} data-tip={WM.markUp} onclick={() => (viewer.markup = true)}><MIcon name="markup" /></button>{/if}
              {#if c?.attach}<button class="btn out sm mva" onclick={attach}><Icon name="paperclip" size={14} />{WM.attach}</button>{/if}
              <span class="mvsep" aria-hidden="true"></span>
            {/if}
            {#if !touch}<Dialog.Close class="btn cls" aria-label={WM.close} data-tip="{WM.close} (Esc)"><Icon name="x" /></Dialog.Close>{/if}
          </div>
          <div class="mvb" class:zoomed={z !== null} bind:this={stage} bind:clientWidth={sw} bind:clientHeight={sh} onwheel={onWheel} ondblclick={dbl} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} role="presentation">
            {#if shown}
              <img src={shown.url} alt={src.name} draggable="false" onload={(e) => ((nw = (e.currentTarget as HTMLImageElement).naturalWidth || 800), (nh = (e.currentTarget as HTMLImageElement).naturalHeight || 600))} style:width="{nw || undefined}px" style:height="{nh || undefined}px" style:transform="translate(-50%, -50%) translate({tx}px, {ty}px) scale({s})" />
            {:else if why}
              <p class="mvwhy"><Icon name="circle-alert" size={16} />{WM.why[why] ?? WM.why.failed}</p>
            {:else}
              <p class="mvwhy wait">{WM.loading}</p>
            {/if}
            {#if viewer.list.length > 1}
              {#if viewer.at > 0}<button class="ib k mvprev" aria-label={WM.prev} data-tip="{WM.prev} (←)" onclick={() => go(-1)}><Icon name="chevron-left" /></button>{/if}
              {#if viewer.at < viewer.list.length - 1}<button class="ib k mvnext" aria-label={WM.next} data-tip="{WM.next} (→)" onclick={() => go(1)}><Icon name="chevron-right" /></button>{/if}
            {/if}
          </div>
          {#if shown?.notes.length}<p class="mvnote">{WM.drawnWithout(shown.notes)}</p>{/if}
          {#if touch && shown && c}
            <div class="mvf">
              {#if c.copy}<button class="mvk k" onclick={() => copyPicture(app, shown!)}><Icon name="copy" size={18} /><span>{WM.copy}</span></button>{/if}
              {#if c.save}<button class="mvk k download" onclick={() => saveBlob(app, shown!.name || src.name, shown!.blob)}><MIcon name="download" size={18} /><span>{WM.download}</span></button>{/if}
              {#if c.share}<button class="mvk k" onclick={() => sharePicture(shown!)}><MIcon name="share" size={18} /><span>{WM.share.replace('…', '')}</span></button>{/if}
              {#if c.markup}<button class="mvk k" onclick={() => (viewer.markup = true)}><MIcon name="markup" size={18} /><span>{WM.markUp}</span></button>{/if}
              {#if c.attach}<button class="mvk k" onclick={attach}><Icon name="paperclip" size={18} /><span>{WM.attachShort}</span></button>{/if}
            </div>
          {/if}
        {/if}
      </Dialog.Content>
    </Dialog.Portal>
  </Dialog.Root>
{/if}
