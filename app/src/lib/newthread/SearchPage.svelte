<script lang="ts">
  // Search on a phone and a Fold (round 9, polish10-phone p3): a page of its own, the field at the top with Cancel
  // beside it and no key caps on a touch screen; the threads found as the list's own rows (PRow: agent, state, what it
  // does). On a Fold it is the left page, so the thread opens beside it. The filters work as on a computer (chips that
  // remove them, the values offered while one is typed). Phone search lists threads; the commands stay in the More
  // sheet (Sam's call, noted in R9-NEWTHREAD.md). Back closes it (app.back, the menu first).
  import { tick } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import PRow from '../phone/PRow.svelte';
  import { W } from '../words';
  import { WN } from '../words-newthread';
  import { menuTyped } from '../state/menuTyped.svelte';
  import { openHit, search } from '../state/work.svelte';
  import type { SearchHit } from '../protocol/types';
  import { KEYS, parse, takeTags, taking, written } from './filters';
  import { hintsFor } from './world';
  import { found, type Found } from './found';
  import './newthread.css';

  const app = useApp();
  let query = $state('');
  let hits = $state.raw<SearchHit[]>([]);
  let box = $state<HTMLInputElement | null>(null);
  // A filter finished leaves the words and becomes a chip, as on a computer.
  let tags = $state<string[]>([]);
  $effect(() => {
    const t = takeTags(query);
    if (t) {
      tags = [...tags, ...t.tags];
      query = t.rest;
    }
  });
  const q = $derived(parse([...tags, query].join(' ')));
  const words = $derived(q.words.trim());
  const filtered = $derived(q.filters.length > 0);
  const hint = $derived(hintsFor(app, q));
  // Each opening starts empty, with what was typed before it opened.
  let wasOpen = false;
  $effect(() => {
    const open = app.menu;
    if (open && !wasOpen) {
      query = menuTyped.text;
      menuTyped.text = '';
      tags = [];
      hits = [];
      void tick().then(() => box?.focus());
    }
    wasOpen = open;
  });
  let asked = 0;
  let searchT: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const w = words;
    const more = filtered;
    clearTimeout(searchT);
    if (w.length < 2 || !app.has('search')) {
      hits = [];
      return;
    }
    const n = ++asked;
    searchT = setTimeout(async () => {
      const h = await search(app, w, more ? 50 : 20);
      if (n === asked) hits = h;
    }, 120);
  });
  const recent = $derived(app.all.filter((id) => { const s = app.shells.get(id); return !!s && !app.isBot(s.agentId); }).slice(0, 20).map((id): Found => ({ id })));
  // Until a word or a whole filter is typed, nothing is searched: the newest threads show.
  const searching = $derived(!!words || filtered);
  const rows = $derived(searching ? found(app, q, hits) : recent);
  function setQuery(v: string) {
    query = v.slice(tags.join(' ').length).replace(/^\s+/, '');
    box?.focus();
  }
  function untag(i: number) {
    tags = tags.filter((_, j) => j !== i);
    box?.focus();
  }
  function open(r: Found) {
    app.menu = false;
    if (r.hit?.entryId) openHit(app, r.hit);
    else openHit(app, { threadId: r.id, title: '', snippet: '', at: 0 });
  }
  // The keyboard's room where the web view does not shrink for it: the list ends above it. Only while open, only
  // when the keyboard moves.
  let kb = $state(0);
  $effect(() => {
    if (!app.menu) return;
    const vv = window.visualViewport;
    if (!vv) return;
    const on = () => (kb = Math.max(0, Math.round(window.innerHeight - vv.height - vv.offsetTop)));
    on();
    vv.addEventListener('resize', on);
    return () => vv.removeEventListener('resize', on);
  });
  function onKey(e: KeyboardEvent) {
    if (e.key === 'Backspace' && !query && tags.length && box?.selectionStart === 0) {
      e.preventDefault();
      query = tags.at(-1)!;
      tags = tags.slice(0, -1);
      return;
    }
    if (e.key === 'Enter' && rows.length) {
      e.preventDefault();
      open(rows[0]);
    }
  }
</script>

{#if app.menu}
  <div class="ph psearch" class:fold={app.layout === 'fold'} role="dialog" aria-modal="true" aria-label={WN.searchThreads} style:--pskb="{kb}px">
    <div class="psq">
      <div class="psf">
        <Icon name="search" size={18} />
        {#each tags as t, i (t + i)}
          {@const f = parse(t).filters[0]}
          {#if f}<button class="nfc k" aria-label={WN.removeFilter(t)} onclick={() => untag(i)}>{#if f.key === 'tag'}#{f.value}{:else}<b>{f.key}:</b>{f.key === 'is' && WN.stateWord[f.value] ? WN.stateWord[f.value] : f.value}{/if}<Icon name="x" size={11} /></button>{/if}
        {/each}
        <input bind:this={box} bind:value={query} type="search" placeholder={WN.searchThreads} aria-label={WN.searchThreads} enterkeyhint="search" autocomplete="off" autocapitalize="off" spellcheck={false} onkeydown={onKey} />
        {#if query || tags.length}<button class="psx k" aria-label={WN.clear} onpointerdown={(e) => e.preventDefault()} onclick={() => { tags = []; setQuery(''); }}><Icon name="x" size={13} /></button>{/if}
      </div>
      <button class="pscan k" onclick={() => (app.menu = false)}>{W.cancel}</button>
    </div>
    {#if hint}
      <div class="pshint" role="group" aria-label={WN.keyHint[hint.key]}>
        {#each hint.values as v (v)}<button class="nhv k" onpointerdown={(e) => e.preventDefault()} onclick={() => setQuery(taking(q, hint.key, v))}>{written(hint.key, v)}</button>{/each}
      </div>
    {:else if app.has('search') && !q.completing}
      <div class="pshint" role="group" aria-label={WN.filtersLabel}>
        {#each KEYS as k (k)}<button class="nhv k" aria-label={WN.addFilter(k)} onpointerdown={(e) => e.preventDefault()} onclick={() => setQuery(taking(q, k))}>{k}:</button>{/each}
      </div>
    {/if}
    <div class="psb">
      {#if rows.length}
        <h6 class="psh">{searching ? WN.threads : WN.recent}<span class="num">{rows.length}</span></h6>
        {#each rows as r (r.id)}
          <!-- The list's own row; tapped, it opens the thread at what was found. -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div class="psr" onclickcapture={(e) => { e.stopPropagation(); e.preventDefault(); open(r); }}><PRow id={r.id} /></div>
        {/each}
      {:else}
        <p class="psnone">{filtered ? WN.nothingFiltered : WN.nothing}</p>
        <p class="psnone">{WN.tryFewer}</p>
      {/if}
    </div>
  </div>
{/if}
