<script lang="ts">
  import { teamViews } from '../teams/enabled';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import VList, { type VListApi } from '../ui/VList.svelte';
  import { fileDrop } from '../inbox/file-drop';
  import InboxRow from './InboxRow.svelte';
  import { RowActs } from '../state/lazy.svelte';
  import { FirstSteps } from '../state/lazy.svelte';
  import { W, n0 } from '../words';
  import { onDestroy, untrack, type Component } from 'svelte';
  import { loadMotion, motion } from '../state/motion.svelte';
  import { doneToday, today, watchDay } from '../state/day.svelte';
  import { picked } from '../state/pick.svelte';
  // Round 10 (lane r10-list): the title row with the places, the filter row with the project picker, and the foot.
  import PlaceBar from '../places/PlaceBar.svelte';
  import FilterRow from '../places/FilterRow.svelte';
  import Widgets from '../addons/screens/Widgets.svelte';
  import ListFoot from '../places/ListFoot.svelte';
  import { WPK } from '../places/words-pick';
  import { listDensity } from '../inbox/density.svelte';
  import { DONE_FOLD, groupJump } from '../inbox/groups';
  import GroupHead from '../inbox/GroupHead.svelte';
  import { grouped, grouping, loadSide, listPlace, type ListItem } from '../inbox/grouping.svelte';
  import GroupFold from '../inbox/GroupFold.svelte';
  import Kids from '../inbox/Kids.svelte';
  import DraftRows from '../newthread/DraftRows.svelte';
  // Round 28 (lane folders, Sam's 105): her folders' rows, their threads behind a thin line, and their dialogs.
  import FolderRow from '../folders/FolderRow.svelte';
  import { arriving as fdArriving, ask as fdAsk } from '../folders/store.svelte';
  import '../folders/folders.css';

  const app = useApp();

  // Round 9: `fold` is a heading that folds (a project's folder, the Archived group). Round 26: `grp` is a group's head
  // in the Inbox (inbox/groups.ts), and a row there knows its group.
  // Round 27 (Sam's 74): the Inbox and Threads as she groups them (inbox/grouping.svelte.ts).
  type Item = ListItem;
  const fp = $derived(app.filter && 'projectId' in app.filter ? app.project(app.filter.projectId) : undefined);
  const fm = $derived(app.filter && 'machineId' in app.filter ? app.machine(app.filter.machineId) : undefined);
  const ft = $derived(app.filter && 'tag' in app.filter ? '#' + app.filter.tag : undefined);
  const head = $derived(app.nav === 'review' ? W.review : W.inbox);
  // Round 10: a project chosen in the picker filters the Inbox and Review too (app.passes; the Threads list has its own).
  const pass = (ids: string[]) => (app.filter ? ids.filter((id) => app.passes(id)) : ids);
  const need = $derived(pass(app.need));
  const changed = $derived(pass(app.changed));
  const reviewIds = $derived(pass(app.reviewIds));

  const items: Item[] = $derived.by(() => {
    if (app.inboxSubset) return app.inboxSubset.map(id => ({ t: 'row', id }) as Item);
    if (app.nav === 'inbox' && app.inboxScope === 'All') return grouped(app).threads;
    if (app.nav === 'review') return reviewIds.map((id) => ({ t: 'row', id }) as Item);
    // Round 26 (Sam's 31): one list grouped by state, Done folded at the end (inbox/groups.ts). With nothing to act
    // on, the day's done rows stay under the quiet line while Done is folded (round 9: the day's figure counts them).
    const g: Item[] = [...grouped(app).inbox];
    if (todayIds.length) g.splice(1, 0, { t: 'gh', id: 'gh-today', label: W.doneToday, z: todayIds.length }, ...todayIds.map((id) => ({ t: 'row', id }) as Item));
    return g;
  });
  // The chosen thread's own helpers, under its row, once a thread has been opened (its side module is there).
  $effect(() => {
    const p = listPlace(app);
    if (p && grouping[p].helpers && app.sel && app.has('side-chats')) loadSide();
  });
  const doneOpen = $derived(app.flipped.has(DONE_FOLD));
  const inboxEmpty = $derived(app.nav === 'inbox' && app.inboxScope === 'Inbox' && !need.length && !changed.length);
  // Round 25 (lane draft): the drafts at the top of the Inbox and the threads list; while New thread shows, no
  // thread's row is the chosen one (its draft's is, once it has words).
  const drafts = $derived(app.nav === 'inbox' && app.inboxScope === 'Inbox');
  const chosen = $derived(app.newOpen ? null : app.sel);
  // The first open: what to do first, above whatever the list has, in the Inbox and in every thread.
  const first = $derived(app.firstRun && app.nav === 'inbox' && app.inboxScope === 'Inbox');
  $effect(() => {
    if (first) void FirstSteps.get();
  });
  // Round 9 (drawing p3): inbox zero is said once, beside the list; the list keeps its quiet line and lists what was
  // done today, the very rows the day's figure counts (state/day.svelte.ts).
  watchDay(app, () => inboxEmpty);
  const todayIds = $derived(inboxEmpty && !doneOpen && today.t?.doneIds ? doneToday(app).filter((id) => app.passes(id)) : []);
  // Picking several (SHELL-05) lets go when the list changes, and keeps only what the list still shows.
  $effect(() => {
    const o = app.listOrder();
    if (picked.size) for (const id of [...picked]) if (!o.includes(id)) picked.delete(id);
  });
  const fold = (key: string) => (app.flipped.has(key) ? app.flipped.delete(key) : app.flipped.add(key));
  // Round 9: a folding heading's part, loaded when the list first has one.
  let FoldHead = $state.raw<Component<any> | null>(null);
  $effect(() => {
    if (!FoldHead && items.some((x) => x.t === 'fold')) void import('./FoldHead.svelte').then((m) => (FoldHead = m.default));
  });
  // Rows drawn past the list's view, above and below: 300 px is about four rows each way, enough for a wheel's turn or
  // J held down, and keeps a long list's window small (a row is about 70 nodes; perf's cap is 4,000 with a long thread open).
  const LIST_OVERSCAN = 300;

  let scroller: HTMLDivElement | undefined = $state();
  let api: VListApi | undefined = $state();

  // The selected row scrolls into view when the selection moves. Round 29 (Sam's 139): only then (or when the place
  // changes), not on every change of the rows, which a working thread makes every few seconds: the view went back to
  // the selected row while she scrolled further down the list.
  let shownSel = '';
  $effect(() => {
    const sel = app.sel;
    const k = `${app.nav}\u0000${sel}`;
    if (!sel) return void (shownSel = '');
    if (k === shownSel) return;
    const i = items.findIndex((x) => x.t === 'row' && x.id === sel);
    if (i < 0) return;
    shownSel = k;
    queueMicrotask(() => api?.reveal(i));
  });
  // Round 26 (Sam's 31): the left and right arrows, which moved between the tabs, move between the groups: right to
  // the next group's first row, left to the first row of this group, then of the one before.
  $effect(() => {
    if (app.nav !== 'inbox' || app.layout !== 'computer') return;
    const on = (e: KeyboardEvent) => {
      if ((e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') || e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey || app.menu || app.settingsTab) return;
      const t = e.target as HTMLElement | null;
      if (t && t !== document.body && !t.closest('.lst .rows')) return;
      const id = groupJump(items, app.sel, e.key === 'ArrowRight' ? 1 : -1);
      if (!id) return;
      e.preventDefault();
      app.select(id);
      if (t?.closest('.ir')) queueMicrotask(() => scroller?.querySelector<HTMLElement>(`.ir[data-id="${CSS.escape(id)}"]`)?.focus({ preventScroll: true }));
    };
    window.addEventListener('keydown', on);
    return () => window.removeEventListener('keydown', on);
  });

  // Round 27 (Sam's 96): her rows dragged into her own order, and Alt+Up / Alt+Down for the chosen row (inbox/drag.ts),
  // loaded once the Inbox or Threads is drawn.
  let drag = $state.raw<typeof import('../inbox/drag') | null>(null);
  $effect(() => {
    if (!drag && listPlace(app) && app.status === 'open') void import('../inbox/drag').then((m) => (drag = m));
  });
  $effect(() => {
    const m = drag,
      sc = scroller;
    if (m && sc) return m.installDrag({ app, scroller: sc, items: () => items });
  });
  $effect(() => {
    if (app.layout !== 'computer' || !listPlace(app)) return;
    const on = (e: KeyboardEvent) => {
      if (!e.altKey || e.metaKey || e.ctrlKey || e.shiftKey || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') || e.defaultPrevented || app.menu || app.settingsTab || !drag) return;
      const t = e.target as HTMLElement | null;
      if (t && t !== document.body && !t.closest('.lst .rows')) return;
      if (drag.keyMove(app, items, e.key === 'ArrowUp' ? -1 : 1)) e.preventDefault();
    };
    window.addEventListener('keydown', on);
    return () => window.removeEventListener('keydown', on);
  });

  // 74: a row that arrives while the list is on screen fades and rises in, the rows below make room, and a row marked
  // done by a click closes its gap (motion/arrivals.svelte.ts). 76: the selected card slides for a pointer's choice.
  // Its code is fetched while the page is idle after the first paint, or by the list's first change.
  const arr = $derived(motion.arrivals ? new motion.arrivals.Arrivals(app) : null);
  let drawn = '';
  const NONE = new Set<string>();
  const arriving = $derived(arr?.arriving ?? NONE);
  const moving = $derived(arr?.moving ?? false);
  $effect(() => {
    const keys = items.filter((x) => x.t === 'row').map((x) => x.id);
    const a = arr;
    if (!a) {
      const now = keys.join(' ');
      if (drawn && drawn !== now) void loadMotion();
      if (app.status === 'open') drawn = now;
    }
    const gp = listPlace(app);
    const gb = gp ? grouping[gp].by : '';
    untrack(() => a?.see(`${app.nav}:${app.tab}:${doneOpen}:${app.threadState}:${JSON.stringify(app.filter)}:${gb}`, keys));
  });
  onDestroy(() => arr?.stop());
  const slide = () => app.lastInput > app.lastKey && performance.now() - app.lastInput < 1000;

  // Round 10: the row is two lines, 56 px; a heading 34.
  // Round 23 (Sam's 9): a compact row is one line, 32 px.
  const estimate = (x: Item) => (x.t === 'fd' ? (listDensity.v === 'compact' ? 34 : 52) : x.t === 'row' ? (listDensity.v === 'compact' ? 32 : 56) : x.t === 'kids' ? 28 : x.t === 'grp' && x.g === 'changed' ? 10 : x.t === 'gh' || x.t === 'fold' || x.t === 'grp' || x.t === 'gk' ? 34 : 39);
  // 40: the row under a mouse and the row with keyboard focus show their quick actions.
  let hov = $state<string | null>(null);
  let foc = $state<string | null>(null);
  const rowOf = (t: EventTarget | null) => ((t as Element | null)?.closest?.('.irw') as HTMLElement | null)?.dataset.id ?? null;
  function mark(e: Event) {
    const t = e.target as Element;
    const id = rowOf(t);
    if (e.type === 'focusin') foc = t.matches(':focus-visible') || t.closest('.qa') ? id : null;
    else if ((e as PointerEvent).pointerType === 'mouse') hov = id;
    if (id) void RowActs.get();
  }
  let zeroArrive = $state(false);
  let zeroWas: boolean | null = null;
  let zeroKey = '';
  $effect(() => {
    const e = inboxEmpty;
    const k = `${app.nav}:${app.tab}`;
    // The last item left this very list, by a click or by itself; a key's never moves (UI-RULES.md 1.9).
    if (e && zeroWas === false && k === zeroKey && app.nav === 'inbox' && performance.now() - app.lastKey > 600) zeroArrive = true;
    else if (!e) zeroArrive = false;
    // Round 9: the day is said beside the list, so when the last item leaves by itself (done elsewhere) the selection,
    // now a done row, lets go and the day shows (a key or a click has moved it on already).
    if (e && zeroWas === false && k === zeroKey && app.sel) untrack(() => app.select(null));
    // Round 9: the day is drawn beside the list now (ZeroPage), and rises in there.
    today.arrive = zeroArrive;
    zeroWas = e;
    zeroKey = k;
  });

</script>

<section class="lst" aria-label={head}>
  <PlaceBar />
  <!-- Round 28 (lane review, Sam's 111): Review's part is her repositories, the page's filter (review/ReviewSide.svelte). -->
  {#if app.nav === 'review' && app.has('review-board')}{#await import('./review/ReviewSide.svelte') then M}<M.default />{/await}{:else}
  <FilterRow review={reviewIds.length} />
  {#if teamViews && app.nav === 'inbox' && app.has('account') && !app.client && !app.guest}
    {#await teamViews.inbox() then T}<T.default />{/await}
  {/if}
  <div class="rows" use:fileDrop={app} bind:this={scroller} role="presentation" onpointerover={mark} onpointerleave={() => (hov = null)} onfocusin={mark} onfocusout={(e) => rowOf(e.relatedTarget) !== foc && (foc = null)}>
    {#if drafts}<DraftRows />{/if}
    {#if first}
      {#if FirstSteps.c}<FirstSteps.c />{/if}
      {#if items.length && !inboxEmpty}
        <div class:moving><VList items={items} key={(x) => x.id} {estimate} {scroller} {row} overscan={LIST_OVERSCAN} bind:api role="listbox" label={head} selected={chosen} {slide} card=".ir" /></div>
      {/if}
    {:else if !items.length}
      {@const e = app.nav === 'inbox' ? W.emptyThreadsFiltered : W.emptyReview}
      <div class="empty">
        <b>{e[0]}</b><span>{e[1]}</span>
        {#if app.nav === 'inbox' && app.inboxScope === 'All'}<button class="btn out k" onclick={() => app.startNew()}>{fp ? W.newThreadIn(fp.name) : W.newThread}</button>{/if}
      </div>
    {:else}
      <div class:moving><VList items={items} key={(x) => x.id} {estimate} {scroller} {row} overscan={LIST_OVERSCAN} bind:api role="listbox" label={head} selected={chosen} {slide} card=".ir" /></div>
    {/if}
  </div>
  {/if}
  <Widgets location="sidebar" />
  <ListFoot />
</section>
{#if fdAsk.v}{#await import('../folders/FolderHost.svelte') then H}<H.default />{/await}{/if}

{#snippet row(x: Item)}
  {#if x.t === 'row' && 'f' in x}
    <div class="r28in" class:r28new={fdArriving(x.f)}><InboxRow id={x.id} selected={chosen === x.id} arrive={arriving.has(x.id)} qa={x.id === hov || x.id === foc} project={app.inboxScope !== 'All'} /></div>
  {:else if x.t === 'row'}
    <InboxRow id={x.id} selected={chosen === x.id} arrive={arriving.has(x.id)} qa={x.id === hov || x.id === foc} project={app.inboxScope !== 'All'} />
  {:else if x.t === 'fd'}
    <FolderRow {x} />
  {:else if x.t === 'fold'}
    {#if FoldHead}<FoldHead label={x.label} n={x.n} open={x.open} pid={x.pid} onToggle={() => fold(x.key)} />{:else}<div class="gh"></div>{/if}
  {:else if x.t === 'grp'}
    <GroupHead g={x.g} n={x.n} open={x.open} />
  {:else if x.t === 'gk'}
    <GroupFold {x} />
  {:else if x.t === 'kids'}
    <Kids owner={x.owner} />
  {:else if x.t === 'gh' && x.z !== undefined}
    <div class="gh zgh"><span class="ell">{x.label}</span><span class="gn">{n0(x.z)}</span></div>
  {:else if x.t === 'gh'}
    <div class="gh" class:gp={x.n !== undefined} class:r23pin={x.pin} data-cx={x.pid ? `p:${x.pid}` : undefined}>{#if x.pid || x.n !== undefined}<ProjectIcon project={x.pid ? app.project(x.pid) : undefined} size={18} />{/if}<span class="ell bidi">{x.label}</span>{#if x.pin}<Icon name="pin" size={13} />{/if}{#if x.n !== undefined}<span class="gn">{W.nThreads(x.n)}</span>{/if}</div>
  {:else}
    <!-- Round 28 (Sam's 116): nothing needs her, and the Inbox says nothing of it: the list starts with its threads. -->
  {/if}
{/snippet}
