<script lang="ts">
  // Find in a thread (audit THREAD-18, as the current Lumen's ThreadFind.kt): Ctrl F (⌘F) on a computer, or the
  // thread's More sheet on a phone, opens a small bar over the conversation's top. It looks in what was said and in the
  // agents' steps; Enter and the down key go to the next message that holds the words, Shift Enter and the up key to
  // the one before, Esc closes it. The message shown is outlined and every place the words are in it is marked (the
  // page's own highlights, so nothing on the page is changed). It says when earlier messages are not loaded, and loads
  // them when asked. Nothing runs while it is closed; while open it redraws its marks only when the conversation
  // changes.
  import { tick } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { WN } from '../words-newthread';
  import { work } from '../state/work.svelte';
  import { find, findView, matching, openFind } from './find.svelte';
  import './newthread.css';

  let { id }: { id: string } = $props();
  const app = useApp();
  const wk = work(app);
  const open = $derived(find.open && find.threadId === id);
  const v = $derived(app.detail?.id === id ? app.detail : null);
  const hits = $derived(open && v ? matching(v.entries, find.query) : []);
  // The message shown: the newest that holds the words, until the keys move it.
  const at = $derived(hits.length ? (find.at < 0 || find.at >= hits.length ? hits.length - 1 : find.at) : -1);
  const now = $derived(at >= 0 ? hits[at] : null);
  let box = $state<HTMLInputElement | null>(null);

  // Ctrl F (⌘F) on a computer, while this thread is on screen.
  $effect(() => {
    if (app.layout !== 'computer') return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() !== 'f' || e.altKey || e.shiftKey || !(app.os === 'mac' ? e.metaKey : e.ctrlKey)) return;
      if (document.querySelector('.ntd, .menu, .sdlg')) return;
      e.preventDefault();
      openFind(id);
      void tick().then(() => box?.select());
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });
  $effect(() => {
    if (open) void tick().then(() => box?.focus());
  });
  function step(d: number) {
    if (!hits.length) return;
    find.at = (at + d + hits.length) % hits.length;
  }
  function close() {
    find.open = false;
    if (wk.found && hits.includes(wk.found)) wk.found = null;
    clear();
    const ta = document.querySelector<HTMLTextAreaElement>('.comp textarea');
    if (app.layout === 'computer') ta?.focus({ preventScroll: true });
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === 'Enter' || e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      step(e.key === 'ArrowUp' || (e.key === 'Enter' && e.shiftKey) ? -1 : 1);
    }
  }
  // The message shown comes into view, outlined as a search's find is.
  $effect(() => {
    const n = now;
    if (!open || !n) return;
    wk.found = n;
    findView.reveal?.(n);
  });

  // ---------- the marks ----------
  type HL = { set(n: string, h: unknown): void; delete(n: string): void };
  const highlights = (): HL | null => ((globalThis as { CSS?: { highlights?: HL } }).CSS?.highlights ?? null);
  const Highlight = (globalThis as { Highlight?: new (...r: Range[]) => unknown }).Highlight;
  function clear() {
    highlights()?.delete('lumen-find');
    highlights()?.delete('lumen-find-now');
  }
  function paint() {
    const hl = highlights();
    const q = find.query.trim().toLowerCase();
    const root = document.querySelector('.conv');
    if (!hl || !Highlight || !root || !q) return clear();
    const all: Range[] = [];
    const cur: Range[] = [];
    const nowEl = now ? root.querySelector(`[data-cx="m:${CSS.escape(now)}"]`) : null;
    const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let t = walk.nextNode() as Text | null; t; t = walk.nextNode() as Text | null) {
      const s = t.data.toLowerCase();
      for (let i = s.indexOf(q); i >= 0; i = s.indexOf(q, i + q.length)) {
        const r = new Range();
        r.setStart(t, i);
        r.setEnd(t, i + q.length);
        (nowEl?.contains(t) ? cur : all).push(r);
      }
    }
    hl.set('lumen-find', new Highlight(...all));
    hl.set('lumen-find-now', new Highlight(...cur));
  }
  let frame = 0;
  const later = () => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(paint);
  };
  $effect(() => {
    void now;
    void find.query;
    if (!open) return;
    later();
    // Rows the list draws as it scrolls get their marks too.
    const root = document.querySelector('.conv');
    if (!root) return;
    const mo = new MutationObserver(later);
    mo.observe(root, { childList: true, subtree: true, characterData: true });
    return () => {
      mo.disconnect();
      cancelAnimationFrame(frame);
    };
  });
  $effect(() => () => clear());
</script>

{#if open}
  <!-- A wrapper of no height where the conversation begins: the bar floats over its top and moves nothing. -->
  <div class="fanchor"><div class="fbar" role="search" aria-label={WN.find} class:touch={app.layout !== 'computer'}>
    <div class="fbr">
      <Icon name="search" size={15} />
      <input bind:this={box} bind:value={find.query} oninput={() => (find.at = -1)} onkeydown={onKey} placeholder={WN.findPlaceholder} aria-label={WN.findPlaceholder} spellcheck={false} autocomplete="off" enterkeyhint="search" />
      <span class="fcount" aria-live="polite">{find.query.trim() ? (hits.length ? WN.of(at + 1, hits.length) : WN.none) : ''}</span>
      <button class="ib k" aria-label={WN.prev} data-tip={WN.prev + '|⇧↵'} aria-disabled={!hits.length} onclick={() => step(-1)}><Icon name="chevron-up" size={15} /></button>
      <button class="ib k" aria-label={WN.next} data-tip={WN.next + '|↵'} aria-disabled={!hits.length} onclick={() => step(1)}><Icon name="chevron-down" size={15} /></button>
      <button class="ib k" aria-label={WN.closeFind} data-tip={WN.closeFind + '|Esc'} onclick={close}><Icon name="x" size={15} /></button>
    </div>
    {#if v?.more}
      <div class="fmore">{WN.notLoaded} <button class="lk k" aria-busy={v.older} onclick={() => v?.loadOlder()}>{WN.loadEarlier}</button></div>
    {/if}
  </div></div>
{/if}
