<script lang="ts">
  // The phone's list page (the large title, the tabs, the rows, the tab bar) and the Fold's left page (its title,
  // the tabs, the rows). Windowed: only rows near the screen exist in the page.
  // Round 26 (lane inbox, Sam's 31; drawing r26-notes/2-inbox.html, B): the Inbox has no tab row. It is one scroll in
  // the order she acts on it: Needs you, Working, Changed, then Done folded at the end (inbox/groups.ts), as on a
  // computer. Under the title, the project filter as a named chip (it opens the filter sheet), and a chosen computer
  // or tag as a chip that clears it; the filter key shows a dot while any filter is set.
  import { onMount, untrack } from 'svelte';
  import { loadMotion, motion } from '../state/motion.svelte';
  import { useApp } from '../state/context';
  import Mark from '../ui/Mark.svelte';
  import Icon from '../ui/Icon.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import VList, { type VListApi } from '../ui/VList.svelte';
  import DraftRows from '../newthread/DraftRows.svelte';
  import PRow from './PRow.svelte';
  import TabBar from './TabBar.svelte';
  import StateChips from '../screens/StateChips.svelte';
  import { ZeroDay } from '../state/lazy.svelte';
  import { FirstSteps, FirstAgents } from '../state/lazy.svelte';
  import { PMachines } from './lazy-phone.svelte';
  import { W, n0 } from '../words';
  import { doneToday, today, watchDay } from '../state/day.svelte';
  import FoldHead from '../screens/FoldHead.svelte';
  import { picked } from '../state/pick.svelte';
  import OfflineLine from '../offline/OfflineLine.svelte';
  import { WPK } from '../places/words-pick';
  import { DONE_FOLD } from '../inbox/groups';
  import GroupHead from '../inbox/GroupHead.svelte';
  import { grouped, grouping, loadSide, listPlace, type ListItem } from '../inbox/grouping.svelte';
  import GroupFold from '../inbox/GroupFold.svelte';
  import Kids from '../inbox/Kids.svelte';
  // Round 28 (lane folders, Sam's 105): her folders' rows, their threads behind a thin line, and their dialogs.
  import FolderRow from '../folders/FolderRow.svelte';
  import { arriving as fdArriving, ask as fdAsk } from '../folders/store.svelte';
  import '../folders/folders.css';
  import { machineIcon } from '../inbox/computers';
  import { chosenProjects } from '../state/projects-filter';
  import { WPL } from '../places/words-places';
  import { WR26 } from '../words-r26-inbox';
  import '../inbox/groups.css';
  import '../inbox/grouping.css';
  import { listDensity } from '../inbox/density.svelte';

  let { fold = false }: { fold?: boolean } = $props();
  const app = useApp();
  // The Machines page loads when it is first shown (lane fix: the phone's cap).
  $effect(() => {
    if (app.nav === 'machines') void PMachines.get();
  });

  // Round 9: `fold` is a heading that folds (a project's folder, the Archived group).
  // Round 27 (Sam's 74): the Inbox and Threads as she groups them (inbox/grouping.svelte.ts), as on a computer.
  type Item = ListItem;
  const fp = $derived(app.filter && 'projectId' in app.filter ? app.project(app.filter.projectId) : undefined);
  const fm = $derived(app.filter && 'machineId' in app.filter ? app.machine(app.filter.machineId) : undefined);
  const ft = $derived(app.filter && 'tag' in app.filter ? '#' + app.filter.tag : undefined);
  const title = $derived(app.nav === 'review' ? W.review : app.nav === 'machines' ? W.more : app.inboxScope === 'Inbox' ? W.inbox : app.inboxScope);
  // Round 26: a project, a computer or a tag chosen filters the Inbox here too, as on a computer.
  const pass = (ids: string[]) => (app.filter ? ids.filter((id) => app.passes(id)) : ids);
  const need = $derived(pass(app.need));
  const changed = $derived(pass(app.changed));
  const doneOpen = $derived(app.flipped.has(DONE_FOLD));
  const items: Item[] = $derived.by(() => {
    if (app.nav === 'machines') return [];
    if (app.inboxSubset) return app.inboxSubset.map(id => ({ t: 'row', id }) as Item);
    if (app.nav === 'inbox' && app.inboxScope === 'All') return grouped(app).threads;
    if (app.nav === 'review') return pass(app.reviewIds).map((id) => ({ t: 'row', id }) as Item);
    // Round 26 (Sam's 31): one list grouped by state; with nothing to act on, the day's done rows stay under the
    // quiet line while Done is folded (round 9).
    const g: Item[] = [...grouped(app).inbox];
    if (todayIds.length) g.splice(1, 0, { t: 'gh', id: 'gh-today', label: W.doneToday, z: todayIds.length }, ...todayIds.map((id) => ({ t: 'row', id }) as Item));
    return g;
  });
  // The Fold's chosen thread's own helpers, under its row, once a thread has been opened.
  $effect(() => {
    const p = listPlace(app);
    if (fold && p && grouping[p].helpers && app.sel && app.has('side-chats')) loadSide();
  });
  const zero = $derived(app.nav === 'inbox' && app.inboxScope === 'Inbox' && !need.length && !changed.length);
  // The first open: what to do first, above whatever the list has; on a phone the agents found and the Demo agent too
  // (a Fold shows those on its right page).
  const first = $derived(app.firstRun && app.nav === 'inbox' && app.inboxScope === 'Inbox');
  $effect(() => {
    if (!first) return;
    void FirstSteps.get();
    if (!fold) void FirstAgents.get();
  });
  // Round 9: what was done today is the day's own list, so its figure and its rows are one count (state/day.svelte.ts).
  watchDay(app, () => zero);
  const todayIds = $derived(zero && !doneOpen && today.t?.doneIds ? doneToday(app).filter((id) => app.passes(id)) : []);
  const fold9 = (key: string) => (app.flipped.has(key) ? app.flipped.delete(key) : app.flipped.add(key));
  // Round 26: the Inbox's row under the title, in place of its tabs: the project chip and a chosen filter's chip.
  const tabs = $derived(app.nav === 'inbox' && app.inboxScope !== 'All');
  const fpk = $derived(chosenProjects(app.filter).map((id) => app.project(id)).filter((p) => p !== undefined));
  const other = $derived(fm?.name ?? ft);
  // 39: the Threads list's state chips, in the tab pills' row, when no project or machine filter is on.
  const chips = $derived(app.nav === 'inbox' && app.inboxScope === 'All' && !app.filter && app.all.length > 0);
  $effect(() => {
    // Round 9 (drawing p5): on a Fold the day is on the right page (ZeroPage); its left page is the list from the top.
    if (zero && app.status === 'open' && !fold) void ZeroDay.get();
  });
  let zeroArrive = $state(false);
  let zeroWas: boolean | null = null;
  let zeroKey = '';
  $effect(() => {
    const e = zero;
    const k = `${app.nav}:${app.tab}`;
    if (e && zeroWas === false && k === zeroKey && performance.now() - app.lastKey > 600) zeroArrive = true;
    else if (!e) zeroArrive = false;
    // Round 9 (p5): on a Fold the day is on the right page; a selection the last item left behind lets go.
    if (fold && e && zeroWas === false && k === zeroKey && app.sel) untrack(() => app.select(null));
    zeroWas = e;
    zeroKey = k;
  });
  const empty = $derived(app.nav === 'inbox' ? W.emptyThreadsFiltered : W.emptyReview);

  let scroller: HTMLDivElement | undefined = $state();
  let api: VListApi | undefined = $state();
  // Round 23 (Sam's 9): a compact row is one line.
  const estimate = (x: Item) => (x.t === 'fd' ? (listDensity.v === 'compact' ? 40 : 64) : x.t === 'row' ? (listDensity.v === 'compact' ? 46 : 80) : x.t === 'kids' ? 34 : x.t === 'grp' && x.g === 'changed' ? 10 : x.t === 'fold' || x.t === 'gk' || (x.t === 'grp' && x.g === 'done') ? 44 : x.t === 'gh' || x.t === 'grp' ? 35 : 40);

  // On a Fold the tapped row is selected in place, and a selection made elsewhere scrolls into view.
  // Round 29 (Sam's 139: "while scrolling through done inbox threads on fold, it jumps back to the top of the inbox"):
  // only when the selection (or the place) changes. This ran on every change of the rows too, and a working thread
  // changes them every few seconds, so the view went back to the selected row, at the top, while she read Done.
  let shownSel = '';
  $effect(() => {
    const sel = app.sel;
    const k = `${app.nav}\u0000${sel}`;
    if (!fold || !sel) return void (shownSel = '');
    if (k === shownSel) return;
    const i = items.findIndex((x) => x.t === 'row' && x.id === sel);
    if (i < 0) return;
    shownSel = k;
    queueMicrotask(() => api?.reveal(i));
  });

  // 74: a row that arrives while the list is on screen fades and rises in and the rows below make room
  // (motion/arrivals.svelte.ts). An answered row moves to Changed 160 ms after the list returns, in 260 ms. Nothing moves
  // for a tab change. 76: on a Fold, the selected card slides to a tapped row.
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
  const slide = () => fold && app.lastInput > app.lastKey && performance.now() - app.lastInput < 1000;
  // Round 27 (Sam's 96): a row held, then dragged into her own order (inbox/drag.ts), loaded once a list is drawn.
  let drag = $state.raw<typeof import('../inbox/drag') | null>(null);
  $effect(() => {
    if (!drag && listPlace(app) && app.nav !== 'machines' && app.status === 'open') void import('../inbox/drag').then((m) => (drag = m));
  });
  $effect(() => {
    const m = drag,
      sc = scroller;
    if (m && sc) return m.installDrag({ app, scroller: sc, items: () => items });
  });
  onMount(() => {
    // Back on the list with an answered row held in Needs you: it moves to Changed now, where the person sees it.
    let t: ReturnType<typeof setTimeout> | undefined;
    if (!fold && app.held && !app.pstack.length) {
      t = setTimeout(() => {
        arr?.hold(420);
        app.release();
      }, 160);
    }
    return () => {
      clearTimeout(t);
      arr?.stop();
    };
  });
  // On a Fold the held row is released when another row is tapped: it slides there too.
  let heldWas: string | null = null;
  $effect(() => {
    const h = app.held;
    if (fold && heldWas && !h) arr?.hold(420);
    heldWas = h;
  });
</script>

{#if fold}
  <!-- Round 14 (24): on a Fold the places' strip above names the place and holds Search; the list has no head. -->
  <h1 class="sr">{title}</h1>
{:else}
  <div class="pnav">
    <div class="rowx">
      <Mark size={24} />
      <span class="sr">{W.app}</span>
      <span class="sp"></span>
      {#if app.nav !== 'machines'}
        <span class="cap2">
          <button class="k" class:r26on={!!app.filter || (app.nav === 'inbox' && app.inboxScope !== 'Inbox')} aria-label={app.filter ? WR26.filterOn : W.filter} aria-expanded={app.sheet === 'filter'} onclick={() => app.openSheet('filter')}><Icon name="list-filter" size={19} /></button>
          <button class="k" aria-label={W.more} aria-expanded={app.sheet === 'more'} onclick={() => app.openSheet('more')}><Icon name="ellipsis" size={19} /></button>
        </span>
      {/if}
    </div>
    <h1 class="lt">{title}</h1>
    {#if tabs}{@render chipRow()}{/if}
    {#if chips}
      <div class="ptabs st lf" role="group" aria-label={title}>
        <button class="k" class:on={!app.threadState} aria-pressed={!app.threadState} onclick={() => (app.threadState = null)}>{W.all}{' '}<span class="c">{n0(app.liveCount)}</span></button>
        <StateChips />
      </div>
    {/if}
  </div>
{/if}
{#if fold && chips}
  <div class="ptabs st lf" role="group" aria-label={title}>
    <button class="k" class:on={!app.threadState} aria-pressed={!app.threadState} onclick={() => (app.threadState = null)}>{W.all}{' '}<span class="c">{n0(app.liveCount)}</span></button>
    <StateChips />
  </div>
{/if}
{#if fold && tabs}{@render chipRow()}{/if}
<div class={fold ? 'flist' : 'plist'} class:nt={!tabs && !chips} bind:this={scroller} role="presentation">
  <OfflineLine />
  <!-- Round 15 (8): Android's Stay connected, said once a session where Android holds it back. -->
  {#if app.client}{#await import('../push/StayLine.svelte') then M}<M.default />{/await}{/if}
  {#if app.filter && app.nav === 'inbox' && app.inboxScope === 'All'}
    {@const fl = fp?.name ?? (app.filter && 'projects' in app.filter ? WPK.several(app.filter.projects.length) : undefined) ?? fm?.name ?? ft ?? ''}<button class="fchip k" onclick={() => app.setFilter(null)} aria-label="{W.everything}: {fl}"><span class="ell bidi">{fl}</span><Icon name="x" size={13} /></button>
  {/if}
  <!-- Round 25 (lane draft): the drafts at the top of the Inbox (not Done) and Threads. -->
  {#if app.nav === 'inbox' && app.inboxScope === 'Inbox'}<DraftRows phone />{/if}
  <!-- Round 28 (lane review, Sam's 111): Review is the page about her repositories, its tabs and rows as a list. -->
  {#if app.nav === 'review' && app.has('review-board')}
    {#await import('../screens/review/ReviewPage.svelte') then M}<M.default touch />{/await}
  {:else if app.nav === 'machines'}
    {#if PMachines.c}<PMachines.c />{/if}
  {:else if first}
    {#if FirstSteps.c}<FirstSteps.c />{/if}
    {#if items.length && !zero}
      <div class:moving class:late={moving && !fold}><VList {items} key={(x) => x.id} {estimate} {scroller} {row} bind:api label={title} selected={fold && !app.newOpen ? app.sel : null} {slide} card={fold ? '.pr' : ''} /></div>
    {/if}
    {#if !fold && FirstAgents.c}<div class="firsta"><FirstAgents.c /></div>{/if}
  {:else if zero && !fold && ZeroDay.c && !app.filter && !doneOpen}
    {@const rest = items.filter((x) => x.t !== 'clear')}
    <!-- Round 9: the day on a phone, under it what was done today and the Done group, folded. -->
    <ZeroDay.c arrive={zeroArrive} />
    {#if rest.length}<VList items={rest} key={(x) => x.id} {estimate} {scroller} {row} bind:api label={title} />{/if}
  {:else if !items.length}
    <div class="empty">
      <b>{empty[0]}</b><span>{empty[1]}</span>
      {#if !app.guest && app.nav === 'inbox' && app.inboxScope === 'All'}<button class="btn out k" onclick={() => app.startNew()}>{fp ? W.newThreadIn(fp.name) : W.newThread}</button>{/if}
    </div>
  {:else}
    <div class:moving class:late={moving && !fold}><VList {items} key={(x) => x.id} {estimate} {scroller} {row} bind:api label={title} selected={fold && !app.newOpen ? app.sel : null} {slide} card={fold ? '.pr' : ''} /></div>
  {/if}
  {#if !fold}<div class="padl" class:pk9={picked.size > 0}></div>{/if}
</div>
<!-- Round 9 (SHELL-05): several picked on a phone: one bar of keys for all of them, above the tab bar. -->
{#if !fold && picked.size}{#await import('./PBulk.svelte') then M}<M.default />{/await}{/if}
{#if !fold}<TabBar />{/if}
{#if fdAsk.v}{#await import('../folders/FolderHost.svelte') then H}<H.default />{/await}{/if}

{#snippet row(x: Item)}
  {#if x.t === 'row' && 'f' in x}
    <div class="r28in" class:r28new={fdArriving(x.f)}><PRow id={x.id} selected={fold && !app.newOpen && app.sel === x.id} arrive={arriving.has(x.id)} /></div>
  {:else if x.t === 'row'}
    <PRow id={x.id} selected={fold && !app.newOpen && app.sel === x.id} arrive={arriving.has(x.id)} />
  {:else if x.t === 'fd'}
    <FolderRow {x} phone />
  {:else if x.t === 'fold'}
    <FoldHead label={x.label} n={x.n} open={x.open} pid={x.pid} phone onToggle={() => fold9(x.key)} />
  {:else if x.t === 'grp'}
    <GroupHead g={x.g} n={x.n} open={x.open} phone />
  {:else if x.t === 'gk'}
    <GroupFold {x} phone />
  {:else if x.t === 'kids'}
    <Kids owner={x.owner} phone />
  {:else if x.t === 'gh' && x.z !== undefined}
    <div class="gh zgh"><span class="ell">{x.label}</span><span class="gn">{n0(x.z)}</span></div>
  {:else if x.t === 'gh'}
    <div class="gh" class:gp={x.n !== undefined} class:r23pin={x.pin}>{#if x.pid || x.n !== undefined}<ProjectIcon project={x.pid ? app.project(x.pid) : undefined} size={18} />{/if}<span class="ell bidi">{x.label}</span>{#if x.pin}<Icon name="pin" size={14} />{/if}{#if x.n !== undefined}<span class="gn">{W.nThreads(x.n)}</span>{/if}</div>
  {:else}
    <!-- Round 28 (Sam's 116): nothing needs her, and the Inbox says nothing of it: the list starts with its threads. -->
  {/if}
{/snippet}

{#snippet chipRow()}
  <div class="r26prow" role="group" aria-label={WPL.filters}>
    <button class="r26chip k pick" aria-label="{WPL.projectsKey}: {fpk.length === 1 ? WPL.showingProject(fpk[0].name) : fpk.length ? WPK.showing(fpk.map((p) => p.name)) : WPL.allProjects}" aria-expanded={app.sheet === 'filter'} onclick={() => app.openSheet('filter')}>
      {#if fpk.length === 1}<ProjectIcon project={fpk[0]} size={18} /><span class="ell bidi">{fpk[0].name}</span>{:else if fpk.length}<span class="ell">{WPK.several(fpk.length)}</span>{:else}<span class="ell">{WPL.allProjects}</span>{/if}<Icon name="chevron-down" size={14} />
    </button>
    {#if other}<button class="r26chip k" onclick={() => app.setFilter(null, 'inbox')} aria-label={WR26.clearFilter(other)}>{#if fm}<Icon name={machineIcon(fm)} size={14} />{/if}<span class="ell bidi">{other}</span><Icon name="x" size={13} /></button>{/if}
  </div>
{/snippet}
