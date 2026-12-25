<script lang="ts">
  // Round 10 (lane r10-list; locked-2026-11-26/projects-menu.png): the project picker's menu, under the picker. "All
  // projects" with the thread count, each project with its mark, name and state ("1 working", "1 ask"), then "Add a
  // project". With more than eight projects a find field leads and the list scrolls. A project chosen shows only its
  // threads in the place on screen. Everything the sidebar's project row did is on its row: chosen, it shows the
  // project; its menu (right-click, the Menu key, Shift F10 or the right arrow, or its ⋯ key under a mouse) is the
  // project's own menu (context/items.ts: New thread here, Repository, Rename, its icon, Memory, Remove). Loaded when
  // first opened (places/lazy.svelte.ts).
  // Round 15 (lane desk, item 5): several at once. A click on a name (or Enter) still shows just that project and
  // closes the menu; its check box, a Ctrl-click (Cmd-click on a Mac) or Space adds it to what the list shows or takes
  // it out, and the menu stays open; "All projects" clears the set.
  import { useApp } from '../state/context';
  import { ctx } from '../context/open.svelte';
  import { CtxMenu } from '../state/lazy.svelte';
  import { shell } from '../shell';
  import { openProjects } from '../projects/open.svelte';
  import { WPJ0 as WPJ } from '../projects/words-first';
  import Icon from '../ui/Icon.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import Pop from './Pop.svelte';
  import { W, n0, plural } from '../words';
  import { WPL } from './words-places';
  import { WPK } from './words-pick';
  import { chosenProjects, toggled } from '../state/projects-filter';
  import type { Project } from '../protocol/types';
  import { WR26 } from '../words-r26-inbox';
  import { byComputer, machineIcon } from '../inbox/computers';
  import CloudMark from '../cloud/CloudMark.svelte';
  import { keep, providerOf } from '../cloud/cloud.svelte';
  import '../inbox/groups.css';

  let { anchor, onClose }: { anchor: HTMLElement; onClose: () => void } = $props();
  const app = useApp();
  // r27 (lane settings, Sam's 62): a cloud computer heads its group with its provider's mark.
  $effect(() => keep(app));
  const T = WPL.projectsMenu;
  const set = $derived(chosenProjects(app.filter));
  const chosen = $derived(set.length ? set : null);
  let q = $state('');
  const list = $derived(q.trim() ? app.projects.filter((p) => p.name.toLowerCase().includes(q.trim().toLowerCase())) : app.projects);
  // Round 26 (Sam's 8): which computer each project is on, where there is more than one (inbox/computers.ts).
  const groups = $derived(app.machines.length > 1 ? byComputer(list, app.machines, app.peekShells(() => [...app.shells.values()])) : null);
  // Each project's threads that work and that ask, read once from the threads.
  const busy = $derived.by(() => {
    const by = new Map<string, { working: number; asks: number }>();
    for (const t of app.shells.values()) {
      if (!t.projectId || t.archived) continue;
      const k = t.attention.kind;
      const working = t.run === 'working';
      const asks = !t.done && (k === 'request' || k === 'question');
      if (!working && !asks) continue;
      const s = by.get(t.projectId) ?? { working: 0, asks: 0 };
      if (working) s.working++;
      if (asks) s.asks++;
      by.set(t.projectId, s);
    }
    return by;
  });
  function choose(id: string | null) {
    onClose();
    app.setFilter(id ? { projectId: id } : null, app.nav === 'machines' ? 'inbox' : app.nav);
  }
  // Adds the project to what the list shows or takes it out; the menu stays, the focus on its row.
  function toggle(id: string, row?: HTMLElement | null) {
    app.setFilter(toggled(app.filter, id), app.nav === 'machines' ? 'inbox' : app.nav);
    row?.focus({ preventScroll: true });
  }
  // The project's own menu, at its row, over the picker, which stays open (Sam's 46); the focus goes back to the row.
  function menu(p: Project, row: HTMLElement, x?: number, y?: number) {
    const r = row.getBoundingClientRect();
    ctx.at = { cx: `p:${p.id}`, el: row, target: row, x: x ?? r.right - 24, y: y ?? r.top + 8, touch: false, key: x === undefined, sel: '', back: row.querySelector<HTMLElement>('.pl-r') ?? row };
    void CtxMenu.get();
  }
  // Add a project, as the sidebar's key: in the app the system's folder picker (or Lumen's own sheet where it can
  // clone and make a folder); in a browser a typed path.
  let adding = $state(false);
  let path = $state('');
  async function add() {
    if (shell.on) {
      onClose();
      if (app.has('project-new')) return openProjects({ kind: 'new' });
      try {
        const folder = await shell.pickFolder(W.addProjectTitle);
        if (folder) await app.addProject(folder);
      } catch (e) {
        app.fail(e);
      }
      return;
    }
    adding = true;
  }
  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!path.trim()) return;
    if (await app.addProject(path.trim())) {
      path = '';
      onClose();
    }
  }
</script>

<Pop {anchor} label={WPL.allProjects} place="below" align={anchor.classList.contains('named') ? 'start' : 'end'} width={262} {onClose} cls="pl-pjmenu">
  {#if adding}
    <form class="form pl-add" onsubmit={submit}>
      <div class="pgh" style="padding:2px 0 0">{W.addProjectTitle}</div>
      <!-- svelte-ignore a11y_autofocus -->
      <input class="field mono" bind:value={path} aria-label={W.addProjectTitle} placeholder="/Users/you/Developer/project" autocomplete="off" spellcheck="false" autofocus />
      <small>{W.addProjectHint}</small>
      <div class="row">
        {#if app.has('project-new')}<button type="button" class="btn out sm k" style="margin-right:auto" onclick={() => (onClose(), openProjects({ kind: 'new' }))}><Icon name="download" size={14} />{WPJ.orClone}</button>{/if}
        <button type="button" class="btn out sm k" onclick={() => (adding = false)}>{W.cancel}</button>
        <button type="submit" class="btn pri sm k" aria-disabled={!path.trim()}>{W.add}</button>
      </div>
    </form>
  {:else}
    {#if app.projects.length > 8}
      <label class="pl-find">
        <Icon name="search" size={14} />
        <input bind:value={q} placeholder={T.find} aria-label={T.find} autocomplete="off" spellcheck="false" />
        <span class="pl-fn">{n0(app.projects.length)}</span>
      </label>
    {/if}
    <div class="pl-scroll" role="menu" aria-label={WPL.allProjects}>
      {#if !q.trim()}
        <button class="pl-r k" class:on={!chosen} role="menuitemradio" aria-checked={!chosen} onclick={() => choose(null)}>
          <span class="pl-ck">{#if !chosen}<Icon name="check" size={14} />{/if}</span>
          <span class="pl-nm ell">{WPL.allProjects}</span><span class="pl-st">{plural(app.liveCount, 'thread', 'threads')}</span>
        </button>
      {/if}
      {#if groups}
        <!-- Round 26 (Sam's 8): with more than one computer, the projects under each computer's name and its dot. -->
        {#each groups as g (g.machine?.id ?? '')}
          <div class="r26grp" role="group" aria-label={g.machine ? WR26.computerGroup(g.machine.name, g.machine.online) : undefined}>
            {#if g.machine}<div class="r26mh" aria-hidden="true">{#if providerOf(g.machine.id)}<CloudMark provider={providerOf(g.machine.id)!} size={22} radius="var(--radius-6)" />{:else}<Icon name={machineIcon(g.machine)} size={13} />{/if}<span class="ell bidi">{g.machine.name}</span><i class="r26dot" class:on={g.machine.online}></i></div>{:else}<div class="pl-sep"></div>{/if}
            {#each g.projects as p (p.id)}{@render prow(p)}{/each}
          </div>
        {:else}
          <p class="pl-none">{q.trim() ? T.none : W.noProjects}</p>
        {/each}
      {:else}
        {#each list as p (p.id)}
          {@render prow(p)}
        {:else}
          <p class="pl-none">{q.trim() ? T.none : W.noProjects}</p>
        {/each}
      {/if}
    </div>
    {#if !app.client}
      <div class="pl-sep"></div>
      <button class="pl-r k pl-muted" role="menuitem" onclick={add}><span class="pl-ck"><Icon name="plus" size={14} /></span><span class="pl-nm">{W.addProject}</span></button>
    {/if}
  {/if}
</Pop>

{#snippet prow(p: Project)}
  {@const s = busy.get(p.id)}
  <div class="pl-rw" data-cx="p:{p.id}" role="presentation" oncontextmenu={(e) => (e.preventDefault(), e.stopPropagation(), menu(p, e.currentTarget as HTMLElement, e.clientX, e.clientY))}>
    <button
      class="pl-r k"
      class:on={set.length === 1 && set[0] === p.id}
      role="menuitemcheckbox"
      aria-checked={!!chosen?.includes(p.id)}
      aria-haspopup="menu"
      aria-keyshortcuts="Shift+F10 Space"
      onclick={(e) => (e.ctrlKey || e.metaKey ? toggle(p.id, e.currentTarget) : choose(p.id))}
      onkeydown={(e) => {
        if (e.key === ' ') return void (e.preventDefault(), e.stopPropagation(), toggle(p.id, e.currentTarget));
        if (e.key === 'ArrowRight' || e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) (e.preventDefault(), e.stopPropagation(), menu(p, (e.currentTarget as HTMLElement).parentElement!));
      }}
      onkeyup={(e) => e.key === ' ' && e.preventDefault()}
    >
      <span class="pl-ck"></span>
      <ProjectIcon project={p} size={18} />
      <span class="pl-nm ell bidi">{p.name}</span>
      {#if s?.asks}<span class="pl-st">{WPK.asks(s.asks)}</span>{:else if s?.working}<span class="pl-st"><i class="pl-ring" aria-hidden="true"></i>{W.working(s.working)}</span>{/if}
    </button>
    <button class="pl-tick k" class:on={!!chosen?.includes(p.id)} tabindex="-1" role="checkbox" aria-checked={!!chosen?.includes(p.id)} aria-label={WPK.tick(p.name)} onclick={(e) => toggle(p.id, (e.currentTarget as HTMLElement).parentElement?.querySelector<HTMLElement>('.pl-r'))}><i class="pl-box">{#if chosen?.includes(p.id)}<Icon name="check" size={12} />{/if}</i></button>
    <button class="pl-dots k" tabindex="-1" aria-label={T.menuOf(p.name)} data-tip={T.menuOf(p.name)} onclick={(e) => menu(p, (e.currentTarget as HTMLElement).parentElement!)}><Icon name="ellipsis" size={14} /></button>
  </div>
{/snippet}
