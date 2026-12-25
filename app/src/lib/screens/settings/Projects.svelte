<script lang="ts">
  import { tick } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { logo } from '../../fleet/os-logo';
  import { projectActivity, projectDevices, projectGroups, type ProjectSort } from './project-groups';
  import './icons-r5';
  import { DropdownMenu, Popover } from 'bits-ui';
  import SetAsk from './SetAsk.svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Menu from '../../ui/Menu.svelte';
  import ProjectIcon from '../../ui/ProjectIcon.svelte';
  import { knownShell } from '../../shell/index';
  import Prompt from '../Prompt.svelte';
  // GITHUB.md (SHELL-49): a project's GitHub repository, and its Repository place.
  import { openGit, repoOfProject } from '../git/links';
  import { WGP as WG } from '../git/words-git-project';
  import type { Machine, Project } from '../../protocol/types';
  import { W } from '../../words';
  import { WS } from '../../words-settings';
  import { W14P } from './words-r14-set';
  import { WR } from '../../words-settings-r5';
  import { shell } from '../../shell';
  import { openFolder as openInShell } from './shell-r5';
  import { mem, openMemory } from '../../state/memory.svelte';
  // PROJECTS.md: where new projects go, Add a project's sheet, a project's scripts and its Always Allowed list.
  import HomeRow from '../../projects/HomeRow.svelte';
  import { openProjects } from '../../projects/open.svelte';
  import { WPJH as WPJ } from '../../projects/words-home';
  // Round 16 (R16-PROJICON.md): a colour, picture, mark or look in the folder that did not go through, said in words.
  import ProjectAskNote from './ProjectAskNote.svelte';
  import { projectAsks, type Ask } from './project-ask.svelte';
  // Round 23 settings (lane rest): the drawing's words, and a project's activity (polish 19).
  import { WRS } from './words-r23s-rest';
  import { lastTwoWeeks, sparkPoints } from './projects-r23s';
  import './projects-r23s.css';
  // Round 26 (lane projects): a project moved to another computer, and its mark.
  import { WR26P } from '../../words-r26-projects';
  import '../../projects/projects-r26.css';

  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  /** Her home folder as ~, as the drawing writes a path (the whole path is its tooltip). */
  const home = (path: string) => path.replace(/^(\/Users\/[^/]+|\/home\/[^/]+|[A-Za-z]:\\Users\\[^\\]+)(?=[\\/]|$)/, '~');
  /** The engine's colours for a project's square (lumen-engine's COLORS). */
  const COLOURS = ['#2f9e8f', '#c2410c', '#7c3aed', '#2563eb', '#b45309', '#be185d', '#4d7c0f', '#0e7490'];
  let query = $state('');
  let filter = $state<string | null>(null);
  let sort = $state<ProjectSort>('custom');
  const sorts = Object.keys(WRS.sorts) as ProjectSort[];
  let reordering = $state(false);
  let expanded = $state<string | null>(null);
  const folded = new SvelteSet<string>();
  const devices = $derived(projectDevices(app.machines, app.projects));
  const selected = $derived(devices.find(d => d.id === filter));
  const stats = $derived(projectActivity(app.all, app.shells));
  const groups = $derived(projectGroups(app.projects, query, sort, stats));
  const visible = $derived(devices.filter(d => (!selected || d.id === selected.id) && groups.has(d.id)));
  const canOrder = $derived(sort === 'custom' && !query.trim());
  const local = $derived(app.machines.find(m => m.self));
  function deviceName(m?: Machine) {
    return (m?.self && !app.client && app.settings?.machineName) || m?.name || WRS.unknownDevice;
  }
  function choose(id: string | null) {
    filter = id;
    folded.clear();
    reordering = false;
    expanded = null;
  }
  function reorder() {
    choose(filter);
    sort = 'custom';
    query = '';
    reordering = true;
  }
  const memories = $derived(app.has('memory') ? mem(app).memories : null);
  // Only the expanded project's details show its memory.
  $effect(() => {
    const id = expanded;
    if (!id || !memories || memories.has(id) || !app.machine(app.project(id)?.machineId)?.online) return;
    void app.engine.call('memory.get', { projectId: id }).then(r => mem(app).memories.set(id, r.memory), () => {});
  });
  const canOpen = $derived(shell.on && !app.client);
  let renaming = $state<Project | null>(null);
  let removing = $state<Project | null>(null);
  let removeOpen = $state(false);
  let asking = $state(false);
  let colourFor = $state<string | null>(null);
  /** What a screen reader is told after a move. */
  let said = $state('');

  // Only reorder a complete device group. Never write the order of hidden search results or other computers.
  let pending = $state.raw<string[] | null>(null);
  let saving = $state(false);
  // The update reply can beat the project events. Keep the optimistic order until the device catches up.
  $effect(() => {
    const order = pending;
    if (!order) return;
    if (order.every((id, i) => app.project(id)?.order === i)) pending = null;
  });
  $effect(() => {
    if (!pending || saving) return;
    const timeout = setTimeout(() => pending = null, 5000);
    return () => clearTimeout(timeout);
  });
  function rowsFor(id: string) {
    const rows = groups.get(id) ?? [];
    if (!pending || !canOrder || !rows.some(p => p.id === pending?.[0])) return rows;
    const at = new Map(pending.map((pid, i) => [pid, i]));
    return [...rows].sort((a, b) => (at.get(a.id) ?? Infinity) - (at.get(b.id) ?? Infinity));
  }
  async function place(rows: Project[], from: number, to: number) {
    if (!canOrder || saving || pending || from === to || to < 0 || to >= rows.length) return;
    const order = rows.map(p => p.id);
    const [id] = order.splice(from, 1);
    order.splice(to, 0, id);
    saving = true;
    pending = order;
    try {
      for (const [k, pid] of order.entries()) {
        if (app.project(pid)?.order !== k) await app.engine.projectUpdate({ id: pid, order: k });
      }
      said = WR.moved(rows[from].name, to + 1, rows.length);
    } catch (e) {
      pending = null;
      app.fail(e);
    } finally {
      saving = false;
    }
  }
  async function onGripKey(e: KeyboardEvent, rows: Project[], i: number) {
    const to = { ArrowUp: i - 1, ArrowDown: i + 1, Home: 0, End: rows.length - 1 }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    const grip = e.currentTarget as HTMLElement;
    void place(rows, i, to);
    // Moving an existing DOM node can cause the browser to drop keyboard focus.
    await tick();
    if (grip.isConnected) grip.focus();
  }
  type Drag = { id: string; device: string; from: number; to: number; y0: number; dy: number; tops: number[]; hs: number[]; gap: number };
  let drag = $state<Drag | null>(null);
  function onGripDown(e: PointerEvent, p: Project, i: number) {
    if (e.button !== 0 || saving || pending || drag) return;
    const grip = e.currentTarget as HTMLElement;
    const cards = grip.closest('.pcards')!.querySelectorAll<HTMLElement>(':scope > .pcard');
    const rs = [...cards].map(c => c.getBoundingClientRect());
    grip.setPointerCapture(e.pointerId);
    e.preventDefault();
    drag = { id: p.id, device: p.machineId, from: i, to: i, y0: e.clientY, dy: 0, tops: rs.map(r => r.top), hs: rs.map(r => r.height), gap: rs.length > 1 ? rs[1].top - rs[0].bottom : 0 };
  }
  function onGripMove(e: PointerEvent) {
    if (!drag) return;
    const dy = e.clientY - drag.y0;
    const mid = drag.tops[drag.from] + drag.hs[drag.from] / 2 + dy;
    let to = 0;
    for (let k = 0; k < drag.tops.length; k++) if (k !== drag.from && mid > drag.tops[k] + drag.hs[k] / 2) to++;
    drag = { ...drag, dy, to };
  }
  function onGripUp(rows: Project[]) {
    const d = drag;
    drag = null;
    if (!d || d.to === d.from) return;
    if (rows[d.from]?.id === d.id && rows.length === d.tops.length) void place(rows, d.from, d.to);
  }
  /** Where a card stands while one is dragged: the dragged one under the pointer, those it passed one place over. */
  function shift(i: number): string | undefined {
    if (!drag) return undefined;
    if (i === drag.from) return `translateY(${drag.dy}px)`;
    const step = drag.hs[drag.from] + drag.gap;
    if (drag.from < drag.to && i > drag.from && i <= drag.to) return `translateY(${-step}px)`;
    if (drag.from > drag.to && i >= drag.to && i < drag.from) return `translateY(${step}px)`;
    return undefined;
  }

  // Round 16 (R16-PROJICON.md): each call for a project's look goes through its asks, so one that is refused, finds no
  // connection or gets no answer is said on the card and in the popover with Try again, never silently. The popover
  // stays open while a colour, the mark or a look in the folder waits, and closes at the engine's yes.
  const asks = projectAsks(app);
  async function askLook(p: Project, a: Ask, keepOpen: boolean) {
    const ok = await asks.ask(p.id, a);
    // A refused picture says why, in the engine's words, as a toast too (as before): too big, not a picture, outside
    // the folder.
    const s = asks.now.get(p.id);
    if (!ok && a.kind === 'picture' && s?.refused) app.warn(WS.iconRefused(s.refused));
    if (ok && keepOpen && colourFor === p.id) colourFor = null;
    return ok;
  }
  function setColour(p: Project, color: string) {
    return askLook(p, { kind: 'colour', method: 'project.update', params: { id: p.id, color } }, true);
  }
  async function tryAgain(p: Project) {
    const s = asks.now.get(p.id);
    if (!s) return;
    const ok = await asks.again(p.id);
    const now = asks.now.get(p.id);
    if (!ok && s.kind === 'picture' && now?.refused) app.warn(WS.iconRefused(now.refused));
    if (ok && colourFor === p.id) colourFor = null;
  }
  // ICONS.md: a picture picked (by its path: the system's picker in the app, a path typed elsewhere), the letter, or
  // the folder looked in again.
  let pickingFor = $state<Project | null>(null);
  async function setIcon(p: Project, how: { path?: string; letter?: boolean }) {
    // A picture closes the popover (a picker or a typed path is on top); the mark and a look stay until answered.
    if (how.path) colourFor = null;
    await askLook(p, { kind: how.path ? 'picture' : how.letter ? 'mark' : 'look', method: 'project.iconSet', params: { id: p.id, ...how } }, !how.path);
  }
  async function pickIcon(p: Project) {
    const sh = knownShell;
    if (sh?.byPath && !app.client && app.machine(p.machineId)?.self) {
      colourFor = null;
      const [path] = await sh.pickFiles().catch(() => [] as string[]);
      if (path) await setIcon(p, { path });
      return;
    }
    colourFor = null;
    pickingFor = p;
  }
  const askOf = (p: Project) => asks.now.get(p.id);
  const iconLine = (p: Project) => (p.icon ? (p.icon.from === 'found' ? WS.iconFound(p.icon.name) : WS.iconPicked(p.icon.name)) : p.iconLetter ? W14P.iconMark : W14P.iconNone);
  async function add() {
    if (app.has('project-new')) {
      return openProjects({ kind: 'new', machineId: selected?.machine?.id });
    }
    if (!shell.on) return void (asking = true);
    try {
      const folder = await shell.pickFolder(W.addProjectTitle);
      if (folder) await app.addProject(folder);
    } catch (e) {
      app.fail(e);
    }
  }
  function newThread(p: Project) {
    app.startNew();
    const n = app.newThread;
    if (!n) return;
    const worktree = !!app.settings?.defaultWorktree && app.has('worktrees') && p.isGit;
    const { worktree: _w, machineId: _m, ...rest } = n;
    app.newThread = { ...rest, projectId: p.id, ...(worktree ? { worktree } : {}) };
  }
  async function openFolder(p: Project) {
    try {
      if (!(await openInShell(p.path))) app.warn(WR.folderGone);
    } catch {
      app.warn(WR.folderGone);
    }
  }
  /** The popover opens after the menu has closed and given the keyboard back, so its closing does not close it. */
  function iconFromMenu(p: Project) {
    requestAnimationFrame(() => requestAnimationFrame(() => (colourFor = p.id)));
  }
  const memLine = (p: Project) => {
    const m = memories?.get(p.id);
    return m ? (m.on ? (m.notes.length ? WR.memoryOn(m.notes.length) : WR.memoryOnly) : WR.memoryOff) : null;
  };
  // GITHUB.md (SHELL-49): owner/name, or empty for the remote's; the engine refuses anything else in words.
  let repoFor = $state<Project | null>(null);
  async function setRepo(id: string, repo: string) {
    try {
      await app.engine.call('project.update', { id, repo });
      app.say(WG.repoSaved);
    } catch (e) {
      app.warn((e as { code?: string })?.code === 'bad-request' ? WG.repoBad : (e as Error)?.message || String(e));
    }
  }
</script>

<h4 class="hd sr">{WS.projectsHead}</h4>
<div class="pjview">
  <div class="pjtools">
    <div class="pjsearch">
      <Icon name="search" size={18} />
      <input placeholder={WRS.search} aria-label={WRS.searchProjects} autocomplete="off" spellcheck="false"
        bind:value={query} oninput={() => { folded.clear(); reordering = false; }}
        onkeydown={(e) => { if (e.key === 'Escape' && query) { e.stopPropagation(); query = ''; folded.clear(); } }} />
      {#if query}
        <button class="ib k" aria-label={WRS.clearSearch} onclick={() => { query = ''; folded.clear(); }}><Icon name="x" size={16} /></button>
      {/if}
      <Menu label={WRS.sortProjects} cls="ib k pjsort" tip={WRS.sortProjects}>
        {#snippet button()}<Icon name="s-updown" size={19} />{/snippet}
        {#each sorts as key}
          <DropdownMenu.Item class="pi" onSelect={() => { sort = key; reordering = false; }}>
            {WRS.sorts[key]}{#if sort === key}<span class="sp"></span><Icon name="check" size={16} />{/if}
          </DropdownMenu.Item>
        {/each}
        {#if touch}
          <DropdownMenu.Separator class="sepr" />
          <DropdownMenu.Item class="pi" onSelect={reorder}><Icon name="s-grip" size={16} />{WRS.reorder}</DropdownMenu.Item>
        {/if}
      </Menu>
    </div>
    {#if reordering}
      <button class="btn pri k" onclick={() => reordering = false}>{WRS.finish}</button>
    {:else if !app.client || app.has('project-new')}
      <button class="btn pri k" disabled={!!selected && (!selected.machine?.online || (!selected.machine.self && !app.has('project-new')))} onclick={add}><Icon name="folder-plus" size={18} />{WRS.addProject}</button>
    {/if}
  </div>
  {#if devices.length > 1}
    <div class="pjdevices" role="group" aria-label={WRS.filterDevices}>
      <button class="k" aria-pressed={!selected} onclick={() => choose(null)}>{WRS.allDevices}</button>
      {#each devices as d (d.id)}
        {@const name = deviceName(d.machine)}
        <button class="k" data-machine={d.id} aria-pressed={selected?.id === d.id} data-tip={name} onclick={() => choose(d.id)}>
          {#if d.machine}
            {@const os = logo(d.machine)}
            <svg aria-hidden="true" viewBox="0 0 24 24" width="14" height="14" fill="currentColor"><path d={os.path} /></svg>
          {/if}
          <span class="ell bidi">{name}</span>
        </button>
      {/each}
    </div>
  {/if}
  {#each visible as device (device.id)}
    {@const rows = rowsFor(device.id)}
    {@const editable = !!device.machine?.online}
    {@const showGrip = canOrder && editable && (!touch || reordering)}
    <button class="pjgroup k" data-machine={device.id} aria-expanded={!folded.has(device.id)}
      onclick={() => folded.has(device.id) ? folded.delete(device.id) : folded.add(device.id)}>
      <Icon name={folded.has(device.id) ? 'chevron-right' : 'chevron-down'} size={15} />
      <span class="ell bidi">{deviceName(device.machine)}</span>
      <small>{#if !editable}{WRS.offline} · {/if}{WRS.projects(rows.length)}</small>
    </button>
    {#if !folded.has(device.id)}
      <div class="pcards" class:dragging={drag?.device === device.id}>
        {#each rows as p, i (p.id)}
          {@const busy = stats.get(p.id)?.working ?? 0}
          {@const details = expanded === p.id}
          <div class="fl proj pcard" data-id={p.id} class:lifted={drag?.id === p.id} style:transform={drag?.device === device.id ? shift(i) : undefined}>
            {#if showGrip}
              <button class="pgrip k" aria-label={WR.grip(p.name)} aria-describedby="pj-grip-help"
                data-tip={drag ? undefined : WR.gripTip}
                onkeydown={(e) => onGripKey(e, rows, i)}
                onpointerdown={(e) => onGripDown(e, p, i)}
                onpointermove={onGripMove} onpointerup={() => onGripUp(rows)}
                onpointercancel={() => drag = null} onlostpointercapture={() => drag = null}>
                <Icon name="s-grip" size={16} />
              </button>
            {/if}
            <Popover.Root open={colourFor === p.id} onOpenChange={(o) => (colourFor = o ? p.id : null)}>
              <Popover.Trigger disabled={!editable} class="ib k sw{askOf(p)?.state === 'failed' ? ' pjfail' : ''}" aria-label={WS.colour(p.name)} aria-describedby={askOf(p) && askOf(p)?.state !== 'sending' ? `pjask-${p.id}` : undefined} data-tip={colourFor === p.id ? undefined : WS.colourPick}><ProjectIcon project={p} size={38} /></Popover.Trigger>
              <Popover.Portal>
                <Popover.Content class="pop swatches" side="bottom" align="start" sideOffset={4} collisionPadding={8}>
                  <ProjectAskNote ask={askOf(p)} name={p.name} where="pop" again={() => void tryAgain(p)} dismiss={() => asks.dismiss(p.id)} />
                  {#if app.has('project-icons')}
                    <div class="ich">
                      <h6>{WS.icon}</h6>
                      <p class="ell bidi" data-tip={iconLine(p)}>{iconLine(p)}</p>
                      <button class="pi k" onclick={() => pickIcon(p)}><Icon name="file-plus" size={15} />{WS.iconPick}…</button>
                      {#if p.icon}<button class="pi k" onclick={() => setIcon(p, { letter: true })}><Icon name="square" size={15} />{W14P.iconUseMark}</button>{/if}
                      {#if p.icon?.from === 'picked' || p.iconLetter}<button class="pi k" onclick={() => setIcon(p, {})}><Icon name="search" size={15} />{WS.iconLookAgain}</button>{/if}
                    </div>
                    <h6 class="ich2">{WS.colourHead}</h6>
                  {/if}
                  <div class="sws" role="radiogroup" aria-label={WS.colour(p.name)}>
                    {#each COLOURS as c (c)}
                      <button class="ib k" role="radio" aria-checked={p.color === c} aria-label={c} onclick={() => void setColour(p, c)}><span class="sq big" style:background={c}></span>{#if p.color === c}<Icon name="check" size={13} />{/if}</button>
                    {/each}
                  </div>
                </Popover.Content>
              </Popover.Portal>
            </Popover.Root>
            <div class="pn">
              <button class="pjsummary k" aria-expanded={details} data-tip={p.path} onclick={() => expanded = details ? null : p.id}>
                <span class="pjtitle"><b class="ell bidi">{p.name}</b><Icon name={details ? 'chevron-down' : 'chevron-right'} size={14}/></span>
                <span class="pjline">
                  {#if p.isGit && p.branch}
                    <span class="pjbr" data-tip={p.branch}><Icon name="git-branch" size={14} /><span class="ell bidi">{p.branch}</span></span>
                    <span aria-hidden="true">·</span>
                  {/if}
                  <span class="num pjn">{WR.threads(stats.get(p.id)?.count ?? 0)}</span>
                  {#if busy}<span class="pjgo" aria-label={WRS.working(busy)} data-tip={WRS.working(busy)}></span>{/if}
                  {#if p.moved}<span class="ell" data-tip={WR26P.movedTip(p.moved.machineName, p.moved.path)}>{WR26P.movedMark(p.moved.machineName)}</span>{/if}
                </span>
              </button>
              <ProjectAskNote ask={askOf(p)} name={p.name} id={`pjask-${p.id}`} where="card" again={() => void tryAgain(p)} dismiss={() => asks.dismiss(p.id)} />
            </div>
            <span class="pk">
              {#if !reordering}
                <button class="ib k pnew" disabled={!editable} aria-label={WR.newThreadIn(p.name)} data-tip={WR.newThreadIn(p.name)} onclick={() => newThread(p)}>
                  <Icon name="square-pen" size={20} />
                  <!-- Solar Chat Round Add (CC BY 4.0), with the theme's compose icon for other sets. -->
                  <svg class="pjchat" viewBox="0 0 24 24" width="23" height="23" aria-hidden="true">
                    <path fill="currentColor" opacity=".68" d="M12 22a10 10 0 1 0-10-10q0 2.4 1.04 4.45.28.55.14 1.15l-.6 2.23a1.3 1.3 0 0 0 1.59 1.59l2.23-.6q.58-.15 1.15.14A10 10 0 0 0 12 22Z" />
                    <path stroke="currentColor" stroke-width="1.5" stroke-linecap="round" d="M9 12h6m-3-3v6" />
                  </svg>
                </button>
              {/if}
              <Menu disabled={!editable} label={WR.more(p.name)} cls="ib k pmore" tip={WR.more(p.name)}>
                {#snippet button()}<Icon name="ellipsis" size={20} />{/snippet}
                <DropdownMenu.Item class="pi" onSelect={() => (renaming = p)}><Icon name="pencil" size={15} />{WR.rename}</DropdownMenu.Item>
                <DropdownMenu.Item class="pi" onSelect={() => iconFromMenu(p)}><Icon name="s-sparkles" size={15} />{WR.iconColour}</DropdownMenu.Item>
                {#if app.has('memory')}<DropdownMenu.Item class="pi" onSelect={() => openMemory(app, p.id)}><Icon name="bookmark" size={15} />{WR.memory}</DropdownMenu.Item>{/if}
                {#if app.has('github') && p.isGit}
                  <DropdownMenu.Item class="pi" onSelect={() => openGit(app, p.id)}><Icon name="git-branch" size={15} />{WG.openRepo}</DropdownMenu.Item>
                  <DropdownMenu.Item class="pi" onSelect={() => (repoFor = p)}><Icon name="git-pull-request" size={15} />{WG.repoSetting}…</DropdownMenu.Item>
                {/if}
                {#if touch && !reordering}<DropdownMenu.Item class="pi" onSelect={reorder}><Icon name="s-grip" size={15} />{WRS.reorder}</DropdownMenu.Item>{/if}
                {#if canOpen && device.machine?.self}<DropdownMenu.Item class="pi" onSelect={() => openFolder(p)}><Icon name="s-folder-open" size={15} />{WR.openFolder}</DropdownMenu.Item>{/if}
                {#if app.has('project-scripts')}<DropdownMenu.Item class="pi" onSelect={() => openProjects({ kind: 'scripts', id: p.id })}><Icon name="play" size={15} />{WPJ.scripts}…</DropdownMenu.Item>{/if}
                <DropdownMenu.Item class="pi" onSelect={() => app.setDefaultProject(app.defaultProjectId === p.id ? '' : p.id)}>
                  <Icon name={app.defaultProjectId === p.id ? 'check' : 'folder'} size={15} />Default project
                  {#if app.defaultProjectId === p.id}<span class="sr">Selected, choose again for Automatic</span>{/if}
                </DropdownMenu.Item>
                {#if app.has('project-grants')}<DropdownMenu.Item class="pi" onSelect={() => openProjects({ kind: 'allowed', id: p.id })}><Icon name="shield-check" size={15} />{WPJ.allowed}…</DropdownMenu.Item>{/if}
                {#if app.has('project-move') && app.machines.length > 1 && !p.moved}<DropdownMenu.Item class="pi" onSelect={() => openProjects({ kind: 'move', id: p.id })}><Icon name="send" size={15} />{WR26P.move}</DropdownMenu.Item>{/if}
                <DropdownMenu.Separator class="sepr" />
                <DropdownMenu.Item class="pi red" onSelect={() => { removing = p; removeOpen = true; }}><Icon name="minus" size={15} />{WR.removeList}</DropdownMenu.Item>
              </Menu>
            </span>
            {#if details}
              {@const days = lastTwoWeeks(p.id, app.shells.values(), app.minute)}
              <div class="pjdetails">
                <span class="mono pjpath" data-tip={p.path}>{home(p.path)}</span>
                {#if p.isGit && p.branch}<span><Icon name="git-branch" size={14} /> {p.branch}</span>{/if}
                {#if p.repo}<span data-tip={WG.repoSetting}>{p.repo}</span>{/if}
                {#if p.moved}<span class="pjmoved">{WR26P.movedTip(p.moved.machineName, p.moved.path)}</span>{/if}
                {#if busy}<span>{WRS.working(busy)}</span>{/if}
                {#if app.has('memory') && editable}<button class="lk k pmem" onclick={() => openMemory(app, p.id)}>{memories?.has(p.id) ? memories.get(p.id)?.on ? WR.memoryOn(memories.get(p.id)?.notes.length ?? 0) : WR.memoryOff : memLine(p) ?? WR.memory}</button>{/if}
                {#if !touch}
                  {@const summary = WRS.week2(p.name, days.reduce((a, b) => a + b, 0))}
                  <svg class="pjspark" viewBox="0 0 80 24" role="img" aria-label={summary} data-tip={summary}><polyline points={sparkPoints(days, 80, 24)} /></svg>
                {/if}
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  {:else}
    <div class="emptybox" role="status">
      {#if query.trim()}{WRS.noMatch}
      {:else if selected}{WRS.noProjectsOn(deviceName(selected.machine))}
      {:else}{app.client ? WS.noProjectsPhone(app.machineName) : WS.noProjects}{/if}
      {#if selected}<button class="lk k" onclick={() => choose(null)}>{WRS.showAll}</button>{/if}
    </div>
  {/each}
  <p id="pj-grip-help" class="sr">{WR.gripTip}</p>
  <p class="sr" role="status" aria-live="polite">{said}</p>
  {#if app.has('project-new') && (!selected || selected.machine)}
    {@const target = selected?.machine ?? local}
    {#key target?.id}
      <div class="pjquiet"><HomeRow machine={target} /></div>
    {/key}
  {/if}
</div>

{#if repoFor}
  <Prompt title={WG.repoSetting} value={repoFor.repo ?? ''} action={WG.saveKey} mono placeholder={repoOfProject(app, repoFor.id) ?? 'owner/name'} onDone={(v) => { const p = repoFor; repoFor = null; if (p && v !== null) void setRepo(p.id, v.trim()); }} />
{/if}
{#if renaming}
  <Prompt title={W.renameProject} value={renaming.name} onDone={(v) => { const id = renaming?.id; renaming = null; if (id && v?.trim()) void app.renameProject(id, v.trim()); }} />
{/if}
{#if pickingFor}
  <Prompt title={WS.iconPickTitle} action={W.add} mono placeholder={app.client ? 'public/favicon.svg' : '/Users/you/Pictures/logo.png'} onDone={(v) => { const p = pickingFor; pickingFor = null; if (p && v?.trim()) void setIcon(p, { path: v.trim() }); }} />
{/if}
{#if asking}
  <Prompt title={W.addProjectTitle} action={W.add} mono placeholder="/Users/you/Developer/project" onDone={(v) => { asking = false; if (v?.trim()) void app.addProject(v.trim()); }} />
{/if}
<SetAsk bind:open={removeOpen} title={WS.removeAsk(removing?.name ?? '')} text={WS.removeText} yes={W.removeProject} kind="danger" onYes={() => { const r = removing; removeOpen = false; if (r) void app.removeProject(r.id); }} />

<style>
</style>
