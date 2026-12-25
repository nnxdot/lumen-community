<script lang="ts">
  import { lookCommands } from '../theme/commands';
  import { pairStart } from '../devices/remote';
  // The command menu (Ctrl K, or Command K on a Mac): Bits UI's dialog and command list, drawn as the Inbox
  // menu. Arrow keys and the pointer share one highlighted row; Enter runs it; Esc closes it. It opens at once.
  // Round 9 (polish10-computer p5, audit SHELL-03): searching, the threads come first, each with the line where the
  // words were said, marked, and who said it; then the commands that match. The list ends on a whole row, and a foot
  // names its keys and the filters (`agent:`, `project:`, `on:`, `is:`, `has:`, newthread/filters.ts); a filter typed
  // shows as a chip that removes it, and while its value is typed the values it takes are offered. On a phone and a
  // Fold search is a page of its own (newthread/SearchPage.svelte, polish10-phone p3).
  import { Command, Dialog, computeCommandScore } from 'bits-ui';
  import { inUsage } from '../usage';
  import { useApp } from '../state/context';
  import { menuTyped } from '../state/menuTyped.svelte';
  import Icon from '../ui/Icon.svelte';
  import Kbd from '../ui/Kbd.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import { KEY_ICON, W } from '../words';
  import { WW } from '../words-work';
  import { withMod } from '../platform';
  // Round 14, lane desk (R14-DESK.md, Sam's 15): the quiet menu.
  import { W14C } from '../newthread/words-r14';
  import { exportThread, fork, openHit, search, togglePin } from '../state/work.svelte';
  import type { SearchHit } from '../protocol/types';
  import { promptTarget } from './compose/capture';
  import PromptsDialog from './PromptsDialog.svelte';
  import HitRow from '../newthread/HitRow.svelte';
  import SearchPage from '../newthread/SearchPage.svelte';
  import { found as findThreads } from '../newthread/found';
  import { KEYS, parse, takeTags, taking } from '../newthread/filters';
  import { hintsFor } from '../newthread/world';
  import { WN } from '../words-newthread';
  import '../newthread/newthread.css';
  import { openMemory } from '../state/memory.svelte';
  import { WM } from '../words-memory';
  import { openUsage } from '../state/usage.svelte';
  import { SPENDING, THREAD_USAGE } from './spend/store.svelte';
  import { WUV } from '../words-usage-view';
  import { filesCommands } from './files/commands';

  const app = useApp();
  /** tone (POLISH.md 21): what each key does; since round 14 (Sam's 15) every icon is drawn in one quiet colour. */
  type Cmd = { group: string; label: string; icon: string; key?: string; tone?: 'ok' | 'no' | 'wait'; run: () => unknown };
  const commands: Cmd[] = $derived.by(() => {
    const c: Cmd[] = [];
    const id = app.sel;
    const s = id ? app.shells.get(id) : undefined;
    const kind = app.decisionKind();
    const pd = app.pendingOf();
    const answered = id ? app.answers.has(id) : false;
    if (s && !answered) {
      if (kind === 'request' && pd) c.push({ group: W.thisItem, label: W.allowKey('once'), icon: 'shield-check', key: 'Ctrl+Shift+A', tone: 'ok', run: () => app.allow('once') }, { group: W.thisItem, label: W.deny, icon: 'ban', key: 'Ctrl+Shift+D', tone: 'no', run: () => app.deny() });
      if (kind === 'question' && pd?.type === 'question') pd.choices.forEach((ch, n) => c.push({ group: W.thisItem, label: W.answerWith(ch.title), icon: 'message-square', key: n < 9 ? 'Ctrl+Shift+' + (n + 1) : undefined, run: () => app.answer(ch.id) }));
      if (kind === 'failure') c.push({ group: W.thisItem, label: W.retry, icon: 'refresh-cw', key: 'Ctrl+Shift+Y', run: () => app.retry() });
    }
    if (s && id) {
      // Round 10, the join: on a computer the chosen row's thread is already the view, unless it shows a review.
      // Round 20 (readyview): a ready thread opened to its conversation offers its review instead.
      const ready = app.readyOpens(id);
      const shown = app.layout === 'computer' && (app.view === 'thread' || !ready || ready === 'thread');
      if (!shown) c.push({ group: W.thisItem, label: W.openThread, icon: 'message-square-text', key: withMod(app.os, 'O'), run: () => app.openThread(id) });
      else if (app.layout === 'computer' && ready && !answered) c.push({ group: W.thisItem, label: W.reviewChanges, icon: KEY_ICON.review, run: () => app.toItem(id) });
      if (!s.done) c.push({ group: W.thisItem, label: W.markDone, icon: 'circle-check', key: 'Ctrl+Shift+E', tone: 'ok', run: () => app.markDone(id) });
      c.push({ group: W.thisItem, label: W.snooze, icon: 'clock', tone: 'wait', run: () => app.snooze(id) });
      if (s.run === 'working' || s.run === 'waiting') c.push({ group: W.thisItem, label: W.stopAgent(app.agentName(s.agentId)), icon: 'square', tone: 'no', run: () => app.stop(id) });
      if (app.has('pin')) c.push({ group: W.thisItem, label: s.pinned ? WW.unpin : WW.pin, icon: 'pin', run: () => togglePin(app, id) });
      if (app.has('forks')) c.push({ group: W.thisItem, label: WW.forkThread, icon: 'git-branch', run: () => fork(app, id) });
      if (app.has('export')) c.push({ group: W.thisItem, label: WW.exportMd, icon: 'file', run: () => exportThread(app, id, 'save') }, { group: W.thisItem, label: WW.copyMd, icon: 'copy', run: () => exportThread(app, id, 'copy') });
      c.push(...filesCommands(app, id, W.thisItem));
    }
    c.push(
      { group: W.goTo, label: W.newThread, icon: 'square-pen', key: withMod(app.os, 'N'), run: () => app.startNew() },
      { group: W.goTo, label: W.inbox, icon: 'inbox', run: () => app.setNav('inbox') },
      { group: W.goTo, label: W.review, icon: 'git-pull-request', run: () => app.setNav('review') },
      { group: W.goTo, label: W.changed, icon: 'list-filter', run: () => { app.setNav('inbox'); app.setTab('changed'); } },
      { group: W.goTo, label: W.done, icon: 'circle-check', run: () => { app.setNav('inbox'); app.setTab('done'); } },
    );
    if (app.has('prompts')) c.push({ group: W.goTo, label: WW.managePrompts, icon: 'message-square-text', run: () => (managing = true) });
    c.push({ group: W.goTo, label: W.settings, icon: 'settings', run: () => app.openSettings() });
    // THEMES.md: Dark look / Light look, and Back to Next's look under another theme.
    c.push(...lookCommands(app));
    c.push({ group: W.goTo, label: "What's New", icon: 'info', run: () => void import('./settings/start-r9.svelte').then((m) => m.openWhatsNew(app)) });
    if (app.usage.some(u => inUsage(u,app.agent(u.agentId)))) c.push({ group: W.goTo, label: WUV.command, icon: 'sliders-horizontal', run: () => openUsage(app) });
    if (app.has('spend')) c.push({ group: W.goTo, label: SPENDING, icon: 'chart-no-axes-column', run: () => app.setNav('spend') });
    if (app.has('spend') && id) c.push({ group: W.goTo, label: THREAD_USAGE, icon: 'sliders-horizontal', run: () => (app.spend.usageOf = id) });
    // A project's memory (MEMORY.md): the selected thread's project, or the only one; else the list to pick from.
    if (app.has('memory') && app.projects.length) {
      const pid = (id ? app.shells.get(id)?.projectId : undefined) ?? (app.projects.length === 1 ? app.projects[0].id : undefined);
      c.push({ group: W.goTo, label: WM.menuItem, icon: 'files', run: () => (pid ? openMemory(app, pid) : app.openSettings('projects')) });
    }
    if (!app.client) c.push({ group: W.goTo, label: W.addProject, icon: 'folder-plus', run: () => app.openSettings('projects') });
    if (app.remote && app.layout === 'computer') c.push({ group: W.goTo, label: W.devices, icon: 'smartphone', run: () => app.showDevices() }, { group: W.goTo, label: W.pairPhone, icon: 'smartphone', run: () => { app.showDevices(); if (!app.remote?.pairing) void pairStart(app); } });
    for (const p of app.projects) c.push({ group: W.projects, label: p.name, icon: 'folder', run: () => app.setFilter({ projectId: p.id }) });
    // Threads by name: every thread is searchable, the first 400 by recency are listed.
    // With the engine's search (PROTOCOL-2.md) the newest 60 are listed and the engine finds the rest, so typing stays
    // quick with a thousand threads.
    for (const tid of app.all.slice(0, app.has('search') ? 60 : 400)) {
      const t = app.shells.get(tid);
      if (t) c.push({ group: W.threads, label: t.title || W.untitled, icon: 'message-square-text', run: () => app.select(tid, 'thread') });
    }
    return c;
  });
  const groups = $derived([...new Set(commands.map((x) => x.group))]);
  // The item the first group acts on (21): its project's icon and its title. Round 14 (Sam's 15): a plain heading, no
  // state label (the keys under it say what can be done).
  const item = $derived.by(() => {
    const s = app.sel ? app.shells.get(app.sel) : undefined;
    if (!s) return null;
    return { s, project: app.project(s.projectId) };
  });
  let value = $state('');
  let managing = $state(false);
  // Search across threads (PROTOCOL-2.md): what the engine finds for the words typed, the newest question only,
  // a little after the typing stops so a keystroke never waits on it.
  let query = $state('');
  let hits = $state.raw<SearchHit[]>([]);
  // The menu stays mounted once loaded (a dialog chosen from it outlives it): each opening after the first starts with
  // an empty search. The first opening keeps what was typed while the menu was loading.
  let wasOpen = app.menu;
  $effect(() => {
    const open = app.menu;
    if (open && !wasOpen) {
      query = '';
      value = '';
      tags = [];
    }
    wasOpen = open;
  });
  // What was typed before the search box had focus (keys.ts), after the reset above; then the box takes focus, so the
  // Enter that follows runs the lit row.
  let box = $state<HTMLInputElement | null>(null);
  let early = false;
  $effect(() => {
    const b = box;
    if (!app.menu) return void (early = false);
    if (menuTyped.text) {
      query += menuTyped.text;
      menuTyped.text = '';
      early = true;
    }
    if (early && b) {
      early = false;
      if (document.activeElement !== b) b.focus();
    }
  });
  // What was typed, taken apart into its filters and its words (newthread/filters.ts); the engine searches the words.
  // A filter finished leaves the words and becomes a chip (`tags`); the search is the chips and the words together.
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
  // The threads found: one row each, what the engine found first, then titles that hold every word.
  const threads = $derived(query.trim() || tags.length ? findThreads(app, q, hits) : []);
  const typedWords = $derived(words.toLowerCase().split(/\s+/).filter(Boolean));
  function setQuery(v: string) {
    query = v.slice(tags.join(' ').length).replace(/^\s+/, '');
    box?.focus();
  }
  function untag(i: number) {
    tags = tags.filter((_, j) => j !== i);
    box?.focus();
  }
  // Backspace in an empty field takes the last chip back into the words.
  function onBox(e: KeyboardEvent) {
    if (e.key === 'Backspace' && !query && tags.length && box?.selectionStart === 0) {
      e.preventDefault();
      query = tags.at(-1)!;
      tags = tags.slice(0, -1);
    }
  }
  function run(x: Cmd) {
    app.menu = false;
    void x.run();
  }
  const valueOf = (x: Cmd, i: number) => `${i}:${x.group}:${x.label}`;
  const hitValue = (id: string) => `t:${id}`;
  function openFound(id: string, h?: SearchHit) {
    app.menu = false;
    if (h?.entryId) openHit(app, h);
    else app.select(id, 'thread');
  }
  // What the words typed match, filtered here rather than by Bits UI (round 7): its list is remade whole (every row and
  // group) when the search first fills and again when it empties, which with every lane's commands and 60 threads was
  // a task of 80 to 120 ms on the first key. Its own scorer and its own order: rows with no match leave, each group's
  // rows by their match, the groups by their best one, ties as listed; what the engine found sits among them by its
  // best match too.
  type Row = { x: Cmd; i: number; score: number };
  const shown = $derived.by(() => {
    const byGroup = new Map<string, Row[]>(groups.map((g) => [g, []]));
    // Searching, the threads are their own group at the top; a filter leaves the commands out.
    if (filtered) return [];
    const searching = !!query.trim();
    commands.forEach((x, i) => {
      if (searching && x.group === W.threads) return;
      const score = query ? computeCommandScore(valueOf(x, i), query, [x.label, x.group]) : 1;
      if (score > 0) byGroup.get(x.group)!.push({ x, i, score });
    });
    const list: { g: string; rows: Row[]; best: number }[] = [];
    for (const [g, rows] of byGroup) {
      if (!rows.length) continue;
      if (query) rows.sort((a, b) => b.score - a.score);
      list.push({ g, rows, best: rows[0].score });
    }
    if (query) list.sort((a, b) => b.best - a.best);
    // Searching, the commands that match are one group under the threads (p5), best first.
    if (query.trim() && list.length) {
      const rows = list.flatMap((x) => x.rows).sort((a, b) => b.score - a.score);
      return [{ g: WW.commands, rows, best: rows[0].score }];
    }
    return list;
  });
  // The list ends on a whole row (p5): as tall as its rows that fit under 360 px, measured when what it lists changes.
  let viewport = $state<HTMLElement | null>(null);
  let fitTo = $state<number | null>(null);
  $effect(() => {
    void shown;
    void threads;
    const v = viewport;
    if (!v || !app.menu) return;
    const cap = 360;
    const top = v.getBoundingClientRect().top - v.scrollTop;
    let last = 0;
    for (const r of v.querySelectorAll<HTMLElement>('[data-command-item], .mg')) {
      const b = r.getBoundingClientRect().bottom - top;
      if (b > cap) break;
      last = b;
    }
    const full = v.scrollHeight;
    fitTo = full <= cap ? null : Math.ceil(last + 4);
    requestAnimationFrame(feel);
  });
  // Round 14 (Sam's 15): while more lies below, the list fades at its foot; read on a scroll and when what it lists
  // changes, never on a timer.
  let more = $state(false);
  function feel() {
    const v = viewport;
    more = !!v && v.scrollHeight - v.scrollTop - v.clientHeight > 2;
  }
</script>

{#if managing}<PromptsDialog onInsert={promptTarget(app)} onDone={() => (managing = false)} />{/if}
{#if app.layout !== 'computer'}
  <SearchPage />
{:else}
<Dialog.Root open={app.menu} onOpenChange={(o) => (app.menu = o)}>
  <!-- Its content leaves the moment it closes (as when the menu was not kept mounted), so the next key reaches the app. -->
  {#if app.menu}
  <Dialog.Portal>
    <Dialog.Overlay class="scrim" />
    <Dialog.Content class="menu" aria-label={W.cmdLabel} aria-describedby={undefined}>
      <Dialog.Title class="sr">{W.cmdLabel}</Dialog.Title>
      <Command.Root label={W.cmdLabel} bind:value loop shouldFilter={false}>
        <div class="mq">
          <Icon name="search" />
          {#each tags as t, i (t + i)}
            {@const f = parse(t).filters[0]}
            {#if f}<button class="nfc k" aria-label={WN.removeFilter(t)} onclick={() => untag(i)}>{#if f.key === 'tag'}#{f.value}{:else}<b>{f.key}:</b>{f.key === 'is' && WN.stateWord[f.value] ? WN.stateWord[f.value] : f.value}{/if}<Icon name="x" size={11} /></button>{/if}
          {/each}
          <Command.Input onkeydown={onBox} bind:ref={box} placeholder={tags.length ? WN.searchThreads : W.cmdPlaceholder} aria-label={tags.length ? WN.searchThreads : W.cmdPlaceholder} autocomplete="off" spellcheck={false} bind:value={query} />
          <!-- Its key: Esc closes it (round 14, Sam's 15: Ctrl K and Ctrl T are how she got here; the search key's tip and
               Settings' Keys still name them). -->
          <span class="mkeys"><Kbd k="Esc" /></span>
        </div>
        {#if hint}
          <div class="nhint" role="group" aria-label={WN.keyHint[hint.key]}>
            <span class="nhk">{WN.keyHint[hint.key]}</span>
            {#each hint.values as v (v)}<button class="nhv k" onpointerdown={(e) => e.preventDefault()} onclick={() => setQuery(taking(q, hint.key, v))}>{v}</button>{/each}
          </div>
        {/if}
        <Command.List class={more ? 'ml mfade' : 'ml'} bind:ref={viewport} style={fitTo ? `max-height:${fitTo}px` : undefined} onscroll={feel}>
          <Command.Viewport>
            <Command.Empty class="mnone">{filtered ? WN.nothingFiltered : W.nothingMatches}</Command.Empty>
            {#if threads.length}
              <Command.Group value="found">
                <Command.GroupHeading class="mg nfg"><span>{WN.threadsSayIt}</span><span class="sp"></span><span class="num">{threads.length}</span></Command.GroupHeading>
                <Command.GroupItems>
                  {#each threads as r (r.id)}
                    <Command.Item class="mi hit hit2" value={hitValue(r.id)} keywords={[query]} onSelect={() => openFound(r.id, r.hit)}>
                      <HitRow id={r.id} hit={r.hit} words={typedWords} />
                    </Command.Item>
                  {/each}
                </Command.GroupItems>
              </Command.Group>
            {/if}
            {#each shown as sg (sg.g)}
              {@const g = sg.g}
              <Command.Group value={g}>
                {#if g === W.thisItem && item}
                  <Command.GroupHeading class="mg mgi"><ProjectIcon project={item.project} size={16} /><span class="ell bidi" class:unt={!item.s.title}>{item.s.title ? W14C.inThread(item.s.title) : W.untitled}</span></Command.GroupHeading>
                {:else}
                  <Command.GroupHeading class="mg">{g}</Command.GroupHeading>
                {/if}
                <Command.GroupItems>
                  {#each sg.rows as r (valueOf(r.x, r.i))}
                    {@const x = r.x}
                    <Command.Item class="mi cmd-action" title={x.label} value={valueOf(x, r.i)} keywords={[x.label, x.group]} onSelect={() => run(x)}>
                      <Icon name={x.icon} size={15} /><span class="ell bidi">{x.label}</span><span class="sp"></span>{#if x.key}<Kbd k={x.key} />{/if}
                    </Command.Item>
                  {/each}
                </Command.GroupItems>
              </Command.Group>
            {/each}
          </Command.Viewport>
        </Command.List>
        <!-- Its keys, and the filters a search takes (p5, SHELL-03). -->
        <div class="mfoot" role="note">
          <span class="mfk"><Kbd k="↑" /><Kbd k="↓" />{WN.move}</span>
          <span class="mfk"><Kbd k="Enter" />{WN.open}</span>
          <span class="mfk"><Kbd k="Esc" />{WN.close}</span>
          <span class="sp"></span>
          {#if app.has('search')}
            <span class="mff" role="group" aria-label={WN.filtersLabel}>
              {#each KEYS as k (k)}<button class="nfk k" aria-label={WN.addFilter(k)} data-tip={WN.keyHint[k]} onpointerdown={(e) => e.preventDefault()} onclick={() => setQuery(taking(q, k))}>{k}:</button>{/each}
            </span>
          {/if}
        </div>
      </Command.Root>
    </Dialog.Content>
  </Dialog.Portal>
  {/if}
</Dialog.Root>
{/if}
