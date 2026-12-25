<script lang="ts">
  import { holdBack } from '../../phone/back-stack.svelte';
  import { Dialog } from 'bits-ui';
  import DialogHead from '../../ui/DialogHead.svelte';
  import type { Attachment } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import { chosenThreads } from '../../newthread/mention-threads';
  import { openAttached } from '../../media/attached';
  import { openFiles } from '../files/open.svelte';
  import { openLink } from '../../state/link';
  import type { Draft } from '../../state/work.svelte';
  import { ink, preview, reposition, type Piece, type Source } from './inline-draft';
  import { addressedBot } from '../../bots/mention';
  import { bots } from '../../bots/bots.svelte';
  import { mentionsIn } from '../../newthread/mention-kinds';
  import { mirrorField } from './mirror';
  import { originOf } from './capture';
  import { options } from './writing-options.svelte';

  let { text, drafts, dkey, id, files, ta, update }: {
    text: string; drafts: Draft[]; dkey: string; id?: string; files: string[];
    ta?: HTMLTextAreaElement; update: (text: string, pos: number) => void;
  } = $props();
  const app = useApp();
  const rows = $derived.by(() => {
    const refs = new Map<string, Source>();
    for (const file of files) refs.set('@' + file, { kind: 'file', key: file, label: file });
    for (const [title, key] of chosenThreads(dkey)) {
      if (app.shells.has(key)) refs.set('@' + title, { kind: 'thread', key, label: title });
    }
    for (const d of drafts) {
      if (d.marker) refs.set(d.marker, { kind: 'image', key: d.key, label: d.name });
      else if (d.attachment) refs.set('@' + d.name, { kind: 'attachment', key: d.key, label: d.name });
    }
    if (text.includes('@')) {
      const bot = id && text.startsWith('@') && app.has('bots') && addressedBot(text, bots(app).list);
      if (bot) refs.set(text.slice(0, bot.name.length + 1), {kind:'mention', key:bot.id, label:bot.name});
      for (const m of mentionsIn(dkey,text)) {
        if (m.label) refs.set('@' + m.label, {kind:'mention', key:m.label, label:m.label});
      }
    }
    return preview(text, refs, options.rich);
  });
  let reading = $state.raw<Attachment>();
  $effect(() => {
    if (app.layout !== 'computer' && reading && drafts.some(d => d.attachment?.id === reading?.id)) {
      return holdBack(() => { reading = undefined; });
    }
  });
  async function excerpt(file: Attachment) {
    const { attachmentShown } = await import('../../media/files');
    const blob = (await attachmentShown(app, file)).blob;
    const bytes = await blob.slice(0, 65536).arrayBuffer();
    const value = new TextDecoder('utf-8', { fatal: true }).decode(bytes, { stream: blob.size > 65536 });
    return value.includes('\0') ? null : value + (blob.size > 65536 ? '\n…' : '');
  }
  function open(piece: Piece, source: Source) {
    const { kind, key } = source;
    if ((kind === 'code' || kind === 'terminal') && id && app.detail?.id === id && !app.guest) {
      const origin = originOf(app.detail.composer, piece.raw);
      if (origin === true) return;
      if (origin && app.has('files-panel')) return openFiles(app, id, origin.path, origin.line);
    }
    if (kind === 'pr') return openLink(key);
    if (kind === 'thread' && app.shells.has(key)) return app.toThread(key);
    if (kind === 'file' && id && app.has('files-panel')) return openFiles(app, id, key);
    if (kind === 'image' || kind === 'attachment') {
      const file = drafts.find(d => d.key === key)?.attachment;
      if (file && file.kind === 'file') { reading = file; return; }
      if (file) return void openAttached(app, drafts.flatMap(d => d.attachment ?? []), file, id);
    }
    // A pasted excerpt has no live terminal/file handle. Open the exact editable source.
    ta?.focus();
    ta?.setSelectionRange(piece.from, piece.to);
  }
  let root = $state<HTMLDivElement>();
  // Leave wrap opportunities identical to the native input. A picture split by
  // the right edge keeps its index on the next line, without moving the caret.
  function fitPictures(view: HTMLElement) {
    const pictures = Array.from(view.querySelectorAll<HTMLElement>('.picture'));
    const wraps = pictures.map(p => p.getClientRects().length > 1);
    pictures.forEach((p, i) => p.classList.toggle('wrapped', wraps[i]));
  }
  // Only hide native text when the mirror has the same wrapping and scroll
  // range. A font, theme or inline reference can change either independently.
  function align(field: HTMLTextAreaElement, view: HTMLElement) {
    view.scrollTop = field.scrollTop;
    view.scrollLeft = field.scrollLeft;
    const fits = field.clientWidth > 0 && field.clientHeight > 0
      && view.clientWidth === field.clientWidth && view.clientHeight === field.clientHeight
      && Math.abs(view.scrollHeight - field.scrollHeight) <= 1
      && Math.abs(view.scrollTop - field.scrollTop) <= 1
      && Math.abs(view.scrollLeft - field.scrollLeft) <= 1;
    view.toggleAttribute('data-aligned', fits);
  }
  function paint(field: HTMLTextAreaElement, view: HTMLElement) {
    const color = mirrorField(field, view);
    view.style.color = color;
    field.style.caretColor = color;
    if (drafts.length) fitPictures(view);
    align(field, view);
  }
  // A typeface can change without resizing either box. Refresh on edits too.
  $effect(() => {
    if (root && ta && rows.length) paint(ta, root);
  });
  $effect(() => {
    const field = ta, view = root;
    if (!field || !view) return;
    const sync = () => align(field, view);
    const resize = () => paint(field, view);
    const observer = new ResizeObserver(resize);
    observer.observe(field);
    observer.observe(view.querySelector('.draft-lines')!);
    const theme = new MutationObserver(resize);
    theme.observe(document.documentElement, { attributes: true, attributeFilter: ['data-look', 'data-mode', 'data-theme', 'data-accent', 'style', 'class'] });
    document.fonts.addEventListener('loadingdone', resize);
    field.addEventListener('scroll', sync);
    return () => {
      document.fonts.removeEventListener('loadingdone', resize);
      field.removeEventListener('scroll', sync);
      field.style.removeProperty('caret-color');
      theme.disconnect();
      observer.disconnect();
    };
  });
  let drag: { piece: Piece; text: string; key: string; startX: number; startY: number; pointer: number; moved: boolean } | undefined;
  let target = $state<{ pos: number; x: number; y: number; height: number }>();
  function begin(e: PointerEvent, piece: Piece) {
    if (!e.isPrimary || e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag = { piece, text, key: dkey, startX: e.clientX, startY: e.clientY, pointer: e.pointerId, moved: false };
  }
  function track(e: PointerEvent) {
    if (!root || !drag || e.pointerId !== drag.pointer) return;
    const x = e.clientX, y = e.clientY;
    if (!drag.moved && Math.hypot(x - drag.startX, y - drag.startY) < 4) return;
    drag.moved = true;
    root.classList.add('targeting');
    target = undefined;
    const bounds = root.getBoundingClientRect();
    if (x < bounds.left || x > bounds.right || y < bounds.top || y > bounds.bottom) return;
    if (ta && y < bounds.top + 14) root.scrollTop = (ta.scrollTop -= 8);
    if (ta && y > bounds.bottom - 14) root.scrollTop = (ta.scrollTop += 8);
    const el = document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-offset]');
    if (!el || !root.contains(el)) return;
    const box = el.getBoundingClientRect();
    const after = el.classList.contains('draft-line') ? x > box.left + 12 : x > box.left + box.width / 2;
    let pos = Number(after ? el.dataset.end : el.dataset.offset);
    let left = after ? box.right : box.left, top = box.top, height = box.height;
    if (el.classList.contains('words')) {
      const doc = document as Document & { caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node; offset: number } | null };
      const caret = doc.caretPositionFromPoint?.(x, y);
      const range = document.caretRangeFromPoint?.(x, y) ?? document.createRange();
      if (caret) { range.setStart(caret.offsetNode, caret.offset); range.collapse(true); }
      if (range.startContainer === el.firstChild) {
        pos = Number(el.dataset.offset) + range.startOffset;
        const r = range.getBoundingClientRect();
        if (r.height) { left = r.left; top = r.top; height = r.height; }
      }
    }
    target = { pos, x: left - bounds.left, y: top - bounds.top + root.scrollTop, height };
  }
  function move(piece: Piece, pos: number) {
    const result = reposition(text, piece, pos);
    if (result) update(result.text, result.pos);
  }
  function end(e: PointerEvent) {
    if (drag?.pointer !== e.pointerId) return;
    if (drag.key !== dkey) return cancel();
    if (drag.text === text && drag.moved && target) move(drag.piece, target.pos);
    else if (drag.text === text && !drag.moved) move(drag.piece, ta?.selectionStart ?? text.length);
    cancel();
  }
  function cancel() { root?.classList.remove('targeting'); drag = undefined; target = undefined; }
</script>

{#if rows.length}
  <div class="draft-view" bind:this={root} role="group" aria-label="Message references">
    <div class="draft-lines">
    {#each rows as row, index}
      {@const start = index ? rows[index - 1].to + 1 : 0}
      <div class="draft-line" data-style={row.style} data-offset={start} data-end={row.to}><span class="syntax" aria-hidden="true">{text.slice(start, row.from)}</span>{#each row.pieces as piece}{@const source = piece.source}{#if source?.kind === 'mention'}<span class="tagged">{piece.raw}</span>{:else if source}
        {@const thumb = source.kind === 'image' && drafts.find(d => d.key === source.key)?.thumb}
        <span class="ref" class:mentioned={source.kind === 'file'} class:picture={source.kind === 'image'} data-offset={piece.from} data-end={piece.to}><span aria-hidden="true">{#if source.kind === 'image'}{piece.raw.slice(0, 6)}<span class="suffix">{piece.raw.slice(6, -1)}</span>){:else}{piece.raw}{/if}</span><span class="actions">
          <button class="handle k" aria-label={'Move ' + source.label + ' to cursor'} title="Drag or move to cursor"
            onpointerdown={e => begin(e, piece)} onpointermove={track} onpointerup={end} onpointercancel={cancel}
            onclick={e => e.detail === 0 && move(piece, ta?.selectionStart ?? text.length)}>⠿</button>
          <button class="source k" onclick={() => open(piece, source)} aria-label={source.label} title={source.label}>
            {#if thumb}<img src={thumb} alt="" draggable="false" />{/if}
            {#if source.kind === 'image'}<span class="ell">{piece.raw.slice(7, -1).toUpperCase()}</span>{:else}↗{/if}
          </button>
        </span></span>{:else}{#each ink(piece.raw, options.rich && row.style !== 'plain') as token}<span aria-hidden="true" class={'words ' + token.style} data-offset={piece.from + token.offset} data-end={piece.from + token.offset + token.raw.length}>{token.raw}</span>{/each}{/if}{/each}{#if row.from === row.to && start === row.from || row.style === 'plain' && text.endsWith('\n')}<br />{/if}</div>
    {/each}
    </div>
    {#if target}<i style:left={target.x + 'px'} style:top={target.y + 'px'} style:height={target.height + 'px'}></i>{/if}
  </div>
{/if}

{#if reading && drafts.some(d => d.attachment?.id === reading?.id)}
  <Dialog.Root open onOpenChange={opened => !opened && (reading = undefined)}>
    <Dialog.Portal>
      <Dialog.Overlay class="scrim" />
      <Dialog.Content class="dialog ask wide" aria-describedby={undefined}>
        <DialogHead title={reading.name} />
        {#await excerpt(reading)}
          <p>Opening attachment…</p>
        {:then contents}
          <pre class="excerpt">{contents ?? 'No text preview for this file.'}</pre>
        {:catch}
          <p>Could not preview this file as text.</p>
        {/await}
      </Dialog.Content>
    </Dialog.Portal>
  </Dialog.Root>
{/if}

<style>
  .excerpt { max-height: 60dvh; overflow: auto; overflow-wrap: anywhere; user-select: text; }
  .draft-view { position: absolute; inset: 0; overflow: hidden; pointer-events: none; z-index: 1; user-select: none; }
  .draft-view:global([data-aligned]) ~ :global(textarea) { -webkit-text-fill-color: transparent; }
  .draft-view:global([data-aligned]) ~ :global(textarea)::selection { background: color-mix(in srgb, var(--color-acc) 24%, transparent); }
  .draft-view:not([data-aligned]) { visibility: hidden; }
  /* Preserve whitespace inside lines only. Template whitespace between
     block rows must never add another line to the scroll range. */
  .draft-lines { white-space: normal; }
  .draft-line { unicode-bidi: plaintext; white-space: pre-wrap; overflow-wrap: break-word; }
  .draft-view:global(.targeting) { pointer-events: auto; user-select: text; }
  .draft-line[data-style="heading"], .strong { text-shadow: .035em 0 currentColor, -.02em 0 currentColor; }
  .syntax, .draft-line[data-style="quote"] { color: var(--color-m1); text-shadow: none; }
  .emphasis { text-decoration: underline; text-underline-offset: .15em; }
  .strike { text-decoration: line-through; }
  .literal, .ref { border-radius: var(--radius-4); background: var(--color-key-soft); color: var(--color-acc-tx); }
  .tagged { color:var(--color-acc-tx); background:var(--color-acc-pale); border-radius:var(--radius-4); box-decoration-break:clone; }
  .ref { position: relative; }
  .picture { color: transparent; background: color-mix(in srgb, var(--color-acc) 12%, var(--color-raise)); }
  .picture:global(.wrapped) .suffix { color: var(--color-tx); }
  .picture:global(.wrapped) .actions { top: 0; transform: none; width: 3em; }
  .picture:global(.wrapped) .ell { display: none; }
  .actions { position: absolute; top: 0; left: 0; display: flex; align-items: center; height: 1.34em; pointer-events: auto;
    color: var(--color-tx); background: var(--color-raise); border-radius: var(--radius-6); box-shadow: inset 0 0 0 1px var(--color-line); }
  .picture .actions { top: 50%; transform: translateY(-50%); width: 100%; background: color-mix(in srgb, var(--color-acc) 12%, var(--color-raise)); }
  .ref:not(.picture) .actions { opacity: 0; }
  .ref:not(.picture) .actions:is(:focus-within, :hover) { opacity: 1; }
  .ref button { height: 100%; border-radius: var(--radius-6); padding: 0 4px; }
  .source { display: flex; align-items: center; justify-content: center; flex: 1; gap: 4px; min-width: 0; font-size: .8em; font-weight: 600; }
  .handle { flex: none; touch-action: none; cursor: grab; color: var(--color-m1); }
  .handle:active { cursor: grabbing; }
  .ref button:hover { background: var(--color-key-soft-hov); }
  img { width: 1.5em; height: 1.22em; border-radius: var(--radius-3); object-fit: cover; }
  @media (forced-colors: active) {
    .draft-view { display: none; }
    .draft-view:global([data-aligned]) ~ :global(textarea) { -webkit-text-fill-color: currentColor; }
  }
  i { position: absolute; width: 2px; background: var(--color-acc); pointer-events: none; }
</style>
